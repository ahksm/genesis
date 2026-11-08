//! The world: state, rules of one tick, observations and the state hash.

use crate::ecs::Store;
use crate::event::{DeathCause, Event, EventKind, Need, RejectReason};
use crate::ids::{EntityId, EventId};
use crate::input::{Action, CommandEnvelope, TickInputs, WorldCommand};
use crate::obs::{AgentObs, CellObs, Observation};
use crate::params::{NEED_MAX, WorldConfig};
use crate::rng::{Subsystem, below, stream};
use crate::terrain::Terrain;
use crate::time::{Tick, is_segment_end};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// BLAKE3 hash of the canonical state bytes.
pub type StateHash = [u8; 32];

/// Most food one cell can hold, including food added by the operator.
pub const MAX_CELL_FOOD: u16 = 250;
/// Most living agents for [`WorldCommand::SpawnAgent`]: the operator adds
/// none beyond it. Founders follow the config and may be more.
pub const MAX_AGENTS: usize = 1000;
/// Largest radius of the food commands.
const MAX_FOOD_RADIUS: u8 = 16;
/// A need must fall this far below the critical level to count as relieved.
const RELIEF_MARGIN: u32 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    /// 0 is full, [`NEED_MAX`] is starving.
    pub hunger: u32,
    /// 0 is quenched, [`NEED_MAX`] is parched.
    pub thirst: u32,
    /// [`NEED_MAX`] is rested, 0 is exhausted.
    pub energy: u32,
    /// [`NEED_MAX`] is healthy, 0 is death.
    pub health: u32,
    /// The open "need is critical" event per need, indexed by [`Need::index`].
    pub critical: [Option<EventId>; 3],
}

impl Body {
    /// How pressing a need is, on the [`NEED_MAX`] scale.
    pub fn level(&self, need: Need) -> u32 {
        match need {
            Need::Hunger => self.hunger,
            Need::Thirst => self.thirst,
            Need::Energy => NEED_MAX - self.energy,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Life {
    pub born: Tick,
    pub generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Awake,
    Asleep { since: Tick },
}

/// Food left on a cell that differs from its fully grown amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodPatch {
    pub units: u16,
    pub since: Tick,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadAgent {
    pub id: EntityId,
    pub born: Tick,
    pub died: Tick,
    pub cause: DeathCause,
    pub pos: Pos,
}

/// Everything that changes during a run. Terrain is not here: it is
/// regenerated from the config. Field order is part of the hash format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    pub tick: Tick,
    pub next_entity: u64,
    pub next_event: u64,
    pub pos: Store<Pos>,
    pub body: Store<Body>,
    pub life: Store<Life>,
    pub activity: Store<Activity>,
    /// Cells whose food differs from the fully grown amount, by cell index.
    pub food: BTreeMap<u32, FoodPatch>,
    /// Plant growth in per cent of normal.
    pub regrowth_percent: u16,
    pub dead: Vec<DeadAgent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldError {
    BadConfig(&'static str),
    NoLand,
    TickMismatch { expected: Tick, got: Tick },
    BadState(&'static str),
}

impl core::fmt::Display for WorldError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WorldError::BadConfig(m) => write!(f, "неверные настройки мира: {m}"),
            WorldError::NoLand => write!(f, "на карте нет суши"),
            WorldError::TickMismatch { expected, got } => {
                write!(f, "ожидался такт {expected}, пришёл ввод для такта {got}")
            }
            WorldError::BadState(m) => write!(f, "повреждённое состояние мира: {m}"),
        }
    }
}

impl std::error::Error for WorldError {}

/// Collects the events of one tick and numbers them.
struct Events<'a> {
    next: &'a mut u64,
    tick: Tick,
    out: Vec<Event>,
}

impl Events<'_> {
    fn emit(&mut self, agent: Option<EntityId>, kind: EventKind, cause: Option<EventId>) -> EventId {
        let id = EventId(*self.next);
        *self.next += 1;
        self.out.push(Event { id, tick: self.tick, agent, kind, cause });
        id
    }
}

pub struct World {
    config: WorldConfig,
    config_digest: [u8; 32],
    terrain: Terrain,
    state: WorldState,
}

fn config_digest(config: &WorldConfig) -> [u8; 32] {
    let bytes = postcard::to_allocvec(config).expect("config serializes");
    blake3::derive_key("genesis.config.v1", &bytes)
}

impl World {
    /// Creates a world at tick 0 and returns the events of its creation.
    pub fn genesis(config: WorldConfig) -> Result<(World, Vec<Event>), WorldError> {
        config.validate().map_err(WorldError::BadConfig)?;
        let terrain = Terrain::generate(&config);
        let state = WorldState {
            tick: 0,
            next_entity: 1,
            next_event: 1,
            pos: Store::default(),
            body: Store::default(),
            life: Store::default(),
            activity: Store::default(),
            food: BTreeMap::new(),
            regrowth_percent: 100,
            dead: Vec::new(),
        };
        let mut world = World { config_digest: config_digest(&config), config, terrain, state };
        let events = world.spawn_founders()?;
        Ok((world, events))
    }

    /// Rebuilds a world from a saved state.
    pub fn from_state(config: WorldConfig, state: WorldState) -> Result<World, WorldError> {
        config.validate().map_err(WorldError::BadConfig)?;
        let n = state.body.len();
        if state.pos.len() != n || state.life.len() != n || state.activity.len() != n {
            return Err(WorldError::BadState("компоненты агентов не совпадают"));
        }
        let terrain = Terrain::generate(&config);
        if state.food.keys().any(|i| *i as usize >= terrain.cells()) {
            return Err(WorldError::BadState("еда за пределами карты"));
        }
        if state.pos.iter().any(|(_, p)| !terrain.in_bounds(p.x, p.y)) {
            return Err(WorldError::BadState("агент за пределами карты"));
        }
        if state.body.ids().any(|id| !state.pos.contains(id) || id.0 >= state.next_entity) {
            return Err(WorldError::BadState("компоненты агентов не совпадают"));
        }
        Ok(World { config_digest: config_digest(&config), config, terrain, state })
    }

    pub fn config(&self) -> &WorldConfig {
        &self.config
    }

    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    pub fn state(&self) -> &WorldState {
        &self.state
    }

    /// The next tick to run.
    pub fn tick(&self) -> Tick {
        self.state.tick
    }

    pub fn alive(&self) -> usize {
        self.state.body.len()
    }

    /// Hash of the full state, bound to the rules version and the config.
    pub fn state_hash(&self) -> StateHash {
        let mut h = blake3::Hasher::new_derive_key("genesis.state.v1");
        h.update(&crate::RULES_VERSION.to_le_bytes());
        h.update(&self.config_digest);
        let bytes = postcard::to_allocvec(&self.state).expect("state serializes");
        h.update(&bytes);
        h.finalize().into()
    }

    fn spawn_founders(&mut self) -> Result<Vec<Event>, WorldError> {
        let t = &self.terrain;
        let near_water: Vec<usize> =
            (0..t.cells()).filter(|i| !t.is_water_at(*i) && (1..=3).contains(&t.water_dist_at(*i))).collect();
        let land: Vec<usize> = (0..t.cells()).filter(|i| !t.is_water_at(*i)).collect();
        let candidates = if near_water.is_empty() { &land } else { &near_water };
        if candidates.is_empty() {
            return Err(WorldError::NoLand);
        }
        let mut rng = stream(self.config.seed, 0, Subsystem::Spawn, 0, 0);
        let center = candidates[below(&mut rng, candidates.len() as u32) as usize];
        let w = t.width() as usize;
        let (cx, cy) = ((center % w) as i32, (center / w) as i32);

        let mut events = Events { next: &mut self.state.next_event, tick: 0, out: Vec::new() };
        for _ in 0..self.config.agent_count {
            let mut pos = Pos { x: cx, y: cy };
            for _ in 0..64 {
                let x = cx + below(&mut rng, 13) as i32 - 6;
                let y = cy + below(&mut rng, 13) as i32 - 6;
                if self.terrain.in_bounds(x, y) && !self.terrain.is_water(x, y) {
                    pos = Pos { x, y };
                    break;
                }
            }
            let id = EntityId(self.state.next_entity);
            self.state.next_entity += 1;
            let body = Body {
                hunger: 200_000 + below(&mut rng, 100_000),
                thirst: 200_000 + below(&mut rng, 100_000),
                energy: 800_000 + below(&mut rng, 200_000),
                health: NEED_MAX,
                critical: [None; 3],
            };
            self.state.pos.insert(id, pos);
            self.state.body.insert(id, body);
            self.state.life.insert(id, Life { born: 0, generation: 0 });
            self.state.activity.insert(id, Activity::Awake);
            events.emit(Some(id), EventKind::Spawned { x: pos.x, y: pos.y }, None);
        }
        Ok(events.out)
    }

    /// Food on a cell at the current tick.
    pub fn food_at(&self, x: i32, y: i32) -> u16 {
        self.food_value(self.terrain.idx(x, y))
    }

    fn food_value(&self, idx: usize) -> u16 {
        let cap = u64::from(self.terrain.food_cap_at(idx));
        match self.state.food.get(&(idx as u32)) {
            None => cap as u16,
            Some(p) if u64::from(p.units) >= cap => p.units,
            Some(p) => {
                let elapsed = self.state.tick - p.since;
                let per_unit = 100 * u64::from(self.config.physiology.regrow_ticks_per_unit);
                let grown = elapsed * u64::from(self.state.regrowth_percent) / per_unit;
                (u64::from(p.units) + grown).min(cap) as u16
            }
        }
    }

    fn set_food(&mut self, idx: usize, units: u16) {
        self.state.food.insert(idx as u32, FoodPatch { units, since: self.state.tick });
    }

    /// Runs one tick. `inputs.tick` must equal [`World::tick`].
    pub fn step(&mut self, inputs: &TickInputs) -> Result<Vec<Event>, WorldError> {
        let t = self.state.tick;
        if inputs.tick != t {
            return Err(WorldError::TickMismatch { expected: t, got: inputs.tick });
        }
        let mut next_event = self.state.next_event;
        let mut ev = Events { next: &mut next_event, tick: t, out: Vec::new() };

        for cmd in &inputs.commands {
            self.apply_command(cmd, &mut ev);
        }

        // The first decision for an agent counts; unknown agents are ignored.
        let mut chosen: BTreeMap<EntityId, Action> = BTreeMap::new();
        for d in &inputs.decisions {
            chosen.entry(d.agent).or_insert(d.action);
        }
        let ids: Vec<EntityId> = self.state.body.ids().collect();
        for id in &ids {
            let action = chosen.get(id).copied().unwrap_or(Action::Idle);
            self.act(*id, action, &mut ev);
        }
        for id in &ids {
            self.metabolize(*id, &mut ev);
        }
        if is_segment_end(t) {
            self.compact_food();
        }

        let out = ev.out;
        self.state.next_event = next_event;
        self.state.tick += 1;
        Ok(out)
    }

    fn apply_command(&mut self, cmd: &CommandEnvelope, ev: &mut Events<'_>) {
        let reject = |ev: &mut Events<'_>, reason| {
            ev.emit(None, EventKind::CommandRejected { command_id: cmd.id, reason }, None);
        };
        match cmd.command {
            WorldCommand::AddFood { x, y, radius, units } => {
                if !self.terrain.in_bounds(x, y) {
                    return reject(ev, RejectReason::OutOfBounds);
                }
                if radius > MAX_FOOD_RADIUS || units == 0 || units > MAX_CELL_FOOD {
                    return reject(ev, RejectReason::OutOfRange);
                }
                let mut cells = 0;
                for idx in self.land_around(x, y, radius) {
                    let value = self.food_value(idx).saturating_add(units).min(MAX_CELL_FOOD);
                    self.set_food(idx, value);
                    cells += 1;
                }
                ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells }, None);
            }
            WorldCommand::SetRegrowth { percent } => {
                if percent > 1000 {
                    return reject(ev, RejectReason::OutOfRange);
                }
                // Freeze growth so far at the old rate, then switch rates.
                let idxs: Vec<u32> = self.state.food.keys().copied().collect();
                for idx in idxs {
                    let value = self.food_value(idx as usize);
                    self.set_food(idx as usize, value);
                }
                self.state.regrowth_percent = percent;
                ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
            }
            WorldCommand::ClearFood { x, y, radius } => {
                if !self.terrain.in_bounds(x, y) {
                    return reject(ev, RejectReason::OutOfBounds);
                }
                if radius > MAX_FOOD_RADIUS {
                    return reject(ev, RejectReason::OutOfRange);
                }
                let mut cells = 0;
                // Plants regrow from nothing, as after eating.
                for idx in self.land_around(x, y, radius) {
                    self.set_food(idx, 0);
                    cells += 1;
                }
                ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells }, None);
            }
            WorldCommand::SpawnAgent { x, y } => {
                if !self.terrain.in_bounds(x, y) {
                    return reject(ev, RejectReason::OutOfBounds);
                }
                if self.terrain.is_water(x, y) {
                    return reject(ev, RejectReason::NotLand);
                }
                if self.state.body.len() >= MAX_AGENTS {
                    return reject(ev, RejectReason::TooMany);
                }
                let id = EntityId(self.state.next_entity);
                self.state.next_entity += 1;
                let body =
                    Body { hunger: 200_000, thirst: 200_000, energy: 900_000, health: NEED_MAX, critical: [None; 3] };
                self.state.pos.insert(id, Pos { x, y });
                self.state.body.insert(id, body);
                self.state.life.insert(id, Life { born: self.state.tick, generation: 0 });
                self.state.activity.insert(id, Activity::Awake);
                ev.emit(Some(id), EventKind::Spawned { x, y }, None);
                ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
            }
            WorldCommand::TendAgent { agent, need } => {
                let Some(body) = self.state.body.get_mut(agent) else {
                    return reject(ev, RejectReason::NoSuchAgent);
                };
                // A sleeping agent keeps sleeping; it wakes up on its own.
                match need {
                    Need::Hunger => body.hunger = 0,
                    Need::Thirst => body.thirst = 0,
                    Need::Energy => body.energy = NEED_MAX,
                }
                // The need is far below critical now: close it as metabolism would.
                if body.critical[need.index()].take().is_some() {
                    ev.emit(Some(agent), EventKind::NeedRelieved { need }, None);
                }
                ev.emit(None, EventKind::CommandApplied { command_id: cmd.id, cells: 0 }, None);
            }
        }
    }

    /// Land cells within `radius` of `(x, y)` (a square), row by row.
    fn land_around(&self, x: i32, y: i32, radius: u8) -> Vec<usize> {
        let r = i32::from(radius);
        let t = &self.terrain;
        (y - r..=y + r)
            .flat_map(|cy| (x - r..=x + r).map(move |cx| (cx, cy)))
            .filter(|(cx, cy)| t.in_bounds(*cx, *cy) && !t.is_water(*cx, *cy))
            .map(|(cx, cy)| t.idx(cx, cy))
            .collect()
    }

    fn act(&mut self, id: EntityId, action: Action, ev: &mut Events<'_>) {
        let t = self.state.tick;
        let phys = self.config.physiology.clone();
        let Some(activity) = self.state.activity.get(id).copied() else { return };
        let Some(pos) = self.state.pos.get(id).copied() else { return };

        if let Activity::Asleep { since } = activity {
            if action != Action::Sleep {
                // Waking up takes the whole tick.
                self.state.activity.insert(id, Activity::Awake);
                ev.emit(Some(id), EventKind::WokeUp { slept_ticks: t - since }, None);
            }
            return;
        }

        match action {
            Action::Idle => {}
            Action::Sleep => {
                self.state.activity.insert(id, Activity::Asleep { since: t });
                ev.emit(Some(id), EventKind::FellAsleep, None);
            }
            Action::Move(dir) => {
                let (dx, dy) = dir.delta();
                let (nx, ny) = (pos.x + dx, pos.y + dy);
                if !self.terrain.in_bounds(nx, ny) || self.terrain.is_water(nx, ny) {
                    return;
                }
                let climb = i32::from(self.terrain.elevation(nx, ny)) - i32::from(self.terrain.elevation(pos.x, pos.y));
                let cost = phys.energy_per_step + climb.max(0) as u32 * phys.energy_per_dm_climb;
                if let Some(body) = self.state.body.get_mut(id) {
                    body.energy = body.energy.saturating_sub(cost);
                }
                self.state.pos.insert(id, Pos { x: nx, y: ny });
            }
            Action::Eat => {
                let idx = self.terrain.idx(pos.x, pos.y);
                let units = self.food_value(idx);
                if units == 0 {
                    return;
                }
                self.set_food(idx, units - 1);
                let relief = phys.hunger_relief_per_unit;
                if let Some(body) = self.state.body.get_mut(id) {
                    body.hunger = body.hunger.saturating_sub(relief);
                }
                ev.emit(Some(id), EventKind::Ate { units: 1 }, None);
            }
            Action::Drink => {
                let near_water = (-1..=1).any(|dy| {
                    (-1..=1).any(|dx| {
                        let (x, y) = (pos.x + dx, pos.y + dy);
                        self.terrain.in_bounds(x, y) && self.terrain.is_water(x, y)
                    })
                });
                if !near_water {
                    return;
                }
                let relief = phys.thirst_relief_per_tick;
                if let Some(body) = self.state.body.get_mut(id) {
                    body.thirst = body.thirst.saturating_sub(relief);
                }
                ev.emit(Some(id), EventKind::Drank, None);
            }
        }
    }

    fn metabolize(&mut self, id: EntityId, ev: &mut Events<'_>) {
        let t = self.state.tick;
        let phys = self.config.physiology.clone();
        let Some(activity) = self.state.activity.get(id).copied() else { return };
        let asleep = matches!(activity, Activity::Asleep { .. });
        let Some(body) = self.state.body.get_mut(id) else { return };

        body.hunger = (body.hunger + phys.hunger_per_tick).min(NEED_MAX);
        body.thirst = (body.thirst + phys.thirst_per_tick).min(NEED_MAX);
        if asleep {
            body.energy = (body.energy + phys.energy_asleep_per_tick).min(NEED_MAX);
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
            loss += amount;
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
        if loss > 0 {
            body.health = body.health.saturating_sub(loss);
        } else if body.critical.iter().all(Option::is_none) {
            body.health = (body.health + phys.health_regen).min(NEED_MAX);
        }

        let died = body.health == 0;
        let cause_event = worst.and_then(|(_, _, need)| body.critical[need.index()]);

        if died {
            let (_, cause, _) = worst.expect("health only drops through harm");
            let pos = self.state.pos.remove(id).unwrap_or(Pos { x: 0, y: 0 });
            let life = self.state.life.remove(id);
            self.state.body.remove(id);
            self.state.activity.remove(id);
            let born = life.map_or(0, |l| l.born);
            self.state.dead.push(DeadAgent { id, born, died: t, cause, pos });
            ev.emit(Some(id), EventKind::Died { cause, age_ticks: t - born }, cause_event);
        } else if collapsed {
            self.state.activity.insert(id, Activity::Asleep { since: t });
            let cause = self.state.body.get(id).and_then(|b| b.critical[Need::Energy.index()]);
            ev.emit(Some(id), EventKind::Collapsed, cause);
        }
    }

    /// Drops food records of cells that have fully regrown.
    fn compact_food(&mut self) {
        let full: Vec<u32> = self
            .state
            .food
            .iter()
            .filter(|(idx, p)| {
                let cap = self.terrain.food_cap_at(**idx as usize);
                p.units <= u16::from(cap) && self.food_value(**idx as usize) == u16::from(cap)
            })
            .map(|(idx, _)| *idx)
            .collect();
        for idx in full {
            self.state.food.remove(&idx);
        }
    }

    /// What one agent perceives now.
    pub fn observe(&self, id: EntityId) -> Option<Observation> {
        let pos = *self.state.pos.get(id)?;
        let body = self.state.body.get(id)?;
        let asleep = matches!(self.state.activity.get(id), Some(Activity::Asleep { .. }));
        let r = i32::from(self.config.sight_radius);
        let mut cells = Vec::new();
        let mut others = Vec::new();
        if !asleep {
            for dy in -r..=r {
                for dx in -r..=r {
                    let (x, y) = (pos.x + dx, pos.y + dy);
                    if !self.terrain.in_bounds(x, y) {
                        continue;
                    }
                    cells.push(CellObs {
                        dx: dx as i8,
                        dy: dy as i8,
                        elevation: self.terrain.elevation(x, y),
                        water: self.terrain.is_water(x, y),
                        food: self.food_at(x, y),
                    });
                }
            }
            // O(n²) is fine for tens of agents; a spatial grid comes with crowds.
            for (other, p) in self.state.pos.iter() {
                let (dx, dy) = (p.x - pos.x, p.y - pos.y);
                if other != id && dx.abs() <= r && dy.abs() <= r {
                    let other_asleep = matches!(self.state.activity.get(other), Some(Activity::Asleep { .. }));
                    others.push(AgentObs { id: other, dx: dx as i8, dy: dy as i8, asleep: other_asleep });
                }
            }
        }
        Some(Observation {
            agent: id,
            tick: self.state.tick,
            x: pos.x,
            y: pos.y,
            elevation: self.terrain.elevation(pos.x, pos.y),
            hunger: body.hunger,
            thirst: body.thirst,
            energy: body.energy,
            health: body.health,
            asleep,
            cells,
            others,
        })
    }

    /// Observations of all living agents, in ascending id order.
    pub fn observations(&self) -> Vec<Observation> {
        self.state.body.ids().filter_map(|id| self.observe(id)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Decision, Dir};

    fn idle(world: &World) -> TickInputs {
        TickInputs { tick: world.tick(), ..Default::default() }
    }

    #[test]
    fn genesis_is_deterministic() {
        let (a, ea) = World::genesis(WorldConfig::mvp(42)).unwrap();
        let (b, eb) = World::genesis(WorldConfig::mvp(42)).unwrap();
        assert_eq!(a.state_hash(), b.state_hash());
        assert_eq!(ea, eb);
        assert_eq!(a.alive(), 10);
        let (c, _) = World::genesis(WorldConfig::mvp(43)).unwrap();
        assert_ne!(a.state_hash(), c.state_hash());
    }

    #[test]
    fn rejects_wrong_tick() {
        let (mut w, _) = World::genesis(WorldConfig::mvp(1)).unwrap();
        let err = w.step(&TickInputs { tick: 5, ..Default::default() }).unwrap_err();
        assert_eq!(err, WorldError::TickMismatch { expected: 0, got: 5 });
    }

    #[test]
    fn idle_agents_die_of_thirst_with_a_cause() {
        let (mut w, _) = World::genesis(WorldConfig::mvp(3)).unwrap();
        let mut deaths = Vec::new();
        let mut all = Vec::new();
        for _ in 0..4 * crate::TICKS_PER_DAY {
            let events = w.step(&idle(&w)).unwrap();
            all.extend(events.clone());
            deaths.extend(events.into_iter().filter(|e| matches!(e.kind, EventKind::Died { .. })));
        }
        assert_eq!(w.alive(), 0);
        assert_eq!(deaths.len(), 10);
        for d in &deaths {
            assert!(matches!(d.kind, EventKind::Died { cause: DeathCause::Dehydration, .. }));
            let cause = d.cause.expect("death links to its cause");
            let c = all.iter().find(|e| e.id == cause).unwrap();
            assert_eq!(c.kind, EventKind::NeedCritical { need: Need::Thirst });
        }
    }

    #[test]
    fn state_roundtrip_continues_identically() {
        let (mut a, _) = World::genesis(WorldConfig::mvp(9)).unwrap();
        for _ in 0..500 {
            a.step(&idle(&a)).unwrap();
        }
        let bytes = postcard::to_allocvec(a.state()).unwrap();
        let state: WorldState = postcard::from_bytes(&bytes).unwrap();
        let mut b = World::from_state(a.config().clone(), state).unwrap();
        assert_eq!(a.state_hash(), b.state_hash());
        for _ in 0..500 {
            let ea = a.step(&idle(&a)).unwrap();
            let eb = b.step(&idle(&b)).unwrap();
            assert_eq!(ea, eb);
        }
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn eating_takes_food_and_it_regrows() {
        let (mut w, _) = World::genesis(WorldConfig::mvp(5)).unwrap();
        let id = EntityId(1);
        let p = *w.state().pos.get(id).unwrap();
        w.step(&TickInputs {
            tick: 0,
            commands: vec![CommandEnvelope {
                id: 1,
                command: WorldCommand::AddFood { x: p.x, y: p.y, radius: 0, units: 5 },
            }],
            ..Default::default()
        })
        .unwrap();
        let before = w.food_at(p.x, p.y);
        assert!(before >= 5);
        let eat = |w: &World| TickInputs {
            tick: w.tick(),
            decisions: vec![Decision { agent: id, action: Action::Eat }],
            ..Default::default()
        };
        let hunger0 = w.state().body.get(id).unwrap().hunger;
        let events = w.step(&eat(&w)).unwrap();
        assert!(events.iter().any(|e| e.kind == EventKind::Ate { units: 1 }));
        assert_eq!(w.food_at(p.x, p.y), before - 1);
        assert!(w.state().body.get(id).unwrap().hunger < hunger0);
    }

    #[test]
    fn walking_into_water_or_off_map_is_blocked() {
        let (mut w, _) = World::genesis(WorldConfig::mvp(5)).unwrap();
        let id = EntityId(1);
        for _ in 0..300 {
            let d = Decision { agent: id, action: Action::Move(Dir::W) };
            w.step(&TickInputs { tick: w.tick(), decisions: vec![d], ..Default::default() }).unwrap();
            let p = *w.state().pos.get(id).unwrap();
            assert!(w.terrain().in_bounds(p.x, p.y));
            assert!(!w.terrain().is_water(p.x, p.y));
        }
    }

    fn with_command(w: &World, id: u64, command: WorldCommand) -> TickInputs {
        TickInputs { tick: w.tick(), commands: vec![CommandEnvelope { id, command }], ..Default::default() }
    }

    fn rejected(events: &[Event], id: u64) -> Option<RejectReason> {
        events.iter().find_map(|e| match e.kind {
            EventKind::CommandRejected { command_id, reason } if command_id == id => Some(reason),
            _ => None,
        })
    }

    fn applied_cells(events: &[Event], id: u64) -> Option<u32> {
        events.iter().find_map(|e| match e.kind {
            EventKind::CommandApplied { command_id, cells } if command_id == id => Some(cells),
            _ => None,
        })
    }

    fn land_and_water(w: &World) -> ((i32, i32), (i32, i32)) {
        let t = w.terrain();
        let cells: Vec<(i32, i32)> =
            (0..t.height() as i32).flat_map(|y| (0..t.width() as i32).map(move |x| (x, y))).collect();
        let land = *cells.iter().find(|(x, y)| !t.is_water(*x, *y)).unwrap();
        let water = *cells.iter().find(|(x, y)| t.is_water(*x, *y)).unwrap();
        (land, water)
    }

    #[test]
    fn clear_food_empties_land_cells() {
        let (mut w, _) = World::genesis(WorldConfig::mvp(5)).unwrap();
        let p = *w.state().pos.get(EntityId(1)).unwrap();
        w.step(&with_command(&w, 1, WorldCommand::AddFood { x: p.x, y: p.y, radius: 3, units: 40 })).unwrap();
        let events = w.step(&with_command(&w, 2, WorldCommand::ClearFood { x: p.x, y: p.y, radius: 3 })).unwrap();
        let land = w.land_around(p.x, p.y, 3);
        assert!(!land.is_empty());
        assert_eq!(applied_cells(&events, 2), Some(land.len() as u32));
        for dy in -3..=3 {
            for dx in -3..=3 {
                let (x, y) = (p.x + dx, p.y + dy);
                if w.terrain().in_bounds(x, y) && !w.terrain().is_water(x, y) {
                    assert_eq!(w.food_at(x, y), 0, "({x}, {y})");
                }
            }
        }
        // Plants grow back from nothing.
        for _ in 0..200 {
            w.step(&idle(&w)).unwrap();
        }
        assert!(land.iter().any(|i| w.food_value(*i) > 0));

        let events = w.step(&with_command(&w, 3, WorldCommand::ClearFood { x: p.x, y: p.y, radius: 17 })).unwrap();
        assert_eq!(rejected(&events, 3), Some(RejectReason::OutOfRange));
        let events = w.step(&with_command(&w, 4, WorldCommand::ClearFood { x: 999, y: 0, radius: 1 })).unwrap();
        assert_eq!(rejected(&events, 4), Some(RejectReason::OutOfBounds));
    }

    #[test]
    fn spawn_agent_adds_a_founder_like_body() {
        let (mut w, _) = World::genesis(WorldConfig::mvp(5)).unwrap();
        for _ in 0..30 {
            w.step(&idle(&w)).unwrap();
        }
        let ((x, y), water) = land_and_water(&w);
        let id = EntityId(w.state().next_entity);
        let tick = w.tick();
        let events = w.step(&with_command(&w, 1, WorldCommand::SpawnAgent { x, y })).unwrap();
        let spawned = events.iter().find(|e| e.kind == EventKind::Spawned { x, y }).unwrap();
        assert_eq!((spawned.agent, spawned.cause), (Some(id), None));
        assert_eq!(applied_cells(&events, 1), Some(0));
        let applied = events.iter().position(|e| matches!(e.kind, EventKind::CommandApplied { .. })).unwrap();
        assert!(events.iter().position(|e| e.id == spawned.id).unwrap() < applied);
        assert_eq!(w.alive(), 11);
        assert_eq!(*w.state().pos.get(id).unwrap(), Pos { x, y });
        assert_eq!(*w.state().life.get(id).unwrap(), Life { born: tick, generation: 0 });
        assert_eq!(w.state().activity.get(id), Some(&Activity::Awake));
        let phys = &w.config().physiology;
        let body = w.state().body.get(id).unwrap();
        // One tick of metabolism has passed.
        assert_eq!(body.hunger, 200_000 + phys.hunger_per_tick);
        assert_eq!(body.thirst, 200_000 + phys.thirst_per_tick);
        assert_eq!(body.energy, 900_000 - phys.energy_awake_per_tick);
        assert_eq!(body.health, NEED_MAX);
        assert!(w.observe(id).is_some());

        let events = w.step(&with_command(&w, 2, WorldCommand::SpawnAgent { x: water.0, y: water.1 })).unwrap();
        assert_eq!(rejected(&events, 2), Some(RejectReason::NotLand));
        let events = w.step(&with_command(&w, 3, WorldCommand::SpawnAgent { x: -1, y: 5 })).unwrap();
        assert_eq!(rejected(&events, 3), Some(RejectReason::OutOfBounds));
        assert_eq!(w.alive(), 11);
        assert_eq!(w.state().next_entity, id.0 + 1);
    }

    #[test]
    fn spawn_agent_stops_at_the_limit() {
        let mut config = WorldConfig::mvp(5);
        config.agent_count = MAX_AGENTS as u32;
        let (mut w, _) = World::genesis(config).unwrap();
        let ((x, y), _) = land_and_water(&w);
        let events = w.step(&with_command(&w, 1, WorldCommand::SpawnAgent { x, y })).unwrap();
        assert_eq!(rejected(&events, 1), Some(RejectReason::TooMany));
        assert_eq!(w.alive(), MAX_AGENTS);
    }

    #[test]
    fn tend_agent_relieves_a_need() {
        let (mut w, _) = World::genesis(WorldConfig::mvp(3)).unwrap();
        let id = EntityId(1);
        // Idle agents get critically thirsty within a day.
        let mut critical = None;
        while critical.is_none() {
            let events = w.step(&idle(&w)).unwrap();
            critical = events
                .iter()
                .find(|e| e.agent == Some(id) && e.kind == EventKind::NeedCritical { need: Need::Thirst })
                .map(|e| e.id);
        }
        assert_eq!(w.state().body.get(id).unwrap().critical[Need::Thirst.index()], critical);

        let tend = |need| WorldCommand::TendAgent { agent: id, need };
        let events = w.step(&with_command(&w, 1, tend(Need::Thirst))).unwrap();
        let relieved = events.iter().find(|e| e.kind == EventKind::NeedRelieved { need: Need::Thirst }).unwrap();
        assert_eq!((relieved.agent, relieved.cause), (Some(id), None));
        assert_eq!(applied_cells(&events, 1), Some(0));
        let phys = w.config().physiology.clone();
        let body = w.state().body.get(id).unwrap();
        assert_eq!(body.thirst, phys.thirst_per_tick);
        assert_eq!(body.critical[Need::Thirst.index()], None);

        // A need that is not critical is relieved quietly.
        let events = w.step(&with_command(&w, 2, tend(Need::Hunger))).unwrap();
        assert!(!events.iter().any(|e| matches!(e.kind, EventKind::NeedRelieved { .. })));
        assert_eq!(w.state().body.get(id).unwrap().hunger, phys.hunger_per_tick);

        // Rested while asleep: it keeps sleeping.
        let sleep = Decision { agent: id, action: Action::Sleep };
        w.step(&TickInputs { tick: w.tick(), decisions: vec![sleep], ..Default::default() }).unwrap();
        let mut inputs = with_command(&w, 3, tend(Need::Energy));
        inputs.decisions = vec![sleep];
        w.step(&inputs).unwrap();
        let body = w.state().body.get(id).unwrap();
        assert_eq!(body.energy, NEED_MAX);
        assert!(matches!(w.state().activity.get(id), Some(Activity::Asleep { .. })));

        let events =
            w.step(&with_command(&w, 4, WorldCommand::TendAgent { agent: EntityId(999), need: Need::Hunger })).unwrap();
        assert_eq!(rejected(&events, 4), Some(RejectReason::NoSuchAgent));
        // The dead cannot be tended.
        while w.alive() > 1 {
            w.step(&idle(&w)).unwrap();
        }
        let dead = w.state().dead[0].id;
        let events = w.step(&with_command(&w, 5, WorldCommand::TendAgent { agent: dead, need: Need::Thirst })).unwrap();
        assert_eq!(rejected(&events, 5), Some(RejectReason::NoSuchAgent));
    }

    #[test]
    fn commands_out_of_bounds_are_rejected() {
        let (mut w, _) = World::genesis(WorldConfig::mvp(5)).unwrap();
        let cmd = CommandEnvelope { id: 7, command: WorldCommand::AddFood { x: -1, y: 0, radius: 1, units: 5 } };
        let events = w.step(&TickInputs { tick: 0, commands: vec![cmd], ..Default::default() }).unwrap();
        assert!(
            events
                .iter()
                .any(|e| e.kind == EventKind::CommandRejected { command_id: 7, reason: RejectReason::OutOfBounds })
        );
    }
}
