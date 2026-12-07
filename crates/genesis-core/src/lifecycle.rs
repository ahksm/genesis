//! Ageing and the life cycle (`genesis.lifecycle`): ages, life stages,
//! senescence and death of old age; pregnancy, births, lactation and
//! weaning (see [`crate::reproduction`]).

use crate::event::{DeathCause, EventKind};
use crate::ids::EntityId;
use crate::life::{GeneEffect, LifeHistory, LifeStages};
use crate::params::{NEED_MAX, Physiology};
use crate::reproduction;
use crate::rng::{Subsystem, chance_ppm, stream};
use crate::systems::{Events, RuleSystem, WorldMut, kill};
use crate::time::{TICKS_PER_DAY, TICKS_PER_YEAR, Tick};
use serde::{Deserialize, Serialize};

/// Life stages by age. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LifeStage {
    /// Younger than 3 years (by the base pack).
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

    /// The stage of an age in ticks, by the stage ages of the catalog.
    pub fn of_age(age: u64, stages: &LifeStages) -> LifeStage {
        stages.of_age(age)
    }

    /// Index in [`LifeStage::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }
}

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

/// Daily old-age hazard at an age in ticks, ppm (0 before the elder age,
/// whose first year the table starts with).
pub fn old_age_hazard(age: u64, life: &LifeHistory) -> u32 {
    let years = age / TICKS_PER_YEAR;
    let elder = u64::from(life.stages.elder);
    if years < elder {
        return 0;
    }
    let i = ((years - elder) as usize).min(OLD_AGE_HAZARD_PPM.len() - 1);
    OLD_AGE_HAZARD_PPM[i]
}

/// Whole years past the elder age at an age in ticks.
fn years_past_elder(age: u64, life: &LifeHistory) -> u64 {
    (age / TICKS_PER_YEAR).saturating_sub(u64::from(life.stages.elder))
}

/// Highest health the old can have: it falls slowly past the elder age.
/// Body size scales it further ([`crate::reproduction::max_health`]).
pub fn max_health(age: u64, phys: &Physiology, life: &LifeHistory) -> u32 {
    let lost = years_past_elder(age, life).saturating_mul(u64::from(phys.senescence_health));
    NEED_MAX.saturating_sub(lost.min(u64::from(NEED_MAX / 2)) as u32)
}

/// Frailty of age, ‰: it grows past the elder age (weaker immunity, worse illness).
pub fn age_frailty(age: u64, phys: &Physiology, life: &LifeHistory) -> u32 {
    (years_past_elder(age, life) * u64::from(phys.senescence_frailty)).min(750) as u32
}

/// Age of a new adult agent in ticks, drawn from an inclusive range of
/// years: founders and agents the operator adds.
pub fn draw_adult_age(years: (u16, u16), seed: u64, salt: u64, id: EntityId, tick: Tick) -> u64 {
    let mut rng = stream(seed, salt, Subsystem::Lifecycle, id.0, tick);
    let (lo, hi) = (u64::from(years.0), u64::from(years.1));
    let span = (hi + 1).saturating_sub(lo) * TICKS_PER_YEAR;
    lo * TICKS_PER_YEAR + u64::from(crate::rng::below(&mut rng, span.min(u64::from(u32::MAX)) as u32))
}

/// Minute of the day at which an agent's daily draws (old age,
/// miscarriage) and checks (lactation, weaning) happen, so that they do
/// not all fall on one minute.
pub fn hazard_minute(id: EntityId) -> u16 {
    (id.0.wrapping_mul(619) % TICKS_PER_DAY) as u16
}

/// Ageing and the life cycle: stage events, the maximum health of the
/// young and the old, death of old age, pregnancies and births, lactation
/// and weaning.
pub struct Lifecycle;

impl RuleSystem for Lifecycle {
    fn id(&self) -> &'static str {
        "genesis.lifecycle"
    }
    fn version(&self) -> u32 {
        // 3: a newborn starts with the hormones of a child (#66).
        // 2: life history from the catalog, growth, pregnancy, births,
        // lactation, weaning; longevity gene.
        3
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        let t = w.state.tick;
        let c = w.env.config;
        let life = &c.catalog.life;
        let minute = w.env.calendar.minute_of_day(t);
        let (adult, elder) = (life.stages.adult_ticks(), life.stages.elder_ticks());
        let ids: Vec<EntityId> = w.state.life.ids().collect();
        for id in ids {
            let Some(l) = w.state.life.get(id) else { continue };
            let age = l.age(t);
            if age == adult {
                ev.emit(Some(id), EventKind::BecameAdult, None);
            }
            if age == elder {
                ev.emit(Some(id), EventKind::BecameElder, None);
            }
            let max = reproduction::max_health(c, l, t);
            // Longevity shifts the old-age hazard by years.
            let shift = i64::from(l.genome.effect(life, GeneEffect::Longevity)) * TICKS_PER_YEAR as i64;
            let hazard_age = (age as i64 - shift).max(0) as u64;
            if let Some(body) = w.state.body.get_mut(id) {
                body.health = body.health.min(max);
            }
            let daily = minute == hazard_minute(id);
            reproduction::pregnancy(w, id, daily, ev);
            if !w.state.body.contains(id) {
                continue;
            }
            if daily {
                reproduction::daily(w, id, ev);
                let mut rng = stream(c.seed, c.rng_salt, Subsystem::Lifecycle, id.0, t);
                if chance_ppm(&mut rng, old_age_hazard(hazard_age, life)) {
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
        let st = LifeStages::default();
        assert_eq!(LifeStage::of_age(0, &st), LifeStage::Infant);
        assert_eq!(LifeStage::of_age(3 * y, &st), LifeStage::Child);
        assert_eq!(LifeStage::of_age(12 * y - 1, &st), LifeStage::Child);
        assert_eq!(LifeStage::of_age(15 * y, &st), LifeStage::Adolescent);
        assert_eq!(LifeStage::of_age(16 * y, &st), LifeStage::Adult);
        assert_eq!(LifeStage::of_age(45 * y - 1, &st), LifeStage::Adult);
        assert_eq!(LifeStage::of_age(45 * y, &st), LifeStage::Elder);
        let p = Physiology::default();
        let life = test_life();
        assert_eq!(max_health(30 * y, &p, &life), NEED_MAX);
        assert_eq!(max_health(75 * y, &p, &life), NEED_MAX - 30 * p.senescence_health);
        assert_eq!(age_frailty(44 * y, &p, &life), 0);
        assert_eq!(age_frailty(55 * y, &p, &life), 250);
        assert_eq!(old_age_hazard(44 * y, &life), 0);
        assert_eq!(old_age_hazard(45 * y, &life), 8);
        assert_eq!(old_age_hazard(200 * y, &life), 14596);
        assert!(OLD_AGE_HAZARD_PPM.windows(2).all(|w| w[0] < w[1]));
    }

    /// Only the stage ages matter to these tests.
    fn test_life() -> LifeHistory {
        LifeHistory {
            sex_ratio_male: 500,
            twins: 0,
            stages: LifeStages::default(),
            pair_age: (18, 25),
            female_fertility: vec![0],
            male_fertility: vec![0],
            mate_window: 10,
            mate_rest: 0,
            conception: 0,
            conception_hunger: 0,
            conception_hungry_factor: 0,
            conception_health: 0,
            conception_weak_factor: 0,
            conception_sick_factor: 0,
            lactation_infertile_days: 0,
            gestation_days: 270,
            gestation_spread: 0,
            pregnancy_felt_days: 0,
            pregnancy_noticed_days: 0,
            pregnancy_visible_days: 0,
            pregnancy_needs: [0; 3],
            miscarriage_ppm: 0,
            miscarriage_frailty: 0,
            maternal_death: 0,
            maternal_young_years: 0,
            maternal_young_factor: 0,
            maternal_old_years: 0,
            maternal_old_factor: 0,
            maternal_sick_factor: 0,
            maternal_starving_factor: 0,
            maternal_twins_factor: 0,
            maternal_starving_hunger: 0,
            birth_energy: 0,
            birth_health: 0,
            newborn_hunger: 0,
            newborn_thirst: 0,
            lactation_needs: 0,
            lactation_stop_days: 1,
            milk_fails: (900_000, 1_000_000),
            extra_fails: (900_000, 1_000_000),
            nurse_hunger: 0,
            nurse_thirst: 0,
            milk: vec![(0, 1000)],
            solid_food_days: 0,
            feed_until_years: 0,
            size: vec![1000],
            female_needs: Vec::new(),
            step: vec![1000],
            carry_below_years: 3,
            carry_min_years: 10,
            carry_step: 1000,
            cry_radius: 0,
            distress: 0,
            carrier_first: 1_000_000,
            genes: Vec::new(),
        }
    }

    /// Survival from 45 by the table alone: the median is about 74.
    #[test]
    fn median_old_age_is_about_74() {
        let life = test_life();
        // Survival in parts per 10^12, year by year.
        let mut alive: u128 = 1_000_000_000_000;
        let mut median = None;
        for years in 45..130u64 {
            let p = u128::from(old_age_hazard(years * TICKS_PER_YEAR, &life));
            for _ in 0..365 {
                alive = alive * (1_000_000 - p) / 1_000_000;
            }
            if median.is_none() && alive < 500_000_000_000 {
                median = Some(years);
            }
        }
        assert!(matches!(median, Some(70..=75)), "{median:?}");
    }

    #[test]
    fn a_starving_mother_has_less_milk() {
        let mut lh = test_life();
        lh.milk_fails = (600_000, 900_000);
        assert_eq!(lh.milk_yield(0), 1000);
        assert_eq!(lh.milk_yield(600_000), 1000);
        assert_eq!(lh.milk_yield(750_000), 500);
        assert_eq!(lh.milk_yield(900_000), 0);
        assert_eq!(lh.milk_yield(1_000_000), 0);
        // Her body spares the extra needs on its own scale.
        lh.extra_fails = (400_000, 800_000);
        assert_eq!(lh.extra_kept(400_000), 1000);
        assert_eq!(lh.extra_kept(600_000), 500);
        assert_eq!(lh.extra_kept(800_000), 0);
        assert_eq!(lh.milk_yield(700_000), 666);
    }
}
