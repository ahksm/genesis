use super::*;
use genesis_core::{CellObs, EventKind, LifeStage, NO_SPECIES, Sex, TICKS_PER_DAY, Temperament, TickInputs, World};

fn run(seed: u64, ticks: u64) -> (World, BrainV1, Vec<genesis_core::Event>) {
    let (mut world, mut events) = World::genesis(genesis_pack::mvp(seed)).unwrap();
    let mut brain = BrainV1::new(seed, 0);
    for _ in 0..ticks {
        let t = world.tick();
        let decisions = brain.decide_batch(t, &world.observations());
        events.extend(world.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap());
    }
    (world, brain, events)
}

#[test]
fn a_world_of_mind_v1_is_deterministic_over_days() {
    let (a, ba, _) = run(11, 3 * TICKS_PER_DAY);
    let (b, bb, _) = run(11, 3 * TICKS_PER_DAY);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(ba, bb);
    assert!(a.alive() > 0);
}

#[test]
fn a_restored_mind_decides_exactly_as_the_uninterrupted_one() {
    let (mut world, mut brain, _) = run(5, TICKS_PER_DAY + 300);
    let mut copy = BrainV1::new(5, 0);
    copy.restore(&brain.checkpoint()).unwrap();
    assert_eq!(copy, brain);
    for _ in 0..TICKS_PER_DAY {
        let t = world.tick();
        let obs = world.observations();
        let a = brain.decide_batch_explained(t, &obs);
        let b = copy.decide_batch_explained(t, &obs);
        assert_eq!(a, b);
        world.step(&TickInputs { tick: t, decisions: a.0, commands: vec![] }).unwrap();
    }
    // Another brain's checkpoint is refused.
    let v0 = crate::v0::BrainV0::new(5, 0);
    assert!(matches!(copy.restore(&v0.checkpoint()), Err(BrainError::WrongBrain(_))));
}

#[test]
fn agents_of_mind_v1_find_water_and_food_and_never_mate() {
    for seed in [1, 2, 3] {
        let (world, brain, events) = run(seed, 3 * TICKS_PER_DAY);
        let drank = events.iter().filter(|e| e.kind == EventKind::Drank).count();
        let ate = events.iter().filter(|e| matches!(e.kind, EventKind::Ate { .. })).count();
        let mated = events.iter().filter(|e| matches!(e.kind, EventKind::Mated { .. })).count();
        assert!(world.alive() >= 8, "seed {seed}: only {} alive", world.alive());
        assert!(drank > 100 && ate > 100, "seed {seed}: drank {drank}, ate {ate}");
        assert_eq!(mated, 0, "seed {seed}");
        assert!(brain.memory_summary(EntityId(1)).is_some_and(|m| m.water_places + m.food_places > 0));
    }
}

#[test]
fn every_decision_of_mind_v1_has_a_cause_that_names_its_drive() {
    let (mut world, _) = World::genesis(genesis_pack::mvp(7)).unwrap();
    let mut plain = BrainV1::new(7, 0);
    let mut told = BrainV1::new(7, 0);
    let mut rules = std::collections::BTreeSet::new();
    let mut fresh = 0;
    for _ in 0..2 * TICKS_PER_DAY {
        let t = world.tick();
        let obs = world.observations();
        let decisions = plain.decide_batch(t, &obs);
        let (same, causes) = told.decide_batch_explained(t, &obs);
        assert_eq!(decisions, same);
        assert_eq!(causes.len(), decisions.len());
        for (c, d) in causes.iter().zip(&decisions) {
            assert_ne!(c.rule, Rule::Unknown, "tick {t}");
            assert!(!matches!(d.action, Action::Mate(_)), "mind v1 never mates");
            rules.insert(c.rule);
            // A choice by the drives names the drive, its deviation, the
            // value and the runner-up; only innate and legacy behaviour
            // (v0's rules) may go without.
            match c.drive {
                Some(Drive::Valued { deviation, value, margin, .. }) => {
                    // Beyond 1000 ‰: past the top of the sense (see `drive::MOST`).
                    assert!(deviation <= 2000);
                    assert!(margin >= 0, "the chosen option is worth the most when chosen: {c:?}");
                    assert!(margin <= value.max(0) + 1_000_000, "{c:?}");
                    assert!(c.instead.is_some(), "{c:?}");
                    fresh += 1;
                }
                _ => assert!(c.rule.legacy_in_v1() || c.rule == Rule::V1Startled, "tick {t}: {c:?}"),
            }
        }
        world.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap();
    }
    assert_eq!(plain, told, "the cause record is not part of the memory");
    assert!(fresh > 0);
    let v1 = rules.iter().filter(|r| !r.legacy_in_v1()).count();
    assert!(v1 >= 6, "only {v1} options of v1 were chosen: {rules:?}");
}

/// A daylight view of radius 4 around (20, 20): dry, flat, bare land.
fn view_obs() -> Observation {
    let mut cells = Vec::new();
    for dy in -4..=4i8 {
        for dx in -4..=4i8 {
            cells.push(CellObs {
                dx,
                dy,
                elevation: 10,
                rugged: 0,
                water: false,
                water_depth_dm: 0,
                frozen: false,
                stagnant: false,
                snow: false,
                shade: false,
                species: NO_SPECIES,
                food: 0,
                food_seen: true,
            });
        }
    }
    Observation {
        agent: EntityId(1),
        tick: 10_000,
        x: 20,
        y: 20,
        elevation: 10,
        hunger: 50_000,
        thirst: 50_000,
        energy: 900_000,
        health: 1_000_000,
        core_temp: 370,
        felt_temp: 200,
        wet: 0,
        light: 1000,
        asleep: false,
        hormones: Default::default(),
        hands: [None, None],
        pieces_here: Vec::new(),
        stocks_here: Vec::new(),
        placed_here: Vec::new(),
        deaths_seen: Vec::new(),
        malaise: 0,
        pain: 0,
        fever: false,
        nausea: 0,
        sex: Sex::Female,
        life_stage: LifeStage::Adult,
        size: 1000,
        pregnant: false,
        lactating: false,
        carrying: None,
        carried_by: None,
        nursed_by: None,
        fed: None,
        mated: false,
        temperament: Temperament::default(),
        cells,
        others: Vec::new(),
        far: Vec::new(),
        heard: Vec::new(),
    }
}

fn decide(mind: &mut MindV1, obs: &Observation) -> (Action, Cause) {
    let mut rng = stream(1, 0, Subsystem::Brain, obs.agent.0, obs.tick);
    mind.decide(obs, &mut rng, (1, 0), &BrainNumbers::default(), &V1Numbers::default())
}

fn mind_with_water(at: (i32, i32)) -> MindV1 {
    let mut mind = MindV1::new(&V1Numbers::default());
    mind.v0.water.insert(at, 0);
    mind
}

#[test]
fn known_water_is_walked_to_when_thirsty_near_or_far() {
    // Water 40 cells away at 45 % thirst: worth the walk.
    let mut obs = view_obs();
    obs.thirst = 450_000;
    let (a, c) = decide(&mut mind_with_water((60, 20)), &obs);
    assert_eq!((a, c.rule), (Action::Move(Dir::E), Rule::V1GoToWater), "{c:?}");
    // Water 6 cells away is worth it at 15 %.
    obs.thirst = 150_000;
    let (a, c) = decide(&mut mind_with_water((26, 20)), &obs);
    assert_eq!((a, c.rule), (Action::Move(Dir::E), Rule::V1GoToWater), "{c:?}");
    let Some(Drive::Valued { need, deviation, value, margin, .. }) = c.drive else { panic!("{c:?}") };
    assert_eq!((need, deviation), (Need::Thirst, 150));
    assert!(value > 0 && margin > 0, "{c:?}");
    assert_eq!(c.target.map(|t| (t.x, t.y)), Some((26, 20)));
}

#[test]
fn it_drinks_within_reach_down_to_a_little_and_no_further() {
    let mut obs = view_obs();
    let water = obs.cells.iter_mut().find(|c| (c.dx, c.dy) == (1, 0)).unwrap();
    (water.water, water.water_depth_dm) = (true, 2);
    let mut mind = MindV1::new(&V1Numbers::default());
    obs.thirst = 300_000;
    let (a, c) = decide(&mut mind, &obs);
    assert_eq!((a, c.rule), (Action::Drink, Rule::V1DrinkHere));
    // Below the level where a tick gains less than its time: it stops.
    obs.thirst = 40_000;
    obs.tick += 1;
    let (a, c) = decide(&mut mind, &obs);
    assert_ne!(a, Action::Drink, "{c:?}");
}

#[test]
fn the_larger_deviation_is_corrected_first() {
    // Food underfoot and water beside it: the more deviated need wins.
    let mut obs = view_obs();
    let water = obs.cells.iter_mut().find(|c| (c.dx, c.dy) == (1, 0)).unwrap();
    (water.water, water.water_depth_dm) = (true, 2);
    let here = obs.cells.iter_mut().find(|c| (c.dx, c.dy) == (0, 0)).unwrap();
    (here.species, here.food) = (2, 20);
    obs.thirst = 500_000;
    obs.hunger = 300_000;
    let (a, _) = decide(&mut MindV1::new(&V1Numbers::default()), &obs);
    assert_eq!(a, Action::Drink);
    obs.thirst = 300_000;
    obs.hunger = 500_000;
    let (a, _) = decide(&mut MindV1::new(&V1Numbers::default()), &obs);
    assert_eq!(a, Action::Eat);
}

#[test]
fn an_option_under_way_holds_until_another_is_worth_more_by_the_margin() {
    let mut obs = view_obs();
    obs.thirst = 450_000;
    let mut mind = mind_with_water((40, 20));
    mind.v0.water.insert((20, 40), 0);
    let (_, c) = decide(&mut mind, &obs);
    let first = c.target.map(|t| (t.x, t.y)).unwrap();
    // Both are 20 cells away: the one under way is kept tick after tick.
    for k in 1..10 {
        obs.tick += 1;
        obs.thirst += 700;
        let (_, c) = decide(&mut mind, &obs);
        assert_eq!(c.target.map(|t| (t.x, t.y)), Some(first), "tick {k}");
        assert_eq!(c.rule, Rule::V1GoToWater);
    }
    // Much nearer water comes into sight: it is worth more by far.
    let water = obs.cells.iter_mut().find(|c| (c.dx, c.dy) == (3, 0)).unwrap();
    (water.water, water.water_depth_dm) = (true, 2);
    obs.tick += 1;
    let (_, c) = decide(&mut mind, &obs);
    assert_eq!(c.target.map(|t| (t.x, t.y)), Some((23, 20)));
}

#[test]
fn a_tired_agent_naps_by_day_and_wakes_rested() {
    let mut obs = view_obs();
    obs.energy = 300_000;
    let mut mind = MindV1::new(&V1Numbers::default());
    let (a, c) = decide(&mut mind, &obs);
    assert_eq!((a, c.rule), (Action::Sleep, Rule::V1Sleep), "{c:?}");
    // 70 % spent, felt 10 % less by day (the circadian process).
    let Some(Drive::Valued { need: Need::Fatigue, deviation: 600, .. }) = c.drive else { panic!("{c:?}") };
    // Asleep and still tired: it sleeps on; rested: it wakes.
    obs.asleep = true;
    obs.cells.clear();
    obs.tick += 1;
    let (a, c) = decide(&mut mind, &obs);
    assert_eq!((a, c.rule), (Action::Sleep, Rule::V1KeepSleeping));
    obs.energy = 995_000;
    obs.tick += 1;
    let (a, c) = decide(&mut mind, &obs);
    assert_eq!((a, c.rule), (Action::Idle, Rule::V1Wake), "{c:?}");
    // A rested agent does not lie down by day.
    let mut obs = view_obs();
    obs.energy = 900_000;
    let (a, _) = decide(&mut MindV1::new(&V1Numbers::default()), &obs);
    assert_ne!(a, Action::Sleep);
}

#[test]
fn pain_and_malaise_make_moving_about_not_worth_it() {
    let mut obs = view_obs();
    let (a, c) = decide(&mut MindV1::new(&V1Numbers::default()), &obs);
    assert!(matches!(a, Action::Move(_)), "well, it moves about: {c:?}");
    // Unwell, it does not walk about: the malaise felt with each tick of
    // moving costs more than company gives.
    obs.malaise = 700;
    let (a, c) = decide(&mut MindV1::new(&V1Numbers::default()), &obs);
    assert_eq!(a, Action::Rest, "{c:?}");
    // In pain it keeps still too.
    obs.malaise = 0;
    obs.pain = 800;
    let (a, c) = decide(&mut MindV1::new(&V1Numbers::default()), &obs);
    assert_eq!(a, Action::Rest, "{c:?}");
}

#[test]
fn a_wounded_agent_does_not_walk_far_for_a_small_need() {
    // Water 40 cells away at 25 % thirst: worth the walk when well, not
    // with a wound that hurts at every step (movement-evoked pain).
    let mut obs = view_obs();
    obs.thirst = 250_000;
    let (a, c) = decide(&mut mind_with_water((60, 20)), &obs);
    assert_eq!((a, c.rule), (Action::Move(Dir::E), Rule::V1GoToWater), "{c:?}");
    obs.pain = 800;
    let (a, c) = decide(&mut mind_with_water((60, 20)), &obs);
    assert_ne!(c.rule, Rule::V1GoToWater, "{a:?} {c:?}");
    // Very thirsty, it goes all the same.
    obs.thirst = 700_000;
    let (a, c) = decide(&mut mind_with_water((60, 20)), &obs);
    assert_eq!((a, c.rule), (Action::Move(Dir::E), Rule::V1GoToWater), "{c:?}");
}

#[test]
fn heat_sends_it_to_the_shade() {
    let mut obs = view_obs();
    obs.felt_temp = 360;
    obs.core_temp = 376;
    let shade = obs.cells.iter_mut().find(|c| (c.dx, c.dy) == (2, 0)).unwrap();
    shade.shade = true;
    let (a, c) = decide(&mut MindV1::new(&V1Numbers::default()), &obs);
    assert_eq!((a, c.rule), (Action::Move(Dir::E), Rule::V1SeekCool), "{c:?}");
    let Some(Drive::Valued { need: Need::Heat, .. }) = c.drive else { panic!("{c:?}") };
}

#[test]
fn the_numbers_of_mind_v1_are_in_its_registry_and_checked() {
    let mut brain = BrainV1::new(1, 0);
    let names: Vec<&str> = brain.number_defs().iter().map(|d| d.name).collect();
    assert!(names.contains(&"brain.meal_gap"), "v0's learning about food is part of it");
    assert!(names.contains(&"brain.v1.weight_thirst"));
    for d in brain.number_defs() {
        assert!(d.min <= d.default && d.default <= d.max, "{}", d.name);
    }
    assert_eq!(*brain.numbers(), V1Numbers::default());
    let set = |name: &str, value: i64| Override { name: name.into(), value };
    brain.set_numbers(&[set("brain.v1.drive_exponent", 1), set("brain.meal_gap", 30)]).unwrap();
    assert_eq!(brain.numbers().exponent, 1);
    assert_eq!(brain.v0_numbers.meal_gap, 30);
    assert!(brain.set_numbers(&[set("brain.v1.drive_exponent", 3)]).is_err());
    assert!(brain.set_numbers(&[set("brain.v1.nothing", 3)]).is_err());
}

#[test]
fn the_circadian_process_keeps_it_awake_by_day_and_lets_it_sleep_in_the_dark() {
    // A quarter of its energy spent: by day it stays up; in the dark the
    // same body is felt sleepier, and it settles for the night.
    let decide_in = |light: u16| {
        let mut obs = view_obs();
        obs.energy = 650_000;
        obs.light = light;
        decide(&mut MindV1::new(&V1Numbers::default()), &obs)
    };
    let (a, c) = decide_in(700);
    assert!(!matches!(c.rule, Rule::V1Sleep | Rule::V1Night) && a != Action::Sleep, "{c:?}");
    let (_, c) = decide_in(100);
    assert!(matches!(c.rule, Rule::V1Night | Rule::V1Sleep | Rule::SleepHere) || c.rule.legacy_in_v1(), "{c:?}");
    let Some(Drive::Valued { need: Need::Fatigue, deviation: 450, .. }) = c.drive else { panic!("{c:?}") };
}
