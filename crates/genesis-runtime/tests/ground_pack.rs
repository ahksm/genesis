//! A world on a ground pack, end to end: the pack is a copy of the
//! procedural ground, so the world on it lives the same life as the
//! procedural one; it verifies from its log and its pack, and refuses
//! another pack.

use genesis_access::Profile;
use genesis_brain::v0::BrainV0;
use genesis_core::{Event, Fallback, TICKS_PER_DAY, Tick, WorldConfig};
use genesis_pack::ground::{self, GroundPack};
use genesis_pack::mvp;
use genesis_runtime::ground::read_ground_json;
use genesis_runtime::{Durability, Options, Pace, RunDir, Runtime, RuntimeError, read_passport, verify, verify_with};
use std::path::Path;
use std::sync::atomic::AtomicBool;

const SEED: u64 = 2026;
const DAYS: u64 = 5;

fn opts(pack: Option<&Path>) -> Options {
    Options { durability: Durability::Hour, pack: pack.map(Path::to_path_buf), ..Options::default() }
}

fn create(root: &Path, config: WorldConfig, pack: Option<&Path>) -> Runtime<BrainV0> {
    Runtime::create(root, "test", config, Profile::personal(), BrainV0::new(SEED, 0), opts(pack)).unwrap()
}

/// Runs to `tick`; the events of every tick.
fn run_to(rt: &mut Runtime<BrainV0>, tick: Tick) -> Vec<Vec<Event>> {
    let mut events = Vec::new();
    rt.run(Pace::Max, Some(tick), &AtomicBool::new(false), |_, e| events.push(e.to_vec())).unwrap();
    assert_eq!(rt.world().tick(), tick);
    events
}

/// The test pack of `config` (the start window and two chunks around it),
/// and the config of the same world on it, flat land outside: a chunk not
/// taken from the pack would change the world.
fn pack_world(dir: &Path, config: &WorldConfig) -> (GroundPack, WorldConfig) {
    let chunks = ground::test_chunks(config, 2).unwrap();
    let pack = ground::build_test(dir, config, &chunks, &ground::all_layers()).unwrap();
    let on_pack = WorldConfig { terrain: pack.spec(Fallback::Flat { elevation_dm: 0 }), ..config.clone() };
    (pack, on_pack)
}

#[test]
fn a_world_on_a_copy_of_its_ground_lives_the_same_life_and_verifies() {
    let tmp = tempfile::tempdir().unwrap();
    let (pack_dir, a_dir, b_dir) = (tmp.path().join("pack"), tmp.path().join("a"), tmp.path().join("b"));
    let config = mvp(SEED);
    let (pack, on_pack) = pack_world(&pack_dir, &config);
    assert_eq!(pack.index.tiles.len(), 36);

    let mut a = create(&a_dir, config, None);
    let mut b = create(&b_dir, on_pack.clone(), Some(&pack_dir));
    assert_eq!(a.world().state(), b.world().state());
    for day in 1..=DAYS {
        let ea = run_to(&mut a, day * TICKS_PER_DAY);
        let eb = run_to(&mut b, day * TICKS_PER_DAY);
        assert_eq!(ea, eb, "day {day}");
        assert_eq!(a.world().state(), b.world().state(), "day {day}");
    }
    // The config differs, so do the state hashes: a pack world is another
    // world, bound to its pack.
    assert_ne!(a.world().state_hash(), b.world().state_hash());
    let used: Vec<_> = b.world().cache().positions().collect();
    assert!(used.iter().all(|p| pack.index.find(*p).is_some()), "{used:?}");
    assert!(b.world().state().discovered.keys().all(|p| pack.index.find(*p).is_some()));
    a.close().unwrap();
    b.close().unwrap();

    // The passport names the pack and its hash; ground.json where it lies.
    let manifest = read_passport(&b_dir).unwrap().manifest;
    let last = manifest.data_packs.last().unwrap();
    assert_eq!(last["kind"], "ground");
    assert_eq!(last["hash"], pack.hash.as_str());
    assert_eq!(manifest.scenario.config["terrain"]["Pack"]["hash"], pack.hash.as_str());
    assert!(read_passport(&a_dir).unwrap().manifest.data_packs.iter().all(|p| p["kind"].is_null()));
    let recorded = read_ground_json(&RunDir::new(&b_dir)).unwrap().unwrap();
    assert_eq!(recorded, pack_dir.canonicalize().unwrap());
    assert_eq!(read_ground_json(&RunDir::new(&a_dir)).unwrap(), None);

    // `verify` replays the world from its log and its pack.
    let report = verify(&b_dir).unwrap();
    assert!(report.ok(), "{:?}", report.problem);
    assert_eq!(report.ticks, DAYS * TICKS_PER_DAY);
    assert_eq!(report.pack_tiles_checked, 36);
    assert_eq!(verify(&a_dir).unwrap().pack_tiles_checked, 0);

    // Another pack is refused, whatever its name.
    let other_dir = tmp.path().join("other");
    pack_world(&other_dir, &mvp(SEED + 1));
    let err = verify_with(&b_dir, Some(&other_dir)).unwrap_err();
    assert!(matches!(&err, RuntimeError::Ground(m) if m.contains("не тот")), "{err}");
    assert!(Runtime::open(&b_dir, BrainV0::new(SEED, 0), opts(Some(&other_dir))).is_err());
    // A procedural world needs no pack.
    assert!(Runtime::open(&a_dir, BrainV0::new(SEED, 0), opts(Some(&pack_dir))).is_err());

    // The pack moves: the world opens with `--pack` and remembers the place.
    // Close the pack first: Windows refuses to rename a folder with an
    // open file in it.
    let last_offset = pack.index.tiles.iter().map(|t| t.offset).max().unwrap();
    drop(pack);
    let moved = tmp.path().join("moved");
    std::fs::rename(&pack_dir, &moved).unwrap();
    let err = verify(&b_dir).unwrap_err();
    assert!(matches!(err, RuntimeError::Ground(_)), "{err}");
    let (mut b, report) = Runtime::open(&b_dir, BrainV0::new(SEED, 0), opts(Some(&moved))).unwrap();
    assert_eq!(report.snapshot, Some(DAYS * TICKS_PER_DAY));
    assert_eq!(read_ground_json(&RunDir::new(&b_dir)).unwrap().unwrap(), moved.canonicalize().unwrap());
    // …and goes on as the procedural world does.
    let (mut a, _) = Runtime::open(&a_dir, BrainV0::new(SEED, 0), opts(None)).unwrap();
    let end = (DAYS + 1) * TICKS_PER_DAY;
    assert_eq!(run_to(&mut a, end), run_to(&mut b, end));
    assert_eq!(a.world().state(), b.world().state());
    a.close().unwrap();
    b.close().unwrap();
    assert!(verify(&b_dir).unwrap().ok());

    // A changed tile is found by `verify` even when the history never
    // read it.
    let tiles = moved.join(ground::TILES_BIN);
    let mut bytes = std::fs::read(&tiles).unwrap();
    bytes[last_offset as usize + 3] ^= 0x10;
    std::fs::write(&tiles, bytes).unwrap();
    let err = verify(&b_dir).unwrap_err();
    assert!(matches!(&err, RuntimeError::Ground(m) if m.contains("хеш")), "{err}");
}
