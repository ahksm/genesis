//! `genesis lab run`: an experiment — variants (sets of registry number
//! overrides) × seeds — lived in memory on several threads and summed up in
//! one table (issue #16).
//!
//! Every run is deterministic and independent of the others; the results
//! are put in the order of the experiment (variant, then seed) whatever the
//! order the threads finish in, and the table and the JSON hold nothing that
//! depends on this computer (the speed goes only to the caller). The same
//! experiment file gives the same files byte for byte.

use crate::audit::RunNumbers;
use crate::audit::indicators::{self, Indicator, Measured};
use anyhow::{Result, anyhow, bail};
use genesis_brain::{AnyBrain, Brain, Kind};
use genesis_core::numbers::{self, Override, parse_assignment};
use genesis_core::{TICKS_PER_DAY, TICKS_PER_YEAR, Tick, WorldConfig};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The experiment file as written (JSON).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileSpec {
    name: Option<String>,
    #[serde(default)]
    about: String,
    #[serde(default = "group")]
    preset: String,
    agents: Option<u32>,
    climate: Option<String>,
    years: Option<u64>,
    days: Option<u64>,
    seeds: Vec<u64>,
    #[serde(default)]
    feed: bool,
    variants: Vec<VariantSpec>,
    indicators: Option<Vec<String>>,
}

fn group() -> String {
    "group".into()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VariantSpec {
    name: String,
    /// `v0` (the default) or `v1`.
    brain: Option<String>,
    #[serde(default)]
    set: Vec<String>,
}

/// How long every run lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Years(u64),
    Days(u64),
}

impl Length {
    pub fn ticks(self) -> Tick {
        match self {
            Length::Years(y) => y * TICKS_PER_YEAR,
            Length::Days(d) => d * TICKS_PER_DAY,
        }
    }

    fn text(self) -> String {
        match self {
            Length::Years(y) => format!("лет {y}"),
            Length::Days(d) => format!("дней {d}"),
        }
    }
}

/// One variant: a name and the registry numbers it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub name: String,
    /// The overrides, checked and sorted by name (none: the default world).
    pub set: Vec<Override>,
    pub numbers: RunNumbers,
}

/// A checked experiment.
#[derive(Clone, Debug)]
pub struct Experiment {
    pub name: String,
    pub about: String,
    pub preset: String,
    pub agents: Option<u32>,
    pub climate: Option<String>,
    pub length: Length,
    pub seeds: Vec<u64>,
    /// The operator feeds and waters agents whose hunger or thirst passes
    /// half (as `genesis bench --audit --feed`).
    pub feed: bool,
    /// The first is the baseline the others are compared with.
    pub variants: Vec<Variant>,
    /// Indices into [`indicators::all`], in the order of the table.
    pub indicators: Vec<usize>,
}

/// Reads an experiment file; `default_name` (the file's stem) names it when
/// the file does not. Errors are in Russian, for the person who wrote it.
pub fn parse(text: &str, default_name: &str) -> Result<Experiment> {
    let spec: FileSpec = serde_json::from_str(text).map_err(|e| anyhow!("файл опыта не читается как JSON: {e}"))?;
    let name = spec.name.unwrap_or_else(|| default_name.to_string());
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        bail!("имя опыта «{name}» не годится для имени файла");
    }
    let length = match (spec.years, spec.days) {
        (Some(y), None) if y > 0 => Length::Years(y),
        (None, Some(d)) if d > 0 => Length::Days(d),
        _ => bail!("нужно ровно одно из «years» и «days», больше нуля"),
    };
    if spec.seeds.is_empty() {
        bail!("нужно хотя бы одно зерно («seeds»)");
    }
    for (i, s) in spec.seeds.iter().enumerate() {
        if spec.seeds[..i].contains(s) {
            bail!("зерно {s} указано дважды");
        }
    }
    if spec.variants.is_empty() {
        bail!("нужен хотя бы один вариант («variants»)");
    }
    let mut variants: Vec<Variant> = Vec::new();
    for v in spec.variants {
        if v.name.trim().is_empty() {
            bail!("у варианта нет имени");
        }
        if variants.iter().any(|x| x.name == v.name) {
            bail!("вариант «{}» указан дважды", v.name);
        }
        let parsed = v
            .set
            .iter()
            .map(|s| parse_assignment(s))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| anyhow!("вариант «{}»: {e}", v.name))?;
        let kind = Kind::parse(v.brain.as_deref().unwrap_or("v0")).map_err(|e| anyhow!("вариант «{}»: {e}", v.name))?;
        let numbers = RunNumbers::split_for(kind, &parsed).map_err(|e| anyhow!("вариант «{}»: {e}", v.name))?;
        variants.push(Variant { name: v.name, set: numbers.all(), numbers });
    }
    let all = indicators::all();
    let indicators = match spec.indicators {
        None => (0..all.len()).collect(),
        Some(keys) => {
            let mut out = Vec::new();
            for k in &keys {
                let Some(i) = all.iter().position(|x| x.key == *k) else {
                    let known: Vec<&str> = all.iter().map(|x| x.key.as_str()).collect();
                    bail!("неизвестный показатель «{k}»; есть: {}", known.join(", "));
                };
                if out.contains(&i) {
                    bail!("показатель «{k}» указан дважды");
                }
                out.push(i);
            }
            if out.is_empty() {
                bail!("список показателей («indicators») пуст");
            }
            out
        }
    };
    Ok(Experiment {
        name,
        about: spec.about,
        preset: spec.preset,
        agents: spec.agents,
        climate: spec.climate,
        length,
        seeds: spec.seeds,
        feed: spec.feed,
        variants,
        indicators,
    })
}

impl Experiment {
    /// The world every run starts from (the seed is each run's own).
    pub fn base_config(&self) -> Result<WorldConfig> {
        crate::world_config(0, self.agents, 0, self.climate.as_deref(), &self.preset)
    }
}

/// One run of the experiment: a variant on a seed (`replay`: a second run
/// of the same, for `--check-replay`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task {
    pub variant: usize,
    pub seed: u64,
    pub replay: bool,
}

/// The runs of an experiment in their order: variant by variant, the seeds
/// in the order of the file; then, with `replay`, the first seed of every
/// variant again.
pub fn tasks(exp: &Experiment, replay: bool) -> Vec<Task> {
    let mut out: Vec<Task> = (0..exp.variants.len())
        .flat_map(|variant| exp.seeds.iter().map(move |&seed| Task { variant, seed, replay: false }))
        .collect();
    if replay {
        out.extend((0..exp.variants.len()).map(|variant| Task { variant, seed: exp.seeds[0], replay: true }));
    }
    out
}

/// What one run gave.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunResult {
    pub variant: String,
    pub seed: u64,
    pub replay: bool,
    /// Ticks lived (fewer than asked when everyone died).
    pub ticks: Tick,
    /// Values in the order of [`indicators::all`].
    #[serde(skip)]
    pub values: Vec<Option<f64>>,
    /// Broken invariants, the first ones in words.
    pub violations: Vec<String>,
    pub violation_count: u64,
    /// Chain of the state hashes of every day end, and the last state hash.
    pub chain: String,
    pub last_hash: String,
    /// Set when the run stopped with an error or a panic.
    pub error: Option<String>,
}

impl RunResult {
    fn of(exp: &Experiment, task: Task, measured: Result<Measured>) -> (Self, f64) {
        let variant = exp.variants[task.variant].name.clone();
        match measured {
            Ok(m) => (
                Self {
                    variant,
                    seed: task.seed,
                    replay: task.replay,
                    ticks: m.ticks,
                    values: m.values,
                    violations: m.violations,
                    violation_count: m.violation_count,
                    chain: m.chain,
                    last_hash: m.last_hash,
                    error: None,
                },
                m.ticks_per_sec,
            ),
            Err(e) => (
                Self {
                    variant,
                    seed: task.seed,
                    replay: task.replay,
                    ticks: 0,
                    values: vec![None; indicators::all().len()],
                    violations: Vec::new(),
                    violation_count: 0,
                    chain: String::new(),
                    last_hash: String::new(),
                    error: Some(format!("{e:#}")),
                },
                0.0,
            ),
        }
    }

    /// The run broke the rules (an invariant, an error, a panic).
    pub fn failed(&self) -> bool {
        self.violation_count > 0 || self.error.is_some()
    }
}

/// Runs `f` on `0..n` on `jobs` threads; the results come back in the order
/// of the indices, whatever order the threads finish in. A panic of `f`
/// becomes an `Err` with its message.
pub fn pool<T: Send>(n: usize, jobs: usize, f: impl Fn(usize) -> T + Sync) -> Vec<Result<T, String>> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|scope| {
        for _ in 0..jobs.clamp(1, n.max(1)) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= n {
                        break;
                    }
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(i))).map_err(|p| {
                        p.downcast_ref::<String>()
                            .cloned()
                            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                            .unwrap_or_else(|| "без сообщения".into())
                    });
                    out.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap_or_else(|e| e.into_inner());
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

/// How to run an experiment.
pub struct RunOptions {
    /// Threads (at least one).
    pub jobs: usize,
    /// Live the first seed of every variant twice and compare the chains of
    /// their state hashes.
    pub check_replay: bool,
}

/// A finished experiment.
pub struct Outcome {
    pub experiment: Experiment,
    /// The world the runs start from, in words (preset, agents, climate).
    pub world: String,
    /// In the order of [`tasks`].
    pub runs: Vec<RunResult>,
    pub check_replay: bool,
    /// Ticks per second of every run, in the same order: not part of the
    /// results.
    pub speed: Vec<f64>,
}

/// Lives every run of `exp` from `base` (its seed is replaced by each
/// run's) and gathers the results. `done` is told of every finished run
/// (from the worker threads): for a progress line.
pub fn run(
    exp: &Experiment,
    base: &WorldConfig,
    opts: &RunOptions,
    done: &(dyn Fn(&RunResult, usize, usize, f64) + Sync),
) -> Outcome {
    run_with(exp, base, opts, done, &|task: Task| {
        let v = &exp.variants[task.variant];
        indicators::measure(task.seed, exp.length.ticks(), base, exp.feed, &v.numbers)
    })
}

/// [`run`] with the measure of one run given (the tests' fake runs).
pub fn run_with(
    exp: &Experiment,
    base: &WorldConfig,
    opts: &RunOptions,
    done: &(dyn Fn(&RunResult, usize, usize, f64) + Sync),
    measure: &(dyn Fn(Task) -> Result<Measured> + Sync),
) -> Outcome {
    let tasks = tasks(exp, opts.check_replay);
    let finished = AtomicUsize::new(0);
    let results = pool(tasks.len(), opts.jobs, |i| {
        let (r, tps) = RunResult::of(exp, tasks[i], measure(tasks[i]));
        let k = finished.fetch_add(1, Ordering::SeqCst) + 1;
        done(&r, k, tasks.len(), tps);
        (r, tps)
    });
    let (mut runs, mut speed) = (Vec::new(), Vec::new());
    for (task, r) in tasks.iter().zip(results) {
        let (r, tps) = r.unwrap_or_else(|panic| {
            let (r, _) = RunResult::of(exp, *task, Err(anyhow!("прогон упал: {panic}")));
            (r, 0.0)
        });
        runs.push(r);
        speed.push(tps);
    }
    let climate = base.catalog.climate(&base.climate).map_or(base.climate.clone(), |p| p.name.clone());
    let world = format!("«{}», агентов {}, климат «{climate}»", base.preset.name(), base.agent_count);
    Outcome { experiment: exp.clone(), world, runs, check_replay: opts.check_replay, speed }
}

/// An indicator of a variant across its seeds.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stat {
    /// Seeds that have a value.
    pub n: usize,
    pub mean: Option<f64>,
    pub median: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// The value of every seed, in the order of the seeds.
    pub values: Vec<Option<f64>>,
    /// `up` / `down`: the whole spread of the variant is above / below the
    /// whole spread of the baseline (the first variant).
    pub mark: Option<&'static str>,
}

impl Stat {
    fn of(values: Vec<Option<f64>>) -> Self {
        let mut v: Vec<f64> = values.iter().flatten().copied().collect();
        v.sort_by(f64::total_cmp);
        let n = v.len();
        let median = (n > 0).then(|| if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 });
        // Summed in the order of the seeds, so that the mean does not depend
        // on the order the runs finished in.
        let sum: f64 = values.iter().flatten().sum();
        Stat {
            n,
            mean: (n > 0).then(|| sum / n as f64),
            median,
            min: v.first().copied(),
            max: v.last().copied(),
            values,
            mark: None,
        }
    }
}

/// One row of the table: an indicator, its statistic for every variant.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub key: String,
    pub label: String,
    #[serde(skip)]
    pub places: usize,
    pub variants: Vec<Stat>,
}

/// The table of an experiment: the chosen indicators by variant, from the
/// runs that are not replays.
pub fn table(out: &Outcome) -> Vec<Row> {
    let all: Vec<Indicator> = indicators::all();
    let exp = &out.experiment;
    exp.indicators
        .iter()
        .map(|&i| {
            let mut variants: Vec<Stat> = exp
                .variants
                .iter()
                .map(|v| {
                    let values = exp
                        .seeds
                        .iter()
                        .map(|s| {
                            out.runs
                                .iter()
                                .find(|r| !r.replay && r.variant == v.name && r.seed == *s)
                                .and_then(|r| r.values.get(i).copied().flatten())
                        })
                        .collect();
                    Stat::of(values)
                })
                .collect();
            let (base_min, base_max) = (variants[0].min, variants[0].max);
            for s in variants.iter_mut().skip(1) {
                if let (Some(bmin), Some(bmax), Some(min), Some(max)) = (base_min, base_max, s.min, s.max) {
                    s.mark = if min > bmax {
                        Some("up")
                    } else if max < bmin {
                        Some("down")
                    } else {
                        None
                    };
                }
            }
            Row { key: all[i].key.clone(), label: all[i].label.clone(), places: all[i].places, variants }
        })
        .collect()
}

/// Replays whose chain of state hashes differs from their first run:
/// (variant, seed).
pub fn replay_mismatches(out: &Outcome) -> Vec<(String, u64)> {
    out.runs
        .iter()
        .filter(|r| r.replay)
        .filter(|r| {
            out.runs
                .iter()
                .find(|f| !f.replay && f.variant == r.variant && f.seed == r.seed)
                .is_none_or(|f| f.chain != r.chain || f.last_hash != r.last_hash || f.values != r.values)
        })
        .map(|r| (r.variant.clone(), r.seed))
        .collect()
}

/// Lines of the broken rules: invariants, errors, replays that differ.
/// Empty when everything held.
pub fn red_lines(out: &Outcome) -> Vec<String> {
    let mut lines = Vec::new();
    for r in &out.runs {
        let who = format!("вариант «{}», зерно {}{}", r.variant, r.seed, if r.replay { " (повтор)" } else { "" });
        if let Some(e) = &r.error {
            lines.push(format!("{who}: прогон прервался: {e}"));
        }
        if r.violation_count > 0 {
            let more = r.violation_count - r.violations.len() as u64;
            let more = if more > 0 { format!(" … и ещё {more}") } else { String::new() };
            lines.push(format!("{who}: нарушений {} — {}{more}", r.violation_count, r.violations.join("; ")));
        }
    }
    for (v, s) in replay_mismatches(out) {
        lines.push(format!("вариант «{v}», зерно {s}: повтор разошёлся с первым прогоном (цепочка хешей состояния)"));
    }
    lines
}

/// A number for the table: `places` decimals with a comma.
fn num(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    let s = if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') { s[1..].to_string() } else { s };
    s.replace('.', ",")
}

fn cell(s: &Stat, places: usize, seeds: usize) -> String {
    let (Some(mean), Some(min), Some(max)) = (s.mean, s.min, s.max) else { return "—".into() };
    let mut text = num(mean, places);
    if num(min, places) != num(max, places) {
        let _ = write!(text, " ({}–{})", num(min, places), num(max, places));
    }
    if s.n < seeds {
        let _ = write!(text, " [n={}]", s.n);
    }
    match s.mark {
        Some("up") => format!("**↑ {text}**"),
        Some("down") => format!("**↓ {text}**"),
        _ => text,
    }
}

/// The report in Markdown: the experiment, the red lines (if any), the
/// table and the runs.
pub fn markdown(out: &Outcome) -> String {
    let exp = &out.experiment;
    let rows = table(out);
    let mut md = String::new();
    let _ = writeln!(md, "# Опыт «{}»\n", exp.name);
    if !exp.about.is_empty() {
        let _ = writeln!(md, "{}\n", exp.about);
    }
    let seeds: Vec<String> = exp.seeds.iter().map(u64::to_string).collect();
    let _ = writeln!(
        md,
        "- Мир: {}; {}; зёрна {} ({}); оператор кормит и поит: {}.",
        out.world,
        exp.length.text(),
        seeds.join(", "),
        exp.seeds.len(),
        if exp.feed { "да" } else { "нет" }
    );
    let _ = writeln!(md, "- Варианты (первый — основа для сравнения):");
    for v in &exp.variants {
        let all = crate::audit::all_numbers_of(v.numbers.kind);
        let set = if v.set.is_empty() {
            "все числа по умолчанию".to_string()
        } else {
            v.set
                .iter()
                .map(|o| {
                    let default = numbers::find(&all, &o.name)
                        .map_or(String::new(), |d| format!(" (по умолчанию {})", d.default));
                    format!("`{}={}`{default}", o.name, o.value)
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let brain = if v.numbers.kind == Kind::V0 {
            String::new()
        } else {
            let info = AnyBrain::new(v.numbers.kind, 0, 0).describe();
            format!("мозг {} v{}; ", info.name, info.version)
        };
        let _ = writeln!(md, "  - `{}` — {brain}{set}", v.name);
    }
    let _ = writeln!(
        md,
        "- В ячейке: среднее по зёрнам (наименьшее–наибольшее); «[n=k]» — значение есть только у k зёрен; \
         «—» — ни у одного. **↑**/**↓** — весь разброс варианта выше/ниже всего разброса первого варианта.\n"
    );
    let red = red_lines(out);
    if red.is_empty() {
        let replay = if out.check_replay {
            "; повтор первого зерна каждого варианта совпал с первым прогоном"
        } else {
            ""
        };
        let _ = writeln!(md, "Проверки правил: нарушений нет{replay}.\n");
    } else {
        for line in &red {
            let _ = writeln!(md, "**НАРУШЕНИЕ:** {line}  ");
        }
        md.push('\n');
    }
    let names: Vec<String> = exp.variants.iter().map(|v| format!("`{}`", v.name)).collect();
    let _ = writeln!(md, "| Показатель | {} |", names.join(" | "));
    let _ = writeln!(md, "|---|{}", "---|".repeat(names.len()));
    for row in &rows {
        let cells: Vec<String> = row.variants.iter().map(|s| cell(s, row.places, exp.seeds.len())).collect();
        let _ = writeln!(md, "| {} | {} |", row.label, cells.join(" | "));
    }
    let _ = writeln!(md, "\n## Прогоны\n");
    let _ = writeln!(md, "| Вариант | Зерно | Прожито дней | Нарушений | Цепочка хешей | Хеш в конце |");
    let _ = writeln!(md, "|---|---|---|---|---|---|");
    for r in &out.runs {
        let seed = if r.replay { format!("{} (повтор)", r.seed) } else { r.seed.to_string() };
        let failed = match (&r.error, r.violation_count) {
            (Some(_), _) => "ошибка".to_string(),
            (None, n) => n.to_string(),
        };
        let short = |h: &str| h.get(..16).unwrap_or(h).to_string();
        let _ = writeln!(
            md,
            "| `{}` | {seed} | {} | {failed} | `{}` | `{}` |",
            r.variant,
            r.ticks / TICKS_PER_DAY,
            short(&r.chain),
            short(&r.last_hash)
        );
    }
    md
}

#[derive(Serialize)]
struct Json<'a> {
    name: &'a str,
    about: &'a str,
    world: &'a str,
    preset: &'a str,
    agents: Option<u32>,
    climate: Option<&'a str>,
    years: Option<u64>,
    days: Option<u64>,
    seeds: &'a [u64],
    feed: bool,
    variants: Vec<JsonVariant>,
    check_replay: bool,
    /// Broken rules in words; empty when everything held.
    violations: Vec<String>,
    indicators: Vec<Row>,
    runs: &'a [RunResult],
}

#[derive(Serialize)]
struct JsonVariant {
    name: String,
    /// The brain's name, when not brain v0.
    #[serde(skip_serializing_if = "Option::is_none")]
    brain: Option<String>,
    set: Vec<String>,
}

/// The results as JSON: the experiment, the table with every seed's value,
/// the runs with their hashes.
pub fn json(out: &Outcome) -> String {
    let exp = &out.experiment;
    let (years, days) = match exp.length {
        Length::Years(y) => (Some(y), None),
        Length::Days(d) => (None, Some(d)),
    };
    let doc = Json {
        name: &exp.name,
        about: &exp.about,
        world: &out.world,
        preset: &exp.preset,
        agents: exp.agents,
        climate: exp.climate.as_deref(),
        years,
        days,
        seeds: &exp.seeds,
        feed: exp.feed,
        variants: exp
            .variants
            .iter()
            .map(|v| JsonVariant {
                name: v.name.clone(),
                brain: (v.numbers.kind != Kind::V0).then(|| AnyBrain::new(v.numbers.kind, 0, 0).describe().name),
                set: v.set.iter().map(|o| format!("{}={}", o.name, o.value)).collect(),
            })
            .collect(),
        check_replay: out.check_replay,
        violations: red_lines(out),
        indicators: table(out),
        runs: &out.runs,
    };
    let mut s = serde_json::to_string_pretty(&doc).expect("results serialize");
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r#"{
        "about": "проба",
        "days": 2,
        "seeds": [5, 1, 3],
        "variants": [
            {"name": "default"},
            {"name": "gap", "set": ["brain.meal_gap=30", "world.near_radius = 0"]},
            {"name": "same", "set": ["brain.meal_gap=60"]}
        ],
        "indicators": ["births", "deaths", "old_age_age"]
    }"#;

    fn exp() -> Experiment {
        parse(FILE, "проба-опыта").unwrap()
    }

    fn err(text: &str) -> String {
        format!("{:#}", parse(text, "x").unwrap_err())
    }

    #[test]
    fn a_file_is_parsed_and_checked_by_the_registry() {
        let e = exp();
        assert_eq!(e.name, "проба-опыта");
        assert_eq!((e.preset.as_str(), e.agents, e.feed), ("group", None, false));
        assert_eq!(e.length, Length::Days(2));
        assert_eq!(e.length.ticks(), 2 * TICKS_PER_DAY);
        assert_eq!(e.seeds, [5, 1, 3]);
        let names: Vec<&str> = e.variants.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["default", "gap", "same"]);
        // Sorted by name, split between the core and the brain.
        let gap = &e.variants[1];
        assert_eq!(
            gap.set.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
            ["brain.meal_gap", "world.near_radius"]
        );
        assert_eq!(gap.numbers.world.len(), 1);
        assert_eq!(gap.numbers.brain.len(), 1);
        // A value at its default is the default world.
        assert!(e.variants[2].set.is_empty());
        let all = indicators::all();
        let keys: Vec<&str> = e.indicators.iter().map(|&i| all[i].key.as_str()).collect();
        assert_eq!(keys, ["births", "deaths", "old_age_age"]);
        // Without a list: every indicator.
        let every = parse(r#"{"years": 1, "seeds": [1], "variants": [{"name": "a"}]}"#, "x").unwrap();
        assert_eq!(every.indicators.len(), all.len());
    }

    #[test]
    fn a_variant_picks_its_brain_and_its_numbers_are_that_brains() {
        let file = r#"{
            "days": 1,
            "seeds": [1],
            "variants": [
                {"name": "v0"},
                {"name": "v1", "brain": "v1", "set": ["brain.v1.drive_exponent=1", "brain.meal_gap=30"]}
            ]
        }"#;
        let e = parse(file, "x").unwrap();
        assert_eq!(e.variants[0].numbers.kind, Kind::V0);
        assert_eq!(e.variants[1].numbers.kind, Kind::V1);
        assert_eq!(e.variants[1].set.len(), 2);
        // A number of mind v1 means nothing to brain v0.
        let wrong = r#"{"days": 1, "seeds": [1], "variants": [{"name": "a", "set": ["brain.v1.drive_exponent=1"]}]}"#;
        assert!(err(wrong).contains("brain.v1.drive_exponent"), "{}", err(wrong));
        let unknown = r#"{"days": 1, "seeds": [1], "variants": [{"name": "a", "brain": "v9"}]}"#;
        assert!(err(unknown).contains("v9"), "{}", err(unknown));
    }

    #[test]
    fn bad_files_are_refused_in_russian() {
        let v = r#""variants": [{"name": "a"}]"#;
        assert!(err("{").contains("не читается как JSON"));
        assert!(err(&format!(r#"{{"seeds": [1], {v}}}"#)).contains("ровно одно из «years» и «days»"));
        assert!(err(&format!(r#"{{"years": 1, "days": 1, "seeds": [1], {v}}}"#)).contains("ровно одно"));
        assert!(err(&format!(r#"{{"years": 0, "seeds": [1], {v}}}"#)).contains("больше нуля"));
        assert!(err(&format!(r#"{{"years": 1, "seeds": [], {v}}}"#)).contains("хотя бы одно зерно"));
        assert!(err(&format!(r#"{{"years": 1, "seeds": [2, 2], {v}}}"#)).contains("зерно 2 указано дважды"));
        assert!(err(r#"{"years": 1, "seeds": [1], "variants": []}"#).contains("хотя бы один вариант"));
        assert!(
            err(r#"{"years": 1, "seeds": [1], "variants": [{"name": "a"}, {"name": "a"}]}"#).contains("указан дважды")
        );
        let bad =
            |set: &str| err(&format!(r#"{{"years": 1, "seeds": [1], "variants": [{{"name": "b", "set": [{set}]}}]}}"#));
        assert!(
            bad(r#""brain.nothing=1""#).contains("неизвестное число «brain.nothing»"),
            "{}",
            bad(r#""brain.nothing=1""#)
        );
        assert!(bad(r#""brain.meal_gap=x""#).contains("должно быть целым"));
        assert!(bad(r#""world.near_radius=-5""#).contains("должно быть от"));
        assert!(bad(r#""brain.meal_gap=1", "brain.meal_gap=2""#).contains("задано дважды"));
        assert!(bad(r#""brain.meal_gap=x""#).starts_with("вариант «b»"));
        assert!(
            err(&format!(r#"{{"years": 1, "seeds": [1], {v}, "indicators": ["nope"]}}"#))
                .contains("неизвестный показатель «nope»")
        );
        assert!(err(&format!(r#"{{"years": 1, "seeds": [1], {v}, "colour": 1}}"#)).contains("colour"));
        assert!(err(&format!(r#"{{"name": "../x", "years": 1, "seeds": [1], {v}}}"#)).contains("не годится"));
    }

    #[test]
    fn tasks_go_variant_by_variant_then_replays() {
        let t = tasks(&exp(), true);
        let short: Vec<(usize, u64, bool)> = t.iter().map(|t| (t.variant, t.seed, t.replay)).collect();
        assert_eq!(
            short,
            [
                (0, 5, false),
                (0, 1, false),
                (0, 3, false),
                (1, 5, false),
                (1, 1, false),
                (1, 3, false),
                (2, 5, false),
                (2, 1, false),
                (2, 3, false),
                (0, 5, true),
                (1, 5, true),
                (2, 5, true)
            ]
        );
        assert_eq!(tasks(&exp(), false).len(), 9);
    }

    #[test]
    fn the_pool_keeps_the_order_and_catches_panics() {
        let r = pool(7, 3, |i| {
            // Later tasks finish first.
            std::thread::sleep(std::time::Duration::from_millis(10 * (7 - i as u64)));
            if i == 4 {
                panic!("плохой прогон");
            }
            i * 10
        });
        assert_eq!(r.len(), 7);
        for (i, x) in r.iter().enumerate() {
            match x {
                Ok(v) => assert_eq!(*v, i * 10),
                Err(e) => assert_eq!((i, e.as_str()), (4, "плохой прогон")),
            }
        }
    }

    /// A fake run: its numbers depend only on the variant and the seed.
    fn fake(exp: &Experiment, task: Task, delay: bool) -> Result<Measured> {
        if delay {
            // Spread the finishing order.
            std::thread::sleep(std::time::Duration::from_millis((task.seed * 7 + task.variant as u64 * 3) % 20));
        }
        let n = indicators::all().len();
        let births = indicators::all().iter().position(|i| i.key == "births").unwrap();
        let deaths = indicators::all().iter().position(|i| i.key == "deaths").unwrap();
        let mut values = vec![None; n];
        values[births] = Some((task.seed + 10 * task.variant as u64) as f64);
        values[deaths] = Some(if task.variant == 1 { 1.0 } else { task.seed as f64 / 3.0 });
        let _ = exp;
        Ok(Measured {
            values,
            violations: Vec::new(),
            violation_count: 0,
            chain: format!("{:064x}", task.seed * 100 + task.variant as u64),
            last_hash: format!("{:064x}", task.seed),
            ticks: exp.length.ticks(),
            ticks_per_sec: if delay { 1.0 } else { 2.0 },
        })
    }

    fn outcome(jobs: usize, delay: bool) -> Outcome {
        let e = exp();
        let opts = RunOptions { jobs, check_replay: true };
        run_with(&e, &genesis_pack::mvp(1), &opts, &|_, _, _, _| {}, &|t| fake(&e, t, delay))
    }

    #[test]
    fn the_table_does_not_depend_on_threads_or_finishing_order() {
        let one = outcome(1, false);
        let many = outcome(4, true);
        assert_eq!(markdown(&one), markdown(&many));
        assert_eq!(json(&one), json(&many));
        // The speed is not part of the results.
        assert_ne!(one.speed, many.speed);
        let order: Vec<(&str, u64, bool)> = many.runs.iter().map(|r| (r.variant.as_str(), r.seed, r.replay)).collect();
        assert_eq!(
            order[..4],
            [("default", 5, false), ("default", 1, false), ("default", 3, false), ("gap", 5, false)]
        );
    }

    #[test]
    fn the_table_has_spread_and_marks() {
        let out = outcome(2, false);
        let rows = table(&out);
        assert_eq!(rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["births", "deaths", "old_age_age"]);
        // Births: seeds 5, 1, 3 plus 10 per variant.
        let births = &rows[0].variants;
        assert_eq!(births[0].values, [Some(5.0), Some(1.0), Some(3.0)]);
        assert_eq!(
            (births[0].mean, births[0].median, births[0].min, births[0].max),
            (Some(3.0), Some(3.0), Some(1.0), Some(5.0))
        );
        assert_eq!((births[1].mean, births[1].mark), (Some(13.0), Some("up")));
        assert_eq!((births[2].mean, births[2].mark), (Some(23.0), Some("up")));
        assert_eq!(births[0].mark, None);
        // Deaths of «gap» (1) are inside the baseline's spread (1/3..5/3): no mark.
        assert_eq!(rows[1].variants[1].mark, None);
        // Nothing measured: no statistic.
        assert_eq!((rows[2].variants[0].n, rows[2].variants[0].mean), (0, None));
        let md = markdown(&out);
        assert!(md.contains("| рождений | 3,0 (1,0–5,0) | **↑ 13,0 (11,0–15,0)** | **↑ 23,0 (21,0–25,0)** |"), "{md}");
        assert!(md.contains("| смертей всего | 1,0 (0,3–1,7) | 1,0 | 1,0 (0,3–1,7) |"), "{md}");
        assert!(md.contains("| — | — | — |"), "{md}");
        assert!(md.contains("Проверки правил: нарушений нет; повтор"), "{md}");
        assert!(red_lines(&out).is_empty());
        let json: serde_json::Value = serde_json::from_str(&json(&out)).unwrap();
        assert_eq!(json["indicators"][0]["variants"][1]["mark"], "up");
        assert_eq!(json["runs"].as_array().unwrap().len(), 12);
        assert_eq!(json["variants"][1]["set"][0], "brain.meal_gap=30");
    }

    #[test]
    fn broken_rules_are_red_lines() {
        let mut out = outcome(2, false);
        out.runs[1].violations = vec!["такт 5: у A1 голод выше шкалы".into()];
        out.runs[1].violation_count = 3;
        // The replay of «gap» on seed 5 went another way.
        let replay = out.runs.iter().position(|r| r.replay && r.variant == "gap").unwrap();
        out.runs[replay].chain = "другая".into();
        let red = red_lines(&out);
        assert_eq!(red.len(), 2, "{red:?}");
        assert!(red[0].starts_with("вариант «default», зерно 1: нарушений 3 — такт 5"), "{}", red[0]);
        assert!(red[0].ends_with("… и ещё 2"), "{}", red[0]);
        assert!(red[1].contains("«gap», зерно 5: повтор разошёлся"), "{}", red[1]);
        let md = markdown(&out);
        assert!(md.contains("**НАРУШЕНИЕ:** вариант «default», зерно 1"), "{md}");
        assert!(!md.contains("нарушений нет"));
    }

    #[test]
    fn a_failed_run_is_a_red_line_not_a_crash() {
        let e = exp();
        let opts = RunOptions { jobs: 2, check_replay: false };
        let out = run_with(&e, &genesis_pack::mvp(1), &opts, &|_, _, _, _| {}, &|t| {
            if t.variant == 1 && t.seed == 1 {
                panic!("сломалось");
            }
            fake(&e, t, false)
        });
        let red = red_lines(&out);
        assert_eq!(red, ["вариант «gap», зерно 1: прогон прервался: прогон упал: сломалось"]);
        assert!(out.runs[4].failed());
        assert_eq!(table(&out)[0].variants[1].n, 2);
    }

    #[test]
    fn numbers_are_printed_with_a_comma() {
        assert_eq!(num(1.25, 1), "1,2");
        assert_eq!(num(-0.01, 1), "0,0");
        assert_eq!(num(3.0, 0), "3");
    }
}
