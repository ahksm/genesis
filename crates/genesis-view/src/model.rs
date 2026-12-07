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
    /// The ground without an edge: its scale, the start, and whether this
    /// caller may see ground nobody has discovered.
    pub map: crate::map::MapInfo,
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
    /// Most health its body can have now: it grows with body size and
    /// falls in old age (a healthy newborn has about a fifth of an adult's).
    pub health_max: u32,
    pub need: Option<&'static str>,
    /// Health marks for the map, bits: [`MARK_SICK`], [`MARK_LOOKS_ILL`],
    /// [`MARK_INJURED`], [`MARK_INFECTIOUS`], [`MARK_INCUBATING`].
    pub marks: u8,
    /// `female` or `male`.
    pub sex: &'static str,
    /// Life stage (`infant` … `elder`) and body size, ‰ of an adult.
    pub stage: &'static str,
    pub size: u16,
    /// Who carries it now; whom it carries.
    pub carried_by: Option<u64>,
    pub carrying: Option<u64>,
    /// Pregnant (the observer knows it from conception).
    pub pregnant: bool,
    /// A child under 12: its mother (for the «Семьи» layer), alive or not.
    pub mother: Option<u64>,
    /// The pregnancy shows: others see it (from the pack's visible day).
    pub pregnancy_visible: bool,
    /// Age in whole days.
    pub age_days: u64,
    /// Why it does what it does now: the rule of its brain that chose this
    /// tick's action (`docs/decision-log.md`), and that rule in English.
    /// `None` before the first decision of a launch or for a brain that
    /// records no causes.
    pub why: Option<&'static str>,
    pub why_text: Option<&'static str>,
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
    /// The discovery map: its version (blocks seen in the whole world)
    /// and the number of chunks with anything seen.
    pub map: crate::map::FrameMap,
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
    /// Other agents the event names: the partner of `mated`, the father of
    /// `conceived`, the mother and the father of `born`.
    pub related: Vec<u64>,
    /// For `chunk_discovered`: the chunk somebody saw first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cx: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cy: Option<i32>,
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
    /// As in the frame; for the dead, as last seen.
    pub health_max: u32,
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
    /// By sex and age: «женщина, 27 лет», «девочка, 4 года», «младенец, 3 месяца».
    pub life_text: String,
    /// `female` or `male`.
    pub sex: &'static str,
    pub generation: Option<u32>,
    /// Kin, from the world's records (filled in by the server on request).
    pub family: Option<FamilyOut>,
    /// Pregnancy, milk, carrying; `None` for the dead.
    pub reproduction: Option<ReproductionOut>,
    /// Illnesses, immunity, injury and how it feels; `None` for the dead.
    pub condition: Option<ConditionOut>,
    pub memory: Option<MemoryOut>,
    /// The camp of a living agent, from its brain; `None` without one.
    pub camp: Option<CampOut>,
    pub recent_events: Vec<EventOut>,
    pub death: Option<DeathOut>,
}

/// The camp of an agent: the place it comes back to for the night.
#[derive(Clone, Debug, Serialize)]
pub struct CampOut {
    pub x: i32,
    pub y: i32,
    /// Nights slept there.
    pub nights: u32,
    /// Nights of the last month on which it lay down hungry.
    pub lean_nights: u32,
    /// In words, with the place in kilometres from the start.
    pub text: String,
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
    /// Edible units in the census window of the day (`area`) at its end:
    /// `food[species][day]`.
    pub food: Vec<Vec<u64>>,
    pub food_operator: Vec<u64>,
    /// Units eaten during the day: `eaten[species][day]`.
    pub eaten: Vec<Vec<u64>>,
    pub eaten_operator: Vec<u64>,
    /// Patches with water and with ice in the census window of the day.
    pub water_cells: Vec<u32>,
    pub frozen_cells: Vec<u32>,
    /// The census window of the day: the north-west chunk `[cx, cy]` of
    /// the 2 × 2 chunks around the group.
    pub area: Vec<[i32; 2]>,
    /// Units the plants of the window hold at the peak of a normal year.
    pub food_peak: Vec<u64>,
    /// Basin patches of the window.
    pub basin_cells: Vec<u32>,
    /// Plant food of `food_peak` and water of `basin_cells`, ‰: they do
    /// not jump when the window moves.
    pub food_share: Vec<u32>,
    pub water_share: Vec<u32>,
    /// Chunks of the whole world with stored differences, chunks somebody
    /// has seen, and stored plant records.
    pub stored_chunks: Vec<u32>,
    pub discovered_chunks: Vec<u32>,
    pub records: Vec<u32>,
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

/// A relative of an agent in «Семья».
#[derive(Clone, Debug, Serialize)]
pub struct RelativeOut {
    pub agent: u64,
    pub sex: &'static str,
    pub alive: bool,
    /// `mother`, `father`, `partner`, `child`, `sibling`, `twin`,
    /// `half_sibling_maternal`, `half_sibling_paternal`.
    pub kind: &'static str,
    /// «мать», «сын», «единокровная сестра», «брат-близнец», «партнёрша».
    pub relation: String,
    /// Now, or at death: «женщина, 45 лет».
    pub life_text: String,
    pub died_tick: Option<u64>,
    pub death_cause: Option<&'static str>,
    /// «умерла в возрасте 52 лет (от болезни)».
    pub death_text: Option<String>,
    /// «мать — A3, женщина, 45 лет».
    pub text: String,
    /// Of a child: its other parent (not this agent), if known.
    pub other_parent: Option<u64>,
}

/// A partner: someone the agent formed a pair with or had a child with.
#[derive(Clone, Debug, Serialize)]
pub struct PartnerRelOut {
    #[serde(flatten)]
    pub relative: RelativeOut,
    /// Matings seen, the first and the last; children together.
    pub mated: u32,
    pub first_tick: u64,
    pub last_tick: u64,
    pub children: u32,
}

/// «Семья» of an agent: who is whose kin, from the world's records.
#[derive(Clone, Debug, Serialize)]
pub struct FamilyOut {
    pub generation: u32,
    /// One of the agents the world began with.
    pub founder: bool,
    /// Born in the world (has parents).
    pub born_here: bool,
    /// «поколение 2», «поколение 0, из первых агентов мира».
    pub generation_text: String,
    pub mother: Option<RelativeOut>,
    pub father: Option<RelativeOut>,
    /// Partners, the earliest first.
    pub partners: Vec<PartnerRelOut>,
    /// Children, the oldest first.
    pub children: Vec<RelativeOut>,
    /// Brothers and sisters (full first, then half), the oldest first.
    pub siblings: Vec<RelativeOut>,
    /// Descendants of all generations, and how many of them are alive.
    pub descendants: u32,
    pub living_descendants: u32,
}

/// Pregnancy, milk and carrying of a living agent, as the observer sees them.
#[derive(Clone, Debug, Serialize)]
pub struct ReproductionOut {
    pub pregnancy: Option<PregnancyOut>,
    pub lactating: bool,
    /// Children she nurses now, ascending.
    pub nursing: Vec<u64>,
    pub carrying: Option<u64>,
    pub carried_by: Option<u64>,
    /// As a child: who nursed it last and when.
    pub nursed_by: Option<u64>,
    pub nursed_tick: Option<u64>,
    pub weaned: bool,
    /// Deliveries so far and the last one.
    pub births: u32,
    pub last_birth_tick: Option<u64>,
    /// «беременна, срок примерно 5 месяцев», «кормит грудью A14», «на руках у A3».
    pub texts: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PregnancyOut {
    pub conceived_tick: u64,
    /// Whole days since conception.
    pub day: u64,
    pub due_tick: u64,
    pub father: u64,
    pub twins: bool,
    /// She feels it herself; others can see it.
    pub felt: bool,
    pub visible: bool,
    /// The `conceived` event.
    pub event: u64,
    /// «беременна, срок примерно 5 месяцев».
    pub text: String,
}

/// `GET /v1/agents/{id}/story`: the key events of a life, oldest first.
#[derive(Clone, Debug, Serialize)]
pub struct StoryOut {
    pub agent: u64,
    pub alive: bool,
    pub entries: Vec<StoryEntryOut>,
    /// Older entries no longer kept (the first one, birth or arrival, always is).
    pub omitted: u32,
    pub max_entries: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct StoryEntryOut {
    pub tick: u64,
    /// «3 мая, 2-й год».
    pub date_text: String,
    /// Age then: «4 года», «3 месяца».
    pub age_text: String,
    /// See docs/api-v1.md: `born`, `appeared`, `paired`, `child_born`, …
    pub kind: &'static str,
    pub text: String,
    /// The event behind it, for «Почему?».
    pub event: Option<u64>,
    /// Another agent the entry names (a partner, a child, a parent).
    pub agent: Option<u64>,
}

/// One person of a family tree.
#[derive(Clone, Debug, Serialize)]
pub struct TreePersonOut {
    pub id: u64,
    pub sex: &'static str,
    pub alive: bool,
    pub generation: u32,
    pub mother: Option<u64>,
    pub father: Option<u64>,
    pub founder: bool,
    pub born_here: bool,
    /// When it appeared in the world (born or arrived), and died.
    pub born_tick: u64,
    pub died_tick: Option<u64>,
    pub death_cause: Option<&'static str>,
    /// Calendar years of appearing and of death.
    pub from_year: u64,
    pub to_year: Option<u64>,
    /// «с 3-го года», «годы 3–34», «3-й год».
    pub years_text: String,
    /// Now, or at death: «девочка, 4 года».
    pub life_text: String,
    /// All its children (not only those shown).
    pub children: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct TreeNodeOut {
    #[serde(flatten)]
    pub person: TreePersonOut,
    /// Generations from the agent: −2 grandparents … 3 great-grandchildren;
    /// partners are 0 like the agent.
    pub depth: i32,
    /// «мать», «бабушка», «внук», «партнёр»; `None` for the agent itself.
    pub relation: Option<String>,
}

/// `GET /v1/agents/{id}/tree`.
#[derive(Clone, Debug, Serialize)]
pub struct TreeOut {
    pub agent: u64,
    pub people: Vec<TreeNodeOut>,
    /// Some descendants were left out to keep the answer small.
    pub truncated: bool,
    pub max_people: usize,
}

/// A founder (an agent without parents) and its descendants.
#[derive(Clone, Debug, Serialize)]
pub struct LineageOut {
    pub agent: u64,
    pub sex: &'static str,
    pub alive: bool,
    /// One of the agents the world began with (else added by the operator).
    pub founder: bool,
    pub descendants: u32,
    pub living_descendants: u32,
    /// The highest generation among the descendants (0 without any).
    pub generations: u32,
    /// «A1: 23 потомка, из них живы 8, до 3-го поколения».
    pub text: String,
}

/// `GET /v1/lineages`.
#[derive(Clone, Debug, Serialize)]
pub struct LineagesOut {
    pub founders: Vec<LineageOut>,
    /// Everyone who ever lived, by id, when they are at most `max_people`.
    pub people: Vec<TreePersonOut>,
    pub complete: bool,
    pub total: usize,
    pub max_people: usize,
}
