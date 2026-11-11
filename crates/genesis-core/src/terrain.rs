//! 2.5D terrain: a height field with water basins and plant cover.
//!
//! The terrain is generated once from the config (seed and catalog) and
//! never stored: it is a pure function of [`WorldConfig`]. What changes
//! (the water level of the day, eaten plants) is computed from the
//! climate or lives in the world state.

use crate::catalog::{Growth, Habitat, NO_SPECIES, PlantSpecies, RICHNESS_AREA};
use crate::params::WorldConfig;
use crate::rng::{Subsystem, below, stream};
use std::collections::VecDeque;

/// Highest elevation, in decimetres (100 m).
pub const MAX_ELEVATION: i16 = 1000;
/// Food amount at which the food layer of the view is full.
pub const MAX_FOOD_CAP: u8 = 60;

#[derive(Clone, Debug)]
pub struct Terrain {
    width: u32,
    height: u32,
    elevation: Vec<i16>,
    /// Water depth at the wettest level, dm; 0 is land that is never under water.
    basin: Vec<u8>,
    water_dist: Vec<u16>,
    slope: Vec<u16>,
    species: Vec<u16>,
    richness: Vec<u8>,
    peak_food: Vec<u16>,
    sea_level: i16,
}

const SCALE: i64 = 1024;

fn smooth(f: i64, spacing: i64) -> i64 {
    let t = f * SCALE / spacing;
    t * t * (3 * SCALE - 2 * t) / (SCALE * SCALE)
}

/// Smooth value noise in `0..=1000` on a lattice with the given spacing.
fn value_noise(seed: u64, octave: u64, width: usize, height: usize, spacing: usize) -> Vec<i64> {
    let lw = width / spacing + 2;
    let lh = height / spacing + 2;
    let mut rng = stream(seed, 0, Subsystem::Terrain, octave, 0);
    let lattice: Vec<i64> = (0..lw * lh).map(|_| i64::from(below(&mut rng, 1001))).collect();
    let s = spacing as i64;
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        let (ly, sy) = (y / spacing, smooth((y % spacing) as i64, s));
        for x in 0..width {
            let (lx, sx) = (x / spacing, smooth((x % spacing) as i64, s));
            let v00 = lattice[ly * lw + lx];
            let v10 = lattice[ly * lw + lx + 1];
            let v01 = lattice[(ly + 1) * lw + lx];
            let v11 = lattice[(ly + 1) * lw + lx + 1];
            let top = v00 * (SCALE - sx) + v10 * sx;
            let bottom = v01 * (SCALE - sx) + v11 * sx;
            out.push((top * (SCALE - sy) + bottom * sy) / (SCALE * SCALE));
        }
    }
    out
}

/// A stable random key of a catalog id, so that adding a species does not
/// move the patches of the others.
fn id_key(id: &str) -> u64 {
    let h = blake3::derive_key("genesis.terrain.species.v1", id.as_bytes());
    u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]])
}

/// What the habitat rules look at, per cell.
struct Site {
    water_dist: i32,
    height: i32,
    slope: i32,
    forest: i32,
}

fn habitat_ok(h: &Habitat, s: &Site) -> bool {
    h.water_dist.contains(s.water_dist)
        && h.height.contains(s.height)
        && h.slope.contains(s.slope)
        && h.forest.contains(s.forest)
}

/// Units a cell holds at the peak of a normal year.
pub fn peak_units(species: &PlantSpecies, richness: u8) -> u16 {
    let cap = match &species.growth {
        Growth::None => 0,
        Growth::Fruiting(f) => f.cap,
        Growth::Vegetative(v) => v.cap,
    };
    (u32::from(cap) * u32::from(richness) / 255) as u16
}

impl Terrain {
    pub fn generate(config: &WorldConfig) -> Self {
        let (w, h) = (config.width as usize, config.height as usize);
        let n = w * h;

        // Elevation: three octaves of value noise, weights 4 : 2 : 1.
        let mut sum = vec![0i64; n];
        for (octave, (spacing, weight)) in [(32usize, 4i64), (16, 2), (8, 1)].into_iter().enumerate() {
            let layer = value_noise(config.seed, octave as u64, w, h, spacing);
            for (acc, v) in sum.iter_mut().zip(layer) {
                *acc += v * weight;
            }
        }
        let elevation: Vec<i16> = sum.iter().map(|v| (v / 7) as i16).collect();

        // Basins: the lowest cells, up to the configured share of the map at
        // the wettest level. Depth grows towards the bottom of a basin.
        let mut sorted = elevation.clone();
        sorted.sort_unstable();
        let sea_level = sorted[(n * usize::from(config.water_percent) / 100).min(n - 1)];
        let basin: Vec<u8> = elevation
            .iter()
            .map(|e| if *e <= sea_level { (i32::from(sea_level - *e) + 1).min(255) as u8 } else { 0 })
            .collect();

        // Steps (4-neighbourhood) to the nearest basin, by breadth-first search.
        let mut water_dist = vec![u16::MAX; n];
        let mut queue = VecDeque::new();
        for (i, depth) in basin.iter().enumerate() {
            if *depth > 0 {
                water_dist[i] = 0;
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            let (x, y) = (i % w, i / w);
            let d = water_dist[i].saturating_add(1);
            let mut visit = |j: usize| {
                if water_dist[j] == u16::MAX {
                    water_dist[j] = d;
                    queue.push_back(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < w {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - w);
            }
            if y + 1 < h {
                visit(i + w);
            }
        }

        let slope: Vec<u16> = (0..n)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let e = i32::from(elevation[i]);
                let neighbours =
                    [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)];
                let mut s = 0;
                for (ok, j) in neighbours {
                    if ok {
                        s = s.max((e - i32::from(elevation[j])).abs());
                    }
                }
                s as u16
            })
            .collect();

        // Plants: species in catalog order; the first one whose patch and
        // habitat fit takes the cell.
        let forest = value_noise(config.seed, 11, w, h, 20);
        let plants = &config.catalog.plants;
        // A species may grow in the patches of an earlier one (look-alikes).
        let mut layers: Vec<Vec<i64>> = Vec::with_capacity(plants.len());
        for p in plants {
            let layer = match p.placement.patch_of.and_then(|o| layers.get(usize::from(o))) {
                Some(shared) => shared.clone(),
                None => value_noise(config.seed, id_key(&p.id), w, h, usize::from(p.placement.patch_spacing.max(1))),
            };
            layers.push(layer);
        }
        let mut thinning: Vec<_> =
            plants.iter().map(|p| stream(config.seed, 0, Subsystem::Flora, id_key(&p.id), 0)).collect();
        let mut species = vec![NO_SPECIES; n];
        let mut richness = vec![0u8; n];
        let mut draws = vec![0u32; plants.len()];
        for i in 0..n {
            // One draw per species and cell, used or not, so cells never shift.
            for (d, r) in draws.iter_mut().zip(thinning.iter_mut()) {
                *d = below(r, 1000);
            }
            if basin[i] > 0 {
                continue;
            }
            let site = Site {
                water_dist: i32::from(water_dist[i]),
                height: i32::from(elevation[i] - sea_level),
                slope: i32::from(slope[i]),
                forest: forest[i] as i32,
            };
            for (s, p) in plants.iter().enumerate() {
                let pl = &p.placement;
                let noise = layers[s][i];
                let threshold = i64::from(pl.patch_threshold);
                if noise < threshold || draws[s] >= u32::from(pl.density) {
                    continue;
                }
                if !pl.habitats.is_empty() && !pl.habitats.iter().any(|h| habitat_ok(h, &site)) {
                    continue;
                }
                species[i] = s as u16;
                richness[i] = (1 + (noise - threshold) * 254 / (1001 - threshold).max(1)).clamp(1, 255) as u8;
                break;
            }
        }
        // Richness scaled to the catalog's total for the species, so that
        // the food of a species varies little from seed to seed (only where
        // it grows does).
        for (s, p) in plants.iter().enumerate() {
            let Some(total) = p.placement.richness_total else { continue };
            let target = u64::from(total) * n as u64 / RICHNESS_AREA;
            let placed: u64 = (0..n).filter(|i| species[*i] == s as u16).map(|i| u64::from(richness[i])).sum();
            if placed == 0 {
                continue;
            }
            for i in (0..n).filter(|i| species[*i] == s as u16) {
                richness[i] = ((u64::from(richness[i]) * target + placed / 2) / placed).clamp(1, 255) as u8;
            }
        }
        let peak_food = (0..n)
            .map(|i| match plants.get(usize::from(species[i])) {
                Some(p) => peak_units(p, richness[i]),
                None => 0,
            })
            .collect();

        Self {
            width: config.width,
            height: config.height,
            elevation,
            basin,
            water_dist,
            slope,
            species,
            richness,
            peak_food,
            sea_level,
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Elevation of the wettest water level, dm.
    pub fn sea_level(&self) -> i16 {
        self.sea_level
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

    /// Cell index; the caller checks bounds first.
    pub fn idx(&self, x: i32, y: i32) -> usize {
        y as usize * self.width as usize + x as usize
    }

    pub fn elevation(&self, x: i32, y: i32) -> i16 {
        self.elevation[self.idx(x, y)]
    }

    pub fn elevation_at(&self, idx: usize) -> i16 {
        self.elevation[idx]
    }

    /// Part of a basin: under water at the wettest level. Whether it holds
    /// water today depends on the weather; see [`crate::World::water_depth`].
    pub fn is_basin(&self, x: i32, y: i32) -> bool {
        self.basin[self.idx(x, y)] > 0
    }

    pub fn is_basin_at(&self, idx: usize) -> bool {
        self.basin[idx] > 0
    }

    /// Water depth at the wettest level, dm (0 for land).
    pub fn basin_depth_at(&self, idx: usize) -> u8 {
        self.basin[idx]
    }

    /// Steps (4-neighbourhood) to the nearest basin.
    pub fn water_dist_at(&self, idx: usize) -> u16 {
        self.water_dist[idx]
    }

    /// Largest height difference to a neighbour, dm.
    pub fn slope_at(&self, idx: usize) -> u16 {
        self.slope[idx]
    }

    /// Plant species index of a cell, [`NO_SPECIES`] for none.
    pub fn species_at(&self, idx: usize) -> u16 {
        self.species[idx]
    }

    /// Plant richness of a cell, 1..=255 (0 without a plant).
    pub fn richness_at(&self, idx: usize) -> u8 {
        self.richness[idx]
    }

    /// Food units of the cell's plant at its peak in a normal year.
    pub fn peak_food_at(&self, idx: usize) -> u16 {
        self.peak_food[idx]
    }

    /// [`Terrain::peak_food_at`] capped at 255, for byte layers.
    pub fn food_cap_at(&self, idx: usize) -> u8 {
        self.peak_food[idx].min(255) as u8
    }

    pub fn cells(&self) -> usize {
        self.elevation.len()
    }
}
