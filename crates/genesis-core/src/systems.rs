//! Rule systems: one tick is a fixed, ordered list of systems, each with a
//! stable id and a version. The list and its order belong to the rules
//! version and are written into the world passport.
//!
//! A system touches only its own part of the state plus the documented
//! shared components (positions, bodies, activities, plant records).
//!
//! The ground has no edge. A chunk near a living agent is active; the rest
//! sleeps. Nothing a rule reads lies in a sleeping chunk, and what a
//! sleeping chunk stores carries its own clock, so the active set is only
//! a way to do less work: it is a pure function of the positions in the
//! state and is kept here in the scratch, never in the state.

use crate::act::{self, ActKind, ActResult, Handling};
use crate::catalog::Growth;
use crate::chunk::{ACTIVE_RADIUS, BLOCK, CHUNK, ChunkPos, MAX_COORD, chunk_of};
use crate::climate::Now;
use crate::endocrine::Hormones;
use crate::env::{Env, Ground, SHADE_AIR, SHADE_LIGHT};
use crate::event::{DeathCause, Event, EventKind, Need, RejectReason};
use crate::flora::{Eaten, PlantRecord, hour_end_at_or_before, hour_end_before};
use crate::health::{Harm, Health, HealthRules, infect_check, operator_heal, operator_infect};
use crate::ids::{EntityId, EventId};
use crate::input::{Action, CommandEnvelope, PickTarget, StrikeTarget, TickInputs, WorldCommand};
use crate::knap::{self, Blow};
use crate::life::{GeneEffect, Sex};
use crate::lifecycle::{Lifecycle, draw_adult_age};
use crate::matter::{self, Hand, Where};
use crate::numbers::RuleNumbers;
use crate::params::{CORE_NORMAL, NEED_MAX, WorldConfig};
use crate::reproduction::{self, Reproduction, founder_draw};
use crate::rng::{Subsystem, below, chance, stream};
use crate::site;
use crate::terrain::{Patch, step_drop};
use crate::time::{TICKS_PER_DAY, Tick, is_segment_end};
use crate::work;
use crate::world::{
    Activity, Body, DeadAgent, Discovery, Life, MAX_AGENTS, MAX_CELL_FOOD, MAX_FOOD_RADIUS, Pos, RELIEF_MARGIN,
    WorldState, sight_now,
};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

/// Collects the events of one tick and numbers them.
pub struct Events<'a> {
    next: &'a mut u64,
    tick: Tick,
    out: Vec<Event>,
}

impl<'a> Events<'a> {
    pub(crate) fn new(next: &'a mut u64, tick: Tick) -> Self {
        Self { next, tick, out: Vec::new() }
    }

    pub fn emit(&mut self, agent: Option<EntityId>, kind: EventKind, cause: Option<EventId>) -> EventId {
        let id = EventId(*self.next);
        *self.next += 1;
        self.out.push(Event { id, tick: self.tick, agent, kind, cause });
        id
    }

    pub(crate) fn into_events(self) -> Vec<Event> {
        self.out
    }

    /// The tick the events belong to.
    pub fn tick(&self) -> Tick {
        self.tick
    }
}

/// What an agent did in this tick, for the systems after `genesis.actions`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Act {
    pub moved: bool,
    pub rested: bool,
    /// Ate snow: it chills.
    pub chilled: bool,
    /// The drop met on the step, dm: the broken ground of the patch
    /// entered or the steepness between the two patches, whichever is
    /// worse (0 for level or up). See [`step_drop`].
    pub drop: u16,
    /// Species and units of a plant eaten in this tick.
    pub ate: Option<(u16, u16)>,
    /// Drank from stagnant water.
    pub drank_stagnant: bool,
    /// The step failed (illness or injury).
    pub stumbled: bool,
    /// Chose `Mate` toward a partner it may mate with.
    pub mating: bool,
}

/// Stored chunks beyond the active ones that are settled at every hour end.
pub const SWEEP: u32 = 2;

/// Numbers of the chunk life cycle. They are not part of the config: the
/// rules read the same food whatever they are (tests run worlds with other
/// values and compare), only the amount of work and the set of records
/// kept in store differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuning {
    /// A chunk is active while an agent is within this many patches of it.
    pub active_radius: i32,
    /// Stored chunks settled per hour beyond the active ones.
    pub sweep: u32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { active_radius: ACTIVE_RADIUS, sweep: SWEEP }
    }
}

/// Working data shared by the systems; not part of the state. The first
/// part is per tick; the second is kept between ticks and holds caches of
/// pure functions of the state (a world loaded from a snapshot starts
/// with them empty and goes through the same states).
#[derive(Clone, Debug, Default)]
pub struct Scratch {
    pub acts: BTreeMap<EntityId, Act>,
    /// The worst harm of a need at its limit in this tick, for the health
    /// system's choice of a cause of death.
    pub need_harm: BTreeMap<EntityId, Harm>,
    /// Chunks whose stored plant records changed in this tick: the world
    /// hashes only these again.
    pub dirty_chunks: BTreeSet<ChunkPos>,
    /// Chunks whose discovery entry changed in this tick.
    pub dirty_seen: BTreeSet<ChunkPos>,
    /// Chunks that became active in this tick: settled before anyone
    /// reads them.
    woke: Vec<ChunkPos>,

    pub tuning: Tuning,
    /// The active set: chunks within the active radius of a living agent.
    pub active: BTreeSet<ChunkPos>,
    /// The chunk box of every living agent, in id order, as of the last
    /// time the active set was worked out: `[cx0, cx1, cy0, cy1]`.
    boxes: Vec<[i32; 4]>,
    boxes_next: Vec<[i32; 4]>,
    /// What discovery last saw of every living agent, in id order:
    /// position and sight radius (0: asleep).
    seen: Vec<(EntityId, Pos, i32)>,
}

impl Scratch {
    /// An empty scratch for a world that runs with `tuning`.
    pub(crate) fn with(tuning: Tuning) -> Self {
        Self { tuning, ..Self::default() }
    }

    pub(crate) fn clear(&mut self) {
        self.acts.clear();
        self.need_harm.clear();
        self.dirty_chunks.clear();
        self.dirty_seen.clear();
        self.woke.clear();
    }

    fn act(&self, id: EntityId) -> Act {
        self.acts.get(&id).copied().unwrap_or_default()
    }

    /// Forgets which chunks just became active (a world that was loaded:
    /// its active chunks were settled before it was saved).
    pub(crate) fn forget_woke(&mut self) {
        self.woke.clear();
    }
}

/// What a system sees: the fixed parts of the world, the weather of the
/// tick, the state, the inputs and the per-tick scratch.
pub struct WorldMut<'a> {
    pub env: Env<'a>,
    /// The untouched ground, generated on demand.
    pub ground: Ground<'a>,
    pub now: &'a mut Now,
    pub state: &'a mut WorldState,
    pub inputs: &'a TickInputs,
    pub scratch: &'a mut Scratch,
    /// Registry numbers of the rules that are not in the config.
    pub numbers: &'a RuleNumbers,
}

pub trait RuleSystem {
    /// Stable id, e.g. "genesis.climate". Part of the manifest.
    fn id(&self) -> &'static str;
    /// Bumped whenever the system's outcome for some tick changes.
    fn version(&self) -> u32;
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>);
}

/// The systems of these rules, in the order they run.
pub static SYSTEMS: [&(dyn RuleSystem + Sync); 10] =
    [&Commands, &Climate, &Actions, &Thermo, &Metabolism, &HealthRules, &Lifecycle, &Hormones, &Flora, &Chunks];

/// Ids and versions of the systems, in order.
pub fn system_list() -> Vec<(&'static str, u32)> {
    SYSTEMS.iter().map(|s| (s.id(), s.version())).collect()
}

fn is_asleep(state: &WorldState, id: EntityId) -> bool {
    matches!(state.activity.get(id), Some(Activity::Asleep { .. }))
}

/// An agent dies: its components go, the dead list and the `Died` event get it.
pub(crate) fn kill(
    w: &mut WorldMut<'_>,
    id: EntityId,
    cause: DeathCause,
    cause_event: Option<EventId>,
    ev: &mut Events<'_>,
) {
    let t = w.state.tick;
    let s = &mut *w.state;
    for hand in Hand::BOTH {
        drop_piece(s, id, hand, ev);
    }
    let pos = s.pos.remove(id).unwrap_or(Pos { x: 0, y: 0 });
    let life = s.life.remove(id);
    s.body.remove(id);
    s.activity.remove(id);
    s.health.remove(id);
    s.acts.remove(id);
    s.blows.remove(id);
    reproduction::forget(s, id);
    let born = life.as_ref().map_or(0, |l| l.born);
    let age = life.as_ref().map_or(0, |l| l.age(t));
    let (sex, generation) = life.as_ref().map_or((Sex::Female, 0), |l| (l.sex, l.generation));
    let (mother, father) = life.as_ref().map_or((None, None), |l| (l.mother, l.father));
    s.dead.push(DeadAgent { id, born, died: t, cause, pos, age, sex, generation, mother, father });
    ev.emit(Some(id), EventKind::Died { cause, age_ticks: age }, cause_event);
}

/// A new agent with a healthy body: of the given sex and age in years, or
/// drawn (an adult of the founders' ages). It has no parents in the world.
pub(crate) fn add_agent(
    w: &mut WorldMut<'_>,
    pos: Pos,
    mut body: Body,
    sex: Option<Sex>,
    age_years: Option<u16>,
    ev: &mut Events<'_>,
) -> EntityId {
    let t = w.state.tick;
    let c = w.env.config;
    let id = EntityId(w.state.next_entity);
    w.state.next_entity += 1;
    let age_at_spawn = match age_years {
        // Age 0 is a newborn; other ages get a part of a year on top.
        Some(0) => 0,
        Some(y) => draw_adult_age((y, y), c.seed, c.rng_salt, id, t),
        None => draw_adult_age(c.physiology.founder_age, c.seed, c.rng_salt, id, t),
    };
    let (sex, genome) = founder_draw(c, id, t, sex);
    let life = Life { born: t, generation: 0, age_at_spawn, sex, mother: None, father: None, genome };
    body.health = reproduction::max_health(c, &life, t);
    w.state.pos.insert(id, pos);
    w.state.body.insert(id, body);
    w.state.life.insert(id, life);
    w.state.activity.insert(id, Activity::Awake);
    w.state.health.insert(id, Health::default());
    let hormones = crate::endocrine::arrived(c, id, sex, age_at_spawn, t);
    w.state.reproduction.insert(id, Reproduction::arrived(&c.catalog.life, age_at_spawn, hormones));
    ev.emit(Some(id), EventKind::Spawned { x: pos.x, y: pos.y }, None);
    id
}

/// Oldest age an agent the operator adds can have, years.
pub const MAX_SPAWN_AGE: u16 = 100;

/// Operator commands, in the order they came.
pub struct Commands;

impl RuleSystem for Commands {
    fn id(&self) -> &'static str {
        "genesis.commands"
    }
    fn version(&self) -> u32 {
        // 4: an added agent arrives with the hormones of its age (#66).
        // 3: spawn_agent with sex and age (age 0 is a newborn), agents with
        // sexes and genes; one past the solid-food age arrives weaned.
        // 2: infect_agent and heal_agent.
        4
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        for cmd in &w.inputs.commands {
            apply_command(w, cmd, ev);
        }
    }
}

/// Beyond the limit of coordinates: nothing is placed and nobody walks there.
fn beyond(x: i32, y: i32) -> bool {
    x.unsigned_abs() > MAX_COORD as u32 || y.unsigned_abs() > MAX_COORD as u32
}

/// Land patches within `radius` of `(x, y)` (a square), row by row.
fn land_around(w: &mut WorldMut<'_>, x: i32, y: i32, radius: u8) -> Vec<(Pos, Patch)> {
    let r = i32::from(radius);
    let mut land = Vec::new();
    for py in y - r..=y + r {
        for px in x - r..=x + r {
            let pos = Pos { x: px, y: py };
            let patch = w.ground.patch(pos);
            if w.env.water_depth(w.now, &patch) == 0 {
                land.push((pos, patch));
            }
        }
    }
    land
}

fn set_record(w: &mut WorldMut<'_>, pos: Pos, record: PlantRecord) {
    let (chunk, li) = chunk_of(pos);
    if record == PlantRecord::default() {
        if let Some(delta) = w.state.chunks.get_mut(&chunk) {
            delta.plants.remove(&li);
            if delta.plants.is_empty() {
                w.state.chunks.remove(&chunk);
            }
        }
    } else {
        w.state.chunks.entry(chunk).or_default().plants.insert(li, record);
    }
    w.scratch.dirty_chunks.insert(chunk);
}

fn record(state: &WorldState, pos: Pos) -> PlantRecord {
    let (chunk, li) = chunk_of(pos);
    state.chunks.get(&chunk).and_then(|d| d.plants.get(&li)).copied().unwrap_or_default()
}

/// Catches the stored records of a chunk up with the hourly clean-up
/// through the hour end `upto`, and remembers in the cache how far the
/// chunk is settled. A chunk that stores nothing has nothing to settle.
pub(crate) fn settle_chunk(w: &mut WorldMut<'_>, pos: ChunkPos, upto: Tick) {
    let after = w.ground.cache.settled_through(pos);
    if after.is_some_and(|a| a >= upto) {
        return;
    }
    let regrowth = w.state.regrowth_percent;
    let Some(delta) = w.state.chunks.get_mut(&pos) else { return };
    let base = w.ground.base(pos);
    if w.env.settle(regrowth).settle(delta, base, after, upto) {
        w.scratch.dirty_chunks.insert(pos);
        if delta.plants.is_empty() {
            w.state.chunks.remove(&pos);
        }
    }
    w.ground.cache.set_settled_through(pos, upto);
}

/// Before a command changes food around `(x, y)`: the chunks it touches
/// are settled through the hour ends before this tick (the step's own
/// pass tests this tick, as when commands ran before the hourly clean-up
/// of a bounded map). A command neither wakes a chunk nor discovers it.
fn settle_around(w: &mut WorldMut<'_>, x: i32, y: i32, radius: u8) {
    let Some(upto) = hour_end_before(w.state.tick) else { return };
    let r = i32::from(radius);
    for cy in (y - r).div_euclid(CHUNK)..=(y + r).div_euclid(CHUNK) {
        for cx in (x - r).div_euclid(CHUNK)..=(x + r).div_euclid(CHUNK) {
            settle_chunk(w, ChunkPos { cy, cx }, upto);
        }
    }
}

/// Season index of a species today (fruiting only).
fn season_today(w: &WorldMut<'_>, species: u16) -> i32 {
    w.env.flora.get(w.now.day, species).season
}

fn apply_command(w: &mut WorldMut<'_>, cmd: &CommandEnvelope, ev: &mut Events<'_>) {
    let reject = |ev: &mut Events<'_>, reason| {
        ev.emit(None, EventKind::CommandRejected { command_id: cmd.id, reason }, None);
    };
    let t = w.state.tick;
    match cmd.command {
        WorldCommand::AddFood { x, y, radius, units } => {
            if beyond(x, y) {
                return reject(ev, RejectReason::OutOfBounds);
            }
            if radius > MAX_FOOD_RADIUS || units == 0 || units > MAX_CELL_FOOD {
                return reject(ev, RejectReason::OutOfRange);
            }
            settle_around(w, x, y, radius);
            let mut cells = 0;
            for (pos, patch) in land_around(w, x, y, radius) {
                let mut rec = record(w.state, pos);
                let plant = w.env.plant_units_given(rec.eaten, w.state.regrowth_percent, w.now, &patch);
                let value = (plant.saturating_add(rec.extra)).saturating_add(units).min(MAX_CELL_FOOD);
                rec.extra = rec.extra.max(value.saturating_sub(plant));
                set_record(w, pos, rec);
                cells += 1;
            }
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells }, None);
        }
        WorldCommand::SetRegrowth { percent } => {
            if percent > 1000 {
                return reject(ev, RejectReason::OutOfRange);
            }
            // Every stored chunk, asleep or not: settle it at the old rate,
            // then freeze regrowth so far and switch rates, so that a record
            // never spans two rates. Fruiting crops do not depend on the rate.
            let stored: Vec<ChunkPos> = w.state.chunks.keys().copied().collect();
            if let Some(upto) = hour_end_before(t) {
                for pos in &stored {
                    settle_chunk(w, *pos, upto);
                }
            }
            let regrowth = w.state.regrowth_percent;
            let catalog = &w.env.config.catalog;
            for pos in stored {
                let Some(delta) = w.state.chunks.get_mut(&pos) else { continue };
                let base = w.ground.base(pos);
                let mut changed = false;
                for (li, rec) in delta.plants.iter_mut() {
                    let patch = Patch::of(base, usize::from(*li));
                    let vegetative =
                        catalog.plant(patch.species).is_some_and(|p| matches!(p.growth, Growth::Vegetative(_)));
                    if vegetative && let Some(e) = rec.eaten {
                        let units = w.env.plant_units_given(Some(e), regrowth, w.now, &patch);
                        rec.eaten = Some(Eaten { units, since: t, season: 0 });
                        changed = true;
                    }
                }
                if changed {
                    w.scratch.dirty_chunks.insert(pos);
                }
            }
            w.state.regrowth_percent = percent;
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
        }
        WorldCommand::ClearFood { x, y, radius } => {
            if beyond(x, y) {
                return reject(ev, RejectReason::OutOfBounds);
            }
            if radius > MAX_FOOD_RADIUS {
                return reject(ev, RejectReason::OutOfRange);
            }
            settle_around(w, x, y, radius);
            let mut cells = 0;
            // Plants regrow from nothing, as after eating; a crop is gone for the season.
            for (pos, patch) in land_around(w, x, y, radius) {
                let sp = patch.species;
                let eaten = match w.env.config.catalog.plant(sp).map(|p| &p.growth) {
                    Some(Growth::Fruiting(_)) => Some(Eaten { units: u16::MAX, since: t, season: season_today(w, sp) }),
                    Some(Growth::Vegetative(_)) => Some(Eaten { units: 0, since: t, season: 0 }),
                    _ => None,
                };
                set_record(w, pos, PlantRecord { eaten, extra: 0 });
                cells += 1;
            }
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells }, None);
        }
        WorldCommand::SpawnAgent { x, y, sex, age_years } => {
            if beyond(x, y) {
                return reject(ev, RejectReason::OutOfBounds);
            }
            if age_years.is_some_and(|a| a > MAX_SPAWN_AGE) {
                return reject(ev, RejectReason::OutOfRange);
            }
            let patch = w.ground.patch(Pos { x, y });
            if w.env.water_depth(w.now, &patch) > 0 {
                return reject(ev, RejectReason::NotLand);
            }
            if w.state.body.len() >= MAX_AGENTS {
                return reject(ev, RejectReason::TooMany);
            }
            let felt = w.env.air_at(w.now, &patch) as i16;
            add_agent(w, Pos { x, y }, Body::new(200_000, 200_000, 900_000, felt), sex, age_years, ev);
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
        }
        WorldCommand::TendAgent { agent, need } => {
            let Some(body) = w.state.body.get_mut(agent) else {
                return reject(ev, RejectReason::NoSuchAgent);
            };
            // A sleeping agent keeps sleeping; it wakes up on its own.
            match need {
                Need::Hunger => body.hunger = 0,
                Need::Thirst => body.thirst = 0,
                Need::Energy => body.energy = NEED_MAX,
                Need::Cold => {
                    body.core = CORE_NORMAL;
                    body.wet = 0;
                }
                Need::Heat => body.core = CORE_NORMAL,
            }
            // The need is far below critical now: close it as metabolism would.
            if body.critical[need.index()].take().is_some() {
                ev.emit(Some(agent), EventKind::NeedRelieved { need }, None);
            }
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
        }
        WorldCommand::InfectAgent { agent, disease } => {
            let Some(health) = w.state.health.get(agent) else {
                return reject(ev, RejectReason::NoSuchAgent);
            };
            if let Err(reason) = infect_check(&w.env.config.catalog, health, disease) {
                return reject(ev, reason);
            }
            operator_infect(w, agent, disease, ev);
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
        }
        WorldCommand::HealAgent { agent } => {
            let Some(health) = w.state.health.get(agent) else {
                return reject(ev, RejectReason::NoSuchAgent);
            };
            if !health.needs_healing() {
                return reject(ev, RejectReason::NotIll);
            }
            operator_heal(w, agent, ev);
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
        }
    }
}

/// Weather, temperature and light of the tick.
pub struct Climate;

impl RuleSystem for Climate {
    fn id(&self) -> &'static str {
        "genesis.climate"
    }
    fn version(&self) -> u32 {
        1
    }
    fn run(&self, w: &mut WorldMut<'_>, _ev: &mut Events<'_>) {
        *w.now = w.env.climate.now(&w.env.calendar, w.state.tick);
    }
}

/// Agent decisions: the first decision for an agent counts; unknown agents
/// are ignored; agents without a decision idle.
pub struct Actions;

impl RuleSystem for Actions {
    fn id(&self) -> &'static str {
        "genesis.actions"
    }
    fn version(&self) -> u32 {
        // 12: dug foods need a held stick for their full rate
        // (`food.dig_bare_permille`).
        // 11: handling acts are kept for watchers; practice narrows the
        // aiming error of a blow (`crate::act`).
        // 10: `Place` on a site; `Pick` takes placed pieces down, and what
        // rested on them falls (`crate::site`).
        // 9: `Cut` and `Break` (`crate::work`).
        // 8: `Strike` with a held piece; flakes fall to the ground.
        // 7: mating needs a body past puberty, conception follows the
        // ovarian cycle (`crate::endocrine`), suckling counts toward the
        // mother's prolactin (#66).
        // 6: `Pick` and `Drop` of pieces of matter; carrying a child needs
        // a free left hand.
        // 5: ground without an edge (no step beyond the coordinate limit);
        // heights in whole dm of any size; the drop of a step for the fall
        // rule; a record that outlives operator food starts its clock anew.
        // 4: a child in arms takes no food while its carrier is hungry.
        // 3: mating, nursing, feeding, carrying; steps of the young; no
        // food or water before the solid-food age; bites by the size gene.
        // 2: stumbles, drinking from the deepest water.
        12
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        let mut chosen: BTreeMap<EntityId, Action> = BTreeMap::new();
        for d in &w.inputs.decisions {
            chosen.entry(d.agent).or_insert(d.action);
        }
        let ids: Vec<EntityId> = w.state.body.ids().collect();
        let mut mates = Vec::new();
        let mut fed: BTreeMap<EntityId, (u16, u16)> = BTreeMap::new();
        for id in ids {
            let action = chosen.get(&id).copied().unwrap_or(Action::Idle);
            let act = act(w, id, action, &mut fed, ev);
            if matches!(action, Action::Mate(_)) && act.mating {
                mates.push(id);
            }
            w.scratch.acts.insert(id, act);
        }
        // A bite given counts as eaten by the child (poisonous food too).
        for (child, ate) in fed {
            if let Some(a) = w.scratch.acts.get_mut(&child) {
                a.ate = a.ate.or(Some(ate));
            }
        }
        reproduction::resolve_matings(w, &mates, ev);
        reproduction::follow_carriers(w.state);
    }
}

fn act(
    w: &mut WorldMut<'_>,
    id: EntityId,
    action: Action,
    fed: &mut BTreeMap<EntityId, (u16, u16)>,
    ev: &mut Events<'_>,
) -> Act {
    let t = w.state.tick;
    let mut done = Act::default();
    let Some(activity) = w.state.activity.get(id).copied() else { return done };
    let Some(pos) = w.state.pos.get(id).copied() else { return done };
    let phys = &w.env.config.physiology;
    let life = &w.env.config.catalog.life;
    let age = w.state.life.get(id).map_or(0, |l| l.age(t));
    let carried = w.state.reproduction.get(id).is_some_and(|r| r.carried_by.is_some());
    let solid = age >= u64::from(life.solid_food_days) * TICKS_PER_DAY;

    if let Activity::Asleep { since } = activity {
        if action != Action::Sleep {
            // Waking up takes the whole tick.
            w.state.activity.insert(id, Activity::Awake);
            ev.emit(Some(id), EventKind::WokeUp { slept_ticks: t - since }, None);
        }
        return done;
    }

    match action {
        Action::Idle => {}
        Action::Rest => done.rested = true,
        Action::Sleep => {
            w.state.activity.insert(id, Activity::Asleep { since: t });
            ev.emit(Some(id), EventKind::FellAsleep, None);
        }
        Action::Move(dir) => {
            let (dx, dy) = dir.delta();
            let to = Pos { x: pos.x + dx, y: pos.y + dy };
            // A carried child goes where it is carried.
            if carried || beyond(to.x, to.y) {
                return done;
            }
            let there = w.ground.patch(to);
            if !w.env.passable(w.now, &there) {
                return done;
            }
            // The young walk unsteadily (infants not at all); a carrier too.
            let mut step = u32::from(life.step_success(age));
            if w.state.reproduction.get(id).is_some_and(|r| r.carrying.is_some()) {
                step = step * u32::from(life.carry_step) / 1000;
            }
            if step < 1000 {
                let c = w.env.config;
                let mut rng = stream(c.seed, c.rng_salt, Subsystem::Growth, id.0, t);
                if below(&mut rng, 1000) >= step {
                    return done;
                }
            }
            let here = w.ground.patch(pos);
            let climb = (i64::from(there.elevation) - i64::from(here.elevation)).clamp(0, i64::from(u32::MAX)) as u32;
            let mut cost = phys.energy_per_step.saturating_add(climb.saturating_mul(phys.energy_per_dm_climb));
            if w.env.water_depth(w.now, &there) > 0 {
                cost = cost.saturating_add(phys.energy_per_wading_step);
            }
            let hunger = w.numbers.hunger_per_step;
            if let Some(body) = w.state.body.get_mut(id) {
                body.energy = body.energy.saturating_sub(cost);
                // Walking costs food (registry, `body.hunger_per_step`; 0 by default).
                if hunger > 0 {
                    body.hunger = body.hunger.saturating_add(hunger).min(NEED_MAX);
                }
            }
            // Illness and injuries make steps fail (the effort is spent).
            let stumble = w.state.health.get(id).map_or(0, |h| h.stumble(&w.env.config.catalog, phys, t));
            if stumble > 0 {
                let c = w.env.config;
                let mut rng = stream(c.seed, c.rng_salt, Subsystem::Injury, id.0 | (1 << 56), t);
                if chance(&mut rng, stumble) {
                    done.stumbled = true;
                    return done;
                }
            }
            w.state.pos.insert(id, to);
            done.moved = true;
            done.drop = step_drop(here.elevation, there.elevation, there.rugged);
        }
        Action::Eat if !solid || carrier_eats_first(w, id) => {}
        Action::Eat => done.ate = eat(w, id, id, pos, ev),
        Action::Drink if !solid => {}
        Action::Drink => {
            // The agent drinks from the deepest water within reach.
            let mut deepest: Option<(u8, Patch)> = None;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let patch = w.ground.patch(Pos { x: pos.x + dx, y: pos.y + dy });
                    if !w.env.drinkable(w.now, &patch) {
                        continue;
                    }
                    let depth = w.env.water_depth(w.now, &patch);
                    if deepest.is_none_or(|(d, _)| depth > d) {
                        deepest = Some((depth, patch));
                    }
                }
            }
            let here = w.ground.patch(pos);
            let snow = w.env.snow(w.now, &here);
            let relief = if let Some((_, patch)) = deepest {
                done.drank_stagnant = w.env.stagnant(w.now, &patch);
                phys.thirst_relief_per_tick
            } else if snow {
                done.chilled = true;
                phys.thirst_relief_per_tick * phys.snow_relief_permille / 1000
            } else {
                return done;
            };
            if let Some(body) = w.state.body.get_mut(id) {
                body.thirst = body.thirst.saturating_sub(relief);
            }
            ev.emit(Some(id), EventKind::Drank, None);
        }
        Action::Mate(partner) => {
            if reproduction::can_mate(w, id, partner)
                && let Some(r) = w.state.reproduction.get_mut(id)
            {
                // Kept while the partner may still answer within the window.
                if r.mate_intent.is_none_or(|(p, at)| p != partner || t >= at + u64::from(life.mate_window)) {
                    r.mate_intent = Some((partner, t));
                }
                done.mating = true;
            }
        }
        Action::Nurse(child) => {
            reproduction::nurse(w, id, child);
        }
        Action::Feed(child) => {
            if reproduction::can_feed(w, id, child)
                && let Some(ate) = eat(w, id, child, pos, ev)
            {
                fed.entry(child).or_insert(ate);
            }
        }
        Action::Carry(child) => {
            reproduction::carry(w, id, child);
        }
        Action::PutDown => {
            reproduction::put_down(w.state, id);
        }
        Action::Pick(target) => {
            pick(w, id, pos, target, ev);
        }
        Action::Drop(hand) => {
            drop_piece(w.state, id, hand, ev);
        }
        Action::Strike { hand, target, blow } => {
            strike(w, id, pos, hand, target, blow, ev);
        }
        Action::Cut { hand, target, at_permille } => {
            cut(w, id, pos, hand, target, at_permille, ev);
        }
        Action::Break(hand) => {
            break_stick(w, id, hand, ev);
        }
        Action::Place { hand, a, b } => {
            place(w.state, id, pos, hand, a, b, ev);
        }
    }
    done
}

fn other(hand: Hand) -> Hand {
    if hand == Hand::Left { Hand::Right } else { Hand::Left }
}

/// The piece in `hand` and the one it works on: the piece in the other
/// hand, or one lying on the agent's own patch.
fn tool_and_target(
    w: &WorldMut<'_>,
    id: EntityId,
    pos: Pos,
    hand: Hand,
    target: StrikeTarget,
) -> Option<(EntityId, EntityId)> {
    let hands = w.state.hands.get(id).copied()?;
    let tool = hands.get(hand)?;
    let piece = match target {
        StrikeTarget::OtherHand => hands.get(other(hand))?,
        StrikeTarget::Ground(piece) => {
            let on_ground = w.state.pieces.get(piece).is_some_and(|p| p.at == Where::Ground { x: pos.x, y: pos.y });
            if !on_ground {
                return None;
            }
            piece
        }
    };
    Some((tool, piece))
}

/// Puts a new piece on the ground of a patch.
fn lay(s: &mut WorldState, pos: Pos, mut piece: matter::Piece) -> EntityId {
    let pid = EntityId(s.next_entity);
    s.next_entity += 1;
    piece.at = Where::Ground { x: pos.x, y: pos.y };
    s.pieces.insert(pid, piece);
    let m = s.matter.entry((pos.x, pos.y)).or_default();
    m.pieces.push(pid);
    m.pieces.sort_unstable();
    pid
}

/// `Cut`: the sharpest edge of the piece in `hand` deepens a groove across
/// the target at `at_permille` of its length; when the groove is through,
/// the part beyond it falls to the ground (`crate::work`).
fn cut(
    w: &mut WorldMut<'_>,
    id: EntityId,
    pos: Pos,
    hand: Hand,
    target: StrikeTarget,
    at_permille: u16,
    ev: &mut Events<'_>,
) {
    let t = w.state.tick;
    let Some((tool, piece)) = tool_and_target(w, id, pos, hand, target) else { return };
    let cfg = w.env.config;
    let n = w.numbers.work;
    let (Some(tp), Some(target_p)) = (w.state.pieces.get(tool), w.state.pieces.get(piece)) else { return };
    let Some(edge) = work::sharpest(tp) else { return };
    let seen = Handling {
        tick: t,
        kind: ActKind::Cut,
        tool: tp.substance,
        target: target_p.substance,
        target_g: target_p.mass_g,
        epa_deg: 0,
        pd_dmm: 0,
        result: ActResult::Nothing,
    };
    let rate = if work::cuttable(&cfg.catalog.substances[usize::from(target_p.substance)]) {
        work::cut_rate_um(&edge, &n)
    } else {
        0
    };
    if rate == 0 {
        w.state.acts.insert(id, seen);
        return;
    }
    // Use blunts the edge now and then.
    let mut r = stream(cfg.seed, cfg.rng_salt, Subsystem::Work, id.0, t);
    if chance(&mut r, n.wear_permille)
        && let Some(tp) = w.state.pieces.get_mut(tool)
        && let Some(e) = tp.edges.iter_mut().find(|e| **e == edge)
    {
        e.radius_um = e.radius_um.saturating_add(1);
    }
    let Some(target_p) = w.state.pieces.get_mut(piece) else { return };
    target_p.groove_um = target_p.groove_um.saturating_add(rate);
    if target_p.groove_um < work::through_um(target_p) {
        w.state.acts.insert(id, Handling { result: ActResult::Grooved, ..seen });
        return;
    }
    let (kept, off) = work::split(target_p, u32::from(at_permille));
    *target_p = kept;
    w.state.acts.insert(id, Handling { result: ActResult::CutThrough, ..seen });
    let part = lay(w.state, pos, off);
    ev.emit(Some(id), EventKind::CutThrough { tool, target: piece, part }, None);
}

/// `Break`: both hands bend the stick in `hand` over the knee; if it
/// breaks, the other half goes into the other hand (`crate::work`).
fn break_stick(w: &mut WorldMut<'_>, id: EntityId, hand: Hand, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let Some(hands) = w.state.hands.get(id).copied() else { return };
    let Some(piece) = hands.get(hand) else { return };
    let carrying = w.state.reproduction.get(id).is_some_and(|r| r.carrying.is_some());
    if hands.get(other(hand)).is_some() || (carrying && other(hand) == Hand::Left) {
        return;
    }
    let cfg = w.env.config;
    let n = w.numbers.work;
    let size = w.state.life.get(id).map_or(1000, |l| cfg.catalog.life.size(l.age(t)));
    let force = (u64::from(n.break_force_n) * u64::from(size) / 1000) as u32;
    let Some(p) = w.state.pieces.get(piece) else { return };
    let seen = Handling {
        tick: t,
        kind: ActKind::Break,
        tool: p.substance,
        target: p.substance,
        target_g: p.mass_g,
        epa_deg: 0,
        pd_dmm: 0,
        result: ActResult::Nothing,
    };
    if work::bend(p, &cfg.catalog.substances, force, n.break_span_mm) != work::Bend::Breaks {
        w.state.acts.insert(id, seen);
        return;
    }
    w.state.acts.insert(id, Handling { result: ActResult::Broke, ..seen });
    let (kept, half) = work::split(p, 500);
    w.state.pieces.insert(piece, kept);
    let pid = EntityId(w.state.next_entity);
    w.state.next_entity += 1;
    w.state.pieces.insert(pid, half);
    hold(w.state, id, other(hand), pid);
    ev.emit(Some(id), EventKind::Broke { piece, part: pid }, None);
}

/// The placed pieces of a patch as the site sees them.
pub(crate) fn placed_on(s: &WorldState, key: (i32, i32)) -> Vec<site::Placed> {
    let Some(m) = s.matter.get(&key) else { return Vec::new() };
    m.placed
        .iter()
        .filter_map(|id| {
            let p = s.pieces.get(*id)?;
            match p.at {
                Where::Placed { a, b, .. } => Some(site::Placed::of(*id, p, a, b)),
                _ => None,
            }
        })
        .collect()
}

/// Placed pieces of the patch that lost their support fall to its ground.
fn settle(s: &mut WorldState, pos: Pos, ev: &mut Events<'_>) {
    let key = (pos.x, pos.y);
    for piece in site::unsupported(&placed_on(s, key)) {
        if let Some(p) = s.pieces.get_mut(piece) {
            p.at = Where::Ground { x: pos.x, y: pos.y };
        }
        let m = s.matter.entry(key).or_default();
        m.placed.retain(|q| *q != piece);
        m.pieces.push(piece);
        m.pieces.sort_unstable();
        ev.emit(None, EventKind::Fell { piece }, None);
    }
}

/// `Place`: the piece in `hand` goes onto the site lattice of the patch
/// from spot `a` to spot `b`, if it fits the segment; it stays if both
/// ends rest on something, or falls to the ground.
fn place(s: &mut WorldState, id: EntityId, pos: Pos, hand: Hand, a: site::Spot, b: site::Spot, ev: &mut Events<'_>) {
    let Some(mut hands) = s.hands.get(id).copied() else { return };
    let Some(piece) = hands.get(hand) else { return };
    if !s.pieces.get(piece).is_some_and(|p| site::fits(p, a, b)) {
        return;
    }
    let (substance, mass_g) = s.pieces.get(piece).map_or((act::NONE, 0), |p| (p.substance, p.mass_g));
    hands.set(hand, None);
    if hands.is_empty() {
        s.hands.remove(id);
    } else {
        s.hands.insert(id, hands);
    }
    let key = (pos.x, pos.y);
    if let Some(p) = s.pieces.get_mut(piece) {
        p.at = Where::Placed { x: pos.x, y: pos.y, a, b };
    }
    let m = s.matter.entry(key).or_default();
    m.placed.push(piece);
    m.placed.sort_unstable();
    let falls = site::unsupported(&placed_on(s, key));
    let stayed = !falls.contains(&piece);
    if !stayed {
        if let Some(p) = s.pieces.get_mut(piece) {
            p.at = Where::Ground { x: pos.x, y: pos.y };
        }
        let m = s.matter.entry(key).or_default();
        m.placed.retain(|q| *q != piece);
        m.pieces.push(piece);
        m.pieces.sort_unstable();
    }
    let result = if stayed { ActResult::Stayed } else { ActResult::Fell };
    let tick = s.tick;
    s.acts.insert(
        id,
        Handling {
            tick,
            kind: ActKind::Place,
            tool: substance,
            target: act::NONE,
            target_g: mass_g,
            epa_deg: 0,
            pd_dmm: 0,
            result,
        },
    );
    ev.emit(Some(id), EventKind::Placed { piece, stayed }, None);
}

/// `Strike`: the piece in `hand` hits a piece held in the other hand or
/// lying on one's patch. Where the blow lands is drawn around the aim
/// (`knap::landed`); what happens follows from the matter (`knap::strike`).
/// A flake falls to the ground of the patch.
fn strike(
    w: &mut WorldMut<'_>,
    id: EntityId,
    pos: Pos,
    hand: Hand,
    target: StrikeTarget,
    blow: Blow,
    ev: &mut Events<'_>,
) {
    let t = w.state.tick;
    let Some(hands) = w.state.hands.get(id).copied() else { return };
    let Some(hammer) = hands.get(hand) else { return };
    let core_id = match target {
        StrikeTarget::OtherHand => {
            let other = if hand == Hand::Left { Hand::Right } else { Hand::Left };
            let Some(c) = hands.get(other) else { return };
            c
        }
        StrikeTarget::Ground(piece) => {
            let on_ground = w.state.pieces.get(piece).is_some_and(|p| p.at == Where::Ground { x: pos.x, y: pos.y });
            if !on_ground {
                return;
            }
            piece
        }
    };
    let (Some(h), Some(c)) = (w.state.pieces.get(hammer), w.state.pieces.get(core_id)) else { return };
    let cfg = w.env.config;
    let size = w.state.life.get(id).map_or(1000, |l| cfg.catalog.life.size(l.age(t)));
    // Practice narrows the aiming error (`crate::act`).
    let blows = w.state.blows.get(id).copied().unwrap_or(0);
    let mut n = w.numbers.knap;
    n.error_deg = act::practised(n.error_deg, blows, &w.numbers.act);
    n.error_pd_permille = act::practised(n.error_pd_permille, blows, &w.numbers.act);
    let speed =
        (u64::from(n.swing_mm_s) * u64::from(blow.force_permille.min(1000)) / 1000 * u64::from(size) / 1000) as u32;
    let mut r = stream(cfg.seed, cfg.rng_salt, Subsystem::Knap, id.0, t);
    let (epa, pd_um) = knap::landed(&blow, &n, &mut r);
    let (tool, target, target_g) = (h.substance, c.substance, c.mass_g);
    let outcome = knap::strike(h, c, &cfg.catalog.substances, epa, pd_um, speed, &n, &mut r);
    let flake = if let knap::Outcome::Flake { flake, core, .. } = outcome {
        let fid = EntityId(w.state.next_entity);
        w.state.next_entity += 1;
        let mut flake = flake;
        flake.at = Where::Ground { x: pos.x, y: pos.y };
        w.state.pieces.insert(fid, flake);
        w.state.pieces.insert(core_id, core);
        let m = w.state.matter.entry((pos.x, pos.y)).or_default();
        m.pieces.push(fid);
        m.pieces.sort_unstable();
        Some(fid)
    } else {
        None
    };
    w.state.blows.insert(id, blows.saturating_add(1));
    let result = if flake.is_some() { ActResult::Flake } else { ActResult::Nothing };
    let epa_deg = epa.min(180) as u8;
    let pd_dmm = (pd_um / 100).min(u64::from(u16::MAX)) as u16;
    w.state
        .acts
        .insert(id, Handling { tick: t, kind: ActKind::Strike, tool, target, target_g, epa_deg, pd_dmm, result });
    ev.emit(Some(id), EventKind::Struck { hammer, target: core_id, flake }, None);
}

/// The free hand a piece goes into: the right first; the left is taken by
/// a child in arms.
fn free_hand(s: &WorldState, id: EntityId) -> Option<Hand> {
    let hands = s.hands.get(id).copied().unwrap_or_default();
    let carrying = s.reproduction.get(id).is_some_and(|r| r.carrying.is_some());
    [Hand::Right, Hand::Left].into_iter().find(|h| hands.get(*h).is_none() && !(carrying && *h == Hand::Left))
}

fn hold(s: &mut WorldState, id: EntityId, hand: Hand, piece: EntityId) {
    let mut hands = s.hands.get(id).copied().unwrap_or_default();
    hands.set(hand, Some(piece));
    s.hands.insert(id, hands);
    if let Some(p) = s.pieces.get_mut(piece) {
        p.at = Where::Held { agent: id, hand };
    }
}

/// `Pick`: a piece on one's own patch, or the next one of a stock there,
/// into a free hand, if the hand can hold its weight.
fn pick(w: &mut WorldMut<'_>, id: EntityId, pos: Pos, target: PickTarget, ev: &mut Events<'_>) {
    let Some(hand) = free_hand(w.state, id) else { return };
    let t = w.state.tick;
    let size = w.state.life.get(id).map_or(1000, |l| w.env.config.catalog.life.size(l.age(t)));
    let max_g = u64::from(w.numbers.hand_max_g) * u64::from(size) / 1000;
    let key = (pos.x, pos.y);
    match target {
        PickTarget::Piece(piece) => {
            let Some(p) = w.state.pieces.get(piece) else { return };
            let placed = matches!(p.at, Where::Placed { x, y, .. } if (x, y) == key);
            if (p.at != (Where::Ground { x: pos.x, y: pos.y }) && !placed) || u64::from(p.mass_g) > max_g {
                return;
            }
            if let Some(m) = w.state.matter.get_mut(&key) {
                m.pieces.retain(|q| *q != piece);
                m.placed.retain(|q| *q != piece);
            }
            hold(w.state, id, hand, piece);
            ev.emit(Some(id), EventKind::Picked { piece, stock: None }, None);
            if placed {
                // What rested on it may fall now.
                settle(w.state, pos, ev);
            }
            if w.state.matter.get(&key).is_some_and(|m| m.is_empty()) {
                w.state.matter.remove(&key);
            }
        }
        PickTarget::Stock(stock) => {
            let catalog = &w.env.config.catalog;
            let Some(st) = catalog.stocks.get(usize::from(stock)) else { return };
            let patch = w.ground.patch(pos);
            if !matter::stocks_of(&patch, catalog).contains(&stock) {
                return;
            }
            let m = w.state.matter.get(&key);
            if matter::left_in(st, stock, m) == 0 {
                return;
            }
            let n = m.map_or(0, |m| m.taken(stock));
            let (seed, salt) = (w.env.config.seed, w.env.config.rng_salt);
            let piece = matter::stock_piece(seed, salt, &catalog.substances, stock, st, key, n);
            // The patch is searched either way; a piece too heavy for the
            // hand stays where it lies.
            let heavy = u64::from(piece.mass_g) > max_g;
            let pid = EntityId(w.state.next_entity);
            w.state.next_entity += 1;
            let m = w.state.matter.entry(key).or_default();
            m.take(stock);
            w.state.pieces.insert(pid, piece);
            if heavy {
                let m = w.state.matter.entry(key).or_default();
                m.pieces.push(pid);
                m.pieces.sort_unstable();
                return;
            }
            hold(w.state, id, hand, pid);
            ev.emit(Some(id), EventKind::Picked { piece: pid, stock: Some(stock) }, None);
        }
    }
}

/// `Drop`: the piece in `hand` falls onto the holder's patch.
pub(crate) fn drop_piece(s: &mut WorldState, id: EntityId, hand: Hand, ev: &mut Events<'_>) {
    let Some(mut hands) = s.hands.get(id).copied() else { return };
    let Some(piece) = hands.get(hand) else { return };
    let Some(pos) = s.pos.get(id).copied() else { return };
    hands.set(hand, None);
    if hands.is_empty() {
        s.hands.remove(id);
    } else {
        s.hands.insert(id, hands);
    }
    if let Some(p) = s.pieces.get_mut(piece) {
        p.at = Where::Ground { x: pos.x, y: pos.y };
    }
    let m = s.matter.entry((pos.x, pos.y)).or_default();
    m.pieces.push(piece);
    m.pieces.sort_unstable();
    ev.emit(Some(id), EventKind::Dropped { piece }, None);
}

/// A child in arms eats from the patch only once its carrier is not hungry:
/// the carrier eats first.
fn carrier_eats_first(w: &WorldMut<'_>, id: EntityId) -> bool {
    let carrier = w.state.reproduction.get(id).and_then(|r| r.carried_by);
    let hunger = carrier.and_then(|c| w.state.body.get(c)).map_or(0, |b| b.hunger);
    hunger >= w.env.config.catalog.life.carrier_first
}

/// Takes one bite at `pos` for `eater` (the agent itself, or a child it
/// feeds): operator food first, then the plant of the cell. Returns the
/// plant species and units eaten (none for operator food). The draw of
/// digging by hand is the taker's.
/// Whether `id` holds a digging stick (`work::digging_stick`).
fn holds_digging_stick(s: &WorldState, substances: &[crate::matter::Substance], id: EntityId, min_mm: u32) -> bool {
    let hands = s.hands.get(id).copied().unwrap_or_default();
    Hand::BOTH
        .into_iter()
        .filter_map(|h| hands.get(h))
        .filter_map(|p| s.pieces.get(p))
        .any(|p| work::digging_stick(p, substances, min_mm))
}

fn eat(w: &mut WorldMut<'_>, id: EntityId, eater: EntityId, pos: Pos, ev: &mut Events<'_>) -> Option<(u16, u16)> {
    let t = w.state.tick;
    let patch = w.ground.patch(pos);
    let mut rec = record(w.state, pos);
    let catalog = &w.env.config.catalog;
    let (units, hunger, thirst, slot) = if rec.extra > 0 {
        rec.extra -= 1;
        // The hourly clean-up leaves a record alone while operator food
        // lies on it. A record that outlives the food starts its clock
        // now, so that «every hour end since `since`» is exactly the hours
        // at which the clean-up could have acted: a regrowing stock is
        // re-based to what it is now, a crop keeps the amount taken.
        if rec.extra == 0
            && let Some(e) = rec.eaten
        {
            let regrowing = matches!(catalog.plant(patch.species).map(|p| &p.growth), Some(Growth::Vegetative(_)));
            let units = match regrowing {
                true => w.env.plant_units_given(Some(e), w.state.regrowth_percent, w.now, &patch),
                false => e.units,
            };
            rec.eaten = Some(Eaten { units, since: t, season: e.season });
        }
        set_record(w, pos, rec);
        (1, w.env.config.physiology.hunger_relief_per_unit, 0, catalog.plants.len())
    } else {
        let sp = patch.species;
        let species = catalog.plant(sp)?;
        let available = w.env.plant_units_given(rec.eaten, w.state.regrowth_percent, w.now, &patch);
        if available == 0 {
            return None;
        }
        let food = species.food;
        // The species' chance, ‰, times the registry factor (1000 by default).
        let stick = food.dug && holds_digging_stick(w.state, &catalog.substances, id, w.numbers.dig_stick_min_mm);
        let gather = work::gather_permille(&food, w.numbers.gather_permille, w.numbers.dig_bare_permille, stick);
        if gather < 1000 {
            let c = w.env.config;
            let mut rng = stream(c.seed, c.rng_salt, Subsystem::Physiology, id.0, t);
            if !chance(&mut rng, gather) {
                return None;
            }
        }
        let n = food.units_per_eat.min(available);
        rec.eaten = match &species.growth {
            Growth::Fruiting(_) => {
                let season = season_today(w, sp);
                let before = rec.eaten.filter(|e| e.season == season).map_or(0, |e| e.units);
                Some(Eaten { units: before.saturating_add(n), since: t, season })
            }
            _ => Some(Eaten { units: available - n, since: t, season: 0 }),
        };
        set_record(w, pos, rec);
        (n, food.hunger_relief, food.thirst_relief, usize::from(sp))
    };
    // A bigger body (size gene) takes more from a bite.
    let lh = &catalog.life;
    let size = w.state.life.get(eater).map_or(0, |l| l.genome.effect(lh, GeneEffect::Size));
    let scale = |v: u32| (u64::from(v) * (1000 + size).max(0) as u64 / 1000) as u32;
    if let Some(body) = w.state.body.get_mut(eater) {
        body.hunger = body.hunger.saturating_sub(scale(hunger).saturating_mul(u32::from(units)));
        body.thirst = body.thirst.saturating_sub(scale(thirst).saturating_mul(u32::from(units)));
    }
    if let Some(c) = w.state.eaten.get_mut(slot) {
        *c += u64::from(units);
    }
    let species = if slot < catalog.plants.len() { slot as u16 } else { crate::NO_SPECIES };
    if eater != id
        && let Some(r) = w.state.reproduction.get_mut(eater)
    {
        r.fed = Some((t, id, species));
    }
    ev.emit(Some(eater), EventKind::Ate { units }, None);
    (slot < catalog.plants.len()).then_some((slot as u16, units))
}

/// Body heat: what the skin feels, shivering and sweating, and the core
/// temperature when they are not enough.
pub struct Thermo;

impl RuleSystem for Thermo {
    fn id(&self) -> &'static str {
        "genesis.thermo"
    }
    fn version(&self) -> u32 {
        // 5: shelter: rain, wind and wetting scaled by the roof and wall
        // cover of a site for those who rest or sleep in it (`crate::site`).
        // 4: the body notes whether it moved (sight sees motion).
        // 3: the cold tolerance gene shifts the comfort band.
        // 2: the fever set point.
        5
    }
    fn run(&self, w: &mut WorldMut<'_>, _ev: &mut Events<'_>) {
        let phys = &w.env.config.physiology;
        let now = *w.now;
        // Agents per cell, for huddling.
        let mut per_cell: BTreeMap<(i32, i32), i16> = BTreeMap::new();
        for (_, p) in w.state.pos.iter() {
            *per_cell.entry((p.x, p.y)).or_default() += 1;
        }
        let ids: Vec<EntityId> = w.state.body.ids().collect();
        // Sites with room left, by patch: those who rest or sleep there
        // take the places in id order.
        let mut sites: BTreeMap<(i32, i32), (site::Cover, u32)> = BTreeMap::new();
        for (key, m) in &w.state.matter {
            if !m.placed.is_empty() {
                let c = site::cover(&placed_on(w.state, *key));
                if c.sleepers > 0 {
                    sites.insert(*key, (c, c.sleepers));
                }
            }
        }
        for id in ids {
            let Some(pos) = w.state.pos.get(id).copied() else { continue };
            let act = w.scratch.act(id);
            let lying = act.rested || matches!(w.state.activity.get(id), Some(Activity::Asleep { .. }));
            let mut sheltered = site::Cover::default();
            if lying
                && let Some((c, left)) = sites.get_mut(&(pos.x, pos.y))
                && *left > 0
            {
                *left -= 1;
                sheltered = *c;
            }
            let open_sky = 1000 - sheltered.roof_permille.min(1000) as i32;
            let open_wind = 1000 - sheltered.wall_permille.min(1000) as i32;
            let here = w.ground.patch(pos);
            let air = w.env.air_at(&now, &here);
            let mut neighbours = -1; // not oneself
            let near = w.numbers.near_radius;
            for dy in -near..=near {
                for dx in -near..=near {
                    neighbours += per_cell.get(&(pos.x + dx, pos.y + dy)).copied().unwrap_or(0);
                }
            }
            let wading = w.env.water_depth(&now, &here) > 0;
            let shade = w.env.shade(&here);
            // A fever raises the set point the core returns to.
            let fever = w.state.health.get(id).map_or(0, |h| h.fever(&w.env.config.catalog));
            let lh = &w.env.config.catalog.life;
            let tolerance = w.state.life.get(id).map_or(0, |l| l.genome.effect(lh, GeneEffect::ColdTolerance));
            let Some(body) = w.state.body.get_mut(id) else { continue };

            let mut felt = air;
            if wading {
                felt -= i32::from(phys.felt_wading);
            }
            if now.raining {
                // Rain through the roof, or what one is still wet from.
                felt -= i32::from(phys.felt_rain) * open_sky.max(i32::from(body.wet)) / 1000;
            } else if !wading {
                felt -= i32::from(phys.felt_rain) * i32::from(body.wet) / 1000;
            }
            if now.storm {
                felt -= i32::from(phys.felt_wind) * open_wind / 1000;
            }
            if shade > 0 && now.light >= SHADE_LIGHT && air >= SHADE_AIR {
                felt -= i32::from(shade);
            }
            felt += i32::from((neighbours.max(0) * phys.felt_per_neighbour).min(phys.felt_huddle_max));
            if act.moved {
                felt += i32::from(phys.felt_moving);
            }
            body.moved = act.moved;
            if act.chilled {
                felt -= i32::from(phys.felt_snow_chill);
            }
            body.felt = felt.clamp(-1000, 1000) as i16;
            let dried = body.wet.saturating_sub(phys.dry_per_tick + (air.max(0) / 30) as u16);
            body.wet = if wading {
                1000
            } else if now.raining {
                dried.max(open_sky as u16)
            } else {
                dried
            };

            let critical = phys.critical_level;
            let (low, high) = (i32::from(phys.comfort_low) - tolerance, i32::from(phys.comfort_high) - tolerance);
            // Cold or heat beyond what shivering or sweat covers moves the
            // core (at least 1 m°C a tick); otherwise it returns to normal
            // (raised by a fever).
            let mut drift = None;
            if felt < low {
                let cold = (low - felt) as u32;
                body.hunger = (body.hunger + cold * phys.hunger_per_cold).min(NEED_MAX);
                let cover = if body.hunger < critical { phys.cold_cover } else { phys.cold_cover / 3 };
                let cover = u32::from(cover);
                if cold > cover {
                    drift = Some(-(((cold - cover) * phys.core_cool_per_degree / 10).max(1) as i32));
                }
            } else if felt > high {
                let heat = (felt - high) as u32;
                body.thirst = (body.thirst + heat * phys.thirst_per_heat).min(NEED_MAX);
                let cover = if body.thirst < critical { phys.heat_cover } else { phys.heat_cover / 4 };
                let cover = u32::from(cover);
                if heat > cover {
                    drift = Some(((heat - cover) * phys.core_heat_per_degree / 10).max(1) as i32);
                }
            }
            let drift = drift.unwrap_or_else(|| {
                let back = phys.core_recover as i32;
                (CORE_NORMAL + fever - body.core).clamp(-back, back)
            });
            body.core = (body.core + drift).clamp(20_000, 45_000);
        }
    }
}

/// Hunger, thirst, energy and health; critical needs; deaths.
pub struct Metabolism;

impl RuleSystem for Metabolism {
    fn id(&self) -> &'static str {
        "genesis.metabolism"
    }
    fn version(&self) -> u32 {
        // 5: a woman's food and water needs are smaller than a man's.
        // 4: lactation costs by the milk share of the children she nurses.
        // 3: needs and energy use scaled by body size, the metabolism gene,
        // pregnancy and lactation (less as the mother starves); health
        // recovers up to the body's maximum.
        // 2: no healing while ill or bleeding.
        5
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        let ids: Vec<EntityId> = w.state.body.ids().collect();
        for id in ids {
            metabolize(w, id, ev);
        }
    }
}

/// Milk for at most this many whole feeds at once, ‰ (twins).
const MILK_MAX: u64 = 2000;

/// How fast a body uses food, water and energy, ‰ of an average adult's:
/// (hunger and thirst, energy). Body size, sex (food and water), the
/// metabolism gene, pregnancy (by trimester) and lactation change it.
pub fn need_scale(w: &WorldMut<'_>, id: EntityId) -> (u64, u64) {
    let t = w.state.tick;
    let lh = &w.env.config.catalog.life;
    let Some(l) = w.state.life.get(id) else { return (1000, 1000) };
    let size = u64::from(lh.size(l.age(t)));
    let sex = u64::from(lh.sex_needs(l.sex, l.age(t)));
    let metabolism = (1000 + i64::from(l.genome.effect(lh, GeneEffect::Metabolism))).max(0) as u64;
    let r = w.state.reproduction.get(id);
    let mut extra = r.and_then(|r| r.pregnancy.as_ref()).map_or(0, |p| u64::from(lh.pregnancy_extra(p.day(t))));
    let lactating = r.is_some_and(Reproduction::is_lactating);
    let energy = size * (1000 + extra) / 1000;
    // A starving body spares itself: the extra needs of pregnancy and milk
    // fall as the mother starves.
    let spare = w.state.body.get(id).map_or(1000, |b| u64::from(lh.extra_kept(b.hunger)));
    extra = extra * spare / 1000;
    if lactating {
        // Milk costs what it feeds: the more of the children's food it is
        // (young ones, twins), the more it takes from her.
        let milk = r.map_or(0, |r| {
            r.nursing.iter().filter_map(|c| w.state.life.get(*c)).map(|l| u64::from(lh.milk_share(l.age(t)))).sum()
        });
        extra += u64::from(lh.lactation_needs) * milk.min(MILK_MAX) / 1000 * spare / 1000;
    }
    (size * sex / 1000 * metabolism / 1000 * (1000 + extra) / 1000, energy)
}

fn metabolize(w: &mut WorldMut<'_>, id: EntityId, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let phys = &w.env.config.physiology;
    let asleep = is_asleep(w.state, id);
    let rested = w.scratch.act(id).rested;
    // A sick body, or one with a bleeding wound, does not heal by itself.
    let sick = w.state.health.get(id).is_some_and(|h| h.is_sick() || h.is_bleeding(t));
    let (needs, energy_use) = need_scale(w, id);
    let max = w.state.life.get(id).map_or(NEED_MAX, |l| reproduction::max_health(w.env.config, l, t));
    let Some(body) = w.state.body.get_mut(id) else { return };
    let scaled = |v: u32, by: u64| (u64::from(v) * by / 1000) as u32;

    body.hunger = (body.hunger + scaled(phys.hunger_per_tick, needs)).min(NEED_MAX);
    body.thirst = (body.thirst + scaled(phys.thirst_per_tick, needs)).min(NEED_MAX);
    if asleep {
        body.energy = (body.energy + phys.energy_asleep_per_tick).min(NEED_MAX);
    } else if rested {
        body.energy = body.energy.saturating_sub(scaled(phys.energy_rest_per_tick, energy_use));
    } else {
        body.energy = body.energy.saturating_sub(scaled(phys.energy_awake_per_tick, energy_use));
    }

    let collapsed = !asleep && body.energy == 0;

    for need in Need::ALL {
        let level = body.level(need);
        let slot = &mut body.critical[need.index()];
        if level >= phys.critical_level && slot.is_none() {
            *slot = Some(ev.emit(Some(id), EventKind::NeedCritical { need }, None));
        } else if level + RELIEF_MARGIN < phys.critical_level
            && let Some(cause) = slot.take()
        {
            ev.emit(Some(id), EventKind::NeedRelieved { need }, Some(cause));
        }
    }

    // Health: each need at its limit hurts; the worst one is the cause.
    let mut loss = 0u32;
    let mut worst: Option<(u32, DeathCause, Need)> = None;
    let mut harm = |amount: u32, cause: DeathCause, need: Need| {
        loss = loss.saturating_add(amount);
        if worst.is_none_or(|(a, _, _)| amount > a) {
            worst = Some((amount, cause, need));
        }
    };
    if body.hunger == NEED_MAX {
        harm(phys.health_loss_starving, DeathCause::Starvation, Need::Hunger);
    }
    if body.thirst == NEED_MAX {
        harm(phys.health_loss_parched, DeathCause::Dehydration, Need::Thirst);
    }
    if body.energy == 0 {
        harm(phys.health_loss_exhausted, DeathCause::Exhaustion, Need::Energy);
    }
    if body.core < phys.hypothermia {
        let below = ((phys.hypothermia - body.core) / 100) as u32 + 1;
        let amount = if body.core <= phys.hypothermia_death { u32::MAX } else { below * phys.health_loss_per_cold };
        harm(amount, DeathCause::Hypothermia, Need::Cold);
    }
    if body.core > phys.heatstroke {
        let above = ((body.core - phys.heatstroke) / 100) as u32 + 1;
        let amount = if body.core >= phys.heatstroke_death { u32::MAX } else { above * phys.health_loss_per_heat };
        harm(amount, DeathCause::Heatstroke, Need::Heat);
    }
    if loss > 0 {
        body.health = body.health.saturating_sub(loss);
    } else if !sick && body.critical.iter().all(Option::is_none) && body.health < max {
        body.health = (body.health + phys.health_regen).min(max);
    }

    let need_harm = worst.map(|(amount, cause, need)| Harm {
        amount: u64::from(amount),
        cause,
        event: body.critical[need.index()],
    });
    if body.health == 0 {
        // The largest harm of the tick is the cause: an illness or the
        // injury only if it hurt more than the worst need.
        let need = need_harm.expect("health only drops through harm");
        let c = w.env.config;
        let ill = w.state.health.get(id).and_then(|h| crate::health::harm(h, &c.catalog, &c.physiology, t).1);
        let cause = ill.filter(|i| i.amount > need.amount).unwrap_or(need);
        kill(w, id, cause.cause, cause.event, ev);
        return;
    }
    if let Some(need) = need_harm {
        w.scratch.need_harm.insert(id, need);
    }
    if collapsed {
        w.state.activity.insert(id, Activity::Asleep { since: t });
        let cause = w.state.body.get(id).and_then(|b| b.critical[Need::Energy.index()]);
        ev.emit(Some(id), EventKind::Collapsed, cause);
    }
}

/// Works the active set out again from the positions: the chunks that
/// touch the box of the active radius around a living agent, asleep or
/// awake. A pure function of the positions: no memory, no hysteresis (the
/// cache has those). The set is rebuilt only when the chunk box of some
/// agent changed; chunks that became active are noted for the settle.
pub(crate) fn refresh_active(state: &WorldState, scratch: &mut Scratch, ground: &mut Ground<'_>) {
    let r = scratch.tuning.active_radius;
    let mut boxes = std::mem::take(&mut scratch.boxes_next);
    boxes.clear();
    boxes.extend(state.pos.iter().map(|(_, p)| {
        [
            (p.x - r).div_euclid(CHUNK),
            (p.x + r).div_euclid(CHUNK),
            (p.y - r).div_euclid(CHUNK),
            (p.y + r).div_euclid(CHUNK),
        ]
    }));
    if boxes == scratch.boxes {
        scratch.boxes_next = boxes;
        return;
    }
    let mut active = BTreeSet::new();
    for [cx0, cx1, cy0, cy1] in &boxes {
        for cy in *cy0..=*cy1 {
            for cx in *cx0..=*cx1 {
                active.insert(ChunkPos { cy, cx });
            }
        }
    }
    scratch.boxes_next = std::mem::replace(&mut scratch.boxes, boxes);
    if active != scratch.active {
        scratch.woke.extend(active.difference(&scratch.active).copied());
        ground.set_active(active.iter().copied());
        scratch.active = active;
    }
}

/// The clean-up of plant records that no longer differ from the untouched
/// plant (fully regrown stock, a crop of a season that is over), on ground
/// most of which sleeps:
/// - at every hour end, every active chunk that stores records is settled
///   through that hour end, as on a bounded map;
/// - a chunk that becomes active is settled through the last hour end
///   before anyone can read it;
/// - at every hour end the next [`SWEEP`] stored chunks after the cursor
///   `WorldState::sweep` (map order, wrapping) are settled too, so that
///   records nobody returns to do not stay for ever.
///
/// The food a rule reads is the same as if every chunk were visited every
/// hour (see [`crate::flora::Settle`]); which droppable records are still
/// in store is a function of positions, commands and the cursor.
pub struct Flora;

impl RuleSystem for Flora {
    fn id(&self) -> &'static str {
        "genesis.flora"
    }
    fn version(&self) -> u32 {
        // 2: records per chunk; sleeping chunks are caught up on waking
        // and by the sweep.
        2
    }
    fn run(&self, w: &mut WorldMut<'_>, _ev: &mut Events<'_>) {
        let t = w.state.tick;
        // Positions are final: the active set of the next tick.
        refresh_active(w.state, w.scratch, &mut w.ground);
        if is_segment_end(t) {
            let due: Vec<ChunkPos> =
                w.scratch.active.iter().filter(|pos| w.state.chunks.contains_key(pos)).copied().collect();
            for pos in due {
                settle_chunk(w, pos, t);
            }
            for _ in 0..w.scratch.tuning.sweep {
                let after = (Bound::Excluded(w.state.sweep), Bound::Unbounded);
                let next = w.state.chunks.range(after).next().or_else(|| w.state.chunks.iter().next());
                let Some(pos) = next.map(|(pos, _)| *pos) else { break };
                settle_chunk(w, pos, t);
                w.state.sweep = pos;
            }
        } else if !w.scratch.woke.is_empty()
            && let Some(upto) = hour_end_at_or_before(t)
        {
            let woke = std::mem::take(&mut w.scratch.woke);
            for pos in &woke {
                settle_chunk(w, *pos, upto);
            }
        }
    }
}

/// Blocks along one side of a chunk.
const BLOCKS: i32 = CHUNK / BLOCK;

/// Discovery: the blocks (8 × 8 patches) in the sight box of every awake
/// agent are added to the map of what has been seen. A chunk's first entry
/// keeps the tick and the lowest id among those who saw it then, and an
/// event tells the operator. This is operator knowledge: no rule and no
/// observation reads it.
///
/// Only agents whose position, sight or sleep changed since the last tick
/// are looked at: the others' boxes are in the map already.
pub(crate) fn discover(
    config: &WorldConfig,
    now: &Now,
    state: &mut WorldState,
    scratch: &mut Scratch,
    ev: &mut Events<'_>,
) {
    let t = ev.tick();
    let fresh = scratch.seen.len() != state.pos.len();
    if fresh {
        scratch.seen.clear();
    }
    let mut found: Vec<(ChunkPos, EntityId)> = Vec::new();
    for (i, (id, pos)) in state.pos.iter().enumerate() {
        let life = state.life.get(id).filter(|_| !is_asleep(state, id));
        let r = life.map_or(0, |l| sight_now(config, now, l, state.health.get(id)));
        let entry = (id, *pos, r);
        if fresh {
            scratch.seen.push(entry);
        } else if scratch.seen[i] == entry {
            continue;
        } else {
            scratch.seen[i] = entry;
        }
        if r == 0 {
            continue;
        }
        let (bx0, bx1) = ((pos.x - r).div_euclid(BLOCK), (pos.x + r).div_euclid(BLOCK));
        let (by0, by1) = ((pos.y - r).div_euclid(BLOCK), (pos.y + r).div_euclid(BLOCK));
        for cy in by0.div_euclid(BLOCKS)..=by1.div_euclid(BLOCKS) {
            for cx in bx0.div_euclid(BLOCKS)..=bx1.div_euclid(BLOCKS) {
                let mut blocks = [0u8; 8];
                for by in by0.max(cy * BLOCKS)..=by1.min(cy * BLOCKS + BLOCKS - 1) {
                    for bx in bx0.max(cx * BLOCKS)..=bx1.min(cx * BLOCKS + BLOCKS - 1) {
                        blocks[(by - cy * BLOCKS) as usize] |= 1 << (bx - cx * BLOCKS);
                    }
                }
                let chunk = ChunkPos { cy, cx };
                match state.discovered.entry(chunk) {
                    Entry::Vacant(v) => {
                        v.insert(Discovery { tick: t, by: id, blocks });
                        found.push((chunk, id));
                        scratch.dirty_seen.insert(chunk);
                    }
                    Entry::Occupied(mut o) => {
                        let known = &mut o.get_mut().blocks;
                        if known.iter().zip(&blocks).any(|(k, b)| k | b != *k) {
                            known.iter_mut().zip(&blocks).for_each(|(k, b)| *k |= b);
                            scratch.dirty_seen.insert(chunk);
                        }
                    }
                }
            }
        }
    }
    // Event ids are part of the state: new chunks in map order.
    found.sort_unstable();
    for (chunk, by) in found {
        ev.emit(Some(by), EventKind::ChunkDiscovered { cx: chunk.cx, cy: chunk.cy }, None);
    }
}

/// The census window follows the group: at the end of a day, if the
/// middle of the living (the lower median of x and of y) lies outside the
/// window, the window is put on the 2 × 2 chunks centred nearest to it.
fn move_census(state: &mut WorldState) {
    let n = state.pos.len();
    if n == 0 {
        return;
    }
    let (mut xs, mut ys): (Vec<i32>, Vec<i32>) = state.pos.iter().map(|(_, p)| (p.x, p.y)).unzip();
    xs.sort_unstable();
    ys.sort_unstable();
    let (mx, my) = (xs[(n - 1) / 2], ys[(n - 1) / 2]);
    let inside = |v: i32, chunk: i32| v >= chunk * CHUNK && v < (chunk + 2) * CHUNK;
    if !(inside(mx, state.census.cx) && inside(my, state.census.cy)) {
        let corner = |v: i32| (v + CHUNK / 2).div_euclid(CHUNK) - 1;
        state.census = ChunkPos { cy: corner(my), cx: corner(mx) };
    }
}

/// What follows from where the agents ended the tick: the map of what has
/// been seen, the census window of the daily statistics, and the cache of
/// generated ground.
pub struct Chunks;

impl RuleSystem for Chunks {
    fn id(&self) -> &'static str {
        "genesis.chunks"
    }
    fn version(&self) -> u32 {
        1
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        discover(w.env.config, w.now, w.state, w.scratch, ev);
        if w.env.calendar.is_day_end(w.state.tick) {
            move_census(w.state);
        }
        w.ground.trim();
    }
}
