//! Events: what happened in a tick. Events are outputs of the core, so a
//! replay produces exactly the same events again.

use crate::ids::{EntityId, EventId};
use crate::time::Tick;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub tick: Tick,
    pub agent: Option<EntityId>,
    pub kind: EventKind,
    /// The earlier event that led to this one, for the «Почему?» chain.
    pub cause: Option<EventId>,
}

/// Kinds of events. Variants are part of the stored format: only append.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    Spawned {
        x: i32,
        y: i32,
    },
    FellAsleep,
    WokeUp {
        slept_ticks: u64,
    },
    /// Energy ran out while awake: the agent fell asleep where it stood.
    Collapsed,
    Ate {
        units: u16,
    },
    Drank,
    NeedCritical {
        need: Need,
    },
    NeedRelieved {
        need: Need,
    },
    Died {
        cause: DeathCause,
        age_ticks: u64,
    },
    CommandApplied {
        command_id: u64,
        cells: u32,
    },
    CommandRejected {
        command_id: u64,
        reason: RejectReason,
    },
}

impl EventKind {
    /// 0 routine, 1 notable, 2 important, 3 critical.
    pub fn importance(&self) -> u8 {
        match self {
            EventKind::Ate { .. } | EventKind::Drank => 0,
            EventKind::FellAsleep | EventKind::WokeUp { .. } | EventKind::NeedRelieved { .. } => 1,
            EventKind::Spawned { .. }
            | EventKind::Collapsed
            | EventKind::NeedCritical { .. }
            | EventKind::CommandApplied { .. }
            | EventKind::CommandRejected { .. } => 2,
            EventKind::Died { .. } => 3,
        }
    }
}

/// Needs of a body. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Need {
    Hunger,
    Thirst,
    Energy,
    /// The body is cooling down (core temperature below normal).
    Cold,
    /// The body is overheating (core temperature above normal).
    Heat,
}

impl Need {
    pub const COUNT: usize = 5;
    pub const ALL: [Need; Need::COUNT] = [Need::Hunger, Need::Thirst, Need::Energy, Need::Cold, Need::Heat];

    pub fn index(self) -> usize {
        match self {
            Need::Hunger => 0,
            Need::Thirst => 1,
            Need::Energy => 2,
            Need::Cold => 3,
            Need::Heat => 4,
        }
    }
}

/// Causes of death. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DeathCause {
    Starvation,
    Dehydration,
    Exhaustion,
    /// Core temperature fell too low.
    Hypothermia,
    /// Core temperature rose too high.
    Heatstroke,
}

impl DeathCause {
    pub const ALL: [DeathCause; 5] = [
        DeathCause::Starvation,
        DeathCause::Dehydration,
        DeathCause::Exhaustion,
        DeathCause::Hypothermia,
        DeathCause::Heatstroke,
    ];
}

/// Why a command was not applied. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    OutOfBounds,
    OutOfRange,
    /// The cell is water.
    NotLand,
    /// The world already has [`crate::world::MAX_AGENTS`] living agents.
    TooMany,
    /// No living agent with this id.
    NoSuchAgent,
}
