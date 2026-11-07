//! World configuration. Everything here is part of the run header and of
//! the state hash, so two runs with different settings never look alike.

use serde::{Deserialize, Serialize};

/// Full scale of a need or body value (hunger, thirst, energy, health).
pub const NEED_MAX: u32 = 1_000_000;

/// Settings fixed when a world is created.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldConfig {
    /// Seed of the world. The same seed gives the same terrain and agents.
    pub seed: u64,
    /// Branch salt: a branch of a world keeps its seed and changes the salt.
    pub rng_salt: u64,
    /// Map width in cells. One cell is about one metre.
    pub width: u32,
    /// Map height in cells.
    pub height: u32,
    /// Number of agents created at the start.
    pub agent_count: u32,
    /// How far agents see, in cells (Chebyshev distance).
    pub sight_radius: u8,
    /// Share of the map covered by water, in per cent.
    pub water_percent: u8,
    pub physiology: Physiology,
}

impl WorldConfig {
    /// A small world for the first experiments: 10 agents on 128 × 128 cells.
    pub fn mvp(seed: u64) -> Self {
        Self {
            seed,
            rng_salt: 0,
            width: 128,
            height: 128,
            agent_count: 10,
            sight_radius: 4,
            water_percent: 10,
            physiology: Physiology::default(),
        }
    }

    /// Checks limits the core relies on.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(16..=4096).contains(&self.width) || !(16..=4096).contains(&self.height) {
            return Err("размер карты должен быть от 16 до 4096 клеток");
        }
        if self.agent_count == 0 || self.agent_count > 10_000 {
            return Err("число агентов должно быть от 1 до 10 000");
        }
        if self.sight_radius == 0 || self.sight_radius > 16 {
            return Err("дальность зрения должна быть от 1 до 16 клеток");
        }
        if !(1..=60).contains(&self.water_percent) {
            return Err("доля воды должна быть от 1 до 60 %");
        }
        self.physiology.validate()
    }
}

/// Body rules, per tick (one simulated minute). Scales use [`NEED_MAX`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Physiology {
    /// Hunger growth: from full to starving in about three days.
    pub hunger_per_tick: u32,
    /// Thirst growth: from quenched to parched in about one day.
    pub thirst_per_tick: u32,
    /// Energy spent while awake: about 18 hours from rested to exhausted.
    pub energy_awake_per_tick: u32,
    /// Extra energy spent on a step.
    pub energy_per_step: u32,
    /// Extra energy spent per decimetre climbed.
    pub energy_per_dm_climb: u32,
    /// Energy restored while asleep: about 8 hours to full.
    pub energy_asleep_per_tick: u32,
    /// Health lost per tick while starving (hunger at maximum).
    pub health_loss_starving: u32,
    /// Health lost per tick while parched (thirst at maximum).
    pub health_loss_parched: u32,
    /// Health lost per tick while exhausted (energy at zero).
    pub health_loss_exhausted: u32,
    /// Health restored per tick when no need is critical.
    pub health_regen: u32,
    /// Hunger removed by eating one unit of food.
    pub hunger_relief_per_unit: u32,
    /// Thirst removed by one tick of drinking.
    pub thirst_relief_per_tick: u32,
    /// Ticks for a plant cell to regrow one unit of food at 100 % growth.
    pub regrow_ticks_per_unit: u32,
    /// A need above this value is critical.
    pub critical_level: u32,
    /// An agent below this energy wakes up only for an emergency.
    pub wake_energy: u32,
}

impl Default for Physiology {
    fn default() -> Self {
        Self {
            hunger_per_tick: 231,
            thirst_per_tick: 694,
            energy_awake_per_tick: 926,
            energy_per_step: 150,
            energy_per_dm_climb: 40,
            energy_asleep_per_tick: 2_083,
            health_loss_starving: 116,
            health_loss_parched: 694,
            health_loss_exhausted: 200,
            health_regen: 50,
            hunger_relief_per_unit: 25_000,
            thirst_relief_per_tick: 100_000,
            regrow_ticks_per_unit: 90,
            critical_level: 800_000,
            wake_energy: 200_000,
        }
    }
}

impl Physiology {
    pub fn validate(&self) -> Result<(), &'static str> {
        let all = [
            self.hunger_per_tick,
            self.thirst_per_tick,
            self.energy_awake_per_tick,
            self.energy_per_step,
            self.energy_per_dm_climb,
            self.energy_asleep_per_tick,
            self.health_loss_starving,
            self.health_loss_parched,
            self.health_loss_exhausted,
            self.health_regen,
            self.hunger_relief_per_unit,
            self.thirst_relief_per_tick,
            self.critical_level,
            self.wake_energy,
        ];
        if all.iter().any(|v| *v > NEED_MAX) {
            return Err("параметры тела не могут превышать шкалу 1 000 000");
        }
        if self.regrow_ticks_per_unit == 0 {
            return Err("скорость роста еды должна быть больше нуля");
        }
        Ok(())
    }
}
