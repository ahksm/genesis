//! What others perceive of a body's harm (rules v13, `crate::harm`): a
//! limp, a wound and moaning close by, a fall, a death; and `Feed` to a
//! grown one beside.

use genesis_core::*;
use genesis_pack::mvp;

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

fn edit(w: &World, f: impl FnOnce(&mut WorldState)) -> World {
    let mut state = w.state().clone();
    f(&mut state);
    World::from_state(w.config().clone(), state).unwrap()
}

fn acts(w: &World, list: &[(EntityId, Action)]) -> TickInputs {
    let decisions = list.iter().map(|&(agent, action)| Decision { agent, action }).collect();
    TickInputs { tick: w.tick(), decisions, ..Default::default() }
}

fn seen(w: &World, by: EntityId, of: EntityId) -> Option<AgentObs> {
    w.observe(by).unwrap().others.into_iter().find(|o| o.id == of)
}

/// The pair on one patch, `a` hurt (severity 600, set in at the last tick).
fn hurt_pair() -> (World, EntityId, EntityId) {
    let (mut w, _) = World::genesis(calm_pair(7)).unwrap();
    w.step(&acts(&w, &[])).unwrap();
    let ids: Vec<EntityId> = w.state().pos.ids().collect();
    let (a, b) = (ids[0], ids[1]);
    let w = edit(&w, |s| {
        let p = *s.pos.get(b).unwrap();
        s.pos.insert(a, p);
        let t = s.tick;
        s.health.get_mut(a).unwrap().injury = Some(Injury {
            severity: 600,
            since: t.saturating_sub(1),
            heals_at: t + 10 * TICKS_PER_DAY,
            infected: false,
            walked: 0,
            event: EventId(1),
        });
    });
    (w, a, b)
}

#[test]
fn a_fall_a_wound_and_a_moan_are_seen_and_heard_close_by() {
    let (w, a, b) = hurt_pair();
    let o = seen(&w, b, a).expect("in sight");
    assert!(o.harm.hurt > 0, "the fall of the last tick is seen");
    assert!(o.harm.wound > 500, "the wound is seen on the same patch");
    assert!(o.harm.moaning, "pain at 60 % moans, and the moan is heard from one seen");
    let heard = w.observe(b).unwrap().heard;
    assert!(heard.iter().any(|h| h.kind == SoundKind::Voice));
    // A voice is listed after every other sound: it changes nothing else
    // that is heard (nor the bearing errors drawn by their place).
    let first_voice = heard.iter().position(|h| h.kind == SoundKind::Voice).unwrap();
    assert!(heard[first_voice..].iter().all(|h| h.kind == SoundKind::Voice));
    assert_eq!(o.harm.limp, 0, "standing: no limp");
    // It walks: the limp is seen, and the fall is no longer new.
    let mut w = w;
    w.step(&acts(&w, &[(a, Action::Move(Dir::E))])).unwrap();
    let o = seen(&w, b, a).expect("in sight");
    assert_eq!(o.harm.hurt, 0);
    if o.harm.moving {
        assert!(o.harm.limp > 500);
    }
    // Asleep it does not moan.
    w.step(&acts(&w, &[(a, Action::Sleep)])).unwrap();
    let o = seen(&w, b, a).expect("in sight");
    assert!(!o.harm.moaning && o.harm.lying);
    assert!(!w.observe(b).unwrap().heard.iter().any(|h| h.kind == SoundKind::Voice));
}

#[test]
fn a_grown_one_beside_can_be_fed_and_others_see_it() {
    let (w, a, b) = hurt_pair();
    let mut w = edit(&w, |s| s.body.get_mut(a).unwrap().hunger = 600_000);
    // Food on their patch, from the operator.
    let p = *w.state().pos.get(b).unwrap();
    let cmd = CommandEnvelope { id: 1, command: WorldCommand::AddFood { x: p.x, y: p.y, radius: 0, units: 50 } };
    w.step(&TickInputs { tick: w.tick(), commands: vec![cmd], ..Default::default() }).unwrap();
    let before = w.state().body.get(a).unwrap().hunger;
    w.step(&acts(&w, &[(b, Action::Feed(a)), (a, Action::Rest)])).unwrap();
    assert!(w.state().body.get(a).unwrap().hunger < before, "a grown one is fed");
    let o = seen(&w, b, a).expect("in sight");
    assert!(o.harm.fed && o.harm.ate, "{:?}", o.harm);
}

#[test]
fn a_death_is_seen_as_a_body_lying() {
    let (w, a, b) = hurt_pair();
    let mut w = edit(&w, |s| {
        let body = s.body.get_mut(a).unwrap();
        body.thirst = NEED_MAX;
        body.health = 1;
    });
    w.step(&acts(&w, &[])).unwrap();
    assert!(w.state().pos.get(a).is_none(), "it died");
    let o = w.observe(b).unwrap();
    assert_eq!(o.deaths_seen.iter().map(|d| d.id).collect::<Vec<_>>(), [a]);
    w.step(&acts(&w, &[])).unwrap();
    assert!(w.observe(b).unwrap().deaths_seen.is_empty(), "only in the tick after");
}
