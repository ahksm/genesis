//! Diagnostic rows beside item 8.1-6: the meals of a species within 60
//! days after the eater's poisoning by it — who ate, in what state, from
//! whose hand, and what the brain held against the species just before the
//! bite. The rows have no targets: they turn a guess into a table.
//!
//! What the audit sees of the brain: the species an agent avoids now, with
//! its count of meals and nauseas (`MemorySummary::aversions`), and the
//! foods it has tasted. It does not see the count of a species that is not
//! avoided, nor the `lame` flag: those are mirrored here from the world by
//! the brain's own rules (the numbers below copy `genesis-brain/src/v0.rs`).
//!
//! The species of a bite is the true one. For a bite given by a carer it
//! is the plant under the carer (`Reproduction::fed`), while the measure of
//! 8.1-6 reads the patch under the eater: the difference is printed.

use super::health::WINDOW;
use super::{change, dec};
use genesis_brain::{FoodAversion, MemorySummary};
use genesis_core::{
    Action, Activity, EntityId, Event, EventKind, NO_SPECIES, Observation, Pos, TICKS_PER_DAY, TICKS_PER_HOUR,
    TICKS_PER_YEAR, Tick, Transmission, World,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;

/// The brain's numbers: bites further apart than this start a new meal;
/// nausea blames the foods of the hours before; a species is avoided when
/// this share of its meals (‰) ended in nausea; a hunger that lifts every
/// aversion; the hunger below which a wound in pain keeps the agent in.
const MEAL_GAP: Tick = 60;
const FOOD_BLAME: Tick = 12 * 60;
const AVERSE_RISK: u32 = 250;
const HUNGER_DESPERATE: u32 = 900_000;
const HUNGER_ILL_EXPLORE: u32 = 500_000;
const PAIN_SPARE: u16 = 1;
/// The hunger bands of the table.
const HUNGER_BANDS: [u32; 3] = [650_000, 850_000, HUNGER_DESPERATE];
/// No own step for this long: the eater lies where it is.
const STILL: Tick = TICKS_PER_HOUR;
/// Another food «beside» and «within reach» of the one who chose the bite.
const NEAR: i32 = 2;
const REACH: i32 = 10;
/// Eaters listed by name.
const TOP: usize = 5;

/// The audit's copy of what the brain counts for one agent and species.
#[derive(Clone, Copy, Debug, Default)]
struct Mirror {
    /// By the bites the world gave: meals, the last bite, nauseas blamed.
    meals: u32,
    last_bite: Tick,
    sick: u32,
    /// The same as the brain counts it: a meal begins when the agent
    /// decides to eat, whether the world gives it the bite or not (a child
    /// in arms gets none while its carrier is hungry; digging can fail).
    d_meals: u32,
    d_last: Tick,
    d_sick: u32,
    /// Ticks it decided to eat the species, those that gave no bite, and
    /// those of them in a carrier's arms.
    decided: u64,
    refused: u64,
    refused_arms: u64,
}

fn share_averse(sick: u32, meals: u32) -> bool {
    sick > 0 && sick * 1000 >= AVERSE_RISK * meals.max(1)
}

impl Mirror {
    fn averse(&self) -> bool {
        share_averse(self.sick, self.meals)
    }

    fn decided_averse(&self) -> bool {
        share_averse(self.d_sick, self.d_meals)
    }

    fn decide(&mut self, tick: Tick) {
        self.d_meals += u32::from(self.d_meals == 0 || tick.saturating_sub(self.d_last) > MEAL_GAP);
        self.d_last = tick;
    }
}

/// One poisoning by food, with the eating of the true species around it.
#[derive(Clone, Debug)]
struct Case {
    agent: EntityId,
    species: u16,
    infected: u64,
    onset: Option<Tick>,
    before: u64,
    before_ticks: u64,
    after: u64,
    after_fed: u64,
    after_ticks: u64,
    /// The brain listed the species as avoided at some time since.
    formed: bool,
}

impl Case {
    fn open(&self, agent: EntityId, species: u16, tick: Tick) -> bool {
        self.agent == agent && self.species == species && self.onset.is_some_and(|o| tick > o && tick <= o + WINDOW)
    }
}

/// What the brain held against the species just before a bite of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// Avoided, and hunger at the level that lifts every aversion.
    Desperate,
    /// Avoided by the eater, given by another's hand.
    Given,
    /// Avoided, hunger below that level, taken by itself.
    Own,
    /// Not avoided: no aversion arose after the poisoning.
    Never,
    /// Not avoided: an aversion arose and was gone by the bite.
    Lost,
}

fn held(listed: bool, formed: bool, fed: bool, hunger: u32) -> Held {
    match (listed, fed) {
        (true, true) => Held::Given,
        (true, false) if hunger >= HUNGER_DESPERATE => Held::Desperate,
        (true, false) => Held::Own,
        (false, _) if formed => Held::Lost,
        (false, _) => Held::Never,
    }
}

#[derive(Clone, Debug, Default)]
struct Eater {
    units: u64,
    meals: u32,
    fed: u64,
    wound: u64,
    desperate: u64,
    age: u64,
}

/// One bite of this tick.
struct Bite {
    eater: EntityId,
    /// Where the eater stood, and the one who gave the bite.
    at: Pos,
    fed_by: Option<EntityId>,
    species: u16,
    /// The species the measure of 8.1-6 reads: the patch under the eater.
    measured: u16,
    units: u64,
}

#[derive(Clone, Debug, Default)]
pub struct MealTrack {
    cases: Vec<Case>,
    tracked: BTreeSet<EntityId>,
    mirror: BTreeMap<(EntityId, u16), Mirror>,
    nausea: BTreeMap<EntityId, u16>,
    /// The tick of each agent's last change of place (in arms: with its
    /// carrier).
    stepped: BTreeMap<EntityId, Tick>,
    /// What an agent with a case avoided after its taste last changed.
    known: BTreeMap<EntityId, Vec<FoodAversion>>,
    history: BTreeMap<EntityId, VecDeque<(Tick, u16, u64)>>,
    /// All bites of the run, and those given by another's hand.
    bites_all: u64,
    bites_fed: u64,
    /// Bites of a species inside an open window of its poisoning: bites,
    /// units, meals. Every table below is in units.
    bites: u64,
    units: u64,
    meals: u64,
    /// What the measure counted (a bite in two windows counts twice, as
    /// there), how much of it was another species, and what it missed.
    measured: u64,
    measured_false: u64,
    missed: u64,
    /// Self-fed, self-fed in arms, given, given in arms.
    hand: [u64; 4],
    /// The giver avoided it herself, ate it and did not avoid it, never ate it.
    giver: [u64; 3],
    wound: u64,
    lame: u64,
    still: u64,
    still_wound: u64,
    /// Eaten in arms: the carrier had an open wound, had not changed place
    /// for an hour, was asleep.
    arms: [u64; 3],
    hunger: [u64; 4],
    held: [u64; 5],
    /// Meals and nauseas the brain reported where it avoided the species.
    listed: (u64, u64, u64),
    /// For «never» and «lost», by the audit's own count: the species is a
    /// staple by the bites eaten; no nausea came within its 12 hours; it
    /// should be avoided by the bites eaten but is a staple by the meals
    /// the brain counts (decisions to eat); it should be avoided by both.
    why: [[u64; 4]; 2],
    /// The agent and species of every bite counted here.
    pairs: BTreeSet<(EntityId, u16)>,
    /// All children in arms, over the run: ticks they decided to eat what
    /// was under the carrier, those that gave no bite, and both again
    /// while the carrier had an open wound.
    in_arms: [u64; 4],
    /// Ticks of agents carrying a child: all, with the hunger from which
    /// the world gives the child no bite, with an open wound.
    carriers: [u64; 3],
    /// Another known food beside the chooser, within reach, nowhere.
    other: [u64; 3],
    eaters: BTreeMap<EntityId, Eater>,
    by_species: BTreeMap<u16, u64>,
}

impl MealTrack {
    /// One tick, after the step: `before` are the places before it, `obs`
    /// what the brain was shown, `actions` what it decided, `summary` what
    /// it reports of an agent's memory now.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        world: &World,
        tick: Tick,
        before: &BTreeMap<u64, Pos>,
        obs: &[Observation],
        actions: &BTreeMap<u64, Action>,
        events: &[Event],
        summary: &dyn Fn(EntityId) -> Option<MemorySummary>,
    ) {
        let state = world.state();
        // Nausea setting in or getting worse: the brain blames what was
        // eaten in the hours before (it does so before it decides).
        let mut changed = BTreeSet::new();
        let mut rose = BTreeSet::new();
        for o in obs {
            let was = self.nausea.insert(o.agent, o.nausea).unwrap_or(0);
            if o.nausea > was {
                for (_, m) in self.mirror.range_mut((o.agent, 0)..=(o.agent, u16::MAX)) {
                    if m.meals > 0 && tick.saturating_sub(m.last_bite) <= FOOD_BLAME {
                        m.sick += 1;
                    }
                    if m.d_meals > 0 && tick.saturating_sub(m.d_last) <= FOOD_BLAME {
                        m.d_sick += 1;
                    }
                }
                rose.insert(o.agent);
                changed.insert(o.agent);
            }
            if o.fed.is_some() || matches!(actions.get(&o.agent.0), Some(Action::Eat)) {
                changed.insert(o.agent);
            }
            if o.carrying.is_some() {
                let hurt = state.health.get(o.agent).is_some_and(|h| h.injury.is_some());
                let first = o.hunger >= world.config().catalog.life.carrier_first;
                for (n, yes) in self.carriers.iter_mut().zip([true, first, hurt]) {
                    *n += u64::from(yes);
                }
            }
        }

        // The bites of this tick. A child is given a bite from the patch
        // under its carer; the events of the givers come first (they are
        // older: lower ids act first).
        let mut ate: BTreeMap<EntityId, Vec<u16>> = BTreeMap::new();
        for e in events {
            if let (EventKind::Ate { units }, Some(a)) = (&e.kind, e.agent) {
                ate.entry(a).or_default().push(*units);
            }
        }
        let mut took = BTreeSet::new();
        for (&eater, list) in &ate {
            let Some(&at) = before.get(&eater.0) else { continue };
            let under = world.patch(at.x, at.y).species;
            let given = state.reproduction.get(eater).and_then(|r| r.fed).filter(|f| f.0 == tick);
            let givers = actions.values().filter(|a| matches!(a, Action::Feed(c) if *c == eater)).count();
            let own = match given {
                Some(_) => usize::from(matches!(actions.get(&eater.0), Some(Action::Eat)) && list.len() > givers),
                None => list.len(),
            };
            if own > 0 {
                took.insert(eater);
            }
            for (i, units) in list.iter().enumerate() {
                let by = given.filter(|_| i + own < list.len());
                self.bite(
                    world,
                    tick,
                    &Bite {
                        eater,
                        at,
                        fed_by: by.map(|f| f.1),
                        species: by.map_or(under, |f| f.2),
                        measured: under,
                        units: u64::from(*units),
                    },
                    (before, obs, &rose),
                    summary,
                );
            }
        }

        // What the brain counts as a meal: its decision to eat what is
        // under it (made after this tick's blame, before the bite).
        for o in obs.iter().filter(|o| matches!(actions.get(&o.agent.0), Some(Action::Eat))) {
            let Some(p) = before.get(&o.agent.0) else { continue };
            let species = world.patch(p.x, p.y).species;
            if species == NO_SPECIES {
                continue;
            }
            let m = self.mirror.entry((o.agent, species)).or_default();
            m.decide(tick);
            m.decided += 1;
            let refused = !took.contains(&o.agent);
            if refused {
                m.refused += 1;
                m.refused_arms += u64::from(o.carried_by.is_some());
            }
            if let Some(k) = o.carried_by {
                let hurt = state.health.get(k).is_some_and(|h| h.injury.is_some());
                for (n, yes) in self.in_arms.iter_mut().zip([true, refused, hurt, hurt && refused]) {
                    *n += u64::from(yes);
                }
            }
        }

        for e in events {
            match (&e.kind, e.agent) {
                (&EventKind::Infected { via: Transmission::Food { species }, .. }, Some(a)) => {
                    let from = tick.saturating_sub(WINDOW);
                    let before = self
                        .history
                        .get(&a)
                        .into_iter()
                        .flatten()
                        .filter(|b| b.0 >= from && b.1 == species)
                        .map(|b| b.2)
                        .sum();
                    self.cases.push(Case {
                        agent: a,
                        species,
                        infected: e.id.0,
                        onset: None,
                        before,
                        before_ticks: tick - from + 1,
                        after: 0,
                        after_fed: 0,
                        after_ticks: 0,
                        formed: false,
                    });
                    self.tracked.insert(a);
                    changed.insert(a);
                }
                (EventKind::FellIll { .. }, Some(_)) => {
                    if let Some(c) = e.cause
                        && let Some(case) = self.cases.iter_mut().rev().find(|v| v.infected == c.0)
                    {
                        case.onset = Some(tick);
                    }
                }
                _ => {}
            }
        }
        for c in self.cases.iter_mut().filter(|c| c.onset.is_some_and(|o| tick > o && tick <= o + WINDOW)) {
            c.after_ticks += u64::from(state.body.contains(c.agent));
        }
        for (id, p) in state.pos.iter() {
            if before.get(&id.0).is_some_and(|b| b != p) {
                self.stepped.insert(id, tick);
            }
        }
        // What the brain avoids after this tick's change of taste.
        for a in changed.intersection(&self.tracked) {
            let Some(m) = summary(*a) else { continue };
            for c in self.cases.iter_mut().filter(|c| c.agent == *a && c.onset.is_none_or(|o| tick <= o + WINDOW)) {
                c.formed |= m.aversions.iter().any(|v| v.species == c.species);
            }
            self.known.insert(*a, m.aversions);
        }
        if tick.is_multiple_of(TICKS_PER_DAY) {
            let from = tick.saturating_sub(WINDOW);
            for q in self.history.values_mut() {
                while q.front().is_some_and(|b| b.0 < from) {
                    q.pop_front();
                }
            }
            self.history.retain(|_, q| !q.is_empty());
        }
    }

    fn bite(
        &mut self,
        world: &World,
        tick: Tick,
        b: &Bite,
        (before, obs, rose): (&BTreeMap<u64, Pos>, &[Observation], &BTreeSet<EntityId>),
        summary: &dyn Fn(EntityId) -> Option<MemorySummary>,
    ) {
        let state = world.state();
        let (a, s, u) = (b.eater, b.species, b.units);
        self.bites_all += 1;
        self.bites_fed += u64::from(b.fed_by.is_some());
        let open = |cases: &[Case], s: u16| cases.iter().filter(|c| c.open(a, s, tick)).count() as u64;
        let counted = if b.measured == NO_SPECIES { 0 } else { open(&self.cases, b.measured) };
        self.measured += counted * u;
        if b.measured != s {
            self.measured_false += counted * u;
        }
        if s == NO_SPECIES {
            return;
        }
        self.history.entry(a).or_default().push_back((tick, s, u));
        let windows = open(&self.cases, s);
        if b.measured != s {
            self.missed += windows * u;
        }
        let m = self.mirror.get(&(a, s)).copied().unwrap_or_default();
        let new_meal = m.meals == 0 || tick.saturating_sub(m.last_bite) > MEAL_GAP;
        if windows > 0 {
            let pre = obs.iter().find(|o| o.agent == a);
            let hunger = pre.map_or(0, |o| o.hunger);
            let carried = pre.is_some_and(|o| o.carried_by.is_some());
            let wound = state.health.get(a).is_some_and(|h| h.injury.is_some());
            let lame = pre.is_some_and(|o| o.pain >= PAIN_SPARE) && hunger < HUNGER_ILL_EXPLORE;
            let still = tick.saturating_sub(self.stepped.get(&a).copied().unwrap_or(0)) >= STILL;
            let formed = self.cases.iter().any(|c| c.open(a, s, tick) && c.formed);
            let now = summary(a);
            let entry =
                self.known.get(&a).and_then(|l| l.iter().find(|v| v.species == s && v.until > tick)).or_else(|| {
                    now.as_ref().filter(|_| rose.contains(&a)).and_then(|m| m.aversions.iter().find(|v| v.species == s))
                });
            if let Some(v) = entry {
                self.listed =
                    (self.listed.0 + u, self.listed.1 + u64::from(v.meals) * u, self.listed.2 + u64::from(v.sick) * u);
            }
            let h = held(entry.is_some(), formed, b.fed_by.is_some(), hunger);
            self.held[h as usize] += u;
            if let Some(row) = [Held::Never, Held::Lost].iter().position(|x| *x == h) {
                self.why[row][if m.sick == 0 {
                    1
                } else if !m.averse() {
                    0
                } else if m.decided_averse() {
                    3
                } else {
                    2
                }] += u;
            }
            // The one who chose the bite, and what else it knew within reach.
            let chooser = b.fed_by.unwrap_or(a);
            let chose = if b.fed_by.is_some() { summary(chooser) } else { now };
            let avoided: BTreeSet<u16> = chose.iter().flat_map(|m| m.aversions.iter().map(|v| v.species)).collect();
            let knows: BTreeSet<u16> = chose
                .iter()
                .flat_map(|m| m.foods.iter().map(|f| f.species))
                .filter(|x| *x != s && !avoided.contains(x))
                .collect();
            if b.fed_by.is_some() {
                let ate_it = chose.iter().any(|m| m.foods.iter().any(|f| f.species == s));
                self.giver[if avoided.contains(&s) {
                    0
                } else if ate_it {
                    1
                } else {
                    2
                }] += u;
            }
            let from = before.get(&chooser.0).copied().unwrap_or(b.at);
            let mut best = i32::MAX;
            for dy in -REACH..=REACH {
                for dx in -REACH..=REACH {
                    let d = dx.abs().max(dy.abs());
                    if d < best {
                        let (species, units) = world.plant_at(from.x + dx, from.y + dy);
                        if units > 0 && knows.contains(&species) {
                            best = d;
                        }
                    }
                }
            }
            self.other[if best <= NEAR {
                0
            } else if best <= REACH {
                1
            } else {
                2
            }] += u;
            self.bites += 1;
            self.units += u;
            self.meals += u64::from(new_meal);
            self.hand[usize::from(b.fed_by.is_some()) * 2 + usize::from(carried)] += u;
            self.wound += u * u64::from(wound);
            self.lame += u * u64::from(lame);
            self.still += u * u64::from(still);
            self.still_wound += u * u64::from(still && wound);
            if let Some(k) = pre.and_then(|o| o.carried_by) {
                let asleep = matches!(state.activity.get(k), Some(Activity::Asleep { .. }));
                let lies = tick.saturating_sub(self.stepped.get(&k).copied().unwrap_or(0)) >= STILL;
                let hurt = state.health.get(k).is_some_and(|h| h.injury.is_some());
                for (n, yes) in self.arms.iter_mut().zip([hurt, lies, asleep]) {
                    *n += u * u64::from(yes);
                }
            }
            self.pairs.insert((a, s));
            self.hunger[HUNGER_BANDS.iter().filter(|b| hunger >= **b).count()] += u;
            *self.by_species.entry(s).or_default() += u;
            let e = self.eaters.entry(a).or_default();
            e.units += u;
            e.meals += u32::from(new_meal);
            e.fed += u * u64::from(b.fed_by.is_some());
            e.wound += u * u64::from(wound);
            e.desperate += u * u64::from(hunger >= HUNGER_DESPERATE);
            e.age = state.life.get(a).map_or(0, |l| l.age(tick));
        }
        for c in self.cases.iter_mut().filter(|c| c.open(a, s, tick)) {
            c.after += u;
            c.after_fed += u * u64::from(b.fed_by.is_some());
        }
        let e = self.mirror.entry((a, s)).or_default();
        e.meals += u32::from(new_meal);
        e.last_bite = tick;
        if b.fed_by.is_some() {
            // A bite from another's hand is a meal for the brain too.
            e.decide(tick);
        }
    }

    /// By the true species, over the poisonings whose window opened: units
    /// a day before the infection, after the onset, and after it without
    /// the bites given by another's hand.
    fn rates(&self) -> (usize, f64, f64, f64) {
        let list: Vec<&Case> = self.cases.iter().filter(|c| c.onset.is_some() && c.after_ticks > 0).collect();
        let sum = |f: fn(&Case) -> u64| list.iter().map(|c| f(c)).sum::<u64>() as f64;
        let per_day = |n: f64, ticks: f64| if ticks > 0.0 { n * TICKS_PER_DAY as f64 / ticks } else { 0.0 };
        let (bt, at) = (sum(|c| c.before_ticks), sum(|c| c.after_ticks));
        (
            list.len(),
            per_day(sum(|c| c.before), bt),
            per_day(sum(|c| c.after), at),
            per_day(sum(|c| c.after - c.after_fed), at),
        )
    }

    pub fn text(&self, name: &dyn Fn(u16) -> String, out: &mut String) {
        let (cases, before, after, own) = self.rates();
        let agents: BTreeSet<EntityId> =
            self.cases.iter().filter(|c| c.onset.is_some() && c.after_ticks > 0).map(|c| c.agent).collect();
        let drop = |after: f64| change((before > 0.0).then(|| 100.0 * (1.0 - after / before)));
        let mut lines = vec![
            format!(
                "отравлений с началом болезни {cases} у {} агентов; того же вида после них съедено {} ед. за {} укусов и {} приёмов, ели {} агентов; всего укусов за прогон {}, из них с руки взрослого {}",
                agents.len(),
                self.units,
                self.bites,
                self.meals,
                self.eaters.len(),
                self.bites_all,
                self.bites_fed
            ),
            format!(
                "мерка п. 8.1-6 берёт вид с участка под евшим и насчитала {} ед. (укус в двух окнах считается дважды): {} ед. из них — другой вид, данный с руки тому, кто стоял на участке этого вида; {} ед. этого вида, данных с руки на другом участке, она не видит",
                self.measured, self.measured_false, self.missed
            ),
            format!(
                "по истинному виду: за 60 дней до заражения {} ед. в день, после начала {} → {}; без данного с руки: после {} → {}",
                dec(before, 3),
                dec(after, 3),
                drop(after),
                dec(own, 3),
                drop(own)
            ),
        ];
        let of = |n: u64, all: u64| dec(if all == 0 { 0.0 } else { n as f64 * 100.0 / all as f64 }, 0);
        lines.push(format!(
            "все дети на руках за прогон: решали есть то, что под несущим, {} тактов, мир куска не дал {} ({} %: по правилу мира «мать ест первой» — пока голод несущего от 25 %; мозг ребёнка и такое решение считает приёмом пищи); при несущем с открытой раной — {} и {}; несущие ребёнка: {} агенто-тактов, из них с голодом от 25 % — {} %, с открытой раной — {} %",
            self.in_arms[0],
            self.in_arms[1],
            of(self.in_arms[1], self.in_arms[0]),
            self.in_arms[2],
            self.in_arms[3],
            self.carriers[0],
            of(self.carriers[1], self.carriers[0]),
            of(self.carriers[2], self.carriers[0])
        ));
        if self.units > 0 {
            let [h0, h1, h2, h3] = self.hunger;
            let [desperate, given, taken, never, lost] = self.held;
            let share = if self.listed.1 > 0 {
                format!(
                    " (там, где обходил: тошнотой кончились {} из {} приёмов на укус в среднем)",
                    dec(self.listed.2 as f64 / self.listed.0 as f64, 1),
                    dec(self.listed.1 as f64 / self.listed.0 as f64, 1)
                )
            } else {
                String::new()
            };
            lines.extend([
                format!(
                    "кто клал в рот: сам {} ед. (из них на руках у взрослого {}), с руки взрослого {} ед. (из них на руках {}); дававший сам этот вид обходил — {} ед., ел его и не обходил — {}, сам не ел — {}",
                    self.hand[0] + self.hand[1],
                    self.hand[1],
                    self.hand[2] + self.hand[3],
                    self.hand[3],
                    self.giver[0],
                    self.giver[1],
                    self.giver[2]
                ),
                format!(
                    "тело евшего перед укусом: рана открыта — {} ед.; хромой по правилу мозга (рана болит, голод ниже 50 %; сам флаг мозга аудиту не виден) — {} ед.; час и дольше не менял места (на руках — вместе с несущим) — {} ед. (из них с открытой раной {})",
                    self.wound, self.lame, self.still, self.still_wound
                ),
                format!(
                    "из съеденного на руках: у несущего открытая рана — {} ед.; несущий час и дольше не менял места — {} ед.; несущий спал — {} ед.",
                    self.arms[0], self.arms[1], self.arms[2]
                ),
                format!(
                    "голод евшего перед укусом: ниже 65 % — {h0} ед., 65–85 % — {h1}, 85–90 % — {h2}, от 90 % (правило мозга снимает отвращение) — {h3}"
                ),
                format!(
                    "что мозг евшего держал против вида перед укусом (список «обходит» аудиту виден): обходил, голод от 90 % — {desperate} ед.; обходил, дали с руки — {given}; обходил, голод ниже 90 %, взял сам — {taken}; не обходил, отвращение после отравления не возникало — {never}; не обходил, возникло и пропало — {lost}{share}"
                ),
                format!(
                    "почему не обходил (счёт аудита по правилу мозга: вид обходят, когда тошнотой кончилась четверть его приёмов и больше; счёт самого мозга для необходимого вида не виден). Не возникало: по съеденному вид привычный (приёмов больше учетверённого числа тошнот) — {} ед.; тошнота не пришлась на 12 часов после укуса вида — {}; по съеденному должен был обходить, но мозг считает приёмом и решение есть, когда мир куска не дал, и по такому счёту вид привычный — {}; должен был обходить по обоим счетам — {}. Возникло и пропало: {} / {} / {} / {}",
                    self.why[0][0],
                    self.why[0][1],
                    self.why[0][2],
                    self.why[0][3],
                    self.why[1][0],
                    self.why[1][1],
                    self.why[1][2],
                    self.why[1][3]
                ),
                {
                    let sum = |f: fn(&Mirror) -> u64| {
                        self.pairs.iter().filter_map(|k| self.mirror.get(k)).map(f).sum::<u64>()
                    };
                    format!(
                        "у этих едоков по этим видам за весь прогон: решали есть {} тактов, из них мир куска не дал {} (на руках, пока несущий голоден, — {}); приёмов по счёту решений {}, по съеденному {}; тошнот после них {} и {}",
                        sum(|m| m.decided),
                        sum(|m| m.refused),
                        sum(|m| m.refused_arms),
                        sum(|m| u64::from(m.d_meals)),
                        sum(|m| u64::from(m.meals)),
                        sum(|m| u64::from(m.d_sick)),
                        sum(|m| u64::from(m.sick))
                    )
                },
                format!(
                    "другая знакомая еда (сам ел, не обходит) у того, кто выбирал укус: в {NEAR} участках — {} ед., в {}–{REACH} участках — {}, в {REACH} участках не было — {}",
                    self.other[0],
                    NEAR + 1,
                    self.other[1],
                    self.other[2]
                ),
                format!(
                    "по видам: {}",
                    self.by_species.iter().map(|(s, u)| format!("{} {u} ед.", name(*s))).collect::<Vec<_>>().join(", ")
                ),
            ]);
            let mut top: Vec<(&EntityId, &Eater)> = self.eaters.iter().collect();
            top.sort_by_key(|(id, e)| (core::cmp::Reverse(e.units), **id));
            let list: Vec<String> = top
                .iter()
                .take(TOP)
                .map(|(id, e)| {
                    format!(
                        "{id} (возраст {} г.) — {} ед., приёмов {} (с руки {}, с открытой раной {}, при голоде от 90 % {})",
                        dec(e.age as f64 / TICKS_PER_YEAR as f64, 1),
                        e.units,
                        e.meals,
                        e.fed,
                        e.wound,
                        e.desperate
                    )
                })
                .collect();
            lines.push(format!("больше всех ели: {}", list.join("; ")));
        }
        let _ = writeln!(
            out,
            "  еда того же вида в 60 дней после отравления — кто ел и в каком состоянии (строки-диагноз к п. 8.1-6, целей нет; счёт в единицах еды):"
        );
        for l in lines {
            let _ = writeln!(out, "    {l}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_staple_is_not_avoided_after_one_nausea_and_a_new_food_is() {
        // The brain's rule of share: a quarter of the meals and more.
        assert!(Mirror { meals: 4, sick: 1, ..Mirror::default() }.averse());
        assert!(!Mirror { meals: 5, sick: 1, ..Mirror::default() }.averse());
        assert!(Mirror { meals: 8, sick: 2, ..Mirror::default() }.averse());
        assert!(!Mirror { meals: 3, ..Mirror::default() }.averse());
        // The brain's own count: a decision to eat begins a meal after a
        // pause, eaten or not, and dilutes the share.
        let mut m = Mirror { meals: 1, sick: 1, d_sick: 1, ..Mirror::default() };
        for visit in 0..5 {
            m.decide(1 + visit * (MEAL_GAP + 2));
            m.decide(2 + visit * (MEAL_GAP + 2));
        }
        assert_eq!(m.d_meals, 5);
        assert!(m.averse() && !m.decided_averse());
    }

    #[test]
    fn what_the_brain_held_is_told_apart() {
        assert_eq!(held(true, true, false, HUNGER_DESPERATE), Held::Desperate);
        assert_eq!(held(true, true, false, HUNGER_DESPERATE - 1), Held::Own);
        assert_eq!(held(true, true, true, 0), Held::Given);
        assert_eq!(held(false, true, false, 0), Held::Lost);
        assert_eq!(held(false, false, true, 0), Held::Never);
    }

    #[test]
    fn a_window_is_open_after_the_onset_for_sixty_days() {
        let c = Case {
            agent: EntityId(3),
            species: 2,
            infected: 1,
            onset: Some(100),
            before: 0,
            before_ticks: 1,
            after: 0,
            after_fed: 0,
            after_ticks: 0,
            formed: false,
        };
        assert!(!c.open(EntityId(3), 2, 100));
        assert!(c.open(EntityId(3), 2, 101) && c.open(EntityId(3), 2, 100 + WINDOW));
        assert!(!c.open(EntityId(3), 2, 101 + WINDOW) && !c.open(EntityId(3), 1, 101) && !c.open(EntityId(4), 2, 101));
        assert!(!Case { onset: None, ..c }.open(EntityId(3), 2, 101));
    }
}
