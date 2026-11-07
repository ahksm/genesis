//! End-to-end checks of the shell: determinism, resume, crash recovery,
//! tamper detection.

use genesis_brain::v0::BrainV0;
use genesis_core::{EventKind, StateHash, TICKS_PER_DAY, Tick, WorldCommand, WorldConfig};
use genesis_log::chain::hex;
use genesis_runtime::records::{CHAIN_MAGIC, HASHES_MAGIC, WAL_MAGIC, WalRecord};
use genesis_runtime::{Durability, Options, Pace, Problem, Runtime, RuntimeError, inspect, read_events, verify};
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

fn run_to(rt: &mut Runtime<BrainV0>, tick: Tick) {
    rt.run(Pace::Max, Some(tick), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert_eq!(rt.world().tick(), tick);
}

/// Hash of a world that ran `ticks` ticks without interruption.
fn uninterrupted(ticks: Tick) -> StateHash {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = Runtime::create(dir.path(), WorldConfig::mvp(SEED), brain(), opts()).unwrap();
    run_to(&mut rt, ticks);
    let h = rt.world().state_hash();
    rt.close().unwrap();
    h
}

#[test]
fn a_run_verifies() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = Runtime::create(dir.path(), WorldConfig::mvp(SEED), brain(), opts()).unwrap();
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
    assert_eq!(report.final_hash, hash);
    assert!(report.ahead.is_empty());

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
        let mut rt = Runtime::create(dir.path(), WorldConfig::mvp(SEED), brain(), opts()).unwrap();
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
        rt.close().unwrap();
        assert!(verify(dir.path()).unwrap().ok());
    }
}

#[test]
fn power_cut_with_torn_record_recovers() {
    let target = 3000;
    let expected = uninterrupted(target);
    let dir = tempfile::tempdir().unwrap();
    let mut rt = Runtime::create(dir.path(), WorldConfig::mvp(SEED), brain(), opts()).unwrap();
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
    let mut rt = Runtime::create(dir.path(), WorldConfig::mvp(SEED), brain(), opts()).unwrap();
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
        let WalRecord::Tick(mut inputs) = postcard::from_bytes(&frame).unwrap() else { panic!() };
        assert_eq!(inputs.tick, 100);
        let d = &mut inputs.decisions[0];
        d.action = if d.action == genesis_core::Action::Sleep {
            genesis_core::Action::Idle
        } else {
            genesis_core::Action::Sleep
        };
        postcard::to_allocvec(&WalRecord::Tick(inputs)).unwrap()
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
    let _rt = Runtime::create(dir.path(), WorldConfig::mvp(SEED), brain(), opts()).unwrap();
    assert!(matches!(Runtime::open(dir.path(), brain(), opts()), Err(RuntimeError::Locked(_))));
    assert!(matches!(
        Runtime::create(dir.path(), WorldConfig::mvp(SEED), brain(), opts()),
        Err(RuntimeError::AlreadyExists(_)) | Err(RuntimeError::Locked(_))
    ));
}

#[test]
fn operator_commands_are_logged_and_replayed() {
    let dir = tempfile::tempdir().unwrap();
    let mut rt = Runtime::create(dir.path(), WorldConfig::mvp(SEED), brain(), opts()).unwrap();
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

/// The same seed must give the same world on every computer and system.
/// The hash covers the world rules and brain v0. If a change to either
/// alters it on purpose, bump the matching version
/// (`RULES_VERSION` or the brain version) and update the value.
#[test]
fn golden_hash_is_stable_across_machines() {
    let hash = uninterrupted(TICKS_PER_DAY);
    assert_eq!(hex(&hash), GOLDEN_DAY_ONE, "детерминизм нарушен или правила изменились");
}

const GOLDEN_DAY_ONE: &str = "2c004ebc0355dec11761ed6042523684191c0d1179f8e4a5ad9ec7ddf61a66fe";
