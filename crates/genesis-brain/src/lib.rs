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

pub mod any;
pub mod cause;
pub mod craft;
pub mod v0;
pub mod v1;

pub use any::{AnyBrain, Kind};
pub use cause::{Cause, Controller, Drive, Need, Recall, Rule, Target, TargetFrom};
pub use v1::LearnedItem;

use genesis_core::numbers::{NumberDef, Override};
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
    /// Its camp: the place it comes back to for the night.
    pub camp: Option<CampMemory>,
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
    /// Possible partners it prefers now, the most preferred first (at
    /// most three), with what the preference was learned from.
    pub partners: Vec<PartnerPreference>,
    /// Others it learned to treat as kin, and how (learned, never told).
    pub kin: Vec<KinMemory>,
    /// What it is doing for a child now (or, as a child, whom it follows).
    pub care: Option<CareNow>,
    /// As a child: the one who nursed and carried it most, if anyone.
    pub attached_to: Option<EntityId>,
}

/// The camp of an agent: the place where it sleeps at night (its own
/// experience: nobody tells it where the camp is).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampMemory {
    pub x: i32,
    pub y: i32,
    /// Since when this place is the camp.
    pub since: Tick,
    /// Nights slept at the camp since then.
    pub nights: u32,
    /// Nights among the last 30 that ended a day on which its hunger was
    /// critical.
    pub lean_nights: u32,
    /// Why the camp does not hold it for now, if it does not.
    pub released: Option<CampRelease>,
    /// The agent is a child: its camp is besides wherever it lies down
    /// beside the one it is attached to.
    pub child: bool,
    /// Times its camp moved after a hungry month, and for other reasons
    /// (nights slept elsewhere, looking for the others), since birth.
    pub moved_lean: u32,
    pub moved_other: u32,
}

/// Why a camp does not hold its agent. Only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CampRelease {
    /// After a hungry month it looks for a place with food.
    Lean,
    /// After nights alone at the camp it looks for the others.
    Alone,
}

impl CampMemory {
    /// One line for the observer, with the place as the numbers of its
    /// patch (the page tells places from the start instead and makes its
    /// own text).
    pub fn describe(&self) -> String {
        let mut text = format!(
            "стоянка: участок ({}, {}); ночей там — {}; ночей после голодного дня из последних 30 — {}",
            self.x, self.y, self.nights, self.lean_nights
        );
        match self.released {
            Some(CampRelease::Lean) => text.push_str("; после голодного месяца ищет новое место"),
            Some(CampRelease::Alone) => text.push_str("; остался один и ищет своих"),
            None => {}
        }
        text
    }
}

/// A possible partner and why the agent prefers it (learned).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartnerPreference {
    pub agent: EntityId,
    /// How much it is preferred: higher is better.
    pub appeal: i32,
    /// Hours spent near each other as adults.
    pub familiar_hours: u32,
    /// Times they mated.
    pub mated: u32,
    /// Seen looking ill in the last days (less preferred).
    pub looked_ill: bool,
    /// They grew up near each other (much less preferred until no one
    /// else has been met for a long time).
    pub reared_together: bool,
}

/// How an agent learned that another is kin. Only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum KinCue {
    /// The other nursed it.
    NursedMe,
    /// The other carried it as a young child.
    CarriedMe,
    /// It nursed the other.
    Nursed,
    /// It carried the other as a young child.
    Carried,
    /// It first saw the other as an infant with the one who nursed or
    /// carried it (a younger sibling, most likely).
    CarerInfant,
    /// It first saw the other as an infant with someone it had mated with
    /// (its own child, most likely).
    MateInfant,
    /// They grew up near each other (time close while it was small).
    RearedTogether,
}

/// Another agent remembered as kin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KinMemory {
    pub agent: EntityId,
    pub cues: Vec<KinCue>,
    /// When it first saw the other.
    pub since: Tick,
    /// The other one, when it was first seen as an infant with someone
    /// (for [`KinCue::CarerInfant`] and [`KinCue::MateInfant`]).
    pub with: Option<EntityId>,
}

/// What an agent is doing for a child now. Only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CareKind {
    /// Carries it.
    Carrying,
    /// Nurses it.
    Nursing,
    /// Gives it a bite.
    Feeding,
    /// Goes to it (it cries, or it was left behind).
    GoingTo,
    /// Waits for it to keep up.
    Waiting,
    /// Picks it up.
    PickingUp,
    /// Puts it down (to eat or drink beside it).
    PuttingDown,
    /// As a child: keeps near the one it is attached to.
    Following,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CareNow {
    pub kind: CareKind,
    pub agent: EntityId,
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
    #[error("числа мозга: {0}")]
    Number(String),
}

pub trait Brain {
    fn describe(&self) -> BrainInfo;

    /// Numbers of this brain in the registry (`brain.*`), with defaults,
    /// ranges and sources. A brain without such numbers lists none.
    fn number_defs(&self) -> &'static [NumberDef] {
        &[]
    }

    /// Runs with these values of its numbers instead of the defaults (the
    /// overrides of the world passport; names from
    /// [`Brain::number_defs`]). Decisions still enter the world only
    /// through the log, so a replay does not depend on them. Called before
    /// the first decision.
    fn set_numbers(&mut self, overrides: &[Override]) -> Result<(), BrainError> {
        match overrides.first() {
            None => Ok(()),
            Some(o) => Err(BrainError::Number(genesis_core::numbers::unknown(&o.name))),
        }
    }

    /// Decides what every observed agent does next. `observations` are in
    /// ascending agent order; the answer has one decision per agent, in
    /// the same order. Agents missing from `observations` are dead.
    fn decide_batch(&mut self, tick: Tick, observations: &[Observation]) -> Vec<Decision>;

    /// Like [`Brain::decide_batch`], with the cause of each decision in
    /// the same order. A brain that cannot tell returns no causes (an
    /// empty list); then none are recorded.
    fn decide_batch_explained(&mut self, tick: Tick, observations: &[Observation]) -> (Vec<Decision>, Vec<Cause>) {
        (self.decide_batch(tick, observations), Vec::new())
    }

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
