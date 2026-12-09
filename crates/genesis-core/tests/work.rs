//! Cutting and breaking (`docs/design/material-culture.md`, sections 8.2
//! and 8.3): the rules of `work` and the `Cut` and `Break` actions in a
//! world.

use genesis_core::matter::{Edge, Piece};
use genesis_core::work::{self, Bend};
use genesis_core::*;
use genesis_pack::mvp;

fn substance(c: &WorldConfig, id: &str) -> u16 {
    c.catalog.substances.iter().position(|s| s.id == id).unwrap() as u16
}

fn piece(substance: u16, dims_mm: [u16; 3], mass_g: u32, edges: Vec<Edge>, at: Where) -> Piece {
    Piece {
        substance,
        mass_g,
        dims_mm,
        edges,
        cortex_permille: 1000,
        wear_permille: 0,
        groove_um: 0,
        from_stock: None,
        at,
    }
}

fn decide(w: &World, agent: EntityId, action: Action) -> TickInputs {
    TickInputs { tick: w.tick(), decisions: vec![Decision { agent, action }], ..Default::default() }
}

/// A world where founder `agent` holds `in_right` and finds `on_ground` on
/// its patch; the state is built by hand and checked on opening.
fn world_with(seed: u64, in_right: Option<Piece>, on_ground: Option<Piece>) -> (World, EntityId, Pos) {
    let (w, _) = World::genesis(mvp(seed)).unwrap();
    let mut s = w.state().clone();
    let agent = s.body.iter().map(|(id, _)| id).next().unwrap();
    let pos = *s.pos.get(agent).unwrap();
    if let Some(mut p) = in_right {
        let id = EntityId(s.next_entity);
        s.next_entity += 1;
        p.at = Where::Held { agent, hand: Hand::Right };
        s.pieces.insert(id, p);
        s.hands.insert(agent, Hands { left: None, right: Some(id) });
    }
    if let Some(mut p) = on_ground {
        let id = EntityId(s.next_entity);
        s.next_entity += 1;
        p.at = Where::Ground { x: pos.x, y: pos.y };
        s.pieces.insert(id, p);
        s.matter.entry((pos.x, pos.y)).or_default().pieces.push(id);
    }
    (World::from_state(w.config().clone(), s).unwrap(), agent, pos)
}

fn awake(w: &mut World, agent: EntityId) {
    // A sleeping agent spends a tick waking up.
    w.step(&decide(w, agent, Action::Idle)).unwrap();
}

#[test]
fn cutting_follows_the_edge_angle_and_radius() {
    let n = RuleNumbers::default().work;
    let rate = |angle_deg: u8, radius_um: u16| work::cut_rate_um(&Edge { length_mm: 30, angle_deg, radius_um }, &n);
    assert_eq!(rate(20, 3), rate(70, 3));
    assert!(rate(80, 3) < rate(70, 3) && rate(80, 3) > 0);
    assert_eq!(rate(90, 3), 0);
    assert!(rate(30, 50) < rate(30, 5));
}

#[test]
fn a_thin_dry_stick_breaks_and_a_thick_one_holds() {
    let c = mvp(1);
    let wood = substance(&c, "acacia_wood");
    let n = RuleNumbers::default().work;
    let stick = |d| piece(wood, [1000, d, d], 200, Vec::new(), Where::Ground { x: 0, y: 0 });
    assert_eq!(work::bend(&stick(10), &c.catalog.substances, n.break_force_n, n.break_span_mm), Bend::Breaks);
    assert!(matches!(
        work::bend(&stick(40), &c.catalog.substances, n.break_force_n, n.break_span_mm),
        Bend::Holds { .. }
    ));
    let stone = piece(substance(&c, "flint"), [50, 40, 30], 80, Vec::new(), Where::Ground { x: 0, y: 0 });
    assert_eq!(work::bend(&stone, &c.catalog.substances, n.break_force_n, n.break_span_mm), Bend::Unknown);
}

#[test]
fn a_flake_cuts_a_stick_on_the_ground_through_and_mass_is_kept() {
    let c = mvp(2);
    let flake = piece(
        substance(&c, "flint"),
        [40, 25, 4],
        6,
        vec![Edge { length_mm: 40, angle_deg: 30, radius_um: 3 }],
        Where::Ground { x: 0, y: 0 },
    );
    let stick = piece(substance(&c, "acacia_wood"), [800, 12, 12], 70, Vec::new(), Where::Ground { x: 0, y: 0 });
    let (mut w, agent, pos) = world_with(2, Some(flake), Some(stick));
    awake(&mut w, agent);
    let target = *w.state().matter.get(&(pos.x, pos.y)).unwrap().pieces.first().unwrap();
    let cut = Action::Cut { hand: Hand::Right, target: StrikeTarget::Ground(target), at_permille: 250 };
    let mut part = None;
    for _ in 0..40 {
        for e in w.step(&decide(&w, agent, cut)).unwrap() {
            if let EventKind::CutThrough { part: p, .. } = e.kind {
                part = Some(p);
            }
        }
        if part.is_some() {
            break;
        }
    }
    let part = part.expect("a 12 mm stick is cut through within 40 minutes by a sharp edge");
    let s = w.state();
    let (a, b) = (s.pieces.get(target).unwrap(), s.pieces.get(part).unwrap());
    assert_eq!(a.mass_g + b.mass_g, 70);
    assert_eq!((a.dims_mm[0], b.dims_mm[0]), (200, 600));
    assert_eq!(b.at, Where::Ground { x: pos.x, y: pos.y });
    assert_eq!(a.groove_um, 0);
    let reopened = World::from_state(w.config().clone(), s.clone()).unwrap();
    assert_eq!(reopened.state_hash(), w.state_hash());
}

#[test]
fn a_pebble_without_an_edge_does_not_cut() {
    let c = mvp(3);
    let pebble = piece(substance(&c, "basalt_fine"), [80, 60, 40], 500, Vec::new(), Where::Ground { x: 0, y: 0 });
    let stick = piece(substance(&c, "acacia_wood"), [800, 12, 12], 70, Vec::new(), Where::Ground { x: 0, y: 0 });
    let (mut w, agent, pos) = world_with(3, Some(pebble), Some(stick));
    awake(&mut w, agent);
    let target = *w.state().matter.get(&(pos.x, pos.y)).unwrap().pieces.first().unwrap();
    let cut = Action::Cut { hand: Hand::Right, target: StrikeTarget::Ground(target), at_permille: 500 };
    for _ in 0..30 {
        w.step(&decide(&w, agent, cut)).unwrap();
    }
    assert_eq!(w.state().pieces.get(target).unwrap().groove_um, 0);
}

#[test]
fn a_held_stick_breaks_into_both_hands_and_a_thick_one_does_not() {
    let c = mvp(4);
    let wood = substance(&c, "acacia_wood");
    for (d, breaks) in [(10u16, true), (45, false)] {
        let stick = piece(wood, [1000, d, d], 300, Vec::new(), Where::Ground { x: 0, y: 0 });
        let (mut w, agent, _) = world_with(4, Some(stick), None);
        awake(&mut w, agent);
        let held = w.state().hands.get(agent).unwrap().right.unwrap();
        let ev = w.step(&decide(&w, agent, Action::Break(Hand::Right))).unwrap();
        let broke = ev.iter().any(|e| matches!(e.kind, EventKind::Broke { .. }));
        assert_eq!(broke, breaks, "{d} mm");
        let h = *w.state().hands.get(agent).unwrap();
        assert_eq!(h.right, Some(held));
        assert_eq!(h.left.is_some(), breaks);
        if breaks {
            let s = w.state();
            let (a, b) = (s.pieces.get(held).unwrap(), s.pieces.get(h.left.unwrap()).unwrap());
            assert_eq!((a.dims_mm[0], b.dims_mm[0], a.mass_g + b.mass_g), (500, 500, 300));
        }
    }
}
