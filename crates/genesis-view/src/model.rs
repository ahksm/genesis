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
    pub calendar: CalendarOut,
    pub climate: ClimateOut,
    /// Plant species of the catalog, by index (as in `/v1/layers/plants`).
    pub plants: Vec<PlantOut>,
    pub weather_kinds: Vec<KindOut>,
    pub temperature: TemperatureOut,
    pub water: WaterRulesOut,
    /// Most days one `/v1/stats` answer holds.
    pub stats_max_days: u64,
}

/// Where the calendar of the world starts, and its months and seasons.
#[derive(Clone, Debug, Serialize)]
pub struct CalendarOut {
    pub start: StartOut,
    pub days_per_year: u64,
    pub months: Vec<MonthOut>,
    pub seasons: Vec<SeasonOut>,
}

#[derive(Clone, Debug, Serialize)]
pub struct StartOut {
    /// Calendar day of tick 0: days since 1 January of year 1.
    pub calendar_day: u64,
    pub hour: u8,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct MonthOut {
    pub name: &'static str,
    /// As in a date: «12 апреля».
    pub genitive: &'static str,
    pub days: u16,
    pub season: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct SeasonOut {
    pub id: &'static str,
    pub name: &'static str,
    pub months: Vec<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ClimateOut {
    pub id: String,
    pub name: String,
    /// Shallow water freezes and snow lies in frost.
    pub freezes: bool,
    /// Mean air temperature in the middle of each month, deci-°C, January first.
    pub monthly_mean: [i16; 12],
    /// Daily swing around the mean on a clear day, ± deci-°C.
    pub diurnal_swing: i16,
}

/// A plant species of the catalog.
#[derive(Clone, Debug, Serialize)]
pub struct PlantOut {
    pub index: u16,
    pub id: String,
    pub name: String,
    /// `fruiting`, `vegetative` or `none` (no food).
    pub kind: &'static str,
    /// Hunger and thirst removed per unit eaten (scale 1 000 000).
    pub hunger_relief: u32,
    pub thirst_relief: u32,
    /// How much cooler it is in its shade in hot sun, deci-°C.
    pub shade: u16,
}

/// A machine name with its Russian word.
#[derive(Clone, Debug, Serialize)]
pub struct KindOut {
    pub id: &'static str,
    pub name: &'static str,
}

/// How air and felt temperature vary from place to place.
#[derive(Clone, Debug, Serialize)]
pub struct TemperatureOut {
    /// Air cools with height: deci-°C per kilometre.
    pub lapse_per_km: i32,
    /// Felt temperature of comfort for an adult, deci-°C.
    pub comfort_low: i16,
    pub comfort_high: i16,
    /// Shade cools when the light is at least this and the air at least
    /// `shade_air` deci-°C.
    pub shade_light: u16,
    pub shade_air: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct WaterRulesOut {
    /// Water up to this depth (dm) can be waded through.
    pub wade_depth: u8,
    /// Water shallower than this freezes in frost.
    pub freeze_depth: u8,
    /// Water up to this depth is stagnant when the day is warm.
    pub stagnant_depth: u8,
    pub stagnant_temp: i16,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TimeOut {
    pub year: u64,
    pub day: u64,
    pub hour: u8,
    pub minute: u8,
}

/// The calendar date of a frame.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DateOut {
    pub year: u64,
    pub month: u8,
    /// Day of the month.
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub day_of_year: u64,
    /// Days since 1 January of year 1, as in `/v1/stats`.
    pub calendar_day: u64,
    pub season: &'static str,
    pub season_text: &'static str,
    /// «12 апреля, 1-й год, 06:00».
    pub text: String,
}

/// Weather and light now.
#[derive(Clone, Debug, Default, Serialize)]
pub struct WeatherOut {
    pub kind: &'static str,
    pub text: &'static str,
    /// Air temperature at elevation 0, deci-°C.
    pub air: i16,
    /// 0 (dark night) ..= 1000 (full daylight).
    pub light: u16,
    pub raining: bool,
    pub snowing: bool,
    /// A thunderstorm (wind) now.
    pub storm: bool,
}

/// Water of the day; `version` changes whenever `/v1/layers/water` does.
#[derive(Clone, Debug, Default, Serialize)]
pub struct WaterOut {
    /// Water table below the wettest level, dm.
    pub drop: u8,
    pub frost: bool,
    pub snow_cover: bool,
    /// Shallow water stands still and warms today.
    pub stagnant: bool,
    pub version: u64,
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
    pub date: DateOut,
    pub weather: WeatherOut,
    pub water: WaterOut,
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

#[derive(Clone, Debug, Serialize)]
pub struct MemoryOut {
    pub water_places: u32,
    pub food_places: u32,
    /// Remembered water places later seen dry, since birth.
    pub water_dried: u32,
    /// Where the agent last fell asleep.
    pub home: Option<CellOut>,
    /// Foods learned by eating, the most filling first.
    pub foods: Vec<FoodOut>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct CellOut {
    pub x: i32,
    pub y: i32,
}

/// A species as an agent knows it from eating.
#[derive(Clone, Debug, Serialize)]
pub struct FoodOut {
    pub species: u16,
    pub id: String,
    pub name: String,
    /// Hunger relief felt per bite (scale 1 000 000), running average.
    pub relief: u32,
    pub bites: u32,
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
    /// What it did on the last tick, as in the frame; `None` for the dead.
    pub action: Option<&'static str>,
    pub action_text: Option<&'static str>,
    /// Core body and felt temperature, deci-°C; wetness, ‰.
    pub core_temp: Option<i16>,
    pub felt_temp: Option<i16>,
    pub wet: Option<u16>,
    /// How it feels: `freezing`, `cool`, `comfortable`, `hot`, `overheating`.
    pub feels: Option<&'static str>,
    pub feels_text: Option<&'static str>,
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
    Cold,
    Heat,
}

impl From<NeedIn> for Need {
    fn from(n: NeedIn) -> Need {
        match n {
            NeedIn::Hunger => Need::Hunger,
            NeedIn::Thirst => Need::Thirst,
            NeedIn::Energy => Need::Energy,
            NeedIn::Cold => Need::Cold,
            NeedIn::Heat => Need::Heat,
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

/// Mean, minimum and maximum over living agents, one entry per day.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SpreadOut {
    pub mean: Vec<i64>,
    pub min: Vec<i64>,
    pub max: Vec<i64>,
}

/// `GET /v1/stats`: one entry per calendar day in every array.
#[derive(Clone, Debug, Default, Serialize)]
pub struct StatsOut {
    /// Calendar days of the whole history kept (`None` before the first day ends).
    pub first_day: Option<u64>,
    pub last_day: Option<u64>,
    /// Calendar days of this answer.
    pub from_day: Option<u64>,
    pub to_day: Option<u64>,
    pub max_days: u64,
    pub species: Vec<PlantOut>,
    pub weather_kinds: Vec<KindOut>,
    pub day: Vec<u64>,
    pub date_text: Vec<String>,
    pub year: Vec<u64>,
    pub month: Vec<u8>,
    pub day_of_month: Vec<u8>,
    pub alive: Vec<u32>,
    pub births: Vec<u32>,
    /// Deaths during the day by cause, every cause listed.
    pub deaths: std::collections::BTreeMap<&'static str, Vec<u32>>,
    pub critical: Vec<u32>,
    pub hunger: SpreadOut,
    pub thirst: SpreadOut,
    pub energy: SpreadOut,
    pub health: SpreadOut,
    pub core_temp: SpreadOut,
    /// Edible units on the map at the end of the day: `food[species][day]`.
    pub food: Vec<Vec<u64>>,
    pub food_operator: Vec<u64>,
    /// Units eaten during the day: `eaten[species][day]`.
    pub eaten: Vec<Vec<u64>>,
    pub eaten_operator: Vec<u64>,
    pub water_cells: Vec<u32>,
    pub frozen_cells: Vec<u32>,
    pub snow_cover: Vec<bool>,
    pub temp_min: Vec<i16>,
    pub temp_mean: Vec<i16>,
    pub temp_max: Vec<i16>,
    pub rain_mm: Vec<u16>,
    pub weather: Vec<&'static str>,
}
