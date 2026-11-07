//! 2.5D terrain: a height field with water and plant cover.
//!
//! The terrain is generated once from the seed and never stored: it is a
//! pure function of [`WorldConfig`]. Only changes to it (eaten food today)
//! live in the world state.

use crate::params::WorldConfig;
use crate::rng::{Subsystem, below, stream};
use std::collections::VecDeque;

/// Highest elevation, in decimetres (100 m).
pub const MAX_ELEVATION: i16 = 1000;
/// Most food a plant cell can hold when fully grown.
pub const MAX_FOOD_CAP: u8 = 60;

#[derive(Clone, Debug)]
pub struct Terrain {
    width: u32,
    height: u32,
    elevation: Vec<i16>,
    water: Vec<bool>,
    food_cap: Vec<u8>,
    water_dist: Vec<u16>,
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

        // Water fills the lowest cells up to the configured share of the map.
        let mut sorted = elevation.clone();
        sorted.sort_unstable();
        let sea_level = sorted[(n * usize::from(config.water_percent) / 100).min(n - 1)];
        let water: Vec<bool> = elevation.iter().map(|e| *e <= sea_level).collect();

        // Steps (4-neighbourhood) to the nearest water, by breadth-first search.
        let mut water_dist = vec![u16::MAX; n];
        let mut queue = VecDeque::new();
        for (i, is_water) in water.iter().enumerate() {
            if *is_water {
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

        // Plants: rich near water, plus scattered patches; poorer on heights.
        let patches = value_noise(config.seed, 10, w, h, 6);
        let food_cap = (0..n)
            .map(|i| {
                if water[i] {
                    return 0;
                }
                let near_water = (30 - 2 * i64::from(water_dist[i])).max(0);
                let patch = if patches[i] > 620 { (patches[i] - 620) / 8 } else { 0 };
                let mut cap = near_water + patch;
                if elevation[i] > 750 {
                    cap /= 2;
                }
                cap.min(i64::from(MAX_FOOD_CAP)) as u8
            })
            .collect();

        Self { width: config.width, height: config.height, elevation, water, food_cap, water_dist, sea_level }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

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

    pub fn is_water(&self, x: i32, y: i32) -> bool {
        self.water[self.idx(x, y)]
    }

    pub fn food_cap_at(&self, idx: usize) -> u8 {
        self.food_cap[idx]
    }

    pub fn water_dist_at(&self, idx: usize) -> u16 {
        self.water_dist[idx]
    }

    pub fn is_water_at(&self, idx: usize) -> bool {
        self.water[idx]
    }

    pub fn cells(&self) -> usize {
        self.elevation.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_terrain_and_water_share() {
        let cfg = WorldConfig::mvp(7);
        let a = Terrain::generate(&cfg);
        let b = Terrain::generate(&cfg);
        assert_eq!(a.elevation, b.elevation);
        assert_eq!(a.food_cap, b.food_cap);
        let water = a.water.iter().filter(|w| **w).count() * 100 / a.cells();
        assert!((5..=20).contains(&water), "water share {water}%");
        assert!(a.elevation.iter().all(|e| (0..=MAX_ELEVATION).contains(e)));
        let food_cells = a.food_cap.iter().filter(|c| **c > 0).count();
        assert!(food_cells > a.cells() / 20, "too little food: {food_cells}");
        assert_ne!(a.elevation, Terrain::generate(&WorldConfig::mvp(8)).elevation);
    }
}
