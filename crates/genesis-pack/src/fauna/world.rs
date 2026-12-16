//! The animals of a world: the integer table the core runs on
//! ([`genesis_core::fauna::FaunaTable`]), made from a pack's cells with
//! the floating-point model of steps 1 and 2.

use super::pop::{self, WET_REACH};
use super::{CARNIVORE_PER_PREY, CELL_KM2, FaunaCells, HATTON_A, HATTON_B, Model, NO_RANGE, Rule};
use genesis_core::fauna::{self as core, AnimalSpec, FAUNA_FORMAT, FaunaState, FaunaTable};

/// The table of a pack's animals for a world: capacities of the dry months
/// and of the rains, start numbers, rates, needs and block sizes, all as
/// integers.
pub fn table(model: &Model, cells: &FaunaCells) -> FaunaTable {
    let mut species: Vec<AnimalSpec> = Vec::new();
    let mut index: Vec<Option<usize>> = vec![None; model.table.species.len()];
    for (s, a) in model.table.species.iter().enumerate() {
        let rule = match model.rules[s] {
            Rule::LargeHerbivore => core::Rule::LargeHerbivore,
            Rule::LargeCarnivore => core::Rule::LargeCarnivore,
            Rule::Water => core::Rule::Water,
            Rule::SmallHerbivore => core::Rule::SmallHerbivore,
            Rule::Unknown => continue,
        };
        let need = if rule == core::Rule::LargeCarnivore {
            pop::LION_MEAT_KG * (a.mass_kg / pop::LION_KG).powf(0.75) * 30.4 * 1000.0
        } else {
            0.0
        };
        index[s] = Some(species.len());
        species.push(AnimalSpec {
            id: a.id.clone(),
            name: a.name.clone().unwrap_or_else(|| a.id.clone()),
            rule,
            mass_g: (a.mass_kg * 1000.0).round() as u64,
            r_ppm: (pop::r_max(a.mass_kg) / 12.0 * 1e6).round() as u32,
            b_ppm: (pop::births(a) / 12.0 * 1e6).round() as u32,
            need_g: need.round() as u64,
            prefers_g: a.prefers_kg.map(|[lo, hi]| [(lo * 1000.0) as u64, (hi * 1000.0) as u64]),
            group: a.group,
            block: 1,
            steps: 0,
            cells: Vec::new(),
            k_dry: Vec::new(),
            k_wet: Vec::new(),
            start: Vec::new(),
        });
    }
    let milli = |x: f64| (x * 1000.0).round().clamp(0.0, f64::from(u32::MAX)) as u32;
    for (i, c) in cells.cells.iter().enumerate() {
        if c.range == NO_RANGE {
            continue;
        }
        let dry = model.densities_at(c, 1.0);
        let wet = model.densities_at(c, WET_REACH);
        for (s, k) in index.iter().enumerate() {
            let Some(k) = *k else { continue };
            let sp = &mut species[k];
            let (kd, kw) = if sp.rule == core::Rule::LargeCarnivore {
                let fit = |r| (model.fit_at(s, c, r) * 1e6).round() as u32;
                (fit(1.0), fit(WET_REACH))
            } else {
                (milli(dry[s] * CELL_KM2), milli(wet[s] * CELL_KM2))
            };
            if kd == 0 && kw == 0 {
                continue;
            }
            sp.cells.push(i as u32);
            sp.k_dry.push(kd);
            sp.k_wet.push(kw);
            sp.start.push(milli(dry[s] * CELL_KM2));
        }
    }
    for (s, k) in index.iter().enumerate() {
        let Some(k) = *k else { continue };
        let sp = &mut species[k];
        let total: f64 = if sp.rule == core::Rule::LargeCarnivore {
            (sp.start.iter().map(|m| f64::from(*m)).sum::<f64>() / 1000.0).max(1.0)
        } else {
            sp.k_dry.iter().map(|m| f64::from(*m)).sum::<f64>() / 1000.0
        };
        let used = sp.cells.len().max(1) as f64;
        sp.block = pop::block_for(total / used, sp.group[0]) as u16;
        let rule = model.rules[s];
        let km = f64::from(sp.block) * 1.2;
        sp.steps = (pop::shift_km(rule, model.table.species[s].mass_kg) / km).ceil() as u16;
    }
    let wet = pop::wetness(&pop::lower_omo_rain());
    // Hatton's law over a cell, at prey doubling every quarter step.
    let hatton = (0..=160)
        .map(|i| {
            let p = 2f64.powf(f64::from(i) / 4.0 - 4.0);
            let prey_g = (p * CELL_KM2 * 1000.0).round() as u64;
            let most_g = (HATTON_A * p.powf(HATTON_B) * CELL_KM2 * 1000.0).round() as u64;
            (prey_g, most_g)
        })
        .collect::<Vec<_>>();
    let _ = CARNIVORE_PER_PREY;
    FaunaTable {
        format: FAUNA_FORMAT.into(),
        pack: cells.pack.clone(),
        first: cells.first,
        n: cells.n,
        wet_permille: std::array::from_fn(|m| (wet[m] * 1000.0).round() as u16),
        hatton,
        species,
    }
}

/// `genesis lab fauna --core`: the same years as [`pop::report`], run by
/// the world's integer model on the table of the pack.
pub fn report(table: &FaunaTable, cells: &FaunaCells, years: u32, seed: u64) -> String {
    use std::fmt::Write;
    let followed: Vec<(usize, String)> = pop::FOLLOWED
        .iter()
        .filter_map(|id| table.species.iter().position(|a| a.id == *id))
        .map(|i| (i, table.species[i].name.split_whitespace().last().unwrap_or("").to_string()))
        .collect();
    let window = |i: u32| {
        let (x, y) = cells.centre(i as usize);
        (-64..64).contains(&x) && (-64..64).contains(&y)
    };
    let area = (0..cells.cells.len() as u32).filter(|i| window(*i)).count() as f64 * CELL_KM2;
    let herbivores = |s: &FaunaState| {
        let mut kg = 0.0;
        for (sp, n) in table.species.iter().zip(&s.n) {
            if sp.rule != core::Rule::LargeHerbivore {
                continue;
            }
            for (j, &i) in sp.cells.iter().enumerate() {
                if window(i) {
                    kg += f64::from(n[j]) * sp.mass_g as f64 / 1000.0;
                }
            }
        }
        kg / area.max(1e-9)
    };
    let mut state = FaunaState::start(table, seed, 0);
    let start = state.totals();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Animals of the pack without people, the world's integer model: {years} years, seed {seed}, {} cells.",
        cells.cells.len()
    );
    let mut head = String::from("year | herb Sep |");
    for (_, n) in &followed {
        let _ = write!(head, " {n} |");
    }
    let _ = writeln!(out, "{head}");
    let mut row = format!("start | {:.0} |", herbivores(&state));
    for (i, _) in &followed {
        let _ = write!(row, " {} |", start[*i]);
    }
    let _ = writeln!(out, "{row}");
    let mut killed = vec![0u64; table.species.len()];
    for year in 1..=years {
        let mut sep = None;
        for m in 1..=12u8 {
            let c = state.month(table, seed, 0, m);
            for (k, v) in killed.iter_mut().zip(&c.killed) {
                *k += v;
            }
            if m == 9 {
                sep = Some((herbivores(&state), state.totals()));
            }
        }
        let (herb, totals) = sep.expect("September");
        let mut row = format!("{year} | {herb:.0} |");
        for (i, _) in &followed {
            let _ = write!(row, " {} |", totals[*i]);
        }
        let _ = writeln!(out, "{row}");
    }
    let mut k: Vec<(u64, &str)> =
        killed.iter().zip(&table.species).filter(|(n, _)| **n > 0).map(|(n, a)| (*n, a.name.as_str())).collect();
    k.sort_by_key(|x| std::cmp::Reverse(x.0));
    let _ = writeln!(
        out,
        "Killed by large carnivores, a year: {}",
        k.iter().take(12).map(|(n, a)| format!("{a} {}", n / u64::from(years.max(1)))).collect::<Vec<_>>().join(", ")
    );
    let end = state.totals();
    let mut lost: Vec<&str> = start
        .iter()
        .zip(&end)
        .zip(&table.species)
        .filter(|((s, e), _)| **s > 0 && **e == 0)
        .map(|(_, a)| a.name.as_str())
        .collect();
    lost.sort_unstable();
    let _ = writeln!(
        out,
        "Gone from the pack by the end: {}",
        if lost.is_empty() { "none".into() } else { lost.join(", ") }
    );
    out
}
