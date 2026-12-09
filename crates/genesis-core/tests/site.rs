//! Building sites (`docs/design/material-culture.md`, section 9): `Place`,
//! support, falling, and shelter in the felt temperature.

use genesis_core::matter::Piece;
use genesis_core::site::{self, Spot};
use genesis_core::*;
use genesis_pack::mvp;

fn stick(c: &WorldConfig, length_mm: u16, d: u16) -> Piece {
    let wood = c.catalog.substances.iter().position(|s| s.id == "acacia_wood").unwrap() as u16;
    Piece {
        substance: wood,
        mass_g: 500,
        dims_mm: [length_mm, d, d],
        edges: Vec::new(),
        cortex_permille: 1000,
        wear_permille: 0,
        groove_um: 0,
        from_stock: None,
        at: Where::Ground { x: 0, y: 0 },
    }
}

fn decide(w: &World, agent: EntityId, action: Action) -> TickInputs {
    TickInputs { tick: w.tick(), decisions: vec![Decision { agent, action }], ..Default::default() }
}

/// A world where the first founder holds `held` in the right hand and its
/// patch holds `placed` on the site; the state is built by hand and
/// checked on opening.
fn world_with(
    seed: u64,
    held: Option<Piece>,
    placed: Vec<(Piece, Spot, Spot)>,
) -> (World, EntityId, Pos, Vec<EntityId>) {
    let (w, _) = World::genesis(mvp(seed)).unwrap();
    let mut s = w.state().clone();
    let agent = s.body.iter().map(|(id, _)| id).next().unwrap();
    let pos = *s.pos.get(agent).unwrap();
    if let Some(mut p) = held {
        let id = EntityId(s.next_entity);
        s.next_entity += 1;
        p.at = Where::Held { agent, hand: Hand::Right };
        s.pieces.insert(id, p);
        s.hands.insert(agent, Hands { left: None, right: Some(id) });
    }
    let mut ids = Vec::new();
    for (mut p, a, b) in placed {
        let id = EntityId(s.next_entity);
        s.next_entity += 1;
        p.at = Where::Placed { x: pos.x, y: pos.y, a, b };
        s.pieces.insert(id, p);
        s.matter.entry((pos.x, pos.y)).or_default().placed.push(id);
        ids.push(id);
    }
    let w = World::from_state(w.config().clone(), s).unwrap();
    (w, agent, pos, ids)
}

fn awake(w: &mut World, agent: EntityId) {
    w.step(&decide(w, agent, Action::Idle)).unwrap();
}

/// A lean-to: two crossed pairs of poles under a ridge, `per_cell` sticks
/// leaning on the ridge in each cell along it. The ridge comes fifth.
fn lean_to(c: &WorldConfig, per_cell: usize) -> Vec<(Piece, Spot, Spot)> {
    let pole = |a: Spot, b: Spot, d: u16| (stick(c, site::length_mm(a, b) as u16, d), a, b);
    let mut v = vec![
        pole([8, 12, 0], [8, 16, 6], 60),
        pole([8, 20, 0], [8, 16, 6], 60),
        pole([23, 12, 0], [23, 16, 6], 60),
        pole([23, 20, 0], [23, 16, 6], 60),
        pole([8, 16, 6], [23, 16, 6], 60),
    ];
    for x in 9..23u8 {
        for _ in 0..per_cell {
            v.push(pole([x, 22, 0], [x, 16, 6], 40));
        }
    }
    v
}

#[test]
fn a_stick_laid_on_the_ground_stays_and_one_held_up_by_nothing_falls() {
    let c = mvp(1);
    for (b, stays) in [([8u8, 4, 0], true), ([8, 4, 4], false)] {
        let a: Spot = [4, 4, 0];
        let (mut w, agent, pos, _) = world_with(1, Some(stick(&c, site::length_mm(a, b) as u16, 30)), Vec::new());
        awake(&mut w, agent);
        let held = w.state().hands.get(agent).unwrap().right.unwrap();
        let ev = w.step(&decide(&w, agent, Action::Place { hand: Hand::Right, a, b })).unwrap();
        assert!(ev.iter().any(|e| e.kind == EventKind::Placed { piece: held, stayed: stays }));
        let at = w.state().pieces.get(held).unwrap().at;
        if stays {
            assert_eq!(at, Where::Placed { x: pos.x, y: pos.y, a, b });
        } else {
            assert_eq!(at, Where::Ground { x: pos.x, y: pos.y });
        }
        assert!(w.state().hands.get(agent).is_none());
    }
}

#[test]
fn a_piece_that_does_not_fit_the_segment_is_not_placed() {
    let c = mvp(2);
    let (mut w, agent, _, _) = world_with(2, Some(stick(&c, 2000, 30)), Vec::new());
    awake(&mut w, agent);
    w.step(&decide(&w, agent, Action::Place { hand: Hand::Right, a: [4, 4, 0], b: [6, 4, 0] })).unwrap();
    assert!(w.state().hands.get(agent).is_some_and(|h| h.right.is_some()));
}

#[test]
fn taking_the_ridge_brings_the_lean_to_down() {
    let c = mvp(3);
    let (mut w, agent, pos, ids) = world_with(3, None, lean_to(&c, 2));
    awake(&mut w, agent);
    let ridge = ids[4];
    let ev = w.step(&decide(&w, agent, Action::Pick(PickTarget::Piece(ridge)))).unwrap();
    let fell = ev.iter().filter(|e| matches!(e.kind, EventKind::Fell { .. })).count();
    // All four poles and every leaning stick: nothing holds them up.
    assert_eq!(fell, ids.len() - 1);
    let m = w.state().matter.get(&(pos.x, pos.y)).unwrap();
    assert!(m.placed.is_empty());
    assert_eq!(m.pieces.len(), ids.len() - 1);
    let reopened = World::from_state(w.config().clone(), w.state().clone()).unwrap();
    assert_eq!(reopened.state_hash(), w.state_hash());
}

#[test]
fn resting_in_a_lean_to_keeps_rain_off() {
    // The same world with and without a dense lean-to over the agent;
    // the agent rests through days until rain falls.
    let c = mvp(5);
    let (mut open, agent, _, _) = world_with(5, None, Vec::new());
    let (mut shelter, _, _, _) = world_with(5, None, lean_to(&c, 8));
    let mut rained = false;
    for _ in 0..(TICKS_PER_DAY * 60) {
        open.step(&decide(&open, agent, Action::Rest)).unwrap();
        shelter.step(&decide(&shelter, agent, Action::Rest)).unwrap();
        // Soaked in the open means it rained this tick.
        if open.state().body.get(agent).is_some_and(|b| b.wet == 1000) {
            rained = true;
            break;
        }
    }
    assert!(rained, "no rain in 60 days");
    let (a, b) = (open.state().body.get(agent).unwrap(), shelter.state().body.get(agent).unwrap());
    assert_eq!(a.wet, 1000, "open {a:?} sheltered {b:?} tick {}", open.tick());
    assert!(b.wet < 100, "wet {} under the lean-to", b.wet);
    assert!(b.felt > a.felt);
}
