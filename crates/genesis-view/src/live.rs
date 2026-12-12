//! Live state shared between the simulation thread and the HTTP server,
//! and the simulation loop that feeds it.
//!
//! The simulation thread owns the world. It publishes copies (frames,
//! events, the display track) at most ten times a second and hands over
//! the raw state of the ground once a second; the server only ever reads
//! those copies, and makes the ground itself (see [`crate::map`]). The only way back into the world
//! is a confirmed operator command, which goes through the input log like
//! any other input.

use crate::history::{History, Infections};
use crate::map::{Ground, GroundLive, LiveAsk, LiveChunk, Reader};
use crate::model::*;
use crate::text;
use genesis_brain::{Brain, Cause};
use genesis_core::chunk::chunk_of;
use genesis_core::env::{FREEZE_DEPTH_DM, STAGNANT_DEPTH_DM, STAGNANT_TEMP, WADE_DEPTH_DM};
use genesis_core::{
    Activity, Calendar, Catalog, ChunkPos, DayStats, DeathCause, Decision, DiseaseKind, EntityId, Event, EventKind,
    Health, LifeStage, NEED_MAX, Need, Now, Pos, Season, Sex, SimTime, Stage, TICKS_PER_DAY, TICKS_PER_HOUR,
    TICKS_PER_YEAR, Tick, Transmission, World, WorldCommand,
};
use genesis_log::chain::hex;
use genesis_runtime::{Durability, Pace, Pacer, RunStats, Runtime};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tokio::sync::{oneshot, watch};

/// Ticks kept in the display track (one simulated day).
pub const TRACK_TICKS: usize = TICKS_PER_DAY as usize;
/// Events kept for the feed and «Почему?».
pub const EVENTS_KEPT: usize = 5000;
/// Kinds that other events or chronicle entries point to (epidemic ends,
/// the first elder, births and what led to them). They are kept apart from the feed so that a busy
/// feed cannot push them out of memory before «Почему?» is asked.
const CAUSE_KINDS: [&str; 8] =
    ["need_critical", "infected", "fell_ill", "injured", "recovered", "became_elder", "born", "conceived"];
const CAUSES_KEPT: usize = 20_000;
const AGENT_EVENTS_KEPT: usize = 20;
pub const PROPOSALS_KEPT: usize = 50;
const PUBLISH_EVERY: Duration = Duration::from_millis(100);
const LAYERS_EVERY: Duration = Duration::from_secs(1);

/// Most ticks one step request may ask for (a day of the world).
pub const MAX_STEP_TICKS: u64 = TICKS_PER_DAY;
/// Most days one `/v1/stats` answer holds (two years, about 250 KB).
pub const MAX_STATS_DAYS: u64 = 730;
/// Most days of infections `/v1/layers/disease` shows, and the default.
pub const LAYER_MAX_DAYS: u64 = 30;
pub const LAYER_DAYS: u64 = 7;
/// Most infections one `/v1/layers/disease` answer lists (the newest).
pub const LAYER_INFECTIONS: usize = 1000;
/// Most and default entries of one `/v1/chronicle` answer.
pub const CHRONICLE_LIMIT: usize = 200;
pub const CHRONICLE_DEFAULT: usize = 50;

#[derive(Clone, Copy, Debug)]
pub struct Control {
    pub paused: bool,
    pub pace: Pace,
    /// Ticks still to run while paused (a step); the world stays paused.
    pub steps: u64,
}

/// One tick of the display track: where every living agent stood, and
/// its flags as in `/v1/track` (asleep, sick, injured, carried).
#[derive(Clone, Debug)]
pub struct TrackTick {
    pub tick: Tick,
    pub agents: Vec<(u64, i32, i32, u8)>,
}

/// Bits of a `/v1/track` entry.
pub const TRACK_ASLEEP: u8 = 1;
pub const TRACK_ABSENT: u8 = 2;
pub const TRACK_SICK: u8 = 4;
pub const TRACK_INJURED: u8 = 8;
pub const TRACK_CARRIED: u8 = 16;

/// A confirmed command waiting for the simulation thread.
pub struct Confirmed {
    pub proposal: u64,
    pub command: WorldCommand,
    pub reply: oneshot::Sender<u64>,
}

/// What the water of the map depends on: the water table, frost, snow
/// and whether shallow water stands still today.
type WaterKey = (u8, bool, bool, bool);

pub struct Live {
    pub frame: Frame,
    /// The raw state of the ground, handed over once a second: the map
    /// routes value their own chunks from it.
    pub ground: GroundLive,
    /// The water version (as in the frame) of the handed-over ground.
    pub water_version: u32,
    water_key: WaterKey,
    /// Visits of each patch during the display track (one day), by chunk
    /// and patch index: only patches somebody stood on.
    trail: BTreeMap<ChunkPos, BTreeMap<u16, u32>>,
    pub events: VecDeque<EventOut>,
    causes: BTreeMap<u64, EventOut>,
    /// Deaths of the whole run, and the events they point to as their
    /// cause: they are few, and «Смерти» and «Почему?» must not lose them
    /// to a busy feed.
    pub deaths: BTreeMap<u64, EventOut>,
    death_causes: BTreeMap<u64, EventOut>,
    pub by_agent: BTreeMap<u64, VecDeque<EventOut>>,
    pub agents: BTreeMap<u64, AgentDetail>,
    pub facts: BTreeMap<u64, Vec<String>>,
    pub track: VecDeque<TrackTick>,
    pub proposals: VecDeque<ProposalOut>,
    pub next_proposal: u64,
    pub confirmed: Vec<Confirmed>,
    pub regrowth_percent: u16,
    /// Daily records of the whole run, oldest first (as the runtime keeps them).
    pub stats: Vec<DayStats>,
    /// Infections, recent illnesses and the chronicle, from the logs.
    pub history: History,
    /// Illnesses and injuries of the living now (only those with any).
    pub health: BTreeMap<u64, Health>,
    /// What each agent did lately and why (the decision log).
    pub decisions: crate::why::Trail,
    /// Where each day starts in the input log, for older decisions.
    pub day_marks: Vec<(Tick, u64)>,
}

impl Live {
    /// Adds an event to the feed and to its agent's history.
    fn push_event(&mut self, e: EventOut) {
        if let Some(cid) = e.command_id
            && let Some(p) = self.proposals.iter_mut().find(|p| p.command_id == Some(cid))
        {
            p.result = Some(ResultOut { applied: e.kind == "command_applied", text: e.text.clone(), event: e.id });
        }
        // A birth is also in the feeds of the mother and the father. New
        // ground (importance 0) stays out of an agent's recent events.
        let parents = if e.kind == "born" { e.related.as_slice() } else { &[] };
        let listed = if e.importance >= 1 { e.agent } else { None };
        for a in listed.iter().chain(parents) {
            let list = self.by_agent.entry(*a).or_default();
            list.push_back(e.clone());
            while list.len() > AGENT_EVENTS_KEPT {
                list.pop_front();
            }
        }
        if CAUSE_KINDS.contains(&e.kind) {
            // The pairing a pregnancy began with is kept with it.
            if e.kind == "conceived"
                && let Some(m) = e.cause.and_then(|c| self.event(c)).cloned()
            {
                self.keep_cause(m);
            }
            self.keep_cause(e.clone());
        }
        if e.kind == "died" {
            self.keep_death(e.clone());
        }
        self.events.push_back(e);
        while self.events.len() > EVENTS_KEPT {
            self.events.pop_front();
        }
    }

    fn keep_cause(&mut self, e: EventOut) {
        self.causes.insert(e.id, e);
        while self.causes.len() > CAUSES_KEPT {
            self.causes.pop_first();
        }
    }

    fn push_track(&mut self, t: TrackTick) {
        for (_, x, y, _) in &t.agents {
            let (chunk, li) = chunk_of(Pos { x: *x, y: *y });
            *self.trail.entry(chunk).or_default().entry(li).or_default() += 1;
        }
        self.track.push_back(t);
        while self.track.len() > TRACK_TICKS {
            let Some(old) = self.track.pop_front() else { break };
            for (_, x, y, _) in &old.agents {
                let (chunk, li) = chunk_of(Pos { x: *x, y: *y });
                let Some(patches) = self.trail.get_mut(&chunk) else { continue };
                if let Some(visits) = patches.get_mut(&li) {
                    *visits = visits.saturating_sub(1);
                    if *visits == 0 {
                        patches.remove(&li);
                    }
                }
                if patches.is_empty() {
                    self.trail.remove(&chunk);
                }
            }
        }
    }

    /// Somebody has seen ground of this chunk.
    pub fn discovered(&self, pos: ChunkPos) -> bool {
        self.ground.seen.contains_key(&pos)
    }

    /// What a live answer for these chunks is made from: one tick of the
    /// handed-over ground.
    pub fn live_ask(&self, chunks: &[ChunkPos]) -> LiveAsk {
        let g = &self.ground;
        let trail = |pos: &ChunkPos| {
            self.trail.get(pos).map_or_else(Vec::new, |patches| patches.iter().map(|(li, n)| (*li, *n)).collect())
        };
        LiveAsk {
            tick: g.tick,
            now: g.now,
            regrowth_percent: g.regrowth_percent,
            water_version: self.water_version,
            chunks: chunks
                .iter()
                .map(|pos| LiveChunk { pos: *pos, delta: g.deltas.get(pos).cloned(), trail: trail(pos) })
                .collect(),
        }
    }

    /// Keeps a death and its chain of causes for the whole run.
    fn keep_death(&mut self, e: EventOut) {
        let mut next = e.cause;
        for _ in 0..20 {
            let Some(c) = next.and_then(|id| self.event(id)).cloned() else { break };
            next = c.cause;
            self.death_causes.insert(c.id, c);
        }
        self.deaths.insert(e.id, e);
    }

    /// An event by id, if still kept (ids ascend, so this is a binary search).
    pub fn event(&self, id: u64) -> Option<&EventOut> {
        let (a, b) = self.events.as_slices();
        a.binary_search_by_key(&id, |e| e.id)
            .ok()
            .map(|i| &a[i])
            .or_else(|| b.binary_search_by_key(&id, |e| e.id).ok().map(|i| &b[i]))
            .or_else(|| self.causes.get(&id))
            .or_else(|| self.deaths.get(&id))
            .or_else(|| self.death_causes.get(&id))
    }

    /// Kept deaths older than the feed, with `id > after`.
    pub fn deaths_before_feed(&self, after: u64) -> impl Iterator<Item = &EventOut> {
        let first = self.events.front().map_or(u64::MAX, |e| e.id);
        let from = after.saturating_add(1).min(first);
        self.deaths.range(from..first).map(|(_, e)| e)
    }
}

pub struct Shared {
    pub info: WorldInfo,
    /// The publication profile: what [`genesis_access::authorize`] checks against.
    pub profile: genesis_access::Profile,
    /// The world passport, as checked when the world was opened.
    pub manifest: serde_json::Value,
    /// The view's own ground: a source instance and its caches. The
    /// world's own are never used for the page.
    pub ground: Ground,
    /// The patch the first agents were placed around: places are told
    /// from it.
    pub start: Pos,
    /// The world's catalog: plants and diseases.
    pub catalog: Catalog,
    pub token: String,
    pub allowed_hosts: Vec<String>,
    pub live: Mutex<Live>,
    pub control: Mutex<Control>,
    /// Bumped on every control change or confirmed command, so a long
    /// wait for the next tick can be cut short.
    pub wake: AtomicU64,
    pub notify: watch::Sender<u64>,
    /// The world folder: older decisions are read from its input log.
    pub root: std::path::PathBuf,
    /// Animals expected on the ground, on an Earth pack that has them.
    pub fauna: Option<crate::fauna::Fauna>,
}

impl Shared {
    pub fn new<B: Brain>(rt: &Runtime<B>, name: String, pace: Pace, token: String, port: u16) -> Self {
        let world = rt.world();
        let header = rt.header();
        let cfg = world.config();
        let start = world.state().start;
        let ground = Ground::with_source(cfg, world.shared_source(), rt.manifest_hash(), world.tick());
        let info = WorldInfo {
            instance: crate::new_token()[..16].to_string(),
            name,
            seed: cfg.seed,
            salt: cfg.rng_salt,
            // For a caller without the right to see undiscovered ground;
            // `/v1/world` answers each caller with its own.
            map: ground.info(start, false),
            rules_version: header.rules_version,
            brain: BrainOut { name: header.brain.name.clone(), version: header.brain.version },
            created_by: header.created_by.clone(),
            ticks_per_hour: TICKS_PER_HOUR,
            ticks_per_day: TICKS_PER_DAY,
            track_ticks: TRACK_TICKS as u64,
            profile: ProfileOut {
                id: rt.profile().profile_id.clone(),
                class: rt.profile().class.as_str(),
                version: rt.profile().version,
            },
            manifest_hash: rt.manifest_hash().to_string(),
            calendar: calendar_out(world),
            climate: climate_out(world),
            plants: plants_out(&cfg.catalog),
            diseases: diseases_out(&cfg.catalog),
            life_stages: LifeStage::ALL
                .iter()
                .map(|s| {
                    let (id, name) = text::life_stage(*s);
                    let from_years = u64::from(cfg.catalog.life.stages.first_year(*s));
                    LifeStageOut { id, name, from_years }
                })
                .collect(),
            weather_kinds: genesis_core::WeatherKind::ALL
                .iter()
                .map(|k| KindOut { id: text::weather_id(*k), name: text::weather(*k) })
                .collect(),
            temperature: TemperatureOut {
                lapse_per_km: genesis_core::climate::lapse(10_000),
                comfort_low: cfg.physiology.comfort_low,
                comfort_high: cfg.physiology.comfort_high,
                shade_light: genesis_core::env::SHADE_LIGHT,
                shade_air: genesis_core::env::SHADE_AIR,
            },
            water: WaterRulesOut {
                wade_depth: WADE_DEPTH_DM,
                freeze_depth: FREEZE_DEPTH_DM,
                stagnant_depth: STAGNANT_DEPTH_DM,
                stagnant_temp: STAGNANT_TEMP,
            },
            stats_max_days: MAX_STATS_DAYS,
        };
        let cal = world.calendar();
        let now = world.now();
        let mut live = Live {
            frame: Frame {
                instance: info.instance.clone(),
                tick: world.tick(),
                time_text: text::when(&cal, world.tick()),
                date: date_out(&cal, world.tick()),
                weather: weather_out(now),
                water: water_out(now, 1),
                ..Frame::default()
            },
            ground: GroundLive::new(world.state(), now),
            water_version: 1,
            water_key: water_key(now),
            trail: BTreeMap::new(),
            events: VecDeque::new(),
            causes: BTreeMap::new(),
            deaths: BTreeMap::new(),
            death_causes: BTreeMap::new(),
            by_agent: BTreeMap::new(),
            agents: BTreeMap::new(),
            facts: BTreeMap::new(),
            track: VecDeque::new(),
            proposals: VecDeque::new(),
            next_proposal: 1,
            confirmed: Vec::new(),
            regrowth_percent: world.state().regrowth_percent,
            stats: rt.day_stats().to_vec(),
            history: History::new(cfg.catalog.clone(), cal, start),
            health: BTreeMap::new(),
            decisions: crate::why::Trail::default(),
            day_marks: rt.day_marks().to_vec(),
        };
        // The last day of decisions and their causes, from the input log.
        let tick = world.tick();
        if tick > 0 {
            let from = tick.saturating_sub(crate::why::TRAIL_TICKS);
            let rows = genesis_runtime::read_decisions(rt.dir().root(), from, tick - 1, None, rt.day_marks())
                .unwrap_or_default();
            let mut i = 0;
            while i < rows.len() {
                let t = rows[i].tick;
                let n = rows[i..].iter().take_while(|r| r.tick == t).count();
                let ds: Vec<Decision> =
                    rows[i..i + n].iter().map(|r| Decision { agent: r.agent, action: r.action }).collect();
                let cs: Vec<Cause> = rows[i..i + n].iter().map_while(|r| r.cause).collect();
                live.decisions.push(t, &ds, if cs.len() == n { &cs } else { &[] });
                i += n;
            }
        }
        // The history of the whole world, from the event and stats logs.
        let old = genesis_runtime::read_events(rt.dir().root(), 1).unwrap_or_default();
        let unflushed = rt.unflushed_events().iter().filter(|e| e.kind.importance() >= 1);
        // Everyone who ever lived first: the events name them.
        live.history.families.sync(world.state());
        live.history.feed(old.iter().chain(unflushed), rt.day_stats());
        live.frame.map = live.ground.frame_map();
        // Earlier events from disk, so the feed is not empty after a restart.
        {
            let skip = old.len().saturating_sub(EVENTS_KEPT);
            // Causes reach further back than the feed, as during a run, and
            // deaths are kept for the whole run.
            let mut mated: VecDeque<&Event> = VecDeque::new();
            for e in &old[..skip] {
                let kind = text::event_kind(&e.kind);
                let sex = e.agent.and_then(|a| live.history.families.sex(a.0));
                if kind == "mated" {
                    // A pregnancy follows its pairing within the same tick.
                    mated.push_back(e);
                    if mated.len() > 16 {
                        mated.pop_front();
                    }
                } else if CAUSE_KINDS.contains(&kind) {
                    if kind == "conceived"
                        && let Some(m) = mated.iter().find(|m| Some(m.id) == e.cause)
                    {
                        let msex = m.agent.and_then(|a| live.history.families.sex(a.0));
                        live.keep_cause(event_out(&cal, &cfg.catalog, m, msex, start));
                    }
                    live.keep_cause(event_out(&cal, &cfg.catalog, e, sex, start));
                } else if kind == "died" {
                    let out = event_out(&cal, &cfg.catalog, e, sex, start);
                    if let Some(a) = out.agent {
                        live.by_agent.entry(a).or_default().push_back(out.clone());
                    }
                    live.keep_death(out);
                }
            }
            for e in &old[skip..] {
                let sex = e.agent.and_then(|a| live.history.families.sex(a.0));
                live.push_event(event_out(&cal, &cfg.catalog, e, sex, start));
            }
        }
        // The unfinished hour is not on disk yet.
        for e in rt.unflushed_events().iter().filter(|e| e.kind.importance() >= 1) {
            let sex = e.agent.and_then(|a| live.history.families.sex(a.0));
            live.push_event(event_out(&cal, &cfg.catalog, e, sex, start));
        }
        let (notify, _) = watch::channel(0);
        Self {
            info,
            profile: rt.profile().clone(),
            manifest: serde_json::to_value(rt.manifest()).expect("manifest serializes"),
            ground,
            start,
            catalog: cfg.catalog.clone(),
            token,
            allowed_hosts: vec![format!("127.0.0.1:{port}"), format!("localhost:{port}")],
            live: Mutex::new(live),
            control: Mutex::new(Control { paused: false, pace, steps: 0 }),
            wake: AtomicU64::new(0),
            notify,
            root: rt.dir().root().to_path_buf(),
            fauna: {
                let pack = genesis_runtime::ground::read_ground_json(rt.dir()).ok().flatten();
                crate::fauna::Fauna::load(cfg, pack.as_deref(), start)
            },
        }
    }

    pub fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn control(&self) -> Control {
        *self.control.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn set_control(&self, f: impl FnOnce(&mut Control)) -> Control {
        let mut c = self.control.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut c);
        let out = *c;
        drop(c);
        self.wake.fetch_add(1, Ordering::SeqCst);
        out
    }

    /// Asks for `ticks` more ticks of a step. `None` unless paused.
    pub fn add_steps(&self, ticks: u64) -> Option<Control> {
        let mut c = self.control.lock().unwrap_or_else(|p| p.into_inner());
        if !c.paused {
            return None;
        }
        c.steps = c.steps.saturating_add(ticks);
        let out = *c;
        drop(c);
        self.wake.fetch_add(1, Ordering::SeqCst);
        Some(out)
    }

    /// Takes one tick of a pending step; false when none is left or the
    /// world is no longer paused.
    fn take_step(&self) -> bool {
        let mut c = self.control.lock().unwrap_or_else(|p| p.into_inner());
        if !c.paused || c.steps == 0 {
            return false;
        }
        c.steps -= 1;
        true
    }
}

fn calendar_out(world: &World) -> CalendarOut {
    let cal = world.calendar();
    let start = world.config().start;
    let months = (0..12)
        .map(|m| MonthOut {
            name: text::MONTH_NAMES[m],
            genitive: text::MONTHS[m],
            days: genesis_core::time::MONTH_DAYS[m],
            season: text::season_id(Season::of_month(m as u8 + 1)),
        })
        .collect();
    let seasons = Season::ALL
        .iter()
        .map(|s| SeasonOut {
            id: text::season_id(*s),
            name: text::season(*s),
            months: (1..=12).filter(|m| Season::of_month(*m) == *s).collect(),
        })
        .collect();
    CalendarOut {
        start: StartOut { calendar_day: cal.day(0), hour: start.hour, text: text::when(&cal, 0) },
        days_per_year: genesis_core::time::DAYS_PER_YEAR,
        months,
        seasons,
    }
}

fn climate_out(world: &World) -> ClimateOut {
    let c = world.climate().preset();
    ClimateOut {
        id: c.id.clone(),
        name: text::en(&c.name).to_string(),
        freezes: c.freezes,
        monthly_mean: c.monthly_mean,
        diurnal_swing: c.diurnal_swing,
    }
}

/// The plant species of a catalog, by index.
pub fn plants_out(catalog: &genesis_core::Catalog) -> Vec<PlantOut> {
    catalog
        .plants
        .iter()
        .enumerate()
        .map(|(i, p)| PlantOut {
            index: i as u16,
            id: p.id.clone(),
            name: text::en(&p.name).to_string(),
            kind: text::plant_kind(&p.growth),
            hunger_relief: p.food.hunger_relief,
            thirst_relief: p.food.thirst_relief,
            shade: p.shade,
        })
        .collect()
}

/// The diseases of a catalog, by index.
pub fn diseases_out(catalog: &Catalog) -> Vec<DiseaseOut> {
    catalog
        .diseases
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let mut via = Vec::new();
            if d.contagious() {
                via.push("contact");
            }
            if d.water_ppm > 0 {
                via.push("water");
            }
            if !d.food.is_empty() {
                via.push("food");
            }
            if d.wound_permille > 0 {
                via.push("wound");
            }
            if d.introduction_ppm > 0 {
                via.push("environment");
            }
            DiseaseOut {
                index: i as u16,
                id: d.id.clone(),
                name: text::en(&d.name).to_string(),
                kind: text::disease_kind(d.kind),
                contagious: d.contagious(),
                via,
                food: d.food.iter().map(|f| f.species).collect(),
                sick_days: [d.sick_days.0, d.sick_days.1],
                immunity_days: [d.immunity_days.0, d.immunity_days.1],
            }
        })
        .collect()
}

pub(crate) fn date_out(cal: &Calendar, tick: Tick) -> DateOut {
    let t: SimTime = cal.time(tick);
    DateOut {
        year: t.year,
        month: t.month,
        day: t.day,
        hour: t.hour,
        minute: t.minute,
        day_of_year: t.day_of_year,
        calendar_day: cal.day(tick),
        season: text::season_id(t.season),
        season_text: text::season(t.season),
        text: text::date(&t),
    }
}

fn weather_out(now: &Now) -> WeatherOut {
    let snow = now.weather == genesis_core::WeatherKind::Snow;
    WeatherOut {
        kind: text::weather_id(now.weather),
        text: text::weather(now.weather),
        air: now.air,
        light: now.light,
        raining: now.raining && !snow,
        snowing: now.raining && snow,
        storm: now.storm,
    }
}

fn water_key(now: &Now) -> WaterKey {
    (now.water_drop, now.frost, now.snow_cover, now.day_mean > STAGNANT_TEMP)
}

fn water_out(now: &Now, version: u64) -> WaterOut {
    let (drop, frost, snow_cover, stagnant) = water_key(now);
    WaterOut { drop, frost, snow_cover, stagnant, version }
}

/// An event as the API shows it; `sex` — of its agent, for the text.
pub fn event_out(cal: &Calendar, catalog: &genesis_core::Catalog, e: &Event, sex: Option<Sex>, start: Pos) -> EventOut {
    let chunk = match e.kind {
        EventKind::ChunkDiscovered { cx, cy } => Some((cx, cy)),
        _ => None,
    };
    EventOut {
        id: e.id.0,
        tick: e.tick,
        time_text: text::when(cal, e.tick),
        agent: e.agent.map(|a| a.0),
        kind: text::event_kind(&e.kind),
        // New ground is kept out of the default list (`min_importance=1`):
        // a group on the move would fill the feed with it.
        importance: if chunk.is_some() { 0 } else { e.kind.importance() },
        text: text::event_text(e, catalog, sex, start),
        cause: e.cause.map(|c| c.0),
        command_id: match e.kind {
            EventKind::CommandApplied { command_id, .. } | EventKind::CommandRejected { command_id, .. } => {
                Some(command_id)
            }
            _ => None,
        },
        related: match e.kind {
            EventKind::Mated { partner } => vec![partner.0],
            EventKind::Conceived { father } => vec![father.0],
            EventKind::Born { mother, father, .. } => vec![mother.0, father.0],
            _ => Vec::new(),
        },
        cx: chunk.map(|c| c.0),
        cy: chunk.map(|c| c.1),
    }
}

/// The sex of an agent, living or dead.
pub fn sex_in(world: &World, id: EntityId) -> Option<Sex> {
    let s = world.state();
    s.life.get(id).map(|l| l.sex).or_else(|| s.dead.iter().rev().find(|d| d.id == id).map(|d| d.sex))
}

fn action_name(a: genesis_core::Action) -> &'static str {
    match a {
        genesis_core::Action::Idle => "idle",
        genesis_core::Action::Move(_) => "move",
        genesis_core::Action::Eat => "eat",
        genesis_core::Action::Drink => "drink",
        genesis_core::Action::Sleep => "sleep",
        genesis_core::Action::Rest => "rest",
        genesis_core::Action::Mate(_) => "mate",
        genesis_core::Action::Nurse(_) => "nurse",
        genesis_core::Action::Feed(_) => "feed",
        genesis_core::Action::Carry(_) => "carry",
        genesis_core::Action::PutDown => "put_down",
        genesis_core::Action::Pick(_) => "pick",
        genesis_core::Action::Drop(_) => "drop",
        genesis_core::Action::Strike { .. } => "strike",
        genesis_core::Action::Cut { .. } => "cut",
        genesis_core::Action::Break(_) => "break",
        genesis_core::Action::Place { .. } => "place",
    }
}

/// A body as it was at the end of a tick, kept for agents with a
/// critical need: the core does not keep the body of the dead.
#[derive(Clone, Copy, Debug)]
struct BodyNote {
    core: i32,
    felt: i16,
    wet: u16,
    hunger: u32,
    thirst: u32,
    /// As a child: when and by whom it was last nursed.
    nursed: Option<(Tick, EntityId)>,
}

/// A pregnant agent as she was at the end of the last tick: a birth (and
/// a death giving birth) is explained by it.
#[derive(Clone, Debug)]
struct PregnancyNote {
    conceived: Tick,
    twins: bool,
    hunger: u32,
    health: u32,
    /// Diseases with symptoms.
    sick: Vec<u16>,
    last_birth: Option<Tick>,
    births: u16,
}

/// What the simulation thread remembers between publishes.
struct LoopState {
    /// Recent infections, for the facts of a death (the server's own copy
    /// is in [`Live::history`]).
    infections: Infections,
    /// Illnesses and injuries of agents that have any, after the last
    /// tick: the core does not keep them for the dead.
    health_notes: BTreeMap<u64, Health>,
    /// Events for [`Live::history`] since the last publish.
    pending_history: Vec<Event>,
    started_tick: Tick,
    last_ate: BTreeMap<u64, Tick>,
    last_drank: BTreeMap<u64, Tick>,
    last_woke: BTreeMap<u64, Tick>,
    /// When the operator last relieved a need of an agent.
    last_tended: BTreeMap<(u64, Need), Tick>,
    /// Since when a need of an agent is critical.
    critical_since: BTreeMap<(u64, Need), Tick>,
    /// Bodies of agents with a critical need, after the last tick.
    notes: BTreeMap<u64, BodyNote>,
    /// Pregnant agents, after the last tick.
    pregnant: BTreeMap<u64, PregnancyNote>,
    water_key: WaterKey,
    water_version: u64,
    pending_events: Vec<EventOut>,
    pending_track: Vec<TrackTick>,
    pending_facts: Vec<(u64, Vec<String>)>,
    /// Decisions and causes of the ticks since the last publish.
    pending_trail: Vec<(Tick, Vec<Decision>, Vec<Cause>)>,
    speed_window: VecDeque<(Instant, Tick)>,
    last_publish: Instant,
    last_layers: Instant,
}

impl LoopState {
    fn actual_speed(&mut self, tick: Tick, paused: bool) -> f64 {
        let now = Instant::now();
        self.speed_window.push_back((now, tick));
        while self.speed_window.len() > 2 && now - self.speed_window[0].0 > Duration::from_secs(3) {
            self.speed_window.pop_front();
        }
        if paused {
            return 0.0;
        }
        let (t0, k0) = self.speed_window[0];
        let secs = (now - t0).as_secs_f64();
        if secs < 0.2 { 0.0 } else { (tick - k0) as f64 * 60.0 / secs }
    }
}

/// Steps (an agent steps in eight directions) from `(x, y)` to the
/// nearest patch within `max` that passes `hit`; 0 is the patch itself.
fn nearest(x: i32, y: i32, max: i32, mut hit: impl FnMut(i32, i32) -> bool) -> Option<i32> {
    (0..=max).find(|r| {
        (y - r..=y + r).any(|cy| {
            // Whole rows at the top and bottom, the two ends in between.
            let edge = cy == y - r || cy == y + r;
            let xs: Vec<i32> = if edge { (x - r..=x + r).collect() } else { vec![x - r, x + r] };
            xs.into_iter().any(|cx| hit(cx, cy))
        })
    })
}

/// How far around a death the nearest water and food are looked for,
/// patches: 4,8 km and 3 km.
const WATER_SEARCH: i32 = 64;
const FOOD_SEARCH: i32 = 40;

/// «До ближайшей воды было 450 м»: today's water, not the basins of the
/// wettest day.
fn water_fact(world: &World, ground: &mut Reader<'_>, x: i32, y: i32) -> String {
    let (env, now) = (world.env(), world.now());
    match nearest(x, y, WATER_SEARCH, |cx, cy| env.drinkable(now, &ground.patch(cx, cy))) {
        Some(0) => "There was water where the agent died.".to_string(),
        Some(steps) => format!("The nearest water was {} away.", text::distance(steps as u64)),
        None => format!("There was no water within {}.", text::distance(WATER_SEARCH as u64)),
    }
}

fn death_facts<B: Brain>(
    rt: &Runtime<B>,
    shared: &Shared,
    st: &LoopState,
    e: &Event,
    cause: DeathCause,
    events: &[Event],
) -> Vec<String> {
    let Some(agent) = e.agent else { return Vec::new() };
    let world = rt.world();
    // The ground around the death is read through the view's own cache.
    let mut ground = shared.ground.reader();
    let env = world.env();
    let now = world.now();
    let phys = &world.config().physiology;
    let cal = world.calendar();
    let when = |tick: Tick| text::when(&cal, tick);
    let mut facts = Vec::new();
    let Some(dead) = world.state().dead.iter().rev().find(|d| d.id == agent) else { return facts };
    let (x, y) = (dead.pos.x, dead.pos.y);
    let idx = &ground.patch(x, y);
    let v = |male: &'static str, female: &'static str| text::by_sex(Some(dead.sex), male, female);
    let memory = rt.brain().memory_summary(agent);
    // Born while watched: its whole life was seen.
    let since = if dead.born >= st.started_tick {
        "in its whole life".to_string()
    } else {
        format!("since observation began ({})", when(st.started_tick))
    };
    let last = |map: &BTreeMap<u64, Tick>, verb: &str| match map.get(&agent.0) {
        Some(at) => format!("Last {verb}: {}, {} before death.", when(*at), text::span(e.tick - at)),
        None => format!("Never {verb} {since}."),
    };
    let tended = |need: Need, what: &str| {
        st.last_tended
            .get(&(agent.0, need))
            .map(|at| format!("The operator {what}: {}, {} before death.", when(*at), text::span(e.tick - at)))
    };
    // A young child lives on its mother's milk and care.
    let young = dead.age < u64::from(world.config().catalog.life.carry_below_years) * TICKS_PER_YEAR;
    let mother_fact = || -> Option<String> {
        let mother = dead.mother?;
        let s = world.state();
        if let Some(m) = s.dead.iter().rev().find(|d| d.id == mother) {
            return Some(format!("The mother ({mother}) died {} ({}).", text::died_of(m.cause), when(m.died)));
        }
        let p = s.pos.get(mother)?;
        let d = (p.x - x).abs().max((p.y - y).abs()) as u64;
        Some(match d {
            0 => format!("The mother ({mother}) was close by."),
            _ => format!("The mother ({mother}) was {} away.", text::distance(d)),
        })
    };
    if young && matches!(cause, DeathCause::Dehydration | DeathCause::Starvation) {
        facts.extend(mother_fact());
        let fed = "breastfed";
        facts.push(match st.notes.get(&agent.0).and_then(|n| n.nursed) {
            Some((at, by)) => {
                format!("Last {fed}: {}, by {by}, {} before death.", when(at), text::span(e.tick.saturating_sub(at)))
            }
            None => format!("Never {fed} {since}."),
        });
    }
    match cause {
        DeathCause::Childbirth => facts.extend(childbirth_facts(world, st, agent, events)),
        DeathCause::Dehydration => {
            facts.push(water_fact(world, &mut ground, x, y));
            if let Some(m) = &memory {
                facts.push(format!("Water places the agent remembered: {}.", m.water_places));
            }
            facts.push(last(&st.last_drank, v("drank", "drank")));
            facts.extend(tended(Need::Thirst, "gave the agent water"));
        }
        DeathCause::Starvation => {
            let state = world.state();
            let near = nearest(x, y, FOOD_SEARCH, |cx, cy| ground.food(&env, state, now, cx, cy) > 0);
            facts.push(match near {
                Some(0) => "There was food where the agent died.".to_string(),
                Some(r) => format!("The nearest food was {} away.", text::distance(r as u64)),
                None => format!("There was no food within {}.", text::distance(FOOD_SEARCH as u64)),
            });
            if let Some(m) = &memory {
                facts.push(format!("Food places the agent remembered: {}.", m.food_places));
            }
            facts.push(last(&st.last_ate, v("ate", "ate")));
            facts.extend(tended(Need::Hunger, "fed the agent"));
        }
        DeathCause::Exhaustion => {
            facts.push(last(&st.last_woke, v("woke up", "woke up")));
            facts.extend(tended(Need::Energy, "restored the agent’s energy"));
        }
        DeathCause::Hypothermia | DeathCause::Heatstroke => {
            let cold = cause == DeathCause::Hypothermia;
            // The air at this place from midnight (or the world's start) to the death.
            let air = env.air_at(now, idx);
            let from = e.tick.saturating_sub(Tick::from(now.minute));
            let (low, high) = (from..e.tick).step_by(10).fold((air, air), |(lo, hi), tick| {
                let a = env.air_at(&world.climate().now(&cal, tick), idx);
                (lo.min(a), hi.max(a))
            });
            facts.push(format!(
                "Air at the moment of death: {}, weather: {}; since the start of the day from {} to {}.",
                text::temp(air),
                text::weather(now.weather),
                text::temp(low),
                text::temp(high)
            ));
            if let Some(b) = st.notes.get(&agent.0) {
                facts.push(format!(
                    "Before death: body {}, felt {}.",
                    text::temp(b.core / 100),
                    text::temp(i32::from(b.felt))
                ));
                if cold && b.hunger >= phys.critical_level {
                    let h = text::need_percent(b.hunger);
                    facts.push(format!("Hunger before death: {h}; a hungry body shivers less and cools faster."));
                }
                if !cold && b.thirst >= phys.critical_level {
                    let h = text::need_percent(b.thirst);
                    facts.push(format!("Thirst before death: {h}; without water sweat hardly cools."));
                }
                if b.wet >= 500 {
                    facts.push("The body was wet (from rain or water).".to_string());
                }
            }
            if env.water_depth(now, idx) > 0 {
                facts.push("The agent stood in water.".to_string());
            }
            if cold {
                let around = world.state().pos.iter().filter(|(_, p)| (p.x - x).abs() <= 1 && (p.y - y).abs() <= 1);
                facts.push(format!("Other agents nearby (within 75\u{a0}m): {}.", around.count()));
            } else {
                facts.push(if env.shade(idx) > 0 {
                    "The agent was in the shade of trees.".to_string()
                } else {
                    "There was no shade where the agent died.".to_string()
                });
                facts.push(water_fact(world, &mut ground, x, y));
            }
            let (need, what) = if cold { (Need::Cold, "warmed the agent") } else { (Need::Heat, "cooled the agent") };
            if let Some(from) = st.critical_since.get(&(agent.0, need)) {
                let how_long = text::span(e.tick - from);
                facts.push(if cold {
                    format!("Hypothermia lasted {how_long}.")
                } else {
                    format!("Overheating lasted {how_long}.")
                });
            }
            facts.extend(tended(need, what));
        }
        DeathCause::Illness | DeathCause::Injury => {
            let health = st.health_notes.get(&agent.0);
            facts.extend(health_facts(world, &st.infections, health, e.tick, dead.sex));
            if cause == DeathCause::Injury && health.and_then(|h| h.injury).is_some() {
                facts.push(
                    "A fresh severe wound (over 50\u{a0}%) bleeds: health drains until it begins to heal; \
                     in sleep and rest a wound heals twice as fast."
                        .to_string(),
                );
            }
            if let Some(b) = st.notes.get(&agent.0) {
                if b.hunger >= genesis_core::health::HUNGRY {
                    let h = text::need_percent(b.hunger);
                    facts.push(format!(
                        "Hunger before death: {h}; for a hungry body disease is harder and wounds heal more slowly."
                    ));
                }
                if b.thirst >= phys.critical_level {
                    facts.push(format!("Thirst before death: {}.", text::need_percent(b.thirst)));
                }
            }
            if dead.age >= world.config().catalog.life.stages.elder_ticks() {
                facts.push("From 45 years diseases are harder and immunity after them is shorter.".to_string());
            }
            facts.push(last(&st.last_ate, v("ate", "ate")));
            facts.push(last(&st.last_drank, v("drank", "drank")));
        }
        DeathCause::OldAge => {
            facts.push("Death of old age: from 45 years the chance of dying grows every year.".to_string());
            // Daily hazard (ppm) as a yearly chance.
            let life = &world.config().catalog.life;
            let daily = f64::from(genesis_core::lifecycle::old_age_hazard(dead.age, life)) / 1e6;
            let yearly = (1.0 - (1.0 - daily).powi(365)) * 100.0;
            let yearly = match yearly {
                y if y < 1.0 => "under 1\u{a0}%".to_string(),
                y if y >= 99.5 => "over 99\u{a0}%".to_string(),
                y => format!("about {}\u{a0}%", y.round()),
            };
            facts.push(format!("At {} the chance of dying of old age is {yearly} a year.", text::age(dead.age)));
            let max = genesis_core::lifecycle::max_health(dead.age, phys, life);
            facts.push(format!("Most health possible at this age: {}.", text::need_percent(max)));
            facts.extend(health_facts(world, &st.infections, st.health_notes.get(&agent.0), e.tick, dead.sex));
        }
    }
    facts.push(format!("Age: {}.", text::age(dead.age)));
    facts
}

/// «сын — агент A14»: the children born to `mother` among `events`.
fn born_to(mother: EntityId, events: &[Event]) -> Vec<(EntityId, Sex)> {
    events
        .iter()
        .filter_map(|x| match x.kind {
            EventKind::Born { mother: m, sex, .. } if m == mother => Some((x.agent?, sex)),
            _ => None,
        })
        .collect()
}

/// «около 2,1 %», «около 35 %»: a chance in ppm.
fn chance_text(ppm: u64) -> String {
    match ppm {
        0 => "0\u{a0}%".to_string(),
        p if p < 1000 => "under 0.1\u{a0}%".to_string(),
        p if p < 100_000 => format!("about {}.{}\u{a0}%", p / 10_000, p / 1000 % 10),
        p => format!("about {}\u{a0}%", (p + 5000) / 10_000),
    }
}

/// Why a mother died giving birth: the children, and what made the birth
/// harder, as she was just before it.
fn childbirth_facts(world: &World, st: &LoopState, mother: EntityId, events: &[Event]) -> Vec<String> {
    let life = &world.config().catalog.life;
    let mut facts = Vec::new();
    let children: Vec<String> = born_to(mother, events)
        .iter()
        .map(|(c, sex)| format!("{} {c}", text::by_sex(Some(*sex), "son", "daughter")))
        .collect();
    match children.len() {
        0 => {}
        1 => facts.push(format!("Birth: {}.", children[0])),
        _ => facts.push(format!("Twin birth: {}.", children.join(", "))),
    }
    facts.push(
        "Death in childbirth: birth is harder for very young and older mothers, for the ill and the hungry, and with twins."
            .to_string(),
    );
    let Some(n) = st.pregnant.get(&mother.0) else { return facts };
    let age = world.state().dead.iter().rev().find(|d| d.id == mother).map_or(0, |d| d.age);
    let years = age / TICKS_PER_YEAR;
    if years < u64::from(life.maternal_young_years) {
        let y = life.maternal_young_years;
        facts.push(format!("Mother’s age {}: under {y} years birth is more dangerous.", text::age(age)));
    }
    if years > u64::from(life.maternal_old_years) {
        let y = life.maternal_old_years;
        facts.push(format!("Mother’s age {}: after {y} years birth is more dangerous.", text::age(age)));
    }
    let catalog = &world.config().catalog;
    if !n.sick.is_empty() {
        let names: Vec<&str> = n.sick.iter().map(|d| text::disease_name(catalog, *d)).collect();
        facts.push(format!("The mother was ill: {}; birth is more dangerous when ill.", names.join(", ")));
    }
    let starving = n.hunger >= life.maternal_starving_hunger;
    if starving {
        facts.push(format!("Mother’s hunger: {}; birth is more dangerous when hungry.", text::need_percent(n.hunger)));
    }
    if n.twins {
        facts.push("Twins: a twin birth is more dangerous.".to_string());
    }
    let ppm = genesis_core::reproduction::maternal_death_ppm(life, years, !n.sick.is_empty(), n.hunger, n.twins);
    facts.push(format!("Chance of dying in such a birth: {}.", chance_text(ppm)));
    if n.health <= life.birth_health {
        facts.push(format!(
            "The birth took the mother’s last strength: health was {}, and a birth takes {}.",
            text::need_percent(n.health),
            text::need_percent(life.birth_health)
        ));
    }
    facts
}

/// Facts of a birth (the child's `born` event): the parents, the
/// pregnancy, twins, the mother's earlier births and her state.
fn birth_facts(world: &World, st: &LoopState, e: &Event, events: &[Event]) -> Vec<String> {
    let EventKind::Born { mother, father, .. } = e.kind else { return Vec::new() };
    let (Some(child), s) = (e.agent, world.state()) else { return Vec::new() };
    let cal = world.calendar();
    let when = |tick: Tick| text::when(&cal, tick);
    let life = &world.config().catalog.life;
    let catalog = &world.config().catalog;
    let who = |id: EntityId| -> String {
        if let Some(l) = s.life.get(id) {
            return format!("{id}, {}", text::age(l.age(e.tick)));
        }
        match s.dead.iter().rev().find(|d| d.id == id) {
            Some(d) if d.died < e.tick => format!(
                "{id} ({} {}, {} before the birth)",
                text::by_sex(Some(d.sex), "died", "died"),
                when(d.died),
                text::span(e.tick - d.died)
            ),
            Some(d) => format!("{id}, {}", text::age(d.age)),
            None => format!("{id}"),
        }
    };
    let mut facts = vec![format!("Mother {}; father {}.", who(mother), who(father))];
    let note = st.pregnant.get(&mother.0);
    if let Some(n) = note {
        let days = (e.tick - n.conceived) / TICKS_PER_DAY;
        facts.push(format!("The pregnancy lasted {}: conception {}.", text::days(days), when(n.conceived)));
    }
    let with = "together with it";
    for (other, osex) in born_to(mother, events).into_iter().filter(|(c, _)| *c != child) {
        let word = text::by_sex(Some(osex), "a brother was born", "a sister was born");
        facts.push(format!("Twins: {with} {word}, {other}."));
    }
    if let Some(n) = note {
        facts.push(match n.last_birth {
            None => "This is the mother’s first birth.".to_string(),
            Some(b) => format!(
                "This is the mother’s birth number {}; the previous one was {}, {} ago.",
                n.births + 1,
                text::day(&cal.time(b)),
                text::age_long(e.tick - b)
            ),
        });
        if n.hunger >= life.maternal_starving_hunger {
            facts.push(format!("The mother was hungry at the birth: hunger {}.", text::need_percent(n.hunger)));
        }
        if !n.sick.is_empty() {
            let names: Vec<&str> = n.sick.iter().map(|d| text::disease_name(catalog, *d)).collect();
            facts.push(format!("The mother was ill at the birth: {}.", names.join(", ")));
        }
    }
    let died = events
        .iter()
        .any(|x| x.agent == Some(mother) && matches!(x.kind, EventKind::Died { cause: DeathCause::Childbirth, .. }));
    if died {
        facts.push("The mother died in childbirth.".to_string());
    }
    if let Some(l) = s.life.get(child) {
        facts.push(format!("Generation: {} (0 for the founders).", l.generation));
    }
    facts
}

/// Facts about the illnesses and the injury of an agent that just died.
fn health_facts(world: &World, infections: &Infections, health: Option<&Health>, died: Tick, sex: Sex) -> Vec<String> {
    let mut facts = Vec::new();
    let Some(h) = health else { return facts };
    let v = |male: &'static str, female: &'static str| text::by_sex(Some(sex), male, female);
    let caught = v("Infected", "Infected");
    let catalog = &world.config().catalog;
    let cal = world.calendar();
    let when = |tick: Tick| text::when(&cal, tick);
    for ill in &h.illnesses {
        let name = text::disease_name(catalog, ill.disease);
        match ill.stage {
            Stage::Sick { since, severity, .. } => facts.push(format!(
                "Disease: {name}, severity {}; {} {}, {} before death.",
                text::permille(severity),
                v("fell ill", "fell ill"),
                when(since),
                text::span(died - since)
            )),
            Stage::Incubating { .. } => facts.push(format!("{}: {name}, no symptoms yet.", v("Infected", "Infected"))),
            Stage::Immune { .. } => continue,
        }
        if let Some(i) = infections.get(ill.infected.0) {
            let at = when(i.tick);
            facts.push(match i.via {
                Transmission::Contact => match i.from {
                    Some(from) => format!("{caught} {at}: from agent A{from}."),
                    None => format!("{caught} {at}: from another agent."),
                },
                Transmission::Water => format!("{caught} {at}: from stagnant water."),
                Transmission::Food { species } => {
                    let plant = catalog.plant(species).map_or("plant", |p| text::en(&p.name));
                    format!("{} {at}: {} {plant}.", v("Poisoned", "Poisoned"), v("ate", "ate"))
                }
                Transmission::Wound => format!("The wound became infected {at}."),
                Transmission::Environment => {
                    format!(
                        "{caught} {at}: not from another agent, {}.",
                        v("caught from the surroundings", "caught from the surroundings")
                    )
                }
                Transmission::Operator => format!("{caught} {at}: by operator command."),
            });
        }
    }
    if let Some(inj) = h.injury {
        let now = inj.severity_at(died);
        facts.push(format!(
            "Wound: severity {} (before death {}); {} {}, {} before death.",
            text::permille(inj.severity),
            text::permille(now),
            v("injured", "injured"),
            when(inj.since),
            text::span(died - inj.since)
        ));
    }
    facts
}

fn after_tick<B: Brain>(rt: &Runtime<B>, shared: &Shared, st: &mut LoopState, events: &[Event]) {
    for c in rt.last_commands() {
        let WorldCommand::TendAgent { agent, need } = c.command else { continue };
        let applied = events
            .iter()
            .find(|e| matches!(e.kind, EventKind::CommandApplied { command_id, .. } if command_id == c.id));
        if let Some(e) = applied {
            st.last_tended.insert((agent.0, need), e.tick);
        }
    }
    for e in events {
        let agent = e.agent.map(|a| a.0);
        match (&e.kind, agent) {
            (EventKind::Ate { .. }, Some(a)) => {
                st.last_ate.insert(a, e.tick);
            }
            (EventKind::Drank, Some(a)) => {
                st.last_drank.insert(a, e.tick);
            }
            (EventKind::WokeUp { .. }, Some(a)) => {
                st.last_woke.insert(a, e.tick);
            }
            (EventKind::NeedCritical { need }, Some(a)) => {
                st.critical_since.insert((a, *need), e.tick);
            }
            (EventKind::NeedRelieved { need }, Some(a)) => {
                st.critical_since.remove(&(a, *need));
            }
            (EventKind::Infected { .. }, _) => st.infections.push(e),
            (EventKind::Died { cause, .. }, Some(a)) => {
                let facts = death_facts(rt, shared, st, e, *cause, events);
                st.pending_facts.push((e.id.0, facts));
                st.critical_since.retain(|(id, _), _| *id != a);
            }
            (EventKind::Born { .. }, Some(_)) => {
                let facts = birth_facts(rt.world(), st, e, events);
                st.pending_facts.push((e.id.0, facts));
            }
            _ => {}
        }
        if e.kind.importance() >= 1 {
            let world = rt.world();
            let sex = e.agent.and_then(|a| sex_in(world, a));
            st.pending_events.push(event_out(&world.calendar(), &world.config().catalog, e, sex, shared.start));
        }
        if crate::history::wanted(e) {
            st.pending_history.push(e.clone());
        }
    }
    st.pending_trail.push((rt.world().tick() - 1, rt.last_decisions().to_vec(), rt.last_causes().to_vec()));
    // Bodies of agents in danger or unwell, and their illnesses, for the
    // facts of a death on a later tick.
    let state = rt.world().state();
    st.notes.retain(|id, _| state.body.contains(EntityId(*id)));
    st.health_notes.retain(|id, _| state.health.contains(EntityId(*id)));
    for (id, b) in state.body.iter() {
        let health = state.health.get(id).filter(|h| h.needs_healing());
        if b.critical.iter().any(Option::is_some) || health.is_some() {
            let nursed = state.reproduction.get(id).and_then(|r| r.nursed);
            let note = BodyNote { core: b.core, felt: b.felt, wet: b.wet, hunger: b.hunger, thirst: b.thirst, nursed };
            st.notes.insert(id.0, note);
        } else {
            st.notes.remove(&id.0);
        }
        match health {
            Some(h) => {
                if st.health_notes.get(&id.0) != Some(h) {
                    st.health_notes.insert(id.0, h.clone());
                }
            }
            None => {
                st.health_notes.remove(&id.0);
            }
        }
    }
    st.pregnant = pregnancy_notes(state);
    st.pending_track.push(track_tick(rt));
}

/// Every pregnant agent as she is now.
fn pregnancy_notes(state: &genesis_core::WorldState) -> BTreeMap<u64, PregnancyNote> {
    let mut out = BTreeMap::new();
    for (id, r) in state.reproduction.iter() {
        let (Some(p), Some(b)) = (&r.pregnancy, state.body.get(id)) else { continue };
        let sick = state.health.get(id).map_or_else(Vec::new, |h| {
            h.illnesses.iter().filter(|i| matches!(i.stage, Stage::Sick { .. })).map(|i| i.disease).collect()
        });
        let note = PregnancyNote {
            conceived: p.conceived,
            twins: p.twins,
            hunger: b.hunger,
            health: b.health,
            sick,
            last_birth: r.last_birth,
            births: r.births,
        };
        out.insert(id.0, note);
    }
    out
}

/// Where every living agent stands now, labelled like the frame: with
/// the number of ticks done.
fn track_tick<B: Brain>(rt: &Runtime<B>) -> TrackTick {
    let state = rt.world().state();
    let agents = state
        .pos
        .iter()
        .map(|(id, p)| {
            let asleep = matches!(state.activity.get(id), Some(Activity::Asleep { .. }));
            let h = state.health.get(id);
            let carried = state.reproduction.get(id).is_some_and(|r| r.carried_by.is_some());
            let flags = (u8::from(asleep) * TRACK_ASLEEP)
                | (u8::from(h.is_some_and(Health::is_sick)) * TRACK_SICK)
                | (u8::from(h.is_some_and(|h| h.injury.is_some())) * TRACK_INJURED)
                | (u8::from(carried) * TRACK_CARRIED);
            (id.0, p.x, p.y, flags)
        })
        .collect();
    TrackTick { tick: rt.world().tick(), agents }
}

fn publish<B: Brain>(rt: &Runtime<B>, shared: &Shared, st: &mut LoopState, control: Control) {
    let world = rt.world();
    let state = world.state();
    let tick = world.tick();
    let decisions: BTreeMap<u64, &'static str> =
        rt.last_decisions().iter().map(|d| (d.agent.0, action_name(d.action))).collect();
    // The causes come in the order of the decisions, or not at all.
    let causes: BTreeMap<u64, Cause> = if rt.last_causes().len() == rt.last_decisions().len() {
        rt.last_decisions().iter().zip(rt.last_causes()).map(|(d, c)| (d.agent.0, *c)).collect()
    } else {
        BTreeMap::new()
    };
    let cal = world.calendar();
    let sim = cal.time(tick);
    let catalog = &world.config().catalog;
    let lh = &catalog.life;
    let agents: Vec<AgentFrame> = state
        .body
        .iter()
        .filter_map(|(id, b)| {
            let p = state.pos.get(id)?;
            let asleep = matches!(state.activity.get(id), Some(Activity::Asleep { .. }));
            let levels = [
                ("hunger", b.hunger),
                ("thirst", b.thirst),
                ("energy", NEED_MAX - b.energy),
                ("cold", b.level(Need::Cold)),
                ("heat", b.level(Need::Heat)),
            ];
            let need = levels.iter().filter(|(_, v)| *v >= NEED_MAX / 2).max_by_key(|(_, v)| *v).map(|(n, _)| *n);
            // Before the first tick of a launch there are no decisions yet.
            let fallback = if asleep { "sleep" } else { "idle" };
            let life = state.life.get(id);
            let repro = state.reproduction.get(id);
            let age = life.map_or(0, |l| l.age(tick));
            let young = age < u64::from(lh.stages.adolescent) * TICKS_PER_YEAR;
            Some(AgentFrame {
                id: id.0,
                x: p.x,
                y: p.y,
                asleep,
                action: decisions.get(&id.0).copied().unwrap_or(fallback),
                hunger: b.hunger,
                thirst: b.thirst,
                energy: b.energy,
                health: b.health,
                health_max: life.map_or(NEED_MAX, |l| genesis_core::reproduction::max_health(world.config(), l, tick)),
                need,
                marks: state.health.get(id).map_or(0, |h| marks(h, catalog, tick)),
                sex: text::sex_id(life.map_or(Sex::Male, |l| l.sex)),
                stage: text::life_stage(lh.stages.of_age(age)).0,
                size: lh.size(age).min(1000) as u16,
                carried_by: repro.and_then(|r| r.carried_by).map(|c| c.0),
                carrying: repro.and_then(|r| r.carrying).map(|c| c.0),
                pregnant: repro.is_some_and(|r| r.pregnancy.is_some()),
                mother: life.filter(|_| young).and_then(|l| l.mother).map(|m| m.0),
                pregnancy_visible: repro
                    .and_then(|r| r.pregnancy.as_ref())
                    .is_some_and(|p| p.day(tick) >= u64::from(lh.pregnancy_visible_days)),
                age_days: age / TICKS_PER_DAY,
                why: causes.get(&id.0).map(|c| c.rule.id()),
                why_text: causes.get(&id.0).map(|c| c.rule.text()),
            })
        })
        .collect();
    let (requested, max) = match control.pace {
        Pace::Max => (0.0, true),
        Pace::Speed(s) => (s, false),
    };
    // The water of the map changes at most once a day.
    let now = world.now();
    let key = water_key(now);
    let water_changed = key != st.water_key;
    if water_changed {
        st.water_key = key;
        st.water_version += 1;
    }
    let frame = Frame {
        instance: shared.info.instance.clone(),
        tick,
        time: TimeOut { year: sim.year, day: sim.day_of_year, hour: sim.hour, minute: sim.minute },
        time_text: text::when(&cal, tick),
        date: date_out(&cal, tick),
        weather: weather_out(now),
        water: water_out(now, st.water_version),
        paused: control.paused,
        speed: SpeedOut { requested, max, actual: st.actual_speed(tick, control.paused) },
        alive: world.alive(),
        dead: state.dead.len(),
        agents,
        last_link: rt.last_link().map(|l| LinkOut { segment: l.segment, hash: hex(&l.link) }),
        // Set below, from the ground as handed over.
        map: Default::default(),
    };
    let mut frame = frame;

    // The ground is handed over once a second, and at once when the
    // water of the day changes.
    let ground_due = water_changed || st.last_layers.elapsed() >= LAYERS_EVERY;
    if ground_due {
        st.last_layers = Instant::now();
    }

    let mut live = shared.live();
    if ground_due {
        // Raw state only: the tick, the weather of the tick and what is
        // stored of each chunk. No ground is read or made here, and the
        // world's cache of generated ground is not asked: the server
        // values the chunks of each request itself.
        live.ground.take(state, now);
        live.water_version = st.water_version as u32;
        live.water_key = key;
    }
    frame.map = live.ground.frame_map();
    for e in st.pending_events.drain(..) {
        live.push_event(e);
    }
    for t in st.pending_track.drain(..) {
        live.push_track(t);
    }
    for (id, facts) in st.pending_facts.drain(..) {
        live.facts.insert(id, facts);
    }
    for (t, decisions, causes) in st.pending_trail.drain(..) {
        live.decisions.push(t, &decisions, &causes);
    }
    if live.day_marks.len() != rt.day_marks().len() {
        live.day_marks = rt.day_marks().to_vec();
    }
    let kept = live.stats.len();
    let new_days = rt.day_stats().get(kept..).unwrap_or_default();
    live.stats.extend_from_slice(new_days);
    live.history.families.sync(state);
    live.history.feed(&st.pending_history, new_days);
    st.pending_history.clear();
    live.health = state
        .health
        .iter()
        .filter(|(_, h)| !h.illnesses.is_empty() || h.injury.is_some())
        .map(|(id, h)| (id.0, h.clone()))
        .collect();
    // Agent details: living ones fresh, the dead marked once.
    let phys = &world.config().physiology;
    let sex_of = |id: u64| {
        let id = EntityId(id);
        state.life.get(id).map(|l| l.sex).or_else(|| state.dead.iter().rev().find(|d| d.id == id).map(|d| d.sex))
    };
    for a in &frame.agents {
        let id = EntityId(a.id);
        let life = state.life.get(id);
        let born = life.map_or(0, |l| l.born);
        let body = state.body.get(id);
        let health = state.health.get(id);
        let fever = health.map_or(0, |h| h.fever(&world.config().catalog));
        let feels = body.map(|b| text::feels(b.core, b.felt, fever, phys));
        let age = life.map_or(0, |l| l.age(tick));
        let (stage, stage_text) = text::life_stage(LifeStage::of_age(age, &lh.stages));
        let sex = life.map_or(Sex::Male, |l| l.sex);
        let memory = rt.brain().memory_summary(id);
        let detail = AgentDetail {
            id: a.id,
            alive: true,
            x: a.x,
            y: a.y,
            asleep: a.asleep,
            hunger: Some(a.hunger),
            thirst: Some(a.thirst),
            energy: Some(a.energy),
            health: a.health,
            health_max: a.health_max,
            action: Some(a.action),
            action_text: Some(text::action_text(a.action)),
            core_temp: body.map(|b| b.core_temp()),
            felt_temp: body.map(|b| b.felt),
            wet: body.map(|b| b.wet),
            feels: feels.map(|f| f.0),
            feels_text: feels.map(|f| f.1),
            born_tick: born,
            age_text: text::age(age),
            age_days: age / TICKS_PER_DAY,
            age_years: age / TICKS_PER_YEAR,
            life_stage: stage,
            life_stage_text: stage_text,
            life_text: text::person(sex, age, &lh.stages),
            sex: text::sex_id(sex),
            generation: life.map(|l| l.generation),
            family: None,
            reproduction: state.reproduction.get(id).map(|r| reproduction_out(r, lh, tick)),
            condition: Some(condition_out(health.unwrap_or(&Health::default()), catalog, &cal, tick)),
            camp: memory.as_ref().and_then(|m| camp_out(m, shared.start)),
            memory: memory.map(|m| memory_out(&shared.info.plants, catalog, &cal, &live.history, a.id, m, &sex_of)),
            recent_events: Vec::new(),
            death: None,
        };
        live.agents.insert(a.id, detail);
    }
    for d in &state.dead {
        let known_dead = live.agents.get(&d.id.0).is_some_and(|a| !a.alive);
        if known_dead {
            continue;
        }
        let (code, _) = text::death_cause(d.cause);
        let text = live
            .by_agent
            .get(&d.id.0)
            .and_then(|l| l.iter().rev().find(|e| e.kind == "died"))
            .map(|e| e.text.clone())
            .unwrap_or_else(|| format!("{} died", d.id));
        // Not seen alive in this launch: what is not known stays unknown.
        let entry = live.agents.entry(d.id.0).or_insert_with(|| AgentDetail {
            id: d.id.0,
            alive: false,
            x: d.pos.x,
            y: d.pos.y,
            asleep: false,
            hunger: None,
            thirst: None,
            energy: None,
            health: 0,
            health_max: NEED_MAX,
            action: None,
            action_text: None,
            core_temp: None,
            felt_temp: None,
            wet: None,
            feels: None,
            feels_text: None,
            born_tick: d.born,
            age_text: String::new(),
            age_days: 0,
            age_years: 0,
            life_stage: "adult",
            life_stage_text: "adult",
            life_text: String::new(),
            sex: text::sex_id(d.sex),
            generation: Some(d.generation),
            family: None,
            reproduction: None,
            condition: None,
            memory: None,
            camp: None,
            recent_events: Vec::new(),
            death: None,
        });
        // The core does not keep the body of the dead; the last published
        // one may be from well before the death.
        entry.alive = false;
        entry.x = d.pos.x;
        entry.y = d.pos.y;
        entry.asleep = false;
        entry.hunger = None;
        entry.thirst = None;
        entry.energy = None;
        entry.health = 0;
        entry.action = None;
        entry.action_text = None;
        entry.core_temp = None;
        entry.felt_temp = None;
        entry.wet = None;
        entry.feels = None;
        entry.feels_text = None;
        entry.age_text = text::age(d.age);
        let (stage, stage_text) = text::life_stage(LifeStage::of_age(d.age, &lh.stages));
        entry.age_days = d.age / TICKS_PER_DAY;
        entry.age_years = d.age / TICKS_PER_YEAR;
        entry.life_stage = stage;
        entry.life_stage_text = stage_text;
        entry.life_text = text::person(d.sex, d.age, &lh.stages);
        entry.sex = text::sex_id(d.sex);
        entry.generation = Some(d.generation);
        entry.reproduction = None;
        entry.camp = None;
        entry.condition = None;
        entry.death = Some(DeathOut { tick: d.died, cause: code, text });
    }
    live.regrowth_percent = state.regrowth_percent;
    live.frame = frame;
    drop(live);
    st.last_publish = Instant::now();
    shared.notify.send_modify(|v| *v += 1);
}

/// «A14», «A14 и A15», «A14, A15 и A16».
fn names(ids: &[EntityId]) -> String {
    let all: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
    match all.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// Pregnancy, milk and carrying of a living agent, in neutral words.
pub fn reproduction_out(r: &genesis_core::Reproduction, lh: &genesis_core::LifeHistory, tick: Tick) -> ReproductionOut {
    let mut texts = Vec::new();
    let pregnancy = r.pregnancy.as_ref().map(|p| {
        let day = p.day(tick);
        let felt = day >= u64::from(lh.pregnancy_felt_days);
        let visible = day >= u64::from(lh.pregnancy_visible_days);
        let months = (day + 15) / 30;
        let mut text = match (day, months) {
            (0, _) => "pregnant, less than a day".to_string(),
            (d, 0) => format!("pregnant, {}", text::days(d)),
            (_, m) => format!("pregnant, about {m} {}", text::plural(m, "month", "months", "months")),
        };
        if p.twins {
            text.push_str(", twins");
        }
        if !felt {
            text.push_str("; she does not feel it yet");
        } else if !visible {
            text.push_str("; not yet visible to others");
        }
        texts.push(text.clone());
        PregnancyOut {
            conceived_tick: p.conceived,
            day,
            due_tick: p.due,
            father: p.father.0,
            twins: p.twins,
            felt,
            visible,
            event: p.event.0,
            text,
        }
    });
    let lactating = r.is_lactating();
    if lactating && !r.nursing.is_empty() {
        texts.push(format!("breastfeeds {}", names(&r.nursing)));
    }
    if let Some(c) = r.carrying {
        texts.push(format!("carries {c}"));
    }
    if let Some(c) = r.carried_by {
        texts.push(format!("carried by {c}"));
    }
    let recent = r.nursed.filter(|(at, _)| !r.weaned && tick.saturating_sub(*at) <= TICKS_PER_DAY);
    if let Some((_, by)) = recent {
        texts.push(format!("breastfed by {by}"));
    }
    ReproductionOut {
        pregnancy,
        lactating,
        nursing: if lactating { r.nursing.iter().map(|c| c.0).collect() } else { Vec::new() },
        carrying: r.carrying.map(|c| c.0),
        carried_by: r.carried_by.map(|c| c.0),
        nursed_by: r.nursed.map(|n| n.1.0),
        nursed_tick: r.nursed.map(|n| n.0),
        weaned: r.weaned,
        births: u32::from(r.births),
        last_birth_tick: r.last_birth,
        texts,
    }
}

/// Health marks of a frame entry (see [`MARK_SICK`]).
pub fn marks(h: &Health, catalog: &Catalog, tick: Tick) -> u8 {
    let infectious = h.illnesses.iter().any(|i| {
        catalog.disease(i.disease).is_some_and(genesis_core::Disease::contagious) && h.infectious(i.disease, tick)
    });
    let incubating = h.illnesses.iter().any(|i| matches!(i.stage, Stage::Incubating { .. }));
    (u8::from(h.is_sick()) * MARK_SICK)
        | (u8::from(h.visibly_ill()) * MARK_LOOKS_ILL)
        | (u8::from(h.injury.is_some()) * MARK_INJURED)
        | (u8::from(infectious) * MARK_INFECTIOUS)
        | (u8::from(incubating) * MARK_INCUBATING)
}

/// Can pass `disease` on at `tick`: infectious with a contagious disease.
fn infectious_with(h: &Health, catalog: &Catalog, disease: u16, tick: Tick) -> bool {
    catalog.disease(disease).is_some_and(genesis_core::Disease::contagious) && h.infectious(disease, tick)
}

/// «3-й день из ~6», for an illness `since`..`until` at `tick`.
fn illness_out(ill: &genesis_core::Illness, h: &Health, catalog: &Catalog, tick: Tick) -> Option<IllnessOut> {
    let d = catalog.disease(ill.disease);
    let infectious = infectious_with(h, catalog, ill.disease, tick);
    let mut out = IllnessOut {
        disease: ill.disease,
        id: d.map_or_else(String::new, |d| d.id.clone()),
        name: text::disease_name(catalog, ill.disease).to_string(),
        stage: "incubating",
        onset_tick: None,
        since_tick: None,
        until_tick: None,
        severity: None,
        day: None,
        days: None,
        infectious,
        infected_event: ill.infected.0,
        fell_ill_event: ill.fell_ill.map(|e| e.0),
        text: String::new(),
    };
    match ill.stage {
        Stage::Incubating { onset_at, .. } => {
            out.onset_tick = Some(onset_at);
            out.text = if infectious { "incubating, already infectious".into() } else { "incubating".into() };
        }
        Stage::Sick { since, until, severity } => {
            let day = tick.saturating_sub(since) / TICKS_PER_DAY + 1;
            out.stage = "sick";
            out.since_tick = Some(since);
            out.severity = Some(severity);
            out.day = Some(day);
            if until == Tick::MAX {
                out.text = format!("ill, day {day}; ends when the wound heals");
            } else {
                let days = (until - since).div_ceil(TICKS_PER_DAY).max(day);
                out.until_tick = Some(until);
                out.days = Some(days);
                out.text = format!("ill, day {day} of ~{days}");
            }
        }
        Stage::Immune { .. } => return None,
    }
    Some(out)
}

/// The health of a living agent, as the observer sees it.
pub fn condition_out(h: &Health, catalog: &Catalog, cal: &Calendar, tick: Tick) -> ConditionOut {
    let f = h.feeling(catalog, tick);
    let illnesses: Vec<IllnessOut> = h.illnesses.iter().filter_map(|i| illness_out(i, h, catalog, tick)).collect();
    let immunities = h
        .illnesses
        .iter()
        .filter_map(|i| match i.stage {
            Stage::Immune { until } => Some(ImmunityOut {
                disease: i.disease,
                id: catalog.disease(i.disease).map_or_else(String::new, |d| d.id.clone()),
                name: text::disease_name(catalog, i.disease).to_string(),
                until_tick: until,
                text: format!("immune until {}", text::day(&cal.time(until))),
            }),
            _ => None,
        })
        .collect();
    let injury = h.injury.map(|i| {
        let left = i.heals_at.saturating_sub(tick);
        let days_left = (left + TICKS_PER_DAY / 2) / TICKS_PER_DAY;
        // Inflamed only once the wound infection shows; before that it incubates.
        let festers = h.illnesses.iter().any(|ill| {
            matches!(ill.stage, Stage::Sick { .. })
                && catalog.disease(ill.disease).is_some_and(|d| d.kind == DiseaseKind::WoundInfection)
        });
        let what = if festers {
            "the wound is inflamed"
        } else if i.infected {
            "the wound is infected"
        } else {
            "wound"
        };
        let when = match days_left {
            0 => "will heal soon".to_string(),
            n => format!("will heal in about {}", text::days(n)),
        };
        InjuryOut {
            severity: i.severity,
            severity_now: i.severity_at(tick),
            since_tick: i.since,
            heals_tick: i.heals_at,
            days_left,
            infected: i.infected,
            event: i.event.0,
            text: format!("{what}, {when}"),
        }
    });
    let names = |stage: &str| -> Vec<&str> {
        illnesses.iter().filter(|i| i.stage == stage).map(|i| i.name.as_str()).collect::<Vec<_>>()
    };
    let mut parts = Vec::new();
    let sick = names("sick");
    if !sick.is_empty() {
        parts.push(format!("ill: {}", sick.join(", ")));
    }
    let incubating = names("incubating");
    if !incubating.is_empty() {
        parts.push(format!("infected: {}, no symptoms yet", incubating.join(", ")));
    }
    if h.injury.is_some() {
        parts.push("injured".to_string());
    }
    let text = if parts.is_empty() { "healthy".to_string() } else { parts.join("; ") };
    let m = marks(h, catalog, tick);
    ConditionOut {
        malaise: f.malaise,
        pain: f.pain,
        nausea: f.nausea,
        fever: f.fever,
        sick: m & MARK_SICK != 0,
        looks_ill: m & MARK_LOOKS_ILL != 0,
        infectious: m & MARK_INFECTIOUS != 0,
        illnesses,
        immunities,
        injury,
        text,
    }
}

/// «после отравления 14 июня, 1-й год»: what made the agent sick at
/// `tick`, as the observer knows it.
fn after_sick(catalog: &Catalog, cal: &Calendar, illness: Option<u16>, tick: Tick) -> String {
    let date = text::day(&cal.time(tick));
    match illness.and_then(|d| catalog.disease(d)) {
        Some(d) if d.kind == DiseaseKind::Poisoning => format!("after poisoning {date}"),
        Some(d) => format!("after illness ({}) {date}", text::en(&d.name)),
        None => format!("after it felt sick {date}"),
    }
}

/// The camp of an agent, from the summary of its brain.
///
/// Brain v16 remembers a camp from its first decision; a brain without
/// one gives `None`. The brain's own `CampMemory::describe()` names the
/// place by the numbers of its patch: the page tells places from the
/// start, so the text is made by [`camp_from`], with the view's own words
/// for why the camp does not hold the agent now.
pub fn camp_out(m: &genesis_brain::MemorySummary, start: Pos) -> Option<CampOut> {
    let c = m.camp.as_ref()?;
    let why = c.released.map(|r| match r {
        genesis_brain::CampRelease::Lean => "after a hungry month it looks for a new place",
        genesis_brain::CampRelease::Alone => "was left alone and looks for the others",
    });
    Some(camp_from(c.x, c.y, c.nights, c.lean_nights, why, start))
}

/// The camp of an agent as the card shows it: «стоянка: 2,1 км к востоку,
/// 900 м к северу от старта; ночей там — 12; голодных ночей из последних
/// 30 — 3», then `note` (why the camp does not hold the agent now), if any.
pub fn camp_from(x: i32, y: i32, nights: u32, lean_nights: u32, note: Option<&str>, start: Pos) -> CampOut {
    let mut text = format!(
        "camp: {}; nights there: {nights}; hungry nights of the last 30: {lean_nights}",
        text::place(x, y, start)
    );
    if let Some(note) = note {
        text.push_str("; ");
        text.push_str(note);
    }
    CampOut { x, y, nights, lean_nights, text }
}

/// How long before the nausea an illness may have begun and still be its cause.
const NAUSEA_WITHIN: Tick = 3 * TICKS_PER_DAY;

/// What an agent remembers, from the brain's summary: aversions are told
/// with the illness that caused them, when the server knows it.
pub fn memory_out(
    plants: &[PlantOut],
    catalog: &Catalog,
    cal: &Calendar,
    history: &History,
    agent: u64,
    m: genesis_brain::MemorySummary,
    sex_of: &dyn Fn(u64) -> Option<Sex>,
) -> MemoryOut {
    // Places are told from the start of the world.
    let start = history.start();
    let sick_with = |tick: Tick| {
        history
            .illness_before(agent, tick, NAUSEA_WITHIN)
            .filter(|d| catalog.disease(*d).is_some_and(|d| d.symptoms.nausea > 0))
    };
    let aversions = m
        .aversions
        .iter()
        .map(|a| {
            let p = plants.get(usize::from(a.species));
            let name = p.map_or_else(String::new, |p| text::en(&p.name).to_string());
            let illness = sick_with(a.since);
            AversionOut {
                species: a.species,
                id: p.map_or_else(String::new, |p| p.id.clone()),
                text: format!("refuses {name}: {}", after_sick(catalog, cal, illness, a.since)),
                name,
                since_tick: a.since,
                until_tick: a.until,
                meals: a.meals,
                sick: a.sick,
                illness: illness.and_then(|d| catalog.disease(d)).map(|d| d.id.clone()),
            }
        })
        .collect();
    let bad_water = m
        .bad_water
        .iter()
        .map(|w| BadWaterOut {
            x: w.x,
            y: w.y,
            since_tick: w.since,
            until_tick: w.until,
            text: format!(
                "avoids drinking at one place ({}): {}",
                text::place(w.x, w.y, start),
                after_sick(catalog, cal, sick_with(w.since), w.since)
            ),
        })
        .collect();
    let foods = m
        .foods
        .iter()
        .map(|f| {
            let p = plants.get(usize::from(f.species));
            FoodOut {
                species: f.species,
                id: p.map_or_else(String::new, |p| p.id.clone()),
                name: p.map_or_else(String::new, |p| text::en(&p.name).to_string()),
                relief: f.relief,
                bites: f.bites,
            }
        })
        .collect();
    let own = sex_of(agent);
    MemoryOut {
        water_places: m.water_places,
        food_places: m.food_places,
        water_dried: m.water_dried,
        home: m.home.map(|(x, y)| CellOut { x, y }),
        foods,
        aversions,
        bad_water,
        avoiding: m.avoiding.iter().map(|a| a.0).collect(),
        partners: m
            .partners
            .iter()
            .map(|p| PartnerOut {
                agent: p.agent.0,
                appeal: p.appeal,
                familiar_hours: p.familiar_hours,
                mated: p.mated,
                looked_ill: p.looked_ill,
                reared_together: p.reared_together,
                text: text::partner(p, sex_of(p.agent.0)),
            })
            .collect(),
        kin: m
            .kin
            .iter()
            .map(|k| KinOut {
                agent: k.agent.0,
                cues: k.cues.iter().map(|c| text::kin_cue_id(*c)).collect(),
                since_tick: k.since,
                with: k.with.map(|w| w.0),
                text: text::kin(k, own, sex_of),
            })
            .collect(),
        care: m.care.map(|c| CareOut {
            kind: text::care_id(c.kind),
            agent: c.agent.0,
            text: text::care(c.kind, c.agent),
        }),
        attached_to: m.attached_to.map(|a| a.0),
    }
}

/// Hands confirmed commands to the world; they enter the input log on
/// the next tick.
pub fn drain_confirmed<B: Brain>(rt: &mut Runtime<B>, shared: &Shared) {
    let confirmed: Vec<Confirmed> = std::mem::take(&mut shared.live().confirmed);
    if confirmed.is_empty() {
        return;
    }
    let mut assigned = Vec::new();
    for c in confirmed {
        let id = rt.queue_command(c.command);
        assigned.push((c.proposal, id));
        let _ = c.reply.send(id);
    }
    let mut live = shared.live();
    for (proposal, id) in assigned {
        if let Some(p) = live.proposals.iter_mut().find(|p| p.id == proposal) {
            p.command_id = Some(id);
        }
    }
}

/// Runs the world and keeps the shared view up to date until `stop` is
/// set or the world reaches `until`. `on_tick` sees every tick, as in [`Runtime::run`].
/// With `durability_follows_pace`, a speed change from the page also
/// changes when logs are forced to disk, as `genesis run` picks it.
pub fn run_loop<B: Brain>(
    rt: &mut Runtime<B>,
    shared: &Shared,
    until: Option<Tick>,
    stop: &AtomicBool,
    durability_follows_pace: bool,
    mut on_tick: impl FnMut(&Runtime<B>, &[Event]),
) -> genesis_runtime::Result<RunStats> {
    let started = Instant::now();
    let long_ago = Instant::now().checked_sub(Duration::from_secs(10)).unwrap_or_else(Instant::now);
    let (water_key, water_version) = {
        let live = shared.live();
        (live.water_key, live.frame.water.version)
    };
    // The world may have moved since the view was made (a test steps it).
    shared.live().ground.take(rt.world().state(), rt.world().now());
    let infections = shared.live().history.infections.clone();
    let mut st = LoopState {
        infections,
        health_notes: BTreeMap::new(),
        pending_history: Vec::new(),
        started_tick: rt.world().tick(),
        last_ate: BTreeMap::new(),
        last_drank: BTreeMap::new(),
        last_woke: BTreeMap::new(),
        last_tended: BTreeMap::new(),
        critical_since: BTreeMap::new(),
        notes: BTreeMap::new(),
        pregnant: pregnancy_notes(rt.world().state()),
        water_key,
        water_version,
        pending_events: Vec::new(),
        pending_track: vec![track_tick(rt)],
        pending_facts: Vec::new(),
        pending_trail: Vec::new(),
        speed_window: VecDeque::new(),
        last_publish: long_ago,
        last_layers: long_ago,
    };
    let mut control = shared.control();
    let mut pacer = Pacer::new(control.pace);
    publish(rt, shared, &mut st, control);
    let mut ticks = 0u64;

    while !stop.load(Ordering::Relaxed) && until.is_none_or(|u| rt.world().tick() < u) {
        let seen = shared.wake.load(Ordering::SeqCst);
        let now = shared.control();
        let pace_changed = now.pace != control.pace;
        if pace_changed {
            pacer.set_pace(now.pace);
            // The old pace says nothing about the new one.
            st.speed_window.clear();
            if durability_follows_pace {
                rt.set_durability(if now.pace == Pace::Max { Durability::Hour } else { Durability::Tick });
            }
        }
        let pause_changed = now.paused != control.paused;
        if pause_changed {
            // Samples from a pause (or from steps in it) say nothing about the pace.
            st.speed_window.clear();
        }
        control = now;
        drain_confirmed(rt, shared);

        if control.paused && shared.take_step() {
            // A step: ticks as fast as they go, and the world stays paused.
            let events = rt.step()?;
            ticks += 1;
            after_tick(rt, shared, &mut st, &events);
            on_tick(rt, &events);
            let last = shared.control().steps == 0;
            if last {
                // The page sees all the step did, food included.
                st.last_layers = st.last_layers.checked_sub(LAYERS_EVERY).unwrap_or(st.last_layers);
            }
            if last || pause_changed || pace_changed || st.last_publish.elapsed() >= PUBLISH_EVERY {
                publish(rt, shared, &mut st, control);
            }
            pacer.reset();
            continue;
        }
        if control.paused {
            if pause_changed || pace_changed || st.last_publish.elapsed() >= Duration::from_secs(1) {
                publish(rt, shared, &mut st, control);
            }
            std::thread::sleep(Duration::from_millis(50));
            pacer.reset();
            continue;
        }
        // Show the change now, not after the next tick (a minute away at 1×).
        if pause_changed || pace_changed {
            publish(rt, shared, &mut st, control);
        }
        let interrupted = || stop.load(Ordering::Relaxed) || shared.wake.load(Ordering::SeqCst) != seen;
        if !pacer.wait(interrupted) {
            continue;
        }
        let events = rt.step()?;
        ticks += 1;
        after_tick(rt, shared, &mut st, &events);
        on_tick(rt, &events);
        let slow = matches!(control.pace, Pace::Speed(s) if s <= 600.0);
        if slow || st.last_publish.elapsed() >= PUBLISH_EVERY {
            publish(rt, shared, &mut st, control);
        }
    }
    // A confirmed command lives only in memory until a tick writes it to
    // the input log. Stopping while paused, or between two slow ticks,
    // would lose it: one more tick applies it.
    drain_confirmed(rt, shared);
    if rt.has_queued() {
        let events = rt.step()?;
        ticks += 1;
        after_tick(rt, shared, &mut st, &events);
        on_tick(rt, &events);
    }
    publish(rt, shared, &mut st, control);
    Ok(RunStats { ticks, elapsed: started.elapsed() })
}
