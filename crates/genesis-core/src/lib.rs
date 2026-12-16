//! Genesis world core.
//!
//! The core is a pure, deterministic state machine: given the same
//! [`WorldConfig`] and the same sequence of [`TickInputs`], it produces
//! bit-identical state on every machine and operating system.
//!
//! Rules this crate follows (checked by `tests/purity.rs`):
//! - no I/O, no clocks, no threads, no environment access;
//! - no floating point in state or rules (integers and fixed scales only);
//! - no hash maps: every collection iterates in ascending key order;
//! - all randomness comes from [`rng::stream`], keyed by
//!   (seed, branch salt, subsystem, entity, tick).
//!
//! The brain is *outside* the core. Its decisions enter the core only as
//! logged inputs ([`TickInputs::decisions`]), which is what makes exact
//! replay possible even when a future brain runs on a GPU.

#![forbid(unsafe_code)]

pub mod act;
pub mod band;
pub mod catalog;
pub mod chunk;
pub mod climate;
pub mod ecs;
pub mod endocrine;
pub mod env;
pub mod event;
pub mod fauna;
pub mod flora;
pub mod ground_pack;
pub mod health;
pub mod hearing;
pub mod ids;
pub mod input;
pub mod knap;
pub mod life;
pub mod lifecycle;
pub mod matter;
pub mod numbers;
pub mod obs;
pub mod params;
pub mod reproduction;
pub mod rng;
pub mod sight;
pub mod signal;
pub mod site;
pub mod stats;
pub mod systems;
pub mod terrain;
pub mod time;
pub mod work;
pub mod world;

pub use catalog::{
    Catalog, ClimatePreset, Disease, DiseaseKind, FoodProps, FoodSource, Growth, NO_SPECIES, PackRef, PlantSpecies,
    Symptoms,
};
pub use chunk::{
    ACTIVE_RADIUS, BASE_CACHE_EXTRA, BLOCK, BaseCache, CHUNK, CHUNK_CELLS, COARSE_NO_SPECIES, COARSE_WATER_FULL,
    ChunkBase, ChunkPos, ChunkSource, CoarseBlock, CoarseTile, MAX_COORD, chunk_of, pack2,
};
pub use climate::{ClimateTable, DayClimate, Now, WeatherKind};
pub use ecs::Store;
pub use endocrine::{Cycle, Endocrine, EndocrineNumbers};
pub use env::{Env, Ground};
pub use event::{DeathCause, Event, EventKind, Need, RejectReason, Transmission};
pub use flora::{ChunkDelta, Eaten, FloraTable, PlantRecord, Settle};
pub use ground_pack::{PackIndex, PackSource, TileBytes};
pub use health::{DayCounts, Feeling, Health, Illness, Injury, Stage};
pub use ids::{EntityId, EventId};
pub use input::{Action, CommandEnvelope, Decision, Dir, PickTarget, StrikeTarget, TickInputs, WorldCommand};
pub use life::{Gene, GeneEffect, Genome, LifeHistory, LifeStages, Sex};
pub use lifecycle::LifeStage;
pub use matter::{Hand, Hands, PatchMatter, Piece, Where};
pub use numbers::{NumberDef, Override, RuleNumbers, WORLD_NUMBERS};
pub use obs::{
    AgentObs, CellObs, FarKind, FarObs, FedObs, HeardObs, HormoneObs, Observation, PieceObs, SoundKind, Temperament,
};
pub use params::{CORE_NORMAL, Fallback, NEED_MAX, PackSpec, Physiology, Preset, ProcParams, TerrainSpec, WorldConfig};
pub use reproduction::{Lactation, Pregnancy, Reproduction};
pub use stats::{DEATH_BANDS, DayStats, PYRAMID_BANDS, Spread, death_band, pyramid_band};
pub use systems::{RuleSystem, SWEEP, Tuning, system_list};
pub use terrain::{
    FlatSource, Patch, ProceduralSource, START_CHUNKS, START_SIDE, StartWindow, find_start, peak_units, source_of,
    step_drop,
};
pub use time::{Calendar, CalendarStart, Season, SimTime, TICKS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_YEAR, Tick};
pub use world::{
    Activity, Body, Discovery, Life, MAX_AGENTS, Pos, StateHash, WindowStats, World, WorldError, WorldState,
};

/// Version of the simulation rules. Bump it whenever a change alters the
/// outcome of any tick, so old runs are never replayed with new rules.
/// 2: calendar, climate and weather, changing water, plant species with
/// seasons, body heat, rule systems, the catalog in the config.
/// 3: diseases (catalog), illness and injuries, ageing and old age,
/// poisonous plants.
/// 4: the life cycle: sexes, mating, pregnancy, births, nursing, carrying,
/// growth, genes and kinship (life history in the catalog), presets.
/// 5: «Планета», stage 1: a cell is a 75 m patch; the ground has no edge
/// and is made chunk by chunk; plant records per chunk with an exact
/// catch-up of ground that sleeps; the discovery map; falls by the drop of
/// a step; daily statistics on the census window.
/// 6: sight (#46): line of sight over the ground and through trees, things
/// seen by their size and motion (Johnson criteria), food and plant
/// species only near; smoke and fire seen far; the body records whether
/// it moved in the last tick.
/// 7: hearing (#47): footsteps, a child's cry, thunder and water heard
/// with the ear's threshold (age, illness, sleep), masking by noise and a
/// bearing error; the cry is heard as a sound instead of within a radius.
/// 8: matter (#36): substances, stocks of pebbles and dead wood on
/// patches, pieces, two hands (a child in arms takes the left), `Pick` and
/// `Drop`; held pieces fall where their holder dies.
/// 9: hormones (#66): energy balance, puberty, an ovarian cycle with a
/// fertile window (Wilcox et al. 1995), adolescent subfertility,
/// lactational amenorrhoea from suckling and energy, menopause and
/// testosterone (`genesis.endocrine`); mating needs a body past puberty
/// instead of an age, and conception follows the cycle instead of the
/// age tables of the pack.
/// 10: striking stone (#36): `Strike` with a held piece on a piece in the
/// other hand or on the ground; flakes by platform angle and depth
/// (`knap`), blow energy against fracture energy.
/// 11: cutting and breaking (#36): `Cut` deepens a groove by the sharpest
/// edge until the piece parts, `Break` bends a stick over the knee against
/// its modulus of rupture (`work`); pieces keep a groove depth.
/// 12: building sites (#36): `Place` on a 0.25 m lattice of the patch,
/// support by the ground or other placed pieces, pieces that lose support
/// fall; roof and wall cover of a site scale rain, wind and wetting in the
/// felt temperature of those who rest or sleep inside (`site`).
/// 13: watching and practice (#36): handling acts are kept for a tick and
/// seen by others on the same patch, a blow's angle and depth with the
/// watcher's error; the aiming error of a blow falls with the blows struck
/// (`act`).
/// 14: digging (#36): dug foods are gathered at their species' rate with a
/// held stick of wood and at `food.dig_bare_permille` of it without (1000
/// by default: no change until an experiment sets it).
/// 15: animals (`fauna`, `docs/design/animals-v1.md` step 3): a world on an
/// Earth pack may have the pack's animals, counted per 1.2 km cell and
/// brought forward on the first minute of each calendar month (predation,
/// births and deaths, movement); the config names their table by hash.
/// Worlds without animals run as before.
pub const RULES_VERSION: u32 = 15;
