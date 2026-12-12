//! The world's rules, with the built-in data pack.

use genesis_core::world::{MAX_AGENTS, WorldError};
use genesis_core::*;
use genesis_pack::mvp;

fn idle(world: &World) -> TickInputs {
    TickInputs { tick: world.tick(), ..Default::default() }
}

fn with_command(w: &World, id: u64, command: WorldCommand) -> TickInputs {
    TickInputs { tick: w.tick(), commands: vec![CommandEnvelope { id, command }], ..Default::default() }
}

fn with_decision(w: &World, agent: EntityId, action: Action) -> TickInputs {
    TickInputs { tick: w.tick(), decisions: vec![Decision { agent, action }], ..Default::default() }
}

fn rejected(events: &[Event], id: u64) -> Option<RejectReason> {
    events.iter().find_map(|e| match e.kind {
        EventKind::CommandRejected { command_id, reason } if command_id == id => Some(reason),
        _ => None,
    })
}

fn applied_cells(events: &[Event], id: u64) -> Option<u32> {
    events.iter().find_map(|e| match e.kind {
        EventKind::CommandApplied { command_id, cells } if command_id == id => Some(cells),
        _ => None,
    })
}

/// The patches of the census window (at the start: the start window of
/// 2 × 2 chunks), row by row.
fn cells(w: &World) -> Vec<(i32, i32)> {
    let c = w.state().census;
    let (x0, y0) = (c.cx * CHUNK, c.cy * CHUNK);
    (y0..y0 + START_SIDE).flat_map(|y| (x0..x0 + START_SIDE).map(move |x| (x, y))).collect()
}

/// A world on flat dry land without plants.
fn flat_world() -> World {
    World::with_source(mvp(5), Box::new(FlatSource::new(120)), ChunkPos { cy: -1, cx: -1 }).unwrap().0
}

fn land_and_water(w: &World) -> ((i32, i32), (i32, i32)) {
    let all = cells(w);
    let land = *all.iter().find(|(x, y)| !w.is_water(*x, *y)).unwrap();
    let water = *all.iter().find(|(x, y)| w.water_depth(*x, *y) > WADE_DEPTH).unwrap();
    (land, water)
}

const WADE_DEPTH: u8 = genesis_core::world::WADE_DEPTH_DM;

#[test]
fn genesis_is_deterministic() {
    let (a, ea) = World::genesis(mvp(42)).unwrap();
    let (b, eb) = World::genesis(mvp(42)).unwrap();
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(ea, eb);
    assert_eq!(a.alive(), 10);
    let (c, _) = World::genesis(mvp(43)).unwrap();
    assert_ne!(a.state_hash(), c.state_hash());
    // The catalog is part of the hash.
    let mut config = mvp(42);
    config.catalog.plants[0].food.hunger_relief += 1;
    let (d, _) = World::genesis(config).unwrap();
    assert_ne!(a.state_hash(), d.state_hash());
    // The calendar starts on 1 April, 06:00.
    let t = a.time();
    assert_eq!((t.month, t.day, t.hour, t.season), (4, 1, 6, Season::Spring));
}

#[test]
fn rejects_wrong_tick_and_bad_config() {
    let (mut w, _) = World::genesis(mvp(1)).unwrap();
    let err = w.step(&TickInputs { tick: 5, ..Default::default() }).unwrap_err();
    assert_eq!(err, WorldError::TickMismatch { expected: 0, got: 5 });
    let mut config = mvp(1);
    config.climate = "tropical".into();
    let Err(WorldError::BadConfig(m)) = World::genesis(config) else { panic!() };
    assert!(m.contains("нет климата «tropical»"), "{m}");
}

#[test]
fn idle_agents_die_of_thirst_with_a_cause() {
    let (mut w, _) = World::genesis(mvp(3)).unwrap();
    let mut deaths = Vec::new();
    let mut all = Vec::new();
    for _ in 0..4 * TICKS_PER_DAY {
        let events = w.step(&idle(&w)).unwrap();
        all.extend(events.clone());
        deaths.extend(events.into_iter().filter(|e| matches!(e.kind, EventKind::Died { .. })));
    }
    assert_eq!(w.alive(), 0);
    assert_eq!(deaths.len(), 10);
    for d in &deaths {
        assert!(matches!(d.kind, EventKind::Died { cause: DeathCause::Dehydration, .. }), "{d:?}");
        let cause = d.cause.expect("death links to its cause");
        let c = all.iter().find(|e| e.id == cause).unwrap();
        assert_eq!(c.kind, EventKind::NeedCritical { need: Need::Thirst });
    }
}

#[test]
fn state_roundtrip_continues_identically() {
    let (mut a, _) = World::genesis(mvp(9)).unwrap();
    for _ in 0..500 {
        a.step(&idle(&a)).unwrap();
    }
    let bytes = postcard::to_allocvec(a.state()).unwrap();
    let state: WorldState = postcard::from_bytes(&bytes).unwrap();
    let mut b = World::from_state(a.config().clone(), state).unwrap();
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.now(), b.now());
    for _ in 0..500 {
        let ea = a.step(&idle(&a)).unwrap();
        let eb = b.step(&idle(&b)).unwrap();
        assert_eq!(ea, eb);
    }
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn plant_records_are_part_of_the_state_hash() {
    let (mut a, _) = World::genesis(mvp(9)).unwrap();
    a.step(&idle(&a)).unwrap();
    let mut state = a.state().clone();
    let chunk = state.census;
    state.chunks.entry(chunk).or_default().plants.insert(7, PlantRecord { eaten: None, extra: 3 });
    let b = World::from_state(a.config().clone(), state).unwrap();
    assert_ne!(a.state_hash(), b.state_hash());
}

#[test]
fn eating_takes_operator_food_first_and_then_the_plant() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    let id = EntityId(1);
    let p = *w.state().pos.get(id).unwrap();
    let plant_before = w.plant_at(p.x, p.y).1;
    w.step(&with_command(&w, 1, WorldCommand::AddFood { x: p.x, y: p.y, radius: 0, units: 5 })).unwrap();
    let before = w.food_at(p.x, p.y);
    assert!(before >= 5);
    let hunger0 = w.state().body.get(id).unwrap().hunger;
    let events = w.step(&with_decision(&w, id, Action::Eat)).unwrap();
    assert!(events.iter().any(|e| e.kind == EventKind::Ate { units: 1 }));
    assert_eq!(w.food_at(p.x, p.y), before - 1);
    assert_eq!(w.plant_at(p.x, p.y).1, plant_before, "operator food goes first");
    assert!(w.state().body.get(id).unwrap().hunger < hunger0);
    let n = w.config().catalog.plants.len();
    assert_eq!(w.state().eaten[n], 1);
}

/// A cell with a plant of `species` that has food now, and its position.
fn cell_with(w: &World, species: &str) -> Option<(i32, i32)> {
    let sp = w.config().catalog.plant_index(species).unwrap();
    cells(w).into_iter().find(|(x, y)| {
        let (s, units) = w.plant_at(*x, *y);
        s == sp && units > 0
    })
}

#[test]
fn eating_a_plant_takes_from_it_and_it_comes_back() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    // Greens grow in spring: the world starts on 1 April.
    let sp = w.config().catalog.plant_index("greens").unwrap();
    // The richest greens: they grow back fastest.
    let (x, y) = cells(&w)
        .into_iter()
        .filter(|(x, y)| w.plant_at(*x, *y).0 == sp)
        .max_by_key(|(x, y)| (w.patch(*x, *y).richness, *y, *x))
        .expect("greens in April");
    w.step(&with_command(&w, 1, WorldCommand::SpawnAgent { x, y, sex: None, age_years: None })).unwrap();
    let id = EntityId(w.state().next_entity - 1);
    let full = w.plant_at(x, y).1;
    for _ in 0..full {
        w.step(&with_decision(&w, id, Action::Eat)).unwrap();
    }
    assert!(w.plant_at(x, y).1 < full);
    assert_eq!(w.state().eaten[usize::from(sp)], u64::from(full - w.plant_at(x, y).1));
    assert!(w.record_at(x, y).is_some());
    let (chunk, li) = chunk_of(Pos { x, y });
    assert!(w.state().chunks[&chunk].plants.contains_key(&li));
    // Regrows over days.
    let low = w.plant_at(x, y).1;
    for _ in 0..5 * TICKS_PER_DAY {
        w.step(&idle(&w)).unwrap();
    }
    assert!(w.plant_at(x, y).1 > low);
}

#[test]
fn roots_are_dug_slowly_by_hand() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    let (x, y) = cell_with(&w, "roots").expect("roots");
    w.step(&with_command(&w, 1, WorldCommand::SpawnAgent { x, y, sex: None, age_years: None })).unwrap();
    let id = EntityId(w.state().next_entity - 1);
    let mut bites = 0;
    for _ in 0..40 {
        let events = w.step(&with_decision(&w, id, Action::Eat)).unwrap();
        bites += events.iter().filter(|e| matches!(e.kind, EventKind::Ate { .. })).count();
    }
    assert!((1..30).contains(&bites), "bites {bites}");
}

#[test]
fn deep_water_blocks_walking_and_the_ground_has_no_edge() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    let id = EntityId(1);
    for _ in 0..300 {
        w.step(&with_decision(&w, id, Action::Move(Dir::W))).unwrap();
        let p = *w.state().pos.get(id).unwrap();
        assert!(w.water_depth(p.x, p.y) <= WADE_DEPTH);
    }
    // On dry land nothing stops a walker: it leaves the start window and
    // three more chunks behind, and what it sees is always the full square.
    let mut w = flat_world();
    let from = *w.state().pos.get(id).unwrap();
    for _ in 0..400 {
        w.step(&with_decision(&w, id, Action::Move(Dir::NW))).unwrap();
        let seen = w.observe(id).unwrap();
        assert!([9, 25, 81].contains(&seen.cells.len()), "{} patches in sight", seen.cells.len());
    }
    let p = *w.state().pos.get(id).unwrap();
    assert_eq!((p.x, p.y), (from.x - 400, from.y - 400));
    assert!(p.x < -CHUNK && p.y < -CHUNK);
}

#[test]
fn nothing_goes_beyond_the_coordinate_limit() {
    let mut w = flat_world();
    let spawn = |x, y| WorldCommand::SpawnAgent { x, y, sex: None, age_years: None };
    let events = w.step(&with_command(&w, 1, spawn(MAX_COORD, -MAX_COORD))).unwrap();
    assert_eq!(rejected(&events, 1), None);
    let id = EntityId(w.state().next_entity - 1);
    for dir in [Dir::E, Dir::N, Dir::NE] {
        w.step(&with_decision(&w, id, Action::Move(dir))).unwrap();
        assert_eq!(*w.state().pos.get(id).unwrap(), Pos { x: MAX_COORD, y: -MAX_COORD }, "{dir:?}");
    }
    w.step(&with_decision(&w, id, Action::Move(Dir::SW))).unwrap();
    assert_eq!(*w.state().pos.get(id).unwrap(), Pos { x: MAX_COORD - 1, y: -MAX_COORD + 1 });
    let commands = [
        spawn(MAX_COORD + 1, 0),
        spawn(0, -MAX_COORD - 1),
        WorldCommand::AddFood { x: i32::MIN, y: 0, radius: 1, units: 5 },
        WorldCommand::ClearFood { x: 0, y: i32::MAX, radius: 1 },
    ];
    for (i, command) in commands.into_iter().enumerate() {
        let events = w.step(&with_command(&w, 10 + i as u64, command)).unwrap();
        assert_eq!(rejected(&events, 10 + i as u64), Some(RejectReason::OutOfBounds));
    }
    // A command at the limit works, and reaches a little beyond it.
    let add = WorldCommand::AddFood { x: -MAX_COORD, y: MAX_COORD, radius: 2, units: 5 };
    let events = w.step(&with_command(&w, 20, add)).unwrap();
    assert_eq!(applied_cells(&events, 20), Some(25));
    assert_eq!(w.food_at(-MAX_COORD - 2, MAX_COORD + 2), 5);
    // The saved state comes back, the far chunks included.
    let state: WorldState = postcard::from_bytes(&postcard::to_allocvec(w.state()).unwrap()).unwrap();
    let source = Box::new(FlatSource::new(120));
    let again = World::from_state_with_source(w.config().clone(), source, state).unwrap();
    assert_eq!(again.state_hash(), w.state_hash());
}

#[test]
fn clear_food_empties_land_cells() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    let p = *w.state().pos.get(EntityId(1)).unwrap();
    w.step(&with_command(&w, 1, WorldCommand::AddFood { x: p.x, y: p.y, radius: 3, units: 40 })).unwrap();
    let events = w.step(&with_command(&w, 2, WorldCommand::ClearFood { x: p.x, y: p.y, radius: 3 })).unwrap();
    let land: Vec<(i32, i32)> = (-3..=3)
        .flat_map(|dy| (-3..=3).map(move |dx| (p.x + dx, p.y + dy)))
        .filter(|(x, y)| !w.is_water(*x, *y))
        .collect();
    assert!(!land.is_empty());
    assert_eq!(applied_cells(&events, 2), Some(land.len() as u32));
    for (x, y) in &land {
        assert_eq!(w.food_at(*x, *y), 0, "({x}, {y})");
    }
    let events = w.step(&with_command(&w, 3, WorldCommand::ClearFood { x: p.x, y: p.y, radius: 17 })).unwrap();
    assert_eq!(rejected(&events, 3), Some(RejectReason::OutOfRange));
    let events = w.step(&with_command(&w, 4, WorldCommand::ClearFood { x: MAX_COORD + 1, y: 0, radius: 1 })).unwrap();
    assert_eq!(rejected(&events, 4), Some(RejectReason::OutOfBounds));
}

#[test]
fn spawn_agent_adds_a_founder_like_body() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    for _ in 0..30 {
        w.step(&idle(&w)).unwrap();
    }
    let ((x, y), water) = land_and_water(&w);
    let id = EntityId(w.state().next_entity);
    let tick = w.tick();
    let events = w.step(&with_command(&w, 1, WorldCommand::SpawnAgent { x, y, sex: None, age_years: None })).unwrap();
    let spawned = events.iter().find(|e| e.kind == EventKind::Spawned { x, y }).unwrap();
    assert_eq!((spawned.agent, spawned.cause), (Some(id), None));
    assert_eq!(applied_cells(&events, 1), Some(0));
    let applied = events.iter().position(|e| matches!(e.kind, EventKind::CommandApplied { .. })).unwrap();
    assert!(events.iter().position(|e| e.id == spawned.id).unwrap() < applied);
    assert_eq!(w.alive(), 11);
    assert_eq!(*w.state().pos.get(id).unwrap(), Pos { x, y });
    let life = w.state().life.get(id).unwrap();
    assert_eq!((life.born, life.generation), (tick, 0));
    // An adult of the founders' ages.
    assert!((16..=35).contains(&(life.age(tick) / TICKS_PER_YEAR)), "{life:?}");
    assert_eq!(w.state().health.get(id), Some(&Health::default()));
    assert_eq!(w.state().activity.get(id), Some(&Activity::Awake));
    let phys = &w.config().physiology;
    let body = w.state().body.get(id).unwrap();
    // One tick of metabolism has passed (plus shivering on a cool morning).
    assert!(body.hunger >= 200_000 + phys.hunger_per_tick);
    assert_eq!(body.energy, 900_000 - phys.energy_awake_per_tick);
    assert_eq!(body.health, NEED_MAX);
    assert!((36_900..=37_100).contains(&body.core));
    assert!(w.observe(id).is_some());

    let events = w
        .step(&with_command(&w, 2, WorldCommand::SpawnAgent { x: water.0, y: water.1, sex: None, age_years: None }))
        .unwrap();
    assert_eq!(rejected(&events, 2), Some(RejectReason::NotLand));
    let events = w
        .step(&with_command(&w, 3, WorldCommand::SpawnAgent { x: -MAX_COORD - 1, y: 5, sex: None, age_years: None }))
        .unwrap();
    assert_eq!(rejected(&events, 3), Some(RejectReason::OutOfBounds));
    assert_eq!(w.alive(), 11);
    assert_eq!(w.state().next_entity, id.0 + 1);
}

#[test]
fn spawn_agent_stops_at_the_limit() {
    let mut config = mvp(5);
    config.agent_count = MAX_AGENTS as u32;
    let (mut w, _) = World::genesis(config).unwrap();
    let ((x, y), _) = land_and_water(&w);
    let events = w.step(&with_command(&w, 1, WorldCommand::SpawnAgent { x, y, sex: None, age_years: None })).unwrap();
    assert_eq!(rejected(&events, 1), Some(RejectReason::TooMany));
    assert_eq!(w.alive(), MAX_AGENTS);
}

#[test]
fn tend_agent_relieves_a_need() {
    let (mut w, _) = World::genesis(mvp(3)).unwrap();
    let id = EntityId(1);
    // Idle agents get critically thirsty within a day.
    let mut critical = None;
    while critical.is_none() {
        let events = w.step(&idle(&w)).unwrap();
        critical = events
            .iter()
            .find(|e| e.agent == Some(id) && e.kind == EventKind::NeedCritical { need: Need::Thirst })
            .map(|e| e.id);
    }
    assert_eq!(w.state().body.get(id).unwrap().critical[Need::Thirst.index()], critical);

    let tend = |need| WorldCommand::TendAgent { agent: id, need };
    let events = w.step(&with_command(&w, 1, tend(Need::Thirst))).unwrap();
    let relieved = events.iter().find(|e| e.kind == EventKind::NeedRelieved { need: Need::Thirst }).unwrap();
    assert_eq!((relieved.agent, relieved.cause), (Some(id), None));
    assert_eq!(applied_cells(&events, 1), Some(0));
    let phys = w.config().physiology.clone();
    let body = w.state().body.get(id).unwrap();
    // Metabolism of the tick (by its metabolism gene), perhaps with a little sweat.
    assert!(body.thirst > 0 && body.thirst < 10 * phys.thirst_per_tick);
    assert_eq!(body.critical[Need::Thirst.index()], None);

    // A need that is not critical is relieved quietly.
    let events = w.step(&with_command(&w, 2, tend(Need::Hunger))).unwrap();
    assert!(!events.iter().any(|e| matches!(e.kind, EventKind::NeedRelieved { .. })));
    assert!(w.state().body.get(id).unwrap().hunger < 1000);

    // Rested while asleep: it keeps sleeping.
    let sleep = Decision { agent: id, action: Action::Sleep };
    w.step(&TickInputs { tick: w.tick(), decisions: vec![sleep], ..Default::default() }).unwrap();
    let mut inputs = with_command(&w, 3, tend(Need::Energy));
    inputs.decisions = vec![sleep];
    w.step(&inputs).unwrap();
    let body = w.state().body.get(id).unwrap();
    assert_eq!(body.energy, NEED_MAX);
    assert!(matches!(w.state().activity.get(id), Some(Activity::Asleep { .. })));

    let events =
        w.step(&with_command(&w, 4, WorldCommand::TendAgent { agent: EntityId(999), need: Need::Hunger })).unwrap();
    assert_eq!(rejected(&events, 4), Some(RejectReason::NoSuchAgent));
    // The dead cannot be tended.
    while w.alive() > 1 {
        w.step(&idle(&w)).unwrap();
    }
    let dead = w.state().dead[0].id;
    let events = w.step(&with_command(&w, 5, WorldCommand::TendAgent { agent: dead, need: Need::Thirst })).unwrap();
    assert_eq!(rejected(&events, 5), Some(RejectReason::NoSuchAgent));
}

#[test]
fn commands_work_on_ground_nobody_is_near_and_neither_wake_nor_discover_it() {
    let mut w = flat_world();
    let far = ChunkPos { cy: -40, cx: 70 };
    let (x, y) = (far.cx * CHUNK + 5, far.cy * CHUNK + 60);
    let discovered = w.state().discovered.clone();
    let active: Vec<ChunkPos> = w.active_chunks().collect();
    let events = w.step(&with_command(&w, 7, WorldCommand::AddFood { x, y, radius: 5, units: 9 })).unwrap();
    assert_eq!(applied_cells(&events, 7), Some(121));
    assert_eq!(w.food_at(x, y), 9);
    // Negative coordinates are ground like any other.
    let events = w.step(&with_command(&w, 8, WorldCommand::AddFood { x: -1, y: -700, radius: 0, units: 5 })).unwrap();
    assert_eq!(applied_cells(&events, 8), Some(1));
    assert_eq!(w.food_at(-1, -700), 5);
    // The square of the first command lies across two chunks.
    assert!(w.state().chunks.contains_key(&far) && w.state().chunks.contains_key(&ChunkPos { cy: far.cy + 1, ..far }));
    assert_eq!(w.state().chunks.len(), 3);
    assert_eq!(w.state().discovered, discovered);
    assert_eq!(w.active_chunks().collect::<Vec<_>>(), active);
    assert!(events.iter().all(|e| !matches!(e.kind, EventKind::ChunkDiscovered { .. })));
}

#[test]
fn the_ground_is_a_pure_function_of_the_config_and_the_start_is_like_the_old_map() {
    let (w, _) = World::genesis(mvp(7)).unwrap();
    let (again, _) = World::genesis(mvp(7)).unwrap();
    let all = cells(&w);
    let patches: Vec<Patch> = all.iter().map(|(x, y)| w.patch(*x, *y)).collect();
    assert!(all.iter().zip(&patches).all(|((x, y), p)| again.patch(*x, *y) == *p));
    let n = patches.len();
    let basin = patches.iter().filter(|p| p.basin > 0).count() * 100 / n;
    assert!((4..=14).contains(&basin), "basin share {basin}%");
    // Every species of the pack grows somewhere; grass covers the most land.
    let catalog = &w.config().catalog;
    let count = |sp: u16| patches.iter().filter(|p| p.species == sp).count();
    for (i, p) in catalog.plants.iter().enumerate() {
        assert!(count(i as u16) > 20, "{}: {}", p.id, count(i as u16));
    }
    let grass = count(catalog.plant_index("grass").unwrap());
    assert!(catalog.plants.iter().enumerate().all(|(i, _)| count(i as u16) <= grass));
    assert!(patches.iter().all(|p| p.basin == 0 || p.species == NO_SPECIES));
    let (other, _) = World::genesis(mvp(8)).unwrap();
    assert!(all.iter().zip(&patches).any(|((x, y), p)| other.patch(*x, *y).elevation != p.elevation));
    // The founders stand around the start, on land, inside the window.
    for (w, max) in [(w, 6), (World::genesis(mvp(7).with_preset(Preset::Pair)).unwrap().0, 1)] {
        let (start, window) = (w.state().start, w.state().census);
        assert_eq!(w.alive(), w.config().agent_count as usize);
        for (id, p) in w.state().pos.iter() {
            assert!((p.x - start.x).abs() <= max && (p.y - start.y).abs() <= max, "{id}: {p:?} from {start:?}");
            assert!(!w.is_water(p.x, p.y));
        }
        assert!((0..START_SIDE).contains(&(start.x - window.cx * CHUNK)));
        assert!((0..START_SIDE).contains(&(start.y - window.cy * CHUNK)));
    }
}

#[test]
fn every_seed_starts_with_about_the_same_richness_of_each_species() {
    // Where a species grows depends on the seed; how much of it there is
    // on the ground as a whole, on the catalog. A start window is chosen
    // to hold 75–125 % of every species' target.
    for seed in [1, 3, 42] {
        let (w, _) = World::genesis(mvp(seed)).unwrap();
        let patches: Vec<Patch> = cells(&w).iter().map(|(x, y)| w.patch(*x, *y)).collect();
        for (s, p) in w.config().catalog.plants.iter().enumerate() {
            let Some(total) = p.placement.richness_total else { continue };
            let sum: u64 = patches.iter().filter(|c| c.species == s as u16).map(|c| u64::from(c.richness)).sum();
            let share = sum * 100 / u64::from(total);
            assert!((75..=125).contains(&share), "seed {seed}, {}: richness {sum}, target {total}", p.id);
        }
    }
}

#[test]
fn rest_spends_less_energy_than_standing() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    let (a, b) = (EntityId(1), EntityId(2));
    let e0 = |w: &World, id| w.state().body.get(id).unwrap().energy;
    let (a0, b0) = (e0(&w, a), e0(&w, b));
    for _ in 0..60 {
        let decisions = vec![Decision { agent: a, action: Action::Rest }, Decision { agent: b, action: Action::Idle }];
        w.step(&TickInputs { tick: w.tick(), decisions, ..Default::default() }).unwrap();
    }
    let phys = &w.config().physiology;
    assert_eq!(a0 - e0(&w, a), 60 * phys.energy_rest_per_tick);
    assert_eq!(b0 - e0(&w, b), 60 * phys.energy_awake_per_tick);
    assert_eq!(w.state().activity.get(a), Some(&Activity::Awake));
}

#[test]
fn nights_are_dark_and_shorten_sight() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    let id = EntityId(1);
    let mut noon = None;
    let mut night = None;
    for _ in 0..TICKS_PER_DAY {
        let t = w.time();
        let decisions = vec![Decision { agent: id, action: Action::Idle }];
        if t.hour == 12 && t.minute == 0 {
            noon = Some(w.observe(id).unwrap());
        }
        if t.hour == 23 && t.minute == 0 {
            night = Some(w.observe(id).unwrap());
        }
        w.step(&TickInputs { tick: w.tick(), decisions, ..Default::default() }).unwrap();
    }
    let (noon, night) = (noon.unwrap(), night.unwrap());
    assert!(noon.light >= 400, "noon {}", noon.light);
    assert!(night.light < 300, "night {}", night.light);
    assert!(noon.cells.len() > night.cells.len());
    assert!(night.cells.len() <= 25);
    // Weather and temperature come with every observation.
    assert!((-50..=400).contains(&noon.felt_temp), "{}", noon.felt_temp);
    assert_eq!(noon.core_temp / 10, 37);
}

/// A land cell with no agent within `r` cells, after `skip` such cells.
fn quiet_land(w: &World, r: i32, skip: usize) -> (i32, i32) {
    cells(w)
        .into_iter()
        .filter(|(x, y)| {
            w.water_depth(*x, *y) == 0 && w.state().pos.iter().all(|(_, p)| (p.x - x).abs() > r || (p.y - y).abs() > r)
        })
        .nth(skip)
        .unwrap()
}

#[test]
fn cold_nights_chill_and_huddling_warms() {
    let mut config = mvp(11);
    config.climate = "temperate".into();
    // 1 January, midnight: deep winter.
    config.start = CalendarStart { day_of_year: 0, hour: 0 };
    let (mut w, _) = World::genesis(config).unwrap();
    let (x, y) = quiet_land(&w, 4, 0);
    let mut spots = vec![(x, y); 3];
    let far = cells(&w)
        .into_iter()
        .find(|(fx, fy)| {
            ((fx - x).abs() > 6 || (fy - y).abs() > 6)
                && w.water_depth(*fx, *fy) == 0
                && w.state().pos.iter().all(|(_, p)| (p.x - fx).abs() > 3 || (p.y - fy).abs() > 3)
        })
        .unwrap();
    spots.push(far);
    let first = w.state().next_entity;
    // Men: a woman needs less food, and the check below is a man's.
    for (i, (sx, sy)) in spots.into_iter().enumerate() {
        let spawn = WorldCommand::SpawnAgent { x: sx, y: sy, sex: Some(Sex::Male), age_years: None };
        w.step(&with_command(&w, i as u64 + 1, spawn)).unwrap();
    }
    w.step(&idle(&w)).unwrap();
    let body = |w: &World, id: u64| w.state().body.get(EntityId(id)).unwrap().clone();
    let (huddled, alone) = (body(&w, first).felt, body(&w, first + 3).felt);
    assert!(huddled >= alone + 20, "huddled {huddled}, alone {alone}");
    // A winter night in the open lowers the core temperature.
    for _ in 0..4 * TICKS_PER_HOUR {
        w.step(&idle(&w)).unwrap();
    }
    let b = body(&w, first + 3);
    assert!(b.felt < w.config().physiology.comfort_low, "felt {}", b.felt);
    assert!(b.core < body(&w, first).core, "alone {} vs huddled {}", b.core, body(&w, first).core);
    assert!(b.core < CORE_NORMAL, "core {}", b.core);
    assert!(b.hunger > 300_000, "shivering costs food: {}", b.hunger);
}

#[test]
fn seasons_change_water() {
    let (w, _) = World::genesis(mvp(42)).unwrap();
    let basins: Vec<u8> = cells(&w).iter().map(|(x, y)| w.patch(*x, *y).basin).collect();
    let mut table = w.climate().clone();
    // Calendar days of year 2: late February and late August.
    let (late_winter, late_summer) = (365 + 55, 365 + 235);
    table.ensure(late_summer + 1);
    let water_on = |day: u64| {
        let drop = table.day(day as i64).water_drop;
        basins.iter().filter(|depth| **depth > drop).count()
    };
    let (winter, summer) = (water_on(late_winter), water_on(late_summer));
    assert!(summer * 100 <= winter * 75, "summer {summer} vs winter {winter}");
    assert_eq!(w.calendar().day(0), 90);
}

#[test]
fn day_stats_describe_the_day() {
    let (mut w, _) = World::genesis(mvp(5)).unwrap();
    let cal = w.calendar();
    while !cal.is_day_end(w.tick()) {
        w.step(&idle(&w)).unwrap();
    }
    w.step(&idle(&w)).unwrap();
    let s = w.day_stats();
    assert_eq!(s.day, 90);
    assert_eq!((s.date.month, s.date.day), (4, 1));
    assert_eq!(s.alive, 10);
    assert!(s.deaths.is_empty());
    assert_eq!(s.food.len(), w.config().catalog.plants.len());
    assert!(s.food.iter().sum::<u64>() > 0);
    assert!(s.water_cells > 0 && s.water_cells <= s.basin_cells);
    assert_eq!(s.area, w.state().census);
    assert_eq!(s.food_peak.len(), s.food.len());
    assert!(s.food.iter().zip(&s.food_peak).all(|(now, peak)| now <= peak || *peak == 0));
    assert_eq!((s.stored_chunks, s.records), (0, 0));
    assert_eq!(s.discovered_chunks as usize, w.state().discovered.len());
    assert!(s.discovered_chunks >= 1);
    assert!(s.temp_min < s.temp_mean && s.temp_mean < s.temp_max);
    assert_eq!(s.core_temp.mean / 10, 37);
    assert_eq!(s.eaten.len(), s.food.len() + 1);
    let again = w.day_stats();
    assert_eq!(s, again);
}

#[test]
fn day_stats_hold_the_food_of_their_own_day() {
    let mut config = mvp(5);
    // 10 September, 23:00: fruit and nuts ripen a little more every day.
    config.start = CalendarStart { day_of_year: 252, hour: 23 };
    let (mut w, _) = World::genesis(config).unwrap();
    let cal = w.calendar();
    while !cal.is_day_end(w.tick()) {
        w.step(&idle(&w)).unwrap();
    }
    // Idle agents eat nothing, so the last tick leaves the food as it is.
    let last_tick = w.food_by_species();
    w.step(&idle(&w)).unwrap();
    let s = w.day_stats();
    assert_eq!(s.day, 252);
    assert_eq!((s.food.clone(), s.food_extra), last_tick, "the food of 10 September, 23:59");
    assert_ne!(s.food, w.food_by_species().0, "not that of 11 September");
}

#[test]
fn the_rule_systems_are_listed_in_order() {
    // A version goes up whenever a system's outcome changes.
    assert_eq!(
        system_list(),
        [
            ("genesis.commands", 4),
            ("genesis.climate", 1),
            ("genesis.actions", 11),
            ("genesis.thermo", 6),
            ("genesis.metabolism", 5),
            ("genesis.health", 3),
            ("genesis.lifecycle", 3),
            ("genesis.endocrine", 1),
            ("genesis.flora", 2),
            ("genesis.chunks", 1)
        ]
    );
}

#[test]
fn regrowth_changes_how_fast_eaten_plants_grow_back_not_ripe_crops() {
    let mut config = mvp(42);
    // 15 August, noon: berries are ripe.
    config.start = CalendarStart { day_of_year: 226, hour: 12 };
    let (mut w, _) = World::genesis(config).unwrap();
    let berries = usize::from(w.config().catalog.plant_index("berry_bush").unwrap());
    let before = w.food_by_species().0;
    assert!(before[berries] > 0);
    w.step(&with_command(&w, 1, WorldCommand::SetRegrowth { percent: 0 })).unwrap();
    assert_eq!(w.food_by_species().0, before, "a drought does not wipe out the ripe crops");
    w.step(&with_command(&w, 2, WorldCommand::SetRegrowth { percent: 300 })).unwrap();
    assert_eq!(w.food_by_species().0, before, "nor does fast growth multiply them");

    // Eaten roots do not grow back in a drought.
    let roots = w.config().catalog.plant_index("roots").unwrap();
    let (x, y) = cells(&w).into_iter().find(|(x, y)| w.plant_at(*x, *y).0 == roots).unwrap();
    w.step(&with_command(&w, 3, WorldCommand::ClearFood { x, y, radius: 0 })).unwrap();
    w.step(&with_command(&w, 4, WorldCommand::SetRegrowth { percent: 0 })).unwrap();
    for _ in 0..3 * TICKS_PER_DAY {
        w.step(&idle(&w)).unwrap();
    }
    assert_eq!(w.plant_at(x, y).1, 0);
}

#[test]
fn cold_just_beyond_what_shivering_covers_cools_the_core() {
    // Still air, no rain: one agent standing in the cold.
    let world = |mean: i16| {
        let mut config = mvp(11);
        config.agent_count = 1;
        // No genes: the comfort band is the physiology's own.
        config.catalog.life.genes.clear();
        let p = config.catalog.climates.iter_mut().find(|c| c.id == config.climate).unwrap();
        p.monthly_mean = [mean; 12];
        (p.diurnal_swing, p.anomaly, p.wet_spell) = (0, 0, 0);
        (p.rain_chance, p.cloud_chance, p.fog_chance) = ([0; 12], 0, 0);
        World::genesis(config).unwrap().0
    };
    let phys = mvp(11).physiology;
    // Felt temperature at which shivering covers the cold exactly.
    let edge = i32::from(phys.comfort_low) - i32::from(phys.cold_cover);
    let mut probe = world(edge as i16);
    probe.step(&idle(&probe)).unwrap();
    let lapse = edge - i32::from(probe.state().body.get(EntityId(1)).unwrap().felt);
    for beyond in [0, 1, 3, 6] {
        let mut w = world((edge - beyond + lapse) as i16);
        for _ in 0..600 {
            w.step(&idle(&w)).unwrap();
        }
        let b = w.state().body.get(EntityId(1)).unwrap();
        assert_eq!(i32::from(b.felt), edge - beyond);
        if beyond == 0 {
            assert_eq!(b.core, CORE_NORMAL, "covered cold keeps the core");
        } else {
            assert!(b.core < CORE_NORMAL - 500, "{beyond} deci-°C beyond cover: core {}", b.core);
        }
    }
}

#[test]
fn a_world_that_starts_in_a_season_has_its_crop() {
    // 28 September: fruit and nuts are ripening. The first day of the
    // plant table used to give every fruiting species but the first a crop
    // of nothing for its first season.
    let mut config = mvp(5);
    config.start = CalendarStart { day_of_year: 270, hour: 6 };
    let (w, _) = World::genesis(config).unwrap();
    let (food, _) = w.food_by_species();
    for id in ["fruit_tree", "nut_tree", "toxic_berries"] {
        let sp = w.config().catalog.plant_index(id).unwrap();
        assert!(food[usize::from(sp)] > 0, "{id}");
    }
}
