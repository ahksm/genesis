//! The number registry of the core: defaults, application, errors.

use genesis_core::numbers::*;
use genesis_core::{Physiology, WorldConfig};

#[test]
fn defaults_are_the_rules_of_today() {
    assert_eq!(find(WORLD_NUMBERS, "body.energy_per_step").unwrap().default, 150);
    assert_eq!(
        find(WORLD_NUMBERS, "body.energy_per_step").unwrap().default,
        i64::from(Physiology::default().energy_per_step)
    );
    assert_eq!(
        RuleNumbers::default(),
        RuleNumbers {
            hunger_per_step: 0,
            gather_permille: 1000,
            near_radius: 1,
            hand_max_g: 3000,
            knap: genesis_core::knap::KnapNumbers {
                flake_k_milli: 5000,
                fracture_factor: 100,
                swing_mm_s: 6000,
                error_deg: 10,
                error_pd_permille: 300,
            },
            work: genesis_core::work::WorkNumbers {
                cut_um_per_tick: 1000,
                sharp_um: 5,
                angle_limit_deg: 70,
                wear_permille: 100,
                break_force_n: 600,
                break_span_mm: 500,
            },
            act: genesis_core::act::ActNumbers {
                see_error_deg: 15,
                see_error_pd_permille: 500,
                skill_floor_permille: 300,
                skill_half_blows: 200,
            },
            dig_bare_permille: 1000,
            dig_stick_min_mm: 400,
        }
    );
    let e = Physiology::default().endocrine;
    assert_eq!((e.balance_days, e.follicular_days, e.menopause_years), (60, 17, 50));
}

#[test]
fn every_number_is_applied_and_listed() {
    let config = WorldConfig::new(1, genesis_pack::mvp(1).catalog);
    for def in WORLD_NUMBERS {
        assert!(def.name.contains('.') && def.name == def.name.to_lowercase(), "{}", def.name);
        assert!(def.min <= def.default && def.default <= def.max, "{}", def.name);
        assert!(def.source.starts_with("docs/"), "{}", def.name);
        // The default applied changes nothing; another value is seen.
        let mut c = config.clone();
        let n = apply_world(&[Override { name: def.name.into(), value: def.default }], &mut c).unwrap();
        assert_eq!((&c, n), (&config, RuleNumbers::default()), "{}", def.name);
        let other = if def.default < def.max { def.default + 1 } else { def.default - 1 };
        let n = apply_world(&[Override { name: def.name.into(), value: other }], &mut c).unwrap();
        let values = world_values(&c, &n);
        assert_eq!(values.iter().find(|(name, _)| *name == def.name).unwrap().1, other, "{}", def.name);
    }
    assert_eq!(world_values(&config, &RuleNumbers::default()).len(), WORLD_NUMBERS.len());
}

#[test]
fn bad_overrides_are_refused_in_russian() {
    let mut c = WorldConfig::new(1, genesis_pack::mvp(1).catalog);
    let e = apply_world(&[Override { name: "world.far".into(), value: 1 }], &mut c).unwrap_err();
    assert!(e.contains("неизвестное число «world.far»"), "{e}");
    let e = apply_world(&[Override { name: "world.near_radius".into(), value: 9 }], &mut c).unwrap_err();
    assert!(e.contains("от 0 до 4"), "{e}");
    assert!(parse_assignment("world.near_radius").unwrap_err().contains("имя=значение"));
    assert!(parse_assignment("world.near_radius=1.5").unwrap_err().contains("целым"));
    assert_eq!(
        parse_assignment(" body.hunger_per_step = 1_200 ").unwrap(),
        Override { name: "body.hunger_per_step".into(), value: 1200 }
    );
    let twice = [
        Override { name: "world.near_radius".into(), value: 0 },
        Override { name: "world.near_radius".into(), value: 2 },
    ];
    assert!(normalize(WORLD_NUMBERS, &twice).unwrap_err().contains("дважды"));
    let set = [
        Override { name: "world.near_radius".into(), value: 0 },
        Override { name: "body.hunger_per_step".into(), value: 0 },
        Override { name: "body.energy_per_step".into(), value: 200 },
    ];
    // Sorted, defaults dropped.
    let names: Vec<_> = normalize(WORLD_NUMBERS, &set).unwrap().into_iter().map(|o| o.name).collect();
    assert_eq!(names, ["body.energy_per_step", "world.near_radius"]);
}

use genesis_core::{Action, Decision, Dir, TickInputs, World};

/// A world whose agents walk about for `ticks`, turning every half hour.
fn walk(numbers: Option<RuleNumbers>, ticks: u64) -> World {
    let (world, _) = World::genesis(genesis_pack::mvp(1)).unwrap();
    let mut world = match numbers {
        Some(n) => world.with_numbers(n),
        None => world,
    };
    for t in 0..ticks {
        let dir = Dir::ALL[(t / 30 % 8) as usize];
        let decisions = world.state().body.ids().map(|agent| Decision { agent, action: Action::Move(dir) }).collect();
        world.step(&TickInputs { tick: t, decisions, commands: Vec::new() }).unwrap();
    }
    world
}

#[test]
fn default_numbers_are_the_world_of_before() {
    let plain = walk(None, 0);
    let set = walk(Some(RuleNumbers::default()), 0);
    assert_eq!(plain.state_hash(), set.state_hash());
    assert_eq!(walk(None, 90).state_hash(), walk(Some(RuleNumbers::default()), 90).state_hash());
}

#[test]
fn an_override_is_bound_into_the_hash_and_read_by_the_rules() {
    let costly = RuleNumbers { hunger_per_step: 1_000, ..RuleNumbers::default() };
    // Another number is another world from tick 0 on.
    assert_ne!(walk(None, 0).state_hash(), walk(Some(costly), 0).state_hash());
    let hunger = |w: &World| w.state().body.iter().map(|(_, b)| u64::from(b.hunger)).sum::<u64>();
    let (usual, walked) = (walk(None, 120), walk(Some(costly), 120));
    assert_eq!(walked.numbers(), &costly);
    // Ten agents, most of their 120 steps taken: far more hunger.
    assert!(hunger(&walked) > hunger(&usual) + 500_000, "{} vs {}", hunger(&walked), hunger(&usual));
}
