//! The craft mind (`docs/design/material-culture.md`, section 12, step 6):
//! learning progress, emulation of seen products, and an agent that finds
//! by itself that striking one pebble with another drops sharp flakes.

use genesis_brain::craft::{self, CraftCause, CraftMind, CraftParams, Key, Kind, Stats};
use genesis_core::lifecycle::LifeStage;
use genesis_core::matter;
use genesis_core::*;
use genesis_pack::mvp;

#[test]
fn progress_rises_while_learning_and_fades_once_mastered_or_hopeless() {
    for success in [true, false] {
        let mut s = Stats::default();
        let mut by_trial = Vec::new();
        for _ in 0..120 {
            s.record(success);
            by_trial.push(s.progress());
        }
        let peak = *by_trial.iter().max().unwrap();
        assert!(peak > 150, "{by_trial:?}");
        assert!(by_trial[119] < 10, "{by_trial:?}");
        assert!(by_trial[119] < by_trial[5]);
    }
    // Untried, the agent expects nothing either way.
    assert_eq!(Stats::default().predicted(), 500);
}

/// A world with one adult on a patch of river pebbles, holding a pebble in
/// each hand (as in genesis-core `tests/knap.rs`).
fn knapper(seed: u64) -> (World, EntityId) {
    let config = mvp(seed);
    let stock = config.catalog.stocks.iter().position(|s| s.id == "river_pebbles").unwrap() as u16;
    let (mut w, _) = World::genesis(config).unwrap();
    let start = w.state().start;
    let candidates: Vec<Pos> = (0..60)
        .flat_map(|r: i32| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))))
        .map(|(dx, dy)| Pos { x: start.x + dx, y: start.y + dy })
        .filter(|p| matter::stocks_of(&w.patch(p.x, p.y), &w.config().catalog).contains(&stock))
        .take(400)
        .collect();
    let mut found = None;
    for (k, at) in candidates.into_iter().enumerate() {
        let id = EntityId(w.state().next_entity);
        let spawn = WorldCommand::SpawnAgent { x: at.x, y: at.y, sex: None, age_years: Some(30) };
        let envelope = CommandEnvelope { id: k as u64 + 1, command: spawn };
        w.step(&TickInputs { tick: w.tick(), commands: vec![envelope], ..Default::default() }).unwrap();
        if w.state().body.contains(id) {
            found = Some(id);
            break;
        }
    }
    let id = found.expect("a patch with pebbles to stand on near the start");
    for _ in 0..200 {
        let h = w.state().hands.get(id).copied().unwrap_or_default();
        if h.left.is_some() && h.right.is_some() {
            return (w, id);
        }
        w.step(&decide(&w, id, Action::Pick(PickTarget::Stock(stock)))).unwrap();
    }
    panic!("no two pebbles in 200 picks");
}

fn decide(w: &World, agent: EntityId, action: Action) -> TickInputs {
    TickInputs { tick: w.tick(), decisions: vec![Decision { agent, action }], ..Default::default() }
}

/// The agent does whatever handling is most interesting, for `ticks`.
fn play(seed: u64, ticks: u32) -> (World, EntityId, CraftMind, Vec<EventKind>) {
    let (mut w, id) = knapper(seed);
    let mut mind = CraftMind::new(CraftParams::default());
    let mut prev = None;
    let mut events = Vec::new();
    for _ in 0..ticks {
        let obs = w.observe(id).unwrap();
        mind.observe(&obs, prev, w.tick());
        let options = mind.candidates(&obs, w.tick());
        let Some(best) = options.iter().max_by_key(|o| o.progress).copied() else { break };
        mind.chose(&obs, &best);
        prev = Some(best.action);
        let ev = w.step(&decide(&w, id, best.action)).unwrap();
        events.extend(ev.into_iter().filter(|e| e.agent == Some(id)).map(|e| e.kind));
    }
    (w, id, mind, events)
}

#[test]
fn an_agent_led_by_curiosity_strikes_off_flakes_and_learns_which_aims_work() {
    let (_, _, mind, events) = play(4, 80);
    let flakes = events.iter().filter(|k| matches!(k, EventKind::Struck { flake: Some(_), .. })).count();
    assert!(flakes > 0, "no flake in 80 ticks: {events:?}");
    let known = mind.summary();
    let strikes: Vec<_> = known.iter().filter(|k| k.key.kind == Kind::Strike).collect();
    // Every aim bin was tried on the pebble in the other hand before any
    // was repeated, and some worked.
    assert!(strikes.len() >= 12, "{known:?}");
    assert!(strikes.iter().any(|k| k.successes > 0), "{known:?}");
    // The record of the mind matches the world: one success per flake.
    let successes: u32 = strikes.iter().map(|k| k.successes).sum();
    assert!(successes as usize <= flakes);
}

#[test]
fn the_same_world_and_mind_give_the_same_play() {
    let (a, _, ma, ea) = play(4, 40);
    let (b, _, mb, eb) = play(4, 40);
    assert_eq!(ea, eb);
    assert_eq!(ma, mb);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn flakes_left_by_another_raise_the_interest_of_striking_that_stone() {
    let (w, id, maker, _) = play(4, 80);
    let obs = w.observe(id).unwrap();
    let flake = obs.pieces_here.iter().find(|p| p.edges > 0).expect("flakes on the ground").clone();
    // The maker knows the flakes are its own: no emulation.
    assert!(!maker.seen_worked.contains_key(&flake.substance));
    // A newcomer who sees them does.
    let mut other = CraftMind::new(CraftParams::default());
    other.observe(&obs, None, w.tick());
    assert!(other.seen_worked.contains_key(&flake.substance));
    let options = other.candidates(&obs, w.tick());
    let emulated = options
        .iter()
        .find(|o| matches!(o.cause, CraftCause::Emulate { substance } if substance == flake.substance))
        .expect("an emulation option");
    let p = CraftParams::default();
    assert_eq!(emulated.progress as u32, p.novelty_permille + p.emulation_permille);
    // Switched off, it is plain novelty.
    let mut plain = CraftMind::new(CraftParams { emulation_permille: 0, ..p });
    plain.observe(&obs, None, w.tick());
    for o in plain.candidates(&obs, w.tick()) {
        if matches!(o.cause, CraftCause::Emulate { .. }) {
            assert_eq!(o.progress as u32, p.novelty_permille);
        }
    }
}

#[test]
fn the_young_play_more_and_the_switch_turns_it_off() {
    let (w, id) = knapper(4);
    let adult = w.observe(id).unwrap();
    let mut child = adult.clone();
    child.life_stage = LifeStage::Child;
    let mind = CraftMind::new(CraftParams::default());
    let top = |o: &Observation, m: &CraftMind| m.candidates(o, 0).iter().map(|c| c.progress).max().unwrap();
    assert_eq!(top(&child, &mind) * 1000, top(&adult, &mind) * 1500);
    let off = CraftMind::new(CraftParams { juvenile_play_permille: 1000, ..CraftParams::default() });
    assert_eq!(top(&child, &off), top(&adult, &off));
    // Asleep, nothing is handled.
    let mut asleep = adult.clone();
    asleep.asleep = true;
    assert!(mind.candidates(&asleep, 0).is_empty());
}

/// Two adults on one pebble patch, each with a pebble in each hand.
fn pair(seed: u64) -> (World, EntityId, EntityId) {
    let (mut w, a) = knapper(seed);
    let at = *w.state().pos.get(a).unwrap();
    let b = EntityId(w.state().next_entity);
    let spawn = WorldCommand::SpawnAgent { x: at.x, y: at.y, sex: None, age_years: Some(30) };
    let envelope = CommandEnvelope { id: 9999, command: spawn };
    w.step(&TickInputs { tick: w.tick(), commands: vec![envelope], ..Default::default() }).unwrap();
    assert!(w.state().body.contains(b));
    let stock = w.config().catalog.stocks.iter().position(|s| s.id == "river_pebbles").unwrap() as u16;
    // It keeps only pebbles of the stone and size class of the
    // demonstrator's core, so that what it sees applies to what it holds.
    let core = w.state().hands.get(a).unwrap().left.unwrap();
    let like = |w: &World, p: EntityId| {
        let (c, q) = (w.state().pieces.get(core).unwrap(), w.state().pieces.get(p).unwrap());
        c.substance == q.substance && craft::size_class(c.mass_g) == craft::size_class(q.mass_g)
    };
    for _ in 0..3000 {
        let h = w.state().hands.get(b).copied().unwrap_or_default();
        let action = match (h.left, h.right) {
            (Some(l), Some(r)) if like(&w, l) && like(&w, r) => return (w, a, b),
            (Some(l), _) if !like(&w, l) => Action::Drop(Hand::Left),
            (_, Some(r)) if !like(&w, r) => Action::Drop(Hand::Right),
            _ => Action::Pick(PickTarget::Stock(stock)),
        };
        w.step(&decide(&w, b, action)).unwrap();
    }
    panic!("no two pebbles like the demonstrator's for the second agent");
}

/// The demonstrator's blow: one that often detaches a flake from a pebble.
const SHOWN: genesis_core::knap::Blow = genesis_core::knap::Blow { epa_deg: 55, pd_dmm: 50, force_permille: 1000 };

/// `b` watches `a` strike `watch` blows, then plays with its craft mind
/// until its own first flake; returns the cause of its first blow and its
/// blows until the flake (or None).
fn learner(seed: u64, watch: u32, params: CraftParams) -> (CraftMind, Option<CraftCause>, Option<u32>) {
    let (mut w, a, b) = pair(seed);
    let mut mind = CraftMind::new(params);
    let strike = Action::Strike { hand: Hand::Right, target: StrikeTarget::OtherHand, blow: SHOWN };
    for _ in 0..watch {
        let obs = w.observe(b).unwrap();
        mind.observe(&obs, None, w.tick());
        w.step(&decide(&w, a, strike)).unwrap();
    }
    let mut prev = None;
    let mut blows = 0;
    let mut first = None;
    for _ in 0..60 {
        let obs = w.observe(b).unwrap();
        mind.observe(&obs, prev, w.tick());
        let options: Vec<_> =
            mind.candidates(&obs, w.tick()).into_iter().filter(|o| matches!(o.action, Action::Strike { .. })).collect();
        let Some(best) = options.iter().max_by_key(|o| o.progress).copied() else { break };
        mind.chose(&obs, &best);
        prev = Some(best.action);
        first.get_or_insert(best.cause);
        blows += 1;
        let ev = w.step(&decide(&w, b, best.action)).unwrap();
        if ev.iter().any(|e| e.agent == Some(b) && matches!(e.kind, EventKind::Struck { flake: Some(_), .. })) {
            return (mind, first, Some(blows));
        }
    }
    (mind, first, None)
}

#[test]
fn a_blow_seen_working_up_close_is_tried_first() {
    let (watcher, first, _) = learner(4, 20, CraftParams::default());
    let flakes_seen: u32 = watcher.seen.values().map(|s| s.worked).sum();
    assert!(flakes_seen > 0, "the demonstrator struck off nothing in 20 blows: {:?}", watcher.seen);
    // Where it landed, as seen, falls around the aim's bin.
    let seen_bins: Vec<u8> = watcher.seen.keys().filter(|k| k.kind == Kind::Strike).map(|k| k.bin).collect();
    assert!(seen_bins.contains(&craft::nearest_bin(SHOWN.epa_deg, SHOWN.pd_dmm)), "{seen_bins:?}");
    // The watcher's first own blow is an aim it saw work, with whatever
    // stone it holds.
    match first {
        Some(CraftCause::Imitate { key, worked, .. }) => {
            assert!(worked > 0);
            let seen = Key { tool: craft::NONE, ..key };
            assert!(watcher.seen.get(&seen).is_some_and(|s| s.worked > 0), "{key:?} {:?}", watcher.seen);
        }
        other => panic!("first blow not by imitation: {other:?}"),
    }
}

#[test]
fn imitation_shortens_the_way_to_the_first_flake_and_can_be_switched_off() {
    let with = learner(4, 20, CraftParams::default()).2.expect("a flake with imitation");
    let off = CraftParams { imitation_permille: 0, ..CraftParams::default() };
    let (blind, first, without) = learner(4, 20, off);
    // Without the capacity, nothing is copied: aims are tried in turn
    // from the first.
    assert!(!matches!(first, Some(CraftCause::Imitate { .. })), "{first:?}");
    assert!(blind.seen.values().all(|s| s.watched > 0));
    assert!(without.is_none_or(|n| with <= n), "with {with}, without {without:?}");
}
