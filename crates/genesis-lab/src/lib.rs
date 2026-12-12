//! The lab: tools that live worlds in memory and measure them, outside the
//! world's core. Floating point and the clock are fine here: nothing feeds
//! back into a world.
//!
//! - [`audit`]: the balance audit (`genesis bench --audit`), a report as a
//!   `String` that the same options reproduce byte for byte;
//! - [`calibrate`]: the numbers of the procedural ground
//!   (`genesis bench --calibrate-terrain`);
//! - [`experiment`]: variants × seeds → one table (`genesis lab run`);
//! - [`knap`]: the knapping bench (`genesis lab knap`);
//! - [`wood`]: the cutting and breaking bench (`genesis lab wood`);
//! - [`shelter`]: the shelter bench (`genesis lab shelter`);
//! - [`craft`]: the craft mind on a pebble patch (`genesis lab craft`).

pub mod audit;
pub mod calibrate;
pub mod craft;
pub mod experiment;
pub mod knap;
pub mod shelter;
pub mod wood;

use anyhow::{Result, bail};
use genesis_core::{Preset, WorldConfig};

/// The config of a world with the built-in pack: `preset` by key (`group`,
/// `pair`), `agents` (the preset's own when `None`), the branch `salt` and
/// a climate by id (the pack's default when `None`).
pub fn world_config(
    seed: u64,
    agents: Option<u32>,
    salt: u64,
    climate: Option<&str>,
    preset: &str,
) -> Result<WorldConfig> {
    let Some(preset) = Preset::by_key(preset) else {
        let known: Vec<&str> = Preset::ALL.iter().map(|p| p.key()).collect();
        bail!("нет пресета «{preset}»; есть: {}", known.join(", "));
    };
    let mut c = genesis_pack::try_base().map(|catalog| WorldConfig::new(seed, catalog))?.with_preset(preset);
    match (preset, agents) {
        (Preset::Pair, Some(n)) if n != 2 => {
            bail!("в пресете «{}» ровно два агента: уберите --agents или укажите 2", preset.name())
        }
        (_, Some(n)) => c.agent_count = n,
        _ => {}
    }
    c.rng_salt = salt;
    if let Some(id) = climate {
        if c.catalog.climate(id).is_none() {
            bail!("нет климата «{id}»; есть: {}", genesis_pack::climate_ids(&c.catalog).join(", "));
        }
        c.climate = id.to_string();
    }
    c.validate().map_err(anyhow::Error::msg)?;
    Ok(c)
}

/// Side of a patch of ground, metres.
pub const PATCH_M: i64 = 75;

/// A distance for a reader: «750 м», «1,2 км», «57 км».
pub fn distance(metres: i64) -> String {
    match metres.abs() {
        m if m < 1000 => format!("{m} м"),
        m if m < 10_000 => format!("{},{} км", m / 1000, m % 1000 / 100),
        m => format!("{} км", (m + 500) / 1000),
    }
}
