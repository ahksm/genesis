//! The world: state, the ordered rule systems of one tick, observations,
//! daily statistics and the state hash.
//!
//! The ground has no edge. It is made chunk by chunk by a [`ChunkSource`]
//! and never stored; the state holds only what differs from it (plant
//! records, by chunk) and what has been seen (the discovery map).

use crate::chunk::{BaseCache, CHUNK, CHUNK_CELLS, ChunkBase, ChunkPos, ChunkSource, MAX_COORD, chunk_of};
use crate::climate::{ClimateTable, Now};
use crate::ecs::Store;
use crate::env::{Env, Ground, frozen_at, snow_at, stagnant_at};
use crate::event::{DeathCause, Event, EventKind, Need};
use crate::flora::{ChunkDelta, FloraTable, PlantRecord, hour_end_at_or_before};
use crate::health::{DayCounts, Health, Stage};
use crate::hearing::{self, Ear};
use crate::ids::{EntityId, EventId};
use crate::input::{Dir, TickInputs};
use crate::life::{GeneEffect, Genome, Sex};
use crate::lifecycle::{LifeStage, draw_adult_age};
use crate::matter::{Hands, PatchMatter, Piece};
use crate::numbers::RuleNumbers;
use crate::obs::{
    AgentObs, CellObs, DeathSeen, FarKind, FarObs, FedObs, HarmSeen, HeardObs, HormoneObs, Observation, PieceObs,
    SoundKind, Temperament,
};
use crate::params::{CORE_NORMAL, NEED_MAX, Preset, WorldConfig};
use crate::reproduction::{Lactation, Reproduction, founder_draw, max_health};
use crate::rng::{Subsystem, below, stream};
use crate::sight::{self, Look};
use crate::signal::{Band, Db10, SignalField, SoundSource, WorldCover};
use crate::stats::{DayStats, PYRAMID_BANDS, Spread, death_band, pyramid_band};
use crate::systems::{Events, SYSTEMS, Scratch, Tuning, WorldMut, discover, refresh_active};
use crate::terrain::{Patch, START_CHUNKS, START_SHORE, START_SIDE, find_start, peak_units, source_of};
use crate::time::{Calendar, SimTime, TICKS_PER_DAY, TICKS_PER_YEAR, Tick};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub use crate::env::WADE_DEPTH_DM;

/// BLAKE3 hash of the canonical state bytes.
pub type StateHash = [u8; 32];

/// Most food one patch can hold, including food added by the operator.
pub const MAX_CELL_FOOD: u16 = 250;
/// Most living agents for [`crate::WorldCommand::SpawnAgent`]: the operator adds
/// none beyond it. Founders follow the config and may be more.
pub const MAX_AGENTS: usize = 1000;

/// Most pieces lying on a patch that an observation lists.
pub const PIECES_SEEN: usize = 32;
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
    /// It took a step in the last tick: others see the motion (`sight.rs`).
    pub moved: bool,
    /// It ate (or was given a bite) in the last tick, and it lay (asleep or
    /// resting): others close by see it (`harm.rs`).
    pub ate: bool,
    pub lying: bool,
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
            moved: false,
            ate: false,
            lying: false,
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

/// What has been seen of one chunk: operator knowledge, for the map of the
/// discovered ground. No rule and no observation reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovery {
    /// When the chunk was first seen, and by whom (the lowest id among
    /// those who saw it in that tick).
    pub tick: Tick,
    pub by: EntityId,
    /// The blocks (8 × 8 patches) seen so far: row `by`, bit `bx`.
    pub blocks: [u8; 8],
}

impl Discovery {
    /// Block `(bx, by)` of the chunk (each `0..8`) has been seen.
    pub fn block(&self, bx: usize, by: usize) -> bool {
        self.blocks[by] >> bx & 1 == 1
    }

    /// Blocks seen, `0..=64`.
    pub fn count(&self) -> u32 {
        self.blocks.iter().map(|row| row.count_ones()).sum()
    }
}

/// Everything that changes during a run. The ground, weather and plant
/// growth are not here: they are pure functions of the config. Field order
/// is part of the snapshot format and, through `HashedState`, of the hash.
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
    /// The patch the founders were placed around: «старт» of the page.
    pub start: Pos,
    /// What differs from the untouched ground, by chunk: the patches whose
    /// food is not what their plant gives untouched. A chunk with nothing
    /// to store has no entry.
    pub chunks: BTreeMap<ChunkPos, ChunkDelta>,
    /// The ground somebody has seen, by chunk.
    pub discovered: BTreeMap<ChunkPos, Discovery>,
    /// North-west chunk of the census window: the 2 × 2 chunks around the
    /// group that the daily food and water numbers refer to.
    pub census: ChunkPos,
    /// The stored chunk the hourly sweep settled last.
    pub sweep: ChunkPos,
    /// Plant growth in per cent of normal.
    pub regrowth_percent: u16,
    /// Units eaten since the world began, by species index; the last entry
    /// is operator food.
    pub eaten: Vec<u64>,
    /// Infections, recoveries, injuries and births of the current calendar day.
    pub day_counts: DayCounts,
    pub dead: Vec<DeadAgent>,
    /// Pieces of matter that somebody took from a stock or made
    /// (`docs/design/material-culture.md`).
    pub pieces: Store<Piece>,
    /// What agents hold. Only agents holding something have an entry.
    pub hands: Store<Hands>,
    /// Matter of the patches that differs from the untouched ground, by
    /// patch `(x, y)`. A patch with nothing taken and nothing lying there
    /// has no entry.
    pub matter: BTreeMap<(i32, i32), PatchMatter>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldError {
    BadConfig(String),
    NoLand,
    TickMismatch {
        expected: Tick,
        got: Tick,
    },
    BadState(&'static str),
    /// The running hashes of the chunks no longer match the chunks.
    Roots,
}

impl core::fmt::Display for WorldError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WorldError::BadConfig(m) => write!(f, "неверные настройки мира: {m}"),
            WorldError::NoLand => write!(f, "в стартовой местности нет суши"),
            WorldError::TickMismatch { expected, got } => {
                write!(f, "ожидался такт {expected}, пришёл ввод для такта {got}")
            }
            WorldError::BadState(m) => write!(f, "повреждённое состояние мира: {m}"),
            WorldError::Roots => {
                write!(f, "внутренняя ошибка: контрольная сумма участков не сошлась, мир остановлен")
            }
        }
    }
}

impl std::error::Error for WorldError {}

/// Hash contexts of one stored chunk, one discovery entry and the chain of
/// the dead.
const CHUNK_HASH: &str = "genesis.chunk.v1";
const SEEN_HASH: &str = "genesis.seen.v1";
const DEAD_HASH: &str = "genesis.dead.v1";

/// A set hash over entries keyed by chunk: the sum, in four wrapping
/// 64-bit lanes, of one BLAKE3 digest per entry. A changed entry costs one
/// subtraction and one addition, and no order is involved. It guards
/// against accidents, not against a forger: `verify` replays from genesis.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct SetRoot {
    sum: [u64; 4],
    entries: BTreeMap<ChunkPos, [u64; 4]>,
}

fn entry_digest<T: Serialize>(context: &str, pos: ChunkPos, entry: &T) -> [u64; 4] {
    let mut h = blake3::Hasher::new_derive_key(context);
    h.update(&pos.cx.to_le_bytes());
    h.update(&pos.cy.to_le_bytes());
    h.update(&postcard::to_allocvec(entry).expect("an entry serializes"));
    let bytes: [u8; 32] = h.finalize().into();
    core::array::from_fn(|lane| {
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes[lane * 8..lane * 8 + 8]);
        u64::from_le_bytes(word)
    })
}

impl SetRoot {
    fn of<T: Serialize>(context: &str, entries: &BTreeMap<ChunkPos, T>) -> Self {
        let mut root = Self::default();
        for (pos, entry) in entries {
            root.set(*pos, Some(entry_digest(context, *pos, entry)));
        }
        root
    }

    /// Puts the digest of an entry in place of the one it had (`None`: the
    /// entry is gone).
    fn set(&mut self, pos: ChunkPos, digest: Option<[u64; 4]>) {
        let before = match digest {
            Some(d) => self.entries.insert(pos, d),
            None => self.entries.remove(&pos),
        };
        for lane in 0..4 {
            self.sum[lane] =
                self.sum[lane].wrapping_sub(before.map_or(0, |d| d[lane])).wrapping_add(digest.map_or(0, |d| d[lane]));
        }
    }

    fn bytes(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        for (lane, word) in self.sum.iter().enumerate() {
            out[lane * 8..lane * 8 + 8].copy_from_slice(&word.to_le_bytes());
        }
        out
    }
}

fn dead_link(before: &[u8; 32], entry: &DeadAgent) -> [u8; 32] {
    let mut h = blake3::Hasher::new_derive_key(DEAD_HASH);
    h.update(before);
    h.update(&postcard::to_allocvec(entry).expect("a dead agent serializes"));
    h.finalize().into()
}

pub struct World {
    config: WorldConfig,
    /// Core numbers of the registry that are not in the config.
    numbers: RuleNumbers,
    config_digest: [u8; 32],
    /// Where the untouched ground comes from, and the bases made so far.
    /// Neither is stored or hashed.
    source: Arc<dyn ChunkSource>,
    cache: BaseCache,
    calendar: Calendar,
    climate: ClimateTable,
    flora: FloraTable,
    now: Now,
    state: WorldState,
    /// Running hashes of `state.chunks`, `state.discovered` and
    /// `state.dead`, kept up to date by `step`.
    chunks_root: SetRoot,
    seen_root: SetRoot,
    dead_digest: [u8; 32],
    dead_hashed: usize,
    scratch: Scratch,
    /// What the untouched ground shows today, kept between observations
    /// (a cache of a pure function of the config and the day: not state).
    seen_ground: Mutex<GroundMemo>,
    /// Sound, odour, smoke and light of the running tick (`signal.rs`).
    /// Not stored or hashed: nothing emits into it yet, so it is empty.
    signals: SignalField,
}

/// A world on a ground pack cannot be made by the core alone.
fn needs_pack() -> WorldError {
    WorldError::BadConfig("мир стоит на пакете местности: его открывает оболочка вместе с пакетом".into())
}

/// Digest of the config and of the registry numbers beside it. A world
/// with the default numbers has the digest it had before the registry.
fn config_digest(config: &WorldConfig, numbers: &RuleNumbers) -> [u8; 32] {
    let mut bytes = postcard::to_allocvec(config).expect("config serializes");
    if *numbers == RuleNumbers::default() {
        return blake3::derive_key("genesis.config.v1", &bytes);
    }
    bytes.extend(postcard::to_allocvec(numbers).expect("numbers serialize"));
    blake3::derive_key("genesis.config.v1+numbers.v1", &bytes)
}

/// What the state hash covers: the state, with the three parts that grow
/// (stored chunks, the discovery map, the dead) replaced by their count
/// and running hash, so that a tick hashes only what it changed. Field
/// order is part of the hash format.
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
    start: Pos,
    chunks_len: u32,
    chunks_root: [u8; 32],
    discovered_len: u32,
    discovered_root: [u8; 32],
    census: ChunkPos,
    sweep: ChunkPos,
    regrowth_percent: u16,
    eaten: &'a [u64],
    day_counts: &'a DayCounts,
    dead_len: u32,
    dead_digest: &'a [u8; 32],
    pieces: &'a Store<Piece>,
    hands: &'a Store<Hands>,
    matter: &'a BTreeMap<(i32, i32), PatchMatter>,
}

/// A chunk position that coordinates within [`MAX_COORD`] (and a command
/// radius beyond) can reach.
fn chunk_in_range(pos: ChunkPos) -> bool {
    let limit = (MAX_COORD / CHUNK + 1) as u32;
    pos.cx.unsigned_abs() <= limit && pos.cy.unsigned_abs() <= limit
}

fn pos_in_range(p: Pos) -> bool {
    p.x.unsigned_abs() <= MAX_COORD as u32 && p.y.unsigned_abs() <= MAX_COORD as u32
}

/// Sight radius of an agent now: the world's daylight sight plus its sight
/// gene, cut by the light, minus what illness takes (never below one patch).
pub(crate) fn sight_now(config: &WorldConfig, now: &Now, life: &Life, health: Option<&Health>) -> i32 {
    let gene = life.genome.effect_rounded(&config.catalog.life, GeneEffect::Sight);
    let full = (i32::from(config.sight_radius) + gene).clamp(1, 16);
    let lit = match now.light {
        0..100 => full.min(1),
        100..300 => full.min(2),
        _ => full,
    };
    let loss = health.map_or(0, |h| h.sight_loss(&config.catalog));
    (lit - i32::from(loss)).max(1)
}

/// Food and water of a window of 2 × 2 chunks (the census window of the
/// daily statistics, or the start window of an audit).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowStats {
    /// Edible units now, by species index.
    pub food: Vec<u64>,
    /// Operator food.
    pub food_extra: u64,
    /// Units at the peak of a normal year, by species index.
    pub food_peak: Vec<u64>,
    /// Patches that hold water at the wettest level, patches with water
    /// today (frozen or not) and with ice today.
    pub basin_cells: u32,
    pub water_cells: u32,
    pub frozen_cells: u32,
}

impl World {
    fn build(config: WorldConfig, source: Box<dyn ChunkSource>, state: WorldState) -> Result<World, WorldError> {
        config.validate().map_err(WorldError::BadConfig)?;
        if *source.spec() != config.terrain {
            return Err(WorldError::BadConfig("источник местности не тот, что записан в настройках мира".into()));
        }
        let calendar = Calendar::new(config.start);
        let preset = config.catalog.climate(&config.climate).expect("validated");
        let mut climate = ClimateTable::new(preset, config.seed, config.rng_salt, calendar.day(0));
        let today = calendar.day(state.tick);
        climate.ensure(today + 1);
        let mut flora = FloraTable::new(&config.catalog, &climate, calendar.day(0));
        flora.ensure(&climate, today + 1);
        let now = climate.now(&calendar, state.tick);
        let (seed, salt) = (config.seed, config.rng_salt);
        let mut world = World {
            chunks_root: SetRoot::of(CHUNK_HASH, &state.chunks),
            seen_root: SetRoot::of(SEEN_HASH, &state.discovered),
            dead_digest: [0; 32],
            dead_hashed: 0,
            config_digest: config_digest(&config, &RuleNumbers::default()),
            numbers: RuleNumbers::default(),
            config,
            source: Arc::from(source),
            cache: BaseCache::default(),
            calendar,
            climate,
            flora,
            now,
            state,
            scratch: Scratch::default(),
            seen_ground: Mutex::default(),
            signals: SignalField::new(seed, salt),
        };
        world.signals.set_air(&world.now);
        world.sync_hashes();
        world.wake();
        Ok(world)
    }

    /// Works out which chunks are active and makes their ground, without
    /// settling them: the active chunks of a saved world were settled
    /// before it was saved, and a new world stores nothing.
    fn wake(&mut self) {
        let mut ground = Ground::new(&*self.source, &mut self.cache, &self.config.catalog, self.state.tick);
        refresh_active(&self.state, &mut self.scratch, &mut ground);
        self.scratch.forget_woke();
    }

    /// Brings the running hashes up to date with what the scratch marks as
    /// changed, and with the dead added since.
    fn sync_hashes(&mut self) {
        for pos in &self.scratch.dirty_chunks {
            let digest = self.state.chunks.get(pos).map(|delta| entry_digest(CHUNK_HASH, *pos, delta));
            self.chunks_root.set(*pos, digest);
        }
        for pos in &self.scratch.dirty_seen {
            let digest = self.state.discovered.get(pos).map(|seen| entry_digest(SEEN_HASH, *pos, seen));
            self.seen_root.set(*pos, digest);
        }
        for entry in &self.state.dead[self.dead_hashed..] {
            self.dead_digest = dead_link(&self.dead_digest, entry);
        }
        self.dead_hashed = self.state.dead.len();
    }

    /// The running hashes equal the hashes worked out anew from the
    /// entries. A sum kept up to date does not heal by itself, so the
    /// runtime asks this whenever it writes a snapshot.
    pub fn check_roots(&self) -> Result<(), WorldError> {
        let chunks = SetRoot::of(CHUNK_HASH, &self.state.chunks);
        let seen = SetRoot::of(SEEN_HASH, &self.state.discovered);
        let dead = self.state.dead.iter().fold([0; 32], |d, entry| dead_link(&d, entry));
        if chunks == self.chunks_root && seen == self.seen_root && dead == self.dead_digest {
            Ok(())
        } else {
            Err(WorldError::Roots)
        }
    }

    /// Creates a world at tick 0 and returns the events of its creation.
    /// The founders start in the first window of 2 × 2 chunks around the
    /// origin that is like the map the balance was made on
    /// ([`crate::terrain::find_start`]).
    pub fn genesis(config: WorldConfig) -> Result<(World, Vec<Event>), WorldError> {
        config.validate().map_err(WorldError::BadConfig)?;
        let source = source_of(&config.terrain, config.seed).ok_or_else(needs_pack)?;
        World::genesis_on(config, source)
    }

    /// [`World::genesis`] on ground from `source` (a ground pack the shell
    /// has opened): the start window is searched on that ground.
    pub fn genesis_on(config: WorldConfig, source: Box<dyn ChunkSource>) -> Result<(World, Vec<Event>), WorldError> {
        config.validate().map_err(WorldError::BadConfig)?;
        let window = find_start(&*source, &config).chunk;
        World::with_source(config, source, window)
    }

    /// Creates a world at tick 0 whose founders start in the window of
    /// 2 × 2 chunks with the north-west chunk `window` (for a caller that
    /// has run the search itself and reports its verdict).
    pub fn genesis_at(config: WorldConfig, window: ChunkPos) -> Result<(World, Vec<Event>), WorldError> {
        let source = source_of(&config.terrain, config.seed).ok_or_else(needs_pack)?;
        World::with_source(config, source, window)
    }

    /// Creates a world at tick 0 on ground from `source`, the founders in
    /// the window whose north-west chunk is `window`. Tests use it with a
    /// flat source; a world made this way is reloaded with
    /// [`World::from_state_with_source`].
    pub fn with_source(
        config: WorldConfig,
        source: Box<dyn ChunkSource>,
        window: ChunkPos,
    ) -> Result<(World, Vec<Event>), WorldError> {
        if !chunk_in_range(window) {
            return Err(WorldError::BadConfig("стартовая местность за пределом координат".into()));
        }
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
            start: Pos { x: 0, y: 0 },
            chunks: BTreeMap::new(),
            discovered: BTreeMap::new(),
            census: window,
            sweep: ChunkPos { cy: 0, cx: 0 },
            regrowth_percent: 100,
            eaten: vec![0; config.catalog.plants.len() + 1],
            day_counts: DayCounts::new(config.catalog.diseases.len()),
            dead: Vec::new(),
            pieces: Store::default(),
            hands: Store::default(),
            matter: BTreeMap::new(),
        };
        let mut world = World::build(config, source, state)?;
        let events = world.spawn_founders(window)?;
        Ok((world, events))
    }

    /// Rebuilds a world from a saved state.
    pub fn from_state(config: WorldConfig, state: WorldState) -> Result<World, WorldError> {
        config.validate().map_err(WorldError::BadConfig)?;
        let source = source_of(&config.terrain, config.seed).ok_or_else(needs_pack)?;
        World::from_state_with_source(config, source, state)
    }

    /// Rebuilds a world from a saved state on ground from `source`. Only
    /// the active chunks are generated.
    pub fn from_state_with_source(
        config: WorldConfig,
        source: Box<dyn ChunkSource>,
        state: WorldState,
    ) -> Result<World, WorldError> {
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
        let stored = |d: &ChunkDelta| !d.plants.is_empty() && d.plants.keys().all(|li| usize::from(*li) < CHUNK_CELLS);
        if state.chunks.iter().any(|(pos, delta)| !chunk_in_range(*pos) || !stored(delta)) {
            return Err(WorldError::BadState("записи о еде не совпадают с участками местности"));
        }
        let seen = |d: &Discovery| d.by.0 < state.next_entity && d.tick <= state.tick;
        if state.discovered.iter().any(|(pos, d)| !chunk_in_range(*pos) || !seen(d)) {
            return Err(WorldError::BadState("карта открытой местности повреждена"));
        }
        if !chunk_in_range(state.census) || !chunk_in_range(state.sweep) || !pos_in_range(state.start) {
            return Err(WorldError::BadState("отметки местности за пределом координат"));
        }
        if state.pos.iter().any(|(_, p)| !pos_in_range(*p)) {
            return Err(WorldError::BadState("агент за пределом координат"));
        }
        let complete = |id| {
            state.pos.contains(id)
                && state.health.contains(id)
                && state.life.contains(id)
                && state.reproduction.contains(id)
        };
        let genes = config.catalog.life.genes.len();
        let fits = |g: &Genome| g.alleles.len() == genes && g.noise.len() == genes;
        if state.life.iter().any(|(_, l)| !fits(&l.genome)) {
            return Err(WorldError::BadState("гены агентов не совпадают с каталогом"));
        }
        if state.body.ids().any(|id| !complete(id) || id.0 >= state.next_entity) {
            return Err(WorldError::BadState("компоненты агентов не совпадают"));
        }
        crate::matter::check_state(&state, config.catalog.substances.len(), config.catalog.stocks.len())
            .map_err(WorldError::BadState)?;
        World::build(config, source, state)
    }

    pub fn config(&self) -> &WorldConfig {
        &self.config
    }

    /// The same world run with other registry numbers (those not in the
    /// config). Meant for a world just made or loaded, before its next
    /// tick: the numbers are bound into the state hash.
    pub fn with_numbers(mut self, numbers: RuleNumbers) -> World {
        self.config_digest = config_digest(&self.config, &numbers);
        self.numbers = numbers;
        self
    }

    /// The registry numbers this world runs with (those not in the config).
    pub fn numbers(&self) -> &RuleNumbers {
        &self.numbers
    }

    /// Where the untouched ground comes from.
    pub fn source(&self) -> &dyn ChunkSource {
        &*self.source
    }

    /// The same source, shared (for a view that makes the ground of the
    /// same world on its own).
    pub fn shared_source(&self) -> Arc<dyn ChunkSource> {
        Arc::clone(&self.source)
    }

    /// The generated bases held now (not stored, not hashed).
    pub fn cache(&self) -> &BaseCache {
        &self.cache
    }

    /// The active chunks: those near a living agent, in map order.
    pub fn active_chunks(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.scratch.active.iter().copied()
    }

    /// The numbers of the chunk life cycle this world runs with.
    pub fn tuning(&self) -> Tuning {
        self.scratch.tuning
    }

    /// Runs the world with other numbers of the chunk life cycle. The food
    /// any rule reads stays the same (tests compare); what is kept in
    /// store, and so the state hash, may differ.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        self.scratch = Scratch::with(tuning);
        self.wake();
    }

    /// Keeps up to `extra` generated bases beside the active ones (the
    /// default is [`crate::chunk::BASE_CACHE_EXTRA`]). Invisible: the world
    /// goes through the same states with any number.
    pub fn set_cache_extra(&mut self, extra: usize) {
        self.cache = BaseCache::new(extra);
        self.scratch = Scratch::with(self.scratch.tuning);
        self.wake();
    }

    /// Generates the ground of a chunk ahead of its use. Invisible, like
    /// everything about the cache.
    pub fn warm(&mut self, pos: ChunkPos) {
        self.cache.load(pos, self.state.tick, &*self.source, &self.config.catalog);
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
        Env { config: &self.config, climate: &self.climate, flora: &self.flora, calendar: self.calendar }
    }

    /// Hash of the full state, bound to the rules version and the config
    /// (which includes the catalog and the source of the ground). Stored
    /// chunks, the discovery map and the dead enter through their running
    /// hashes, so a tick that leaves them alone does not hash them again.
    pub fn state_hash(&self) -> StateHash {
        let mut h = blake3::Hasher::new_derive_key("genesis.state.v3");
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
            start: s.start,
            chunks_len: s.chunks.len() as u32,
            chunks_root: self.chunks_root.bytes(),
            discovered_len: s.discovered.len() as u32,
            discovered_root: self.seen_root.bytes(),
            census: s.census,
            sweep: s.sweep,
            regrowth_percent: s.regrowth_percent,
            eaten: &s.eaten,
            day_counts: &s.day_counts,
            dead_len: s.dead.len() as u32,
            dead_digest: &self.dead_digest,
            pieces: &s.pieces,
            hands: &s.hands,
            matter: &s.matter,
        };
        let bytes = postcard::to_allocvec(&view).expect("state serializes");
        h.update(&bytes);
        h.finalize().into()
    }

    /// Places the founders inside the start window as on the bounded map
    /// the balance was made on: the centre is drawn among the land patches
    /// of the window with water within three patches, the group is
    /// scattered around it, the pair stands side by side.
    fn spawn_founders(&mut self, window: ChunkPos) -> Result<Vec<Event>, WorldError> {
        let now = self.now;
        let env = Env { config: &self.config, climate: &self.climate, flora: &self.flora, calendar: self.calendar };
        let mut ground = Ground::new(&*self.source, &mut self.cache, &self.config.catalog, 0);
        let (side, chunk) = (START_SIDE as usize, CHUNK as usize);
        // Today's water of the window, row-major.
        let mut depth = vec![0u8; side * side];
        for wy in 0..START_CHUNKS {
            for wx in 0..START_CHUNKS {
                let base = ground.base(ChunkPos { cy: window.cy + wy, cx: window.cx + wx });
                for (li, basin) in base.basin.iter().enumerate() {
                    let (x, y) = (wx as usize * chunk + li % chunk, wy as usize * chunk + li / chunk);
                    depth[y * side + x] = basin.saturating_sub(now.water_drop);
                }
            }
        }
        let mut near = vec![false; side * side];
        let reach = START_SHORE as usize;
        for i in (0..side * side).filter(|i| depth[*i] > 0 && !frozen_at(&now, depth[*i])) {
            let (x, y) = (i % side, i / side);
            for ny in y.saturating_sub(reach)..=(y + reach).min(side - 1) {
                near[ny * side + x.saturating_sub(reach)..=ny * side + (x + reach).min(side - 1)].fill(true);
            }
        }
        let land: Vec<usize> = (0..side * side).filter(|i| depth[*i] == 0).collect();
        let near_water: Vec<usize> = land.iter().copied().filter(|i| near[*i]).collect();
        let candidates = if near_water.is_empty() { &land } else { &near_water };
        if candidates.is_empty() {
            return Err(WorldError::NoLand);
        }
        let mut rng = stream(self.config.seed, 0, Subsystem::Spawn, 0, 0);
        let at = |i: usize| (window.cx * CHUNK + (i % side) as i32, window.cy * CHUNK + (i / side) as i32);
        let center = if self.source.geo().is_some() {
            // On the Earth: the land by water nearest the origin, the place
            // research names (for the lower Omo, the bank nearest the Omo I
            // site). The draw below still happens, so the stream is the same.
            let _ = below(&mut rng, candidates.len() as u32);
            *candidates
                .iter()
                .min_by_key(|i| {
                    let (x, y) = at(**i);
                    (i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y), **i)
                })
                .expect("candidates are not empty")
        } else {
            candidates[below(&mut rng, candidates.len() as u32) as usize]
        };
        let (cx, cy) = at(center);
        let start = Pos { x: cx, y: cy };

        if self.config.preset == Preset::Band {
            return Ok(self.spawn_band(start, &mut rng));
        }
        let pair = self.config.preset == Preset::Pair;
        let mut placed = Vec::new();
        for i in 0..self.config.agent_count {
            let mut pos = start;
            if pair {
                // The pair starts side by side: the woman on the chosen patch.
                if i > 0
                    && let Some(p) = Dir::ALL.iter().map(|d| d.delta()).find_map(|(dx, dy)| {
                        let p = Pos { x: cx + dx, y: cy + dy };
                        (env.water_depth(&now, &ground.patch(p)) == 0).then_some(p)
                    })
                {
                    pos = p;
                }
            } else {
                for _ in 0..64 {
                    let x = cx + below(&mut rng, 13) as i32 - 6;
                    let y = cy + below(&mut rng, 13) as i32 - 6;
                    if env.water_depth(&now, &ground.patch(Pos { x, y })) == 0 {
                        pos = Pos { x, y };
                        break;
                    }
                }
            }
            let hunger = 200_000 + below(&mut rng, 100_000);
            let thirst = 200_000 + below(&mut rng, 100_000);
            let energy = 800_000 + below(&mut rng, 200_000);
            let felt = env.air_at(&now, &ground.patch(pos)) as i16;
            placed.push((pos, Body::new(hunger, thirst, energy, felt)));
        }
        self.state.start = start;
        let mut next_event = self.state.next_event;
        let mut events = Events::new(&mut next_event, 0);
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
            let hormones = crate::endocrine::arrived(&self.config, id, sex, age_at_spawn, 0);
            self.state
                .reproduction
                .insert(id, Reproduction::arrived(&self.config.catalog.life, age_at_spawn, hormones));
            events.emit(Some(id), EventKind::Spawned { x: pos.x, y: pos.y }, None);
        }
        // What the founders see at once is on the map of the discovered
        // ground from the start.
        discover(&self.config, &self.now, &mut self.state, &mut self.scratch, &mut events);
        let out = events.into_events();
        self.state.next_event = next_event;
        self.sync_hashes();
        self.scratch.clear();
        self.wake();
        Ok(out)
    }

    /// Places the band ([`crate::band`]) around `start`: each household on
    /// its own hearth, a dry patch within three of the start; a mother
    /// holds the child she nurses.
    fn spawn_band(&mut self, start: Pos, rng: &mut crate::rng::Stream) -> Vec<Event> {
        let now = self.now;
        let members = crate::band::compose(&self.config);
        let env = Env { config: &self.config, climate: &self.climate, flora: &self.flora, calendar: self.calendar };
        let mut ground = Ground::new(&*self.source, &mut self.cache, &self.config.catalog, 0);
        let households = members.iter().map(|m| usize::from(m.household) + 1).max().unwrap_or(0);
        let mut hearths: Vec<Pos> = Vec::with_capacity(households);
        for _ in 0..households {
            let mut at = start;
            for _ in 0..64 {
                let p = Pos { x: start.x + below(rng, 7) as i32 - 3, y: start.y + below(rng, 7) as i32 - 3 };
                if env.water_depth(&now, &ground.patch(p)) == 0 {
                    at = p;
                    if !hearths.contains(&p) {
                        break;
                    }
                }
            }
            hearths.push(at);
        }
        let mut placed = Vec::with_capacity(members.len());
        for m in &members {
            let pos = hearths[usize::from(m.household)];
            let hunger = 200_000 + below(rng, 100_000);
            let thirst = 200_000 + below(rng, 100_000);
            let energy = 800_000 + below(rng, 200_000);
            let felt = env.air_at(&now, &ground.patch(pos)) as i16;
            placed.push((pos, Body::new(hunger, thirst, energy, felt)));
        }
        self.state.start = start;
        let mut next_event = self.state.next_event;
        let mut events = Events::new(&mut next_event, 0);
        let first = self.state.next_entity;
        let id_of = |i: usize| EntityId(first + i as u64);
        let life_history = &self.config.catalog.life;
        for (i, (m, (pos, mut body))) in members.iter().zip(placed).enumerate() {
            let id = id_of(i);
            self.state.next_entity += 1;
            let life = Life {
                born: 0,
                generation: 0,
                age_at_spawn: m.age,
                sex: m.sex,
                mother: m.mother.map(id_of),
                father: m.father.map(id_of),
                genome: m.genome.clone(),
            };
            body.health = max_health(&self.config, &life, 0);
            let mut hormones = crate::endocrine::arrived(&self.config, id, m.sex, m.age, 0);
            if m.nursing.is_some() {
                // A mother nursing her infant at the start is in
                // lactational amenorrhoea: no cycle, and suckling as from
                // one child fed only at the breast (1000 ‰ of its food).
                hormones.cycle = None;
                hormones.suckling = 1000;
                crate::endocrine::set_levels(&mut hormones, m.sex, false, &self.config.physiology.endocrine);
            }
            let mut r = Reproduction::arrived(life_history, m.age, hormones);
            if m.births > 0 {
                // Her deliveries before the world began; the last one is
                // put at tick 0 (ticks do not go below it).
                r.births = m.births;
                r.last_birth = Some(0);
            }
            if let Some(child) = m.nursing {
                r.lactation = Some(Lactation { since: 0, last_nursed: 0 });
                r.nursing = vec![id_of(child)];
                r.carrying = Some(id_of(child));
            }
            if let Some(mother) = m.nursed_by {
                r.weaned = false;
                r.nursed = Some((0, id_of(mother)));
                r.carried_by = Some(id_of(mother));
            }
            self.state.pos.insert(id, pos);
            self.state.body.insert(id, body);
            self.state.life.insert(id, life);
            self.state.activity.insert(id, Activity::Awake);
            self.state.health.insert(id, Health::default());
            self.state.reproduction.insert(id, r);
            events.emit(Some(id), EventKind::Spawned { x: pos.x, y: pos.y }, None);
        }
        discover(&self.config, &self.now, &mut self.state, &mut self.scratch, &mut events);
        let out = events.into_events();
        self.state.next_event = next_event;
        self.sync_hashes();
        self.scratch.clear();
        self.wake();
        out
    }

    /// The untouched ground of a chunk: from the cache, or generated for
    /// this call when it is not held.
    pub fn chunk_base(&self, pos: ChunkPos) -> Cow<'_, ChunkBase> {
        match self.cache.get(pos) {
            Some(base) => Cow::Borrowed(base),
            None => Cow::Owned(self.source.generate(pos, &self.config.catalog)),
        }
    }

    /// One patch of the untouched ground.
    pub fn patch(&self, x: i32, y: i32) -> Patch {
        let (chunk, li) = chunk_of(Pos { x, y });
        Patch::of(&self.chunk_base(chunk), usize::from(li))
    }

    /// The last hour end among the ticks that have run: the hourly
    /// clean-up of plant records has acted through here wherever a chunk
    /// is active.
    fn settled_upto(&self) -> Option<Tick> {
        self.state.tick.checked_sub(1).and_then(hour_end_at_or_before)
    }

    /// A stored record is still what the rules would find: the hourly
    /// clean-up has not dropped it, nor would it have by now in a chunk
    /// that sleeps.
    fn live(&self, record: &PlantRecord, chunk: ChunkPos, patch: &Patch) -> bool {
        let Some(upto) = self.settled_upto() else { return true };
        let after = self.cache.settled_through(chunk);
        !self.env().settle(self.state.regrowth_percent).would_drop(record, patch.species, patch.richness, after, upto)
    }

    /// A patch and its plant record as the rules would find it now.
    fn patch_and_record(&self, x: i32, y: i32) -> (Patch, Option<PlantRecord>) {
        let (chunk, li) = chunk_of(Pos { x, y });
        let patch = Patch::of(&self.chunk_base(chunk), usize::from(li));
        let record = self.state.chunks.get(&chunk).and_then(|d| d.plants.get(&li));
        (patch, record.filter(|r| self.live(r, chunk, &patch)).copied())
    }

    /// The plant record of a patch, if its food differs from what the
    /// plant gives untouched. Ground that sleeps is shown caught up to now.
    pub fn record_at(&self, x: i32, y: i32) -> Option<PlantRecord> {
        self.patch_and_record(x, y).1
    }

    /// Edible units on a patch now (plant plus operator food).
    pub fn food_at(&self, x: i32, y: i32) -> u16 {
        let (patch, record) = self.patch_and_record(x, y);
        self.env().food_with(record.as_ref(), self.state.regrowth_percent, &self.now, &patch)
    }

    /// Plant species on a patch ([`crate::NO_SPECIES`] for none) and the units it offers now.
    pub fn plant_at(&self, x: i32, y: i32) -> (u16, u16) {
        let (patch, record) = self.patch_and_record(x, y);
        let eaten = record.and_then(|r| r.eaten);
        (patch.species, self.env().plant_units_given(eaten, self.state.regrowth_percent, &self.now, &patch))
    }

    /// Depth of today's water on a patch, dm; 0 is dry.
    pub fn water_depth(&self, x: i32, y: i32) -> u8 {
        self.env().water_depth(&self.now, &self.patch(x, y))
    }

    /// There is water on the patch today (frozen or not).
    pub fn is_water(&self, x: i32, y: i32) -> bool {
        self.water_depth(x, y) > 0
    }

    /// The patch can be walked into today.
    pub fn passable(&self, x: i32, y: i32) -> bool {
        pos_in_range(Pos { x, y }) && self.env().passable(&self.now, &self.patch(x, y))
    }

    /// Food and water at `now` of the 2 × 2 chunks whose north-west chunk
    /// is `window`. Records of chunks that sleep are read caught up.
    pub fn window_stats(&self, window: ChunkPos, now: &Now) -> WindowStats {
        let env = self.env();
        let catalog = &self.config.catalog;
        let species = catalog.plants.len();
        let mut stats = WindowStats { food: vec![0; species], food_peak: vec![0; species], ..WindowStats::default() };
        let regrowth = self.state.regrowth_percent;
        for wy in 0..START_CHUNKS {
            for wx in 0..START_CHUNKS {
                let chunk = ChunkPos { cy: window.cy + wy, cx: window.cx + wx };
                let base = self.chunk_base(chunk);
                let mut records = self.state.chunks.get(&chunk).map(|d| d.plants.iter().peekable());
                for li in 0..CHUNK_CELLS {
                    let patch = Patch::of(&base, li);
                    let record = records
                        .as_mut()
                        .and_then(|r| r.next_if(|(i, _)| usize::from(**i) == li))
                        .map(|(_, r)| r)
                        .filter(|r| self.live(r, chunk, &patch));
                    if patch.basin > 0 {
                        stats.basin_cells += 1;
                        let depth = env.water_depth(now, &patch);
                        stats.water_cells += u32::from(depth > 0);
                        stats.frozen_cells += u32::from(frozen_at(now, depth));
                    }
                    stats.food_extra += record.map_or(0, |r| u64::from(r.extra));
                    if let Some(plant) = catalog.plant(patch.species) {
                        let units = env.plant_units_given(record.and_then(|r| r.eaten), regrowth, now, &patch);
                        stats.food[usize::from(patch.species)] += u64::from(units);
                        stats.food_peak[usize::from(patch.species)] += u64::from(peak_units(plant, patch.richness));
                    }
                }
            }
        }
        stats
    }

    /// Edible units in the census window now, by species index, and
    /// operator food there.
    pub fn food_by_species(&self) -> (Vec<u64>, u64) {
        let stats = self.window_stats(self.state.census, &self.now);
        (stats.food, stats.food_extra)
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
        let active = &self.scratch.active;
        self.signals.begin_tick(&self.now, |c| active.contains(&c));
        if self.calendar.minute_of_day(t) == 0 {
            self.state.day_counts.clear();
        }
        {
            let mut w = WorldMut {
                env: Env { config: &self.config, climate: &self.climate, flora: &self.flora, calendar: self.calendar },
                ground: Ground::new(&*self.source, &mut self.cache, &self.config.catalog, t),
                now: &mut self.now,
                state: &mut self.state,
                inputs,
                scratch: &mut self.scratch,
                numbers: &self.numbers,
            };
            for system in SYSTEMS {
                system.run(&mut w, &mut ev);
            }
        }
        self.sync_hashes();
        // Debug builds work the running hashes out anew and compare: on
        // every tick while little is stored, on every sixteenth tick once
        // the store is large (a sum kept up to date does not heal, so a
        // change that was not marked is still caught).
        debug_assert!(
            (!t.is_multiple_of(16) && self.state.chunks.values().map(|d| d.plants.len()).sum::<usize>() > 256)
                || self.check_roots().is_ok(),
            "a system changed a stored chunk or the discovery map without marking it in the scratch"
        );
        let out = ev.into_events();
        self.state.next_event = next_event;
        self.state.tick += 1;
        let today = self.calendar.day(self.state.tick);
        self.climate.ensure(today + 1);
        self.flora.ensure(&self.climate, today + 1);
        self.now = self.climate.now(&self.calendar, self.state.tick);
        self.signals.set_air(&self.now);
        Ok(out)
    }

    /// Signals of the last tick: sound, odour, smoke, light and wind.
    /// Read the ground under them with [`crate::signal::WorldCover`].
    pub fn signals(&self) -> &SignalField {
        &self.signals
    }

    /// The signals of the running tick, to emit into from outside the
    /// rule systems (tests and tools): what is emitted here is seen and
    /// heard until the next step begins.
    pub fn signals_mut(&mut self) -> &mut SignalField {
        &mut self.signals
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

    /// A young child in distress cries: hunger, thirst or cold above the
    /// catalog's level while younger than the carrying age.
    pub fn in_distress(&self, id: EntityId) -> bool {
        let lh = &self.config.catalog.life;
        let (Some(l), Some(b)) = (self.state.life.get(id), self.state.body.get(id)) else { return false };
        let young = l.age(self.state.tick) < u64::from(lh.carry_below_years) * TICKS_PER_YEAR;
        young && (b.hunger > lh.distress || b.thirst > lh.distress || b.level(Need::Cold) > lh.distress)
    }

    /// A body in pain at the moaning level, awake (`harm::moans`).
    fn moans(&self, id: EntityId) -> bool {
        let asleep = matches!(self.state.activity.get(id), Some(Activity::Asleep { .. }));
        let pain = self.state.health.get(id).map_or(0, |h| h.feeling(&self.config.catalog, self.state.tick).pain);
        crate::harm::moans(pain, asleep)
    }

    /// What one agent perceives now.
    pub fn observe(&self, id: EntityId) -> Option<Observation> {
        let seen = self.seen_agents();
        let sounds = self.sounds_now();
        self.observe_with(id, &seen, &sounds, None)
    }

    /// The sounds of this moment, from the state of the world (so that a
    /// reloaded world hears the same): the steps of everyone who moved in
    /// the last tick, the cry of every young child in distress, thunder in
    /// a thunderstorm, and whatever tools emitted into the signal field
    /// (heard as «something»). In id order, then thunder by chunk.
    fn sounds_now(&self) -> Vec<(SoundSource, SoundKind)> {
        let lh = &self.config.catalog.life;
        let tick = self.state.tick;
        let env = self.env();
        let mut out = Vec::new();
        for (id, p) in self.state.pos.iter() {
            let carried = self.state.reproduction.get(id).is_some_and(|r| r.carried_by.is_some());
            if !carried && self.state.body.get(id).is_some_and(|b| b.moved) {
                let patch = self.patch(p.x, p.y);
                let soft = env.shade(&patch) > 0 || env.snow(&self.now, &patch);
                let wading = env.water_depth(&self.now, &patch) > 0 && !env.frozen(&self.now, &patch);
                let small = self.state.life.get(id).is_some_and(|l| lh.size(l.age(tick)) < 500);
                let level = hearing::step_level(soft, wading, small, false);
                out.push((SoundSource { emitter: id.0, pos: *p, level, band: Band::Hz2k }, SoundKind::Steps));
            }
            if self.in_distress(id) {
                let cry = SoundSource { emitter: id.0, pos: *p, level: hearing::CRY_LEVEL, band: Band::Hz1k };
                out.push((cry, SoundKind::CryLike));
            } else if self.moans(id) {
                let moan = SoundSource { emitter: id.0, pos: *p, level: crate::harm::MOAN_LEVEL, band: Band::Hz500 };
                out.push((moan, SoundKind::Voice));
            }
        }
        if self.now.storm {
            let mut chunks = std::collections::BTreeSet::new();
            for (_, p) in self.state.pos.iter() {
                let (c, _) = chunk_of(*p);
                for (dy, dx) in [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 0), (0, 1), (1, -1), (1, 0), (1, 1)] {
                    chunks.insert(ChunkPos { cy: c.cy + dy, cx: c.cx + dx });
                }
            }
            let (seed, salt) = (self.config.seed, self.config.rng_salt);
            for c in chunks {
                if let Some(pos) = hearing::thunder(seed, salt, c, tick) {
                    let clap = SoundSource { emitter: 0, pos, level: hearing::THUNDER_LEVEL, band: Band::Hz125 };
                    out.push((clap, SoundKind::Boom));
                }
            }
        }
        out.extend(self.signals.sounds().iter().map(|s| (*s, SoundKind::Unknown)));
        out
    }

    /// What one agent at `pos` with `ear` hears of `sounds`, loudest first
    /// (voices after the other sounds, loudest first), and the makers of
    /// the cries and the voices it caught (for the core only: a sleeper
    /// knows the crying child beside it; a moan tells its maker when the
    /// maker is seen).
    fn hear(
        &self,
        id: EntityId,
        pos: Pos,
        ear: &Ear,
        sounds: &[(SoundSource, SoundKind)],
    ) -> (Vec<HeardObs>, Vec<u64>) {
        let air = self.signals.air();
        let mut cover = WorldCover::new(self);
        let (air_noise, water) = crate::signal::sound::background_parts(pos, air, &mut cover);
        let noise = match water {
            Some((_, w)) => crate::signal::math::add_db(air_noise, w),
            None => air_noise,
        };
        // (true bearing, margin over the need, kind heard, level)
        type Caught = (Option<u16>, Db10, SoundKind, Db10);
        let mut caught: Vec<Caught> = Vec::new();
        let mut voices: Vec<Caught> = Vec::new();
        let mut criers = Vec::new();
        if let Some((p, level)) = water {
            let need = ear.need(Band::Hz500, SoundKind::Water, air_noise);
            if level >= need {
                let b = crate::signal::math::bearing(p.x - pos.x, p.y - pos.y);
                let kind = hearing::kind_heard(SoundKind::Water, level, ear.awake_need(Band::Hz500, air_noise));
                caught.push((b, level - need, kind, level));
            }
        }
        for (src, kind) in sounds {
            if src.emitter == id.0 && *kind != SoundKind::Boom {
                continue;
            }
            let need = ear.need(src.band, *kind, noise);
            // Spreading alone first: most sources are too far for it.
            let d_cm = crate::signal::sound::distance_cm(src.pos, pos);
            if src.level - crate::signal::math::db20(d_cm as u64, 100) < need {
                continue;
            }
            let Some(level) = self.signals.level_from(src, pos, &mut cover) else { continue };
            if level < need {
                continue;
            }
            if *kind == SoundKind::CryLike {
                criers.push(src.emitter);
            }
            let b = crate::signal::math::bearing(src.pos.x - pos.x, src.pos.y - pos.y);
            // Woken or not, it is told apart as an awake ear would.
            let heard_as = hearing::kind_heard(*kind, level, ear.awake_need(src.band, noise));
            if *kind == SoundKind::Voice {
                // A voice (a moan, rules v13) is attended to apart from the
                // other sounds: listed after them, so that it changes
                // nothing else that is heard (`harm.rs`).
                if heard_as == SoundKind::Voice {
                    criers.push(src.emitter);
                }
                voices.push((b, level - need, heard_as, level));
                continue;
            }
            caught.push((b, level - need, heard_as, level));
        }
        let order = |a: &Caught, b: &Caught| b.3.cmp(&a.3).then(a.2.cmp(&b.2)).then(a.0.cmp(&b.0));
        caught.sort_by(order);
        caught.truncate(hearing::HEARD_MAX);
        voices.sort_by(order);
        voices.truncate(hearing::HEARD_MAX);
        let (seed, salt) = (self.config.seed, self.config.rng_salt);
        let blur = |nth: usize, (b, margin, kind, level): Caught| HeardObs {
            kind,
            level,
            bearing: b.map(|b| hearing::blur(seed, salt, id.0, self.state.tick, nth as u32, b, margin)),
        };
        let mut heard: Vec<HeardObs> = caught.into_iter().enumerate().map(|(nth, c)| blur(nth, c)).collect();
        heard.extend(voices.into_iter().enumerate().map(|(nth, c)| blur(hearing::HEARD_MAX + nth, c)));
        (heard, criers)
    }

    /// Sight radius of an agent now: its daylight sight, the light, and
    /// what illness takes from it (never below one patch).
    fn sight_of(&self, id: EntityId, life: &Life) -> i32 {
        sight_now(&self.config, &self.now, life, self.state.health.get(id))
    }

    /// How every agent looks to others this tick, in id order (worked out
    /// once for all observers), and how far it can be seen.
    fn seen_agents(&self) -> Vec<(Pos, AgentObs, Look)> {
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
                    harm: self.harm_of(other),
                };
                // A carried child shows with its carrier: a standing adult,
                // moving when the carrier moved.
                let carrier = or.and_then(|r| r.carried_by);
                let moved = |id: EntityId| self.state.body.get(id).is_some_and(|b| b.moved);
                let look = match carrier {
                    Some(c) => Look::of(1000, false, moved(c)),
                    None => {
                        let size = ol.map_or(1000, |l| lh.size(l.age(tick)));
                        Look::of(size, seen.asleep, moved(other))
                    }
                };
                (*p, seen, look)
            })
            .collect()
    }

    /// All that can be perceived of an agent's harm from close by (the
    /// observer masks what its distance hides: `harm.rs`). `moaning` is
    /// set by the observer's ear.
    fn harm_of(&self, id: EntityId) -> HarmSeen {
        let tick = self.state.tick;
        let h = self.state.health.get(id);
        let b = self.state.body.get(id);
        let wound = h.and_then(|h| h.injury).map_or(0, |i| i.severity_at(tick));
        let moving = b.is_some_and(|b| b.moved);
        let worst = h.map_or(0, Health::worst_severity);
        HarmSeen {
            moving,
            limp: if moving { wound } else { 0 },
            lying: b.is_some_and(|b| b.lying),
            wound,
            ill: if worst >= crate::health::VISIBLE_SEVERITY { worst } else { 0 },
            moaning: false,
            hurt: h.and_then(|h| h.injury).filter(|i| i.since + 1 == tick).map_or(0, |i| i.severity_at(tick).max(1)),
            fed: self.state.reproduction.get(id).and_then(|r| r.fed).is_some_and(|(at, _, _)| at + 1 == tick),
            ate: b.is_some_and(|b| b.ate),
        }
    }

    /// What one patch shows now (offsets left at zero).
    fn cell_now(&self, env: &Env<'_>, patch: &Patch, record: Option<&PlantRecord>) -> CellObs {
        let now = &self.now;
        let depth = env.water_depth(now, patch);
        CellObs {
            dx: 0,
            dy: 0,
            elevation: patch.elevation,
            rugged: patch.rugged,
            water: depth > 0,
            water_depth_dm: depth,
            frozen: frozen_at(now, depth),
            stagnant: stagnant_at(now, depth),
            snow: snow_at(now, depth),
            shade: env.shade(patch) > 0,
            species: patch.species,
            food: env.food_with(record, self.state.regrowth_percent, now, patch),
            food_seen: true,
        }
    }

    /// The chunks under a box of patches, resolved once.
    fn under(&self, x0: i32, x1: i32, y0: i32, y1: i32) -> Under<'_> {
        let (cx0, cx1) = (x0.div_euclid(CHUNK), x1.div_euclid(CHUNK));
        let (cy0, cy1) = (y0.div_euclid(CHUNK), y1.div_euclid(CHUNK));
        let mut chunks = Vec::with_capacity(((cx1 - cx0 + 1) * (cy1 - cy0 + 1)) as usize);
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                let pos = ChunkPos { cy, cx };
                chunks.push((self.chunk_base(pos), self.state.chunks.get(&pos)));
            }
        }
        Under { cx0, cy0, nx: cx1 - cx0 + 1, chunks }
    }

    /// What the patches `x0..=x1` of row `y` show now, in order.
    fn row_cells(&self, under: &Under<'_>, x0: i32, x1: i32, y: i32, mut put: impl FnMut(i32, CellObs)) {
        let env = self.env();
        let (cy, ly) = (y.div_euclid(CHUNK), y.rem_euclid(CHUNK));
        let mut x = x0;
        while x <= x1 {
            let cx = x.div_euclid(CHUNK);
            let end = x1.min(cx * CHUNK + CHUNK - 1);
            let (base, delta) = &under.chunks[((cy - under.cy0) * under.nx + cx - under.cx0) as usize];
            let lo = (ly * CHUNK + x.rem_euclid(CHUNK)) as u16;
            let hi = lo + (end - x) as u16;
            // The plant records of a row are read in one pass.
            let mut records = delta.map(|d| d.plants.range(lo..=hi).peekable());
            for (li, px) in (lo..=hi).zip(x..=end) {
                let record = records.as_mut().and_then(|r| r.next_if(|(i, _)| **i == li)).map(|(_, r)| r);
                put(px, self.cell_now(&env, &Patch::of(base, usize::from(li)), record));
            }
            x = end + 1;
        }
    }

    /// The memo entry of a chunk with its rows `ly0..=ly1` worked out:
    /// what each patch of them shows today while it has no plant record.
    fn memo_rows(&self, memo: &mut GroundMemo, pos: ChunkPos, ly0: i32, ly1: i32) -> usize {
        let slot = match memo.index.get(&pos) {
            Some(slot) => *slot,
            None => {
                memo.chunks.push(ChunkCells { rows: 0, cells: vec![BLANK_CELL; CHUNK_CELLS].into_boxed_slice() });
                memo.index.insert(pos, memo.chunks.len() - 1);
                memo.chunks.len() - 1
            }
        };
        let want = (u64::MAX >> (63 - (ly1 - ly0))) << ly0;
        let held = &mut memo.chunks[slot];
        if held.rows & want != want {
            let base = self.chunk_base(pos);
            let env = self.env();
            for ly in ly0..=ly1 {
                if held.rows >> ly & 1 == 0 {
                    let start = (ly * CHUNK) as usize;
                    for li in start..start + CHUNK as usize {
                        held.cells[li] = self.cell_now(&env, &Patch::of(&base, li), None);
                    }
                    // Marked once it is whole.
                    held.rows |= 1 << ly;
                }
            }
        }
        slot
    }

    /// The square of radius `r` around `pos`, row by row, from the memo of
    /// the day; the patches that store a plant record get their food
    /// worked out now. `false` (nothing pushed) when the square lies over
    /// more chunks than two by two.
    fn square_from_memo(&self, memo: &mut GroundMemo, pos: Pos, r: i32, cells: &mut Vec<CellObs>) -> bool {
        let (x0, x1, y0, y1) = (pos.x - r, pos.x + r, pos.y - r, pos.y + r);
        let (cx0, cx1) = (x0.div_euclid(CHUNK), x1.div_euclid(CHUNK));
        let (cy0, cy1) = (y0.div_euclid(CHUNK), y1.div_euclid(CHUNK));
        if cx1 - cx0 > 1 || cy1 - cy0 > 1 {
            return false;
        }
        // The part of the square inside a chunk, in the chunk's own patches.
        let part =
            |c: i32, lo: i32, hi: i32| (lo.max(c * CHUNK) - c * CHUNK, hi.min(c * CHUNK + CHUNK - 1) - c * CHUNK);
        let at = |cx: i32, cy: i32| ((cy - cy0) * 2 + cx - cx0) as usize;
        let mut slots = [0usize; 4];
        for cy in cy0..=cy1 {
            let (ly0, ly1) = part(cy, y0, y1);
            for cx in cx0..=cx1 {
                slots[at(cx, cy)] = self.memo_rows(memo, ChunkPos { cy, cx }, ly0, ly1);
            }
        }
        let w = (2 * r + 1) as usize;
        cells.reserve(w * w);
        for y in y0..=y1 {
            let (cy, ly) = (y.div_euclid(CHUNK), y.rem_euclid(CHUNK));
            let dy = (y - pos.y) as i8;
            for cx in cx0..=cx1 {
                let (lx0, lx1) = part(cx, x0, x1);
                let row = (ly * CHUNK) as usize;
                let held = &memo.chunks[slots[at(cx, cy)]].cells[row + lx0 as usize..=row + lx1 as usize];
                let dx0 = cx * CHUNK + lx0 - pos.x;
                cells.extend(held.iter().zip(dx0..).map(|(c, dx)| CellObs { dx: dx as i8, dy, ..*c }));
            }
        }
        let env = self.env();
        for cy in cy0..=cy1 {
            let (ly0, ly1) = part(cy, y0, y1);
            for cx in cx0..=cx1 {
                let chunk = ChunkPos { cy, cx };
                let Some(delta) = self.state.chunks.get(&chunk) else { continue };
                let (lx0, lx1) = part(cx, x0, x1);
                // One pass over the records of the rows; those beside the
                // square are stepped over.
                let rows = (ly0 * CHUNK + lx0) as u16..=(ly1 * CHUNK + lx1) as u16;
                let mut base = None;
                for (li, record) in delta.plants.range(rows) {
                    let (lx, ly) = (i32::from(*li) % CHUNK, i32::from(*li) / CHUNK);
                    if lx < lx0 || lx > lx1 {
                        continue;
                    }
                    let base = base.get_or_insert_with(|| self.chunk_base(chunk));
                    let patch = Patch::of(base, usize::from(*li));
                    let (x, y) = (cx * CHUNK + lx, cy * CHUNK + ly);
                    cells[(y - y0) as usize * w + (x - x0) as usize].food =
                        env.food_with(Some(record), self.state.regrowth_percent, &self.now, &patch);
                }
            }
        }
        true
    }

    /// What one agent perceives now, from what all agents look like and
    /// the cells seen this tick.
    fn observe_with(
        &self,
        id: EntityId,
        seen: &[(Pos, AgentObs, Look)],
        sounds: &[(SoundSource, SoundKind)],
        memo: Option<&mut GroundMemo>,
    ) -> Option<Observation> {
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
        let r = self.sight_of(id, life);
        let years = (life.age(tick) / TICKS_PER_YEAR).min(u64::from(u32::MAX)) as u32;
        let ear = Ear::of(years, life.sex, health.map_or(0, Health::worst_severity), asleep);
        let (heard, criers) = self.hear(id, pos, &ear, sounds);
        let mut cells = Vec::new();
        let mut others = Vec::new();
        // The full square: the ground has no edge. Sight then keeps what
        // the eyes reach of it.
        if !asleep && !memo.is_some_and(|memo| self.square_from_memo(memo, pos, r, &mut cells)) {
            let (x0, x1) = (pos.x - r, pos.x + r);
            cells.reserve(((2 * r + 1) * (2 * r + 1)) as usize);
            let under = self.under(x0, x1, pos.y - r, pos.y + r);
            for dy in -r..=r {
                self.row_cells(&under, x0, x1, pos.y + dy, |x, cell| {
                    cells.push(CellObs { dx: (x - pos.x) as i8, dy: dy as i8, ..cell });
                });
            }
        }
        // An awake agent stands in the middle of what it sees.
        let w = 2 * r + 1;
        let elevation = match cells.get((r * w + r) as usize) {
            Some(own) => own.elevation,
            None => self.patch(pos.x, pos.y).elevation,
        };
        let size = lh.size(life.age(tick));
        let eye = elevation + sight::eye_dm(size, repro.carried_by.is_some());
        let full = cells.len() == (w * w) as usize;
        // Lines of sight run over the full square (the patches between an
        // agent and anything inside the square are inside it too).
        let mut ground = |x: i32, y: i32| {
            let c = &cells[((y + r) * w + x + r) as usize];
            (c.elevation, c.shade)
        };
        // O(n²) is fine for tens of agents; a spatial grid comes with crowds.
        // Awake, the agent sees those in the line of sight that are large
        // enough at their distance; a cry from out of sight is only a sound
        // (`heard`). Asleep, it knows a crying child beside it whose cry
        // woke it.
        for (p, o, look) in seen {
            let (dx, dy) = (p.x - pos.x, p.y - pos.y);
            let d = dx.abs().max(dy.abs());
            if o.id == id || d > r {
                continue;
            }
            let in_sight = !asleep
                && (sight::beside(dx, dy)
                    || full
                        && sight::within(dx, dy, look.range_cm)
                        && sight::line_clear(&mut ground, (0, 0), eye, (dx, dy), look.top_dm));
            let woke_by_cry = asleep && o.distress && sight::beside(dx, dy) && criers.contains(&o.id.0);
            if !in_sight && !woke_by_cry {
                continue;
            }
            // What of its harm this distance shows (`harm.rs`).
            let close = sight::beside(dx, dy);
            let h = o.harm;
            let harm = HarmSeen {
                moving: h.moving,
                limp: if sight::within(dx, dy, crate::harm::GAIT_RANGE_CM) || close { h.limp } else { 0 },
                lying: h.lying,
                wound: if close { h.wound } else { 0 },
                ill: if close { h.ill } else { 0 },
                moaning: !o.distress && criers.contains(&o.id.0),
                hurt: h.hurt,
                fed: close && h.fed,
                ate: close && h.ate,
            };
            others.push(AgentObs { dx: dx as i8, dy: dy as i8, harm, ..*o });
        }
        // Those who died in the last tick, seen as a body lying.
        let mut deaths_seen = Vec::new();
        if !asleep {
            for d in self.state.dead.iter().rev().take_while(|d| d.died + 1 == tick) {
                let (dx, dy) = (d.pos.x - pos.x, d.pos.y - pos.y);
                if dx.abs().max(dy.abs()) > r {
                    continue;
                }
                let look = Look::of(lh.size(d.age), true, false);
                let seen = sight::beside(dx, dy)
                    || full
                        && sight::within(dx, dy, look.range_cm)
                        && sight::line_clear(&mut ground, (0, 0), eye, (dx, dy), look.top_dm);
                if seen {
                    deaths_seen.push(DeathSeen { id: d.id, dx: dx as i8, dy: dy as i8 });
                }
            }
            deaths_seen.reverse();
        }
        let far = if asleep { Vec::new() } else { self.far_sight(pos, eye, r) };
        if full {
            cells = sight::seen_cells(cells, r, eye - elevation);
        }
        let last = |at: Tick| at + 1 == tick;
        Some(Observation {
            agent: id,
            tick: self.state.tick,
            x: pos.x,
            y: pos.y,
            elevation,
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
            hormones: {
                let en = &repro.endocrine;
                HormoneObs {
                    puberty: en.puberty_permille(),
                    estradiol: en.estradiol,
                    progesterone: en.progesterone,
                    testosterone: en.testosterone,
                    prolactin: en.prolactin,
                    libido: en.libido,
                    balance: en.balance,
                }
            },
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
            far,
            heard,
            hands: self.held_obs(id),
            pieces_here: if asleep { Vec::new() } else { self.pieces_obs(pos) },
            stocks_here: if asleep { Vec::new() } else { self.stocks_obs(pos) },
            placed_here: if asleep { Vec::new() } else { self.placed_obs(pos) },
            deaths_seen,
        })
    }

    /// What an agent holds, left hand first.
    fn held_obs(&self, id: EntityId) -> [Option<PieceObs>; 2] {
        let h = self.state.hands.get(id).copied().unwrap_or_default();
        let see = |p: Option<EntityId>| p.and_then(|p| self.state.pieces.get(p).map(|q| PieceObs::of(p, q)));
        [see(h.left), see(h.right)]
    }

    /// Pieces lying on the agent's patch (at most [`PIECES_SEEN`], lowest
    /// ids first).
    fn pieces_obs(&self, pos: Pos) -> Vec<PieceObs> {
        let Some(m) = self.state.matter.get(&(pos.x, pos.y)) else { return Vec::new() };
        m.pieces
            .iter()
            .take(PIECES_SEEN)
            .filter_map(|p| self.state.pieces.get(*p).map(|q| PieceObs::of(*p, q)))
            .collect()
    }

    /// Pieces placed on the site of the agent's patch (up to `PIECES_SEEN`).
    fn placed_obs(&self, pos: Pos) -> Vec<(PieceObs, crate::site::Spot, crate::site::Spot)> {
        let Some(m) = self.state.matter.get(&(pos.x, pos.y)) else { return Vec::new() };
        m.placed
            .iter()
            .take(PIECES_SEEN)
            .filter_map(|id| {
                let p = self.state.pieces.get(*id)?;
                match p.at {
                    crate::matter::Where::Placed { a, b, .. } => Some((PieceObs::of(*id, p), a, b)),
                    _ => None,
                }
            })
            .collect()
    }

    /// Stocks of loose matter on the agent's patch that still hold pieces.
    fn stocks_obs(&self, pos: Pos) -> Vec<u16> {
        let catalog = &self.config.catalog;
        if catalog.stocks.is_empty() {
            return Vec::new();
        }
        let patch = self.patch(pos.x, pos.y);
        let m = self.state.matter.get(&(pos.x, pos.y));
        crate::matter::stocks_of(&patch, catalog)
            .into_iter()
            .filter(|s| crate::matter::left_in(&catalog.stocks[usize::from(*s)], *s, m) > 0)
            .collect()
    }

    /// Smoke columns (by day) and fires (in the dark, or by day within the
    /// sight radius `r`) within [`sight::FAR_SIGHT`] patches of `pos` whose
    /// top the eyes at `eye` (dm above sea level) reach.
    fn far_sight(&self, pos: Pos, eye: i32, r: i32) -> Vec<FarObs> {
        let signals = &self.signals;
        if signals.plume().is_empty() && signals.lights().is_empty() {
            return Vec::new();
        }
        let env = self.env();
        let mut ground = |x: i32, y: i32| {
            let p = self.patch(x, y);
            (p.elevation, env.shade(&p) > 0)
        };
        let near = |p: Pos| (p.x - pos.x).abs().max((p.y - pos.y).abs()) <= sight::FAR_SIGHT;
        let mut out = Vec::new();
        let dark = self.now.light < sight::DAYLIGHT;
        if !dark {
            let wind = signals.wind().speed_cm_s;
            for (p, units) in signals.plume().patches(crate::signal::OdourKind::SMOKE) {
                if units < sight::SMOKE_SEEN || !near(p) {
                    continue;
                }
                let top = sight::smoke_top_dm(units, wind);
                if sight::line_clear(&mut ground, (pos.x, pos.y), eye, (p.x, p.y), top) {
                    out.push(FarObs { dx: (p.x - pos.x) as i8, dy: (p.y - pos.y) as i8, kind: FarKind::Smoke });
                }
            }
        }
        for l in signals.lights() {
            let p = l.pos;
            let d = (p.x - pos.x).abs().max((p.y - pos.y).abs());
            if !near(p) || !(dark || d <= r) {
                continue;
            }
            if sight::line_clear(&mut ground, (pos.x, pos.y), eye, (p.x, p.y), sight::FLAME_DM) {
                out.push(FarObs { dx: (p.x - pos.x) as i8, dy: (p.y - pos.y) as i8, kind: FarKind::Fire });
            }
        }
        out.sort_by_key(|f| (f.dy, f.dx, f.kind as u8));
        out.dedup();
        out
    }

    /// Observations of all living agents, in ascending id order.
    ///
    /// Agents keep together and stay for days, so most patches are seen
    /// many times: what a patch without a plant record shows is worked out
    /// once a day ([`GroundMemo`]); [`World::observe`] works everything
    /// out anew and gives the same.
    pub fn observations(&self) -> Vec<Observation> {
        let seen = self.seen_agents();
        let mut memo = self.seen_ground.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let key = GroundKey::of(&self.now);
        if memo.key != Some(key) || memo.chunks.len() > MEMO_CHUNKS.max(4 * self.state.pos.len()) {
            memo.index.clear();
            memo.chunks.clear();
            memo.key = Some(key);
        }
        let sounds = self.sounds_now();
        self.state.body.ids().filter_map(|id| self.observe_with(id, &seen, &sounds, Some(&mut memo))).collect()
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
        // Food and water of the census window as on the day's last tick:
        // the clock already shows the next day.
        let window = self.window_stats(self.state.census, &self.climate.now(&self.calendar, last));
        let weather = *self.climate.day(day as i64);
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
            food: window.food,
            food_extra: window.food_extra,
            eaten: self.state.eaten.clone(),
            water_cells: window.water_cells,
            frozen_cells: window.frozen_cells,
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
            area: self.state.census,
            food_peak: window.food_peak,
            basin_cells: window.basin_cells,
            stored_chunks: self.state.chunks.len() as u32,
            records: self.state.chunks.values().map(|d| d.plants.len() as u32).sum(),
            discovered_chunks: self.state.discovered.len() as u32,
        }
    }
}

/// The chunks under a box of patches: the ground and what is stored for
/// it, row-major from chunk `(cx0, cy0)`, `nx` chunks per row.
struct Under<'a> {
    cx0: i32,
    cy0: i32,
    nx: i32,
    chunks: Vec<(Cow<'a, ChunkBase>, Option<&'a ChunkDelta>)>,
}

/// The part of [`Now`] that a patch without a plant record shows: its
/// water, ice and snow, and the day of its plant. While these stay, such a
/// patch looks the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GroundKey {
    day: u64,
    day_mean: i16,
    water_drop: u8,
    frost: bool,
    snow_cover: bool,
}

impl GroundKey {
    fn of(now: &Now) -> Self {
        Self {
            day: now.day,
            day_mean: now.day_mean,
            water_drop: now.water_drop,
            frost: now.frost,
            snow_cover: now.snow_cover,
        }
    }
}

/// What the patches of one chunk show under one [`GroundKey`] while they
/// have no plant record; a row is worked out when it is first looked at.
struct ChunkCells {
    /// Bit `ly`: row `ly` is worked out.
    rows: u64,
    cells: Box<[CellObs]>,
}

/// What untouched ground shows, for [`World::observations`]: a pure
/// function of the config, the chunk and the key, so nothing that happens
/// depends on what is held here. Emptied when the key changes (once a day)
/// or when more than [`MEMO_CHUNKS`] chunks (four per agent, if that is
/// more) are held.
#[derive(Default)]
struct GroundMemo {
    key: Option<GroundKey>,
    index: BTreeMap<ChunkPos, usize>,
    chunks: Vec<ChunkCells>,
}

/// Chunks the memo of seen ground may hold (64 KB each).
const MEMO_CHUNKS: usize = 64;

/// A memo cell that is not worked out yet.
const BLANK_CELL: CellObs = CellObs {
    dx: 0,
    dy: 0,
    elevation: 0,
    rugged: 0,
    water: false,
    water_depth_dm: 0,
    frozen: false,
    stagnant: false,
    snow: false,
    shade: false,
    species: crate::catalog::NO_SPECIES,
    food: 0,
    food_seen: false,
};
