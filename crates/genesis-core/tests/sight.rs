//! Sight (#46): line of sight over the ground and through trees, things
//! seen by their size and motion, details only near, smoke and fire far.

use genesis_core::signal::{LightSource, OdourKind};
use genesis_core::*;
use genesis_pack::mvp;

/// A world on `ground`, at noon, with the first founder at (0, 0) and the
/// second at `other`; the rest far away.
fn scene(ground: fn(i32, i32) -> Patch, other: (i32, i32)) -> (World, EntityId, EntityId) {
    let (w, _) = World::with_source(mvp(5), Box::new(FlatSource::new(120)), ChunkPos { cy: -1, cx: -1 }).unwrap();
    let mut state = w.state().clone();
    let ids: Vec<EntityId> = state.pos.ids().collect();
    for (k, id) in ids.iter().enumerate() {
        let p = match k {
            0 => Pos { x: 0, y: 0 },
            1 => Pos { x: other.0, y: other.1 },
            _ => Pos { x: 40 + k as i32, y: 40 },
        };
        state.pos.insert(*id, p);
    }
    // Noon of the first day.
    state.tick = 6 * 60;
    let w = World::from_state_with_source(w.config().clone(), Box::new(FlatSource::with(ground)), state).unwrap();
    assert!(w.now().light >= 300 && w.sight_radius() >= 4, "daylight");
    (w, ids[0], ids[1])
}

fn flat(_: i32, _: i32) -> Patch {
    Patch::land(120)
}

/// A ridge 10 m high two patches east of the observer.
fn ridge(x: i32, _: i32) -> Patch {
    Patch::land(if x == 2 { 220 } else { 120 })
}

fn sees(w: &World, a: EntityId, b: EntityId) -> bool {
    w.observe(a).unwrap().others.iter().any(|o| o.id == b)
}

fn cell(o: &Observation, dx: i8, dy: i8) -> Option<CellObs> {
    o.cells.iter().find(|c| (c.dx, c.dy) == (dx, dy)).copied()
}

#[test]
fn a_ridge_hides_the_ground_and_the_one_behind_it() {
    let (w, a, b) = scene(flat, (3, 0));
    let o = w.observe(a).unwrap();
    assert_eq!(o.cells.len(), 81, "flat open ground: the full square");
    assert!(sees(&w, a, b));
    let (w, a, b) = scene(ridge, (3, 0));
    let o = w.observe(a).unwrap();
    assert!(cell(&o, 2, 0).is_some(), "the ridge itself is in sight");
    assert!(cell(&o, 3, 0).is_none() && cell(&o, 4, 0).is_none(), "behind it is not");
    assert!(cell(&o, -3, 0).is_some() && cell(&o, 1, 1).is_some());
    assert!(!sees(&w, a, b) && !sees(&w, b, a));
    // Rows still come in order.
    assert!(o.cells.windows(2).all(|p| (p[0].dy, p[0].dx) < (p[1].dy, p[1].dx)));
}

#[test]
fn a_forest_hides_what_is_beyond_its_edge() {
    // The catalog's tree species (shade, no food) one and two patches east.
    fn trees(x: i32, _: i32) -> Patch {
        let p = Patch::land(120);
        if x == 1 || x == 2 { p.with_plant(5, 200) } else { p }
    }
    let (w, a, b) = scene(trees, (3, 0));
    let o = w.observe(a).unwrap();
    assert!(cell(&o, 1, 0).is_some_and(|c| c.shade), "the edge of the forest");
    assert!(cell(&o, 3, 0).is_none(), "nothing through 75 m of forest");
    assert!(!sees(&w, a, b));
}

#[test]
fn still_and_lying_ones_are_seen_nearer_than_moving_ones() {
    // Four patches diagonally: 424 m. A standing adult is recognised to
    // 322 m, detected moving to 1.29 km.
    let (w, a, b) = scene(flat, (4, 4));
    assert!(!sees(&w, a, b), "still, too far to tell from the bushes");
    let mut state = w.state().clone();
    state.body.get_mut(b).unwrap().moved = true;
    let w = World::from_state_with_source(w.config().clone(), Box::new(FlatSource::with(flat)), state).unwrap();
    assert!(sees(&w, a, b), "moving, it is noticed");
    // Lying asleep three patches off (225 m; a lying adult is made out to 172 m).
    let (w, a, b) = scene(flat, (3, 0));
    let mut state = w.state().clone();
    state.activity.insert(b, Activity::Asleep { since: state.tick });
    let w = World::from_state_with_source(w.config().clone(), Box::new(FlatSource::with(flat)), state.clone()).unwrap();
    assert!(!sees(&w, a, b));
    // Beside it, anyone is seen.
    state.pos.insert(b, Pos { x: 1, y: 1 });
    let w = World::from_state_with_source(w.config().clone(), Box::new(FlatSource::with(flat)), state).unwrap();
    assert!(sees(&w, a, b));
}

#[test]
fn food_is_made_out_only_beside_and_small_plants_within_a_few_patches() {
    fn bushes(_: i32, _: i32) -> Patch {
        Patch::land(120).with_plant(0, 255)
    }
    let (w, a, _) = scene(bushes, (40, 0));
    let o = w.observe(a).unwrap();
    let near = cell(&o, 1, 1).unwrap();
    let mid = cell(&o, 3, 0).unwrap();
    let far = cell(&o, 4, 0).unwrap();
    assert!(near.food_seen && near.species == 0);
    assert!(!mid.food_seen && mid.food == 0 && mid.species == 0, "a bush is told 268 m off: {mid:?}");
    assert!(!far.food_seen && far.species == NO_SPECIES, "300 m: not a bush one can tell");
}

#[test]
fn smoke_shows_over_a_hill_when_its_column_is_high() {
    // A hill 10 m high between: a smoke column of a campfire in light wind
    // (some metres) is hidden; a big fire's (eight times, twice as high)
    // shows over it.
    let (mut w, a, _) = scene(hill, (40, 0));
    assert!(w.observe(a).unwrap().far.is_empty(), "nothing burns");
    let at = Pos { x: 20, y: 0 };
    let units = genesis_core::sight::SMOKE_UNITS_REF;
    w.signals_mut().emit_odour(at, OdourKind::SMOKE, units);
    let top = genesis_core::sight::smoke_top_dm(units, w.signals().wind().speed_cm_s);
    let seen = |w: &World| w.observe(a).unwrap().far.iter().any(|f| (f.dx, f.dy, f.kind) == (20, 0, FarKind::Smoke));
    // The ray from 1.6 m over the ground at 0 to the column top at 20 passes
    // the hill top at 10 when top/2 + 0.8 m clears it.
    assert_eq!(seen(&w), 16 + (top - 16) / 2 > 100, "column {top} dm");
    w.signals_mut().emit_odour(at, OdourKind::SMOKE, 1000 * units);
    assert!(seen(&w), "a big fire's smoke shows over the hill");
    // On flat ground a small column is seen from afar; by night it is not.
    let (mut w, a, _) = scene(flat, (40, 0));
    w.signals_mut().emit_odour(at, OdourKind::SMOKE, units);
    assert!(w.observe(a).unwrap().far.iter().any(|f| (f.dx, f.dy, f.kind) == (20, 0, FarKind::Smoke)));
}

fn hill(x: i32, _: i32) -> Patch {
    Patch::land(if x == 10 { 220 } else { 120 })
}

fn fire_seen(ground: fn(i32, i32) -> Patch) -> bool {
    let (w, a, _) = scene(ground, (40, 0));
    // Midnight.
    let mut state = w.state().clone();
    state.tick = 18 * 60;
    let mut w = World::from_state_with_source(w.config().clone(), Box::new(FlatSource::with(ground)), state).unwrap();
    assert!(w.now().light < 300);
    w.signals_mut().emit_light(LightSource { emitter: 0, pos: Pos { x: 20, y: 0 }, candela: 100 });
    w.observe(a).unwrap().far.iter().any(|f| (f.dx, f.dy, f.kind) == (20, 0, FarKind::Fire))
}

#[test]
fn a_fire_is_seen_far_in_the_dark_but_not_through_a_hill() {
    assert!(fire_seen(flat));
    assert!(!fire_seen(hill));
}
