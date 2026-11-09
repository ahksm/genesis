//! What an agent perceives. Observations are built from the state and
//! given to the brain; the brain never reads the state directly.

use crate::ids::EntityId;
use crate::lifecycle::LifeStage;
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
    /// Core body temperature, deci-°C (370 is normal).
    pub core_temp: i16,
    /// What the skin felt in the last tick, deci-°C (air, wet, wind,
    /// shade, others nearby, moving).
    pub felt_temp: i16,
    /// How wet the body is, ‰: 1000 soaked, 0 dry.
    pub wet: u16,
    /// How light it is, 0 (dark night) ..= 1000 (full daylight). At night
    /// sight is shorter: below 100 one cell, below 300 two.
    pub light: u16,
    pub asleep: bool,
    /// How unwell the agent feels (interoception), 0 (well) ..= 1000.
    pub malaise: u16,
    /// Pain from an injury, 0 ..= 1000.
    pub pain: u16,
    /// The agent has a fever.
    pub fever: bool,
    /// A sick stomach, 0 ..= 1000 (poisoning, a gut infection). Which food
    /// or water caused it the agent is not told.
    pub nausea: u16,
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
    /// There is water here today (`water_depth_dm > 0`), frozen or not.
    pub water: bool,
    /// Depth of today's water, dm; 0 is dry. Up to 3 dm can be waded,
    /// deeper water cannot be entered.
    pub water_depth_dm: u8,
    /// The water is frozen: it cannot be drunk or entered.
    pub frozen: bool,
    /// Shallow warm water that stands still.
    pub stagnant: bool,
    /// Snow lies here; it can be eaten for a little water.
    pub snow: bool,
    /// Trees here give shade.
    pub shade: bool,
    /// Plant species index in the catalog, `u16::MAX` for none.
    pub species: u16,
    /// Edible units here now (the plant plus food left by the operator).
    pub food: u16,
}

impl CellObs {
    /// Can be walked into: dry land, or water shallow enough to wade.
    pub fn passable(&self) -> bool {
        !self.frozen && self.water_depth_dm <= crate::env::WADE_DEPTH_DM
    }

    /// Water that can be drunk.
    pub fn drinkable(&self) -> bool {
        self.water && !self.frozen
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentObs {
    pub id: EntityId,
    pub dx: i8,
    pub dy: i8,
    pub asleep: bool,
    /// Looks ill (coughing, limping, feverish): sick with a noticeable
    /// severity, or injured.
    pub visibly_ill: bool,
    /// Infant, child, adolescent, adult or elder, as one can see.
    pub life_stage: LifeStage,
}
