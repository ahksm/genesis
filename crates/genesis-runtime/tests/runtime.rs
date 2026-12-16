//! End-to-end checks of the shell: determinism, resume, crash recovery,
//! tamper detection, the passport.

use genesis_access::{Profile, hash_hex};
use genesis_brain::Brain;
use genesis_brain::v0::BrainV0;
use genesis_core::{
    EntityId, EventKind, Need, Override, StateHash, TICKS_PER_DAY, TICKS_PER_HOUR, Tick, WorldCommand, WorldConfig,
};
use genesis_log::chain::hex;
use genesis_pack::mvp;
use genesis_runtime::records::{CHAIN_MAGIC, FORMAT_VERSION, HASHES_MAGIC, MIN_FORMAT_VERSION, WAL_MAGIC, WalRecord};
use genesis_runtime::{
    Durability, Options, Pace, PassportError, Problem, Runtime, RuntimeError, inspect, read_events, read_passport,
    read_run_header, read_stats, verify,
};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicBool;

const SEED: u64 = 2026;

fn opts() -> Options {
    Options { durability: Durability::Hour, ..Options::default() }
}

fn brain() -> BrainV0 {
    BrainV0::new(SEED, 0)
}

fn create(root: &Path) -> Runtime<BrainV0> {
    Runtime::create(root, "test", mvp(SEED), Profile::personal(), brain(), opts()).unwrap()
}

fn run_to(rt: &mut Runtime<BrainV0>, tick: Tick) {
    rt.run(Pace::Max, Some(tick), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!(rt.world().tick(), tick);
}

/// Hash of a world that ran `ticks` ticks without interruption.
fn uninterrupted(ticks: Tick) -> StateHash {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    run_to(&mut rt, ticks);
    let h = rt.world().state_hash();
    rt.close().unwrap();
    h
}

#[test]
fn a_run_verifies() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    run_to(&mut rt, 3 * TICKS_PER_DAY + 30);
    let hash = rt.world().state_hash();
    rt.close().unwrap();

    let report = verify(dir.path()).unwrap();
    assert!(report.ok(), "{:?}", report.problem);
    assert_eq!(report.ticks, 3 * TICKS_PER_DAY + 30);
    assert_eq!(report.hashes_checked, report.ticks);
    assert_eq!(report.segments_checked, 72);
    assert_eq!(report.event_batches_checked, 72);
    assert_eq!(report.snapshots_checked, 3);
    // Calendar days end at 18, 42 and 66 hours after 1 April, 06:00.
    assert_eq!(report.stats_checked, 3);
    assert_eq!(report.final_hash, hash);
    assert!(report.ahead.is_empty());
    let stats = read_stats(dir.path()).unwrap();
    assert_eq!(stats.iter().map(|s| s.day).collect::<Vec<_>>(), [90, 91, 92]);
    assert_eq!((stats[0].date.month, stats[0].date.day), (4, 1));

    let seen = inspect(dir.path()).unwrap();
    assert_eq!(seen.world.state_hash(), hash);
    assert_eq!(seen.snapshot_used, Some(3 * TICKS_PER_DAY));
}

#[test]
fn resume_continues_exactly() {
    let target = 2 * TICKS_PER_DAY;
    let expected = uninterrupted(target);
    // Stop before the first snapshot and after it.
    for stop_at in [1000, TICKS_PER_DAY + 300] {
        let dir = tempfile::tempdir().unwrap();
        let mut rt = create(dir.path());
        run_to(&mut rt, stop_at);
        rt.close().unwrap();

        let (mut rt, report) = Runtime::open(dir.path(), brain(), opts()).unwrap();
        assert_eq!(rt.world().tick(), stop_at);
        assert_eq!(report.brain_divergences, 0, "{report:?}");
        if stop_at > TICKS_PER_DAY {
            assert_eq!(report.snapshot, Some(TICKS_PER_DAY));
            assert!(report.brain_restored);
            assert_eq!(report.replayed, stop_at - TICKS_PER_DAY);
        } else {
            assert_eq!(report.snapshot, None);
            assert_eq!(report.replayed, stop_at);
        }
        run_to(&mut rt, target);
        assert_eq!(rt.world().state_hash(), expected, "stop at {stop_at}");
        // The daily records are all there, in order, after the resume too.
        let days: Vec<u64> = rt.day_stats().iter().map(|s| s.day).collect();
        assert_eq!(days, [90, 91]);
        assert_eq!(rt.stats_range(91, 200).len(), 1);
        assert_eq!(rt.day_stats(), read_stats(dir.path()).unwrap().as_slice());
        rt.close().unwrap();
        assert!(verify(dir.path()).unwrap().ok());
    }
}

#[test]
fn power_cut_with_torn_record_recovers() {
    let target = 3000;
    let expected = uninterrupted(target);
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    run_to(&mut rt, 2000);
    rt.simulate_crash();
    // Half a record reached the disk.
    let mut wal = OpenOptions::new().append(true).open(dir.path().join("input.wal")).unwrap();
    wal.write_all(&[40, 0, 0, 0, 1, 2, 3]).unwrap();
    drop(wal);

    let (mut rt, report) = Runtime::open(dir.path(), brain(), opts()).unwrap();
    assert_eq!(report.torn_bytes, 7);
    assert!(rt.world().tick() <= 2000);
    assert!(rt.world().tick() >= 1980, "lost more than the open hour: {}", rt.world().tick());
    run_to(&mut rt, target);
    assert_eq!(rt.world().state_hash(), expected);
    rt.close().unwrap();
    let report = verify(dir.path()).unwrap();
    assert!(report.ok(), "{:?}", report.problem);
    assert_eq!(report.torn_bytes, 0);
}

fn rewrite_frames(path: &Path, magic: &[u8; 8], mut edit: impl FnMut(usize, Vec<u8>) -> Vec<u8>) {
    let mut reader = genesis_log::FrameReader::open(path, magic).unwrap();
    let mut out = magic.to_vec();
    let mut i = 0;
    while let Some(frame) = reader.next_frame().unwrap() {
        out.extend(genesis_log::frame::encode(&edit(i, frame)));
        i += 1;
    }
    fs::write(path, out).unwrap();
}

#[test]
fn edited_history_is_detected() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    run_to(&mut rt, 300);
    rt.close().unwrap();
    let wal = dir.path().join("input.wal");
    let chain = dir.path().join("chain.log");
    let original = fs::read(&wal).unwrap();
    let original_chain = fs::read(&chain).unwrap();

    // Change one agent's decision at tick 100 and fix the checksum.
    rewrite_frames(&wal, WAL_MAGIC, |i, frame| {
        if i != 101 {
            return frame; // frame 0 is the header
        }
        let WalRecord::Explained(mut inputs, why) = postcard::from_bytes(&frame).unwrap() else { panic!() };
        assert_eq!(inputs.tick, 100);
        let d = &mut inputs.decisions[0];
        d.action = if d.action == genesis_core::Action::Sleep {
            genesis_core::Action::Idle
        } else {
            genesis_core::Action::Sleep
        };
        postcard::to_allocvec(&WalRecord::Explained(inputs, why)).unwrap()
    });
    let report = verify(dir.path()).unwrap();
    assert_eq!(report.problem, Some(Problem::StateHash { tick: 100 }));

    // A hand-edited chain link is caught even with a valid checksum.
    fs::write(&wal, &original).unwrap();
    rewrite_frames(&chain, CHAIN_MAGIC, |i, frame| {
        if i != 2 {
            return frame;
        }
        let mut link: genesis_log::ChainLink = postcard::from_bytes(&frame).unwrap();
        link.end_state_hash[0] ^= 1;
        postcard::to_allocvec(&link).unwrap()
    });
    assert_eq!(verify(dir.path()).unwrap().problem, Some(Problem::ChainForged { segment: 2 }));

    // A changed state hash is caught too, and resuming refuses to continue.
    fs::write(&chain, &original_chain).unwrap();
    rewrite_frames(&dir.path().join("state_hashes.log"), HASHES_MAGIC, |i, mut frame| {
        if i == 250 {
            let n = frame.len();
            frame[n - 1] ^= 1;
        }
        frame
    });
    assert_eq!(verify(dir.path()).unwrap().problem, Some(Problem::StateHash { tick: 250 }));
    match Runtime::open(dir.path(), brain(), opts()) {
        Err(RuntimeError::Divergence { log: "state_hashes.log", key: 250 }) => {}
        other => panic!("expected divergence, got {:?}", other.map(|_| ())),
    }
}

#[test]
fn a_world_opens_only_once() {
    let dir = tempfile::tempdir().unwrap();
    let _rt = create(dir.path());
    assert!(matches!(Runtime::open(dir.path(), brain(), opts()), Err(RuntimeError::Locked(_))));
    assert!(matches!(
        Runtime::create(dir.path(), "test", mvp(SEED), Profile::personal(), brain(), opts()),
        Err(RuntimeError::AlreadyExists(_)) | Err(RuntimeError::Locked(_))
    ));
}

#[test]
fn operator_commands_are_logged_and_replayed() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    run_to(&mut rt, 10);
    let id = rt.queue_command(WorldCommand::AddFood { x: 64, y: 64, radius: 3, units: 20 });
    let bad = rt.queue_command(WorldCommand::SetRegrowth { percent: 5000 });
    run_to(&mut rt, 120);
    rt.close().unwrap();
    assert!(verify(dir.path()).unwrap().ok());
    let events = read_events(dir.path(), 2).unwrap();
    assert!(events.iter().any(|e| matches!(e.kind, EventKind::CommandApplied { command_id, .. } if command_id == id)));
    assert!(
        events.iter().any(|e| matches!(e.kind, EventKind::CommandRejected { command_id, .. } if command_id == bad))
    );

    // Command ids keep counting after a resume.
    let (mut rt, _) = Runtime::open(dir.path(), brain(), opts()).unwrap();
    assert_eq!(rt.queue_command(WorldCommand::SetRegrowth { percent: 50 }), bad + 1);
}

fn land_cell(rt: &Runtime<BrainV0>) -> (i32, i32) {
    let w = rt.world();
    // The first land patch of the start window.
    let (x0, y0) = (w.state().census.cx * genesis_core::CHUNK, w.state().census.cy * genesis_core::CHUNK);
    let side = genesis_core::START_SIDE;
    (y0..y0 + side).flat_map(|y| (x0..x0 + side).map(move |x| (x, y))).find(|(x, y)| !w.is_water(*x, *y)).unwrap()
}

/// A world that gets the newer console commands at tick 10, stopped at
/// `stop_at`. Returns the command ids and the spawned agent.
fn run_new_commands(root: &Path, stop_at: Tick) -> ([u64; 3], EntityId) {
    let mut rt = create(root);
    run_to(&mut rt, 10);
    let (x, y) = land_cell(&rt);
    let p = *rt.world().state().pos.get(EntityId(1)).unwrap();
    let born = EntityId(rt.world().state().next_entity);
    let ids = [
        rt.queue_command(WorldCommand::ClearFood { x: p.x, y: p.y, radius: 4 }),
        rt.queue_command(WorldCommand::SpawnAgent { x, y, sex: None, age_years: None }),
        rt.queue_command(WorldCommand::TendAgent { agent: EntityId(2), need: Need::Thirst }),
    ];
    run_to(&mut rt, 11);
    assert_eq!(rt.last_commands().iter().map(|c| c.id).collect::<Vec<_>>(), ids);
    run_to(&mut rt, 12);
    // The brain decides for an agent it has never seen.
    assert!(rt.last_decisions().iter().any(|d| d.agent == born));
    run_to(&mut rt, stop_at);
    rt.close().unwrap();
    (ids, born)
}

#[test]
fn newer_commands_are_logged_and_replayed() {
    let target = TICKS_PER_DAY + 120;
    let a = tempfile::tempdir().unwrap();
    let (ids, born) = run_new_commands(a.path(), target);
    let report = verify(a.path()).unwrap();
    assert!(report.ok(), "{:?}", report.problem);
    assert_eq!(report.hashes_checked, target);
    let events = read_events(a.path(), 1).unwrap();
    for id in ids {
        assert!(
            events.iter().any(|e| matches!(e.kind, EventKind::CommandApplied { command_id, .. } if command_id == id)),
            "command {id}"
        );
    }
    assert!(events.iter().any(|e| e.agent == Some(born) && matches!(e.kind, EventKind::Spawned { .. })));
    let expected = report.final_hash;

    // Stopped after the first snapshot and resumed: the same world.
    let b = tempfile::tempdir().unwrap();
    run_new_commands(b.path(), TICKS_PER_DAY + 50);
    let (mut rt, report) = Runtime::open(b.path(), brain(), opts()).unwrap();
    assert_eq!(report.snapshot, Some(TICKS_PER_DAY));
    assert_eq!(report.brain_divergences, 0, "{report:?}");
    run_to(&mut rt, target);
    assert_eq!(rt.world().state_hash(), expected);
    rt.close().unwrap();
    assert!(verify(b.path()).unwrap().ok());
}

fn read_value(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn write_value(path: &Path, v: &Value) {
    fs::write(path, serde_json::to_vec_pretty(v).unwrap()).unwrap();
}

#[test]
fn passport_and_profile_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = Runtime::create(dir.path(), "first", mvp(SEED), Profile::public(), brain(), opts()).unwrap();
    assert_eq!(rt.profile(), &Profile::public());
    assert_eq!(rt.manifest().hash(), rt.manifest_hash());
    assert_eq!(rt.manifest().world, "first");
    run_to(&mut rt, 70);
    let hash = rt.manifest_hash().to_string();
    rt.close().unwrap();

    let header = read_run_header(dir.path()).unwrap();
    assert_eq!(header.format_version, FORMAT_VERSION);
    assert_eq!(header.manifest_hash, hash);
    let m = read_value(&dir.path().join("manifest.json"));
    assert_eq!(hash_hex(&m).unwrap(), hash);
    assert_eq!(m["format"], "genesis.manifest.v1");
    let systems: Vec<&str> = m["systems"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(systems.first(), Some(&"genesis.commands"));
    assert!(systems.contains(&"genesis.climate") && systems.contains(&"genesis.thermo"));
    assert_eq!(m["data_packs"][0]["id"], "genesis.base");
    assert_eq!(m["data_packs"][0]["version"], 5);
    assert_eq!(m["data_packs"][0]["hash"].as_str().unwrap().len(), 64);
    assert_eq!(m["world"], "first");
    assert_eq!(m["branch"], "main");
    assert_eq!(m["parent"], Value::Null);
    assert_eq!(m["seed"], SEED.to_string());
    assert_eq!(m["rng_salt"], "0");
    assert_eq!(m["lineage_class"], "research");
    assert_eq!(m["mode"], "C");
    assert_eq!(m["core"]["rules_version"], genesis_core::RULES_VERSION);
    assert_eq!(m["core"]["format_version"], FORMAT_VERSION);
    assert_eq!(m["core"]["det_profile"], "det-v1");
    assert_eq!(m["scenario"]["preset"], "P3");
    assert_eq!(m["scenario"]["config"]["seed"], SEED.to_string());
    assert_eq!(m["rng"], "chacha8/rand_chacha-0.10/derive-v1");
    assert_eq!(m["brain"]["name"], brain().describe().name);
    assert_eq!(m["publication_profile"]["id"], "public");
    assert_eq!(m["publication_profile"]["class"], "public");
    assert_eq!(m["publication_profile"]["version"], 1);
    let p = read_value(&dir.path().join("profile.json"));
    assert_eq!(m["publication_profile"]["hash"], hash_hex(&p).unwrap());
    assert_eq!(m["publication_profile"]["hash"], Profile::public().hash());
    for key in ["innate_package", "plugins"] {
        assert_eq!(m[key], Value::Array(vec![]), "{key}");
    }
    assert_eq!(read_passport(dir.path()).unwrap().profile, Profile::public());
    assert!(inspect(dir.path()).unwrap().passport.is_ok());
    assert!(verify(dir.path()).unwrap().ok());

    // Spacing, key order and a byte order mark do not change the hash.
    let manifest = dir.path().join("manifest.json");
    let original = fs::read(&manifest).unwrap();
    let mut compact = b"\xef\xbb\xbf".to_vec();
    compact.extend(serde_json::to_vec(&m).unwrap());
    fs::write(&manifest, compact).unwrap();
    assert!(verify(dir.path()).unwrap().ok());
    let (rt, _) = Runtime::open(dir.path(), brain(), opts()).unwrap();
    assert_eq!(rt.profile(), &Profile::public());
    rt.close().unwrap();
    fs::write(&manifest, original).unwrap();
}

#[test]
fn changed_passport_or_profile_is_detected() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    run_to(&mut rt, 70);
    rt.close().unwrap();
    let manifest = dir.path().join("manifest.json");
    let profile = dir.path().join("profile.json");
    let (m0, p0) = (fs::read(&manifest).unwrap(), fs::read(&profile).unwrap());
    let restore = || {
        fs::write(&manifest, &m0).unwrap();
        fs::write(&profile, &p0).unwrap();
        assert!(verify(dir.path()).unwrap().ok());
    };
    let expect = |e: PassportError| {
        assert_eq!(verify(dir.path()).unwrap().problem, Some(Problem::Passport(e.clone())));
        match Runtime::open(dir.path(), brain(), opts()) {
            Err(RuntimeError::Passport(got)) => assert_eq!(got, e),
            other => panic!("expected a passport error, got {:?}", other.map(|_| ())),
        }
        assert_eq!(inspect(dir.path()).unwrap().passport.unwrap_err(), e);
    };

    // A feature switched off by hand.
    let mut p = read_value(&profile);
    p["features"]["console.add_food"] = "off".into();
    write_value(&profile, &p);
    expect(PassportError::Changed("profile.json"));
    let problem = verify(dir.path()).unwrap().problem.unwrap();
    assert_eq!(
        problem.to_string(),
        "паспорт мира или профиль изменены после создания: файл profile.json не совпадает с записанным при создании \
         мира"
    );

    // The passport updated to the new profile: the input log header still knows.
    let mut m = read_value(&manifest);
    m["publication_profile"]["hash"] = hash_hex(&p).unwrap().into();
    write_value(&manifest, &m);
    expect(PassportError::Changed("manifest.json"));
    restore();

    // Any field of the passport.
    let mut m = read_value(&manifest);
    m["world"] = "other".into();
    write_value(&manifest, &m);
    expect(PassportError::Changed("manifest.json"));
    restore();

    // Missing or broken files.
    fs::remove_file(&profile).unwrap();
    expect(PassportError::Missing("profile.json"));
    restore();
    fs::remove_file(&manifest).unwrap();
    expect(PassportError::Missing("manifest.json"));
    restore();
    fs::write(&manifest, b"{ not json").unwrap();
    let problem = verify(dir.path()).unwrap().problem.unwrap();
    assert!(matches!(problem, Problem::Passport(PassportError::Unreadable(..))));
    // In Russian, without the parser's English.
    assert_eq!(
        problem.to_string(),
        "паспорт мира или профиль изменены после создания: файл manifest.json не читается: это не JSON (строка 1, \
         столбец 3)"
    );
    restore();
    fs::remove_file(&profile).unwrap();
    fs::create_dir(&profile).unwrap();
    expect(PassportError::Unreadable(
        "profile.json",
        "не открывается (может быть, это папка или нет прав на чтение)".into(),
    ));
    fs::remove_dir(&profile).unwrap();
    restore();
}

#[test]
fn an_invalid_profile_is_refused_at_creation() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = Profile::personal();
    profile.min_core_version = "99.0.0".into();
    match Runtime::create(dir.path(), "test", mvp(SEED), profile, brain(), opts()) {
        Err(RuntimeError::Profile(e)) => assert!(e.to_string().contains("99.0.0")),
        other => panic!("expected a profile error, got {:?}", other.map(|_| ())),
    }
    assert!(!dir.path().join("input.wal").exists());
}

#[test]
fn an_old_format_world_gets_a_clear_message() {
    // The header as format 1 wrote it.
    #[derive(serde::Serialize)]
    struct HeaderV1 {
        format_version: u32,
        rules_version: u32,
        config: WorldConfig,
        brain: genesis_brain::BrainInfo,
        created_by: String,
    }
    #[derive(serde::Serialize)]
    enum RecordV1 {
        Header(HeaderV1),
    }
    let dir = tempfile::tempdir().unwrap();
    let header = RecordV1::Header(HeaderV1 {
        format_version: 1,
        rules_version: genesis_core::RULES_VERSION,
        config: mvp(SEED),
        brain: brain().describe(),
        created_by: "genesis 0.1.0".into(),
    });
    let mut bytes = WAL_MAGIC.to_vec();
    bytes.extend(genesis_log::frame::encode(&postcard::to_allocvec(&header).unwrap()));
    fs::write(dir.path().join("input.wal"), bytes).unwrap();

    let err = Runtime::open(dir.path(), brain(), opts()).err().unwrap();
    assert!(matches!(err, RuntimeError::OldFormat { found: 1, expected: MIN_FORMAT_VERSION }), "{err}");
    assert!(err.to_string().contains("более старой версией"));
    assert!(err.to_string().contains("genesis new"));
    assert!(matches!(verify(dir.path()), Err(RuntimeError::OldFormat { .. })));
    assert!(matches!(read_run_header(dir.path()), Err(RuntimeError::OldFormat { .. })));
}

#[test]
fn a_world_with_old_rules_gets_a_clear_message() {
    // The first fields of a header as rules v3 (format 4, «living world»
    // part 2) wrote it; the rest is not read.
    #[derive(serde::Serialize)]
    struct HeaderStart {
        format_version: u32,
        rules_version: u32,
        rest: Vec<u8>,
    }
    #[derive(serde::Serialize)]
    enum Record {
        Header(HeaderStart),
    }
    let dir = tempfile::tempdir().unwrap();
    let header = Record::Header(HeaderStart { format_version: 4, rules_version: 3, rest: vec![1, 2, 3] });
    let mut bytes = WAL_MAGIC.to_vec();
    bytes.extend(genesis_log::frame::encode(&postcard::to_allocvec(&header).unwrap()));
    fs::write(dir.path().join("input.wal"), bytes).unwrap();

    let err = Runtime::open(dir.path(), brain(), opts()).err().unwrap();
    assert!(matches!(err, RuntimeError::OldRules { found: 3, expected: 15 }), "{err}");
    assert!(
        err.to_string().starts_with("мир создан старой версией правил (v3); создайте новый мир командой genesis new"),
        "{err}"
    );
    assert!(matches!(verify(dir.path()), Err(RuntimeError::OldRules { .. })));
    assert!(matches!(read_run_header(dir.path()), Err(RuntimeError::OldRules { .. })));
}

#[test]
fn a_world_of_the_bounded_map_is_refused_in_russian() {
    // The first fields of a header as rules v4 (format 5, the last version
    // with a map of 128 × 128 cells) wrote it; the rest is not read.
    #[derive(serde::Serialize)]
    struct HeaderStart {
        format_version: u32,
        rules_version: u32,
        rest: Vec<u8>,
    }
    #[derive(serde::Serialize)]
    enum Record {
        Header(HeaderStart),
    }
    assert_eq!((FORMAT_VERSION, genesis_core::RULES_VERSION), (13, 15));
    let dir = tempfile::tempdir().unwrap();
    let header = Record::Header(HeaderStart { format_version: 5, rules_version: 4, rest: vec![1, 2, 3] });
    let mut bytes = WAL_MAGIC.to_vec();
    bytes.extend(genesis_log::frame::encode(&postcard::to_allocvec(&header).unwrap()));
    fs::write(dir.path().join("input.wal"), bytes).unwrap();

    let err = Runtime::open(dir.path(), brain(), opts()).err().unwrap();
    assert!(matches!(err, RuntimeError::OldRules { found: 4, expected: 15 }), "{err}");
    assert_eq!(
        err.to_string(),
        "мир создан старой версией правил (v4); создайте новый мир командой genesis new (эта версия программы \
         считает по правилам v15)"
    );
    assert!(matches!(verify(dir.path()), Err(RuntimeError::OldRules { found: 4, .. })));
    assert!(matches!(inspect(dir.path()).err(), Some(RuntimeError::OldRules { found: 4, .. })));
    assert!(matches!(read_run_header(dir.path()), Err(RuntimeError::OldRules { found: 4, .. })));
    // Nothing was written into the old folder.
    let names: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert!(names.iter().all(|n| n == "input.wal" || n == "genesis.lock"), "{names:?}");

    // A snapshot of the old format inside a world of today is named, not used.
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    run_to(&mut rt, TICKS_PER_DAY + 60);
    rt.close().unwrap();
    let snap = dir.path().join("snapshots").join(format!("snap-{:012}.bin", TICKS_PER_DAY));
    rewrite_frames(&snap, genesis_runtime::records::SNAPSHOT_MAGIC, |_, mut frame| {
        assert_eq!(frame[0], 13, "a snapshot begins with its format version");
        frame[0] = 5;
        frame
    });
    let (rt, report) = Runtime::open(dir.path(), brain(), opts()).unwrap();
    assert_eq!(report.snapshot, None);
    assert_eq!(report.bad_snapshots, 1);
    assert_eq!(report.unreadable.len(), 1);
    assert_eq!(report.unreadable[0].0, TICKS_PER_DAY);
    assert!(report.unreadable[0].1.contains("v5"), "{:?}", report.unreadable);
    assert_eq!(rt.world().tick(), TICKS_PER_DAY + 60);
    rt.close().unwrap();
    let seen = inspect(dir.path()).unwrap();
    assert_eq!(seen.unreadable.len(), 1);
    assert_eq!(seen.world.tick(), TICKS_PER_DAY + 60);
}

/// A patch of a far chunk whose plant has food today.
fn far_food(rt: &Runtime<BrainV0>, chunk: genesis_core::ChunkPos) -> (i32, i32) {
    use genesis_core::{CHUNK, Patch};
    let w = rt.world();
    let base = w.chunk_base(chunk);
    let env = w.env();
    let li = (0..genesis_core::chunk::CHUNK_CELLS)
        .find(|li| env.food_with(None, 100, w.now(), &Patch::of(&base, *li)) >= 3)
        .expect("a far chunk with food in April");
    (chunk.cx * CHUNK + li as i32 % CHUNK, chunk.cy * CHUNK + li as i32 / CHUNK)
}

/// A world whose operator changes ground far from everybody at tick 10:
/// food is laid out in one chunk and cleared in two others. Stopped at
/// `stop_at`.
fn run_with_far_changes(root: &Path, stop_at: Tick) -> (Runtime<BrainV0>, [genesis_core::ChunkPos; 3]) {
    use genesis_core::{CHUNK, ChunkPos};
    let far = [ChunkPos { cy: -47, cx: 94 }, ChunkPos { cy: 64, cx: -78 }, ChunkPos { cy: 3, cx: 300 }];
    let mut rt = create(root);
    run_to(&mut rt, 10);
    rt.queue_command(WorldCommand::AddFood {
        x: far[0].cx * CHUNK + 20,
        y: far[0].cy * CHUNK + 20,
        radius: 3,
        units: 30,
    });
    for chunk in &far[1..] {
        let (x, y) = far_food(&rt, *chunk);
        rt.queue_command(WorldCommand::ClearFood { x, y, radius: 6 });
    }
    run_to(&mut rt, stop_at);
    (rt, far)
}

/// Acceptance item 16 of «Планета», stage 1: a world resumed from a
/// snapshot taken while chunks with stored differences are asleep goes
/// through the same states as one that never stopped.
#[test]
fn resume_while_changed_ground_sleeps_continues_exactly() {
    use std::collections::BTreeSet;
    let target = 3 * TICKS_PER_DAY + 120;
    let whole = tempfile::tempdir().unwrap();
    let (rt, far) = run_with_far_changes(whole.path(), target);
    let expected = rt.world().state_hash();
    rt.close().unwrap();

    // Stopped cleanly after the first snapshot, and by a power cut after the second.
    let cut = tempfile::tempdir().unwrap();
    let (rt, _) = run_with_far_changes(cut.path(), TICKS_PER_DAY + 437);
    {
        // The far chunks hold records and nobody is near them; nobody has seen them either.
        let w = rt.world();
        let active: BTreeSet<_> = w.active_chunks().collect();
        for chunk in &far {
            assert!(w.state().chunks.contains_key(chunk), "no record in {chunk:?}");
            assert!(!active.contains(chunk) && !w.state().discovered.contains_key(chunk));
        }
        assert!(w.state().chunks.keys().any(|c| active.contains(c)), "the group has eaten nothing");
    }
    rt.close().unwrap();
    let (mut rt, report) = Runtime::open(cut.path(), brain(), opts()).unwrap();
    assert_eq!(report.snapshot, Some(TICKS_PER_DAY));
    assert_eq!(report.replayed, 437);
    assert_eq!((report.brain_divergences, report.bad_snapshots), (0, 0), "{report:?}");
    // What the snapshot stored of sleeping ground is what the world held.
    for chunk in &far {
        assert!(rt.world().state().chunks.contains_key(chunk));
    }
    run_to(&mut rt, 2 * TICKS_PER_DAY + 700);
    rt.simulate_crash();
    let (mut rt, report) = Runtime::open(cut.path(), brain(), opts()).unwrap();
    assert_eq!(report.snapshot, Some(2 * TICKS_PER_DAY));
    assert_eq!(report.brain_divergences, 0, "{report:?}");
    run_to(&mut rt, target);
    assert_eq!(rt.world().state_hash(), expected);
    rt.close().unwrap();

    // Every hash, link, event and daily record after the resumes equals the uninterrupted run.
    for log in ["state_hashes.log", "chain.log", "events.log", "stats.log", "input.wal"] {
        assert!(fs::read(whole.path().join(log)).unwrap() == fs::read(cut.path().join(log)).unwrap(), "{log} differs");
    }
    for dir in [whole.path(), cut.path()] {
        let report = verify(dir).unwrap();
        assert!(report.ok(), "{:?}", report.problem);
        assert_eq!(report.hashes_checked, target);
        assert_eq!(report.snapshots_checked, 3);
    }
    // The records of sleeping ground are in the daily numbers.
    let stats = read_stats(cut.path()).unwrap();
    assert!(stats.iter().all(|d| d.stored_chunks >= 3 && d.records > 0), "{:?}", stats.last());
}

/// Acceptance item 19: the brain gets `rugged` in what it sees and does
/// nothing with it (no innate reaction).
#[test]
fn the_brain_is_blind_to_how_broken_the_ground_is() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    let (mut plain, mut other) = (brain(), brain());
    let mut differed = 0u64;
    for _ in 0..TICKS_PER_DAY {
        let tick = rt.world().tick();
        let seen = rt.world().observations();
        let mut changed = seen.clone();
        for cell in changed.iter_mut().flat_map(|o| o.cells.iter_mut()) {
            cell.rugged = cell.rugged.wrapping_mul(7).wrapping_add(tick as u8 | 1);
        }
        differed += u64::from(changed != seen);
        assert_eq!(plain.decide_batch(tick, &seen), other.decide_batch(tick, &changed), "tick {tick}");
        rt.step().unwrap();
    }
    // Sleepers see nothing; whoever is awake saw other numbers all day.
    assert!(differed > TICKS_PER_DAY / 3, "{differed}");
    assert!(plain.checkpoint() == other.checkpoint());
}

#[test]
fn edited_stats_are_detected() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = create(dir.path());
    // Past the first midnight (the world starts at 06:00) and before the
    // first snapshot, so resuming replays and rebuilds that day's record.
    run_to(&mut rt, 1200);
    rt.close().unwrap();
    rewrite_frames(&dir.path().join("stats.log"), genesis_runtime::records::STATS_MAGIC, |_, frame| {
        let mut s: genesis_core::DayStats = postcard::from_bytes(&frame).unwrap();
        s.alive += 1;
        postcard::to_allocvec(&s).unwrap()
    });
    let problem = verify(dir.path()).unwrap().problem;
    assert_eq!(problem, Some(Problem::Stats { day: 90 }));
    assert_eq!(problem.unwrap().to_string(), "сводка за 1 апреля, 1-й год, не совпала с повтором");
    match Runtime::open(dir.path(), brain(), opts()) {
        Err(RuntimeError::Divergence { log: "stats.log", key: 90 }) => {}
        other => panic!("expected divergence, got {:?}", other.map(|_| ())),
    }
}

/// A world made with overrides keeps them: the passport holds the
/// record, the reopened world and its brain run with the same numbers,
/// and the history verifies. Bad overrides write nothing.
#[test]
fn overrides_are_kept_by_the_passport() {
    let dir = tempfile::tempdir().unwrap();
    let set = [
        Override { name: "world.near_radius".into(), value: 0 },
        Override { name: "body.energy_per_step".into(), value: 300 },
        Override { name: "brain.meal_gap".into(), value: 30 },
        // At its default: not recorded.
        Override { name: "food.gather_permille".into(), value: 1000 },
    ];
    let mut rt =
        Runtime::create_with_numbers(dir.path(), "set", mvp(SEED), &set, Profile::personal(), brain(), opts()).unwrap();
    let names: Vec<&str> = rt.manifest().overrides.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["body.energy_per_step", "brain.meal_gap", "world.near_radius"]);
    assert_eq!(rt.world().numbers().near_radius, 0);
    assert_eq!(rt.world().config().physiology.energy_per_step, 300);
    assert_eq!(rt.brain().numbers().meal_gap, 30);
    run_to(&mut rt, 2 * TICKS_PER_HOUR + 7);
    let hash = rt.world().state_hash();
    rt.close().unwrap();
    assert_ne!(hash, uninterrupted(2 * TICKS_PER_HOUR + 7));

    let (rt, report) = Runtime::open(dir.path(), brain(), opts()).unwrap();
    assert_eq!(rt.world().state_hash(), hash);
    assert_eq!(report.brain_divergences, 0);
    assert_eq!(rt.world().numbers().near_radius, 0);
    assert_eq!(rt.brain().numbers().meal_gap, 30);
    rt.close().unwrap();
    assert!(verify(dir.path()).unwrap().ok());
    assert_eq!(inspect(dir.path()).unwrap().world.state_hash(), hash);

    for (bad, says) in [
        (Override { name: "world.far".into(), value: 1 }, "неизвестное число «world.far»"),
        (Override { name: "world.near_radius".into(), value: 9 }, "от 0 до 4"),
    ] {
        let empty = tempfile::tempdir().unwrap();
        let root = empty.path().join("w");
        let err =
            Runtime::create_with_numbers(&root, "bad", mvp(SEED), &[bad], Profile::personal(), brain(), opts()).err();
        assert!(err.unwrap().to_string().contains(says));
        assert!(!root.exists());
    }
}

/// The same seed must give the same world on every computer and system.
/// The hash covers the world rules and brain v0. If a change to either
/// alters it on purpose, bump the matching version
/// (`RULES_VERSION` or the brain version) and update the value.
#[test]
fn golden_hash_is_stable_across_machines() {
    let hash = uninterrupted(TICKS_PER_DAY);
    assert_eq!(hex(&hash), GOLDEN_DAY_ONE, "детерминизм нарушен или правила изменились");
}

// Changed on purpose for rules v2 ("living world", part 1): calendar
// start date, climate and weather, changing water, plant species from the
// data pack (the catalog is part of the config), body heat and the rule
// systems pipeline; the plant records enter the state hash through their
// own digest. Brain v0 is version 7 (drives for cold, heat and night
// sleep, memory of water, cool places and foods, huddling; heat judged
// without the agent's own warmth; obstacles walked round with the
// obstacle kept beside, targets out of reach given up for a while; a
// sleeper woken by cold stays up for a while), and the data pack and
// body numbers were tuned by the balance audit (`docs/living-world.md`):
// each food plant's richness is scaled to a total from the pack, so the
// terrain changed too. Ripe units of a fruiting plant are rounded to the
// nearest unit (they used to be rounded down), and the nut total was cut
// to 105 000 to keep the hungry spring. Still rules v2: it has not
// shipped. The value with brain version 6 and units rounded down was
// 51bee88f605b4a21f5484ed71fb457ac117a9c02a92d602d27cb81e2d51e8e13; with
// brain version 5,
// ddf13dd90ef6f32815f616d6eff73b714cc9725023ab2215188e4b8f12e77f7e; the
// previous value (rules v1) was
// 2c004ebc0355dec11761ed6042523684191c0d1179f8e4a5ad9ec7ddf61a66fe.
//
// Changed on purpose for rules v3 ("living world", part 2): health
// (diseases from the pack, contagion, immunity, injuries, fever), ages
// of founders and senescence, toxic plants and mushrooms in the pack,
// and the fix that gives every fruiting species its crop when a world
// starts inside its season. The value with rules v2 was
// f6ded833dbc19be95df22943afd10d30bc4a8b13ad98a1e989405ca800e93148.
//
// Changed again on purpose, still rules v3 (part 2 has not shipped):
// brain v0 version 8 (sickness behaviour, a wound spared, taste aversion
// learned from nausea for foods and water places, a little distance from
// those who look ill), a nausea symptom in the disease catalog (felt by
// agents), and the balance audit's numbers: gut infection 60 and wound
// infection 60 health per tick at full severity, wound infection 35 % a
// day on a wound walked on, falls 1 % per risky step. The value with
// brain version 7 and the first part 2 numbers was
// 440cb2430241f13539c2dcb6bf312997dbeda0f08047f0a6501aef7678be6ccd.
//
// Changed again on purpose, still rules v3, after the part 2 review: a
// fever raises the set point of body heat (it no longer heats a body
// that loses heat to the cold), the cause of a death is the largest harm
// of its tick (a need at its limit or an illness or wound), brain v0
// version 9 (a fever's heat is not taken for overheating) and wound
// infection 75 health per tick at full severity, 40 % a day on a wound
// walked on. The value with brain version 8 was
// a53f31abfcc168383d327378b358fc00995dc0b4b76c0d252d696f10defbc0e2.
//
// Changed on purpose for rules v4 ("living world", part 3): the life
// history in the catalog and the preset in the config, sexes, kinship and
// a diploid genome drawn for every founder (needs, max health, sight,
// illness, comfort band and old age depend on genes), the reproduction
// component in the state, and brain v0 version 10 (placeholder mating
// and care reflexes). The value with rules v3 was
// e45033e7ffdd7e95123c26391efd69bc0e30cdfb1ed54cfdaf0d661559aec3c1.
//
// Changed on purpose for brain v0 version 11 (part 3, engineer B): the
// learned mating, kin and care drives replace the placeholder reflexes;
// in the pack and rules (still v4) the extra needs of pregnancy (0/5/10 %)
// and milk (10 %) are lower and fall as the mother starves, milk fails
// with her hunger and thirst (`nursing.milk_fails`), and the carry step
// is 95 %. The value with brain version 10 was
// 4ec105767f2b00e1183342ac7f51640e55905eb975e034e1508cc8fa2152f9bf.
//
// Changed on purpose after the part 3 review (still rules v4): founders
// and agents the operator adds past the solid-food age start weaned (no
// `Weaned` event for adults), and `spawn_agent` with age 0 makes a
// newborn. The value before was
// 7193a826766c878438d422bf09347709580e4b55b47e713db4e2209eac20ba74.
//
// Changed on purpose by the review balance fix (still rules v4): the
// extra needs of pregnancy and lactation fall with the mother's hunger on
// their own scale (`nursing.extra_fails`, 40-80 %), no longer with the
// milk (60-90 %). The value before was
// 113ab35b24a73fd1b3040084a7542353cf5c76c067a01864c5dae65bbcb42511.
//
// Changed on purpose by the part 3 rules fixes (still rules v4, brain
// version 13): pregnancy and milk cost what they cost a woman (4, 13
// and 21 % by trimester, milk 23 % of her needs for a child it feeds
// wholly), a child in arms eats only once its carrier is not hungry, and
// a helper gives a child back to its mother. The value before was
// fe6f683ebda66c2baa3f48b823297b9f52360d1336c8b0475803d83ddfd0447e.
//
// Changed on purpose by the second part 3 rules fix (still rules v4,
// metabolism v5, brain version 14): a woman needs a fifth less food and
// water than a man from 17 (`growth.female_needs`), and a carer whose
// hunger presses gives a crying child every fourth bite. The value before
// was 7967eb02d2405ac096c5ebe2f37fb6d3036a0ee59d592796d1ad097d8cd36034.
//
// Changed on purpose by «Планета», stage 1 (rules v5, format v6, brain
// version 16), in two steps. First the ground without an edge: patches of
// 75 m in chunks of 64 × 64, a tick of one minute, the fall rule (commit
// 8e104c3; the value became
// 7b76e62dab9db97782afa4786fd94b7c304e1a8c2742f3c948e225036ef5300a).
// Then brain v16: the camp, with its day range, the evening walk and the
// night at the camp, changes day one (commit 694bdfa; today's value).
// Pinned at the end of the stage, 28.11.2026: the care and wound work
// that followed inside brain v16 (small children wait in the dark, the
// wounded rest after forty steps, carers learn food from a child's
// illness) acts after the first day of this world and did not move it.
//
// Changed on purpose by sight (#46: rules v6, thermo v4, brain version
// 17): a line of sight over the ground and through trees, others seen by
// their size and motion, food made out only beside the agent; the body
// notes whether it moved. The value before was
// c962173311e0dd86816d1252006b20319379bc567f364976544807c0cc72541e.
//
// Changed on purpose by hearing (#47: rules v7, brain version 18): steps,
// a child's cry, thunder and water heard with thresholds and masking; the
// cry is a sound instead of a radius, and a mother walks toward a cry
// from out of sight. The value before was
// 63223ba95bb60e0cf85b4faea541f255778ba4b9864bd20b8b3a1350c8cf7cff.
//
// Changed on purpose by hormones (#66: rules v9, actions v7, commands v4,
// lifecycle v3, the new system genesis.endocrine, brain version 19): every
// body holds an endocrine state (energy balance, puberty, an ovarian cycle
// with a fertile window, suckling and prolactin, levels) that goes into
// the state hash, the observation carries the hormones, and the cycle
// draws its own random stream. The value before was
// 5fe6dc481b8c8813df47e3b86871d5cd13efc1823bcc22cdb684c0b611413f89, set by
// matter (#36: rules v8, actions v6, pack v5: the catalog holds substances
// and stocks, the state holds pieces, hands and patch matter, all empty
// under brain v0, which picks nothing up); before matter it was
// 37d5b16b345f906cb9297573ec96d22fc3d42b74d348fef5b8a6e54cec2dba24.
//
// Changed on purpose by striking stone (#36: rules v10, actions v8): the
// substances table gained Young's modulus and toughness for obsidian,
// quartz, jasper, chalcedony, basalts and rhyolite and a density for
// silcrete, and the catalog is part of the hash. Brain v0 never strikes.
// The value before was
// 15fe45a537e164ac9051bd5e33b095e1d4950bb12976185e868b8b8d10740071.
// (rules v10 after merging main: the value of this branch before was
// e8e07320503dc19ba036e272c206925b0f17e0948f1327920157f36b797bb738.)
//
// Changed on purpose by cutting and breaking (#36: rules v11, actions v9,
// format 9): pieces keep a groove depth, and acacia wood gained its
// modulus of rupture and Young's modulus (Acacia nilotica, Mahmood et al.
// 2016) in the hashed catalog. Brain v0 never cuts or breaks. The value
// before was
// 9355f482ef896cdb5355cade9669ff9457396e874fa8d78e135b42f9fce68a80.
//
// Changed on purpose by building sites (#36: rules v12, actions v10,
// thermo v5, format 10): the versions are part of the hashed world, and
// patch matter keeps placed pieces. Nothing is placed under brain v0, and
// felt temperature without a site is computed as before. The value before
// was 1670abececfe39efba7a7dac953fa4e0f48ac64e15f1f98ce1ed24f14d48518b.
//
// Changed on purpose by watching and practice (#36: rules v13, actions
// v11, format 11): the versions are part of the hashed world, and the
// state keeps handling acts and blows struck (both empty under brain v0).
// The value before was
// 5a9a2498cb39066b847350576a8ed173813d9cc157150ab929e5e36545d9871e.
//
// Changed on purpose by digging (#36: rules v14, actions v12, format 12):
// the versions are part of the hashed world, and plant foods say whether
// they are dug. With `food.dig_bare_permille` at its default of 1000 the
// gathering is as before. The value before was
// 1ee225e5152827fb51d68e940bedddbbcfb965fe2977b2f45fdeb1c783ee0226.
//
// Changed on purpose by animals (#35: rules v15, format 13): the versions
// are part of the hashed world, and the config has a place for the table
// of animals (none in this world, which runs as before). The value before
// was 9e4a0334274086e5b984bb1c0216ffac7b3f250790ac0a11af8ca1ac9f9593c0.
const GOLDEN_DAY_ONE: &str = "88f5b4b589cbd1bbdcbfebc2a5d829335fc4f18abd3b017fa0d1917e9e11b0ab";

/// Runs `rt` to `tick`, keeping what it decided and why at every tick.
fn run_keeping_causes(
    rt: &mut Runtime<BrainV0>,
    tick: Tick,
    kept: &mut Vec<(Tick, EntityId, genesis_core::Action, genesis_brain::Cause)>,
) {
    rt.run(Pace::Max, Some(tick), &AtomicBool::new(false), |rt, _| {
        let t = rt.world().tick() - 1;
        assert_eq!(rt.last_causes().len(), rt.last_decisions().len());
        for (d, c) in rt.last_decisions().iter().zip(rt.last_causes()) {
            kept.push((t, d.agent, d.action, *c));
        }
    })
    .unwrap();
}

fn recorded(rows: &[genesis_runtime::Recorded]) -> Vec<(Tick, EntityId, genesis_core::Action, genesis_brain::Cause)> {
    rows.iter().map(|r| (r.tick, r.agent, r.action, r.cause.expect("a cause"))).collect()
}

#[test]
fn the_decision_log_gives_back_every_cause_after_a_restart_and_a_replay() {
    use genesis_runtime::read_decisions;
    let dir = tempfile::tempdir().unwrap();
    let mut kept = Vec::new();
    let mut rt = create(dir.path());
    run_keeping_causes(&mut rt, TICKS_PER_DAY + 95, &mut kept);
    rt.close().unwrap();
    // Opened again: the brain's memory comes from the snapshot, the first
    // tick written gives every cause in full, mid-hour.
    let (mut rt, report) = Runtime::open(dir.path(), brain(), opts()).unwrap();
    assert_eq!(report.brain_divergences, 0);
    run_keeping_causes(&mut rt, 2 * TICKS_PER_DAY + 30, &mut kept);
    let marks = rt.day_marks().to_vec();
    assert_eq!(marks.iter().map(|m| m.0).collect::<Vec<_>>(), vec![0, TICKS_PER_DAY, 2 * TICKS_PER_DAY]);
    rt.close().unwrap();
    let end = 2 * TICKS_PER_DAY + 29;

    // Everything, from the start of the log.
    let all = read_decisions(dir.path(), 0, end, None, &[]).unwrap();
    assert_eq!(recorded(&all), kept);
    // A window starting mid-hour and crossing the restart, read from a
    // day mark, and the same for one agent.
    let (from, to) = (TICKS_PER_DAY + 77, TICKS_PER_DAY + 130);
    let want: Vec<_> = kept.iter().filter(|k| (from..=to).contains(&k.0)).copied().collect();
    assert_eq!(recorded(&read_decisions(dir.path(), from, to, None, &marks).unwrap()), want);
    let one = EntityId(3);
    let want_one: Vec<_> = want.iter().filter(|k| k.1 == one).copied().collect();
    assert_eq!(want_one.len() as u64, to - from + 1);
    assert_eq!(recorded(&read_decisions(dir.path(), from, to, Some(one), &marks).unwrap()), want_one);
    // Most ticks repeat the cause of the tick before: the log keeps those
    // short, and the causes take less room than the decisions themselves
    // (measured: 76 kB for 111 kB over three days of this world).
    let mut reader = genesis_log::FrameReader::open(&dir.path().join("input.wal"), WAL_MAGIC).unwrap();
    reader.next_frame().unwrap();
    let (mut inputs_bytes, mut why_bytes) = (0, 0);
    while let Some(frame) = reader.next_frame().unwrap() {
        let WalRecord::Explained(inputs, why) = postcard::from_bytes(&frame).unwrap() else { panic!() };
        inputs_bytes += postcard::to_allocvec(&inputs).unwrap().len();
        why_bytes += postcard::to_allocvec(&why).unwrap().len();
    }
    assert!(why_bytes < inputs_bytes, "causes {why_bytes} bytes, inputs {inputs_bytes} bytes");

    // A full replay of the history checks every record and gives the
    // same causes back.
    assert!(verify(dir.path()).unwrap().ok());
    let (rt, _) = Runtime::open(dir.path(), brain(), opts()).unwrap();
    rt.close().unwrap();
    assert_eq!(recorded(&read_decisions(dir.path(), 0, end, None, &[]).unwrap()), kept);
}

#[test]
fn a_world_of_format_12_is_refused_with_a_clear_message() {
    // Format 13 (animals) added a field to the config and to the state: a
    // world written by rules v14 in format 12 cannot be read, and is told
    // so.
    #[derive(serde::Serialize)]
    struct HeaderStart {
        format_version: u32,
        rules_version: u32,
        rest: Vec<u8>,
    }
    #[derive(serde::Serialize)]
    enum Record {
        Header(HeaderStart),
    }
    let dir = tempfile::tempdir().unwrap();
    let header = Record::Header(HeaderStart { format_version: 12, rules_version: 14, rest: vec![1, 2, 3] });
    let mut bytes = WAL_MAGIC.to_vec();
    bytes.extend(genesis_log::frame::encode(&postcard::to_allocvec(&header).unwrap()));
    fs::write(dir.path().join("input.wal"), bytes).unwrap();
    let err = Runtime::open(dir.path(), brain(), opts()).err().unwrap();
    assert!(matches!(err, RuntimeError::OldRules { found: 14, expected: 15 }), "{err}");
}
