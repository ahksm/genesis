//! Hearing (#47): a child's cry, footsteps and thunder heard through the
//! ear's threshold and the background noise; a cry from out of sight is a
//! sound with a bearing, never the child itself.

use genesis_core::*;
use genesis_pack::mvp;

/// A world on `ground`, at noon, with the first founder at (0, 0) and the
/// second at `other`; the rest far away. `young`: the second is a hungry
/// infant (it cries).
fn scene(ground: fn(i32, i32) -> Patch, other: (i32, i32), young: bool) -> (World, EntityId, EntityId) {
    let (w, _) = World::with_source(mvp(5), Box::new(FlatSource::new(120)), ChunkPos { cy: -1, cx: -1 }).unwrap();
    let mut state = w.state().clone();
    let ids: Vec<EntityId> = state.pos.ids().collect();
    for (k, id) in ids.iter().enumerate() {
        let p = match k {
            0 => Pos { x: 0, y: 0 },
            1 => Pos { x: other.0, y: other.1 },
            _ => Pos { x: 300 + 3 * k as i32, y: 300 },
        };
        state.pos.insert(*id, p);
        state.body.get_mut(*id).unwrap().moved = false;
    }
    state.tick = 6 * 60;
    if young {
        let life = state.life.get_mut(ids[1]).unwrap();
        life.age_at_spawn = 100 * 1440;
        let distress = w.config().catalog.life.distress;
        state.body.get_mut(ids[1]).unwrap().hunger = distress + 100_000;
    }
    let w = World::from_state_with_source(w.config().clone(), Box::new(FlatSource::with(ground)), state).unwrap();
    (w, ids[0], ids[1])
}

fn flat(_: i32, _: i32) -> Patch {
    Patch::land(120)
}

/// A ridge 10 m high two patches east of the listener.
fn ridge(x: i32, _: i32) -> Patch {
    Patch::land(if x == 2 { 220 } else { 120 })
}

fn rebuild(w: &World, state: WorldState, ground: fn(i32, i32) -> Patch) -> World {
    World::from_state_with_source(w.config().clone(), Box::new(FlatSource::with(ground)), state).unwrap()
}

#[test]
fn a_cry_behind_a_ridge_is_heard_but_the_child_is_not_seen() {
    let (w, a, b) = scene(ridge, (4, 0), true);
    assert!(w.in_distress(b));
    let o = w.observe(a).unwrap();
    assert!(!o.others.iter().any(|x| x.id == b), "out of sight, the child is not in the observation");
    let cry = o.heard.iter().find(|h| h.kind == SoundKind::CryLike).expect("the cry is heard");
    // East is 90°; the ear errs by some degrees in quiet air.
    let bearing = cry.bearing.unwrap();
    assert!((60..=120).contains(&bearing), "bearing {bearing}");
    // 300 m: 78 − 49.5 dB of spreading, a little air absorption.
    assert!((250..=300).contains(&cry.level), "level {}", cry.level);
    // Fed, it is quiet.
    let mut state = w.state().clone();
    state.body.get_mut(b).unwrap().hunger = 0;
    let w = rebuild(&w, state, ridge);
    assert!(w.observe(a).unwrap().heard.iter().all(|h| h.kind != SoundKind::CryLike));
}

#[test]
fn a_cry_far_off_fades_to_something_and_then_to_nothing() {
    let level = |d: i32| {
        let (w, a, _) = scene(flat, (d, 0), true);
        w.observe(a).unwrap().heard.iter().find(|h| h.bearing.is_some()).map(|h| (h.kind, h.level))
    };
    let near = level(3).unwrap();
    assert_eq!(near.0, SoundKind::CryLike);
    let far = level(60);
    assert!(far.is_none_or(|(k, l)| l < near.1 && (k == SoundKind::Unknown || l < 100)), "{far:?}");
}

#[test]
fn steps_are_heard_near_and_not_by_a_sleeper() {
    let (w, a, b) = scene(flat, (1, 0), false);
    assert!(w.observe(a).unwrap().heard.is_empty(), "nobody moved: silence");
    let mut state = w.state().clone();
    state.body.get_mut(b).unwrap().moved = true;
    let w2 = rebuild(&w, state.clone(), flat);
    let o = w2.observe(a).unwrap();
    // 75 m off: 55 dB at 1 m falls to 17.5 dB, only 5 dB over the masked
    // threshold of quiet air: «something», from the east.
    assert!(o.heard.iter().any(|h| h.kind == SoundKind::Unknown && h.bearing.is_some()), "{:?}", o.heard);
    // On its own patch (39 m): 23 dB, told as steps.
    state.pos.insert(b, Pos { x: 0, y: 0 });
    let w2 = rebuild(&w, state.clone(), flat);
    let o = w2.observe(a).unwrap();
    assert!(o.heard.iter().any(|h| h.kind == SoundKind::Steps && h.bearing.is_none()), "{:?}", o.heard);
    // Asleep, steps 75 m off do not wake.
    state.activity.insert(a, Activity::Asleep { since: state.tick });
    let w3 = rebuild(&w, state, flat);
    assert!(w3.observe(a).unwrap().heard.is_empty());
}

#[test]
fn a_sleeper_knows_the_crying_child_beside_it_and_a_farther_cry_only_as_a_sound() {
    let (w, a, b) = scene(flat, (1, 0), true);
    let mut state = w.state().clone();
    state.activity.insert(a, Activity::Asleep { since: state.tick });
    let w2 = rebuild(&w, state.clone(), flat);
    let o = w2.observe(a).unwrap();
    assert!(o.asleep && o.others.iter().any(|x| x.id == b && x.distress));
    // Three patches off (225 m, 31 dB): loud enough to wake, but only a
    // sound: not the child.
    state.pos.insert(b, Pos { x: 3, y: 0 });
    let w3 = rebuild(&w, state.clone(), flat);
    let o = w3.observe(a).unwrap();
    assert!(o.others.is_empty(), "{:?}", o.others);
    assert!(o.heard.iter().any(|h| h.kind == SoundKind::CryLike), "{:?}", o.heard);
    // Six patches off (450 m, 25 dB): it sleeps on.
    state.pos.insert(b, Pos { x: 6, y: 0 });
    let w4 = rebuild(&w, state, flat);
    assert!(w4.observe(a).unwrap().heard.is_empty());
}

#[test]
fn what_is_heard_is_the_same_after_a_reload() {
    let (mut w, _, _) = scene(flat, (2, 1), true);
    let mut state = w.state().clone();
    for (_, b) in state.body.iter_mut() {
        b.moved = true;
    }
    w = rebuild(&w, state, flat);
    for t in 0..30 {
        let tick = w.tick();
        let decisions = w
            .observations()
            .iter()
            .map(|o| Decision { agent: o.agent, action: if t % 2 == 0 { Action::Move(Dir::E) } else { Action::Rest } })
            .collect();
        w.step(&TickInputs { tick, decisions, commands: vec![] }).unwrap();
        let again = rebuild(&w, w.state().clone(), flat);
        assert_eq!(w.observations(), again.observations(), "tick {tick}");
    }
}

#[test]
fn hearing_numbers() {
    use genesis_core::hearing::*;
    // An old man hears the cry band 11 dB worse than a young one, and
    // 4 kHz 43 dB worse (ISO 7029).
    let young = Ear::of(20, Sex::Male, 0, false);
    let old = Ear::of(70, Sex::Male, 0, false);
    assert_eq!(old.zero[4] - young.zero[4], 108);
    assert!(Ear::of(70, Sex::Male, 0, false).need(signal::Band::Hz4k, SoundKind::Steps, 0) == -54 + 432);
}
