//! Daily statistics of a world, for the interface and for balance audits.
//! A record is a pure function of the state at the end of a calendar day
//! and of the climate, so a replay rebuilds it exactly.

use crate::chunk::ChunkPos;
use crate::climate::WeatherKind;
use crate::event::DeathCause;
use crate::time::SimTime;
use serde::{Deserialize, Serialize};

/// Mean, minimum and maximum over living agents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spread {
    pub mean: i64,
    pub min: i64,
    pub max: i64,
}

impl Spread {
    pub fn of(values: impl IntoIterator<Item = i64>) -> Spread {
        let (mut n, mut sum, mut min, mut max) = (0i64, 0i64, i64::MAX, i64::MIN);
        for v in values {
            n += 1;
            sum += v;
            min = min.min(v);
            max = max.max(v);
        }
        if n == 0 { Spread::default() } else { Spread { mean: sum / n, min, max } }
    }
}

/// One calendar day of a world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayStats {
    /// Calendar day: days since 1 January of year 1.
    pub day: u64,
    /// The date of that day (at midnight).
    pub date: SimTime,
    /// Living agents at the end of the day.
    pub alive: u32,
    /// Deaths during the day, by cause (only causes that occurred).
    pub deaths: Vec<(DeathCause, u32)>,
    /// Children born during the day.
    pub births: u32,
    /// Body values at the end of the day (needs on the 0..=1 000 000 scale).
    pub hunger: Spread,
    pub thirst: Spread,
    pub energy: Spread,
    pub health: Spread,
    /// Core body temperature, deci-°C.
    pub core_temp: Spread,
    /// Agents with at least one critical need at the end of the day.
    pub critical: u32,
    /// Edible units in the census window ([`DayStats::area`]) at the end of
    /// the day, by species index.
    pub food: Vec<u64>,
    /// Operator food in the census window.
    pub food_extra: u64,
    /// Units eaten since the world began, by species index; the last entry
    /// is operator food. The difference of two days is what was eaten.
    pub eaten: Vec<u64>,
    /// Patches of the census window with water (frozen or not) and with
    /// ice on that day.
    pub water_cells: u32,
    pub frozen_cells: u32,
    pub snow_cover: bool,
    /// Air temperature of the day at elevation 0, deci-°C.
    pub temp_min: i16,
    pub temp_mean: i16,
    pub temp_max: i16,
    pub rain_mm: u16,
    pub weather: WeatherKind,
    /// Agents ill with symptoms at the end of the day, by disease index.
    pub sick: Vec<u32>,
    /// Agents infected but without symptoms yet, by disease index.
    pub incubating: Vec<u32>,
    /// Agents immune, by disease index.
    pub immune: Vec<u32>,
    /// New infections during the day, by disease index.
    pub infections: Vec<u32>,
    /// Recoveries during the day, by disease index.
    pub recoveries: Vec<u32>,
    /// Agents ill with at least one disease at the end of the day.
    pub sick_agents: u32,
    /// Open injuries at the end of the day, and new ones during it.
    pub injured: u32,
    pub injuries: u32,
    /// Age of the living at the end of the day, days.
    pub age_days: Spread,
    /// Living agents aged 45 or more.
    pub elders: u32,
    /// Children born during the day by sex: [female, male].
    pub births_by_sex: [u32; 2],
    /// Deliveries of twins during the day.
    pub twin_births: u32,
    pub miscarriages: u32,
    /// Mothers who died giving birth during the day.
    pub maternal_deaths: u32,
    /// Pregnant and lactating women at the end of the day.
    pub pregnant: u32,
    pub nursing_mothers: u32,
    /// Living agents by life stage (in `LifeStage::ALL` order) and sex.
    pub stages: Vec<[u32; 2]>,
    /// Living agents by 5-year age band (0–4, 5–9, …, 95–99, 100 and
    /// older: [`PYRAMID_BANDS`]) and sex.
    pub pyramid: Vec<[u32; 2]>,
    /// Highest generation among the living (founders 0).
    pub max_generation: u32,
    /// Deaths during the day by cause and age band ([`death_band`]), only
    /// those that occurred.
    pub death_ages: Vec<(DeathCause, u8, u32)>,
    /// Mothers who gave birth for the first time during the day, and the
    /// sum of their ages then, days.
    pub first_births: u32,
    pub first_birth_age_days: u64,
    /// Deliveries during the day after an earlier one of the same mother,
    /// and the sum of the intervals, days.
    pub birth_intervals: u32,
    pub birth_interval_days: u64,
    /// The census window the food and water numbers refer to: the
    /// north-west chunk of the 2 × 2 chunks around the group. The world has
    /// no edge, so its totals are counted here; the window follows the
    /// group, and ratios (`food / food_peak`, `water_cells / basin_cells`)
    /// do not jump when it moves.
    pub area: ChunkPos,
    /// Units the plants of the window hold at the peak of a normal year,
    /// by species index.
    pub food_peak: Vec<u64>,
    /// Basin patches of the window: those that hold water at the wettest
    /// level.
    pub basin_cells: u32,
    /// Chunks of the whole world that store a difference from the
    /// untouched ground, and the plant records in them.
    pub stored_chunks: u32,
    pub records: u32,
    /// Chunks somebody has seen.
    pub discovered_chunks: u32,
}

/// Bands of the population pyramid: 5 years each, the last one open.
pub const PYRAMID_BANDS: usize = 21;
/// Bands of ages at death: under 1, 1–4, 5–9, 10–14, …, 95–99, 100 and older.
pub const DEATH_BANDS: usize = 22;

/// Pyramid band of an age in whole years.
pub fn pyramid_band(years: u64) -> usize {
    ((years / 5) as usize).min(PYRAMID_BANDS - 1)
}

/// Age band of a death at an age in whole years.
pub fn death_band(years: u64) -> u8 {
    match years {
        0 => 0,
        1..5 => 1,
        _ => ((1 + years / 5) as usize).min(DEATH_BANDS - 1) as u8,
    }
}
