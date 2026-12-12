//! The numbers of mind v1 in the registry (`brain.v1.*`): every weight,
//! cost, prior and set point of the drives is a named number the lab can
//! change with `--set`, as v0's numbers are (`docs/design/mind-v1.md`,
//! 7.3). Mind v1 also runs v0's learning about food (taste and aversion),
//! so v0's numbers are part of its registry too.

use crate::v0;
use genesis_core::TICKS_PER_DAY;
use genesis_core::numbers::{self, NumberDef, Override};
use std::sync::LazyLock;

const SOURCE: &str = "docs/design/mind-v1.md, 6.1 (homeostatic drive) and 7 (numbers of mind v1)";

/// A number of mind v1: name, default, range, unit, what it is.
const fn def(
    name: &'static str,
    default: i64,
    min: i64,
    max: i64,
    unit: &'static str,
    about: &'static str,
) -> NumberDef {
    NumberDef { name, default, min, max, unit, about, source: SOURCE }
}

/// The numbers of mind v1 itself.
pub const OWN: &[NumberDef] = &[
    def("brain.v1.weight_thirst", 1000, 0, 4000, "‰", "weight of the thirst deviation in the drive"),
    def("brain.v1.weight_hunger", 1000, 0, 4000, "‰", "weight of the hunger deviation in the drive"),
    def("brain.v1.weight_fatigue", 1000, 0, 4000, "‰", "weight of the fatigue (energy spent) deviation in the drive"),
    def("brain.v1.weight_heat", 500, 0, 4000, "‰", "weight of the heat deviation (core or skin too warm) in the drive"),
    def("brain.v1.weight_cold", 500, 0, 4000, "‰", "weight of the cold deviation (core or skin too cool) in the drive"),
    def("brain.v1.weight_pain", 500, 0, 4000, "‰", "weight of pain in the drive"),
    def("brain.v1.weight_malaise", 500, 0, 4000, "‰", "weight of malaise in the drive"),
    def(
        "brain.v1.weight_empathy",
        500,
        0,
        4000,
        "‰",
        "weight of empathic distress in the drive: as pain's, because seeing another in pain engages the affective part of one's own pain network (Singer et al. 2004, Science 303:1157; Lamm, Decety & Singer 2011)",
    ),
    def(
        "brain.v1.drive_exponent",
        2,
        1,
        2,
        "power",
        "the drive is the sum of weighted deviations to this power: 2 convex (Keramati & Gutkin 2014), 1 linear",
    ),
    def(
        "brain.v1.discount_half",
        120,
        1,
        TICKS_PER_DAY as i64,
        "ticks (minutes)",
        "a gain this far ahead counts half (hyperbolic discounting of delay)",
    ),
    def(
        "brain.v1.time_cost",
        1000,
        0,
        1_000_000,
        "drive units per tick",
        "opportunity cost of a tick of a meal, a drink or sleep: it stops when the next tick gains less (marginal value theorem)",
    ),
    def(
        "brain.v1.hysteresis",
        3000,
        0,
        1_000_000,
        "drive units",
        "another option must be worth this much more than the one under way to replace it (commitment)",
    ),
    def(
        "brain.v1.dark_sleepiness",
        100,
        0,
        1000,
        "‰ of the fatigue scale",
        "amplitude of the circadian process: the felt sleep pressure is raised by this much in the dark and lowered by as much in daylight (two-process model, a = 0.10 of the homeostatic range: Daan, Beersma & Borbély 1984, as parametrised by Skeldon, Dijk & Derks 2014; wake promoted by day: Edgar, Dement & Fuller 1993)",
    ),
    def(
        "brain.v1.sleep_onset",
        20,
        0,
        600,
        "ticks (minutes)",
        "time lost falling asleep, charged at the time cost when it lies down",
    ),
    def(
        "brain.v1.prior_drink",
        100_000,
        1,
        1_000_000,
        "thirst units per tick",
        "expected thirst relief of a tick of drinking, before any is felt",
    ),
    def(
        "brain.v1.prior_snow",
        30_000,
        1,
        1_000_000,
        "thirst units per tick",
        "expected thirst relief of a tick of eating snow, before any is felt",
    ),
    def(
        "brain.v1.prior_sleep",
        2_000,
        1,
        1_000_000,
        "energy units per tick",
        "expected energy regained per tick of sleep, before any is felt",
    ),
    def(
        "brain.v1.prior_thirst_drift",
        700,
        0,
        1_000_000,
        "thirst units per tick",
        "expected growth of thirst per tick, before any is felt",
    ),
    def(
        "brain.v1.prior_hunger_drift",
        250,
        0,
        1_000_000,
        "hunger units per tick",
        "expected growth of hunger per tick, before any is felt",
    ),
    def(
        "brain.v1.learn_shift",
        5,
        0,
        16,
        "shift",
        "learning rate of the body model (rates of drinking, sleep, growth of needs) is 1 / 2^shift",
    ),
    def(
        "brain.v1.search_hope",
        400,
        0,
        1000,
        "‰",
        "expected chance that a region not seen lately holds what is looked for",
    ),
    def(
        "brain.v1.search_meal",
        20,
        1,
        10_000,
        "units of food",
        "the meal it hopes to find when it looks for food, before it has had a meal (then: the meals it had, learned)",
    ),
    def(
        "brain.v1.company",
        2000,
        0,
        1_000_000,
        "drive units",
        "value of keeping with the others when no need is worth acting on (social baseline)",
    ),
    def(
        "brain.v1.episodes",
        32,
        1,
        256,
        "episodes",
        "episodes an agent's memory holds; when full the least retained is overwritten (the design allows 256; only hurts are written yet, a few a year)",
    ),
    def(
        "brain.v1.empathy",
        500,
        0,
        1000,
        "‰",
        "share of the distress it perceives in someone (pain, illness, hunger it infers) that it feels as its own, toward the closest (kin, or the one it spent most time near), scaled by the sociability gene (‰ of 500) and by closeness; also the weight of what it learns by seeing others hurt (observational fear grows with the observer's empathy: Olsson, Nearing & Phelps 2007). No measured size: half, and the sensitivity is reported",
    ),
    def(
        "brain.v1.disgust",
        500,
        0,
        1000,
        "‰",
        "share of the malaise it sees in someone's signs of illness that it feels as the cost of going near them (the behavioural immune system: Schaller & Park 2011), raised by its own malaise (felt vulnerability) and scaled by the fearfulness gene (‰ of 500). No measured size: half, and the sensitivity is reported",
    ),
    def("brain.v1.core_set_point", 370, 340, 400, "deci-°C", "set point of the core temperature"),
    def("brain.v1.fever_shift", 15, 0, 50, "deci-°C", "a fever raises the core set point by this much"),
    def(
        "brain.v1.core_scale",
        40,
        1,
        1000,
        "‰ per deci-°C",
        "deviation of the thermal drive per tenth of a degree of core",
    ),
    def("brain.v1.skin_low", 150, -400, 400, "deci-°C", "the skin feels comfortable from this felt temperature"),
    def("brain.v1.skin_high", 280, -400, 500, "deci-°C", "up to this felt temperature"),
    def(
        "brain.v1.skin_scale",
        3,
        0,
        1000,
        "‰ per deci-°C",
        "deviation of the thermal drive per tenth of a degree of skin outside comfort",
    ),
    def(
        "brain.v1.thermal_relief",
        300,
        0,
        1000,
        "‰",
        "share of a thermal deviation it expects a cool place, or company and moving, to take away within the thermal time, before it has tried (then: what they took away, learned)",
    ),
    def("brain.v1.thermal_time", 30, 1, 600, "ticks (minutes)", "how long it expects that to take"),
    def(
        "brain.v1.bad_water_cost",
        150_000,
        0,
        10_000_000,
        "drive units",
        "expected cost of drinking where drinking made it sick",
    ),
];

/// Every number of mind v1: v0's (its learning about food), then its own.
pub static NUMBERS: LazyLock<Vec<NumberDef>> = LazyLock::new(|| v0::NUMBERS.iter().chain(OWN).copied().collect());

/// Values of [`OWN`] the mind runs with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct V1Numbers {
    /// By [`crate::Need`] order: thirst, hunger, fatigue, heat, cold, pain, malaise.
    pub weight: [i64; 8],
    pub exponent: u32,
    pub discount_half: i64,
    pub time_cost: i64,
    pub hysteresis: i64,
    pub dark_sleepiness: i64,
    pub sleep_onset: i64,
    pub prior_drink: i64,
    pub prior_snow: i64,
    pub prior_sleep: i64,
    pub prior_thirst_drift: i64,
    pub prior_hunger_drift: i64,
    pub learn_shift: u32,
    pub search_hope: i64,
    pub search_meal: i64,
    pub company: i64,
    pub core_set_point: i64,
    pub fever_shift: i64,
    pub core_scale: i64,
    pub skin_low: i64,
    pub skin_high: i64,
    pub skin_scale: i64,
    pub thermal_relief: i64,
    pub thermal_time: i64,
    pub bad_water_cost: i64,
    pub episodes: i64,
    pub empathy: i64,
    pub disgust: i64,
}

impl Default for V1Numbers {
    fn default() -> Self {
        Self::from_values(&|name| numbers::find(OWN, name).map_or(0, |d| d.default))
    }
}

impl V1Numbers {
    fn from_values(v: &dyn Fn(&str) -> i64) -> Self {
        let w = |n: &str| v(&format!("brain.v1.weight_{n}"));
        Self {
            weight: [
                w("thirst"),
                w("hunger"),
                w("fatigue"),
                w("heat"),
                w("cold"),
                w("pain"),
                w("malaise"),
                w("empathy"),
            ],
            exponent: v("brain.v1.drive_exponent") as u32,
            discount_half: v("brain.v1.discount_half"),
            time_cost: v("brain.v1.time_cost"),
            hysteresis: v("brain.v1.hysteresis"),
            dark_sleepiness: v("brain.v1.dark_sleepiness"),
            sleep_onset: v("brain.v1.sleep_onset"),
            prior_drink: v("brain.v1.prior_drink"),
            prior_snow: v("brain.v1.prior_snow"),
            prior_sleep: v("brain.v1.prior_sleep"),
            prior_thirst_drift: v("brain.v1.prior_thirst_drift"),
            prior_hunger_drift: v("brain.v1.prior_hunger_drift"),
            learn_shift: v("brain.v1.learn_shift") as u32,
            search_hope: v("brain.v1.search_hope"),
            search_meal: v("brain.v1.search_meal"),
            company: v("brain.v1.company"),
            core_set_point: v("brain.v1.core_set_point"),
            fever_shift: v("brain.v1.fever_shift"),
            core_scale: v("brain.v1.core_scale"),
            skin_low: v("brain.v1.skin_low"),
            skin_high: v("brain.v1.skin_high"),
            skin_scale: v("brain.v1.skin_scale"),
            thermal_relief: v("brain.v1.thermal_relief"),
            thermal_time: v("brain.v1.thermal_time"),
            bad_water_cost: v("brain.v1.bad_water_cost"),
            episodes: v("brain.v1.episodes"),
            empathy: v("brain.v1.empathy"),
            disgust: v("brain.v1.disgust"),
        }
    }

    /// The defaults with `overrides` (names of [`OWN`]) applied. Each is
    /// checked against its range.
    pub fn apply(overrides: &[Override]) -> Result<Self, String> {
        for o in overrides {
            let def = numbers::find(OWN, &o.name).ok_or_else(|| numbers::unknown(&o.name))?;
            def.check(o.value)?;
        }
        let n = Self::from_values(&|name| {
            overrides
                .iter()
                .find(|o| o.name == name)
                .map_or_else(|| numbers::find(OWN, name).map_or(0, |d| d.default), |o| o.value)
        });
        if n.skin_low > n.skin_high {
            return Err("brain.v1.skin_low must not be above brain.v1.skin_high".into());
        }
        Ok(n)
    }
}
