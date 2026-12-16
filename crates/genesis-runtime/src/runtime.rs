//! Running a world: create, resume after a shutdown, step, pace, stop.

use crate::derived::Derived;
use crate::numbers;
use crate::passport::{self, CORE_VERSION, Manifest, Passport};
use crate::records::*;
use crate::{Result, RuntimeError, decode, encode};
use genesis_access::Profile;
use genesis_brain::{Brain, Cause};
use genesis_core::numbers::{Override, RuleNumbers, apply_world};
use genesis_core::time::{is_segment_end, segment_of};
use genesis_core::{
    Calendar, CommandEnvelope, DayStats, Decision, Event, RULES_VERSION, TICKS_PER_DAY, TICKS_PER_HOUR, Tick,
    TickInputs, World, WorldCommand, WorldConfig,
};
use genesis_log::chain::genesis_link;
use genesis_log::{ChainLink, FrameReader, FrameWriter, Hash, ReadOutcome, SegmentHasher, atomic};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::RunDir;
use crate::ground::Ground;

/// When logs are forced to disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Durability {
    /// The input of every tick is on disk before the tick is applied.
    Tick,
    /// Logs reach the disk at the end of every simulated hour. After a
    /// power cut the world resumes from the last closed hour.
    Hour,
    /// Logs reach the disk once a simulated day. For fast headless runs.
    Day,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub durability: Durability,
    /// Ticks between snapshots; a whole number of hours.
    pub snapshot_every: Tick,
    /// How many snapshots to keep.
    pub keep_snapshots: usize,
    /// Folder of the ground pack of a world on a pack; without it, the
    /// folder recorded beside the world (`ground.json`).
    pub pack: Option<PathBuf>,
    /// A new world on an Earth pack gets the pack's animals
    /// (`docs/design/animals-v1.md`).
    pub animals: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            durability: Durability::Tick,
            snapshot_every: TICKS_PER_DAY,
            keep_snapshots: 7,
            pack: None,
            animals: false,
        }
    }
}

/// How fast to run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pace {
    /// As fast as the computer can.
    Max,
    /// Simulated time per real time: 1 is real time, 365 is a year a day.
    Speed(f64),
}

/// Keeps ticks on schedule for a [`Pace`].
pub struct Pacer {
    pace: Pace,
    deadline: Instant,
}

impl Pacer {
    pub fn new(pace: Pace) -> Self {
        Self { pace, deadline: Instant::now() }
    }

    pub fn pace(&self) -> Pace {
        self.pace
    }

    /// Changes the pace; the next tick is timed from now.
    pub fn set_pace(&mut self, pace: Pace) {
        self.pace = pace;
        self.reset();
    }

    /// Forgets the schedule, for example after a pause.
    pub fn reset(&mut self) {
        self.deadline = Instant::now();
    }

    fn period(&self) -> Option<Duration> {
        match self.pace {
            Pace::Speed(s) if s.is_finite() && s > 0.0 => Some(Duration::from_secs_f64(60.0 / s)),
            _ => None,
        }
    }

    /// Waits until the next tick is due. Returns `false`, without
    /// consuming the slot, as soon as `interrupt` returns true; it is
    /// checked every 50 ms.
    pub fn wait(&mut self, interrupt: impl Fn() -> bool) -> bool {
        let Some(period) = self.period() else { return !interrupt() };
        let target = self.deadline + period;
        loop {
            if interrupt() {
                return false;
            }
            let now = Instant::now();
            if now >= target {
                // Far behind: do not try to catch up in a burst.
                self.deadline = if now - target > Duration::from_secs(1) { now } else { target };
                return true;
            }
            std::thread::sleep((target - now).min(Duration::from_millis(50)));
        }
    }
}

/// What a resume found and did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecoveryReport {
    /// Tick of the snapshot the world was loaded from, if any.
    pub snapshot: Option<Tick>,
    /// Ticks replayed from the input log after the snapshot.
    pub replayed: u64,
    /// Bytes of an unfinished last record that were cut off.
    pub torn_bytes: u64,
    /// Derived entries dropped because the input log ended earlier.
    pub dropped_entries: u64,
    /// Snapshots that could not be used.
    pub bad_snapshots: u32,
    /// Each of them: its tick and why it could not be read.
    pub unreadable: Vec<(Tick, String)>,
    /// Ticks where the brain, replayed, decided differently than logged.
    pub brain_divergences: u64,
    /// True when the brain's memory came from a snapshot.
    pub brain_restored: bool,
}

#[derive(Clone, Debug, Default)]
pub struct RunStats {
    pub ticks: u64,
    pub elapsed: Duration,
}

impl RunStats {
    /// Achieved simulated minutes per real minute.
    pub fn speed(&self) -> f64 {
        let secs = self.elapsed.as_secs_f64();
        if secs > 0.0 { self.ticks as f64 * 60.0 / secs } else { 0.0 }
    }
}

pub struct Runtime<B: Brain> {
    dir: RunDir,
    _lock: File,
    header: RunHeader,
    passport: Passport,
    world: World,
    brain: B,
    wal: FrameWriter,
    hashes: Derived<TickHash>,
    chain: Derived<ChainLink>,
    events: Derived<EventBatch>,
    stats_log: Derived<DayStats>,
    /// Every daily record so far, oldest first.
    stats: Vec<DayStats>,
    segment: SegmentHasher,
    segment_events: Vec<Event>,
    prev_link: Hash,
    last_link: Option<ChainLink>,
    inbox: Vec<WorldCommand>,
    next_command_id: u64,
    opts: Options,
    replaying: bool,
    brain_divergences: u64,
    last_decisions: Vec<Decision>,
    /// The cause of each of `last_decisions`, when the brain tells.
    last_causes: Vec<Cause>,
    last_commands: Vec<CommandEnvelope>,
    /// Where the record of every tick that starts a day begins in the
    /// input log, for readers of the decision log.
    day_marks: Vec<(Tick, u64)>,
    /// Time the last tick spent handing logs and a snapshot to the disk.
    disk_wait: Duration,
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> RuntimeError + '_ {
    move |source| RuntimeError::Io { path: path.to_path_buf(), source }
}

fn lock(dir: &RunDir) -> Result<File> {
    let path = dir.lock();
    let file = fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).map_err(io(&path))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => Err(RuntimeError::Locked(dir.root().to_path_buf())),
        Err(fs::TryLockError::Error(e)) => Err(io(&path)(e)),
    }
}

/// The first fields of a header, the same in every format version.
#[derive(serde::Deserialize)]
struct HeaderStart {
    format_version: u32,
    rules_version: u32,
}

#[derive(serde::Deserialize)]
enum RecordStart {
    Header(HeaderStart),
}

/// Reads and checks the header frame of an input log.
pub(crate) fn read_header(reader: &mut FrameReader) -> Result<(RunHeader, Vec<u8>)> {
    let bytes = reader.next_frame()?.ok_or(RuntimeError::NoHeader)?;
    // The version comes first: older headers have fewer fields.
    let RecordStart::Header(start) = decode("заголовок", &bytes).map_err(|_| RuntimeError::NoHeader)?;
    let found = start.format_version;
    if found > FORMAT_VERSION {
        return Err(RuntimeError::Format { found, expected: FORMAT_VERSION });
    }
    // Old rules first: that is what the owner can act on.
    if start.rules_version < RULES_VERSION {
        return Err(RuntimeError::OldRules { found: start.rules_version, expected: RULES_VERSION });
    }
    if found < MIN_FORMAT_VERSION {
        return Err(RuntimeError::OldFormat { found, expected: MIN_FORMAT_VERSION });
    }
    let WalRecord::Header(header) = decode("заголовок", &bytes)? else { return Err(RuntimeError::NoHeader) };
    let header = *header;
    if header.rules_version != RULES_VERSION {
        return Err(RuntimeError::Rules { found: header.rules_version, expected: RULES_VERSION });
    }
    Ok((header, bytes))
}

/// Reads the header of the world in `root` without opening it.
pub fn read_run_header(root: &Path) -> Result<RunHeader> {
    let dir = RunDir::new(root);
    if !dir.wal().exists() {
        return Err(RuntimeError::NotFound(root.to_path_buf()));
    }
    let mut reader = FrameReader::open(&dir.wal(), WAL_MAGIC)?;
    Ok(read_header(&mut reader)?.0)
}

/// Reads a snapshot file and checks it against the world config.
pub(crate) fn load_snapshot(
    path: &Path,
    config: &WorldConfig,
    ground: &Ground,
    numbers: &RuleNumbers,
) -> Result<(Snapshot, World)> {
    let mut reader = FrameReader::open(path, SNAPSHOT_MAGIC)?;
    let bytes = reader
        .next_frame()?
        .ok_or(RuntimeError::Decode { what: "снимок", detail: "пустой файл".into() })?;
    let snap: Snapshot = decode("снимок", &bytes)?;
    if !(MIN_FORMAT_VERSION..=FORMAT_VERSION).contains(&snap.format_version) {
        return Err(RuntimeError::Format { found: snap.format_version, expected: FORMAT_VERSION });
    }
    let world = ground.from_state(config, snap.world.clone())?.with_numbers(*numbers);
    if world.tick() != snap.tick || world.state_hash() != snap.state_hash || !snap.tick.is_multiple_of(TICKS_PER_HOUR) {
        return Err(RuntimeError::Decode {
            what: "снимок", detail: "хеш состояния не совпадает".into()
        });
    }
    Ok((snap, world))
}

/// What one pass over the input log found.
pub(crate) struct WalScan {
    pub header: RunHeader,
    pub header_bytes: Vec<u8>,
    /// The first tick not in the log.
    pub end_tick: Tick,
    /// Where the valid records end (a torn tail begins).
    pub valid_len: u64,
    pub torn_bytes: u64,
    /// One more than the largest command id in the log.
    pub next_command_id: u64,
    /// Where the record of each tick asked for begins (for the last tick
    /// plus one: where the log ends).
    pub marks: std::collections::BTreeMap<Tick, u64>,
    /// Where the record of every tick that starts a day (a multiple of
    /// [`TICKS_PER_DAY`]) begins.
    pub day_marks: Vec<(Tick, u64)>,
}

/// Reads the input log once: checks that the ticks follow each other and
/// notes where the records of the ticks in `mark` begin, so that a replay
/// from a snapshot starts there instead of reading the history before it
/// a second time.
pub(crate) fn scan_wal(dir: &RunDir, mark: &[Tick]) -> Result<WalScan> {
    let mut reader = FrameReader::open(&dir.wal(), WAL_MAGIC)?;
    let (header, header_bytes) = read_header(&mut reader)?;
    let wanted: std::collections::BTreeSet<Tick> = mark.iter().copied().collect();
    let mut marks = std::collections::BTreeMap::new();
    let mut end_tick: Tick = 0;
    let mut next_command_id = 1;
    let mut day_marks = Vec::new();
    let mut bytes = Vec::new();
    loop {
        if wanted.contains(&end_tick) {
            marks.insert(end_tick, reader.offset());
        }
        let at = reader.offset();
        if !reader.next_into(&mut bytes)? {
            break;
        }
        let Some(inputs) = decode::<WalRecord>("журнал ввода", &bytes)?.into_inputs() else {
            return Err(RuntimeError::NoHeader);
        };
        if end_tick.is_multiple_of(TICKS_PER_DAY) {
            day_marks.push((end_tick, at));
        }
        if inputs.tick != end_tick {
            return Err(RuntimeError::Gap { expected: end_tick, found: inputs.tick });
        }
        for c in &inputs.commands {
            next_command_id = next_command_id.max(c.id + 1);
        }
        end_tick += 1;
    }
    let valid_len = reader.offset();
    let torn_bytes = match reader.outcome() {
        Some(ReadOutcome::TornTail { bytes, .. }) => bytes,
        _ => 0,
    };
    Ok(WalScan { header, header_bytes, end_tick, valid_len, torn_bytes, next_command_id, marks, day_marks })
}

/// Snapshots that could not be used: tick and reason.
pub(crate) type Unreadable = Vec<(Tick, String)>;

/// The newest usable snapshot not beyond `end_tick`, and every snapshot
/// that was tried before it and could not be read (tick and reason).
pub(crate) fn newest_snapshot(
    dir: &RunDir,
    config: &WorldConfig,
    ground: &Ground,
    numbers: &RuleNumbers,
    end_tick: Tick,
) -> (Option<(Snapshot, World)>, Unreadable) {
    let mut unreadable = Vec::new();
    for (tick, path) in dir.list_snapshots().into_iter().rev() {
        if tick > end_tick {
            continue;
        }
        match load_snapshot(&path, config, ground, numbers) {
            Ok(loaded) => return (Some(loaded), unreadable),
            Err(e) => unreadable.push((tick, e.to_string())),
        }
    }
    (None, unreadable)
}

impl<B: Brain> Runtime<B> {
    /// Creates a new world in an empty (or missing) folder. `name` goes
    /// into the passport; the profile says what the world may use.
    pub fn create(
        root: &Path,
        name: &str,
        config: WorldConfig,
        profile: Profile,
        brain: B,
        opts: Options,
    ) -> Result<Self> {
        Self::create_with_numbers(root, name, config, &[], profile, brain, opts)
    }

    /// Creates a new world whose registry numbers differ from the
    /// defaults by `overrides` (core and brain numbers together). Unknown
    /// names and values out of range are refused before anything is
    /// written. The overrides go to the passport as a separate record;
    /// those of body rules are written into the config as well.
    pub fn create_with_numbers(
        root: &Path,
        name: &str,
        config: WorldConfig,
        overrides: &[Override],
        profile: Profile,
        brain: B,
        opts: Options,
    ) -> Result<Self> {
        Self::create_in_format(root, name, config, overrides, profile, brain, opts, FORMAT_VERSION)
    }

    /// [`Runtime::create_with_numbers`] writing an older file format that
    /// this version still opens (for tests of old worlds).
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn create_in_format(
        root: &Path,
        name: &str,
        mut config: WorldConfig,
        overrides: &[Override],
        profile: Profile,
        mut brain: B,
        opts: Options,
        format_version: u32,
    ) -> Result<Self> {
        assert!((MIN_FORMAT_VERSION..=FORMAT_VERSION).contains(&format_version));
        let (world_set, brain_set) = numbers::split(brain.number_defs(), overrides).map_err(RuntimeError::Numbers)?;
        let rule_numbers = apply_world(&world_set, &mut config).map_err(RuntimeError::Numbers)?;
        brain.set_numbers(&brain_set)?;
        let record = numbers::passport_record(brain.number_defs(), &[world_set, brain_set].concat());
        profile.validate(CORE_VERSION).map_err(RuntimeError::Profile)?;
        let dir = RunDir::new(root);
        fs::create_dir_all(dir.snapshots()).map_err(io(root))?;
        if dir.wal().exists() {
            return Err(RuntimeError::AlreadyExists(root.to_path_buf()));
        }
        let lock = lock(&dir)?;
        // Without an input log there is no world: leftovers of an
        // interrupted creation are removed.
        for stale in [dir.hashes(), dir.chain(), dir.events(), dir.stats()] {
            if stale.exists() {
                fs::remove_file(&stale).map_err(io(&stale))?;
            }
        }
        for (_, snap) in dir.list_snapshots() {
            fs::remove_file(&snap).map_err(io(&snap))?;
        }
        let mut ground = Ground::resolve(&dir, &config, opts.pack.as_deref())?;
        if opts.animals {
            let table = ground.make_animals(&dir, &config)?;
            config.animals = Some(genesis_core::fauna::AnimalsRef { hash: table.hash_hex() });
            ground = ground.with_fauna(std::sync::Arc::new(table));
        }
        let (world, genesis_events) = ground.genesis(&config)?;
        let world = world.with_numbers(rule_numbers);
        ground.remember(&dir)?;
        let mut manifest = Manifest::new(name, &config, &brain.describe(), &profile).with_overrides(record);
        manifest.core.format_version = format_version;
        let header = RunHeader {
            format_version,
            rules_version: RULES_VERSION,
            config,
            brain: brain.describe(),
            created_by: format!("genesis {CORE_VERSION}"),
            manifest_hash: manifest.hash(),
        };
        let header_bytes = encode(&WalRecord::Header(Box::new(header.clone())));
        let passport = Passport { manifest, profile };
        passport::write(&dir, &passport)?;
        let json = serde_json::to_vec_pretty(&header).expect("header serializes");
        atomic::write(&dir.world_json(), &json)?;
        // Derived logs first: a folder with input.wal is a complete world.
        let hashes = Derived::create("state_hashes.log", &dir.hashes(), HASHES_MAGIC)?;
        let chain = Derived::create("chain.log", &dir.chain(), CHAIN_MAGIC)?;
        let events = Derived::create("events.log", &dir.events(), EVENTS_MAGIC)?;
        let stats_log = Derived::create("stats.log", &dir.stats(), STATS_MAGIC)?;
        let mut wal = FrameWriter::create(&dir.wal(), WAL_MAGIC)?;
        wal.append(&header_bytes)?;
        wal.sync()?;
        Ok(Self {
            prev_link: genesis_link(&header_bytes),
            dir,
            _lock: lock,
            header,
            passport,
            world,
            brain,
            wal,
            hashes,
            chain,
            events,
            stats_log,
            stats: Vec::new(),
            segment: SegmentHasher::new(0),
            segment_events: genesis_events,
            last_link: None,
            inbox: Vec::new(),
            next_command_id: 1,
            opts: check(opts),
            replaying: false,
            brain_divergences: 0,
            last_decisions: Vec::new(),
            last_causes: Vec::new(),
            last_commands: Vec::new(),
            day_marks: Vec::new(),
            disk_wait: Duration::ZERO,
        })
    }

    /// Opens an existing world and brings it to the end of its input log.
    pub fn open(root: &Path, mut brain: B, opts: Options) -> Result<(Self, RecoveryReport)> {
        let dir = RunDir::new(root);
        if !dir.wal().exists() {
            return Err(RuntimeError::NotFound(root.to_path_buf()));
        }
        let lock = lock(&dir)?;
        let mut report = RecoveryReport::default();

        // Pass 1: how far does the input log go, and where do the records
        // after each snapshot begin?
        let snapshot_ticks: Vec<Tick> = dir.list_snapshots().into_iter().map(|(tick, _)| tick).collect();
        let WalScan { header, header_bytes, end_tick, valid_len, torn_bytes, next_command_id, marks, day_marks } =
            scan_wal(&dir, &snapshot_ticks)?;
        report.torn_bytes = torn_bytes;
        // The profile decides what may happen in the world: a changed one is not trusted.
        let passport = passport::open(&dir, &header)?;
        // The registry numbers of the world, from its passport.
        let (world_set, brain_set) = numbers::split(brain.number_defs(), &passport.manifest.number_overrides())
            .map_err(RuntimeError::Numbers)?;
        let rule_numbers = numbers::world_numbers(&header.config, &world_set).map_err(RuntimeError::Numbers)?;
        brain.set_numbers(&brain_set)?;

        // The newest usable snapshot not beyond the log.
        let ground = Ground::resolve(&dir, &header.config, opts.pack.as_deref())?;
        ground.remember(&dir)?;
        let (start, unreadable) = newest_snapshot(&dir, &header.config, &ground, &rule_numbers, end_tick);
        report.bad_snapshots = unreadable.len() as u32;
        report.unreadable = unreadable;
        let (world, segment_events, prev_link, from) = match start {
            Some((snap, world)) => {
                report.snapshot = Some(snap.tick);
                if snap.brain.name == brain.describe().name && brain.restore(&snap.brain_checkpoint).is_ok() {
                    report.brain_restored = true;
                }
                (world, Vec::new(), snap.prev_link, snap.tick)
            }
            None => {
                let (world, events) = ground.genesis(&header.config)?;
                (world.with_numbers(rule_numbers), events, genesis_link(&header_bytes), 0)
            }
        };
        let from_segment = segment_of(from);

        let hashes = Derived::open("state_hashes.log", &dir.hashes(), HASHES_MAGIC, from)?;
        let chain = Derived::open("chain.log", &dir.chain(), CHAIN_MAGIC, from_segment)?;
        let events = Derived::open("events.log", &dir.events(), EVENTS_MAGIC, from_segment)?;
        // A daily record is made at the end of a calendar day: the replay
        // makes the records of the snapshot's day and later.
        let from_day = Calendar::new(header.config.start).day(from);
        let (stats_log, stats) = Derived::open_keeping("stats.log", &dir.stats(), STATS_MAGIC, from_day)?;
        let wal = FrameWriter::open_at(&dir.wal(), valid_len)?;

        let mut rt = Self {
            dir,
            _lock: lock,
            header,
            passport,
            world,
            brain,
            wal,
            hashes,
            chain,
            events,
            stats_log,
            stats,
            segment: SegmentHasher::new(from_segment),
            segment_events,
            prev_link,
            last_link: None,
            inbox: Vec::new(),
            next_command_id,
            opts: check(opts),
            replaying: true,
            brain_divergences: 0,
            last_decisions: Vec::new(),
            last_causes: Vec::new(),
            last_commands: Vec::new(),
            day_marks,
            disk_wait: Duration::ZERO,
        };

        // Pass 2: replay the log from the snapshot on. The history before
        // it is not read again.
        let mut reader = match marks.get(&from) {
            Some(offset) if from > 0 => FrameReader::open_at(&rt.dir.wal(), WAL_MAGIC, *offset)?,
            _ => {
                let mut reader = FrameReader::open(&rt.dir.wal(), WAL_MAGIC)?;
                read_header(&mut reader)?;
                reader
            }
        };
        let mut bytes = Vec::new();
        while reader.next_into(&mut bytes)? {
            if reader.offset() > valid_len {
                break;
            }
            let (inputs, why) = match decode::<WalRecord>("журнал ввода", &bytes)? {
                WalRecord::Tick(inputs) => (inputs, None),
                WalRecord::Explained(inputs, why) => (inputs, Some(why)),
                WalRecord::Header(_) => continue,
            };
            if inputs.tick < from {
                continue;
            }
            // Let the brain live through the replayed ticks so its memory
            // matches the world; the logged decisions are what counts.
            let decided = rt.brain.decide_batch(inputs.tick, &rt.world.observations());
            if decided != inputs.decisions {
                rt.brain_divergences += 1;
            }
            rt.apply(&inputs, &bytes)?;
            // The causes as recorded, so the next record written leaves
            // out the same repeats an uninterrupted run would.
            rt.last_causes = match why {
                Some(why) => rt.recorded_causes(&inputs.decisions, &why),
                None => Vec::new(),
            };
            rt.last_decisions = inputs.decisions;
            report.replayed += 1;
        }
        report.dropped_entries = rt.hashes.finish_recovery()?
            + rt.chain.finish_recovery()?
            + rt.events.finish_recovery()?
            + rt.stats_log.finish_recovery()?;
        report.brain_divergences = rt.brain_divergences;
        rt.replaying = false;
        Ok((rt, report))
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn brain(&self) -> &B {
        &self.brain
    }

    pub fn header(&self) -> &RunHeader {
        &self.header
    }

    /// The publication profile of the world, checked at create or open.
    pub fn profile(&self) -> &Profile {
        &self.passport.profile
    }

    /// The world passport (`manifest.json`).
    pub fn manifest(&self) -> &Manifest {
        &self.passport.manifest
    }

    /// Hash of the passport, as in the input log header.
    pub fn manifest_hash(&self) -> &str {
        &self.header.manifest_hash
    }

    pub fn dir(&self) -> &RunDir {
        &self.dir
    }

    /// The newest chain link, once a segment has closed in this session.
    pub fn last_link(&self) -> Option<&ChainLink> {
        self.last_link.as_ref()
    }

    /// Queues an operator command for the next tick.
    pub fn queue_command(&mut self, command: WorldCommand) -> u64 {
        let id = self.next_command_id;
        self.next_command_id += 1;
        self.inbox.push(command);
        id
    }

    /// True while queued commands wait for the next tick; they are lost
    /// unless one more tick runs before [`Runtime::close`].
    pub fn has_queued(&self) -> bool {
        !self.inbox.is_empty()
    }

    /// Changes when logs are forced to disk, for example when the speed
    /// changes during a run.
    pub fn set_durability(&mut self, durability: Durability) {
        self.opts.durability = durability;
    }

    /// Events of the current, unfinished hour: they reach `events.log`
    /// only when the hour closes.
    pub fn unflushed_events(&self) -> &[Event] {
        &self.segment_events
    }

    /// Daily statistics so far, one record per finished calendar day,
    /// oldest first (rebuilt by replay and checked like the other logs).
    pub fn day_stats(&self) -> &[DayStats] {
        &self.stats
    }

    /// Daily records of calendar days `from_day..=to_day` (see
    /// [`DayStats::day`]); days without a record are left out.
    pub fn stats_range(&self, from_day: u64, to_day: u64) -> &[DayStats] {
        let a = self.stats.partition_point(|s| s.day < from_day);
        let b = self.stats.partition_point(|s| s.day <= to_day).max(a);
        &self.stats[a..b]
    }

    /// Runs one tick and returns its events.
    pub fn step(&mut self) -> Result<Vec<Event>> {
        let tick = self.world.tick();
        let (decisions, causes) = self.brain.decide_batch_explained(tick, &self.world.observations());
        let first_id = self.next_command_id - self.inbox.len() as u64;
        let commands = self
            .inbox
            .drain(..)
            .enumerate()
            .map(|(i, command)| CommandEnvelope { id: first_id + i as u64, command })
            .collect();
        let inputs = TickInputs { tick, decisions, commands };
        let causes = if causes.len() == inputs.decisions.len() { causes } else { Vec::new() };
        let record = if self.header.format_version >= EXPLAINED_FORMAT && !causes.is_empty() {
            let why = self.why_record(tick, &inputs.decisions, &causes);
            WalRecord::Explained(inputs, why)
        } else {
            WalRecord::Tick(inputs)
        };
        let bytes = encode(&record);
        let inputs = record.into_inputs().expect("a tick record");
        self.disk_wait = Duration::ZERO;
        if tick.is_multiple_of(TICKS_PER_DAY) {
            self.day_marks.push((tick, self.wal.len()));
        }
        self.wal.append(&bytes)?;
        // An operator command is on disk before it is applied, in any mode.
        if self.opts.durability == Durability::Tick || !inputs.commands.is_empty() {
            let waited = Instant::now();
            self.wal.sync()?;
            self.disk_wait += waited.elapsed();
        }
        let events = self.apply(&inputs, &bytes)?;
        self.last_decisions = inputs.decisions;
        self.last_causes = causes;
        self.last_commands = inputs.commands;
        Ok(events)
    }

    /// The full causes of a recorded tick: an entry left out is the
    /// agent's cause on the tick before ([`Runtime::last_causes`]).
    fn recorded_causes(&self, decisions: &[Decision], why: &TickWhy) -> Vec<Cause> {
        let mut before = self.last_decisions.iter().map(|d| d.agent).zip(&self.last_causes).peekable();
        decisions
            .iter()
            .zip(why.entries(decisions.len()))
            .map(|(d, w)| {
                while before.next_if(|(a, _)| *a < d.agent).is_some() {}
                match (w, before.peek()) {
                    (Some(c), _) => c,
                    (None, Some((a, c))) if *a == d.agent => **c,
                    (None, _) => Cause::default(),
                }
            })
            .collect()
    }

    /// The causes of a tick as stored: in full on the first tick of a day
    /// and when the tick before is not known, else without those that
    /// repeat the agent's cause on the tick before.
    fn why_record(&self, tick: Tick, decisions: &[Decision], causes: &[Cause]) -> TickWhy {
        if tick.is_multiple_of(TICKS_PER_DAY) || self.last_causes.is_empty() {
            return TickWhy::full(causes.to_vec());
        }
        // Both lists go by ascending agent: the cause of each agent on the
        // tick before, in the order of this tick's decisions.
        let mut before = self.last_decisions.iter().map(|d| d.agent).zip(&self.last_causes).peekable();
        let prev: Vec<Option<&Cause>> = decisions
            .iter()
            .map(|d| {
                while before.next_if(|(a, _)| *a < d.agent).is_some() {}
                before.peek().filter(|(a, _)| *a == d.agent).map(|(_, c)| *c)
            })
            .collect();
        TickWhy::new(causes, |i| prev[i] == Some(&causes[i]))
    }

    fn apply(&mut self, inputs: &TickInputs, bytes: &[u8]) -> Result<Vec<Event>> {
        let tick = inputs.tick;
        self.segment.add_record(bytes);
        let events = self.world.step(inputs)?;
        let hash = self.world.state_hash();
        self.hashes.push(TickHash { tick, hash })?;
        self.segment_events.extend(events.iter().cloned());
        if self.world.calendar().is_day_end(tick) {
            let day = self.world.day_stats();
            self.stats_log.push(day.clone())?;
            self.stats.push(day);
        }
        if is_segment_end(tick) {
            self.close_segment(tick, hash)?;
        }
        Ok(events)
    }

    fn close_segment(&mut self, tick: Tick, end_hash: Hash) -> Result<()> {
        let segment = segment_of(tick);
        let durable = match self.opts.durability {
            Durability::Tick | Durability::Hour => true,
            Durability::Day => (tick + 1).is_multiple_of(TICKS_PER_DAY),
        };
        // The input log reaches the disk before anything derived from it.
        let waited = Instant::now();
        if durable && !self.replaying {
            self.wal.sync()?;
        } else {
            self.wal.flush()?;
        }
        self.disk_wait += waited.elapsed();
        self.events.push(EventBatch { segment, events: std::mem::take(&mut self.segment_events) })?;
        let link = ChainLink::new(
            self.prev_link,
            segment,
            segment * TICKS_PER_HOUR,
            tick,
            self.segment.records(),
            self.segment.finish(),
            end_hash,
        );
        self.chain.push(link.clone())?;
        let waited = Instant::now();
        if durable {
            self.hashes.sync()?;
            self.events.sync()?;
            self.chain.sync()?;
            self.stats_log.sync()?;
        } else {
            self.hashes.flush()?;
            self.events.flush()?;
            self.chain.flush()?;
            self.stats_log.flush()?;
        }
        self.disk_wait += waited.elapsed();
        self.prev_link = link.link;
        self.last_link = Some(link);
        self.segment = SegmentHasher::new(segment + 1);
        if (tick + 1).is_multiple_of(self.opts.snapshot_every) {
            self.write_snapshot()?;
        }
        Ok(())
    }

    fn write_snapshot(&mut self) -> Result<()> {
        let tick = self.world.tick();
        let path = self.dir.snapshot(tick);
        if path.exists() {
            return Ok(());
        }
        // A sum kept up to date does not heal by itself: the hashes of the
        // stored ground are worked out anew before a snapshot vouches for
        // them, and a difference stops the run.
        self.world.check_roots()?;
        // Never let a snapshot get ahead of the logs on disk.
        let waited = Instant::now();
        self.wal.sync()?;
        self.hashes.sync()?;
        self.events.sync()?;
        self.chain.sync()?;
        self.stats_log.sync()?;
        self.disk_wait += waited.elapsed();
        let snap = Snapshot {
            // A world of an older format keeps it, so the version that made
            // it can still open it.
            format_version: self.header.format_version,
            tick,
            state_hash: self.world.state_hash(),
            prev_link: self.prev_link,
            world: self.world.state().clone(),
            brain: self.brain.describe(),
            brain_checkpoint: self.brain.checkpoint(),
        };
        let payload = encode(&snap);
        // A snapshot above the frame limit is a file no reader accepts:
        // the run stops instead of writing it.
        genesis_log::frame::check_len(&path, payload.len()).map_err(|_| RuntimeError::SnapshotTooLarge {
            tick,
            bytes: payload.len() as u64,
            limit: u64::from(genesis_log::frame::MAX_FRAME),
        })?;
        let mut bytes = SNAPSHOT_MAGIC.to_vec();
        bytes.extend(genesis_log::frame::encode(&payload));
        let waited = Instant::now();
        atomic::write(&path, &bytes)?;
        let all = self.dir.list_snapshots();
        if all.len() > self.opts.keep_snapshots {
            for (_, old) in &all[..all.len() - self.opts.keep_snapshots] {
                let _ = fs::remove_file(old);
            }
        }
        self.disk_wait += waited.elapsed();
        Ok(())
    }

    /// Runs until `until` (exclusive), or until `stop` is set. `on_tick`
    /// sees each tick's events, for live output.
    pub fn run(
        &mut self,
        pace: Pace,
        until: Option<Tick>,
        stop: &AtomicBool,
        mut on_tick: impl FnMut(&Self, &[Event]),
    ) -> Result<RunStats> {
        let started = Instant::now();
        let mut pacer = Pacer::new(pace);
        let mut ticks = 0;
        while !stop.load(Ordering::Relaxed) && until.is_none_or(|u| self.world.tick() < u) {
            if !pacer.wait(|| stop.load(Ordering::Relaxed)) {
                break;
            }
            let events = self.step()?;
            ticks += 1;
            on_tick(self, &events);
        }
        Ok(RunStats { ticks, elapsed: started.elapsed() })
    }

    /// How long the last tick run by [`Runtime::step`] spent handing its
    /// logs, and once a day a snapshot, to the disk. A measuring tool takes
    /// it out of the time of the tick to see the work of the tick itself.
    pub fn last_disk_wait(&self) -> Duration {
        self.disk_wait
    }

    /// Decisions applied in the last tick run by [`Runtime::step`] (after
    /// opening: the last tick replayed from the log).
    pub fn last_decisions(&self) -> &[Decision] {
        &self.last_decisions
    }

    /// Operator commands of the last tick run by [`Runtime::step`].
    pub fn last_commands(&self) -> &[CommandEnvelope] {
        &self.last_commands
    }

    /// The cause of each of [`Runtime::last_decisions`], in the same
    /// order; empty when the brain does not tell.
    pub fn last_causes(&self) -> &[Cause] {
        &self.last_causes
    }

    /// Where the record of every tick that starts a day (a multiple of
    /// [`TICKS_PER_DAY`]) begins in the input log, for
    /// [`crate::decisions::read_decisions`]. Records are on disk once the
    /// hour they belong to has closed.
    pub fn day_marks(&self) -> &[(Tick, u64)] {
        &self.day_marks
    }

    /// Stops cleanly: everything written so far reaches the disk.
    pub fn close(mut self) -> Result<()> {
        self.wal.sync()?;
        self.hashes.sync()?;
        self.events.sync()?;
        self.chain.sync()?;
        self.stats_log.sync()?;
        Ok(())
    }

    /// Drops the runtime like a power cut would: buffered writes are lost.
    #[doc(hidden)]
    pub fn simulate_crash(self) {
        self.wal.discard();
        self.hashes.discard();
        self.events.discard();
        self.chain.discard();
        self.stats_log.discard();
    }
}

fn check(mut opts: Options) -> Options {
    opts.snapshot_every = (opts.snapshot_every / TICKS_PER_HOUR).max(1) * TICKS_PER_HOUR;
    opts.keep_snapshots = opts.keep_snapshots.max(1);
    opts
}
