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
    /// Diseases of the catalog, by index (as in `/v1/stats`).
    pub diseases: Vec<DiseaseOut>,
    /// Life stages by age, youngest first.
    pub life_stages: Vec<LifeStageOut>,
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

/// A disease of the catalog.
#[derive(Clone, Debug, Serialize)]
pub struct DiseaseOut {
    pub index: u16,
    pub id: String,
    pub name: String,
    /// `infection`, `poisoning` or `wound_infection`.
    pub kind: &'static str,
    /// Passes from agent to agent.
    pub contagious: bool,
    /// How it is caught: `contact`, `water`, `food`, `wound`, `environment`.
    pub via: Vec<&'static str>,
    /// Plant species that cause it when eaten (indices of `plants`).
    pub food: Vec<u16>,
    /// Days of illness, inclusive range; a wound infection lasts until the wound heals.
    pub sick_days: [u16; 2],
    /// Days of immunity after recovery, inclusive range; `[0, 0]` none.
    pub immunity_days: [u16; 2],
}

/// A life stage and the age it starts at.
#[derive(Clone, Debug, Serialize)]
pub struct LifeStageOut {
    pub id: &'static str,
    pub name: &'static str,
    pub from_years: u64,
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
    /// Health marks for the map, bits: [`MARK_SICK`], [`MARK_LOOKS_ILL`],
    /// [`MARK_INJURED`], [`MARK_INFECTIOUS`], [`MARK_INCUBATING`].
    pub marks: u8,
}

/// Ill with symptoms of at least one disease.
pub const MARK_SICK: u8 = 1;
/// Looks ill to others: noticeably sick (severity from 25 %) or injured.
pub const MARK_LOOKS_ILL: u8 = 2;
/// An open wound.
pub const MARK_INJURED: u8 = 4;
/// Can pass a contagious disease on now (the observer sees it, agents do not).
pub const MARK_INFECTIOUS: u8 = 8;
/// Infected, no symptoms yet.
pub const MARK_INCUBATING: u8 = 16;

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
    /// Foods it avoids now: it felt sick after eating them (learned).
    pub aversions: Vec<AversionOut>,
    /// Water places it avoids now: it felt sick after drinking there.
    pub bad_water: Vec<BadWaterOut>,
    /// Agents who look ill that it kept away from in the last hour.
    pub avoiding: Vec<u64>,
    /// Partners it prefers now (learned), the most preferred first, at
    /// most three.
    pub partners: Vec<PartnerOut>,
    /// Others it learned to treat as kin, and how (learned, never told).
    pub kin: Vec<KinOut>,
    /// What it is doing for a child now; as a child, whom it keeps near.
    pub care: Option<CareOut>,
    /// As a child: the one who nursed and carried it most.
    pub attached_to: Option<u64>,
}

/// A possible partner and what the preference was learned from.
#[derive(Clone, Debug, Serialize)]
pub struct PartnerOut {
    pub agent: u64,
    /// How much it is preferred (higher is better; 100 for a stranger).
    pub appeal: i32,
    pub familiar_hours: u32,
    pub mated: u32,
    pub looked_ill: bool,
    pub reared_together: bool,
    /// «A7 — рядом 120 часов, образовывали пару 12 раз».
    pub text: String,
}

/// Another agent remembered as kin.
#[derive(Clone, Debug, Serialize)]
pub struct KinOut {
    pub agent: u64,
    /// `nursed_me`, `carried_me`, `nursed`, `carried`, `carer_infant`,
    /// `mate_infant`, `reared_together`.
    pub cues: Vec<&'static str>,
    /// When it first saw the other.
    pub since_tick: u64,
    /// With whom it first saw the other as an infant.
    pub with: Option<u64>,
    /// «A3 кормила её грудью; A3 носила её на руках».
    pub text: String,
}

/// What an agent does for a child now.
#[derive(Clone, Debug, Serialize)]
pub struct CareOut {
    /// `carrying`, `nursing`, `feeding`, `going_to`, `waiting`,
    /// `picking_up`, `putting_down`, `following`.
    pub kind: &'static str,
    pub agent: u64,
    /// «несёт на руках A14».
    pub text: String,
}

/// A food the agent avoids after it felt sick.
#[derive(Clone, Debug, Serialize)]
pub struct AversionOut {
    pub species: u16,
    pub id: String,
    pub name: String,
    /// When nausea last followed a meal of it, and until when it is avoided.
    pub since_tick: u64,
    pub until_tick: u64,
    /// Meals of it, and how many were followed by nausea.
    pub meals: u32,
    pub sick: u32,
    /// The illness that made it sick then, as the observer knows it; `None`
    /// when the server did not see it.
    pub illness: Option<String>,
    /// «не ест: ядовитые ягоды — после отравления 14 июня, 1-й год».
    pub text: String,
}

/// A water place the agent avoids after it felt sick.
#[derive(Clone, Debug, Serialize)]
pub struct BadWaterOut {
    pub x: i32,
    pub y: i32,
    pub since_tick: u64,
    pub until_tick: u64,
    pub text: String,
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
    /// Age now (or at death): days and whole years.
    pub age_days: u64,
    pub age_years: u64,
    /// `infant`, `child`, `adolescent`, `adult`, `elder`.
    pub life_stage: &'static str,
    pub life_stage_text: &'static str,
    /// «взрослый, 27 лет».
    pub life_text: String,
    /// `None` for an agent that died before this launch.
    pub generation: Option<u32>,
    /// Illnesses, immunity, injury and how it feels; `None` for the dead.
    pub condition: Option<ConditionOut>,
    pub memory: Option<MemoryOut>,
    pub recent_events: Vec<EventOut>,
    pub death: Option<DeathOut>,
}

/// The health of a living agent as the observer sees it.
#[derive(Clone, Debug, Serialize)]
pub struct ConditionOut {
    /// How unwell it feels, 0..=1000; pain and nausea, 0..=1000; fever felt.
    pub malaise: u16,
    pub pain: u16,
    pub nausea: u16,
    pub fever: bool,
    /// Ill with symptoms; looks ill to others; can pass a disease on now.
    pub sick: bool,
    pub looks_ill: bool,
    pub infectious: bool,
    /// Infections and illnesses, in catalog order.
    pub illnesses: Vec<IllnessOut>,
    pub immunities: Vec<ImmunityOut>,
    pub injury: Option<InjuryOut>,
    /// «здоров», «болен: простуда», «болен: лихорадка; ранен».
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct IllnessOut {
    pub disease: u16,
    pub id: String,
    pub name: String,
    /// `incubating` (infected, no symptoms yet) or `sick`.
    pub stage: &'static str,
    /// Incubating: when the symptoms start.
    pub onset_tick: Option<u64>,
    /// Sick: since when, and when it is expected to end (`None` for a
    /// wound infection: it lasts until the wound heals).
    pub since_tick: Option<u64>,
    pub until_tick: Option<u64>,
    /// Sick: severity, ‰; day of the illness (from 1) and its expected length in days.
    pub severity: Option<u16>,
    pub day: Option<u64>,
    pub days: Option<u64>,
    pub infectious: bool,
    /// The `infected` event, and the `fell_ill` event once ill.
    pub infected_event: u64,
    pub fell_ill_event: Option<u64>,
    /// «скрытый период», «болеет, 3-й день из ~6».
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ImmunityOut {
    pub disease: u16,
    pub id: String,
    pub name: String,
    pub until_tick: u64,
    /// «иммунитет до 12 марта, 2-й год».
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct InjuryOut {
    /// Severity when it happened, and now (it falls as the wound heals), ‰.
    pub severity: u16,
    pub severity_now: u16,
    pub since_tick: u64,
    /// When it heals at the pace so far (rest brings it closer, hunger and
    /// infection push it away), and whole days until then.
    pub heals_tick: u64,
    pub days_left: u64,
    /// A wound infection got in (hidden or already showing).
    pub infected: bool,
    /// The `injured` event.
    pub event: u64,
    /// «рана, заживёт примерно через 5 дней», «в рану попала зараза, …»,
    /// «рана воспалилась, …».
    pub text: String,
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
    AddFood {
        x: i64,
        y: i64,
        radius: i64,
        units: i64,
    },
    SetRegrowth {
        percent: i64,
    },
    ClearFood {
        x: i64,
        y: i64,
        radius: i64,
    },
    /// `sex` (`female`/`male`) and `age_years` are optional: drawn when
    /// left out (an adult of the founders' ages).
    SpawnAgent {
        x: i64,
        y: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sex: Option<SexIn>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        age_years: Option<i64>,
    },
    TendAgent {
        agent: i64,
        need: NeedIn,
    },
    /// `disease` is the id of a disease of the catalog (`/v1/world`).
    InfectAgent {
        agent: i64,
        disease: String,
    },
    HealAgent {
        agent: i64,
    },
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
            CommandIn::InfectAgent { .. } => CommandKind::InfectAgent,
            CommandIn::HealAgent { .. } => CommandKind::HealAgent,
        }
    }
}

/// A sex as the API names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SexIn {
    Female,
    Male,
}

impl From<SexIn> for genesis_core::Sex {
    fn from(s: SexIn) -> Self {
        match s {
            SexIn::Female => genesis_core::Sex::Female,
            SexIn::Male => genesis_core::Sex::Male,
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
    /// Diseases, as `diseases` in `/v1/world`: `sick[i]` and the other
    /// per-disease arrays are about the disease with `index` = i.
    pub diseases: Vec<DiseaseOut>,
    /// Ill with symptoms, infected without symptoms yet and immune at the
    /// end of the day: `sick[disease][day]`.
    pub sick: Vec<Vec<u32>>,
    pub incubating: Vec<Vec<u32>>,
    pub immune: Vec<Vec<u32>>,
    /// New infections and recoveries during the day: `infections[disease][day]`.
    pub infections: Vec<Vec<u32>>,
    pub recoveries: Vec<Vec<u32>>,
    /// Agents ill with anything at the end of the day.
    pub sick_agents: Vec<u32>,
    /// Open injuries at the end of the day, and new ones during it.
    pub injured: Vec<u32>,
    pub injuries: Vec<u32>,
    /// Age of the living at the end of the day, days.
    pub age_days: SpreadOut,
    /// Living agents aged 45 or more.
    pub elders: Vec<u32>,
    /// Children born during the day by sex, deliveries of twins,
    /// miscarriages and mothers who died giving birth.
    pub births_female: Vec<u32>,
    pub births_male: Vec<u32>,
    pub twin_births: Vec<u32>,
    pub miscarriages: Vec<u32>,
    pub maternal_deaths: Vec<u32>,
    /// Pregnant and nursing women at the end of the day.
    pub pregnant: Vec<u32>,
    pub nursing_mothers: Vec<u32>,
    /// Life stages in order; the living by stage and sex at the end of the
    /// day: `stage_female[stage][day]`.
    pub stages: Vec<KindOut>,
    pub stage_female: Vec<Vec<u32>>,
    pub stage_male: Vec<Vec<u32>>,
    /// 5-year age bands («0–4» … «100+»); the living by band and sex at
    /// the end of the day: `pyramid_female[band][day]`.
    pub pyramid_bands: Vec<String>,
    pub pyramid_female: Vec<Vec<u32>>,
    pub pyramid_male: Vec<Vec<u32>>,
    /// Highest generation among the living (founders 0).
    pub max_generation: Vec<u32>,
    /// Bands of ages at death («до 1», «1–4», «5–9» … «100+»); deaths
    /// during the day by band (`deaths_by_age[band][day]`) and, per day,
    /// by cause and band (only those that occurred).
    pub death_bands: Vec<String>,
    pub deaths_by_age: Vec<Vec<u32>>,
    pub death_ages: Vec<Vec<DeathAgeOut>>,
    /// Mothers who gave birth for the first time during the day and the
    /// sum of their ages then (days); deliveries of mothers who gave birth
    /// before and the sum of the intervals since their previous delivery
    /// (days). Means over a range: sum of sums / sum of counts.
    pub first_births: Vec<u32>,
    pub first_birth_age_days: Vec<u64>,
    pub birth_intervals: Vec<u32>,
    pub birth_interval_days: Vec<u64>,
}

/// Deaths of a day of one cause in one age band.
#[derive(Clone, Debug, Serialize)]
pub struct DeathAgeOut {
    pub cause: &'static str,
    pub band: u8,
    pub count: u32,
}

/// `GET /v1/layers/disease`.
#[derive(Clone, Debug, Serialize)]
pub struct DiseaseLayerOut {
    /// The tick of the frame it was taken after.
    pub tick: u64,
    /// Infections of the last `days` days, from `from_tick` on.
    pub days: u64,
    pub from_tick: u64,
    /// Agents ill, infected or injured now, and everyone named in `infections`.
    pub agents: Vec<DiseaseAgentOut>,
    /// Infections in the window, oldest first (at most [`crate::live::LAYER_INFECTIONS`]).
    pub infections: Vec<InfectionOut>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DiseaseAgentOut {
    pub id: u64,
    pub alive: bool,
    /// Where it stands now (or died).
    pub x: i32,
    pub y: i32,
    pub marks: u8,
    /// Infections and illnesses now.
    pub illnesses: Vec<LayerIllnessOut>,
}

#[derive(Clone, Debug, Serialize)]
pub struct LayerIllnessOut {
    pub disease: u16,
    /// `incubating` or `sick`.
    pub stage: &'static str,
    pub severity: Option<u16>,
    pub infectious: bool,
}

/// One infection: who caught what, how and from whom.
#[derive(Clone, Debug, Serialize)]
pub struct InfectionOut {
    /// The `infected` event.
    pub event: u64,
    pub tick: u64,
    pub agent: u64,
    pub disease: u16,
    /// `contact`, `water`, `food`, `wound`, `environment`, `operator`.
    pub via: &'static str,
    /// Contact: the agent it came from (`None` if the server did not keep it).
    pub from: Option<u64>,
    /// Food: the plant species eaten.
    pub species: Option<u16>,
}

/// `GET /v1/chronicle`.
#[derive(Clone, Debug, Serialize)]
pub struct ChronicleOut {
    /// Entries of this page by season, newest first.
    pub seasons: Vec<ChronicleSeason>,
    /// `before` for the next (older) page; `None` when there is none.
    pub next_before: Option<u64>,
    /// Entries kept in all.
    pub total: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChronicleSeason {
    /// «2-spring»: the year of the season and its id. A winter belongs to
    /// the year of its January (December goes with the next year).
    pub key: String,
    pub year: u64,
    pub season: &'static str,
    /// «Весна, 2-й год», «Зима, 1-й — 2-й год».
    pub title: String,
    pub entries: Vec<ChronicleEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ChronicleEntry {
    /// Ascends with time; `before` pages by it.
    pub id: u64,
    pub tick: u64,
    /// Calendar day, and the date in words: «3 мая, 2-й год».
    pub day: u64,
    pub date_text: String,
    /// See docs/api-v1.md: `first_case`, `epidemic_start`, `death`, …
    pub kind: &'static str,
    pub text: String,
    pub agent: Option<u64>,
    /// The event behind it, for «Почему?».
    pub event: Option<u64>,
    /// The disease, for disease entries.
    pub disease: Option<u16>,
}
