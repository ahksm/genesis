//! `genesis bench --audit`: runs worlds in memory (no logs on disk) for
//! whole years and prints the balance numbers by month and by year.
//! Floating point is fine here: nothing feeds back into a world.

use anyhow::Result;
use genesis_brain::Brain;
use genesis_brain::v0::BrainV0;
use genesis_core::flora::FloraTable;
use genesis_core::{
    Action, Activity, ClimateTable, DeathCause, Growth, NO_SPECIES, Need, Pos, TICKS_PER_DAY, TICKS_PER_YEAR,
    TickInputs, World, WorldConfig,
};
use genesis_view::text;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub struct AuditOptions {
    pub seeds: Vec<u64>,
    pub years: u64,
    pub config: WorldConfig,
}

/// What an agent did in a tick, for the time split.
const ACTIONS: [&str; 6] = ["сон", "отдых", "стоит", "идёт", "ест", "пьёт"];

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
    }
}

/// Sums over one calendar month (or a year: the same fields).
#[derive(Clone, Default)]
struct Acc {
    days: u64,
    agent_ticks: u64,
    critical_ticks: u64,
    critical_by: [u64; 5],
    /// Hunger, thirst, energy, health; core temperature in deci-°C.
    needs: [i64; 4],
    core: i64,
    actions: [u64; 6],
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
}

impl Acc {
    fn new(species: usize) -> Self {
        Self {
            food: vec![0; species],
            eaten: vec![0; species + 1],
            food_min: f64::MAX,
            food_max: 0.0,
            ..Self::default()
        }
    }

    fn share(&self, n: u64) -> f64 {
        if self.agent_ticks == 0 { 0.0 } else { n as f64 * 100.0 / self.agent_ticks as f64 }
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
fn production(world: &World, flora: &FloraTable, species: u16, first_day: u64) -> f64 {
    let t = world.terrain();
    let rich: u64 = (0..t.cells()).filter(|i| t.species_at(*i) == species).map(|i| u64::from(t.richness_at(i))).sum();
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
}

fn run_one(seed: u64, years: u64, base: &WorldConfig) -> Result<Run> {
    let mut config = base.clone();
    config.seed = seed;
    let (mut world, _) = World::genesis(config)?;
    let mut brain = BrainV0::new(seed, 0);
    let cal = world.calendar();
    let catalog = world.config().catalog.clone();
    let n_species = catalog.plants.len();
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
    for tick in 0..years * TICKS_PER_YEAR {
        let year = (tick / TICKS_PER_YEAR) as usize;
        if run.years.len() <= year {
            run.years.push(Acc::new(n_species));
            let first_day = cal.day(tick);
            run.production.push((0..n_species as u16).map(|s| production(&world, &flora, s, first_day)).collect());
        }
        let time = cal.time(tick);
        let key = (time.year, time.month);
        if run.months.last().is_none_or(|(k, _)| *k != key) {
            run.months.push((key, Acc::new(n_species)));
        }

        let obs = world.observations();
        let decisions = brain.decide_batch(tick, &obs);
        let before: BTreeMap<u64, Pos> = world.state().pos.iter().map(|(id, p)| (id.0, *p)).collect();
        let events = world.step(&TickInputs { tick, decisions: decisions.clone(), commands: Vec::new() })?;
        for e in &events {
            if let (genesis_core::EventKind::Died { cause, .. }, Some(a)) = (&e.kind, e.agent)
                && let Some(b) = last_body.get(&a.0)
            {
                run.deaths.push(format!(
                    "{a} {} — {}; за такт до смерти: голод {}, жажда {}, силы {}, тело {}, ощущал {}, мокрый {}‰",
                    text::when(&cal, e.tick),
                    text::death_cause(*cause).1,
                    text::percent(b.hunger),
                    text::percent(b.thirst),
                    text::percent(b.energy),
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
        let sample = match minute {
            240 => Some(0),
            900 => Some(1),
            _ => None,
        };
        let air = i64::from(world.now().air);

        let (months, years_acc) = (&mut run.months, &mut run.years);
        for acc in [&mut months.last_mut().unwrap().1, &mut years_acc[year]] {
            for (id, body) in state.body.iter() {
                let Some(&(_, p, asleep)) = agents.iter().find(|a| a.0 == id.0) else { continue };
                acc.agent_ticks += 1;
                if body.critical.iter().any(Option::is_some) {
                    acc.critical_ticks += 1;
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
                let near = |r: i32| {
                    agents.iter().filter(|o| o.0 != id.0 && (o.1.x - p.x).abs().max((o.1.y - p.y).abs()) <= r).count()
                        as u64
                };
                if asleep {
                    if night {
                        acc.night_asleep += 1;
                        acc.huddle += near(1);
                    }
                } else {
                    acc.awake += 1;
                    let n = near(sight);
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
            let total: f64 =
                ds.food.iter().zip(&relief).map(|(u, r)| *u as f64 * r).sum::<f64>() + ds.food_extra as f64;
            let eaten: Vec<u64> = ds.eaten.iter().zip(&prev_eaten).map(|(a, b)| a - b).collect();
            prev_eaten = ds.eaten.clone();
            let mut dried = 0u64;
            for id in world.state().body.ids() {
                if let Some(m) = brain.memory_summary(id) {
                    let before = dried_seen.insert(id.0, m.water_dried).unwrap_or(0);
                    dried += u64::from(m.water_dried.saturating_sub(before));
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
                acc.water += u64::from(ds.water_cells);
                acc.frozen += u64::from(ds.frozen_cells);
                acc.snow_days += u64::from(ds.snow_cover);
                acc.rain_mm += u64::from(ds.rain_mm);
                acc.rain_days += u64::from(ds.rain_mm > 0);
                for (c, n) in &ds.deaths {
                    *acc.deaths.entry(*c).or_default() += n;
                }
                acc.alive_end = ds.alive;
                acc.dried += dried;
                acc.cells += visited.values().map(|v| v.len() as u64).sum::<u64>();
                acc.cell_days += visited.len() as u64;
            }
            visited.clear();
            let (m, d) = (ds.date.month, ds.date.day);
            if m == 8 && d >= 22 {
                late.0 += u64::from(ds.water_cells);
                late.1 += 1;
            }
            if m == 2 && d >= 19 {
                late.2 += u64::from(ds.water_cells);
                late.3 += 1;
            }
        }
        if (tick + 1).is_multiple_of(TICKS_PER_YEAR) {
            run.water_ratio.push((late.0 / late.1.max(1), late.2 / late.3.max(1)));
            late = (0, 0, 0, 0);
        }
    }
    run.ticks_per_sec = (years * TICKS_PER_YEAR) as f64 / started.elapsed().as_secs_f64();
    Ok(run)
}

fn deaths_text(d: &BTreeMap<DeathCause, u32>) -> String {
    if d.is_empty() {
        return "—".into();
    }
    d.iter().map(|(c, n)| format!("{} {n}", text::death_cause(*c).1)).collect::<Vec<_>>().join(", ")
}

fn report(run: &Run, config: &WorldConfig, out: &mut String) {
    let catalog = &config.catalog;
    let std_unit = f64::from(config.physiology.hunger_relief_per_unit);
    let relief: Vec<f64> = catalog.plants.iter().map(|p| f64::from(p.food.hunger_relief) / std_unit).collect();
    let food_species: Vec<usize> =
        (0..catalog.plants.len()).filter(|s| !matches!(catalog.plants[*s].growth, Growth::None)).collect();
    let need_per_year = f64::from(config.physiology.hunger_per_tick) * TICKS_PER_YEAR as f64 / std_unit;
    let _ = writeln!(out, "\n=== Зерно {} · {} тактов/с ===", run.seed, text::int(run.ticks_per_sec as u64));
    let _ = writeln!(
        out,
        "месяц      живых смерти                  крит%  голод жажда  силы здор.  ядро  {}  шаг/дн кл/дн видно≥1% рядом-ночью  возд04 возд15 ощущ04 ощущ15 вне04% вне15%",
        ACTIONS.iter().map(|a| format!("{a:>5}")).collect::<String>()
    );
    // A run of whole years ends a few hours into its last month: that
    // stub has no day end and is left out.
    for ((year, month), a) in run.months.iter().filter(|(_, a)| a.days > 0) {
        let n = a.agent_ticks.max(1);
        let agent_days = a.agent_ticks as f64 / TICKS_PER_DAY as f64;
        let _ = writeln!(
            out,
            "{:<8} {:>2} {:>5} {:<23} {:>5} {:>5.0} {:>5.0} {:>5.0} {:>5.0} {:>5} {} {:>7.0} {:>5.0} {:>8} {:>11}  {:>6} {:>6} {:>6} {:>6} {:>6.0} {:>6.0}",
            text::MONTH_NAMES[usize::from(month - 1)],
            year,
            a.alive_end,
            deaths_text(&a.deaths),
            dec(a.share(a.critical_ticks), 1),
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
        "\nеда (ст. ед. = {} голода; доступно — среднее за день на карте, съедено — за месяц)",
        text::int(std_unit as u64)
    );
    let _ = writeln!(
        out,
        "месяц       доступно мин–макс    {}  | съедено {}  опер.  | вода  лёд  снег дождь мм/дней",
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
    for (i, y) in run.years.iter().enumerate() {
        let n = y.agent_ticks.max(1);
        let prod: f64 = run.production[i].iter().zip(&relief).map(|(p, r)| p * r).sum();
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
        let _ = writeln!(
            out,
            "  еда на карте: мин {:.0}, макс {:.0} ст. ед. → мин/макс {:.0} %; съедено {:.0} ст. ед., видов съедено {}",
            y.food_min,
            y.food_max,
            if y.food_max > 0.0 { y.food_min * 100.0 / y.food_max } else { 0.0 },
            eaten_std,
            eaten_species
        );
        let _ = writeln!(
            out,
            "  урожай за год (если собирать всё): {:.0} ст. ед. = ×{} потребности {} агентов ({:.0}); по видам: {}",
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
            "  вода: клеток в конце августа {late_summer}, в конце февраля {late_winter} → {:.0} %; высохло запомненных мест с водой {} ({} на агента в год)",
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
            "  соседи: в поле зрения в среднем {} (хоть один {:.0} % бодрствования), рядом во сне ночью {}; шагов в день {:.0} (не назад {:.0}), разных клеток в день {:.0}",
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
                "  меньше всего еды — {} ({:.0} ст. ед. в день), больше всего — {} ({:.0}); разных клеток в день {:.0} против {:.0}, ×{}",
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
            "  время: {}",
            ACTIONS
                .iter()
                .zip(y.actions)
                .map(|(a, c)| format!("{a} {} %", dec(pct(c, n), 1)))
                .collect::<Vec<_>>()
                .join(", ")
        );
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
    /// Share of agent time with a critical need, whole run, %.
    critical: f64,
    /// Alive at the end of the first year.
    alive_year1: u32,
    deaths: u32,
    /// Smallest yearly share of nights or afternoons (the larger) with
    /// the felt temperature outside the comfort band, %.
    out_of_band: f64,
    /// Neighbours within one cell while asleep at night, whole run.
    huddle: f64,
}

fn targets(run: &Run, config: &WorldConfig) -> Targets {
    let y = &run.years;
    // Indices of the species that give food (a plant without food, such as
    // trees, can stand anywhere in the catalog).
    let plants = &config.catalog.plants;
    let food_species: Vec<usize> = (0..plants.len()).filter(|s| !matches!(plants[*s].growth, Growth::None)).collect();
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
        alive_year1: y.first().map_or(0, |a| a.alive_end),
        deaths: y.iter().map(|a| a.deaths.values().sum::<u32>()).sum(),
        out_of_band: y
            .iter()
            .map(|a| pct(a.out_of_band[0], a.felt_n[0]).max(pct(a.out_of_band[1], a.felt_n[1])))
            .fold(f64::MAX, f64::min),
        huddle: mean(sum(|a| a.huddle) as i64, sum(|a| a.night_asleep)),
    }
}

fn yes(ok: bool) -> &'static str {
    if ok { "да" } else { "НЕТ" }
}

fn targets_text(t: &Targets, out: &mut String) {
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
            "еда на карте: минимум ≤ 30 % максимума — худший год {:.0} %: {}",
            t.food_ratio,
            yes(t.food_ratio <= 30.0)
        ),
        format!("съедено видов за год ≥ 4 — не меньше {}: {}", t.species, yes(t.species >= 4)),
        format!(
            "в месяц, когда еды меньше всего, агенты обходят больше мест (разных клеток в день ≥ 1,5 × месяца, когда еды больше всего; лучший год) — {travel}"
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
            "время с критической нуждой 1–15 % — {} %: {}",
            dec(t.critical, 1),
            yes((1.0..=15.0).contains(&t.critical))
        ),
        format!(
            "живых после 1-го года ≥ 5 — {}: {}; смертей за всё время {}",
            t.alive_year1,
            yes(t.alive_year1 >= 5),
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

pub fn audit(opts: &AuditOptions) -> Result<()> {
    let c = &opts.config;
    let climate = c.catalog.climate(&c.climate).map_or(c.climate.clone(), |p| p.name.clone());
    println!(
        "Аудит: климат «{climate}», агентов {}, карта {}×{}, лет {}, зёрна {}; журналы на диск не пишутся.",
        c.agent_count,
        c.width,
        c.height,
        opts.years,
        opts.seeds.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
    );
    let land = |w: &World| {
        let t = w.terrain();
        let mut by: BTreeMap<u16, usize> = BTreeMap::new();
        for i in 0..t.cells() {
            *by.entry(t.species_at(i)).or_default() += 1;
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
        let handles: Vec<_> =
            opts.seeds.iter().map(|&seed| scope.spawn(move || run_one(seed, opts.years, &opts.config))).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| anyhow::bail!("поток аудита упал"))).collect()
    });
    let mut deaths = 0;
    let mut summary = Vec::new();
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
        println!("{out}");
        if !run.deaths.is_empty() {
            println!("  смерти:");
            for d in &run.deaths {
                println!("    {d}");
            }
        }
        println!("  клетки по видам: {}", land(&w));
        let t = w.terrain();
        let bounds = [3u8, 10, 15, 20, 25, 30, 40, 60, 255];
        let mut by = [0usize; 9];
        for i in (0..t.cells()).filter(|i| t.is_basin_at(*i)) {
            let d = t.basin_depth_at(i);
            by[bounds.iter().position(|b| d <= *b).unwrap_or(8)] += 1;
        }
        let parts: Vec<String> = bounds.iter().zip(by).map(|(b, n)| format!("≤{b} {n}")).collect();
        println!("  котловины по глубине, дм: {}", parts.join(", "));
    }
    println!("\n=== Итог ===");
    for (seed, tps, t) in &summary {
        let mut out = String::new();
        targets_text(t, &mut out);
        println!("Зерно {seed} ({} тактов/с):\n{}", text::int(*tps as u64), out.trim_end());
    }
    println!("Смертей за все зёрна: {deaths} (нужна хотя бы одна): {}", yes(deaths >= 1));
    Ok(())
}
