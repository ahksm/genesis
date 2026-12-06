//! What a place is like now: water of the day, frost, snow, shade, food.
//! Shared by the rule systems and by observations.

use crate::catalog::{Catalog, Growth, NO_SPECIES};
use crate::chunk::{BaseCache, BaseSlot, ChunkBase, ChunkPos, ChunkSource, chunk_of};
use crate::climate::{ClimateTable, Now, lapse};
use crate::flora::{Eaten, FloraTable, PlantRecord, Settle};
use crate::params::WorldConfig;
use crate::terrain::Patch;
use crate::time::{Calendar, Tick};
use crate::world::Pos;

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

/// Read-only parts of the world that do not change during a run. The
/// ground is not here: a patch is looked up once (through [`Ground`] or a
/// resolved chunk) and handed to these methods.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    pub config: &'a WorldConfig,
    pub climate: &'a ClimateTable,
    pub flora: &'a FloraTable,
    pub calendar: Calendar,
}

impl Env<'_> {
    /// Depth of today's water on a patch, dm; 0 is dry.
    pub fn water_depth(&self, now: &Now, p: &Patch) -> u8 {
        p.basin.saturating_sub(now.water_drop)
    }

    pub fn frozen(&self, now: &Now, p: &Patch) -> bool {
        frozen_at(now, self.water_depth(now, p))
    }

    /// Can be walked into: dry land or unfrozen water up to wading depth.
    pub fn passable(&self, now: &Now, p: &Patch) -> bool {
        self.water_depth(now, p) <= WADE_DEPTH_DM && !self.frozen(now, p)
    }

    /// Drinkable water here.
    pub fn drinkable(&self, now: &Now, p: &Patch) -> bool {
        self.water_depth(now, p) > 0 && !self.frozen(now, p)
    }

    pub fn snow(&self, now: &Now, p: &Patch) -> bool {
        snow_at(now, self.water_depth(now, p))
    }

    pub fn stagnant(&self, now: &Now, p: &Patch) -> bool {
        stagnant_at(now, self.water_depth(now, p))
    }

    /// Cooling a plant here gives in hot sun, deci-°C.
    pub fn shade(&self, p: &Patch) -> u16 {
        self.config.catalog.plant(p.species).map_or(0, |s| s.shade)
    }

    /// Air temperature at a patch, deci-°C.
    pub fn air_at(&self, now: &Now, p: &Patch) -> i32 {
        i32::from(now.air) - lapse(p.elevation)
    }

    /// Units the plant on a patch offers now after `record` was taken from
    /// it (`None`: untouched), at growth `regrowth_percent`. The operator's
    /// growth rate acts on regrowth after eating; a fruiting crop is set by
    /// its season and is not rescaled.
    pub fn plant_units_given(&self, record: Option<Eaten>, regrowth_percent: u16, now: &Now, p: &Patch) -> u16 {
        let sp = p.species;
        if sp == NO_SPECIES {
            return 0;
        }
        let Some(species) = self.config.catalog.plant(sp) else { return 0 };
        let rich = u64::from(p.richness);
        let regrowth = u64::from(regrowth_percent);
        let day = self.flora.get(now.day, sp);
        match &species.growth {
            Growth::None => 0,
            Growth::Fruiting(f) => {
                let crop = u64::from(f.cap) * rich * u64::from(day.crop_factor) / (255 * 1000);
                // Rounded, so that the crop of a patch grows and falls by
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

    /// Edible units on a patch now, given its plant record: the plant plus
    /// operator food.
    pub fn food_with(&self, record: Option<&PlantRecord>, regrowth_percent: u16, now: &Now, p: &Patch) -> u16 {
        let plant = self.plant_units_given(record.and_then(|r| r.eaten), regrowth_percent, now, p);
        plant.saturating_add(record.map_or(0, |r| r.extra))
    }

    /// The clean-up rule of stored plant records at this growth rate.
    pub fn settle(&self, regrowth_percent: u16) -> Settle<'_> {
        Settle { catalog: &self.config.catalog, flora: self.flora, calendar: self.calendar, regrowth_percent }
    }
}

/// The untouched ground during a step: bases come from the cache and are
/// generated when they are not there (a command far from everybody, a
/// newly reached chunk). Nothing is dropped during a step.
pub struct Ground<'a> {
    pub source: &'a dyn ChunkSource,
    pub cache: &'a mut BaseCache,
    pub catalog: &'a Catalog,
    /// The tick of the step: what a use of a base is dated with.
    pub tick: Tick,
    /// The chunk read last: agents read the same few chunks all the time.
    last: Option<(ChunkPos, BaseSlot)>,
}

impl<'a> Ground<'a> {
    pub fn new(source: &'a dyn ChunkSource, cache: &'a mut BaseCache, catalog: &'a Catalog, tick: Tick) -> Self {
        Self { source, cache, catalog, tick, last: None }
    }

    /// The base of a chunk, generated if it is not held.
    pub fn base(&mut self, pos: ChunkPos) -> &ChunkBase {
        let slot = match self.last {
            Some((p, slot)) if p == pos => slot,
            _ => {
                let slot = self.cache.load(pos, self.tick, self.source, self.catalog);
                self.last = Some((pos, slot));
                slot
            }
        };
        self.cache.base(slot)
    }

    /// One patch of the untouched ground.
    pub fn patch(&mut self, p: Pos) -> Patch {
        let (chunk, li) = chunk_of(p);
        Patch::of(self.base(chunk), usize::from(li))
    }

    /// Declares the active chunks (see [`BaseCache::set_active`]); handles
    /// taken before are no longer good.
    pub fn set_active(&mut self, active: impl IntoIterator<Item = ChunkPos>) {
        self.last = None;
        self.cache.set_active(active, self.tick, self.source, self.catalog);
    }

    /// Drops bases beyond the cache's limit: once a step is over.
    pub fn trim(&mut self) {
        self.last = None;
        self.cache.trim();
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
