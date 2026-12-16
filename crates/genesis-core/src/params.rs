//! World configuration. Everything here is part of the run header and of
//! the state hash, so two runs with different settings never look alike.

use crate::catalog::Catalog;
use crate::time::CalendarStart;
use serde::{Deserialize, Serialize};

/// Full scale of a need or body value (hunger, thirst, energy, health).
pub const NEED_MAX: u32 = 1_000_000;

/// Normal core body temperature, milli-°C.
pub const CORE_NORMAL: i32 = 37_000;

/// Who starts a world. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    /// «Группа» (P3): `agent_count` adults of founder ages, women and men
    /// in turn (5 and 5 for 10).
    #[default]
    Group,
    /// «Пара основателей» (P1): one woman and one man of the catalog's pair
    /// ages, side by side near water.
    Pair,
    /// "Band" (P4): `agent_count` people of all ages with kin, pairs and
    /// a shared past, made from documented forager demography
    /// ([`crate::band`], `docs/presets.md`). The default of new worlds in
    /// the command line; [`WorldConfig::new`] keeps «Группа» so that the
    /// reference worlds of the tests stay as they were.
    Band,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::Group, Preset::Pair, Preset::Band];

    /// Preset id of the publication profile and the passport.
    pub fn id(self) -> &'static str {
        match self {
            Preset::Group => "P3",
            Preset::Pair => "P1",
            Preset::Band => "P4",
        }
    }

    /// Word of the command line (`--preset band|group|pair`).
    pub fn key(self) -> &'static str {
        match self {
            Preset::Group => "group",
            Preset::Pair => "pair",
            Preset::Band => "band",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Preset::Group => "Группа",
            Preset::Pair => "Пара основателей",
            Preset::Band => "Band",
        }
    }

    pub fn by_key(key: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.key() == key || p.id() == key)
    }
}

/// Where the untouched ground of the world comes from. Part of the stored
/// format and of the config digest: only append.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TerrainSpec {
    /// Ground made from the seed alone.
    Procedural(ProcParams),
    /// Ground read from a ground pack (`docs/pack-format.md`), bound to it
    /// by its hash; the shell reads the pack, the core checks every tile.
    Pack(PackSpec),
}

/// Which ground pack a world stands on. The hash decides: the id and the
/// version are for people and for the error texts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackSpec {
    /// Id of the pack (`pack.json`), e.g. `genesis.test-ground`.
    pub id: String,
    /// Version of the pack.
    pub version: u32,
    /// BLAKE3 of the pack's index (which holds the hash of every tile),
    /// lowercase hex: [`crate::ground_pack::pack_hash`].
    pub hash: String,
    /// Ground where the pack has no tile, and layers a tile lacks.
    pub fallback: Fallback,
}

/// What stands in for ground a pack does not hold. Part of the stored
/// format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fallback {
    /// The procedural ground of the world's seed with these numbers.
    Procedural(ProcParams),
    /// Dry bare land at one height (dm): no water, no plants.
    Flat { elevation_dm: i32 },
}

impl Default for TerrainSpec {
    fn default() -> Self {
        TerrainSpec::Procedural(ProcParams::default())
    }
}

/// Numbers of the procedural ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcParams {
    /// Ground at or below this height (dm) is a basin that can hold water.
    pub water_level_dm: i32,
    /// How rugged the ground is, ‰ of the noise: it sets how often a step
    /// drops far enough to fall.
    pub rugged_permille: u16,
}

impl Default for ProcParams {
    fn default() -> Self {
        Self { water_level_dm: 300, rugged_permille: 790 }
    }
}

/// Settings fixed when a world is created.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldConfig {
    /// Seed of the world. The same seed gives the same terrain and agents.
    pub seed: u64,
    /// Branch salt: a branch of a world keeps its seed and changes the salt.
    pub rng_salt: u64,
    /// Where the ground comes from. The world has no edge: it is made
    /// chunk by chunk around the agents. One patch is 75 × 75 m.
    pub terrain: TerrainSpec,
    /// Who starts the world.
    pub preset: Preset,
    /// Number of agents created at the start (2 for [`Preset::Pair`], the
    /// band's size for [`Preset::Band`]).
    pub agent_count: u32,
    /// How far agents see in daylight, in patches (Chebyshev distance).
    pub sight_radius: u8,
    /// Calendar date and hour of tick 0.
    pub start: CalendarStart,
    /// Id of the climate preset in the catalog.
    pub climate: String,
    pub physiology: Physiology,
    /// The content the world is made of (data packs, parsed).
    pub catalog: Catalog,
    /// The animals of the world: the table of their populations, by hash
    /// (`crate::fauna`). `None`: a world without animals.
    pub animals: Option<crate::fauna::AnimalsRef>,
}

impl WorldConfig {
    /// The default world: the preset «Группа» of 10 agents on procedural
    /// ground, starting on 1 April at 06:00, in the catalog's first climate.
    pub fn new(seed: u64, catalog: Catalog) -> Self {
        let climate = catalog.climates.first().map(|c| c.id.clone()).unwrap_or_default();
        Self {
            seed,
            rng_salt: 0,
            terrain: TerrainSpec::default(),
            preset: Preset::Group,
            agent_count: 10,
            sight_radius: 4,
            start: CalendarStart::default(),
            climate,
            physiology: Physiology::default(),
            catalog,
            animals: None,
        }
    }

    /// The same settings with another preset (two agents for the pair,
    /// [`crate::band::BAND_SIZE`] for the band).
    pub fn with_preset(mut self, preset: Preset) -> Self {
        self.preset = preset;
        match preset {
            Preset::Pair => self.agent_count = 2,
            Preset::Band => self.agent_count = crate::band::BAND_SIZE,
            Preset::Group => {}
        }
        self
    }

    /// Checks limits the core relies on.
    pub fn validate(&self) -> Result<(), String> {
        let ground = match &self.terrain {
            TerrainSpec::Procedural(ground) => Some(ground),
            TerrainSpec::Pack(pack) => {
                let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
                if pack.id.is_empty() || pack.hash.len() != 64 || !pack.hash.chars().all(hex) {
                    return Err("у пакета местности должны быть имя и хеш (64 шестнадцатеричные цифры)".into());
                }
                match &pack.fallback {
                    Fallback::Procedural(ground) => Some(ground),
                    Fallback::Flat { elevation_dm } if !(-100_000..=100_000).contains(elevation_dm) => {
                        return Err("высота ровной земли вне пакета должна быть от −10 до 10 км".into());
                    }
                    Fallback::Flat { .. } => None,
                }
            }
        };
        if let Some(ground) = ground
            && (!(-100_000..=100_000).contains(&ground.water_level_dm) || ground.rugged_permille > 10_000)
        {
            return Err("уровень воды должен быть от −10 до 10 км, изрезанность не больше 10 000 ‰".into());
        }
        if let Some(animals) = &self.animals {
            let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
            if !matches!(self.terrain, TerrainSpec::Pack(_)) {
                return Err("animals live only on the ground of a pack".into());
            }
            if animals.hash.len() != 64 || !animals.hash.chars().all(hex) {
                return Err("the animals' table needs a hash (64 hexadecimal digits)".into());
            }
        }
        if self.agent_count == 0 || self.agent_count > 10_000 {
            return Err("число агентов должно быть от 1 до 10 000".into());
        }
        if self.preset == Preset::Pair && self.agent_count != 2 {
            return Err("у пресета «Пара основателей» ровно два агента".into());
        }
        if self.preset == Preset::Band && !(crate::band::BAND_MIN..=crate::band::BAND_MAX).contains(&self.agent_count) {
            return Err(format!("a band has {} to {} people", crate::band::BAND_MIN, crate::band::BAND_MAX));
        }
        if self.sight_radius == 0 || self.sight_radius > 16 {
            return Err("дальность зрения должна быть от 1 до 16 участков".into());
        }
        self.start.validate()?;
        self.catalog.validate()?;
        if self.catalog.climate(&self.climate).is_none() {
            return Err(format!("в каталоге нет климата «{}»", self.climate));
        }
        self.physiology.validate().map_err(String::from)
    }
}

/// Body rules, per tick (one simulated minute). Scales use [`NEED_MAX`];
/// temperatures are deci-°C, the core temperature milli-°C.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Physiology {
    /// Hunger growth: from full to starving in about three days.
    pub hunger_per_tick: u32,
    /// Thirst growth: from quenched to parched in about one day.
    pub thirst_per_tick: u32,
    /// Energy spent while awake: about 18 hours from rested to exhausted.
    pub energy_awake_per_tick: u32,
    /// Energy spent while resting awake (lying down).
    pub energy_rest_per_tick: u32,
    /// Extra energy spent on a step.
    pub energy_per_step: u32,
    /// Extra energy spent per decimetre climbed.
    pub energy_per_dm_climb: u32,
    /// Extra energy spent on a step into water (wading).
    pub energy_per_wading_step: u32,
    /// Energy restored while asleep: about 8 hours to full.
    pub energy_asleep_per_tick: u32,
    /// Health lost per tick while starving (hunger at maximum).
    pub health_loss_starving: u32,
    /// Health lost per tick while parched (thirst at maximum).
    pub health_loss_parched: u32,
    /// Health lost per tick while exhausted (energy at zero).
    pub health_loss_exhausted: u32,
    /// Health restored per tick when no need is critical, the agent is not
    /// ill and no wound bleeds.
    pub health_regen: u32,
    /// Hunger removed by one unit of operator food.
    pub hunger_relief_per_unit: u32,
    /// Thirst removed by one tick of drinking.
    pub thirst_relief_per_tick: u32,
    /// Thirst removed by one tick of eating snow, ‰ of drinking.
    pub snow_relief_permille: u32,
    /// A need above this value is critical.
    pub critical_level: u32,
    /// An agent below this energy wakes up only for an emergency.
    pub wake_energy: u32,

    /// Felt temperature of comfort for an adult, deci-°C.
    pub comfort_low: i16,
    pub comfort_high: i16,
    /// Cold below the comfort band that shivering makes up for, deci-°C.
    pub cold_cover: u16,
    /// Heat above the band that sweating makes up for, deci-°C.
    pub heat_cover: u16,
    /// Extra hunger per tick for each deci-°C of cold (shivering).
    pub hunger_per_cold: u32,
    /// Extra thirst per tick for each deci-°C of heat (sweat).
    pub thirst_per_heat: u32,
    /// Core change per tick for each °C of cold or heat not made up, milli-°C.
    pub core_cool_per_degree: u32,
    pub core_heat_per_degree: u32,
    /// Core change per tick back towards normal in comfort, milli-°C.
    pub core_recover: u32,
    /// Core temperatures, milli-°C: below `hypothermia` and above
    /// `heatstroke` health is lost; beyond the `_death` values the agent dies.
    pub hypothermia: i32,
    pub hypothermia_death: i32,
    pub heatstroke: i32,
    pub heatstroke_death: i32,
    /// Health lost per tick for each 0.1 °C of core beyond the limits.
    pub health_loss_per_cold: u32,
    pub health_loss_per_heat: u32,
    /// What changes the felt temperature, deci-°C.
    pub felt_rain: i16,
    pub felt_wading: i16,
    pub felt_wind: i16,
    pub felt_snow_chill: i16,
    pub felt_per_neighbour: i16,
    pub felt_huddle_max: i16,
    pub felt_moving: i16,
    /// A wet body dries by this much per tick (‰), plus 1 ‰ per 3 °C of air.
    pub dry_per_tick: u16,

    /// Falls: a step down at least `fall_drop` dm, in light below
    /// `fall_light` or with energy below `fall_energy`, injures with chance
    /// `fall_chance` ‰; the severity (‰) is drawn from `fall_severity`.
    pub fall_drop: u16,
    pub fall_light: u16,
    pub fall_energy: u32,
    pub fall_chance: u16,
    pub fall_severity: (u16, u16),
    /// Days an injury of severity 0 and of severity 1000 takes to heal
    /// (twice as fast asleep or resting, slower when hungry or infected).
    pub heal_days: (u16, u16),
    /// Chance that a step fails with a fresh injury of severity 1000, ‰.
    pub injury_stumble: u16,
    /// Health lost per tick by a fresh injury of severity 1000; an injury
    /// bleeds only while its severity is above half.
    pub injury_bleed: u32,
    /// An injured agent that walks more steps than this in a day has not
    /// rested its wound that day (it may get infected).
    pub wound_rest_steps: u16,
    /// Ages of the founders and of agents the operator adds, years (inclusive).
    pub founder_age: (u16, u16),
    /// Numbers of the hormones (`crate::endocrine`, registry `body.*`).
    pub endocrine: crate::endocrine::EndocrineNumbers,
    /// For each year past 45: maximum health lost, and frailty gained (‰).
    pub senescence_health: u32,
    pub senescence_frailty: u16,
}

impl Default for Physiology {
    fn default() -> Self {
        Self {
            hunger_per_tick: 231,
            thirst_per_tick: 694,
            energy_awake_per_tick: 926,
            energy_rest_per_tick: 350,
            energy_per_step: 150,
            energy_per_dm_climb: 40,
            energy_per_wading_step: 400,
            energy_asleep_per_tick: 2_083,
            health_loss_starving: 90,
            health_loss_parched: 694,
            health_loss_exhausted: 200,
            health_regen: 50,
            hunger_relief_per_unit: 25_000,
            thirst_relief_per_tick: 100_000,
            snow_relief_permille: 250,
            critical_level: 800_000,
            wake_energy: 200_000,
            comfort_low: 150,
            comfort_high: 280,
            cold_cover: 200,
            heat_cover: 80,
            hunger_per_cold: 1,
            thirst_per_heat: 6,
            core_cool_per_degree: 2,
            core_heat_per_degree: 3,
            core_recover: 15,
            hypothermia: 35_000,
            hypothermia_death: 28_000,
            heatstroke: 39_500,
            heatstroke_death: 42_000,
            health_loss_per_cold: 15,
            health_loss_per_heat: 30,
            felt_rain: 30,
            felt_wading: 50,
            felt_wind: 30,
            felt_snow_chill: 50,
            felt_per_neighbour: 15,
            felt_huddle_max: 45,
            felt_moving: 20,
            dry_per_tick: 4,
            fall_drop: 30,
            fall_light: 300,
            fall_energy: 150_000,
            fall_chance: 10,
            fall_severity: (150, 900),
            heal_days: (3, 28),
            injury_stumble: 300,
            injury_bleed: 40,
            wound_rest_steps: 120,
            founder_age: (16, 35),
            endocrine: crate::endocrine::EndocrineNumbers::default(),
            senescence_health: 8_000,
            senescence_frailty: 25,
        }
    }
}

impl Physiology {
    pub fn validate(&self) -> Result<(), &'static str> {
        let all = [
            self.hunger_per_tick,
            self.thirst_per_tick,
            self.energy_awake_per_tick,
            self.energy_rest_per_tick,
            self.energy_per_step,
            self.energy_per_dm_climb,
            self.energy_per_wading_step,
            self.energy_asleep_per_tick,
            self.health_loss_starving,
            self.health_loss_parched,
            self.health_loss_exhausted,
            self.health_regen,
            self.hunger_relief_per_unit,
            self.thirst_relief_per_tick,
            self.critical_level,
            self.wake_energy,
            self.hunger_per_cold * 1000,
            self.thirst_per_heat * 1000,
            self.health_loss_per_cold * 100,
            self.health_loss_per_heat * 100,
        ];
        if all.iter().any(|v| *v > NEED_MAX) {
            return Err("параметры тела не могут превышать шкалу 1 000 000");
        }
        if self.snow_relief_permille > 1000 || self.dry_per_tick > 1000 {
            return Err("доли задаются в промилле (0–1000)");
        }
        if self.comfort_low >= self.comfort_high {
            return Err("нижняя граница удобной температуры должна быть ниже верхней");
        }
        if !(self.hypothermia_death < self.hypothermia
            && self.hypothermia < CORE_NORMAL
            && CORE_NORMAL < self.heatstroke
            && self.heatstroke < self.heatstroke_death)
        {
            return Err("пороги температуры тела должны идти по возрастанию вокруг 37 °C");
        }
        if self.core_cool_per_degree > 1000 || self.core_heat_per_degree > 1000 || self.core_recover > 1000 {
            return Err("температура тела меняется не больше чем на 1 °C за такт");
        }
        let range = |r: (u16, u16), max: u16| r.0 <= r.1 && r.1 <= max;
        if self.fall_chance > 1000
            || self.injury_stumble > 1000
            || self.fall_light > 1000
            || self.senescence_frailty > 1000
            || !range(self.fall_severity, 1000)
        {
            return Err("шансы падения, тяжесть травм и слабость задаются в промилле (0–1000)");
        }
        if !range(self.heal_days, 365) || self.heal_days.1 == 0 {
            return Err("рана заживает от 0 до 365 дней, тяжёлая — хотя бы день");
        }
        if !range(self.founder_age, 120) {
            return Err("возраст новых агентов — от меньшего к большему, не больше 120 лет");
        }
        if self.fall_energy > NEED_MAX || self.injury_bleed > NEED_MAX || self.senescence_health > NEED_MAX / 100 {
            return Err("параметры тела не могут превышать шкалу 1 000 000");
        }
        self.endocrine.check()
    }
}
