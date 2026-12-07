//! The indicators of a lab experiment (issue #16): numbers of one run taken
//! from the audit's own measures ([`Run`], [`Targets`]), so that the lab and
//! the audit count the same things the same way.

use super::checks::{Checks, hex};
use super::{Run, RunNumbers, Targets, run_one, targets};
use anyhow::Result;
use genesis_core::{DeathCause, TICKS_PER_YEAR, Tick, WorldConfig};
use genesis_view::text;

/// An indicator: its key (for the experiment file and the JSON), its name
/// for people and the decimals it is printed with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Indicator {
    pub key: String,
    pub label: String,
    pub places: usize,
}

/// Indicators before the deaths by cause.
const HEAD: &[(&str, &str, usize)] = &[
    ("alive_end", "живых в конце", 1),
    ("extinct", "вымерли (доля зёрен)", 2),
    ("founders_alive_end", "основателей живо в конце", 1),
    ("births", "рождений", 1),
    ("infant_mortality", "умерли до 1 года, % родившихся не позже чем за год до конца", 1),
    ("child_mortality", "умерли до 15 лет, % родившихся не позже чем за 15 лет до конца", 1),
    ("max_generation", "старшее поколение (0 — основатели)", 2),
    ("third_generation", "третье поколение родилось (доля зёрен)", 2),
    ("deaths", "смертей всего", 1),
];

/// Indicators after the deaths by cause.
const TAIL: &[(&str, &str, usize)] = &[
    ("old_age_age", "возраст смерти от старости, медиана, лет", 1),
    ("death_age", "возраст смерти, медиана, лет", 1),
    ("first_birth_age", "возраст матери при первых родах, лет", 1),
    ("birth_interval", "промежуток между родами (прежний ребёнок дожил до 2), лет", 2),
    ("conceptions", "зачатий", 1),
    ("miscarriages", "выкидышей", 1),
    ("maternal_deaths", "смертей матерей в родах", 1),
    ("critical", "время с критической нуждой, % времени агентов", 2),
    ("sick", "время болезни с признаками, % времени агентов", 2),
    ("infections", "заражений", 1),
];

/// Every indicator, in the order of the table.
pub fn all() -> Vec<Indicator> {
    let row = |&(key, label, places): &(&str, &str, usize)| Indicator { key: key.into(), label: label.into(), places };
    let causes = DeathCause::ALL.iter().map(|c| {
        let (key, name) = text::death_cause(*c);
        Indicator { key: format!("deaths.{key}"), label: format!("смертей: {name}"), places: 1 }
    });
    HEAD.iter().map(row).chain(causes).chain(TAIL.iter().map(row)).collect()
}

/// The value of indicator `key` in a run; `None` where the run has
/// nothing to measure (no deaths of old age, no child old enough).
fn value(key: &str, run: &Run, t: &Targets) -> Option<f64> {
    let l = &t.life;
    let share = |(n, died): (u32, u32)| (n > 0).then(|| f64::from(died) * 100.0 / f64::from(n));
    let mean = |(sum, n): (f64, u32)| (n > 0).then(|| sum / f64::from(n));
    if let Some(cause) = key.strip_prefix("deaths.") {
        let cause = DeathCause::ALL.into_iter().find(|c| text::death_cause(*c).0 == cause)?;
        return Some(run.years.iter().map(|a| a.deaths.get(&cause).copied().unwrap_or(0)).sum::<u32>().into());
    }
    let v = match key {
        "alive_end" => f64::from(if t.ended.is_some() { 0 } else { t.population }),
        "extinct" => f64::from(u8::from(t.ended.is_some())),
        "founders_alive_end" => f64::from(l.founders_alive(l.end.saturating_sub(1))),
        "births" => l.births.len() as f64,
        "infant_mortality" => return share(l.died_before(1)),
        "child_mortality" => return share(l.died_before(15)),
        "max_generation" => f64::from(l.max_generation),
        "third_generation" => f64::from(u8::from(l.third_generation())),
        "deaths" => f64::from(t.deaths),
        "old_age_age" => return run.health.median_age(Some(DeathCause::OldAge)),
        "death_age" => return run.health.median_age(None),
        "first_birth_age" => return mean(l.first_birth_ages()),
        "birth_interval" => return mean(l.intervals()),
        "conceptions" => f64::from(l.conceptions),
        "miscarriages" => f64::from(l.miscarriages),
        "maternal_deaths" => f64::from(l.maternal_deaths),
        "critical" => t.critical,
        "sick" => t.sick,
        "infections" => f64::from(t.infections.iter().sum::<u32>()),
        _ => return None,
    };
    Some(v)
}

/// One run measured.
#[derive(Clone, Debug)]
pub struct Measured {
    /// Values in the order of [`all`].
    pub values: Vec<Option<f64>>,
    /// Invariants broken while it lived (the first ones listed).
    pub violations: Vec<String>,
    pub violation_count: u64,
    /// Chain of the daily state hashes and the last state hash, hex.
    pub chain: String,
    pub last_hash: String,
    /// Ticks lived (fewer than asked when the population died out).
    pub ticks: Tick,
    /// Speed on this computer: not part of any result.
    pub ticks_per_sec: f64,
}

/// Lives `seed` for `ticks` ticks with `numbers` and measures it.
pub fn measure(seed: u64, ticks: Tick, base: &WorldConfig, feed: bool, numbers: &RunNumbers) -> Result<Measured> {
    let years = ticks.div_ceil(TICKS_PER_YEAR).max(1);
    let run = run_one(seed, years, ticks, base, feed, numbers)?;
    // `targets` reads whole years; a part of a year counts as one.
    let t = targets(&run, base);
    let values = all().iter().map(|i| value(&i.key, &run, &t)).collect();
    let Checks { violations, count, chain, last, .. } = run.checks.clone();
    Ok(Measured {
        values,
        violations,
        violation_count: count,
        chain: hex(&chain),
        last_hash: hex(&last),
        ticks: run.ended.unwrap_or(ticks),
        ticks_per_sec: run.ticks_per_sec,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_core::TICKS_PER_HOUR;
    use genesis_core::numbers::parse_assignment;

    #[test]
    fn keys_are_unique() {
        let all = all();
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| b.key != a.key), "{}", a.key);
        }
        assert!(all.iter().any(|i| i.key == "deaths.starvation"));
    }

    #[test]
    fn a_run_is_measured_the_same_twice_and_overrides_change_it() {
        let config = genesis_pack::mvp(1);
        let default = RunNumbers::default();
        let a = measure(3, TICKS_PER_HOUR, &config, false, &default).unwrap();
        let b = measure(3, TICKS_PER_HOUR, &config, false, &default).unwrap();
        assert_eq!((a.values.len(), a.violation_count), (all().len(), 0), "{:?}", a.violations);
        assert_eq!((&a.values, &a.chain, &a.last_hash, a.ticks), (&b.values, &b.chain, &b.last_hash, b.ticks));
        // The default numbers given as overrides are the default world.
        let same = RunNumbers::split(&[parse_assignment("brain.meal_gap=60").unwrap()]).unwrap();
        assert_eq!(same, default);
        let hungry = RunNumbers::split(&[parse_assignment("body.hunger_per_step=2000").unwrap()]).unwrap();
        let c = measure(3, TICKS_PER_HOUR, &config, false, &hungry).unwrap();
        assert_ne!(a.last_hash, c.last_hash);
    }
}
