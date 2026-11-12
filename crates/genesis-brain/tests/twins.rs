//! Twins with the real brain: the second one, born beside its mother
//! while the first is in her arms, is hers too: nursed and kept close.

use genesis_brain::Brain;
use genesis_brain::v0::BrainV0;
use genesis_core::{
    Action, EntityId, EventKind, GeneEffect, Preset, Sex, TICKS_PER_DAY, TickInputs, World, WorldConfig,
};
use std::collections::BTreeMap;

fn config(seed: u64, preset: Preset) -> WorldConfig {
    let mut c = genesis_pack::mvp(seed).with_preset(preset);
    let l = &mut c.catalog.life;
    l.twins = 1000;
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
    c
}

fn by_sex(w: &World, sex: Sex) -> EntityId {
    w.state().life.iter().find(|(_, l)| l.sex == sex).map(|(id, _)| id).unwrap()
}

#[test]
fn the_second_twin_is_nursed_and_kept_close() {
    let (mut w, _) = World::genesis(config(6, Preset::Pair)).unwrap();
    let mut brain = BrainV0::new(6, 0);
    let (f, m) = (by_sex(&w, Sex::Female), by_sex(&w, Sex::Male));
    // Conceived at once, born two ticks later (a shortcut through time).
    let t = w.tick();
    let mate = vec![
        genesis_core::Decision { agent: f, action: Action::Mate(m) },
        genesis_core::Decision { agent: m, action: Action::Mate(f) },
    ];
    w.step(&TickInputs { tick: t, decisions: mate, commands: vec![] }).unwrap();
    let mut state = w.state().clone();
    state.reproduction.get_mut(f).unwrap().pregnancy.as_mut().expect("conceived").due = w.tick() + 2;
    w = World::from_state(w.config().clone(), state).unwrap();
    let mut twins = Vec::new();
    let (mut nursed, mut close, mut ticks) = (0u64, 0u64, 0u64);
    for _ in 0..10 * TICKS_PER_DAY {
        let t = w.tick();
        let decisions = brain.decide_batch(t, &w.observations());
        if let Some(&second) = twins.get(1) {
            nursed += u64::from(decisions.iter().any(|d| d.agent == f && d.action == Action::Nurse(second)));
        }
        for e in w.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap() {
            match e.kind {
                EventKind::Born { .. } => twins.push(e.agent.unwrap()),
                EventKind::Died { .. } => assert!(!twins.contains(&e.agent.unwrap()), "a twin died: {e:?}"),
                _ => {}
            }
        }
        let Some(&second) = twins.get(1) else { continue };
        let s = w.state();
        let (a, b) = (s.pos.get(second).unwrap(), s.pos.get(f).unwrap());
        let held = s.reproduction.get(second).is_some_and(|r| r.carried_by.is_some());
        ticks += 1;
        close += u64::from(held || (a.x - b.x).abs().max((a.y - b.y).abs()) <= 3);
    }
    assert_eq!(twins.len(), 2, "twins were born");
    // Nursed about as often as a single newborn (every few hours).
    assert!(nursed >= 10 * 6, "the second twin was nursed {nursed} ticks in ten days");
    assert!(close * 100 >= ticks * 80, "near its mother or carried {close} of {ticks} ticks");
}

/// «Группа» where every birth is twins: the fathers help with the second
/// twin, yet never take it away from its mother, and the second twins
/// live through their first months (helpers who carried them off let
/// them die of thirst in their arms).
#[test]
fn second_twins_in_a_group_live_through_their_first_months() {
    let seed = std::env::var("TWIN_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(7);
    let days: u64 = 60;
    let mut c = config(seed, Preset::Group);
    // Autumn: fruit and nuts ripen, the rains come back.
    c.start.day_of_year = 273;
    let (mut w, _) = World::genesis(c).unwrap();
    let mut brain = BrainV0::new(seed, 0);
    let women: Vec<EntityId> = w.state().life.iter().filter(|(_, l)| l.sex == Sex::Female).map(|(id, _)| id).collect();
    // Mother -> her twins in the order of birth (the first is in her arms).
    let mut twins: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
    let mut died = Vec::new();
    let (mut hurried, mut helped) = (Vec::new(), 0u64);
    let mut end = 30 * TICKS_PER_DAY;
    while w.tick() < end {
        let t = w.tick();
        // A pregnancy is cut short to two hours (a shortcut through time).
        let new: Vec<EntityId> = women
            .iter()
            .copied()
            .filter(|f| !hurried.contains(f) && w.state().reproduction.get(*f).is_some_and(|r| r.pregnancy.is_some()))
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
            match e.kind {
                EventKind::Born { mother, .. } => {
                    twins.entry(mother).or_default().push(e.agent.unwrap());
                    end = end.max(t + days * TICKS_PER_DAY);
                }
                EventKind::Died { cause, .. } => died.push((e.agent.unwrap(), cause, t / TICKS_PER_DAY)),
                _ => {}
            }
        }
        let s = w.state();
        for (m, kids) in &twins {
            let held = kids.get(1).and_then(|c| s.reproduction.get(*c)).and_then(|r| r.carried_by);
            helped += u64::from(held.is_some_and(|k| k != *m));
        }
    }
    assert_eq!(twins.len(), women.len(), "every woman gave birth to twins: {twins:?}");
    assert!(helped > 0, "no one helped with a second twin");
    // Mothers who live (some die of an infection or a wound): their
    // second twins live too.
    let living: Vec<EntityId> = twins.keys().copied().filter(|m| !died.iter().any(|d| d.0 == *m)).collect();
    assert!(living.len() >= 3, "mothers alive {living:?}, deaths {died:?}");
    for m in living {
        let c = twins[&m][1];
        assert!(!died.iter().any(|d| d.0 == c), "the second twin of a living mother died: {died:?}");
    }
}
