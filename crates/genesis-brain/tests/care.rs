//! Care in «Группа» with the real brain: a woman with milk nurses a
//! neighbour's crying toddler without taking it from its mother, and no
//! one who helps carry a child goes far from the child's mother.

use genesis_brain::Brain;
use genesis_brain::v0::BrainV0;
use genesis_core::{
    Action, EntityId, EventKind, GeneEffect, Preset, Sex, TICKS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_YEAR, TickInputs,
    World, WorldConfig,
};
use std::collections::BTreeMap;

fn config(seed: u64) -> WorldConfig {
    let mut c = genesis_pack::mvp(seed).with_preset(Preset::Group);
    let l = &mut c.catalog.life;
    l.twins = 0;
    l.female_fertility = vec![1000; l.female_fertility.len()];
    l.male_fertility = vec![1000; l.male_fertility.len()];
    l.conception = 1000;
    l.miscarriage_ppm = 0;
    l.maternal_death = 0;
    for g in &mut l.genes {
        if g.effect == GeneEffect::Fertility {
            g.strength = 0;
        }
    }
    for d in &mut c.catalog.diseases {
        d.introduction_ppm = 0;
    }
    // Autumn: fruit and nuts ripen, the rains come back.
    c.start.day_of_year = 273;
    c
}

fn far(w: &World, a: EntityId, b: EntityId) -> i32 {
    let s = w.state();
    let (p, q) = (s.pos.get(a).unwrap(), s.pos.get(b).unwrap());
    (p.x - q.x).abs().max((p.y - q.y).abs())
}

/// Helpers who carry a child they cannot nurse (no milk), by (helper,
/// child): how long they have been more than 5 cells from its mother now,
/// and the longest such time.
#[derive(Default)]
struct Helpers {
    now: BTreeMap<(EntityId, EntityId), u64>,
    longest: u64,
}

impl Helpers {
    fn tick(&mut self, w: &World) {
        let s = w.state();
        let mut now = BTreeMap::new();
        for (k, r) in s.reproduction.iter() {
            let Some(c) = r.carrying else { continue };
            let Some(m) = s.life.get(c).and_then(|l| l.mother) else { continue };
            if k == m || r.lactation.is_some() || s.pos.get(m).is_none() || far(w, k, m) <= 5 {
                continue;
            }
            let n = self.now.get(&(k, c)).copied().unwrap_or(0) + 1;
            self.longest = self.longest.max(n);
            now.insert((k, c), n);
        }
        self.now = now;
    }
}

/// Runs until two women have given birth (pregnancies cut short to two
/// hours) and their children are a few days old.
fn two_births(seed: u64) -> (World, BrainV0, Vec<(EntityId, EntityId)>, Helpers) {
    let (mut w, _) = World::genesis(config(seed)).unwrap();
    let mut brain = BrainV0::new(seed, 0);
    let women: Vec<EntityId> = w.state().life.iter().filter(|(_, l)| l.sex == Sex::Female).map(|(id, _)| id).collect();
    let (mut hurried, mut births) = (Vec::new(), Vec::new());
    let mut helpers = Helpers::default();
    let mut end = 60 * TICKS_PER_DAY;
    while w.tick() < end {
        let t = w.tick();
        let new: Vec<EntityId> = women
            .iter()
            .copied()
            .filter(|f| !hurried.contains(f) && w.state().reproduction.get(*f).is_some_and(|r| r.pregnancy.is_some()))
            .take(2usize.saturating_sub(hurried.len()))
            .collect();
        if !new.is_empty() {
            let mut state = w.state().clone();
            for f in new {
                state.reproduction.get_mut(f).unwrap().pregnancy.as_mut().unwrap().due = t + 120;
                hurried.push(f);
            }
            w = World::from_state(w.config().clone(), state).unwrap();
        }
        let decisions = brain.decide_batch(t, &w.observations());
        for e in w.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap() {
            if let EventKind::Born { mother, .. } = e.kind {
                births.push((mother, e.agent.unwrap()));
                if births.len() == 2 {
                    end = t + 5 * TICKS_PER_DAY;
                }
            }
        }
        helpers.tick(&w);
    }
    assert!(births.len() >= 2, "two births: {births:?}");
    (w, brain, births, helpers)
}

/// A toddler whose mother has no milk left is hungry and cries; a
/// neighbour with milk nurses it, yet does not make it hers: the
/// toddler stays with its mother.
#[test]
fn a_neighbour_with_milk_nurses_a_toddler_that_stays_with_its_mother() {
    let seed = std::env::var("CARE_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(7);
    let (mut w, mut brain, births, mut helpers) = two_births(seed);
    let ((m, c), (n, _)) = (births[0], births[1]);
    // A moment by day when both mothers are awake and close together.
    let together = |w: &World| {
        let (a, b) = (w.observe(m).unwrap(), w.observe(n).unwrap());
        !a.asleep && !b.asleep && a.light >= 500 && far(w, m, n) <= 2
    };
    let until = w.tick() + 30 * TICKS_PER_DAY;
    while !together(&w) && w.tick() < until {
        let t = w.tick();
        let decisions = brain.decide_batch(t, &w.observations());
        w.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap();
        helpers.tick(&w);
    }
    assert!(together(&w), "the two mothers were never together by day");
    // Two years on (a shortcut through time): the children are toddlers,
    // the first mother's milk is gone, the second one still nurses.
    let mut state = w.state().clone();
    let t0 = state.tick + 2 * TICKS_PER_YEAR;
    state.tick = t0;
    let r = state.reproduction.get_mut(m).unwrap();
    (r.lactation, r.nursing) = (None, Vec::new());
    state.reproduction.get_mut(n).unwrap().lactation.as_mut().unwrap().last_nursed = t0;
    let mut w = World::from_state(w.config().clone(), state).unwrap();
    let hungry = w.config().catalog.life.distress + 200_000;
    let (mut nursed, mut near, mut ticks, mut taken) = (0u64, 0u64, 0u64, 0u64);
    while w.tick() < t0 + 10 * TICKS_PER_DAY {
        let t = w.tick();
        // The toddler is made hungry again every half hour (a shortcut)
        // until she has nursed it for an hour: once enough to make an
        // orphan hers. (With the default seed the two mothers keep close
        // enough for that; elsewhere she may wander off.)
        if nursed < 60 && t < t0 + 6 * TICKS_PER_DAY && t.is_multiple_of(30) {
            let mut state = w.state().clone();
            let b = state.body.get_mut(c).unwrap();
            b.hunger = b.hunger.max(hungry);
            w = World::from_state(w.config().clone(), state).unwrap();
        }
        let decisions = brain.decide_batch(t, &w.observations());
        nursed += u64::from(decisions.iter().any(|d| d.agent == n && d.action == Action::Nurse(c)));
        for e in w.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap() {
            if let EventKind::Died { .. } = e.kind {
                assert!(![m, c, n].contains(&e.agent.unwrap()), "died: {e:?}");
            }
        }
        helpers.tick(&w);
        ticks += 1;
        near += u64::from(far(&w, c, m) <= 3);
        taken += u64::from(w.state().reproduction.get(n).unwrap().carrying == Some(c) && far(&w, c, m) > 3);
    }
    assert!(nursed >= 60, "the neighbour nursed the toddler {nursed} ticks");
    assert_eq!(taken, 0, "the neighbour carried the toddler away from its mother");
    assert!(near * 100 >= ticks * 90, "the toddler was within 3 cells of its mother {near} of {ticks} ticks");
    assert!(
        helpers.longest <= 6 * TICKS_PER_HOUR,
        "a helper without milk was more than 5 cells from the mother for {} ticks",
        helpers.longest
    );
}
