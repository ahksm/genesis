//! The craft mind (`docs/design/material-culture.md`, section 12, step 6):
//! learning progress, emulation of seen products, and an agent that finds
//! by itself that striking one pebble with another drops sharp flakes.

use genesis_brain::craft::{CraftCause, CraftMind, CraftParams, Kind, Stats};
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
    assert!(!maker.seen_worked.contains(&flake.substance));
    // A newcomer who sees them does.
    let mut other = CraftMind::new(CraftParams::default());
    other.observe(&obs, None, w.tick());
    assert!(other.seen_worked.contains(&flake.substance));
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
