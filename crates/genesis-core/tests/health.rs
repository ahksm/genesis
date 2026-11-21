//! Diseases, injuries and ageing, with the built-in data pack.

use genesis_core::health::Injury;
use genesis_core::lifecycle::max_health;
use genesis_core::*;
use genesis_pack::mvp;

fn idle(w: &World) -> TickInputs {
    TickInputs { tick: w.tick(), ..Default::default() }
}

fn command(w: &World, id: u64, command: WorldCommand) -> TickInputs {
    TickInputs { tick: w.tick(), commands: vec![CommandEnvelope { id, command }], ..Default::default() }
}

fn decide(w: &World, agent: EntityId, action: Action) -> TickInputs {
    TickInputs { tick: w.tick(), decisions: vec![Decision { agent, action }], ..Default::default() }
}

fn rejected(events: &[Event], id: u64) -> Option<RejectReason> {
    events.iter().find_map(|e| match e.kind {
        EventKind::CommandRejected { command_id, reason } if command_id == id => Some(reason),
        _ => None,
    })
}

fn applied(events: &[Event], id: u64) -> bool {
    events.iter().any(|e| matches!(e.kind, EventKind::CommandApplied { command_id, .. } if command_id == id))
}

/// A world whose bodies need nothing (no hunger, thirst or tiredness), so
/// that idle agents live for weeks, and without first cases of diseases.
fn calm(seed: u64) -> WorldConfig {
    let mut c = mvp(seed);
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

fn disease(c: &WorldConfig, id: &str) -> u16 {
    c.catalog.disease_index(id).unwrap()
}

fn disease_mut<'a>(c: &'a mut WorldConfig, id: &str) -> &'a mut Disease {
    let i = disease(c, id);
    &mut c.catalog.diseases[usize::from(i)]
}

/// Steps idle ticks until `found` gives something, at most `limit` ticks.
fn until<T>(w: &mut World, limit: u64, mut found: impl FnMut(&World, &[Event]) -> Option<T>) -> T {
    for _ in 0..limit {
        let events = w.step(&idle(w)).unwrap();
        if let Some(v) = found(w, &events) {
            return v;
        }
    }
    panic!("nothing happened in {limit} ticks");
}

fn event_of(events: &[Event], agent: EntityId, f: impl Fn(&EventKind) -> bool) -> Option<Event> {
    events.iter().find(|e| e.agent == Some(agent) && f(&e.kind)).cloned()
}

fn stage(w: &World, agent: EntityId, d: u16) -> Option<Stage> {
    w.state().health.get(agent)?.get(d).map(|i| i.stage)
}

#[test]
fn founders_are_adults_of_different_ages() {
    let (a, _) = World::genesis(mvp(42)).unwrap();
    let (b, _) = World::genesis(mvp(42)).unwrap();
    let ages: Vec<u64> = a.state().life.iter().map(|(_, l)| l.age(0)).collect();
    assert_eq!(ages, b.state().life.iter().map(|(_, l)| l.age(0)).collect::<Vec<_>>());
    assert!(ages.iter().all(|a| (16..=35).contains(&(a / TICKS_PER_YEAR))), "{ages:?}");
    assert!(ages.windows(2).any(|w| w[0] / TICKS_PER_YEAR != w[1] / TICKS_PER_YEAR), "{ages:?}");
    assert!(a.state().life.iter().all(|(_, l)| l.stage(0, &a.config().catalog.life.stages) == LifeStage::Adult));
    assert_eq!(a.state().health.len(), 10);
    // Ages come from their own stream: the founders stand where they did.
    let (c, _) = World::genesis(calm(42)).unwrap();
    assert_eq!(a.state().pos, c.state().pos);
}

#[test]
fn an_infection_runs_its_course_and_leaves_immunity() {
    let config = calm(5);
    let cold = disease(&config, "cold");
    let (mut w, _) = World::genesis(config).unwrap();
    let a = EntityId(1);
    let events = w.step(&command(&w, 1, WorldCommand::InfectAgent { agent: a, disease: cold })).unwrap();
    assert!(applied(&events, 1));
    let infected = event_of(&events, a, |k| matches!(k, EventKind::Infected { .. })).unwrap();
    assert_eq!(infected.kind, EventKind::Infected { disease: cold, via: Transmission::Operator });
    assert_eq!(infected.cause, None);
    assert_eq!(infected.kind.importance(), 1);
    let Some(Stage::Incubating { infectious_at, onset_at, .. }) = stage(&w, a, cold) else { panic!() };
    // 24–72 hours of incubation, infectious from 12 hours before the symptoms.
    assert!((24 * 60..=72 * 60).contains(&(onset_at - infected.tick)), "{onset_at}");
    assert_eq!(onset_at - infectious_at, 12 * 60);
    let events = w.step(&command(&w, 2, WorldCommand::InfectAgent { agent: a, disease: cold })).unwrap();
    assert_eq!(rejected(&events, 2), Some(RejectReason::AlreadyIll));
    let day = w.calendar().day(infected.tick);
    // The day's statistics count the infection.
    while w.calendar().day(w.tick()) == day {
        w.step(&idle(&w)).unwrap();
    }
    let stats = w.day_stats();
    assert_eq!(stats.infections[usize::from(cold)], 1);
    assert_eq!(stats.incubating[usize::from(cold)], 1);
    assert_eq!(stats.sick_agents, 0);

    let fell = until(&mut w, 3 * TICKS_PER_DAY, |_, ev| event_of(ev, a, |k| matches!(k, EventKind::FellIll { .. })));
    assert_eq!(fell.tick, onset_at);
    assert_eq!(fell.cause, Some(infected.id));
    let EventKind::FellIll { severity, .. } = fell.kind else { panic!() };
    assert!((100..=300).contains(&severity), "a healthy adult: base severity only, {severity}");
    let obs = w.observe(a).unwrap();
    assert_eq!(obs.malaise, severity);
    assert_eq!(obs.pain, 0);
    // A cold does not turn the stomach.
    assert_eq!(obs.nausea, 0);
    let seen = w.observations().into_iter().flat_map(|o| o.others).find(|o| o.id == a);
    if let Some(o) = seen {
        assert_eq!(o.visibly_ill, severity >= genesis_core::health::VISIBLE_SEVERITY);
        assert_eq!(o.life_stage, LifeStage::Adult);
    }
    // A sick body does not heal by itself.
    let health = w.state().body.get(a).unwrap().health;
    w.step(&idle(&w)).unwrap();
    assert!(w.state().body.get(a).unwrap().health <= health);

    let recovered =
        until(&mut w, 9 * TICKS_PER_DAY, |_, ev| event_of(ev, a, |k| matches!(k, EventKind::Recovered { .. })));
    assert_eq!(recovered.cause, Some(fell.id));
    assert!((4 * TICKS_PER_DAY..=8 * TICKS_PER_DAY).contains(&(recovered.tick - fell.tick)));
    let Some(Stage::Immune { until: immune }) = stage(&w, a, cold) else { panic!() };
    assert!((60 * TICKS_PER_DAY..=120 * TICKS_PER_DAY).contains(&(immune - recovered.tick)));
    let events = w.step(&command(&w, 3, WorldCommand::InfectAgent { agent: a, disease: cold })).unwrap();
    assert_eq!(rejected(&events, 3), Some(RejectReason::Immune));
    let events = w.step(&command(&w, 4, WorldCommand::HealAgent { agent: a })).unwrap();
    assert_eq!(rejected(&events, 4), Some(RejectReason::NotIll));
    let events = w.step(&command(&w, 5, WorldCommand::InfectAgent { agent: a, disease: 99 })).unwrap();
    assert_eq!(rejected(&events, 5), Some(RejectReason::NoSuchDisease));
    let nobody = WorldCommand::InfectAgent { agent: EntityId(77), disease: cold };
    let events = w.step(&command(&w, 6, nobody)).unwrap();
    assert_eq!(rejected(&events, 6), Some(RejectReason::NoSuchAgent));
    let wound = disease(w.config(), "wound_infection");
    let events = w.step(&command(&w, 7, WorldCommand::InfectAgent { agent: a, disease: wound })).unwrap();
    assert_eq!(rejected(&events, 7), Some(RejectReason::NoInjury));
}

#[test]
fn contact_passes_an_infection_on_with_its_source_as_cause() {
    let mut config = calm(5);
    disease_mut(&mut config, "cold").contact_ppm = 1_000_000;
    let cold = disease(&config, "cold");
    let (w0, _) = World::genesis(config.clone()).unwrap();
    // Agent 2 right next to agent 1, everybody else far away.
    let mut state = w0.state().clone();
    let p1 = *state.pos.get(EntityId(1)).unwrap();
    let far = |i: i32| Pos { x: (p1.x + 20 + 3 * i) % 120 + 4, y: (p1.y + 40) % 120 + 4 };
    for (i, id) in state.body.ids().collect::<Vec<_>>().into_iter().enumerate() {
        let pos = match id.0 {
            1 => p1,
            2 => Pos { x: p1.x + 1, y: p1.y },
            _ => far(i as i32),
        };
        state.pos.insert(id, pos);
    }
    let mut w = World::from_state(config, state).unwrap();
    let events = w.step(&command(&w, 1, WorldCommand::InfectAgent { agent: EntityId(1), disease: cold })).unwrap();
    let first = event_of(&events, EntityId(1), |k| matches!(k, EventKind::Infected { .. })).unwrap();
    let Some(Stage::Incubating { infectious_at, .. }) = stage(&w, EntityId(1), cold) else { panic!() };
    let passed = until(&mut w, 3 * TICKS_PER_DAY, |_, ev| {
        ev.iter().find(|e| matches!(e.kind, EventKind::Infected { via: Transmission::Contact, .. })).cloned()
    });
    assert_eq!(passed.agent, Some(EntityId(2)));
    assert_eq!(passed.cause, Some(first.id));
    assert_eq!(passed.tick, infectious_at, "the first infectious tick: the chance is certain");
    assert!(w.state().health.iter().filter(|(id, _)| id.0 > 2).all(|(_, h)| h.illnesses.is_empty()));
}

/// The patches of the start window, row by row.
fn window(w: &World) -> impl Iterator<Item = (i32, i32)> {
    let c = w.state().census;
    let (x0, y0) = (c.cx * CHUNK, c.cy * CHUNK);
    (y0..y0 + START_SIDE).flat_map(move |y| (x0..x0 + START_SIDE).map(move |x| (x, y)))
}

/// A land cell with a plant of `species` that has at least `units` now.
fn cell_with(w: &World, species: &str, units: u16) -> (i32, i32) {
    let sp = w.config().catalog.plant_index(species).unwrap();
    window(w)
        .find(|(x, y)| w.plant_at(*x, *y).0 == sp && w.plant_at(*x, *y).1 >= units)
        .unwrap_or_else(|| panic!("no {species} with {units} units"))
}

#[test]
fn toxic_food_poisons_and_more_of_it_poisons_worse() {
    let mut config = calm(7);
    // 20 August: poisonous berries are ripe.
    config.start = CalendarStart { day_of_year: 231, hour: 8 };
    // Thirst grows as usual here, to see the illness make it grow faster.
    config.physiology.thirst_per_tick = 694;
    let berries = config.catalog.plant_index("toxic_berries").unwrap();
    disease_mut(&mut config, "poisoning").food.iter_mut().for_each(|f| f.permille = 1000);
    let poisoning = disease(&config, "poisoning");
    let (mut w, _) = World::genesis(config).unwrap();
    let (x, y) = cell_with(&w, "toxic_berries", 5);
    w.step(&command(&w, 1, WorldCommand::SpawnAgent { x, y, sex: None, age_years: None })).unwrap();
    let a = EntityId(w.state().next_entity - 1);
    let events = w.step(&decide(&w, a, Action::Eat)).unwrap();
    let infected = event_of(&events, a, |k| matches!(k, EventKind::Infected { .. })).unwrap();
    assert_eq!(infected.kind, EventKind::Infected { disease: poisoning, via: Transmission::Food { species: berries } });
    for _ in 0..4 {
        w.step(&decide(&w, a, Action::Eat)).unwrap();
    }
    let Some(Stage::Incubating { dose, onset_at, .. }) = stage(&w, a, poisoning) else { panic!() };
    assert_eq!(dose, 5);
    assert!((60..=180).contains(&(onset_at - infected.tick)));
    let fell = until(&mut w, 200, |_, ev| event_of(ev, a, |k| matches!(k, EventKind::FellIll { .. })));
    let EventKind::FellIll { severity, .. } = fell.kind else { panic!() };
    // Base 150–350 plus the dose (40) for each of four more units eaten.
    assert!(severity >= 150 + 4 * 40, "{severity}");
    // The agent feels sick in the stomach, as strongly as it is poisoned.
    let obs = w.observe(a).unwrap();
    assert_eq!(obs.nausea, severity);
    assert!(obs.nausea > 0 && obs.malaise >= obs.nausea);
    // Thirst grows faster (vomiting).
    w.step(&command(&w, 2, WorldCommand::TendAgent { agent: a, need: Need::Thirst })).unwrap();
    let thirst = w.state().body.get(a).unwrap().thirst;
    w.step(&idle(&w)).unwrap();
    assert!(w.state().body.get(a).unwrap().thirst - thirst > 694 * 3 / 2);
    // Given water now and then, it gets over it within two days.
    let mut recovered = None;
    for i in 0..2 * TICKS_PER_DAY + 10 {
        let inputs = if i % 200 == 0 {
            command(&w, 10 + i, WorldCommand::TendAgent { agent: a, need: Need::Thirst })
        } else {
            idle(&w)
        };
        let events = w.step(&inputs).unwrap();
        recovered = event_of(&events, a, |k| matches!(k, EventKind::Recovered { .. }));
        if recovered.is_some() {
            break;
        }
    }
    assert_eq!(recovered.expect("recovered").cause, Some(fell.id));
    // No immunity to poisoning.
    assert_eq!(stage(&w, a, poisoning), None);
}

#[test]
fn stagnant_water_gives_a_gut_infection() {
    let mut config = calm(42);
    // 10 July: warm days, shallow water stands still.
    config.start = CalendarStart { day_of_year: 190, hour: 8 };
    disease_mut(&mut config, "gut_infection").water_ppm = 1_000_000;
    let gut = disease(&config, "gut_infection");
    let (mut w, _) = World::genesis(config).unwrap();
    let env = w.env();
    let now = *w.now();
    // Dry land whose deepest drinkable neighbour is stagnant.
    let (x, y) = window(&w)
        .find(|&(x, y)| {
            if env.water_depth(&now, &w.patch(x, y)) > 0 {
                return false;
            }
            let mut deepest: Option<(u8, Patch)> = None;
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let patch = w.patch(x + dx, y + dy);
                if env.drinkable(&now, &patch) && deepest.is_none_or(|(d, _)| env.water_depth(&now, &patch) > d) {
                    deepest = Some((env.water_depth(&now, &patch), patch));
                }
            }
            deepest.is_some_and(|(_, patch)| env.stagnant(&now, &patch))
        })
        .expect("shallow warm water in July");
    w.step(&command(&w, 1, WorldCommand::SpawnAgent { x, y, sex: None, age_years: None })).unwrap();
    let a = EntityId(w.state().next_entity - 1);
    let events = w.step(&decide(&w, a, Action::Drink)).unwrap();
    assert!(events.iter().any(|e| e.kind == EventKind::Drank));
    let infected = event_of(&events, a, |k| matches!(k, EventKind::Infected { .. })).unwrap();
    assert_eq!(infected.kind, EventKind::Infected { disease: gut, via: Transmission::Water });
}

#[test]
fn a_fever_raises_the_core_and_a_bad_illness_kills_with_its_chain() {
    let mut config = calm(3);
    disease_mut(&mut config, "fever").severity = (1000, 1000);
    let fever = disease(&config, "fever");
    let (mut w, _) = World::genesis(config.clone()).unwrap();
    let a = EntityId(1);
    w.step(&command(&w, 1, WorldCommand::InfectAgent { agent: a, disease: fever })).unwrap();
    until(&mut w, 6 * TICKS_PER_DAY, |_, ev| event_of(ev, a, |k| matches!(k, EventKind::FellIll { .. })));
    for _ in 0..120 {
        w.step(&idle(&w)).unwrap();
    }
    let obs = w.observe(a).unwrap();
    assert!(obs.fever);
    assert_eq!(obs.malaise, 1000);
    assert!(obs.core_temp >= 385, "core {}", obs.core_temp);
    // Sight is one cell shorter.
    let r = i32::from(w.sight_radius()) - 1;
    assert!(obs.cells.iter().all(|c| i32::from(c.dx).abs() <= r && i32::from(c.dy).abs() <= r));

    // The same with a deadly illness: the death points to the onset.
    disease_mut(&mut config, "fever").symptoms.health_loss = 100_000;
    let (mut w, _) = World::genesis(config).unwrap();
    let events = w.step(&command(&w, 1, WorldCommand::InfectAgent { agent: a, disease: fever })).unwrap();
    let infected = event_of(&events, a, |k| matches!(k, EventKind::Infected { .. })).unwrap();
    let mut fell = None;
    let died = until(&mut w, 6 * TICKS_PER_DAY, |_, ev| {
        fell = fell.clone().or_else(|| event_of(ev, a, |k| matches!(k, EventKind::FellIll { .. })));
        event_of(ev, a, |k| matches!(k, EventKind::Died { .. }))
    });
    let fell = fell.unwrap();
    assert_eq!(fell.cause, Some(infected.id));
    assert!(matches!(died.kind, EventKind::Died { cause: DeathCause::Illness, .. }));
    assert_eq!(died.cause, Some(fell.id));
    assert_eq!(died.tick - fell.tick, 9, "1 000 000 health at 100 000 a tick");
    let dead = w.state().dead.last().unwrap();
    assert_eq!((dead.id, dead.cause), (a, DeathCause::Illness));
    let EventKind::Died { age_ticks, .. } = died.kind else { panic!() };
    assert_eq!(dead.age, age_ticks);
    assert!(age_ticks >= 16 * TICKS_PER_YEAR);
    assert!(w.state().health.get(a).is_none());
}

/// A fever raises the set point the core returns to, but it does not heat
/// a body that is losing heat to the cold: a feverish agent freezes too.
#[test]
fn a_fever_does_not_keep_out_killing_cold() {
    let mut config = calm(3);
    disease_mut(&mut config, "fever").severity = (1000, 1000);
    disease_mut(&mut config, "fever").symptoms.health_loss = 0;
    let fever = disease(&config, "fever");
    let (mut w, _) = World::genesis(config.clone()).unwrap();
    let (a, b) = (EntityId(1), EntityId(2));
    w.step(&command(&w, 1, WorldCommand::InfectAgent { agent: a, disease: fever })).unwrap();
    until(&mut w, 6 * TICKS_PER_DAY, |_, ev| event_of(ev, a, |k| matches!(k, EventKind::FellIll { .. })));
    // A cold that cools the core by about 20 m°C a tick.
    let mut cold = config;
    let p = &mut cold.physiology;
    p.comfort_low = 350;
    p.comfort_high = 700;
    p.cold_cover = 0;
    p.core_cool_per_degree = 1;
    let mut w = World::from_state(cold, w.state().clone()).unwrap();
    let mut died = Vec::new();
    let mut lowest = i32::MAX;
    for _ in 0..TICKS_PER_DAY {
        for e in w.step(&idle(&w)).unwrap() {
            if let EventKind::Died { cause, .. } = e.kind {
                died.push((e.agent, cause));
            }
        }
        if let Some(body) = w.state().body.get(a) {
            lowest = lowest.min(body.core);
        }
    }
    assert!(died.contains(&(Some(b), DeathCause::Hypothermia)), "{died:?}");
    assert!(lowest < 35_000, "the feverish core stayed at {lowest} m°C or more");
    assert!(died.contains(&(Some(a), DeathCause::Hypothermia)), "{died:?}");
}

/// The cause of a death is the largest harm of its tick, whichever rule
/// took the last health.
#[test]
fn the_largest_harm_of_the_tick_is_the_cause() {
    let mut config = calm(8);
    let cold = disease(&config, "cold");
    let (mut w, _) = World::genesis(config.clone()).unwrap();
    let a = EntityId(1);
    w.step(&command(&w, 1, WorldCommand::InfectAgent { agent: a, disease: cold })).unwrap();
    until(&mut w, 6 * TICKS_PER_DAY, |_, ev| event_of(ev, a, |k| matches!(k, EventKind::FellIll { .. })));
    let starving = config.physiology.health_loss_starving;
    let cause_of = |config: &WorldConfig, health: u32| {
        let mut state = w.state().clone();
        let body = state.body.get_mut(a).unwrap();
        body.hunger = NEED_MAX;
        body.health = health;
        let mut w = World::from_state(config.clone(), state).unwrap();
        let events = w.step(&idle(&w)).unwrap();
        let died = event_of(&events, a, |k| matches!(k, EventKind::Died { .. })).expect("dies in this tick");
        let EventKind::Died { cause, .. } = died.kind else { unreachable!() };
        let critical = event_of(&events, a, |k| matches!(k, EventKind::NeedCritical { need: Need::Hunger }));
        (cause, died.cause, critical.map(|e| e.id))
    };
    // A mild cold takes the last few points after starvation's 90.
    let (cause, event, critical) = cause_of(&config, starving + 2);
    assert_eq!(cause, DeathCause::Starvation);
    assert_eq!(event, critical, "the critical hunger is the cause");
    // An illness that hurts more than starving is the cause even when
    // starvation took the last health.
    disease_mut(&mut config, "cold").symptoms.health_loss = 100_000;
    let (cause, event, _) = cause_of(&config, starving / 2);
    assert_eq!(cause, DeathCause::Illness);
    let fell = w.state().health.get(a).unwrap().get(cold).unwrap().fell_ill;
    assert_eq!(event, fell);
}

#[test]
fn heal_agent_ends_illness_and_injury_with_immunity() {
    let config = calm(5);
    let fever = disease(&config, "fever");
    let wound = disease(&config, "wound_infection");
    let (mut w, _) = World::genesis(config.clone()).unwrap();
    let a = EntityId(1);
    let events = w.step(&command(&w, 1, WorldCommand::HealAgent { agent: a })).unwrap();
    assert_eq!(rejected(&events, 1), Some(RejectReason::NotIll));
    // An injury, as a fall would leave it.
    let mut state = w.state().clone();
    let t = state.tick;
    let injury = Injury {
        severity: 600,
        since: t,
        heals_at: t + 10 * TICKS_PER_DAY,
        infected: false,
        walked: 0,
        event: EventId(1),
    };
    state.health.get_mut(a).unwrap().injury = Some(injury);
    let mut w = World::from_state(config, state).unwrap();
    assert_eq!(w.observe(a).unwrap().pain, 600);
    w.step(&command(&w, 2, WorldCommand::InfectAgent { agent: a, disease: fever })).unwrap();
    let events = w.step(&command(&w, 3, WorldCommand::InfectAgent { agent: a, disease: wound })).unwrap();
    assert!(applied(&events, 3));
    let infected = event_of(&events, a, |k| matches!(k, EventKind::Infected { .. })).unwrap();
    assert_eq!(infected.cause, Some(EventId(1)), "the wound is the cause");
    assert!(w.state().health.get(a).unwrap().injury.unwrap().infected);
    let events = w.step(&command(&w, 4, WorldCommand::HealAgent { agent: a })).unwrap();
    assert!(applied(&events, 4));
    let recovered: Vec<&EventKind> =
        events.iter().filter(|e| matches!(e.kind, EventKind::Recovered { .. })).map(|e| &e.kind).collect();
    assert_eq!(recovered, [&EventKind::Recovered { disease: fever }, &EventKind::Recovered { disease: wound }]);
    let healed = event_of(&events, a, |k| *k == EventKind::WoundHealed).unwrap();
    assert_eq!(healed.cause, Some(EventId(1)));
    let h = w.state().health.get(a).unwrap();
    assert!(h.injury.is_none());
    assert!(matches!(h.get(fever).unwrap().stage, Stage::Immune { .. }), "immune as after a recovery");
    assert!(h.get(wound).is_none(), "no immunity to a wound infection");
    assert!(!h.needs_healing());
}

#[test]
fn injuries_trip_steps_bleed_heal_and_go_bad_when_walked_on() {
    let mut config = calm(5);
    config.physiology.injury_stumble = 1000;
    disease_mut(&mut config, "wound_infection").wound_permille = 1000;
    let wound = disease(&config, "wound_infection");
    let (w, _) = World::genesis(config.clone()).unwrap();
    let a = EntityId(1);
    let mut state = w.state().clone();
    let t = state.tick;
    let injury = Injury {
        severity: 1000,
        since: t,
        heals_at: t + 3 * TICKS_PER_DAY,
        infected: false,
        walked: 0,
        event: EventId(1),
    };
    state.health.get_mut(a).unwrap().injury = Some(injury);
    let mut w = World::from_state(config, state).unwrap();
    // Steps fail often while the wound is fresh, and it bleeds.
    let (mut moved, mut failed) = (0, 0);
    let health = w.state().body.get(a).unwrap().health;
    for i in 0..60 {
        let before = *w.state().pos.get(a).unwrap();
        let dir = if i % 2 == 0 { Dir::E } else { Dir::W };
        w.step(&decide(&w, a, Action::Move(dir))).unwrap();
        if *w.state().pos.get(a).unwrap() == before { failed += 1 } else { moved += 1 }
    }
    assert!(failed > 30 && moved > 0, "failed {failed}, moved {moved}");
    assert!(w.state().body.get(a).unwrap().health < health);
    // Walking on it all day: at the day's end the wound goes bad.
    let mut infected = None;
    for i in 0.. {
        let dir = if i % 2 == 0 { Dir::E } else { Dir::W };
        let events = w.step(&decide(&w, a, Action::Move(dir))).unwrap();
        infected = event_of(&events, a, |k| matches!(k, EventKind::Infected { .. }));
        if infected.is_some() || w.calendar().is_day_end(w.tick() - 1) {
            break;
        }
    }
    let infected = infected.expect("infected at the end of the day");
    assert_eq!(infected.kind, EventKind::Infected { disease: wound, via: Transmission::Wound });
    assert_eq!(infected.cause, Some(EventId(1)));
    // Resting: the wound heals, and the infection ends with it.
    let healed = until(&mut w, 8 * TICKS_PER_DAY, |_, ev| event_of(ev, a, |k| *k == EventKind::WoundHealed));
    assert_eq!(healed.cause, Some(EventId(1)));
    assert!(w.state().health.get(a).unwrap().get(wound).is_none());
}

#[test]
fn a_wound_above_half_takes_health_and_a_milder_one_lets_it_recover() {
    let mut config = calm(5);
    config.physiology.injury_stumble = 0;
    let a = EntityId(1);
    let day_with_wound = |severity: u16| {
        let (w, _) = World::genesis(config.clone()).unwrap();
        let mut state = w.state().clone();
        let t = state.tick;
        state.body.get_mut(a).unwrap().health = NEED_MAX / 2;
        let injury = Injury {
            severity,
            since: t,
            heals_at: t + 28 * TICKS_PER_DAY,
            infected: false,
            walked: 0,
            event: EventId(1),
        };
        state.health.get_mut(a).unwrap().injury = Some(injury);
        let mut w = World::from_state(config.clone(), state).unwrap();
        for _ in 0..TICKS_PER_DAY {
            w.step(&decide(&w, a, Action::Rest)).unwrap();
        }
        w.state().body.get(a).unwrap().health
    };
    // A fresh severe wound bleeds even in a well-fed, healthy body.
    let bled = day_with_wound(1000);
    assert!(bled < NEED_MAX / 2, "health after a day with a fresh severe wound: {bled}");
    // A wound at half or below does not bleed and does not stop healing.
    let healed = day_with_wound(500);
    assert!(healed > NEED_MAX / 2, "health after a day with a mild wound: {healed}");
}

#[test]
fn a_steep_step_in_the_dark_or_exhausted_can_injure() {
    let mut config = calm(5);
    let p = &mut config.physiology;
    p.fall_drop = 1;
    p.fall_chance = 1000;
    p.fall_energy = NEED_MAX;
    let (mut w, _) = World::genesis(config).unwrap();
    let a = EntityId(1);
    // Walk downhill until a step goes down.
    let mut injured = None;
    for _ in 0..200 {
        let p = *w.state().pos.get(a).unwrap();
        let here = w.patch(p.x, p.y).elevation;
        let down = Dir::ALL.into_iter().find(|d| {
            let (dx, dy) = d.delta();
            w.passable(p.x + dx, p.y + dy) && w.patch(p.x + dx, p.y + dy).elevation < here
        });
        let Some(dir) = down else { break };
        let events = w.step(&decide(&w, a, Action::Move(dir))).unwrap();
        injured = event_of(&events, a, |k| matches!(k, EventKind::Injured { .. }));
        if injured.is_some() {
            break;
        }
    }
    let injured = injured.expect("a step down");
    let EventKind::Injured { severity } = injured.kind else { panic!() };
    assert!((150..=900).contains(&severity));
    let h = w.state().health.get(a).unwrap();
    assert_eq!(h.injury.unwrap().event, injured.id);
    assert!(w.observe(a).unwrap().pain > 0);
    assert!(w.state().day_counts.injuries >= 1);
}

#[test]
fn first_cases_come_from_the_surroundings_once_a_day() {
    let mut config = calm(5);
    let cold = disease(&config, "cold");
    let c = disease_mut(&mut config, "cold");
    c.introduction_ppm = 1_000_000;
    c.season = [1000; 12];
    let (mut w, _) = World::genesis(config).unwrap();
    // The world starts at 06:00; first cases are drawn at noon.
    let first =
        until(&mut w, TICKS_PER_DAY, |_, ev| ev.iter().find(|e| matches!(e.kind, EventKind::Infected { .. })).cloned());
    assert_eq!(first.kind, EventKind::Infected { disease: cold, via: Transmission::Environment });
    assert_eq!(first.cause, None);
    assert_eq!(w.calendar().minute_of_day(first.tick), 12 * 60);
    let ill = w.state().health.iter().filter(|(_, h)| h.get(cold).is_some()).count();
    assert_eq!(ill, 1, "one agent a day");
}

#[test]
fn the_old_lose_health_and_die_of_old_age() {
    let mut config = calm(5);
    config.agent_count = 60;
    let (w, _) = World::genesis(config.clone()).unwrap();
    let mut state = w.state().clone();
    let ids: Vec<EntityId> = state.life.ids().collect();
    for id in &ids {
        let life = state.life.get_mut(*id).unwrap();
        life.age_at_spawn = if id.0 == 1 { 45 * TICKS_PER_YEAR - 10 } else { 110 * TICKS_PER_YEAR };
    }
    let mut w = World::from_state(config.clone(), state).unwrap();
    let elder = until(&mut w, 20, |_, ev| event_of(ev, EntityId(1), |k| *k == EventKind::BecameElder));
    assert_eq!(elder.tick, 10);
    assert_eq!(w.state().life.get(EntityId(1)).unwrap().stage(w.tick(), &config.catalog.life.stages), LifeStage::Elder);
    let old = w.state().body.get(EntityId(2)).unwrap().health;
    // Senescence lowers it, and a small body (size gene) more.
    let life = w.state().life.get(EntityId(2)).unwrap();
    assert_eq!(old, genesis_core::reproduction::max_health(&config, life, w.tick()));
    assert!(old <= max_health(110 * TICKS_PER_YEAR, &config.physiology, &config.catalog.life));
    assert!(old < NEED_MAX);
    let mut deaths = Vec::new();
    for _ in 0..20 * TICKS_PER_DAY {
        let events = w.step(&idle(&w)).unwrap();
        deaths.extend(events.into_iter().filter(|e| matches!(e.kind, EventKind::Died { .. })));
    }
    assert!(!deaths.is_empty());
    assert!(deaths.iter().all(|d| matches!(d.kind, EventKind::Died { cause: DeathCause::OldAge, .. })));
    let minutes: std::collections::BTreeSet<u16> = deaths.iter().map(|d| w.calendar().minute_of_day(d.tick)).collect();
    assert!(minutes.len() > 1 || deaths.len() == 1, "not all at one minute");
    let s = w.day_stats();
    assert_eq!(s.elders, s.alive);
    assert!(s.age_days.max >= 110 * 365);
}

#[test]
fn a_saved_state_with_illnesses_continues_identically() {
    let mut config = calm(9);
    disease_mut(&mut config, "cold").contact_ppm = 200_000;
    let cold = disease(&config, "cold");
    let (mut a, _) = World::genesis(config).unwrap();
    a.step(&command(&a, 1, WorldCommand::InfectAgent { agent: EntityId(3), disease: cold })).unwrap();
    for _ in 0..TICKS_PER_DAY {
        a.step(&idle(&a)).unwrap();
    }
    let bytes = postcard::to_allocvec(a.state()).unwrap();
    let state: WorldState = postcard::from_bytes(&bytes).unwrap();
    let mut b = World::from_state(a.config().clone(), state).unwrap();
    assert_eq!(a.state_hash(), b.state_hash());
    for _ in 0..2 * TICKS_PER_DAY {
        assert_eq!(a.step(&idle(&a)).unwrap(), b.step(&idle(&b)).unwrap());
    }
    assert_eq!(a.state_hash(), b.state_hash());
    // Health is part of the hash.
    let mut state = a.state().clone();
    state.health.get_mut(EntityId(4)).unwrap().injury =
        Some(Injury { severity: 1, since: 0, heals_at: u64::MAX, infected: false, walked: 0, event: EventId(1) });
    assert_ne!(World::from_state(a.config().clone(), state).unwrap().state_hash(), a.state_hash());
}
