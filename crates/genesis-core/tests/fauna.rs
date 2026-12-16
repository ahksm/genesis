//! Animals in a world on a pack: the table must be the one the config
//! names, the populations move on the first minute of a month, and a
//! reloaded world goes on with the same hash.

use genesis_core::fauna::{AnimalsRef, test_arena};
use genesis_core::ground_pack::{KNOWN_LAYERS, PackBuilder, hex, pack_hash};
use genesis_core::terrain::ProceduralSource;
use genesis_core::{
    CalendarStart, ChunkPos, ChunkSource, Fallback, PackSource, PackSpec, TerrainSpec, TickInputs, World, WorldConfig,
};
use genesis_pack::mvp;
use std::sync::Arc;

const SEED: u64 = 5;

/// A world on a pack copied from the procedural ground, starting an hour
/// before 1 April, and its source.
fn on_pack() -> (WorldConfig, PackSource) {
    let mut config = WorldConfig { agent_count: 4, ..mvp(SEED) };
    config.start = CalendarStart { day_of_year: 89, hour: 23 };
    let (world, _) = World::genesis(config.clone()).unwrap();
    let start = world.state().census;
    let TerrainSpec::Procedural(params) = config.terrain else { panic!("procedural") };
    let ground = ProceduralSource::new(SEED, params);
    let species = config.catalog.plants.iter().map(|p| p.id.clone()).collect();
    let mut builder = PackBuilder::new("test", 1, species);
    let layers: Vec<&str> = KNOWN_LAYERS.iter().map(|k| k.name).collect();
    let mut blob = Vec::new();
    for k in 0..16 {
        let pos = ChunkPos { cy: start.cy - 1 + k / 4, cx: start.cx - 1 + k % 4 };
        blob.extend(builder.add_base(&ground.generate(pos, &config.catalog), &config.catalog, &layers).unwrap());
    }
    let index = builder.finish().0;
    let index = index.encode();
    config.terrain = TerrainSpec::Pack(PackSpec {
        id: "test".into(),
        version: 1,
        hash: hex(&pack_hash(&index)),
        fallback: Fallback::Flat { elevation_dm: 0 },
    });
    let source = PackSource::open(&config.terrain, SEED, &index, Arc::new(blob)).unwrap();
    (config, source)
}

#[test]
fn animals_move_on_with_the_months_and_reload_the_same() {
    let (mut config, source) = on_pack();
    let TerrainSpec::Pack(pack) = &config.terrain else { unreachable!() };
    let table = Arc::new(test_arena(16, &pack.hash));
    config.animals = Some(AnimalsRef { hash: table.hash_hex() });

    // Without its table the world does not run; another table is refused.
    let (mut bare, _) = World::genesis_on(config.clone(), Box::new(source.clone())).unwrap();
    assert!(bare.step(&TickInputs { tick: 0, ..Default::default() }).is_err());
    let other = Arc::new(test_arena(8, &pack.hash));
    assert!(bare.with_fauna(other).is_err());

    let (world, _) = World::genesis_on(config.clone(), Box::new(source.clone())).unwrap();
    let mut world = world.with_fauna(table.clone()).unwrap();
    let start = world.fauna().unwrap().clone();
    assert_eq!(start.months, 0);
    assert!(start.totals().iter().all(|n| *n > 0));
    for _ in 0..90 {
        let t = world.tick();
        world.step(&TickInputs { tick: t, ..Default::default() }).unwrap();
    }
    // 1 April, 00:00 came at tick 60.
    let now = world.fauna().unwrap();
    assert_eq!(now.months, 1);
    assert_ne!(now, &start);

    // Saved and loaded with the same table: the same world.
    let state = world.state().clone();
    let again = World::from_state_with_source(config.clone(), Box::new(source.clone()), state.clone())
        .unwrap()
        .with_fauna(table.clone())
        .unwrap();
    assert_eq!(again.state_hash(), world.state_hash());
    // A world without animals cannot take a state that has them.
    let mut plain = config.clone();
    plain.animals = None;
    assert!(World::from_state_with_source(plain, Box::new(source), state).is_err());
}
