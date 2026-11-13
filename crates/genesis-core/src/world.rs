//! The world: state, the ordered rule systems of one tick, observations,
//! daily statistics and the state hash.

use crate::catalog::NO_SPECIES;
use crate::climate::{ClimateTable, Now};
use crate::ecs::Store;
use crate::env::{Env, frozen_at, snow_at, stagnant_at};
use crate::event::{DeathCause, Event, EventKind, Need};
use crate::flora::{FloraTable, PlantRecord};
use crate::health::{DayCounts, Health, Stage};
use crate::ids::{EntityId, EventId};
use crate::input::TickInputs;
use crate::life::{GeneEffect, Genome, Sex};
use crate::lifecycle::{LifeStage, draw_adult_age};
use crate::obs::{AgentObs, CellObs, FedObs, Observation, Temperament};
use crate::params::{CORE_NORMAL, NEED_MAX, Preset, WorldConfig};
use crate::reproduction::{Reproduction, founder_draw, max_health};
use crate::rng::{Subsystem, below, stream};
use crate::stats::{DayStats, PYRAMID_BANDS, Spread, death_band, pyramid_band};
use crate::systems::{Events, SYSTEMS, Scratch, WorldMut};
use crate::terrain::Terrain;
use crate::time::{Calendar, SimTime, TICKS_PER_DAY, TICKS_PER_YEAR, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use crate::env::WADE_DEPTH_DM;

/// BLAKE3 hash of the canonical state bytes.
pub type StateHash = [u8; 32];

/// Most food one cell can hold, including food added by the operator.
pub const MAX_CELL_FOOD: u16 = 250;
/// Most living agents for [`crate::WorldCommand::SpawnAgent`]: the operator adds
/// none beyond it. Founders follow the config and may be more.
pub const MAX_AGENTS: usize = 1000;
/// Largest radius of the food commands.
pub(crate) const MAX_FOOD_RADIUS: u8 = 16;
/// A need must fall this far below the critical level to count as relieved.
pub(crate) const RELIEF_MARGIN: u32 = 100_000;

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
    /// Core body temperature, milli-°C ([`CORE_NORMAL`] is normal).
    pub core: i32,
    /// What the skin felt in the last tick, deci-°C.
    pub felt: i16,
    /// How wet the body is, ‰.
    pub wet: u16,
    /// The open "need is critical" event per need, indexed by [`Need::index`].
    pub critical: [Option<EventId>; Need::COUNT],
}

impl Body {
    /// A healthy adult body.
    pub fn new(hunger: u32, thirst: u32, energy: u32, felt: i16) -> Body {
        Body {
            hunger,
            thirst,
            energy,
            health: NEED_MAX,
            core: CORE_NORMAL,
            felt,
            wet: 0,
            critical: [None; Need::COUNT],
        }
    }

    /// How pressing a need is, on the [`NEED_MAX`] scale. Cold is critical
    /// (at the default critical level 800 000) when the core is 2 °C below
    /// normal, heat when it is 2.5 °C above.
    pub fn level(&self, need: Need) -> u32 {
        match need {
            Need::Hunger => self.hunger,
            Need::Thirst => self.thirst,
            Need::Energy => NEED_MAX - self.energy,
            Need::Cold => (i64::from((CORE_NORMAL - self.core).max(0)) * 400).min(i64::from(NEED_MAX)) as u32,
            Need::Heat => (i64::from((self.core - CORE_NORMAL).max(0)) * 320).min(i64::from(NEED_MAX)) as u32,
        }
    }

    /// Core body temperature, deci-°C.
    pub fn core_temp(&self) -> i16 {
        (self.core / 100) as i16
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Life {
    /// The tick the agent appeared in the world (0 for founders).
    pub born: Tick,
    /// Founders and agents the operator adds: 0; a child: one more than
    /// the larger of its parents'.
    pub generation: u32,
    /// Age when it appeared, ticks: 0 for a birth; founders and agents the
    /// operator adds are drawn or given.
    pub age_at_spawn: u64,
    pub sex: Sex,
    /// Parents of a child born in the world (none for founders).
    pub mother: Option<EntityId>,
    pub father: Option<EntityId>,
    pub genome: Genome,
}

impl Life {
    /// Age at a tick, ticks.
    pub fn age(&self, tick: Tick) -> u64 {
        self.age_at_spawn + tick.saturating_sub(self.born)
    }

    pub fn stage(&self, tick: Tick, stages: &crate::life::LifeStages) -> LifeStage {
        stages.of_age(self.age(tick))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Awake,
    Asleep { since: Tick },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadAgent {
    pub id: EntityId,
    pub born: Tick,
    pub died: Tick,
    pub cause: DeathCause,
    pub pos: Pos,
    /// Age at death, ticks.
    pub age: u64,
    pub sex: Sex,
    pub generation: u32,
    pub mother: Option<EntityId>,
    pub father: Option<EntityId>,
}

/// Everything that changes during a run. Terrain, weather and plant growth
/// are not here: they are pure functions of the config. Field order is
/// part of the snapshot format and, through `HashedState`, of the hash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    pub tick: Tick,
    pub next_entity: u64,
    pub next_event: u64,
    pub pos: Store<Pos>,
    pub body: Store<Body>,
    pub life: Store<Life>,
    pub activity: Store<Activity>,
    /// Illnesses and injuries of every living agent.
    pub health: Store<Health>,
    /// Pregnancy, milk, carrying and care of every living agent.
    pub reproduction: Store<Reproduction>,
    /// Cells whose food differs from what their plant gives untouched, by cell index.
    pub plants: BTreeMap<u32, PlantRecord>,
    /// Plant growth in per cent of normal.
    pub regrowth_percent: u16,
    /// Units eaten since the world began, by species index; the last entry
    /// is operator food.
    pub eaten: Vec<u64>,
    /// Infections, recoveries, injuries and births of the current calendar day.
    pub day_counts: DayCounts,
    pub dead: Vec<DeadAgent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldError {
    BadConfig(String),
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

pub struct World {
    config: WorldConfig,
    config_digest: [u8; 32],
    terrain: Terrain,
    calendar: Calendar,
    climate: ClimateTable,
    flora: FloraTable,
    now: Now,
    state: WorldState,
    /// Hash of `state.plants`, kept up to date by `step`.
    plants_digest: [u8; 32],
    scratch: Scratch,
}

fn config_digest(config: &WorldConfig) -> [u8; 32] {
    let bytes = postcard::to_allocvec(config).expect("config serializes");
    blake3::derive_key("genesis.config.v1", &bytes)
}

fn plants_digest(plants: &BTreeMap<u32, PlantRecord>) -> [u8; 32] {
    let bytes = postcard::to_allocvec(plants).expect("plants serialize");
    blake3::derive_key("genesis.plants.v1", &bytes)
}

/// What the state hash covers: the state with the plant records replaced
/// by their own hash, which changes only when a record does. Field order
/// is part of the hash format.
#[derive(Serialize)]
struct HashedState<'a> {
    tick: Tick,
    next_entity: u64,
    next_event: u64,
    pos: &'a Store<Pos>,
    body: &'a Store<Body>,
    life: &'a Store<Life>,
    activity: &'a Store<Activity>,
    health: &'a Store<Health>,
    reproduction: &'a Store<Reproduction>,
    plants: &'a [u8; 32],
    regrowth_percent: u16,
    eaten: &'a [u64],
    day_counts: &'a DayCounts,
    dead: &'a [DeadAgent],
}

impl World {
    fn build(config: WorldConfig, state: WorldState) -> Result<World, WorldError> {
        config.validate().map_err(WorldError::BadConfig)?;
        let terrain = Terrain::generate(&config);
        let calendar = Calendar::new(config.start);
        let preset = config.catalog.climate(&config.climate).expect("validated");
        let mut climate = ClimateTable::new(preset, config.seed, config.rng_salt, calendar.day(0));
        let today = calendar.day(state.tick);
        climate.ensure(today + 1);
        let mut flora = FloraTable::new(&config.catalog, &climate, calendar.day(0));
        flora.ensure(&climate, today + 1);
        let now = climate.now(&calendar, state.tick);
        Ok(World {
            plants_digest: plants_digest(&state.plants),
            config_digest: config_digest(&config),
            config,
            terrain,
            calendar,
            climate,
            flora,
            now,
            state,
            scratch: Scratch::default(),
        })
    }

    /// Creates a world at tick 0 and returns the events of its creation.
    pub fn genesis(config: WorldConfig) -> Result<(World, Vec<Event>), WorldError> {
        let state = WorldState {
            tick: 0,
            next_entity: 1,
            next_event: 1,
            pos: Store::default(),
            body: Store::default(),
            life: Store::default(),
            activity: Store::default(),
            health: Store::default(),
            reproduction: Store::default(),
            plants: BTreeMap::new(),
            regrowth_percent: 100,
            eaten: vec![0; config.catalog.plants.len() + 1],
            day_counts: DayCounts::new(config.catalog.diseases.len()),
            dead: Vec::new(),
        };
        let mut world = World::build(config, state)?;
        let events = world.spawn_founders()?;
        Ok((world, events))
    }

    /// Rebuilds a world from a saved state.
    pub fn from_state(config: WorldConfig, state: WorldState) -> Result<World, WorldError> {
        let n = state.body.len();
        if state.pos.len() != n
            || state.life.len() != n
            || state.activity.len() != n
            || state.health.len() != n
            || state.reproduction.len() != n
        {
            return Err(WorldError::BadState("компоненты агентов не совпадают"));
        }
        if state.eaten.len() != config.catalog.plants.len() + 1 {
            return Err(WorldError::BadState("счётчики съеденного не совпадают с каталогом"));
        }
        let diseases = config.catalog.diseases.len();
        if state.day_counts.infections.len() != diseases || state.day_counts.recoveries.len() != diseases {
            return Err(WorldError::BadState("счётчики болезней не совпадают с каталогом"));
        }
        let known = |h: &Health| h.illnesses.iter().all(|i| usize::from(i.disease) < diseases);
        let sorted = |h: &Health| h.illnesses.windows(2).all(|p| p[0].disease < p[1].disease);
        if state.health.iter().any(|(_, h)| !known(h) || !sorted(h)) {
            return Err(WorldError::BadState("болезни агентов не совпадают с каталогом"));
        }
        let world = World::build(config, state)?;
        let (t, state) = (&world.terrain, &world.state);
        if state.plants.keys().any(|i| *i as usize >= t.cells()) {
            return Err(WorldError::BadState("еда за пределами карты"));
        }
        if state.pos.iter().any(|(_, p)| !t.in_bounds(p.x, p.y)) {
            return Err(WorldError::BadState("агент за пределами карты"));
        }
        let complete = |id| {
            state.pos.contains(id)
                && state.health.contains(id)
                && state.life.contains(id)
                && state.reproduction.contains(id)
        };
        let genes = world.config.catalog.life.genes.len();
        let fits = |g: &Genome| g.alleles.len() == genes && g.noise.len() == genes;
        if state.life.iter().any(|(_, l)| !fits(&l.genome)) {
            return Err(WorldError::BadState("гены агентов не совпадают с каталогом"));
        }
        if state.body.ids().any(|id| !complete(id) || id.0 >= state.next_entity) {
            return Err(WorldError::BadState("компоненты агентов не совпадают"));
        }
        Ok(world)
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

    pub fn calendar(&self) -> Calendar {
        self.calendar
    }

    /// Per-day weather of this world (derived from the config, not hashed).
    pub fn climate(&self) -> &ClimateTable {
        &self.climate
    }

    /// Per-day plant growth values (derived, not hashed).
    pub fn flora(&self) -> &FloraTable {
        &self.flora
    }

    /// Weather, light and water of the current tick.
    pub fn now(&self) -> &Now {
        &self.now
    }

    /// The next tick to run.
    pub fn tick(&self) -> Tick {
        self.state.tick
    }

    /// Calendar time of the next tick.
    pub fn time(&self) -> SimTime {
        self.calendar.time(self.state.tick)
    }

    pub fn alive(&self) -> usize {
        self.state.body.len()
    }

    pub fn env(&self) -> Env<'_> {
        Env {
            config: &self.config,
            terrain: &self.terrain,
            climate: &self.climate,
            flora: &self.flora,
            calendar: self.calendar,
        }
    }

    /// Hash of the full state, bound to the rules version and the config
    /// (which includes the catalog). The plant records enter through their
    /// own hash, so a tick that leaves them alone does not hash them again.
    pub fn state_hash(&self) -> StateHash {
        let mut h = blake3::Hasher::new_derive_key("genesis.state.v2");
        h.update(&crate::RULES_VERSION.to_le_bytes());
        h.update(&self.config_digest);
        let s = &self.state;
        let view = HashedState {
            tick: s.tick,
            next_entity: s.next_entity,
            next_event: s.next_event,
            pos: &s.pos,
            body: &s.body,
            life: &s.life,
            activity: &s.activity,
            health: &s.health,
            reproduction: &s.reproduction,
            plants: &self.plants_digest,
            regrowth_percent: s.regrowth_percent,
            eaten: &s.eaten,
            day_counts: &s.day_counts,
            dead: &s.dead,
        };
        let bytes = postcard::to_allocvec(&view).expect("state serializes");
        h.update(&bytes);
        h.finalize().into()
    }

    fn spawn_founders(&mut self) -> Result<Vec<Event>, WorldError> {
        let env = self.env();
        let now = self.now;
        let t = &self.terrain;
        let (w, h) = (t.width() as i32, t.height() as i32);
        let wet: Vec<bool> = (0..t.cells()).map(|i| env.drinkable(&now, i)).collect();
        let land: Vec<usize> = (0..t.cells()).filter(|i| env.water_depth(&now, *i) == 0).collect();
        let near_water: Vec<usize> = land
            .iter()
            .copied()
            .filter(|i| {
                let (x, y) = ((*i as i32) % w, (*i as i32) / w);
                (-3..=3).any(|dy| {
                    (-3..=3).any(|dx| {
                        let (cx, cy) = (x + dx, y + dy);
                        cx >= 0 && cy >= 0 && cx < w && cy < h && wet[t.idx(cx, cy)]
                    })
                })
            })
            .collect();
        let candidates = if near_water.is_empty() { &land } else { &near_water };
        if candidates.is_empty() {
            return Err(WorldError::NoLand);
        }
        let mut rng = stream(self.config.seed, 0, Subsystem::Spawn, 0, 0);
        let center = candidates[below(&mut rng, candidates.len() as u32) as usize];
        let (cx, cy) = ((center as i32) % w, (center as i32) / w);

        let pair = self.config.preset == Preset::Pair;
        let mut placed = Vec::new();
        for i in 0..self.config.agent_count {
            let mut pos = Pos { x: cx, y: cy };
            if pair {
                // The pair starts side by side: the woman on the chosen cell.
                if i > 0
                    && let Some(p) = crate::input::Dir::ALL.iter().map(|d| d.delta()).find_map(|(dx, dy)| {
                        let (x, y) = (cx + dx, cy + dy);
                        (t.in_bounds(x, y) && env.water_depth(&now, t.idx(x, y)) == 0).then_some(Pos { x, y })
                    })
                {
                    pos = p;
                }
            } else {
                for _ in 0..64 {
                    let x = cx + below(&mut rng, 13) as i32 - 6;
                    let y = cy + below(&mut rng, 13) as i32 - 6;
                    if t.in_bounds(x, y) && env.water_depth(&now, t.idx(x, y)) == 0 {
                        pos = Pos { x, y };
                        break;
                    }
                }
            }
            let hunger = 200_000 + below(&mut rng, 100_000);
            let thirst = 200_000 + below(&mut rng, 100_000);
            let energy = 800_000 + below(&mut rng, 200_000);
            let felt = env.air_at(&now, t.idx(pos.x, pos.y)) as i16;
            placed.push((pos, Body::new(hunger, thirst, energy, felt)));
        }
        let mut events = Events::new(&mut self.state.next_event, 0);
        let (seed, salt) = (self.config.seed, self.config.rng_salt);
        let ages = if pair { self.config.catalog.life.pair_age } else { self.config.physiology.founder_age };
        for (i, (pos, mut body)) in placed.into_iter().enumerate() {
            let id = EntityId(self.state.next_entity);
            self.state.next_entity += 1;
            // Ages, sexes and genes come from their own streams: positions
            // and bodies stay as they were.
            let age_at_spawn = draw_adult_age(ages, seed, salt, id, 0);
            // Women and men in turn: 5 and 5 of 10.
            let sex = if i % 2 == 0 { Sex::Female } else { Sex::Male };
            let (sex, genome) = founder_draw(&self.config, id, 0, Some(sex));
            let life = Life { born: 0, generation: 0, age_at_spawn, sex, mother: None, father: None, genome };
            body.health = max_health(&self.config, &life, 0);
            self.state.pos.insert(id, pos);
            self.state.body.insert(id, body);
            self.state.life.insert(id, life);
            self.state.activity.insert(id, Activity::Awake);
            self.state.health.insert(id, Health::default());
            self.state.reproduction.insert(id, Reproduction::arrived(&self.config.catalog.life, age_at_spawn));
            events.emit(Some(id), EventKind::Spawned { x: pos.x, y: pos.y }, None);
        }
        Ok(events.into_events())
    }

    /// Edible units on a cell now (plant plus operator food).
    pub fn food_at(&self, x: i32, y: i32) -> u16 {
        self.env().food_at(&self.state, &self.now, self.terrain.idx(x, y))
    }

    /// Plant species on a cell ([`NO_SPECIES`] for none) and the units it offers now.
    pub fn plant_at(&self, x: i32, y: i32) -> (u16, u16) {
        let idx = self.terrain.idx(x, y);
        (self.terrain.species_at(idx), self.env().plant_units(&self.state, &self.now, idx))
    }

    /// Depth of today's water on a cell, dm; 0 is dry.
    pub fn water_depth(&self, x: i32, y: i32) -> u8 {
        self.env().water_depth(&self.now, self.terrain.idx(x, y))
    }

    /// There is water on the cell today (frozen or not).
    pub fn is_water(&self, x: i32, y: i32) -> bool {
        self.water_depth(x, y) > 0
    }

    /// The cell can be walked into today.
    pub fn passable(&self, x: i32, y: i32) -> bool {
        self.terrain.in_bounds(x, y) && self.env().passable(&self.now, self.terrain.idx(x, y))
    }

    /// Edible units on the map now, by species index, and operator food.
    pub fn food_by_species(&self) -> (Vec<u64>, u64) {
        self.food_by_species_at(&self.now)
    }

    /// Edible units on the map at `now`, by species index, and operator food.
    fn food_by_species_at(&self, now: &Now) -> (Vec<u64>, u64) {
        let env = self.env();
        let mut food = vec![0u64; self.config.catalog.plants.len()];
        for idx in 0..self.terrain.cells() {
            let sp = self.terrain.species_at(idx);
            if sp != NO_SPECIES {
                food[usize::from(sp)] += u64::from(env.plant_units(&self.state, now, idx));
            }
        }
        let extra = self.state.plants.values().map(|r| u64::from(r.extra)).sum();
        (food, extra)
    }

    /// Runs one tick: every rule system in order. `inputs.tick` must equal
    /// [`World::tick`].
    pub fn step(&mut self, inputs: &TickInputs) -> Result<Vec<Event>, WorldError> {
        let t = self.state.tick;
        if inputs.tick != t {
            return Err(WorldError::TickMismatch { expected: t, got: inputs.tick });
        }
        let mut next_event = self.state.next_event;
        let mut ev = Events::new(&mut next_event, t);
        self.scratch.clear();
        if self.calendar.minute_of_day(t) == 0 {
            self.state.day_counts.clear();
        }
        {
            let mut w = WorldMut {
                env: Env {
                    config: &self.config,
                    terrain: &self.terrain,
                    climate: &self.climate,
                    flora: &self.flora,
                    calendar: self.calendar,
                },
                now: &mut self.now,
                state: &mut self.state,
                inputs,
                scratch: &mut self.scratch,
            };
            for system in SYSTEMS {
                system.run(&mut w, &mut ev);
            }
        }
        if self.scratch.plants_changed {
            self.plants_digest = plants_digest(&self.state.plants);
        }
        debug_assert_eq!(
            self.plants_digest,
            plants_digest(&self.state.plants),
            "a system changed plant records without setting Scratch::plants_changed"
        );
        let out = ev.into_events();
        self.state.next_event = next_event;
        self.state.tick += 1;
        let today = self.calendar.day(self.state.tick);
        self.climate.ensure(today + 1);
        self.flora.ensure(&self.climate, today + 1);
        self.now = self.climate.now(&self.calendar, self.state.tick);
        Ok(out)
    }

    /// Sight radius for the current light.
    pub fn sight_radius(&self) -> u8 {
        let full = self.config.sight_radius;
        match self.now.light {
            0..100 => full.min(1),
            100..300 => full.min(2),
            _ => full,
        }
    }

    /// Full daylight sight of an agent: the world's plus its sight gene.
    fn full_sight(&self, life: &Life) -> i32 {
        let lh = &self.config.catalog.life;
        let gene = life.genome.effect_rounded(lh, GeneEffect::Sight);
        (i32::from(self.config.sight_radius) + gene).clamp(1, 16)
    }

    /// A young child in distress cries: hunger, thirst or cold above the
    /// catalog's level while younger than the carrying age.
    pub fn in_distress(&self, id: EntityId) -> bool {
        let lh = &self.config.catalog.life;
        let (Some(l), Some(b)) = (self.state.life.get(id), self.state.body.get(id)) else { return false };
        let young = l.age(self.state.tick) < u64::from(lh.carry_below_years) * TICKS_PER_YEAR;
        young && (b.hunger > lh.distress || b.thirst > lh.distress || b.level(Need::Cold) > lh.distress)
    }

    /// What one agent perceives now.
    pub fn observe(&self, id: EntityId) -> Option<Observation> {
        let seen = self.seen_agents();
        self.observe_with(id, &seen, &CellCache::default())
    }

    /// Sight radius of an agent now: its daylight sight, the light, and
    /// what illness takes from it (never below one cell).
    fn sight_now(&self, id: EntityId, life: &Life) -> i32 {
        let loss = self.state.health.get(id).map_or(0, |h| h.sight_loss(&self.config.catalog));
        let full = self.full_sight(life);
        let lit = match self.now.light {
            0..100 => full.min(1),
            100..300 => full.min(2),
            _ => full,
        };
        (lit - i32::from(loss)).max(1)
    }

    /// How every agent looks to others this tick, in id order (worked out
    /// once for all observers).
    fn seen_agents(&self) -> Vec<(Pos, AgentObs)> {
        let lh = &self.config.catalog.life;
        let tick = self.state.tick;
        let visible_from = u64::from(lh.pregnancy_visible_days);
        self.state
            .pos
            .iter()
            .map(|(other, p)| {
                let ol = self.state.life.get(other);
                let or = self.state.reproduction.get(other);
                let seen = AgentObs {
                    id: other,
                    dx: 0,
                    dy: 0,
                    asleep: matches!(self.state.activity.get(other), Some(Activity::Asleep { .. })),
                    visibly_ill: self.state.health.get(other).is_some_and(Health::visibly_ill),
                    life_stage: ol.map_or(LifeStage::Adult, |l| l.stage(tick, &lh.stages)),
                    sex: ol.map_or(Sex::Female, |l| l.sex),
                    carried: or.is_some_and(|r| r.carried_by.is_some()),
                    distress: self.in_distress(other),
                    pregnant_visible: or
                        .and_then(|r| r.pregnancy.as_ref())
                        .is_some_and(|p| p.day(tick) >= visible_from),
                    nursed: or.and_then(|r| r.nursed).is_some_and(|(at, _)| at + 1 == tick),
                };
                (*p, seen)
            })
            .collect()
    }

    /// What one cell shows now (offsets left at zero).
    fn cell_now(&self, idx: usize, record: Option<&PlantRecord>) -> CellObs {
        let env = self.env();
        let now = &self.now;
        let depth = env.water_depth(now, idx);
        CellObs {
            dx: 0,
            dy: 0,
            elevation: self.terrain.elevation_at(idx),
            water: depth > 0,
            water_depth_dm: depth,
            frozen: frozen_at(now, depth),
            stagnant: stagnant_at(now, depth),
            snow: snow_at(now, depth),
            shade: env.shade(idx) > 0,
            species: self.terrain.species_at(idx),
            food: env.food_with(record, self.state.regrowth_percent, now, idx),
        }
    }

    /// The cells every awake agent sees this tick, worked out once: agents
    /// keep together, so most cells are seen by several. Empty when they
    /// are spread too far for a shared box to pay.
    fn cell_cache(&self) -> CellCache {
        let t = &self.terrain;
        let mut seen = 0i64;
        let mut bbox: Option<(i32, i32, i32, i32)> = None;
        for (id, pos) in self.state.pos.iter() {
            if matches!(self.state.activity.get(id), Some(Activity::Asleep { .. })) {
                continue;
            }
            let Some(life) = self.state.life.get(id) else { continue };
            let r = self.sight_now(id, life);
            let (x0, x1) = ((pos.x - r).max(0), (pos.x + r).min(t.width() as i32 - 1));
            let (y0, y1) = ((pos.y - r).max(0), (pos.y + r).min(t.height() as i32 - 1));
            seen += i64::from(x1 - x0 + 1) * i64::from(y1 - y0 + 1);
            bbox = Some(bbox.map_or((x0, x1, y0, y1), |(a, b, c, d)| (a.min(x0), b.max(x1), c.min(y0), d.max(y1))));
        }
        let Some((x0, x1, y0, y1)) = bbox else { return CellCache::default() };
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        if i64::from(w) * i64::from(h) > seen {
            return CellCache::default();
        }
        let mut cells = Vec::with_capacity((w * h) as usize);
        for y in y0..=y1 {
            // The plant records of a row are read in one pass.
            let (lo, hi) = (t.idx(x0, y) as u32, t.idx(x1, y) as u32);
            let mut records = self.state.plants.range(lo..=hi).peekable();
            for x in x0..=x1 {
                let idx = t.idx(x, y);
                let record = records.next_if(|(i, _)| **i as usize == idx).map(|(_, r)| r);
                cells.push(self.cell_now(idx, record));
            }
        }
        CellCache { x0, y0, w, h, cells }
    }

    /// What one agent perceives now, from what all agents look like and
    /// the cells seen this tick.
    fn observe_with(&self, id: EntityId, seen: &[(Pos, AgentObs)], cache: &CellCache) -> Option<Observation> {
        let pos = *self.state.pos.get(id)?;
        let body = self.state.body.get(id)?;
        let life = self.state.life.get(id)?;
        let repro = self.state.reproduction.get(id).cloned().unwrap_or_default();
        let asleep = matches!(self.state.activity.get(id), Some(Activity::Asleep { .. }));
        let now = &self.now;
        let catalog = &self.config.catalog;
        let lh = &catalog.life;
        let tick = self.state.tick;
        let health = self.state.health.get(id);
        let feeling = health.map(|h| h.feeling(catalog, tick)).unwrap_or_default();
        let r = self.sight_now(id, life);
        let cry = i32::from(lh.cry_radius);
        let mut cells = Vec::new();
        let mut others = Vec::new();
        if !asleep {
            let t = &self.terrain;
            let (x0, x1) = ((pos.x - r).max(0), (pos.x + r).min(t.width() as i32 - 1));
            cells.reserve(((x1 - x0 + 1) * (2 * r + 1)) as usize);
            for dy in -r..=r {
                let y = pos.y + dy;
                if y < 0 || y >= t.height() as i32 {
                    continue;
                }
                if let Some(row) = cache.row(x0, x1, y) {
                    cells.extend(row.iter().zip(x0..=x1).map(|(c, x)| CellObs {
                        dx: (x - pos.x) as i8,
                        dy: dy as i8,
                        ..*c
                    }));
                    continue;
                }
                // The plant records of a row are read in one pass.
                let (lo, hi) = (t.idx(x0, y) as u32, t.idx(x1, y) as u32);
                let mut records = self.state.plants.range(lo..=hi).peekable();
                for x in x0..=x1 {
                    let idx = t.idx(x, y);
                    let record = records.next_if(|(i, _)| **i as usize == idx).map(|(_, r)| r);
                    cells.push(CellObs { dx: (x - pos.x) as i8, dy: dy as i8, ..self.cell_now(idx, record) });
                }
            }
        }
        // O(n²) is fine for tens of agents; a spatial grid comes with crowds.
        // Awake, the agent sees those in sight and hears young children
        // crying within the cry radius; asleep, it only hears the crying.
        for (p, o) in seen {
            let (dx, dy) = (p.x - pos.x, p.y - pos.y);
            let d = dx.abs().max(dy.abs());
            if o.id == id || (d > r || asleep) && d > cry {
                continue;
            }
            if (d > r || asleep) && !o.distress {
                continue;
            }
            others.push(AgentObs { dx: dx as i8, dy: dy as i8, ..*o });
        }
        let last = |at: Tick| at + 1 == tick;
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
            core_temp: body.core_temp(),
            felt_temp: body.felt,
            wet: body.wet,
            light: now.light,
            asleep,
            malaise: feeling.malaise,
            pain: feeling.pain,
            fever: feeling.fever,
            nausea: feeling.nausea,
            sex: life.sex,
            life_stage: life.stage(tick, &lh.stages),
            size: lh.size(life.age(tick)).min(1000) as u16,
            pregnant: repro.pregnancy.as_ref().is_some_and(|p| p.day(tick) >= u64::from(lh.pregnancy_felt_days)),
            lactating: repro.is_lactating(),
            carrying: repro.carrying,
            carried_by: repro.carried_by,
            nursed_by: repro.nursed.filter(|(at, _)| last(*at)).map(|(_, by)| by),
            fed: repro.fed.filter(|(at, _, _)| last(*at)).map(|(_, by, species)| FedObs { by, species }),
            mated: repro.last_mated.is_some_and(last),
            temperament: Temperament {
                curiosity: life.genome.trait_of(lh, GeneEffect::Curiosity),
                sociability: life.genome.trait_of(lh, GeneEffect::Sociability),
                fearfulness: life.genome.trait_of(lh, GeneEffect::Fearfulness),
            },
            cells,
            others,
        })
    }

    /// Observations of all living agents, in ascending id order.
    pub fn observations(&self) -> Vec<Observation> {
        let seen = self.seen_agents();
        let cache = self.cell_cache();
        self.state.body.ids().filter_map(|id| self.observe_with(id, &seen, &cache)).collect()
    }

    /// Statistics of the calendar day of the last tick run, with body and
    /// food values as they are now. Meant to be called right after the
    /// last tick of a calendar day.
    pub fn day_stats(&self) -> DayStats {
        let last = self.state.tick.saturating_sub(1);
        let day = self.calendar.day(last);
        let mut deaths: BTreeMap<DeathCause, u32> = BTreeMap::new();
        let mut death_ages: BTreeMap<(DeathCause, u8), u32> = BTreeMap::new();
        for d in self.state.dead.iter().rev() {
            let died_on = self.calendar.day(d.died);
            if died_on < day {
                break;
            }
            if died_on == day {
                *deaths.entry(d.cause).or_default() += 1;
                *death_ages.entry((d.cause, death_band(d.age / TICKS_PER_YEAR))).or_default() += 1;
            }
        }
        let lh = &self.config.catalog.life;
        let (mut stages, mut pyramid) = (vec![[0u32; 2]; LifeStage::ALL.len()], vec![[0u32; 2]; PYRAMID_BANDS]);
        let mut max_generation = 0;
        for (_, l) in self.state.life.iter() {
            let age = l.age(last);
            stages[l.stage(last, &lh.stages).index()][l.sex.index()] += 1;
            pyramid[pyramid_band(age / TICKS_PER_YEAR)][l.sex.index()] += 1;
            max_generation = max_generation.max(l.generation);
        }
        let repro = || self.state.reproduction.iter().map(|(_, r)| r);
        let bodies = || self.state.body.iter().map(|(_, b)| b);
        // Food as on the day's last tick: the clock already shows the next day.
        let (food, food_extra) = self.food_by_species_at(&self.climate.now(&self.calendar, last));
        let weather = *self.climate.day(day as i64);
        let (mut water_cells, mut frozen_cells) = (0u32, 0u32);
        for idx in 0..self.terrain.cells() {
            let depth = self.terrain.basin_depth_at(idx).saturating_sub(weather.water_drop);
            if depth > 0 {
                water_cells += 1;
                if weather.frost && depth < crate::env::FREEZE_DEPTH_DM {
                    frozen_cells += 1;
                }
            }
        }
        let diseases = self.config.catalog.diseases.len();
        let (mut sick, mut incubating, mut immune) = (vec![0u32; diseases], vec![0u32; diseases], vec![0u32; diseases]);
        let (mut sick_agents, mut injured) = (0u32, 0u32);
        for (_, h) in self.state.health.iter() {
            for i in &h.illnesses {
                let slot = match i.stage {
                    Stage::Incubating { .. } => &mut incubating,
                    Stage::Sick { .. } => &mut sick,
                    Stage::Immune { .. } => &mut immune,
                };
                if let Some(n) = slot.get_mut(usize::from(i.disease)) {
                    *n += 1;
                }
            }
            sick_agents += u32::from(h.is_sick());
            injured += u32::from(h.injury.is_some());
        }
        let ages = || self.state.life.iter().map(|(_, l)| l.age(last));
        let counts = &self.state.day_counts;
        DayStats {
            day,
            date: SimTime::from_calendar_day(day),
            alive: self.alive() as u32,
            deaths: deaths.into_iter().collect(),
            births: counts.births_female + counts.births_male,
            hunger: Spread::of(bodies().map(|b| i64::from(b.hunger))),
            thirst: Spread::of(bodies().map(|b| i64::from(b.thirst))),
            energy: Spread::of(bodies().map(|b| i64::from(b.energy))),
            health: Spread::of(bodies().map(|b| i64::from(b.health))),
            core_temp: Spread::of(bodies().map(|b| i64::from(b.core_temp()))),
            critical: bodies().filter(|b| b.critical.iter().any(Option::is_some)).count() as u32,
            food,
            food_extra,
            eaten: self.state.eaten.clone(),
            water_cells,
            frozen_cells,
            snow_cover: weather.snow_cover,
            temp_min: weather.min,
            temp_mean: weather.mean,
            temp_max: weather.max,
            rain_mm: weather.rain_mm,
            weather: weather.kind,
            sick,
            incubating,
            immune,
            infections: counts.infections.clone(),
            recoveries: counts.recoveries.clone(),
            sick_agents,
            injured,
            injuries: counts.injuries,
            age_days: Spread::of(ages().map(|a| (a / TICKS_PER_DAY) as i64)),
            elders: ages().filter(|a| *a >= lh.stages.elder_ticks()).count() as u32,
            births_by_sex: [counts.births_female, counts.births_male],
            twin_births: counts.twin_births,
            miscarriages: counts.miscarriages,
            maternal_deaths: counts.maternal_deaths,
            pregnant: repro().filter(|r| r.pregnancy.is_some()).count() as u32,
            nursing_mothers: repro().filter(|r| r.is_lactating()).count() as u32,
            stages,
            pyramid,
            max_generation,
            death_ages: death_ages.into_iter().map(|((c, b), n)| (c, b, n)).collect(),
            first_births: counts.first_births,
            first_birth_age_days: counts.first_birth_age_days,
            birth_intervals: counts.birth_intervals,
            birth_interval_days: counts.birth_interval_days,
        }
    }
}

/// Cells seen this tick, in a box over all awake agents' sight (empty: not
/// worked out).
#[derive(Default)]
struct CellCache {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    cells: Vec<CellObs>,
}

impl CellCache {
    /// Cells `x0..=x1` of row `y`, if the box holds them.
    fn row(&self, x0: i32, x1: i32, y: i32) -> Option<&[CellObs]> {
        let (rx, ry) = (x0 - self.x0, y - self.y0);
        if self.cells.is_empty() || rx < 0 || ry < 0 || ry >= self.h || x1 - self.x0 >= self.w {
            return None;
        }
        let start = (ry * self.w + rx) as usize;
        self.cells.get(start..start + (x1 - x0 + 1) as usize)
    }
}
