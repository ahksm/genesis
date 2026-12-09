//! Events: what happened in a tick. Events are outputs of the core, so a
//! replay produces exactly the same events again.

use crate::ids::{EntityId, EventId};
use crate::life::Sex;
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
    /// Caught a disease (incubation starts). Agents do not notice it; the
    /// observer does. The cause is the infection of the agent it came from
    /// (contact) or the injury (wound); none for a first case.
    Infected {
        disease: u16,
        via: Transmission,
    },
    /// The first symptoms; the cause is the `Infected` event. It is the
    /// cause of a death from this illness.
    FellIll {
        disease: u16,
        severity: u16,
    },
    /// The illness is over; the cause is the `FellIll` event (none when
    /// the operator ended it before the symptoms).
    Recovered {
        disease: u16,
    },
    Injured {
        severity: u16,
    },
    /// The injury healed; the cause is the `Injured` event.
    WoundHealed,
    /// Reached the elder age (45 years).
    BecameElder,
    /// Mated with `partner` (both chose it); each partner gets one.
    Mated {
        partner: EntityId,
    },
    /// A pregnancy began (the observer sees it; the agents do not). The
    /// cause is the mother's `Mated` event.
    Conceived {
        father: EntityId,
    },
    /// The pregnancy can be noticed (about day 90); the cause is `Conceived`.
    PregnancyNoticed,
    /// A child was born; the actor is the child, the cause the mother's
    /// `Conceived` event.
    Born {
        mother: EntityId,
        father: EntityId,
        /// One of twins.
        twin: bool,
        sex: Sex,
    },
    /// The pregnancy ended without a birth; the cause is `Conceived`.
    Miscarried,
    /// The child no longer nurses.
    Weaned,
    /// Reached the adult age (16 years).
    BecameAdult,
    /// Somebody saw ground of this chunk for the first time (the actor is
    /// the one who saw it). Operator knowledge: agents are never told.
    ChunkDiscovered {
        cx: i32,
        cy: i32,
    },
    /// Took a piece of matter into a hand: from the ground, or new from a
    /// stock of the patch (`stock` is its index in the catalog).
    Picked {
        piece: EntityId,
        stock: Option<u16>,
    },
    /// Let a piece fall onto the ground of its patch (also when the holder
    /// died or needed the hand for a child).
    Dropped {
        piece: EntityId,
    },
    /// Struck a piece with another. `flake` is the piece that came off, if
    /// any; it falls to the ground of the patch.
    Struck {
        hammer: EntityId,
        target: EntityId,
        flake: Option<EntityId>,
    },
    /// Cut a piece through with the edge of another; `part` is the new
    /// piece cut off (it falls to the ground of the patch).
    CutThrough {
        tool: EntityId,
        target: EntityId,
        part: EntityId,
    },
    /// Broke a stick over the knee; `part` is the other half, now in the
    /// other hand.
    Broke {
        piece: EntityId,
        part: EntityId,
    },
    /// Placed a piece on the site of the patch; `stayed` is false if it
    /// fell to the ground at once.
    Placed {
        piece: EntityId,
        stayed: bool,
    },
    /// A placed piece fell to the ground: what held it up was taken away.
    Fell {
        piece: EntityId,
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
            EventKind::Infected { .. }
            | EventKind::Recovered { .. }
            | EventKind::WoundHealed
            | EventKind::BecameElder => 1,
            EventKind::FellIll { .. } | EventKind::Injured { .. } => 2,
            EventKind::Mated { .. }
            | EventKind::Conceived { .. }
            | EventKind::PregnancyNoticed
            | EventKind::Weaned
            | EventKind::BecameAdult
            | EventKind::ChunkDiscovered { .. } => 1,
            EventKind::Picked { .. }
            | EventKind::Dropped { .. }
            | EventKind::Struck { flake: None, .. }
            | EventKind::Placed { .. }
            | EventKind::Fell { .. } => 0,
            EventKind::Struck { flake: Some(_), .. } | EventKind::CutThrough { .. } | EventKind::Broke { .. } => 1,
            EventKind::Miscarried => 2,
            EventKind::Born { .. } => 3,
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

/// How a disease was caught. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Transmission {
    /// From an infectious agent within one cell.
    Contact,
    /// From drinking stagnant water.
    Water,
    /// From eating a plant of this species.
    Food { species: u16 },
    /// An open injury went bad.
    Wound,
    /// A first case, from the surroundings.
    Environment,
    /// The operator's command «Заразить агента».
    Operator,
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
    /// A disease; the `FellIll` event that caused it names which.
    Illness,
    /// Old age (the yearly hazard of the old).
    OldAge,
    /// An injury (a severe one bleeds while it is fresh).
    Injury,
    /// Giving birth; the cause event is the `Born` of the (first) child.
    Childbirth,
}

impl DeathCause {
    pub const ALL: [DeathCause; 9] = [
        DeathCause::Starvation,
        DeathCause::Dehydration,
        DeathCause::Exhaustion,
        DeathCause::Hypothermia,
        DeathCause::Heatstroke,
        DeathCause::Illness,
        DeathCause::OldAge,
        DeathCause::Injury,
        DeathCause::Childbirth,
    ];
}

/// Why a command was not applied. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    /// Beyond [`crate::chunk::MAX_COORD`]: the world has no edge, but its
    /// coordinates have a limit.
    OutOfBounds,
    OutOfRange,
    /// The cell is water.
    NotLand,
    /// The world already has [`crate::world::MAX_AGENTS`] living agents.
    TooMany,
    /// No living agent with this id.
    NoSuchAgent,
    /// The agent is immune to this disease.
    Immune,
    /// The agent already has this disease.
    AlreadyIll,
    /// No disease with this index in the catalog.
    NoSuchDisease,
    /// Nothing to heal: no illness and no injury.
    NotIll,
    /// A wound infection needs an open injury.
    NoInjury,
}
