//! Health numbers of an audit run (part 2): diseases and how they were
//! caught, contagion chains, time ill, ages at death, and how agents eat
//! and drink after an illness from food or water (taste aversion).

use genesis_core::{DeathCause, Event, EventKind, NO_SPECIES, Pos, Stage, TICKS_PER_DAY, Tick, Transmission, World};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Window before an illness from food or water and after its onset.
pub const WINDOW: Tick = 60 * TICKS_PER_DAY;

/// Ways a disease is caught, in report order.
pub const WAYS: [&str; 6] = ["контакт", "вода", "еда", "рана", "сам", "оператор"];

fn way(v: Transmission) -> usize {
    match v {
        Transmission::Contact => 0,
        Transmission::Water => 1,
        Transmission::Food { .. } => 2,
        Transmission::Wound => 3,
        Transmission::Environment => 4,
        Transmission::Operator => 5,
    }
}

/// A drink this close to the place of a bad drink counts as the same place.
const SAME_PLACE: i32 = 2;

fn near(a: Pos, b: Pos) -> bool {
    (a.x - b.x).abs().max((a.y - b.y).abs()) <= SAME_PLACE
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Avoided {
    Species(u16),
    Place(Pos),
}

/// Eating of the species (or drinking at the place) of one illness from
/// food (or water), in the window before the infection (its tick
/// included) and in the window after the onset.
#[derive(Clone, Debug)]
pub struct Aversion {
    pub agent: u64,
    pub what: Avoided,
    infected: u64,
    pub onset: Option<Tick>,
    /// Units of the species eaten by the agent, or its drinks at the place.
    pub before: u64,
    pub after: u64,
    /// Ticks the agent was alive in each window.
    pub before_ticks: u64,
    pub after_ticks: u64,
    /// Food: units of the species eaten by the other agents and their
    /// agent-ticks. Water: all drinks of the agent (ticks unused).
    pub others_before: u64,
    pub others_after: u64,
    pub others_before_ticks: u64,
    pub others_after_ticks: u64,
}

/// Rates of an aversion measure over all illnesses of one kind.
#[derive(Clone, Copy, Debug, Default)]
pub struct AversionSummary {
    /// Illnesses with an onset (the after window started).
    pub cases: usize,
    /// The agent's own rate, per day: before and after.
    pub before: f64,
    pub after: f64,
    /// Food: other agents' rate of the same species per agent-day.
    /// Water: share of the agent's drinks taken at the place, %.
    pub others_before: f64,
    pub others_after: f64,
}

impl AversionSummary {
    /// How much less the agent eats (or drinks there) after, %.
    pub fn drop(&self) -> Option<f64> {
        (self.before > 0.0).then(|| 100.0 * (1.0 - self.after / self.before))
    }
}

pub struct HealthTrack {
    /// Infections by disease and way.
    pub infections: Vec<[u32; 6]>,
    pub fell_ill: Vec<u32>,
    pub recovered: Vec<u32>,
    pub first: Vec<Option<Tick>>,
    /// Longest contagion chain by disease, agents (a first case is 1).
    pub longest: Vec<u32>,
    /// Infections at chain depth 3 or more, by disease.
    pub deep: Vec<u32>,
    /// Agent-ticks ill with symptoms, by disease and with any.
    pub sick_by: Vec<u64>,
    pub sick_ticks: u64,
    pub wounded_ticks: u64,
    pub agent_ticks: u64,
    pub injuries: u32,
    /// Age at death, ticks, by cause, in order of death.
    pub ages: Vec<(DeathCause, u64)>,
    /// The disease of each `FellIll` event, for the cause of a death.
    pub fell: BTreeMap<u64, u16>,
    pub aversions: Vec<Aversion>,
    depth: BTreeMap<u64, u32>,
    bites: BTreeMap<u64, VecDeque<(Tick, u16, u16)>>,
    drinks: BTreeMap<u64, VecDeque<(Tick, Pos)>>,
}

impl HealthTrack {
    pub fn new(diseases: usize) -> Self {
        Self {
            infections: vec![[0; 6]; diseases],
            fell_ill: vec![0; diseases],
            recovered: vec![0; diseases],
            first: vec![None; diseases],
            longest: vec![0; diseases],
            deep: vec![0; diseases],
            sick_by: vec![0; diseases],
            sick_ticks: 0,
            wounded_ticks: 0,
            agent_ticks: 0,
            injuries: 0,
            ages: Vec::new(),
            fell: BTreeMap::new(),
            aversions: Vec::new(),
            depth: BTreeMap::new(),
            bites: BTreeMap::new(),
            drinks: BTreeMap::new(),
        }
    }

    /// One tick: `before` are the positions before the step, `events` what
    /// the step emitted.
    pub fn tick(&mut self, world: &World, tick: Tick, before: &BTreeMap<u64, Pos>, events: &[Event]) {
        let t = world.terrain();
        let state = world.state();
        let alive: BTreeSet<u64> = state.body.ids().map(|i| i.0).collect();
        // Eating and drinking of this tick (an agent eats where it stands).
        let mut bites_now = Vec::new();
        let mut drinks_now = Vec::new();
        for e in events {
            let Some(p) = e.agent.and_then(|a| before.get(&a.0)) else { continue };
            let a = e.agent.map_or(0, |a| a.0);
            match e.kind {
                EventKind::Ate { units } => {
                    let s = t.species_at(t.idx(p.x, p.y));
                    if s != NO_SPECIES {
                        bites_now.push((a, s, units));
                    }
                }
                EventKind::Drank => drinks_now.push((a, *p)),
                _ => {}
            }
        }
        for &(a, s, u) in &bites_now {
            self.bites.entry(a).or_default().push_back((tick, s, u));
        }
        for &(a, p) in &drinks_now {
            self.drinks.entry(a).or_default().push_back((tick, p));
        }
        for av in self.aversions.iter_mut().filter(|v| v.onset.is_some_and(|o| tick > o && tick <= o + WINDOW)) {
            let me = alive.contains(&av.agent);
            av.after_ticks += u64::from(me);
            match av.what {
                Avoided::Species(s) => {
                    av.others_after_ticks += alive.len() as u64 - u64::from(me);
                    for &(a, _, u) in bites_now.iter().filter(|b| b.1 == s) {
                        if a == av.agent {
                            av.after += u64::from(u);
                        } else {
                            av.others_after += u64::from(u);
                        }
                    }
                }
                Avoided::Place(p) => {
                    for &(_, q) in drinks_now.iter().filter(|d| d.0 == av.agent) {
                        av.others_after += 1;
                        av.after += u64::from(near(p, q));
                    }
                }
            }
        }
        for e in events {
            let agent = e.agent.map(|a| a.0);
            match (&e.kind, agent) {
                (&EventKind::Infected { disease, via }, Some(a)) => {
                    let d = usize::from(disease);
                    self.infections[d][way(via)] += 1;
                    self.first[d].get_or_insert(tick);
                    let depth = match (via, e.cause) {
                        (Transmission::Contact, Some(c)) => self.depth.get(&c.0).map_or(1, |x| x + 1),
                        _ => 1,
                    };
                    self.depth.insert(e.id.0, depth);
                    self.longest[d] = self.longest[d].max(depth);
                    self.deep[d] += u32::from(depth >= 3);
                    match via {
                        Transmission::Food { species } => {
                            let av = self.food_before(a, species, e.id.0, tick, alive.len());
                            self.aversions.push(av);
                        }
                        Transmission::Water => {
                            if let Some(p) = before.get(&a) {
                                let av = self.water_before(a, *p, e.id.0, tick);
                                self.aversions.push(av);
                            }
                        }
                        _ => {}
                    }
                }
                (&EventKind::FellIll { disease, .. }, Some(_)) => {
                    self.fell_ill[usize::from(disease)] += 1;
                    self.fell.insert(e.id.0, disease);
                    if let Some(c) = e.cause
                        && let Some(av) = self.aversions.iter_mut().rev().find(|v| v.infected == c.0)
                    {
                        av.onset = Some(tick);
                    }
                }
                (&EventKind::Recovered { disease }, _) => self.recovered[usize::from(disease)] += 1,
                (EventKind::Injured { .. }, _) => self.injuries += 1,
                (&EventKind::Died { cause, age_ticks }, _) => self.ages.push((cause, age_ticks)),
                _ => {}
            }
        }
        for (_, h) in state.health.iter() {
            self.agent_ticks += 1;
            let mut any = false;
            for i in &h.illnesses {
                if let Stage::Sick { .. } = i.stage {
                    self.sick_by[usize::from(i.disease)] += 1;
                    any = true;
                }
            }
            self.sick_ticks += u64::from(any);
            self.wounded_ticks += u64::from(h.injury.is_some());
        }
        if tick.is_multiple_of(TICKS_PER_DAY) {
            let from = tick.saturating_sub(WINDOW);
            for q in self.bites.values_mut() {
                while q.front().is_some_and(|b| b.0 < from) {
                    q.pop_front();
                }
            }
            for q in self.drinks.values_mut() {
                while q.front().is_some_and(|b| b.0 < from) {
                    q.pop_front();
                }
            }
            self.bites.retain(|_, q| !q.is_empty());
            self.drinks.retain(|_, q| !q.is_empty());
        }
    }

    fn food_before(&self, agent: u64, species: u16, infected: u64, tick: Tick, alive: usize) -> Aversion {
        let from = tick.saturating_sub(WINDOW);
        let span = tick - from + 1;
        let (mut own, mut others) = (0, 0);
        for (a, q) in &self.bites {
            for &(_, _, u) in q.iter().filter(|b| b.0 >= from && b.1 == species) {
                if *a == agent {
                    own += u64::from(u);
                } else {
                    others += u64::from(u);
                }
            }
        }
        Aversion {
            agent,
            what: Avoided::Species(species),
            infected,
            onset: None,
            before: own,
            after: 0,
            before_ticks: span,
            after_ticks: 0,
            others_before: others,
            others_after: 0,
            others_before_ticks: span * alive.saturating_sub(1) as u64,
            others_after_ticks: 0,
        }
    }

    fn water_before(&self, agent: u64, place: Pos, infected: u64, tick: Tick) -> Aversion {
        let from = tick.saturating_sub(WINDOW);
        let (mut there, mut all) = (0, 0);
        for &(_, q) in self.drinks.get(&agent).into_iter().flatten().filter(|d| d.0 >= from) {
            all += 1;
            there += u64::from(near(place, q));
        }
        Aversion {
            agent,
            what: Avoided::Place(place),
            infected,
            onset: None,
            before: there,
            after: 0,
            before_ticks: tick - from + 1,
            after_ticks: 0,
            others_before: all,
            others_after: 0,
            others_before_ticks: 0,
            others_after_ticks: 0,
        }
    }

    /// Food aversion (`water` false) or bad water (`water` true), over the
    /// illnesses whose after window began.
    pub fn aversion(&self, water: bool) -> AversionSummary {
        let list: Vec<&Aversion> = self
            .aversions
            .iter()
            .filter(|v| matches!(v.what, Avoided::Place(_)) == water && v.onset.is_some() && v.after_ticks > 0)
            .collect();
        let sum = |f: fn(&Aversion) -> u64| list.iter().map(|v| f(v)).sum::<u64>() as f64;
        let per_day = |n: f64, ticks: f64| if ticks > 0.0 { n * TICKS_PER_DAY as f64 / ticks } else { 0.0 };
        let share = |n: f64, of: f64| if of > 0.0 { 100.0 * n / of } else { 0.0 };
        let (before, after) = (sum(|v| v.before), sum(|v| v.after));
        let (bt, at) = (sum(|v| v.before_ticks), sum(|v| v.after_ticks));
        let (ob, oa) = (sum(|v| v.others_before), sum(|v| v.others_after));
        AversionSummary {
            cases: list.len(),
            before: per_day(before, bt),
            after: per_day(after, at),
            others_before: if water { share(before, ob) } else { per_day(ob, sum(|v| v.others_before_ticks)) },
            others_after: if water { share(after, oa) } else { per_day(oa, sum(|v| v.others_after_ticks)) },
        }
    }

    /// Longest contagion chain of the run, agents.
    pub fn longest_chain(&self) -> u32 {
        self.longest.iter().copied().max().unwrap_or(0)
    }

    /// Share of agent time ill with symptoms, %.
    pub fn sick_share(&self) -> f64 {
        if self.agent_ticks == 0 { 0.0 } else { 100.0 * self.sick_ticks as f64 / self.agent_ticks as f64 }
    }

    /// Median age at death in years, of all deaths or of one cause.
    pub fn median_age(&self, cause: Option<DeathCause>) -> Option<f64> {
        let mut ages: Vec<u64> =
            self.ages.iter().filter(|(c, _)| cause.is_none_or(|x| x == *c)).map(|(_, a)| *a).collect();
        if ages.is_empty() {
            return None;
        }
        ages.sort_unstable();
        let n = ages.len();
        let mid = if n % 2 == 1 { ages[n / 2] as f64 } else { (ages[n / 2 - 1] + ages[n / 2]) as f64 / 2.0 };
        Some(mid / genesis_core::TICKS_PER_YEAR as f64)
    }
}
