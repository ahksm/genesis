//! Plants: per-day growth values of each species (derived, not hashed) and
//! the records of eaten cells (part of the state).
//!
//! Growth is lazy: nothing happens per patch and tick. A patch that nobody
//! touched holds what its species and the day give; only patches that were
//! eaten from (or got food from the operator) have a [`PlantRecord`], kept
//! per chunk in a [`ChunkDelta`].
//!
//! One rule is not self-timed: at every hour end a record that equals the
//! untouched plant is dropped. A chunk far from every agent sleeps and is
//! not visited every hour; [`Settle`] catches it up exactly.

use crate::catalog::{Catalog, Growth, Vegetative, curve_at};
use crate::chunk::ChunkBase;
use crate::climate::ClimateTable;
use crate::time::{Calendar, TICKS_PER_DAY, TICKS_PER_HOUR, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What was taken from a plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Eaten {
    /// Fruiting: units taken in season `season`. Vegetative: stock left at `since`.
    pub units: u16,
    pub since: Tick,
    pub season: i32,
}

/// A patch whose food differs from what its plant gives untouched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlantRecord {
    /// `None`: the plant is as grown.
    pub eaten: Option<Eaten>,
    /// Food left by the operator; eaten first, it neither grows nor spoils.
    pub extra: u16,
}

/// What a chunk stores: the patches whose food differs from the untouched
/// ground, by local index. A chunk with nothing to store has no delta at
/// all, so a stored delta is never empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkDelta {
    pub plants: BTreeMap<u16, PlantRecord>,
}

/// The last hour end at or before `tick` (an hour end is the last tick of
/// a simulated hour), if there is one.
pub fn hour_end_at_or_before(tick: Tick) -> Option<Tick> {
    ((tick + 1) / TICKS_PER_HOUR).checked_sub(1).map(|hours| hours * TICKS_PER_HOUR + TICKS_PER_HOUR - 1)
}

/// The last hour end strictly before `tick`, if there is one.
pub fn hour_end_before(tick: Tick) -> Option<Tick> {
    tick.checked_sub(1).and_then(hour_end_at_or_before)
}

/// The first hour end at or after `tick`.
pub fn hour_end_at_or_after(tick: Tick) -> Tick {
    tick / TICKS_PER_HOUR * TICKS_PER_HOUR + TICKS_PER_HOUR - 1
}

/// The hourly clean-up of plant records, for any span of hours at once.
///
/// The rule: at every hour end a record with no operator food is dropped
/// when it equals the untouched plant: a crop record of a season that is
/// over, or a regrowing stock that reached the cap of that day. For
/// regrowing plants this is a rule and not housekeeping: dropped on a day
/// with a low cap, the plant is full when the cap rises.
///
/// A record carries its own clock (`since`), the growth table is a pure
/// function of the config and the day, and the growth rate is constant
/// since `since` (a change of rate settles and re-bases every record), so
/// whether the rule would have dropped a record at some hour end of a span
/// depends on nothing else: not on when the question is asked, nor on
/// which other chunks exist.
#[derive(Clone, Copy)]
pub struct Settle<'a> {
    pub catalog: &'a Catalog,
    pub flora: &'a FloraTable,
    pub calendar: Calendar,
    pub regrowth_percent: u16,
}

impl Settle<'_> {
    /// Would the hourly clean-up have dropped `record` (of a plant of
    /// `species` and `richness`) at some hour end not before the record's
    /// `since`, after `after` (hour ends up to it were tested already;
    /// `None`: none were) and up to `upto`?
    ///
    /// Regrowth is monotone and the cap is constant within a day, so of
    /// each calendar day only the last hour end is tested.
    pub fn would_drop(
        &self,
        record: &PlantRecord,
        species: u16,
        richness: u8,
        after: Option<Tick>,
        upto: Tick,
    ) -> bool {
        if record.extra > 0 {
            return false;
        }
        let since = record.eaten.map_or(0, |e| e.since);
        let first = hour_end_at_or_after(after.map_or(since, |a| since.max(a + 1)));
        if first > upto {
            return false;
        }
        let Some(e) = record.eaten else { return true };
        match self.catalog.plant(species).map(|p| &p.growth) {
            // Seasons only go forward: the record is of an old season at
            // some hour end of the span exactly when it is at the last one.
            Some(Growth::Fruiting(_)) => e.season != self.flora.get(self.calendar.day(upto), species).season,
            Some(Growth::Vegetative(v)) => {
                let rich = u64::from(richness);
                let regrowth = u64::from(self.regrowth_percent);
                let then = self.flora.grown(self.calendar.calendar_tick(e.since), species);
                let mut hour = first;
                loop {
                    // The last hour end of this calendar day, or `upto`.
                    let day = self.calendar.day(hour);
                    let day_end = (day + 1) * TICKS_PER_DAY - 1 - self.calendar.offset();
                    let last = hour_end_at_or_before(day_end).map_or(hour, |h| h.max(hour)).min(upto);
                    let cap = u64::from(v.cap) * rich * u64::from(self.flora.get(day, species).cap) / (255 * 1000);
                    let grown = (self.flora.grown(self.calendar.calendar_tick(last), species) - then) * rich * regrowth
                        / (255 * 100 * 1000);
                    if u64::from(e.units) + grown >= cap {
                        return true;
                    }
                    if last >= upto {
                        return false;
                    }
                    hour = last + TICKS_PER_HOUR;
                }
            }
            _ => true,
        }
    }

    /// Drops every record of a chunk the hourly clean-up would have dropped
    /// (see [`Settle::would_drop`]). True when something was dropped; the
    /// caller removes a delta that became empty.
    pub fn settle(&self, delta: &mut ChunkDelta, base: &ChunkBase, after: Option<Tick>, upto: Tick) -> bool {
        let before = delta.plants.len();
        delta.plants.retain(|li, record| {
            let li = usize::from(*li);
            !self.would_drop(record, base.species[li], base.richness[li], after, upto)
        });
        delta.plants.len() != before
    }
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
