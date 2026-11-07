//! What an agent perceives. Observations are built from the state and
//! given to the brain; the brain never reads the state directly.

use crate::ids::EntityId;
use crate::time::Tick;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub agent: EntityId,
    pub tick: Tick,
    /// Where the agent is. A stand-in for path integration (the sense of
    /// one's own position), until agents build their own maps.
    pub x: i32,
    pub y: i32,
    pub elevation: i16,
    pub hunger: u32,
    pub thirst: u32,
    pub energy: u32,
    pub health: u32,
    pub asleep: bool,
    /// Cells in sight, row by row. Empty while asleep.
    pub cells: Vec<CellObs>,
    /// Other agents in sight. Empty while asleep.
    pub others: Vec<AgentObs>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellObs {
    pub dx: i8,
    pub dy: i8,
    pub elevation: i16,
    pub water: bool,
    pub food: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentObs {
    pub id: EntityId,
    pub dx: i8,
    pub dy: i8,
    pub asleep: bool,
}
