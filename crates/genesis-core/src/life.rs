//! Life history and genes of the agents' species (`life.json` of a data
//! pack): life stages, fertility, pregnancy, birth, nursing, growth,
//! care, and a small diploid genome. Integers only: shares in ‰, needs
//! on the [`crate::NEED_MAX`] scale, ages in years or days as named.

use crate::lifecycle::LifeStage;
use crate::rng::{Rng, below, between, chance};
use crate::time::{TICKS_PER_DAY, TICKS_PER_YEAR};
use serde::{Deserialize, Serialize};

/// Highest allele and phenotype value; 500 is the average.
pub const ALLELE_MAX: u16 = 1000;
/// Phenotype of an average agent.
pub const ALLELE_MID: u16 = 500;
/// Oldest age the per-year tables reach; older ages use the last entry.
pub const TABLE_YEARS: usize = 121;

/// Sex of an agent. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Sex {
    Female,
    Male,
}

impl Sex {
    pub const ALL: [Sex; 2] = [Sex::Female, Sex::Male];

    /// 0 for female, 1 for male (columns of the statistics).
    pub fn index(self) -> usize {
        match self {
            Sex::Female => 0,
            Sex::Male => 1,
        }
    }

    pub fn other(self) -> Sex {
        match self {
            Sex::Female => Sex::Male,
            Sex::Male => Sex::Female,
        }
    }
}

/// Ages (whole years) at which the stages after infancy begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifeStages {
    pub child: u16,
    pub adolescent: u16,
    pub adult: u16,
    pub elder: u16,
}

impl Default for LifeStages {
    fn default() -> Self {
        Self { child: 3, adolescent: 12, adult: 16, elder: 45 }
    }
}

impl LifeStages {
    /// The stage of an age in ticks.
    pub fn of_age(&self, age: u64) -> LifeStage {
        let years = age / TICKS_PER_YEAR;
        if years < u64::from(self.child) {
            LifeStage::Infant
        } else if years < u64::from(self.adolescent) {
            LifeStage::Child
        } else if years < u64::from(self.adult) {
            LifeStage::Adolescent
        } else if years < u64::from(self.elder) {
            LifeStage::Adult
        } else {
            LifeStage::Elder
        }
    }

    /// First age of a stage, years.
    pub fn first_year(&self, stage: LifeStage) -> u16 {
        match stage {
            LifeStage::Infant => 0,
            LifeStage::Child => self.child,
            LifeStage::Adolescent => self.adolescent,
            LifeStage::Adult => self.adult,
            LifeStage::Elder => self.elder,
        }
    }

    /// Age at which an agent becomes an adult (may mate), ticks.
    pub fn adult_ticks(&self) -> u64 {
        u64::from(self.adult) * TICKS_PER_YEAR
    }

    /// Age at which an agent becomes an elder, ticks.
    pub fn elder_ticks(&self) -> u64 {
        u64::from(self.elder) * TICKS_PER_YEAR
    }
}

/// What a gene does. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GeneEffect {
    /// Hunger and thirst rates, ‰ of normal.
    Metabolism,
    /// Adult maximum health and the hunger a bite relieves, ‰.
    Size,
    /// Sight, cells.
    Sight,
    /// Severity of illness, ‰ less.
    Immunity,
    /// The comfort band shifted down (colder is still comfortable), deci-°C.
    ColdTolerance,
    /// Conception chance, ‰.
    Fertility,
    /// The old-age hazard of an age this many years younger.
    Longevity,
    /// Temperament, read only by the brain.
    Curiosity,
    Sociability,
    Fearfulness,
}

impl GeneEffect {
    pub const ALL: [GeneEffect; 10] = [
        GeneEffect::Metabolism,
        GeneEffect::Size,
        GeneEffect::Sight,
        GeneEffect::Immunity,
        GeneEffect::ColdTolerance,
        GeneEffect::Fertility,
        GeneEffect::Longevity,
        GeneEffect::Curiosity,
        GeneEffect::Sociability,
        GeneEffect::Fearfulness,
    ];

    /// Stable machine name, as in packs and the API.
    pub fn id(self) -> &'static str {
        match self {
            GeneEffect::Metabolism => "metabolism",
            GeneEffect::Size => "size",
            GeneEffect::Sight => "sight",
            GeneEffect::Immunity => "immunity",
            GeneEffect::ColdTolerance => "cold_tolerance",
            GeneEffect::Fertility => "fertility",
            GeneEffect::Longevity => "longevity",
            GeneEffect::Curiosity => "curiosity",
            GeneEffect::Sociability => "sociability",
            GeneEffect::Fearfulness => "fearfulness",
        }
    }
}

/// A gene: two alleles 0..=1000 per agent, the phenotype is their mean
/// (plus an individual deviation that is not inherited).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gene {
    pub id: String,
    /// Name for people, in Russian.
    pub name: String,
    pub effect: GeneEffect,
    /// The effect at phenotype 1000, in the effect's unit (minus it at 0,
    /// none at 500, linear between).
    pub strength: i32,
    /// Founders' alleles are drawn uniformly from mean ± spread.
    pub founder_mean: u16,
    pub founder_spread: u16,
    /// Chance per allele and birth of a mutation, ‰, and its largest step.
    pub mutation_permille: u16,
    pub mutation_step: u16,
    /// Individual deviation of the phenotype, drawn uniformly from ± this
    /// at birth (development, not inherited).
    pub noise: u16,
}

/// Life history of the species: one object in `life.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifeHistory {
    /// Births that are male, ‰.
    pub sex_ratio_male: u16,
    /// Births that are twins, ‰.
    pub twins: u16,
    pub stages: LifeStages,
    /// Ages of the two founders of the preset «Пара основателей», years.
    pub pair_age: (u16, u16),
    /// Relative fertility by age in whole years, ‰ (index = years; older
    /// ages use the last entry).
    pub female_fertility: Vec<u16>,
    pub male_fertility: Vec<u16>,
    /// Both partners must choose `Mate` toward each other within this many ticks.
    pub mate_window: u16,
    /// After a mating neither partner can mate again for this many ticks.
    pub mate_rest: u32,
    /// Chance of conception per mating at peak fertility, ‰.
    pub conception: u16,
    /// Hunger above this (need scale) multiplies the chance by `hungry_factor` ‰.
    pub conception_hunger: u32,
    pub conception_hungry_factor: u16,
    /// Health below this multiplies the chance by `weak_factor` ‰.
    pub conception_health: u32,
    pub conception_weak_factor: u16,
    /// Being ill multiplies the chance by this, ‰.
    pub conception_sick_factor: u16,
    /// No conception while the youngest child is younger than this (days)
    /// and was nursed in the last day.
    pub lactation_infertile_days: u16,
    pub gestation_days: u16,
    pub gestation_spread: u16,
    /// Days of pregnancy from which the mother feels it, from which it is
    /// noticed (the event), and from which others can see it.
    pub pregnancy_felt_days: u16,
    pub pregnancy_noticed_days: u16,
    pub pregnancy_visible_days: u16,
    /// Extra hunger, thirst and energy use while pregnant, ‰ of normal, by trimester.
    pub pregnancy_needs: [u16; 3],
    /// Miscarriage hazard per day, ppm, and its factor at frailty 1000, ‰
    /// (linear in frailty: starvation, illness, injury, age).
    pub miscarriage_ppm: u32,
    pub miscarriage_frailty: u32,
    /// Chance that the mother dies giving birth, ‰, and its factors (‰).
    pub maternal_death: u16,
    pub maternal_young_years: u16,
    pub maternal_young_factor: u16,
    pub maternal_old_years: u16,
    pub maternal_old_factor: u16,
    pub maternal_sick_factor: u16,
    pub maternal_starving_factor: u16,
    pub maternal_twins_factor: u16,
    /// Hunger from which a mother counts as starving at birth (need scale).
    pub maternal_starving_hunger: u32,
    /// What giving birth takes from the mother (need scale).
    pub birth_energy: u32,
    pub birth_health: u32,
    /// Hunger and thirst of a newborn.
    pub newborn_hunger: u32,
    pub newborn_thirst: u32,
    /// Extra hunger and thirst of a lactating mother, ‰ of normal, for
    /// milk that is a child's whole feed (scaled by the milk share of the
    /// children she nurses, see [`LifeHistory::milk_share`]).
    pub lactation_needs: u16,
    /// Lactation stops when no child has been nursed for this many days.
    pub lactation_stop_days: u16,
    /// A starving or parched mother's milk fails: full while the need is
    /// below the first value, none from the second (need scale, linear
    /// between). Her hunger takes the food from it, her thirst the water.
    pub milk_fails: (u32, u32),
    /// A starving body spares itself: the extra needs of pregnancy and
    /// lactation are full below the first hunger, none from the second.
    pub extra_fails: (u32, u32),
    /// Hunger and thirst one tick of nursing relieves for a child whose
    /// milk share is 1000 ‰.
    pub nurse_hunger: u32,
    pub nurse_thirst: u32,
    /// How much of the relief milk gives by the child's age in days, ‰
    /// (points, linear between; the last value holds after).
    pub milk: Vec<(u16, u16)>,
    /// A child eats and drinks by itself (or is fed) from this age, days.
    pub solid_food_days: u16,
    /// Children were fed by others up to this age, years (rules v12 and
    /// before; from rules v13 `Feed` reaches anyone past solid food, and
    /// this stays in the pack for brain v0 and the record).
    pub feed_until_years: u16,
    /// Body size by age in whole years, ‰ of an adult (interpolated within
    /// the year); it scales needs, energy use and maximum health.
    pub size: Vec<u16>,
    /// A woman's food and water needs by age in whole years, ‰ of a man's
    /// of the same size (a smaller, lighter body); empty: no difference.
    pub female_needs: Vec<u16>,
    /// Chance that a step succeeds by age in whole years, ‰.
    pub step: Vec<u16>,
    /// Agents younger than this (years) can be carried.
    pub carry_below_years: u16,
    /// Agents from this age (years) can carry.
    pub carry_min_years: u16,
    /// Step success of a carrier, ‰ of its own.
    pub carry_step: u16,
    /// A young child in distress cries: heard within this many cells.
    pub cry_radius: u8,
    /// Hunger, thirst or cold (need scale) above which a child under
    /// `carry_below_years` is in distress.
    pub distress: u32,
    /// The carrier eats first: a child in arms takes no food from the cell
    /// while its carrier's hunger is at least this (need scale).
    pub carrier_first: u32,
    pub genes: Vec<Gene>,
}

/// Value of a per-year table at an age in ticks; older ages use the last entry.
pub fn by_year(table: &[u16], age: u64) -> u16 {
    let i = ((age / TICKS_PER_YEAR) as usize).min(table.len().saturating_sub(1));
    table.get(i).copied().unwrap_or(0)
}

impl LifeHistory {
    /// Relative fertility of an agent of this sex and age, ‰.
    pub fn fertility(&self, sex: Sex, age: u64) -> u16 {
        match sex {
            Sex::Female => by_year(&self.female_fertility, age),
            Sex::Male => by_year(&self.male_fertility, age),
        }
    }

    /// Body size at an age in ticks, ‰ of an adult, linear within the year.
    pub fn size(&self, age: u64) -> u32 {
        let n = self.size.len();
        if n == 0 {
            return 1000;
        }
        let year = (age / TICKS_PER_YEAR) as usize;
        if year + 1 >= n {
            return u32::from(self.size[n - 1]);
        }
        let (a, b) = (i64::from(self.size[year]), i64::from(self.size[year + 1]));
        let within = (age % TICKS_PER_YEAR) as i64;
        (a + (b - a) * within / TICKS_PER_YEAR as i64) as u32
    }

    /// Food and water needs of this sex at this age, ‰ of a man's.
    pub fn sex_needs(&self, sex: Sex, age: u64) -> u32 {
        match sex {
            Sex::Female if !self.female_needs.is_empty() => u32::from(by_year(&self.female_needs, age)),
            _ => 1000,
        }
    }

    /// Chance that a step succeeds at this age, ‰.
    pub fn step_success(&self, age: u64) -> u16 {
        if self.step.is_empty() { 1000 } else { by_year(&self.step, age) }
    }

    /// How much of a mother's milk is left at this need, ‰: her hunger
    /// for the food in it, her thirst for the water.
    pub fn milk_yield(&self, need: u32) -> u32 {
        fade(self.milk_fails, need)
    }

    /// How much of the extra needs of pregnancy and lactation a body
    /// still spends at this hunger, ‰.
    pub fn extra_kept(&self, hunger: u32) -> u32 {
        fade(self.extra_fails, hunger)
    }

    /// Share of a full feed that milk gives a child of this age, ‰.
    pub fn milk_share(&self, age: u64) -> u32 {
        let days = age / TICKS_PER_DAY;
        let Some(first) = self.milk.first() else { return 0 };
        if days <= u64::from(first.0) {
            return u32::from(first.1);
        }
        for w in self.milk.windows(2) {
            let ((d0, v0), (d1, v1)) = (w[0], w[1]);
            if days <= u64::from(d1) {
                let span = i64::from(d1) - i64::from(d0);
                let at = days as i64 - i64::from(d0);
                return (i64::from(v0) + (i64::from(v1) - i64::from(v0)) * at / span.max(1)) as u32;
            }
        }
        u32::from(self.milk[self.milk.len() - 1].1)
    }

    /// Extra needs of a pregnancy on its day `day` (0-based), ‰.
    pub fn pregnancy_extra(&self, day: u64) -> u32 {
        let third = (u64::from(self.gestation_days) / 3).max(1);
        u32::from(self.pregnancy_needs[((day / third) as usize).min(2)])
    }

    /// Index of the first gene with an effect.
    pub fn gene(&self, effect: GeneEffect) -> Option<usize> {
        self.genes.iter().position(|g| g.effect == effect)
    }

    /// Checks what the core relies on; packs get friendlier checks first.
    pub fn validate(&self) -> Result<(), String> {
        let at = |m: &str| format!("жизненный цикл: {m}");
        let s = &self.stages;
        if !(0 < s.child && s.child < s.adolescent && s.adolescent < s.adult && s.adult < s.elder && s.elder <= 120) {
            return Err(at("возрасты стадий должны расти: ребёнок < подросток < взрослый < пожилой ≤ 120 лет"));
        }
        let permille = [
            self.sex_ratio_male,
            self.twins,
            self.conception,
            self.conception_hungry_factor,
            self.conception_weak_factor,
            self.conception_sick_factor,
            self.maternal_death,
            self.carry_step,
        ];
        if permille.iter().any(|v| *v > 1000) {
            return Err(at("доли задаются в промилле (0–1000)"));
        }
        let tables = [&self.female_fertility, &self.male_fertility, &self.size, &self.step];
        if tables.iter().any(|t| t.is_empty() || t.len() > TABLE_YEARS || t.iter().any(|v| *v > 1000)) {
            return Err(at("таблицы по годам — от 1 до 121 значения, каждое не больше 1000 промилле"));
        }
        if self.female_needs.contains(&0) {
            return Err(at("нужды женщин в таблице female_needs должны быть больше нуля"));
        }
        if self.size.contains(&0) {
            return Err(at("размер тела в таблице size должен быть больше нуля"));
        }
        if self.pair_age.0 > self.pair_age.1 || self.pair_age.0 < s.adult || self.pair_age.1 > 120 {
            return Err(at("возраст пары основателей — взрослые, от меньшего к большему"));
        }
        if self.mate_window == 0 || self.gestation_days < 30 || self.gestation_spread >= self.gestation_days {
            return Err(at("окно спаривания — хотя бы такт, беременность — хотя бы 30 дней и больше разброса"));
        }
        let days = [self.pregnancy_felt_days, self.pregnancy_noticed_days, self.pregnancy_visible_days];
        if days.iter().any(|d| *d >= self.gestation_days) {
            return Err(at("беременность замечают раньше, чем она кончается"));
        }
        if self.pregnancy_needs.iter().any(|v| *v > 5000) || self.lactation_needs > 5000 {
            return Err(at("дополнительные нужды — не больше 5000 промилле"));
        }
        if self.milk_fails.0 >= self.milk_fails.1 || self.milk_fails.1 > crate::NEED_MAX {
            return Err(at(
                "молоко пропадает от голода и жажды: сначала меньший порог, потом больший, не выше шкалы 1 000 000",
            ));
        }
        if self.extra_fails.0 >= self.extra_fails.1 || self.extra_fails.1 > crate::NEED_MAX {
            return Err(at(
                "прибавки беременности и кормления убывают с голодом: сначала меньший порог, потом больший, не выше шкалы 1 000 000",
            ));
        }
        let need = [
            self.conception_hunger,
            self.conception_health,
            self.maternal_starving_hunger,
            self.birth_energy,
            self.birth_health,
            self.newborn_hunger,
            self.newborn_thirst,
            self.nurse_hunger,
            self.nurse_thirst,
            self.distress,
            self.carrier_first,
        ];
        if need.iter().any(|v| *v > crate::NEED_MAX) {
            return Err(at("значения нужд не могут превышать шкалу 1 000 000"));
        }
        if self.miscarriage_ppm > 1_000_000 {
            return Err(at("риск выкидыша задаётся в миллионных за день (0–1 000 000)"));
        }
        if self.milk.is_empty()
            || self.milk.windows(2).any(|w| w[0].0 >= w[1].0)
            || self.milk.iter().any(|p| p.1 > 1000)
        {
            return Err(at("кривая молока: дни по возрастанию, доли не больше 1000 промилле"));
        }
        if self.lactation_stop_days == 0 || self.cry_radius > 16 || self.carry_below_years == 0 {
            return Err(at("кормление прекращается хотя бы через день, плач слышен не дальше 16 клеток"));
        }
        if self.genes.len() > 64 {
            return Err(at("генов не больше 64"));
        }
        for (i, g) in self.genes.iter().enumerate() {
            let at = |m: &str| format!("ген {}: {m}", g.id);
            if self.genes[..i].iter().any(|h| h.id == g.id) {
                return Err(at("id повторяется"));
            }
            if g.founder_mean > ALLELE_MAX
                || g.founder_spread > ALLELE_MAX
                || g.mutation_permille > 1000
                || g.mutation_step > ALLELE_MAX
                || g.noise > ALLELE_MAX
            {
                return Err(at("аллели и шаги — от 0 до 1000, шанс мутации — в промилле"));
            }
        }
        Ok(())
    }
}

/// The alleles of one agent, in the catalog's gene order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Genome {
    /// Allele pairs: [from the mother, from the father] (founders: drawn).
    pub alleles: Vec<[u16; 2]>,
    /// Individual deviation of each phenotype (development, not inherited).
    pub noise: Vec<i16>,
}

/// The effect of a phenotype: `strength` at 1000, minus it at 0.
pub fn gene_effect(strength: i32, phenotype: u16) -> i32 {
    let d = i64::from(phenotype) - i64::from(ALLELE_MID);
    (i64::from(strength) * d / i64::from(ALLELE_MID)) as i32
}

impl Genome {
    /// Phenotype of gene `i`: the mean of its alleles plus the individual
    /// deviation, 0..=1000 (500 if the genome has no such gene).
    pub fn phenotype(&self, i: usize) -> u16 {
        let Some([a, b]) = self.alleles.get(i) else { return ALLELE_MID };
        let noise = i32::from(self.noise.get(i).copied().unwrap_or(0));
        ((i32::from(*a) + i32::from(*b)) / 2 + noise).clamp(0, i32::from(ALLELE_MAX)) as u16
    }

    /// The signed effect of the first gene with `effect` (0 if none).
    pub fn effect(&self, life: &LifeHistory, effect: GeneEffect) -> i32 {
        match life.gene(effect) {
            Some(i) => gene_effect(life.genes[i].strength, self.phenotype(i)),
            None => 0,
        }
    }

    /// [`Genome::effect`] rounded to whole units (sight: ±1 cell from a
    /// phenotype of 750 or 250 at strength 1).
    pub fn effect_rounded(&self, life: &LifeHistory, effect: GeneEffect) -> i32 {
        let Some(i) = life.gene(effect) else { return 0 };
        let d = i64::from(self.phenotype(i)) - i64::from(ALLELE_MID);
        let twice = 2 * i64::from(life.genes[i].strength) * d;
        ((twice + d.signum() * i64::from(ALLELE_MID)) / 1000) as i32
    }

    /// Phenotype of the first gene with `effect` (500 if none).
    pub fn trait_of(&self, life: &LifeHistory, effect: GeneEffect) -> u16 {
        life.gene(effect).map_or(ALLELE_MID, |i| self.phenotype(i))
    }

    /// A founder: alleles from the founder distribution.
    pub fn founder<R: Rng + ?Sized>(genes: &[Gene], rng: &mut R) -> Genome {
        let mut alleles = Vec::with_capacity(genes.len());
        for g in genes {
            let lo = u32::from(g.founder_mean.saturating_sub(g.founder_spread));
            let hi = u32::from(g.founder_mean.saturating_add(g.founder_spread).min(ALLELE_MAX));
            alleles.push([between(rng, lo, hi) as u16, between(rng, lo, hi) as u16]);
        }
        let noise = genes.iter().map(|g| draw_noise(g, rng)).collect();
        Genome { alleles, noise }
    }

    /// One allele of each gene, as passed on to a child (each of the two
    /// with even chance).
    pub fn gamete<R: Rng + ?Sized>(&self, genes: &[Gene], rng: &mut R) -> Vec<u16> {
        (0..genes.len())
            .map(|i| {
                let [a, b] = self.alleles.get(i).copied().unwrap_or([ALLELE_MID; 2]);
                if below(rng, 2) == 0 { a } else { b }
            })
            .collect()
    }

    /// A child of two parents: one allele from each, then mutation.
    pub fn child<R: Rng + ?Sized>(mother: &Genome, father: &Genome, genes: &[Gene], rng: &mut R) -> Genome {
        let from_mother = mother.gamete(genes, rng);
        let from_father = father.gamete(genes, rng);
        let mut alleles = Vec::with_capacity(genes.len());
        for (i, g) in genes.iter().enumerate() {
            alleles.push([mutate(g, from_mother[i], rng), mutate(g, from_father[i], rng)]);
        }
        let noise = genes.iter().map(|g| draw_noise(g, rng)).collect();
        Genome { alleles, noise }
    }
}

fn draw_noise<R: Rng + ?Sized>(g: &Gene, rng: &mut R) -> i16 {
    let n = u32::from(g.noise);
    (between(rng, 0, 2 * n) as i32 - n as i32) as i16
}

/// An allele as passed on: with the gene's chance it moves by up to its
/// mutation step either way (never by 0), within 0..=1000.
pub fn mutate<R: Rng + ?Sized>(g: &Gene, allele: u16, rng: &mut R) -> u16 {
    if g.mutation_step == 0 || !chance(rng, u32::from(g.mutation_permille)) {
        return allele;
    }
    let step = between(rng, 1, u32::from(g.mutation_step)) as i32;
    let signed = if below(rng, 2) == 0 { -step } else { step };
    (i32::from(allele) + signed).clamp(0, i32::from(ALLELE_MAX)) as u16
}

/// 1000 ‰ up to `from`, nothing from `to`, linear between.
fn fade((from, to): (u32, u32), need: u32) -> u32 {
    if need <= from {
        1000
    } else if need >= to {
        0
    } else {
        (u64::from(to - need) * 1000 / u64::from((to - from).max(1))) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_are_linear_around_the_middle() {
        assert_eq!(gene_effect(150, 500), 0);
        assert_eq!(gene_effect(150, 1000), 150);
        assert_eq!(gene_effect(150, 0), -150);
        assert_eq!(gene_effect(6, 750), 3);
        let g = Genome { alleles: vec![[300, 900]], noise: vec![-50] };
        assert_eq!(g.phenotype(0), 550);
        assert_eq!(g.phenotype(3), ALLELE_MID);
        let g = Genome { alleles: vec![[1000, 1000]], noise: vec![100] };
        assert_eq!(g.phenotype(0), 1000);
    }
}
