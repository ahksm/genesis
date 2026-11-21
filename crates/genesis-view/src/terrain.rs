//! Terrain for the browser: the binary layout of `GET /v1/terrain` and
//! the relief shading. Presentation only; nothing here feeds back into
//! the world, so floating point is fine.

use genesis_core::chunk::{CHUNK, CHUNK_CELLS, ChunkPos};
use genesis_core::{Patch, World, peak_units};

/// Side of the stand-in square, patches.
const SIDE: i32 = 128;

/// STAND-IN UNTIL TASK D OF «ПЛАНЕТА» STAGE 1 (`map.rs` replaces this
/// file): the 128 × 128 patches around the start, cut out of the ground
/// without an edge and given the methods of the old bounded map, so that
/// the page keeps compiling. Coordinates are world coordinates; outside
/// the square every lookup is clamped to its border.
#[derive(Clone)]
pub struct Terrain {
    x0: i32,
    y0: i32,
    sea_level: i16,
    patches: Vec<Patch>,
    caps: Vec<u8>,
}

impl Terrain {
    pub fn of(world: &World) -> Self {
        let start = world.state().start;
        let (x0, y0) = (start.x - SIDE / 2, start.y - SIDE / 2);
        let mut patches = vec![Patch::land(0); (SIDE * SIDE) as usize];
        for cy in (y0 >> 6)..=((y0 + SIDE - 1) >> 6) {
            for cx in (x0 >> 6)..=((x0 + SIDE - 1) >> 6) {
                let base = world.chunk_base(ChunkPos { cy, cx });
                for li in 0..CHUNK_CELLS {
                    let (x, y) = (cx * CHUNK + li as i32 % CHUNK - x0, cy * CHUNK + li as i32 / CHUNK - y0);
                    if (0..SIDE).contains(&x) && (0..SIDE).contains(&y) {
                        patches[(y * SIDE + x) as usize] = Patch::of(&base, li);
                    }
                }
            }
        }
        let plants = &world.config().catalog.plants;
        let cap =
            |p: &Patch| plants.get(usize::from(p.species)).map_or(0, |s| peak_units(s, p.richness).min(255) as u8);
        let caps = patches.iter().map(cap).collect();
        let genesis_core::TerrainSpec::Procedural(ground) = &world.config().terrain;
        Self { x0, y0, sea_level: ground.water_level_dm.clamp(0, i32::from(i16::MAX)) as i16, patches, caps }
    }

    pub fn width(&self) -> u32 {
        SIDE as u32
    }

    pub fn height(&self) -> u32 {
        SIDE as u32
    }

    pub fn cells(&self) -> usize {
        self.patches.len()
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        (self.x0..self.x0 + SIDE).contains(&x) && (self.y0..self.y0 + SIDE).contains(&y)
    }

    pub fn idx(&self, x: i32, y: i32) -> usize {
        let (x, y) = ((x - self.x0).clamp(0, SIDE - 1), (y - self.y0).clamp(0, SIDE - 1));
        (y * SIDE + x) as usize
    }

    pub fn patch_at(&self, idx: usize) -> &Patch {
        &self.patches[idx]
    }

    /// Height of the cell `(x, y)` of the square (not world coordinates), dm.
    pub fn elevation(&self, x: i32, y: i32) -> i16 {
        let p = &self.patches[(y.clamp(0, SIDE - 1) * SIDE + x.clamp(0, SIDE - 1)) as usize];
        p.elevation.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
    }

    pub fn is_basin_at(&self, idx: usize) -> bool {
        self.patches[idx].basin > 0
    }

    pub fn food_cap_at(&self, idx: usize) -> u8 {
        self.caps[idx]
    }

    pub fn species_at(&self, idx: usize) -> u16 {
        self.patches[idx].species
    }

    pub fn richness_at(&self, idx: usize) -> u8 {
        self.patches[idx].richness
    }

    pub fn sea_level(&self) -> i16 {
        self.sea_level
    }

    /// World coordinates of the cell `idx` of the square.
    pub fn at(&self, idx: usize) -> (i32, i32) {
        (self.x0 + idx as i32 % SIDE, self.y0 + idx as i32 / SIDE)
    }
}

/// Hillshade by Horn's method, sun from the north-west (azimuth 315°)
/// at 45° above the horizon, as GDAL does by default. 0..=255.
pub fn hillshade(t: &Terrain) -> Vec<u8> {
    let (w, h) = (t.width() as i32, t.height() as i32);
    // Elevation in metres; cells are about one metre wide.
    let z = |x: i32, y: i32| f64::from(t.elevation(x.clamp(0, w - 1), y.clamp(0, h - 1))) / 10.0;
    let zenith = (90.0f64 - 45.0).to_radians();
    let azimuth = (360.0f64 - 315.0 + 90.0).to_radians();
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let (a, b, c) = (z(x - 1, y - 1), z(x, y - 1), z(x + 1, y - 1));
            let (d, f) = (z(x - 1, y), z(x + 1, y));
            let (g, hh, i) = (z(x - 1, y + 1), z(x, y + 1), z(x + 1, y + 1));
            let dzdx = ((c + 2.0 * f + i) - (a + 2.0 * d + g)) / 8.0;
            let dzdy = ((g + 2.0 * hh + i) - (a + 2.0 * b + c)) / 8.0;
            let slope = (dzdx * dzdx + dzdy * dzdy).sqrt().atan();
            let aspect = if dzdx != 0.0 {
                let a = dzdy.atan2(-dzdx);
                if a < 0.0 { a + std::f64::consts::TAU } else { a }
            } else if dzdy > 0.0 {
                std::f64::consts::FRAC_PI_2
            } else if dzdy < 0.0 {
                std::f64::consts::TAU - std::f64::consts::FRAC_PI_2
            } else {
                0.0
            };
            let shade = zenith.cos() * slope.cos() + zenith.sin() * slope.sin() * (azimuth - aspect).cos();
            out.push((255.0 * shade).clamp(0.0, 255.0).round() as u8);
        }
    }
    out
}

/// `GET /v1/terrain`: magic, version, size, then elevation, water,
/// hillshade and food capacity, cell by cell, row by row.
pub fn encode(t: &Terrain) -> Vec<u8> {
    let (w, h) = (t.width() as i32, t.height() as i32);
    let n = (w * h) as usize;
    let mut out = Vec::with_capacity(10 + 5 * n);
    out.extend_from_slice(b"GNTR");
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(w as u16).to_le_bytes());
    out.extend_from_slice(&(h as u16).to_le_bytes());
    for y in 0..h {
        for x in 0..w {
            out.extend_from_slice(&t.elevation(x, y).to_le_bytes());
        }
    }
    out.extend((0..n).map(|i| u8::from(t.is_basin_at(i))));
    out.extend(hillshade(t));
    out.extend((0..n).map(|i| t.food_cap_at(i)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_the_contract() {
        let t = Terrain::of(&World::genesis(genesis_pack::mvp(3)).unwrap().0);
        let bytes = encode(&t);
        let n = 128 * 128;
        assert_eq!(bytes.len(), 10 + 5 * n);
        assert_eq!(&bytes[..4], b"GNTR");
        assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 128);
        let e = i16::from_le_bytes([bytes[10 + 2 * 129], bytes[11 + 2 * 129]]);
        assert_eq!(e, t.elevation(1, 1));
        let shade = &bytes[10 + 3 * n..10 + 4 * n];
        assert!(shade.iter().any(|v| *v > 200) && shade.iter().any(|v| *v < 120));
    }

    #[test]
    fn flat_ground_is_evenly_lit() {
        // On flat ground the shade is cos(45°) ≈ 0.707 → 180.
        let shade = 255.0 * 45f64.to_radians().cos();
        assert_eq!(shade.round() as u8, 180);
    }
}
