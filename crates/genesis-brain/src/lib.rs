//! The brain contract and the first brain.
//!
//! A brain turns observations into decisions. It lives outside the world
//! core: whatever it decides enters the core only as a logged input, so a
//! replay never needs the brain and stays exact even if the brain is not
//! deterministic (a GPU network later).
//!
//! The trait mirrors the planned `genesis.brain.v1` gRPC service
//! (Describe, DecideBatch, LoadCheckpoint), so a brain in a separate
//! process can replace [`v0::BrainV0`] without touching the core.
//!
//! Mode C: no pretrained language model is ever used here. Agents know
//! only what they perceive and remember.

#![forbid(unsafe_code)]

pub mod v0;

use genesis_core::{Decision, EntityId, Observation, Tick};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainInfo {
    pub name: String,
    pub version: u32,
    /// Same observations and checkpoint always give the same decisions.
    pub deterministic: bool,
}

/// What an agent remembers, for the observer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySummary {
    pub water_places: u32,
    pub food_places: u32,
    /// Where the agent last fell asleep.
    pub home: Option<(i32, i32)>,
    /// Remembered water places the agent later saw dry, since birth.
    pub water_dried: u32,
    /// What the agent learned about foods, the most filling first.
    pub foods: Vec<FoodValue>,
    /// Foods it avoids now because it felt sick after eating them.
    pub aversions: Vec<FoodAversion>,
    /// Water places it avoids now because it felt sick after drinking there.
    pub bad_water: Vec<BadWater>,
    /// Others who look ill that it kept away from in the last hour.
    pub avoiding: Vec<EntityId>,
}

/// A food avoided after nausea (learned, not innate).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodAversion {
    /// Plant species index in the catalog.
    pub species: u16,
    /// When nausea last followed a meal of it.
    pub since: Tick,
    /// Until when it is avoided (unless the agent is starving).
    pub until: Tick,
    /// Meals of it, and how many of them were followed by nausea.
    pub meals: u32,
    pub sick: u32,
}

/// A place where drinking was followed by nausea: water within 3 cells of
/// it is avoided unless the agent is very thirsty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BadWater {
    /// Where the agent stood when it drank.
    pub x: i32,
    pub y: i32,
    /// When the nausea came.
    pub since: Tick,
    pub until: Tick,
}

/// A species as an agent knows it from eating.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodValue {
    /// Plant species index in the catalog.
    pub species: u16,
    /// Hunger relief felt per bite, on the need scale (running average).
    pub relief: u32,
    /// Bites learned from.
    pub bites: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum BrainError {
    #[error("контрольная точка мозга не читается: {0}")]
    BadCheckpoint(String),
    #[error("контрольная точка от другого мозга: {0}")]
    WrongBrain(String),
}

pub trait Brain {
    fn describe(&self) -> BrainInfo;

    /// Decides what every observed agent does next. `observations` are in
    /// ascending agent order; the answer has one decision per agent, in
    /// the same order. Agents missing from `observations` are dead.
    fn decide_batch(&mut self, tick: Tick, observations: &[Observation]) -> Vec<Decision>;

    /// The brain's full memory, to store next to a world snapshot.
    fn checkpoint(&self) -> Vec<u8>;

    /// Restores memory saved by [`Brain::checkpoint`].
    fn restore(&mut self, checkpoint: &[u8]) -> Result<(), BrainError>;

    /// A summary of one agent's memory, if the brain can tell. Read-only;
    /// never changes decisions.
    fn memory_summary(&self, _agent: EntityId) -> Option<MemorySummary> {
        None
    }
}
