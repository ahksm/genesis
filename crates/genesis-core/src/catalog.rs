//! The catalog: the world's content as data (plant species, climate
//! presets; later diseases, animals, items, recipes).
//!
//! The core does not read files: a data pack (`packs/base/` for the
//! built-in one) is parsed and validated outside the core and arrives here
//! as integer-only structs inside [`crate::WorldConfig`]. Replay therefore
//! uses exactly the catalog the world was created with, and its digest is
//! part of the config digest and of the state hash.
//!
//! Ids are short stable strings (`"berry_bush"`); the core refers to
//! entries by their dense index in catalog order.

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
    /// Reserved for poisonous look-alikes (part 2); 0 for now.
    pub toxicity: u16,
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
    pub richness_total: Option<u32>,
}

/// Map area to which [`Placement::richness_total`] refers, cells.
pub const RICHNESS_AREA: u64 = 128 * 128;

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

    /// Checks what the core relies on: no division by zero, ascending
    /// curves, unique ids. Packs get friendlier checks when parsed.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_plants()?;
        self.validate_climates()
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
