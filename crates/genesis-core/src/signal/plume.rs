//! Odour and smoke: what is emitted stays in the air for a while, drifts
//! with the wind, spreads and fades.
//!
//! The mean field is kept per kind in sparse tiles of [`TILE`] × [`TILE`]
//! patches; only tiles with something in them exist, so an empty plume
//! costs nothing. Each tick (in this order):
//! 1. loss: vertical mixing out of the ground layer ([`VERTICAL_LOSS`]) and
//!    breakdown in air (the kind's `chem_loss`), rounded down so that faint
//!    traces vanish;
//! 2. lateral diffusion to the four neighbours ([`DIFFUSION`]);
//! 3. advection by the wind: whole patches plus a fractional donor-cell
//!    (upwind) share split over the next patches downwind. Advection never
//!    moves anything upwind; only diffusion can.
//!
//! All steps hand whole units from patch to patch, so nothing is created;
//! what leaves the active area is dropped. Integer sums do not depend on
//! the order they are made in, and tiles are visited in key order anyway.
//!
//! What a nose gets is not the mean: turbulent plumes arrive in puffs
//! with gaps between them ([`PUFF_FULL`], [`PUFF_MIN`]); [`Plume::sniff`]
//! draws whether a puff is there from a keyed ChaCha8 stream.

use super::params::*;
use super::wind::Wind;
use crate::chunk::{ChunkPos, pack2};
use crate::rng::{Subsystem, below, stream};
use crate::time::Tick;
use crate::world::Pos;
use std::collections::BTreeMap;

/// Which odour (index into [`ODOURS`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OdourKind(pub u8);

impl OdourKind {
    /// Smoke: smelled and, being haze, seen.
    pub const SMOKE: OdourKind = OdourKind(0);

    /// The kind with this id in [`ODOURS`].
    pub fn by_id(id: &str) -> Option<OdourKind> {
        ODOURS.iter().position(|o| o.id == id).map(|i| OdourKind(i as u8))
    }

    pub fn spec(self) -> &'static OdourSpec {
        &ODOURS[usize::from(self.0)]
    }

    pub fn all() -> impl Iterator<Item = OdourKind> {
        (0..ODOURS.len() as u8).map(OdourKind)
    }
}

const TILE_CELLS: usize = (TILE * TILE) as usize;

/// Key of a tile: kind, then tile row and column (map order).
type TileKey = (OdourKind, i32, i32);

fn tile_of(x: i32, y: i32) -> (i32, i32, usize) {
    let (ty, tx) = (y.div_euclid(TILE), x.div_euclid(TILE));
    (ty, tx, (y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize)
}

/// The mean odour and smoke field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plume {
    tiles: BTreeMap<TileKey, Box<[u32; TILE_CELLS]>>,
}

impl Plume {
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Units of `kind` on a patch now (the mean over puffs).
    pub fn at(&self, p: Pos, kind: OdourKind) -> u32 {
        let (ty, tx, i) = tile_of(p.x, p.y);
        self.tiles.get(&(kind, ty, tx)).map_or(0, |t| t[i])
    }

    /// Adds `units` of `kind` to a patch.
    pub fn add(&mut self, p: Pos, kind: OdourKind, units: u32) {
        if units == 0 {
            return;
        }
        add_into(&mut self.tiles, kind, p.x, p.y, units);
    }

    /// Patches holding some of `kind`, with their units, in map order
    /// (tile by tile).
    pub fn patches(&self, kind: OdourKind) -> impl Iterator<Item = (Pos, u32)> + '_ {
        self.tiles.range((kind, i32::MIN, i32::MIN)..=(kind, i32::MAX, i32::MAX)).flat_map(|((_, ty, tx), t)| {
            t.iter().enumerate().filter(|(_, v)| **v > 0).map(move |(i, v)| {
                let (ly, lx) = (i as i32 / TILE, i as i32 % TILE);
                (Pos { x: tx * TILE + lx, y: ty * TILE + ly }, *v)
            })
        })
    }

    /// Total units of a kind (for tests and statistics).
    pub fn total(&self, kind: OdourKind) -> u64 {
        self.tiles
            .range((kind, i32::MIN, i32::MIN)..=(kind, i32::MAX, i32::MAX))
            .flat_map(|(_, t)| t.iter())
            .map(|v| u64::from(*v))
            .sum()
    }

    /// One tick of loss, diffusion and drift with `wind`; tiles outside
    /// the chunks for which `active` is true are dropped.
    pub fn advance(&mut self, wind: Wind, active: impl Fn(ChunkPos) -> bool) {
        if self.tiles.is_empty() {
            return;
        }
        // 1 + 2: loss and diffusion.
        let alpha = u64::from(DIFFUSION);
        let mut spread: BTreeMap<TileKey, Box<[u32; TILE_CELLS]>> = BTreeMap::new();
        for (&(kind, ty, tx), tile) in &self.tiles {
            let keep =
                1000 - u64::from(VERTICAL_LOSS) - u64::from(kind.spec().chem_loss).min(1000 - u64::from(VERTICAL_LOSS));
            for (i, v) in tile.iter().enumerate() {
                if *v == 0 {
                    continue;
                }
                let v = u64::from(*v) * keep / 1000;
                if v == 0 {
                    continue;
                }
                let (x, y) = (tx * TILE + i as i32 % TILE, ty * TILE + i as i32 / TILE);
                let out = v * alpha / 1000;
                if out > 0 {
                    for (nx, ny) in [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)] {
                        add_into(&mut spread, kind, nx, ny, out as u32);
                    }
                }
                add_into(&mut spread, kind, x, y, (v - 4 * out) as u32);
            }
        }
        // 3: drift. (sx, sy) in 1/256 patch; floor split into whole and
        // fractional parts, so that the fraction is always 0..256 and goes
        // further downwind.
        let (sx, sy) = wind.drift_per_tick();
        let (ix, fx) = (sx.div_euclid(256) as i32, sx.rem_euclid(256) as u64);
        let (iy, fy) = (sy.div_euclid(256) as i32, sy.rem_euclid(256) as u64);
        let mut moved: BTreeMap<TileKey, Box<[u32; TILE_CELLS]>> = BTreeMap::new();
        for (&(kind, ty, tx), tile) in &spread {
            for (i, v) in tile.iter().enumerate() {
                if *v == 0 {
                    continue;
                }
                let v = u64::from(*v);
                let (x, y) = (tx * TILE + i as i32 % TILE + ix, ty * TILE + i as i32 / TILE + iy);
                let a10 = (v * fx * (256 - fy)) >> 16;
                let a01 = (v * (256 - fx) * fy) >> 16;
                let a11 = (v * fx * fy) >> 16;
                let a00 = v - a10 - a01 - a11;
                for (px, py, a) in [(x, y, a00), (x + 1, y, a10), (x, y + 1, a01), (x + 1, y + 1, a11)] {
                    if a > 0 {
                        add_into(&mut moved, kind, px, py, a as u32);
                    }
                }
            }
        }
        moved.retain(|&(_, ty, tx), t| {
            let chunk = ChunkPos {
                cy: (ty * TILE).div_euclid(crate::chunk::CHUNK),
                cx: (tx * TILE).div_euclid(crate::chunk::CHUNK),
            };
            active(chunk) && t.iter().any(|v| *v > 0)
        });
        self.tiles = moved;
    }

    /// What a nose on patch `p` gets of `kind` at `tick`: 0 between puffs,
    /// mean / share inside one. Keyed by (seed, salt, [`Subsystem::Signal`],
    /// patch, tick and kind), so the same world gives the same puffs.
    pub fn sniff(&self, seed: u64, salt: u64, tick: Tick, p: Pos, kind: OdourKind) -> u32 {
        let mean = self.at(p, kind);
        puff(seed, salt, tick, p, kind, mean)
    }
}

/// The puff draw for a patch whose mean is `mean`.
pub fn puff(seed: u64, salt: u64, tick: Tick, p: Pos, kind: OdourKind, mean: u32) -> u32 {
    if mean == 0 {
        return 0;
    }
    let share = (u64::from(mean) * 1000 / u64::from(PUFF_FULL)).clamp(u64::from(PUFF_MIN), 1000) as u32;
    if share >= 1000 {
        return mean;
    }
    // The kind takes the low byte of the stream index: ticks stay far
    // below 2^56.
    let mut rng = stream(seed, salt, Subsystem::Signal, pack2(p.x, p.y), (tick << 8) | u64::from(kind.0));
    if below(&mut rng, 1000) < share {
        (u64::from(mean) * 1000 / u64::from(share)).min(u64::from(u32::MAX)) as u32
    } else {
        0
    }
}

fn add_into(map: &mut BTreeMap<TileKey, Box<[u32; TILE_CELLS]>>, kind: OdourKind, x: i32, y: i32, v: u32) {
    let (ty, tx, i) = tile_of(x, y);
    let t = map.entry((kind, ty, tx)).or_insert_with(|| Box::new([0; TILE_CELLS]));
    t[i] = t[i].saturating_add(v);
}
