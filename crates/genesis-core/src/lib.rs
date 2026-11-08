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

pub mod ecs;
pub mod event;
pub mod ids;
pub mod input;
pub mod obs;
pub mod params;
pub mod rng;
pub mod terrain;
pub mod time;
pub mod world;

pub use ecs::Store;
pub use event::{DeathCause, Event, EventKind, Need, RejectReason};
pub use ids::{EntityId, EventId};
pub use input::{Action, CommandEnvelope, Decision, Dir, TickInputs, WorldCommand};
pub use obs::{AgentObs, CellObs, Observation};
pub use params::{NEED_MAX, Physiology, WorldConfig};
pub use terrain::Terrain;
pub use time::{SimTime, TICKS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_YEAR, Tick};
pub use world::{Activity, Body, Life, MAX_AGENTS, Pos, StateHash, World, WorldState};

/// Version of the simulation rules. Bump it whenever a change alters the
/// outcome of any tick, so old runs are never replayed with new rules.
pub const RULES_VERSION: u32 = 1;
