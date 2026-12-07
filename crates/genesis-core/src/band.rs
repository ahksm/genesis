//! The starting band ([`crate::Preset::Band`]): a mixed-age group of
//! foragers with kin, pairs and a shared past, made from the seed.
//!
//! The composition follows documented forager demography (sources and the
//! choices that have none are in `docs/presets.md`):
//!
//! - survival of a child born alive to its age now: the Siler hazard of
//!   the average hunter-gatherer of Gurven & Kaplan (2007, table 2), as a
//!   table ([`SURVIVAL_PPM`]);
//! - a woman's first birth at 18–21 years (mean 19.5) and births 36–53
//!   months apart (mean 3.7 years), weaning before 2.8 years (Robson &
//!   Wood 2008, table 2 and its notes: forager means; first birth 18.8
//!   Hadza to 20.5 Hiwi, birth intervals 3.2 Ache to 4.1 !Kung years);
//! - kin who live together: an elder couple (or the one left of it) with
//!   adult children who stayed, their partners from elsewhere and their
//!   children; unrelated nuclear families; unrelated single adults. Either
//!   sex stays or leaves (Hill et al. 2011), so an adult child stays with
//!   one chance in two.
//!
//! Everything comes from two streams keyed by the seed and the branch
//! salt (`Subsystem::Spawn`, keys [`KEY_COMPOSE`] and [`KEY_GENES`]);
//! nothing is fractional.

use crate::life::{Genome, LifeHistory, Sex};
use crate::params::WorldConfig;
use crate::reproduction::draw_sex;
use crate::rng::{Stream, Subsystem, below, between, chance, chance_ppm, stream};
use crate::time::{TICKS_PER_DAY, TICKS_PER_YEAR};

/// Entity keys of the band's streams (no agent has such an id).
const KEY_COMPOSE: u64 = 1 << 62 | 1;
const KEY_GENES: u64 = 1 << 62 | 2;

/// Size of the band when the config does not say: just under the median
/// residential group of foragers, 27 people (263 groups, Marlowe 2005, as
/// tabulated by Smith et al. 2010, table 1), and under the ~30 of a Hadza
/// camp (see `docs/presets.md`); kept small so that a world year still
/// runs in well under a minute.
pub const BAND_SIZE: u32 = 25;
/// Fewest and most founders of a band.
pub const BAND_MIN: u32 = 4;
pub const BAND_MAX: u32 = 200;

/// Days of a year in this world's calendar.
const YEAR_DAYS: u32 = (TICKS_PER_YEAR / TICKS_PER_DAY) as u32;
/// Survival of a child born alive to each whole year of age, ppm: the
/// Siler model h(x) = a1·e^(−b1·x) + a2 + a3·e^(b3·x) with the parameters
/// of the average hunter-gatherer of Gurven & Kaplan (2007), table 2
/// (a1 0.422, b1 1.131, a2 0.013, a3 1.47e-4, b3 0.086), integrated and
/// rounded once. It gives l(15) = 0.564 and l(45) = 0.354 against the
/// paper's 0.57 and 0.36.
pub const SURVIVAL_PPM: [u32; 81] = [
    1_000_000, 766_543, 697_269, 670_263, 655_881, 645_498, 636_447, 627_886, 619_546, 611_339, 603_236, 595_227,
    587_306, 579_471, 571_718, 564_045, 556_449, 548_929, 541_480, 534_101, 526_788, 519_538, 512_349, 505_217,
    498_139, 491_111, 484_129, 477_190, 470_290, 463_425, 456_590, 449_781, 442_992, 436_220, 429_458, 422_701,
    415_945, 409_181, 402_405, 395_610, 388_789, 381_934, 375_039, 368_096, 361_098, 354_035, 346_900, 339_684,
    332_379, 324_975, 317_465, 309_840, 302_090, 294_209, 286_187, 278_018, 269_696, 261_215, 252_570, 243_758,
    234_779, 225_633, 216_323, 206_855, 197_239, 187_486, 177_612, 167_639, 157_591, 147_497, 137_391, 127_313,
    117_307, 107_421, 97_708, 88_223, 79_023, 70_168, 61_716, 53_722, 46_239,
];

/// A woman's first birth, days of age (from 18 to 21 years: mean 19.5).
const FIRST_BIRTH_DAYS: (u32, u32) = (18 * YEAR_DAYS, 21 * YEAR_DAYS);
/// Between two births, days (36–53 months of 30 days: mean 3.7 years).
const BIRTH_GAP_DAYS: (u32, u32) = (36 * 30, 53 * 30);
/// No births from this age, years (the base pack's female fertility is 0 from 45).
const LAST_BIRTH_YEARS: u32 = 45;
/// A child younger than this is still nursed (2.8 years), days.
pub const WEAN_DAYS: u32 = 1022;
/// A man is this many years older than his partner (modelling choice).
const PARTNER_GAP_YEARS: (u32, u32) = (0, 8);
/// An adult child stays in its parents' band, ‰ (either sex may stay).
const ADULT_CHILD_STAYS: u32 = 500;
/// An adult child who stayed, from 18, lives with a partner from elsewhere, ‰.
const ADULT_CHILD_PAIRED: u32 = 800;
/// Ages of the woman of an elder couple and of a younger couple, years.
const ELDER_WOMAN_YEARS: (u32, u32) = (48, 66);
const COUPLE_WOMAN_YEARS: (u32, u32) = (17, 42);
/// Ages of unrelated single adults, years.
const SINGLE_YEARS: (u32, u32) = (16, 55);
/// Draws of a family that does not fit before the rest is filled with single adults.
const FAMILY_TRIES: u32 = 12;

/// One founder of the band, before it is placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub sex: Sex,
    /// Age at tick 0, ticks (at least a day).
    pub age: u64,
    /// Parents in the band (indices into the band, always lower).
    pub mother: Option<usize>,
    pub father: Option<usize>,
    /// The hearth it lives at: members of one household share it.
    pub household: u16,
    /// Deliveries so far (a woman's), counting children who died or live elsewhere.
    pub births: u16,
    /// The child she nurses now (index), and the one who nurses it.
    pub nursing: Option<usize>,
    pub nursed_by: Option<usize>,
    pub genome: Genome,
}

/// A member while the band is put together: parents by local index.
#[derive(Clone, Debug)]
struct Proto {
    sex: Sex,
    days: u32,
    mother: Option<usize>,
    father: Option<usize>,
    /// Household within the unit.
    house: u16,
    births: u16,
}

/// Survival of a child born alive to an age in days, ppm (linear within a year).
pub fn survival_ppm(days: u32) -> u32 {
    let (y, d) = ((days / YEAR_DAYS) as usize, days % YEAR_DAYS);
    let last = SURVIVAL_PPM.len() - 1;
    let (a, b) = (SURVIVAL_PPM[y.min(last)], SURVIVAL_PPM[(y + 1).min(last)]);
    a - (u64::from(a - b) * u64::from(d) / u64::from(YEAR_DAYS)) as u32
}

fn years(r: &mut Stream, (lo, hi): (u32, u32)) -> u32 {
    between(r, lo * YEAR_DAYS, (hi + 1) * YEAR_DAYS - 1)
}

/// A woman's children by her age now, in days: (age in days, sex) of
/// those alive now, and her deliveries.
fn children(r: &mut Stream, life: &LifeHistory, mother_days: u32) -> (Vec<(u32, Sex)>, u16) {
    let mut out = Vec::new();
    let mut births = 0u16;
    let mut at = between(r, FIRST_BIRTH_DAYS.0, FIRST_BIRTH_DAYS.1);
    // A child at least a day old: none is born at tick 0.
    while at < mother_days && at < LAST_BIRTH_YEARS * YEAR_DAYS {
        let age = mother_days - at;
        births += 1;
        let sex = draw_sex(r, life.sex_ratio_male);
        if chance_ppm(r, survival_ppm(age)) {
            out.push((age, sex));
        }
        at += between(r, BIRTH_GAP_DAYS.0, BIRTH_GAP_DAYS.1);
    }
    // Oldest first.
    out.reverse();
    (out, births)
}

/// Age of a partner of a woman of `days`, and of a woman of a man of `days`.
fn man_for(r: &mut Stream, woman: u32) -> u32 {
    woman + between(r, PARTNER_GAP_YEARS.0, PARTNER_GAP_YEARS.1) * YEAR_DAYS + below(r, YEAR_DAYS)
}
fn woman_for(r: &mut Stream, man: u32) -> u32 {
    let gap = between(r, PARTNER_GAP_YEARS.0, PARTNER_GAP_YEARS.1) * YEAR_DAYS + below(r, YEAR_DAYS);
    man.saturating_sub(gap).max(16 * YEAR_DAYS)
}

/// A couple living now with their children who are with them.
fn couple(r: &mut Stream, life: &LifeHistory, unit: &mut Vec<Proto>, house: u16, woman: u32, man: u32) {
    let (kids, births) = children(r, life, woman);
    let m = unit.len();
    unit.push(Proto { sex: Sex::Female, days: woman, mother: None, father: None, house, births });
    unit.push(Proto { sex: Sex::Male, days: man, mother: None, father: None, house, births: 0 });
    for (days, sex) in kids {
        // Grown children of a younger couple may have left too.
        if days >= 16 * YEAR_DAYS && !chance(r, ADULT_CHILD_STAYS) {
            continue;
        }
        unit.push(Proto { sex, days, mother: Some(m), father: Some(m + 1), house, births: 0 });
    }
}

/// A young couple and their children.
fn family(r: &mut Stream, life: &LifeHistory) -> Vec<Proto> {
    let woman = years(r, COUPLE_WOMAN_YEARS);
    let man = man_for(r, woman);
    let mut unit = Vec::new();
    couple(r, life, &mut unit, 0, woman, man);
    unit
}

/// An elder couple (or the one of it alive), the children who stayed
/// with them, and those children's partners and children.
fn lineage(r: &mut Stream, life: &LifeHistory) -> Vec<Proto> {
    loop {
        let woman = years(r, ELDER_WOMAN_YEARS);
        let man = man_for(r, woman);
        // Each of them alive now, given alive at the woman's 20 (when they paired).
        let since = |days: u32, paired: u32| {
            let (now, then) = (survival_ppm(days), survival_ppm(paired).max(1));
            (u64::from(now) * 1_000_000 / u64::from(then)) as u32
        };
        let gap = man - woman;
        let she = chance_ppm(r, since(woman, 20 * YEAR_DAYS));
        let he = chance_ppm(r, since(man, 20 * YEAR_DAYS + gap));
        if !she && !he {
            continue;
        }
        let (kids, births) = children(r, life, woman);
        let mut unit = Vec::new();
        let mother = she.then(|| {
            unit.push(Proto { sex: Sex::Female, days: woman, mother: None, father: None, house: 0, births });
            unit.len() - 1
        });
        let father = he.then(|| {
            unit.push(Proto { sex: Sex::Male, days: man, mother: None, father: None, house: 0, births: 0 });
            unit.len() - 1
        });
        let mut house = 0u16;
        for (days, sex) in kids {
            let adult = days >= 16 * YEAR_DAYS;
            if adult && !chance(r, ADULT_CHILD_STAYS) {
                continue;
            }
            let child = unit.len();
            let paired = days >= 18 * YEAR_DAYS && chance(r, ADULT_CHILD_PAIRED);
            let home = if paired {
                house += 1;
                house
            } else {
                0
            };
            unit.push(Proto { sex, days, mother, father, house: home, births: 0 });
            if !paired {
                continue;
            }
            // A partner from elsewhere (no kin in the band) and their children.
            let (woman, man) = match sex {
                Sex::Female => (days, man_for(r, days)),
                Sex::Male => (woman_for(r, days), days),
            };
            let partner_sex = sex.other();
            let partner_days = if sex == Sex::Female { man } else { woman };
            let partner = unit.len();
            unit.push(Proto {
                sex: partner_sex,
                days: partner_days,
                mother: None,
                father: None,
                house: home,
                births: 0,
            });
            let (mum, dad) = if sex == Sex::Female { (child, partner) } else { (partner, child) };
            let (grandkids, births) = children(r, life, woman);
            unit[mum].births = births;
            for (days, sex) in grandkids {
                if days >= 16 * YEAR_DAYS && !chance(r, ADULT_CHILD_STAYS) {
                    continue;
                }
                unit.push(Proto { sex, days, mother: Some(mum), father: Some(dad), house: home, births: 0 });
            }
        }
        return unit;
    }
}

/// The founders of a band of `config.agent_count`, in the order of their
/// ids: parents before their children.
pub fn compose(config: &WorldConfig) -> Vec<Member> {
    let life = &config.catalog.life;
    let n = config.agent_count as usize;
    let mut r = stream(config.seed, config.rng_salt, Subsystem::Spawn, KEY_COMPOSE, 0);
    let mut protos: Vec<(Proto, u16)> = Vec::new();
    let mut households = 0u16;
    let mut add = |protos: &mut Vec<(Proto, u16)>, unit: Vec<Proto>| {
        let base = protos.len();
        let houses = unit.iter().map(|p| p.house).max().unwrap_or(0) + 1;
        for mut p in unit {
            p.mother = p.mother.map(|m| m + base);
            p.father = p.father.map(|f| f + base);
            let house = households + p.house;
            protos.push((p, house));
        }
        households += houses;
    };
    // One elder lineage, a second one in half of the larger bands.
    let lineages = if n >= 20 && chance(&mut r, 500) { 2 } else { 1 };
    for _ in 0..lineages {
        for _ in 0..FAMILY_TRIES {
            let unit = lineage(&mut r, life);
            if protos.len() + unit.len() <= n {
                add(&mut protos, unit);
                break;
            }
        }
    }
    let mut misses = 0;
    while n - protos.len() >= 2 && misses < FAMILY_TRIES {
        let unit = family(&mut r, life);
        if protos.len() + unit.len() <= n {
            add(&mut protos, unit);
        } else {
            misses += 1;
        }
    }
    // Unrelated adults alone fill the rest.
    while protos.len() < n {
        let days = years(&mut r, SINGLE_YEARS);
        let sex = draw_sex(&mut r, 500);
        add(&mut protos, vec![Proto { sex, days, mother: None, father: None, house: 0, births: 0 }]);
    }

    // Ages in ticks: whole days and a minute of the day.
    let ages: Vec<u64> = protos
        .iter()
        .map(|(p, _)| u64::from(p.days) * TICKS_PER_DAY + u64::from(below(&mut r, TICKS_PER_DAY as u32)))
        .collect();
    // Genes: parents in the band pass theirs on; a parent who is not in
    // the band (dead, or living elsewhere) is drawn as a founder.
    let mut g = stream(config.seed, config.rng_salt, Subsystem::Spawn, KEY_GENES, 0);
    let genes = &life.genes;
    let mut genomes: Vec<Genome> = Vec::with_capacity(n);
    for (p, _) in &protos {
        let genome = if p.mother.is_none() && p.father.is_none() {
            Genome::founder(genes, &mut g)
        } else {
            let mother = p.mother.map_or_else(|| Genome::founder(genes, &mut g), |m| genomes[m].clone());
            let father = p.father.map_or_else(|| Genome::founder(genes, &mut g), |f| genomes[f].clone());
            Genome::child(&mother, &father, genes, &mut g)
        };
        genomes.push(genome);
    }
    let mut members: Vec<Member> = protos
        .into_iter()
        .zip(ages)
        .zip(genomes)
        .map(|(((p, household), age), genome)| Member {
            sex: p.sex,
            age,
            mother: p.mother,
            father: p.father,
            household,
            births: p.births,
            nursing: None,
            nursed_by: None,
            genome,
        })
        .collect();
    // A mother nurses her youngest child in the band while it is not weaned.
    for m in 0..members.len() {
        let youngest = (0..members.len()).filter(|c| members[*c].mother == Some(m)).min_by_key(|c| members[*c].age);
        if let Some(c) = youngest.filter(|c| members[*c].age < u64::from(WEAN_DAYS) * TICKS_PER_DAY) {
            members[m].nursing = Some(c);
            members[c].nursed_by = Some(m);
        }
    }
    members
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survival_table_matches_the_paper() {
        assert_eq!(survival_ppm(0), 1_000_000);
        assert_eq!(survival_ppm(15 * YEAR_DAYS), 564_045);
        assert!((0..80 * YEAR_DAYS).step_by(30).all(|d| survival_ppm(d) >= survival_ppm(d + 30)));
        assert_eq!(survival_ppm(200 * YEAR_DAYS), 46_239);
    }
}
