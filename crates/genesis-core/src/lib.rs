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

pub mod catalog;
pub mod climate;
pub mod ecs;
pub mod env;
pub mod event;
pub mod flora;
pub mod health;
pub mod ids;
pub mod input;
pub mod lifecycle;
pub mod obs;
pub mod params;
pub mod rng;
pub mod stats;
pub mod systems;
pub mod terrain;
pub mod time;
pub mod world;

pub use catalog::{
    Catalog, ClimatePreset, Disease, DiseaseKind, FoodProps, FoodSource, Growth, NO_SPECIES, PackRef, PlantSpecies,
    Symptoms,
};
pub use climate::{ClimateTable, DayClimate, Now, WeatherKind};
pub use ecs::Store;
pub use event::{DeathCause, Event, EventKind, Need, RejectReason, Transmission};
pub use health::{DayCounts, Feeling, Health, Illness, Injury, Stage};
pub use ids::{EntityId, EventId};
pub use input::{Action, CommandEnvelope, Decision, Dir, TickInputs, WorldCommand};
pub use lifecycle::{ELDER_YEARS, LifeStage};
pub use obs::{AgentObs, CellObs, Observation};
pub use params::{CORE_NORMAL, NEED_MAX, Physiology, WorldConfig};
pub use stats::{DayStats, Spread};
pub use systems::{RuleSystem, system_list};
pub use terrain::Terrain;
pub use time::{Calendar, CalendarStart, Season, SimTime, TICKS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_YEAR, Tick};
pub use world::{Activity, Body, Life, MAX_AGENTS, Pos, StateHash, World, WorldState};

/// Version of the simulation rules. Bump it whenever a change alters the
/// outcome of any tick, so old runs are never replayed with new rules.
/// 2: calendar, climate and weather, changing water, plant species with
/// seasons, body heat, rule systems, the catalog in the config.
/// 3: diseases (catalog), illness and injuries, ageing and old age,
/// poisonous plants.
pub const RULES_VERSION: u32 = 3;
