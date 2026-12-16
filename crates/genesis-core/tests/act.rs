//! Watching and practice (`docs/design/material-culture.md`, sections
//! 12.3–12.4; `genesis_core::act`): a blow is seen up close the next tick,
//! with the watcher's error, and practice narrows the aiming error.

use genesis_core::act::{ActKind, ActResult};
use genesis_core::knap::Blow;
use genesis_core::matter;
use genesis_core::*;
use genesis_pack::mvp;

fn decide(w: &World, picks: &[(EntityId, Action)]) -> TickInputs {
    let decisions = picks.iter().map(|(agent, action)| Decision { agent: *agent, action: *action }).collect();
    TickInputs { tick: w.tick(), decisions, ..Default::default() }
}

fn spawn(w: &mut World, at: Pos, cmd: u64) -> Option<EntityId> {
    let id = EntityId(w.state().next_entity);
    let spawn = WorldCommand::SpawnAgent { x: at.x, y: at.y, sex: None, age_years: Some(30) };
    w.step(&TickInputs {
        tick: w.tick(),
        commands: vec![CommandEnvelope { id: cmd, command: spawn }],
        ..Default::default()
    })
    .unwrap();
    w.state().body.contains(id).then_some(id)
}

/// A striker with two pebbles, a watcher beside it on the same patch, and
/// one on the next dry patch.
fn scene() -> (World, EntityId, EntityId, EntityId) {
    let config = mvp(4);
    let stock = config.catalog.stocks.iter().position(|s| s.id == "river_pebbles").unwrap() as u16;
    let (mut w, _) = World::genesis(config).unwrap();
    let start = w.state().start;
    let spots: Vec<Pos> = (0..40)
        .flat_map(|r: i32| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))))
        .map(|(dx, dy)| Pos { x: start.x + dx, y: start.y + dy })
        .filter(|p| !w.is_water(p.x, p.y) && !w.is_water(p.x + 1, p.y))
        .filter(|p| matter::stocks_of(&w.patch(p.x, p.y), &w.config().catalog).contains(&stock))
        .take(20)
        .collect();
    for (k, at) in spots.into_iter().enumerate() {
        let Some(a) = spawn(&mut w, at, 3 * k as u64 + 1) else { continue };
        let b = spawn(&mut w, at, 3 * k as u64 + 2).unwrap();
        let c = spawn(&mut w, Pos { x: at.x + 1, y: at.y }, 3 * k as u64 + 3).unwrap();
        for _ in 0..300 {
            let h = w.state().hands.get(a).copied().unwrap_or_default();
            if h.left.is_some() && h.right.is_some() {
                return (w, a, b, c);
            }
            w.step(&decide(&w, &[(a, Action::Pick(PickTarget::Stock(stock)))])).unwrap();
        }
    }
    panic!("no dry pebble patch for the scene");
}

#[test]
fn a_blow_is_seen_up_close_the_next_tick_with_the_watchers_error() {
    let (mut w, a, b, c) = scene();
    let blow = Blow { epa_deg: 55, pd_dmm: 50, force_permille: 1000 };
    let strike = Action::Strike { hand: Hand::Right, target: StrikeTarget::OtherHand, blow };
    let n = RuleNumbers::default();
    let mut seen = 0;
    for _ in 0..30 {
        w.step(&decide(&w, &[(a, strike)])).unwrap();
        let act = w.state().acts.get(a).copied().unwrap();
        assert_eq!(act.kind, ActKind::Strike);
        let watcher = w.observe(b).unwrap();
        if watcher.asleep {
            continue;
        }
        let o = watcher.others.iter().find(|o| o.id == a).expect("the striker is beside the watcher");
        let got = o.act.expect("the blow is seen the next tick");
        assert_eq!((got.kind, got.result == ActResult::Flake), (ActKind::Strike, act.result == ActResult::Flake));
        let (epa, pd) = got.blow.unwrap();
        assert!(u32::from(epa.abs_diff(act.epa_deg)) <= n.act.see_error_deg);
        let pd_err = u32::from(pd.abs_diff(act.pd_dmm)) * 1000 / u32::from(act.pd_dmm.max(1));
        assert!(pd_err <= n.act.see_error_pd_permille + 10, "{pd} vs {}", act.pd_dmm);
        seen += 1;
        // Not seen from the next patch.
        let far = w.observe(c).unwrap();
        assert!(far.others.iter().filter(|o| o.id == a).all(|o| o.act.is_none()));
    }
    assert!(seen > 0);
    assert_eq!(w.state().blows.get(a).copied(), Some(30));
    // A tick without handling: nothing to see any more.
    w.step(&decide(&w, &[])).unwrap();
    let watcher = w.observe(b).unwrap();
    assert!(watcher.others.iter().filter(|o| o.id == a).all(|o| o.act.is_none()));
}

#[test]
fn practice_narrows_where_blows_land() {
    use genesis_core::act::practised;
    let n = RuleNumbers::default();
    let novice = n.knap.error_deg;
    assert_eq!(practised(novice, 0, &n.act), novice);
    assert!(practised(novice, 200, &n.act) < novice);
    assert_eq!(practised(novice, 1_000_000, &n.act), novice * n.act.skill_floor_permille / 1000);
    // Switched off by a floor of 1000 ‰.
    let off = genesis_core::act::ActNumbers { skill_floor_permille: 1000, ..n.act };
    assert_eq!(practised(novice, 10_000, &off), novice);
}
