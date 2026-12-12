//! The number registry: numbers of the rules as named data.
//!
//! Each number has a name (`<area>.<name>`, lowercase), a default, the
//! range it may take, its units and the place in the documents its value
//! comes from. A world may override some of them; the overrides are a
//! separate record of the world passport, and a world without overrides
//! is the default world (its state hash is the one it always had).
//!
//! The registry is code, not part of the data packs: a pack is content
//! (species, diseases, climates) that is part of the config and of its
//! digest, while a registry number names a constant whose meaning is fixed
//! by the code that reads it. Putting the numbers into the catalog would
//! change the catalog digest, and so the state hash, of every world.
//!
//! Numbers of the core are listed in [`WORLD_NUMBERS`]. Those of a body
//! rule already in [`Physiology`](crate::Physiology) are written into the
//! config when a world is made; the others live in [`RuleNumbers`], kept
//! beside the world and folded into its config digest only when they
//! differ from the defaults. Brain numbers are listed by the brain itself.
//! All values are integers.

use crate::params::{NEED_MAX, WorldConfig};
use serde::{Deserialize, Serialize};

/// A named number of the rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberDef {
    /// `<area>.<name>`: `body.*` body rules, `food.*` food, `world.*` rules
    /// between agents and places, `brain.*` the brain.
    pub name: &'static str,
    pub default: i64,
    /// The values it may take (inclusive).
    pub min: i64,
    pub max: i64,
    /// Units, for people.
    pub unit: &'static str,
    /// What it is, in a few words.
    pub about: &'static str,
    /// Where the value comes from: a section of `docs/living-world.md` or
    /// a file of `docs/research/`.
    pub source: &'static str,
}

impl NumberDef {
    /// Checks that `value` is in range.
    pub fn check(&self, value: i64) -> Result<(), String> {
        if value < self.min || value > self.max {
            return Err(format!(
                "число «{}» должно быть от {} до {}, а задано {value} (единицы: {})",
                self.name, self.min, self.max, self.unit
            ));
        }
        Ok(())
    }
}

/// The value of a number in one world, other than its default.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Override {
    pub name: String,
    pub value: i64,
}

/// The number of `name` among `defs`.
pub fn find<'a>(defs: &'a [NumberDef], name: &str) -> Option<&'a NumberDef> {
    defs.iter().find(|d| d.name == name)
}

/// Error for a name no registry knows.
pub fn unknown(name: &str) -> String {
    format!("неизвестное число «{name}»; список чисел и их значений — в docs/living-world.md, «Реестр чисел»")
}

/// Parses `name=value` (the value an integer; `_` between digits allowed).
pub fn parse_assignment(text: &str) -> Result<Override, String> {
    let Some((name, value)) = text.split_once('=') else {
        return Err(format!("«{text}»: нужно имя=значение, например world.near_radius=0"));
    };
    let (name, value) = (name.trim(), value.trim());
    let digits = value.replace('_', "");
    let value: i64 = digits
        .parse()
        .map_err(|_| format!("«{text}»: значение числа «{name}» должно быть целым, а задано «{value}»"))?;
    Ok(Override { name: name.into(), value })
}

/// Checks overrides against `defs`: every name known, every value in
/// range, no name twice. Returns them sorted by name, without those equal
/// to the default (a world that sets a number to its default is the
/// default world).
pub fn normalize(defs: &[NumberDef], overrides: &[Override]) -> Result<Vec<Override>, String> {
    let mut out: Vec<Override> = Vec::with_capacity(overrides.len());
    for o in overrides {
        let def = find(defs, &o.name).ok_or_else(|| unknown(&o.name))?;
        def.check(o.value)?;
        if overrides.iter().filter(|x| x.name == o.name).count() > 1 {
            return Err(format!("число «{}» задано дважды", o.name));
        }
        if o.value != def.default {
            out.push(o.clone());
        }
    }
    out.sort();
    Ok(out)
}

const LIVING_WORLD_SCALE: &str = "docs/living-world.md, «Числа правил в метрах»";
const LIVING_WORLD_G: &str = "docs/living-world.md, «Известные несоответствия (G1–G3)»";
const KNAP: &str = "docs/design/material-culture.md, section 8.1 (assumed until fitted)";
const WORK: &str = "docs/design/material-culture.md, sections 8.2–8.3 (assumed until fitted)";
const DIG: &str = "docs/design/material-culture.md, section 8.5 (assumed: no published bare-hand rate)";
const ACT: &str = "docs/design/material-culture.md, sections 12.3–12.4 (assumed until fitted)";
const MATERIAL_CULTURE: &str = "docs/design/material-culture.md, section 7 (assumed until sourced)";

const BODY_REPRODUCTION: &str = "docs/body-reproduction.md";

/// A number of the endocrine rules (`crate::endocrine`): its source is
/// the section of the same name in `docs/body-reproduction.md`.
macro_rules! endo {
    ($name:literal, $default:expr, $min:expr, $max:expr, $unit:literal, $about:literal) => {
        NumberDef {
            name: $name,
            default: $default,
            min: $min,
            max: $max,
            unit: $unit,
            about: $about,
            source: BODY_REPRODUCTION,
        }
    };
}

/// Numbers of the core rules.
pub const WORLD_NUMBERS: &[NumberDef] = &[
    NumberDef {
        name: "body.energy_per_step",
        default: 150,
        min: 0,
        max: NEED_MAX as i64,
        unit: "ед. шкалы сил (1 000 000 — полные) за шаг",
        about: "силы, потраченные на шаг сверх бодрствования",
        source: LIVING_WORLD_SCALE,
    },
    NumberDef {
        name: "body.hunger_per_step",
        default: 0,
        min: 0,
        max: 100_000,
        unit: "ед. шкалы голода (1 000 000 — предел) за шаг",
        about: "голод от шага: цена ходьбы в еде (G1; в мире по умолчанию ходьба еды не стоит)",
        source: LIVING_WORLD_G,
    },
    NumberDef {
        name: "food.gather_permille",
        default: 1000,
        min: 1,
        max: 1000,
        unit: "‰ от шанса сбора вида",
        about: "доля удачных укусов растения: множитель шанса сбора каждого вида (G2)",
        source: LIVING_WORLD_G,
    },
    NumberDef {
        name: "world.near_radius",
        default: 1,
        min: 0,
        max: 4,
        unit: "участки (75 м), по большей из осей",
        about: "«рядом»: касание и заражение, тепло соседей, пара, кормление, ношение (G3)",
        source: LIVING_WORLD_G,
    },
    NumberDef {
        name: "body.hand_max_g",
        default: 3000,
        min: 0,
        max: 50_000,
        unit: "g, for an adult (scaled by body size)",
        about: "heaviest piece one hand can pick up and hold",
        source: MATERIAL_CULTURE,
    },
    endo!("body.balance_days", 60, 1, 365, "days", "energy balance is hunger smoothed over this many days"),
    endo!(
        "body.balance_lean",
        450,
        0,
        999,
        "‰ energy balance",
        "at or below it the reproductive axis is fully held back"
    ),
    endo!("body.balance_full", 800, 1, 1000, "‰ energy balance", "at or above it energy holds nothing back"),
    endo!("body.puberty_start_female", 9, 0, 30, "years", "a girl's puberty can begin from this age"),
    endo!("body.puberty_start_male", 10, 0, 30, "years", "a boy's puberty can begin from this age"),
    endo!("body.puberty_days", 1300, 100, 10_000, "days", "puberty takes this long in a well-fed, healthy body"),
    endo!("body.puberty_min_rate", 300, 0, 1000, "‰ of full speed", "speed of puberty in a fully lean body"),
    endo!(
        "body.spermarche",
        700,
        1,
        1000,
        "‰ of puberty",
        "a boy makes sperm (can father a child) from this point of puberty"
    ),
    endo!("body.founder_menarche", 16, 8, 30, "years", "age at which founders and added agents went through puberty"),
    endo!("body.follicular_days", 17, 8, 40, "days", "mean follicular phase, from menses to ovulation"),
    endo!("body.follicular_spread", 3, 0, 7, "days", "the follicular phase varies by up to this either way"),
    endo!("body.luteal_days", 12, 6, 20, "days", "luteal phase, from ovulation to the next menses"),
    endo!("body.ovulatory_at_menarche", 200, 0, 1000, "‰ of cycles", "share of ovulatory cycles just after menarche"),
    endo!(
        "body.ovulatory_ramp_days",
        1825,
        1,
        10_000,
        "days",
        "after menarche the ovulatory share reaches all cycles in this long"
    ),
    endo!(
        "body.lean_floor",
        500,
        0,
        1000,
        "‰",
        "luteal progesterone, conception and testosterone in a fully lean body"
    ),
    endo!(
        "body.conception_scale",
        1000,
        0,
        10_000,
        "‰ of the measured chance",
        "factor of the chance of conception per mating by day"
    ),
    endo!("body.menopause_years", 50, 30, 70, "years", "cycles stop at this age"),
    endo!("body.postpartum_days", 45, 0, 365, "days", "no cycle for at least this long after a birth"),
    endo!("body.suckling_days", 7, 1, 60, "days", "suckling is smoothed over this many days"),
    endo!("body.resume_lean", 450, 0, 1000, "‰ prolactin", "a fully lean mother's cycles return only below this"),
    endo!("body.resume_fed", 800, 0, 1000, "‰ prolactin", "a well-fed mother's cycles return below this"),
    NumberDef {
        name: "body.swing_mm_s",
        default: 6000,
        min: 0,
        max: 30_000,
        unit: "mm/s, for an adult (scaled by body size)",
        about: "speed of a full swing of a hammer stone",
        source: KNAP,
    },
    NumberDef {
        name: "body.strike_error_deg",
        default: 10,
        min: 0,
        max: 45,
        unit: "degrees",
        about: "largest error of the platform angle a blow lands at",
        source: KNAP,
    },
    NumberDef {
        name: "body.strike_error_pd_permille",
        default: 300,
        min: 0,
        max: 900,
        unit: "‰ of the aimed depth",
        about: "largest error of the platform depth a blow lands at",
        source: KNAP,
    },
    NumberDef {
        name: "matter.flake_k_milli",
        default: 5000,
        min: 1,
        max: 1_000_000,
        unit: "k × 1000 in V = k·PT³·tan(EPA)",
        about: "volume of a flake from its platform",
        source: KNAP,
    },
    NumberDef {
        name: "matter.fracture_factor",
        default: 100,
        min: 1,
        max: 1_000_000,
        unit: "blow energy per unit fracture energy of the new surface",
        about: "how much of a blow is lost before a flake comes off",
        source: KNAP,
    },
    NumberDef {
        name: "matter.cut_um_per_tick",
        default: 1000,
        min: 0,
        max: 100000,
        unit: "µm per tick (minute)",
        about: "groove depth one minute of cutting adds with a sharp edge",
        source: WORK,
    },
    NumberDef {
        name: "matter.sharp_um",
        default: 5,
        min: 1,
        max: 1000,
        unit: "µm of edge radius",
        about: "edges at or below it cut at the full rate; blunter ones slower in proportion",
        source: WORK,
    },
    NumberDef {
        name: "matter.cut_angle_limit_deg",
        default: 70,
        min: 1,
        max: 89,
        unit: "degrees",
        about: "edge angle up to which the angle does not slow cutting (about 70°: Key et al. 2016)",
        source: WORK,
    },
    NumberDef {
        name: "matter.edge_wear_permille",
        default: 100,
        min: 0,
        max: 1000,
        unit: "‰ of cutting ticks",
        about: "chance that a minute of cutting blunts the edge by 1 µm",
        source: WORK,
    },
    NumberDef {
        name: "body.break_force_n",
        default: 600,
        min: 0,
        max: 10000,
        unit: "N, for an adult (scaled by body size)",
        about: "force of both hands bending a stick over the knee",
        source: WORK,
    },
    NumberDef {
        name: "body.break_span_mm",
        default: 500,
        min: 1,
        max: 3000,
        unit: "mm",
        about: "longest span between the hands when bending a stick",
        source: WORK,
    },
    NumberDef {
        name: "food.dig_bare_permille",
        default: 1000,
        min: 0,
        max: 1000,
        unit: "‰ of the rate with a digging stick",
        about: "gathering rate of dug foods without a digging stick (1000: a stick changes nothing)",
        source: DIG,
    },
    NumberDef {
        name: "body.dig_stick_min_mm",
        default: 400,
        min: 1,
        max: 3000,
        unit: "mm",
        about: "shortest held piece of wood that digs as a stick",
        source: DIG,
    },
    NumberDef {
        name: "sight.act_error_deg",
        default: 15,
        min: 0,
        max: 45,
        unit: "degrees",
        about: "largest error of a watcher's judgement of the angle a blow landed at",
        source: ACT,
    },
    NumberDef {
        name: "sight.act_error_pd_permille",
        default: 500,
        min: 0,
        max: 900,
        unit: "‰ of the depth",
        about: "largest error of a watcher's judgement of the depth a blow landed at",
        source: ACT,
    },
    NumberDef {
        name: "body.skill_floor_permille",
        default: 300,
        min: 0,
        max: 1000,
        unit: "‰ of the novice error",
        about: "aiming error left after unlimited practice (1000: practice does nothing)",
        source: ACT,
    },
    NumberDef {
        name: "body.skill_half_blows",
        default: 200,
        min: 1,
        max: 1_000_000,
        unit: "blows",
        about: "blows struck that halve the aiming error above the floor",
        source: ACT,
    },
];

/// Core numbers that are not part of the config.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct RuleNumbers {
    /// Hunger added by a step (`body.hunger_per_step`).
    pub hunger_per_step: u32,
    /// Factor of every species' gathering chance, ‰ (`food.gather_permille`).
    pub gather_permille: u32,
    /// Chebyshev distance, patches, within which agents are «near»
    /// (`world.near_radius`).
    pub near_radius: i32,
    /// Heaviest piece an adult's hand holds, g (`body.hand_max_g`).
    pub hand_max_g: u32,
    /// Numbers of striking stone (`body.swing_mm_s`, `body.strike_error_*`,
    /// `matter.*`).
    pub knap: crate::knap::KnapNumbers,
    /// Numbers of cutting and breaking (`matter.cut_*`, `matter.sharp_um`,
    /// `matter.edge_wear_permille`, `body.break_*`).
    pub work: crate::work::WorkNumbers,
    /// Numbers of seeing acts and of practice (`sight.act_*`,
    /// `body.skill_*`).
    pub act: crate::act::ActNumbers,
    /// Gathering rate of dug foods without a stick, ‰
    /// (`food.dig_bare_permille`).
    pub dig_bare_permille: u32,
    /// Shortest held piece of wood that digs as a stick, mm
    /// (`body.dig_stick_min_mm`).
    pub dig_stick_min_mm: u32,
}

impl Default for RuleNumbers {
    fn default() -> Self {
        let d = |name| find(WORLD_NUMBERS, name).expect("registered").default;
        Self {
            hunger_per_step: d("body.hunger_per_step") as u32,
            gather_permille: d("food.gather_permille") as u32,
            near_radius: d("world.near_radius") as i32,
            hand_max_g: d("body.hand_max_g") as u32,
            knap: crate::knap::KnapNumbers {
                flake_k_milli: d("matter.flake_k_milli") as u32,
                fracture_factor: d("matter.fracture_factor") as u32,
                swing_mm_s: d("body.swing_mm_s") as u32,
                error_deg: d("body.strike_error_deg") as u32,
                error_pd_permille: d("body.strike_error_pd_permille") as u32,
            },
            work: crate::work::WorkNumbers {
                cut_um_per_tick: d("matter.cut_um_per_tick") as u32,
                sharp_um: d("matter.sharp_um") as u32,
                angle_limit_deg: d("matter.cut_angle_limit_deg") as u32,
                wear_permille: d("matter.edge_wear_permille") as u32,
                break_force_n: d("body.break_force_n") as u32,
                break_span_mm: d("body.break_span_mm") as u32,
            },
            act: crate::act::ActNumbers {
                see_error_deg: d("sight.act_error_deg") as u32,
                see_error_pd_permille: d("sight.act_error_pd_permille") as u32,
                skill_floor_permille: d("body.skill_floor_permille") as u32,
                skill_half_blows: d("body.skill_half_blows") as u32,
            },
            dig_bare_permille: d("food.dig_bare_permille") as u32,
            dig_stick_min_mm: d("body.dig_stick_min_mm") as u32,
        }
    }
}

/// Applies overrides of core numbers: those of the body rules to
/// `config.physiology`, the others to the returned [`RuleNumbers`].
/// Names not in [`WORLD_NUMBERS`] are an error; so are values out of
/// range.
pub fn apply_world(overrides: &[Override], config: &mut WorldConfig) -> Result<RuleNumbers, String> {
    let mut n = RuleNumbers::default();
    for o in overrides {
        let def = find(WORLD_NUMBERS, &o.name).ok_or_else(|| unknown(&o.name))?;
        def.check(o.value)?;
        // In range, so the casts are exact.
        let v = o.value;
        match def.name {
            "body.energy_per_step" => config.physiology.energy_per_step = v as u32,
            "body.hunger_per_step" => n.hunger_per_step = v as u32,
            "food.gather_permille" => n.gather_permille = v as u32,
            "world.near_radius" => n.near_radius = v as i32,
            "body.hand_max_g" => n.hand_max_g = v as u32,
            "body.swing_mm_s" => n.knap.swing_mm_s = v as u32,
            "body.strike_error_deg" => n.knap.error_deg = v as u32,
            "body.strike_error_pd_permille" => n.knap.error_pd_permille = v as u32,
            "matter.flake_k_milli" => n.knap.flake_k_milli = v as u32,
            "matter.fracture_factor" => n.knap.fracture_factor = v as u32,
            "matter.cut_um_per_tick" => n.work.cut_um_per_tick = v as u32,
            "matter.sharp_um" => n.work.sharp_um = v as u32,
            "matter.cut_angle_limit_deg" => n.work.angle_limit_deg = v as u32,
            "matter.edge_wear_permille" => n.work.wear_permille = v as u32,
            "body.break_force_n" => n.work.break_force_n = v as u32,
            "body.break_span_mm" => n.work.break_span_mm = v as u32,
            "sight.act_error_deg" => n.act.see_error_deg = v as u32,
            "sight.act_error_pd_permille" => n.act.see_error_pd_permille = v as u32,
            "body.skill_floor_permille" => n.act.skill_floor_permille = v as u32,
            "body.skill_half_blows" => n.act.skill_half_blows = v as u32,
            "food.dig_bare_permille" => n.dig_bare_permille = v as u32,
            "body.dig_stick_min_mm" => n.dig_stick_min_mm = v as u32,
            name if config.physiology.endocrine.set(name, v as u32) => {}
            _ => return Err(unknown(&o.name)),
        }
    }
    config.physiology.endocrine.check()?;
    Ok(n)
}

/// The values of the core numbers in a world (for `genesis info`).
pub fn world_values(config: &WorldConfig, n: &RuleNumbers) -> Vec<(&'static str, i64)> {
    let mut v = vec![
        ("body.energy_per_step", i64::from(config.physiology.energy_per_step)),
        ("body.hunger_per_step", i64::from(n.hunger_per_step)),
        ("food.gather_permille", i64::from(n.gather_permille)),
        ("world.near_radius", i64::from(n.near_radius)),
        ("body.hand_max_g", i64::from(n.hand_max_g)),
        ("body.swing_mm_s", i64::from(n.knap.swing_mm_s)),
        ("body.strike_error_deg", i64::from(n.knap.error_deg)),
        ("body.strike_error_pd_permille", i64::from(n.knap.error_pd_permille)),
        ("matter.flake_k_milli", i64::from(n.knap.flake_k_milli)),
        ("matter.fracture_factor", i64::from(n.knap.fracture_factor)),
        ("matter.cut_um_per_tick", i64::from(n.work.cut_um_per_tick)),
        ("matter.sharp_um", i64::from(n.work.sharp_um)),
        ("matter.cut_angle_limit_deg", i64::from(n.work.angle_limit_deg)),
        ("matter.edge_wear_permille", i64::from(n.work.wear_permille)),
        ("body.break_force_n", i64::from(n.work.break_force_n)),
        ("body.break_span_mm", i64::from(n.work.break_span_mm)),
        ("sight.act_error_deg", i64::from(n.act.see_error_deg)),
        ("sight.act_error_pd_permille", i64::from(n.act.see_error_pd_permille)),
        ("body.skill_floor_permille", i64::from(n.act.skill_floor_permille)),
        ("body.skill_half_blows", i64::from(n.act.skill_half_blows)),
        ("food.dig_bare_permille", i64::from(n.dig_bare_permille)),
        ("body.dig_stick_min_mm", i64::from(n.dig_stick_min_mm)),
    ];
    v.extend(config.physiology.endocrine.values());
    v
}
