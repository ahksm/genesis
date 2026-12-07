//! The ground without an edge: chunks that sleep and the exact catch-up of
//! what they store, the cache nobody can see, the map of discovered
//! ground, the census window, the fall rule on patches.

use genesis_core::flora::{hour_end_at_or_after, hour_end_at_or_before};
use genesis_core::rng::{Subsystem, below, stream};
use genesis_core::*;
use genesis_pack::mvp;
use std::collections::BTreeSet;

fn window0() -> ChunkPos {
    ChunkPos { cy: -1, cx: -1 }
}

fn idle(w: &World) -> TickInputs {
    TickInputs { tick: w.tick(), ..Default::default() }
}

fn command(w: &World, id: u64, command: WorldCommand) -> TickInputs {
    TickInputs { tick: w.tick(), commands: vec![CommandEnvelope { id, command }], ..Default::default() }
}

fn decide(w: &World, decisions: &[(EntityId, Action)]) -> TickInputs {
    let decisions = decisions.iter().map(|(agent, action)| Decision { agent: *agent, action: *action }).collect();
    TickInputs { tick: w.tick(), decisions, ..Default::default() }
}

fn pos(w: &World, id: EntityId) -> Pos {
    *w.state().pos.get(id).unwrap()
}

/// The block of a patch is on the map of discovered ground.
fn seen(w: &World, x: i32, y: i32) -> bool {
    let (chunk, li) = chunk_of(Pos { x, y });
    let (lx, ly) = (usize::from(li) % CHUNK as usize, usize::from(li) / CHUNK as usize);
    w.state().discovered.get(&chunk).is_some_and(|d| d.block(lx / BLOCK as usize, ly / BLOCK as usize))
}

// ---------------------------------------------------------------------------
// A forager without a mind, to drive worlds in tests.
// ---------------------------------------------------------------------------

/// What a mindless forager does: a function of what it perceives alone. It
/// sleeps in the dark, drinks and eats what is in sight, and otherwise
/// walks: two days around a far point (`range` patches from `start`, in a
/// direction that changes with the agent and the week), two days back at
/// the start. So ground is eaten from, left alone for days and come back to.
fn forager(obs: &Observation, start: Pos, range: i32) -> Action {
    if obs.asleep {
        return if obs.light >= 300 { Action::Idle } else { Action::Sleep };
    }
    if obs.light < 100 {
        return Action::Sleep;
    }
    let cell = |dx: i32, dy: i32| obs.cells.iter().find(|c| i32::from(c.dx) == dx && i32::from(c.dy) == dy);
    let step_to = |dx: i32, dy: i32| {
        let Some(dir) = Dir::towards(dx, dy) else { return Action::Idle };
        [0, 1, -1, 2, -2]
            .into_iter()
            .map(|turn| dir.turn(turn))
            .find(|d| cell(d.delta().0, d.delta().1).is_some_and(|c| c.passable()))
            .map_or(Action::Idle, Action::Move)
    };
    let nearest = |want: &dyn Fn(&CellObs) -> bool| {
        obs.cells.iter().filter(|c| want(c)).min_by_key(|c| (c.dx.abs().max(c.dy.abs()), c.dy, c.dx)).copied()
    };
    if obs.thirst > 400_000
        && let Some(c) = nearest(&|c| c.drinkable())
    {
        let near = c.dx.abs() <= 1 && c.dy.abs() <= 1;
        return if near { Action::Drink } else { step_to(c.dx.into(), c.dy.into()) };
    }
    if obs.hunger > 120_000
        && let Some(c) = nearest(&|c| c.food > 0 && c.passable())
    {
        let here = c.dx == 0 && c.dy == 0;
        return if here { Action::Eat } else { step_to(c.dx.into(), c.dy.into()) };
    }
    let period = obs.tick / (2 * TICKS_PER_DAY);
    let target = if period % 2 == 1 {
        start
    } else {
        let (dx, dy) = Dir::ALL[((obs.agent.0 + period / 2) % 8) as usize].delta();
        Pos { x: start.x + dx * range, y: start.y + dy * range }
    };
    let (dx, dy) = (target.x - obs.x, target.y - obs.y);
    if dx.abs().max(dy.abs()) > 5 {
        return step_to(dx, dy);
    }
    // There: mill around.
    let k = (obs.agent.0 * 5 + obs.tick / 4) % 12;
    Dir::ALL.get(k as usize).map_or(Action::Idle, |d| step_to(d.delta().0, d.delta().1))
}

/// The inputs of a scripted tick: every agent forages; the operator keeps
/// thirst away (water is not what these tests are about) and now and then
/// changes food far from everybody, near somebody, and the growth rate.
fn script(w: &World, obs: &[Observation], range: i32) -> TickInputs {
    let (t, start) = (w.tick(), w.state().start);
    let decisions = obs.iter().map(|o| Decision { agent: o.agent, action: forager(o, start, range) }).collect();
    let mut commands = Vec::new();
    if t % 360 == 0 {
        let tend = |agent| WorldCommand::TendAgent { agent, need: Need::Thirst };
        commands.extend(w.state().body.ids().map(tend));
    }
    let day = TICKS_PER_DAY;
    let far = |k: i32| (start.x + k * range, start.y - k * range);
    let extra = match t {
        t if t == day + 17 => Some(WorldCommand::AddFood { x: far(1).0, y: far(1).1, radius: 6, units: 3 }),
        t if t == 2 * day + 59 => Some(WorldCommand::ClearFood { x: far(-1).0, y: far(-1).1, radius: 9 }),
        t if t == 3 * day + 500 => Some(WorldCommand::SetRegrowth { percent: 40 }),
        t if t == 5 * day + 119 => Some(WorldCommand::ClearFood { x: start.x, y: start.y, radius: 12 }),
        t if t == 6 * day + 1 => Some(WorldCommand::AddFood { x: far(-1).0, y: far(-1).1, radius: 3, units: 2 }),
        t if t == 7 * day + 700 => Some(WorldCommand::SetRegrowth { percent: 250 }),
        t if t == 9 * day + 3 => Some(WorldCommand::SetRegrowth { percent: 100 }),
        _ => None,
    };
    commands.extend(extra);
    let commands =
        commands.into_iter().enumerate().map(|(i, command)| CommandEnvelope { id: t * 100 + i as u64, command });
    TickInputs { tick: t, decisions, commands: commands.collect() }
}

fn foragers(seed: u64) -> WorldConfig {
    let mut config = mvp(seed);
    config.agent_count = 6;
    config
}

/// Chunks that store records and are not active: ground that sleeps.
fn sleeping_stored(w: &World) -> usize {
    let active: BTreeSet<ChunkPos> = w.active_chunks().collect();
    w.state().chunks.keys().filter(|pos| !active.contains(pos)).count()
}

// ---------------------------------------------------------------------------
// What is kept of seen ground between observations is invisible.
// ---------------------------------------------------------------------------

/// `observations` keeps for the day what untouched ground shows and works
/// out only the patches with a plant record; `observe` works everything
/// out anew. Runs a world and compares the two for every agent at every
/// tick; `reload_at` puts the world through its state once on the way.
fn perceive_both_ways(config: WorldConfig, days: u64, reload_at: Option<u64>) -> Vec<CellObs> {
    let mut w = World::genesis(config.clone()).unwrap().0;
    let mut seen = Vec::new();
    for tick in 0..days * TICKS_PER_DAY {
        if reload_at == Some(tick) {
            w = World::from_state(config.clone(), w.state().clone()).unwrap();
        }
        let obs = w.observations();
        let anew: Vec<Observation> = w.state().body.ids().filter_map(|id| w.observe(id)).collect();
        assert_eq!(obs, anew, "tick {tick}");
        if tick % 7 == 0 {
            assert_eq!(w.observations(), anew, "tick {tick}: asked twice");
        }
        seen.extend(obs.iter().flat_map(|o| o.cells.iter().copied()));
        w.step(&script(&w, &obs, 90)).unwrap();
    }
    seen
}

#[test]
fn what_is_kept_of_seen_ground_changes_nothing_perceived() {
    // Spring: eating, regrowth, operator food and growth commands, nights,
    // squares over one, two and four chunks (the start is at a corner).
    let seen = perceive_both_ways(foragers(7), 7, Some(4 * TICKS_PER_DAY + 333));
    let corner = |c: &&CellObs| c.food > 0 && c.species != NO_SPECIES;
    assert!(seen.iter().any(|c| c.water) && seen.iter().filter(corner).count() > 1000);
    // Winter: frost and snow come and go with the days.
    let mut config = foragers(7);
    config.climate = "harsh".into();
    config.start.day_of_year = 300;
    let seen = perceive_both_ways(config, 20, None);
    let count = |what: fn(&CellObs) -> bool| seen.iter().filter(|c| what(c)).count();
    let (snow, ice, bare) = (count(|c| c.snow), count(|c| c.frozen), count(|c| !c.snow && !c.water));
    assert!(snow > 0 && ice > 0 && bare > 0, "the winter leg: snow {snow}, ice {ice}, bare land {bare}");
}

// ---------------------------------------------------------------------------
// Acceptance item 15: the cache is invisible.
// ---------------------------------------------------------------------------

#[test]
fn the_cache_of_generated_ground_is_invisible() {
    const DAYS: u64 = 30;
    let config = foragers(7);
    let (mut lead, _) = World::genesis(config.clone()).unwrap();
    let mut others: Vec<(String, World)> = [0, 4, 192]
        .into_iter()
        .map(|extra| {
            let mut w = World::genesis(config.clone()).unwrap().0;
            w.set_cache_extra(extra);
            assert_eq!(w.cache().extra(), extra);
            (format!("{extra} extra slots"), w)
        })
        .collect();
    // A world whose ground was made beforehand, in a shuffled order.
    let mut shuffled = World::genesis(config.clone()).unwrap().0;
    let home = chunk_of(shuffled.state().start).0;
    let mut around: Vec<ChunkPos> =
        (-4..=4).flat_map(|dy| (-4..=4).map(move |dx| ChunkPos { cy: home.cy + dy, cx: home.cx + dx })).collect();
    let mut rng = stream(15, 0, Subsystem::Brain, 0, 0);
    for i in (1..around.len()).rev() {
        around.swap(i, below(&mut rng, i as u32 + 1) as usize);
    }
    around.iter().for_each(|pos| shuffled.warm(*pos));
    assert!(shuffled.cache().len() >= around.len());
    others.push(("made beforehand, shuffled".into(), shuffled));

    let (mut slept, mut most_bases) = (0usize, 0usize);
    for tick in 0..DAYS * TICKS_PER_DAY {
        let inputs = script(&lead, &lead.observations(), 150);
        let events = lead.step(&inputs).unwrap();
        let hash = lead.state_hash();
        for (name, w) in &mut others {
            assert_eq!(w.step(&inputs).unwrap(), events, "{name}, tick {tick}");
            assert_eq!(w.state_hash(), hash, "{name}, tick {tick}");
        }
        slept = slept.max(sleeping_stored(&lead));
        most_bases = most_bases.max(lead.cache().len());
        // A world that comes back from a saved state has an empty cache
        // and no settle marks: it goes on through the same states.
        if tick == 11 * TICKS_PER_DAY + 400 {
            assert!(sleeping_stored(&lead) > 0, "a save while ground with records sleeps");
            let state: WorldState = postcard::from_bytes(&postcard::to_allocvec(lead.state()).unwrap()).unwrap();
            let loaded = World::from_state(config.clone(), state).unwrap();
            assert_eq!(loaded.state_hash(), hash);
            others.push(("loaded on day 11".into(), loaded));
        }
    }
    // The run was a busy one: the foragers lived, ate and left ground
    // with records behind.
    let eaten: u64 = lead.state().eaten.iter().sum();
    assert!(lead.alive() >= 1 && eaten > 2000, "foragers alive: {}, units eaten: {eaten}", lead.alive());
    assert!(slept >= 3, "chunks with records that slept at once: {slept}");
    // The world without extra slots holds the active chunks only (at most
    // four per agent); the others never more than the limit beside them.
    let bare = &others[0].1;
    assert_eq!(bare.cache().len(), bare.active_chunks().count());
    assert!(bare.cache().len() <= 4 * bare.alive());
    assert!(most_bases <= 4 * config.agent_count as usize + BASE_CACHE_EXTRA, "{most_bases} bases");
    for (name, w) in &others {
        assert!(w.check_roots().is_ok(), "{name}");
        assert_eq!(w.state(), lead.state(), "{name}");
    }
}

// ---------------------------------------------------------------------------
// Acceptance item 17: settle on waking = tested every hour.
// ---------------------------------------------------------------------------

#[test]
fn settling_on_waking_equals_testing_every_hour() {
    let config = mvp(1);
    let calendar = Calendar::new(config.start);
    let day0 = calendar.day(0);
    let preset = config.catalog.climate(&config.climate).unwrap();
    let last_day = day0 + 5 * 365;
    let mut climate = ClimateTable::new(preset, config.seed, config.rng_salt, day0);
    climate.ensure(last_day);
    let mut flora = FloraTable::new(&config.catalog, &climate, day0);
    flora.ensure(&climate, last_day);
    let env = Env { config: &config, climate: &climate, flora: &flora, calendar };
    let now_at = |tick: Tick| Now { tick, day: calendar.day(tick), ..Now::default() };
    let growing: Vec<u16> = (0..config.catalog.plants.len())
        .filter(|s| config.catalog.plants[*s].growth != Growth::None)
        .map(|s| s as u16)
        .collect();
    assert!(growing.len() >= 8, "every species of the pack that gives food");

    let mut rng = stream(17, 0, Subsystem::Brain, 0, 0);
    // [regrowing, crop] × [kept, dropped]
    let mut outcomes = [[0u32; 2]; 2];
    let mut longest = 0u64;
    for case in 0..900u64 {
        let species = growing[(case % growing.len() as u64) as usize];
        let plant = &config.catalog.plants[usize::from(species)];
        let richness = 1 + below(&mut rng, 255) as u8;
        let regrowth = [0, 25, 100, 100, 100, 300, 1000][below(&mut rng, 7) as usize];
        let since = u64::from(below(&mut rng, TICKS_PER_YEAR as u32));
        // Sleeps of hours, of weeks and of up to three years.
        let hours = match case % 3 {
            0 => below(&mut rng, 72),
            1 => below(&mut rng, 24 * 60),
            _ => below(&mut rng, 24 * 365 * 3),
        };
        let first = hour_end_at_or_after(since);
        let upto = first + u64::from(hours) * TICKS_PER_HOUR;
        longest = longest.max(upto - since);
        let patch = Patch::land(100).with_plant(species, richness);
        let crop = matches!(plant.growth, Growth::Fruiting(_));
        let eaten = if crop {
            let season = flora.get(calendar.day(since), species).season - i32::from(below(&mut rng, 6) == 0);
            Eaten { units: 1 + below(&mut rng, 30) as u16, since, season }
        } else {
            let full = env.plant_units_given(None, regrowth, &now_at(since), &patch);
            Eaten { units: below(&mut rng, u32::from(full) + 1) as u16, since, season: 0 }
        };
        let record = PlantRecord { eaten: Some(eaten), extra: if case % 19 == 0 { 2 } else { 0 } };

        // The rule of a map that is visited every hour, hour by hour.
        let every_hour = |after: Option<Tick>, upto: Tick| {
            let mut hour = hour_end_at_or_after(after.map_or(since, |a| since.max(a + 1)));
            while hour <= upto {
                let now = now_at(hour);
                let gone = record.extra == 0
                    && if crop {
                        eaten.season != flora.get(now.day, species).season
                    } else {
                        env.plant_units_given(Some(eaten), regrowth, &now, &patch)
                            >= env.plant_units_given(None, regrowth, &now, &patch)
                    };
                if gone {
                    return true;
                }
                hour += TICKS_PER_HOUR;
            }
            false
        };
        let settle = env.settle(regrowth);
        let at = |after, upto| settle.would_drop(&record, species, richness, after, upto);
        let label = format!("case {case}: {} richness {richness} growth {regrowth}% {record:?} upto {upto}", plant.id);
        let expected = every_hour(None, upto);
        assert_eq!(at(None, upto), expected, "{label}");
        outcomes[usize::from(crop)][usize::from(expected)] += u32::from(record.extra == 0);
        // A settle mark in between changes nothing: tested through the
        // mark, then from it, is tested throughout.
        let mark = first + u64::from(below(&mut rng, hours + 1)) * TICKS_PER_HOUR;
        assert_eq!(at(Some(mark), upto), every_hour(Some(mark), upto), "{label}, from the mark {mark}");
        assert_eq!(at(None, mark) || at(Some(mark), upto), expected, "{label}, around the mark {mark}");
        // No hour end between the record and the question: nothing to test.
        if let Some(before) = hour_end_at_or_before(since).filter(|h| *h < since) {
            assert!(!at(None, before), "{label}");
            assert!(!at(Some(upto), upto), "{label}");
        }
        // Operator food keeps a record whatever its plant is like.
        assert!(record.extra == 0 || !expected, "{label}");
    }
    assert!(longest > 24 * 365 * 3 * TICKS_PER_HOUR * 9 / 10, "the longest sleep: {longest} ticks");
    for (kind, counts) in ["regrowing", "crop"].iter().zip(outcomes) {
        assert!(counts[0] >= 30 && counts[1] >= 30, "{kind}: kept {}, dropped {}", counts[0], counts[1]);
    }

    // A whole chunk at once: what is dropped is what the rule drops.
    let regrows = |s: &&u16| matches!(config.catalog.plants[usize::from(**s)].growth, Growth::Vegetative(_));
    let sp = *growing.iter().find(regrows).unwrap();
    let source = FlatSource::with(move |x, _| Patch::land(50).with_plant(sp, 1 + (x.rem_euclid(64) * 4) as u8));
    let base = source.generate(ChunkPos { cy: 3, cx: -2 }, &config.catalog);
    let settle = env.settle(100);
    let (since, upto) = (5000, hour_end_at_or_after(5000 + 90 * TICKS_PER_DAY));
    let mut delta = ChunkDelta::default();
    for li in (0..CHUNK_CELLS as u16).step_by(37) {
        let eaten = Some(Eaten { units: li % 3, since, season: 0 });
        delta.plants.insert(li, PlantRecord { eaten, extra: u16::from(li % 5 == 0) });
    }
    let kept: Vec<u16> = delta
        .plants
        .iter()
        .filter(|(li, r)| !settle.would_drop(r, sp, base.richness[usize::from(**li)], None, upto))
        .map(|(li, _)| *li)
        .collect();
    let all = delta.plants.len();
    assert!(settle.settle(&mut delta, &base, None, upto));
    assert_eq!(delta.plants.keys().copied().collect::<Vec<_>>(), kept);
    assert!(
        kept.len() < all && kept.iter().filter(|li| *li % 5 == 0).count() == (0..CHUNK_CELLS).step_by(37 * 5).count()
    );
    assert!(!settle.settle(&mut delta, &base, Some(upto), upto), "settled through the mark already");
}

/// Acceptance item 17, the world: a run equals, in every food value read,
/// one whose active radius is so large that nothing sleeps, and one
/// without the sweep.
#[test]
fn ground_that_sleeps_gives_the_food_of_ground_that_never_does() {
    // 21 days: since sight (#46) a forager makes out food only near and
    // eats less, and 14 days no longer gave the sweep enough to drop.
    const DAYS: u64 = 21;
    const RANGE: i32 = 120;
    let config = foragers(42);
    let world = |tuning: Tuning| {
        let mut w = World::genesis(config.clone()).unwrap().0;
        w.set_tuning(tuning);
        assert_eq!(w.tuning(), tuning);
        w
    };
    let mut usual = World::genesis(config.clone()).unwrap().0;
    assert_eq!(usual.tuning(), Tuning { active_radius: ACTIVE_RADIUS, sweep: SWEEP });
    // Nobody goes further than RANGE (+ a little) from the start, so
    // everything ever eaten from stays within this radius of everybody.
    let mut sleepless = world(Tuning { active_radius: 2 * RANGE + 3 * CHUNK, sweep: SWEEP });
    let mut unswept = world(Tuning { active_radius: ACTIVE_RADIUS, sweep: 0 });

    let (mut slept, mut differed, mut waiting) = (0usize, 0u64, 0usize);
    for tick in 0..DAYS * TICKS_PER_DAY {
        // Everything every agent perceives, the food of every patch in
        // sight included, is the same in the three worlds…
        let obs = usual.observations();
        assert_eq!(sleepless.observations(), obs, "tick {tick}: against ground that never sleeps");
        assert_eq!(unswept.observations(), obs, "tick {tick}: against ground without the sweep");
        let inputs = script(&usual, &obs, RANGE);
        // …and so is everything that happens.
        let events = usual.step(&inputs).unwrap();
        assert_eq!(sleepless.step(&inputs).unwrap(), events, "tick {tick}");
        assert_eq!(unswept.step(&inputs).unwrap(), events, "tick {tick}");
        for other in [&sleepless, &unswept] {
            let (a, b) = (usual.state(), other.state());
            assert!(a.pos == b.pos && a.body == b.body && a.eaten == b.eaten && a.dead == b.dead, "tick {tick}");
            assert_eq!(a.discovered, b.discovered, "tick {tick}");
        }
        // Nothing sleeps there: every stored chunk is active.
        assert_eq!(sleeping_stored(&sleepless), 0, "tick {tick}");
        slept = slept.max(sleeping_stored(&usual));
        differed += u64::from(usual.state().chunks != sleepless.state().chunks);
        let records = |w: &World| w.state().chunks.values().map(|d| d.plants.len()).sum::<usize>();
        waiting = waiting.max(records(&unswept).saturating_sub(records(&usual)));
    }
    let eaten: u64 = usual.state().eaten.iter().sum();
    assert!(usual.alive() >= 1 && eaten > 1000, "foragers alive: {}, units eaten: {eaten}", usual.alive());
    // The test tested something: ground with records slept, kept records
    // the hourly rule had dropped elsewhere, and the sweep cleaned up.
    assert!(slept >= 3, "chunks with records that slept at once: {slept}");
    assert!(differed > 1000, "ticks on which sleeping ground held other records: {differed}");
    assert!(waiting >= 10, "records the sweep dropped and its absence kept: {waiting}");
    // What the three worlds keep in store differs; what any patch offers
    // does not, wherever a record is or was.
    let stored: BTreeSet<ChunkPos> =
        [&usual, &sleepless, &unswept].iter().flat_map(|w| w.state().chunks.keys().copied()).collect();
    let mut compared = 0;
    for chunk in stored {
        let locals: BTreeSet<u16> = [&usual, &sleepless, &unswept]
            .iter()
            .filter_map(|w| w.state().chunks.get(&chunk))
            .flat_map(|d| d.plants.keys().copied())
            .collect();
        for li in locals {
            let (x, y) = (chunk.cx * CHUNK + i32::from(li) % CHUNK, chunk.cy * CHUNK + i32::from(li) / CHUNK);
            let food = usual.food_at(x, y);
            assert_eq!(sleepless.food_at(x, y), food, "({x}, {y})");
            assert_eq!(unswept.food_at(x, y), food, "({x}, {y})");
            assert_eq!(sleepless.record_at(x, y), usual.record_at(x, y), "({x}, {y})");
            compared += 1;
        }
    }
    assert!(compared > 100, "patches with a record somewhere: {compared}");
    // The sleepless world is the reference: an hour end leaves no record
    // there that the rule would drop, so it stores live differences only.
    for w in [&usual, &sleepless, &unswept] {
        assert!(w.check_roots().is_ok());
    }
}

// ---------------------------------------------------------------------------
// Discovery, the census window, the state hash.
// ---------------------------------------------------------------------------

#[test]
fn what_awake_agents_see_goes_on_the_map_of_discovered_ground() {
    let mut config = mvp(3);
    config.agent_count = 3;
    let (mut w, events) = World::with_source(config.clone(), Box::new(FlatSource::new(120)), window0()).unwrap();
    // At once: the founders' sight boxes, an event per chunk in map order.
    let found = |events: &[Event]| -> Vec<(ChunkPos, EntityId)> {
        events
            .iter()
            .filter_map(|e| match e.kind {
                EventKind::ChunkDiscovered { cx, cy } => Some((ChunkPos { cy, cx }, e.agent.unwrap())),
                _ => None,
            })
            .collect()
    };
    let first = found(&events);
    assert!(!first.is_empty());
    assert!(first.windows(2).all(|p| p[0].0 < p[1].0), "{first:?}");
    assert_eq!(first.iter().map(|f| f.0).collect::<Vec<_>>(), w.state().discovered.keys().copied().collect::<Vec<_>>());
    for (id, p) in w.state().pos.iter() {
        let sight = w.observe(id).unwrap();
        assert!(sight.cells.len() >= 9);
        assert!(sight.cells.iter().all(|c| seen(&w, p.x + i32::from(c.dx), p.y + i32::from(c.dy))), "{id}");
    }
    for (chunk, by) in &first {
        let entry = w.state().discovered[chunk];
        assert_eq!((entry.tick, entry.by), (0, *by));
        // The lowest id among those who see the chunk.
        let sees = |id: EntityId, p: &Pos| {
            let at = |c: &CellObs| chunk_of(Pos { x: p.x + i32::from(c.dx), y: p.y + i32::from(c.dy) }).0;
            w.observe(id).unwrap().cells.iter().any(|c| at(c) == *chunk)
        };
        assert_eq!(w.state().pos.iter().find(|(id, p)| sees(*id, p)).map(|(id, _)| id), Some(*by));
    }

    // A walker leaves a trail of blocks, not whole chunks. The others stay.
    let walker = EntityId(2);
    let from = pos(&w, walker);
    let before: BTreeSet<ChunkPos> = w.state().discovered.keys().copied().collect();
    let mut new_chunks = Vec::new();
    for _ in 0..300 {
        let tick = w.tick();
        let events = w.step(&decide(&w, &[(walker, Action::Move(Dir::E))])).unwrap();
        for (chunk, by) in found(&events) {
            assert_eq!(by, walker);
            assert_eq!(w.state().discovered[&chunk].tick, tick);
            new_chunks.push(chunk);
        }
    }
    assert_eq!(pos(&w, walker), Pos { x: from.x + 300, y: from.y });
    let now: BTreeSet<ChunkPos> = w.state().discovered.keys().copied().collect();
    assert_eq!(now.difference(&before).copied().collect::<Vec<_>>(), {
        let mut sorted = new_chunks.clone();
        sorted.sort();
        sorted
    });
    assert!((4..=12).contains(&new_chunks.len()), "{new_chunks:?}");
    assert!((from.x..=from.x + 300).all(|x| seen(&w, x, from.y)));
    // 24 patches (three blocks) off the trail nothing is seen, and a chunk
    // on the trail is far from all seen.
    assert!((from.x + 40..=from.x + 260).all(|x| !seen(&w, x, from.y - 24) && !seen(&w, x, from.y + 24)));
    let on_trail = w.state().discovered[&chunk_of(Pos { x: from.x + 150, y: from.y }).0];
    assert!((8..=24).contains(&on_trail.count()), "blocks of a crossed chunk: {}", on_trail.count());
    assert!(w.check_roots().is_ok());

    // Asleep, an agent sees nothing: put one to sleep far away.
    let sleeper = EntityId(3);
    w.step(&decide(&w, &[(sleeper, Action::Sleep)])).unwrap();
    let mut state = w.state().clone();
    let far = Pos { x: 5000, y: -7000 };
    state.pos.insert(sleeper, far);
    let mut moved = World::from_state_with_source(config, Box::new(FlatSource::new(120)), state).unwrap();
    for _ in 0..5 {
        moved.step(&decide(&moved, &[(sleeper, Action::Sleep)])).unwrap();
    }
    assert!(!seen(&moved, far.x, far.y));
    // Its chunk is active all the same: agents make ground active asleep or awake.
    assert!(moved.active_chunks().any(|c| c == chunk_of(far).0));
    // It wakes (that takes the tick) and looks around.
    let events = moved.step(&idle(&moved)).unwrap();
    assert!(seen(&moved, far.x, far.y));
    assert_eq!(found(&events), [(chunk_of(far).0, sleeper)]);
}

/// Discovery is operator knowledge: no rule and no observation may read it.
/// Like `tests/purity.rs`, this reads the sources: the map is touched only
/// where it is written, saved, hashed and counted.
#[test]
fn the_discovery_map_is_out_of_reach_of_rules_and_observations() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = 0;
    // Sources of `src/` and of its module folders (e.g. `signal/`).
    let mut paths = Vec::new();
    let mut dirs = vec![dir.clone()];
    while let Some(d) = dirs.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                paths.push(path);
            }
        }
    }
    for path in paths {
        let name = path.strip_prefix(&dir).unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        files += 1;
        let between = |from: &str, to: &str| {
            let a = text.find(from).unwrap_or_else(|| panic!("{name}: `{from}`"));
            let b = a + text[a..].find(to).unwrap_or_else(|| panic!("{name}: `{to}`"));
            (a, b)
        };
        let allowed: Vec<(usize, usize)> = match name.as_str() {
            // Written by `discover` alone.
            "systems.rs" => vec![between("pub(crate) fn discover(", "\n}\n")],
            // The state itself, loading, hashing, the founders' first
            // look, the day's count.
            "world.rs" => vec![
                between("pub struct WorldState {", "\n}\n"),
                between("fn build(", "fn wake("),
                between("fn sync_hashes(", "pub fn genesis("),
                between("pub fn with_source(", "pub fn config("),
                between("pub fn state_hash(", "fn spawn_founders("),
                between("pub fn day_stats(", "\n    }\n}\n"),
            ],
            _ => vec![],
        };
        for (at, _) in text.match_indices("discovered") {
            let line = text[..at].lines().count();
            let code = text[..at].rsplit('\n').next().unwrap();
            if code.contains("//") || text[at..].starts_with("discovered_") {
                continue;
            }
            assert!(
                allowed.iter().any(|(a, b)| (*a..*b).contains(&at)),
                "{name}:{line}: the discovery map is read here"
            );
        }
        // What an agent perceives is built here, and nowhere near the map.
        if name == "world.rs" {
            let (a, b) = between("fn seen_agents(", "pub fn day_stats(");
            assert!(text[a..b].contains("fn observe_with(") && text[a..b].contains("fn cell_now("));
            assert!(!text[a..b].contains("discover"));
        }
        if name == "obs.rs" {
            assert!(!text.contains("discover"));
        }
    }
    assert!(files > 10);
}

#[test]
fn the_census_window_follows_the_group_and_shares_do_not_jump() {
    let mut config = mvp(4);
    config.agent_count = 5;
    // Greens are up in April, when the world starts.
    let sp = config.catalog.plant_index("greens").unwrap();
    // The same thin cover of one plant everywhere.
    let source = FlatSource::with(move |x, y| match (x + 2 * y).rem_euclid(5) {
        0 => Patch::land(120).with_plant(sp, 200),
        _ => Patch::land(120),
    });
    let (mut w, _) = World::with_source(config, Box::new(source), window0()).unwrap();
    assert_eq!(w.state().census, window0());
    let ids: Vec<EntityId> = w.state().body.ids().collect();
    let cal = w.calendar();
    // A day: `steps` steps to the south-east, then sleep. The operator
    // keeps thirst away.
    let day = |w: &mut World, steps: u64| {
        let from = w.tick();
        loop {
            let (t, end) = (w.tick(), cal.is_day_end(w.tick()));
            let action = if t - from < steps { Action::Move(Dir::SE) } else { Action::Sleep };
            let mut inputs = decide(w, &ids.iter().map(|id| (*id, action)).collect::<Vec<_>>());
            if t % 300 == 0 {
                let tend = |(i, agent): (usize, &EntityId)| CommandEnvelope {
                    id: t * 10 + i as u64,
                    command: WorldCommand::TendAgent { agent: *agent, need: Need::Thirst },
                };
                inputs.commands = ids.iter().enumerate().map(tend).collect();
            }
            w.step(&inputs).unwrap();
            if end {
                return w.day_stats();
            }
        }
    };
    let away = day(&mut w, 500);
    assert_eq!(away.alive, 5);
    let mut xs: Vec<i32> = w.state().pos.iter().map(|(_, p)| p.x).collect();
    let mut ys: Vec<i32> = w.state().pos.iter().map(|(_, p)| p.y).collect();
    xs.sort();
    ys.sort();
    let (mx, my) = (xs[2], ys[2]);
    assert!(mx > 400 && my > 400, "the group walked: ({mx}, {my})");
    // The window is where the group is: its middle in the middle half.
    let corner = |v: i32| (v + CHUNK / 2).div_euclid(CHUNK) - 1;
    assert_eq!(away.area, ChunkPos { cy: corner(my), cx: corner(mx) });
    assert_eq!(w.state().census, away.area);
    assert_ne!(away.area, window0());
    assert!((CHUNK / 2..=3 * CHUNK / 2).contains(&(mx - away.area.cx * CHUNK)));
    assert!((CHUNK / 2..=3 * CHUNK / 2).contains(&(my - away.area.cy * CHUNK)));
    // Another place, the same kind of ground: the totals are those of the
    // window, and the shares are what they are at the start.
    let then = w.climate().now(&cal, w.tick() - 1);
    let home = w.window_stats(window0(), &then);
    let there = w.window_stats(away.area, &then);
    assert_eq!((&there.food, &there.food_peak, there.food_extra), (&away.food, &away.food_peak, away.food_extra));
    assert_eq!((away.basin_cells, away.water_cells, away.frozen_cells), (0, 0, 0));
    let (peak, peak_home) = (away.food_peak[usize::from(sp)], home.food_peak[usize::from(sp)]);
    assert!(peak > 0 && away.food_peak.iter().sum::<u64>() == peak);
    assert!(peak.abs_diff(peak_home) * 100 <= peak_home, "{peak} vs {peak_home}");
    let share = |food: &[u64], peak: u64| food.iter().sum::<u64>() * 1000 / peak;
    let (now, at_home) = (share(&away.food, peak), share(&home.food, peak_home));
    assert!(now > 0 && now.abs_diff(at_home) <= 10, "{now} ‰ vs {at_home} ‰");
    // A window nobody moved out of stays where it is.
    assert_eq!(day(&mut w, 0).area, away.area);
    assert_eq!(w.food_by_species().0.len(), away.food.len());
}

#[test]
fn everything_about_the_ground_in_the_state_is_in_the_hash() {
    let (mut w, _) = World::genesis(mvp(9)).unwrap();
    for _ in 0..10 {
        w.step(&idle(&w)).unwrap();
    }
    let hash_of = |change: &dyn Fn(&mut WorldState)| {
        let mut state = w.state().clone();
        change(&mut state);
        World::from_state(w.config().clone(), state).map(|w| w.state_hash())
    };
    let same = hash_of(&|_| {}).unwrap();
    assert_eq!(same, w.state_hash());
    let seen = *w.state().discovered.keys().next().unwrap();
    let food = PlantRecord { eaten: None, extra: 1 };
    let changes: [&dyn Fn(&mut WorldState); 8] = [
        &|s| s.start.x += 1,
        &|s| s.census.cx += 1,
        &|s| s.sweep.cy -= 1,
        &|s| s.discovered.get_mut(&seen).unwrap().blocks[7] ^= 0x80,
        &|s| {
            let entry = s.discovered.get_mut(&seen).unwrap();
            entry.by = EntityId(entry.by.0 % 3 + 1);
        },
        &|s| {
            s.discovered.insert(ChunkPos { cy: 900, cx: -900 }, Discovery { tick: 3, by: EntityId(1), blocks: [1; 8] });
        },
        &|s| {
            s.chunks.entry(ChunkPos { cy: 5, cx: 5 }).or_default().plants.insert(9, food);
        },
        &|s| {
            s.chunks.entry(ChunkPos { cy: 5, cx: -5 }).or_default().plants.insert(9, food);
        },
    ];
    let mut hashes = BTreeSet::from([same]);
    for (i, change) in changes.iter().enumerate() {
        assert!(hashes.insert(hash_of(*change).unwrap()), "change {i} is not in the hash, or equals another");
    }
    // A saved state that cannot be: refused, in Russian.
    let broken: [&dyn Fn(&mut WorldState); 6] = [
        &|s| {
            s.chunks.insert(ChunkPos { cy: 0, cx: 0 }, ChunkDelta::default());
        },
        &|s| {
            s.chunks.entry(ChunkPos { cy: 0, cx: 0 }).or_default().plants.insert(4096, food);
        },
        &|s| {
            s.chunks.entry(ChunkPos { cy: 0, cx: i32::MAX }).or_default().plants.insert(1, food);
        },
        &|s| s.discovered.get_mut(&seen).unwrap().by = EntityId(s.next_entity),
        &|s| {
            s.pos.insert(EntityId(1), Pos { x: MAX_COORD + 1, y: 0 });
        },
        &|s| s.census.cy = i32::MIN,
    ];
    for (i, change) in broken.iter().enumerate() {
        let Err(error) = hash_of(*change) else { panic!("broken state {i} was taken") };
        assert!(error.to_string().starts_with("повреждённое состояние мира"), "{error}");
    }
}

// ---------------------------------------------------------------------------
// The fall rule on patches.
// ---------------------------------------------------------------------------

#[test]
fn a_fall_needs_broken_ground_or_a_steep_way_down() {
    let mut config = mvp(6);
    config.agent_count = 1;
    for d in &mut config.catalog.diseases {
        d.introduction_ppm = 0;
    }
    // Every dangerous step is a fall, and everybody counts as exhausted.
    config.physiology.fall_chance = 1000;
    config.physiology.fall_energy = NEED_MAX;
    assert_eq!(config.physiology.fall_drop, 30);
    // Pairs of patches side by side on rows 1000, 1010, …: the step goes
    // from x = 1000 to x = 1001.
    let pairs: [(Patch, Patch, bool, &str); 8] = [
        (Patch::land(500), Patch { rugged: 40, ..Patch::land(499) }, true, "down onto broken ground"),
        (Patch::land(500), Patch { rugged: 29, ..Patch::land(499) }, false, "down onto ground not broken enough"),
        (Patch::land(500), Patch { rugged: 30, ..Patch::land(499) }, true, "exactly at the limit"),
        (Patch::land(1000), Patch::land(250), true, "75 m down in one patch: a cliff"),
        (Patch::land(1000), Patch::land(251), false, "a little less than a cliff"),
        (Patch::land(100), Patch { rugged: 255, ..Patch::land(900) }, false, "up, however broken"),
        (Patch::land(300), Patch { rugged: 255, ..Patch::land(300) }, false, "level, however broken"),
        (Patch::land(40_000), Patch::land(39_990), false, "a gentle step four kilometres up"),
    ];
    let ground = pairs.map(|(from, to, _, _)| (from, to));
    let source = FlatSource::with(move |x, y| {
        let row = (y - 1000) / 10;
        match (x, (y - 1000) % 10 == 0 && (0..8).contains(&row)) {
            (1000, true) => ground[row as usize].0,
            (1001, true) => ground[row as usize].1,
            _ => Patch::land(120),
        }
    });
    let (mut w, _) = World::with_source(config, Box::new(source), window0()).unwrap();
    assert_eq!(step_drop(1000, 250, 0), 30);
    assert_eq!(step_drop(250, 1000, 255), 0);
    assert_eq!(step_drop(i32::MAX, i32::MIN, 3), u16::MAX);
    for (row, (from, to, falls, what)) in pairs.iter().enumerate() {
        let y = 1000 + 10 * row as i32;
        w.step(&command(&w, row as u64, WorldCommand::SpawnAgent { x: 1000, y, sex: None, age_years: Some(30) }))
            .unwrap();
        let id = EntityId(w.state().next_entity - 1);
        let seen = w.observe(id).unwrap();
        assert_eq!(seen.elevation, from.elevation);
        let east = seen.cells.iter().find(|c| (c.dx, c.dy) == (1, 0)).unwrap();
        assert_eq!((east.elevation, east.rugged), (to.elevation, to.rugged), "{what}");
        let energy = w.state().body.get(id).unwrap().energy;
        let events = w.step(&decide(&w, &[(id, Action::Move(Dir::E))])).unwrap();
        assert_eq!(pos(&w, id), Pos { x: 1001, y }, "{what}");
        let fell = events.iter().any(|e| e.agent == Some(id) && matches!(e.kind, EventKind::Injured { .. }));
        assert_eq!(fell, *falls, "{what}");
        // Climbing costs by the decimetre, on heights of any size.
        let phys = &w.config().physiology;
        let climb = (to.elevation - from.elevation).max(0) as u32;
        let spent = energy - w.state().body.get(id).unwrap().energy;
        assert!(spent >= phys.energy_per_step + climb * phys.energy_per_dm_climb, "{what}: {spent}");
        assert!(spent < phys.energy_per_step + climb * phys.energy_per_dm_climb + 2000, "{what}: {spent}");
    }
    // Air is colder up there: 6.5 °C per km, counted from sea level.
    let high = w.observe(EntityId(w.state().next_entity - 1)).unwrap();
    let low = w.observe(EntityId(w.state().next_entity - 2)).unwrap();
    assert!(i32::from(low.felt_temp) - i32::from(high.felt_temp) > 200, "{} vs {}", low.felt_temp, high.felt_temp);
}
