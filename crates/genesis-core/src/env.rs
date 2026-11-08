//! What a place is like now: water of the day, frost, snow, shade, food.
//! Shared by the rule systems and by observations.

use crate::catalog::{Growth, NO_SPECIES};
use crate::climate::{ClimateTable, Now, lapse};
use crate::flora::{Eaten, FloraTable, PlantRecord};
use crate::params::WorldConfig;
use crate::terrain::Terrain;
use crate::time::Calendar;
use crate::world::WorldState;

/// Water up to this depth can be waded through.
pub const WADE_DEPTH_DM: u8 = 3;
/// Water shallower than this freezes in hard frost.
pub const FREEZE_DEPTH_DM: u8 = 10;
/// Water up to this depth stands still and warms up.
pub const STAGNANT_DEPTH_DM: u8 = 10;
/// Daily mean above which shallow water is stagnant, deci-°C.
pub const STAGNANT_TEMP: i16 = 150;
/// Shade cools only in light of at least this and air of at least
/// [`SHADE_AIR`] deci-°C.
pub const SHADE_LIGHT: u16 = 600;
pub const SHADE_AIR: i32 = 200;

/// Read-only parts of the world that do not change during a run.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    pub config: &'a WorldConfig,
    pub terrain: &'a Terrain,
    pub climate: &'a ClimateTable,
    pub flora: &'a FloraTable,
    pub calendar: Calendar,
}

impl Env<'_> {
    /// Depth of today's water on a cell, dm; 0 is dry.
    pub fn water_depth(&self, now: &Now, idx: usize) -> u8 {
        self.terrain.basin_depth_at(idx).saturating_sub(now.water_drop)
    }

    pub fn frozen(&self, now: &Now, idx: usize) -> bool {
        frozen_at(now, self.water_depth(now, idx))
    }

    /// Can be walked into: dry land or unfrozen water up to wading depth.
    pub fn passable(&self, now: &Now, idx: usize) -> bool {
        self.water_depth(now, idx) <= WADE_DEPTH_DM && !self.frozen(now, idx)
    }

    /// Drinkable water here.
    pub fn drinkable(&self, now: &Now, idx: usize) -> bool {
        self.water_depth(now, idx) > 0 && !self.frozen(now, idx)
    }

    pub fn snow(&self, now: &Now, idx: usize) -> bool {
        snow_at(now, self.water_depth(now, idx))
    }

    pub fn stagnant(&self, now: &Now, idx: usize) -> bool {
        stagnant_at(now, self.water_depth(now, idx))
    }

    /// Cooling a plant here gives in hot sun, deci-°C.
    pub fn shade(&self, idx: usize) -> u16 {
        self.config.catalog.plant(self.terrain.species_at(idx)).map_or(0, |p| p.shade)
    }

    /// Air temperature at a cell, deci-°C.
    pub fn air_at(&self, now: &Now, idx: usize) -> i32 {
        i32::from(now.air) - lapse(self.terrain.elevation_at(idx))
    }

    /// Units the plant on a cell offers now (without operator food).
    pub fn plant_units(&self, state: &WorldState, now: &Now, idx: usize) -> u16 {
        let record = state.plants.get(&(idx as u32)).and_then(|r| r.eaten);
        self.plant_units_given(record, state.regrowth_percent, now, idx)
    }

    /// Units the plant on a cell offers now after `record` was taken from
    /// it (`None`: untouched), at growth `regrowth_percent`. The operator's
    /// growth rate acts on regrowth after eating; a fruiting crop is set by
    /// its season and is not rescaled.
    pub fn plant_units_given(&self, record: Option<Eaten>, regrowth_percent: u16, now: &Now, idx: usize) -> u16 {
        let sp = self.terrain.species_at(idx);
        if sp == NO_SPECIES {
            return 0;
        }
        let Some(species) = self.config.catalog.plant(sp) else { return 0 };
        let rich = u64::from(self.terrain.richness_at(idx));
        let regrowth = u64::from(regrowth_percent);
        let day = self.flora.get(now.day, sp);
        match &species.growth {
            Growth::None => 0,
            Growth::Fruiting(f) => {
                let crop = u64::from(f.cap) * rich * u64::from(day.crop_factor) / (255 * 1000);
                // Rounded, so that the crop of a cell grows and falls by
                // whole units on different days, not all at the peak.
                let ripe = (crop * u64::from(day.ripe) + 500) / 1000;
                let taken = record.filter(|e| e.season == day.season).map_or(0, |e| u64::from(e.units));
                ripe.saturating_sub(taken).min(u64::from(u16::MAX)) as u16
            }
            Growth::Vegetative(v) => {
                let cap = u64::from(v.cap) * rich * u64::from(day.cap) / (255 * 1000);
                match record {
                    None => cap as u16,
                    Some(e) => {
                        let now_ct = self.calendar.calendar_tick(now.tick);
                        let then_ct = self.calendar.calendar_tick(e.since);
                        let grown = (self.flora.grown(now_ct, sp) - self.flora.grown(then_ct, sp)) * rich * regrowth
                            / (255 * 100 * 1000);
                        (u64::from(e.units) + grown).min(cap) as u16
                    }
                }
            }
        }
    }

    /// Edible units on a cell now: the plant plus operator food.
    pub fn food_at(&self, state: &WorldState, now: &Now, idx: usize) -> u16 {
        self.food_with(state.plants.get(&(idx as u32)), state.regrowth_percent, now, idx)
    }

    /// Edible units on a cell now, given its plant record.
    pub fn food_with(&self, record: Option<&PlantRecord>, regrowth_percent: u16, now: &Now, idx: usize) -> u16 {
        let plant = self.plant_units_given(record.and_then(|r| r.eaten), regrowth_percent, now, idx);
        plant.saturating_add(record.map_or(0, |r| r.extra))
    }
}

/// Water of `depth` dm is frozen today.
pub fn frozen_at(now: &Now, depth: u8) -> bool {
    now.frost && depth > 0 && depth < FREEZE_DEPTH_DM
}

/// Land (water depth 0) is under snow today.
pub fn snow_at(now: &Now, depth: u8) -> bool {
    now.snow_cover && depth == 0
}

/// Water of `depth` dm stands still and warms up today.
pub fn stagnant_at(now: &Now, depth: u8) -> bool {
    depth > 0 && depth <= STAGNANT_DEPTH_DM && now.day_mean > STAGNANT_TEMP && !frozen_at(now, depth)
}
