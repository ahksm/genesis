//! Plants: per-day growth values of each species (derived, not hashed) and
//! the records of eaten cells (part of the state).
//!
//! Growth is lazy: nothing happens per cell and tick. A cell that nobody
//! touched holds what its species and the day give; only cells that were
//! eaten from (or got food from the operator) have a [`PlantRecord`].

use crate::catalog::{Catalog, Growth, Vegetative, curve_at};
use crate::climate::ClimateTable;
use crate::time::{TICKS_PER_DAY, Tick};
use serde::{Deserialize, Serialize};

/// What was taken from a plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Eaten {
    /// Fruiting: units taken in season `season`. Vegetative: stock left at `since`.
    pub units: u16,
    pub since: Tick,
    pub season: i32,
}

/// A cell whose food differs from what its plant gives untouched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlantRecord {
    /// `None`: the plant is as grown.
    pub eaten: Option<Eaten>,
    /// Food left by the operator; eaten first, it neither grows nor spoils.
    pub extra: u16,
}

/// Growth values of one species on one day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpeciesDay {
    /// Fruiting: ripe share of the crop, ‰.
    pub ripe: u16,
    /// Fruiting: year factor of the current season, ‰.
    pub crop_factor: u16,
    /// Fruiting: index of the current season (counts years).
    pub season: i32,
    /// Vegetative: cap of the day, ‰.
    pub cap: u16,
    /// Vegetative: growth of the day, thousandths of a unit at richness 255.
    pub growth: u32,
    /// Vegetative: growth of all earlier days of the table.
    pub grown_before: u64,
}

/// Per-day growth values of every species, from the world's first day on.
#[derive(Clone, Debug)]
pub struct FloraTable {
    first_day: i64,
    species: usize,
    days: Vec<SpeciesDay>,
    growth: Vec<Growth>,
}

/// Growth factor of the day's mean temperature, ‰.
fn temp_factor(v: &Vegetative, mean: i16) -> u32 {
    let (t, lo, ol, oh, hi) = (
        i32::from(mean),
        i32::from(v.temp_min),
        i32::from(v.temp_opt_low),
        i32::from(v.temp_opt_high),
        i32::from(v.temp_max),
    );
    if t < lo || t > hi {
        0
    } else if t < ol {
        ((t - lo) * 1000 / (ol - lo).max(1)) as u32
    } else if t <= oh {
        1000
    } else {
        ((hi - t) * 1000 / (hi - oh).max(1)) as u32
    }
}

impl FloraTable {
    /// A table starting on calendar day `start_day`, covering what the
    /// climate table covers.
    pub fn new(catalog: &Catalog, climate: &ClimateTable, start_day: u64) -> Self {
        let mut t = Self {
            first_day: start_day as i64,
            species: catalog.plants.len(),
            days: Vec::new(),
            growth: catalog.plants.iter().map(|p| p.growth.clone()).collect(),
        };
        t.ensure(climate, climate.last_day().max(0) as u64);
        t
    }

    fn len_days(&self) -> i64 {
        self.days.len().checked_div(self.species).unwrap_or(0) as i64
    }

    pub fn last_day(&self) -> i64 {
        self.first_day + self.len_days() - 1
    }

    /// Extends the table to calendar day `day` (the climate must cover it).
    pub fn ensure(&mut self, climate: &ClimateTable, day: u64) {
        if self.species == 0 {
            return;
        }
        while self.last_day() < day as i64 {
            let cd = self.last_day() + 1;
            self.push_day(climate, cd);
        }
    }

    fn push_day(&mut self, climate: &ClimateTable, cd: i64) {
        let doy = cd.rem_euclid(365) as u16;
        let weather = climate.day(cd);
        let max_drop = u32::from(climate.preset().max_drop.max(1));
        // The first day of the table has no day before it, for any species.
        let first = self.days.is_empty();
        let prev: Vec<SpeciesDay> = if first {
            vec![SpeciesDay::default(); self.species]
        } else {
            self.days[self.days.len() - self.species..].to_vec()
        };
        for (s, growth) in self.growth.iter().enumerate() {
            let p = prev[s];
            let mut d = SpeciesDay { grown_before: p.grown_before + u64::from(p.growth), ..SpeciesDay::default() };
            match growth {
                Growth::None => {}
                Growth::Fruiting(f) => {
                    let start = i64::from(f.season_start);
                    d.season = (cd - start).div_euclid(365) as i32;
                    d.ripe = curve_at(&f.ripe, (cd - start).rem_euclid(365) as u16, false);
                    d.crop_factor = if !first && p.season == d.season {
                        p.crop_factor
                    } else {
                        let begins = i64::from(d.season) * 365 + start;
                        let from = begins - i64::from(f.rain_window);
                        let rain = climate.rain_between(from, begins);
                        let normal = climate.normal_rain_between(from, begins);
                        let (dry, wet) = (u64::from(f.dry_factor), u64::from(f.wet_factor));
                        if normal == 0 {
                            ((dry + wet) / 2) as u16
                        } else {
                            (dry + (wet.saturating_sub(dry)) * rain / (2 * normal)).clamp(dry.min(wet), wet.max(dry))
                                as u16
                        }
                    };
                }
                Growth::Vegetative(v) => {
                    d.cap = curve_at(&v.cap_curve, doy, true);
                    if let Some(r) = v.rain {
                        let rain = climate.rain_between(cd + 1 - i64::from(r.days), cd + 1);
                        let wet = (rain * 1000 / u64::from(r.mm.max(1))).min(1000) as u32;
                        d.cap = (u32::from(d.cap) * wet / 1000) as u16;
                    }
                    let moisture = 1000 - u32::from(v.drought) * u32::from(weather.water_drop).min(max_drop) / max_drop;
                    d.growth = (u64::from(v.growth) * u64::from(temp_factor(v, weather.mean)) / 1000
                        * u64::from(moisture)
                        / 1000) as u32;
                }
            }
            self.days.push(d);
        }
    }

    /// Values of a species on a calendar day (clamped to the table).
    pub fn get(&self, day: u64, species: u16) -> &SpeciesDay {
        let i = (day as i64 - self.first_day).clamp(0, (self.len_days() - 1).max(0)) as usize;
        &self.days[i * self.species + usize::from(species)]
    }

    /// Vegetative growth of a species from the table's start to a calendar
    /// minute, thousandths of a unit at richness 255.
    pub fn grown(&self, calendar_tick: u64, species: u16) -> u64 {
        let d = self.get(calendar_tick / TICKS_PER_DAY, species);
        d.grown_before + u64::from(d.growth) * (calendar_tick % TICKS_PER_DAY) / TICKS_PER_DAY
    }
}
