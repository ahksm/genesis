//! Life cycle numbers of an audit run (part 3): births, deaths by age,
//! mothers, kinship of mates, heredity and care.

use genesis_core::{DeathCause, Event, EventKind, GeneEffect, Sex, TICKS_PER_YEAR, Tick, World};
use std::collections::{BTreeMap, BTreeSet};

/// Genes whose heredity is checked, in report order.
pub const HEREDITY: [GeneEffect; 2] = [GeneEffect::Size, GeneEffect::Metabolism];

/// One agent of the run: a founder or a child born in it.
#[derive(Clone, Debug)]
pub struct Person {
    /// Tick of birth; before 0 for founders (their age at the start).
    pub born: i64,
    pub sex: Sex,
    pub mother: Option<u64>,
    pub father: Option<u64>,
    pub generation: u32,
    pub founder: bool,
    pub died: Option<(Tick, DeathCause)>,
    /// Phenotypes of [`HEREDITY`] (`None` when the catalog lacks a gene).
    pub traits: [Option<u16>; 2],
}

impl Person {
    fn age_at(&self, t: Tick) -> i64 {
        t as i64 - self.born
    }

    fn alive_at(&self, t: Tick) -> bool {
        self.died.is_none_or(|(d, _)| d > t)
    }

    /// Survived to `years` (alive at that age).
    fn reached(&self, years: u64) -> bool {
        let at = self.born + (years * TICKS_PER_YEAR) as i64;
        self.died.is_none_or(|(d, _)| d as i64 >= at)
    }
}

#[derive(Clone, Debug, Default)]
pub struct LifeTrack {
    pub people: BTreeMap<u64, Person>,
    /// Children born, in order.
    pub births: Vec<u64>,
    /// Deliveries: (mother, tick, first child, twins).
    pub deliveries: Vec<(u64, Tick, u64, bool)>,
    pub conceptions: u32,
    pub miscarriages: u32,
    pub maternal_deaths: u32,
    pub matings: u32,
    /// Matings of a parent with its own child.
    pub parent_child: u32,
    /// Matings of children of one mother while an unrelated adult of the
    /// opposite sex was alive (for either of them).
    pub siblings: u32,
    /// The same for children of one father by different mothers.
    pub half_siblings: u32,
    /// Matings of two agents born in the world, and those of them between
    /// children of one mother or one father.
    pub world_born: u32,
    pub world_born_siblings: u32,
    /// Adults (16 and older) by [`ADULT_CLASSES`]: days lived, deaths, and
    /// deaths of starvation.
    pub adult_days: [u64; 3],
    pub adult_deaths: [u32; 3],
    pub adult_starved: [u32; 3],
    /// Adult women alive at the end of each year.
    pub women: Vec<u32>,
    /// Children who reached their first birthday, and those of them who
    /// died before 15 while their mother was alive.
    pub past_infancy: u32,
    pub left_alive_mother: u32,
    lactating: BTreeSet<u64>,
    /// Highest generation of a child born.
    pub max_generation: u32,
    /// Phenotype spread of the founders and of the living at the end.
    pub founder_sd: [f64; 2],
    pub end_sd: [f64; 2],
    genes: [Option<usize>; 2],
    pub end: Tick,
}

/// Classes of adults in the mortality lines: women with milk, other
/// women, men.
pub const ADULT_CLASSES: [&str; 3] = ["кормящие женщины", "остальные женщины", "мужчины"];

const ADULT: i64 = (16 * TICKS_PER_YEAR) as i64;

fn sd(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return 0.0;
    }
    let m = v.iter().sum::<f64>() / v.len() as f64;
    (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64).sqrt()
}

impl LifeTrack {
    /// The founders of a world that has not run yet.
    pub fn new(world: &World) -> Self {
        let life = &world.config().catalog.life;
        let genes = HEREDITY.map(|e| life.gene(e));
        let mut track = Self { genes, ..Self::default() };
        let ids: Vec<u64> = world.state().life.ids().map(|i| i.0).collect();
        for id in ids {
            track.add(world, id, 0, true);
        }
        track.founder_sd = track.spread(|p| p.founder);
        track
    }

    fn add(&mut self, world: &World, id: u64, t: Tick, founder: bool) {
        let Some(l) = world.state().life.get(genesis_core::EntityId(id)) else { return };
        let traits = self.genes.map(|g| g.map(|i| l.genome.phenotype(i)));
        self.people.insert(
            id,
            Person {
                born: t as i64 - l.age(t) as i64,
                sex: l.sex,
                mother: l.mother.map(|m| m.0),
                father: l.father.map(|f| f.0),
                generation: l.generation,
                founder,
                died: None,
                traits,
            },
        );
    }

    fn spread(&self, keep: impl Fn(&Person) -> bool) -> [f64; 2] {
        [0, 1].map(|g| {
            let v: Vec<f64> =
                self.people.values().filter(|p| keep(p)).filter_map(|p| p.traits[g]).map(f64::from).collect();
            sd(&v)
        })
    }

    fn related(&self, a: u64, b: u64) -> bool {
        let (Some(pa), Some(pb)) = (self.people.get(&a), self.people.get(&b)) else { return false };
        pa.mother == Some(b)
            || pa.father == Some(b)
            || pb.mother == Some(a)
            || pb.father == Some(a)
            || (pa.mother.is_some() && pa.mother == pb.mother)
            || (pa.father.is_some() && pa.father == pb.father)
    }

    /// An adult of the other sex alive at `t`, unrelated to `id`, other than `not`.
    fn alternative(&self, id: u64, not: u64, t: Tick) -> bool {
        let Some(me) = self.people.get(&id) else { return false };
        self.people.iter().any(|(o, p)| {
            *o != id
                && *o != not
                && p.sex != me.sex
                && p.alive_at(t)
                && p.born <= t as i64
                && p.age_at(t) >= ADULT
                && !self.related(id, *o)
        })
    }

    /// Events of a tick (after the world stepped).
    pub fn tick(&mut self, world: &World, t: Tick, events: &[Event]) {
        self.end = t + 1;
        for e in events {
            let Some(a) = e.agent.map(|a| a.0) else { continue };
            match e.kind {
                EventKind::Born { mother, twin, .. } => {
                    self.add(world, a, t, false);
                    self.births.push(a);
                    if let Some(p) = self.people.get(&a) {
                        self.max_generation = self.max_generation.max(p.generation);
                    }
                    if !self.deliveries.iter().rev().take(2).any(|d| d.0 == mother.0 && d.1 == t) {
                        self.deliveries.push((mother.0, t, a, twin));
                    }
                }
                EventKind::Conceived { .. } => self.conceptions += 1,
                EventKind::Miscarried => self.miscarriages += 1,
                EventKind::Died { cause, .. } => {
                    if let Some(p) = self.people.get_mut(&a) {
                        p.died = Some((t, cause));
                    }
                    if cause == DeathCause::Childbirth {
                        self.maternal_deaths += 1;
                    }
                    if let Some(p) = self.people.get(&a) {
                        let age = p.age_at(t);
                        if age >= ADULT {
                            let class = self.adult_class(a, p.sex);
                            self.adult_deaths[class] += 1;
                            self.adult_starved[class] += u32::from(cause == DeathCause::Starvation);
                        }
                        let child = (TICKS_PER_YEAR as i64..15 * TICKS_PER_YEAR as i64).contains(&age);
                        let mother = p.mother.and_then(|m| self.people.get(&m));
                        if child && !p.founder && mother.is_some_and(|m| m.alive_at(t)) {
                            self.left_alive_mother += 1;
                        }
                    }
                }
                EventKind::Mated { partner } => {
                    // Both partners get the event: counted once, on the woman.
                    if self.people.get(&a).is_none_or(|p| p.sex != Sex::Female) {
                        continue;
                    }
                    let m = partner.0;
                    self.matings += 1;
                    let (pa, pm) = (self.people.get(&a), self.people.get(&m));
                    if pa.is_some_and(|p| p.father == Some(m)) || pm.is_some_and(|p| p.mother == Some(a)) {
                        self.parent_child += 1;
                    }
                    let siblings = pa.zip(pm).is_some_and(|(x, y)| x.mother.is_some() && x.mother == y.mother);
                    let half = !siblings && pa.zip(pm).is_some_and(|(x, y)| x.father.is_some() && x.father == y.father);
                    if (siblings || half) && (self.alternative(a, m, t) || self.alternative(m, a, t)) {
                        if siblings {
                            self.siblings += 1;
                        } else {
                            self.half_siblings += 1;
                        }
                    }
                    if pa.zip(pm).is_some_and(|(x, y)| !x.founder && !y.founder) {
                        self.world_born += 1;
                        self.world_born_siblings += u32::from(siblings || half);
                    }
                }
                _ => {}
            }
        }
        // Who has milk now: the class of a woman who dies in a later tick.
        self.lactating =
            world.state().reproduction.iter().filter(|(_, r)| r.is_lactating()).map(|(id, _)| id.0).collect();
        if (t + 1).is_multiple_of(genesis_core::TICKS_PER_DAY) {
            let now = t + 1;
            let mut days = [0u64; 3];
            for (id, p) in &self.people {
                if p.alive_at(now) && p.age_at(now) >= ADULT {
                    days[self.adult_class(*id, p.sex)] += 1;
                }
            }
            for (a, d) in self.adult_days.iter_mut().zip(days) {
                *a += d;
            }
            if now.is_multiple_of(TICKS_PER_YEAR) {
                let women = self
                    .people
                    .values()
                    .filter(|p| p.sex == Sex::Female && p.alive_at(now) && p.age_at(now) >= ADULT)
                    .count();
                self.women.push(women as u32);
            }
        }
    }

    /// Index in [`ADULT_CLASSES`].
    fn adult_class(&self, id: u64, sex: Sex) -> usize {
        match sex {
            Sex::Female if self.lactating.contains(&id) => 0,
            Sex::Female => 1,
            Sex::Male => 2,
        }
    }

    /// Years that ended with no adult woman alive.
    pub fn years_without_women(&self) -> u32 {
        self.women.iter().filter(|n| **n == 0).count() as u32
    }

    /// Runs of more than `limit` year-ends in a row with no adult woman:
    /// (first such year, 1-based; length; a woman who died in that first
    /// year died of starvation).
    pub fn women_gaps(&self, limit: usize) -> Vec<(usize, usize, bool)> {
        let mut gaps = Vec::new();
        let mut i = 0;
        while i < self.women.len() {
            if self.women[i] != 0 {
                i += 1;
                continue;
            }
            let start = i;
            while i < self.women.len() && self.women[i] == 0 {
                i += 1;
            }
            if i - start > limit {
                let (from, to) = (start as u64 * TICKS_PER_YEAR, (start as u64 + 1) * TICKS_PER_YEAR);
                let starved = self.people.values().any(|p| {
                    p.sex == Sex::Female
                        && matches!(p.died, Some((d, DeathCause::Starvation)) if d > from && d <= to && p.age_at(d) >= ADULT)
                });
                gaps.push((start + 1, i - start, starved));
            }
        }
        gaps
    }

    /// At the end of the run: the spread of the living.
    pub fn finish(&mut self) {
        let end = self.end;
        self.end_sd = self.spread(|p| p.alive_at(end) && p.born <= end as i64);
        self.past_infancy = self.born_before(1).filter(|p| p.reached(1)).count() as u32;
    }

    /// Second twins born at least a year before the end, and those of
    /// them who lived to one year.
    pub fn second_twins(&self) -> (u32, u32) {
        let limit = self.end as i64 - TICKS_PER_YEAR as i64;
        let (mut n, mut lived) = (0, 0);
        for pair in self.births.windows(2) {
            let (Some(a), Some(b)) = (self.people.get(&pair[0]), self.people.get(&pair[1])) else { continue };
            if a.born == b.born && a.mother == b.mother && b.born <= limit {
                n += 1;
                lived += u32::from(b.reached(1));
            }
        }
        (n, lived)
    }

    /// Children born at least `years` before the end.
    fn born_before(&self, years: u64) -> impl Iterator<Item = &Person> {
        let limit = self.end as i64 - (years * TICKS_PER_YEAR) as i64;
        self.births.iter().filter_map(|c| self.people.get(c)).filter(move |p| p.born <= limit)
    }

    /// Children of age `years` or more by the end, and those who died before it.
    pub fn died_before(&self, years: u64) -> (u32, u32) {
        let (mut n, mut died) = (0, 0);
        for p in self.born_before(years) {
            n += 1;
            died += u32::from(!p.reached(years));
        }
        (n, died)
    }

    pub fn males(&self) -> u32 {
        self.births.iter().filter(|c| self.people.get(c).is_some_and(|p| p.sex == Sex::Male)).count() as u32
    }

    pub fn twin_deliveries(&self) -> u32 {
        self.deliveries.iter().filter(|d| d.3).count() as u32
    }

    /// Third generation (grandchildren of founders) or later.
    pub fn third_generation(&self) -> bool {
        self.max_generation >= 2
    }

    /// Years between births of a mother whose previous child lived to 2:
    /// (sum, count).
    pub fn intervals(&self) -> (f64, u32) {
        let mut by: BTreeMap<u64, Vec<(Tick, u64)>> = BTreeMap::new();
        for d in &self.deliveries {
            by.entry(d.0).or_default().push((d.1, d.2));
        }
        let (mut sum, mut n) = (0.0, 0);
        for list in by.values() {
            for w in list.windows(2) {
                if self.people.get(&w[0].1).is_some_and(|c| c.reached(2)) {
                    sum += (w[1].0 - w[0].0) as f64 / TICKS_PER_YEAR as f64;
                    n += 1;
                }
            }
        }
        (sum, n)
    }

    /// Mothers' ages at their first delivery, years: (sum, count).
    pub fn first_birth_ages(&self) -> (f64, u32) {
        let mut seen = std::collections::BTreeSet::new();
        let (mut sum, mut n) = (0.0, 0);
        for d in &self.deliveries {
            if seen.insert(d.0)
                && let Some(m) = self.people.get(&d.0)
            {
                sum += m.age_at(d.1) as f64 / TICKS_PER_YEAR as f64;
                n += 1;
            }
        }
        (sum, n)
    }

    /// Slope of the child's phenotype on the mid-parent one, as sums for
    /// pooling seeds: (n, Σx, Σy, Σxx, Σxy).
    pub fn heredity(&self, g: usize) -> [f64; 5] {
        let mut s = [0.0; 5];
        for c in self.births.iter().filter_map(|c| self.people.get(c)) {
            let parent = |p: Option<u64>| p.and_then(|p| self.people.get(&p)).and_then(|p| p.traits[g]);
            let (Some(m), Some(f), Some(y)) = (parent(c.mother), parent(c.father), c.traits[g]) else { continue };
            let x = (f64::from(m) + f64::from(f)) / 2.0;
            let y = f64::from(y);
            s[0] += 1.0;
            s[1] += x;
            s[2] += y;
            s[3] += x * x;
            s[4] += x * y;
        }
        s
    }

    /// First-year survival of infants whose mother was alive at their
    /// first birthday, and of those whose mother died before it:
    /// [(born, survived); 2].
    pub fn care(&self) -> [(u32, u32); 2] {
        let mut out = [(0, 0); 2];
        for c in self.born_before(1) {
            let first = (c.born + TICKS_PER_YEAR as i64).max(0) as Tick;
            let Some(m) = c.mother.and_then(|m| self.people.get(&m)) else { continue };
            let i = usize::from(!m.alive_at(first));
            out[i].0 += 1;
            out[i].1 += u32::from(c.reached(1));
        }
        out
    }

    /// Founders alive at tick `t`.
    pub fn founders_alive(&self, t: Tick) -> u32 {
        self.people.values().filter(|p| p.founder && p.alive_at(t)).count() as u32
    }
}

/// Slope of pooled regression sums ([`LifeTrack::heredity`]).
pub fn slope(s: [f64; 5]) -> Option<f64> {
    let [n, sx, sy, sxx, sxy] = s;
    if n < 3.0 {
        return None;
    }
    let var = sxx - sx * sx / n;
    if var <= 0.0 { None } else { Some((sxy - sx * sy / n) / var) }
}
