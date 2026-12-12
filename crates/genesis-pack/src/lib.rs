//! Data packs: content as data.
//!
//! A pack is a folder with `pack.json` (id, version, the list of tables)
//! and one JSON file per table. The built-in pack `genesis.base` lives in
//! `packs/base/` and is embedded into the program. Packs are parsed and
//! checked here, with Russian error texts, into the integer-only structs
//! of [`genesis_core::catalog`]; the core never reads JSON.
//!
//! Dates in packs are written "MM-DD" (`"06-25"` is 25 June). Ranges are
//! `[min, max]`, where `null` means "no limit". Temperatures are in
//! deci-degrees Celsius (`150` is 15 °C), shares in per mille.

#![forbid(unsafe_code)]

pub mod earth;
pub mod fauna;
pub mod ground;
pub mod substances;

use genesis_core::WorldConfig;
use genesis_core::catalog::{
    Catalog, ClimatePreset, CurvePoint, Disease, DiseaseKind, FoodProps, FoodSource, Fruiting, Growth, Habitat,
    PackRef, Placement, PlantSpecies, RICHNESS_AS_PLACED, RainNeed, Range, Symptoms, Vegetative, WATER_DIST_LIMIT,
};
use genesis_core::life::{Gene, GeneEffect, LifeHistory, LifeStages, TABLE_YEARS};
use genesis_core::time::day_of_year;
use serde::Deserialize;
use std::sync::OnceLock;

/// Id of the built-in pack.
pub const BASE_ID: &str = "genesis.base";
/// Format of `pack.json`.
pub const PACK_FORMAT: &str = "genesis.pack.v1";

const BASE_PACK: &str = include_str!("../../../packs/base/pack.json");
const BASE_PLANTS: &str = include_str!("../../../packs/base/plants.json");
const BASE_CLIMATES: &str = include_str!("../../../packs/base/climates.json");
const BASE_DISEASES: &str = include_str!("../../../packs/base/diseases.json");
const BASE_LIFE: &str = include_str!("../../../packs/base/life.json");
const BASE_SUBSTANCES: &str = include_str!("../../../packs/base/substances.json");

/// Why a pack cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackError {
    /// The file with the problem.
    pub file: String,
    pub message: String,
}

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "набор данных, файл {}: {}", self.file, self.message)
    }
}

impl std::error::Error for PackError {}

fn err(file: &str, message: impl Into<String>) -> PackError {
    PackError { file: file.into(), message: message.into() }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackJson {
    format: String,
    id: String,
    version: u32,
    name: String,
    tables: Tables,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tables {
    plants: String,
    climates: String,
    /// A pack without diseases leaves its worlds free of them.
    #[serde(default)]
    diseases: Option<String>,
    /// Life history and genes of the agents' species.
    life: String,
    /// Substances with their measured properties and the stocks of loose
    /// matter (`docs/design/material-culture.md`). A pack without it has
    /// no matter: nothing can be picked up in its worlds.
    #[serde(default)]
    substances: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlantsJson {
    plants: Vec<PlantJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlantJson {
    id: String,
    name: String,
    growth: GrowthJson,
    #[serde(default)]
    food: Option<FoodJson>,
    placement: PlacementJson,
    #[serde(default)]
    shade: u16,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum GrowthJson {
    None,
    Fruiting {
        cap: u16,
        season_start: String,
        ripe: Vec<(String, u16)>,
        rain_window_days: u16,
        year_factor: (u16, u16),
    },
    Vegetative {
        cap: u16,
        cap_curve: Vec<(String, u16)>,
        growth: u32,
        temp: (i16, i16, i16, i16),
        drought: u16,
        #[serde(default)]
        rain: Option<RainJson>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RainJson {
    days: u16,
    mm: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FoodJson {
    hunger_relief: u32,
    #[serde(default)]
    thirst_relief: u32,
    #[serde(default = "one")]
    units_per_eat: u16,
    #[serde(default = "thousand")]
    gather: u16,
    #[serde(default)]
    toxicity: u16,
    #[serde(default)]
    dug: bool,
}

fn one() -> u16 {
    1
}

fn thousand() -> u16 {
    1000
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacementJson {
    patch_spacing: u16,
    patch_threshold: u16,
    #[serde(default = "thousand")]
    density: u16,
    #[serde(default)]
    habitats: Vec<HabitatJson>,
    #[serde(default)]
    richness_total: Option<u32>,
    /// ‰ of the richness placed; fitted by `genesis bench --calibrate-terrain`.
    #[serde(default)]
    richness_scale: Option<u16>,
    #[serde(default)]
    patch_of: Option<String>,
}

type Bounds = (Option<i32>, Option<i32>);

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct HabitatJson {
    #[serde(default)]
    water_dist: Option<Bounds>,
    #[serde(default)]
    height: Option<Bounds>,
    #[serde(default)]
    slope: Option<Bounds>,
    #[serde(default)]
    forest: Option<Bounds>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClimatesJson {
    climates: Vec<ClimateJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClimateJson {
    id: String,
    name: String,
    monthly_mean: [i16; 12],
    diurnal_swing: i16,
    anomaly: i16,
    anomaly_days: u16,
    rain_chance: [u16; 12],
    wet_spell: u16,
    wet_spell_days: u16,
    rain_mm: (u16, u16),
    storm_chance: u16,
    cloud_chance: u16,
    fog_chance: u16,
    heat_wave: HeatWaveJson,
    freezes: bool,
    evaporation: EvaporationJson,
    water_table: WaterTableJson,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeatWaveJson {
    anomaly: i16,
    mean: i16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EvaporationJson {
    base: i16,
    per_deci: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WaterTableJson {
    balance_days: u16,
    mm_per_dm: u16,
    max_drop: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiseasesJson {
    diseases: Vec<DiseaseJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiseaseJson {
    id: String,
    name: String,
    kind: DiseaseKindJson,
    #[serde(default)]
    transmission: TransmissionJson,
    #[serde(default = "normal_season")]
    season: [u16; 12],
    #[serde(default)]
    introduction_ppm: u32,
    incubation_hours: (u16, u16),
    #[serde(default)]
    infectious_before_hours: u16,
    #[serde(default)]
    sick_days: (u16, u16),
    #[serde(default)]
    immunity_days: (u16, u16),
    severity: (u16, u16),
    #[serde(default)]
    frailty: u16,
    #[serde(default)]
    dose: u16,
    #[serde(default)]
    symptoms: SymptomsJson,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum DiseaseKindJson {
    Infection,
    Poisoning,
    WoundInfection,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct TransmissionJson {
    #[serde(default)]
    contact_ppm: u32,
    #[serde(default)]
    water_ppm: u32,
    #[serde(default)]
    food: Vec<FoodSourceJson>,
    #[serde(default)]
    wound_permille: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FoodSourceJson {
    species: String,
    permille: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SymptomsJson {
    #[serde(default)]
    energy: u16,
    #[serde(default = "thousand")]
    hunger: u16,
    #[serde(default = "thousand")]
    thirst: u16,
    #[serde(default)]
    health_loss: u32,
    #[serde(default)]
    stumble: u16,
    #[serde(default)]
    sight: u8,
    #[serde(default)]
    fever: u16,
    #[serde(default)]
    nausea: u16,
}

impl Default for SymptomsJson {
    fn default() -> Self {
        Self { energy: 0, hunger: 1000, thirst: 1000, health_loss: 0, stumble: 0, sight: 0, fever: 0, nausea: 0 }
    }
}

fn normal_season() -> [u16; 12] {
    [1000; 12]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LifeJson {
    species: String,
    name: String,
    sex_ratio_male: u16,
    twins: u16,
    stages: StagesJson,
    pair_age: (u16, u16),
    fertility: FertilityJson,
    mating: MatingJson,
    pregnancy: PregnancyJson,
    birth: BirthJson,
    nursing: NursingJson,
    growth: GrowthTablesJson,
    care: CareJson,
    genes: Vec<GeneJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StagesJson {
    child: u16,
    adolescent: u16,
    adult: u16,
    elder: u16,
}

/// `{above|below, factor}`: a threshold and the factor (‰) beyond it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Above {
    above: u32,
    factor: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Below {
    below: u32,
    factor: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FertilityJson {
    female: Vec<(u16, u16)>,
    male: Vec<(u16, u16)>,
    conception: u16,
    hungry: Above,
    weak: Below,
    sick_factor: u16,
    lactation_infertile_months: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MatingJson {
    window_ticks: u16,
    rest_hours: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PregnancyJson {
    gestation_days: u16,
    gestation_spread: u16,
    felt_day: u16,
    noticed_day: u16,
    visible_day: u16,
    extra_needs: [u16; 3],
    miscarriage_ppm_per_day: u32,
    miscarriage_frailty: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StarvingJson {
    hunger: u32,
    factor: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExhaustionJson {
    energy: u32,
    health: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NeedsJson {
    hunger: u32,
    thirst: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BirthJson {
    maternal_death: u16,
    young: Below,
    old: Above,
    sick_factor: u16,
    starving: StarvingJson,
    twins_factor: u16,
    exhaustion: ExhaustionJson,
    newborn: NeedsJson,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NursingJson {
    extra_needs: u16,
    stop_days: u16,
    milk_fails: (u32, u32),
    extra_fails: (u32, u32),
    relief: NeedsJson,
    milk: Vec<(u16, u16)>,
    solid_food_months: u16,
    feed_until_years: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrowthTablesJson {
    size: Vec<u16>,
    step: Vec<u16>,
    /// [age, ‰ of a man's needs] points; none: no difference.
    #[serde(default)]
    female_needs: Vec<(u16, u16)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CareJson {
    carry_below_years: u16,
    carry_min_years: u16,
    carry_step: u16,
    cry_radius: u8,
    distress: u32,
    carrier_first: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GeneJson {
    id: String,
    name: String,
    effect: String,
    strength: i32,
    founder_mean: u16,
    founder_spread: u16,
    mutation_permille: u16,
    mutation_step: u16,
    #[serde(default)]
    noise: u16,
}

/// Months of age in days (a month is 365/12 days).
fn months(m: u16) -> u16 {
    (u32::from(m) * 365 / 12) as u16
}

/// Points `[age in years, ‰]` → a table by whole years 0..=120, linear
/// between points, 0 before the first and the last value after the last.
fn year_table(name: &str, points: &[(u16, u16)]) -> Result<Vec<u16>, String> {
    if points.is_empty() {
        return Err(format!("таблица {name}: нужна хотя бы одна точка [возраст, промилле]"));
    }
    if points.windows(2).any(|w| w[0].0 >= w[1].0) || points.iter().any(|p| p.0 as usize >= TABLE_YEARS) {
        return Err(format!("таблица {name}: возрасты должны расти и быть меньше {TABLE_YEARS} лет"));
    }
    if points.iter().any(|p| p.1 > 1000) {
        return Err(format!("таблица {name}: значения не больше 1000 промилле"));
    }
    let at = |y: u16| -> u16 {
        if y < points[0].0 {
            return 0;
        }
        for w in points.windows(2) {
            let ((a, va), (b, vb)) = (w[0], w[1]);
            if y <= b {
                let v = i32::from(va) + (i32::from(vb) - i32::from(va)) * i32::from(y - a) / i32::from(b - a);
                return v as u16;
            }
        }
        points[points.len() - 1].1
    };
    Ok((0..TABLE_YEARS as u16).map(at).collect())
}

fn gene(g: GeneJson) -> Result<Gene, String> {
    if g.id.is_empty() || !g.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err(format!("id гена «{}» должен состоять из маленьких латинских букв, цифр и _", g.id));
    }
    let Some(effect) = GeneEffect::ALL.into_iter().find(|e| e.id() == g.effect) else {
        let known: Vec<&str> = GeneEffect::ALL.iter().map(|e| e.id()).collect();
        return Err(format!("ген {}: действие «{}» неизвестно; есть: {}", g.id, g.effect, known.join(", ")));
    };
    if g.name.trim().is_empty() {
        return Err(format!("ген {}: нужно название (name)", g.id));
    }
    if !(-100_000..=100_000).contains(&g.strength) {
        return Err(format!("ген {}: сила (strength) — от −100 000 до 100 000", g.id));
    }
    Ok(Gene {
        id: g.id,
        name: g.name,
        effect,
        strength: g.strength,
        founder_mean: g.founder_mean,
        founder_spread: g.founder_spread,
        mutation_permille: g.mutation_permille,
        mutation_step: g.mutation_step,
        noise: g.noise,
    })
}

fn life(l: LifeJson) -> Result<LifeHistory, String> {
    if l.species != "human" {
        return Err(format!("вид «{}» не поддерживается: агенты пока только люди (human)", l.species));
    }
    if l.name.trim().is_empty() {
        return Err("нужно название вида (name)".into());
    }
    let (f, p, b, n, g, c) = (l.fertility, l.pregnancy, l.birth, l.nursing, l.growth, l.care);
    if g.size.len() > TABLE_YEARS || g.step.len() > TABLE_YEARS {
        return Err(format!("таблицы size и step — не длиннее {TABLE_YEARS} значений (по годам от 0)"));
    }
    if n.milk.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err("молоко (milk): месяцы должны расти".into());
    }
    let genes = l.genes.into_iter().map(gene).collect::<Result<Vec<_>, _>>()?;
    Ok(LifeHistory {
        sex_ratio_male: l.sex_ratio_male,
        twins: l.twins,
        stages: LifeStages {
            child: l.stages.child,
            adolescent: l.stages.adolescent,
            adult: l.stages.adult,
            elder: l.stages.elder,
        },
        pair_age: l.pair_age,
        female_fertility: year_table("fertility.female", &f.female)?,
        male_fertility: year_table("fertility.male", &f.male)?,
        mate_window: l.mating.window_ticks,
        mate_rest: u32::from(l.mating.rest_hours) * 60,
        conception: f.conception,
        conception_hunger: f.hungry.above,
        conception_hungry_factor: f.hungry.factor,
        conception_health: f.weak.below,
        conception_weak_factor: f.weak.factor,
        conception_sick_factor: f.sick_factor,
        lactation_infertile_days: months(f.lactation_infertile_months),
        gestation_days: p.gestation_days,
        gestation_spread: p.gestation_spread,
        pregnancy_felt_days: p.felt_day,
        pregnancy_noticed_days: p.noticed_day,
        pregnancy_visible_days: p.visible_day,
        pregnancy_needs: p.extra_needs,
        miscarriage_ppm: p.miscarriage_ppm_per_day,
        miscarriage_frailty: p.miscarriage_frailty,
        maternal_death: b.maternal_death,
        maternal_young_years: b.young.below.min(200) as u16,
        maternal_young_factor: b.young.factor,
        maternal_old_years: b.old.above.min(200) as u16,
        maternal_old_factor: b.old.factor,
        maternal_sick_factor: b.sick_factor,
        maternal_starving_factor: b.starving.factor,
        maternal_twins_factor: b.twins_factor,
        maternal_starving_hunger: b.starving.hunger,
        birth_energy: b.exhaustion.energy,
        birth_health: b.exhaustion.health,
        newborn_hunger: b.newborn.hunger,
        newborn_thirst: b.newborn.thirst,
        lactation_needs: n.extra_needs,
        lactation_stop_days: n.stop_days,
        milk_fails: n.milk_fails,
        extra_fails: n.extra_fails,
        nurse_hunger: n.relief.hunger,
        nurse_thirst: n.relief.thirst,
        milk: n.milk.iter().map(|(m, v)| (months(*m), *v)).collect(),
        solid_food_days: months(n.solid_food_months),
        feed_until_years: n.feed_until_years,
        size: g.size,
        female_needs: if g.female_needs.is_empty() {
            Vec::new()
        } else {
            year_table("growth.female_needs", &g.female_needs)?
        },
        step: g.step,
        carry_below_years: c.carry_below_years,
        carry_min_years: c.carry_min_years,
        carry_step: c.carry_step,
        cry_radius: c.cry_radius,
        distress: c.distress,
        carrier_first: c.carrier_first,
        genes,
    })
}

fn parse_json<'a, T: Deserialize<'a>>(file: &str, text: &'a str) -> Result<T, PackError> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| {
        err(file, format!("не читается как JSON нужного вида: {e} (строка {}, столбец {})", e.line(), e.column()))
    })
}

/// "MM-DD" → 0-based day of the year.
fn date(s: &str) -> Result<u16, String> {
    let bad = || format!("дата «{s}» должна быть в виде ММ-ДД, например \"06-25\"");
    let (m, d) = s.split_once('-').ok_or_else(bad)?;
    let (m, d) = (m.parse::<u8>().map_err(|_| bad())?, d.parse::<u8>().map_err(|_| bad())?);
    day_of_year(m, d).ok_or_else(|| format!("даты «{s}» нет в календаре (в году 365 дней, без 29 февраля)"))
}

fn range(b: Option<Bounds>) -> Range {
    match b {
        None => Range::ANY,
        Some((lo, hi)) => Range { min: lo.unwrap_or(i32::MIN), max: hi.unwrap_or(i32::MAX) },
    }
}

/// A curve by days of the year (`wrap`) or by days since `start` (a season).
fn curve(points: &[(String, u16)], start: Option<u16>) -> Result<Vec<CurvePoint>, String> {
    if points.is_empty() {
        return Err("у кривой нет ни одной точки".into());
    }
    let mut out = Vec::new();
    for (d, v) in points {
        let doy = date(d)?;
        if *v > 1000 {
            return Err(format!("значение {v} на {d} больше 1000 промилле"));
        }
        let day = match start {
            Some(s) => (doy + 365 - s) % 365,
            None => doy,
        };
        if out.last().is_some_and(|p: &CurvePoint| p.day >= day) {
            return Err(match start {
                Some(_) => format!("дата {d} должна идти позже предыдущей в пределах сезона"),
                None => format!("дата {d} должна идти позже предыдущей в пределах года"),
            });
        }
        out.push(CurvePoint { day, permille: *v });
    }
    Ok(out)
}

/// `earlier`: ids of the species before this one, in catalog order.
fn plant(p: PlantJson, earlier: &[String]) -> Result<PlantSpecies, String> {
    if p.id.is_empty() || !p.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err(format!("id «{}» должен состоять из маленьких латинских букв, цифр и _", p.id));
    }
    let growth = match p.growth {
        GrowthJson::None => Growth::None,
        GrowthJson::Fruiting { cap, season_start, ripe, rain_window_days, year_factor } => {
            let start = date(&season_start)?;
            if rain_window_days > 400 {
                return Err("окно дождей урожая не может быть длиннее 400 дней".into());
            }
            if year_factor.0 > year_factor.1 || year_factor.1 > 5000 {
                return Err("множитель урожая задаётся как [сухой год, дождливый год], не больше 5000".into());
            }
            Growth::Fruiting(Fruiting {
                cap,
                season_start: start,
                ripe: curve(&ripe, Some(start))?,
                rain_window: rain_window_days,
                dry_factor: year_factor.0,
                wet_factor: year_factor.1,
            })
        }
        GrowthJson::Vegetative { cap, cap_curve, growth, temp, drought, rain } => {
            if !(temp.0 <= temp.1 && temp.1 <= temp.2 && temp.2 <= temp.3) {
                return Err(
                    "температуры роста [мин, начало лучшего, конец лучшего, макс] должны идти по возрастанию".into()
                );
            }
            if drought > 1000 {
                return Err("потеря от засухи задаётся в промилле (0–1000)".into());
            }
            if rain.as_ref().is_some_and(|r| r.days == 0 || r.days > 60 || r.mm == 0) {
                return Err("дождь для роста (rain) считается за 1–60 дней (days) и больше 0 мм (mm)".into());
            }
            Growth::Vegetative(Vegetative {
                cap,
                cap_curve: curve(&cap_curve, None)?,
                growth,
                temp_min: temp.0,
                temp_opt_low: temp.1,
                temp_opt_high: temp.2,
                temp_max: temp.3,
                drought,
                rain: rain.map(|r| RainNeed { days: r.days, mm: r.mm }),
            })
        }
    };
    let food = match (p.food, &growth) {
        (None, Growth::None) => {
            FoodProps { hunger_relief: 0, thirst_relief: 0, units_per_eat: 1, gather: 0, toxicity: 0, dug: false }
        }
        (None, _) => return Err("у съедобного растения нужен раздел food".into()),
        (Some(f), _) => {
            if f.gather > 1000 {
                return Err("сбор (gather) задаётся в промилле (0–1000)".into());
            }
            if f.units_per_eat == 0 {
                return Err("за такт еды берётся хотя бы одна единица (units_per_eat)".into());
            }
            if f.hunger_relief > genesis_core::NEED_MAX || f.thirst_relief > genesis_core::NEED_MAX {
                return Err("утоление голода и жажды не может превышать 1 000 000".into());
            }
            FoodProps {
                hunger_relief: f.hunger_relief,
                thirst_relief: f.thirst_relief,
                units_per_eat: f.units_per_eat,
                gather: f.gather,
                toxicity: f.toxicity,
                dug: f.dug,
            }
        }
    };
    let pl = p.placement;
    let patch_of = match &pl.patch_of {
        None => None,
        Some(other) => match earlier.iter().position(|e| e == other) {
            Some(i) => Some(i as u16),
            None => {
                return Err(format!(
                    "пятна (patch_of) можно брать только у вида, который стоит в списке раньше; «{other}» — не такой"
                ));
            }
        },
    };
    if pl.patch_spacing == 0 || pl.patch_spacing > 256 {
        return Err("размер пятен (patch_spacing) должен быть от 1 до 256 клеток".into());
    }
    if pl.patch_threshold > 1000 || pl.density > 1000 {
        return Err("порог пятен и плотность задаются в промилле (0–1000)".into());
    }
    if pl.richness_total.is_some_and(|t| t == 0 || t > 255 * 128 * 128) {
        return Err("сумма богатства (richness_total) должна быть от 1 до 4 177 920 (255 × 128 × 128)".into());
    }
    if pl.richness_scale == Some(0) {
        return Err("доля богатства (richness_scale) задаётся в промилле и не может быть нулём".into());
    }
    // The ground knows the distance to water exactly up to the limit and
    // only «far» beyond it: a finite bound further out could not be kept.
    let far = |b: Option<i32>| b.is_some_and(|b| b > WATER_DIST_LIMIT);
    if pl.habitats.iter().any(|h| h.water_dist.is_some_and(|(lo, hi)| far(lo) || far(hi))) {
        return Err(format!(
            "расстояние до воды (water_dist) можно задавать не дальше {WATER_DIST_LIMIT} клеток: дальше оно известно \
             только как «далеко»; чтобы растение росло и вдали от воды, оставьте верхнюю границу открытой (null)"
        ));
    }
    let habitats = pl
        .habitats
        .into_iter()
        .map(|h| Habitat {
            water_dist: range(h.water_dist),
            height: range(h.height),
            slope: range(h.slope),
            forest: range(h.forest),
        })
        .collect();
    if p.shade > 200 {
        return Err("тень не может охлаждать больше чем на 20 °C".into());
    }
    Ok(PlantSpecies {
        id: p.id,
        name: p.name,
        growth,
        food,
        placement: Placement {
            patch_spacing: pl.patch_spacing,
            patch_threshold: pl.patch_threshold,
            density: pl.density,
            habitats,
            richness_total: pl.richness_total,
            richness_scale: pl.richness_scale.unwrap_or(RICHNESS_AS_PLACED),
            patch_of,
        },
        shade: p.shade,
    })
}

fn climate(c: ClimateJson) -> ClimatePreset {
    ClimatePreset {
        id: c.id,
        name: c.name,
        monthly_mean: c.monthly_mean,
        diurnal_swing: c.diurnal_swing,
        anomaly: c.anomaly,
        anomaly_days: c.anomaly_days,
        rain_chance: c.rain_chance,
        wet_spell: c.wet_spell,
        wet_spell_days: c.wet_spell_days,
        rain_mm_min: c.rain_mm.0,
        rain_mm_max: c.rain_mm.1,
        storm_chance: c.storm_chance,
        cloud_chance: c.cloud_chance,
        fog_chance: c.fog_chance,
        heat_wave_anomaly: c.heat_wave.anomaly,
        heat_wave_mean: c.heat_wave.mean,
        freezes: c.freezes,
        evap_base: c.evaporation.base,
        evap_per_deci: c.evaporation.per_deci,
        balance_days: c.water_table.balance_days,
        mm_per_dm: c.water_table.mm_per_dm,
        max_drop: c.water_table.max_drop,
    }
}

fn disease(d: DiseaseJson, plants: &[PlantSpecies]) -> Result<Disease, String> {
    if d.id.is_empty() || !d.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return Err(format!("id «{}» должен состоять из маленьких латинских букв, цифр и _", d.id));
    }
    if d.name.trim().is_empty() {
        return Err("у болезни должно быть название (name)".into());
    }
    let mut food = Vec::new();
    for f in d.transmission.food {
        let Some(i) = plants.iter().position(|p| p.id == f.species) else {
            return Err(format!("в food указан вид «{}», а в plants.json его нет", f.species));
        };
        if plants[i].growth == Growth::None {
            return Err(format!("в food указан вид «{}», который не даёт еды", f.species));
        }
        food.push(FoodSource { species: i as u16, permille: f.permille });
    }
    let s = d.symptoms;
    Ok(Disease {
        id: d.id,
        name: d.name,
        kind: match d.kind {
            DiseaseKindJson::Infection => DiseaseKind::Infection,
            DiseaseKindJson::Poisoning => DiseaseKind::Poisoning,
            DiseaseKindJson::WoundInfection => DiseaseKind::WoundInfection,
        },
        contact_ppm: d.transmission.contact_ppm,
        water_ppm: d.transmission.water_ppm,
        food,
        wound_permille: d.transmission.wound_permille,
        season: d.season,
        introduction_ppm: d.introduction_ppm,
        incubation_hours: d.incubation_hours,
        infectious_before_hours: d.infectious_before_hours,
        sick_days: d.sick_days,
        immunity_days: d.immunity_days,
        severity: d.severity,
        frailty: d.frailty,
        dose: d.dose,
        symptoms: Symptoms {
            energy: s.energy,
            hunger: s.hunger,
            thirst: s.thirst,
            health_loss: s.health_loss,
            stumble: s.stumble,
            sight: s.sight,
            fever: s.fever,
            nausea: s.nausea,
        },
    })
}

/// Parses and checks a pack. `read` gives the text of a table file by the
/// name `pack.json` lists.
pub fn parse(pack_json: &str, read: impl Fn(&str) -> Option<String>) -> Result<Catalog, PackError> {
    let pack: PackJson = parse_json("pack.json", pack_json)?;
    if pack.format != PACK_FORMAT {
        return Err(err("pack.json", format!("формат «{}» не поддерживается, нужен «{PACK_FORMAT}»", pack.format)));
    }
    if pack.id.is_empty() || pack.name.trim().is_empty() {
        return Err(err("pack.json", "у набора должны быть id и название"));
    }
    let load = |name: &str| read(name).ok_or_else(|| err(name, "файл не найден"));

    let plants_file = pack.tables.plants;
    let text = load(&plants_file)?;
    let plants: PlantsJson = parse_json(&plants_file, &text)?;
    let mut species: Vec<PlantSpecies> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for p in plants.plants {
        let id = p.id.clone();
        species.push(plant(p, &ids).map_err(|m| err(&plants_file, format!("вид {id}: {m}")))?);
        ids.push(id);
    }

    let climates_file = pack.tables.climates;
    let text = load(&climates_file)?;
    let climates: ClimatesJson = parse_json(&climates_file, &text)?;
    let climates: Vec<ClimatePreset> = climates.climates.into_iter().map(climate).collect();

    let mut diseases = Vec::new();
    let diseases_file = pack.tables.diseases.unwrap_or_default();
    if !diseases_file.is_empty() {
        let text = load(&diseases_file)?;
        let list: DiseasesJson = parse_json(&diseases_file, &text)?;
        for d in list.diseases {
            let id = d.id.clone();
            diseases.push(disease(d, &species).map_err(|m| err(&diseases_file, format!("болезнь {id}: {m}")))?);
        }
    }

    let life_file = pack.tables.life;
    let text = load(&life_file)?;
    let life_json: LifeJson = parse_json(&life_file, &text)?;
    let life = life(life_json).map_err(|m| err(&life_file, m))?;

    let (substances, stocks) = match pack.tables.substances.filter(|f| !f.is_empty()) {
        Some(file) => {
            let t = substances::parse(&file, &load(&file)?)?;
            (t.substances, t.stocks)
        }
        None => (Vec::new(), Vec::new()),
    };

    let catalog = Catalog {
        packs: vec![PackRef { id: pack.id, version: pack.version }],
        plants: species,
        climates,
        diseases,
        life,
        substances,
        stocks,
    };
    // The core's own checks (unique ids, ranges it divides by), each
    // reported in the file of its table.
    catalog.validate_plants().map_err(|m| err(&plants_file, m))?;
    catalog.validate_climates().map_err(|m| err(&climates_file, m))?;
    catalog.validate_diseases().map_err(|m| err(&diseases_file, m))?;
    catalog.life.validate().map_err(|m| err(&life_file, m))?;
    Ok(catalog)
}

/// The built-in pack, parsed, or why it is broken.
pub fn try_base() -> Result<Catalog, PackError> {
    parse(BASE_PACK, |name| match name {
        "plants.json" => Some(BASE_PLANTS.to_string()),
        "climates.json" => Some(BASE_CLIMATES.to_string()),
        "diseases.json" => Some(BASE_DISEASES.to_string()),
        "life.json" => Some(BASE_LIFE.to_string()),
        "substances.json" => Some(BASE_SUBSTANCES.to_string()),
        _ => None,
    })
}

/// Id of the built-in content of the lower Omo Earth region.
pub const EARTH_LOWER_OMO_ID: &str = "genesis.earth.lower-omo";
const OMO_PACK: &str = include_str!("../../../packs/earth-lower-omo/pack.json");
const OMO_PLANTS: &str = include_str!("../../../packs/earth-lower-omo/plants.json");
const OMO_CLIMATES: &str = include_str!("../../../packs/earth-lower-omo/climates.json");
const OMO_DISEASES: &str = include_str!("../../../packs/earth-lower-omo/diseases.json");
/// The mammals of the lower Omo box: PHYLACINE 1.2.1 ranges and traits with
/// expected densities (`packs/earth-lower-omo/fauna.json`, made by
/// `tools/earth/fauna_lower_omo.py`).
pub const OMO_FAUNA: &str = include_str!("../../../packs/earth-lower-omo/fauna.json");
/// The animals of the lower Omo world with their traits and sources
/// (`packs/earth-lower-omo/animals.json`, made by
/// `tools/earth/animals_lower_omo.py`; read by [`fauna`]).
pub const OMO_ANIMALS: &str = include_str!("../../../packs/earth-lower-omo/animals.json");
/// Where each plant of the lower Omo grows, for the Earth pack builder.
pub const OMO_HABITATS: &str = include_str!("../../../packs/earth-lower-omo/habitats.json");

/// The content of a world on the lower Omo Earth pack: its real plants,
/// climate and diseases (`packs/earth-lower-omo`); the people's life
/// history is the base pack's.
pub fn try_earth_lower_omo() -> Result<Catalog, PackError> {
    parse(OMO_PACK, |name| match name {
        "plants.json" => Some(OMO_PLANTS.to_string()),
        "climates.json" => Some(OMO_CLIMATES.to_string()),
        "diseases.json" => Some(OMO_DISEASES.to_string()),
        "life.json" => Some(BASE_LIFE.to_string()),
        _ => None,
    })
}

/// The built-in content pack named `id`.
pub fn try_content(id: &str) -> Result<Catalog, PackError> {
    match id {
        BASE_ID => try_base(),
        EARTH_LOWER_OMO_ID => try_earth_lower_omo(),
        other => Err(err("pack.json", format!("no built-in content pack «{other}»"))),
    }
}

/// The substances table of the built-in pack. Checked by the tests.
pub fn base_substances() -> substances::SubstanceTable {
    substances::parse("substances.json", BASE_SUBSTANCES).expect("built-in substances table is broken")
}

/// The built-in pack. It is checked by the tests, so it always parses.
pub fn base() -> Catalog {
    static BASE: OnceLock<Catalog> = OnceLock::new();
    BASE.get_or_init(|| try_base().expect("встроенный набор данных genesis.base повреждён")).clone()
}

/// The first experiments' world (10 agents, 128 × 128, 1 April 06:00) with
/// the built-in pack and its default climate.
pub fn mvp(seed: u64) -> WorldConfig {
    WorldConfig::new(seed, base())
}

/// Lowercase hex of the catalog digest, as in the world passport.
pub fn digest_hex(catalog: &Catalog) -> String {
    catalog.digest().iter().map(|b| format!("{b:02x}")).collect()
}

/// Ids of the built-in climate presets, the default first.
pub fn climate_ids(catalog: &Catalog) -> Vec<&str> {
    catalog.climates.iter().map(|c| c.id.as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_base_pack_parses() {
        let c = try_base().unwrap();
        assert_eq!(c.packs, vec![PackRef { id: BASE_ID.into(), version: 5 }]);
        let plants = [
            "grass",
            "berry_bush",
            "fruit_tree",
            "nut_tree",
            "roots",
            "greens",
            "tree",
            "toxic_berries",
            "mushroom",
            "toadstool",
        ];
        for id in plants {
            assert!(c.plant_index(id).is_some(), "{id}");
        }
        // Grass takes every land cell left: it must come last.
        assert_eq!(c.plants.last().unwrap().id, "grass");
        // Look-alikes grow in the patches of what they look like.
        let index = |id: &str| c.plant_index(id).unwrap();
        assert_eq!(c.plant(index("toxic_berries")).unwrap().placement.patch_of, Some(index("berry_bush")));
        assert_eq!(c.plant(index("toadstool")).unwrap().placement.patch_of, Some(index("mushroom")));
        let Growth::Vegetative(m) = &c.plant(index("mushroom")).unwrap().growth else { panic!() };
        assert_eq!(m.rain, Some(RainNeed { days: 7, mm: 6 }));
        let ids: Vec<&str> = c.diseases.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, ["cold", "fever", "gut_infection", "poisoning", "wound_infection"]);
        let poisoning = c.disease(c.disease_index("poisoning").unwrap()).unwrap();
        assert_eq!(poisoning.kind, DiseaseKind::Poisoning);
        let toxic: Vec<u16> = poisoning.food.iter().map(|f| f.species).collect();
        assert_eq!(toxic, [index("toxic_berries"), index("toadstool")]);
        assert_eq!(c.disease(c.disease_index("cold").unwrap()).unwrap().name, "простуда");
        // Nobody is told which plants are toxic: nothing on the plant says so.
        assert!(c.plants.iter().all(|p| p.food.toxicity == 0));
        assert_eq!(climate_ids(&c), ["warm_dry_summer", "temperate", "harsh"]);
        let warm = c.climate("warm_dry_summer").unwrap();
        assert_eq!(warm.monthly_mean, [70, 80, 110, 140, 180, 230, 260, 260, 220, 170, 120, 80]);
        assert_eq!(warm.rain_chance, [350, 320, 280, 230, 150, 60, 20, 30, 100, 220, 320, 360]);
        assert_eq!(mvp(1).climate, "warm_dry_summer");
        assert!(mvp(1).validate().is_ok());
        // Nuts: the season runs over the new year, by days since 1 August.
        let Growth::Fruiting(nuts) = &c.plant(c.plant_index("nut_tree").unwrap()).unwrap().growth else { panic!() };
        assert_eq!(nuts.season_start, 212);
        assert!(nuts.ripe.windows(2).all(|w| w[0].day < w[1].day));
        // Every food plant has a richness total, so seeds differ in where it
        // grows, not in how much of it there is.
        assert!(c.plants.iter().filter(|p| p.growth != Growth::None).all(|p| p.placement.richness_total.is_some()));
        assert_eq!(digest_hex(&c).len(), 64);
        assert_eq!(c.digest(), base().digest());
    }

    fn with_plants(plants: &str) -> Result<Catalog, PackError> {
        let plants = plants.to_string();
        parse(BASE_PACK, move |name| match name {
            "plants.json" => Some(plants.clone()),
            "climates.json" => Some(BASE_CLIMATES.to_string()),
            "diseases.json" => Some(r#"{"diseases": []}"#.to_string()),
            "life.json" => Some(BASE_LIFE.to_string()),
            "substances.json" => Some(BASE_SUBSTANCES.to_string()),
            _ => None,
        })
    }

    fn with_diseases(diseases: &str) -> Result<Catalog, PackError> {
        let diseases = diseases.to_string();
        parse(BASE_PACK, move |name| match name {
            "plants.json" => Some(BASE_PLANTS.to_string()),
            "climates.json" => Some(BASE_CLIMATES.to_string()),
            "diseases.json" => Some(diseases.clone()),
            "life.json" => Some(BASE_LIFE.to_string()),
            "substances.json" => Some(BASE_SUBSTANCES.to_string()),
            _ => None,
        })
    }

    #[test]
    fn disease_mistakes_are_explained_in_russian() {
        let one = |body: &str| {
            format!(
                r#"{{"diseases": [{{"id": "x", "name": "икс", "incubation_hours": [1, 2], "severity": [100, 200],
                "sick_days": [1, 2], {body}}}]}}"#
            )
        };
        let ok = one(r#""kind": "infection", "transmission": {"contact_ppm": 10}"#);
        assert!(with_diseases(&ok).is_ok(), "{:?}", with_diseases(&ok));
        let e = with_diseases(&one(
            r#""kind": "poisoning", "transmission": {"food": [{"species": "pine", "permille": 5}]}"#,
        ))
        .unwrap_err();
        assert_eq!(e.file, "diseases.json");
        assert_eq!(e.message, "болезнь x: в food указан вид «pine», а в plants.json его нет");
        let e = with_diseases(&one(
            r#""kind": "poisoning", "transmission": {"food": [{"species": "tree", "permille": 5}]}"#,
        ))
        .unwrap_err();
        assert!(e.message.contains("не даёт еды"), "{e}");
        let e = with_diseases(&one(r#""kind": "poisoning", "transmission": {"contact_ppm": 5}"#)).unwrap_err();
        assert!(e.message.contains("отравление не передаётся"), "{e}");
        let e = with_diseases(&one(r#""kind": "infection""#)).unwrap_err();
        assert!(e.message.contains("хотя бы один путь заражения"), "{e}");
        let e = with_diseases(&one(r#""kind": "wound_infection", "transmission": {"contact_ppm": 5}"#)).unwrap_err();
        assert!(e.message.contains("шанс от раны"), "{e}");
        let e = with_diseases(&one(
            r#""kind": "wound_infection", "transmission": {"contact_ppm": 5, "wound_permille": 300}"#,
        ))
        .unwrap_err();
        assert_eq!(e.message, "болезнь x: воспаление раны передаётся только через рану (wound)");
        let e = with_diseases(&one(r#""kind": "virus", "transmission": {"contact_ppm": 5}"#)).unwrap_err();
        assert!(e.message.starts_with("не читается как JSON"), "{e}");
        let bad = ok.replace(r#""severity": [100, 200]"#, r#""severity": [300, 200]"#);
        let e = with_diseases(&bad).unwrap_err();
        assert_eq!(e.message, "болезнь x: в диапазоне [от, до] первое число не может быть больше второго");
        let twice = format!(
            r#"{{"diseases": [{0}, {0}]}}"#,
            r#"{"id": "x", "name": "икс", "kind": "infection", "transmission": {"contact_ppm": 10},
               "incubation_hours": [1, 2], "severity": [100, 200], "sick_days": [1, 2]}"#
        );
        assert_eq!(with_diseases(&twice).unwrap_err().message, "болезнь x: id повторяется");
        let e = parse(BASE_PACK, |name| match name {
            "plants.json" => Some(BASE_PLANTS.to_string()),
            "climates.json" => Some(BASE_CLIMATES.to_string()),
            "life.json" => Some(BASE_LIFE.to_string()),
            "substances.json" => Some(BASE_SUBSTANCES.to_string()),
            _ => None,
        })
        .unwrap_err();
        assert_eq!(e.to_string(), "набор данных, файл diseases.json: файл не найден");
        // A look-alike must name an earlier species.
        let e = with_plants(&BASE_PLANTS.replace(r#""patch_of": "mushroom""#, r#""patch_of": "grass""#)).unwrap_err();
        assert!(e.message.starts_with("вид toadstool: пятна (patch_of)"), "{e}");
    }

    #[test]
    fn numbers_of_the_ground_without_an_edge_are_read_and_checked() {
        let c = try_base().unwrap();
        let of = |id: &str| c.plant(c.plant_index(id).unwrap()).unwrap().placement.clone();
        // Fitted by `genesis bench --calibrate-terrain`; 1000 (as placed)
        // where the pack names no scale.
        assert_eq!(of("grass").richness_scale, 1239);
        assert_eq!(of("mushroom").richness_scale, 753);
        assert_eq!(of("tree").richness_scale, RICHNESS_AS_PLACED);
        // Every plant with a target has a fitted scale.
        assert!(c.plants.iter().all(|p| p.placement.richness_total.is_none() || BASE_PLANTS.contains(&p.id)));
        assert_eq!(BASE_PLANTS.matches("richness_scale").count(), BASE_PLANTS.matches("richness_total").count());

        let e = with_plants(&BASE_PLANTS.replace(r#""richness_scale": 1239"#, r#""richness_scale": 0"#)).unwrap_err();
        assert_eq!(e.file, "plants.json");
        assert!(e.message.starts_with("вид grass: доля богатства (richness_scale)"), "{e}");

        // The distance to water is known exactly up to 16 patches only: a
        // finite bound further out is refused, an open one is «far».
        assert!(with_plants(&BASE_PLANTS.replace(r#""water_dist": [1, 12]"#, r#""water_dist": [1, 16]"#)).is_ok());
        let e = with_plants(&BASE_PLANTS.replace(r#""water_dist": [1, 12]"#, r#""water_dist": [1, 17]"#)).unwrap_err();
        assert_eq!(e.file, "plants.json");
        assert!(e.message.starts_with("вид greens: расстояние до воды (water_dist)"), "{e}");
        assert!(e.to_string().contains("plants.json"), "{e}");
        let e =
            with_plants(&BASE_PLANTS.replace(r#""water_dist": [2, null]"#, r#""water_dist": [17, null]"#)).unwrap_err();
        assert!(e.message.starts_with("вид fruit_tree: расстояние до воды (water_dist)"), "{e}");

        // The core checks the same on a catalog that did not come from a pack.
        let mut broken = c.clone();
        broken.plants[0].placement.richness_scale = 0;
        assert!(broken.validate().unwrap_err().contains("доля богатства"));
        let mut broken = c.clone();
        let habitat = broken.plants.iter_mut().flat_map(|p| p.placement.habitats.iter_mut()).next().unwrap();
        habitat.water_dist = Range { min: 1, max: WATER_DIST_LIMIT + 1 };
        assert!(broken.validate().unwrap_err().contains("расстояние до воды"));
    }

    #[test]
    fn mistakes_are_explained_in_russian() {
        let e = with_plants("{ not json").unwrap_err();
        assert_eq!(e.file, "plants.json");
        assert!(e.message.starts_with("не читается как JSON"), "{e}");

        let one = |growth: &str| {
            format!(
                r#"{{"plants": [{{"id": "x", "name": "икс", "growth": {growth}, "food": {{"hunger_relief": 1}},
                "placement": {{"patch_spacing": 4, "patch_threshold": 0}}}}]}}"#
            )
        };
        let fruit = |start: &str, ripe: &str| {
            one(&format!(
                r#"{{"kind": "fruiting", "cap": 5, "season_start": "{start}", "ripe": {ripe},
                "rain_window_days": 10, "year_factor": [500, 1500]}}"#
            ))
        };
        let e = with_plants(&fruit("13-01", r#"[["06-01", 0]]"#)).unwrap_err();
        assert!(e.to_string().contains("вид x: дата «13-01» нет") || e.message.contains("даты «13-01» нет"), "{e}");
        let e = with_plants(&fruit("06-01", r#"[["07-01", 0], ["06-15", 10]]"#)).unwrap_err();
        assert!(e.message.contains("позже предыдущей в пределах сезона"), "{e}");
        let e = with_plants(&fruit("06-01", r#"[["07-01", 2000]]"#)).unwrap_err();
        assert!(e.message.contains("больше 1000 промилле"), "{e}");
        assert!(with_plants(&fruit("08-01", r#"[["09-01", 0], ["01-15", 1000], ["03-01", 0]]"#)).is_ok());

        let e = with_plants(
            &one(r#"{"kind": "none"}"#)
                .replace(r#""patch_threshold": 0"#, r#""patch_threshold": 0, "richness_total": 0"#),
        )
        .unwrap_err();
        assert!(e.message.contains("сумма богатства"), "{e}");
        let e = with_plants(&one(r#"{"kind": "growing"}"#)).unwrap_err();
        assert!(e.message.starts_with("не читается"), "{e}");
        let twice = r#"{"plants": [
            {"id": "a", "name": "а", "growth": {"kind": "none"}, "placement": {"patch_spacing": 4, "patch_threshold": 0}},
            {"id": "a", "name": "а", "growth": {"kind": "none"}, "placement": {"patch_spacing": 4, "patch_threshold": 0}}
        ]}"#;
        let e = with_plants(twice).unwrap_err();
        assert_eq!((e.file.as_str(), e.message.as_str()), ("plants.json", "вид a: id повторяется"));
        // The core's climate checks name the climates file.
        let climates = BASE_CLIMATES.replacen("\"rain_mm\": [2, 14]", "\"rain_mm\": [14, 2]", 1);
        assert_ne!(climates, BASE_CLIMATES);
        let e = parse(BASE_PACK, move |name| match name {
            "plants.json" => Some(BASE_PLANTS.to_string()),
            "climates.json" => Some(climates.clone()),
            "diseases.json" => Some(BASE_DISEASES.to_string()),
            "life.json" => Some(BASE_LIFE.to_string()),
            "substances.json" => Some(BASE_SUBSTANCES.to_string()),
            _ => None,
        })
        .unwrap_err();
        assert_eq!(e.file, "climates.json", "{e}");
        assert!(e.message.contains("дождь задаётся в мм"), "{e}");
        let e = parse(BASE_PACK, |_| None).unwrap_err();
        assert_eq!(e.to_string(), "набор данных, файл plants.json: файл не найден");
    }

    fn with_life(life: &str) -> Result<Catalog, PackError> {
        let life = life.to_string();
        parse(BASE_PACK, move |name| match name {
            "plants.json" => Some(BASE_PLANTS.to_string()),
            "climates.json" => Some(BASE_CLIMATES.to_string()),
            "diseases.json" => Some(BASE_DISEASES.to_string()),
            "life.json" => Some(life.clone()),
            "substances.json" => Some(BASE_SUBSTANCES.to_string()),
            _ => None,
        })
    }

    #[test]
    fn the_life_history_parses_and_is_hashed() {
        let c = try_base().unwrap();
        let l = &c.life;
        assert_eq!((l.sex_ratio_male, l.twins, l.gestation_days, l.mate_window), (500, 12, 270, 10));
        assert_eq!(l.stages, LifeStages { child: 3, adolescent: 12, adult: 16, elder: 45 });
        // Tables by whole years: female fertility peaks 22–30 and is 0 from 45.
        assert_eq!(l.female_fertility.len(), TABLE_YEARS);
        assert_eq!((l.female_fertility[15], l.female_fertility[16], l.female_fertility[25]), (0, 300, 1000));
        assert_eq!((l.female_fertility[44], l.female_fertility[45], l.female_fertility[60]), (100, 0, 0));
        assert_eq!((l.male_fertility[30], l.male_fertility[90]), (1000, 200));
        assert_eq!(l.male_fertility[55], 850);
        assert_eq!((l.lactation_infertile_days, l.solid_food_days), (547, 182));
        assert_eq!(l.milk, [(0, 1000), (182, 1000), (730, 300), (1095, 0)]);
        assert_eq!(l.size.len(), 21);
        // A woman needs a fifth less food and water than a man from 17.
        assert_eq!(
            (l.female_needs[5], l.female_needs[10], l.female_needs[17], l.female_needs[40]),
            (1000, 1000, 800, 800)
        );
        let year = genesis_core::TICKS_PER_YEAR;
        let sex = (genesis_core::Sex::Female, genesis_core::Sex::Male);
        assert_eq!((l.sex_needs(sex.0, 30 * year), l.sex_needs(sex.1, 30 * year)), (800, 1000));
        let ids: Vec<&str> = l.genes.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "metabolism",
                "size",
                "sight",
                "immunity",
                "cold_tolerance",
                "fertility",
                "longevity",
                "curiosity",
                "sociability",
                "fearfulness"
            ]
        );
        assert!(GeneEffect::ALL.iter().all(|e| l.gene(*e).is_some()));
        // The life history is part of the catalog digest.
        let mut other = c.clone();
        other.life.twins += 1;
        assert_ne!(other.digest(), c.digest());
    }

    #[test]
    fn life_mistakes_are_explained_in_russian() {
        let e = with_life(&BASE_LIFE.replace("\"effect\": \"sight\"", "\"effect\": \"telepathy\"")).unwrap_err();
        assert_eq!(e.file, "life.json");
        assert!(e.message.starts_with("ген sight: действие «telepathy» неизвестно"), "{e}");
        let e = with_life(&BASE_LIFE.replace("[[15, 0], [16, 300]", "[[16, 0], [15, 300]")).unwrap_err();
        assert!(e.message.contains("таблица fertility.female: возрасты должны расти"), "{e}");
        let e = with_life(&BASE_LIFE.replace("\"adult\": 16", "\"adult\": 50")).unwrap_err();
        assert!(e.message.starts_with("жизненный цикл: возрасты стадий должны расти"), "{e}");
        let e = with_life(&BASE_LIFE.replace("\"twins\": 12", "\"twins\": 1200")).unwrap_err();
        assert!(e.message.contains("доли задаются в промилле"), "{e}");
        let e = with_life(&BASE_LIFE.replace("\"twins\": 12", "\"twinz\": 12")).unwrap_err();
        assert!(e.message.starts_with("не читается как JSON"), "{e}");
        let e = with_life(&BASE_LIFE.replace("\"milk_fails\": [600000, 900000]", "\"milk_fails\": [900000, 600000]"))
            .unwrap_err();
        assert!(e.message.contains("молоко пропадает от голода и жажды: сначала меньший порог"), "{e}");
        let e = with_life(&BASE_LIFE.replace("\"extra_fails\": [400000, 800000]", "\"extra_fails\": [800000, 400000]"))
            .unwrap_err();
        assert!(e.message.contains("прибавки беременности и кормления убывают с голодом"), "{e}");
        let e = with_life(&BASE_LIFE.replace("\"id\": \"size\"", "\"id\": \"metabolism\"")).unwrap_err();
        assert_eq!(e.message, "ген metabolism: id повторяется");
        let e = parse(BASE_PACK, |name| match name {
            "plants.json" => Some(BASE_PLANTS.to_string()),
            "climates.json" => Some(BASE_CLIMATES.to_string()),
            "diseases.json" => Some(BASE_DISEASES.to_string()),
            _ => None,
        })
        .unwrap_err();
        assert_eq!(e.to_string(), "набор данных, файл life.json: файл не найден");
    }
}

#[cfg(test)]
mod earth_content_tests {
    #[test]
    fn the_lower_omo_content_parses() {
        let c = super::try_earth_lower_omo().unwrap();
        assert_eq!(c.climates[0].id, "lower_omo");
        assert!(c.plants.iter().any(|p| p.id == "hyphaene_doum"));
        assert_eq!(c.plants.len(), 21);
    }
}
