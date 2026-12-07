//! Matter (`docs/design/material-culture.md`, steps 2–3): stocks of loose
//! matter on patches, pieces, hands, `Pick` and `Drop`.

use genesis_core::matter::{self, StockShape};
use genesis_core::*;
use genesis_pack::mvp;

fn command(w: &World, id: u64, command: WorldCommand) -> TickInputs {
    TickInputs { tick: w.tick(), commands: vec![CommandEnvelope { id, command }], ..Default::default() }
}

fn decide(w: &World, agent: EntityId, action: Action) -> TickInputs {
    TickInputs { tick: w.tick(), decisions: vec![Decision { agent, action }], ..Default::default() }
}

/// A world with one more adult on a land patch near the start that holds
/// stock `stock_id`, and that adult.
fn world_on_stock(seed: u64, stock_id: &str) -> (World, EntityId, u16, Pos) {
    let config = mvp(seed);
    let stock = config.catalog.stocks.iter().position(|s| s.id == stock_id).unwrap() as u16;
    let (mut w, _) = World::genesis(config).unwrap();
    let start = w.state().start;
    let found = (0..40)
        .flat_map(|r: i32| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))))
        .map(|(dx, dy)| Pos { x: start.x + dx, y: start.y + dy })
        .find(|p| {
            let patch = w.patch(p.x, p.y);
            patch.basin == 0 && matter::stocks_of(&patch, &w.config().catalog).contains(&stock)
        })
        .expect("a patch with the stock near the start");
    let before = w.state().next_entity;
    w.step(&command(&w, 1, WorldCommand::SpawnAgent { x: found.x, y: found.y, sex: None, age_years: Some(30) }))
        .unwrap();
    let id = EntityId(before);
    assert!(w.state().body.contains(id));
    (w, id, stock, found)
}

/// Picks from the stock until something light enough comes into a hand.
fn pick_until_held(w: &mut World, id: EntityId, stock: u16) -> EntityId {
    for _ in 0..50 {
        w.step(&decide(w, id, Action::Pick(PickTarget::Stock(stock)))).unwrap();
        if let Some(p) = w.state().hands.get(id).and_then(|h| h.right) {
            return p;
        }
    }
    panic!("nothing light enough in 50 picks");
}

#[test]
fn the_base_pack_has_matter() {
    let c = genesis_pack::base();
    assert!(c.substances.len() >= 20);
    let ids: Vec<&str> = c.stocks.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["river_pebbles", "outcrop_rubble", "dead_wood"]);
    let StockShape::Pebbles(parts) = &c.stocks[0].shape else { panic!() };
    assert_eq!(parts.iter().map(|p| u32::from(p.share_permille)).sum::<u32>(), 1000);
}

#[test]
fn a_stock_piece_is_a_pure_function_of_its_key() {
    let c = genesis_pack::base();
    let st = &c.stocks[0];
    let a = matter::stock_piece(7, 0, &c.substances, 0, st, (10, -4), 3);
    assert_eq!(a, matter::stock_piece(7, 0, &c.substances, 0, st, (10, -4), 3));
    let others = [
        matter::stock_piece(8, 0, &c.substances, 0, st, (10, -4), 3),
        matter::stock_piece(7, 0, &c.substances, 0, st, (11, -4), 3),
        matter::stock_piece(7, 0, &c.substances, 0, st, (10, -4), 4),
    ];
    assert!(others.iter().any(|o| *o != a));
    // Masses follow volume and density: a chert pebble of 5–50 cm³ at
    // 2.6 g/cm³ weighs 13–130 g.
    for n in 0..400 {
        let p = matter::stock_piece(7, 0, &c.substances, 0, st, (0, 0), n);
        assert!(p.dims_mm[0] >= p.dims_mm[1] && p.dims_mm[1] >= p.dims_mm[2]);
        if c.substances[usize::from(p.substance)].id == "chert" {
            assert!((13..=130).contains(&p.mass_g), "{p:?}");
        }
    }
}

#[test]
fn pick_hold_drop_and_pick_again() {
    let (mut w, id, stock, at) = world_on_stock(3, "dead_wood");
    let piece = pick_until_held(&mut w, id, stock);
    let p = w.state().pieces.get(piece).unwrap();
    assert_eq!(p.at, Where::Held { agent: id, hand: Hand::Right });
    assert!(p.mass_g <= 3000);
    let obs = w.observe(id).unwrap();
    assert_eq!(obs.hands[1].as_ref().map(|h| h.id), Some(piece));
    // Heavier draws stayed on the ground, and the stock counts every draw.
    let m = w.state().matter.get(&(at.x, at.y)).unwrap();
    assert_eq!(m.taken(stock) as usize, m.pieces.len() + 1);

    w.step(&decide(&w, id, Action::Drop(Hand::Right))).unwrap();
    assert!(w.state().hands.get(id).is_none());
    assert_eq!(w.state().pieces.get(piece).unwrap().at, Where::Ground { x: at.x, y: at.y });
    let obs = w.observe(id).unwrap();
    assert!(obs.pieces_here.iter().any(|p| p.id == piece));
    assert!(obs.stocks_here.contains(&stock));

    w.step(&decide(&w, id, Action::Pick(PickTarget::Piece(piece)))).unwrap();
    assert_eq!(w.state().hands.get(id).and_then(|h| h.right), Some(piece));
    // A second piece goes into the left hand; a third finds no hand free.
    let second = loop {
        w.step(&decide(&w, id, Action::Pick(PickTarget::Stock(stock)))).unwrap();
        if let Some(p) = w.state().hands.get(id).and_then(|h| h.left) {
            break p;
        }
    };
    let taken = w.state().matter.get(&(at.x, at.y)).unwrap().taken(stock);
    w.step(&decide(&w, id, Action::Pick(PickTarget::Stock(stock)))).unwrap();
    assert_eq!(w.state().matter.get(&(at.x, at.y)).unwrap().taken(stock), taken, "no hand, no search");
    assert_ne!(second, piece);
}

#[test]
fn a_piece_elsewhere_or_unknown_stocks_are_not_picked() {
    let (mut w, id, _, _) = world_on_stock(3, "dead_wood");
    let hash = w.state_hash();
    // A stock index the catalog lacks, and a piece that does not exist.
    w.step(&decide(&w, id, Action::Pick(PickTarget::Stock(99)))).unwrap();
    w.step(&decide(&w, id, Action::Pick(PickTarget::Piece(EntityId(1_000_000))))).unwrap();
    assert!(w.state().hands.get(id).is_none());
    assert!(w.state().pieces.is_empty());
    assert_ne!(hash, w.state_hash());
}

#[test]
fn the_same_inputs_give_the_same_pieces_and_a_saved_state_reopens() {
    let run = || {
        let (mut w, id, stock, _) = world_on_stock(5, "dead_wood");
        pick_until_held(&mut w, id, stock);
        w.step(&decide(&w, id, Action::Drop(Hand::Right))).unwrap();
        w
    };
    let (a, b) = (run(), run());
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.state().pieces, b.state().pieces);
    let reopened = World::from_state(a.config().clone(), a.state().clone()).unwrap();
    assert_eq!(reopened.state_hash(), a.state_hash());
}

#[test]
fn a_broken_matter_state_is_refused() {
    let (mut w, id, stock, _) = world_on_stock(5, "dead_wood");
    pick_until_held(&mut w, id, stock);
    let mut s = w.state().clone();
    s.hands.remove(id);
    assert!(World::from_state(w.config().clone(), s).is_err());
}

#[test]
fn held_pieces_fall_where_the_holder_dies() {
    let (mut w, id, stock, at) = world_on_stock(6, "dead_wood");
    let piece = pick_until_held(&mut w, id, stock);
    // Starve the holder: no food, no water, until it dies.
    let mut died = false;
    for _ in 0..(TICKS_PER_DAY * 40) {
        let ev = w.step(&decide(&w, id, Action::Idle)).unwrap();
        if ev.iter().any(|e| e.agent == Some(id) && matches!(e.kind, EventKind::Died { .. })) {
            died = true;
            break;
        }
    }
    assert!(died);
    assert!(w.state().hands.get(id).is_none());
    assert_eq!(w.state().pieces.get(piece).unwrap().at, Where::Ground { x: at.x, y: at.y });
}

#[test]
fn both_hands_hold_one_piece_each() {
    let (mut w, id, stock, _) = world_on_stock(3, "dead_wood");
    pick_until_held(&mut w, id, stock);
    // With the right hand full and no child, the left one takes the next.
    for _ in 0..50 {
        w.step(&decide(&w, id, Action::Pick(PickTarget::Stock(stock)))).unwrap();
        if w.state().hands.get(id).and_then(|h| h.left).is_some() {
            break;
        }
    }
    let h = *w.state().hands.get(id).unwrap();
    assert!(h.left.is_some() && h.right.is_some());
}
