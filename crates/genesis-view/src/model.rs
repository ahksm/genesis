//! JSON shapes of API v1 (see docs/api-v1.md).

use genesis_access::CommandKind;
use genesis_core::Need;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize)]
pub struct BrainOut {
    pub name: String,
    pub version: u32,
}

/// The publication profile of the world, in short.
#[derive(Clone, Debug, Serialize)]
pub struct ProfileOut {
    pub id: String,
    pub class: &'static str,
    pub version: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct WorldInfo {
    /// Random id of this launch of the program; not the access key.
    pub instance: String,
    pub name: String,
    pub seed: u64,
    pub salt: u64,
    pub width: u32,
    pub height: u32,
    pub sea_level: i16,
    pub max_elevation: i16,
    pub max_food_cap: u8,
    pub rules_version: u32,
    pub brain: BrainOut,
    pub created_by: String,
    pub ticks_per_hour: u64,
    pub ticks_per_day: u64,
    pub track_ticks: u64,
    pub profile: ProfileOut,
    /// Hash of the world passport (`/v1/manifest`).
    pub manifest_hash: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TimeOut {
    pub year: u64,
    pub day: u64,
    pub hour: u8,
    pub minute: u8,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SpeedOut {
    pub requested: f64,
    pub max: bool,
    pub actual: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LinkOut {
    pub segment: u64,
    pub hash: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentFrame {
    pub id: u64,
    pub x: i32,
    pub y: i32,
    pub asleep: bool,
    pub action: &'static str,
    pub hunger: u32,
    pub thirst: u32,
    pub energy: u32,
    pub health: u32,
    pub need: Option<&'static str>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Frame {
    /// The same as in [`WorldInfo`]: a page sees when the program was restarted.
    pub instance: String,
    pub tick: u64,
    pub time: TimeOut,
    pub time_text: String,
    pub paused: bool,
    pub speed: SpeedOut,
    pub alive: usize,
    pub dead: usize,
    pub agents: Vec<AgentFrame>,
    pub last_link: Option<LinkOut>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EventOut {
    pub id: u64,
    pub tick: u64,
    pub time_text: String,
    pub agent: Option<u64>,
    pub kind: &'static str,
    pub importance: u8,
    pub text: String,
    pub cause: Option<u64>,
    /// For `command_applied` and `command_rejected`: the command's number.
    pub command_id: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct WhyOut {
    pub event: EventOut,
    pub chain: Vec<EventOut>,
    pub facts: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct MemoryOut {
    pub water_places: u32,
    pub food_places: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeathOut {
    pub tick: u64,
    pub cause: &'static str,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentDetail {
    pub id: u64,
    pub alive: bool,
    pub x: i32,
    pub y: i32,
    pub asleep: bool,
    /// `None` for the dead: the body is not kept after death.
    pub hunger: Option<u32>,
    pub thirst: Option<u32>,
    pub energy: Option<u32>,
    pub health: u32,
    pub born_tick: u64,
    pub age_text: String,
    /// `None` for an agent that died before this launch.
    pub generation: Option<u32>,
    pub memory: Option<MemoryOut>,
    pub recent_events: Vec<EventOut>,
    pub death: Option<DeathOut>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TrackOut {
    pub from: u64,
    pub to: u64,
    pub agents: Vec<u64>,
    pub frames: Vec<Vec<[i32; 3]>>,
}

/// An operator command as it comes over the API. Numbers are wide so
/// that out-of-range values get a clear message instead of a parse error.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandIn {
    AddFood { x: i64, y: i64, radius: i64, units: i64 },
    SetRegrowth { percent: i64 },
    ClearFood { x: i64, y: i64, radius: i64 },
    SpawnAgent { x: i64, y: i64 },
    TendAgent { agent: i64, need: NeedIn },
}

impl CommandIn {
    /// The console command, for the access check.
    pub fn kind(&self) -> CommandKind {
        match self {
            CommandIn::AddFood { .. } => CommandKind::AddFood,
            CommandIn::SetRegrowth { .. } => CommandKind::SetRegrowth,
            CommandIn::ClearFood { .. } => CommandKind::ClearFood,
            CommandIn::SpawnAgent { .. } => CommandKind::SpawnAgent,
            CommandIn::TendAgent { .. } => CommandKind::TendAgent,
        }
    }
}

/// A need as the API names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NeedIn {
    Hunger,
    Thirst,
    Energy,
}

impl From<NeedIn> for Need {
    fn from(n: NeedIn) -> Need {
        match n {
            NeedIn::Hunger => Need::Hunger,
            NeedIn::Thirst => Need::Thirst,
            NeedIn::Energy => Need::Energy,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ProposalIn {
    pub command: CommandIn,
}

/// What the world did with a confirmed command.
#[derive(Clone, Debug, Serialize)]
pub struct ResultOut {
    pub applied: bool,
    pub text: String,
    pub event: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProposalOut {
    pub id: u64,
    pub command: CommandIn,
    pub summary: String,
    pub status: &'static str,
    pub command_id: Option<u64>,
    pub result: Option<ResultOut>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ControlOut {
    pub paused: bool,
    pub speed: ControlSpeed,
}

#[derive(Clone, Debug, Serialize)]
pub struct ControlSpeed {
    pub requested: f64,
    pub max: bool,
}
