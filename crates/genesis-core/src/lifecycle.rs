//! Ageing: ages, life stages, senescence and death of old age
//! (`genesis.lifecycle`). Pregnancy and birth come with part 3.

use crate::event::{DeathCause, EventKind};
use crate::ids::EntityId;
use crate::params::{NEED_MAX, Physiology};
use crate::rng::{Subsystem, chance_ppm, stream};
use crate::systems::{Events, RuleSystem, WorldMut, kill};
use crate::time::{TICKS_PER_DAY, TICKS_PER_YEAR, Tick};
use crate::world::Life;
use serde::{Deserialize, Serialize};

/// Life stages by age. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LifeStage {
    /// Younger than 3 years.
    Infant,
    /// 3 to 11 years.
    Child,
    /// 12 to 15 years.
    Adolescent,
    /// 16 to 44 years.
    Adult,
    /// 45 years and older.
    Elder,
}

impl LifeStage {
    pub const ALL: [LifeStage; 5] =
        [LifeStage::Infant, LifeStage::Child, LifeStage::Adolescent, LifeStage::Adult, LifeStage::Elder];

    /// The stage of an age in ticks.
    pub fn of_age(age: u64) -> LifeStage {
        match age / TICKS_PER_YEAR {
            0..3 => LifeStage::Infant,
            3..12 => LifeStage::Child,
            12..16 => LifeStage::Adolescent,
            16..ELDER_YEARS => LifeStage::Adult,
            _ => LifeStage::Elder,
        }
    }
}

/// Age from which an agent is an elder and senescence begins, years.
pub const ELDER_YEARS: u64 = 45;

/// Chance of dying of old age per day, ppm, by age in whole years from 45
/// on (later ages use the last value). Gompertz-like: about 0.3 % a year
/// at 45, doubling every 6 years; without other deaths the median age at
/// death is about 74 years and nine in ten die by 85. (Doubling every 8
/// years from 0.6 % gave a median of 72 but one in ten dead before 55, so
/// that ten agents often gave a median below 65.)
pub const OLD_AGE_HAZARD_PPM: [u32; 66] = [
    8, 9, 10, 11, 13, 14, 16, 18, 20, 23, 25, 29, 32, 36, 40, 45, 51, 57, 64, 72, 81, 91, 102, 114, 128, 144, 161, 181,
    203, 228, 256, 287, 323, 362, 406, 456, 512, 575, 645, 724, 813, 912, 1024, 1149, 1290, 1448, 1625, 1825, 2048,
    2299, 2580, 2896, 3251, 3649, 4096, 4598, 5161, 5793, 6502, 7298, 8192, 9195, 10321, 11585, 13004, 14596,
];

/// Daily old-age hazard at an age in ticks, ppm (0 before 45).
pub fn old_age_hazard(age: u64) -> u32 {
    let years = age / TICKS_PER_YEAR;
    if years < ELDER_YEARS {
        return 0;
    }
    let i = ((years - ELDER_YEARS) as usize).min(OLD_AGE_HAZARD_PPM.len() - 1);
    OLD_AGE_HAZARD_PPM[i]
}

/// Whole years past 45 at an age in ticks.
fn years_past_elder(age: u64) -> u64 {
    (age / TICKS_PER_YEAR).saturating_sub(ELDER_YEARS)
}

/// Highest health an agent of this age can have: it falls slowly past 45.
pub fn max_health(age: u64, phys: &Physiology) -> u32 {
    let lost = years_past_elder(age).saturating_mul(u64::from(phys.senescence_health));
    NEED_MAX.saturating_sub(lost.min(u64::from(NEED_MAX / 2)) as u32)
}

/// Frailty of age, ‰: it grows past 45 (weaker immunity, worse illness).
pub fn age_frailty(age: u64, phys: &Physiology) -> u32 {
    (years_past_elder(age) * u64::from(phys.senescence_frailty)).min(750) as u32
}

/// Age of a new adult agent in ticks, drawn from the configured range of
/// years: founders and agents the operator adds.
pub fn draw_adult_age(phys: &Physiology, seed: u64, salt: u64, id: EntityId, tick: Tick) -> u64 {
    let mut rng = stream(seed, salt, Subsystem::Lifecycle, id.0, tick);
    let (lo, hi) = (u64::from(phys.founder_age.0), u64::from(phys.founder_age.1));
    let span = (hi + 1).saturating_sub(lo) * TICKS_PER_YEAR;
    lo * TICKS_PER_YEAR + u64::from(crate::rng::below(&mut rng, span.min(u64::from(u32::MAX)) as u32))
}

/// Minute of the day at which an agent's old-age hazard is drawn, so that
/// deaths of old age do not all fall on one minute.
fn hazard_minute(id: EntityId) -> u16 {
    (id.0.wrapping_mul(619) % TICKS_PER_DAY) as u16
}

/// Ageing: the elder age, the falling maximum health of the old and the
/// daily chance to die of old age.
pub struct Lifecycle;

impl RuleSystem for Lifecycle {
    fn id(&self) -> &'static str {
        "genesis.lifecycle"
    }
    fn version(&self) -> u32 {
        1
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        let t = w.state.tick;
        let c = w.env.config;
        let minute = w.env.calendar.minute_of_day(t);
        let elder = ELDER_YEARS * TICKS_PER_YEAR;
        let ids: Vec<(EntityId, Life)> = w.state.life.iter().map(|(id, l)| (id, l.clone())).collect();
        for (id, life) in ids {
            let age = life.age(t);
            if age < elder {
                continue;
            }
            if age == elder {
                ev.emit(Some(id), EventKind::BecameElder, None);
            }
            if let Some(body) = w.state.body.get_mut(id) {
                body.health = body.health.min(max_health(age, &c.physiology));
            }
            if minute == hazard_minute(id) {
                let mut rng = stream(c.seed, c.rng_salt, Subsystem::Lifecycle, id.0, t);
                if chance_ppm(&mut rng, old_age_hazard(age)) {
                    kill(w, id, DeathCause::OldAge, None, ev);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_and_senescence() {
        let y = TICKS_PER_YEAR;
        assert_eq!(LifeStage::of_age(0), LifeStage::Infant);
        assert_eq!(LifeStage::of_age(3 * y), LifeStage::Child);
        assert_eq!(LifeStage::of_age(12 * y - 1), LifeStage::Child);
        assert_eq!(LifeStage::of_age(15 * y), LifeStage::Adolescent);
        assert_eq!(LifeStage::of_age(16 * y), LifeStage::Adult);
        assert_eq!(LifeStage::of_age(45 * y - 1), LifeStage::Adult);
        assert_eq!(LifeStage::of_age(45 * y), LifeStage::Elder);
        let p = Physiology::default();
        assert_eq!(max_health(30 * y, &p), NEED_MAX);
        assert_eq!(max_health(75 * y, &p), NEED_MAX - 30 * p.senescence_health);
        assert_eq!(age_frailty(44 * y, &p), 0);
        assert_eq!(age_frailty(55 * y, &p), 250);
        assert_eq!(old_age_hazard(44 * y), 0);
        assert_eq!(old_age_hazard(45 * y), 8);
        assert_eq!(old_age_hazard(200 * y), 14596);
        assert!(OLD_AGE_HAZARD_PPM.windows(2).all(|w| w[0] < w[1]));
    }

    /// Survival from 45 by the table alone: the median is about 74.
    #[test]
    fn median_old_age_is_about_74() {
        // Survival in parts per 10^12, year by year.
        let mut alive: u128 = 1_000_000_000_000;
        let mut median = None;
        for years in 45..130u64 {
            let p = u128::from(old_age_hazard(years * TICKS_PER_YEAR));
            for _ in 0..365 {
                alive = alive * (1_000_000 - p) / 1_000_000;
            }
            if median.is_none() && alive < 500_000_000_000 {
                median = Some(years);
            }
        }
        assert!(matches!(median, Some(70..=75)), "{median:?}");
    }
}
