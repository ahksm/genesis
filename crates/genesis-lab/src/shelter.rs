//! The shelter bench (`genesis lab shelter`): the site rules of the core
//! (`genesis_core::site`) on structures built by the bench, outside any
//! world.
//!
//! Two forms that need no posts planted in the ground (the core has no
//! digging yet): a lean-to, sticks leaning from the ground onto a ridge
//! pole held up by two crossed pairs of poles, and a cone of poles meeting
//! at an apex. For each, the number of sticks grows, and the bench prints
//! the sheltered floor, the sleepers it holds and the roof and wall cover.
//!
//! Checks: nothing placed shelters nothing; more sticks never give less
//! cover; taking away the ridge brings the lean-to down. The wall cover of
//! the densest structure is compared with the full-scale wigwam of Fowler
//! et al. 2023 (0.4 m/s inside at 10.1 m/s outside, a ratio of 0.04): the
//! comparison is printed, not tuned.

use genesis_core::EntityId;
use genesis_core::site::{self, Placed, Spot};
use std::fmt::Write;

fn pole(id: u64, a: Spot, b: Spot, thick_mm: u16) -> Placed {
    Placed { id: EntityId(id), a, b, thick_mm }
}

/// A lean-to along x from cell 8 to 23: two crossed pairs of poles hold a
/// ridge at 1.5 m over y = 16; `per_cell` sticks of 40 mm lean from the
/// ground at y = 22 onto the ridge in every cell along it.
fn lean_to(per_cell: u32) -> Vec<Placed> {
    let mut v = vec![
        pole(1, [8, 12, 0], [8, 16, 6], 60),
        pole(2, [8, 20, 0], [8, 16, 6], 60),
        pole(3, [23, 12, 0], [23, 16, 6], 60),
        pole(4, [23, 20, 0], [23, 16, 6], 60),
        pole(5, [8, 16, 6], [23, 16, 6], 60),
    ];
    let mut id = 10;
    for x in 9..23u8 {
        for _ in 0..per_cell {
            v.push(pole(id, [x, 22, 0], [x, 16, 6], 40));
            id += 1;
        }
    }
    v
}

/// A cone of `n` poles of 50 mm from a ring of radius 1.5 m (6 cells) to an
/// apex at 2 m over the centre.
fn cone(n: u32) -> Vec<Placed> {
    let c = 16i32;
    (0..n)
        .map(|k| {
            // Points on the ring from a table of 16 directions, repeated.
            const RING: [(i32, i32); 16] = [
                (6, 0),
                (6, 2),
                (4, 4),
                (2, 6),
                (0, 6),
                (-2, 6),
                (-4, 4),
                (-6, 2),
                (-6, 0),
                (-6, -2),
                (-4, -4),
                (-2, -6),
                (0, -6),
                (2, -6),
                (4, -4),
                (6, -2),
            ];
            let (dx, dy) = RING[(k % 16) as usize];
            pole(u64::from(k) + 1, [(c + dx) as u8, (c + dy) as u8, 0], [c as u8, c as u8, 8], 50)
        })
        .collect()
}

fn row(out: &mut String, label: String, v: &[Placed]) -> site::Cover {
    let c = site::cover(v);
    let _ = writeln!(
        out,
        "| {label} | {} | {} | {:.2} m² | {} | {} ‰ | {} ‰ |",
        v.len(),
        site::unsupported(v).len(),
        f64::from(c.sheltered_cells) / 16.0,
        c.sleepers,
        c.roof_permille,
        c.wall_permille
    );
    c
}

/// The bench report.
pub fn report() -> String {
    let mut out = String::new();
    let mut failed: Vec<String> = Vec::new();
    let _ = writeln!(out, "# Shelter bench\n");
    let _ = writeln!(
        out,
        "Lattice of 0.25 m; a piece covers a cell by its thickness over 250 mm; a floor cell is sheltered from half a \
         roof; one sleeper per 0.5 m² of it (assumed).\n"
    );
    let head =
        "| structure | pieces | fall | sheltered floor | sleepers | roof | walls |\n|---|---|---|---|---|---|---|";

    let _ = writeln!(out, "## 1. Lean-to of 40 mm sticks on a ridge at 1.5 m\n\n{head}");
    let empty = site::cover(&[]);
    if empty != site::Cover::default() {
        failed.push("an empty site shelters".into());
    }
    let mut prev = site::Cover::default();
    let mut best = prev;
    for per_cell in [0u32, 1, 2, 4, 6, 8] {
        let c = row(&mut out, format!("{per_cell} a cell"), &lean_to(per_cell));
        // Sheltered floor, and floor times roof, never fall.
        let mass = |c: &site::Cover| u64::from(c.sheltered_cells) * u64::from(c.roof_permille);
        if c.sheltered_cells < prev.sheltered_cells || mass(&c) < mass(&prev) {
            failed.push(format!("lean-to: {per_cell} sticks a cell shelter less than fewer"));
        }
        prev = c;
        best = c;
    }
    // Without the ridge everything leaning on it falls.
    let no_ridge: Vec<Placed> = lean_to(4).into_iter().filter(|p| p.id != EntityId(5)).collect();
    let fell = site::unsupported(&no_ridge).len();
    let _ = writeln!(out, "\nTaking the ridge away: {fell} of {} pieces fall.\n", no_ridge.len());
    if fell + 4 < no_ridge.len() {
        failed.push("the lean-to stands without its ridge".into());
    }

    let _ = writeln!(out, "## 2. Cone of 50 mm poles, apex at 2 m\n\n{head}");
    let mut prev = site::Cover::default();
    for n in [3u32, 8, 16, 32, 64, 128] {
        let c = row(&mut out, format!("{n} poles"), &cone(n));
        if c.sheltered_cells < prev.sheltered_cells {
            failed.push(format!("cone: {n} poles shelter less floor than fewer"));
        }
        prev = c;
        if c.wall_permille > best.wall_permille {
            best = c;
        }
    }
    let _ = writeln!(out);

    let _ = writeln!(out, "## 3. Against the wigwam of Fowler et al. 2023\n");
    let ratio = f64::from(1000 - best.wall_permille.min(1000)) / 1000.0;
    let _ = writeln!(
        out,
        "Densest structure here: walls {} ‰, so wind inside / outside = {ratio:.2}. Measured in a covered full-scale \
         wigwam: 0.4 / 10.1 = 0.04. Bare sticks and poles let much more through than a covered frame: shelter close \
         to the measured one needs a covering (grass, leaves, hide) that no stock gives yet.\n",
        best.wall_permille
    );

    let _ = writeln!(out, "## Checks\n");
    if failed.is_empty() {
        let _ = writeln!(
            out,
            "All passed: an empty site shelters nothing, more sticks never shelter less, the lean-to falls without its \
             ridge."
        );
    } else {
        for f in &failed {
            let _ = writeln!(out, "- FAILED: {f}");
        }
    }
    out
}

/// Whether the report found a failed check.
pub fn passed(report: &str) -> bool {
    !report.contains("FAILED")
}
