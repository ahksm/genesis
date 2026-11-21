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

// ---------------------------------------------------------------------------
// The ground without an edge: a procedural chunk source.
//
// Everything below is computed from absolute patch coordinates, so chunks
// have no seams and the order in which they are made cannot matter. Until
// the world is switched over, the bounded `Terrain` above is what the world
// uses; this part is used by its tests and by `genesis bench
// --calibrate-terrain`.
// ---------------------------------------------------------------------------

use crate::catalog::{Catalog, Placement, WATER_DIST_LIMIT};
use crate::chunk::{
    BLOCK, CHUNK, CHUNK_CELLS, COARSE_NO_SPECIES, COARSE_WATER_FULL, ChunkBase, ChunkPos, ChunkSource, CoarseBlock,
    CoarseTile, chunk_of, pack2,
};
use crate::climate::ClimateTable;
use crate::params::{ProcParams, TerrainSpec};
use crate::rng::{Rng, Stream};
use crate::time::Calendar;
use crate::world::Pos;
use std::collections::BTreeMap;

/// The distance to water is exact up to this many patches…
pub const WATER_DIST_CAP: i32 = WATER_DIST_LIMIT;
/// …and this beyond: no water within [`WATER_DIST_CAP`] patches.
pub const WATER_FAR: i32 = u16::MAX as i32;

/// Patches around a chunk that its generation looks at.
const HALO: i32 = WATER_DIST_CAP;
const SIDE: usize = CHUNK as usize;
const SPAN: usize = (CHUNK + 2 * HALO) as usize;

/// Elevation: (layer, lattice spacing, weight); the weights add up to
/// [`OCTAVE_WEIGHTS`].
const OCTAVES: [(u64, i32, i32); 3] = [(0, 32, 4), (1, 16, 2), (2, 8, 1)];
const OCTAVE_WEIGHTS: i32 = 7;
const FOREST_LAYER: u64 = 11;
const FOREST_SPACING: i32 = 20;

/// The generator of one noise layer. Elevation octaves are layers 0–2, the
/// forest noise is layer 11, a species' patches are keyed by its id.
pub fn lattice_layer(seed: u64, layer: u64) -> Stream {
    stream(seed, 0, Subsystem::Lattice, layer, 0)
}

/// Lattice values `0..=1000` of row `ly`, columns `lx0..lx0 + out.len()`:
/// the only access to the noise.
///
/// The row selects the ChaCha stream and the column the word in it, one
/// word per point, so a point's value depends on (layer, lx, ly) alone:
/// never on what was read before, in this call or another.
pub fn lattice_row(layer: &Stream, ly: i32, lx0: i32, out: &mut [u16]) {
    let mut words = layer.clone();
    words.set_stream(u64::from(ly as u32));
    // `set_stream` keeps whatever word position the generator had: set it.
    // The sign bit is flipped so that columns −1 and 0 are neighbours.
    words.set_word_pos(u128::from(lx0 as u32 ^ 0x8000_0000));
    for v in out {
        // One word per point, always: `below` may draw twice.
        *v = ((u64::from(words.next_u32()) * 1001) >> 32) as u16;
    }
}

/// Smooth value noise `0..=1000` of one layer at one patch: four lattice
/// points blended by [`smooth`], the definition the rows below follow.
pub fn noise_at(layer: &Stream, spacing: i32, x: i32, y: i32) -> i32 {
    let s = spacing.max(1);
    let (lx, ly) = (x.div_euclid(s), y.div_euclid(s));
    let (mut upper, mut lower) = ([0u16; 2], [0u16; 2]);
    lattice_row(layer, ly, lx, &mut upper);
    lattice_row(layer, ly + 1, lx, &mut lower);
    let sx = smooth(i64::from(x.rem_euclid(s)), i64::from(s));
    let sy = smooth(i64::from(y.rem_euclid(s)), i64::from(s));
    let top = i64::from(upper[0]) * (SCALE - sx) + i64::from(upper[1]) * sx;
    let bottom = i64::from(lower[0]) * (SCALE - sx) + i64::from(lower[1]) * sx;
    ((top * (SCALE - sy) + bottom * sy) / (SCALE * SCALE)) as i32
}

/// [`noise_at`] over a grid, row by row: `row(j, values)` gets the `w`
/// values of the patches `(x0 + i × step, y0 + j × step)`. A lattice row is
/// read once and blended down the rows, then along each row; the integers
/// are the same as blending along the row first.
fn noise_rows(
    layer: &Stream,
    spacing: i32,
    (x0, y0): (i32, i32),
    step: i32,
    (w, h): (usize, usize),
    mut row: impl FnMut(usize, &[u32]),
) {
    const S: u32 = SCALE as u32;
    let s = spacing.max(1);
    let lx0 = x0.div_euclid(s);
    let n = ((x0 + (w as i32 - 1) * step).div_euclid(s) - lx0 + 2) as usize;
    // Per column: its lattice interval and how far it is into it.
    let columns: Vec<(u32, u32)> = (0..w as i32)
        .map(|i| {
            let x = x0 + i * step;
            ((x.div_euclid(s) - lx0) as u32, smooth(i64::from(x.rem_euclid(s)), i64::from(s)) as u32)
        })
        .collect();
    let (mut upper, mut lower) = (vec![0u16; n], vec![0u16; n]);
    let mut blend = vec![0u32; n];
    let mut out = vec![0u32; w];
    let mut held: Option<i32> = None;
    for j in 0..h {
        let y = y0 + j as i32 * step;
        let ly = y.div_euclid(s);
        if held != Some(ly) {
            if held == Some(ly - 1) {
                std::mem::swap(&mut upper, &mut lower);
            } else {
                lattice_row(layer, ly, lx0, &mut upper);
            }
            lattice_row(layer, ly + 1, lx0, &mut lower);
            held = Some(ly);
        }
        let sy = smooth(i64::from(y.rem_euclid(s)), i64::from(s)) as u32;
        for (b, (u, l)) in blend.iter_mut().zip(upper.iter().zip(&lower)) {
            *b = u32::from(*u) * (S - sy) + u32::from(*l) * sy;
        }
        // At most 1000 × 1024 × 1024: fits a u32.
        for (o, (k, sx)) in out.iter_mut().zip(&columns) {
            let k = *k as usize;
            *o = (blend[k] * (S - sx) + blend[k + 1] * sx) >> 20;
        }
        row(j, &out);
    }
}

/// Key of a species' thinning draws in one chunk: one word per patch in
/// row order, read or not, so that adding a species moves nothing.
fn thinning(seed: u64, id: &str, pos: ChunkPos) -> Stream {
    stream(seed, 0, Subsystem::ChunkFlora, id_key(id), pack2(pos.cx, pos.cy))
}

/// A thinning draw `0..1000` from its word.
fn thin_draw(word: u32) -> u16 {
    ((u64::from(word) * 1000) >> 32) as u16
}

/// For every species the species whose patch noise it grows in: itself, or
/// the earlier one named by `patch_of` (and so on down the chain).
fn patch_owners(plants: &[PlantSpecies]) -> Vec<usize> {
    let mut owners: Vec<usize> = Vec::with_capacity(plants.len());
    for (s, p) in plants.iter().enumerate() {
        let owner = p.placement.patch_of.and_then(|o| owners.get(usize::from(o)).copied()).unwrap_or(s);
        owners.push(owner);
    }
    owners
}

fn basin_depth(elevation: i32, level: i32) -> u8 {
    if elevation <= level { (i64::from(level) - i64::from(elevation) + 1).min(255) as u8 } else { 0 }
}

/// `below`: how far the patch lies below its highest neighbour, dm.
fn rugged_of(below: i32, permille: u16) -> u8 {
    (i64::from(below.max(0)) * i64::from(permille) / 1000).min(255) as u8
}

fn richness_of(noise: i32, placement: &Placement) -> u8 {
    let threshold = i32::from(placement.patch_threshold);
    let raw = (1 + (noise - threshold) * 254 / (1001 - threshold).max(1)).clamp(1, 255);
    (raw * i32::from(placement.richness_scale) / 1000).clamp(1, 255) as u8
}

/// A mean descent of this many dm between two patch centres counts as one
/// dm of drop: 75 m down per patch (45°, a cliff) is a drop of 30 dm.
pub const STEEP_DIV: i32 = 25;

/// The drop a walker meets on a step from a patch at height `from` into a
/// neighbour at height `to`, dm: the broken ground of the patch entered, or
/// the steepness between the two, whichever is worse. Going up or level is
/// no drop. The fall rule and `--calibrate-terrain` both read it here.
pub fn step_drop(from: i32, to: i32, rugged_to: u8) -> u16 {
    if to < from {
        let steep = (i64::from(from) - i64::from(to)) / i64::from(STEEP_DIV);
        steep.max(i64::from(rugged_to)).min(i64::from(u16::MAX)) as u16
    } else {
        0
    }
}

/// North-west patch of a chunk.
fn chunk_origin(pos: ChunkPos) -> (i32, i32) {
    (pos.cx.wrapping_mul(CHUNK), pos.cy.wrapping_mul(CHUNK))
}

/// One patch of the untouched ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patch {
    pub elevation: i32,
    pub basin: u8,
    pub rugged: u8,
    pub species: u16,
    pub richness: u8,
}

impl Patch {
    /// The patch `li` of a generated chunk.
    pub fn of(base: &ChunkBase, li: usize) -> Self {
        Self {
            elevation: base.elevation[li],
            basin: base.basin[li],
            rugged: base.rugged[li],
            species: base.species[li],
            richness: base.richness[li],
        }
    }
}

impl Patch {
    /// Dry bare land at a height, dm.
    pub fn land(elevation: i32) -> Self {
        Self { elevation, basin: 0, rugged: 0, species: NO_SPECIES, richness: 0 }
    }

    /// A basin patch: its bed at `elevation`, `depth` dm of water at the
    /// wettest level.
    pub fn water(elevation: i32, depth: u8) -> Self {
        Self { basin: depth.max(1), ..Self::land(elevation) }
    }

    /// The same patch with a plant on it.
    pub fn with_plant(self, species: u16, richness: u8) -> Self {
        Self { species, richness, ..self }
    }
}

/// Ground for tests: flat bare land of one height, or any ground given
/// patch by patch as a function of the coordinates (so it is pure by
/// construction, like every source).
pub struct FlatSource {
    spec: TerrainSpec,
    patch: Box<dyn Fn(i32, i32) -> Patch + Send + Sync>,
}

impl FlatSource {
    /// Dry bare land at one height everywhere.
    pub fn new(elevation: i32) -> Self {
        Self::with(move |_, _| Patch::land(elevation))
    }

    /// The ground `patch(x, y)` gives.
    pub fn with(patch: impl Fn(i32, i32) -> Patch + Send + Sync + 'static) -> Self {
        Self { spec: TerrainSpec::default(), patch: Box::new(patch) }
    }
}

impl ChunkSource for FlatSource {
    fn spec(&self) -> &TerrainSpec {
        &self.spec
    }

    fn generate(&self, pos: ChunkPos, _: &Catalog) -> ChunkBase {
        let (x0, y0) = chunk_origin(pos);
        let patches: Vec<Patch> =
            (0..CHUNK_CELLS as i32).map(|li| (self.patch)(x0 + li % CHUNK, y0 + li / CHUNK)).collect();
        ChunkBase {
            pos,
            elevation: patches.iter().map(|p| p.elevation).collect(),
            basin: patches.iter().map(|p| p.basin).collect(),
            rugged: patches.iter().map(|p| p.rugged).collect(),
            species: patches.iter().map(|p| p.species).collect(),
            richness: patches.iter().map(|p| p.richness).collect(),
        }
    }
}

/// Invented ground made from the seed alone: relief from three octaves of
/// value noise, water below a fixed level, plants by the catalog's rules.
#[derive(Clone, Debug)]
pub struct ProceduralSource {
    spec: TerrainSpec,
    params: ProcParams,
    seed: u64,
    octaves: [Stream; 3],
    forest: Stream,
}

/// The source a terrain spec asks for.
pub fn source_of(spec: &TerrainSpec, seed: u64) -> Box<dyn ChunkSource> {
    match spec {
        TerrainSpec::Procedural(params) => Box::new(ProceduralSource::new(seed, *params)),
    }
}

impl ProceduralSource {
    pub fn new(seed: u64, params: ProcParams) -> Self {
        let layer = |i: usize| lattice_layer(seed, OCTAVES[i].0);
        Self {
            spec: TerrainSpec::Procedural(params),
            params,
            seed,
            octaves: [layer(0), layer(1), layer(2)],
            forest: lattice_layer(seed, FOREST_LAYER),
        }
    }

    pub fn params(&self) -> ProcParams {
        self.params
    }

    /// Heights (dm) of the grid `(x0 + i × step, y0 + j × step)`, row-major.
    fn elevation_grid(&self, origin: (i32, i32), step: i32, (w, h): (usize, usize), out: &mut [i32]) {
        out.fill(0);
        for ((_, spacing, weight), layer) in OCTAVES.iter().zip(&self.octaves) {
            noise_rows(layer, *spacing, origin, step, (w, h), |j, values| {
                for (o, v) in out[j * w..(j + 1) * w].iter_mut().zip(values) {
                    *o += *v as i32 * weight;
                }
            });
        }
        for o in out.iter_mut() {
            *o /= OCTAVE_WEIGHTS;
        }
    }

    /// Height of one patch, dm.
    pub fn elevation_at(&self, x: i32, y: i32) -> i32 {
        let sum: i32 = OCTAVES
            .iter()
            .zip(&self.octaves)
            .map(|((_, spacing, weight), layer)| noise_at(layer, *spacing, x, y) * weight)
            .sum();
        sum / OCTAVE_WEIGHTS
    }

    /// One patch, computed on its own from its surroundings: what
    /// [`ChunkSource::generate`] gives for it, the slow and plain way.
    pub fn cell_at(&self, x: i32, y: i32, catalog: &Catalog) -> Patch {
        const AROUND: usize = (2 * HALO + 1) as usize;
        let level = self.params.water_level_dm;
        let mut field = [0i32; AROUND * AROUND];
        self.elevation_grid((x - HALO, y - HALO), 1, (AROUND, AROUND), &mut field);
        let at = |dx: i32, dy: i32| field[(dy + HALO) as usize * AROUND + (dx + HALO) as usize];
        let e = at(0, 0);
        let (mut highest, mut slope) = (i32::MIN, 0);
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            highest = highest.max(at(dx, dy));
            if dx == 0 || dy == 0 {
                slope = slope.max((e - at(dx, dy)).abs());
            }
        }
        let mut patch = Patch {
            elevation: e,
            basin: basin_depth(e, level),
            rugged: rugged_of(highest - e, self.params.rugged_permille),
            species: NO_SPECIES,
            richness: 0,
        };
        if patch.basin > 0 {
            return patch;
        }
        let mut water_dist = WATER_FAR;
        for dy in -HALO..=HALO {
            for dx in -HALO..=HALO {
                let d = dx.abs() + dy.abs();
                if d <= WATER_DIST_CAP && d < water_dist && at(dx, dy) <= level {
                    water_dist = d;
                }
            }
        }
        let site = Site {
            water_dist,
            height: e.saturating_sub(level),
            slope,
            forest: noise_at(&self.forest, FOREST_SPACING, x, y),
        };
        let (pos, li) = chunk_of(Pos { x, y });
        let plants = &catalog.plants;
        let owners = patch_owners(plants);
        for (s, p) in plants.iter().enumerate() {
            let pl = &p.placement;
            let owner = &plants[owners[s]];
            let layer = lattice_layer(self.seed, id_key(&owner.id));
            let noise = noise_at(&layer, i32::from(owner.placement.patch_spacing), x, y);
            let mut words = thinning(self.seed, &p.id, pos);
            words.set_word_pos(u128::from(li));
            let draw = thin_draw(words.next_u32());
            if noise < i32::from(pl.patch_threshold) || draw >= pl.density {
                continue;
            }
            if !pl.habitats.is_empty() && !pl.habitats.iter().any(|h| habitat_ok(h, &site)) {
                continue;
            }
            patch.species = s as u16;
            patch.richness = richness_of(noise, pl);
            break;
        }
        patch
    }

    /// Plants of a chunk: species in catalog order, the first one whose
    /// patch, thinning draw and habitat fit takes the patch.
    fn plant_cover(&self, catalog: &Catalog, dist: &[u8], slope: &[u16], base: &mut ChunkBase) {
        let (x0, y0) = chunk_origin(base.pos);
        let level = self.params.water_level_dm;
        let plants = &catalog.plants;
        let owners = patch_owners(plants);
        let mut forest = vec![0u16; CHUNK_CELLS];
        noise_rows(&self.forest, FOREST_SPACING, (x0, y0), 1, (SIDE, SIDE), |j, values| {
            for (o, v) in forest[j * SIDE..(j + 1) * SIDE].iter_mut().zip(values) {
                *o = *v as u16;
            }
        });
        // Patch noise of every species that has its own, and the thinning
        // draws of every species that thins (at 1000 ‰ no draw can fail).
        let mut layers: Vec<Vec<u16>> = vec![Vec::new(); plants.len()];
        let mut draws: Vec<Vec<u16>> = vec![Vec::new(); plants.len()];
        for (s, p) in plants.iter().enumerate() {
            if owners[s] == s {
                let mut layer = vec![0u16; CHUNK_CELLS];
                let own = lattice_layer(self.seed, id_key(&p.id));
                noise_rows(&own, i32::from(p.placement.patch_spacing), (x0, y0), 1, (SIDE, SIDE), |j, values| {
                    for (o, v) in layer[j * SIDE..(j + 1) * SIDE].iter_mut().zip(values) {
                        *o = *v as u16;
                    }
                });
                layers[s] = layer;
            }
            if p.placement.density < 1000 {
                let mut words = thinning(self.seed, &p.id, base.pos);
                draws[s] = (0..CHUNK_CELLS).map(|_| thin_draw(words.next_u32())).collect();
            }
        }
        for li in 0..CHUNK_CELLS {
            if base.basin[li] > 0 {
                continue;
            }
            let near = dist[(li / SIDE + HALO as usize) * SPAN + li % SIDE + HALO as usize];
            let site = Site {
                water_dist: if i32::from(near) <= WATER_DIST_CAP { i32::from(near) } else { WATER_FAR },
                height: base.elevation[li].saturating_sub(level),
                slope: i32::from(slope[li]),
                forest: i32::from(forest[li]),
            };
            for (s, p) in plants.iter().enumerate() {
                let pl = &p.placement;
                let noise = layers[owners[s]][li];
                if noise < pl.patch_threshold || draws[s].get(li).is_some_and(|d| *d >= pl.density) {
                    continue;
                }
                if !pl.habitats.is_empty() && !pl.habitats.iter().any(|h| habitat_ok(h, &site)) {
                    continue;
                }
                base.species[li] = s as u16;
                base.richness[li] = richness_of(i32::from(noise), pl);
                break;
            }
        }
    }
}

impl ChunkSource for ProceduralSource {
    fn spec(&self) -> &TerrainSpec {
        &self.spec
    }

    fn generate(&self, pos: ChunkPos, catalog: &Catalog) -> ChunkBase {
        let (x0, y0) = chunk_origin(pos);
        let level = self.params.water_level_dm;
        let halo = HALO as usize;

        // Heights of the chunk and of the halo around it.
        let mut field = vec![0i32; SPAN * SPAN];
        self.elevation_grid((x0.wrapping_sub(HALO), y0.wrapping_sub(HALO)), 1, (SPAN, SPAN), &mut field);

        // Steps (4-neighbourhood) to the nearest basin patch, in two passes.
        // Exact for the chunk's patches up to the width of the halo.
        let mut dist = vec![u8::MAX; SPAN * SPAN];
        for i in 0..SPAN * SPAN {
            if field[i] <= level {
                dist[i] = 0;
                continue;
            }
            let mut d = u8::MAX;
            if i % SPAN > 0 {
                d = d.min(dist[i - 1].saturating_add(1));
            }
            if i >= SPAN {
                d = d.min(dist[i - SPAN].saturating_add(1));
            }
            dist[i] = d;
        }
        for i in (0..SPAN * SPAN).rev() {
            let mut d = dist[i];
            if i % SPAN + 1 < SPAN {
                d = d.min(dist[i + 1].saturating_add(1));
            }
            if i + SPAN < SPAN * SPAN {
                d = d.min(dist[i + SPAN].saturating_add(1));
            }
            dist[i] = d;
        }

        let mut base = ChunkBase {
            pos,
            elevation: vec![0; CHUNK_CELLS].into(),
            basin: vec![0; CHUNK_CELLS].into(),
            rugged: vec![0; CHUNK_CELLS].into(),
            species: vec![NO_SPECIES; CHUNK_CELLS].into(),
            richness: vec![0; CHUNK_CELLS].into(),
        };
        let mut slope = vec![0u16; CHUNK_CELLS];
        let mut land = false;
        for (li, steepest) in slope.iter_mut().enumerate() {
            let r = (li / SIDE + halo) * SPAN + li % SIDE + halo;
            let e = field[r];
            let (north, south, west, east) = (field[r - SPAN], field[r + SPAN], field[r - 1], field[r + 1]);
            let highest = north
                .max(south)
                .max(west)
                .max(east)
                .max(field[r - SPAN - 1])
                .max(field[r - SPAN + 1])
                .max(field[r + SPAN - 1])
                .max(field[r + SPAN + 1]);
            base.elevation[li] = e;
            base.basin[li] = basin_depth(e, level);
            base.rugged[li] = rugged_of(highest - e, self.params.rugged_permille);
            *steepest = (e - north).abs().max((e - south).abs()).max((e - west).abs()).max((e - east).abs()) as u16;
            land |= e > level;
        }
        // Plants grow on land only: a chunk of open water has no layers.
        if land {
            self.plant_cover(catalog, &dist, &slope, &mut base);
        }
        base
    }

    /// 64 point samples of the relief, one in the middle of every block: no
    /// plants (`COARSE_NO_SPECIES`), a block is all water or all land.
    fn sketch(&self, pos: ChunkPos, _: &Catalog) -> CoarseTile {
        let (x0, y0) = chunk_origin(pos);
        let mut heights = [0i32; 64];
        self.elevation_grid((x0 + BLOCK / 2, y0 + BLOCK / 2), BLOCK, (8, 8), &mut heights);
        let mut tile = [CoarseBlock::default(); 64];
        for (block, e) in tile.iter_mut().zip(heights) {
            *block = CoarseBlock {
                elevation_m: e.div_euclid(10).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                water: if e <= self.params.water_level_dm { COARSE_WATER_FULL } else { 0 },
                species: COARSE_NO_SPECIES,
            };
        }
        CoarseTile(tile)
    }
}

// ---------------------------------------------------------------------------
// Where the founders start.
// ---------------------------------------------------------------------------

/// A start window is this many chunks on a side: 128 × 128 patches, the
/// size of the bounded map the balance was made on.
pub const START_CHUNKS: i32 = 2;
/// Side of a start window, patches.
pub const START_SIDE: i32 = START_CHUNKS * CHUNK;
/// Windows are tried ring by ring around the origin, up to this ring.
pub const START_RINGS: i32 = 6;

/// (a) Basin patches, % of the window.
pub const START_WATER: (u64, u64) = (4, 14);
/// (b) Land patches with water within [`START_SHORE`] patches, at least.
pub const START_SHORE_LAND: u64 = 50;
pub const START_SHORE: i32 = 3;
/// (c) Food units of the edible plants at their peak.
pub const START_FOOD: (u64, u64) = (59_000, 68_000);
/// (d) Richness sum of every species, % of its `richness_total`.
pub const START_RICHNESS: (u64, u64) = (75, 125);
/// (e) Basin patches deeper than the first year's largest drop of the
/// water table, % of the basin patches, at least.
pub const START_DEEP: u64 = 30;

const _: () = assert!((START_SIDE as u64) * (START_SIDE as u64) == RICHNESS_AREA);

/// What a start window holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartMeasures {
    /// Basin patches.
    pub basin: u32,
    /// Basin patches that keep water through the first year.
    pub deep: u32,
    /// Land patches with a basin patch within 3 (inside the window).
    pub shore_land: u32,
    /// Food units of the edible plants at their peak.
    pub peak_food: u64,
    /// Richness sum of every species, in catalog order.
    pub richness: Vec<u64>,
}

/// Which bands of the start rule a window keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartVerdict {
    pub water: bool,
    pub shore: bool,
    pub food: bool,
    pub richness: bool,
    pub deep: bool,
    /// How far outside the bands the window is: relative misses, ‰, added up.
    pub miss: u64,
}

impl StartVerdict {
    pub fn accepted(&self) -> bool {
        self.water && self.shore && self.food && self.richness && self.deep
    }
}

/// The window the world starts in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartWindow {
    /// North-west chunk of the 2 × 2 window.
    pub chunk: ChunkPos,
    /// How many chunks the window is shifted from the origin (the larger
    /// of the two shifts).
    pub ring: i32,
    /// `accepted()`: every band holds. Otherwise no window qualified and
    /// this is the nearest miss.
    pub verdict: StartVerdict,
    pub measures: StartMeasures,
}

impl StartWindow {
    /// North-west patch of the window.
    pub fn origin(&self) -> Pos {
        Pos { x: self.chunk.cx * CHUNK, y: self.chunk.cy * CHUNK }
    }
}

/// The candidate windows in the order they are tried: window 0 is centred
/// on the origin, the others shift it by whole chunks, ring by ring,
/// row-major inside a ring.
pub fn start_windows() -> Vec<(i32, ChunkPos)> {
    let mut windows = Vec::new();
    for ring in 0..=START_RINGS {
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dy.abs()) == ring {
                    windows.push((ring, ChunkPos { cy: dy - 1, cx: dx - 1 }));
                }
            }
        }
    }
    windows
}

/// The search for a start window: measures windows and judges them.
pub struct StartSearch<'a> {
    source: &'a dyn ChunkSource,
    catalog: &'a Catalog,
    /// The largest drop of the water table in the first year, dm.
    deepest_drop: u8,
    /// Per species: food that causes no disease.
    edible: Vec<bool>,
    chunks: BTreeMap<ChunkPos, ChunkBase>,
}

impl<'a> StartSearch<'a> {
    pub fn new(source: &'a dyn ChunkSource, config: &'a WorldConfig) -> Self {
        let catalog = &config.catalog;
        let deepest_drop = catalog.climate(&config.climate).map_or(0, |preset| {
            let first = Calendar::new(config.start).day(0);
            let mut table = ClimateTable::new(preset, config.seed, config.rng_salt, first);
            table.ensure(first + 365);
            (first..first + 365).map(|d| table.day(d as i64).water_drop).max().unwrap_or(0)
        });
        let edible = (0..catalog.plants.len())
            .map(|s| !catalog.diseases.iter().any(|d| d.food.iter().any(|f| usize::from(f.species) == s)))
            .collect();
        Self { source, catalog, deepest_drop, edible, chunks: BTreeMap::new() }
    }

    /// The largest drop of the water table in the first year, dm.
    pub fn deepest_drop(&self) -> u8 {
        self.deepest_drop
    }

    /// Measures of the window whose north-west chunk is `window`.
    pub fn measure(&mut self, window: ChunkPos) -> StartMeasures {
        let (source, catalog) = (self.source, self.catalog);
        let side = START_SIDE as usize;
        let mut m =
            StartMeasures { basin: 0, deep: 0, shore_land: 0, peak_food: 0, richness: vec![0; catalog.plants.len()] };
        let mut water = vec![false; side * side];
        for wy in 0..START_CHUNKS {
            for wx in 0..START_CHUNKS {
                let pos = ChunkPos { cy: window.cy + wy, cx: window.cx + wx };
                let base = self.chunks.entry(pos).or_insert_with(|| source.generate(pos, catalog));
                for li in 0..CHUNK_CELLS {
                    let depth = base.basin[li];
                    if depth > 0 {
                        m.basin += 1;
                        m.deep += u32::from(depth > self.deepest_drop);
                        water[(wy as usize * SIDE + li / SIDE) * side + wx as usize * SIDE + li % SIDE] = true;
                        continue;
                    }
                    let s = usize::from(base.species[li]);
                    if let Some(p) = catalog.plants.get(s) {
                        m.richness[s] += u64::from(base.richness[li]);
                        if self.edible[s] {
                            m.peak_food += u64::from(peak_units(p, base.richness[li]));
                        }
                    }
                }
            }
        }
        // Land near water, as the founders' rule counts it: a basin patch
        // within 3 in both directions, inside the window.
        let mut near = vec![false; side * side];
        let reach = START_SHORE as usize;
        for i in (0..side * side).filter(|i| water[*i]) {
            let (x, y) = (i % side, i / side);
            for ny in y.saturating_sub(reach)..=(y + reach).min(side - 1) {
                near[ny * side + x.saturating_sub(reach)..=ny * side + (x + reach).min(side - 1)].fill(true);
            }
        }
        m.shore_land = (0..side * side).filter(|i| near[*i] && !water[*i]).count() as u32;
        m
    }

    /// The measures against the bands of the start rule.
    pub fn judge(&self, m: &StartMeasures) -> StartVerdict {
        // How far `v` is outside `lo..=hi`, ‰ of the bound it misses.
        fn miss(v: u64, lo: u64, hi: u64) -> u64 {
            if v < lo {
                (lo - v) * 1000 / lo.max(1)
            } else if v > hi {
                (v - hi) * 1000 / hi.max(1)
            } else {
                0
            }
        }
        let area = RICHNESS_AREA;
        let basin = u64::from(m.basin);
        let water = miss(basin * 100, START_WATER.0 * area, START_WATER.1 * area);
        let shore = miss(u64::from(m.shore_land), START_SHORE_LAND, u64::MAX);
        let food = miss(m.peak_food, START_FOOD.0, START_FOOD.1);
        let richness: u64 = self
            .catalog
            .plants
            .iter()
            .zip(&m.richness)
            .filter_map(|(p, sum)| p.placement.richness_total.map(|total| (u64::from(total), *sum)))
            .map(|(total, sum)| miss(sum * 100, START_RICHNESS.0 * total, START_RICHNESS.1 * total))
            .sum();
        let deep = miss(u64::from(m.deep) * 100, START_DEEP * basin, u64::MAX);
        StartVerdict {
            water: water == 0,
            shore: shore == 0,
            food: food == 0,
            richness: richness == 0,
            deep: deep == 0,
            miss: water + shore + food + richness + deep,
        }
    }

    /// The first window that keeps every band; if none does, the one that
    /// misses by the least (the earliest among equals).
    pub fn find(mut self) -> StartWindow {
        let mut best: Option<StartWindow> = None;
        for (ring, chunk) in start_windows() {
            let measures = self.measure(chunk);
            let verdict = self.judge(&measures);
            let window = StartWindow { chunk, ring, verdict, measures };
            if verdict.accepted() {
                return window;
            }
            if best.as_ref().is_none_or(|b| verdict.miss < b.verdict.miss) {
                best = Some(window);
            }
        }
        best.expect("there is at least one window")
    }
}

/// The start window of a world: runs once, at genesis.
pub fn find_start(source: &dyn ChunkSource, config: &WorldConfig) -> StartWindow {
    StartSearch::new(source, config).find()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lattice_point_does_not_depend_on_what_was_read_before() {
        let layer = lattice_layer(7, 2);
        for (lx, ly) in [(0, 0), (5, -3), (-1, 0), (-70, -70), (1 << 20, -(1 << 20)), (-(1 << 19) - 1, 1 << 19)] {
            let mut alone = [0u16; 1];
            lattice_row(&layer, ly, lx, &mut alone);
            assert!(alone[0] <= 1000);
            // The same point after 0, 3 and 64 other draws of its row.
            for before in [0usize, 3, 64] {
                let mut row = vec![0u16; before + 1];
                lattice_row(&layer, ly, lx - before as i32, &mut row);
                assert_eq!(row[before], alone[0], "({lx}, {ly}) after {before} draws");
            }
            // And after the generator itself was used for something else.
            let mut used = layer.clone();
            for _ in 0..37 {
                used.next_u32();
            }
            let mut again = [0u16; 1];
            lattice_row(&used, ly, lx, &mut again);
            assert_eq!(again, alone);
            lattice_row(&used, ly + 1, lx - 9, &mut [0u16; 12]);
            lattice_row(&used, ly, lx, &mut again);
            assert_eq!(again, alone);
        }
    }

    #[test]
    fn lattice_points_differ_by_row_column_layer_and_seed() {
        let row = |seed: u64, layer: u64, ly: i32, lx: i32| {
            let mut out = [0u16; 48];
            lattice_row(&lattice_layer(seed, layer), ly, lx, &mut out);
            out
        };
        let base = row(1, 0, 0, 0);
        assert!(base.iter().all(|v| *v <= 1000));
        // Not a constant, and spread over the range.
        assert!(base.iter().any(|v| *v < 300) && base.iter().any(|v| *v > 700));
        assert_ne!(base, row(2, 0, 0, 0));
        assert_ne!(base, row(1, 1, 0, 0));
        assert_ne!(base, row(1, 0, 1, 0));
        assert_ne!(base, row(1, 0, -1, 0));
        // A row read from another column is the same row, shifted.
        assert_eq!(base[5..], row(1, 0, 0, 5)[..43]);
        assert_eq!(row(1, 0, 0, -20)[20..], base[..28]);
    }

    #[test]
    fn rows_of_noise_equal_the_point_formula() {
        let layer = lattice_layer(42, 11);
        for (spacing, x0, y0, step, w, h) in [
            (32, -80, -80, 1, 96, 96),
            (8, 4, -60, 8, 8, 8),
            (5, -13, 1_000_003, 1, 64, 20),
            (20, (1 << 24) - 70, -(1 << 24), 1, 70, 9),
            (1, -3, -3, 1, 7, 7),
            (16, -1024, 2048, 24, 6, 5),
        ] {
            let mut seen = 0;
            noise_rows(&layer, spacing, (x0, y0), step, (w, h), |j, values| {
                assert_eq!(values.len(), w);
                for (i, v) in values.iter().enumerate() {
                    let (x, y) = (x0 + i as i32 * step, y0 + j as i32 * step);
                    assert_eq!(*v as i32, noise_at(&layer, spacing, x, y), "spacing {spacing} at ({x}, {y})");
                    assert!(*v <= 1000);
                }
                seen += 1;
            });
            assert_eq!(seen, h);
        }
    }

    #[test]
    fn noise_is_the_lattice_value_on_a_lattice_point_and_smooth_between() {
        let layer = lattice_layer(3, 1);
        let mut row = [0u16; 4];
        lattice_row(&layer, -2, -3, &mut row);
        // Lattice column −3 with spacing 16 is patch −48, row −2 is patch −32.
        assert_eq!(noise_at(&layer, 16, -48, -32), i32::from(row[0]));
        assert_eq!(noise_at(&layer, 16, -32, -32), i32::from(row[1]));
        // Between two points the noise stays between their values.
        let (lo, hi) = (row[0].min(row[1]), row[0].max(row[1]));
        for x in -48..=-32 {
            let v = noise_at(&layer, 16, x, -32);
            assert!((i32::from(lo)..=i32::from(hi)).contains(&v), "{v} at {x}");
        }
    }

    #[test]
    fn a_step_drops_by_the_broken_ground_or_by_the_steepness() {
        // Up or level: never a drop, however broken the ground.
        assert_eq!(step_drop(400, 400, 200), 0);
        assert_eq!(step_drop(400, 460, 255), 0);
        // Down: the ruggedness of the patch entered…
        assert_eq!(step_drop(400, 399, 31), 31);
        assert_eq!(step_drop(400, 380, 0), 0);
        // …or 1 dm for every 25 dm of descent, whichever is more: 75 m
        // down between two patches is the 30 dm of the fall rule.
        assert_eq!(step_drop(1000, 250, 0), 30);
        assert_eq!(step_drop(1000, 251, 12), 29);
        assert_eq!(step_drop(1000, 250, 44), 44);
        assert_eq!(step_drop(i32::MAX, i32::MIN, 0), u16::MAX);
    }

    #[test]
    fn start_windows_go_ring_by_ring_from_the_origin() {
        let windows = start_windows();
        assert_eq!(windows.len(), 13 * 13);
        // Window 0 is chunks −1..=0 in both directions.
        assert_eq!(windows[0], (0, ChunkPos { cy: -1, cx: -1 }));
        // Ring 1 is row-major: the north-west shift first.
        assert_eq!(windows[1], (1, ChunkPos { cy: -2, cx: -2 }));
        assert_eq!(windows[2], (1, ChunkPos { cy: -2, cx: -1 }));
        assert_eq!(windows[4], (1, ChunkPos { cy: -1, cx: -2 }));
        assert_eq!(windows[5], (1, ChunkPos { cy: -1, cx: 0 }));
        assert_eq!(windows[8], (1, ChunkPos { cy: 0, cx: 0 }));
        assert_eq!(windows.iter().filter(|(ring, _)| *ring <= 3).count(), 49);
        assert!(windows.windows(2).all(|w| w[0].0 <= w[1].0));
        let mut unique: Vec<ChunkPos> = windows.iter().map(|w| w.1).collect();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), windows.len());
    }
}
