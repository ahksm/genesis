//! The catalog: the world's content as data (plant species, climate
//! presets, diseases, the life history and genes of people; later
//! animals, items, recipes).
//!
//! The core does not read files: a data pack (`packs/base/` for the
//! built-in one) is parsed and validated outside the core and arrives here
//! as integer-only structs inside [`crate::WorldConfig`]. Replay therefore
//! uses exactly the catalog the world was created with, and its digest is
//! part of the config digest and of the state hash.
//!
//! Ids are short stable strings (`"berry_bush"`); the core refers to
//! entries by their dense index in catalog order.

use crate::life::LifeHistory;
use serde::{Deserialize, Serialize};

/// Species index meaning "no plant here".
pub const NO_SPECIES: u16 = u16::MAX;

/// A data pack the catalog was built from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackRef {
    /// Stable id, e.g. `genesis.base`.
    pub id: String,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    pub packs: Vec<PackRef>,
    pub plants: Vec<PlantSpecies>,
    /// The first one is the default.
    pub climates: Vec<ClimatePreset>,
    pub diseases: Vec<Disease>,
    /// Life history and genes of the agents' species (`life.json`).
    pub life: LifeHistory,
    /// Substances with measured properties (`substances.json`).
    pub substances: Vec<crate::matter::Substance>,
    /// What loose matter untouched patches hold (`substances.json`, `stocks`).
    pub stocks: Vec<crate::matter::Stock>,
}

/// A point of a yearly curve: on `day`, the value is `permille` (0..=1000).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurvePoint {
    pub day: u16,
    pub permille: u16,
}

/// An inclusive integer range; a missing bound in a pack means "any".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub min: i32,
    pub max: i32,
}

impl Range {
    pub const ANY: Range = Range { min: i32::MIN, max: i32::MAX };

    pub fn contains(&self, v: i32) -> bool {
        (self.min..=self.max).contains(&v)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlantSpecies {
    pub id: String,
    /// Name for people, in Russian.
    pub name: String,
    pub growth: Growth,
    pub food: FoodProps,
    pub placement: Placement,
    /// How much cooler it feels under this plant in hot sun, deci-°C.
    pub shade: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Growth {
    /// Gives no food (trees).
    None,
    /// A crop per season: berries, fruit, nuts.
    Fruiting(Fruiting),
    /// A stock that regrows after eating: grass seeds, greens, roots.
    Vegetative(Vegetative),
}

/// Crop per cell and season = `cap` × richness / 255 × year factor; the
/// ripe share follows `ripe`; what was taken is subtracted until the next
/// season starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fruiting {
    /// Units per cell and season at richness 255 in a normal year.
    pub cap: u16,
    /// 0-based day of the year on which a season starts (what was taken is forgotten).
    pub season_start: u16,
    /// Ripe share by day of the season (days since `season_start`), ascending.
    pub ripe: Vec<CurvePoint>,
    /// Days before the season start whose rain sets the year's crop.
    pub rain_window: u16,
    /// Year factor in ‰ after a rainless window and after a window with
    /// twice the normal rain; a normal year is half-way between.
    pub dry_factor: u16,
    pub wet_factor: u16,
}

/// Stock = min(cap now, what was left + growth since). Growth per day
/// depends on the day's mean temperature and on drought.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vegetative {
    /// Stock at richness 255 when the cap curve is at 1000 ‰.
    pub cap: u16,
    /// Cap through the year by 0-based day of the year; wraps around.
    pub cap_curve: Vec<CurvePoint>,
    /// Growth in thousandths of a unit per day at richness 255 in ideal weather.
    pub growth: u32,
    /// Daily mean temperatures, deci-°C: no growth below `temp_min` or
    /// above `temp_max`, full growth between the two optimum bounds.
    pub temp_min: i16,
    pub temp_opt_low: i16,
    pub temp_opt_high: i16,
    pub temp_max: i16,
    /// Share of growth lost at the deepest water-table drop, ‰.
    pub drought: u16,
    /// The stock needs recent rain (mushrooms): `None` grows without.
    pub rain: Option<RainNeed>,
}

/// A stock that comes up after rain: the cap of a day is scaled by the
/// rain of that day and the `days - 1` days before it, in full from `mm`
/// millimetres on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RainNeed {
    pub days: u16,
    pub mm: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodProps {
    /// Hunger removed per unit eaten (scale [`crate::NEED_MAX`]).
    pub hunger_relief: u32,
    /// Thirst removed per unit eaten.
    pub thirst_relief: u32,
    /// Units taken by one tick of `Eat`.
    pub units_per_eat: u16,
    /// Chance in ‰ that one tick of `Eat` gets anything (digging by hand).
    pub gather: u16,
    /// Not used by the rules: diseases name the plants that cause them
    /// ([`Disease::food`]). Kept so that packs written for part 1 still parse.
    pub toxicity: u16,
    /// Dug out of the ground: `gather` is the rate with a digging stick;
    /// without one it is scaled by `food.dig_bare_permille` (section 8.5
    /// of the material-culture design).
    pub dug: bool,
}

/// Where a species grows. Generation is a pure function of the config.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    /// Patch noise: lattice spacing in cells.
    pub patch_spacing: u16,
    /// Patch noise (0..=1000) at and above which the species grows.
    pub patch_threshold: u16,
    /// Share of suitable cells that get the plant, ‰.
    pub density: u16,
    /// Any one must match; none means everywhere on land.
    pub habitats: Vec<Habitat>,
    /// Sum of the richness of all the species' cells on a 128 × 128 map
    /// (in proportion to the area on other sizes): the richness placed is
    /// scaled to it, so that every seed gets about as much of the species.
    /// `None`: as placed.
    ///
    /// On ground without an edge there is no whole map to add up: this is
    /// the documented target per 16 384 patches, and [`Placement::richness_scale`]
    /// is the number that reaches it on average.
    pub richness_total: Option<u32>,
    /// Ground without an edge: the richness placed is multiplied by this, ‰
    /// (1000: as placed). Fitted by `genesis bench --calibrate-terrain` so
    /// that the mean sum per 16 384 patches is `richness_total`.
    ///
    /// Not serialized yet: the bounded map does not read it, and a new
    /// field would change the catalog digest and with it every state hash.
    /// It becomes an ordinary field when the world moves to chunks (see the
    /// check below).
    #[serde(default = "richness_as_placed")]
    pub richness_scale: u16,
    /// Index of an earlier species whose patch noise this one uses, so
    /// that it grows in and around the same patches (look-alikes).
    pub patch_of: Option<u16>,
}

/// [`Placement::richness_scale`] that leaves the richness as placed.
pub const RICHNESS_AS_PLACED: u16 = 1000;

fn richness_as_placed() -> u16 {
    RICHNESS_AS_PLACED
}

/// Map area to which [`Placement::richness_total`] refers, cells.
pub const RICHNESS_AREA: u64 = 128 * 128;

/// A habitat may ask for water at most this many patches away: the ground
/// without an edge knows the distance exactly up to here and only «far»
/// beyond (`terrain::WATER_DIST_CAP`).
pub const WATER_DIST_LIMIT: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Habitat {
    /// Steps to the nearest water at the wettest level.
    pub water_dist: Range,
    /// Height above the wettest water level, dm.
    pub height: Range,
    /// Largest height difference to a neighbour cell, dm.
    pub slope: Range,
    /// Forest noise, 0..=1000.
    pub forest: Range,
}

/// A climate: monthly means, daily swing, rain, and how water evaporates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClimatePreset {
    pub id: String,
    /// Name for people, in Russian.
    pub name: String,
    /// Mean temperature in the middle of each month, deci-°C, January first.
    pub monthly_mean: [i16; 12],
    /// Daily swing around the mean, ± deci-°C, on a clear day.
    pub diurnal_swing: i16,
    /// Slow temperature anomaly: amplitude ± deci-°C and correlation in days.
    pub anomaly: i16,
    pub anomaly_days: u16,
    /// Chance of rain on a day, ‰, by month.
    pub rain_chance: [u16; 12],
    /// Slow "wet spell" term added to the rain chance: ± ‰ and days.
    pub wet_spell: u16,
    pub wet_spell_days: u16,
    /// Rain of a rainy day, mm, inclusive range.
    pub rain_mm_min: u16,
    pub rain_mm_max: u16,
    /// Share of warm rainy days that are thunderstorms, ‰.
    pub storm_chance: u16,
    /// Share of dry days that are cloudy, ‰.
    pub cloud_chance: u16,
    /// Share of dry cool days with fog, ‰.
    pub fog_chance: u16,
    /// A dry day is «жара» when its anomaly reaches this and its mean
    /// reaches `heat_wave_mean`, deci-°C.
    pub heat_wave_anomaly: i16,
    pub heat_wave_mean: i16,
    /// Whether shallow water freezes and snow lies in frost.
    pub freezes: bool,
    /// Evaporation per day: `evap_per_deci` hundredths of a mm for each
    /// deci-°C of daily mean above `evap_base`.
    pub evap_base: i16,
    pub evap_per_deci: u16,
    /// Days of the rolling water balance.
    pub balance_days: u16,
    /// Net loss in mm that lowers the water table by one decimetre.
    pub mm_per_dm: u16,
    /// Deepest water-table drop, dm.
    pub max_drop: u16,
}

/// What kind of illness a disease is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiseaseKind {
    /// Caught from others or from the surroundings; immunity may follow.
    Infection,
    /// From something eaten; never contagious.
    Poisoning,
    /// An open injury that went bad; it lasts until the wound heals.
    WoundInfection,
}

/// A plant that causes a disease when eaten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodSource {
    /// Plant species index.
    pub species: u16,
    /// Chance per unit eaten, ‰.
    pub permille: u16,
}

/// Symptoms at full severity (1000); a case of severity `s` has `s / 1000`
/// of each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symptoms {
    /// Extra energy spent while awake, ‰ of the normal awake use.
    pub energy: u16,
    /// Hunger and thirst growth, ‰ of normal (1000: unchanged, 3000: three times).
    pub hunger: u16,
    pub thirst: u16,
    /// Health lost per tick.
    pub health_loss: u32,
    /// Chance that a step fails, ‰.
    pub stumble: u16,
    /// Sight shorter by this many cells.
    pub sight: u8,
    /// Core temperature raised by this much, milli-°C (body heat rules see it).
    pub fever: u16,
    /// Nausea the agent feels, ‰ (a sick stomach: what taste aversion learns from).
    pub nausea: u16,
}

/// A disease. Times are hours or days as named; chances per tick are in
/// millionths (ppm), so that they can be small enough for a minute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disease {
    pub id: String,
    /// Name for people, in Russian.
    pub name: String,
    pub kind: DiseaseKind,
    /// Chance per tick, ppm, that a susceptible agent within one cell
    /// (Chebyshev) of an infectious one catches it; 0: not contagious.
    /// Scaled by [`Disease::season`] and by who is asleep (`health::CONTACT_FACTOR`).
    pub contact_ppm: u32,
    /// Chance per tick of drinking from stagnant water, ppm.
    pub water_ppm: u32,
    /// Plants that cause it when eaten.
    pub food: Vec<FoodSource>,
    /// Chance per day, ‰, while an injury is open and the agent did not rest that day.
    pub wound_permille: u16,
    /// Factor of contact and introduction by month, ‰ (1000 normal), January first.
    pub season: [u16; 12],
    /// Chance per day, ppm, that one awake agent catches it from the
    /// surroundings (a first case), scaled by the season.
    pub introduction_ppm: u32,
    /// Hours from infection to the first symptoms, inclusive range.
    pub incubation_hours: (u16, u16),
    /// Hours before the first symptoms from which the agent is infectious.
    pub infectious_before_hours: u16,
    /// Days of illness, inclusive range (a wound infection lasts until the wound heals).
    pub sick_days: (u16, u16),
    /// Days of immunity after recovery, inclusive range; (0, 0) none.
    pub immunity_days: (u16, u16),
    /// Base severity at onset, ‰, inclusive range.
    pub severity: (u16, u16),
    /// How much a frail body worsens a case: at frailty 1000, this share
    /// (‰) of the gap between the base severity and 1000 is added.
    pub frailty: u16,
    /// Severity added by each further exposure while infected (more of a
    /// poisonous food eaten), ‰.
    pub dose: u16,
    pub symptoms: Symptoms,
}

impl Disease {
    pub fn contagious(&self) -> bool {
        self.contact_ppm > 0
    }
}

impl Catalog {
    /// BLAKE3 of the canonical binary form.
    pub fn digest(&self) -> [u8; 32] {
        let bytes = postcard::to_allocvec(self).expect("catalog serializes");
        blake3::derive_key("genesis.catalog.v1", &bytes)
    }

    pub fn climate(&self, id: &str) -> Option<&ClimatePreset> {
        self.climates.iter().find(|c| c.id == id)
    }

    /// Dense index of a plant species.
    pub fn plant_index(&self, id: &str) -> Option<u16> {
        self.plants.iter().position(|p| p.id == id).map(|i| i as u16)
    }

    pub fn plant(&self, index: u16) -> Option<&PlantSpecies> {
        self.plants.get(usize::from(index))
    }

    /// Dense index of a disease.
    pub fn disease_index(&self, id: &str) -> Option<u16> {
        self.diseases.iter().position(|d| d.id == id).map(|i| i as u16)
    }

    pub fn disease(&self, index: u16) -> Option<&Disease> {
        self.diseases.get(usize::from(index))
    }

    /// Checks what the core relies on: no division by zero, ascending
    /// curves, unique ids. Packs get friendlier checks when parsed.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_plants()?;
        self.validate_climates()?;
        self.validate_diseases()?;
        self.life.validate()
    }

    /// The plant species part of [`Catalog::validate`].
    pub fn validate_plants(&self) -> Result<(), String> {
        if self.plants.len() >= usize::from(NO_SPECIES) {
            return Err("слишком много видов растений".into());
        }
        for (i, p) in self.plants.iter().enumerate() {
            let at = |m: &str| format!("вид {}: {m}", p.id);
            if self.plants[..i].iter().any(|q| q.id == p.id) {
                return Err(at("id повторяется"));
            }
            if p.placement.patch_spacing == 0 || p.placement.patch_spacing > 256 {
                return Err(at("размер пятен должен быть от 1 до 256 клеток"));
            }
            if p.placement.patch_threshold > 1000 || p.placement.density > 1000 {
                return Err(at("порог и плотность задаются в промилле (0–1000)"));
            }
            if p.placement.richness_total.is_some_and(|t| t == 0 || u64::from(t) > 255 * RICHNESS_AREA) {
                return Err(at("сумма богатства должна быть от 1 до 255 × 128 × 128"));
            }
            if p.placement.richness_scale == 0 {
                return Err(at("доля богатства задаётся в промилле и не может быть нулём"));
            }
            let far = |b: i32| b != i32::MIN && b != i32::MAX && b > WATER_DIST_LIMIT;
            if p.placement.habitats.iter().any(|h| far(h.water_dist.min) || far(h.water_dist.max)) {
                return Err(at(
                    "расстояние до воды задаётся не дальше 16 клеток, дальше оно известно только как «далеко»",
                ));
            }
            if p.placement.patch_of.is_some_and(|o| usize::from(o) >= i) {
                return Err(at("пятна можно брать только у вида, который стоит в каталоге раньше"));
            }
            if p.food.gather > 1000 || p.food.units_per_eat == 0 {
                return Err(at("сбор задаётся в промилле, за такт берётся хотя бы одна единица"));
            }
            match &p.growth {
                Growth::None => {}
                Growth::Fruiting(f) => {
                    check_curve(&f.ripe, 365).map_err(&at)?;
                    if f.season_start >= 365 {
                        return Err(at("начало сезона должно быть днём года 0–364"));
                    }
                }
                Growth::Vegetative(v) => {
                    check_curve(&v.cap_curve, 365).map_err(&at)?;
                    if !(v.temp_min <= v.temp_opt_low
                        && v.temp_opt_low <= v.temp_opt_high
                        && v.temp_opt_high <= v.temp_max)
                    {
                        return Err(at("температуры роста должны идти по возрастанию"));
                    }
                    if v.drought > 1000 {
                        return Err(at("потеря от засухи задаётся в промилле"));
                    }
                    if v.rain.is_some_and(|r| r.days == 0 || r.days > 60 || r.mm == 0) {
                        return Err(at("дождь для роста считается за 1–60 дней и больше 0 мм"));
                    }
                }
            }
        }
        Ok(())
    }

    /// The climate part of [`Catalog::validate`].
    pub fn validate_climates(&self) -> Result<(), String> {
        if self.climates.is_empty() {
            return Err("в каталоге нет ни одного климата".into());
        }
        for (i, c) in self.climates.iter().enumerate() {
            let at = |m: &str| format!("климат {}: {m}", c.id);
            if self.climates[..i].iter().any(|d| d.id == c.id) {
                return Err(at("id повторяется"));
            }
            if c.anomaly_days == 0 || c.wet_spell_days == 0 || c.balance_days == 0 || c.mm_per_dm == 0 {
                return Err(at("периоды и шкала воды должны быть больше нуля"));
            }
            if c.balance_days > 365 || c.max_drop > 250 {
                return Err(at("баланс воды считается не дольше года, уровень падает не больше 250 дм"));
            }
            if c.rain_mm_min > c.rain_mm_max || c.rain_mm_max > 500 {
                return Err(at("дождь задаётся в мм от меньшего к большему, не больше 500"));
            }
            let permille = [c.storm_chance, c.cloud_chance, c.fog_chance, c.wet_spell];
            if c.rain_chance.iter().chain(permille.iter()).any(|v| *v > 1000) {
                return Err(at("вероятности задаются в промилле (0–1000)"));
            }
            if c.monthly_mean.iter().any(|t| !(-600..=600).contains(t))
                || !(0..=300).contains(&c.diurnal_swing)
                || !(0..=300).contains(&c.anomaly)
            {
                return Err(at("температуры вне разумных пределов"));
            }
        }
        Ok(())
    }
}

impl Catalog {
    /// The disease part of [`Catalog::validate`].
    pub fn validate_diseases(&self) -> Result<(), String> {
        if self.diseases.len() >= usize::from(u16::MAX) {
            return Err("слишком много болезней".into());
        }
        for (i, d) in self.diseases.iter().enumerate() {
            let at = |m: &str| format!("болезнь {}: {m}", d.id);
            if self.diseases[..i].iter().any(|e| e.id == d.id) {
                return Err(at("id повторяется"));
            }
            let range = |r: (u16, u16)| r.0 <= r.1;
            if !range(d.incubation_hours) || !range(d.sick_days) || !range(d.immunity_days) || !range(d.severity) {
                return Err(at("в диапазоне [от, до] первое число не может быть больше второго"));
            }
            if d.incubation_hours.1 > 24 * 60 || d.sick_days.1 > 365 || d.immunity_days.1 > 20 * 365 {
                return Err(at("скрытый период — до 60 дней, болезнь — до года, иммунитет — до 20 лет"));
            }
            if d.infectious_before_hours > d.incubation_hours.0 {
                return Err(at(
                    "заразным до первых признаков агент может быть не дольше самого короткого скрытого периода",
                ));
            }
            if d.severity.1 > 1000 || d.frailty > 1000 || d.dose > 1000 || d.wound_permille > 1000 {
                return Err(at("тяжесть, слабость тела, доза и шанс от раны задаются в промилле (0–1000)"));
            }
            if d.contact_ppm > 1_000_000 || d.water_ppm > 1_000_000 || d.introduction_ppm > 1_000_000 {
                return Err(at("шансы за такт и за день задаются в миллионных (0–1 000 000)"));
            }
            if d.season.iter().any(|f| *f > 10_000) {
                return Err(at("множитель месяца — не больше 10 000 промилле"));
            }
            if d.food.iter().any(|f| usize::from(f.species) >= self.plants.len() || f.permille > 1000) {
                return Err(at("еда, от которой болеют, должна быть видом растения из каталога, шанс — в промилле"));
            }
            let s = &d.symptoms;
            if s.energy > 5000 || s.hunger > 5000 || s.thirst > 5000 || s.stumble > 1000 {
                return Err(at("силы, голод и жажда — не больше 5000 промилле, шанс оступиться — не больше 1000"));
            }
            if s.health_loss > 100_000 || s.sight > 16 || s.fever > 3000 {
                return Err(at("потеря здоровья — до 100 000 за такт, зрение — до 16 клеток, жар — до 3 °C"));
            }
            if s.nausea > 1000 {
                return Err(at("тошнота задаётся в промилле (0–1000)"));
            }
            let has = d.contact_ppm > 0 || d.water_ppm > 0 || !d.food.is_empty() || d.wound_permille > 0;
            if !has && d.introduction_ppm == 0 {
                return Err(at("болезни нужен хотя бы один путь заражения"));
            }
            match d.kind {
                DiseaseKind::Poisoning if d.contact_ppm > 0 || d.introduction_ppm > 0 => {
                    return Err(at("отравление не передаётся от других и не приходит из окружения"));
                }
                DiseaseKind::WoundInfection if d.wound_permille == 0 => {
                    return Err(at("воспалению раны нужен шанс от раны (wound)"));
                }
                // It lasts until the wound heals, so it needs a wound.
                DiseaseKind::WoundInfection
                    if d.contact_ppm > 0 || d.water_ppm > 0 || d.introduction_ppm > 0 || !d.food.is_empty() =>
                {
                    return Err(at("воспаление раны передаётся только через рану (wound)"));
                }
                DiseaseKind::Infection | DiseaseKind::Poisoning if d.sick_days.0 == 0 => {
                    return Err(at("болезнь длится хотя бы один день"));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn check_curve(points: &[CurvePoint], days: u16) -> Result<(), &'static str> {
    if points.is_empty() {
        return Err("кривая без точек");
    }
    if points.iter().any(|p| p.day >= days || p.permille > 1000) {
        return Err("точка кривой вне года или больше 1000 промилле");
    }
    if points.windows(2).any(|w| w[0].day >= w[1].day) {
        return Err("дни кривой должны идти по возрастанию");
    }
    Ok(())
}

/// Value of a curve on a day, linear between points. With `wrap`, the
/// curve is circular over 365 days; otherwise it holds its end values.
pub fn curve_at(points: &[CurvePoint], day: u16, wrap: bool) -> u16 {
    let Some(first) = points.first() else { return 0 };
    let last = points[points.len() - 1];
    let lerp = |a: CurvePoint, b: CurvePoint, len: i32, at: i32| -> u16 {
        if len <= 0 {
            return a.permille;
        }
        let (va, vb) = (i32::from(a.permille), i32::from(b.permille));
        (va + (vb - va) * at / len) as u16
    };
    if let Some(i) = points.iter().position(|p| p.day > day) {
        if i == 0 {
            return if wrap {
                let len = i32::from(first.day) + 365 - i32::from(last.day);
                let at = i32::from(day) + 365 - i32::from(last.day);
                lerp(last, *first, len, at)
            } else {
                first.permille
            };
        }
        let (a, b) = (points[i - 1], points[i]);
        return lerp(a, b, i32::from(b.day) - i32::from(a.day), i32::from(day) - i32::from(a.day));
    }
    if wrap {
        let len = i32::from(first.day) + 365 - i32::from(last.day);
        lerp(last, *first, len, i32::from(day) - i32::from(last.day))
    } else {
        last.permille
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(day: u16, permille: u16) -> CurvePoint {
        CurvePoint { day, permille }
    }

    #[test]
    fn curves_interpolate() {
        let c = [p(10, 0), p(20, 1000), p(30, 500)];
        assert_eq!(curve_at(&c, 0, false), 0);
        assert_eq!(curve_at(&c, 15, false), 500);
        assert_eq!(curve_at(&c, 20, false), 1000);
        assert_eq!(curve_at(&c, 25, false), 750);
        assert_eq!(curve_at(&c, 300, false), 500);
        // Circular: from 500 on day 30 to 0 on day 10 of the next year.
        assert_eq!(curve_at(&c, 30 + 69, true), 400);
        assert_eq!(curve_at(&c, 5, true), 8);
        assert_eq!(curve_at(&c, 10, true), 0);
    }
}
