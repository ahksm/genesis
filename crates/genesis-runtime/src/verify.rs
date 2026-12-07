//! Checking a world's history, and reading a world without running it.
//!
//! Verification needs no brain: it replays the input log from the very
//! beginning and compares every recorded state hash, chain link, event
//! batch and snapshot with what the replay produces. It stops at the
//! first difference and names the tick.

use crate::ground::Ground;
use crate::passport::{self, Passport, PassportError};
use crate::records::*;
use crate::runtime::{load_snapshot, newest_snapshot, read_header, scan_wal};
use crate::{Result, RunDir, RuntimeError, decode};
use genesis_core::time::{is_segment_end, segment_of};
use genesis_core::{DayStats, Event, RuleNumbers, StateHash, TICKS_PER_HOUR, Tick, World};
use genesis_log::chain::genesis_link;
use genesis_log::{ChainLink, FrameReader, ReadOutcome, SegmentHasher};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Month names in the genitive case, as in a date: «5 апреля».
const MONTHS: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The replayed state after this tick differs from the recorded one.
    StateHash { tick: Tick },
    /// The chain link of this segment does not match the replay.
    ChainMismatch { segment: u64 },
    /// The chain link was edited: its own fields do not add up.
    ChainForged { segment: u64 },
    /// The stored events of this segment differ from the replay.
    Events { segment: u64 },
    /// The stored daily statistics of this calendar day differ from the replay.
    Stats { day: u64 },
    /// A snapshot is unreadable or disagrees with the replay.
    Snapshot { tick: Tick, detail: String },
    /// The input log itself is inconsistent at this tick.
    Input { tick: Tick, detail: String },
    /// `manifest.json` or `profile.json` is missing or differs from the
    /// hashes recorded at creation.
    Passport(PassportError),
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::StateHash { tick } => write!(f, "состояние после такта {tick} не совпало с записанным"),
            Problem::ChainMismatch { segment } => write!(f, "звено цепочки часа {segment} не совпало с повтором"),
            Problem::ChainForged { segment } => write!(f, "звено цепочки часа {segment} изменено вручную"),
            Problem::Events { segment } => write!(f, "события часа {segment} не совпали с повтором"),
            Problem::Stats { day } => {
                let t = genesis_core::SimTime::from_calendar_day(*day);
                let month = MONTHS[usize::from(t.month.clamp(1, 12) - 1)];
                write!(f, "сводка за {} {month}, {}-й год, не совпала с повтором", t.day, t.year)
            }
            Problem::Snapshot { tick, detail } => write!(f, "снимок на такте {tick}: {detail}"),
            Problem::Input { tick, detail } => write!(f, "журнал ввода на такте {tick}: {detail}"),
            Problem::Passport(e) => write!(f, "паспорт мира или профиль изменены после создания: {e}"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct VerifyReport {
    /// Ticks replayed from the input log.
    pub ticks: u64,
    pub hashes_checked: u64,
    pub segments_checked: u64,
    pub event_batches_checked: u64,
    pub stats_checked: u64,
    pub snapshots_checked: u32,
    /// Tiles of the ground pack read and checked (0 for procedural ground).
    pub pack_tiles_checked: usize,
    /// Bytes of an unfinished last record (normal after a power cut).
    pub torn_bytes: u64,
    /// Logs that hold entries beyond the input log; the next run trims them.
    pub ahead: Vec<&'static str>,
    pub last_link: Option<ChainLink>,
    pub final_hash: StateHash,
    pub problem: Option<Problem>,
}

impl VerifyReport {
    pub fn ok(&self) -> bool {
        self.problem.is_none()
    }
}

fn open_optional(path: &Path, magic: &[u8; 8]) -> Result<Option<FrameReader>> {
    if path.exists() { Ok(Some(FrameReader::open(path, magic)?)) } else { Ok(None) }
}

fn next<T: serde::de::DeserializeOwned>(reader: &mut Option<FrameReader>, what: &'static str) -> Result<Option<T>> {
    match reader.as_mut() {
        Some(r) => match r.next_frame()? {
            Some(bytes) => Ok(Some(decode(what, &bytes)?)),
            None => Ok(None),
        },
        None => Ok(None),
    }
}

/// Replays the whole history and checks every recorded hash, then the
/// passport and the profile.
pub fn verify(root: &Path) -> Result<VerifyReport> {
    verify_with(root, None)
}

/// [`verify`] of a world on a ground pack that lies in `pack` (without it:
/// where `ground.json` says). The pack must be the one the world was made
/// on: its hash is in the config, and every tile is checked against it.
pub fn verify_with(root: &Path, pack: Option<&Path>) -> Result<VerifyReport> {
    let dir = RunDir::new(root);
    if !dir.wal().exists() {
        return Err(RuntimeError::NotFound(root.to_path_buf()));
    }
    let mut wal = FrameReader::open(&dir.wal(), WAL_MAGIC)?;
    let (header, header_bytes) = read_header(&mut wal)?;
    let ground = Ground::resolve(&dir, &header.config, pack)?;
    // Every tile, not only those the history reads: a broken one would
    // stop the world the day it is needed.
    let pack_tiles = ground.check_tiles(&header.config)?;
    // The registry numbers are in the passport: without a trusted one the
    // replay runs with the defaults, and the passport is the problem.
    let passport = passport::load(&dir, &header);
    let numbers = rule_numbers(&header, passport.as_ref().ok())?;
    let (world, genesis_events) = ground.genesis(&header.config)?;
    let mut world = world.with_numbers(numbers);
    let mut prev = genesis_link(&header_bytes);
    let mut segment = SegmentHasher::new(0);
    let mut segment_events: Vec<Event> = genesis_events;
    let mut hashes = open_optional(&dir.hashes(), HASHES_MAGIC)?;
    let mut chain = open_optional(&dir.chain(), CHAIN_MAGIC)?;
    let mut events = open_optional(&dir.events(), EVENTS_MAGIC)?;
    let mut stats = open_optional(&dir.stats(), STATS_MAGIC)?;
    let snapshots = dir.list_snapshots();
    let snapshot_ticks: BTreeSet<Tick> = snapshots.iter().map(|(t, _)| *t).collect();
    let mut hash_at: BTreeMap<Tick, StateHash> = BTreeMap::new();
    if snapshot_ticks.contains(&0) {
        hash_at.insert(0, world.state_hash());
    }
    let mut report = VerifyReport { pack_tiles_checked: pack_tiles, ..VerifyReport::default() };

    while let Some(bytes) = wal.next_frame()? {
        let tick = world.tick();
        let Some(inputs) = decode::<WalRecord>("журнал ввода", &bytes)?.into_inputs() else {
            report.problem = Some(Problem::Input { tick, detail: "второй заголовок".into() });
            break;
        };
        if inputs.tick != tick {
            report.problem =
                Some(Problem::Input { tick, detail: format!("запись для такта {}", inputs.tick) });
            break;
        }
        segment.add_record(&bytes);
        let step_events = match world.step(&inputs) {
            Ok(e) => e,
            Err(e) => {
                report.problem = Some(Problem::Input { tick, detail: e.to_string() });
                break;
            }
        };
        let hash = world.state_hash();
        report.ticks += 1;
        if snapshot_ticks.contains(&world.tick()) {
            hash_at.insert(world.tick(), hash);
        }
        if let Some(stored) = next::<TickHash>(&mut hashes, "state_hashes.log")? {
            if stored.tick != tick || stored.hash != hash {
                report.problem = Some(Problem::StateHash { tick });
                break;
            }
            report.hashes_checked += 1;
        }
        segment_events.extend(step_events);

        if world.calendar().is_day_end(tick)
            && let Some(stored) = next::<DayStats>(&mut stats, "stats.log")?
        {
            let day = world.day_stats();
            if stored != day {
                report.problem = Some(Problem::Stats { day: day.day });
                break;
            }
            report.stats_checked += 1;
        }

        if is_segment_end(tick) {
            let seg = segment_of(tick);
            let link = ChainLink::new(prev, seg, seg * TICKS_PER_HOUR, tick, segment.records(), segment.finish(), hash);
            if let Some(stored) = next::<ChainLink>(&mut chain, "chain.log")? {
                if !stored.is_consistent() {
                    report.problem = Some(Problem::ChainForged { segment: seg });
                    break;
                }
                if stored != link {
                    report.problem = Some(Problem::ChainMismatch { segment: seg });
                    break;
                }
                report.segments_checked += 1;
            }
            if let Some(stored) = next::<EventBatch>(&mut events, "events.log")? {
                if stored.segment != seg || stored.events != segment_events {
                    report.problem = Some(Problem::Events { segment: seg });
                    break;
                }
                report.event_batches_checked += 1;
            }
            segment_events.clear();
            prev = link.link;
            report.last_link = Some(link);
            segment = SegmentHasher::new(seg + 1);
        }
    }
    if let Some(ReadOutcome::TornTail { bytes, .. }) = wal.outcome() {
        report.torn_bytes = bytes;
    }
    report.final_hash = world.state_hash();
    if let Err(e) = &passport
        && report.problem.is_some()
    {
        // A replay without the passport's numbers cannot be trusted.
        report.problem = Some(Problem::Passport(e.clone()));
    }
    if report.problem.is_some() {
        return Ok(report);
    }

    let logs = [
        ("state_hashes.log", &mut hashes),
        ("chain.log", &mut chain),
        ("events.log", &mut events),
        ("stats.log", &mut stats),
    ];
    for (name, reader) in logs {
        if let Some(r) = reader.as_mut()
            && r.next_frame()?.is_some()
        {
            report.ahead.push(name);
        }
    }
    for (tick, path) in snapshots {
        match load_snapshot(&path, &header.config, &ground, &numbers) {
            Ok((snap, _)) => match hash_at.get(&tick) {
                Some(h) if *h == snap.state_hash => report.snapshots_checked += 1,
                Some(_) => {
                    report.problem = Some(Problem::Snapshot {
                        tick, detail: "состояние не совпало с повтором".into()
                    });
                    break;
                }
                None => {} // beyond the input log; the next run ignores it
            },
            Err(e) => {
                report.problem = Some(Problem::Snapshot { tick, detail: e.to_string() });
                break;
            }
        }
    }
    if report.problem.is_none()
        && let Err(e) = passport
    {
        report.problem = Some(Problem::Passport(e));
    }
    Ok(report)
}

/// The core registry numbers of a world: from its passport, or the
/// defaults when the passport cannot be trusted.
fn rule_numbers(header: &RunHeader, passport: Option<&Passport>) -> Result<RuleNumbers> {
    let overrides = passport.map(|p| p.manifest.number_overrides()).unwrap_or_default();
    crate::numbers::world_numbers(&header.config, &overrides).map_err(RuntimeError::Numbers)
}

/// A world read from disk without running it or taking its lock.
pub struct Inspection {
    pub header: RunHeader,
    /// The passport and the profile, or why they cannot be trusted.
    pub passport: std::result::Result<Passport, PassportError>,
    pub world: World,
    /// Ticks in the input log.
    pub ticks_logged: u64,
    pub snapshot_used: Option<Tick>,
    pub last_link: Option<ChainLink>,
    pub snapshots: usize,
    /// Snapshots that could not be used: tick and reason.
    pub unreadable: Vec<(Tick, String)>,
}

/// Loads the newest state: the newest snapshot plus the log after it.
pub fn inspect(root: &Path) -> Result<Inspection> {
    inspect_with(root, None)
}

/// [`inspect`] of a world on a ground pack that lies in `pack`.
pub fn inspect_with(root: &Path, pack: Option<&Path>) -> Result<Inspection> {
    let dir = RunDir::new(root);
    if !dir.wal().exists() {
        return Err(RuntimeError::NotFound(root.to_path_buf()));
    }
    // One pass over the log; the records after the snapshot are then
    // replayed straight from the file, never held in memory together.
    let snapshots = dir.list_snapshots();
    let snapshot_ticks: Vec<Tick> = snapshots.iter().map(|(tick, _)| *tick).collect();
    let scan = scan_wal(&dir, &snapshot_ticks)?;
    let (header, end) = (scan.header, scan.end_tick);
    let ground = Ground::resolve(&dir, &header.config, pack)?;
    let passport = passport::load(&dir, &header);
    let numbers = rule_numbers(&header, passport.as_ref().ok())?;
    let (start, unreadable) = newest_snapshot(&dir, &header.config, &ground, &numbers, end);
    let snapshot_used = start.as_ref().map(|(snap, _)| snap.tick);
    let mut world = match start {
        Some((_, world)) => world,
        None => ground.genesis(&header.config)?.0.with_numbers(numbers),
    };
    let mut wal = match scan.marks.get(&world.tick()) {
        Some(offset) if world.tick() > 0 => FrameReader::open_at(&dir.wal(), WAL_MAGIC, *offset)?,
        _ => {
            let mut wal = FrameReader::open(&dir.wal(), WAL_MAGIC)?;
            read_header(&mut wal)?;
            wal
        }
    };
    let mut bytes = Vec::new();
    while world.tick() < end && wal.next_into(&mut bytes)? {
        if let Some(inputs) = decode::<WalRecord>("журнал ввода", &bytes)?.into_inputs()
            && inputs.tick == world.tick()
        {
            world.step(&inputs)?;
        }
    }
    let mut last_link = None;
    let mut chain = open_optional(&dir.chain(), CHAIN_MAGIC)?;
    while let Some(link) = next::<ChainLink>(&mut chain, "chain.log")? {
        if link.last_tick < end {
            last_link = Some(link);
        }
    }
    Ok(Inspection {
        header,
        passport,
        world,
        ticks_logged: end,
        snapshot_used,
        last_link,
        snapshots: snapshots.len(),
        unreadable,
    })
}

/// Stored events with importance at least `min_importance`, oldest first.
pub fn read_events(root: &Path, min_importance: u8) -> Result<Vec<Event>> {
    let dir = RunDir::new(root);
    let mut reader = open_optional(&dir.events(), EVENTS_MAGIC)?;
    let mut out = Vec::new();
    while let Some(batch) = next::<EventBatch>(&mut reader, "events.log")? {
        out.extend(batch.events.into_iter().filter(|e| e.kind.importance() >= min_importance));
    }
    Ok(out)
}

/// Stored daily statistics, oldest first.
pub fn read_stats(root: &Path) -> Result<Vec<DayStats>> {
    let dir = RunDir::new(root);
    let mut reader = open_optional(&dir.stats(), STATS_MAGIC)?;
    let mut out = Vec::new();
    while let Some(day) = next::<DayStats>(&mut reader, "stats.log")? {
        out.push(day);
    }
    Ok(out)
}
