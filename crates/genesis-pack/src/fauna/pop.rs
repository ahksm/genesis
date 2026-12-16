//! Animal populations over the seasons, without people: step 2 of
//! `docs/design/animals-v1.md`.
//!
//! Every species holds a count in every 1.2 km cell where it can live. Once
//! a month (a season in the design's sense is a parameter; a month keeps
//! the rains and the dry months apart):
//!
//! 1. **Capacity of the month.** The cell's capacity for the species is
//!    [`Model::densities_at`]: in the dry months water-bound species can
//!    use only the land within reach of the rivers and lakes (step 1's
//!    numbers); in the rains pools stand everywhere and the reach grows
//!    ([`WET_REACH`]), so the same land carries them further out. Large
//!    carnivores' capacity follows the prey actually present this month.
//! 2. **Predation.** Each large carnivore population hunts over its home
//!    range (the block it is counted on) for its need, a lion's 6 kg of
//!    meat a day scaled by mass^0.75 (Schaller 1972). It takes prey from a
//!    quarter to four times its mass, its preferred sizes (Hayward's
//!    studies) three times as often. The kill saturates with the prey there
//!    is for each kg of carnivore (Arditi & Ginzburg 1989), so that a
//!    carnivore is just fed at Carbone & Gittleman's ratio.
//! 3. **Births and deaths.** Plant eaters follow the logistic law
//!    `ΔN = r · N · (1 − N/K)` with `r_max = 1.5 · W^−0.36` a year
//!    (Caughley & Krebs 1983); kills first replace the deaths a population
//!    has anyway (the young lost at its births and those of crowding:
//!    compensatory mortality), and only the rest lowers it. Carnivores
//!    breed by how well fed they are and die of hunger below 70 % of their
//!    need; their capacity follows the prey of their size there, all held
//!    to Hatton's law.
//! 4. **Movement.** Animals move between blocks towards more capacity per
//!    animal (the ideal free distribution, Fretwell & Lucas 1970), several
//!    steps a month for those that range far, and spread over the cells of
//!    their block by capacity.
//!
//! Counts are whole animals; fractions are rounded by a seeded random
//! draw, so a run is the same for the same seed on the same machine. It
//! uses floating point: it is the lab's model, not yet a world rule (step 3
//! moves it into the world in integers).

use super::{CARNIVORE_PER_PREY, CELL_KM2, FaunaCells, HATTON_A, HATTON_B, Model, NO_RANGE, Rule};

/// How much further from water the water-bound species range in the rains
/// than in the dry months. Estimate: rain pools last weeks after storms.
pub const WET_REACH: f64 = 3.0;
/// Meat a lion (161.5 kg) eats a day, kg (Schaller 1972: about 5–7).
pub(crate) const LION_MEAT_KG: f64 = 6.0;
pub(crate) const LION_KG: f64 = 161.5;
/// Prey a large carnivore takes, as a share of its own mass: lions prefer
/// 190–550 kg (Hayward & Kerley 2005), leopards 10–40 kg (Hayward et al.
/// 2006): from a quarter to four times their mass covers both.
const PREY_LO: f64 = 0.25;
const PREY_HI: f64 = 4.0;
/// The kill rate depends on the prey there is for each carnivore, kg of
/// prey per kg of carnivore over its home range (ratio-dependent
/// predation, Arditi & Ginzburg 1989): it saturates («type II», Holling
/// 1959) with half the largest kill at this ratio. Chosen so that a
/// carnivore meets its need ([`SATIETY`]) exactly at the ratio of Carbone
/// & Gittleman (2002), 10 000 kg of prey for 90 kg of carnivore: the
/// capacity and the hunting agree.
fn prey_half() -> f64 {
    (SATIETY - 1.0) / CARNIVORE_PER_PREY
}
/// How much more often a carnivore takes prey of its preferred size than
/// other prey of the same biomass (estimate; Hayward's Jacobs indices of
/// preferred prey are about +0.3 to +0.7).
const PREFERRED: f64 = 3.0;
/// Largest share of a block's animals that set out in one movement step.
const SET_OUT: f64 = 0.5;
/// Share of hungry carnivores that die in a month with nothing eaten
/// (estimate: large cats and hyenas outlast a few weeks of hunger).
const STARVE: f64 = 0.15;
/// Share of its need below which a carnivore starts to die of hunger;
/// above it, it loses condition and breeds less (estimate: lions and
/// hyenas go days to weeks between kills).
const MAINTAIN: f64 = 0.7;
/// How much more than its need a hungry carnivore can kill where prey is
/// plenty (estimate).
const SATIETY: f64 = 1.5;
/// Share of the kills that replace deaths of hunger among crowded prey
/// (estimate; between additive 0 and fully compensatory 1).
const COMPENSATORY: f64 = 1.0;
/// Weight of last month's condition in a carnivore's condition now.
const RESERVE: f32 = 0.5;
/// A species with no capacity in a cell leaves or dies at this rate a month.
const NO_CAPACITY_LOSS: f64 = 0.3;

/// Largest yearly rate of increase from body mass (Caughley & Krebs 1983).
pub fn r_max(mass_kg: f64) -> f64 {
    1.5 * mass_kg.powf(-0.36)
}

/// Young a year per animal: young per birth over the years between births,
/// for the females (half the animals), from the species' reproduction table
/// (PanTHERIA); for species without one, twice `r_max` (estimate: births
/// in growing large-mammal populations are about twice their increase).
pub(crate) fn births(a: &super::Animal) -> f64 {
    let r = r_max(a.mass_kg);
    let tabled = a.repro.as_ref().and_then(|v| {
        let young = v.get("young")?.as_f64()?;
        let between = v.get("interbirth_d")?.as_f64()?;
        Some(0.5 * young * 365.0 / between)
    });
    tabled.unwrap_or(2.0 * r).max(r)
}

/// How far the populations of a species shift in a month, km: large grazers
/// follow the rains over tens of km, small antelopes keep to their ground.
/// Estimates after the day ranges' growth with body mass (Carbone et al.
/// 2005); carnivores range further than plant eaters of their size.
pub(crate) fn shift_km(rule: Rule, mass_kg: f64) -> f64 {
    match rule {
        Rule::LargeCarnivore => 20.0,
        Rule::LargeHerbivore if mass_kg >= 100.0 => 20.0,
        Rule::LargeHerbivore if mass_kg >= 20.0 => 10.0,
        Rule::LargeHerbivore | Rule::Water => 5.0,
        _ => 2.0,
    }
}

/// Cells per side of the blocks a species is counted over: the smallest
/// (1, 2, 4 … 64) whose capacity holds at least two of its groups. A
/// population is born, dies and moves over the land that holds it; counted
/// cell by cell, an elephant in a cell that carries 0.02 of one would die
/// of «crowding».
pub(crate) fn block_for(mean_k_cell: f64, group: u32) -> usize {
    let need = (2.0 * f64::from(group)).max(4.0);
    let mut b = 1usize;
    while b < 64 && mean_k_cell * ((b * b) as f64) < need {
        b *= 2;
    }
    b
}

/// How wet a month is, 0..=1: the rain of it and the month before (green
/// grass lasts a few weeks after rain), against the wettest such pair.
pub fn wetness(rain_by_month: &[f64; 12]) -> [f64; 12] {
    let pair: Vec<f64> = (0..12).map(|m| rain_by_month[m] + rain_by_month[(m + 11) % 12]).collect();
    let top = pair.iter().copied().fold(0.0, f64::max).max(1e-9);
    std::array::from_fn(|m| pair[m] / top)
}

/// Rain by month of the lower Omo climate, mm: the year's 349 mm shared by
/// the climate's chance of a rainy day in each month.
pub fn lower_omo_rain() -> [f64; 12] {
    let v: serde_json::Value = serde_json::from_str(crate::OMO_CLIMATES).expect("climates.json");
    let chance: Vec<f64> = v["climates"][0]["rain_chance"]
        .as_array()
        .expect("rain_chance")
        .iter()
        .map(|x| x.as_f64().unwrap_or(0.0))
        .collect();
    let days = [31.0, 28.0, 31.0, 30.0, 31.0, 30.0, 31.0, 31.0, 30.0, 31.0, 30.0, 31.0];
    let w: Vec<f64> = chance.iter().zip(days).map(|(c, d)| c * d).collect();
    let total: f64 = w.iter().sum();
    let year = super::lower_omo().capacity.rain_mm;
    std::array::from_fn(|m| year * w[m] / total)
}

/// One prey species in a hunting block: its index, biomass there and its
/// (cell, count) pairs.
type PreyKind = (usize, f64, Vec<(usize, u32)>);

struct Species {
    /// Index in the model's table.
    s: usize,
    rule: Rule,
    mass: f64,
    /// Rate of increase a month.
    r: f64,
    /// Births a month per animal (the gross rate, before any death).
    b: f64,
    steps: usize,
    /// Cells per side of the blocks over which it breeds and moves.
    block: usize,
    /// Cells (index into the pack's cells) where it can live.
    cells: Vec<u32>,
    /// Count per cell of `cells`.
    n: Vec<u32>,
    /// Capacity in the dry months and in the rains (animals per cell);
    /// for large carnivores, the fit (dry and wet), capacity follows prey.
    k_dry: Vec<f32>,
    k_wet: Vec<f32>,
    /// For large carnivores: the share of their need they ate last month,
    /// per cell.
    fed: Vec<f32>,
    /// For plant eaters: animals taken by carnivores this month, per cell.
    lost: Vec<f32>,
}

/// A run of the populations over the cells of one pack.
pub struct Populations<'a> {
    model: &'a Model,
    cells: &'a FaunaCells,
    species: Vec<Species>,
    wet: [f64; 12],
    /// Month since the start (0 = January of year 1).
    pub month: u32,
    rng: u64,
}

/// One snapshot, for the record.
#[derive(Clone, Debug, Default)]
pub struct Census {
    pub month: u32,
    /// Animals of each species of the model's table in the whole pack.
    pub total: Vec<u64>,
    /// Large herbivores and large carnivores, kg/km² of the start window.
    pub window_herbivores: f64,
    pub window_carnivores: f64,
    /// Share of the water-dependent large herbivores that stand within
    /// 2 km of water.
    pub near_water: f64,
    /// Animals killed by large carnivores this month, by prey species.
    pub killed: Vec<u64>,
}

impl<'a> Populations<'a> {
    /// The populations at their capacity of the dry months (step 1's
    /// numbers), rounded by `seed`.
    pub fn new(model: &'a Model, cells: &'a FaunaCells, rain: [f64; 12], seed: u64) -> Populations<'a> {
        let mut rng = seed ^ 0x9e37_79b9_7f4a_7c15;
        let mut species: Vec<Species> = model
            .table
            .species
            .iter()
            .enumerate()
            .filter(|(s, _)| model.rules[*s] != Rule::Unknown)
            .map(|(s, a)| Species {
                s,
                rule: model.rules[s],
                mass: a.mass_kg,
                r: r_max(a.mass_kg) / 12.0,
                b: births(a) / 12.0,
                steps: 0,
                block: 1,
                cells: Vec::new(),
                n: Vec::new(),
                k_dry: Vec::new(),
                k_wet: Vec::new(),
                fed: Vec::new(),
                lost: Vec::new(),
            })
            .collect();
        for (i, c) in cells.cells.iter().enumerate() {
            if c.range == NO_RANGE {
                continue;
            }
            let dry = model.densities_at(c, 1.0);
            let wet = model.densities_at(c, WET_REACH);
            for sp in species.iter_mut() {
                let (kd, kw) = if sp.rule == Rule::LargeCarnivore {
                    (model.fit_at(sp.s, c, 1.0), model.fit_at(sp.s, c, WET_REACH))
                } else {
                    (dry[sp.s] * CELL_KM2, wet[sp.s] * CELL_KM2)
                };
                if kd <= 0.0 && kw <= 0.0 {
                    continue;
                }
                sp.cells.push(i as u32);
                sp.k_dry.push(kd as f32);
                sp.k_wet.push(kw as f32);
                sp.n.push(round(dry[sp.s] * CELL_KM2, &mut rng));
                sp.fed.push(1.0);
                sp.lost.push(0.0);
            }
        }
        for sp in species.iter_mut() {
            let k: f64 = if sp.rule == Rule::LargeCarnivore {
                sp.n.iter().map(|n| f64::from(*n)).sum::<f64>().max(1.0)
            } else {
                sp.k_dry.iter().map(|k| f64::from(*k)).sum()
            };
            let used = sp.cells.len().max(1) as f64;
            let group = model.table.species[sp.s].group[0];
            sp.block = block_for(k / used, group);
            let km = sp.block as f64 * 1.2;
            sp.steps = (shift_km(sp.rule, sp.mass) / km).ceil() as usize;
        }
        Populations { model, cells, species, wet: wetness(&rain), month: 0, rng }
    }

    /// Animals of every species of the table now.
    pub fn totals(&self) -> Vec<u64> {
        let mut t = vec![0u64; self.model.table.species.len()];
        for sp in &self.species {
            t[sp.s] = sp.n.iter().map(|n| u64::from(*n)).sum();
        }
        t
    }

    /// One month: capacity, births and deaths, predation, movement.
    pub fn step(&mut self) -> Census {
        let m = (self.month % 12) as usize;
        let w = self.wet[m];
        let ncell = self.cells.cells.len();
        // Biomass of large herbivores per cell, kg.
        let mut prey = vec![0f32; ncell];
        for sp in self.species.iter().filter(|s| s.rule == Rule::LargeHerbivore) {
            for (j, &i) in sp.cells.iter().enumerate() {
                prey[i as usize] += sp.n[j] as f32 * sp.mass as f32;
            }
        }
        // Large carnivores' capacity this month: 90 kg per 10 000 kg of the
        // prey of their own size range present (Carbone & Gittleman 2002
        // count the prey a carnivore takes), all together held to
        // Hatton's law, as in step 1.
        let mut own_prey: Vec<Vec<f32>> = vec![Vec::new(); self.species.len()];
        for (c, cs) in self.species.iter().enumerate() {
            if cs.rule != Rule::LargeCarnivore {
                continue;
            }
            let mut v = vec![0f32; ncell];
            for sp in self.species.iter() {
                let fits = matches!(sp.rule, Rule::LargeHerbivore | Rule::SmallHerbivore)
                    && sp.mass >= PREY_LO * cs.mass
                    && sp.mass <= PREY_HI * cs.mass;
                if !fits {
                    continue;
                }
                for (j, &i) in sp.cells.iter().enumerate() {
                    v[i as usize] += sp.n[j] as f32 * sp.mass as f32;
                }
            }
            own_prey[c] = v;
        }
        let mut alone = vec![0f32; ncell];
        for (c, sp) in self.species.iter().enumerate() {
            if sp.rule != Rule::LargeCarnivore {
                continue;
            }
            for (j, &i) in sp.cells.iter().enumerate() {
                let fit = sp.k_dry[j] + (sp.k_wet[j] - sp.k_dry[j]) * w as f32;
                alone[i as usize] += CARNIVORE_PER_PREY as f32 * own_prey[c][i as usize] * fit;
            }
        }
        let mut rng = self.rng;
        for sp in self.species.iter_mut() {
            sp.lost.iter_mut().for_each(|x| *x = 0.0);
        }
        // Predation.
        let mut killed = vec![0u64; self.model.table.species.len()];
        let carn: Vec<(usize, f64)> = self
            .species
            .iter()
            .enumerate()
            .filter(|(_, s)| s.rule == Rule::LargeCarnivore)
            .map(|(k, s)| (k, s.mass))
            .collect();
        // Index of each herbivore's cell list, for lookups by cell.
        let herb: Vec<usize> = (0..self.species.len())
            .filter(|k| matches!(self.species[*k].rule, Rule::LargeHerbivore | Rule::SmallHerbivore))
            .collect();
        let mut at: Vec<std::collections::HashMap<u32, usize>> = vec![Default::default(); self.species.len()];
        for &h in &herb {
            at[h] = self.species[h].cells.iter().enumerate().map(|(j, &i)| (i, j)).collect();
        }
        let n = self.cells.n as usize;
        for (c, cmass) in carn {
            // Its need a month. What it leaves of a carcass (bone, hide,
            // gut) is eaten by hyenas, jackals and vultures, so for the
            // guild a kill counts at its whole mass.
            let need = LION_MEAT_KG * (cmass / LION_KG).powf(0.75) * 30.4;
            let prefers = self.model.table.species[self.species[c].s].prefers_kg;
            let masses: Vec<f64> = self.species.iter().map(|x| x.mass).collect();
            // A carnivore hunts over its home range, the block it is
            // counted on, not over one 1.2 km cell.
            let bs = self.species[c].block;
            let nb = n.div_ceil(bs);
            let block = |i: u32| {
                let i = i as usize;
                (i / n / bs) * nb + (i % n) / bs
            };
            let mut hunters: std::collections::HashMap<usize, (f64, Vec<usize>)> = Default::default();
            for j in 0..self.species[c].cells.len() {
                let e = hunters.entry(block(self.species[c].cells[j])).or_default();
                e.0 += f64::from(self.species[c].n[j]);
                e.1.push(j);
            }
            let mut pool: std::collections::HashMap<usize, Vec<(usize, usize, f64)>> = Default::default();
            for &h in &herb {
                let hm = self.species[h].mass;
                if hm < PREY_LO * cmass || hm > PREY_HI * cmass {
                    continue;
                }
                for (jj, &i) in self.species[h].cells.iter().enumerate() {
                    let b = block(i);
                    if !hunters.get(&b).is_some_and(|x| x.0 > 0.0) {
                        continue;
                    }
                    let bio = f64::from(self.species[h].n[jj]) * hm;
                    if bio > 0.0 {
                        pool.entry(b).or_default().push((h, jj, bio));
                    }
                }
            }
            let mut blocks: Vec<usize> = hunters.keys().copied().collect();
            blocks.sort_unstable();
            for b in blocks {
                let (count, js) = &hunters[&b];
                if *count <= 0.0 {
                    continue;
                }
                let wanted = count * need;
                // A hungry carnivore hunts harder than its need: kills
                // reach its need where prey is at least twice the
                // half-saturation density, and it stops when fed.
                let prey_here = pool.remove(&b).unwrap_or_default();
                let total: f64 = prey_here.iter().map(|p| p.2).sum();
                // Preferred prey is taken more often than it is met.
                let weight = |h: usize| match prefers {
                    Some([lo, hi]) if masses[h] >= lo && masses[h] <= hi => PREFERRED,
                    _ => 1.0,
                };
                let wtotal: f64 = prey_here.iter().map(|p| p.2 * weight(p.0)).sum();
                let mut got = 0.0;
                if total > 0.0 {
                    let per_kg = total / (count * cmass);
                    let kill_kg = (wanted * SATIETY * per_kg / (per_kg + prey_half())).min(wanted).min(total);
                    // Kills by prey species over the whole block (a pride
                    // takes whole animals), then each kill in a cell drawn
                    // by where that prey stands.
                    let mut by: Vec<PreyKind> = Vec::new();
                    for (h, jj, bio) in prey_here {
                        match by.iter_mut().find(|x| x.0 == h) {
                            Some(x) => {
                                x.1 += bio;
                                x.2.push((jj, self.species[h].n[jj]));
                            }
                            None => by.push((h, bio, vec![(jj, self.species[h].n[jj])])),
                        }
                    }
                    for (h, bio, mut at_cells) in by {
                        let hm = self.species[h].mass;
                        let present: u32 = at_cells.iter().map(|x| x.1).sum();
                        let k = round(kill_kg * bio * weight(h) / wtotal / hm, &mut rng).min(present);
                        let mut left = present;
                        for _ in 0..k {
                            let mut pick = (next(&mut rng) % u64::from(left)) as u32;
                            for x in at_cells.iter_mut() {
                                if pick < x.1 {
                                    x.1 -= 1;
                                    let jj = x.0;
                                    self.species[h].n[jj] -= 1;
                                    self.species[h].lost[jj] += 1.0;
                                    break;
                                }
                                pick -= x.1;
                            }
                            left -= 1;
                        }
                        killed[self.species[h].s] += u64::from(k);
                        got += f64::from(k) * hm;
                    }
                }
                // Body reserves carry a carnivore over a lean month: its
                // condition is the mean of this month's meals and the last.
                let now = (got / wanted).min(1.0) as f32;
                for &j in js {
                    let f = &mut self.species[c].fed[j];
                    *f = RESERVE * *f + (1.0 - RESERVE) * now;
                }
            }
        }
        // Births, deaths and movement, species by species, over blocks of
        // cells as wide as the species ranges (whole cells for those that
        // stay put).
        for (c, sp) in self.species.iter_mut().enumerate() {
            let bs = sp.block;
            let nb = n.div_ceil(bs);
            let block = |i: u32| {
                let i = i as usize;
                (i / n / bs) * nb + (i % n) / bs
            };
            // Capacity of each cell this month.
            let cap: Vec<f64> = (0..sp.cells.len())
                .map(|j| {
                    let i = sp.cells[j] as usize;
                    let fit = f64::from(sp.k_dry[j] + (sp.k_wet[j] - sp.k_dry[j]) * w as f32);
                    if sp.rule == Rule::LargeCarnivore {
                        let own = CARNIVORE_PER_PREY * f64::from(own_prey[c][i]) * fit;
                        let p = f64::from(prey[i]) / CELL_KM2;
                        let most = HATTON_A * p.powf(HATTON_B) * CELL_KM2;
                        let all = f64::from(alone[i]);
                        let share = if all > most && all > 0.0 { most / all } else { 1.0 };
                        own * share / sp.mass
                    } else {
                        fit
                    }
                })
                .collect();
            let mut bn = vec![0f64; nb * nb];
            let mut bk = vec![0f64; nb * nb];
            let mut bfed = vec![0f64; nb * nb];
            let mut blost = vec![0f64; nb * nb];
            let mut members: Vec<Vec<usize>> = vec![Vec::new(); nb * nb];
            for (j, &cell) in sp.cells.iter().enumerate() {
                let b = block(cell);
                bn[b] += f64::from(sp.n[j]);
                bk[b] += cap[j];
                bfed[b] += f64::from(sp.n[j]) * f64::from(sp.fed[j]);
                blost[b] += f64::from(sp.lost[j]);
                members[b].push(j);
            }
            // The logistic law on each block.
            for b in 0..nb * nb {
                let (nn, k) = (bn[b], bk[b]);
                if nn <= 0.0 {
                    continue;
                }
                let dn = if sp.rule == Rule::LargeCarnivore {
                    // Carnivores breed on what they ate and starve on what
                    // they did not (a numerical response to their kills).
                    let fed = bfed[b] / nn;
                    let growth = if k <= 1e-9 { 0.0 } else { sp.r * nn * fed * (1.0 - nn / k) };
                    growth - nn * STARVE * ((MAINTAIN - fed) / MAINTAIN).max(0.0)
                } else if k <= 1e-9 {
                    -nn * NO_CAPACITY_LOSS
                } else {
                    // Kills partly replace the deaths of hunger the
                    // crowding would have brought: the weak and the
                    // surplus are taken first (compensatory mortality,
                    // Errington 1946; Sinclair & Pech 1996).
                    // Deaths that come even to a growing population (the
                    // gap between births and the largest increase, mostly
                    // young taken by predators where r_max was measured)
                    // and those of crowding.
                    let before = nn + blost[b];
                    let hunger = (sp.b - sp.r).max(0.0) * before + sp.r * before * before / k;
                    sp.r * nn * (1.0 - nn / k) + COMPENSATORY * blost[b].min(hunger)
                };
                bn[b] = (nn + dn).max(0.0);
            }
            // Movement: animals go where each of them has more to live
            // on, the capacity per animal of the neighbouring blocks (the
            // ideal free distribution, Fretwell & Lucas 1970).
            for _ in 0..sp.steps {
                let mut next = bn.clone();
                let room = |b: usize, nn: f64| bk[b] / (nn + 1.0);
                for b in 0..nb * nb {
                    if bn[b] <= 0.0 {
                        continue;
                    }
                    let here = room(b, bn[b]);
                    let (bx, by) = ((b % nb) as i64, (b / nb) as i64);
                    let mut better = Vec::with_capacity(8);
                    for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                        let (x, y) = (bx + dx, by + dy);
                        if x < 0 || y < 0 || x >= nb as i64 || y >= nb as i64 {
                            continue;
                        }
                        let o = y as usize * nb + x as usize;
                        let there = room(o, bn[o]);
                        if there > here {
                            better.push((o, there - here));
                        }
                    }
                    let sum: f64 = better.iter().map(|f| f.1).sum();
                    if sum <= 0.0 {
                        continue;
                    }
                    let best = better.iter().map(|f| f.1).fold(0.0, f64::max) + here;
                    let go = SET_OUT * bn[b] * (1.0 - here / best);
                    next[b] -= go;
                    for (o, gain) in better {
                        next[o] += go * gain / sum;
                    }
                }
                bn = next;
            }
            // Back to cells: each block's animals spread over its cells by
            // capacity, whole animals by largest remainder.
            for (b, js) in members.iter().enumerate() {
                if js.is_empty() {
                    continue;
                }
                let whole = round(bn[b], &mut rng);
                let weight: Vec<f64> = js.iter().map(|&j| cap[j] + 1e-9).collect();
                let total: f64 = weight.iter().sum();
                let mut given = 0u32;
                let mut rest: Vec<(f64, usize)> = Vec::with_capacity(js.len());
                for (x, &j) in js.iter().enumerate() {
                    let share = f64::from(whole) * weight[x] / total;
                    let f = share.floor();
                    sp.n[j] = f as u32;
                    given += f as u32;
                    rest.push((share - f, j));
                }
                rest.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                for (_, j) in rest.into_iter().take((whole - given) as usize) {
                    sp.n[j] += 1;
                }
            }
        }
        self.rng = rng;
        let census = self.census(killed);
        self.month += 1;
        census
    }

    fn census(&self, killed: Vec<u64>) -> Census {
        let (mut herb, mut carn, mut area) = (0.0, 0.0, 0.0);
        let window = |i: usize| {
            let (x, y) = self.cells.centre(i);
            (-64..64).contains(&x) && (-64..64).contains(&y)
        };
        for i in 0..self.cells.cells.len() {
            if window(i) {
                area += CELL_KM2;
            }
        }
        let (mut near, mut all) = (0.0, 0.0);
        for sp in &self.species {
            let dependent = self.model.table.species[sp.s].water == "dependent";
            for (j, &i) in sp.cells.iter().enumerate() {
                let kg = f64::from(sp.n[j]) * sp.mass;
                if window(i as usize) {
                    match sp.rule {
                        Rule::LargeHerbivore => herb += kg,
                        Rule::LargeCarnivore => carn += kg,
                        _ => {}
                    }
                }
                if dependent && sp.rule == Rule::LargeHerbivore {
                    all += kg;
                    if self.cells.cells[i as usize].water_km() <= 2.0 {
                        near += kg;
                    }
                }
            }
        }
        Census {
            month: self.month,
            total: self.totals(),
            window_herbivores: herb / area.max(1e-9),
            window_carnivores: carn / area.max(1e-9),
            near_water: if all > 0.0 { near / all } else { 0.0 },
            killed,
        }
    }
}

/// Species the yearly report follows.
pub(crate) const FOLLOWED: [&str; 14] = [
    "loxodonta_africana",
    "syncerus_caffer",
    "equus_quagga",
    "damaliscus_lunatus",
    "tragelaphus_oryx",
    "oryx_beisa",
    "nanger_granti",
    "madoqua_guentheri",
    "panthera_leo",
    "crocuta_crocuta",
    "panthera_pardus",
    "acinonyx_jubatus",
    "lycaon_pictus",
    "crocodylus_niloticus",
];

/// `genesis lab fauna`: the populations of a pack over `years` without
/// people, as a text report: one line a year (at the end of the dry months,
/// September, and after the long rains, May) and the kills.
pub fn report(model: &Model, cells: &FaunaCells, years: u32, seed: u64) -> String {
    use std::fmt::Write;
    let mut p = Populations::new(model, cells, lower_omo_rain(), seed);
    let names: Vec<(usize, String)> = FOLLOWED
        .iter()
        .filter_map(|id| model.table.species.iter().position(|a| a.id == *id))
        .map(|i| {
            let a = &model.table.species[i];
            (i, a.name.clone().unwrap_or_else(|| a.id.clone()).split_whitespace().last().unwrap_or("").to_string())
        })
        .collect();
    let start = p.totals();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Animals of the pack without people: {years} years, seed {seed}, {} cells of 1.2 km.",
        cells.cells.len()
    );
    let _ = writeln!(
        out,
        "Window = 92 km² around the start; herbivores and carnivores in kg/km²; «by water» = share of the \
         water-dependent large herbivores within 2 km of water. Whole-pack counts of some species follow."
    );
    let mut head = String::from("year | herb Sep | herb May | carn Sep | by water Sep | by water May |");
    for (_, n) in &names {
        let _ = write!(head, " {n} |");
    }
    let _ = writeln!(out, "{head}");
    let mut row = String::from("start | | | | | |");
    for (i, _) in &names {
        let _ = write!(row, " {} |", start[*i]);
    }
    let _ = writeln!(out, "{row}");
    let mut killed = vec![0u64; model.table.species.len()];
    let mut may = Census::default();
    for _ in 0..years {
        let mut sep = Census::default();
        for _ in 0..12 {
            let c = p.step();
            for (k, v) in killed.iter_mut().zip(&c.killed) {
                *k += v;
            }
            match c.month % 12 {
                4 => may = c,
                8 => sep = c,
                _ => {}
            }
        }
        let year = p.month / 12;
        let mut row = format!(
            "{year} | {:.0} | {:.0} | {:.1} | {:.2} | {:.2} |",
            sep.window_herbivores, may.window_herbivores, sep.window_carnivores, sep.near_water, may.near_water
        );
        for (i, _) in &names {
            let _ = write!(row, " {} |", sep.total[*i]);
        }
        let _ = writeln!(out, "{row}");
    }
    let mut k: Vec<(u64, &str)> = killed
        .iter()
        .zip(&model.table.species)
        .filter(|(n, _)| **n > 0)
        .map(|(n, a)| (*n, a.name.as_deref().unwrap_or(&a.id)))
        .collect();
    k.sort_by_key(|x| std::cmp::Reverse(x.0));
    let per_year = |n: u64| n as f64 / f64::from(years.max(1));
    let _ = writeln!(
        out,
        "Killed by large carnivores, a year: {}",
        k.iter().take(12).map(|(n, a)| format!("{a} {:.0}", per_year(*n))).collect::<Vec<_>>().join(", ")
    );
    let end = p.totals();
    let mut lost: Vec<&str> = start
        .iter()
        .zip(&end)
        .zip(&model.table.species)
        .filter(|((s, e), _)| **s > 0 && **e == 0)
        .map(|(_, a)| a.name.as_deref().unwrap_or(&a.id))
        .collect();
    lost.sort_unstable();
    let _ = writeln!(
        out,
        "Gone from the pack by the end: {}",
        if lost.is_empty() { "none".into() } else { lost.join(", ") }
    );
    out
}

/// Whole animals from an expected number: the fraction by a draw.
fn round(x: f64, rng: &mut u64) -> u32 {
    let f = x.floor();
    let u = (next(rng) >> 11) as f64 / (1u64 << 53) as f64;
    (f as u32).saturating_add(u32::from(u < x - f))
}

/// Next number of the run's random sequence (splitmix64).
fn next(rng: &mut u64) -> u64 {
    *rng = rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *rng;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A small pack of `side × side` savanna cells with a river down the
/// middle, for tests.
#[cfg(test)]
pub(crate) fn test_cells(model: &Model, side: u32) -> FaunaCells {
    use super::Cell;
    let range = model.table.range_at(5.40, 35.93);
    let mid = side / 2;
    let cells = (0..side * side)
        .map(|i| {
            let x = i % side;
            let d = x.abs_diff(mid);
            Cell {
                land: if d == 0 { 192 } else { 256 },
                water: if d == 0 { 64 } else { 0 },
                tree: 40,
                shrub: 110,
                grass: if d == 0 { 42 } else { 100 },
                bare: 6,
                wet: 0,
                rock: 6,
                elevation_m: 450,
                water_km10: (d * 12) as u16,
                range,
            }
        })
        .collect();
    FaunaCells { format: super::CELLS_FORMAT.into(), pack: "test".into(), first: -(side as i32) * 8, n: side, cells }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caughley_and_krebs() {
        assert!((r_max(1.0) - 1.5).abs() < 1e-12);
        assert!(r_max(500.0) < r_max(50.0));
    }

    #[test]
    fn the_rains_are_wet() {
        let w = wetness(&lower_omo_rain());
        let rain = lower_omo_rain();
        assert!((rain.iter().sum::<f64>() - 349.0).abs() < 1e-6);
        // Long rains March–May are wetter than the dry months.
        assert!(w[3] > w[7] && w[4] > w[8] && w[3] > 0.9);
    }

    #[test]
    fn populations_stay_near_capacity_and_runs_repeat() {
        let model = Model::new(super::super::lower_omo());
        let cells = test_cells(&model, 24);
        let rain = lower_omo_rain();
        let run = |seed| {
            let mut p = Populations::new(&model, &cells, rain, seed);
            let start: u64 = p.totals().iter().sum();
            let mut last = Census::default();
            for _ in 0..36 {
                last = p.step();
            }
            (start, last)
        };
        let (start, a) = run(7);
        let (_, b) = run(7);
        assert_eq!(a.total, b.total, "same seed, same run");
        let end: u64 = a.total.iter().sum();
        assert!(end > start / 3 && end < start * 3, "start {start}, after 3 years {end}");
        assert!(a.window_herbivores >= 0.0);
        // Large carnivores live on (a few lions in so small a place may
        // die out by chance: they are not checked one by one).
        assert!(a.window_carnivores > 0.0);
    }

    #[test]
    fn water_draws_the_dependent_in_the_dry_months() {
        let model = Model::new(super::super::lower_omo());
        let cells = test_cells(&model, 32);
        let mut p = Populations::new(&model, &cells, lower_omo_rain(), 1);
        let mut by_month = [0.0; 12];
        for _ in 0..24 {
            let c = p.step();
            by_month[(c.month % 12) as usize] = c.near_water;
        }
        // September (dry) holds more of them by water than May (after the long rains).
        assert!(by_month[8] > by_month[4], "{by_month:?}");
    }
}
