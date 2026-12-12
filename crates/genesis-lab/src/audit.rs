//! `genesis bench --audit`: runs worlds in memory (no logs on disk) for
//! whole years and writes the balance numbers by month and by year.
//! Floating point is fine here: nothing feeds back into a world.
//!
//! The report is a `String` that depends only on the options: the speed of
//! the runs (ticks per second of this computer) is kept out of it and
//! returned beside it, so that two reports can be compared byte for byte.

/// `println!` into a report: appends one line to a `String`.
macro_rules! say {
    ($out:expr) => {
        $out.push('\n')
    };
    ($out:expr, $($arg:tt)*) => {{
        let _ = writeln!($out, $($arg)*);
    }};
}

mod averted;
mod checks;
mod cohesion;
mod health;
pub(crate) mod indicators;
mod life;
mod night;
mod wounds;

use anyhow::Result;
use cohesion::CohesionTrack;
use genesis_brain::Brain;
use genesis_brain::{AnyBrain, Kind};
use genesis_core::flora::FloraTable;
use genesis_core::numbers::{self, NumberDef, Override, WORLD_NUMBERS, apply_world};
use genesis_core::{
    Action, Activity, CHUNK_CELLS, ChunkPos, ClimateTable, CommandEnvelope, DeathCause, Growth, NO_SPECIES, Need,
    Patch, Pos, Preset, TICKS_PER_DAY, TICKS_PER_YEAR, Tick, TickInputs, World, WorldCommand, WorldConfig,
};
use genesis_view::text;
use health::{HealthTrack, WAYS};
use life::{ADULT_CLASSES, HEREDITY, LifeTrack, slope};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// What a balance audit asks for.
pub struct AuditOptions {
    pub seeds: Vec<u64>,
    pub years: u64,
    pub config: WorldConfig,
    /// The operator feeds and waters every agent whose hunger or thirst
    /// passes half (`--feed`, for the ageing run).
    pub feed: bool,
    /// Names of the diseases taken out of the catalog (`--without`).
    pub without: Vec<String>,
}

/// Every registry number a lab run can override: the core's, then those
/// of brain v0.
pub fn all_numbers() -> Vec<NumberDef> {
    all_numbers_of(Kind::V0)
}

/// Every registry number a lab run with brain `kind` can override: the
/// core's, then the brain's.
pub fn all_numbers_of(kind: Kind) -> Vec<NumberDef> {
    WORLD_NUMBERS.iter().chain(kind.numbers()).copied().collect()
}

/// Registry numbers a run lives with (`docs/living-world.md`, «Реестр
/// чисел»): overrides of the core's numbers and of the brain's, checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunNumbers {
    pub world: Vec<Override>,
    pub brain: Vec<Override>,
    /// The brain that decides (brain v0 unless a variant says otherwise).
    pub kind: Kind,
}

impl RunNumbers {
    /// Checks `overrides` against the registry of the core and of brain v0
    /// (known names, values in range, no name twice) and splits them; those
    /// equal to the default are dropped.
    pub fn split(overrides: &[Override]) -> Result<Self, String> {
        Self::split_for(Kind::V0, overrides)
    }

    /// [`RunNumbers::split`] for a run of brain `kind`, checked against
    /// that brain's numbers.
    pub fn split_for(kind: Kind, overrides: &[Override]) -> Result<Self, String> {
        let all = numbers::normalize(&all_numbers_of(kind), overrides)?;
        let (world, brain) = all.into_iter().partition(|o| numbers::find(WORLD_NUMBERS, &o.name).is_some());
        Ok(Self { world, brain, kind })
    }

    /// The overrides together, sorted by name.
    pub fn all(&self) -> Vec<Override> {
        let mut all = [self.world.clone(), self.brain.clone()].concat();
        all.sort();
        all
    }
}

/// Hunger or thirst at which `--feed` tends an agent.
const FEED_AT: u32 = 500_000;

/// Runs longer than this print one line per year.
const MONTHLY_YEARS: u64 = 10;

/// Deaths listed one by one at most.
const DEATHS_LISTED: usize = 30;

/// What an agent did in a tick, for the time split.
const ACTIONS: [&str; 9] = ["сон", "отдых", "стоит", "идёт", "ест", "пьёт", "пара", "уход", "вещи"];

fn action_index(asleep: bool, a: Action) -> usize {
    if asleep {
        return 0;
    }
    match a {
        Action::Sleep => 0,
        Action::Rest => 1,
        Action::Idle => 2,
        Action::Move(_) => 3,
        Action::Eat => 4,
        Action::Drink => 5,
        Action::Mate(_) => 6,
        Action::Nurse(_) | Action::Feed(_) | Action::Carry(_) | Action::PutDown => 7,
        Action::Pick(_)
        | Action::Drop(_)
        | Action::Strike { .. }
        | Action::Cut { .. }
        | Action::Break(_)
        | Action::Place { .. } => 8,
    }
}

/// Sums over one calendar month (or a year: the same fields).
#[derive(Clone, Default)]
struct Acc {
    days: u64,
    agent_ticks: u64,
    critical_ticks: u64,
    critical_by: [u64; 5],
    /// The same for the founders only (generation 0).
    founder_ticks: u64,
    founder_critical: u64,
    /// Hunger, thirst, energy, health; core temperature in deci-°C.
    needs: [i64; 4],
    core: i64,
    actions: [u64; 9],
    moved: u64,
    /// Steps that do not go straight back to the cell of the tick before.
    onward: u64,
    /// Distinct cells visited, summed over agent-days, and those agent-days.
    cells: u64,
    cell_days: u64,
    awake: u64,
    in_sight: u64,
    sight_any: u64,
    night_asleep: u64,
    huddle: u64,
    /// Samples at 04:00 (night) and 15:00 (afternoon).
    air: [i64; 2],
    air_n: [u64; 2],
    felt: [i64; 2],
    felt_n: [u64; 2],
    out_of_band: [u64; 2],
    /// Daily standing food: sum over days by species (units), totals in standard units.
    food: Vec<u64>,
    food_min: f64,
    food_max: f64,
    food_total: f64,
    eaten: Vec<u64>,
    water: u64,
    frozen: u64,
    snow_days: u64,
    rain_mm: u64,
    rain_days: u64,
    deaths: BTreeMap<DeathCause, u32>,
    alive_end: u32,
    /// Remembered water places seen dry (brain memory).
    dried: u64,
    /// Agent-ticks ill with symptoms, and with an open wound.
    sick_ticks: u64,
    wounded_ticks: u64,
    /// New infections by disease, and new injuries.
    infections: Vec<u32>,
    injuries: u32,
    /// Mean age of the living at the last day end, days; elders then.
    age_days: i64,
    elders: u32,
    /// Births by sex [female, male], deliveries of twins, miscarriages,
    /// mothers who died giving birth; deaths before age 1.
    births: [u32; 2],
    twin_births: u32,
    miscarriages: u32,
    maternal_deaths: u32,
    infant_deaths: u32,
    /// At the last day end: pregnant, nursing mothers, highest generation.
    pregnant: u32,
    nursing: u32,
    max_generation: u32,
}

impl Acc {
    fn new(species: usize, diseases: usize) -> Self {
        Self {
            food: vec![0; species],
            eaten: vec![0; species + 1],
            infections: vec![0; diseases],
            food_min: f64::MAX,
            food_max: 0.0,
            ..Self::default()
        }
    }

    fn share(&self, n: u64) -> f64 {
        if self.agent_ticks == 0 { 0.0 } else { n as f64 * 100.0 / self.agent_ticks as f64 }
    }
}

/// A change in per cent: «−85 %» less, «+40 %» more.
fn change(drop: Option<f64>) -> String {
    match drop {
        Some(d) if d >= 0.0 => format!("−{} %", dec(d, 0)),
        Some(d) => format!("+{} %", dec(-d, 0)),
        None => "—".to_string(),
    }
}

fn mean(sum: i64, n: u64) -> f64 {
    if n == 0 { 0.0 } else { sum as f64 / n as f64 }
}

fn pct(n: u64, of: u64) -> f64 {
    if of == 0 { 0.0 } else { n as f64 * 100.0 / of as f64 }
}

/// A number with `places` decimals and a decimal comma, as Russian writes it.
fn dec(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', ",")
}

impl Acc {
    /// Distinct cells an agent visits in a day.
    fn cells_per_day(&self) -> f64 {
        if self.cell_days == 0 { 0.0 } else { self.cells as f64 / self.cell_days as f64 }
    }

    /// Mean standing food of a day, standard units.
    fn food_mean(&self) -> f64 {
        if self.days == 0 { 0.0 } else { self.food_total / self.days as f64 }
    }
}

/// Edible yield of a species over one year of the run if every cell were
/// harvested as fast as it gives food, in units: fruiting species give
/// their crop, vegetative ones their peak stock plus regrowth.
fn production(world: &World, rich: &[u64], flora: &FloraTable, species: u16, first_day: u64) -> f64 {
    let rich = rich.get(usize::from(species)).copied().unwrap_or(0);
    let Some(sp) = world.config().catalog.plant(species) else { return 0.0 };
    let days = first_day..first_day + 365;
    let per_cell = match &sp.growth {
        Growth::None => 0.0,
        Growth::Fruiting(f) => {
            let peak = days.clone().max_by_key(|d| flora.get(*d, species).ripe).unwrap_or(first_day);
            f64::from(f.cap) * f64::from(flora.get(peak, species).crop_factor) / 1000.0
        }
        Growth::Vegetative(v) => {
            let cap = |d: u64| f64::from(v.cap) * f64::from(flora.get(d, species).cap) / 1000.0;
            let peak = days.clone().map(cap).fold(0.0, f64::max);
            let regrowth: f64 = days.map(|d| cap(d).min(f64::from(flora.get(d, species).growth) / 1000.0)).sum();
            peak + regrowth
        }
    };
    per_cell * rich as f64 / 255.0
}

/// The patches of a window of 2 × 2 chunks, as the source made them.
fn window_patches(world: &World, window: ChunkPos) -> Vec<Patch> {
    let mut out = Vec::with_capacity(4 * CHUNK_CELLS);
    for (wy, wx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let base = world.chunk_base(ChunkPos { cy: window.cy + wy, cx: window.cx + wx });
        out.extend((0..CHUNK_CELLS).map(|li| Patch::of(&base, li)));
    }
    out
}

/// Sum of richness by species over the start window: the ground the
/// yearly yield is estimated on (the census window moves with the group,
/// the start window is one place for the whole run).
fn richness_by_species(world: &World, window: ChunkPos) -> Vec<u64> {
    let mut rich = vec![0u64; world.config().catalog.plants.len()];
    for p in window_patches(world, window) {
        if let Some(r) = rich.get_mut(usize::from(p.species)) {
            *r += u64::from(p.richness);
        }
    }
    rich
}

struct Run {
    seed: u64,
    months: Vec<((u64, u8), Acc)>,
    years: Vec<Acc>,
    /// Per year: water cells in the last ten days of August and of February.
    water_ratio: Vec<(u64, u64)>,
    production: Vec<Vec<f64>>,
    /// One line per death: who, when, and the body a tick before.
    deaths: Vec<String>,
    ticks_per_sec: f64,
    health: HealthTrack,
    /// When the last agent died, if the run stopped early.
    ended: Option<Tick>,
    /// Commands of `--feed`.
    fed: u64,
    /// Aversions the brain reported learning: (agent, species, since) and
    /// (agent, place, since).
    learned_food: BTreeSet<(u64, u16, Tick)>,
    learned_water: BTreeSet<(u64, (i32, i32), Tick)>,
    life: LifeTrack,
    /// The measures of the group's cohesion (plan «Планета», 8.2).
    cohesion: CohesionTrack,
    /// Falls, wounds and their infections by age class.
    wounds: wounds::WoundTrack,
    /// Diagnostic rows: the meals of a species after a poisoning by it, and
    /// the steps of grown agents in the dark.
    meals: averted::MealTrack,
    night: night::NightTrack,
    /// The invariants checked as the run went.
    checks: checks::Checks,
}

/// Lives one seed for `ticks` ticks: `years` whole years, or fewer ticks in
/// the tests.
fn run_one(seed: u64, years: u64, ticks: Tick, base: &WorldConfig, feed: bool, numbers: &RunNumbers) -> Result<Run> {
    let mut config = base.clone();
    config.seed = seed;
    let rules = apply_world(&numbers.world, &mut config).map_err(anyhow::Error::msg)?;
    let (world, _) = World::genesis(config)?;
    let mut world = world.with_numbers(rules);
    // At tick 0 the census window is the start window.
    let start_rich = richness_by_species(&world, world.state().census);
    let mut brain = AnyBrain::new(numbers.kind, seed, 0);
    brain.set_numbers(&numbers.brain)?;
    let cal = world.calendar();
    let catalog = world.config().catalog.clone();
    let n_species = catalog.plants.len();
    let n_diseases = catalog.diseases.len();
    let std_unit = f64::from(world.config().physiology.hunger_relief_per_unit);
    let relief: Vec<f64> = catalog.plants.iter().map(|p| f64::from(p.food.hunger_relief) / std_unit).collect();
    let (low, high) = (world.config().physiology.comfort_low, world.config().physiology.comfort_high);

    let mut run = Run {
        seed,
        months: Vec::new(),
        years: Vec::new(),
        water_ratio: Vec::new(),
        production: Vec::new(),
        deaths: Vec::new(),
        ticks_per_sec: 0.0,
        health: HealthTrack::new(n_diseases),
        ended: None,
        fed: 0,
        learned_food: BTreeSet::new(),
        learned_water: BTreeSet::new(),
        life: LifeTrack::new(&world),
        cohesion: CohesionTrack::default(),
        wounds: wounds::WoundTrack::default(),
        meals: averted::MealTrack::default(),
        night: night::NightTrack::default(),
        checks: checks::Checks::default(),
    };
    let mut last_body: BTreeMap<u64, genesis_core::Body> = BTreeMap::new();
    // The world's own tables reach only to tomorrow: a copy covering the
    // whole run, for the yield estimates.
    let start_day = cal.day(0);
    let last_day = start_day + years * 365 + 1;
    let preset = catalog.climate(&world.config().climate).cloned().unwrap_or_else(|| world.climate().preset().clone());
    let mut climate = ClimateTable::new(&preset, seed, world.config().rng_salt, start_day);
    climate.ensure(last_day);
    let mut flora = FloraTable::new(&catalog, &climate, start_day);
    flora.ensure(&climate, last_day);
    let mut prev_eaten = world.state().eaten.clone();
    let mut dried_seen: BTreeMap<u64, u32> = BTreeMap::new();
    let mut late = (0u64, 0u64, 0u64, 0u64);
    // Where each agent stood a tick earlier (to tell a step back), and the
    // cells it visited today.
    let mut earlier: BTreeMap<u64, Pos> = BTreeMap::new();
    let mut visited: BTreeMap<u64, BTreeSet<(i32, i32)>> = BTreeMap::new();
    let started = std::time::Instant::now();
    let length = ticks;
    let mut ticks = 0;
    for tick in 0..length {
        if world.state().body.is_empty() {
            run.ended = Some(tick);
            break;
        }
        ticks += 1;
        let year = (tick / TICKS_PER_YEAR) as usize;
        if run.years.len() <= year {
            run.years.push(Acc::new(n_species, n_diseases));
            let first_day = cal.day(tick);
            run.production
                .push((0..n_species as u16).map(|s| production(&world, &start_rich, &flora, s, first_day)).collect());
        }
        let time = cal.time(tick);
        let key = (time.year, time.month);
        if run.months.last().is_none_or(|(k, _)| *k != key) {
            run.months.push((key, Acc::new(n_species, n_diseases)));
        }

        let obs = world.observations();
        let decisions = brain.decide_batch(tick, &obs);
        let before: BTreeMap<u64, Pos> = world.state().pos.iter().map(|(id, p)| (id.0, *p)).collect();
        let mut commands = Vec::new();
        if feed {
            for (id, b) in world.state().body.iter() {
                for (level, need) in [(b.hunger, Need::Hunger), (b.thirst, Need::Thirst)] {
                    if level > FEED_AT {
                        run.fed += 1;
                        commands.push(CommandEnvelope {
                            id: run.fed,
                            command: WorldCommand::TendAgent { agent: id, need },
                        });
                    }
                }
            }
        }
        let light = world.now().light;
        let events = world.step(&TickInputs { tick, decisions: decisions.clone(), commands })?;
        run.checks.tick(&world, tick);
        run.health.tick(&world, tick, &before, &events);
        run.life.tick(&world, tick, &events);
        run.wounds
            .tick(&world, tick, light, &before, &events, &|id| brain.memory_summary(id).and_then(|m| m.attached_to));
        run.cohesion.tick(
            &world,
            tick,
            key,
            light,
            &before,
            &cohesion::Minds {
                carer_of: &|id| brain.memory_summary(id).and_then(|m| m.attached_to),
                camp_of: &|id| brain.camp(id),
            },
        );
        for e in &events {
            if let (genesis_core::EventKind::Died { cause, age_ticks }, Some(a)) = (&e.kind, e.agent)
                && let Some(b) = last_body.get(&a.0)
            {
                let what = match e.cause.and_then(|c| run.health.fell.get(&c.0)) {
                    Some(d) if *cause == DeathCause::Illness => format!(" ({})", text::disease_name(&catalog, *d)),
                    _ => String::new(),
                };
                run.deaths.push(format!(
                    "{a} {} — {}{what}, в возрасте {}; за такт до смерти: голод {}, жажда {}, силы {}, здоровье {}, тело {}, ощущал {}, мокрый {}‰",
                    text::when(&cal, e.tick),
                    text::death_cause(*cause).1,
                    text::age_of(*age_ticks),
                    text::percent(b.hunger),
                    text::percent(b.thirst),
                    text::percent(b.energy),
                    text::percent(b.health),
                    text::temp(i32::from(b.core_temp())),
                    text::temp(i32::from(b.felt)),
                    b.wet
                ));
            }
        }
        last_body = world.state().body.iter().map(|(id, b)| (id.0, b.clone())).collect();

        let state = world.state();
        let minute = cal.minute_of_day(world.tick());
        let sky = world.climate().day(cal.day(world.tick()) as i64);
        let night = minute < sky.sunrise || minute >= sky.sunset;
        let sight = i32::from(world.sight_radius());
        let agents: Vec<(u64, Pos, bool)> = state
            .pos
            .iter()
            .map(|(id, p)| (id.0, *p, matches!(state.activity.get(id), Some(Activity::Asleep { .. }))))
            .collect();
        let action: BTreeMap<u64, Action> = decisions.iter().map(|d| (d.agent.0, d.action)).collect();
        run.meals.tick(&world, tick, &before, &obs, &action, &events, &|id| brain.memory_summary(id));
        run.night.tick(
            &world,
            tick,
            light,
            &before,
            &obs,
            &action,
            &events,
            &night::Minds {
                camp_of: &|id| brain.camp(id),
                cares: &|id| brain.memory_summary(id).is_some_and(|m| m.care.is_some()),
            },
        );
        let sample = match minute {
            240 => Some(0),
            900 => Some(1),
            _ => None,
        };
        let air = i64::from(world.now().air);

        // Neighbours within one cell and within sight, once per tick.
        let near: BTreeMap<u64, (u64, u64)> = agents
            .iter()
            .map(|&(id, p, _)| {
                let (mut one, mut seen) = (0, 0);
                for o in agents.iter().filter(|o| o.0 != id) {
                    let d = (o.1.x - p.x).abs().max((o.1.y - p.y).abs());
                    one += u64::from(d <= 1);
                    seen += u64::from(d <= sight);
                }
                (id, (one, seen))
            })
            .collect();
        let placed: BTreeMap<u64, (Pos, bool)> = agents.iter().map(|&(id, p, a)| (id, (p, a))).collect();
        let (months, years_acc) = (&mut run.months, &mut run.years);
        for acc in [&mut months.last_mut().unwrap().1, &mut years_acc[year]] {
            for (id, body) in state.body.iter() {
                let Some(&(p, asleep)) = placed.get(&id.0) else { continue };
                let (near1, in_sight) = near.get(&id.0).copied().unwrap_or_default();
                acc.agent_ticks += 1;
                if let Some(h) = state.health.get(id) {
                    acc.sick_ticks += u64::from(h.is_sick());
                    acc.wounded_ticks += u64::from(h.injury.is_some());
                }
                let critical = body.critical.iter().any(Option::is_some);
                acc.critical_ticks += u64::from(critical);
                if state.life.get(id).is_some_and(|l| l.generation == 0) {
                    acc.founder_ticks += 1;
                    acc.founder_critical += u64::from(critical);
                }
                for (i, c) in body.critical.iter().enumerate() {
                    acc.critical_by[i] += u64::from(c.is_some());
                }
                acc.needs[0] += i64::from(body.hunger);
                acc.needs[1] += i64::from(body.thirst);
                acc.needs[2] += i64::from(body.energy);
                acc.needs[3] += i64::from(body.health);
                acc.core += i64::from(body.core_temp());
                acc.actions[action_index(asleep, action.get(&id.0).copied().unwrap_or(Action::Idle))] += 1;
                if before.get(&id.0).is_some_and(|b| *b != p) {
                    acc.moved += 1;
                    if earlier.get(&id.0) != Some(&p) {
                        acc.onward += 1;
                    }
                }
                if asleep {
                    if night {
                        acc.night_asleep += 1;
                        acc.huddle += near1;
                    }
                } else {
                    acc.awake += 1;
                    let n = in_sight;
                    acc.in_sight += n;
                    acc.sight_any += u64::from(n > 0);
                }
                if let Some(i) = sample {
                    acc.felt[i] += i64::from(body.felt);
                    acc.felt_n[i] += 1;
                    acc.out_of_band[i] += u64::from(body.felt < low || body.felt > high);
                }
            }
            if let Some(i) = sample {
                acc.air[i] += air;
                acc.air_n[i] += 1;
            }
        }
        earlier = before;
        for (id, p, _) in &agents {
            visited.entry(*id).or_default().insert((p.x, p.y));
        }
        visited.retain(|id, _| agents.iter().any(|a| a.0 == *id));

        if cal.is_day_end(tick) {
            let ds = world.day_stats();
            run.checks.day(&world, &ds, &prev_eaten);
            // Food and water of the census window (2 × 2 chunks around the
            // group) as shares: of the peak of a normal year and of the
            // basin patches. Shares do not jump when the window moves.
            let units: f64 =
                ds.food.iter().zip(&relief).map(|(u, r)| *u as f64 * r).sum::<f64>() + ds.food_extra as f64;
            let peak: f64 = ds.food_peak.iter().zip(&relief).map(|(u, r)| *u as f64 * r).sum();
            let total = if peak > 0.0 { units * 100.0 / peak } else { 0.0 };
            let basin = u64::from(ds.basin_cells.max(1));
            let (water, frozen) = (u64::from(ds.water_cells) * 1000 / basin, u64::from(ds.frozen_cells) * 1000 / basin);
            let eaten: Vec<u64> = ds.eaten.iter().zip(&prev_eaten).map(|(a, b)| a.saturating_sub(*b)).collect();
            prev_eaten = ds.eaten.clone();
            let mut dried = 0u64;
            for id in world.state().body.ids() {
                if let Some(m) = brain.memory_summary(id) {
                    let before = dried_seen.insert(id.0, m.water_dried).unwrap_or(0);
                    dried += u64::from(m.water_dried.saturating_sub(before));
                    run.learned_food.extend(m.aversions.iter().map(|a| (id.0, a.species, a.since)));
                    run.learned_water.extend(m.bad_water.iter().map(|b| (id.0, (b.x, b.y), b.since)));
                }
            }
            let (months, years_acc) = (&mut run.months, &mut run.years);
            for acc in [&mut months.last_mut().unwrap().1, &mut years_acc[year]] {
                acc.days += 1;
                for (s, u) in ds.food.iter().enumerate() {
                    acc.food[s] += u;
                }
                acc.food_total += total;
                acc.food_min = acc.food_min.min(total);
                acc.food_max = acc.food_max.max(total);
                for (s, u) in eaten.iter().enumerate() {
                    acc.eaten[s] += u;
                }
                acc.water += water;
                acc.frozen += frozen;
                acc.snow_days += u64::from(ds.snow_cover);
                acc.rain_mm += u64::from(ds.rain_mm);
                acc.rain_days += u64::from(ds.rain_mm > 0);
                for (c, n) in &ds.deaths {
                    *acc.deaths.entry(*c).or_default() += n;
                }
                acc.alive_end = ds.alive;
                acc.dried += dried;
                for (d, n) in ds.infections.iter().enumerate() {
                    acc.infections[d] += n;
                }
                acc.injuries += ds.injuries;
                acc.age_days = ds.age_days.mean;
                acc.elders = ds.elders;
                for (b, n) in acc.births.iter_mut().zip(ds.births_by_sex) {
                    *b += n;
                }
                acc.twin_births += ds.twin_births;
                acc.miscarriages += ds.miscarriages;
                acc.maternal_deaths += ds.maternal_deaths;
                acc.infant_deaths += ds.death_ages.iter().filter(|d| d.1 == 0).map(|d| d.2).sum::<u32>();
                acc.pregnant = ds.pregnant;
                acc.nursing = ds.nursing_mothers;
                acc.max_generation = ds.max_generation;
                acc.cells += visited.values().map(|v| v.len() as u64).sum::<u64>();
                acc.cell_days += visited.len() as u64;
            }
            visited.clear();
            let (m, d) = (ds.date.month, ds.date.day);
            if m == 8 && d >= 22 {
                late.0 += water;
                late.1 += 1;
            }
            if m == 2 && d >= 19 {
                late.2 += water;
                late.3 += 1;
            }
        }
        if (tick + 1).is_multiple_of(TICKS_PER_YEAR) {
            run.water_ratio.push((late.0 / late.1.max(1), late.2 / late.3.max(1)));
            late = (0, 0, 0, 0);
        }
    }
    run.ticks_per_sec = ticks as f64 / started.elapsed().as_secs_f64();
    run.checks.finish(&world);
    run.life.finish();
    run.cohesion.finish();
    run.night.finish();
    Ok(run)
}

fn deaths_text(d: &BTreeMap<DeathCause, u32>) -> String {
    if d.is_empty() {
        return "—".into();
    }
    d.iter().map(|(c, n)| format!("{} {n}", text::death_cause(*c).1)).collect::<Vec<_>>().join(", ")
}

/// Species that poison (food of a disease): not counted as food.
fn toxic(config: &WorldConfig) -> BTreeSet<usize> {
    config.catalog.diseases.iter().flat_map(|d| d.food.iter().map(|f| usize::from(f.species))).collect()
}

/// The two monthly tables: agents, then food and water.
fn months_text(run: &Run, config: &WorldConfig, out: &mut String) {
    let catalog = &config.catalog;
    let std_unit = f64::from(config.physiology.hunger_relief_per_unit);
    let relief: Vec<f64> = catalog.plants.iter().map(|p| f64::from(p.food.hunger_relief) / std_unit).collect();
    let food_species: Vec<usize> =
        (0..catalog.plants.len()).filter(|s| !matches!(catalog.plants[*s].growth, Growth::None)).collect();
    let _ = writeln!(
        out,
        "месяц      живых смерти                  крит%  бол%  голод жажда  силы здор.  ядро  {}  шаг/дн кл/дн видно≥1% рядом-ночью  возд04 возд15 ощущ04 ощущ15 вне04% вне15%",
        ACTIONS.iter().map(|a| format!("{a:>5}")).collect::<String>()
    );
    // A run of whole years ends a few hours into its last month: that
    // stub has no day end and is left out.
    for ((year, month), a) in run.months.iter().filter(|(_, a)| a.days > 0) {
        let n = a.agent_ticks.max(1);
        let agent_days = a.agent_ticks as f64 / TICKS_PER_DAY as f64;
        let _ = writeln!(
            out,
            "{:<8} {:>2} {:>5} {:<23} {:>5} {:>5} {:>5.0} {:>5.0} {:>5.0} {:>5.0} {:>5} {} {:>7.0} {:>5.0} {:>8} {:>11}  {:>6} {:>6} {:>6} {:>6} {:>6.0} {:>6.0}",
            text::MONTH_NAMES[usize::from(month - 1)],
            year,
            a.alive_end,
            deaths_text(&a.deaths),
            dec(a.share(a.critical_ticks), 1),
            dec(a.share(a.sick_ticks), 1),
            a.needs[0] as f64 / n as f64 / 10_000.0,
            a.needs[1] as f64 / n as f64 / 10_000.0,
            a.needs[2] as f64 / n as f64 / 10_000.0,
            a.needs[3] as f64 / n as f64 / 10_000.0,
            dec(mean(a.core, n) / 10.0, 1),
            a.actions.iter().map(|c| format!("{:>5}", dec(pct(*c, n), 1))).collect::<String>(),
            if agent_days > 0.0 { a.moved as f64 / agent_days } else { 0.0 },
            a.cells_per_day(),
            dec(pct(a.sight_any, a.awake), 1),
            dec(mean(a.huddle as i64, a.night_asleep), 2),
            dec(mean(a.air[0], a.air_n[0]) / 10.0, 1),
            dec(mean(a.air[1], a.air_n[1]) / 10.0, 1),
            dec(mean(a.felt[0], a.felt_n[0]) / 10.0, 1),
            dec(mean(a.felt[1], a.felt_n[1]) / 10.0, 1),
            pct(a.out_of_band[0], a.felt_n[0]),
            pct(a.out_of_band[1], a.felt_n[1]),
        );
    }
    let short = |s: usize| catalog.plants[s].id.chars().take(7).collect::<String>();
    let _ = writeln!(
        out,
        "\nеда в окне переписи 2 × 2 квадрата (9,6 × 9,6 км вокруг группы; ст. ед. = {} голода): доступно мин–макс — % пика обычного года, по видам — ст. ед. в среднем за день; съедено — за месяц; вода и лёд — ‰ участков-котловин",
        text::int(std_unit as u64)
    );
    let _ = writeln!(
        out,
        "месяц       доступно мин–макс, % {}  | съедено {}  опер.  | вода  лёд  снег дождь мм/дней",
        food_species.iter().map(|s| format!("{:>8}", short(*s))).collect::<String>(),
        food_species.iter().map(|s| format!("{:>8}", short(*s))).collect::<String>(),
    );
    for ((year, month), a) in run.months.iter().filter(|(_, a)| a.days > 0) {
        let d = a.days.max(1);
        let _ = writeln!(
            out,
            "{:<8} {:>2} {:>8.0}–{:<8.0} {}  |         {} {:>6} | {:>4} {:>4} {:>4} {:>5}/{:<2}",
            text::MONTH_NAMES[usize::from(month - 1)],
            year,
            a.food_min,
            a.food_max,
            food_species
                .iter()
                .map(|s| format!("{:>8.0}", a.food[*s] as f64 / d as f64 * relief[*s]))
                .collect::<String>(),
            food_species.iter().map(|s| format!("{:>8.0}", a.eaten[*s] as f64 * relief[*s])).collect::<String>(),
            a.eaten[catalog.plants.len()],
            a.water / d,
            a.frozen / d,
            a.snow_days,
            a.rain_mm,
            a.rain_days,
        );
    }
}

fn report(run: &Run, config: &WorldConfig, out: &mut String) {
    let catalog = &config.catalog;
    let std_unit = f64::from(config.physiology.hunger_relief_per_unit);
    let relief: Vec<f64> = catalog.plants.iter().map(|p| f64::from(p.food.hunger_relief) / std_unit).collect();
    let toxic = toxic(config);
    let food_species: Vec<usize> = (0..catalog.plants.len())
        .filter(|s| !matches!(catalog.plants[*s].growth, Growth::None) && !toxic.contains(s))
        .collect();
    let need_per_year = f64::from(config.physiology.hunger_per_tick) * TICKS_PER_YEAR as f64 / std_unit;
    let _ = writeln!(out, "\n=== Зерно {} ===", run.seed);
    if run.years.len() as u64 > MONTHLY_YEARS {
        years_table(run, out);
        health_text(run, config, out);
        return;
    }
    months_text(run, config, out);
    let short = |s: usize| catalog.plants[s].id.chars().take(7).collect::<String>();
    for (i, y) in run.years.iter().enumerate() {
        let n = y.agent_ticks.max(1);
        let prod: f64 = food_species.iter().map(|s| run.production[i][*s] * relief[*s]).sum();
        let eaten_std: f64 = y.eaten.iter().zip(relief.iter().chain([&1.0])).map(|(e, r)| *e as f64 * r).sum();
        let eaten_species = food_species.iter().filter(|s| y.eaten[**s] > 0).count();
        let (late_summer, late_winter) = run.water_ratio.get(i).copied().unwrap_or_default();
        let _ = writeln!(out, "\nгод {} (с {}):", i + 1, text::calendar_day(90 + 365 * i as u64));
        let by: Vec<String> = Need::ALL
            .iter()
            .map(|n| format!("{} {} %", text::need_name(*n), dec(y.share(y.critical_by[n.index()]), 1)))
            .collect();
        let _ = writeln!(
            out,
            "  живых в конце {}, смерти: {}; время с критической нуждой {} % ({})",
            y.alive_end,
            deaths_text(&y.deaths),
            dec(y.share(y.critical_ticks), 1),
            by.join(", ")
        );
        let infections: Vec<String> = y
            .infections
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(d, n)| format!("{} {n}", text::disease_name(catalog, d as u16)))
            .collect();
        let _ = writeln!(
            out,
            "  здоровье: больны {} % времени, с раной {} %; заражений: {}; ран {}; средний возраст живых (лет) {}, пожилых {}",
            dec(y.share(y.sick_ticks), 1),
            dec(y.share(y.wounded_ticks), 1),
            if infections.is_empty() { "—".to_string() } else { infections.join(", ") },
            y.injuries,
            dec(y.age_days as f64 / 365.0, 1),
            y.elders
        );
        let _ = writeln!(
            out,
            "  еда вокруг группы (доля пика обычного года в окне переписи): мин {:.0} %, макс {:.0} % → мин/макс {:.0} %; съедено {:.0} ст. ед., видов съедено {}; ядовитого съедено {}",
            y.food_min,
            y.food_max,
            if y.food_max > 0.0 { y.food_min * 100.0 / y.food_max } else { 0.0 },
            eaten_std,
            eaten_species,
            toxic.iter().map(|s| format!("{} {}", short(*s), y.eaten[*s])).collect::<Vec<_>>().join(", ")
        );
        let _ = writeln!(
            out,
            "  урожай за год на стартовом окне (если собирать всё, без ядовитых): {:.0} ст. ед. = ×{} потребности {} агентов ({:.0}); по видам: {}",
            prod,
            dec(prod / (need_per_year * f64::from(config.agent_count)), 2),
            config.agent_count,
            need_per_year * f64::from(config.agent_count),
            food_species
                .iter()
                .map(|s| format!("{} {:.0}", short(*s), run.production[i][*s] * relief[*s]))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let _ = writeln!(
            out,
            "  вода вокруг группы (‰ участков-котловин с водой): в конце августа {late_summer}, в конце февраля {late_winter} → {:.0} %; высохло запомненных мест с водой {} ({} на агента в год)",
            pct(late_summer, late_winter),
            y.dried,
            dec(y.dried as f64 / (y.agent_ticks as f64 / TICKS_PER_YEAR as f64).max(1e-9), 1)
        );
        let _ = writeln!(
            out,
            "  ощущаемая температура вне {}…{}: ночи (04:00) {:.0} %, дни (15:00) {:.0} %, вместе {:.0} %",
            text::temp(i32::from(config.physiology.comfort_low)),
            text::temp(i32::from(config.physiology.comfort_high)),
            pct(y.out_of_band[0], y.felt_n[0]),
            pct(y.out_of_band[1], y.felt_n[1]),
            pct(y.out_of_band[0] + y.out_of_band[1], y.felt_n[0] + y.felt_n[1])
        );
        let agent_days = y.agent_ticks as f64 / TICKS_PER_DAY as f64;
        let _ = writeln!(
            out,
            "  соседи: в поле зрения в среднем {} (хоть один {:.0} % бодрствования), рядом во сне ночью {}; шагов в день {:.0} (не назад {:.0}), разных участков в день {:.0}",
            dec(mean(y.in_sight as i64, y.awake), 2),
            pct(y.sight_any, y.awake),
            dec(mean(y.huddle as i64, y.night_asleep), 2),
            if agent_days > 0.0 { y.moved as f64 / agent_days } else { 0.0 },
            if agent_days > 0.0 { y.onward as f64 / agent_days } else { 0.0 },
            y.cells_per_day()
        );
        if let Some(t) = travel_of_year(run, i) {
            let _ = writeln!(
                out,
                "  меньше всего еды — {} ({:.0} % пика), больше всего — {} ({:.0} %); разных участков в день {:.0} против {:.0}, ×{}",
                t.low.0,
                t.low.1,
                t.high.0,
                t.high.1,
                t.low.2,
                t.high.2,
                dec(t.ratio(), 1)
            );
        }
        let _ = writeln!(
            out,
            "  жизнь: родилось {} (девочек {}, мальчиков {}), двоен {}, выкидышей {}, умерло при родах {}, умерло до года {}; в конце года беременных {}, кормящих {}, старшее поколение {}",
            y.births[0] + y.births[1],
            y.births[0],
            y.births[1],
            y.twin_births,
            y.miscarriages,
            y.maternal_deaths,
            y.infant_deaths,
            y.pregnant,
            y.nursing,
            y.max_generation
        );
        let _ = writeln!(
            out,
            "  время: {}",
            ACTIONS
                .iter()
                .zip(y.actions)
                .map(|(a, c)| format!("{a} {} %", dec(pct(c, n), 1)))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    health_text(run, config, out);
}

/// One line per year, for long runs.
fn years_table(run: &Run, out: &mut String) {
    let _ = writeln!(
        out,
        "год живых осн. жен. род. д/м  двоен выкид. †роды †<1г берем. корм. пок. крит% бол%  возр. смерти"
    );
    for (i, y) in run.years.iter().enumerate() {
        let end = (i as u64 + 1) * TICKS_PER_YEAR - 1;
        let _ = writeln!(
            out,
            "{:>3} {:>5} {:>4} {:>4} {:>4} {:>2}/{:<2} {:>5} {:>6} {:>5} {:>4} {:>6} {:>5} {:>4} {:>5} {:>4} {:>6} {}",
            i + 1,
            y.alive_end,
            run.life.founders_alive(end),
            run.life.women.get(i).map_or("—".to_string(), u32::to_string),
            y.births[0] + y.births[1],
            y.births[0],
            y.births[1],
            y.twin_births,
            y.miscarriages,
            y.maternal_deaths,
            y.infant_deaths,
            y.pregnant,
            y.nursing,
            y.max_generation,
            dec(y.share(y.critical_ticks), 1),
            dec(y.share(y.sick_ticks), 1),
            dec(y.age_days as f64 / 365.0, 1),
            deaths_text(&y.deaths)
        );
    }
    let _ = writeln!(
        out,
        "  (осн. — живых основателей; жен. — взрослых женщин в конце года; род. — родилось, д/м — девочек и мальчиков; †роды — умерло матерей при родах; †<1г — умерло детей до года; берем., корм. — беременных и кормящих в конце года; пок. — старшее поколение живых; возр. — средний возраст живых, лет)"
    );
}

/// Diseases, injuries, ages at death and aversion of one run.
fn health_text(run: &Run, config: &WorldConfig, out: &mut String) {
    let catalog = &config.catalog;
    let h = &run.health;
    let cal = genesis_core::Calendar::new(config.start);
    let _ = writeln!(out, "\nздоровье за всё время:");
    let _ = writeln!(
        out,
        "  {:<20} {:>8} ({})  {:>8} {:>8}  {:<26} {:>7} {:>9} {:>8}",
        "болезнь",
        "заражений",
        WAYS.join("/"),
        "заболели",
        "выздор.",
        "первый случай",
        "цепочка",
        "в цеп. ≥3",
        "больны %"
    );
    for (d, disease) in catalog.diseases.iter().enumerate() {
        let ways = h.infections[d];
        let total: u32 = ways.iter().sum();
        let _ = writeln!(
            out,
            "  {:<20} {:>8} ({})  {:>8} {:>8}  {:<26} {:>7} {:>9} {:>8}",
            disease.name,
            total,
            ways.iter().map(u32::to_string).collect::<Vec<_>>().join("/"),
            h.fell_ill[d],
            h.recovered[d],
            h.first[d].map_or("—".to_string(), |t| text::when(&cal, t)),
            h.longest[d],
            h.deep[d],
            dec(pct(h.sick_by[d], h.agent_ticks), 2)
        );
    }
    let _ = writeln!(
        out,
        "  больны хоть чем-то {} % времени агентов, с открытой раной {} %; ран {}",
        dec(h.sick_share(), 2),
        dec(pct(h.wounded_ticks, h.agent_ticks), 2),
        h.injuries
    );
    let count = |c: DeathCause| h.ages.iter().filter(|(x, _)| *x == c).count();
    let years = |v: Option<f64>| v.map_or("—".to_string(), |y| dec(y, 1));
    let _ = writeln!(
        out,
        "  смерти: от болезни {}, от раны {}, от старости {}; медиана возраста при смерти, лет: всех {}, от старости {}",
        count(DeathCause::Illness),
        count(DeathCause::Injury),
        count(DeathCause::OldAge),
        years(h.median_age(None)),
        years(h.median_age(Some(DeathCause::OldAge)))
    );
    let food = h.aversion(false);
    let _ = writeln!(
        out,
        "  отравления едой: {} (с началом болезни); того же вида за 60 дней до заражения {} ед. в день, за 60 дней после начала {} → {}; другие агенты того же вида: {} → {} ед. на агента в день",
        food.cases,
        dec(food.before, 2),
        dec(food.after, 2),
        change(food.drop()),
        dec(food.others_before, 2),
        dec(food.others_after, 2)
    );
    let water = h.aversion(true);
    let _ = writeln!(
        out,
        "  заражения от воды: {}; пил у того же места (±2 участка) за 60 дней до {} раз в день ({} % питья), после {} ({} %) → {}",
        water.cases,
        dec(water.before, 2),
        dec(water.others_before, 0),
        dec(water.after, 2),
        dec(water.others_after, 0),
        change(water.drop())
    );
    // What the brains learned (they are not told which plants are toxic).
    let mut by: BTreeMap<u16, (usize, BTreeSet<u64>)> = BTreeMap::new();
    for (a, s, _) in &run.learned_food {
        let e = by.entry(*s).or_default();
        e.0 += 1;
        e.1.insert(*a);
    }
    let foods: Vec<String> = by
        .iter()
        .map(|(s, (n, agents))| {
            let name = catalog.plants.get(usize::from(*s)).map_or("?", |p| p.name.as_str());
            format!("{name} {n} (агентов {})", agents.len())
        })
        .collect();
    let waters: BTreeSet<(u64, Tick)> = run.learned_water.iter().map(|(a, _, t)| (*a, *t)).collect();
    let _ = writeln!(
        out,
        "  мозг выучил отвращений к еде: {}; к воде — мест {} (после {} {} тошноты)",
        if foods.is_empty() { "—".to_string() } else { foods.join(", ") },
        run.learned_water.len(),
        waters.len(),
        // Genitive after «после»: 1, 21 случая; 2, 5, 11 случаев.
        text::plural(waters.len() as u64, "случая", "случаев", "случаев")
    );
    run.meals.text(&|s| catalog.plants.get(usize::from(s)).map_or("?".to_string(), |p| p.name.clone()), out);
    if let Some(t) = run.ended {
        let _ = writeln!(out, "  все агенты умерли к {}", text::when(&cal, t));
    }
    if run.fed > 0 {
        let _ = writeln!(out, "  оператор кормил и поил (--feed): команд {}", run.fed);
    }
}

/// How far afield agents go in the month of a year with the least food on
/// the map, against the month with the most: month, mean food of a day
/// (standard units) and distinct cells an agent visits in a day.
struct Travel {
    low: (String, f64, f64),
    high: (String, f64, f64),
}

impl Travel {
    fn ratio(&self) -> f64 {
        if self.high.2 > 0.0 { self.low.2 / self.high.2 } else { 0.0 }
    }
}

/// [`Travel`] of year `i` of the run (its twelve months, whole ones only).
fn travel_of_year(run: &Run, i: usize) -> Option<Travel> {
    let months: Vec<&((u64, u8), Acc)> =
        run.months.iter().skip(12 * i).take(12).filter(|(_, a)| a.days >= 28 && a.cell_days > 0).collect();
    let low = months.iter().min_by(|a, b| a.1.food_mean().total_cmp(&b.1.food_mean()))?;
    let high = months.iter().max_by(|a, b| a.1.food_mean().total_cmp(&b.1.food_mean()))?;
    let side = |((year, month), a): &((u64, u8), Acc)| {
        (format!("{} {year}", text::MONTH_NAMES[usize::from(month - 1)]), a.food_mean(), a.cells_per_day())
    };
    Some(Travel { low: side(low), high: side(high) })
}

/// The part-1 acceptance numbers of one run (`docs/living-world.md`).
struct Targets {
    /// Largest yearly minimum of food on the map, % of the yearly maximum.
    food_ratio: f64,
    /// Fewest species eaten in a year.
    species: usize,
    /// The year in which agents went farthest afield when food was short.
    travel: Option<Travel>,
    /// Largest yearly ratio of water cells, late August to late February, %.
    water_ratio: f64,
    /// Fewest remembered water places seen dry, per agent and year.
    dried: f64,
    /// Share of agent time with a critical need, whole run, %: of all
    /// agents and of the founders (the part 1 target: children carried
    /// and fed by others do not show how hard the world is).
    critical: f64,
    critical_founders: f64,
    /// Founders alive at the end of the first year.
    alive_year1: u32,
    deaths: u32,
    /// Smallest yearly share of nights or afternoons (the larger) with
    /// the felt temperature outside the comfort band, %.
    out_of_band: f64,
    /// Neighbours within one cell while asleep at night, whole run.
    huddle: f64,
    /// Part 2: infections by disease, the longest contagion chain, time
    /// ill (%), deaths of illness and injury, alive at the end.
    infections: Vec<u32>,
    chain: u32,
    sick: f64,
    harm_deaths: usize,
    alive_end: u32,
    food_aversion: health::AversionSummary,
    water_aversion: health::AversionSummary,
    old_age_deaths: usize,
    old_age_median: Option<f64>,
    /// Part 3: the life cycle of the run, the living at the end (all of
    /// them) and when the last one died.
    life: LifeTrack,
    population: u32,
    ended: Option<Tick>,
    cohesion: CohesionTrack,
    night: night::NightTrack,
}

fn targets(run: &Run, config: &WorldConfig) -> Targets {
    let y = &run.years;
    // Indices of the species that give food (a plant without food, such as
    // trees, can stand anywhere in the catalog).
    let plants = &config.catalog.plants;
    let toxic = toxic(config);
    let food_species: Vec<usize> =
        (0..plants.len()).filter(|s| !matches!(plants[*s].growth, Growth::None) && !toxic.contains(s)).collect();
    let h = &run.health;
    let travel = (0..y.len()).filter_map(|i| travel_of_year(run, i)).max_by(|a, b| a.ratio().total_cmp(&b.ratio()));
    let sum = |f: fn(&Acc) -> u64| y.iter().map(f).sum::<u64>();
    Targets {
        food_ratio: y
            .iter()
            .map(|a| if a.food_max > 0.0 { a.food_min * 100.0 / a.food_max } else { 100.0 })
            .fold(0.0, f64::max),
        species: y
            .iter()
            .map(|a| food_species.iter().filter(|s| a.eaten.get(**s).is_some_and(|e| *e > 0)).count())
            .min()
            .unwrap_or(0),
        travel,
        water_ratio: run.water_ratio.iter().map(|(s, w)| pct(*s, *w)).fold(0.0, f64::max),
        dried: y
            .iter()
            .filter(|a| a.agent_ticks > 0)
            .map(|a| a.dried as f64 / (a.agent_ticks as f64 / TICKS_PER_YEAR as f64))
            .fold(f64::MAX, f64::min),
        critical: pct(sum(|a| a.critical_ticks), sum(|a| a.agent_ticks)),
        critical_founders: pct(sum(|a| a.founder_critical), sum(|a| a.founder_ticks)),
        alive_year1: run.life.founders_alive(TICKS_PER_YEAR - 1),
        deaths: y.iter().map(|a| a.deaths.values().sum::<u32>()).sum(),
        out_of_band: y
            .iter()
            .map(|a| pct(a.out_of_band[0], a.felt_n[0]).max(pct(a.out_of_band[1], a.felt_n[1])))
            .fold(f64::MAX, f64::min),
        huddle: mean(sum(|a| a.huddle) as i64, sum(|a| a.night_asleep)),
        infections: h.infections.iter().map(|w| w.iter().sum()).collect(),
        chain: h.longest_chain(),
        sick: h.sick_share(),
        harm_deaths: h.ages.iter().filter(|(c, _)| matches!(c, DeathCause::Illness | DeathCause::Injury)).count(),
        alive_end: run.life.founders_alive(y.len() as u64 * TICKS_PER_YEAR - 1),
        food_aversion: h.aversion(false),
        water_aversion: h.aversion(true),
        old_age_deaths: h.ages.iter().filter(|(c, _)| *c == DeathCause::OldAge).count(),
        old_age_median: h.median_age(Some(DeathCause::OldAge)),
        life: run.life.clone(),
        population: y.last().map_or(0, |a| a.alive_end),
        ended: run.ended,
        cohesion: run.cohesion.clone(),
        night: run.night.clone(),
    }
}

fn yes(ok: bool) -> &'static str {
    if ok { "да" } else { "НЕТ" }
}

/// A target set for the 5-year run on its own: not judged in a longer or
/// fed run (the ageing run), where it cannot hold.
fn yes_plain(ok: bool, plain: bool) -> &'static str {
    if plain { yes(ok) } else { "не проверяется (цель «Группы» на 5 лет без --feed)" }
}

fn targets_text(t: &Targets, plain: bool, group: bool, out: &mut String) {
    let travel = match &t.travel {
        Some(v) => format!(
            "{} — {:.0} против {:.0} ({}), ×{}: {}",
            v.low.0,
            v.low.2,
            v.high.2,
            v.high.0,
            dec(v.ratio(), 1),
            yes(v.ratio() >= 1.5)
        ),
        None => format!("нет целого года: {}", yes(false)),
    };
    let lines = [
        format!(
            "еда вокруг группы (доля пика в окне переписи): минимум ≤ 30 % максимума — худший год {:.0} %: {}",
            t.food_ratio,
            yes(t.food_ratio <= 30.0)
        ),
        format!("съедено видов за год ≥ 4 — не меньше {}: {}", t.species, yes(t.species >= 4)),
        format!(
            "в месяц, когда еды меньше всего, агенты обходят больше мест (разных участков в день ≥ 1,5 × месяца, когда еды больше всего; лучший год) — {travel}"
        ),
        format!(
            "вода в конце августа ≤ 75 % конца февраля — худший год {:.0} %: {}",
            t.water_ratio,
            yes(t.water_ratio <= 75.0)
        ),
        format!(
            "высохших запомненных мест с водой ≥ 1 на агента в год — не меньше {}: {}",
            dec(t.dried, 1),
            yes(t.dried >= 1.0)
        ),
        format!(
            "время с критической нуждой 1–15 % (у основателей) — {} %, у всех {} %: {}",
            dec(t.critical_founders, 1),
            dec(t.critical, 1),
            yes_plain((1.0..=15.0).contains(&t.critical_founders), plain)
        ),
        format!(
            "основателей живых после 1-го года ≥ 5 — {}: {}; смертей за всё время {}",
            t.alive_year1,
            if group { yes(t.alive_year1 >= 5) } else { "не проверяется (цель «Группы»)" },
            t.deaths
        ),
        format!(
            "ощущаемая вне удобной полосы ≥ 20 % ночей или дней — не меньше {:.0} %: {}",
            t.out_of_band,
            yes(t.out_of_band >= 20.0)
        ),
        format!("соседей рядом во сне ночью > 0,5 — {}: {}", dec(t.huddle, 2), yes(t.huddle > 0.5)),
    ];
    let _ = writeln!(out, "  цели части 1:");
    for l in lines {
        let _ = writeln!(out, "    {l}");
    }
}

fn targets2_text(t: &Targets, config: &WorldConfig, years: u64, plain: bool, out: &mut String) {
    let catalog = &config.catalog;
    let diseases: Vec<String> =
        catalog.diseases.iter().zip(&t.infections).map(|(d, n)| format!("{} {n}", d.name)).collect();
    let food = &t.food_aversion;
    let water = &t.water_aversion;
    let aversion = match food.drop() {
        Some(d) => format!("{} (случаев {}): {}", change(Some(d)), food.cases, yes(d >= 80.0)),
        None => "случаев нет".to_string(),
    };
    let bad_water = match water.drop() {
        Some(d) => format!(
            "{} → {} раз в день, {} (случаев {}): {}",
            dec(water.before, 2),
            dec(water.after, 2),
            change(Some(d)),
            water.cases,
            yes(d >= 50.0)
        ),
        None => "случаев нет".to_string(),
    };
    let mut lines = vec![
        format!("заражений по болезням: {}", diseases.join(", ")),
        format!("цепочка заражений ≥ 3 агентов — самая длинная {}: {}", t.chain, yes(t.chain >= 3)),
        format!("доля времени больны 2–15 % — {} %: {}", dec(t.sick, 1), yes((2.0..=15.0).contains(&t.sick))),
        if config.preset == Preset::Group {
            format!(
                "основателей живых в конце ≥ 4 из {} — {}: {}",
                config.agent_count,
                t.alive_end,
                yes_plain(t.alive_end >= 4, plain)
            )
        } else {
            format!("основателей живых в конце — {}: не проверяется (цель «Группы»)", t.alive_end)
        },
        format!("после отравления едят того же вида ≥ 80 % меньше — {aversion}"),
        format!("к месту с плохой водой ходят пить хотя бы вдвое реже — {bad_water}"),
    ];
    if years >= 60 {
        lines.push(match t.old_age_median {
            Some(m) => format!(
                "возраст смерти от старости, медиана 65–80 лет — {} (смертей {}): {}",
                dec(m, 1),
                t.old_age_deaths,
                yes((65.0..=80.0).contains(&m))
            ),
            None => format!("возраст смерти от старости, медиана 65–80 лет — смертей нет: {}", yes(false)),
        });
    }
    let _ = writeln!(out, "  цели части 2:");
    for l in lines {
        let _ = writeln!(out, "    {l}");
    }
}

/// Share in per cent with its counts: «12,5 % (3 из 24)».
fn share_of(n: u32, of: u32) -> String {
    if of == 0 {
        "— (нет случаев)".to_string()
    } else {
        format!("{} % ({n} из {of})", dec(pct(n.into(), of.into()), 1))
    }
}

/// A target judged only in a full run (30 years, no operator help).
fn judged(ok: bool, full: bool) -> &'static str {
    if full { yes(ok) } else { "не проверяется (цель 30 лет без --feed)" }
}

/// Part 3 numbers of one seed.
fn targets3_text(t: &Targets, preset: Preset, full: bool, out: &mut String) {
    let l = &t.life;
    let births = l.births.len() as u32;
    let survived = t.ended.is_none();
    let mut lines = Vec::new();
    match preset {
        Preset::Group | Preset::Band => {
            lines.push(format!("рождений ≥ 10 — {births}: {}", judged(births >= 10, full)));
            lines.push(format!(
                "третье поколение родилось — старшее поколение {}: {}",
                l.max_generation,
                if survived {
                    judged(l.third_generation(), full)
                } else {
                    "не проверяется (вымерли)"
                }
            ));
            lines.push(match t.ended {
                Some(_) => "население вымерло".to_string(),
                None => {
                    format!("живых в конце 6–80 — {}: {}", t.population, judged((6..=80).contains(&t.population), full))
                }
            });
        }
        Preset::Pair => {
            lines.push(format!("рождений ≥ 3 — {births}: {}", judged(births >= 3, full)));
            lines.push(format!("живых в конце — {}{}", t.population, if survived { "" } else { " (вымерли)" }));
        }
    }
    let ratio = |g: usize| if l.founder_sd[g] > 0.0 { l.end_sd[g] * 100.0 / l.founder_sd[g] } else { 0.0 };
    lines.push(format!(
        "зачатий {}, выкидышей {}, пар {} (родитель с ребёнком {}, дети одной матери {}, дети одного отца от разных матерей {}), двоен {}",
        l.conceptions,
        l.miscarriages,
        l.matings,
        l.parent_child,
        l.siblings,
        l.half_siblings,
        l.twin_deliveries()
    ));
    lines.push(format!(
        "из пар двух рождённых в мире ({}) между детьми одной матери или одного отца — {}",
        l.world_born, l.world_born_siblings
    ));
    lines.push(adults_text(&[l]));
    let none: Vec<String> =
        l.women.iter().enumerate().filter(|(_, n)| **n == 0).map(|(i, _)| (i + 1).to_string()).collect();
    lines.push(if none.is_empty() {
        "взрослая женщина была в конце каждого года".to_string()
    } else {
        let gaps: Vec<String> = l
            .women_gaps(WOMEN_GAP)
            .iter()
            .map(|(from, n, starved)| {
                let why = if *starved { "от голода" } else { "не от голода" };
                format!("годы {from}–{}, последние женщины умерли {why}", from + n - 1)
            })
            .collect();
        let gaps = if gaps.is_empty() {
            String::new()
        } else {
            format!("; больше {WOMEN_GAP} лет подряд: {}", gaps.join("; "))
        };
        format!("лет без взрослой женщины в конце года — {} (годы {}){gaps}", none.len(), none.join(", "))
    });
    lines.push(format!(
        "дети, дожившие до года, — {}; из них умерли до 15 лет при живой матери — {}",
        l.past_infancy, l.left_alive_mother
    ));
    let (twins, lived) = l.second_twins();
    if twins > 0 {
        lines.push(format!(
            "вторые дети из двоен, родившиеся не позже чем за год до конца, — {twins}; дожили до года — {lived}"
        ));
    }
    lines.push(format!(
        "разброс признаков у живых в конце, % разброса основателей: {}",
        HEREDITY
            .iter()
            .enumerate()
            .map(|(g, e)| format!("{} {:.0} %", e.id(), ratio(g)))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    let _ = writeln!(out, "  цели части 3 («{}»):", preset.name());
    for line in lines {
        let _ = writeln!(out, "    {line}");
    }
}

/// More year-ends in a row than this with no adult woman fail the part 3
/// target, when the last women starved.
const WOMEN_GAP: usize = 3;

/// Starvation deaths per 100 years lived by adults of a class.
fn starved_rate(lives: &[&LifeTrack], class: usize) -> Option<f64> {
    let years = lives.iter().map(|l| l.adult_days[class]).sum::<u64>() as f64 / 365.0;
    let starved: u32 = lives.iter().map(|l| l.adult_starved[class]).sum();
    (years > 0.0).then(|| f64::from(starved) * 100.0 / years)
}

/// Deaths of adults by class, with the years lived in it: mothers with
/// milk must not starve much more often than the others.
fn adults_text(lives: &[&LifeTrack]) -> String {
    let parts: Vec<String> = ADULT_CLASSES
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let years = lives.iter().map(|l| l.adult_days[i]).sum::<u64>() as f64 / 365.0;
            let deaths: u32 = lives.iter().map(|l| l.adult_deaths[i]).sum();
            let starved: u32 = lives.iter().map(|l| l.adult_starved[i]).sum();
            let rate = if years > 0.0 { dec(f64::from(starved) * 100.0 / years, 1) } else { "—".to_string() };
            format!(
                "{name} — {} чел.-лет, умерло {deaths}, от голода {starved} ({rate} на 100 чел.-лет)",
                dec(years, 1)
            )
        })
        .collect();
    format!("взрослые (16 лет и старше): {}", parts.join("; "))
}

/// Part 3 numbers over all seeds.
fn life_summary(summary: &[(u64, f64, Targets)], preset: Preset, full: bool, out: &mut String) {
    let lives: Vec<&LifeTrack> = summary.iter().map(|(_, _, t)| &t.life).collect();
    let sum = |f: &dyn Fn(&LifeTrack) -> u32| lives.iter().map(|l| f(l)).sum::<u32>();
    let births = sum(&|l| l.births.len() as u32);
    let alive = summary.iter().filter(|(_, _, t)| t.ended.is_none()).count();
    let seeds = summary.len();
    say!(out, "Часть 3 за все зёрна («{}»):", preset.name());
    say!(out, "  {}", adults_text(&lives));
    say!(
        out,
        "  лет без взрослой женщины в конце года, по зёрнам: {}",
        lives.iter().map(|l| l.years_without_women().to_string()).collect::<Vec<_>>().join(" / ")
    );
    if preset == Preset::Group {
        let (nursing, other) = (starved_rate(&lives, 0), starved_rate(&lives, 1));
        let rate = |r: Option<f64>| r.map_or("—".to_string(), |r| dec(r, 1));
        say!(
            out,
            "  кормящие женщины умирают от голода не больше чем вдвое чаще остальных женщин — {} против {} на 100 чел.-лет: {}",
            rate(nursing),
            rate(other),
            judged(nursing.unwrap_or(0.0) <= 2.0 * other.unwrap_or(0.0), full)
        );
        let starved_gaps: Vec<String> = summary
            .iter()
            .flat_map(|(seed, _, t)| {
                t.life
                    .women_gaps(WOMEN_GAP)
                    .into_iter()
                    .filter(|g| g.2)
                    .map(move |(from, n, _)| format!("зерно {seed}, годы {from}–{}", from + n - 1))
            })
            .collect();
        say!(
            out,
            "  больше {WOMEN_GAP} лет подряд без взрослой женщины, когда последние умерли от голода, — {}: {}",
            if starved_gaps.is_empty() { "нет".to_string() } else { starved_gaps.join("; ") },
            judged(starved_gaps.is_empty(), full)
        );
    }
    say!(
        out,
        "  дети, дожившие до года, — {}; из них умерли до 15 лет при живой матери — {}",
        sum(&|l| l.past_infancy),
        sum(&|l| l.left_alive_mother)
    );
    let (twins, lived) = lives.iter().map(|l| l.second_twins()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    say!(out, "  вторые дети из двоен, родившиеся не позже чем за год до конца, — {twins}; дожили до года — {lived}");
    if preset == Preset::Pair {
        let above = summary.iter().filter(|(_, _, t)| t.population > 2).count();
        say!(out, "  рождений ≥ 3 в каждом зерне: {}", judged(lives.iter().all(|l| l.births.len() >= 3), full));
        say!(
            out,
            "  живых в конце больше 2 хотя бы в 2 зёрнах из 3 — {above} из {seeds}: {}",
            judged(above >= 2.min(seeds), full)
        );
        return;
    }
    say!(
        out,
        "  рождений {births}; не вымерли {alive} из {seeds} (нужно ≥ 2): {}",
        judged(alive >= 2.min(seeds), full)
    );
    let (n1, d1) = lives.iter().map(|l| l.died_before(1)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let (n15, d15) = lives.iter().map(|l| l.died_before(15)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let infant = pct(d1.into(), n1.into());
    let young = pct(d15.into(), n15.into());
    say!(
        out,
        "  умерли до года 5–35 % — {}: {}",
        share_of(d1, n1),
        judged(n1 > 0 && (5.0..=35.0).contains(&infant), full)
    );
    say!(
        out,
        "  умерли до 15 лет 15–55 % — {}: {}",
        share_of(d15, n15),
        judged(n15 > 0 && (15.0..=55.0).contains(&young), full)
    );
    let maternal = sum(&|l| l.maternal_deaths);
    let m = pct(maternal.into(), births.into());
    say!(
        out,
        "  матери умерли при родах 0,3–4 % рождений — {}: {}",
        share_of(maternal, births),
        judged((0.3..=4.0).contains(&m), full)
    );
    let deliveries = sum(&|l| l.deliveries.len() as u32);
    let twins = sum(&LifeTrack::twin_deliveries);
    say!(
        out,
        "  двойни ≤ 3 % родов — {}: {}",
        share_of(twins, deliveries),
        judged(pct(twins.into(), deliveries.into()) <= 3.0, full)
    );
    let males = sum(&LifeTrack::males);
    let male = pct(males.into(), births.into());
    say!(
        out,
        "  мальчиков 40–60 % рождений — {}: {}",
        share_of(males, births),
        judged(births > 0 && (40.0..=60.0).contains(&male), full)
    );
    let pooled = |f: &dyn Fn(&LifeTrack) -> (f64, u32)| {
        let (s, n) = lives.iter().map(|l| f(l)).fold((0.0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        (n > 0).then(|| (s / f64::from(n), n))
    };
    let years = |v: Option<(f64, u32)>, lo: f64, hi: f64| match v {
        Some((m, n)) => format!("{} (случаев {n}): {}", dec(m, 1), judged((lo..=hi).contains(&m), full)),
        None => format!("случаев нет: {}", judged(false, full)),
    };
    say!(
        out,
        "  промежуток между родами, когда прежний ребёнок дожил до 2 лет, 2–5 лет — {}",
        years(pooled(&LifeTrack::intervals), 2.0, 5.0)
    );
    say!(
        out,
        "  возраст матери при первых родах 17–28 лет — {}",
        years(pooled(&LifeTrack::first_birth_ages), 17.0, 28.0)
    );
    let matings = sum(&|l| l.matings);
    let parent = sum(&|l| l.parent_child);
    let siblings = sum(&|l| l.siblings);
    say!(out, "  пар родителя с ребёнком нет — {parent} из {matings} пар: {}", yes(parent == 0));
    say!(
        out,
        "  пары детей одной матери < 5 % пар, когда есть неродственный взрослый другого пола — {}: {}",
        share_of(siblings, matings),
        yes(pct(siblings.into(), matings.into()) < 5.0)
    );
    let half = sum(&|l| l.half_siblings);
    say!(
        out,
        "  пары детей одного отца от разных матерей (то же условие; мозг узнаёт родню только по общему детству) — {}; вместе с детьми одной матери — {}",
        share_of(half, matings),
        share_of(siblings + half, matings)
    );
    say!(
        out,
        "  из пар двух рождённых в мире между детьми одной матери или одного отца — {}",
        share_of(sum(&|l| l.world_born_siblings), sum(&|l| l.world_born))
    );
    for (g, e) in HEREDITY.iter().enumerate() {
        let mut s = [0.0; 5];
        for l in &lives {
            for (a, b) in s.iter_mut().zip(l.heredity(g)) {
                *a += b;
            }
        }
        let line = match slope(s) {
            Some(k) => format!("{} (детей {:.0}): {}", dec(k, 2), s[0], judged((0.3..=0.9).contains(&k), full)),
            None => format!("мало данных: {}", judged(false, full)),
        };
        say!(out, "  наследуемость {}: наклон «ребёнок от среднего родителей» 0,3–0,9 — {line}", e.id());
    }
    let kept = lives
        .iter()
        .flat_map(|l| (0..HEREDITY.len()).map(move |g| (l.founder_sd[g], l.end_sd[g])))
        .filter(|(f, _)| *f > 0.0)
        .map(|(f, e)| e * 100.0 / f)
        .fold(f64::MAX, f64::min);
    if kept < f64::MAX {
        say!(
            out,
            "  разброс признаков в конце ≥ 50 % основателей — худший {:.0} %: {}",
            kept,
            judged(kept >= 50.0, full)
        );
    }
    let care = lives
        .iter()
        .map(|l| l.care())
        .fold([(0, 0); 2], |a, b| [(a[0].0 + b[0].0, a[0].1 + b[0].1), (a[1].0 + b[1].0, a[1].1 + b[1].1)]);
    let rate = |(n, ok): (u32, u32)| if n == 0 { None } else { Some(f64::from(ok) / f64::from(n)) };
    let line = match (rate(care[0]), rate(care[1])) {
        (Some(a), Some(b)) => format!(
            "с матерью {} % ({} из {}), без матери {} % ({} из {}): {}",
            dec(a * 100.0, 0),
            care[0].1,
            care[0].0,
            dec(b * 100.0, 0),
            care[1].1,
            care[1].0,
            judged(a >= 2.0 * b, full)
        ),
        (Some(a), None) => {
            format!("с матерью {} % ({} из {}), без матери случаев нет", dec(a * 100.0, 0), care[0].1, care[0].0)
        }
        _ => "случаев нет".to_string(),
    };
    say!(out, "  уход: дожили до года с живой матерью хотя бы вдвое чаще, чем без неё — {line}");
}

/// A finished balance audit.
pub struct Audit {
    /// The report: the same options give the same text, byte for byte.
    pub report: String,
    /// Speed of every seed's run on this computer, ticks per second, in the
    /// order of the seeds. Not part of the report: it varies run to run.
    pub speed: Vec<(u64, f64)>,
}

/// Lives every seed of `opts` in memory (one thread per seed) and writes
/// the balance report.
pub fn audit(opts: &AuditOptions) -> Result<Audit> {
    audit_ticks(opts, opts.years * TICKS_PER_YEAR)
}

/// [`audit`] with every run stopped after `ticks` ticks (the tests' short runs).
fn audit_ticks(opts: &AuditOptions, ticks: Tick) -> Result<Audit> {
    let mut doc = String::new();
    let c = &opts.config;
    let climate = c.catalog.climate(&c.climate).map_or(c.climate.clone(), |p| p.name.clone());
    say!(
        doc,
        "Аудит: «{}», климат «{climate}», агентов {}, местность без края (участок 75 м), лет {}, зёрна {}; журналы на диск не пишутся.",
        c.preset.name(),
        c.agent_count,
        opts.years,
        opts.seeds.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
    );
    if !opts.without.is_empty() {
        say!(doc, "Без болезней (--without): {}.", opts.without.join(", "));
    }
    if opts.feed {
        say!(doc, "Оператор кормит и поит агентов, когда голод или жажда выше 50 % (--feed).");
    }
    let land = |patches: &[Patch]| {
        let mut by: BTreeMap<u16, usize> = BTreeMap::new();
        for p in patches {
            *by.entry(p.species).or_default() += 1;
        }
        by.iter()
            .map(|(s, n)| {
                let name = if *s == NO_SPECIES {
                    "без растений"
                } else {
                    c.catalog.plants[usize::from(*s)].id.as_str()
                };
                format!("{name} {n}")
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let runs: Vec<Result<Run>> = std::thread::scope(|scope| {
        let handles: Vec<_> = opts
            .seeds
            .iter()
            .map(|&seed| {
                scope.spawn(move || run_one(seed, opts.years, ticks, &opts.config, opts.feed, &RunNumbers::default()))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| anyhow::bail!("поток аудита упал"))).collect()
    });
    let mut deaths = 0;
    let mut summary = Vec::new();
    let mut wound_runs = Vec::new();
    for (seed, run) in opts.seeds.iter().zip(runs) {
        let run = run?;
        let t = targets(&run, c);
        deaths += t.deaths;
        summary.push((*seed, run.ticks_per_sec, t));
        let mut cfg = c.clone();
        cfg.seed = *seed;
        let (w, _) = World::genesis(cfg)?;
        let mut out = String::new();
        report(&run, c, &mut out);
        run.wounds.text(&mut out);
        wound_runs.push((*seed, run.wounds.clone()));
        say!(doc, "{out}");
        if !run.deaths.is_empty() {
            say!(doc, "  смерти:");
            for d in run.deaths.iter().take(DEATHS_LISTED) {
                say!(doc, "    {d}");
            }
            if run.deaths.len() > DEATHS_LISTED {
                say!(doc, "    … и ещё {} (по годам — в таблице выше)", run.deaths.len() - DEATHS_LISTED);
            }
        }
        // The start window: at tick 0 the census window is it.
        let window = w.state().census;
        let patches = window_patches(&w, window);
        let (sx, sy) = (w.state().start.x, w.state().start.y);
        say!(
            doc,
            "  стартовое окно: квадраты ({}, {})…({}, {}), старт на участке ({sx}, {sy}) — {} от начала координат",
            window.cx,
            window.cy,
            window.cx + 1,
            window.cy + 1,
            crate::distance(i64::from(sx.abs().max(sy.abs())) * crate::PATCH_M)
        );
        say!(doc, "  участки стартового окна по видам: {}", land(&patches));
        let bounds = [3u8, 10, 15, 20, 25, 30, 40, 60, 255];
        let mut by = [0usize; 9];
        for p in patches.iter().filter(|p| p.basin > 0) {
            by[bounds.iter().position(|b| p.basin <= *b).unwrap_or(8)] += 1;
        }
        let parts: Vec<String> = bounds.iter().zip(by).map(|(b, n)| format!("≤{b} {n}")).collect();
        say!(doc, "  котловины стартового окна по глубине, дм: {}", parts.join(", "));
    }
    say!(doc, "\n=== Итог ===");
    let group = c.preset == Preset::Group;
    let plain = opts.years <= 5 && !opts.feed && group;
    let full = opts.years >= 30 && !opts.feed;
    for (seed, _, t) in &summary {
        let mut out = String::new();
        targets_text(t, plain, group, &mut out);
        targets2_text(t, c, opts.years, plain, &mut out);
        targets3_text(t, c.preset, full, &mut out);
        t.cohesion.text(group && !opts.feed, &mut out);
        t.night.text(&mut out);
        say!(doc, "Зерно {seed}:\n{}", out.trim_end());
    }
    say!(doc, "Смертей за все зёрна: {deaths} (нужна хотя бы одна): {}", yes(deaths >= 1));
    let missing: Vec<&str> = c
        .catalog
        .diseases
        .iter()
        .enumerate()
        .filter(|(d, _)| summary.iter().all(|(_, _, t)| t.infections[*d] == 0))
        .map(|(_, d)| d.name.as_str())
        .collect();
    let all =
        if missing.is_empty() { "да".to_string() } else { format!("НЕТ (не было: {})", missing.join(", ")) };
    say!(doc, "Каждая болезнь хотя бы раз за все зёрна: {all}");
    let harm: usize = summary.iter().map(|(_, _, t)| t.harm_deaths).sum();
    say!(doc, "Смертей от болезни и ран за все зёрна ≥ 2 — {harm}: {}", yes_plain(harm >= 2, plain));
    life_summary(&summary, c.preset, full, &mut doc);
    let mut out = String::new();
    let wound_runs: Vec<(u64, &wounds::WoundTrack)> = wound_runs.iter().map(|(s, t)| (*s, t)).collect();
    wounds::summary(&wound_runs, opts.years <= 5 && !opts.feed && group, &mut out);
    doc.push_str(&out);
    Ok(Audit { report: doc, speed: summary.iter().map(|(seed, tps, _)| (*seed, *tps)).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(seeds: Vec<u64>) -> Audit {
        let options = AuditOptions { seeds, years: 1, config: genesis_pack::mvp(1), feed: false, without: Vec::new() };
        // An hour of the world: a debug build lives a few dozen ticks a second.
        audit_ticks(&options, genesis_core::TICKS_PER_HOUR).unwrap()
    }

    #[test]
    fn report_is_deterministic_and_has_no_speed() {
        let a = short(vec![1, 7]);
        let b = short(vec![1, 7]);
        assert_eq!(a.report, b.report);
        assert!(a.report.contains("\n=== Зерно 1 ===\n"), "{}", a.report);
        assert!(a.report.contains("\nЗерно 7:\n"), "{}", a.report);
        assert!(!a.report.contains("тактов/с"), "{}", a.report);
        assert_eq!(a.speed.iter().map(|(seed, _)| *seed).collect::<Vec<_>>(), [1, 7]);
        assert!(a.speed.iter().all(|(_, tps)| *tps > 0.0));
    }
}
