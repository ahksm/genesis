//! Daily statistics of a world, for the interface and for balance audits.
//! A record is a pure function of the state at the end of a calendar day
//! and of the climate, so a replay rebuilds it exactly.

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
    /// Births during the day (none before part 3).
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
    /// Edible units on the map at the end of the day, by species index.
    pub food: Vec<u64>,
    /// Operator food on the map.
    pub food_extra: u64,
    /// Units eaten since the world began, by species index; the last entry
    /// is operator food. The difference of two days is what was eaten.
    pub eaten: Vec<u64>,
    /// Cells with water (frozen or not) and with ice on that day.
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
}
