//! Chunks: the ground of a world without an edge.
//!
//! The world is an unbounded grid of patches (one patch is 75 m). It is
//! generated and kept in squares of [`CHUNK`] × [`CHUNK`] patches, each
//! addressed by a [`ChunkPos`]. A [`ChunkSource`] makes the untouched
//! ground of one chunk from its position alone; the world stores only
//! what differs from it.
//!
//! This file holds the types and the trait. The procedural source lives in
//! `terrain.rs`.

use crate::catalog::{Catalog, NO_SPECIES};
use crate::params::TerrainSpec;
use crate::world::Pos;
use serde::{Deserialize, Serialize};

/// Side of a chunk, patches.
pub const CHUNK: i32 = 64;
/// Patches in a chunk: a local index fits a `u16`.
pub const CHUNK_CELLS: usize = 4096;
/// Side of a block, patches: 8 × 8 blocks per chunk fit one `u64` mask.
pub const BLOCK: i32 = 8;
/// A chunk is awake while an agent is within this many patches of it: the
/// largest sight, cry and command radius.
pub const ACTIVE_RADIUS: i32 = 16;
/// Coordinates stay within ± this many patches (1.26 million km): a move,
/// spawn or command beyond it is refused.
pub const MAX_COORD: i32 = 1 << 24;

/// Blocks along one side of a chunk.
const BLOCKS: usize = (CHUNK / BLOCK) as usize;

// The sizes agree with each other: checked when the crate is built.
const _: () = {
    assert!((CHUNK * CHUNK) as usize == CHUNK_CELLS);
    // `chunk_of` shifts by 6 and masks with `CHUNK - 1`.
    assert!(1 << 6 == CHUNK);
    // Whole bake tiles of the scene (16) and whole blocks.
    assert!(CHUNK % 16 == 0 && CHUNK % BLOCK == 0);
    assert!(BLOCKS * BLOCKS == 64);
    assert!(CHUNK_CELLS - 1 <= u16::MAX as usize);
    // The active box of one agent touches at most 2 × 2 chunks.
    assert!(2 * ACTIVE_RADIUS < CHUNK);
};

/// Which chunk. The field order is the map order (row-major): chunks sort
/// by row, then by column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChunkPos {
    pub cy: i32,
    pub cx: i32,
}

/// The chunk of a patch and the patch's index inside it (row-major,
/// `0..CHUNK_CELLS`). Negative coordinates round toward minus infinity:
/// patch −1 is the last one of chunk −1.
pub fn chunk_of(p: Pos) -> (ChunkPos, u16) {
    let li = (p.y & (CHUNK - 1)) * CHUNK + (p.x & (CHUNK - 1));
    (ChunkPos { cy: p.y >> 6, cx: p.x >> 6 }, li as u16)
}

/// Two signed coordinates as one key of a random stream: `a` in the high
/// half, `b` in the low half, each by its bit pattern.
pub fn pack2(a: i32, b: i32) -> u64 {
    (u64::from(a as u32) << 32) | u64::from(b as u32)
}

/// The untouched ground of one chunk, as its source made it: five planes
/// of [`CHUNK_CELLS`] values each, row-major. Never stored: a world keeps
/// only the differences from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkBase {
    pub pos: ChunkPos,
    /// Height, dm.
    pub elevation: Box<[i32]>,
    /// Depth of the basin a patch belongs to, dm; 0 is land.
    pub basin: Box<[u8]>,
    /// How broken the ground of the patch is.
    pub rugged: Box<[u8]>,
    /// Plant species growing on the patch, or `NO_SPECIES`.
    pub species: Box<[u16]>,
    /// How much of the species the patch can carry.
    pub richness: Box<[u8]>,
}

/// One block (8 × 8 patches, 600 m) of a far view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CoarseBlock {
    /// Mean height, m.
    pub elevation_m: i16,
    /// Basin patches of the block: `0..=COARSE_WATER_FULL`.
    pub water: u8,
    /// The most common plant species, or [`COARSE_NO_SPECIES`].
    pub species: u8,
}

/// [`CoarseBlock::water`] of a block that is all basin.
pub const COARSE_WATER_FULL: u8 = (BLOCK * BLOCK) as u8;
/// [`CoarseBlock::species`]: no plants, or not computed.
pub const COARSE_NO_SPECIES: u8 = 255;

/// The 64 blocks of a chunk, row-major: relief and water for the far zoom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoarseTile(pub [CoarseBlock; 64]);

impl CoarseTile {
    /// A generated chunk reduced to its blocks: mean height, basin patches
    /// and the most common species (the lowest id among equals).
    pub fn reduce(base: &ChunkBase) -> Self {
        let mut tile = [CoarseBlock::default(); 64];
        let cells = (BLOCK * BLOCK) as i64;
        for (b, block) in tile.iter_mut().enumerate() {
            let (by, bx) = (b / BLOCKS, b % BLOCKS);
            let mut sum = 0i64;
            let mut water = 0u8;
            // Species of the block's patches, sorted: runs of equal ids.
            let mut species = [NO_SPECIES; (BLOCK * BLOCK) as usize];
            for (k, slot) in species.iter_mut().enumerate() {
                let (y, x) = (by * BLOCK as usize + k / BLOCK as usize, bx * BLOCK as usize + k % BLOCK as usize);
                let li = y * CHUNK as usize + x;
                sum += i64::from(base.elevation[li]);
                water += u8::from(base.basin[li] > 0);
                *slot = base.species[li];
            }
            species.sort_unstable();
            let (mut best, mut best_n, mut run) = (NO_SPECIES, 0usize, 0usize);
            for (k, s) in species.iter().enumerate() {
                run = if k > 0 && species[k - 1] == *s { run + 1 } else { 1 };
                if *s != NO_SPECIES && run > best_n {
                    (best, best_n) = (*s, run);
                }
            }
            *block = CoarseBlock {
                elevation_m: sum.div_euclid(cells * 10).clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16,
                water,
                species: if best < u16::from(COARSE_NO_SPECIES) { best as u8 } else { COARSE_NO_SPECIES },
            };
        }
        Self(tile)
    }
}

/// Where the untouched ground comes from: a procedural source in stage 1,
/// the Earth's data in stage 2.
pub trait ChunkSource: Send + Sync {
    /// Kind, version and content hash of the source: part of the config
    /// digest, so another source is another world.
    fn spec(&self) -> &TerrainSpec;

    /// The ground of one chunk. A pure function of (self, pos, catalog): no
    /// interior state, no dependence on which other chunks were generated,
    /// or when.
    fn generate(&self, pos: ChunkPos, catalog: &Catalog) -> ChunkBase;

    /// Relief and water of the 64 blocks without generating the chunk (the
    /// page's far zoom). By default the generated chunk is reduced; a
    /// source that can answer cheaper does.
    fn sketch(&self, pos: ChunkPos, catalog: &Catalog) -> CoarseTile {
        CoarseTile::reduce(&self.generate(pos, catalog))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> (ChunkPos, u16) {
        chunk_of(Pos { x, y })
    }

    #[test]
    fn chunk_of_on_both_sides_of_zero() {
        assert_eq!(at(0, 0), (ChunkPos { cy: 0, cx: 0 }, 0));
        assert_eq!(at(63, 63), (ChunkPos { cy: 0, cx: 0 }, 4095));
        assert_eq!(at(64, 0), (ChunkPos { cy: 0, cx: 1 }, 0));
        assert_eq!(at(5, 64), (ChunkPos { cy: 1, cx: 0 }, 5));
        // Patch −1 is the last one of chunk −1, not a second patch 0.
        assert_eq!(at(-1, -1), (ChunkPos { cy: -1, cx: -1 }, 4095));
        assert_eq!(at(-1, 0), (ChunkPos { cy: 0, cx: -1 }, 63));
        assert_eq!(at(0, -1), (ChunkPos { cy: -1, cx: 0 }, 63 * 64));
        assert_eq!(at(-64, -65), (ChunkPos { cy: -2, cx: -1 }, 63 * 64));
        assert_eq!(at(-65, -64), (ChunkPos { cy: -1, cx: -2 }, 63));
        assert_eq!(at(MAX_COORD, -MAX_COORD), (ChunkPos { cy: -(1 << 18), cx: 1 << 18 }, 0));
        assert_eq!(at(-MAX_COORD - 1, MAX_COORD - 1), (ChunkPos { cy: (1 << 18) - 1, cx: -(1 << 18) - 1 }, 4095));
    }

    #[test]
    fn chunk_of_is_euclidean_division_and_has_an_inverse() {
        for y in (-200..200).chain([-MAX_COORD, MAX_COORD - 1]) {
            for x in (-200..200).chain([-MAX_COORD, MAX_COORD - 1]) {
                let (c, li) = at(x, y);
                assert_eq!((c.cx, c.cy), (x.div_euclid(CHUNK), y.div_euclid(CHUNK)), "({x}, {y})");
                assert_eq!(i32::from(li), y.rem_euclid(CHUNK) * CHUNK + x.rem_euclid(CHUNK), "({x}, {y})");
                let (lx, ly) = (i32::from(li) % CHUNK, i32::from(li) / CHUNK);
                assert_eq!((c.cx * CHUNK + lx, c.cy * CHUNK + ly), (x, y));
            }
        }
    }

    #[test]
    fn chunks_sort_row_major() {
        let mut v = [
            ChunkPos { cy: 0, cx: -1 },
            ChunkPos { cy: -1, cx: 5 },
            ChunkPos { cy: 0, cx: -2 },
            ChunkPos { cy: -1, cx: -5 },
            ChunkPos { cy: 1, cx: -9 },
        ];
        v.sort();
        let order: Vec<(i32, i32)> = v.iter().map(|c| (c.cy, c.cx)).collect();
        assert_eq!(order, [(-1, -5), (-1, 5), (0, -2), (0, -1), (1, -9)]);
    }

    #[test]
    fn pack2_keeps_both_halves_with_negative_coordinates() {
        assert_eq!(pack2(0, 0), 0);
        assert_eq!(pack2(1, 2), (1 << 32) | 2);
        assert_eq!(pack2(-1, -1), u64::MAX);
        assert_eq!(pack2(-1, 0), 0xFFFF_FFFF_0000_0000);
        assert_eq!(pack2(0, -1), 0x0000_0000_FFFF_FFFF);
        assert_eq!(pack2(i32::MIN, i32::MAX), 0x8000_0000_7FFF_FFFF);
        // A negative low half never spills into the high half, the order
        // of the two matters, and distinct pairs give distinct keys.
        assert_eq!(pack2(3, -2) >> 32, 3);
        assert_ne!(pack2(-3, 7), pack2(7, -3));
        let mut keys = std::collections::BTreeSet::new();
        for a in -40..40 {
            for b in -40..40 {
                assert!(keys.insert(pack2(a, b)), "({a}, {b})");
                assert_eq!(((pack2(a, b) >> 32) as u32 as i32, pack2(a, b) as u32 as i32), (a, b));
            }
        }
    }

    #[test]
    fn a_chunk_reduces_to_its_blocks() {
        let mut base = ChunkBase {
            pos: ChunkPos { cy: -3, cx: 2 },
            elevation: vec![-25; CHUNK_CELLS].into(),
            basin: vec![0; CHUNK_CELLS].into(),
            rugged: vec![0; CHUNK_CELLS].into(),
            species: vec![NO_SPECIES; CHUNK_CELLS].into(),
            richness: vec![0; CHUNK_CELLS].into(),
        };
        // Block (0, 0): all basin. Block (row 1, column 2): a height of
        // 137 dm, 20 patches of species 3 and 21 of species 1.
        for y in 0..8 {
            for x in 0..8 {
                base.basin[y * 64 + x] = 4;
                let li = (8 + y) * 64 + 16 + x;
                base.elevation[li] = 137;
                base.species[li] = match y * 8 + x {
                    0..20 => 3,
                    20..41 => 1,
                    _ => NO_SPECIES,
                };
            }
        }
        let tile = CoarseTile::reduce(&base);
        // Heights round toward minus infinity: −25 dm is −3 m, 137 dm is 13 m.
        assert_eq!(tile.0[0], CoarseBlock { elevation_m: -3, water: COARSE_WATER_FULL, species: COARSE_NO_SPECIES });
        assert_eq!(tile.0[8 + 2], CoarseBlock { elevation_m: 13, water: 0, species: 1 });
        assert_eq!(tile.0[63], CoarseBlock { elevation_m: -3, water: 0, species: COARSE_NO_SPECIES });
        // Equal counts: the lowest id.
        base.species[(8 + 41 / 8) * 64 + 16 + 41 % 8] = 3;
        assert_eq!(CoarseTile::reduce(&base).0[8 + 2].species, 1);
        base.species[(8 + 42 / 8) * 64 + 16 + 42 % 8] = 3;
        assert_eq!(CoarseTile::reduce(&base).0[8 + 2].species, 3);
    }
}
