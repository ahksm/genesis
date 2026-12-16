//! Animal populations of a world on an Earth pack: step 3 of
//! `docs/design/animals-v1.md`, the sleeping level.
//!
//! The land of the pack is cut into cells of 16 × 16 patches (1.2 km).
//! Every species holds a whole number of animals in every cell where it can
//! live. On the first minute of each calendar month the whole pack is
//! brought one month forward by the model of step 2 (`genesis lab fauna`,
//! `docs/earth-lower-omo.md`, «Animal populations over the seasons»),
//! here in integers:
//!
//! 1. **Predation.** Each large carnivore population hunts over its home
//!    range (the block it is counted on) for its need of the month, from
//!    prey of a quarter to four times its mass, its preferred sizes
//!    [`PREFERRED`] times as often; the kill saturates with the prey there
//!    is for each kg of carnivore, so that a carnivore is just fed at
//!    Carbone & Gittleman's 10 000 kg of prey for 90 kg of carnivore.
//! 2. **Births and deaths** on blocks: plant eaters by the logistic law,
//!    kills first replacing deaths the population has anyway; carnivores by
//!    how well fed they are, starving below [`MAINTAIN`] of their need.
//! 3. **Movement** between blocks towards more capacity per animal (the
//!    ideal free distribution), then back to cells by capacity.
//!
//! What the core does not compute is data: the capacities per cell of the
//! dry months and of the rains, the rates, the needs, the block sizes and
//! Hatton's law as a table. The shell makes them once from the pack with
//! the floating-point model of `genesis-pack` and stores them as a
//! [`FaunaTable`] beside the world; the config names its hash, so a run is
//! bound to the same integers on every machine.
//!
//! Animals near people (groups that move, feed and flee) are the awake
//! level and come later; this module is the counts far away.

use crate::rng::{self, Subsystem};
use serde::{Deserialize, Serialize};

/// Format of a [`FaunaTable`].
pub const FAUNA_FORMAT: &str = "genesis.fauna-table.v1";
/// Patches per side of a cell (1.2 km).
pub const CELL_PATCHES: i32 = 16;

/// Largest share of a block's animals that set out in one movement step,
/// ‰.
pub const SET_OUT: i64 = 500;
/// Share of starving carnivores that die in a month with nothing eaten,
/// ppm (estimate: large cats and hyenas outlast a few weeks of hunger).
pub const STARVE: i64 = 150_000;
/// Share of its need, ‰, below which a carnivore starts to die of hunger.
pub const MAINTAIN: i64 = 700;
/// How much more than its need a hungry carnivore can kill where prey is
/// plenty, ‰ (estimate).
pub const SATIETY: u128 = 1_500;
/// How much more often preferred prey is taken than other prey of the same
/// biomass.
pub const PREFERRED: u128 = 3;
/// Share of the kills that replace deaths a plant eater population has
/// anyway, ‰ (1000: fully compensatory).
pub const COMPENSATORY: i64 = 1_000;
/// A species with no capacity in a block leaves or dies at this rate a
/// month, ppm.
pub const NO_CAPACITY_LOSS: i64 = 300_000;
/// Weight of last month's condition in a carnivore's condition now, ‰.
pub const RESERVE: u32 = 500;
/// Kilograms of large carnivore per 1000 kg of its prey (Carbone &
/// Gittleman 2002: 90 per 10 000).
pub const CARNIVORE_PER_1000: u128 = 9;
/// Prey a carnivore takes, ‰ of its own mass.
pub const PREY_LO: u64 = 250;
pub const PREY_HI: u64 = 4_000;

/// How a species' number is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rule {
    /// Ungulates, elephant, hippo: a share of the land's capacity.
    LargeHerbivore,
    /// Carnivores of 21.5 kg and more: a share of their prey.
    LargeCarnivore,
    /// Counted by water area (the crocodile).
    Water,
    /// Smaller plant eaters.
    SmallHerbivore,
}

/// One species of the table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalSpec {
    pub id: String,
    pub name: String,
    pub rule: Rule,
    pub mass_g: u64,
    /// Largest rate of increase a month, ppm.
    pub r_ppm: u32,
    /// Births a month per animal, ppm.
    pub b_ppm: u32,
    /// Meat a month, g (carnivores).
    pub need_g: u64,
    /// Preferred prey mass, g (carnivores).
    pub prefers_g: Option<[u64; 2]>,
    /// Typical and largest group.
    pub group: [u32; 2],
    /// Cells per side of the blocks it breeds, hunts and moves over.
    pub block: u16,
    /// Movement steps a month.
    pub steps: u16,
    /// Cells where it can live, ascending.
    pub cells: Vec<u32>,
    /// Per cell of `cells`: capacity of the dry months and of the rains,
    /// milli-animals; for large carnivores the fit, ppm (their capacity
    /// follows the prey present).
    pub k_dry: Vec<u32>,
    pub k_wet: Vec<u32>,
    /// Per cell of `cells`: animals at the start, milli-animals.
    pub start: Vec<u32>,
}

/// Everything the populations need from the pack, as integers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaunaTable {
    pub format: String,
    /// Hash of the ground pack the cells were made from.
    pub pack: String,
    /// Patch coordinate of the first cell's corner, on both axes.
    pub first: i32,
    /// Cells per side.
    pub n: u32,
    /// Wetness of each calendar month, ‰: how far the rains' capacity
    /// replaces the dry months'.
    pub wet_permille: [u16; 12],
    /// Hatton et al. 2015 as a table: (g of large plant eaters in a cell,
    /// g of large carnivores the cell holds at most), ascending.
    pub hatton: Vec<(u64, u64)>,
    pub species: Vec<AnimalSpec>,
}

/// Which table a world's animals come from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalsRef {
    /// BLAKE3 of the table, lowercase hex ([`FaunaTable::hash`]).
    pub hash: String,
}

/// The counts of a world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaunaState {
    /// Months brought forward so far.
    pub months: u32,
    /// Animals per cell, per species of the table, aligned with its cells.
    pub n: Vec<Vec<u32>>,
    /// Condition of large carnivores per cell, ‰ of their need eaten (an
    /// empty list for other species).
    pub fed: Vec<Vec<u16>>,
}

/// What a month did, for the record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonthCensus {
    /// Animals killed by large carnivores, by prey species.
    pub killed: Vec<u64>,
}

impl FaunaTable {
    /// BLAKE3 of the table's encoding.
    pub fn hash(&self) -> [u8; 32] {
        let bytes = postcard::to_allocvec(self).expect("a fauna table serializes");
        blake3::derive_key("genesis.fauna-table.v1", &bytes)
    }

    pub fn hash_hex(&self) -> String {
        crate::ground_pack::hex(&self.hash())
    }

    /// Checks that the lists fit together.
    pub fn validate(&self) -> Result<(), String> {
        if self.format != FAUNA_FORMAT {
            return Err(format!("fauna table format {} (expected {FAUNA_FORMAT})", self.format));
        }
        let cells = u64::from(self.n) * u64::from(self.n);
        if self.n == 0 || self.n > 4096 {
            return Err("fauna table: 1 to 4096 cells per side".into());
        }
        if self.wet_permille.iter().any(|w| *w > 1000) {
            return Err("fauna table: wetness above 1000 ‰".into());
        }
        if self.hatton.is_empty() || self.hatton.windows(2).any(|p| p[0].0 >= p[1].0) {
            return Err("fauna table: Hatton's table must be ascending".into());
        }
        for s in &self.species {
            let len = s.cells.len();
            if s.k_dry.len() != len || s.k_wet.len() != len || s.start.len() != len {
                return Err(format!("fauna table: lists of {} differ in length", s.id));
            }
            if s.cells.windows(2).any(|p| p[0] >= p[1]) || s.cells.last().is_some_and(|c| u64::from(*c) >= cells) {
                return Err(format!("fauna table: cells of {} out of order or range", s.id));
            }
            if s.mass_g == 0 || s.block == 0 || u32::from(s.block) > self.n || s.r_ppm > 1_000_000 {
                return Err(format!("fauna table: numbers of {} out of range", s.id));
            }
        }
        Ok(())
    }

    /// The cell holding patch (`x`, `y`), as an index `cy · n + cx`.
    pub fn cell_of(&self, x: i32, y: i32) -> Option<u32> {
        let (cx, cy) = ((x - self.first).div_euclid(CELL_PATCHES), (y - self.first).div_euclid(CELL_PATCHES));
        let n = self.n as i32;
        ((0..n).contains(&cx) && (0..n).contains(&cy)).then(|| (cy * n + cx) as u32)
    }

    /// Most carnivore biomass a cell holds with `prey_g` of plant eaters, g.
    fn hatton(&self, prey_g: u64) -> u64 {
        let t = &self.hatton;
        if prey_g <= t[0].0 {
            return t[0].1.saturating_mul(prey_g) / t[0].0.max(1);
        }
        let i = t.partition_point(|p| p.0 <= prey_g);
        if i >= t.len() {
            let (a, b) = (t[t.len() - 1], t[t.len().saturating_sub(2)]);
            return a.1 + (a.1 - b.1).saturating_mul(prey_g - a.0) / (a.0 - b.0).max(1);
        }
        let (a, b) = (t[i - 1], t[i]);
        a.1 + ((b.1 - a.1) as u128 * u128::from(prey_g - a.0) / u128::from(b.0 - a.0)) as u64
    }
}

impl FaunaState {
    /// The animals at the start: the table's start numbers, rounded.
    pub fn start(table: &FaunaTable, seed: u64, salt: u64) -> FaunaState {
        let mut n = Vec::with_capacity(table.species.len());
        let mut fed = Vec::with_capacity(table.species.len());
        for (s, sp) in table.species.iter().enumerate() {
            let mut r = rng::stream(seed, salt, Subsystem::Fauna, s as u64, 0);
            n.push(sp.start.iter().map(|m| round_milli(i64::from(*m), &mut r)).collect());
            fed.push(if sp.rule == Rule::LargeCarnivore { vec![1000; sp.cells.len()] } else { Vec::new() });
        }
        FaunaState { months: 0, n, fed }
    }

    /// Checks that the counts fit the table.
    pub fn fits(&self, table: &FaunaTable) -> bool {
        self.n.len() == table.species.len()
            && self.fed.len() == table.species.len()
            && table.species.iter().zip(&self.n).zip(&self.fed).all(|((sp, n), fed)| {
                n.len() == sp.cells.len()
                    && fed.len() == if sp.rule == Rule::LargeCarnivore { sp.cells.len() } else { 0 }
            })
    }

    /// Animals of each species in the whole table.
    pub fn totals(&self) -> Vec<u64> {
        self.n.iter().map(|v| v.iter().map(|x| u64::from(*x)).sum()).collect()
    }

    /// Animals of each species in cell `cell`.
    pub fn at(&self, table: &FaunaTable, cell: u32) -> Vec<u32> {
        table.species.iter().zip(&self.n).map(|(sp, n)| sp.cells.binary_search(&cell).map_or(0, |j| n[j])).collect()
    }

    /// BLAKE3 of the counts, for the state hash.
    pub fn digest(&self) -> [u8; 32] {
        let bytes = postcard::to_allocvec(self).expect("fauna state serializes");
        blake3::derive_key("genesis.fauna-state.v1", &bytes)
    }

    /// Brings every population one month forward; `month` is the calendar
    /// month (1..=12) that begins.
    pub fn month(&mut self, table: &FaunaTable, seed: u64, salt: u64, month: u8) -> MonthCensus {
        let tick = u64::from(self.months) + 1;
        let w = i64::from(table.wet_permille[usize::from(month.clamp(1, 12)) - 1]);
        let ns = table.species.len();
        let n = table.n as usize;
        let ncell = n * n;
        let mass: Vec<u64> = table.species.iter().map(|s| s.mass_g).collect();
        let herb: Vec<usize> =
            (0..ns).filter(|k| matches!(table.species[*k].rule, Rule::LargeHerbivore | Rule::SmallHerbivore)).collect();
        // Biomass of large plant eaters per cell, g.
        let mut prey = vec![0u64; ncell];
        for (s, sp) in table.species.iter().enumerate().filter(|(_, s)| s.rule == Rule::LargeHerbivore) {
            for (j, &i) in sp.cells.iter().enumerate() {
                prey[i as usize] += u64::from(self.n[s][j]) * sp.mass_g;
            }
        }
        // Each carnivore's prey of its size per cell, g, and what all of
        // them would be by Carbone & Gittleman, g.
        let mut own_prey: Vec<Vec<u64>> = vec![Vec::new(); ns];
        let mut alone = vec![0u64; ncell];
        for (c, cs) in table.species.iter().enumerate().filter(|(_, s)| s.rule == Rule::LargeCarnivore) {
            let mut v = vec![0u64; ncell];
            for &h in herb.iter().filter(|h| in_window(mass[**h], cs.mass_g)) {
                for (j, &i) in table.species[h].cells.iter().enumerate() {
                    v[i as usize] += u64::from(self.n[h][j]) * mass[h];
                }
            }
            for (j, &i) in cs.cells.iter().enumerate() {
                let fit = month_value(cs.k_dry[j], cs.k_wet[j], w);
                alone[i as usize] +=
                    (CARNIVORE_PER_1000 * u128::from(v[i as usize]) * fit as u128 / 1_000_000_000) as u64;
            }
            own_prey[c] = v;
        }
        let mut lost: Vec<Vec<u32>> = table.species.iter().map(|s| vec![0; s.cells.len()]).collect();
        let mut census = MonthCensus { killed: vec![0; ns] };
        for (c, cs) in table.species.iter().enumerate().filter(|(_, s)| s.rule == Rule::LargeCarnivore) {
            let mut r = rng::stream(seed, salt, Subsystem::Fauna, ns as u64 + c as u64, tick);
            self.hunt(table, c, &herb, &mut lost, &mut census, &mut r, cs);
        }
        for s in 0..ns {
            let sp = &table.species[s];
            // Capacity of each cell this month, milli-animals.
            let cap: Vec<i64> = (0..sp.cells.len())
                .map(|j| {
                    let i = sp.cells[j] as usize;
                    let fit = month_value(sp.k_dry[j], sp.k_wet[j], w);
                    if sp.rule != Rule::LargeCarnivore {
                        return fit;
                    }
                    let own = CARNIVORE_PER_1000 * u128::from(own_prey[s][i]) * fit as u128 / 1_000_000_000;
                    let most = u128::from(table.hatton(prey[i]));
                    let all = u128::from(alone[i]);
                    let own = if all > most && all > 0 { own * most / all } else { own };
                    (own * 1000 / u128::from(sp.mass_g)) as i64
                })
                .collect();
            let mut r = rng::stream(seed, salt, Subsystem::Fauna, 2 * ns as u64 + s as u64, tick);
            self.breed_and_move(table, s, &cap, &lost[s], &mut r);
        }
        self.months += 1;
        census
    }

    /// One carnivore's hunt of the month, block by block.
    #[allow(clippy::too_many_arguments)]
    fn hunt(
        &mut self,
        table: &FaunaTable,
        c: usize,
        herb: &[usize],
        lost: &mut [Vec<u32>],
        census: &mut MonthCensus,
        r: &mut rng::Stream,
        cs: &AnimalSpec,
    ) {
        let n = table.n as usize;
        let bs = usize::from(cs.block);
        let nb = n.div_ceil(bs);
        let block = |i: u32| (i as usize / n / bs) * nb + (i as usize % n) / bs;
        let mut hunters = vec![0u64; nb * nb];
        for (j, &i) in cs.cells.iter().enumerate() {
            hunters[block(i)] += u64::from(self.n[c][j]);
        }
        // Prey per block: per species, its biomass and the cells it stands in.
        let window: Vec<usize> =
            herb.iter().copied().filter(|h| in_window(table.species[*h].mass_g, cs.mass_g)).collect();
        let mut pool: Vec<Vec<(usize, Vec<u32>)>> = vec![Vec::new(); nb * nb];
        for &h in &window {
            for (j, &i) in table.species[h].cells.iter().enumerate() {
                let b = block(i);
                if hunters[b] == 0 || self.n[h][j] == 0 {
                    continue;
                }
                match pool[b].last_mut() {
                    Some((k, js)) if *k == h => js.push(j as u32),
                    _ => pool[b].push((h, vec![j as u32])),
                }
            }
        }
        let weight = |h: usize| match cs.prefers_g {
            Some([lo, hi]) if (lo..=hi).contains(&table.species[h].mass_g) => PREFERRED,
            _ => 1,
        };
        let mut now = vec![1000u32; nb * nb];
        for b in 0..nb * nb {
            if hunters[b] == 0 {
                continue;
            }
            let wanted = u128::from(hunters[b]) * u128::from(cs.need_g);
            let kinds = std::mem::take(&mut pool[b]);
            let bio: Vec<u128> = kinds
                .iter()
                .map(|(h, js)| {
                    js.iter().map(|j| u128::from(self.n[*h][*j as usize])).sum::<u128>()
                        * u128::from(table.species[*h].mass_g)
                })
                .collect();
            let total: u128 = bio.iter().sum();
            let wtotal: u128 = kinds.iter().zip(&bio).map(|((h, _), b)| b * weight(*h)).sum();
            let mut got = 0u128;
            if total > 0 && wanted > 0 {
                // kill = wanted · S · x / (x + H), x = total / (count · mass),
                // H = (S − 1) / 0.009 = 500 / 9 for S = 1.5.
                let half = (SATIETY - 1000) * 1000 / CARNIVORE_PER_1000;
                let x_den = u128::from(hunters[b]) * u128::from(cs.mass_g);
                let kill = (wanted * SATIETY * total / (1000 * total + half * x_den)).min(wanted).min(total);
                for ((h, js), hb) in kinds.iter().zip(&bio) {
                    let hm = u128::from(table.species[*h].mass_g);
                    let want_milli = (kill * hb * weight(*h) * 1000 / (wtotal * hm)) as i64;
                    let present: u64 = js.iter().map(|j| u64::from(self.n[*h][*j as usize])).sum();
                    let k = u64::from(round_milli(want_milli, r)).min(present);
                    let mut left = present;
                    for _ in 0..k {
                        let mut pick = u64::from(rng::below(r, left.min(u64::from(u32::MAX)) as u32));
                        for j in js {
                            let x = &mut self.n[*h][*j as usize];
                            if pick < u64::from(*x) {
                                *x -= 1;
                                lost[*h][*j as usize] += 1;
                                break;
                            }
                            pick -= u64::from(*x);
                        }
                        left -= 1;
                    }
                    census.killed[*h] += k;
                    got += u128::from(k) * hm;
                }
            }
            now[b] = (got * 1000).checked_div(wanted).map_or(1000, |f| f.min(1000) as u32);
        }
        for (j, &i) in cs.cells.iter().enumerate() {
            let f = &mut self.fed[c][j];
            *f = ((u32::from(*f) * RESERVE + now[block(i)] * (1000 - RESERVE)) / 1000) as u16;
        }
    }

    /// Births, deaths and movement of species `s` over its blocks, then the
    /// animals back to cells.
    fn breed_and_move(&mut self, table: &FaunaTable, s: usize, cap: &[i64], lost: &[u32], r: &mut rng::Stream) {
        let sp = &table.species[s];
        let n = table.n as usize;
        let bs = usize::from(sp.block);
        let nb = n.div_ceil(bs);
        let block = |i: u32| (i as usize / n / bs) * nb + (i as usize % n) / bs;
        let carnivore = sp.rule == Rule::LargeCarnivore;
        // Milli-animals, capacity, ‰ × animals fed, milli-animals killed.
        let mut bn = vec![0i64; nb * nb];
        let mut bk = vec![0i64; nb * nb];
        let mut bfed = vec![0i64; nb * nb];
        let mut blost = vec![0i64; nb * nb];
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); nb * nb];
        for (j, &i) in sp.cells.iter().enumerate() {
            let b = block(i);
            let x = i64::from(self.n[s][j]);
            bn[b] += 1000 * x;
            bk[b] += cap[j];
            if carnivore {
                bfed[b] += x * i64::from(self.fed[s][j]);
            }
            blost[b] += 1000 * i64::from(lost[j]);
            members[b].push(j);
        }
        let (rr, bb) = (i128::from(sp.r_ppm), i128::from(sp.b_ppm));
        for b in 0..nb * nb {
            let (nn, k) = (i128::from(bn[b]), i128::from(bk[b]));
            if nn <= 0 {
                continue;
            }
            let dn = if carnivore {
                let fed = i128::from(bfed[b]) * 1000 / nn;
                let growth = if k <= 0 { 0 } else { rr * nn * fed / 1000 * (k - nn) / k / 1_000_000 };
                let short = (i128::from(MAINTAIN) - fed).max(0);
                growth - nn * i128::from(STARVE) / 1_000_000 * short / i128::from(MAINTAIN)
            } else if k <= 0 {
                -nn * i128::from(NO_CAPACITY_LOSS) / 1_000_000
            } else {
                let killed = i128::from(blost[b]);
                let before = nn + killed;
                let hunger = (bb - rr).max(0) * before / 1_000_000 + rr * before / 1_000_000 * before / k;
                rr * nn / 1_000_000 * (k - nn) / k + i128::from(COMPENSATORY) * killed.min(hunger) / 1000
            };
            bn[b] = (nn + dn).max(0) as i64;
        }
        for _ in 0..sp.steps {
            let room = |b: usize, x: i64| (i128::from(bk[b].max(0)) * 1_000_000 / i128::from(x + 1000)) as i64;
            let mut next = bn.clone();
            for b in 0..nb * nb {
                if bn[b] <= 0 {
                    continue;
                }
                let here = room(b, bn[b]);
                let (bx, by) = ((b % nb) as i64, (b / nb) as i64);
                let mut better: [(usize, i64); 8] = [(0, 0); 8];
                let mut nbetter = 0;
                for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (x, y) = (bx + dx, by + dy);
                    if x < 0 || y < 0 || x >= nb as i64 || y >= nb as i64 {
                        continue;
                    }
                    let o = y as usize * nb + x as usize;
                    let there = room(o, bn[o]);
                    if there > here {
                        better[nbetter] = (o, there - here);
                        nbetter += 1;
                    }
                }
                let better = &better[..nbetter];
                let sum: i128 = better.iter().map(|f| i128::from(f.1)).sum();
                if sum <= 0 {
                    continue;
                }
                let best = i128::from(better.iter().map(|f| f.1).max().unwrap_or(0) + here);
                let go = i128::from(bn[b]) * i128::from(SET_OUT) / 1000 * (best - i128::from(here)) / best;
                let mut sent = 0i64;
                for (o, gain) in better {
                    let part = (go * i128::from(*gain) / sum) as i64;
                    next[*o] += part;
                    sent += part;
                }
                next[b] -= sent;
            }
            bn = next;
        }
        // Back to cells by capacity, whole animals by largest remainder.
        for (b, js) in members.iter().enumerate() {
            if js.is_empty() {
                continue;
            }
            let whole = u64::from(round_milli(bn[b], r));
            let weight: Vec<u128> = js.iter().map(|&j| cap[j].max(0) as u128 + 1).collect();
            let total: u128 = weight.iter().sum();
            let mut given = 0u64;
            let mut rest: Vec<(u128, usize)> = Vec::with_capacity(js.len());
            for (x, &j) in js.iter().enumerate() {
                let share = u128::from(whole) * weight[x];
                let f = (share / total) as u64;
                self.n[s][j] = f as u32;
                given += f;
                rest.push((share % total, j));
            }
            rest.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            for (_, j) in rest.into_iter().take((whole - given) as usize) {
                self.n[s][j] += 1;
            }
        }
    }
}

/// The value of a month between the dry months' `dry` and the rains' `wet`.
fn month_value(dry: u32, wet: u32, w: i64) -> i64 {
    i64::from(dry) + (i64::from(wet) - i64::from(dry)) * w / 1000
}

/// Prey of mass `prey` is in the size range of a carnivore of mass `of`.
fn in_window(prey: u64, of: u64) -> bool {
    prey * 1000 >= PREY_LO * of && prey * 1000 <= PREY_HI * of
}

/// Whole animals from milli-animals, the fraction by a draw.
fn round_milli(milli: i64, r: &mut rng::Stream) -> u32 {
    if milli <= 0 {
        return 0;
    }
    let whole = (milli / 1000) as u32;
    whole + u32::from(rng::below(r, 1000) < (milli % 1000) as u32)
}

/// A square of savanna `side` cells wide with a grazer, a small antelope
/// and a lion everywhere, made for pack `pack` (for tests).
#[doc(hidden)]
pub fn test_arena(side: u32, pack: &str) -> FaunaTable {
    let cells: Vec<u32> = (0..side * side).collect();
    let per = |m: u32| vec![m; cells.len()];
    let grazer = AnimalSpec {
        id: "grazer".into(),
        name: "Grazer".into(),
        rule: Rule::LargeHerbivore,
        mass_g: 250_000,
        r_ppm: 16_500,
        b_ppm: 39_000,
        need_g: 0,
        prefers_g: None,
        group: [10, 50],
        block: 4,
        steps: 3,
        cells: cells.clone(),
        k_dry: per(3_000),
        k_wet: per(6_000),
        start: per(3_000),
    };
    let small = AnimalSpec {
        id: "small".into(),
        name: "Small".into(),
        rule: Rule::SmallHerbivore,
        mass_g: 20_000,
        r_ppm: 42_000,
        b_ppm: 84_000,
        group: [1, 3],
        block: 1,
        steps: 2,
        k_dry: per(8_000),
        k_wet: per(8_000),
        start: per(8_000),
        ..grazer.clone()
    };
    let lion = AnimalSpec {
        id: "lion".into(),
        name: "Lion".into(),
        rule: Rule::LargeCarnivore,
        mass_g: 161_500,
        r_ppm: 20_000,
        b_ppm: 57_000,
        need_g: 182_400,
        prefers_g: Some([190_000, 550_000]),
        group: [6, 20],
        block: 8,
        steps: 2,
        k_dry: per(1_000_000),
        k_wet: per(1_000_000),
        start: per(40),
        ..grazer.clone()
    };
    // A stand-in for Hatton's law: 1/60 of the prey, at prey doubling
    // every second point.
    let hatton = (0..=60u32)
        .map(|i| {
            let p = (1u64 << (i / 2)) * if i % 2 == 1 { 1414 } else { 1000 } * 1440;
            (p, p / 60)
        })
        .collect();
    FaunaTable {
        format: FAUNA_FORMAT.into(),
        pack: pack.into(),
        first: 0,
        n: side,
        wet_permille: [0, 0, 300, 1000, 1000, 600, 200, 100, 0, 0, 300, 400],
        hatton,
        species: vec![grazer, small, lion],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arena(side: u32) -> FaunaTable {
        test_arena(side, &"0".repeat(64))
    }

    #[test]
    fn a_run_is_the_same_for_the_same_seed() {
        let t = arena(32);
        t.validate().unwrap();
        let mut a = FaunaState::start(&t, 7, 0);
        let mut b = a.clone();
        for m in 0..24u8 {
            a.month(&t, 7, 0, m % 12 + 1);
            b.month(&t, 7, 0, m % 12 + 1);
        }
        assert_eq!(a, b);
        assert_eq!(a.digest(), b.digest());
        let mut c = FaunaState::start(&t, 8, 0);
        for m in 0..24u8 {
            c.month(&t, 8, 0, m % 12 + 1);
        }
        assert_ne!(a.digest(), c.digest());
    }

    #[test]
    fn populations_last_and_lions_eat() {
        let t = arena(32);
        let mut s = FaunaState::start(&t, 1, 0);
        let start = s.totals();
        let mut killed = 0;
        for m in 0..120u32 {
            killed += s.month(&t, 1, 0, (m % 12) as u8 + 1).killed.iter().sum::<u64>();
        }
        let end = s.totals();
        for (a, b) in start.iter().zip(&end) {
            assert!(*b > 0 && *b < 4 * a.max(&1), "start {start:?} end {end:?}");
        }
        assert!(killed > 0);
        assert!(s.fits(&t));
        assert_eq!(s.months, 120);
    }

    #[test]
    fn hatton_table_interpolates() {
        let t = arena(4);
        let p = t.hatton[40];
        assert_eq!(t.hatton(p.0), p.1);
        let mid = t.hatton((t.hatton[40].0 + t.hatton[41].0) / 2);
        assert!(mid > t.hatton[40].1 && mid < t.hatton[41].1);
    }

    #[test]
    fn cells_of_patches() {
        let mut t = arena(4);
        t.first = -32;
        assert_eq!(t.cell_of(-32, -32), Some(0));
        assert_eq!(t.cell_of(-17, -32), Some(0));
        assert_eq!(t.cell_of(-16, -32), Some(1));
        assert_eq!(t.cell_of(31, 31), Some(15));
        assert_eq!(t.cell_of(32, 0), None);
    }
}
