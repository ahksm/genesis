//! Striking stone (`docs/design/material-culture.md`, section 8.1, step 4):
//! the EPA–PD rule of `knap` and the `Strike` action in a world.

use genesis_core::knap::{self, Blow, KnapNumbers, Outcome, Termination};
use genesis_core::matter::{self, Piece};
use genesis_core::rng::{self, Subsystem};
use genesis_core::*;
use genesis_pack::mvp;

fn numbers() -> KnapNumbers {
    KnapNumbers { error_deg: 0, error_pd_permille: 0, ..RuleNumbers::default().knap }
}

fn piece(substances: &[matter::Substance], id: &str, mass_g: u32) -> Piece {
    Piece {
        substance: substances.iter().position(|s| s.id == id).unwrap() as u16,
        mass_g,
        dims_mm: [110, 90, 60],
        edges: Vec::new(),
        cortex_permille: 1000,
        wear_permille: 0,
        groove_um: 0,
        from_stock: None,
        at: Where::Ground { x: 0, y: 0 },
    }
}

fn strike(core: &str, epa: u32, pd_um: u64, speed: u32) -> Outcome {
    let s = genesis_pack::base().substances;
    let mut r = rng::stream(1, 0, Subsystem::Knap, 0, u64::from(epa) * 100_000 + pd_um);
    knap::strike(&piece(&s, "basalt_fine", 600), &piece(&s, core, 1000), &s, epa, pd_um, speed, &numbers(), &mut r)
}

fn flake_mass(o: &Outcome) -> Option<(u32, Termination)> {
    match o {
        Outcome::Flake { flake, termination, .. } => Some((flake.mass_g, *termination)),
        _ => None,
    }
}

#[test]
fn mass_grows_with_platform_depth_and_angle() {
    let speed = RuleNumbers::default().knap.swing_mm_s;
    // Depth at a fixed angle (Dibble & Rezek 2009).
    let by_pd: Vec<u32> = [6000u64, 8000, 10_000, 12_000]
        .iter()
        .filter_map(|pd| flake_mass(&strike("flint", 60, *pd, speed)))
        .map(|m| m.0)
        .collect();
    assert_eq!(by_pd.len(), 4);
    assert!(by_pd.windows(2).all(|w| w[0] < w[1]), "{by_pd:?}");
    // Angle at a fixed depth, within one termination class.
    let by_epa: Vec<u32> =
        [70u32, 74, 78].iter().filter_map(|e| flake_mass(&strike("flint", *e, 6000, speed))).map(|m| m.0).collect();
    assert_eq!(by_epa.len(), 3);
    assert!(by_epa.windows(2).all(|w| w[0] <= w[1]), "{by_epa:?}");
}

#[test]
fn terminations_follow_the_angle_and_a_face_gives_no_flake() {
    let speed = RuleNumbers::default().knap.swing_mm_s;
    assert_eq!(flake_mass(&strike("chert", 42, 8000, speed)).unwrap().1, Termination::Feather);
    assert_eq!(flake_mass(&strike("chert", 62, 8000, speed)).unwrap().1, Termination::Hinge);
    assert_eq!(flake_mass(&strike("chert", 77, 6000, speed)).unwrap().1, Termination::Overshoot);
    for pd in [2000, 6000, 12_000] {
        assert_eq!(strike("chert", 90, pd, speed), Outcome::Bruised);
    }
    // Wood does not knap; a weak swing does not detach a large flake.
    assert_eq!(strike("acacia_wood", 60, 6000, speed), Outcome::NotBrittle);
    assert!(matches!(strike("flint", 80, 10_000, speed / 10), Outcome::TooWeak { .. }));
}

#[test]
fn landed_blows_stay_within_the_aiming_error() {
    let n = RuleNumbers::default().knap;
    let blow = Blow { epa_deg: 60, pd_dmm: 50, force_permille: 1000 };
    for t in 0..500 {
        let mut r = rng::stream(3, 0, Subsystem::Knap, 1, t);
        let (epa, pd) = knap::landed(&blow, &n, &mut r);
        assert!((50..=70).contains(&epa));
        assert!((3500..=6500).contains(&pd));
    }
}

/// A world with one more adult on a patch of river pebbles, holding a
/// pebble in each hand.
fn knapper(seed: u64) -> (World, EntityId, Pos) {
    let config = mvp(seed);
    let stock = config.catalog.stocks.iter().position(|s| s.id == "river_pebbles").unwrap() as u16;
    let (mut w, _) = World::genesis(config).unwrap();
    let start = w.state().start;
    // The first patch with pebbles where an adult can stand.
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
            found = Some((id, at));
            break;
        }
    }
    let (id, at) = found.expect("a patch with pebbles to stand on near the start");
    for _ in 0..200 {
        let h = w.state().hands.get(id).copied().unwrap_or_default();
        if h.left.is_some() && h.right.is_some() {
            return (w, id, at);
        }
        w.step(&decide(&w, id, Action::Pick(PickTarget::Stock(stock)))).unwrap();
    }
    panic!(
        "no two pebbles in 200 picks: body {} hands {:?} activity {:?}",
        w.state().body.contains(id),
        w.state().hands.get(id),
        w.state().activity.get(id)
    );
}

fn decide(w: &World, agent: EntityId, action: Action) -> TickInputs {
    TickInputs { tick: w.tick(), decisions: vec![Decision { agent, action }], ..Default::default() }
}

fn knap_session(seed: u64) -> (World, EntityId, Pos, Vec<EventKind>, u32) {
    let (mut w, id, at) = knapper(seed);
    let core = w.state().hands.get(id).unwrap().left.unwrap();
    let before = w.state().pieces.get(core).unwrap().mass_g;
    let blow = Blow { epa_deg: 65, pd_dmm: 30, force_permille: 1000 };
    let mut struck = Vec::new();
    for _ in 0..30 {
        let ev = w
            .step(&decide(&w, id, Action::Strike { hand: Hand::Right, target: StrikeTarget::OtherHand, blow }))
            .unwrap();
        struck.extend(
            ev.into_iter()
                .filter(|e| e.agent == Some(id))
                .map(|e| e.kind)
                .filter(|k| matches!(k, EventKind::Struck { .. })),
        );
    }
    (w, id, at, struck, before)
}

#[test]
fn striking_a_held_pebble_drops_flakes_and_keeps_the_mass() {
    let (w, id, at, struck, before) = knap_session(4);
    let hands = *w.state().hands.get(id).unwrap();
    let core = hands.left.unwrap();
    assert!(!struck.is_empty());
    let flakes: Vec<EntityId> =
        struck.iter().filter_map(|k| if let EventKind::Struck { flake, .. } = k { *flake } else { None }).collect();
    assert!(!flakes.is_empty(), "no flake in 30 blows: {struck:?}");
    let s = w.state();
    let here = s.matter.get(&(at.x, at.y)).unwrap();
    for f in &flakes {
        let p = s.pieces.get(*f).unwrap();
        assert_eq!(p.at, Where::Ground { x: at.x, y: at.y });
        assert!(here.pieces.contains(f));
        assert_eq!(p.substance, s.pieces.get(core).unwrap().substance);
        assert!(!p.edges.is_empty());
    }
    // What came off plus what is left is the pebble that was struck.
    let left = s.pieces.get(core).unwrap().mass_g;
    let off: u32 = flakes.iter().map(|f| s.pieces.get(*f).unwrap().mass_g).sum();
    assert_eq!(left + off, before);
}

#[test]
fn the_same_blows_give_the_same_flakes_and_the_state_reopens() {
    let (a, _, _, ea, _) = knap_session(4);
    let (b, _, _, eb, _) = knap_session(4);
    assert_eq!(ea, eb);
    assert_eq!(a.state_hash(), b.state_hash());
    let reopened = World::from_state(a.config().clone(), a.state().clone()).unwrap();
    assert_eq!(reopened.state_hash(), a.state_hash());
}
