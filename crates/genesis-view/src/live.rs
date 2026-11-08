//! Live state shared between the simulation thread and the HTTP server,
//! and the simulation loop that feeds it.
//!
//! The simulation thread owns the world. It publishes copies (frames,
//! layers, events, the display track) at most ten times a second; the
//! server only ever reads those copies. The only way back into the world
//! is a confirmed operator command, which goes through the input log like
//! any other input.

use crate::model::*;
use crate::text;
use genesis_brain::Brain;
use genesis_core::{
    Activity, Calendar, DeathCause, Event, EventKind, NEED_MAX, Need, TICKS_PER_DAY, TICKS_PER_HOUR, Terrain, Tick,
    WorldCommand,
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
/// Kinds that other events point to as their cause. They are kept apart
/// from the feed so that a busy feed cannot push a cause out of memory.
const CAUSE_KINDS: [&str; 1] = ["need_critical"];
const CAUSES_KEPT: usize = 20_000;
const AGENT_EVENTS_KEPT: usize = 20;
pub const PROPOSALS_KEPT: usize = 50;
const PUBLISH_EVERY: Duration = Duration::from_millis(100);
const LAYERS_EVERY: Duration = Duration::from_secs(1);

/// Most ticks one step request may ask for (a day of the world).
pub const MAX_STEP_TICKS: u64 = TICKS_PER_DAY;

#[derive(Clone, Copy, Debug)]
pub struct Control {
    pub paused: bool,
    pub pace: Pace,
    /// Ticks still to run while paused (a step); the world stays paused.
    pub steps: u64,
}

/// One tick of the display track: where every living agent stood.
#[derive(Clone, Debug)]
pub struct TrackTick {
    pub tick: Tick,
    pub agents: Vec<(u64, i32, i32, bool)>,
}

/// A confirmed command waiting for the simulation thread.
pub struct Confirmed {
    pub proposal: u64,
    pub command: WorldCommand,
    pub reply: oneshot::Sender<u64>,
}

pub struct Live {
    pub frame: Frame,
    pub food: Vec<u8>,
    pub trail: Vec<u8>,
    trail_counts: Vec<u32>,
    pub events: VecDeque<EventOut>,
    causes: BTreeMap<u64, EventOut>,
    pub by_agent: BTreeMap<u64, VecDeque<EventOut>>,
    pub agents: BTreeMap<u64, AgentDetail>,
    pub facts: BTreeMap<u64, Vec<String>>,
    pub track: VecDeque<TrackTick>,
    pub proposals: VecDeque<ProposalOut>,
    pub next_proposal: u64,
    pub confirmed: Vec<Confirmed>,
    pub regrowth_percent: u16,
}

impl Live {
    /// Adds an event to the feed and to its agent's history.
    fn push_event(&mut self, e: EventOut) {
        if let Some(cid) = e.command_id
            && let Some(p) = self.proposals.iter_mut().find(|p| p.command_id == Some(cid))
        {
            p.result = Some(ResultOut { applied: e.kind == "command_applied", text: e.text.clone(), event: e.id });
        }
        if let Some(a) = e.agent {
            let list = self.by_agent.entry(a).or_default();
            list.push_back(e.clone());
            while list.len() > AGENT_EVENTS_KEPT {
                list.pop_front();
            }
        }
        if CAUSE_KINDS.contains(&e.kind) {
            self.causes.insert(e.id, e.clone());
            while self.causes.len() > CAUSES_KEPT {
                self.causes.pop_first();
            }
        }
        self.events.push_back(e);
        while self.events.len() > EVENTS_KEPT {
            self.events.pop_front();
        }
    }

    fn push_track(&mut self, t: TrackTick, width: usize) {
        for (_, x, y, _) in &t.agents {
            self.trail_counts[*y as usize * width + *x as usize] += 1;
        }
        self.track.push_back(t);
        while self.track.len() > TRACK_TICKS {
            if let Some(old) = self.track.pop_front() {
                for (_, x, y, _) in &old.agents {
                    let c = &mut self.trail_counts[*y as usize * width + *x as usize];
                    *c = c.saturating_sub(1);
                }
            }
        }
    }

    fn refresh_trail(&mut self) {
        let max = self.trail_counts.iter().copied().max().unwrap_or(0);
        self.trail =
            self.trail_counts
                .iter()
                .map(|c| {
                    if max == 0 || *c == 0 {
                        0
                    } else {
                        (255.0 * (*c as f64 / max as f64).sqrt()).round().max(1.0) as u8
                    }
                })
                .collect();
    }

    /// An event by id, if still kept (ids ascend, so this is a binary search).
    pub fn event(&self, id: u64) -> Option<&EventOut> {
        let (a, b) = self.events.as_slices();
        a.binary_search_by_key(&id, |e| e.id)
            .ok()
            .map(|i| &a[i])
            .or_else(|| b.binary_search_by_key(&id, |e| e.id).ok().map(|i| &b[i]))
            .or_else(|| self.causes.get(&id))
    }
}

pub struct Shared {
    pub info: WorldInfo,
    /// The publication profile: what [`genesis_access::authorize`] checks against.
    pub profile: genesis_access::Profile,
    /// The world passport, as checked when the world was opened.
    pub manifest: serde_json::Value,
    pub terrain: Terrain,
    pub terrain_bin: Vec<u8>,
    pub token: String,
    pub allowed_hosts: Vec<String>,
    pub live: Mutex<Live>,
    pub control: Mutex<Control>,
    /// Bumped on every control change or confirmed command, so a long
    /// wait for the next tick can be cut short.
    pub wake: AtomicU64,
    pub notify: watch::Sender<u64>,
}

impl Shared {
    pub fn new<B: Brain>(rt: &Runtime<B>, name: String, pace: Pace, token: String, port: u16) -> Self {
        let world = rt.world();
        let header = rt.header();
        let cfg = world.config();
        let terrain = world.terrain().clone();
        let info = WorldInfo {
            instance: crate::new_token()[..16].to_string(),
            name,
            seed: cfg.seed,
            salt: cfg.rng_salt,
            width: cfg.width,
            height: cfg.height,
            sea_level: terrain.sea_level(),
            max_elevation: genesis_core::terrain::MAX_ELEVATION,
            max_food_cap: genesis_core::terrain::MAX_FOOD_CAP,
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
        };
        let n = terrain.cells();
        let mut live = Live {
            frame: Frame { instance: info.instance.clone(), ..Frame::default() },
            food: vec![0; n],
            trail: vec![0; n],
            trail_counts: vec![0; n],
            events: VecDeque::new(),
            causes: BTreeMap::new(),
            by_agent: BTreeMap::new(),
            agents: BTreeMap::new(),
            facts: BTreeMap::new(),
            track: VecDeque::new(),
            proposals: VecDeque::new(),
            next_proposal: 1,
            confirmed: Vec::new(),
            regrowth_percent: world.state().regrowth_percent,
        };
        // Earlier events from disk, so the feed is not empty after a restart.
        let cal = world.calendar();
        if let Ok(old) = genesis_runtime::read_events(rt.dir().root(), 1) {
            let skip = old.len().saturating_sub(EVENTS_KEPT);
            // Causes reach further back than the feed, as during a run.
            for e in old[..skip].iter().filter(|e| CAUSE_KINDS.contains(&text::event_kind(&e.kind))) {
                live.causes.insert(e.id.0, event_out(&cal, e));
                if live.causes.len() > CAUSES_KEPT {
                    live.causes.pop_first();
                }
            }
            for e in &old[skip..] {
                live.push_event(event_out(&cal, e));
            }
        }
        // The unfinished hour is not on disk yet.
        for e in rt.unflushed_events().iter().filter(|e| e.kind.importance() >= 1) {
            live.push_event(event_out(&cal, e));
        }
        let (notify, _) = watch::channel(0);
        Self {
            info,
            profile: rt.profile().clone(),
            manifest: serde_json::to_value(rt.manifest()).expect("manifest serializes"),
            terrain_bin: crate::terrain::encode(&terrain),
            terrain,
            token,
            allowed_hosts: vec![format!("127.0.0.1:{port}"), format!("localhost:{port}")],
            live: Mutex::new(live),
            control: Mutex::new(Control { paused: false, pace, steps: 0 }),
            wake: AtomicU64::new(0),
            notify,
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

pub fn event_out(cal: &Calendar, e: &Event) -> EventOut {
    EventOut {
        id: e.id.0,
        tick: e.tick,
        time_text: text::when(cal, e.tick),
        agent: e.agent.map(|a| a.0),
        kind: text::event_kind(&e.kind),
        importance: e.kind.importance(),
        text: text::event_text(e),
        cause: e.cause.map(|c| c.0),
        command_id: match e.kind {
            EventKind::CommandApplied { command_id, .. } | EventKind::CommandRejected { command_id, .. } => {
                Some(command_id)
            }
            _ => None,
        },
    }
}

fn action_name(a: genesis_core::Action) -> &'static str {
    match a {
        genesis_core::Action::Idle => "idle",
        genesis_core::Action::Move(_) => "move",
        genesis_core::Action::Eat => "eat",
        genesis_core::Action::Drink => "drink",
        genesis_core::Action::Sleep => "sleep",
        genesis_core::Action::Rest => "rest",
    }
}

/// What the simulation thread remembers between publishes.
struct LoopState {
    started_tick: Tick,
    last_ate: BTreeMap<u64, Tick>,
    last_drank: BTreeMap<u64, Tick>,
    last_woke: BTreeMap<u64, Tick>,
    /// When the operator last relieved a need of an agent.
    last_tended: BTreeMap<(u64, Need), Tick>,
    pending_events: Vec<EventOut>,
    pending_track: Vec<TrackTick>,
    pending_facts: Vec<(u64, Vec<String>)>,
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

fn death_facts<B: Brain>(rt: &Runtime<B>, st: &LoopState, e: &Event, cause: DeathCause) -> Vec<String> {
    let Some(agent) = e.agent else { return Vec::new() };
    let world = rt.world();
    let t = world.terrain();
    let cal = world.calendar();
    let when = |tick: Tick| text::when(&cal, tick);
    let mut facts = Vec::new();
    let Some(dead) = world.state().dead.iter().rev().find(|d| d.id == agent) else { return facts };
    let (x, y) = (dead.pos.x, dead.pos.y);
    let memory = rt.brain().memory_summary(agent);
    // Born while watched: its whole life was seen.
    let since = if dead.born >= st.started_tick {
        "за всю жизнь".to_string()
    } else {
        format!("с начала наблюдения ({})", when(st.started_tick))
    };
    let last = |map: &BTreeMap<u64, Tick>, verb: &str| match map.get(&agent.0) {
        Some(at) => format!("Последний раз {verb}: {}, за {} до смерти.", when(*at), text::span(e.tick - at)),
        None => format!("Не {verb} ни разу {since}."),
    };
    let tended = |need: Need, what: &str| {
        st.last_tended
            .get(&(agent.0, need))
            .map(|at| format!("Оператор {what}: {}, за {} до смерти.", when(*at), text::span(e.tick - at)))
    };
    match cause {
        DeathCause::Dehydration => {
            let steps = u64::from(t.water_dist_at(t.idx(x, y)));
            facts.push(format!("До ближайшей воды было {steps} {}.", text::plural(steps, "шаг", "шага", "шагов")));
            if let Some(m) = memory {
                facts.push(format!("Агент помнил мест с водой: {}.", m.water_places));
            }
            facts.push(last(&st.last_drank, "пил"));
            facts.extend(tended(Need::Thirst, "напоил агента"));
        }
        DeathCause::Starvation => {
            let near = (1..=40).find(|r| {
                (y - r..=y + r).any(|cy| (x - r..=x + r).any(|cx| t.in_bounds(cx, cy) && world.food_at(cx, cy) > 0))
            });
            facts.push(match near {
                Some(r) => {
                    let word = text::plural(r as u64, "клетке", "клетках", "клетках");
                    format!("Ближайшая еда была в {r} {word}.")
                }
                None => "В 40 клетках вокруг еды не было.".to_string(),
            });
            if let Some(m) = memory {
                facts.push(format!("Агент помнил мест с едой: {}.", m.food_places));
            }
            facts.push(last(&st.last_ate, "ел"));
            facts.extend(tended(Need::Hunger, "накормил агента"));
        }
        DeathCause::Exhaustion => {
            facts.push(last(&st.last_woke, "просыпался"));
            facts.extend(tended(Need::Energy, "дал агенту отдохнуть"));
        }
        DeathCause::Hypothermia | DeathCause::Heatstroke => {
            let now = world.now();
            facts.push(format!(
                "Воздух в момент смерти: {}, погода: {}.",
                text::temp(i32::from(now.air)),
                text::weather(now.weather)
            ));
            let (need, what) = match cause {
                DeathCause::Hypothermia => (Need::Cold, "согрел агента"),
                _ => (Need::Heat, "охладил агента"),
            };
            facts.extend(tended(need, what));
        }
    }
    facts.push(format!("Возраст: {}.", text::span(e.tick - dead.born)));
    facts
}

fn after_tick<B: Brain>(rt: &Runtime<B>, st: &mut LoopState, events: &[Event]) {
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
            (EventKind::Died { cause, .. }, Some(_)) => {
                let facts = death_facts(rt, st, e, *cause);
                st.pending_facts.push((e.id.0, facts));
            }
            _ => {}
        }
        if e.kind.importance() >= 1 {
            st.pending_events.push(event_out(&rt.world().calendar(), e));
        }
    }
    st.pending_track.push(track_tick(rt));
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
            (id.0, p.x, p.y, asleep)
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
    let cal = world.calendar();
    let sim = cal.time(tick);
    let agents: Vec<AgentFrame> = state
        .body
        .iter()
        .filter_map(|(id, b)| {
            let p = state.pos.get(id)?;
            let asleep = matches!(state.activity.get(id), Some(Activity::Asleep { .. }));
            let levels = [("hunger", b.hunger), ("thirst", b.thirst), ("energy", NEED_MAX - b.energy)];
            let need = levels.iter().filter(|(_, v)| *v >= NEED_MAX / 2).max_by_key(|(_, v)| *v).map(|(n, _)| *n);
            // Before the first tick of a launch there are no decisions yet.
            let fallback = if asleep { "sleep" } else { "idle" };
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
                need,
            })
        })
        .collect();
    let (requested, max) = match control.pace {
        Pace::Max => (0.0, true),
        Pace::Speed(s) => (s, false),
    };
    let frame = Frame {
        instance: shared.info.instance.clone(),
        tick,
        time: TimeOut { year: sim.year, day: sim.day_of_year, hour: sim.hour, minute: sim.minute },
        time_text: text::when(&cal, tick),
        paused: control.paused,
        speed: SpeedOut { requested, max, actual: st.actual_speed(tick, control.paused) },
        alive: world.alive(),
        dead: state.dead.len(),
        agents,
        last_link: rt.last_link().map(|l| LinkOut { segment: l.segment, hash: hex(&l.link) }),
    };

    let layers_due = st.last_layers.elapsed() >= LAYERS_EVERY;
    let food = layers_due.then(|| {
        let t = world.terrain();
        let (w, h) = (t.width() as i32, t.height() as i32);
        let mut v = Vec::with_capacity(t.cells());
        for y in 0..h {
            for x in 0..w {
                v.push(world.food_at(x, y).min(255) as u8);
            }
        }
        v
    });
    if layers_due {
        st.last_layers = Instant::now();
    }

    let width = world.terrain().width() as usize;
    let mut live = shared.live();
    for e in st.pending_events.drain(..) {
        live.push_event(e);
    }
    for t in st.pending_track.drain(..) {
        live.push_track(t, width);
    }
    for (id, facts) in st.pending_facts.drain(..) {
        live.facts.insert(id, facts);
    }
    if let Some(food) = food {
        live.food = food;
        live.refresh_trail();
    }
    // Agent details: living ones fresh, the dead marked once.
    for a in &frame.agents {
        let life = state.life.get(genesis_core::EntityId(a.id));
        let born = life.map_or(0, |l| l.born);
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
            born_tick: born,
            age_text: text::span(tick - born),
            generation: life.map(|l| l.generation),
            memory: rt
                .brain()
                .memory_summary(genesis_core::EntityId(a.id))
                .map(|m| MemoryOut { water_places: m.water_places, food_places: m.food_places }),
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
            .unwrap_or_else(|| format!("агент {} умер", d.id));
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
            born_tick: d.born,
            age_text: String::new(),
            generation: None,
            memory: None,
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
        entry.age_text = text::span(d.died - d.born);
        entry.death = Some(DeathOut { tick: d.died, cause: code, text });
    }
    live.regrowth_percent = state.regrowth_percent;
    live.frame = frame;
    drop(live);
    st.last_publish = Instant::now();
    shared.notify.send_modify(|v| *v += 1);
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
    let mut st = LoopState {
        started_tick: rt.world().tick(),
        last_ate: BTreeMap::new(),
        last_drank: BTreeMap::new(),
        last_woke: BTreeMap::new(),
        last_tended: BTreeMap::new(),
        pending_events: Vec::new(),
        pending_track: vec![track_tick(rt)],
        pending_facts: Vec::new(),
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
            after_tick(rt, &mut st, &events);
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
        after_tick(rt, &mut st, &events);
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
        after_tick(rt, &mut st, &events);
        on_tick(rt, &events);
    }
    publish(rt, shared, &mut st, control);
    Ok(RunStats { ticks, elapsed: started.elapsed() })
}
