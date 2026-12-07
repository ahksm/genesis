//! `genesis bench --march <km>`: a group is walked that many kilometres
//! east and back by a script, then the brain lives 30 days. The tool
//! prints what a long walk over ground without an edge costs in memory, on
//! disk and in time: acceptance items 20–22 of «Планета», stage 1.
//!
//! The script is a decision source like any brain: its decisions go into
//! the input log, and `verify` replays them without it. It knows the
//! ground the way an operator does (it reads the source of the ground to
//! find a way around lakes); agents are told nothing new.

use crate::{LOGS, PATCH_M, bytes, distance, folder_files, print_folder};
use anyhow::{Result, bail};
use genesis_access::{Action as Allowed, Actor, Profile, authorize};
use genesis_brain::v0::BrainV0;
use genesis_brain::{Brain, BrainError, BrainInfo, MemorySummary};
use genesis_core::{
    Action, CHUNK, CHUNK_CELLS, CellObs, ChunkPos, Decision, Dir, EntityId, EventKind, Observation, TICKS_PER_DAY,
    TICKS_PER_HOUR, Tick, World, WorldCommand, WorldConfig, source_of,
};
use genesis_runtime::{Durability, Options, Runtime, verify};
use genesis_view::text;
use std::collections::{BTreeSet, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

/// How close to the far point (and to the start) counts as arrived, steps.
const ARRIVED: u16 = 8;
/// Days the brain lives after the return.
const LIVE_DAYS: u64 = 30;
/// A leg is given up after this many days per 40 km (and the run goes on).
const LEG_DAYS_PER_40_KM: u64 = 8;
/// Basins at least this deep (dm, wettest level) are where the script
/// looks for water when none is in sight.
const SURE_WATER_DM: u8 = 10;
const NO_WAY: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    East,
    Back,
    Live,
}

/// What the script knows of the ground: steps to the far point, to the
/// start and to the nearest sure water, for every patch of a strip around
/// the way.
struct Guide {
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    east: Vec<u16>,
    home: Vec<u16>,
    water: Vec<u16>,
}

impl Guide {
    fn at(&self, field: &[u16], x: i32, y: i32) -> u16 {
        let (lx, ly) = (x - self.x0, y - self.y0);
        if (0..self.w).contains(&lx) && (0..self.h).contains(&ly) { field[(ly * self.w + lx) as usize] } else { NO_WAY }
    }

    /// Steps over land (eight directions) from every patch of the strip to
    /// the nearest of `from`.
    fn flood(land: &[bool], w: i32, h: i32, from: impl IntoIterator<Item = (i32, i32)>) -> Vec<u16> {
        let mut field = vec![NO_WAY; land.len()];
        let mut queue = VecDeque::new();
        for (x, y) in from {
            let i = (y * w + x) as usize;
            if land[i] && field[i] == NO_WAY {
                field[i] = 0;
                queue.push_back((x, y));
            }
        }
        while let Some((x, y)) = queue.pop_front() {
            let d = field[(y * w + x) as usize];
            for dir in Dir::ALL {
                let (nx, ny) = (x + dir.delta().0, y + dir.delta().1);
                if !(0..w).contains(&nx) || !(0..h).contains(&ny) {
                    continue;
                }
                let i = (ny * w + nx) as usize;
                if land[i] && field[i] == NO_WAY && d < NO_WAY - 1 {
                    field[i] = d + 1;
                    queue.push_back((nx, ny));
                }
            }
        }
        field
    }

    /// The land patch nearest to `(x, y)` (strip coordinates).
    fn land_near(land: &[bool], w: i32, h: i32, x: i32, y: i32) -> Option<(i32, i32)> {
        (0..w.max(h)).find_map(|r| {
            (y - r..=y + r)
                .flat_map(|cy| (x - r..=x + r).map(move |cx| (cx, cy)))
                .filter(|(cx, cy)| (cx - x).abs().max((cy - y).abs()) == r)
                .find(|(cx, cy)| (0..w).contains(cx) && (0..h).contains(cy) && land[(cy * w + cx) as usize])
        })
    }

    /// Reads the ground of a strip from `home` to `steps` patches east of
    /// it and floods the three fields. `None` when no way over land leads
    /// to the far point inside a strip this wide.
    fn build(config: &WorldConfig, home: (i32, i32), steps: i32, half_height: i32) -> Option<Guide> {
        let source = source_of(&config.terrain, config.seed)?;
        let margin = 96;
        let (x0, y0) = (home.0 - margin, home.1 - half_height);
        let (w, h) = (steps + 2 * margin, 2 * half_height + 1);
        let mut land = vec![false; (w * h) as usize];
        let mut deep = vec![false; (w * h) as usize];
        for cy in (y0 >> 6)..=((y0 + h - 1) >> 6) {
            for cx in (x0 >> 6)..=((x0 + w - 1) >> 6) {
                let base = source.generate(ChunkPos { cy, cx }, &config.catalog);
                for li in 0..CHUNK_CELLS {
                    let (x, y) = (cx * CHUNK + li as i32 % CHUNK - x0, cy * CHUNK + li as i32 / CHUNK - y0);
                    if (0..w).contains(&x) && (0..h).contains(&y) {
                        land[(y * w + x) as usize] = base.basin[li] == 0;
                        deep[(y * w + x) as usize] = base.basin[li] >= SURE_WATER_DM;
                    }
                }
            }
        }
        let start = Self::land_near(&land, w, h, home.0 - x0, home.1 - y0)?;
        let far = Self::land_near(&land, w, h, home.0 - x0 + steps, home.1 - y0)?;
        let east = Self::flood(&land, w, h, [far]);
        if east[(start.1 * w + start.0) as usize] == NO_WAY {
            return None;
        }
        let home_field = Self::flood(&land, w, h, [start]);
        // Shores: land beside water that is there in any season.
        let shores = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| {
            land[(y * w + x) as usize]
                && Dir::ALL.iter().any(|d| {
                    let (nx, ny) = (x + d.delta().0, y + d.delta().1);
                    (0..w).contains(&nx) && (0..h).contains(&ny) && deep[(ny * w + nx) as usize]
                })
        });
        let water = Self::flood(&land, w, h, shores.collect::<Vec<_>>());
        Some(Guide { x0, y0, w, h, east, home: home_field, water })
    }
}

/// The decision source of the march: the script while the group walks,
/// then the brain.
pub struct MarchBrain {
    inner: BrainV0,
    config: WorldConfig,
    steps: i32,
    guide: Option<Guide>,
    phase: Phase,
    /// Ticks at which the group reached the far point and came back, and
    /// whether everybody alive had arrived (or the leg was given up).
    far: Option<(Tick, bool)>,
    back: Option<(Tick, bool)>,
    leg_started: Tick,
    leg_ticks: Tick,
    /// What reading the ground and finding the way took: the tool's own
    /// work, not the world's, so it is taken out of the time of the tick.
    guide_took: Duration,
}

impl MarchBrain {
    fn new(config: &WorldConfig, steps: i32, km: u32) -> Self {
        Self {
            inner: BrainV0::new(config.seed, config.rng_salt),
            config: config.clone(),
            steps,
            guide: None,
            phase: Phase::East,
            far: None,
            back: None,
            leg_started: 0,
            leg_ticks: LEG_DAYS_PER_40_KM * TICKS_PER_DAY * u64::from(km.max(40)) / 40,
            guide_took: Duration::ZERO,
        }
    }

    /// What one walker does: a function of what it perceives and of the
    /// script's knowledge of the ground. It sleeps in the dark, drinks and
    /// eats what is in sight when it needs to, and otherwise walks down
    /// the field of its leg.
    fn walker(&self, obs: &Observation, field: &[u16]) -> Action {
        let Some(guide) = &self.guide else { return Action::Idle };
        if obs.asleep {
            return if obs.light >= 300 { Action::Idle } else { Action::Sleep };
        }
        if obs.light < 100 {
            return Action::Sleep;
        }
        let cell = |dx: i32, dy: i32| obs.cells.iter().find(|c| i32::from(c.dx) == dx && i32::from(c.dy) == dy);
        let open = |d: Dir| cell(d.delta().0, d.delta().1).is_some_and(|c| c.passable());
        let step_to = |dx: i32, dy: i32| {
            let Some(dir) = Dir::towards(dx, dy) else { return Action::Idle };
            [0, 1, -1, 2, -2]
                .into_iter()
                .map(|turn| dir.turn(turn))
                .find(|d| open(*d))
                .map_or(Action::Idle, Action::Move)
        };
        let down = |field: &[u16]| {
            let here = guide.at(field, obs.x, obs.y);
            Dir::ALL
                .into_iter()
                .filter(|d| open(*d))
                .map(|d| (guide.at(field, obs.x + d.delta().0, obs.y + d.delta().1), d))
                .filter(|(steps, _)| *steps < here)
                .min_by_key(|(steps, _)| *steps)
                .map(|(_, d)| Action::Move(d))
        };
        let nearest = |want: &dyn Fn(&CellObs) -> bool| {
            obs.cells.iter().filter(|c| want(c)).min_by_key(|c| (c.dx.abs().max(c.dy.abs()), c.dy, c.dx)).copied()
        };
        if obs.thirst > 400_000 {
            if let Some(c) = nearest(&|c| c.drinkable()) {
                let near = c.dx.abs() <= 1 && c.dy.abs() <= 1;
                return if near { Action::Drink } else { step_to(c.dx.into(), c.dy.into()) };
            }
            if obs.thirst > 550_000
                && let Some(step) = down(&guide.water)
            {
                return step;
            }
        }
        if obs.hunger > 300_000
            && let Some(c) = nearest(&|c| c.food > 0 && c.passable())
        {
            let here = c.dx == 0 && c.dy == 0;
            return if here { Action::Eat } else { step_to(c.dx.into(), c.dy.into()) };
        }
        if obs.energy < 150_000 {
            return Action::Sleep;
        }
        let here = guide.at(field, obs.x, obs.y);
        if here <= ARRIVED {
            return Action::Rest;
        }
        down(field).unwrap_or_else(|| {
            // Off the strip or hemmed in by today's water: straight on.
            let target = if self.phase == Phase::East { self.steps } else { 0 };
            step_to(guide.x0 + 96 + target - obs.x, guide.y0 + guide.h / 2 - obs.y)
        })
    }
}

impl Brain for MarchBrain {
    fn describe(&self) -> BrainInfo {
        self.inner.describe()
    }

    fn decide_batch(&mut self, tick: Tick, observations: &[Observation]) -> Vec<Decision> {
        if self.guide.is_none() && !observations.is_empty() {
            // The start: the middle one of the founders.
            let mut xs: Vec<i32> = observations.iter().map(|o| o.x).collect();
            let mut ys: Vec<i32> = observations.iter().map(|o| o.y).collect();
            xs.sort_unstable();
            ys.sort_unstable();
            let home = (xs[(xs.len() - 1) / 2], ys[(ys.len() - 1) / 2]);
            let started = Instant::now();
            self.guide =
                [192, 384, 768].into_iter().find_map(|half| Guide::build(&self.config, home, self.steps, half));
            self.guide_took = started.elapsed();
            if self.guide.is_none() {
                // No way east over land: nothing to walk.
                self.phase = Phase::Live;
            }
        }
        if let Some(guide) = &self.guide {
            let all = |field: &[u16]| observations.iter().all(|o| guide.at(field, o.x, o.y) <= ARRIVED);
            let late = tick >= self.leg_started + self.leg_ticks;
            match self.phase {
                Phase::East if all(&guide.east) || late => {
                    self.far = Some((tick, all(&guide.east)));
                    self.phase = Phase::Back;
                    self.leg_started = tick;
                }
                Phase::Back if all(&guide.home) || late => {
                    self.back = Some((tick, all(&guide.home)));
                    self.phase = Phase::Live;
                }
                _ => {}
            }
        }
        match (&self.guide, self.phase) {
            (Some(guide), Phase::East | Phase::Back) => {
                let field = if self.phase == Phase::East { &guide.east } else { &guide.home };
                observations.iter().map(|o| Decision { agent: o.agent, action: self.walker(o, field) }).collect()
            }
            _ => self.inner.decide_batch(tick, observations),
        }
    }

    fn checkpoint(&self) -> Vec<u8> {
        self.inner.checkpoint()
    }

    fn restore(&mut self, checkpoint: &[u8]) -> Result<(), BrainError> {
        self.inner.restore(checkpoint)
    }

    fn memory_summary(&self, agent: EntityId) -> Option<MemorySummary> {
        self.inner.memory_summary(agent)
    }
}

/// Resident memory of this process, bytes (Linux only).
fn resident() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb * 1024)
}

fn memory(b: Option<u64>) -> String {
    b.map_or("не измерено на этой системе".to_string(), bytes)
}

fn ms(d: Duration) -> String {
    format!("{:.2}", d.as_secs_f64() * 1e3).replace('.', ",")
}

fn verdict(ok: bool) -> &'static str {
    if ok { "в норме" } else { "ВНЕ НОРМЫ" }
}

/// Stored ground of a world at one moment.
#[derive(Clone, Copy, Default)]
struct Ground {
    stored_chunks: usize,
    records: usize,
    discovered: usize,
    /// Records the hourly clean-up keeps (food not yet back), records it
    /// would drop now, and records it would have dropped a week ago.
    live: usize,
    droppable: usize,
    stale: usize,
    /// The longest settle of one stored chunk, over all its records from
    /// the day each was made.
    settle_max: Duration,
}

fn ground(world: &World) -> Ground {
    let state = world.state();
    let tick = state.tick;
    let env = world.env();
    let settle = env.settle(state.regrowth_percent);
    let mut g = Ground { stored_chunks: state.chunks.len(), discovered: state.discovered.len(), ..Ground::default() };
    for (pos, delta) in &state.chunks {
        let base = world.chunk_base(*pos);
        g.records += delta.plants.len();
        for (li, record) in &delta.plants {
            let li = usize::from(*li);
            let (species, richness) = (base.species[li], base.richness[li]);
            if !settle.would_drop(record, species, richness, None, tick) {
                g.live += 1;
            } else if tick >= 7 * TICKS_PER_DAY
                && settle.would_drop(record, species, richness, None, tick - 7 * TICKS_PER_DAY)
            {
                g.stale += 1;
            } else {
                g.droppable += 1;
            }
        }
        let mut copy = delta.clone();
        let started = Instant::now();
        settle.settle(&mut copy, &base, None, tick);
        g.settle_max = g.settle_max.max(started.elapsed());
    }
    g
}

/// The stored ground, the memory of the process and the living at one
/// moment of the march.
type Moment = (Ground, Option<u64>, usize);

/// The times of the ticks of a run. The work of a tick (the brain, the
/// world, the logs) is measured without the time the tick waited for the
/// disk: once a day the logs are forced to disk and a snapshot is written,
/// and how long that takes is the disk's business, shown beside.
#[derive(Default)]
struct Ticks {
    /// The slowest tick and the ticks above the limit: ordinary ticks,
    /// ticks that close an hour, ticks that close a day.
    max: [Duration; 3],
    over: [u64; 3],
    /// The longest wait for the disk in one tick, and waits above the limit.
    disk_max: Duration,
    disk_over: u64,
    /// The slowest ticks: how long, which tick, and how many chunks of
    /// ground the world had to make in it.
    slowest: Vec<(Duration, Tick, usize)>,
}

const TICK_LIMIT: Duration = Duration::from_millis(5);

impl Ticks {
    fn add(&mut self, tick: Tick, took: Duration, disk: Duration, made: usize) {
        let kind = if (tick + 1).is_multiple_of(TICKS_PER_DAY) {
            2
        } else if (tick + 1).is_multiple_of(TICKS_PER_HOUR) {
            1
        } else {
            0
        };
        let took = took.saturating_sub(disk);
        self.max[kind] = self.max[kind].max(took);
        self.over[kind] += u64::from(took > TICK_LIMIT);
        self.disk_max = self.disk_max.max(disk);
        self.disk_over += u64::from(disk > TICK_LIMIT);
        if self.slowest.last().is_none_or(|s| self.slowest.len() < 3 || took > s.0) {
            self.slowest.push((took, tick, made));
            self.slowest.sort_by_key(|s| std::cmp::Reverse(s.0));
            self.slowest.truncate(3);
        }
    }
}

fn logs_of(dir: &std::path::Path) -> (u64, u64) {
    let files = folder_files(dir);
    let logs = files.iter().filter(|f| LOGS.contains(&f.name.as_str())).map(|f| f.bytes).sum();
    let snaps = files.iter().filter(|f| f.name.starts_with("snapshots/")).map(|f| f.bytes).sum();
    (logs, snaps)
}

/// `keep`: the walked world stays in this folder (a new or an empty one)
/// instead of a temporary one that is deleted at the end.
pub fn march(km: u32, config: WorldConfig, keep: Option<&Path>) -> Result<()> {
    if !(1..=400).contains(&km) {
        bail!("--march {km}: нужно от 1 до 400 км");
    }
    let steps = (i64::from(km) * 1000 / PATCH_M) as i32;
    let root = std::env::temp_dir().join(format!("genesis-march-{}", std::process::id()));
    let (walk_dir, plain_dir) = (keep.map_or_else(|| root.join("walk"), Path::to_path_buf), root.join("plain"));
    if let Some(dir) = keep {
        // Refused before the walk: nothing of the user's is ever written over.
        if dir.is_dir() && std::fs::read_dir(dir)?.next().is_some() {
            bail!("--keep: папка {} уже есть и не пуста; для мира с переходом нужна новая или пустая", dir.display());
        } else if dir.exists() && !dir.is_dir() {
            bail!("--keep: {} — файл; для мира с переходом нужна новая или пустая папка", dir.display());
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    let opts = Options { durability: Durability::Day, ..Options::default() };
    let profile = Profile::personal();
    authorize(Actor::Owner, &Allowed::CreateWorld { preset: Some(config.preset.id().into()) }, &profile)?;
    authorize(Actor::Owner, &Allowed::RunWorld, &profile)?;
    let founders = config.agent_count;
    let info = BrainV0::new(config.seed, config.rng_salt).describe();
    println!("{}", header(config.preset.name(), config.seed, founders, km, steps, &info.name, info.version));
    println!("Замеры времени зависят от загрузки компьютера; всё остальное повторяется точно.");

    let brain = MarchBrain::new(&config, steps, km);
    let mut rt = Runtime::create(&walk_dir, "march", config.clone(), profile.clone(), brain, opts.clone())?;
    let cal = rt.world().calendar();
    let start = rt.world().state().start;
    let (mut ticks, mut worst_active, mut worst_cache) = (Ticks::default(), (0usize, 0usize), (0usize, 0usize));
    let (mut active_over, mut cache_over) = (0u64, 0u64);
    let mut memory_start = None;
    let (mut at_far, mut at_back): (Option<Moment>, Option<Moment>) = (None, None);
    let mut farthest = 0i32;
    let mut discovered_events = 0u64;
    let mut end: Option<Tick> = None;
    let started = Instant::now();
    loop {
        let tick = rt.world().tick();
        if end.is_some_and(|e| tick >= e) || rt.world().alive() == 0 {
            break;
        }
        let held: BTreeSet<ChunkPos> = rt.world().cache().positions().collect();
        let t0 = Instant::now();
        let events = rt.step()?;
        let took = t0.elapsed();
        let own = if tick == 0 { rt.brain().guide_took } else { Duration::ZERO };
        let made = rt.world().cache().positions().filter(|p| !held.contains(p)).count();
        ticks.add(tick, took.saturating_sub(own), rt.last_disk_wait(), made);
        discovered_events +=
            events.iter().filter(|e| matches!(e.kind, EventKind::ChunkDiscovered { .. })).count() as u64;
        let world = rt.world();
        let (alive, active, cached) = (world.alive(), world.active_chunks().count(), world.cache().len());
        if active > 4 * alive {
            active_over += 1;
        }
        if cached > 4 * alive + 192 {
            cache_over += 1;
        }
        if active * worst_active.1.max(1) >= worst_active.0 * alive.max(1) {
            worst_active = (active, alive);
        }
        if cached >= worst_cache.0 {
            worst_cache = (cached, alive);
        }
        farthest = farthest.max(world.state().pos.iter().map(|(_, p)| p.x - start.x).max().unwrap_or(0));
        if tick == 0 {
            memory_start = resident();
        }
        if at_far.is_none() && rt.brain().far.is_some() {
            at_far = Some((ground(world), resident(), alive));
        }
        if at_back.is_none() && rt.brain().phase == Phase::Live {
            at_back = Some((ground(world), resident(), alive));
            let back = rt.brain().back.map_or(tick, |b| b.0);
            end = Some(back + LIVE_DAYS * TICKS_PER_DAY);
        }
    }
    let walked = started.elapsed();
    let Some(end) = end else {
        bail!("все агенты умерли в пути: переход не измерен (попробуйте другое зерно)")
    };
    if rt.brain().guide.is_none() {
        bail!("от старта нет пути по суше на {km} км к востоку (зерно {}): попробуйте другое зерно", config.seed);
    }
    let at_end = ground(rt.world());
    let memory_end = resident();
    let alive_end = rt.world().alive();
    // The stall of one change of the growth rate: every stored chunk is settled at once.
    rt.queue_command(WorldCommand::SetRegrowth { percent: 99 });
    let t0 = Instant::now();
    rt.step()?;
    let stall = t0.elapsed();
    let total_ticks = rt.world().tick();
    let (far, back) = (rt.brain().far, rt.brain().back);
    rt.close()?;

    // The same length without the walk: the brain alone, the same last command.
    let plain_started = Instant::now();
    let plain_brain = BrainV0::new(config.seed, config.rng_salt);
    let mut plain = Runtime::create(&plain_dir, "plain", config.clone(), profile, plain_brain, opts)?;
    while plain.world().tick() + 1 < total_ticks && plain.world().alive() > 0 {
        plain.step()?;
    }
    plain.queue_command(WorldCommand::SetRegrowth { percent: 99 });
    plain.step()?;
    let (plain_ticks, plain_alive, plain_seen) =
        (plain.world().tick(), plain.world().alive(), plain.world().state().discovered.len());
    plain.close()?;
    let plain_took = plain_started.elapsed();

    let v0 = Instant::now();
    let report = verify(&walk_dir)?;
    let verify_took = v0.elapsed();

    // ----- the report -----
    let when = |t: Tick| text::when(&cal, t);
    let leg = |name: &str, leg: Option<(Tick, bool)>, from: Tick, snap: &Option<Moment>| match (leg, snap) {
        (Some((tick, all)), Some((g, mem, alive))) => println!(
            "  {name}: {} ({}), {}; живых {alive}; квадратов с записями {}, записей {}, открыто квадратов {}, память {}",
            when(tick),
            text::span(tick - from),
            if all {
                "дошли все живые"
            } else {
                "дошли не все: отрезок прерван по сроку"
            },
            g.stored_chunks,
            text::int(g.records as u64),
            g.discovered,
            memory(*mem)
        ),
        _ => println!("  {name}: не достигнуто"),
    };
    println!();
    println!("ХОД ПЕРЕХОДА ({} всего, счёт {:.1} с)", text::span(total_ticks), walked.as_secs_f64());
    println!("  старт: {}, память после первого такта {}", when(0), memory(memory_start));
    leg("дальняя точка", far, 0, &at_far);
    leg("возвращение", back, far.map_or(0, |f| f.0), &at_back);
    println!(
        "  конец: {} (через {LIVE_DAYS} дней после возвращения), живых {alive_end} из {founders}; дальше всего на \
         восток — {}; событий «увидена новая местность» {discovered_events}",
        when(end),
        distance(i64::from(farthest) * PATCH_M)
    );
    let walked_all = far.is_some_and(|f| f.1) && back.is_some_and(|b| b.1);

    println!();
    println!("ПРИЁМКА 20. Память");
    let ok_active = active_over == 0;
    println!(
        "  активных квадратов не больше 4 на агента в каждом такте: тактов с превышением {active_over}; больше всего — \
         {} при {} живых: {}",
        worst_active.0,
        worst_active.1,
        verdict(ok_active)
    );
    let ok_cache = cache_over == 0;
    println!(
        "  готовой местности в памяти не больше 4 × агентов + 192 квадратов: тактов с превышением {cache_over}; больше \
         всего — {} квадратов при {} живых (предел {}): {}",
        worst_cache.0,
        worst_cache.1,
        4 * worst_cache.1 + 192,
        verdict(ok_cache)
    );
    let grew = memory_start.zip(memory_end).map(|(a, b)| b as i64 - a as i64);
    let ok_memory = grew.is_none_or(|g| g <= 20_000_000);
    println!(
        "  память процесса в конце в пределах 20 МБ от начала: начало {}, конец {}, разница {}: {}",
        memory(memory_start),
        memory(memory_end),
        grew.map_or("—".to_string(), |g| format!("{}{}", if g < 0 { "−" } else { "+" }, bytes(g.unsigned_abs()))),
        if grew.is_some() { verdict(ok_memory) } else { "не измерено" }
    );

    println!();
    println!("ПРИЁМКА 21. Что хранится о местности");
    let far_chunks = at_far.as_ref().map(|f| f.0.stored_chunks);
    let ok_far = far_chunks.is_some_and(|n| n <= 40);
    println!(
        "  квадратов с записями в дальней точке не больше 40: {}: {}",
        far_chunks.map_or("—".to_string(), |n| n.to_string()),
        verdict(ok_far)
    );
    let ok_stale = at_end.stale == 0;
    println!(
        "  через {LIVE_DAYS} дней после возвращения нет записей, которые можно было убрать больше 7 дней назад: \
         таких {}; всего записей {} в {} квадратах, из них живых (еда ещё не отросла) {}, готовых к уборке меньше \
         недели {}: {}",
        at_end.stale,
        text::int(at_end.records as u64),
        at_end.stored_chunks,
        text::int(at_end.live as u64),
        at_end.droppable,
        verdict(ok_stale)
    );
    println!(
        "  заминка одной команды «рост растений» (все квадраты с записями досчитываются разом): {} мс при {} квадратах \
         и {} записях",
        ms(stall),
        at_end.stored_chunks,
        text::int(at_end.records as u64)
    );

    println!();
    println!("ПРИЁМКА 22. Открытая местность, диск и время");
    let seen_walk = at_back.as_ref().map(|b| b.0.discovered);
    let ok_seen = seen_walk.is_some_and(|n| (9..=40).contains(&n));
    println!(
        "  открыто квадратов за переход от 9 до 40: {}: {} (к концу, после {LIVE_DAYS} дней жизни мозга, — {}; мир той \
         же длины без перехода открыл {plain_seen})",
        seen_walk.map_or("—".to_string(), |n| n.to_string()),
        verdict(ok_seen),
        at_end.discovered
    );
    let (walk_logs, walk_snaps) = logs_of(&walk_dir);
    let (plain_logs, plain_snaps) = logs_of(&plain_dir);
    let diff = walk_logs as i64 - plain_logs as i64;
    let ok_logs = diff.abs() <= 100_000 && plain_ticks == total_ticks;
    println!(
        "  журналы в пределах 100 КБ от мира той же длины без перехода: с переходом {}, без него {} (живых в конце \
         {alive_end} и {plain_alive}), разница {}{}: {}",
        bytes(walk_logs),
        bytes(plain_logs),
        if diff < 0 { "−" } else { "+" },
        bytes(diff.unsigned_abs()),
        verdict(ok_logs)
    );
    if plain_ticks != total_ticks {
        println!("    мир без перехода вымер раньше ({}): сравнение не годится", text::span(plain_ticks));
    }
    println!("  снимки отдельно: с переходом {}, без него {}", bytes(walk_snaps), bytes(plain_snaps));
    println!("  папка мира с переходом по файлам:");
    print_folder(&walk_dir, total_ticks, "    ");
    println!("  папка мира без перехода по файлам:");
    print_folder(&plain_dir, plain_ticks, "    ");
    println!(
        "  проверка повтором с нуля: {} за {:.1} с ({} тактов, {} хешей, {} снимков)",
        if report.ok() { "всё совпало" } else { "НЕ СОВПАЛО" },
        verify_took.as_secs_f64(),
        text::int(report.ticks),
        text::int(report.hashes_checked),
        report.snapshots_checked
    );
    let settle_max =
        [at_far.as_ref().map(|f| f.0.settle_max), at_back.as_ref().map(|b| b.0.settle_max), Some(at_end.settle_max)]
            .into_iter()
            .flatten()
            .max()
            .unwrap_or_default();
    let ok_settle = settle_max <= Duration::from_millis(1);
    println!(
        "  досчёт любого квадрата не дольше 1 мс: самый долгий {} мс (все записи квадрата от дня их появления; замер в \
         дальней точке, по возвращении и в конце): {}",
        ms(settle_max),
        verdict(ok_settle)
    );
    let ok_ticks = ticks.over.iter().all(|n| *n == 0);
    println!(
        "  ни одного такта дольше 5 мс (работа такта без ожидания диска): обычные такты — самый долгий {} мс, дольше \
         предела {}; закрывающие час — {} мс, дольше предела {}; закрывающие сутки (со сборкой снимка) — {} мс, \
         дольше предела {}: {}",
        ms(ticks.max[0]),
        ticks.over[0],
        ms(ticks.max[1]),
        ticks.over[1],
        ms(ticks.max[2]),
        ticks.over[2],
        verdict(ok_ticks)
    );
    let slowest: Vec<String> = ticks
        .slowest
        .iter()
        .map(|(took, tick, made)| format!("{} мс — {} (новых квадратов местности {made})", ms(*took), when(*tick)))
        .collect();
    println!("    самые долгие такты: {}", slowest.join("; "));
    println!(
        "    отдельно — ожидание диска (раз в сутки журналы принудительно сбрасываются на диск и пишется снимок; \
         зависит от диска, а не от мира): самое долгое {} мс, дольше 5 мс в {} тактах из {}",
        ms(ticks.disk_max),
        ticks.disk_over,
        text::int(total_ticks)
    );
    println!(
        "  скорость: с переходом {} тактов/с, без него {} тактов/с",
        text::int((total_ticks as f64 / walked.as_secs_f64()) as u64),
        text::int((plain_ticks as f64 / plain_took.as_secs_f64()) as u64)
    );

    println!();
    let all_ok = walked_all
        && ok_active
        && ok_cache
        && ok_memory
        && ok_far
        && ok_stale
        && ok_seen
        && ok_logs
        && report.ok()
        && ok_settle
        && ok_ticks;
    if !walked_all {
        println!("Переход не завершён всеми живыми: числа выше относятся к тому, что пройдено.");
    }
    println!(
        "ИТОГ: {}",
        if all_ok {
            "приёмка 20–22 пройдена"
        } else {
            "есть пункты вне нормы (см. выше)"
        }
    );
    let _ = std::fs::remove_dir_all(&root);
    if let Some(dir) = keep {
        println!("Мир с переходом оставлен в папке {0}. Посмотреть его: genesis view {0}", dir.display());
    }
    if !report.ok() {
        bail!("повтор не совпал: {:?}", report.problem);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_goes_around_water() {
        // A strip of 7 × 5 with a wall of water across it, open at the bottom row.
        let (w, h) = (7, 5);
        let land: Vec<bool> = (0..h).flat_map(|y| (0..w).map(move |x| x != 3 || y == 4)).collect();
        let field = Guide::flood(&land, w, h, [(6, 0)]);
        let at = |x: i32, y: i32| field[(y * w + x) as usize];
        assert_eq!(at(6, 0), 0);
        assert_eq!(at(3, 0), NO_WAY);
        // From the far side the only way is through the gap: down four, then up again.
        assert_eq!(at(3, 4), 4);
        assert_eq!(at(0, 0), 8);
        // Every land patch on the way has a neighbour one step nearer.
        for y in 0..h {
            for x in 0..w {
                let d = at(x, y);
                if d == 0 || d == NO_WAY {
                    continue;
                }
                let nearer = Dir::ALL.iter().any(|dir| {
                    let (nx, ny) = (x + dir.delta().0, y + dir.delta().1);
                    (0..w).contains(&nx) && (0..h).contains(&ny) && at(nx, ny) == d - 1
                });
                assert!(nearer, "({x}, {y})");
            }
        }
        assert_eq!(Guide::land_near(&land, w, h, 3, 1), Some((2, 0)));
    }

    #[test]
    fn sizes_and_distances_read_well() {
        assert_eq!(distance(750), "750 м");
        assert_eq!(distance(1250), "1,2 км");
        assert_eq!(distance(39_975), "40 км");
        assert_eq!(bytes(812), "812 Б");
        assert_eq!(bytes(36_700), "36,7 КБ");
        assert_eq!(bytes(4_410_000_000), "4,41 ГБ");
    }
}

/// The first line of the march. Every value goes by name: with positional
/// `{}` the number of patches once took the place of the preset.
fn header(preset: &str, seed: u64, founders: u32, km: u32, steps: i32, brain: &str, version: u32) -> String {
    let patches = text::plural(steps as u64, "участок", "участка", "участков");
    format!(
        "Переход: «{preset}», зерно {seed}, агентов {founders}; {km} км на восток ({steps} {patches} по {PATCH_M} м) и \
         обратно по сценарию (спят в темноте, пьют и едят, что видят), затем {LIVE_DAYS} дней живёт мозг {brain} \
         v{version}."
    )
}

#[cfg(test)]
mod header_tests {
    use super::header;

    #[test]
    fn the_header_names_the_preset_the_seed_and_the_patches() {
        let line = header("Группа", 1, 10, 40, 533, "genesis.brain.v0.associative", 16);
        assert!(
            line.starts_with("Переход: «Группа», зерно 1, агентов 10; 40 км на восток (533 участка по 75 м)"),
            "{line}"
        );
        assert!(line.ends_with("дней живёт мозг genesis.brain.v0.associative v16."), "{line}");
        assert!(header("Группа", 1, 10, 1, 13, "м", 1).contains("(13 участков по 75 м)"));
        assert!(header("Группа", 1, 10, 1, 21, "м", 1).contains("(21 участок по 75 м)"));
    }
}
