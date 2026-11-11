//! Rule systems: one tick is a fixed, ordered list of systems, each with a
//! stable id and a version. The list and its order belong to the rules
//! version and are written into the world passport.
//!
//! A system touches only its own part of the state plus the documented
//! shared components (positions, bodies, activities, plant records).

use crate::catalog::Growth;
use crate::climate::Now;
use crate::env::{Env, SHADE_AIR, SHADE_LIGHT};
use crate::event::{DeathCause, Event, EventKind, Need, RejectReason};
use crate::flora::{Eaten, PlantRecord};
use crate::health::{Harm, Health, HealthRules, infect_check, operator_heal, operator_infect};
use crate::ids::{EntityId, EventId};
use crate::input::{Action, CommandEnvelope, TickInputs, WorldCommand};
use crate::lifecycle::{Lifecycle, draw_adult_age};
use crate::params::{CORE_NORMAL, NEED_MAX};
use crate::rng::{Subsystem, chance, stream};
use crate::time::{Tick, is_segment_end};
use crate::world::{
    Activity, Body, DeadAgent, Life, MAX_AGENTS, MAX_CELL_FOOD, MAX_FOOD_RADIUS, Pos, RELIEF_MARGIN, WorldState,
};
use std::collections::BTreeMap;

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
    /// How far the step went down, dm (0 for level or up).
    pub descent: u16,
    /// Species and units of a plant eaten in this tick.
    pub ate: Option<(u16, u16)>,
    /// Drank from stagnant water.
    pub drank_stagnant: bool,
    /// The step failed (illness or injury).
    pub stumbled: bool,
}

/// Per-tick working data shared by the systems; not part of the state.
#[derive(Clone, Debug, Default)]
pub struct Scratch {
    pub acts: BTreeMap<EntityId, Act>,
    /// The worst harm of a need at its limit in this tick, for the health
    /// system's choice of a cause of death.
    pub need_harm: BTreeMap<EntityId, Harm>,
    /// A plant record was set or dropped in this tick: the world hashes
    /// the records again (they are the largest part of the state).
    pub plants_changed: bool,
}

impl Scratch {
    pub(crate) fn clear(&mut self) {
        self.acts.clear();
        self.need_harm.clear();
        self.plants_changed = false;
    }

    fn act(&self, id: EntityId) -> Act {
        self.acts.get(&id).copied().unwrap_or_default()
    }
}

/// What a system sees: the fixed parts of the world, the weather of the
/// tick, the state, the inputs and the per-tick scratch.
pub struct WorldMut<'a> {
    pub env: Env<'a>,
    pub now: &'a mut Now,
    pub state: &'a mut WorldState,
    pub inputs: &'a TickInputs,
    pub scratch: &'a mut Scratch,
}

pub trait RuleSystem {
    /// Stable id, e.g. "genesis.climate". Part of the manifest.
    fn id(&self) -> &'static str;
    /// Bumped whenever the system's outcome for some tick changes.
    fn version(&self) -> u32;
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>);
}

/// The systems of these rules, in the order they run.
pub static SYSTEMS: [&(dyn RuleSystem + Sync); 8] =
    [&Commands, &Climate, &Actions, &Thermo, &Metabolism, &HealthRules, &Lifecycle, &Flora];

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
    let pos = s.pos.remove(id).unwrap_or(Pos { x: 0, y: 0 });
    let life = s.life.remove(id);
    s.body.remove(id);
    s.activity.remove(id);
    s.health.remove(id);
    let born = life.as_ref().map_or(0, |l| l.born);
    let age = life.map_or(0, |l| l.age(t));
    s.dead.push(DeadAgent { id, born, died: t, cause, pos, age });
    ev.emit(Some(id), EventKind::Died { cause, age_ticks: age }, cause_event);
}

/// A new adult agent with a healthy body.
pub(crate) fn add_agent(w: &mut WorldMut<'_>, pos: Pos, body: Body, ev: &mut Events<'_>) -> EntityId {
    let t = w.state.tick;
    let c = w.env.config;
    let id = EntityId(w.state.next_entity);
    w.state.next_entity += 1;
    let age_at_spawn = draw_adult_age(&c.physiology, c.seed, c.rng_salt, id, t);
    w.state.pos.insert(id, pos);
    w.state.body.insert(id, body);
    w.state.life.insert(id, Life { born: t, generation: 0, age_at_spawn });
    w.state.activity.insert(id, Activity::Awake);
    w.state.health.insert(id, Health::default());
    ev.emit(Some(id), EventKind::Spawned { x: pos.x, y: pos.y }, None);
    id
}

/// Operator commands, in the order they came.
pub struct Commands;

impl RuleSystem for Commands {
    fn id(&self) -> &'static str {
        "genesis.commands"
    }
    fn version(&self) -> u32 {
        // 2: infect_agent and heal_agent.
        2
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        for cmd in &w.inputs.commands {
            apply_command(w, cmd, ev);
        }
    }
}

/// Land cells within `radius` of `(x, y)` (a square), row by row.
fn land_around(w: &WorldMut<'_>, x: i32, y: i32, radius: u8) -> Vec<usize> {
    let r = i32::from(radius);
    let t = w.env.terrain;
    (y - r..=y + r)
        .flat_map(|cy| (x - r..=x + r).map(move |cx| (cx, cy)))
        .filter(|(cx, cy)| t.in_bounds(*cx, *cy) && w.env.water_depth(w.now, t.idx(*cx, *cy)) == 0)
        .map(|(cx, cy)| t.idx(cx, cy))
        .collect()
}

fn set_record(w: &mut WorldMut<'_>, idx: usize, record: PlantRecord) {
    if record == PlantRecord::default() {
        w.state.plants.remove(&(idx as u32));
    } else {
        w.state.plants.insert(idx as u32, record);
    }
    w.scratch.plants_changed = true;
}

fn record(state: &WorldState, idx: usize) -> PlantRecord {
    state.plants.get(&(idx as u32)).copied().unwrap_or_default()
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
    let terrain = w.env.terrain;
    match cmd.command {
        WorldCommand::AddFood { x, y, radius, units } => {
            if !terrain.in_bounds(x, y) {
                return reject(ev, RejectReason::OutOfBounds);
            }
            if radius > MAX_FOOD_RADIUS || units == 0 || units > MAX_CELL_FOOD {
                return reject(ev, RejectReason::OutOfRange);
            }
            let mut cells = 0;
            for idx in land_around(w, x, y, radius) {
                let plant = w.env.plant_units(w.state, w.now, idx);
                let mut rec = record(w.state, idx);
                let value = (plant.saturating_add(rec.extra)).saturating_add(units).min(MAX_CELL_FOOD);
                rec.extra = rec.extra.max(value.saturating_sub(plant));
                set_record(w, idx, rec);
                cells += 1;
            }
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells }, None);
        }
        WorldCommand::SetRegrowth { percent } => {
            if percent > 1000 {
                return reject(ev, RejectReason::OutOfRange);
            }
            // Freeze regrowth so far at the old rate, then switch rates.
            // Fruiting crops do not depend on the rate.
            let idxs: Vec<u32> = w.state.plants.keys().copied().collect();
            for idx in idxs {
                let idx = idx as usize;
                let sp = terrain.species_at(idx);
                let vegetative =
                    w.env.config.catalog.plant(sp).is_some_and(|p| matches!(p.growth, Growth::Vegetative(_)));
                let mut rec = record(w.state, idx);
                if vegetative && rec.eaten.is_some() {
                    let units = w.env.plant_units(w.state, w.now, idx);
                    rec.eaten = Some(Eaten { units, since: t, season: 0 });
                    set_record(w, idx, rec);
                }
            }
            w.state.regrowth_percent = percent;
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
        }
        WorldCommand::ClearFood { x, y, radius } => {
            if !terrain.in_bounds(x, y) {
                return reject(ev, RejectReason::OutOfBounds);
            }
            if radius > MAX_FOOD_RADIUS {
                return reject(ev, RejectReason::OutOfRange);
            }
            let mut cells = 0;
            // Plants regrow from nothing, as after eating; a crop is gone for the season.
            for idx in land_around(w, x, y, radius) {
                let sp = terrain.species_at(idx);
                let eaten = match w.env.config.catalog.plant(sp).map(|p| &p.growth) {
                    Some(Growth::Fruiting(_)) => Some(Eaten { units: u16::MAX, since: t, season: season_today(w, sp) }),
                    Some(Growth::Vegetative(_)) => Some(Eaten { units: 0, since: t, season: 0 }),
                    _ => None,
                };
                set_record(w, idx, PlantRecord { eaten, extra: 0 });
                cells += 1;
            }
            ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells }, None);
        }
        WorldCommand::SpawnAgent { x, y } => {
            if !terrain.in_bounds(x, y) {
                return reject(ev, RejectReason::OutOfBounds);
            }
            let idx = terrain.idx(x, y);
            if w.env.water_depth(w.now, idx) > 0 {
                return reject(ev, RejectReason::NotLand);
            }
            if w.state.body.len() >= MAX_AGENTS {
                return reject(ev, RejectReason::TooMany);
            }
            let felt = w.env.air_at(w.now, idx) as i16;
            add_agent(w, Pos { x, y }, Body::new(200_000, 200_000, 900_000, felt), ev);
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
        // 2: stumbles, drinking from the deepest water.
        2
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        let mut chosen: BTreeMap<EntityId, Action> = BTreeMap::new();
        for d in &w.inputs.decisions {
            chosen.entry(d.agent).or_insert(d.action);
        }
        let ids: Vec<EntityId> = w.state.body.ids().collect();
        for id in ids {
            let action = chosen.get(&id).copied().unwrap_or(Action::Idle);
            let act = act(w, id, action, ev);
            w.scratch.acts.insert(id, act);
        }
    }
}

fn act(w: &mut WorldMut<'_>, id: EntityId, action: Action, ev: &mut Events<'_>) -> Act {
    let t = w.state.tick;
    let mut done = Act::default();
    let Some(activity) = w.state.activity.get(id).copied() else { return done };
    let Some(pos) = w.state.pos.get(id).copied() else { return done };
    let phys = &w.env.config.physiology;
    let terrain = w.env.terrain;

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
            let (nx, ny) = (pos.x + dx, pos.y + dy);
            if !terrain.in_bounds(nx, ny) || !w.env.passable(w.now, terrain.idx(nx, ny)) {
                return done;
            }
            let climb = i32::from(terrain.elevation(nx, ny)) - i32::from(terrain.elevation(pos.x, pos.y));
            let mut cost = phys.energy_per_step + climb.max(0) as u32 * phys.energy_per_dm_climb;
            if w.env.water_depth(w.now, terrain.idx(nx, ny)) > 0 {
                cost += phys.energy_per_wading_step;
            }
            if let Some(body) = w.state.body.get_mut(id) {
                body.energy = body.energy.saturating_sub(cost);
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
            w.state.pos.insert(id, Pos { x: nx, y: ny });
            done.moved = true;
            done.descent = (-climb).clamp(0, i32::from(u16::MAX)) as u16;
        }
        Action::Eat => done.ate = eat(w, id, pos, ev),
        Action::Drink => {
            // The agent drinks from the deepest water within reach.
            let mut deepest: Option<(u8, usize)> = None;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (x, y) = (pos.x + dx, pos.y + dy);
                    if !terrain.in_bounds(x, y) || !w.env.drinkable(w.now, terrain.idx(x, y)) {
                        continue;
                    }
                    let idx = terrain.idx(x, y);
                    let depth = w.env.water_depth(w.now, idx);
                    if deepest.is_none_or(|(d, _)| depth > d) {
                        deepest = Some((depth, idx));
                    }
                }
            }
            let snow = w.env.snow(w.now, terrain.idx(pos.x, pos.y));
            let relief = if let Some((_, idx)) = deepest {
                done.drank_stagnant = w.env.stagnant(w.now, idx);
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
    }
    done
}

/// Eats one bite: operator food first, then the plant of the cell.
/// Returns the plant species and units eaten (none for operator food).
fn eat(w: &mut WorldMut<'_>, id: EntityId, pos: Pos, ev: &mut Events<'_>) -> Option<(u16, u16)> {
    let t = w.state.tick;
    let idx = w.env.terrain.idx(pos.x, pos.y);
    let mut rec = record(w.state, idx);
    let catalog = &w.env.config.catalog;
    let (units, hunger, thirst, slot) = if rec.extra > 0 {
        rec.extra -= 1;
        set_record(w, idx, rec);
        (1, w.env.config.physiology.hunger_relief_per_unit, 0, catalog.plants.len())
    } else {
        let sp = w.env.terrain.species_at(idx);
        let species = catalog.plant(sp)?;
        let available = w.env.plant_units(w.state, w.now, idx);
        if available == 0 {
            return None;
        }
        let food = species.food;
        if food.gather < 1000 {
            let c = w.env.config;
            let mut rng = stream(c.seed, c.rng_salt, Subsystem::Physiology, id.0, t);
            if !chance(&mut rng, u32::from(food.gather)) {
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
        set_record(w, idx, rec);
        (n, food.hunger_relief, food.thirst_relief, usize::from(sp))
    };
    if let Some(body) = w.state.body.get_mut(id) {
        body.hunger = body.hunger.saturating_sub(hunger.saturating_mul(u32::from(units)));
        body.thirst = body.thirst.saturating_sub(thirst.saturating_mul(u32::from(units)));
    }
    if let Some(c) = w.state.eaten.get_mut(slot) {
        *c += u64::from(units);
    }
    ev.emit(Some(id), EventKind::Ate { units }, None);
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
        // 2: the fever set point.
        2
    }
    fn run(&self, w: &mut WorldMut<'_>, _ev: &mut Events<'_>) {
        let phys = &w.env.config.physiology;
        let terrain = w.env.terrain;
        let now = *w.now;
        // Agents per cell, for huddling.
        let mut per_cell: BTreeMap<(i32, i32), i16> = BTreeMap::new();
        for (_, p) in w.state.pos.iter() {
            *per_cell.entry((p.x, p.y)).or_default() += 1;
        }
        let ids: Vec<EntityId> = w.state.body.ids().collect();
        for id in ids {
            let Some(pos) = w.state.pos.get(id).copied() else { continue };
            let act = w.scratch.act(id);
            let idx = terrain.idx(pos.x, pos.y);
            let air = w.env.air_at(&now, idx);
            let mut neighbours = -1; // not oneself
            for dy in -1..=1 {
                for dx in -1..=1 {
                    neighbours += per_cell.get(&(pos.x + dx, pos.y + dy)).copied().unwrap_or(0);
                }
            }
            let wading = w.env.water_depth(&now, idx) > 0;
            let shade = w.env.shade(idx);
            // A fever raises the set point the core returns to.
            let fever = w.state.health.get(id).map_or(0, |h| h.fever(&w.env.config.catalog));
            let Some(body) = w.state.body.get_mut(id) else { continue };

            let mut felt = air;
            let soaked = wading || now.raining;
            if wading {
                felt -= i32::from(phys.felt_wading);
            }
            if now.raining {
                felt -= i32::from(phys.felt_rain);
            } else if !wading {
                felt -= i32::from(phys.felt_rain) * i32::from(body.wet) / 1000;
            }
            if now.storm {
                felt -= i32::from(phys.felt_wind);
            }
            if shade > 0 && now.light >= SHADE_LIGHT && air >= SHADE_AIR {
                felt -= i32::from(shade);
            }
            felt += i32::from((neighbours.max(0) * phys.felt_per_neighbour).min(phys.felt_huddle_max));
            if act.moved {
                felt += i32::from(phys.felt_moving);
            }
            if act.chilled {
                felt -= i32::from(phys.felt_snow_chill);
            }
            body.felt = felt.clamp(-1000, 1000) as i16;
            body.wet =
                if soaked { 1000 } else { body.wet.saturating_sub(phys.dry_per_tick + (air.max(0) / 30) as u16) };

            let critical = phys.critical_level;
            let (low, high) = (i32::from(phys.comfort_low), i32::from(phys.comfort_high));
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
        // 2: no healing while ill or bleeding.
        2
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        let ids: Vec<EntityId> = w.state.body.ids().collect();
        for id in ids {
            metabolize(w, id, ev);
        }
    }
}

fn metabolize(w: &mut WorldMut<'_>, id: EntityId, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let phys = &w.env.config.physiology;
    let asleep = is_asleep(w.state, id);
    let rested = w.scratch.act(id).rested;
    // A sick body, or one with a bleeding wound, does not heal by itself.
    let sick = w.state.health.get(id).is_some_and(|h| h.is_sick() || h.is_bleeding(t));
    let Some(body) = w.state.body.get_mut(id) else { return };

    body.hunger = (body.hunger + phys.hunger_per_tick).min(NEED_MAX);
    body.thirst = (body.thirst + phys.thirst_per_tick).min(NEED_MAX);
    if asleep {
        body.energy = (body.energy + phys.energy_asleep_per_tick).min(NEED_MAX);
    } else if rested {
        body.energy = body.energy.saturating_sub(phys.energy_rest_per_tick);
    } else {
        body.energy = body.energy.saturating_sub(phys.energy_awake_per_tick);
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
    } else if !sick && body.critical.iter().all(Option::is_none) {
        body.health = (body.health + phys.health_regen).min(NEED_MAX);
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

/// Drops plant records that no longer differ from the untouched plant:
/// fully regrown stock, or a crop of a season that is over.
pub struct Flora;

impl RuleSystem for Flora {
    fn id(&self) -> &'static str {
        "genesis.flora"
    }
    fn version(&self) -> u32 {
        1
    }
    fn run(&self, w: &mut WorldMut<'_>, _ev: &mut Events<'_>) {
        if !is_segment_end(w.state.tick) {
            return;
        }
        let catalog = &w.env.config.catalog;
        let done: Vec<u32> = w
            .state
            .plants
            .iter()
            .filter(|(idx, r)| {
                let idx = **idx as usize;
                let Some(e) = r.eaten else { return r.extra == 0 };
                if r.extra > 0 {
                    return false;
                }
                let sp = w.env.terrain.species_at(idx);
                match catalog.plant(sp).map(|p| &p.growth) {
                    Some(Growth::Fruiting(_)) => e.season != w.env.flora.get(w.now.day, sp).season,
                    Some(Growth::Vegetative(_)) => {
                        let regrowth = w.state.regrowth_percent;
                        let left = w.env.plant_units_given(Some(e), regrowth, w.now, idx);
                        left >= w.env.plant_units_given(None, regrowth, w.now, idx)
                    }
                    _ => true,
                }
            })
            .map(|(idx, _)| *idx)
            .collect();
        w.scratch.plants_changed |= !done.is_empty();
        for idx in done {
            w.state.plants.remove(&idx);
        }
    }
}
