//! Twins with the real brain: the second one, born beside its mother
//! while the first is in her arms, is hers too: nursed and kept close.

use genesis_brain::Brain;
use genesis_brain::v0::BrainV0;
use genesis_core::{
    Action, EntityId, EventKind, GeneEffect, Preset, Sex, TICKS_PER_DAY, TickInputs, World, WorldConfig,
};

fn config(seed: u64) -> WorldConfig {
    let mut c = genesis_pack::mvp(seed).with_preset(Preset::Pair);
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
    let (mut w, _) = World::genesis(config(6)).unwrap();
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
