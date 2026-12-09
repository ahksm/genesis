//! Building sites (`docs/design/material-culture.md`, section 9), on
//! integers only.
//!
//! A building is not a type: it is pieces placed on a local lattice of a
//! patch. The lattice of a patch's site is 32 × 32 cells of 0.25 m across
//! (8 × 8 m) and 16 levels of 0.25 m up (4 m). A placed piece lies along a
//! segment between two lattice points, one at each end; its length must
//! match the piece's longest side within one cell.
//!
//! **Support (coarse).** A placed piece stays if both its ends rest on
//! something: the ground (level 0), or a cell that another standing piece
//! touches and that runs across it (their horizontal directions are not
//! parallel). Otherwise it falls to the ground of the patch, and so does
//! anything that rested only on it. So a pole leaning on a beam stays,
//! poles meeting from different sides hold each other up (a cone), and
//! parallel sticks leaning on each other fall. There is no sliding, no
//! cantilever and no post standing in the ground yet: a piece leaning on
//! another stays whatever its angle (assumed until friction angles are
//! sourced).
//!
//! **Cover.** Each piece covers the cells it passes through by its
//! thickness over the cell size (a 25 mm stick covers 100 ‰ of a 0.25 m
//! cell); coverings in one cell add up to 1000 ‰. From that:
//!
//! - the *roof* over a floor cell is the coverage met going straight up
//!   from 0.75 m;
//! - a floor cell is *sheltered* when its roof is at least half covered;
//! - the *walls* of a sheltered cell are the coverage met going out
//!   horizontally at 0.5 m in eight directions, averaged;
//! - the site's roof and wall cover are the means over its sheltered cells,
//!   and it shelters one sleeper per 0.5 m² of them (8 cells; assumed).
//!
//! The felt-temperature rule scales the rain and wind terms and wetting by
//! one minus these covers for agents who rest or sleep in the site. In a
//! full-scale wigwam replica the inside had 0.4 m/s of wind at 10.1 m/s
//! outside and was slightly colder than outside without a fire (Fowler et
//! al. 2023): shelter takes away wind and rain, not cold by itself.

use crate::ids::EntityId;
use crate::matter::Piece;
use serde::{Deserialize, Serialize};

/// Cells across a site, each way.
pub const SITE_CELLS: u8 = 32;
/// Levels of a site.
pub const SITE_LEVELS: u8 = 16;
/// Size of a lattice cell, mm.
pub const CELL_MM: u32 = 250;
/// Lowest level counted as roof (0.75 m).
pub const ROOF_FROM_LEVEL: u8 = 3;
/// Level of the wall rays (0.5 m).
pub const WALL_LEVEL: u8 = 2;
/// Floor cells per sleeper (0.5 m² at 0.0625 m² a cell; assumed).
pub const CELLS_PER_SLEEPER: u32 = 8;

/// A lattice point of a site: across, along, up.
pub type Spot = [u8; 3];

/// Whether a spot is on the lattice.
pub fn on_lattice(s: Spot) -> bool {
    s[0] < SITE_CELLS && s[1] < SITE_CELLS && s[2] < SITE_LEVELS
}

/// Length of a segment, mm.
pub fn length_mm(a: Spot, b: Spot) -> u32 {
    let d = |i: usize| i64::from(a[i]) - i64::from(b[i]);
    let sq = (d(0) * d(0) + d(1) * d(1) + d(2) * d(2)) as u64;
    (crate::knap::isqrt(sq * u64::from(CELL_MM) * u64::from(CELL_MM))) as u32
}

/// Whether a piece fits a segment: its longest side matches the segment's
/// length within one cell.
pub fn fits(p: &Piece, a: Spot, b: Spot) -> bool {
    on_lattice(a) && on_lattice(b) && a != b && length_mm(a, b).abs_diff(u32::from(p.dims_mm[0])) <= CELL_MM
}

/// The cells a segment passes through, in order, without repeats.
pub fn cells(a: Spot, b: Spot) -> Vec<Spot> {
    let n = (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0).max(1) as i32;
    let mut out: Vec<Spot> = Vec::with_capacity(n as usize + 1);
    for k in 0..=n {
        let at = |i: usize| {
            let (s, e) = (i32::from(a[i]), i32::from(b[i]));
            // Rounded to the nearest cell.
            ((s * (n - k) + e * k) * 2 + n) / (2 * n)
        };
        let c = [at(0) as u8, at(1) as u8, at(2) as u8];
        if out.last() != Some(&c) {
            out.push(c);
        }
    }
    out
}

/// A placed piece as the site sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub id: EntityId,
    pub a: Spot,
    pub b: Spot,
    /// Thickness, mm (the piece's middle side).
    pub thick_mm: u16,
}

impl Placed {
    pub fn of(id: EntityId, p: &Piece, a: Spot, b: Spot) -> Self {
        Self { id, a, b, thick_mm: p.dims_mm[1] }
    }
}

/// Horizontal direction of a piece, in cells.
fn dir(p: &Placed) -> (i32, i32) {
    (i32::from(p.b[0]) - i32::from(p.a[0]), i32::from(p.b[1]) - i32::from(p.a[1]))
}

/// Whether an end of `me` rests: on the ground, or in a cell that another
/// standing piece touches and that runs across `me` (their horizontal
/// directions are not parallel). Parallel pieces leaning on each other
/// fall sideways, a pole leaning on a beam across it stays, and so do
/// poles meeting from different sides (a cone).
fn rests(me: &Placed, end: Spot, others: &[&Placed]) -> bool {
    if end[2] == 0 {
        return true;
    }
    let (mx, my) = dir(me);
    others.iter().any(|o| {
        let (ox, oy) = dir(o);
        mx * oy - my * ox != 0 && cells(o.a, o.b).contains(&end)
    })
}

/// The placed pieces that stay, given all that were placed: pieces with an
/// end on nothing fall, and so do those that rested only on fallen ones.
/// Returns the ids that fall, ascending.
pub fn unsupported(placed: &[Placed]) -> Vec<EntityId> {
    let mut standing: Vec<&Placed> = placed.iter().collect();
    loop {
        let before = standing.len();
        let snapshot = standing.clone();
        standing.retain(|p| {
            let others: Vec<&Placed> = snapshot.iter().copied().filter(|o| o.id != p.id).collect();
            rests(p, p.a, &others) && rests(p, p.b, &others)
        });
        if standing.len() == before {
            break;
        }
    }
    let mut fell: Vec<EntityId> =
        placed.iter().map(|p| p.id).filter(|id| !standing.iter().any(|s| s.id == *id)).collect();
    fell.sort_unstable();
    fell
}

/// Coverage of every lattice cell, ‰ (index x + 32·y + 1024·z).
fn coverage(placed: &[Placed]) -> Vec<u16> {
    let mut g = vec![0u16; usize::from(SITE_CELLS) * usize::from(SITE_CELLS) * usize::from(SITE_LEVELS)];
    for p in placed {
        let add = (u32::from(p.thick_mm) * 1000 / CELL_MM).min(1000) as u16;
        for c in cells(p.a, p.b) {
            let i = idx(c);
            g[i] = (g[i] + add).min(1000);
        }
    }
    g
}

fn idx(c: Spot) -> usize {
    usize::from(c[0]) + usize::from(SITE_CELLS) * usize::from(c[1]) + 1024 * usize::from(c[2])
}

/// Coverage met along a ray: one minus the product of what each cell lets
/// through, ‰.
fn ray(g: &[u16], cells: impl Iterator<Item = Spot>) -> u32 {
    let mut through: u64 = 1_000_000;
    for c in cells {
        through = through * u64::from(1000 - u32::from(g[idx(c)])) / 1000;
    }
    1000 - (through / 1000) as u32
}

/// What a site does for those inside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cover {
    /// Floor cells with at least half a roof.
    pub sheltered_cells: u32,
    /// How many can rest or sleep inside.
    pub sleepers: u32,
    /// Mean roof cover over the sheltered cells, ‰.
    pub roof_permille: u32,
    /// Mean wall cover of the sheltered cells, ‰.
    pub wall_permille: u32,
}

/// The cover of a site from the pieces placed there.
pub fn cover(placed: &[Placed]) -> Cover {
    if placed.is_empty() {
        return Cover::default();
    }
    let g = coverage(placed);
    let (mut n, mut roof_sum, mut wall_sum) = (0u32, 0u64, 0u64);
    const DIRS: [(i8, i8); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    for y in 0..SITE_CELLS {
        for x in 0..SITE_CELLS {
            let roof = ray(&g, (ROOF_FROM_LEVEL..SITE_LEVELS).map(|z| [x, y, z]));
            if roof < 500 {
                continue;
            }
            let mut walls = 0u64;
            for (dx, dy) in DIRS {
                let steps =
                    (1..).map(move |k: i16| (i16::from(x) + i16::from(dx) * k, i16::from(y) + i16::from(dy) * k));
                let line = steps
                    .take_while(|(cx, cy)| {
                        (0..i16::from(SITE_CELLS)).contains(cx) && (0..i16::from(SITE_CELLS)).contains(cy)
                    })
                    .map(|(cx, cy)| [cx as u8, cy as u8, WALL_LEVEL]);
                walls += u64::from(ray(&g, line));
            }
            n += 1;
            roof_sum += u64::from(roof);
            wall_sum += walls / 8;
        }
    }
    if n == 0 {
        return Cover::default();
    }
    Cover {
        sheltered_cells: n,
        sleepers: n / CELLS_PER_SLEEPER,
        roof_permille: (roof_sum / u64::from(n)) as u32,
        wall_permille: (wall_sum / u64::from(n)) as u32,
    }
}
