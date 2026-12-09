//! The knapping bench (`genesis lab knap`): the strike rule of the core
//! (`genesis_core::knap`) on fixed cores and hammers, outside any world.
//!
//! It checks what the sources say and the rule must keep:
//!
//! - flake mass grows with platform depth at a fixed angle, and with the
//!   exterior platform angle within one termination class (EPA–PD model:
//!   Dibble & Pelcin 1995; Dibble & Rezek 2009);
//! - feather terminations come at low angles, hinges in the middle,
//!   overshoots high (mean EPA 41.8°, 61.5°, 76.7°: Dibble & Whittaker
//!   1981); no flake comes off a face (EPA ≥ 90°);
//! - a weaker swing or a lighter hammer needs more to detach the same flake
//!   (blow energy ½mv² against the fracture energy G = K_IC²/E).
//!
//! The coefficients of volume and energy loss are registry numbers marked
//! as assumed: the bench prints them and does not claim they are fitted.
//! The report is a `String` that the same options reproduce byte for byte.

use genesis_core::knap::{self, Blow, KnapNumbers, Outcome, Termination};
use genesis_core::matter::{FractureMode, Substance};
use genesis_core::rng::{self, Subsystem};
use genesis_core::{Piece, RuleNumbers, Where};
use std::fmt::Write;

/// Angles and depths of the grid without aiming error.
const GRID_EPA: [u32; 9] = [35, 40, 45, 50, 55, 60, 70, 80, 90];
const GRID_PD_MM: [u64; 6] = [2, 4, 6, 8, 10, 12];

/// A cobble core of 1 kg and a 600 g hammer stone: the same for every
/// substance, so that only the matter differs.
fn core(substance: u16) -> Piece {
    Piece {
        substance,
        mass_g: 1000,
        dims_mm: [110, 90, 60],
        edges: Vec::new(),
        cortex_permille: 1000,
        wear_permille: 0,
        groove_um: 0,
        from_stock: None,
        at: Where::Ground { x: 0, y: 0 },
    }
}

fn hammer(substance: u16, mass_g: u32) -> Piece {
    Piece { mass_g, dims_mm: [90, 70, 50], ..core(substance) }
}

fn exact(n: &KnapNumbers) -> KnapNumbers {
    KnapNumbers { error_deg: 0, error_pd_permille: 0, ..*n }
}

fn letter(t: Termination) -> char {
    match t {
        Termination::Feather => 'F',
        Termination::Hinge => 'H',
        Termination::Overshoot => 'O',
    }
}

/// The bench report for the substances of a catalog. `blows` is the number
/// of aimed blows per substance in the session with aiming error.
pub fn report(substances: &[Substance], numbers: &RuleNumbers, blows: u32) -> String {
    let n = numbers.knap;
    let mut out = String::new();
    let _ = writeln!(out, "# Knapping bench\n");
    let _ = writeln!(
        out,
        "Rule numbers (registry, assumed until fitted): k = {:.3}, fracture factor = {}, full swing = {} mm/s, \
         aiming error ±{}° and ±{} ‰ of depth.\n",
        f64::from(n.flake_k_milli) / 1000.0,
        n.fracture_factor,
        n.swing_mm_s,
        n.error_deg,
        n.error_pd_permille
    );
    let _ = writeln!(
        out,
        "Core: 1000 g, 110 × 90 × 60 mm, of the substance. Hammer: 600 g of fine basalt, full adult swing.\n"
    );
    let Some(basalt) = substances.iter().position(|s| s.id == "basalt_fine") else {
        let _ = writeln!(out, "The catalog has no `basalt_fine`: no hammer stone.");
        return out;
    };
    let hammer = hammer(basalt as u16, 600);
    let mut failed: Vec<String> = Vec::new();
    let brittle: Vec<(u16, &Substance)> = substances
        .iter()
        .enumerate()
        .filter(|(_, s)| matches!(s.fracture, FractureMode::Conchoidal | FractureMode::Irregular))
        .map(|(i, s)| (i as u16, s))
        .collect();
    let (brittle, unknown): (Vec<_>, Vec<_>) = brittle.into_iter().partition(|(_, s)| {
        s.props.density.is_some() && s.props.elastic_modulus.is_some() && s.props.fracture_toughness.is_some()
    });
    if !unknown.is_empty() {
        let ids: Vec<&str> = unknown.iter().map(|(_, s)| s.id.as_str()).collect();
        let _ =
            writeln!(out, "Not struck (density, Young's modulus or fracture toughness unknown): {}.\n", ids.join(", "));
    }

    let _ = writeln!(out, "## 1. Grid without aiming error\n");
    let _ = writeln!(
        out,
        "Flake mass, g, and termination (F feather, H hinge, O overshoot); `·` bruise only, `w` swing too weak, \
         `?` a property unknown.\n"
    );
    for &(i, s) in &brittle {
        let _ = writeln!(out, "### {} (`{}`)\n", s.name, s.id);
        let _ = write!(out, "| EPA \\ PD |");
        for pd in GRID_PD_MM {
            let _ = write!(out, " {pd} mm |");
        }
        let _ = write!(out, "\n|---|");
        for _ in GRID_PD_MM {
            let _ = write!(out, "---|");
        }
        let _ = writeln!(out);
        let mut masses = vec![vec![None; GRID_PD_MM.len()]; GRID_EPA.len()];
        for (a, epa) in GRID_EPA.into_iter().enumerate() {
            let _ = write!(out, "| {epa}° |");
            for (d, pd) in GRID_PD_MM.into_iter().enumerate() {
                let mut r = rng::stream(1, 0, Subsystem::Knap, u64::from(i), (a * 100 + d) as u64);
                let o = knap::strike(&hammer, &core(i), substances, epa, pd * 1000, n.swing_mm_s, &exact(&n), &mut r);
                let cell = match &o {
                    Outcome::Flake { flake, termination, .. } => {
                        masses[a][d] = Some((flake.mass_g, *termination));
                        format!("{} {}", flake.mass_g, letter(*termination))
                    }
                    Outcome::Bruised => "·".into(),
                    Outcome::TooWeak { .. } => "w".into(),
                    Outcome::Unknown => "?".into(),
                    Outcome::NotBrittle => "—".into(),
                };
                let _ = write!(out, " {cell} |");
                // The class must follow the angle (Dibble & Whittaker 1981).
                if let Outcome::Flake { termination, .. } = o {
                    let want = if epa < knap::HINGE_FROM_DEG {
                        Termination::Feather
                    } else if epa < knap::OVERSHOOT_FROM_DEG {
                        Termination::Hinge
                    } else {
                        Termination::Overshoot
                    };
                    if termination != want || epa >= knap::NO_FLAKE_FROM_DEG {
                        failed.push(format!("{}: EPA {epa}°, PD {pd} mm gave {termination:?}", s.id));
                    }
                }
            }
            let _ = writeln!(out);
        }
        let _ = writeln!(out);
        // Mass grows with depth at a fixed angle, and with the angle within
        // one termination class at a fixed depth.
        for (a, row) in masses.iter().enumerate() {
            for d in 1..row.len() {
                if let (Some((m0, _)), Some((m1, _))) = (row[d - 1], row[d])
                    && m1 < m0
                {
                    failed
                        .push(format!("{}: EPA {}°: mass falls from {m0} g to {m1} g as PD grows", s.id, GRID_EPA[a]));
                }
            }
        }
        for d in 0..GRID_PD_MM.len() {
            for a in 1..GRID_EPA.len() {
                if let (Some((m0, t0)), Some((m1, t1))) = (masses[a - 1][d], masses[a][d])
                    && t0 == t1
                    && m1 < m0
                {
                    failed.push(format!(
                        "{}: PD {} mm: mass falls from {m0} g to {m1} g as EPA grows",
                        s.id, GRID_PD_MM[d]
                    ));
                }
            }
        }
    }

    let _ = writeln!(out, "## 2. Aimed blows with aiming error\n");
    let _ = writeln!(
        out,
        "{blows} blows per substance, aimed at EPA 35–85° and PD 1–12 mm (uniform), full swing. Mean landed EPA by \
         termination, against the means of Dibble & Whittaker (1981): feather 41.8°, hinge 61.5°, overshoot 76.7°. \
         The classes follow from the angle boundaries of the rule, so this column checks the code, not the physics.\n"
    );
    let _ = writeln!(
        out,
        "| substance | flakes | mean flake, g | mean edge angle | feather | hinge | overshoot | EPA F / H / O |"
    );
    let _ = writeln!(out, "|---|---|---|---|---|---|---|---|");
    for &(i, s) in &brittle {
        let mut flakes = 0u32;
        let mut mass = 0u64;
        let mut edge = 0u64;
        let mut edges = 0u64;
        let mut by = [(0u32, 0u64); 3];
        for b in 0..blows {
            let mut r = rng::stream(2, 0, Subsystem::Knap, u64::from(i), u64::from(b));
            let blow = Blow {
                epa_deg: rng::between(&mut r, 35, 85) as u8,
                pd_dmm: rng::between(&mut r, 10, 120) as u16,
                force_permille: 1000,
            };
            let (epa, pd_um) = knap::landed(&blow, &n, &mut r);
            if let Outcome::Flake { flake, termination, .. } =
                knap::strike(&hammer, &core(i), substances, epa, pd_um, n.swing_mm_s, &n, &mut r)
            {
                flakes += 1;
                mass += u64::from(flake.mass_g);
                for e in &flake.edges {
                    edge += u64::from(e.angle_deg);
                    edges += 1;
                }
                let k = termination as usize;
                by[k].0 += 1;
                by[k].1 += u64::from(epa);
            }
        }
        let pct = |k: u32| if flakes == 0 { 0.0 } else { 100.0 * f64::from(k) / f64::from(flakes) };
        let mean =
            |(c, sum): (u32, u64)| if c == 0 { "—".to_string() } else { format!("{:.1}", sum as f64 / f64::from(c)) };
        let _ = writeln!(
            out,
            "| {} | {:.0} % | {} | {} | {:.0} % | {:.0} % | {:.0} % | {} / {} / {} |",
            s.id,
            100.0 * f64::from(flakes) / f64::from(blows.max(1)),
            if flakes == 0 { "—".into() } else { format!("{:.1}", mass as f64 / f64::from(flakes)) },
            if edges == 0 { "—".into() } else { format!("{:.0}°", edge as f64 / edges as f64) },
            pct(by[0].0),
            pct(by[1].0),
            pct(by[2].0),
            mean(by[0]),
            mean(by[1]),
            mean(by[2]),
        );
    }
    let _ = writeln!(out);

    let _ = writeln!(out, "## 3. The weakest swing that detaches a flake\n");
    let _ = writeln!(
        out,
        "EPA 70°, PD 6 mm, no aiming error: the least swing strength (‰ of a full adult swing) that detaches the \
         flake, by hammer mass. A lighter hammer must swing harder: blow energy is ½mv².\n"
    );
    let masses_g = [200u32, 500, 1000];
    let _ = write!(out, "| substance |");
    for m in masses_g {
        let _ = write!(out, " {m} g |");
    }
    let _ = writeln!(out, "\n|---|---|---|---|");
    for &(i, s) in &brittle {
        let _ = write!(out, "| {} |", s.id);
        let mut prev: Option<u32> = None;
        for m in masses_g {
            let h = self::hammer(basalt as u16, m);
            let least = (1..=1000u32).step_by(5).find(|f| {
                let speed = n.swing_mm_s * f / 1000;
                let mut r = rng::stream(3, 0, Subsystem::Knap, u64::from(i), u64::from(*f));
                matches!(
                    knap::strike(&h, &core(i), substances, 70, 6000, speed, &exact(&n), &mut r),
                    Outcome::Flake { .. }
                )
            });
            match least {
                Some(f) => {
                    let _ = write!(out, " {f} ‰ |");
                    if prev.is_some_and(|p| f > p) {
                        failed.push(format!("{}: a {m} g hammer needs a harder swing than a lighter one", s.id));
                    }
                    prev = Some(f);
                }
                None => {
                    let _ = write!(out, " none |");
                }
            }
        }
        let _ = writeln!(out);
    }
    let _ = writeln!(out);

    let _ = writeln!(out, "## Checks\n");
    if failed.is_empty() {
        let _ = writeln!(
            out,
            "All passed: mass grows with depth and with angle within a class, terminations follow the angle, no flake \
             at 90°, a heavier hammer never needs a harder swing."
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
