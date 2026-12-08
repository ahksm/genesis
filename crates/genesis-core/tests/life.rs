//! The life cycle: genes, mating, pregnancy, birth, care, with the
//! built-in data pack.

use genesis_core::life::mutate;
use genesis_core::rng::{Subsystem, stream};
use genesis_core::*;
use genesis_pack::mvp;

fn idle(w: &World) -> TickInputs {
    TickInputs { tick: w.tick(), ..Default::default() }
}

fn acts(w: &World, list: &[(EntityId, Action)]) -> TickInputs {
    let decisions = list.iter().map(|&(agent, action)| Decision { agent, action }).collect();
    TickInputs { tick: w.tick(), decisions, ..Default::default() }
}

/// The founder pair, with bodies that need nothing and no first cases of
/// diseases.
fn calm_pair(seed: u64) -> WorldConfig {
    let mut c = mvp(seed).with_preset(Preset::Pair);
    let p = &mut c.physiology;
    p.hunger_per_tick = 0;
    p.thirst_per_tick = 0;
    p.energy_awake_per_tick = 0;
    p.energy_rest_per_tick = 0;
    p.hunger_per_cold = 0;
    p.thirst_per_heat = 0;
    for d in &mut c.catalog.diseases {
        d.introduction_ppm = 0;
    }
    c
}

/// Every mating on a fertile day conceives, no pregnancy is lost and no
/// mother dies. With [`genesis_fertile`], the women start two days before
/// ovulation.
fn fertile(mut c: WorldConfig) -> WorldConfig {
    c.physiology.endocrine.conception_scale = 10_000;
    let l = &mut c.catalog.life;
    l.miscarriage_ppm = 0;
    l.maternal_death = 0;
    for g in &mut l.genes {
        if g.effect == GeneEffect::Fertility {
            g.strength = 0;
        }
    }
    c
}

/// A new world whose women are two days before ovulation of an ovulatory
/// cycle (so a mating in the next day conceives with [`fertile`]).
fn genesis_fertile(c: WorldConfig) -> (World, Vec<Event>) {
    let (w, events) = World::genesis(c).unwrap();
    let w = edit(&w, |s| {
        let women: Vec<EntityId> = s.life.iter().filter(|(_, l)| l.sex == Sex::Female).map(|(id, _)| id).collect();
        for id in women {
            let en = &mut s.reproduction.get_mut(id).unwrap().endocrine;
            en.cycle = Some(Cycle { day: 14, length: 29, ovulation: 16, ovulatory: true, luteal: 1000 });
            en.balance = 1000;
        }
    });
    (w, events)
}

fn by_sex(w: &World, sex: Sex) -> EntityId {
    w.state().life.iter().find(|(_, l)| l.sex == sex).map(|(id, _)| id).unwrap()
}

fn find(events: &[Event], f: impl Fn(&EventKind) -> bool) -> Option<Event> {
    events.iter().find(|e| f(&e.kind)).cloned()
}

fn obs_of(w: &World, id: EntityId) -> Observation {
    w.observations().into_iter().find(|o| o.agent == id).unwrap()
}

/// A world rebuilt from its saved state.
fn reload(w: &World) -> World {
    let bytes = postcard::to_allocvec(w.state()).unwrap();
    World::from_state(w.config().clone(), postcard::from_bytes(&bytes).unwrap()).unwrap()
}

/// Edits the state of a world (a test shortcut through time).
fn edit(w: &World, f: impl FnOnce(&mut WorldState)) -> World {
    let mut state = w.state().clone();
    f(&mut state);
    World::from_state(w.config().clone(), state).unwrap()
}

/// Mutual `Mate` of the pair: the conception event.
fn conceive(w: &mut World) -> Event {
    let (f, m) = (by_sex(w, Sex::Female), by_sex(w, Sex::Male));
    let events = w.step(&acts(w, &[(f, Action::Mate(m)), (m, Action::Mate(f))])).unwrap();
    find(&events, |k| matches!(k, EventKind::Conceived { .. })).expect("a fertile pair conceives")
}

/// Brings the due time of the pregnancy forward and steps to the birth.
fn give_birth(w: &mut World) -> Vec<Event> {
    let f = by_sex(w, Sex::Female);
    let due = w.tick() + 2;
    *w = edit(w, |s| s.reproduction.get_mut(f).unwrap().pregnancy.as_mut().unwrap().due = due);
    for _ in 0..3 {
        let events = w.step(&idle(w)).unwrap();
        if events.iter().any(|e| matches!(e.kind, EventKind::Born { .. })) {
            return events;
        }
    }
    panic!("no birth");
}

fn genes() -> Vec<Gene> {
    mvp(1).catalog.life.genes
}

#[test]
fn a_child_takes_one_allele_from_each_parent() {
    let mut genes = genes();
    for g in &mut genes {
        g.mutation_permille = 0;
    }
    let n = genes.len();
    let mother = Genome { alleles: vec![[100, 300]; n], noise: vec![0; n] };
    let father = Genome { alleles: vec![[900, 900]; n], noise: vec![0; n] };
    let mut rng = stream(1, 0, Subsystem::Reproduction, 0, 0);
    let (mut low, mut total) = (0, 0);
    for _ in 0..2000 {
        let child = Genome::child(&mother, &father, &genes, &mut rng);
        assert_eq!(child.alleles.len(), n);
        for (i, [a, b]) in child.alleles.iter().enumerate() {
            assert!(*a == 100 || *a == 300, "{a}");
            assert_eq!(*b, 900);
            low += u32::from(*a == 100);
            total += 1;
            // The individual deviation stays within the gene's noise.
            assert!(child.noise[i].unsigned_abs() <= genes[i].noise);
        }
    }
    // Each of the mother's two alleles is passed on about half the time.
    let share = low * 1000 / total;
    assert!((470..=530).contains(&share), "{share}‰");
}

#[test]
fn mutations_are_rare_small_and_stay_in_range() {
    let genes = genes();
    let g = &genes[0];
    assert_eq!((g.mutation_permille, g.mutation_step), (10, 60));
    let mut rng = stream(2, 0, Subsystem::Reproduction, 0, 0);
    let mut changed = 0;
    let draws = 50_000;
    for _ in 0..draws {
        let a = mutate(g, 500, &mut rng);
        if a != 500 {
            changed += 1;
            assert!((440..=560).contains(&a), "{a}");
        }
    }
    // 10 ‰ expected.
    assert!((7 * draws / 1000..=13 * draws / 1000).contains(&changed), "{changed}");
    let mut always = g.clone();
    always.mutation_permille = 1000;
    for _ in 0..1000 {
        assert!(mutate(&always, 1000, &mut rng) <= 1000);
        assert!(mutate(&always, 0, &mut rng) <= 60);
        assert_ne!(mutate(&always, 500, &mut rng), 500);
    }
}

#[test]
fn founders_vary_and_the_pair_starts_side_by_side() {
    let c = calm_pair(3);
    let (w, _) = World::genesis(c.clone()).unwrap();
    let (f, m) = (by_sex(&w, Sex::Female), by_sex(&w, Sex::Male));
    let (pf, pm) = (w.state().pos.get(f).unwrap(), w.state().pos.get(m).unwrap());
    assert!((pf.x - pm.x).abs().max((pf.y - pm.y).abs()) == 1);
    let life = &c.catalog.life;
    for id in [f, m] {
        let l = w.state().life.get(id).unwrap();
        let years = l.age(0) / TICKS_PER_YEAR;
        assert!((u64::from(life.pair_age.0)..=u64::from(life.pair_age.1)).contains(&years), "{years}");
        assert_eq!(l.genome.alleles.len(), life.genes.len());
        assert_eq!((l.generation, l.mother, l.father), (0, None, None));
    }
    // The group: women and men alternate.
    let (g, _) = World::genesis(mvp(3)).unwrap();
    let women = g.state().life.iter().filter(|(_, l)| l.sex == Sex::Female).count();
    assert_eq!(women, 5);
}

#[test]
fn conception_needs_both_to_choose_mate_within_the_window() {
    let (mut w, _) = genesis_fertile(fertile(calm_pair(4)));
    let (f, m) = (by_sex(&w, Sex::Female), by_sex(&w, Sex::Male));
    let mated = |e: &[Event]| e.iter().any(|e| matches!(e.kind, EventKind::Mated { .. }));
    // One side only.
    let events = w.step(&acts(&w, &[(f, Action::Mate(m))])).unwrap();
    assert!(!mated(&events));
    for _ in 0..10 {
        assert!(!mated(&w.step(&idle(&w)).unwrap()));
    }
    // The answer comes 11 ticks later: too late.
    let events = w.step(&acts(&w, &[(m, Action::Mate(f))])).unwrap();
    assert!(!mated(&events));
    // Now she answers him within the window.
    for _ in 0..4 {
        w.step(&idle(&w)).unwrap();
    }
    let events = w.step(&acts(&w, &[(f, Action::Mate(m))])).unwrap();
    let ef = find(&events, |k| *k == EventKind::Mated { partner: m }).unwrap();
    assert_eq!(ef.agent, Some(f));
    assert!(events.iter().any(|e| e.agent == Some(m) && e.kind == EventKind::Mated { partner: f }));
    let c = find(&events, |k| matches!(k, EventKind::Conceived { .. })).unwrap();
    assert_eq!((c.agent, c.kind.clone(), c.cause), (Some(f), EventKind::Conceived { father: m }, Some(ef.id)));
    let p = w.state().reproduction.get(f).unwrap().pregnancy.clone().unwrap();
    let life = &w.config().catalog.life;
    let days = (p.due - p.conceived) / TICKS_PER_DAY;
    let (g, s) = (u64::from(life.gestation_days), u64::from(life.gestation_spread));
    assert!((g - s..=g + s).contains(&days), "{days}");
    // Rested: no second mating at once.
    let events = w.step(&acts(&w, &[(f, Action::Mate(m)), (m, Action::Mate(f))])).unwrap();
    assert!(!mated(&events));
    // Two men do not mate, nor does anyone with a child.
    let (mut g, _) = genesis_fertile(fertile(mvp(4)));
    let men: Vec<EntityId> = g.state().life.iter().filter(|(_, l)| l.sex == Sex::Male).map(|(id, _)| id).collect();
    let (a, b) = (men[0], men[1]);
    let pos = *g.state().pos.get(a).unwrap();
    g = edit(&g, |s| {
        s.pos.insert(b, pos);
    });
    let events = g.step(&acts(&g, &[(a, Action::Mate(b)), (b, Action::Mate(a))])).unwrap();
    assert!(!mated(&events));
}

#[test]
fn a_pregnancy_is_felt_noticed_and_ends_in_a_birth() {
    // A short timeline (days 4, 6 and 8) to keep the test quick.
    let mut c = fertile(calm_pair(5));
    let l = &mut c.catalog.life;
    (l.pregnancy_felt_days, l.pregnancy_noticed_days, l.pregnancy_visible_days) = (4, 6, 8);
    let (mut w, _) = genesis_fertile(c);
    let (f, m) = (by_sex(&w, Sex::Female), by_sex(&w, Sex::Male));
    let conceived = conceive(&mut w);
    let at = conceived.tick;
    assert!(!obs_of(&w, f).pregnant);
    let seen = |w: &World| obs_of(w, m).others.into_iter().find(|o| o.id == f).unwrap();
    let mut noticed = None;
    while w.tick() <= at + 8 * TICKS_PER_DAY {
        let day = (w.tick() - at) / TICKS_PER_DAY;
        assert_eq!(obs_of(&w, f).pregnant, day >= 4, "day {day}");
        assert_eq!(seen(&w).pregnant_visible, day >= 8, "day {day}");
        if let Some(e) = find(&w.step(&idle(&w)).unwrap(), |k| *k == EventKind::PregnancyNoticed) {
            assert!(noticed.is_none());
            noticed = Some(e);
        }
    }
    let noticed = noticed.expect("noticed on day 6");
    assert_eq!((noticed.agent, noticed.cause, noticed.tick), (Some(f), Some(conceived.id), at + 6 * TICKS_PER_DAY));
    assert_eq!(seen(&w).sex, Sex::Female);
    let life = w.config().catalog.life.clone();

    let events = give_birth(&mut w);
    let born = find(&events, |k| matches!(k, EventKind::Born { .. })).unwrap();
    let child = born.agent.unwrap();
    let EventKind::Born { mother, father, twin, sex } = born.kind else { unreachable!() };
    assert_eq!((mother, father, twin, born.cause), (f, m, false, Some(conceived.id)));
    let s = w.state();
    let l = s.life.get(child).unwrap();
    assert_eq!((l.sex, l.mother, l.father, l.generation, l.age(w.tick())), (sex, Some(f), Some(m), 1, 1));
    // On the mother's cell, carried by her; she nurses now.
    assert_eq!(s.pos.get(child), s.pos.get(f));
    assert_eq!(s.reproduction.get(child).unwrap().carried_by, Some(f));
    let mother_obs = obs_of(&w, f);
    assert_eq!((mother_obs.carrying, mother_obs.lactating, mother_obs.pregnant), (Some(child), true, false));
    let child_obs = obs_of(&w, child);
    assert_eq!((child_obs.carried_by, child_obs.life_stage), (Some(f), LifeStage::Infant));
    assert!(child_obs.size < 300);
    // Each allele of the child is one of its parents' (a mutation moves it a little).
    let (gm, gf) = (&s.life.get(f).unwrap().genome, &s.life.get(m).unwrap().genome);
    for (i, [a, b]) in l.genome.alleles.iter().enumerate() {
        let close = |x: u16, of: [u16; 2]| of.iter().any(|o| x.abs_diff(*o) <= life.genes[i].mutation_step);
        assert!(close(*a, gm.alleles[i]) && close(*b, gf.alleles[i]));
    }
    let r = s.reproduction.get(f).unwrap();
    assert_eq!((r.births, r.last_birth, r.pregnancy.is_none()), (1, Some(w.tick() - 1), true));
}

#[test]
fn twins_are_born_together_and_the_first_is_carried() {
    let mut c = fertile(calm_pair(6));
    c.catalog.life.twins = 1000;
    let (mut w, _) = genesis_fertile(c);
    let f = by_sex(&w, Sex::Female);
    conceive(&mut w);
    let events = give_birth(&mut w);
    let born: Vec<&Event> = events.iter().filter(|e| matches!(e.kind, EventKind::Born { .. })).collect();
    assert_eq!(born.len(), 2);
    assert!(born.iter().all(|e| matches!(e.kind, EventKind::Born { twin: true, .. })));
    let first = born[0].agent.unwrap();
    assert_eq!(w.state().reproduction.get(f).unwrap().carrying, Some(first));
    assert_eq!(w.state().reproduction.get(f).unwrap().nursing.len(), 2);
}

#[test]
fn nursing_keeps_an_infant_alive_and_without_it_the_infant_dies() {
    let mut c = fertile(calm_pair(7));
    // Hunger and thirst as usual; the adults are tended by the operator.
    let base = mvp(7).physiology;
    c.physiology.hunger_per_tick = base.hunger_per_tick;
    c.physiology.thirst_per_tick = base.thirst_per_tick;
    let (mut w, _) = genesis_fertile(c);
    let (f, m) = (by_sex(&w, Sex::Female), by_sex(&w, Sex::Male));
    conceive(&mut w);
    let events = give_birth(&mut w);
    let child = find(&events, |k| matches!(k, EventKind::Born { .. })).unwrap().agent.unwrap();
    let run = |mut w: World, nurse: bool, cried: &mut bool| -> (World, Vec<Event>) {
        let mut all = Vec::new();
        for _ in 0..10 * TICKS_PER_DAY {
            let mut inputs = idle(&w);
            if w.tick().is_multiple_of(600) {
                let mut id = w.tick() * 4;
                for agent in [f, m] {
                    for need in [Need::Hunger, Need::Thirst] {
                        id += 1;
                        inputs.commands.push(CommandEnvelope { id, command: WorldCommand::TendAgent { agent, need } });
                    }
                }
            }
            // Thirsty, it cries: its mother perceives the distress.
            if w.tick().is_multiple_of(600) && w.state().body.get(child).is_some_and(|b| b.thirst >= 500_000) {
                let o = obs_of(&w, f).others.into_iter().find(|o| o.id == child).unwrap();
                assert!(o.distress && o.carried);
                *cried = true;
            }
            if nurse && w.tick() % 180 < 3 {
                inputs.decisions.push(Decision { agent: f, action: Action::Nurse(child) });
            }
            let events = w.step(&inputs).unwrap();
            all.extend(events);
        }
        (w, all)
    };
    let mut cried = false;
    let (fed, _) = run(reload(&w), true, &mut cried);
    assert!(!cried);
    assert!(fed.state().body.contains(child), "a nursed infant lives");
    assert!(fed.state().body.get(child).unwrap().thirst < 500_000);
    let (hungry, events) = run(w, false, &mut cried);
    assert!(cried);
    assert!(!hungry.state().body.contains(child));
    let died = find(&events, |k| matches!(k, EventKind::Died { .. })).unwrap();
    assert_eq!(died.agent, Some(child));
    assert!(matches!(died.kind, EventKind::Died { cause: DeathCause::Dehydration | DeathCause::Starvation, .. }));
}

#[test]
fn a_carried_infant_moves_with_the_carrier() {
    let (mut w, _) = genesis_fertile(fertile(calm_pair(8)));
    let f = by_sex(&w, Sex::Female);
    conceive(&mut w);
    let events = give_birth(&mut w);
    let child = find(&events, |k| matches!(k, EventKind::Born { .. })).unwrap().agent.unwrap();
    let at = |w: &World, id| *w.state().pos.get(id).unwrap();
    // The infant cannot walk.
    let start = at(&w, child);
    for d in Dir::ALL {
        w.step(&acts(&w, &[(child, Action::Move(d))])).unwrap();
    }
    assert_eq!(at(&w, child), start);
    // The mother walks (a carrier stumbles now and then): the infant goes along.
    let walk = |w: &mut World, who: EntityId| {
        let from = at(w, who);
        for _ in 0..40 {
            for d in Dir::ALL {
                w.step(&acts(w, &[(who, Action::Move(d))])).unwrap();
                if at(w, who) != from {
                    return;
                }
            }
        }
        panic!("could not move");
    };
    walk(&mut w, f);
    assert_eq!(at(&w, child), at(&w, f));
    assert_ne!(at(&w, f), start);
    // Put down, it stays.
    w.step(&acts(&w, &[(f, Action::PutDown)])).unwrap();
    assert_eq!(w.state().reproduction.get(child).unwrap().carried_by, None);
    let here = at(&w, child);
    walk(&mut w, f);
    assert_eq!(at(&w, child), here);
    // Picked up again from beside it.
    w.step(&acts(&w, &[(f, Action::Carry(child))])).unwrap();
    assert_eq!(w.state().reproduction.get(f).unwrap().carrying, Some(child));
    assert_eq!(at(&w, child), at(&w, f));
}

/// The same inputs from the same state give the same world, whether it is
/// saved and reloaded on the way or not, through conception, pregnancy,
/// birth and nursing.
#[test]
fn a_reloaded_world_continues_exactly_across_conception_and_birth() {
    let mut c = fertile(calm_pair(9));
    let l = &mut c.catalog.life;
    l.gestation_days = 30;
    l.gestation_spread = 1;
    l.pregnancy_felt_days = 5;
    l.pregnancy_noticed_days = 10;
    l.pregnancy_visible_days = 15;
    c.catalog.life.miscarriage_ppm = 150;
    let (mut a, _) = genesis_fertile(c);
    let mut b = reload(&a);
    let (f, m) = (by_sex(&a, Sex::Female), by_sex(&a, Sex::Male));
    let script = |w: &World| {
        let mut list = vec![(f, Action::Mate(m)), (m, Action::Mate(f))];
        if let Some(child) = w.state().reproduction.get(f).and_then(|r| r.carrying) {
            list = vec![(
                f,
                if w.tick() % 120 < 2 { Action::Nurse(child) } else { Action::Move(Dir::ALL[(w.tick() % 8) as usize]) },
            )];
        }
        acts(w, &list)
    };
    let mut born = 0;
    while a.tick() < 33 * TICKS_PER_DAY {
        let inputs = script(&a);
        let ea = a.step(&inputs).unwrap();
        assert_eq!(ea, b.step(&inputs).unwrap());
        born += ea.iter().filter(|e| matches!(e.kind, EventKind::Born { .. })).count();
        if a.tick() % 997 == 0 {
            b = reload(&b);
            assert_eq!(a.state_hash(), b.state_hash());
        }
    }
    assert!(born >= 1);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.day_stats(), b.day_stats());
}

fn spawn(w: &mut World, sex: Sex, age: u16) -> EntityId {
    let at = *w.state().pos.get(by_sex(w, Sex::Female)).unwrap();
    let mut inputs = idle(w);
    inputs.commands.push(CommandEnvelope {
        id: w.tick() + 1000,
        command: WorldCommand::SpawnAgent { x: at.x, y: at.y, sex: Some(sex), age_years: Some(age) },
    });
    let events = w.step(&inputs).unwrap();
    find(&events, |k| matches!(k, EventKind::Spawned { .. })).and_then(|e| e.agent).expect("spawned")
}

/// Founders and agents the operator adds past the solid-food age were
/// weaned long ago: no `Weaned` event for them.
#[test]
fn only_a_child_of_nursing_age_is_weaned() {
    let (mut w, _) = World::genesis(mvp(7)).unwrap();
    assert!(w.state().reproduction.iter().all(|(_, r)| r.weaned), "founders start weaned");
    let adult = spawn(&mut w, Sex::Female, 30);
    let child = spawn(&mut w, Sex::Male, 1);
    let newborn = spawn(&mut w, Sex::Female, 0);
    let weaned = |w: &World, id| w.state().reproduction.get(id).unwrap().weaned;
    assert!(weaned(&w, adult) && weaned(&w, child) && !weaned(&w, newborn));
    // Age 0 is a newborn, not an infant of some months.
    assert_eq!(w.state().life.get(newborn).unwrap().age(w.tick()), 1);
    assert_eq!(w.state().life.get(adult).unwrap().age(w.tick()) / TICKS_PER_YEAR, 30);
    let mut seen = Vec::new();
    for _ in 0..2 * TICKS_PER_DAY {
        for e in w.step(&idle(&w)).unwrap() {
            if e.kind == EventKind::Weaned {
                seen.push(e.agent);
            }
        }
    }
    assert!(seen.is_empty(), "Weaned events in the first days: {seen:?}");
}
