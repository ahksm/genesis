//! Inputs of a tick. Everything that is not a pure function of the state
//! enters the core here, and the shell writes it to the log before it is
//! applied. Variants are part of the stored format: only append.

use crate::event::Need;
use crate::ids::EntityId;
use crate::life::Sex;
use crate::matter::Hand;
use crate::time::Tick;
use serde::{Deserialize, Serialize};

/// Eight compass directions. North is towards smaller `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Dir {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW,
}

impl Dir {
    pub const ALL: [Dir; 8] = [Dir::N, Dir::NE, Dir::E, Dir::SE, Dir::S, Dir::SW, Dir::W, Dir::NW];

    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::N => (0, -1),
            Dir::NE => (1, -1),
            Dir::E => (1, 0),
            Dir::SE => (1, 1),
            Dir::S => (0, 1),
            Dir::SW => (-1, 1),
            Dir::W => (-1, 0),
            Dir::NW => (-1, -1),
        }
    }

    /// Direction of a step from the origin towards `(dx, dy)`.
    pub fn towards(dx: i32, dy: i32) -> Option<Dir> {
        Some(match (dx.signum(), dy.signum()) {
            (0, -1) => Dir::N,
            (1, -1) => Dir::NE,
            (1, 0) => Dir::E,
            (1, 1) => Dir::SE,
            (0, 1) => Dir::S,
            (-1, 1) => Dir::SW,
            (-1, 0) => Dir::W,
            (-1, -1) => Dir::NW,
            _ => return None,
        })
    }

    /// The direction `steps` eighths of a turn clockwise.
    pub fn turn(self, steps: i32) -> Dir {
        let i = Dir::ALL.iter().position(|d| *d == self).unwrap_or(0) as i32;
        Dir::ALL[(i + steps).rem_euclid(8) as usize]
    }
}

/// What an agent tries to do in a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Idle,
    Move(Dir),
    /// Eat from the plant on the agent's own cell (operator food first).
    /// For roots this is digging by hand: it does not always succeed.
    Eat,
    /// Drink from unfrozen water on or next to the agent's cell, or eat
    /// snow on its own cell (slow, and it chills).
    Drink,
    Sleep,
    /// Lie down awake: less energy spent than standing, and no waking up
    /// to do afterwards.
    Rest,
    /// Mate with an adult of the other sex within one cell. It happens only
    /// when both choose it toward each other within the catalog's window.
    Mate(EntityId),
    /// A lactating female nurses an adjacent or carried child under 3.
    Nurse(EntityId),
    /// Take one bite from the food on one's own cell and give it to
    /// someone beside (or a carried child) past the age of solid food:
    /// a child, or a grown one who does not walk to the food (rules v13).
    Feed(EntityId),
    /// Pick up an adjacent child under 3 (one at a time).
    Carry(EntityId),
    /// Put down the child one carries.
    PutDown,
    /// Take a piece into a free hand: one lying on one's own patch, or a
    /// new one from a stock of the patch (`docs/design/material-culture.md`,
    /// section 7). A child in arms takes the left hand.
    Pick(PickTarget),
    /// Let the piece in a hand fall onto the ground of one's patch.
    Drop(Hand),
    /// Strike with the piece in `hand` (the hammer) a piece held in the
    /// other hand or lying on one's own patch, aiming at a platform angle
    /// and depth with a swing of some strength (`crate::knap`).
    Strike {
        hand: Hand,
        target: StrikeTarget,
        blow: crate::knap::Blow,
    },
    /// Draw the sharpest edge of the piece in `hand` across a piece held in
    /// the other hand or lying on one's patch, at `at_permille` of its
    /// length; a groove deepens each tick until the piece parts
    /// (`crate::work`).
    Cut {
        hand: Hand,
        target: StrikeTarget,
        at_permille: u16,
    },
    /// Bend the stick in `hand` over the knee with both hands (the other
    /// hand must be free); it breaks in the middle if it is weak enough.
    Break(Hand),
    /// Put the piece in `hand` on the site lattice of one's patch, its
    /// ends at spots `a` and `b` (`crate::site`). It stays if both ends
    /// rest on the ground or on another placed piece; otherwise it falls.
    Place {
        hand: Hand,
        a: crate::site::Spot,
        b: crate::site::Spot,
    },
}

/// What [`Action::Strike`] hits or [`Action::Cut`] cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrikeTarget {
    /// The piece in the other hand.
    OtherHand,
    /// A piece lying on the striker's patch (struck on the ground).
    Ground(EntityId),
}

/// What [`Action::Pick`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PickTarget {
    /// A piece lying on the agent's own patch.
    Piece(EntityId),
    /// The next piece of a stock of the patch (index in the catalog's
    /// stocks); which one comes is drawn.
    Stock(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub agent: EntityId,
    pub action: Action,
}

/// Operator commands with fixed limits. Natural-language requests are
/// mapped to exactly one of these before they reach the core.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorldCommand {
    /// Add food on land cells within `radius` of `(x, y)`.
    AddFood { x: i32, y: i32, radius: u8, units: u16 },
    /// Plant growth as a percentage of normal (100). 0 is a drought.
    SetRegrowth { percent: u16 },
    /// Remove all food on land cells within `radius` of `(x, y)`.
    ClearFood { x: i32, y: i32, radius: u8 },
    /// A new agent on the land cell `(x, y)`: of this sex and age in
    /// years if given, otherwise drawn (an adult of the founders' ages).
    SpawnAgent { x: i32, y: i32, sex: Option<Sex>, age_years: Option<u16> },
    /// Relieve one need of a living agent at once.
    TendAgent { agent: EntityId, need: Need },
    /// Infect a living agent with a disease (catalog index): incubation
    /// starts now. Rejected if the agent is immune or already has it.
    InfectAgent { agent: EntityId, disease: u16 },
    /// End all illnesses and the injury of a living agent, with immunity
    /// as after a recovery.
    HealAgent { agent: EntityId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandEnvelope {
    pub id: u64,
    pub command: WorldCommand,
}

/// Everything applied in one tick, in the order it is applied: commands
/// first, then agent decisions in ascending agent order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickInputs {
    pub tick: Tick,
    pub decisions: Vec<Decision>,
    pub commands: Vec<CommandEnvelope>,
}
