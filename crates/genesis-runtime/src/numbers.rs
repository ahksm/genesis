//! The number registry as the shell uses it: the numbers of the core and
//! of the brain together, checked and split between the two.

use crate::passport::NumberOverride;
use genesis_core::WorldConfig;
use genesis_core::numbers::{self, NumberDef, Override, RuleNumbers, WORLD_NUMBERS, apply_world};

/// Every registry number a world run by a brain with `brain` numbers can
/// override: the core's first, then the brain's.
pub fn registry(brain: &[NumberDef]) -> Vec<NumberDef> {
    WORLD_NUMBERS.iter().chain(brain).copied().collect()
}

/// Overrides checked against the registry and split: the core's and the
/// brain's, each sorted by name, without values at their default.
pub fn split(brain: &[NumberDef], overrides: &[Override]) -> Result<(Vec<Override>, Vec<Override>), String> {
    let all = numbers::normalize(&registry(brain), overrides)?;
    Ok(all.into_iter().partition(|o| numbers::find(WORLD_NUMBERS, &o.name).is_some()))
}

/// The core's part of the overrides; the brain's are left out (for
/// reading a world without a brain).
pub fn world_part(overrides: &[Override]) -> Vec<Override> {
    overrides.iter().filter(|o| numbers::find(WORLD_NUMBERS, &o.name).is_some()).cloned().collect()
}

/// The core numbers of a world made with `config`: checks that the body
/// numbers among the overrides are those of the config (they were written
/// into it when the world was made) and returns the others.
pub fn world_numbers(config: &WorldConfig, overrides: &[Override]) -> Result<RuleNumbers, String> {
    let mut expected = config.clone();
    let numbers = apply_world(&world_part(overrides), &mut expected)?;
    if expected != *config {
        return Err("числа правил в паспорте мира не совпадают с настройками в журнале ввода".into());
    }
    Ok(numbers)
}

/// The record of the passport for these overrides.
pub fn passport_record(brain: &[NumberDef], overrides: &[Override]) -> Vec<NumberOverride> {
    let all = registry(brain);
    let mut out: Vec<NumberOverride> = overrides
        .iter()
        .map(|o| NumberOverride {
            name: o.name.clone(),
            value: o.value,
            default: numbers::find(&all, &o.name).map_or(0, |d| d.default),
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
