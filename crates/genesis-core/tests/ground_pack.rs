//! Ground packs in the core: a pack made from the procedural ground gives
//! the same chunks back, missing chunks and layers come from the fallback,
//! and a pack that is not the one the world names is refused.

use genesis_core::ground_pack::{
    KNOWN_LAYERS, LAYER_ELEVATION, LAYER_RICHNESS, LAYER_SPECIES, PackBuilder, hex, pack_hash,
};
use genesis_core::terrain::ProceduralSource;
use genesis_core::{
    CHUNK_CELLS, ChunkPos, ChunkSource, Event, Fallback, NO_SPECIES, PackSource, PackSpec, ProcParams, TerrainSpec,
    TickInputs, TileBytes, World, WorldConfig,
};
use genesis_pack::mvp;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const SEED: u64 = 11;

/// A blob that counts its reads.
struct Counted {
    blob: Vec<u8>,
    reads: AtomicUsize,
}

impl TileBytes for Counted {
    fn read(&self, offset: u64, len: u32) -> Result<Vec<u8>, String> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.blob.read(offset, len)
    }
}

fn all_layers() -> Vec<&'static str> {
    KNOWN_LAYERS.iter().map(|k| k.name).collect()
}

/// A pack of `chunks` copied from the procedural ground of `config`.
fn pack_of(config: &WorldConfig, chunks: &[ChunkPos], layers: &[&str]) -> (Vec<u8>, Vec<u8>) {
    let TerrainSpec::Procedural(params) = config.terrain else { panic!("procedural") };
    let source = ProceduralSource::new(config.seed, params);
    let species = config.catalog.plants.iter().map(|p| p.id.clone()).collect();
    let mut builder = PackBuilder::new("test", 1, species);
    let mut blob = Vec::new();
    for pos in chunks {
        blob.extend(builder.add_base(&source.generate(*pos, &config.catalog), &config.catalog, layers).unwrap());
    }
    (builder.finish().1, blob)
}

fn spec(index: &[u8], fallback: Fallback) -> TerrainSpec {
    TerrainSpec::Pack(PackSpec { id: "test".into(), version: 1, hash: hex(&pack_hash(index)), fallback })
}

fn square(c0: ChunkPos, side: i32) -> Vec<ChunkPos> {
    (0..side * side).map(|k| ChunkPos { cy: c0.cy + k / side, cx: c0.cx + k % side }).collect()
}

#[test]
fn a_full_copy_gives_the_same_chunks() {
    let config = mvp(SEED);
    let chunks = square(ChunkPos { cy: -2, cx: -1 }, 3);
    let (index, blob) = pack_of(&config, &chunks, &all_layers());
    let blob = Arc::new(Counted { blob, reads: AtomicUsize::new(0) });
    let flat = Fallback::Flat { elevation_dm: 0 };
    let pack = PackSource::open(&spec(&index, flat), SEED, &index, blob.clone()).unwrap();
    let procedural = ProceduralSource::new(SEED, ProcParams::default());
    for pos in &chunks {
        assert_eq!(pack.generate(*pos, &config.catalog), procedural.generate(*pos, &config.catalog), "{pos:?}");
    }
    assert_eq!(blob.reads.load(Ordering::Relaxed), chunks.len());
    // Outside the pack: flat bare land, and nothing is read.
    let outside = pack.generate(ChunkPos { cy: 5, cx: 5 }, &config.catalog);
    assert!(outside.elevation.iter().all(|e| *e == 0) && outside.basin.iter().all(|b| *b == 0));
    assert!(outside.species.iter().all(|s| *s == NO_SPECIES));
    assert_eq!(blob.reads.load(Ordering::Relaxed), chunks.len());
    // With the procedural fallback the outside is the procedural ground.
    let fallback = Fallback::Procedural(ProcParams::default());
    let pack = PackSource::open(&spec(&index, fallback), SEED, &index, blob.clone()).unwrap();
    let far = ChunkPos { cy: 7, cx: -9 };
    assert_eq!(pack.generate(far, &config.catalog), procedural.generate(far, &config.catalog));
    assert_eq!(pack.sketch(far, &config.catalog), procedural.sketch(far, &config.catalog));
}

#[test]
fn a_missing_layer_comes_from_the_fallback() {
    let config = mvp(SEED);
    let pos = ChunkPos { cy: 0, cx: 0 };
    let (index, blob) = pack_of(&config, &[pos], &[LAYER_ELEVATION]);
    let procedural = ProceduralSource::new(SEED, ProcParams::default()).generate(pos, &config.catalog);
    let flat =
        PackSource::open(&spec(&index, Fallback::Flat { elevation_dm: 70 }), SEED, &index, Arc::new(blob.clone()))
            .unwrap()
            .generate(pos, &config.catalog);
    assert_eq!(flat.elevation, procedural.elevation);
    assert!(flat.basin.iter().all(|b| *b == 0) && flat.species.iter().all(|s| *s == NO_SPECIES));
    let fallback = Fallback::Procedural(ProcParams::default());
    let same =
        PackSource::open(&spec(&index, fallback), SEED, &index, Arc::new(blob)).unwrap().generate(pos, &config.catalog);
    assert_eq!(same, procedural);
}

#[test]
fn species_are_matched_by_id() {
    let mut config = mvp(SEED);
    let pos = ChunkPos { cy: -1, cx: -1 };
    let (index, blob) = pack_of(&config, &[pos], &[LAYER_SPECIES, LAYER_RICHNESS]);
    let made = ProceduralSource::new(SEED, ProcParams::default()).generate(pos, &config.catalog);
    assert!(made.species.iter().any(|s| *s != NO_SPECIES));
    // Another catalog order: the same plants on the same patches.
    config.catalog.plants.reverse();
    let n = config.catalog.plants.len() as u16;
    let flat = Fallback::Flat { elevation_dm: 0 };
    let read =
        PackSource::open(&spec(&index, flat), SEED, &index, Arc::new(blob)).unwrap().generate(pos, &config.catalog);
    for li in 0..CHUNK_CELLS {
        let want = if made.species[li] == NO_SPECIES { NO_SPECIES } else { n - 1 - made.species[li] };
        assert_eq!(read.species[li], want);
        assert_eq!(read.richness[li], made.richness[li]);
    }
}

#[test]
fn another_pack_or_a_changed_tile_is_refused() {
    let config = mvp(SEED);
    let pos = ChunkPos { cy: 0, cx: 0 };
    let (index, mut blob) = pack_of(&config, &[pos], &all_layers());
    let flat = Fallback::Flat { elevation_dm: 0 };
    let (other, _) = pack_of(&mvp(SEED + 1), &[pos], &all_layers());
    let refused = PackSource::open(&spec(&other, flat), SEED, &index, Arc::new(blob.clone())).unwrap_err();
    assert!(refused.contains("не тот"), "{refused}");
    assert!(PackSource::open(&TerrainSpec::default(), SEED, &index, Arc::new(blob.clone())).is_err());
    let at = blob.len() / 2;
    blob[at] ^= 1;
    let pack = PackSource::open(&spec(&index, flat), SEED, &index, Arc::new(blob)).unwrap();
    let broken = pack.try_generate(pos, &config.catalog).unwrap_err();
    assert!(broken.contains("хеш"), "{broken}");
    let short = PackSource::open(&spec(&index, flat), SEED, &index, Arc::new(Vec::new())).unwrap();
    assert!(short.try_generate(pos, &config.catalog).is_err());
    // Chunks the pack does not hold are not read at all.
    assert!(short.try_generate(ChunkPos { cy: 3, cx: 3 }, &config.catalog).is_ok());
}

#[test]
fn a_world_on_a_pack_needs_its_source() {
    let config = mvp(SEED);
    let (index, _) = pack_of(&config, &[ChunkPos { cy: 0, cx: 0 }], &all_layers());
    let mut on_pack = config.clone();
    on_pack.terrain = spec(&index, Fallback::Flat { elevation_dm: 0 });
    assert!(World::genesis(on_pack.clone()).is_err());
    let (world, _) = World::genesis(config).unwrap();
    assert!(World::from_state(on_pack, world.state().clone()).is_err());
}

/// The procedural world and the same world on a pack of its ground (flat
/// land outside the pack: a chunk not taken from the pack would show) go
/// through the same states. The state hashes differ only by the config.
#[test]
fn a_world_on_a_copy_of_its_ground_is_the_same_world() {
    let config = WorldConfig { agent_count: 4, ..mvp(SEED) };
    let (world, _) = World::genesis(config.clone()).unwrap();
    let start = world.state().census;
    let chunks = square(ChunkPos { cy: start.cy - 2, cx: start.cx - 2 }, 6);
    let (index, blob) = pack_of(&config, &chunks, &all_layers());
    let mut on_pack = config.clone();
    on_pack.terrain = spec(&index, Fallback::Flat { elevation_dm: 0 });
    let source = PackSource::open(&on_pack.terrain, SEED, &index, Arc::new(blob)).unwrap();
    let (mut a, events_a) = World::genesis(config).unwrap();
    let (mut b, events_b) = World::genesis_on(on_pack, Box::new(source)).unwrap();
    assert_eq!(events_a, events_b);
    let idle = |w: &World| TickInputs { tick: w.tick(), ..Default::default() };
    for _ in 0..600 {
        let ea: Vec<Event> = a.step(&idle(&a)).unwrap();
        let eb: Vec<Event> = b.step(&idle(&b)).unwrap();
        assert_eq!(ea, eb);
    }
    assert_eq!(a.state(), b.state());
    assert_ne!(a.state_hash(), b.state_hash());
    let used: Vec<ChunkPos> = b.cache().positions().collect();
    assert!(used.iter().all(|p| chunks.contains(p)), "{used:?}");
}
