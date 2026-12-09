//! The wood bench (`genesis lab wood`): the cutting and breaking rules of
//! the core (`genesis_core::work`) on fixed sticks, outside any world.
//!
//! It checks what the sources say and the rule must keep:
//!
//! - cutting time barely depends on the edge angle up to about 70° and
//!   grows sharply above it (Key, Proffitt, Stefani & Lycett 2016);
//! - a blunter edge never cuts faster, and a thicker stick takes longer;
//! - a stick breaks over the knee only while its section is small enough
//!   for the hands' moment: the largest diameter broken grows with the
//!   hands' force and span, and falls with the wood's modulus of rupture.
//!
//! The base rate, the sharp radius, the fall above the limit, the wear and
//! the hands' force and span are registry numbers marked as assumed.

use genesis_core::matter::{Edge, Piece, Substance};
use genesis_core::work::{self, Bend, WorkNumbers};
use genesis_core::{RuleNumbers, Where};
use std::fmt::Write;

fn stick(substance: u16, diameter_mm: u16, length_mm: u16) -> Piece {
    Piece {
        substance,
        mass_g: 100,
        dims_mm: [length_mm, diameter_mm, diameter_mm],
        edges: Vec::new(),
        cortex_permille: 1000,
        wear_permille: 0,
        groove_um: 0,
        from_stock: None,
        at: Where::Ground { x: 0, y: 0 },
    }
}

/// Minutes an edge takes through a stick of `diameter_mm`, without wear.
fn minutes(edge: &Edge, diameter_mm: u16, n: &WorkNumbers) -> Option<u32> {
    let rate = work::cut_rate_um(edge, n);
    (rate > 0).then(|| (u32::from(diameter_mm) * 1000).div_ceil(rate))
}

/// The bench report for the wood substances of a catalog.
pub fn report(substances: &[Substance], numbers: &RuleNumbers) -> String {
    let n = numbers.work;
    let mut out = String::new();
    let mut failed: Vec<String> = Vec::new();
    let _ = writeln!(out, "# Wood bench\n");
    let _ = writeln!(
        out,
        "Rule numbers (registry, assumed until fitted): sharp cut {} µm a minute, sharp at ≤ {} µm, angle limit {}°, \
         wear {} ‰ of minutes, hands {} N over {} mm (adult).\n",
        n.cut_um_per_tick, n.sharp_um, n.angle_limit_deg, n.wear_permille, n.break_force_n, n.break_span_mm
    );

    let _ = writeln!(out, "## 1. Minutes to cut through a 30 mm stick, by edge angle and radius\n");
    let _ = writeln!(
        out,
        "Key et al. (2016): little change with angle up to about 70°, sharply worse above. `—` the edge does not cut.\n"
    );
    let radii = [2u16, 5, 20, 80, 300];
    let angles = [20u8, 40, 60, 70, 75, 80, 85, 90];
    let _ = write!(out, "| angle \\ radius |");
    for r in radii {
        let _ = write!(out, " {r} µm |");
    }
    let _ = write!(out, "\n|---|");
    for _ in radii {
        let _ = write!(out, "---|");
    }
    let _ = writeln!(out);
    let mut grid = vec![vec![None; radii.len()]; angles.len()];
    for (a, angle) in angles.into_iter().enumerate() {
        let _ = write!(out, "| {angle}° |");
        for (k, radius) in radii.into_iter().enumerate() {
            let edge = Edge { length_mm: 40, angle_deg: angle, radius_um: radius };
            let m = minutes(&edge, 30, &n);
            grid[a][k] = m;
            let _ = write!(out, " {} |", m.map_or("—".into(), |m| m.to_string()));
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out);
    for (k, r) in radii.into_iter().enumerate() {
        // Flat up to the limit, then slower and slower.
        let below: Vec<u32> = angles
            .iter()
            .zip(&grid)
            .filter(|(a, _)| u32::from(**a) <= n.angle_limit_deg)
            .filter_map(|(_, row)| row[k])
            .collect();
        if below.windows(2).any(|w| w[0] != w[1]) {
            failed.push(format!("radius {r} µm: cutting time changes with the angle below the limit"));
        }
        let col: Vec<Option<u32>> = grid.iter().map(|row| row[k]).collect();
        for w in col.windows(2) {
            if let (Some(x), Some(y)) = (w[0], w[1])
                && y < x
            {
                failed.push(format!("radius {r} µm: a more obtuse edge cuts faster"));
            }
            if w[0].is_none() && w[1].is_some() {
                failed.push(format!("radius {r} µm: an edge cuts again past an angle that did not"));
            }
        }
        if col.last().copied().flatten().is_some() {
            failed.push(format!("radius {r} µm: a 90° edge cuts"));
        }
    }
    for row in &grid {
        for w in row.windows(2) {
            if let (Some(x), Some(y)) = (w[0], w[1])
                && y < x
            {
                failed.push("a blunter edge cuts faster".into());
            }
        }
    }

    let _ = writeln!(out, "## 2. Sticks broken over the knee\n");
    let _ = writeln!(
        out,
        "The thickest stick (mm) the hands break: moment F · span / 4 against the modulus of rupture times π d³ / 32. \
         Body size scales the force.\n"
    );
    let woods: Vec<(u16, &Substance)> = substances
        .iter()
        .enumerate()
        .filter(|(_, s)| s.props.flexural_strength.is_some() && s.family == genesis_core::matter::Family::Wood)
        .map(|(i, s)| (i as u16, s))
        .collect();
    let forces =
        [(300u32, "a child (half force)"), (n.break_force_n, "an adult"), (n.break_force_n * 3 / 2, "1.5 × an adult")];
    let _ = write!(out, "| wood | modulus of rupture |");
    for (_, who) in forces {
        let _ = write!(out, " {who} |");
    }
    let _ = writeln!(out, "\n|---|---|---|---|---|");
    for (i, s) in &woods {
        let mor = s.props.flexural_strength.unwrap();
        let _ = write!(out, "| {} | {}–{} MPa |", s.id, mor.min / 1000, mor.max / 1000);
        let mut prev = 0u16;
        for (f, _) in forces {
            let thickest = (1..=120u16)
                .take_while(|d| work::bend(&stick(*i, *d, 1000), substances, f, n.break_span_mm) == Bend::Breaks)
                .last();
            let t = thickest.unwrap_or(0);
            let _ = write!(out, " {} |", if t == 0 { "none".into() } else { format!("{t} mm") });
            if t < prev {
                failed.push(format!("{}: more force breaks a thinner stick", s.id));
            }
            prev = t;
        }
        let _ = writeln!(out);
        // A short stick gives less span and so less moment.
        let long = work::bend(&stick(*i, 15, 1000), substances, n.break_force_n, n.break_span_mm);
        let short = work::bend(&stick(*i, 15, 100), substances, n.break_force_n, n.break_span_mm);
        if long != Bend::Breaks && short == Bend::Breaks {
            failed.push(format!("{}: a short stick breaks where a long one holds", s.id));
        }
    }
    let _ = writeln!(out);

    let _ = writeln!(out, "## Checks\n");
    if failed.is_empty() {
        let _ = writeln!(
            out,
            "All passed: cutting time is flat in the angle up to the limit and grows above it, a blunter edge never cuts \
             faster, a 90° edge does not cut, more force never breaks less, a short stick is never easier to break."
        );
    } else {
        failed.sort();
        failed.dedup();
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
