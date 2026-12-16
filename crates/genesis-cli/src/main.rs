//! `genesis`: create, run, check and inspect worlds.

/// `println!` that survives a closed reader (`genesis events | head`): see [`print_line`].
/// Defined before `mod march`, so that module prints through it too.
macro_rules! println {
    () => {
        $crate::print_line(format_args!(""))
    };
    ($($arg:tt)*) => {
        $crate::print_line(format_args!($($arg)*))
    };
}

mod march;

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use genesis_access::{Action, Actor, Profile, authorize};
use genesis_brain::v0::BrainV0;
use genesis_core::numbers::{self, parse_assignment};
use genesis_core::{Activity, EventKind, TICKS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_YEAR, Tick, WorldConfig};
pub(crate) use genesis_lab::{PATCH_M, distance};
use genesis_lab::{audit, calibrate};
use genesis_log::chain::hex;
use genesis_pack::ground::{self, GroundPack};
use genesis_runtime::{
    Durability, NumberOverride, Options, Pace, Problem, Runtime, inspect, inspect_with, read_events, read_passport,
    read_run_header, verify, verify_with,
};
use genesis_view::{ViewOptions, text};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

/// Stop flag of the world this program runs, once it runs one.
static RUNNING: OnceLock<Arc<AtomicBool>> = OnceLock::new();

/// Set once stdout's reader has gone: later lines are dropped.
static STDOUT_GONE: AtomicBool = AtomicBool::new(false);

/// Prints one line to stdout. When the reader has gone (`genesis events | head`), the write
/// fails with BrokenPipe (EPIPE on Linux, ERROR_NO_DATA on Windows): from then on lines are
/// dropped and the command finishes as usual (its exit code, errors on stderr, cleanup), and
/// a running world stops as on Ctrl+C, closing its logs. Other write errors panic, as in `std`.
fn print_line(args: std::fmt::Arguments<'_>) {
    if !STDOUT_GONE.load(Ordering::SeqCst) {
        let written = {
            let mut out = io::stdout().lock();
            out.write_fmt(args).and_then(|()| out.write_all(b"\n"))
        };
        match written {
            Ok(()) => return,
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => STDOUT_GONE.store(true, Ordering::SeqCst),
            Err(e) => panic!("failed printing to stdout: {e}"),
        }
    }
    reader_gone();
}

/// Stdout's reader has gone: a running world stops as on Ctrl+C.
fn reader_gone() {
    if let Some(stop) = RUNNING.get() {
        stop.store(true, Ordering::SeqCst);
    }
}

/// Stdout as a writer for the lab's reports, with the rules of [`print_line`]:
/// once the reader has gone, the rest is dropped.
struct Stdout;

impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if !STDOUT_GONE.load(Ordering::SeqCst) {
            match io::stdout().lock().write_all(buf) {
                Ok(()) => return Ok(buf.len()),
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => STDOUT_GONE.store(true, Ordering::SeqCst),
                Err(e) => return Err(e),
            }
        }
        reader_gone();
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        match io::stdout().lock().flush() {
            Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e),
            _ => Ok(()),
        }
    }
}

#[derive(Parser)]
#[command(name = "genesis", version, about = "Genesis — симуляция искусственной жизни", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Создать новый мир в папке
    New {
        /// Папка мира
        dir: PathBuf,
        /// Зерно мира: одно зерно — один и тот же мир
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Number of agents (the band: 25 by default, 4 to 200; the group: 10; the founding pair: always 2)
        #[arg(long)]
        agents: Option<u32>,
        /// World start: band (people of all ages with kin, pairs and a shared past; default, see docs/presets.md), group (10 unrelated adults, 16–35) or pair (a woman and a man, 18–25, near water)
        #[arg(long, default_value = "band")]
        preset: String,
        /// Соль ветки: тот же мир, другие случайности
        #[arg(long, default_value_t = 0)]
        salt: u64,
        /// Профиль публикации: personal (всё разрешено) или public (для показа другим, часть возможностей выключена)
        #[arg(long, default_value = "personal")]
        profile: String,
        /// Климат: warm_dry_summer (тёплый, сухое лето), temperate (умеренный) или harsh (суровый)
        #[arg(long)]
        climate: Option<String>,
        /// Изменить число правил из реестра: --set имя=значение, можно несколько раз (например
        /// --set world.near_radius=0); список чисел — docs/living-world.md, «Реестр чисел»
        #[arg(long = "set", value_name = "ИМЯ=ЗНАЧЕНИЕ")]
        set: Vec<String>,
        /// Папка пакета местности: местность берётся из него, а не строится из зерна
        #[arg(long, value_name = "ПАПКА")]
        pack: Option<PathBuf>,
        /// С --pack: что стоит там, где в пакете нет данных: procedural (местность из зерна) или
        /// flat (ровная сухая земля на высоте 0)
        #[arg(long, default_value = "procedural", requires = "pack")]
        outside: String,
        /// With an Earth pack: the world has the pack's animals, their
        /// populations brought forward month by month (docs/design/animals-v1.md)
        #[arg(long, requires = "pack")]
        animals: bool,
    },
    /// Пакеты местности: собрать проверочный, показать и проверить
    Pack {
        #[command(subcommand)]
        action: PackCommand,
    },
    /// Запустить или продолжить мир. Остановка: Ctrl+C
    Run {
        dir: PathBuf,
        /// Скорость: 365 (год за сутки), 1 (реальное время) или max
        #[arg(long, default_value = "365")]
        speed: String,
        /// Сколько прожить: 90m, 6h, 3d, 1y или число тактов; без него — до Ctrl+C
        #[arg(long = "for")]
        duration: Option<String>,
        /// Когда сбрасывать журналы на диск: tick, hour или day
        #[arg(long)]
        fsync: Option<String>,
        /// Не печатать события
        #[arg(long)]
        quiet: bool,
        /// Показывать мир в браузере
        #[arg(long)]
        view: bool,
        /// Порт для браузера (с --view)
        #[arg(long, default_value_t = 7878)]
        port: u16,
        /// Не открывать браузер (с --view)
        #[arg(long)]
        no_open: bool,
        /// Папка пакета местности, если он лежит не там, где был при создании мира
        #[arg(long, value_name = "ПАПКА")]
        pack: Option<PathBuf>,
    },
    /// Запустить мир и открыть его в браузере (то же, что run --view)
    View {
        /// Папка мира
        dir: PathBuf,
        /// Скорость: 365 (год за сутки), 1 (реальное время) или max
        #[arg(long, default_value = "365")]
        speed: String,
        /// Порт для браузера
        #[arg(long, default_value_t = 7878)]
        port: u16,
        /// Не открывать браузер
        #[arg(long)]
        no_open: bool,
        /// Когда сбрасывать журналы на диск: tick, hour или day
        #[arg(long)]
        fsync: Option<String>,
        /// Папка пакета местности, если он лежит не там, где был при создании мира
        #[arg(long, value_name = "ПАПКА")]
        pack: Option<PathBuf>,
    },
    /// Проверить всю историю мира повтором с нуля
    Verify {
        dir: PathBuf,
        /// Папка пакета местности, если он лежит не там, где был при создании мира
        #[arg(long, value_name = "ПАПКА")]
        pack: Option<PathBuf>,
    },
    /// Показать состояние мира и агентов
    Info {
        dir: PathBuf,
        /// Папка пакета местности, если он лежит не там, где был при создании мира
        #[arg(long, value_name = "ПАПКА")]
        pack: Option<PathBuf>,
    },
    /// Показать события
    Events {
        dir: PathBuf,
        /// Сколько последних событий показать
        #[arg(long, default_value_t = 30)]
        last: usize,
        /// Показать и обычные события (еда, питьё)
        #[arg(long)]
        all: bool,
    },
    /// Замерить скорость на этом компьютере; с --audit — проверить баланс мира
    Bench {
        #[arg(long)]
        agents: Option<u32>,
        /// World start: group (default here: the balance audit was made with it), band or pair
        #[arg(long, default_value = "group")]
        preset: String,
        /// Сколько симуляционных дней считать
        #[arg(long, default_value_t = 7)]
        days: u64,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Аудит баланса: прожить годы в памяти и напечатать числа по месяцам и годам
        #[arg(long)]
        audit: bool,
        /// Сколько лет считать (с --audit)
        #[arg(long, default_value_t = 1)]
        years: u64,
        /// Зёрна через запятую (с --audit)
        #[arg(long, default_value = "1,7,42")]
        seeds: String,
        /// Климат (с --audit): warm_dry_summer, temperate или harsh
        #[arg(long)]
        climate: Option<String>,
        /// С --audit: оператор кормит и поит агента, когда голод или жажда
        /// выше 50 % (для проверки старения: --years 60 --feed)
        #[arg(long)]
        feed: bool,
        /// С --audit: без этих болезней (id через запятую, например poisoning) —
        /// для опытов «что, если бы агенты их избегали»
        #[arg(long)]
        without: Option<String>,
        /// Подобрать числа местности: опасные спуски, вода, богатство растений, стартовое окно
        #[arg(long)]
        calibrate_terrain: bool,
        /// Провести группу на столько километров на восток и обратно, затем 30 дней жизни: цена пути в
        /// памяти, на диске и во времени (приёмка 20–22; обычно --march 40)
        #[arg(long, value_name = "КМ")]
        march: Option<u32>,
        /// С --march: оставить мир с переходом в этой папке (новой или пустой), чтобы открыть его
        /// командой genesis view; без --keep он удаляется
        #[arg(long, value_name = "ПАПКА", requires = "march")]
        keep: Option<PathBuf>,
    },
    /// Лаборатория: опыты «варианты × зёрна → одна таблица»
    Lab {
        #[command(subcommand)]
        command: LabCommand,
    },
}

#[derive(Subcommand)]
enum LabCommand {
    /// Прожить все варианты опыта на всех зёрнах и напечатать таблицу; она же сохраняется в
    /// <имя>.result.md и <имя>.result.json рядом с файлом опыта (или в папке --out)
    Run {
        /// Файл опыта (JSON), например experiments/example-meal-gap.json
        file: PathBuf,
        /// Папка для <имя>.result.md и <имя>.result.json (по умолчанию — папка файла опыта)
        #[arg(long, value_name = "ПАПКА")]
        out: Option<PathBuf>,
        /// Сколько прогонов считать одновременно (по умолчанию — по числу ядер)
        #[arg(long, value_name = "N")]
        jobs: Option<usize>,
        /// Прожить первое зерно каждого варианта дважды и сравнить цепочки хешей состояния
        #[arg(long)]
        check_replay: bool,
    },
    /// Knapping bench: the strike rule on fixed cores of every stone substance (flake mass by angle and
    /// depth, terminations, weakest swing); exits with an error if a check fails
    Knap {
        /// Aimed blows per substance in the session with aiming error
        #[arg(long, default_value_t = 2000)]
        blows: u32,
        /// Write the report to this file as well
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Craft bench: the craft mind drives one adult on a patch of river pebbles (lab only); exits with an
    /// error if a check fails
    /// Animal populations of an Earth pack over the years without people: births, deaths, predation and
    /// movement by season (docs/design/animals-v1.md, step 2)
    Fauna {
        /// Folder of an Earth pack built with animal cells
        pack: PathBuf,
        /// Years to run
        #[arg(long, default_value_t = 30)]
        years: u32,
        /// Seed of the draws that round expected numbers to whole animals
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Write the report to this file as well
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
        /// Run the world's integer model (the table a world with animals
        /// uses) instead of the lab's floating-point one
        #[arg(long)]
        core: bool,
    },
    Craft {
        /// Seeds to run
        #[arg(long, default_value_t = 8)]
        seeds: u64,
        /// Ticks per seed
        #[arg(long, default_value_t = 600)]
        ticks: u32,
        /// Write the report to this file as well
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Shelter bench: sheltered floor, sleepers, roof and wall cover of a lean-to and a cone of poles; exits
    /// with an error if a check fails
    Shelter {
        /// Write the report to this file as well
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Wood bench: cutting time by edge angle and radius, the thickest stick broken over the knee; exits
    /// with an error if a check fails
    Wood {
        /// Write the report to this file as well
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum PackCommand {
    /// Собрать проверочный пакет местности из процедурной местности зерна (не данные Земли): окно
    /// старта и квадраты вокруг него
    BuildTest {
        /// Папка нового пакета
        dir: PathBuf,
        /// Зерно процедурной местности
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Сколько квадратов (по 4,8 км) взять вокруг окна старта 2 × 2
        #[arg(long, default_value_t = 2)]
        margin: i32,
        /// Какие слои положить, через запятую (по умолчанию все); недостающие мир возьмёт из запасной местности
        #[arg(long)]
        layers: Option<String>,
    },
    /// Build a ground pack of the real Earth: relief from Copernicus DEM, water and land cover from ESA
    /// WorldCover, for the lower Omo start region (docs/earth-pack.md)
    BuildEarth {
        /// Folder of the new pack
        dir: PathBuf,
        /// Folder of the source files (downloaded there with --fetch)
        #[arg(long, default_value = "earth-sources")]
        sources: PathBuf,
        /// Download missing source files with curl first (about 1 GB for the default region)
        #[arg(long)]
        fetch: bool,
        /// Chunks (4.8 km) on each side of the Omo I site: 32 gives 307 × 307 km
        #[arg(long, default_value_t = 32)]
        half_chunks: i32,
        /// Only list the source files and their addresses
        #[arg(long)]
        list: bool,
    },
    /// Показать пакет местности и проверить все его плитки
    Info {
        /// Папка пакета
        dir: PathBuf,
    },
    /// List the substances of the built-in pack: every property, its value and its source
    Substances,
}

fn main() {
    if let Err(e) = real_main() {
        eprintln!("Ошибка: {e:#}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<()> {
    match Cli::parse().command {
        Command::New { dir, seed, agents, preset, salt, profile, climate, set, pack, outside, animals } => {
            let mut c = config(seed, agents, salt, climate.as_deref(), &preset)?;
            if let Some(at) = &pack {
                c.terrain = pack_terrain(at, &outside)?;
                // An Earth pack names the content its plant layer is made of:
                // the world takes that content and, unless told otherwise,
                // its climate.
                let meta = GroundPack::open(at).with_context(|| format!("пакет местности {}", at.display()))?.meta;
                if let Some(content) = &meta.content {
                    c.catalog = genesis_pack::try_content(content)?;
                    c.climate = match climate.as_deref() {
                        Some(id) => id.to_string(),
                        None => c.catalog.climates.first().map(|p| p.id.clone()).unwrap_or_default(),
                    };
                }
                c.validate().map_err(anyhow::Error::msg)?;
            }
            new(&dir, c, &profile, &set, pack.as_deref(), animals)
        }
        Command::Pack { action } => match action {
            PackCommand::BuildTest { dir, seed, margin, layers } => {
                pack_build_test(&dir, seed, margin, layers.as_deref())
            }
            PackCommand::BuildEarth { dir, sources, fetch, half_chunks, list } => {
                pack_build_earth(&dir, &sources, fetch, half_chunks, list)
            }
            PackCommand::Info { dir } => pack_info(&dir),
            PackCommand::Substances => {
                print!("{}", genesis_pack::base_substances().listing());
                Ok(())
            }
        },
        Command::Run { dir, speed, duration, fsync, quiet, view, port, no_open, pack } => {
            let view = view.then_some(View { port, open: !no_open });
            run(&dir, &speed, duration.as_deref(), fsync.as_deref(), quiet, view, pack)
        }
        Command::View { dir, speed, port, no_open, fsync, pack } => {
            run(&dir, &speed, None, fsync.as_deref(), true, Some(View { port, open: !no_open }), pack)
        }
        Command::Lab { command: LabCommand::Run { file, out, jobs, check_replay } } => {
            lab_run(&file, out.as_deref(), jobs, check_replay)
        }
        Command::Lab { command: LabCommand::Knap { blows, out } } => lab_knap(blows, out.as_deref()),
        Command::Lab { command: LabCommand::Wood { out } } => lab_wood(out.as_deref()),
        Command::Lab { command: LabCommand::Shelter { out } } => lab_shelter(out.as_deref()),
        Command::Lab { command: LabCommand::Craft { seeds, ticks, out } } => lab_craft(seeds, ticks, out.as_deref()),
        Command::Lab { command: LabCommand::Fauna { pack, years, seed, out, core } } => {
            lab_fauna(&pack, years, seed, out.as_deref(), core)
        }
        Command::Verify { dir, pack } => check(&dir, pack.as_deref()),
        Command::Info { dir, pack } => info(&dir, pack.as_deref()),
        Command::Events { dir, last, all } => events(&dir, last, all),
        Command::Bench {
            agents,
            preset,
            days,
            seed,
            audit,
            years,
            seeds,
            climate,
            feed,
            without,
            calibrate_terrain,
            march: march_km,
            keep,
        } => {
            if calibrate_terrain {
                calibrate::calibrate_terrain(&mut Stdout)
            } else if let Some(km) = march_km {
                march::march(km, config(seed, agents, 0, climate.as_deref(), &preset)?, keep.as_deref())
            } else if audit {
                let seeds = seeds
                    .split(',')
                    .map(|s| {
                        s.trim().parse::<u64>().map_err(|_| {
                            anyhow!("непонятное зерно «{s}»: нужны целые числа через запятую, например 1,7,42")
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                if seeds.is_empty() || years == 0 {
                    bail!("нужно хотя бы одно зерно и хотя бы один год");
                }
                let mut config = config(seed, agents, 0, climate.as_deref(), &preset)?;
                let mut removed = Vec::new();
                for id in without.iter().flat_map(|w| w.split(',')).map(str::trim).filter(|s| !s.is_empty()) {
                    let Some(d) = config.catalog.disease_index(id) else {
                        let known: Vec<&str> = config.catalog.diseases.iter().map(|d| d.id.as_str()).collect();
                        bail!("болезни «{id}» нет в наборе данных; есть: {}", known.join(", "));
                    };
                    removed.push(config.catalog.diseases.remove(usize::from(d)).name);
                }
                let done = audit::audit(&audit::AuditOptions { seeds, years, config, feed, without: removed })?;
                Stdout.write_all(done.report.as_bytes())?;
                // The speed varies run to run: it goes to stderr, so that the
                // report on stdout can be compared byte for byte.
                let speed: Vec<String> = done
                    .speed
                    .iter()
                    .map(|(seed, tps)| format!("зерно {seed} — {} тактов/с", text::int(*tps as u64)))
                    .collect();
                eprintln!("Скорость счёта (в отчёт не входит): {}.", speed.join(", "));
                Ok(())
            } else {
                bench(config(seed, agents, 0, climate.as_deref(), &preset)?, days)
            }
        }
    }
}

fn config(seed: u64, agents: Option<u32>, salt: u64, climate: Option<&str>, preset: &str) -> Result<WorldConfig> {
    genesis_lab::world_config(seed, agents, salt, climate, preset)
}

/// `genesis lab run`: lives an experiment, prints its table and writes
/// `<name>.result.md` and `<name>.result.json`. Broken rules make it fail after the files
/// are written.
fn lab_run(file: &Path, out: Option<&Path>, jobs: Option<usize>, check_replay: bool) -> Result<()> {
    use genesis_lab::experiment;
    let text = std::fs::read_to_string(file).with_context(|| format!("не читается файл опыта {}", file.display()))?;
    let stem = file.file_stem().map_or_else(|| "опыт".into(), |s| s.to_string_lossy().into_owned());
    let exp = experiment::parse(&text, &stem).with_context(|| format!("файл опыта {}", file.display()))?;
    let base = exp.base_config()?;
    let jobs = match jobs {
        Some(0) => bail!("--jobs: нужен хотя бы один поток"),
        Some(n) => n,
        None => std::thread::available_parallelism().map_or(1, |n| n.get()),
    };
    let dir = match out {
        Some(d) => d.to_path_buf(),
        None => file.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf),
    };
    let runs = experiment::tasks(&exp, check_replay).len();
    eprintln!(
        "Опыт «{}»: вариантов {}, зёрен {}, прогонов {runs}, потоков {}.",
        exp.name,
        exp.variants.len(),
        exp.seeds.len(),
        jobs.min(runs)
    );
    let started = Instant::now();
    let opts = experiment::RunOptions { jobs, check_replay };
    let outcome = experiment::run(&exp, &base, &opts, &|r, k, n, tps| {
        let what = if r.replay { " (повтор)" } else { "" };
        let state = match (&r.error, r.violation_count) {
            (Some(_), _) => "ОШИБКА".to_string(),
            (None, 0) => "без нарушений".to_string(),
            (None, v) => format!("НАРУШЕНИЙ {v}"),
        };
        eprintln!(
            "  [{k}/{n}] «{}», зерно {}{what}: дней {}, {state}, {} тактов/с",
            r.variant,
            r.seed,
            r.ticks / TICKS_PER_DAY,
            text::int(tps as u64)
        );
    });
    let md = experiment::markdown(&outcome);
    Stdout.write_all(md.as_bytes())?;
    std::fs::create_dir_all(&dir).with_context(|| format!("не создаётся папка {}", dir.display()))?;
    let (md_path, json_path) =
        (dir.join(format!("{}.result.md", exp.name)), dir.join(format!("{}.result.json", exp.name)));
    // Never over the experiment file itself.
    let same = |p: &Path| std::fs::canonicalize(p).ok().is_some_and(|p| Some(p) == std::fs::canonicalize(file).ok());
    if same(&md_path) || same(&json_path) {
        bail!("файл результата совпал бы с файлом опыта {}: переименуйте опыт или укажите --out", file.display());
    }
    std::fs::write(&md_path, &md).with_context(|| format!("не записывается {}", md_path.display()))?;
    std::fs::write(&json_path, experiment::json(&outcome))
        .with_context(|| format!("не записывается {}", json_path.display()))?;
    eprintln!("Сохранено: {} и {} (за {} с).", md_path.display(), json_path.display(), started.elapsed().as_secs());
    let red = experiment::red_lines(&outcome);
    if !red.is_empty() {
        bail!("нарушены правила мира в {} случаях — см. строки «НАРУШЕНИЕ» в таблице", red.len());
    }
    Ok(())
}

/// Bytes for a reader: «812 Б», «36,7 КБ», «44,1 МБ», «4,41 ГБ».
pub(crate) fn bytes(n: u64) -> String {
    let f = n as f64;
    let text = match n {
        0..1_000 => return format!("{n} Б"),
        1_000..1_000_000 => format!("{:.1} КБ", f / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} МБ", f / 1e6),
        _ => format!("{:.2} ГБ", f / 1e9),
    };
    text.replace('.', ",")
}

/// One file of a world folder.
pub(crate) struct FileSize {
    /// Path inside the folder, with `/`.
    pub name: String,
    pub bytes: u64,
}

/// Every file of a world folder with its size, folders walked to the
/// bottom, sorted by name.
pub(crate) fn folder_files(root: &Path) -> Vec<FileSize> {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<FileSize>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            match entry.metadata() {
                Ok(m) if m.is_dir() => walk(&entry.path(), &format!("{name}/"), out),
                Ok(m) => out.push(FileSize { name, bytes: m.len() }),
                Err(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(root, "", &mut out);
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The logs that grow with every tick, hour or day of a world.
pub(crate) const LOGS: [&str; 5] = ["input.wal", "state_hashes.log", "chain.log", "events.log", "stats.log"];

/// Prints a world folder file by file and what it comes to in a year and
/// in a hundred years at the same number of agents. Returns the bytes of
/// the logs and of the snapshots.
pub(crate) fn print_folder(root: &Path, ticks: Tick, indent: &str) -> (u64, u64) {
    let files = folder_files(root);
    let years = ticks as f64 / TICKS_PER_YEAR as f64;
    let (mut logs, mut snaps, mut snap_n, mut snap_max, mut other) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for f in &files {
        if LOGS.contains(&f.name.as_str()) {
            logs += f.bytes;
            let per_year = if years > 0.0 { (f.bytes as f64 / years) as u64 } else { 0 };
            println!("{indent}{:<24} {:>10}   за сим. год {:>10}", f.name, bytes(f.bytes), bytes(per_year));
        } else if f.name.starts_with("snapshots/") {
            snaps += f.bytes;
            snap_n += 1;
            snap_max = snap_max.max(f.bytes);
        } else {
            other += f.bytes;
            println!("{indent}{:<24} {:>10}   не растёт", f.name, bytes(f.bytes));
        }
    }
    println!(
        "{indent}{:<24} {:>10}   файлов {snap_n}, самый большой {}; хранятся только последние, со временем не растут",
        "snapshots/",
        bytes(snaps),
        bytes(snap_max)
    );
    let per_year = if years > 0.0 { logs as f64 / years } else { 0.0 };
    println!(
        "{indent}всего {}: журналы {}, снимки {}, остальное {}",
        bytes(logs + snaps + other),
        bytes(logs),
        bytes(snaps),
        bytes(other)
    );
    println!(
        "{indent}журналы за сим. год ≈ {}, за 100 лет ≈ {} при том же числе агентов (местность места не занимает: \
         хранятся только отличия от неё, они в снимках)",
        bytes(per_year as u64),
        bytes((per_year * 100.0) as u64 + snaps + other)
    );
    (logs, snaps)
}

/// Lines about the registry numbers a world changed (none: the default
/// world).
fn override_lines(overrides: &[NumberOverride]) -> Vec<String> {
    if overrides.is_empty() {
        return vec!["Числа правил: все по умолчанию.".into()];
    }
    let all = genesis_runtime::numbers::registry(genesis_brain::v0::NUMBERS);
    let mut out = vec![format!("Числа правил, изменённые в этом мире ({}):", overrides.len())];
    for o in overrides {
        let unit = numbers::find(&all, &o.name).map_or(String::new(), |d| format!("; {}", d.unit));
        out.push(format!("  {} = {} (по умолчанию {}{unit})", o.name, o.value, o.default));
    }
    out
}

fn brain_for(c: &WorldConfig) -> BrainV0 {
    BrainV0::new(c.seed, c.rng_salt)
}

/// Name of a world in its passport: the folder name.
/// A path ending in `.` or `..` is resolved first; a drive root keeps its display form.
fn world_name(dir: &Path) -> String {
    let resolved = if dir.file_name().is_none() { dir.canonicalize().ok() } else { None };
    resolved
        .as_deref()
        .unwrap_or(dir)
        .file_name()
        .map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// The terrain of a world on the pack in `at`; `outside`: what stands
/// where the pack has no data.
fn pack_terrain(at: &Path, outside: &str) -> Result<genesis_core::TerrainSpec> {
    let fallback = match outside {
        "procedural" => genesis_core::Fallback::Procedural(genesis_core::ProcParams::default()),
        "flat" => genesis_core::Fallback::Flat { elevation_dm: 0 },
        other => bail!("непонятное «--outside {other}»: procedural или flat"),
    };
    let pack = GroundPack::open(at).with_context(|| format!("пакет местности {}", at.display()))?;
    Ok(pack.spec(fallback))
}

/// Where the ground of a world comes from, in words.
fn ground_words(c: &WorldConfig) -> String {
    match &c.terrain {
        genesis_core::TerrainSpec::Procedural(p) => format!(
            "из зерна (процедурная: уровень воды {} дм, изрезанность {} ‰)",
            p.water_level_dm, p.rugged_permille
        ),
        genesis_core::TerrainSpec::Pack(p) => {
            let outside = match p.fallback {
                genesis_core::Fallback::Procedural(_) => "из зерна".to_string(),
                genesis_core::Fallback::Flat { elevation_dm } => {
                    format!("ровная сухая земля на высоте {} м", elevation_dm / 10)
                }
            };
            format!("пакет «{}» v{}, хеш пакета {}; вне пакета — {outside}", p.id, p.version, p.hash)
        }
    }
}

fn pack_build_test(dir: &Path, seed: u64, margin: i32, layers: Option<&str>) -> Result<()> {
    if !(0..=16).contains(&margin) {
        bail!("--margin должен быть от 0 до 16 квадратов");
    }
    let config = genesis_pack::try_base().map(|catalog| WorldConfig::new(seed, catalog))?;
    let all = ground::all_layers();
    let layers: Vec<&str> = match layers {
        None => all.clone(),
        Some(list) => {
            let picked: Vec<&str> = list.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
            if let Some(bad) = picked.iter().find(|l| !all.contains(l)) {
                bail!("слоя «{bad}» нет; есть: {}", all.join(", "));
            }
            picked
        }
    };
    let chunks = ground::test_chunks(&config, margin).map_err(anyhow::Error::msg)?;
    let pack = ground::build_test(dir, &config, &chunks, &layers)?;
    println!(
        "Проверочный пакет местности собран в {}: {} квадратов (зерно {seed}), слои: {}.",
        dir.display(),
        pack.index.tiles.len(),
        layers.join(", ")
    );
    println!("Хеш пакета: {}", pack.hash);
    println!("Мир на нём: genesis new <папка мира> --seed {seed} --pack {}", dir.display());
    Ok(())
}

fn pack_build_earth(dir: &Path, sources: &Path, fetch: bool, half_chunks: i32, list: bool) -> Result<()> {
    use genesis_pack::earth;
    if !(1..=256).contains(&half_chunks) {
        bail!("--half-chunks must be 1 to 256");
    }
    let region = earth::lower_omo(half_chunks);
    let files = earth::sources(&region);
    if list {
        for f in &files {
            println!("{}  {}", f.name, f.url);
        }
        return Ok(());
    }
    let mut say = |m: &str| println!("{m}");
    if fetch {
        earth::fetch(&files, sources, &mut say)?;
    }
    let catalog = genesis_pack::try_earth_lower_omo()?;
    let opts = earth::BuildOptions {
        sources: sources.to_path_buf(),
        threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
    };
    let pack = earth::build(dir, &region, &catalog, &opts, &mut say)?;
    println!("Earth ground pack built in {}: {} chunks, {}.", dir.display(), pack.index.tiles.len(), region.name);
    println!("Pack hash: {}", pack.hash);
    println!("A world on it: genesis new <world folder> --pack {} --outside flat", dir.display());
    Ok(())
}

fn pack_info(dir: &Path) -> Result<()> {
    let pack = GroundPack::open(dir).with_context(|| format!("пакет местности {}", dir.display()))?;
    let catalog = genesis_pack::try_base()?;
    let index = &pack.index;
    println!("Пакет местности {}: «{}»", dir.display(), pack.meta.name);
    println!("  имя {}, версия {}, хеш {}", pack.meta.id, pack.meta.version, pack.hash);
    for s in &pack.meta.sources {
        println!("  источник: {s}");
    }
    let (known, other) = pack.layers();
    println!("  слои: {}", if known.is_empty() { "нет".into() } else { known.join(", ") });
    if !other.is_empty() {
        println!("  слои, которые эта версия программы не читает: {}", other.join(", "));
    }
    let missing: Vec<&str> = ground::all_layers().into_iter().filter(|l| index.layer(l).is_none()).collect();
    if !missing.is_empty() {
        println!("  нет слоёв (их даст запасная местность мира): {}", missing.join(", "));
    }
    if let (Some(first), Some(last)) = (index.tiles.first(), index.tiles.last()) {
        let (x0, x1) = index.tiles.iter().fold((i32::MAX, i32::MIN), |(a, b), t| (a.min(t.pos.cx), b.max(t.pos.cx)));
        println!(
            "  квадратов {} (по 64 × 64 участка, 4,8 × 4,8 км): ряды {}..{}, столбцы {x0}..{x1}",
            index.tiles.len(),
            first.pos.cy,
            last.pos.cy
        );
    }
    let raw = index.tiles.len() as u64 * ground::RAW_CHUNK_BYTES as u64;
    println!(
        "  плитки: {} (без сжатия было бы {}); виды растений: {}",
        bytes(pack.tiles_len),
        bytes(raw),
        if index.species.is_empty() { "нет".into() } else { index.species.join(", ") }
    );
    let n = pack.check_tiles(&catalog).with_context(|| format!("пакет местности {}", dir.display()))?;
    println!("Все {n} плиток прочитаны и совпали с оглавлением.");
    Ok(())
}

fn new(dir: &Path, c: WorldConfig, profile: &str, set: &[String], pack: Option<&Path>, animals: bool) -> Result<()> {
    let overrides =
        set.iter().map(|s| parse_assignment(s)).collect::<std::result::Result<Vec<_>, _>>().map_err(|e| anyhow!(e))?;
    let profile = Profile::by_name(profile)?;
    authorize(Actor::Owner, &Action::CreateWorld { preset: Some(c.preset.id().into()) }, &profile)?;
    let seed = c.seed;
    let climate = c.catalog.climate(&c.climate).map_or(c.climate.clone(), |p| p.name.clone());
    let start = text::when(&genesis_core::Calendar::new(c.start), 0);
    let opts = Options { pack: pack.map(Path::to_path_buf), animals, ..Options::default() };
    let rt = Runtime::create_with_numbers(dir, &world_name(dir), c.clone(), &overrides, profile, brain_for(&c), opts)?;
    let changed = rt.manifest().overrides.clone();
    let alive = rt.world().alive();
    let profile_id = rt.profile().profile_id.clone();
    let from_origin = {
        let s = rt.world().state().start;
        distance(i64::from(s.x.abs().max(s.y.abs())) * PATCH_M)
    };
    rt.close()?;
    println!(
        "Мир создан в {}: «{}», зерно {seed}, местность без края (открывается по мере того, как её видят агенты), агентов {alive}, климат «{climate}», профиль публикации {profile_id}.",
        dir.display(),
        c.preset.name()
    );
    println!("Местность: {}.", ground_words(&c));
    println!("Место старта выбрано в {from_origin} от начала координат: там есть вода, еда и суша у берега.");
    println!("Начало: {start}.");
    for line in override_lines(&changed) {
        println!("{line}");
    }
    println!("Запуск: genesis run {}", dir.display());
    Ok(())
}

fn parse_speed(s: &str) -> Result<Pace> {
    Ok(match s.trim().to_lowercase().as_str() {
        "max" | "макс" => Pace::Max,
        "realtime" | "real" => Pace::Speed(1.0),
        other => {
            let v: f64 =
                other.parse().map_err(|_| anyhow!("непонятная скорость «{s}»: нужно число (например, 365) или max"))?;
            if !v.is_finite() || v <= 0.0 {
                bail!("скорость должна быть больше нуля");
            }
            Pace::Speed(v)
        }
    })
}

fn parse_duration(s: &str) -> Result<Tick> {
    let s = s.trim().to_lowercase();
    let split = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let n: u64 =
        num.parse().map_err(|_| anyhow!("непонятная длительность «{s}»: нужно целое число и единица, например 3d"))?;
    let per = match unit.trim() {
        "" => 1,
        "m" | "м" | "мин" => 1,
        "h" | "ч" => TICKS_PER_HOUR,
        "d" | "д" | "дн" => TICKS_PER_DAY,
        "y" | "г" => TICKS_PER_YEAR,
        other => bail!("непонятная единица «{other}»: используйте m, h, d или y"),
    };
    Ok(n * per)
}

fn parse_durability(s: Option<&str>, pace: Pace) -> Result<Durability> {
    Ok(match s {
        None if pace == Pace::Max => Durability::Hour,
        None | Some("tick") => Durability::Tick,
        Some("hour") => Durability::Hour,
        Some("day") => Durability::Day,
        Some(other) => bail!("непонятный режим --fsync «{other}»: tick, hour или day"),
    })
}

fn stop_flag() -> Result<Arc<AtomicBool>> {
    // A reader that left before the world started stops it at once.
    let stop = Arc::new(AtomicBool::new(STDOUT_GONE.load(Ordering::SeqCst)));
    let s = stop.clone();
    ctrlc::set_handler(move || s.store(true, Ordering::SeqCst)).context("не удалось перехватить Ctrl+C")?;
    let _ = RUNNING.set(stop.clone());
    Ok(stop)
}

struct View {
    port: u16,
    open: bool,
}

fn open_browser(url: &str) {
    #[cfg(windows)]
    let r = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if r.is_err() {
        println!("Не удалось открыть браузер сам: откройте ссылку выше вручную.");
    }
}

fn run(
    dir: &Path,
    speed: &str,
    duration: Option<&str>,
    fsync: Option<&str>,
    quiet: bool,
    view: Option<View>,
    pack: Option<PathBuf>,
) -> Result<()> {
    let pace = parse_speed(speed)?;
    let opts = Options { durability: parse_durability(fsync, pace)?, pack, ..Options::default() };
    if !dir.join("input.wal").exists() {
        bail!("в папке {} нет мира; создайте его: genesis new {}", dir.display(), dir.display());
    }
    let c = read_run_header(dir)?.config;
    authorize(Actor::Owner, &Action::RunWorld, &read_passport(dir)?.profile)?;
    let (mut rt, report) = Runtime::open(dir, brain_for(&c), opts)?;
    let cal = rt.world().calendar();
    let start = rt.world().tick();
    println!("Мир {}: {}, живых {}.", dir.display(), text::when(&cal, start), rt.world().alive());
    println!("  {}", weather_line(rt.world()));
    if report.torn_bytes > 0 {
        println!(
            "  После прошлого выключения отброшена недописанная запись ({} байт) — это нормально.",
            report.torn_bytes
        );
    }
    if report.replayed > 0 {
        let from = report.snapshot.map_or("начала".to_string(), |t| format!("снимка на {}", text::when(&cal, t)));
        println!("  Восстановлено от {from}: повторено {}.", text::ticks(report.replayed));
    }
    if report.brain_divergences > 0 {
        println!(
            "  Мозг при повторе решил иначе, тактов: {}; в мире остались записанные решения.",
            report.brain_divergences
        );
    }
    for (tick, why) in &report.unreadable {
        println!("  Снимок на {} (такт {tick}) не читается и пропущен: {why}.", text::when(&cal, *tick));
    }
    let until = duration.map(parse_duration).transpose()?.map(|d| start + d);
    match pace {
        Pace::Max => println!("Скорость: максимальная. Остановка: Ctrl+C."),
        Pace::Speed(s) => println!("Скорость: {}× (1 такт = 1 мин мира). Остановка: Ctrl+C.", text::speed(s)),
    }

    let stop = stop_flag()?;
    let report_every = if pace == Pace::Max || view.is_some() { TICKS_PER_DAY } else { TICKS_PER_HOUR };
    let mut window = (Instant::now(), start);
    let mut on_tick = |rt: &Runtime<BrainV0>, events: &[genesis_core::Event]| {
        // Operator commands are rare: they are printed even when quiet.
        let command = |e: &genesis_core::Event| {
            matches!(e.kind, EventKind::CommandApplied { .. } | EventKind::CommandRejected { .. })
        };
        for e in events.iter().filter(|e| e.kind.importance() >= 2 && (!quiet || command(e))) {
            let sex = e.agent.and_then(|a| genesis_view::live::sex_in(rt.world(), a));
            let from = rt.world().state().start;
            println!("{}", text::event(&cal, &rt.world().config().catalog, e, sex, from));
        }
        let tick = rt.world().tick();
        if tick.is_multiple_of(report_every) {
            let secs = window.0.elapsed().as_secs_f64();
            let actual = if secs > 0.0 { (tick - window.1) as f64 * 60.0 / secs } else { 0.0 };
            let now = rt.world().now();
            println!(
                "· {} · {}, {} · живых {} · скорость {}×",
                text::when(&cal, tick),
                text::weather(now.weather),
                text::temp(i32::from(now.air)),
                rt.world().alive(),
                text::speed(actual)
            );
            window = (Instant::now(), tick);
        }
    };
    let continue_with = if view.is_some() { "genesis view" } else { "genesis run" };
    let stats = match view {
        None => rt.run(pace, until, &stop, on_tick)?,
        Some(v) => {
            let name = world_name(dir);
            let ready = |url: &str| {
                println!();
                println!("Мир в браузере: {url}");
                println!("Ссылка содержит ключ доступа; не пересылайте её. Окно программы не закрывайте.");
                println!();
                if v.open {
                    open_browser(url);
                }
            };
            genesis_view::run_with_view(
                &mut rt,
                ViewOptions { name, pace, port: v.port, durability_follows_pace: fsync.is_none() },
                until,
                &stop,
                ready,
                |rt, e| on_tick(rt, e),
            )?
        }
    };
    let end = rt.world().tick();
    let alive = rt.world().alive();
    rt.close()?;
    println!(
        "Остановлено на {}: прожито {} ({}), средняя скорость {}×, живых {}.",
        text::when(&cal, end),
        text::span(stats.ticks),
        text::ticks(stats.ticks),
        text::speed(stats.speed()),
        alive
    );
    println!("Продолжить: {continue_with} {}", dir.display());
    Ok(())
}

fn check(dir: &Path, pack: Option<&Path>) -> Result<()> {
    // Verifying must work on a damaged passport too: that is what it
    // reports. It needs no feature, so the strictest profile stands in.
    let profile = read_passport(dir).map(|p| p.profile).unwrap_or_else(|_| Profile::public());
    authorize(Actor::Owner, &Action::VerifyWorld, &profile)?;
    let started = Instant::now();
    let r = verify_with(dir, pack)?;
    let secs = started.elapsed().as_secs_f64();
    println!("Проверено повтором с нуля за {secs:.1} с:");
    println!("  тактов: {}, хешей состояния: {}", text::int(r.ticks), text::int(r.hashes_checked));
    println!(
        "  звеньев цепочки: {}, часов событий: {}, снимков: {}, сводок за день: {}",
        text::int(r.segments_checked),
        text::int(r.event_batches_checked),
        r.snapshots_checked,
        text::int(r.stats_checked)
    );
    if r.pack_tiles_checked > 0 {
        println!(
            "  плиток пакета местности: {} (все совпали с оглавлением пакета)",
            text::int(r.pack_tiles_checked as u64)
        );
    }
    if r.torn_bytes > 0 {
        println!("  в конце журнала недописанная запись ({} байт): её отбросит следующий запуск", r.torn_bytes);
    }
    if !r.ahead.is_empty() {
        println!("  файлы {} длиннее журнала ввода: следующий запуск их обрежет", r.ahead.join(", "));
    }
    if let Some(l) = &r.last_link {
        println!("  последнее звено (час {}): {}", l.segment, hex(&l.link));
    }
    match r.problem {
        None => {
            println!("Всё совпало: история мира, его паспорт и профиль не изменялись.");
            Ok(())
        }
        Some(p @ Problem::Passport(_)) => bail!("{p}"),
        Some(p) => bail!("история не совпала: {p}"),
    }
}

fn info(dir: &Path, pack: Option<&Path>) -> Result<()> {
    let i = inspect_with(dir, pack)?;
    let c = &i.header.config;
    let w = &i.world;
    println!("Мир {}", dir.display());
    println!(
        "  создан: {}, правила v{}, мозг {} v{}",
        i.header.created_by, i.header.rules_version, i.header.brain.name, i.header.brain.version
    );
    println!(
        "  «{}», зерно {}, соль {}, местность без края, агентов при создании {}",
        c.preset.name(),
        c.seed,
        c.rng_salt,
        c.agent_count
    );
    match &i.passport {
        Ok(p) => println!(
            "  профиль публикации: {} (класс {}, версия {})",
            p.profile.profile_id,
            p.profile.class.as_str(),
            p.profile.version
        ),
        Err(e) => println!("  ВНИМАНИЕ: паспорт мира или профиль изменены после создания: {e}"),
    }
    if let Ok(p) = &i.passport {
        for line in override_lines(&p.manifest.overrides) {
            println!("  {line}");
        }
    }
    println!("  хеш паспорта мира (manifest.json): {}", i.header.manifest_hash);
    println!("  местность: {}", ground_words(c));
    if let Ok(Some(at)) = genesis_runtime::ground::read_ground_json(&genesis_runtime::RunDir::new(dir)) {
        println!("  папка пакета местности: {}", pack.map_or(at, Path::to_path_buf).display());
    }
    let cal = w.calendar();
    let climate = c.catalog.climate(&c.climate).map_or(c.climate.clone(), |p| p.name.clone());
    println!("  климат: {climate}; набор данных {}", genesis_pack::digest_hex(&c.catalog));
    println!("  время мира: {} (такт {})", text::when(&cal, w.tick()), text::int(w.tick()));
    println!("  {}", weather_line(w));
    println!("  живых: {}, умерших: {}", w.alive(), w.state().dead.len());
    let snap = i.snapshot_used.map_or("нет".into(), |t| format!("последний на {}", text::when(&cal, t)));
    println!("  снимков: {} ({snap})", i.snapshots);
    for (tick, why) in &i.unreadable {
        println!("  ВНИМАНИЕ: снимок на {} (такт {tick}) не читается: {why}", text::when(&cal, *tick));
    }
    let seen: u32 = w.state().discovered.values().map(|d| d.count()).sum();
    let records: usize = w.state().chunks.values().map(|d| d.plants.len()).sum();
    println!(
        "  открыто местности: {} кв. км (в {} квадратах по 4,8 × 4,8 км); записей об изменённой еде: {} (в {} квадратах)",
        text::int(u64::from(seen) * 36 / 100),
        w.state().discovered.len(),
        text::int(records as u64),
        w.state().chunks.len()
    );
    if let Some(l) = &i.last_link {
        println!("  последнее звено цепочки (час {}): {}", l.segment, hex(&l.link));
    }
    if w.alive() > 0 {
        println!("Агенты (место — метров к востоку и к югу от старта):");
        for (id, body) in w.state().body.iter() {
            let p = w.state().pos.get(id).copied().unwrap_or(w.state().start);
            let (east, south) =
                (i64::from(p.x - w.state().start.x) * PATCH_M, i64::from(p.y - w.state().start.y) * PATCH_M);
            let state = match w.state().activity.get(id) {
                Some(Activity::Asleep { .. }) => "спит",
                _ => "бодрствует",
            };
            // The same words as the page and the API.
            let fever = w.state().health.get(id).map_or(0, |h| h.fever(&c.catalog));
            let feels = text::feels(body.core, body.felt, fever, &c.physiology).1;
            println!(
                "  {:<5} ({:>6}, {:>6})  голод {:>4}  жажда {:>4}  силы {:>4}  здоровье {:>4}  тело {}  ощущает {}  {state}, {feels}",
                id.to_string(),
                east,
                south,
                text::percent(body.hunger),
                text::percent(body.thirst),
                text::percent(body.energy),
                text::percent(body.health),
                text::temp(i32::from(body.core_temp())),
                text::temp(i32::from(body.felt)),
            );
        }
    }
    for d in &w.state().dead {
        let cause = text::death_cause(d.cause).1;
        let died = text::by_sex(Some(d.sex), "умер", "умерла");
        println!("  {} {died} {}, причина: {cause}", d.id, text::when(&cal, d.died));
    }
    Ok(())
}

fn events(dir: &Path, last: usize, all: bool) -> Result<()> {
    // The header first: a missing or old world gets the same error as `info`.
    let config = read_run_header(dir)?.config;
    let list = read_events(dir, if all { 0 } else { 1 })?;
    if list.is_empty() {
        println!("Событий пока нет. События записываются по завершении каждого часа мира.");
        return Ok(());
    }
    let cal = genesis_core::Calendar::new(config.start);
    // Verbs agree with the sex of the agent: the world knows it.
    let world = inspect(dir).ok().map(|i| i.world);
    // A pairing is an event of each partner: printed once, for the lower number.
    let list: Vec<&genesis_core::Event> = list
        .iter()
        .filter(
            |e| !matches!(e.kind, genesis_core::EventKind::Mated { partner } if e.agent.is_some_and(|a| a > partner)),
        )
        .collect();
    for e in &list[list.len().saturating_sub(last)..] {
        let sex = world.as_ref().and_then(|w| e.agent.and_then(|a| genesis_view::live::sex_in(w, a)));
        // Places are told from the start of the world.
        let from = world.as_ref().map_or(genesis_core::Pos { x: 0, y: 0 }, |w| w.state().start);
        println!("{}", text::event(&cal, &config.catalog, e, sex, from));
    }
    Ok(())
}

/// «весна, ясно, воздух +14,0 °C, воды вокруг группы 82 % от полной».
fn weather_line(w: &genesis_core::World) -> String {
    let now = w.now();
    // The census window: the 2 × 2 chunks around the group.
    let around = w.window_stats(w.state().census, now);
    let mut line = format!(
        "{}, {}, воздух {}, воды вокруг группы {} % от полной",
        text::season(w.time().season),
        text::weather(now.weather),
        text::temp(i32::from(now.air)),
        u64::from(around.water_cells) * 100 / u64::from(around.basin_cells.max(1)),
    );
    if now.frost {
        line.push_str(", мороз: мелкая вода замёрзла");
    }
    if now.snow_cover {
        line.push_str(", лежит снег");
    }
    line
}

fn bench(c: WorldConfig, days: u64) -> Result<()> {
    let dir = std::env::temp_dir().join(format!("genesis-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let agents = c.agent_count;
    let ticks = days * TICKS_PER_DAY;
    println!("Замер: агентов {agents}, местность без края, {days} сим. дн. ({})", text::ticks(ticks));

    let opts = Options { durability: Durability::Day, ..Options::default() };
    let profile = Profile::personal();
    authorize(Actor::Owner, &Action::CreateWorld { preset: Some(c.preset.id().into()) }, &profile)?;
    authorize(Actor::Owner, &Action::RunWorld, &profile)?;
    let mut rt = Runtime::create(&dir, "bench", c.clone(), profile, brain_for(&c), opts.clone())?;
    let stop = AtomicBool::new(false);
    let stats = rt.run(Pace::Max, Some(ticks), &stop, |_, _| {})?;
    let alive = rt.world().alive();
    let ground = {
        let st = rt.world().state();
        let records: usize = st.chunks.values().map(|d| d.plants.len()).sum();
        let far = st.pos.iter().map(|(_, p)| (p.x - st.start.x).abs().max((p.y - st.start.y).abs())).max();
        format!(
            "открыто квадратов местности по 4,8 × 4,8 км: {}, с записями об изменённой еде: {}, записей {}, дальше всех от старта — {}",
            st.discovered.len(),
            st.chunks.len(),
            text::int(records as u64),
            distance(i64::from(far.unwrap_or(0)) * PATCH_M)
        )
    };
    rt.close()?;
    let tps = stats.ticks as f64 / stats.elapsed.as_secs_f64();
    println!(
        "  счёт с мозгом и журналами: {:.2} с → {} тактов/с ≈ {}× реального времени",
        stats.elapsed.as_secs_f64(),
        text::int(tps as u64),
        text::speed(stats.speed())
    );
    println!("  для 365× нужно 6,1 такта/с: запас ×{}", text::int((tps / (365.0 / 60.0)) as u64));
    println!("  живых в конце: {alive} из {agents}; {ground}");

    let started = Instant::now();
    let r = verify(&dir)?;
    let secs = started.elapsed().as_secs_f64();
    let verdict = if r.ok() { "хеши совпали" } else { "НЕ СОВПАЛО" };
    println!(
        "  проверка повтором (без мозга): {secs:.2} с → {} тактов/с, {verdict}",
        text::int((r.ticks as f64 / secs) as u64)
    );
    // Opening the folder again: the newest snapshot and the log after it.
    let started = Instant::now();
    let (rt, report) = Runtime::open(&dir, brain_for(&c), opts)?;
    let opened = started.elapsed().as_secs_f64();
    rt.close()?;
    println!(
        "  открытие папки: {opened:.2} с (повторено {} после снимка; память — см. замер снаружи)",
        text::ticks(report.replayed)
    );
    println!("  папка мира по файлам:");
    print_folder(&dir, ticks, "    ");
    let _ = std::fs::remove_dir_all(&dir);
    if !r.ok() {
        bail!("повтор не совпал: {:?}", r.problem);
    }
    Ok(())
}

/// `genesis lab knap`: prints the knapping bench and fails if a check fails.
fn lab_knap(blows: u32, out: Option<&Path>) -> Result<()> {
    let catalog = genesis_pack::try_base()?;
    let report = genesis_lab::knap::report(&catalog.substances, &genesis_core::RuleNumbers::default(), blows);
    print!("{report}");
    if let Some(path) = out {
        std::fs::write(path, &report).with_context(|| format!("cannot write {}", path.display()))?;
    }
    if !genesis_lab::knap::passed(&report) {
        bail!("knapping bench: a check failed");
    }
    Ok(())
}

/// `genesis lab wood`: prints the wood bench and fails if a check fails.
fn lab_wood(out: Option<&Path>) -> Result<()> {
    let catalog = genesis_pack::try_base()?;
    let report = genesis_lab::wood::report(&catalog.substances, &genesis_core::RuleNumbers::default());
    print!("{report}");
    if let Some(path) = out {
        std::fs::write(path, &report).with_context(|| format!("cannot write {}", path.display()))?;
    }
    if !genesis_lab::wood::passed(&report) {
        bail!("wood bench: a check failed");
    }
    Ok(())
}

/// `genesis lab craft`: prints the craft bench and fails if a check fails.
fn lab_craft(seeds: u64, ticks: u32, out: Option<&Path>) -> Result<()> {
    let report = genesis_lab::craft::report(seeds, ticks);
    print!("{report}");
    if let Some(path) = out {
        std::fs::write(path, &report).with_context(|| format!("cannot write {}", path.display()))?;
    }
    if !genesis_lab::craft::passed(&report) {
        bail!("craft bench: a check failed");
    }
    Ok(())
}

/// `genesis lab fauna`: the animal populations of an Earth pack over the years.
fn lab_fauna(pack: &Path, years: u32, seed: u64, out: Option<&Path>, core: bool) -> Result<()> {
    let opened = genesis_pack::ground::GroundPack::open(pack)
        .map_err(|e| anyhow::anyhow!("pack {}: {}: {}", pack.display(), e.file, e.message))?;
    let cells = genesis_pack::fauna::FaunaCells::read(pack, &opened.hash)
        .map_err(|e| anyhow::anyhow!("{}: {}", e.file, e.message))?
        .ok_or_else(|| anyhow::anyhow!("the pack has no animal cells: rebuild it with `genesis pack build-earth`"))?;
    let model = genesis_pack::fauna::Model::new(genesis_pack::fauna::lower_omo());
    let report = if core {
        let table = genesis_pack::fauna::world::table(&model, &cells);
        genesis_pack::fauna::world::report(&table, &cells, years, seed)
    } else {
        genesis_pack::fauna::pop::report(&model, &cells, years, seed)
    };
    print!("{report}");
    if let Some(path) = out {
        std::fs::write(path, &report).with_context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(())
}

/// `genesis lab shelter`: prints the shelter bench and fails if a check fails.
fn lab_shelter(out: Option<&Path>) -> Result<()> {
    let report = genesis_lab::shelter::report();
    print!("{report}");
    if let Some(path) = out {
        std::fs::write(path, &report).with_context(|| format!("cannot write {}", path.display()))?;
    }
    if !genesis_lab::shelter::passed(&report) {
        bail!("shelter bench: a check failed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::world_name;
    use std::path::Path;

    #[test]
    fn world_name_is_the_folder_name() {
        let tmp = tempfile::tempdir().unwrap();
        let world = tmp.path().join("моймир");
        std::fs::create_dir_all(world.join("sub")).unwrap();
        assert_eq!(world_name(&world), "моймир");
        assert_eq!(world_name(&world.join("sub").join("..")), "моймир");
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(world_name(Path::new(".")), cwd.file_name().unwrap().to_string_lossy());
        assert_eq!(world_name(Path::new("other/")), "other");
    }
}
