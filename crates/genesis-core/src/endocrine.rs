//! Hormones of the body (`genesis.endocrine`, issue #66): energy balance,
//! puberty, the ovarian cycle with its fertile window, lactational
//! amenorrhoea, menopause and the male testosterone level.
//!
//! Sexual maturity and fertility follow from this state instead of an age
//! table: a body becomes able to mate when its puberty is far enough on,
//! a woman conceives only in the fertile days of an ovulatory cycle, and
//! nursing and a lean body hold the cycle back. The levels are integers in
//! ‰ of the level a healthy adult reaches (a cycle's estradiol peak, the
//! luteal progesterone peak, a young man's testosterone); they are kept in
//! the state and given to the brain as interoceptive signals.
//!
//! Everything changes once a day per agent, at its daily minute
//! ([`crate::lifecycle::hazard_minute`]); the suckling a mother gets is
//! counted every tick she nurses. Numbers are in the registry
//! (`body.*` in [`crate::numbers::WORLD_NUMBERS`]); the reasons and sources are in `docs/body-reproduction.md`.

use crate::health::Health;
use crate::ids::EntityId;
use crate::life::Sex;
use crate::lifecycle::hazard_minute;
use crate::params::{NEED_MAX, WorldConfig};
use crate::reproduction::Reproduction;
use crate::rng::{Stream, Subsystem, between, chance, stream};
use crate::systems::{Events, RuleSystem, WorldMut};
use crate::time::{TICKS_PER_DAY, TICKS_PER_YEAR, Tick};
use serde::{Deserialize, Serialize};

/// Puberty progress at completion (menarche, full adult testosterone).
pub const PUBERTY_DONE: u32 = 1_000_000;

/// Chance of conception from one mating on the six days of the fertile
/// window, the last being the day of ovulation, ppm (Wilcox, Weinberg &
/// Baird 1995, NEJM 333:1517, table 1: 0.10, 0.16, 0.14, 0.27, 0.31, 0.33;
/// no conception from intercourse after the day of ovulation).
pub const WINDOW_PPM: [u32; 6] = [100_000, 160_000, 140_000, 270_000, 310_000, 330_000];

/// How a woman's chance to conceive falls with age, ‰ at whole years
/// (linear between, 1000 before the first point, 0 after the last).
/// Fertility in natural-fertility populations is highest until about 30,
/// below a third of it in the early forties and near zero at 45 (Hawkes &
/// Smith 2010, Ann. N.Y. Acad. Sci. 1204:43).
pub const AGE_FERTILITY: [(u16, u16); 6] = [(30, 1000), (35, 800), (40, 400), (43, 200), (45, 50), (47, 0)];

/// One ovarian cycle. Day 0 is the first day of menses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cycle {
    pub day: u8,
    /// Days of the whole cycle: follicular plus luteal phase.
    pub length: u8,
    /// The day of ovulation (the last day of the follicular phase).
    pub ovulation: u8,
    /// An egg is released in this cycle.
    pub ovulatory: bool,
    /// Quality of the luteal phase, ‰: its progesterone peak, and how
    /// well a conception holds (lower in a lean body).
    pub luteal: u16,
}

impl Cycle {
    /// Index in [`WINDOW_PPM`] of this day, if it is a fertile one.
    pub fn window_day(&self) -> Option<usize> {
        if !self.ovulatory || self.day > self.ovulation {
            return None;
        }
        let back = usize::from(self.ovulation - self.day);
        (back < WINDOW_PPM.len()).then(|| WINDOW_PPM.len() - 1 - back)
    }
}

/// The hormonal state of one body. Part of [`Reproduction`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endocrine {
    /// Energy balance, ‰: how fed the body has been over the last weeks
    /// (1000 − hunger ‰, smoothed over `body.balance_days`). A proxy for
    /// the energy available to reproduction and for body fat.
    pub balance: u16,
    /// Progress of puberty, millionths ([`PUBERTY_DONE`] complete).
    pub puberty: u32,
    /// Days since menarche (women), counted on.
    pub since_menarche: u32,
    /// The current cycle; `None` before menarche, while pregnant, in
    /// amenorrhoea after a birth and after menopause.
    pub cycle: Option<Cycle>,
    pub menopause: bool,
    /// Suckling since the last daily update: the milk the children asked
    /// of her, ‰ of a child's food for a whole day (each child counts on
    /// its own, so twins can bring it over 1000).
    pub suckling_today: u32,
    /// Suckling per day, smoothed over `body.suckling_days`, ‰.
    pub suckling: u32,
    /// Levels, ‰ of an adult's peak (see the module).
    pub estradiol: u16,
    pub progesterone: u16,
    pub testosterone: u16,
    pub prolactin: u16,
    /// Sexual interest the hormones allow, ‰ (0 before puberty).
    pub libido: u16,
}

impl Endocrine {
    /// Puberty, ‰.
    pub fn puberty_permille(&self) -> u16 {
        (self.puberty / 1000).min(1000) as u16
    }

    /// The body can mate: a woman after menarche, a man after spermarche.
    pub fn mature(&self, sex: Sex, n: &EndocrineNumbers) -> bool {
        match sex {
            Sex::Female => self.puberty >= PUBERTY_DONE,
            Sex::Male => self.puberty >= n.spermarche * 1000,
        }
    }
}

/// Numbers of the endocrine rules (registry names `body.*` in
/// [`crate::numbers::WORLD_NUMBERS`]), part of [`crate::Physiology`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndocrineNumbers {
    pub balance_days: u32,
    pub balance_lean: u32,
    pub balance_full: u32,
    pub puberty_start_female: u32,
    pub puberty_start_male: u32,
    pub puberty_days: u32,
    pub puberty_min_rate: u32,
    pub spermarche: u32,
    pub founder_menarche: u32,
    pub follicular_days: u32,
    pub follicular_spread: u32,
    pub luteal_days: u32,
    pub ovulatory_at_menarche: u32,
    pub ovulatory_ramp_days: u32,
    pub lean_floor: u32,
    pub conception_scale: u32,
    pub menopause_years: u32,
    pub postpartum_days: u32,
    pub suckling_days: u32,
    pub resume_lean: u32,
    pub resume_fed: u32,
}

impl Default for EndocrineNumbers {
    fn default() -> Self {
        let d =
            |name: &str| crate::numbers::find(crate::numbers::WORLD_NUMBERS, name).expect("registered").default as u32;
        Self {
            balance_days: d("body.balance_days"),
            balance_lean: d("body.balance_lean"),
            balance_full: d("body.balance_full"),
            puberty_start_female: d("body.puberty_start_female"),
            puberty_start_male: d("body.puberty_start_male"),
            puberty_days: d("body.puberty_days"),
            puberty_min_rate: d("body.puberty_min_rate"),
            spermarche: d("body.spermarche"),
            founder_menarche: d("body.founder_menarche"),
            follicular_days: d("body.follicular_days"),
            follicular_spread: d("body.follicular_spread"),
            luteal_days: d("body.luteal_days"),
            ovulatory_at_menarche: d("body.ovulatory_at_menarche"),
            ovulatory_ramp_days: d("body.ovulatory_ramp_days"),
            lean_floor: d("body.lean_floor"),
            conception_scale: d("body.conception_scale"),
            menopause_years: d("body.menopause_years"),
            postpartum_days: d("body.postpartum_days"),
            suckling_days: d("body.suckling_days"),
            resume_lean: d("body.resume_lean"),
            resume_fed: d("body.resume_fed"),
        }
    }
}

impl EndocrineNumbers {
    /// Sets the number `name` (in range: checked by the registry).
    /// Returns false for a name that is not one of these.
    pub fn set(&mut self, name: &str, v: u32) -> bool {
        let field = match name {
            "body.balance_days" => &mut self.balance_days,
            "body.balance_lean" => &mut self.balance_lean,
            "body.balance_full" => &mut self.balance_full,
            "body.puberty_start_female" => &mut self.puberty_start_female,
            "body.puberty_start_male" => &mut self.puberty_start_male,
            "body.puberty_days" => &mut self.puberty_days,
            "body.puberty_min_rate" => &mut self.puberty_min_rate,
            "body.spermarche" => &mut self.spermarche,
            "body.founder_menarche" => &mut self.founder_menarche,
            "body.follicular_days" => &mut self.follicular_days,
            "body.follicular_spread" => &mut self.follicular_spread,
            "body.luteal_days" => &mut self.luteal_days,
            "body.ovulatory_at_menarche" => &mut self.ovulatory_at_menarche,
            "body.ovulatory_ramp_days" => &mut self.ovulatory_ramp_days,
            "body.lean_floor" => &mut self.lean_floor,
            "body.conception_scale" => &mut self.conception_scale,
            "body.menopause_years" => &mut self.menopause_years,
            "body.postpartum_days" => &mut self.postpartum_days,
            "body.suckling_days" => &mut self.suckling_days,
            "body.resume_lean" => &mut self.resume_lean,
            "body.resume_fed" => &mut self.resume_fed,
            _ => return false,
        };
        *field = v;
        true
    }

    /// Each number with its value, in the order of the registry.
    pub fn values(&self) -> Vec<(&'static str, i64)> {
        crate::numbers::WORLD_NUMBERS
            .iter()
            .filter(|d| d.name.starts_with("body.") && self.has(d.name))
            .map(|d| (d.name, i64::from(self.get(d.name))))
            .collect()
    }

    /// `name` is one of these numbers.
    pub fn has(&self, name: &str) -> bool {
        let mut probe = *self;
        probe.set(name, 0)
    }

    fn get(&self, name: &str) -> u32 {
        match name {
            "body.balance_days" => self.balance_days,
            "body.balance_lean" => self.balance_lean,
            "body.balance_full" => self.balance_full,
            "body.puberty_start_female" => self.puberty_start_female,
            "body.puberty_start_male" => self.puberty_start_male,
            "body.puberty_days" => self.puberty_days,
            "body.puberty_min_rate" => self.puberty_min_rate,
            "body.spermarche" => self.spermarche,
            "body.founder_menarche" => self.founder_menarche,
            "body.follicular_days" => self.follicular_days,
            "body.follicular_spread" => self.follicular_spread,
            "body.luteal_days" => self.luteal_days,
            "body.ovulatory_at_menarche" => self.ovulatory_at_menarche,
            "body.ovulatory_ramp_days" => self.ovulatory_ramp_days,
            "body.lean_floor" => self.lean_floor,
            "body.conception_scale" => self.conception_scale,
            "body.menopause_years" => self.menopause_years,
            "body.postpartum_days" => self.postpartum_days,
            "body.suckling_days" => self.suckling_days,
            "body.resume_lean" => self.resume_lean,
            "body.resume_fed" => self.resume_fed,
            _ => 0,
        }
    }

    /// Checks between numbers: a lean balance below a full one.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.balance_lean >= self.balance_full {
            return Err("body.balance_lean must be below body.balance_full");
        }
        if self.follicular_spread >= self.follicular_days {
            return Err("body.follicular_spread must be below body.follicular_days");
        }
        Ok(())
    }
}

/// How much energy lets the reproductive axis work, ‰: none at or below
/// `body.balance_lean`, all at or above `body.balance_full`, linear between.
pub fn energy_factor(balance: u16, n: &EndocrineNumbers) -> u32 {
    let b = u32::from(balance);
    if b <= n.balance_lean {
        0
    } else if b >= n.balance_full {
        1000
    } else {
        (b - n.balance_lean) * 1000 / (n.balance_full - n.balance_lean).max(1)
    }
}

/// `old` moved a `days`-th of the way to `new` (at least one unit): an
/// exponential average with a time constant of `days`.
pub fn smooth(old: u32, new: u32, days: u32) -> u32 {
    let days = days.max(1);
    if new >= old { old + (new - old).div_ceil(days) } else { old - (old - new).div_ceil(days) }
}

/// A woman's chance to conceive by age (ticks), ‰ ([`AGE_FERTILITY`]).
pub fn age_fertility(age: u64) -> u32 {
    let years_milli = age * 1000 / TICKS_PER_YEAR;
    let (first, last) = (AGE_FERTILITY[0], AGE_FERTILITY[AGE_FERTILITY.len() - 1]);
    if years_milli <= u64::from(first.0) * 1000 {
        return u32::from(first.1);
    }
    if years_milli >= u64::from(last.0) * 1000 {
        return u32::from(last.1);
    }
    for w in AGE_FERTILITY.windows(2) {
        let ((y0, v0), (y1, v1)) = (w[0], w[1]);
        let (a, b) = (u64::from(y0) * 1000, u64::from(y1) * 1000);
        if years_milli <= b {
            let (v0, v1) = (i64::from(v0), i64::from(v1));
            return (v0 + (v1 - v0) * (years_milli - a) as i64 / (b - a) as i64) as u32;
        }
    }
    u32::from(last.1)
}

/// Share of cycles that are ovulatory this many days after menarche, ‰
/// (adolescent subfertility).
pub fn ovulatory_share(since_menarche: u32, n: &EndocrineNumbers) -> u32 {
    let at = n.ovulatory_at_menarche.min(1000);
    let ramp = n.ovulatory_ramp_days.max(1);
    at + (1000 - at) * since_menarche.min(ramp) / ramp
}

/// Prolactin below which a nursing mother's cycles come back, ‰: higher
/// (sooner) the better fed she is (the metabolic load model).
pub fn resume_below(e: u32, n: &EndocrineNumbers) -> u32 {
    let (lean, fed) = (i64::from(n.resume_lean), i64::from(n.resume_fed));
    (lean + (fed - lean) * i64::from(e) / 1000).clamp(0, 1000) as u32
}

/// `floor` at energy 0, 1000 at full energy, ‰.
fn lean_scaled(e: u32, n: &EndocrineNumbers) -> u32 {
    let floor = n.lean_floor.min(1000);
    floor + (1000 - floor) * e / 1000
}

/// A new cycle. `fertile` is the chance it is ovulatory, ‰.
fn new_cycle(r: &mut Stream, fertile: u32, e: u32, n: &EndocrineNumbers) -> Cycle {
    let (f, s) = (n.follicular_days, n.follicular_spread.min(n.follicular_days.saturating_sub(1)));
    let follicular = between(r, f - s, f + s).clamp(1, 200);
    let length = (follicular + n.luteal_days).min(255);
    Cycle {
        day: 0,
        length: length as u8,
        ovulation: (follicular - 1) as u8,
        ovulatory: chance(r, fertile.min(1000)),
        luteal: lean_scaled(e, n) as u16,
    }
}

/// The chance that a cycle starting now is ovulatory, ‰.
fn fertile_permille(en: &Endocrine, e: u32, sick: u32, n: &EndocrineNumbers) -> u32 {
    let share = u64::from(ovulatory_share(en.since_menarche, n));
    (share * u64::from(e) / 1000 * u64::from(sick) / 1000) as u32
}

fn rng(c: &WorldConfig, id: EntityId, t: Tick) -> Stream {
    stream(c.seed, c.rng_salt, Subsystem::Endocrine, id.0, t)
}

/// Works out the levels from the state of the body.
pub fn set_levels(en: &mut Endocrine, sex: Sex, pregnant: bool, n: &EndocrineNumbers) {
    let e = energy_factor(en.balance, n);
    let pub_m = u32::from(en.puberty_permille());
    let mature = en.mature(sex, n);
    en.prolactin = en.suckling.min(1000) as u16;
    match sex {
        Sex::Male => {
            en.estradiol = 0;
            en.progesterone = 0;
            en.testosterone = (pub_m * lean_scaled(e, n) / 1000) as u16;
            en.libido = if mature { en.testosterone } else { 0 };
        }
        Sex::Female => {
            en.testosterone = 0;
            let (es, pr) = if pregnant {
                (1000, 1000)
            } else if !mature {
                (pub_m * 300 / 1000, 0)
            } else if en.menopause {
                (50, 0)
            } else {
                match en.cycle {
                    None => (200, 50),
                    Some(c) => cycle_levels(&c),
                }
            };
            en.estradiol = es as u16;
            en.progesterone = pr as u16;
            en.libido = if mature { es.saturating_sub(pr / 2).min(1000) as u16 } else { 0 };
        }
    }
}

/// Estradiol and progesterone on a day of a cycle, ‰.
pub fn cycle_levels(c: &Cycle) -> (u32, u32) {
    let (d, ov, len) = (u32::from(c.day), u32::from(c.ovulation), u32::from(c.length).max(1));
    if !c.ovulatory {
        // Follicles grow a little and fade: no surge, no corpus luteum.
        return (250 + 350 * d / len, 50);
    }
    if d < ov {
        // The dominant follicle: estradiol climbs to its peak the day before ovulation.
        return ((250 + 750 * d / ov.saturating_sub(1).max(1)).min(1000), 50);
    }
    if d == ov {
        return (700, 50);
    }
    // The corpus luteum: progesterone peaks in the middle of the luteal phase.
    let k = (d - ov) as i64;
    let mid = (i64::from(len - ov) / 2).max(1);
    let tri = (1000 - (k - mid).abs() * 1000 / mid).max(0) as u32;
    let peak = u32::from(c.luteal).min(1000);
    (500, 50 + peak.saturating_sub(50) * tri / 1000)
}

/// The hormonal state of an agent that did not come from a birth (a
/// founder, or one the operator adds), at `age` ticks: past
/// `body.founder_menarche` its puberty is over, younger it is on its way;
/// a grown woman is somewhere in a cycle.
pub fn arrived(c: &WorldConfig, id: EntityId, sex: Sex, age: u64, t: Tick) -> Endocrine {
    let n = &c.physiology.endocrine;
    let years = |y: u32| u64::from(y) * TICKS_PER_YEAR;
    let done = years(n.founder_menarche);
    let start = years(match sex {
        Sex::Female => n.puberty_start_female,
        Sex::Male => n.puberty_start_male,
    })
    .min(done);
    let mut en = Endocrine { balance: n.balance_full.min(1000) as u16, ..Endocrine::default() };
    if age >= done {
        en.puberty = PUBERTY_DONE;
        en.since_menarche = ((age - done) / TICKS_PER_DAY) as u32;
    } else if age > start {
        en.puberty = ((age - start) * u64::from(PUBERTY_DONE) / (done - start).max(1)) as u32;
    }
    let e = energy_factor(en.balance, n);
    if sex == Sex::Female && en.mature(sex, n) {
        if age >= years(n.menopause_years) {
            en.menopause = true;
        } else {
            let mut r = rng(c, id, t);
            let fertile = fertile_permille(&en, e, 1000, n);
            let mut cycle = new_cycle(&mut r, fertile, e, n);
            cycle.day = between(&mut r, 0, u32::from(cycle.length) - 1) as u8;
            en.cycle = Some(cycle);
        }
    }
    set_levels(&mut en, sex, false, n);
    en
}

/// The state of a newborn: no puberty, and the energy balance of a body
/// in good condition.
pub fn newborn(n: &EndocrineNumbers) -> Endocrine {
    Endocrine { balance: n.balance_full.min(1000) as u16, ..Endocrine::default() }
}

/// What the day changes in one body.
pub fn day(
    en: &mut Endocrine,
    r: &mut Stream,
    (sex, age): (Sex, u64),
    (hunger, sick): (u32, u32),
    repro: (bool, Option<Tick>),
    t: Tick,
    n: &EndocrineNumbers,
) {
    let (pregnant, last_birth) = repro;
    let fed = 1000 - (u64::from(hunger.min(NEED_MAX)) * 1000 / u64::from(NEED_MAX)) as u32;
    en.balance = smooth(u32::from(en.balance), fed, n.balance_days).min(1000) as u16;
    en.suckling = smooth(en.suckling, en.suckling_today, n.suckling_days);
    en.suckling_today = 0;
    let e = energy_factor(en.balance, n);
    let was_mature = en.mature(Sex::Female, n);
    // Puberty: from its starting age, faster in a well-fed, healthy body.
    let start = match sex {
        Sex::Female => n.puberty_start_female,
        Sex::Male => n.puberty_start_male,
    };
    if en.puberty < PUBERTY_DONE && age >= u64::from(start) * TICKS_PER_YEAR {
        let min = n.puberty_min_rate.min(1000);
        let rate = (min + (1000 - min) * e / 1000) * sick / 1000;
        let step = (u64::from(PUBERTY_DONE) * u64::from(rate) / 1000 / u64::from(n.puberty_days.max(1))) as u32;
        en.puberty = en.puberty.saturating_add(step.max(u32::from(rate > 0))).min(PUBERTY_DONE);
    }
    if sex == Sex::Female && en.mature(sex, n) {
        if was_mature {
            en.since_menarche = en.since_menarche.saturating_add(1);
        }
        let postpartum = last_birth.is_some_and(|b| t < b + u64::from(n.postpartum_days) * TICKS_PER_DAY);
        let prolactin = en.suckling.min(1000);
        if age >= u64::from(n.menopause_years) * TICKS_PER_YEAR {
            en.menopause = true;
            en.cycle = None;
        } else if pregnant {
            en.cycle = None;
        } else {
            let next = match en.cycle {
                Some(c) if u32::from(c.day) + 1 < u32::from(c.length) => Some(Cycle { day: c.day + 1, ..c }),
                _ if !postpartum && prolactin <= resume_below(e, n) => {
                    Some(new_cycle(r, fertile_permille(en, e, sick, n), e, n))
                }
                _ => None,
            };
            en.cycle = next;
        }
    }
    set_levels(en, sex, pregnant, n);
}

/// The chance of conception from one mating now, ppm: only on a fertile
/// day of an ovulatory cycle of a woman, by the day (Wilcox et al. 1995),
/// the quality of her luteal phase and her age, with a man past spermarche.
pub fn conception_ppm(female: &Endocrine, female_age: u64, male: &Endocrine, n: &EndocrineNumbers) -> u64 {
    let Some(cycle) = female.cycle else { return 0 };
    let Some(i) = cycle.window_day() else { return 0 };
    if !male.mature(Sex::Male, n) {
        return 0;
    }
    let mut p = u64::from(WINDOW_PPM[i]);
    p = p * u64::from(cycle.luteal.min(1000)) / 1000;
    p = p * u64::from(age_fertility(female_age)) / 1000;
    p * u64::from(n.conception_scale) / 1000
}

/// The daily work of the hormones (`genesis.endocrine`).
pub struct Hormones;

impl RuleSystem for Hormones {
    fn id(&self) -> &'static str {
        "genesis.endocrine"
    }
    fn version(&self) -> u32 {
        1
    }
    fn run(&self, w: &mut WorldMut<'_>, _ev: &mut Events<'_>) {
        let t = w.state.tick;
        let c = w.env.config;
        let n = c.physiology.endocrine;
        let minute = w.env.calendar.minute_of_day(t);
        let ids: Vec<EntityId> = w.state.life.ids().filter(|id| hazard_minute(*id) == minute).collect();
        for id in ids {
            let s = &*w.state;
            let (Some(l), Some(b)) = (s.life.get(id), s.body.get(id)) else { continue };
            let sick = if s.health.get(id).is_some_and(Health::is_sick) {
                u32::from(c.catalog.life.conception_sick_factor)
            } else {
                1000
            };
            let (sex, age, hunger) = (l.sex, l.age(t), b.hunger);
            let Some(r) = w.state.reproduction.get_mut(id) else { continue };
            let repro = (r.pregnancy.is_some(), r.last_birth);
            let mut stream = rng(c, id, t);
            day(&mut r.endocrine, &mut stream, (sex, age), (hunger, sick), repro, t, &n);
        }
    }
}

/// Counts a tick of nursing toward the mother's suckling: the food the
/// child took from her milk in it (`relief`, need scale) as ‰ of the food
/// it needs in a whole day (`daily_need`, need scale). How often she
/// nurses and how much the child lives on milk both count, not the length
/// of a bout: a full child takes little.
pub(crate) fn suckled(r: &mut Reproduction, relief: u64, daily_need: u64) {
    let permille = (relief * 1000 / daily_need.max(1)).min(u64::from(u32::MAX)) as u32;
    r.endocrine.suckling_today = r.endocrine.suckling_today.saturating_add(permille);
}
