//! Brain v0: innate drives plus memory of places, foods and company.
//!
//! Drives: thirst, hunger, fatigue, cold, heat, and a sleep pressure that
//! follows the light (sleep at night, be awake by day). The strongest
//! drive picks a goal. Memory: water places (forgotten when seen dry),
//! places to cool down (shade, shallow water), food places with species,
//! amount and when they were seen, a coarse map of the land in 8 × 8
//! regions (when seen, food and food plants there), where other agents
//! were last seen, a home place (where the agent last fell asleep), a
//! camp (where it sleeps at night: see [`Camp`]), and the targets it could
//! not reach lately.
//! The agent learns how much a bite of each species relieves hunger (an
//! integer running average of what it felt after eating) and comes to
//! prefer rich foods. Reflexes: huddle with others when cold and for
//! sleep, get out of water in the cold, find shade (or shallow water once
//! the body heats up) apart from the others in the heat.
//!
//! Sickness: an agent that feels ill rests, sleeps more, stays near water
//! and explores less; one in pain spares its wound. Nausea teaches a taste
//! aversion (the Garcia effect): a food eaten, or a place drunk at, in the
//! hours before the stomach turned is avoided for a long time. Which plant
//! or water is bad is not innate: only the learning mechanism is. A
//! healthy agent keeps a little apart from others who look ill.
//!
//! Nothing about the world is innate: which plants are food, where water
//! is, that seasons exist. The innate package is listed in
//! `docs/living-world.md` («Врождённое у агентов»).
//!
//! Everything is integer arithmetic with keyed random streams, so the
//! brain is deterministic and a resumed run decides exactly like an
//! uninterrupted one.

use crate::{
    BadWater, Brain, BrainError, BrainInfo, CampMemory, CampRelease, CareNow, Cause, Drive, FoodAversion, FoodValue,
    MemorySummary, Rule, Target, TargetFrom,
};
use genesis_core::numbers::{self, NumberDef, Override};
use genesis_core::rng::{Stream, Subsystem, below, chance, stream};
use genesis_core::{
    Action, CellObs, Decision, Dir, EntityId, LifeStage, NO_SPECIES, Observation, Sex, SoundKind, TICKS_PER_DAY,
    Temperament, Tick,
};
use kin::Bond;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod kin;
pub(crate) use kin::CHILD_SIZE;

const NAME: &str = "genesis.brain.v0.associative";
/// 19: hormones from the body (#66): the mating urge leads to courting
/// only while the body's hormones allow sexual interest
/// (`Observation::hormones.libido` at least [`kin::LIBIDO_MIN`]); before
/// puberty, in the luteal days, after a birth while nursing and after
/// menopause there is none, so no `Mate` is chosen then.
/// 18: hearing (#47): a cry heard from out of sight draws one whose young
/// one is out of sight toward its bearing (others now and then, by day),
/// and wakes it; thunder startles a sleeper awake.
/// 17: sight with a line of sight (#46): the cells in sight may have
/// holes, and the food of a cell is known only near (`food_seen`); a
/// remembered food place is refreshed or forgotten only when seen near.
/// 16: the world has no edge, so the memory of map edges is gone and an
/// attachment to a camp holds the group instead: the camp is where the
/// agent first slept at night, and it stays there until three nights in a
/// row were slept elsewhere; food, water and unknown land are sought within
/// an hour's walk of it unless hunger or thirst is critical; the agent
/// remembers the hour at which night fell and sets off for the camp in
/// time, and at night walks to it before lying down; after a hungry month
/// the camp lets it go until it has slept fed far away (or six nights);
/// after three nights alone at the camp it goes where it last saw the
/// others (the checkpoint layout changed). 15: a woman with milk makes a child hers by nursing only when it has
/// no mother (no other woman seen nursing or holding it for 3 days, or its
/// mother seen to die); otherwise she helps like kin and gives it back.
/// Whom a young one's mother is, is learned from who holds it or (seen at
/// the breast) nurses it. A mother keeps near and looks for her child under
/// 3 in a helper's arms, and looks for a lost child under 3 however long
/// ago it was lost, until she sees its last place without it; a helper who
/// has lost the mother for 3 hours (or holds a crying child) puts a
/// walking child down by water or the others, and before it sleeps. On a trip with twins one is
/// taken and the other left lying, by turns (the one left last time is
/// taken next), and a baby left behind is gone back to as soon as no need
/// is urgent. A baby under half a year does not eat (the checkpoint layout
/// changed). 14: a carer whose hunger presses eats first: a crying child gets every
/// fourth bite, not every other one; a mother on her way to water or food
/// does not wait for a child of 3 or more who lags (it stays with the
/// others, and she comes back for it). 13: one that carries a child it cannot nurse never takes it away from
/// its mother: it gives the child back beside her when her arms are free
/// or before a trip of its own, keeps beside her, and goes back to where
/// it last saw her however long ago. 12: after the part 3 review: a toddler is put down at two years to
/// walk, and its mother waits for it and goes back to it while a younger
/// one is in her arms; a twin born beside her is hers too (nursed, kept
/// beside her); kin pick up a young child of their kin near them while
/// its mother, in sight, has her arms full, and keep the child near her;
/// a walking child follows its carer until thirst or hunger presses (the
/// checkpoint layout changed). 11: life cycle drives: a mating urge that grows with calm and a
/// learned partner preference (familiar and healthy-looking partners,
/// not those grown up with); kin learned from nursing, carrying and
/// growing up together, never chosen as partners (or, grown up together,
/// only when no one else has been met for a year); a mother nurses,
/// carries, waits for and feeds her young; kin answer a crying infant;
/// a child follows the one who nursed and carried it; children sleep
/// more; temperament genes tune exploring, company and shyness (the
/// checkpoint layout changed). 10: life cycle reflexes, a placeholder until the full drives come:
/// an adult whose needs are not pressing, neither cold nor hot, chooses `Mate` toward an
/// adjacent awake adult of the other sex at most every 12 hours; a
/// lactating mother nurses the child she carries when it cries and for a
/// few minutes every three hours, picks up an infant beside her, and
/// gives a bite to a crying child she carries; a carried child eats and
/// drinks what is within reach and otherwise rests or sleeps, and a bite
/// eaten that way or given by another counts as its meal for taste
/// aversion (the checkpoint layout changed). 9: a fever's heat is not taken for overheating unless the air is hot,
/// so a feverish agent rests and sleeps beside the others instead of
/// seeking a cool place. 8: sickness behaviour (rest, sleep, water nearby, less exploring), a
/// wound spared, taste aversion learned from nausea for foods and water
/// places, a little distance from others who look ill (the checkpoint
/// layout changed).
/// 7: a sleeper woken by cold stays up and moves for up to an hour
/// instead of lying down again at once (the checkpoint layout changed).
/// 6: an obstacle is walked round with the obstacle kept beside (it used
/// to turn away from it and walk a small square), on dry ground where
/// there is a way; walking in a circle gives the target up, and a target
/// given up is not taken up again for a while; by day the others lying
/// beside it count for the heat, an idle agent keeps apart in the shade
/// when even one of them would make it hot, and a heating body also
/// pauses before setting off (the checkpoint layout changed). 5: heat
/// judged by the air (the felt temperature without the agent's
/// own walking, company and shade), no lying beside others when that
/// would be too warm, a pause before setting off for shade, a reached
/// company place is not left for home at once, the food place walked to
/// is never forgotten to make room (the checkpoint layout changed).
/// 4: memory of places to cool down, shared bites not learned from, and
/// the reflexes tuned by the balance audit (the checkpoint layout changed,
/// so a version 3 checkpoint is refused as another brain). 3: drives for
/// cold, heat and night sleep; water memory that notices drying; food
/// memory by species with a learned value; a coarse map; home place;
/// huddling. 2: the living world (wading, changing water, plant species,
/// snow).
const VERSION: u32 = 19;

// Innate package: what the drives react to. Needs use the 0..=1 000 000
// scale of the observation, temperatures deci-°C.

/// Felt temperature below which the agent feels cold.
const FEEL_COLD: i16 = 150;
/// Felt temperature above which the agent feels hot.
const FEEL_HOT: i16 = 280;
/// Light below which it is night for the agent.
pub(crate) const NIGHT: u16 = 300;
/// Light of the sun in which shade helps.
const SUN: u16 = 600;
/// Core temperature below which the agent seeks warmth before sleep.
const CORE_CHILLED: i16 = 362;
/// Core temperature that wakes a sleeper.
const CORE_FREEZING: i16 = 354;
/// A sleeper woken by cold (only from [`ENERGY_COLLAPSE`] on) stays up
/// this long, moving to warm up, unless its body is warm again first or
/// its energy falls below [`ENERGY_COLD_AWAKE`].
const COLD_AWAKE: Tick = 60;
const ENERGY_COLD_AWAKE: u32 = 60_000;
/// Core temperature above which the agent shelters from heat.
const CORE_HOT: i16 = 378;
/// Core temperature that wakes a sleeper to find a cooler place.
const CORE_OVERHEAT: i16 = 385;
/// What the agent knows of its own warmth, deci-°C: walking warms, each
/// other agent beside it warms (up to three), shade cools in the sun.
const WARM_WALKING: i32 = 20;
const WARM_PER_NEIGHBOUR: i32 = 15;
const NEIGHBOURS_WARMING: usize = 3;
const SHADE_COOL: i32 = 30;

const THIRST_GOAL: u32 = 350_000;
const THIRST_GOAL_HOT: u32 = 250_000;
const THIRST_DONE: u32 = 30_000;
/// Thirst that wins over an eating goal.
const THIRST_URGENT: u32 = 650_000;
/// Water within reach is drunk from this thirst on, goal or not.
const THIRST_SIP: u32 = 150_000;
const HUNGER_GOAL: u32 = 250_000;
const HUNGER_DONE: u32 = 40_000;
/// Food underfoot is eaten from this hunger on, goal or not.
const HUNGER_NIBBLE: u32 = 120_000;
/// Needs that send an agent out at night or wake a sleeper.
const NIGHT_THIRST: u32 = 450_000;
const NIGHT_HUNGER: u32 = 650_000;
const WAKE_THIRST: u32 = 750_000;
const WAKE_HUNGER: u32 = 850_000;
/// The agent sleeps on the spot below this energy.
const ENERGY_COLLAPSE: u32 = 150_000;
/// By day, with nothing pressing, the agent naps below this energy.
const ENERGY_NAP: u32 = 330_000;
/// A sleeper wakes by day from this energy on.
const ENERGY_RESTED: u32 = 700_000;
/// At night an agent too tired to look further sleeps where it is.
const ENERGY_NIGHT_GIVE_UP: u32 = 250_000;

// Sickness (innate). Malaise, pain and nausea are on the 0..=1000 scale.

/// Malaise from which the agent feels ill: it rests, sleeps more, stays
/// near water and explores less.
const MALAISE_ILL: u16 = 150;
/// Pain from which the agent spares its wound: no walking about idly. Any
/// pain: a wound hurts when walked on until it has closed, however little
/// it hurts at rest (brain v8 began at 100; the wound stayed open below it
/// and was walked on).
const PAIN_SPARE: u16 = 1;
/// A wound walked on aches more: after this many own steps since its last
/// night's sleep a wounded agent takes no step of its own by day (care,
/// needs that press, heat, a chilled body, standing in water and the last
/// hour and a half before dusk away from the camp aside; not a small child
/// nor a carer of young ones) («Натруженная рана болит — раненый
/// ложится»).
const LIMP_SORE: u16 = 40;
/// An ill or hurt agent naps by day below this energy and, asleep by day,
/// wakes from [`ENERGY_RESTED_ILL`] on.
const ENERGY_NAP_ILL: u32 = 600_000;
const ENERGY_RESTED_ILL: u32 = 900_000;
/// An ill agent keeps within this many cells of the nearest water it knows.
const ILL_WATER_RANGE: i32 = 6;
/// An ill agent that knows no food goes looking for some only from this
/// hunger on.
const HUNGER_ILL_EXPLORE: u32 = 500_000;

// Taste aversion (an innate way of learning; what is bad is learned).

/// Foods eaten this long before nausea sets in are blamed for it.
const FOOD_BLAME: Tick = 12 * 60;
/// Water drunk this long before nausea sets in is blamed for it, when no
/// suspect food was eaten (a bad drink takes longer to tell).
const WATER_BLAME: Tick = 48 * 60;
/// Bites of one species this far apart are separate meals.
const MEAL_GAP: Tick = 60;
/// A species is avoided while at least this share of its meals, ‰, was
/// followed by nausea: one bad meal of a new food is enough, a familiar
/// food blamed by chance once is not.
const AVERSE_RISK: u32 = 250;
/// How long an aversion holds after the last nausea blamed on the food;
/// each further one doubles it (up to 16 times).
const AVERSION_HOLD: Tick = 180 * TICKS_PER_DAY;
/// Hunger from which even an avoided food is eaten.
const HUNGER_DESPERATE: u32 = 900_000;
/// Bad water: places remembered, for how long, and how near a drinking
/// place counts as the same. Water there is drunk only from
/// [`THIRST_DESPERATE`] on.
const BAD_WATER_LIMIT: usize = 16;
const BAD_WATER_FOR: Tick = 180 * TICKS_PER_DAY;
const BAD_WATER_NEAR: i32 = 3;
const THIRST_DESPERATE: u32 = 650_000;
/// Places drunk at lately, kept for [`WATER_BLAME`].
const DRINKS_LIMIT: usize = 16;
/// Bites given to a child that looked well, remembered for [`FOOD_BLAME`]:
/// a child that looks ill within that time makes the giver blame the food
/// as one nausea of its own («Не давать ребёнку того, после чего ему стало
/// плохо»).
const GAVE_LIMIT: usize = 16;
/// A child's illness after a bite she gave weighs this many nauseas of her
/// own: the child is smaller and cannot refuse the bite.
const CHILD_SICK_WEIGHT: u32 = 2;

// Disgust (innate, weak): a healthy agent idle by day steps away from
// someone beside it who looks ill, with this chance per tick, ‰.
const SHY_STEP: u32 = 150;
/// The one stepped away from is remembered this long (for the observer).
const SHY_MEMORY: Tick = 60;

// Memory sizes and ranges.

/// Water places remembered per agent. Kept apart from food so that a
/// field of berries cannot push the way to water out of memory.
const WATER_LIMIT: usize = 64;
/// Places to cool down remembered per agent.
const COOL_LIMIT: usize = 24;
/// How far a heating agent walks to a cool place it knows.
pub(crate) const COOL_RANGE: i32 = 16;
/// Chance per tick, ‰, that an agent sets off for a cooler place in
/// sight: not yet heating, and heating.
const COOL_SET_OFF: u32 = 300;
const COOL_SET_OFF_HEATING: u32 = 700;
/// Food places remembered per agent.
const FOOD_LIMIT: usize = 160;
/// Food places noted per glance (the most valuable ones).
const FOOD_PER_GLANCE: usize = 4;
/// Units of one place that count for its worth.
const UNITS_COUNTED: u32 = 12;
/// Other agents remembered.
const COMPANY_LIMIT: usize = 16;
/// Side of a region of the coarse map, cells.
const REGION: i32 = 8;
const REGION_LIMIT: usize = 1024;
/// Worth of a region never seen (curiosity).
const UNSEEN_WORTH: u64 = 400_000;
/// A region seen this long ago is as good as unknown again.
const STALE: Tick = 8 * TICKS_PER_DAY;
/// Hunger relief expected from a bite of an untried species.
const TASTE_PRIOR: u32 = 12_000;
/// Bites averaged plainly before the average starts to forget.
const TASTE_WINDOW: u32 = 8;
/// Bites are learned from only when hunger was above this (no fullness).
const TASTE_MIN_HUNGER: u32 = 100_000;

const SOURCE_AVERSION: &str =
    "docs/living-world.md, «Врождённое у агентов», «Что агент умеет запоминать и выучивать» (отвращение к еде)";
const SOURCE_TASTE: &str =
    "docs/living-world.md, «Врождённое у агентов», «Что агент умеет запоминать и выучивать» (цена каждого вида)";

/// Numbers of this brain in the registry (meals and learning about food:
/// what the first experiment of the laboratory changes). The defaults are
/// the constants above.
pub const NUMBERS: &[NumberDef] = &[
    NumberDef {
        name: "brain.meal_gap",
        default: MEAL_GAP as i64,
        min: 1,
        max: TICKS_PER_DAY as i64,
        unit: "такты (минуты)",
        about: "укусы одного вида дальше этого друг от друга — разные приёмы пищи",
        source: SOURCE_AVERSION,
    },
    NumberDef {
        name: "brain.food_blame",
        default: FOOD_BLAME as i64,
        min: 1,
        max: 7 * TICKS_PER_DAY as i64,
        unit: "такты (минуты)",
        about: "пища, съеденная за столько до тошноты, считается виноватой",
        source: SOURCE_AVERSION,
    },
    NumberDef {
        name: "brain.averse_risk",
        default: AVERSE_RISK as i64,
        min: 1,
        max: 1000,
        unit: "‰ приёмов пищи",
        about: "вид избегается, пока за такой долей его приёмов шла тошнота",
        source: SOURCE_AVERSION,
    },
    NumberDef {
        name: "brain.aversion_hold",
        default: AVERSION_HOLD as i64,
        min: 1,
        max: 3 * 365 * TICKS_PER_DAY as i64,
        unit: "такты (минуты)",
        about: "сколько держится отвращение после последней тошноты (каждая следующая удваивает)",
        source: SOURCE_AVERSION,
    },
    NumberDef {
        name: "brain.taste_prior",
        default: TASTE_PRIOR as i64,
        min: 0,
        max: 1_000_000,
        unit: "ед. шкалы голода за укус",
        about: "сколько голода, по ожиданию агента, снимет укус незнакомого вида",
        source: SOURCE_TASTE,
    },
    NumberDef {
        name: "brain.taste_window",
        default: TASTE_WINDOW as i64,
        min: 1,
        max: 1000,
        unit: "укусы",
        about: "укусы, по которым ценность вида усредняется просто, дальше среднее забывает старое",
        source: SOURCE_TASTE,
    },
    NumberDef {
        name: "brain.taste_min_hunger",
        default: TASTE_MIN_HUNGER as i64,
        min: 0,
        max: 1_000_000,
        unit: "ед. шкалы голода",
        about: "укус учит ценности вида, только если голод был выше этого (без сытости)",
        source: SOURCE_TASTE,
    },
];

/// Values of [`NUMBERS`] the brain runs with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrainNumbers {
    pub meal_gap: Tick,
    pub food_blame: Tick,
    pub averse_risk: u32,
    pub aversion_hold: Tick,
    pub taste_prior: u32,
    pub taste_window: u32,
    pub taste_min_hunger: u32,
}

impl Default for BrainNumbers {
    fn default() -> Self {
        Self {
            meal_gap: MEAL_GAP,
            food_blame: FOOD_BLAME,
            averse_risk: AVERSE_RISK,
            aversion_hold: AVERSION_HOLD,
            taste_prior: TASTE_PRIOR,
            taste_window: TASTE_WINDOW,
            taste_min_hunger: TASTE_MIN_HUNGER,
        }
    }
}

impl BrainNumbers {
    /// The defaults with `overrides` (names of [`NUMBERS`]) applied.
    pub fn apply(overrides: &[Override]) -> Result<Self, String> {
        let mut n = Self::default();
        for o in overrides {
            let def = numbers::find(NUMBERS, &o.name).ok_or_else(|| numbers::unknown(&o.name))?;
            def.check(o.value)?;
            // In range, so the casts are exact.
            let v = o.value;
            match def.name {
                "brain.meal_gap" => n.meal_gap = v as Tick,
                "brain.food_blame" => n.food_blame = v as Tick,
                "brain.averse_risk" => n.averse_risk = v as u32,
                "brain.aversion_hold" => n.aversion_hold = v as Tick,
                "brain.taste_prior" => n.taste_prior = v as u32,
                "brain.taste_window" => n.taste_window = v as u32,
                "brain.taste_min_hunger" => n.taste_min_hunger = v as u32,
                _ => return Err(numbers::unknown(&o.name)),
            }
        }
        Ok(n)
    }

    /// Each number with its value, in the order of [`NUMBERS`].
    pub fn values(&self) -> Vec<(&'static str, i64)> {
        vec![
            ("brain.meal_gap", self.meal_gap as i64),
            ("brain.food_blame", self.food_blame as i64),
            ("brain.averse_risk", i64::from(self.averse_risk)),
            ("brain.aversion_hold", self.aversion_hold as i64),
            ("brain.taste_prior", i64::from(self.taste_prior)),
            ("brain.taste_window", i64::from(self.taste_window)),
            ("brain.taste_min_hunger", i64::from(self.taste_min_hunger)),
        ]
    }
}
/// How far the agent walks back to sleep with the others or at home.
const ROOST_RANGE: i32 = 32;
/// With nothing to do, the agent stays this close to home.
const HOME_RANGE: i32 = 10;
/// Others seen asleep this recently mark a sleeping place.
const ROOST_MEMORY: Tick = 20 * 60;
/// Others seen this recently are worth walking to.
const COMPANY_MEMORY: Tick = 90;
/// A target that comes no closer for this long is given up.
const GIVE_UP: Tick = 45;
/// Cells of the way round obstacles kept to notice walking in a circle.
const LOOP_CELLS: usize = 12;
/// A target given up is not taken up again for this long; this many such
/// targets are kept in mind.
const SHUN_FOR: Tick = 6 * 60;
const SHUN_LIMIT: usize = 8;
/// A remembered place this much farther than the nearest one is still
/// kept as the target, cells.
const SWITCH_CELLS: i32 = 6;

// The camp (innate): the place where the agent sleeps at night holds it.

/// «Час ходьбы»: food, water and unknown land are sought this close to
/// the camp, cells (survival aside: see [`CRITICAL_HUNGER`]).
const DAY_RANGE: i32 = 48;
/// A night slept this close to the camp is a night at the camp.
const CAMP_RADIUS: i32 = HOME_RANGE;
/// This many nights in a row slept beside another at one other place
/// (within [`CAMP_RADIUS`] of the first of them) move the camp there.
const AWAY_NIGHTS: u8 = 3;
/// This many nights in a row at the camp with nobody around send the
/// agent to where it last saw the others.
const ALONE_NIGHTS: u8 = 3;
/// A child goes looking for the one it is attached to after this many
/// nights without that one.
const ALONE_NIGHTS_CHILD: u8 = 1;
/// A released agent settles at the latest on this night after the release.
const SETTLE_NIGHTS: u8 = 6;
/// A camp slept at for this many nights is remembered after it is left:
/// left alone at the next one, the agent goes back there first.
const OLD_CAMP_NIGHTS: u32 = 10;
/// A night is lean when the agent's hunger reached this since the night
/// before (a day on which hunger was critical); this many lean nights among
/// the last [`LEAN_WINDOW`] release it from a camp that is at least
/// [`MIN_STAY`] old.
const LEAN_HUNGER: u32 = CRITICAL_HUNGER;
/// It lies down fed when its hunger is below this.
const FED_HUNGER: u32 = 600_000;
const LEAN_NIGHTS: u32 = 8;
const LEAN_WINDOW: u32 = 30;
const MIN_STAY: Tick = 30 * TICKS_PER_DAY;
/// Hunger never moves the camp when this is off (the gate of the plan).
const LEAN_RELEASE: bool = false;
/// The walk to the camp starts this many minutes earlier than it takes.
const DUSK_MARGIN: Tick = 60;
/// The hour of nightfall counts as passed for this long after it (a clear
/// evening after a cloudy one stays light a little longer).
const DUSK_PASSED: Tick = 60;
/// Tired within this many minutes of the hour of nightfall, it goes to
/// the camp to lie down instead of where it is.
const TIRED_EVENING: Tick = 240;
/// The evening walk ends this close to the camp.
const CAMP_REACHED: i32 = 4;
/// At night the camp is walked to from up to this far.
const NIGHT_RETURN: i32 = 40;
/// A lonely agent remembers where it saw the others for this long.
const TRAIL_MEMORY: Tick = 3 * TICKS_PER_DAY;
/// Someone seen this close to the camp since the night before means it is
/// not alone there (in the dark it sees only who lies beside it).
const ALONE_RANGE: i32 = 2 * CAMP_RADIUS;
/// One looking for the others has found them when it lies down with
/// someone this close, seen this recently.
const BESIDE: i32 = 2;
const BESIDE_SEEN: Tick = 30;
/// Hunger or thirst from which the day range no longer binds, until the
/// need has fallen below [`CRITICAL_OVER_HUNGER`] and [`CRITICAL_OVER_THIRST`].
const CRITICAL_HUNGER: u32 = 800_000;
const CRITICAL_THIRST: u32 = WAKE_THIRST;
const CRITICAL_OVER_HUNGER: u32 = FED_HUNGER;
const CRITICAL_OVER_THIRST: u32 = NIGHT_THIRST;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Goal {
    Drink,
    Eat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FoodPlace {
    pub(crate) species: u16,
    pub(crate) units: u16,
    pub(crate) seen: Tick,
}

/// What the agent learned about one species.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Taste {
    species: u16,
    /// Hunger relief per bite, running average.
    value: u32,
    bites: u32,
    /// Meals of it (bites more than [`MEAL_GAP`] apart start a new one),
    /// and the last bite.
    meals: u32,
    last_bite: Tick,
    /// Times nausea followed a meal of it, and the last time.
    sick: u32,
    sick_at: Tick,
}

impl Taste {
    pub(crate) fn new(species: u16, n: &BrainNumbers) -> Self {
        Self { species, value: n.taste_prior, ..Self::default() }
    }

    /// Avoided at tick `t` (hunger aside): most meals of it made the agent
    /// sick, and not long ago.
    fn averse(&self, t: Tick, n: &BrainNumbers) -> bool {
        self.sick > 0
            && self.sick * 1000 >= n.averse_risk * self.meals.max(1)
            && t.saturating_sub(self.sick_at) < self.hold(n)
    }

    /// How long the aversion holds after the last nausea.
    fn hold(&self, n: &BrainNumbers) -> Tick {
        n.aversion_hold << self.sick.saturating_sub(1).min(4)
    }
}

/// One region of the coarse map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Region {
    seen: Tick,
    /// Worth of the food seen there at the last look.
    food: u64,
    /// Worth of the known food plants seen there, food or not.
    plants: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    x: i32,
    y: i32,
    tick: Tick,
    asleep: bool,
}

/// A bite taken last tick, to learn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Bite {
    pub(crate) species: u16,
    pub(crate) hunger: u32,
    /// Someone else stood on the cell: they may have taken the food.
    pub(crate) shared: bool,
}

/// What a walk is for: what to forget if the target cannot be reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    Food,
    Water,
    Roam,
    /// A sleeping place or someone seen there: forgotten together.
    Roost,
    Company,
    /// A place in sight: nothing to forget.
    Spot,
    /// A remembered place to cool down.
    Cool,
}

/// Following an obstacle on the way to a target, keeping it on one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Follow {
    heading: Dir,
    /// +1: the agent turned clockwise off its way, so the obstacle is on
    /// its left; −1: the other way round.
    side: i8,
    /// Distance to the target when the obstacle was met.
    from: i32,
}

/// The walk to the current target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Nav {
    target: (i32, i32),
    /// Closest the agent came, and when.
    best: i32,
    since: Tick,
    follow: Option<Follow>,
    /// The last cells where it went round an obstacle: coming back to one
    /// means it walks in a circle.
    round: Vec<(i32, i32)>,
}

/// Why a camp does not hold its agent for now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Release {
    /// A hungry month: it looks for a place with food.
    Lean,
    /// Nights alone: it looks for the others.
    Alone,
}

/// The camp: the place where the agent sleeps at night. It is sticky:
/// one night elsewhere does not move it. A child's camp is besides
/// wherever it lies down beside the one it is attached to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Camp {
    x: i32,
    y: i32,
    since: Tick,
    /// The last [`LEAN_WINDOW`] nights, a bit each: it lay down hungry.
    lean: u32,
    /// Nights in a row slept away from the camp at one other place (the
    /// place of the first of them: `away_at`); released, nights since.
    away: u8,
    away_at: (i32, i32),
    /// Since it last lay down for the night it saw someone at the camp.
    met: bool,
    /// Nights in a row at the camp with nobody around.
    alone: u8,
    free: Option<Release>,
    /// Nights slept at the camp.
    nights: u32,
    /// The agent was of [`kin::CHILD_SIZE`] or above on its last night.
    grown: bool,
}

impl Camp {
    pub(crate) fn new(at: (i32, i32), since: Tick, grown: bool) -> Self {
        Self {
            x: at.0,
            y: at.1,
            since,
            lean: 0,
            away: 0,
            away_at: at,
            met: true,
            alone: 0,
            free: None,
            nights: 1,
            grown,
        }
    }

    fn lean_nights(&self) -> u32 {
        self.lean.count_ones()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mind {
    /// The brain's registry numbers, set before every decision. Not part
    /// of the checkpoint: they come from the world passport.
    #[serde(skip)]
    pub(crate) n: BrainNumbers,
    pub(crate) water: BTreeMap<(i32, i32), Tick>,
    /// Places to cool down in the heat: shade or shallow water.
    pub(crate) cool: BTreeMap<(i32, i32), Tick>,
    pub(crate) food: BTreeMap<(i32, i32), FoodPlace>,
    tastes: Vec<Taste>,
    regions: BTreeMap<(i32, i32), Region>,
    camp: Option<Camp>,
    /// Times the camp moved after a hungry month, and for other reasons.
    moved_lean: u32,
    moved_other: u32,
    /// The night of the last sleep in the dark that was counted.
    night: u64,
    /// The minute of the day (the tick within a day) at which it last saw
    /// night fall, and the light at the decision before.
    dusk: Option<u16>,
    light: u16,
    /// Its last action was a step, and the share of its recent steps that
    /// did not move it, ‰.
    tried: bool,
    pub(crate) pace_lost: u16,
    /// Hunger or thirst is critical and not yet relieved: the day range
    /// does not bind.
    pub(crate) critical: bool,
    /// On its evening walk to the camp.
    returning: bool,
    /// The worst hunger since it last lay down for the night.
    hungriest: u32,
    /// Where it last lay down for the night beside another.
    slept_among: Option<(i32, i32)>,
    /// The camp it had before this one, if it slept there for long.
    #[serde(default)]
    old_camp: Option<(i32, i32)>,
    company: BTreeMap<EntityId, Seen>,
    home: Option<(i32, i32)>,
    heading: Option<Dir>,
    goal: Option<Goal>,
    /// Where the agent is walking to explore.
    pub(crate) roam: Option<(i32, i32)>,
    nav: Option<Nav>,
    pub(crate) bite: Option<Bite>,
    /// Remembered water places later seen dry.
    dried: u32,
    /// Where the agent stood at the last decision.
    last: Option<(i32, i32)>,
    /// It walked since the decision before.
    moved: bool,
    /// Targets given up lately, and when: not taken up again for a while.
    shunned: Vec<((i32, i32), Tick)>,
    /// When cold last woke the agent, until its body is warm again.
    woke_cold: Option<Tick>,
    /// Nausea felt at the decision before (to notice it setting in or
    /// getting worse).
    nausea: u16,
    /// Places drunk at lately (where it stood), and when.
    drinks: Vec<((i32, i32), Tick)>,
    /// Places where drinking made it sick, and when it learned that.
    bad_water: Vec<((i32, i32), Tick)>,
    /// Species it avoids at this decision: worth nothing as food.
    avoid: Vec<u16>,
    /// Someone who looks ill it stepped away from lately, and when.
    shied: Option<(EntityId, Tick)>,
    /// When it last decided.
    now: Tick,
    /// Others it knows: care, closeness, matings, kin cues (learned).
    bonds: BTreeMap<EntityId, Bond>,
    /// Kept by `social` from the bonds: who raised it, and the most time
    /// spent near any one young other while small.
    carer_id: Option<EntityId>,
    reared_max: u32,
    /// Some young one is in its care (`Bond::in_my_care`).
    cares: bool,
    /// The mating urge, and the partner being courted since when.
    urge: u16,
    courting: Option<(EntityId, Tick)>,
    /// When it last saw an adult of the other sex who is not kin.
    eligible_seen: Tick,
    /// A nursing bout: the child, until when.
    nurse_bout: Option<(EntityId, Tick)>,
    /// What it does for a child at this decision (for the observer).
    care: Option<CareNow>,
    /// Its temperament, sex and stage (from the observation).
    temperament: Temperament,
    me: Option<(Sex, LifeStage)>,
    /// Hunger at the decision before (to learn from a bite given).
    last_hunger: u32,
    /// Hunger or thirst pressed lately and is not yet met: until then the
    /// young are not waited for (see `Mind::keep_young`).
    pressed: bool,
    /// The twin left lying on the last trip: it is the one taken next.
    swap: Option<EntityId>,
    /// A wound is open (or a small child of its own on foot looks ill) and
    /// no need presses: by day it keeps within [`CAMP_RADIUS`] of its camp.
    pub(crate) lame: bool,
    /// Bites given lately to a child that looked well: the child, the
    /// species, when.
    gave: Vec<(EntityId, u16, Tick)>,
    /// Own steps taken with a wound open since the last night's sleep.
    limp: u16,
    /// Species a child looked ill after lately (blamed by
    /// `blame_from_child`), and when: given to no child for
    /// [`AVERSION_HOLD`], however familiar to the carer herself.
    spoiled: Vec<(u16, Tick)>,
    /// Why it chose the action of this decision (taken out after each
    /// decision; never part of a checkpoint).
    #[serde(skip)]
    pub(crate) cause: Cause,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainV0 {
    seed: u64,
    salt: u64,
    /// Registry numbers (the world passport's overrides of [`NUMBERS`]).
    #[serde(skip)]
    numbers: BrainNumbers,
    minds: BTreeMap<EntityId, Mind>,
}

#[derive(Serialize, Deserialize)]
struct CheckpointHead {
    name: String,
    version: u32,
}

impl BrainV0 {
    /// `seed` and `salt` key the brain's own random streams.
    pub fn new(seed: u64, salt: u64) -> Self {
        Self::with_numbers(seed, salt, BrainNumbers::default())
    }

    /// A brain that runs with other registry numbers.
    pub fn with_numbers(seed: u64, salt: u64, numbers: BrainNumbers) -> Self {
        Self { seed, salt, numbers, minds: BTreeMap::new() }
    }

    /// The registry numbers it runs with.
    pub fn numbers(&self) -> &BrainNumbers {
        &self.numbers
    }

    /// Places an agent remembers (for tests and the observer).
    pub fn remembered_places(&self, agent: EntityId) -> usize {
        self.minds.get(&agent).map_or(0, |m| m.water.len() + m.food.len())
    }

    /// The camp of an agent, if it has one (for the audit and the
    /// observer; cheaper than the whole memory summary).
    pub fn camp(&self, agent: EntityId) -> Option<CampMemory> {
        self.minds.get(&agent).and_then(Mind::camp_memory)
    }

    /// Releases an agent from its camp as a hungry month would (for
    /// tests). `false`: it has no camp of its own to be released from.
    #[doc(hidden)]
    pub fn release_camp(&mut self, agent: EntityId) -> bool {
        match self.minds.get_mut(&agent).and_then(|m| m.camp.as_mut()).filter(|c| c.grown) {
            Some(c) => {
                (c.free, c.away) = (Some(Release::Lean), 0);
                true
            }
            None => false,
        }
    }
}

/// The cells in sight, indexed by offset. Cells come row by row inside
/// the square of the sight radius, with holes where hills or trees hide
/// the ground: a hole is unknown, like what lies beyond the square.
pub(crate) struct View<'a> {
    pub(crate) cells: &'a [CellObs],
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    /// Index into `cells` of each place of the box, `u16::MAX` for a hole
    /// (empty when the box is full).
    index: Vec<u16>,
}

impl<'a> View<'a> {
    pub(crate) fn new(obs: &'a Observation) -> Self {
        let cells = obs.cells.as_slice();
        let (Some(first), Some(last)) = (cells.first(), cells.last()) else {
            return Self { cells, x0: 0, y0: 0, w: 0, h: 0, index: Vec::new() };
        };
        let (mut x0, mut x1) = (i32::MAX, i32::MIN);
        for c in cells {
            x0 = x0.min(i32::from(c.dx));
            x1 = x1.max(i32::from(c.dx));
        }
        let y0 = i32::from(first.dy);
        let (w, h) = (x1 - x0 + 1, i32::from(last.dy) - y0 + 1);
        let index = if (w * h) as usize == cells.len() {
            Vec::new()
        } else {
            let mut index = vec![u16::MAX; (w * h) as usize];
            for (k, c) in cells.iter().enumerate() {
                index[((i32::from(c.dy) - y0) * w + i32::from(c.dx) - x0) as usize] = k as u16;
            }
            index
        };
        Self { cells, x0, y0, w, h, index }
    }

    fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub(crate) fn at(&self, dx: i32, dy: i32) -> Option<&'a CellObs> {
        let (i, j) = (dx - self.x0, dy - self.y0);
        if i < 0 || j < 0 || i >= self.w || j >= self.h {
            return None;
        }
        let k = (j * self.w + i) as usize;
        if self.index.is_empty() {
            self.cells.get(k)
        } else {
            self.index.get(k).filter(|k| **k != u16::MAX).and_then(|k| self.cells.get(usize::from(*k)))
        }
    }

    fn dir(&self, d: Dir) -> Option<&'a CellObs> {
        let (dx, dy) = d.delta();
        self.at(dx, dy)
    }

    /// Passable without wading.
    pub(crate) fn dry(&self, d: Dir) -> bool {
        self.dir(d).is_some_and(|c| c.passable() && !c.water)
    }

    fn passable(&self, d: Dir) -> bool {
        self.dir(d).is_some_and(|c| c.passable())
    }

    pub(crate) fn water_near(&self) -> bool {
        (-1..=1).any(|dy| (-1..=1).any(|dx| self.at(dx, dy).is_some_and(|c| c.drinkable())))
    }
}

fn chebyshev(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    (ax - bx).abs().max((ay - by).abs())
}

pub(crate) fn region_of(x: i32, y: i32) -> (i32, i32) {
    (x.div_euclid(REGION), y.div_euclid(REGION))
}

pub(crate) fn region_center(r: (i32, i32)) -> (i32, i32) {
    (r.0 * REGION + REGION / 2, r.1 * REGION + REGION / 2)
}

pub(crate) fn reach(dx: i8, dy: i8) -> i32 {
    i32::from(dx).abs().max(i32::from(dy).abs())
}

/// Others beside the agent (or on its cell) that warm it.
fn beside(obs: &Observation) -> usize {
    obs.others.iter().filter(|o| reach(o.dx, o.dy) <= 1).count().min(NEIGHBOURS_WARMING)
}

/// Shade or shallow water: cooler in the heat (innate).
fn is_cool(c: &CellObs) -> bool {
    c.passable() && (c.shade || c.water)
}

/// The nearest place of each region in sight: region, distance, place.
type PerRegion = Vec<((i32, i32), i32, (i32, i32))>;

/// Keeps the nearest place (`d` away) of each region in `found`.
fn nearest_per_region(found: &mut PerRegion, x: i32, y: i32, d: i32) {
    let r = region_of(x, y);
    match found.iter_mut().find(|w| w.0 == r) {
        Some(w) if d < w.1 => *w = (r, d, (x, y)),
        Some(_) => {}
        None => found.push((r, d, (x, y))),
    }
}

/// Remembers the places in `found`, one per region: a new one replaces
/// what was remembered in its region.
fn note_per_region(map: &mut BTreeMap<(i32, i32), Tick>, found: PerRegion, t: Tick) {
    for (r, _, k) in found {
        let others: Vec<(i32, i32)> = map
            .range((r.0 * REGION, i32::MIN)..=(r.0 * REGION + REGION - 1, i32::MAX))
            .map(|(p, _)| *p)
            .filter(|p| region_of(p.0, p.1) == r && *p != k)
            .collect();
        for p in others {
            map.remove(&p);
        }
        map.insert(k, t);
    }
}

/// Forgets the places seen longest ago beyond `limit`.
fn forget_oldest(map: &mut BTreeMap<(i32, i32), Tick>, limit: usize) {
    while map.len() > limit {
        let oldest = map.iter().min_by_key(|(k, seen)| (**seen, **k)).map(|(k, _)| *k);
        if let Some(k) = oldest {
            map.remove(&k);
        }
    }
}

impl Mind {
    /// The minute of the day at which it last saw night fall (mind v1
    /// reckons with the night by it).
    pub(crate) fn dusk(&self) -> Option<u16> {
        self.dusk
    }

    /// The camp as the observer sees it.
    pub(crate) fn camp_memory(&self) -> Option<CampMemory> {
        self.camp.map(|c| CampMemory {
            x: c.x,
            y: c.y,
            since: c.since,
            nights: c.nights,
            lean_nights: c.lean_nights(),
            released: c.free.map(|f| match f {
                Release::Lean => CampRelease::Lean,
                Release::Alone => CampRelease::Alone,
            }),
            child: !c.grown,
            moved_lean: self.moved_lean,
            moved_other: self.moved_other,
        })
    }

    /// Learned hunger relief of a bite of `species`, or the innate guess.
    pub(crate) fn taste(&self, species: u16) -> u32 {
        self.tastes.iter().find(|t| t.species == species).map_or(self.n.taste_prior, |t| t.value)
    }

    /// What a bite of `species` is worth now: nothing while it is avoided.
    pub(crate) fn appeal(&self, species: u16) -> u32 {
        if self.avoids(species) { 0 } else { self.taste(species) }
    }

    pub(crate) fn avoids(&self, species: u16) -> bool {
        self.avoid.contains(&species)
    }

    /// The species avoided now: a very hungry agent eats anything.
    fn update_avoid(&mut self, obs: &Observation) {
        self.avoid.clear();
        if obs.hunger < HUNGER_DESPERATE {
            let n = self.n;
            self.avoid.extend(self.tastes.iter().filter(|t| t.averse(obs.tick, &n)).map(|t| t.species));
        }
    }

    /// A bite of `species` decided at `t`: a meal begins after a pause.
    pub(crate) fn note_bite(&mut self, species: u16, t: Tick) {
        self.note_species(species);
        if let Some(ts) = self.tastes.iter_mut().find(|ts| ts.species == species) {
            if ts.meals == 0 || t.saturating_sub(ts.last_bite) > self.n.meal_gap {
                ts.meals += 1;
            }
            ts.last_bite = t;
        }
    }

    /// A drink decided at `t` where the agent stands.
    pub(crate) fn note_drink(&mut self, obs: &Observation) {
        let (here, t) = ((obs.x, obs.y), obs.tick);
        self.drinks.retain(|(p, at)| *p != here && t.saturating_sub(*at) <= WATER_BLAME);
        if self.drinks.len() == DRINKS_LIMIT {
            self.drinks.remove(0);
        }
        self.drinks.push((here, t));
    }

    /// Nausea set in at `t`: the foods eaten in the hours before are
    /// blamed (a food mostly eaten without harm stays good), and, when no
    /// suspect food was among them, the places drunk at.
    fn blame(&mut self, t: Tick) {
        let mut suspect = false;
        let n = self.n;
        for ts in self.tastes.iter_mut().filter(|ts| ts.meals > 0 && t.saturating_sub(ts.last_bite) <= n.food_blame) {
            ts.sick += 1;
            ts.sick_at = t;
            suspect |= ts.averse(t, &n);
        }
        if suspect {
            return;
        }
        let places: Vec<(i32, i32)> =
            self.drinks.iter().filter(|(_, at)| t.saturating_sub(*at) <= WATER_BLAME).map(|(p, _)| *p).collect();
        for p in places {
            self.bad_water.retain(|(q, at)| chebyshev(q.0, q.1, p.0, p.1) > 0 && t.saturating_sub(*at) < BAD_WATER_FOR);
            if self.bad_water.len() == BAD_WATER_LIMIT {
                self.bad_water.remove(0);
            }
            self.bad_water.push((p, t));
        }
        self.drinks.clear();
    }

    /// A bite of `species` given at `t` to `child`, which looked well.
    pub(crate) fn note_gave(&mut self, child: EntityId, species: u16, t: Tick) {
        if species == NO_SPECIES {
            return;
        }
        let blame = self.n.food_blame;
        self.gave.retain(|g| (g.0, g.1) != (child, species) && t.saturating_sub(g.2) <= blame);
        if self.gave.len() == GAVE_LIMIT {
            self.gave.remove(0);
        }
        self.gave.push((child, species, t));
    }

    /// A child it fed in the hours before looks ill now: each species it
    /// gave the child is blamed as if the nausea were its own, twice
    /// ([`CHILD_SICK_WEIGHT`]; a food it ate only once or twice is avoided
    /// at once, a staple mostly eaten without harm is not). Mode C: it learns from what it
    /// sees, the illness of the child; nobody tells it what made the child
    /// ill.
    fn blame_from_child(&mut self, obs: &Observation) {
        let t = obs.tick;
        let (blame, hold) = (self.n.food_blame, self.n.aversion_hold);
        self.gave.retain(|g| t.saturating_sub(g.2) <= blame);
        let ill = |c: EntityId| obs.others.iter().any(|o| o.id == c && o.visibly_ill);
        let mut blamed: Vec<u16> = self.gave.iter().filter(|g| ill(g.0)).map(|g| g.1).collect();
        if blamed.is_empty() {
            return;
        }
        self.gave.retain(|g| !ill(g.0));
        blamed.sort_unstable();
        blamed.dedup();
        self.spoiled.retain(|(s, at)| !blamed.contains(s) && t.saturating_sub(*at) < hold);
        self.spoiled.extend(blamed.iter().map(|s| (*s, t)));
        if self.spoiled.len() > GAVE_LIMIT {
            self.spoiled.remove(0);
        }
        for species in blamed {
            self.note_species(species);
            if let Some(ts) = self.tastes.iter_mut().find(|ts| ts.species == species) {
                ts.sick += CHILD_SICK_WEIGHT;
                ts.sick_at = t;
            }
        }
    }

    /// Drinking at `p` made the agent sick lately (`margin` more cells
    /// count for water seen from afar: one drinks beside it).
    pub(crate) fn bad_water_at(&self, p: (i32, i32), margin: i32, t: Tick) -> bool {
        self.bad_water.iter().any(|(q, at)| {
            chebyshev(q.0, q.1, p.0, p.1) <= BAD_WATER_NEAR + margin && t.saturating_sub(*at) < BAD_WATER_FOR
        })
    }

    /// A species it has eaten itself (operator food, with no species, too)
    /// and that no child looked ill after lately: fit for a child.
    fn own_food(&self, species: u16) -> bool {
        let hold = self.n.aversion_hold;
        let spoiled = self.spoiled.iter().any(|(s, at)| *s == species && self.now.saturating_sub(*at) < hold);
        species == NO_SPECIES || (!spoiled && self.tastes.iter().any(|t| t.species == species && t.meals > 0))
    }

    /// The species was seen bearing food at least once.
    fn known_food(&self, species: u16) -> bool {
        self.tastes.iter().any(|t| t.species == species)
    }

    fn note_species(&mut self, species: u16) {
        if species != NO_SPECIES && !self.known_food(species) {
            let at = self.tastes.partition_point(|t| t.species < species);
            self.tastes.insert(at, Taste::new(species, &self.n));
        }
    }

    /// Learns from the bite of the last tick: how much hunger went away.
    fn learn(&mut self, obs: &Observation) {
        let Some(bite) = self.bite.take() else { return };
        if bite.hunger < self.n.taste_min_hunger || bite.shared {
            return;
        }
        let gain = bite.hunger.saturating_sub(obs.hunger);
        self.note_species(bite.species);
        let window = self.n.taste_window;
        if let Some(t) = self.tastes.iter_mut().find(|t| t.species == bite.species) {
            let n = t.bites.min(window - 1);
            t.value = ((u64::from(t.value) * u64::from(n) + u64::from(gain)) / u64::from(n + 1)) as u32;
            t.bites += 1;
        }
    }

    fn worth(&self, species: u16, units: u16) -> u64 {
        u64::from(self.appeal(species)) * u64::from(u32::from(units).min(UNITS_COUNTED))
    }

    fn remember(&mut self, obs: &Observation, view: &View<'_>) {
        let t = obs.tick;
        for o in &obs.others {
            let seen = Seen { x: obs.x + i32::from(o.dx), y: obs.y + i32::from(o.dy), tick: t, asleep: o.asleep };
            self.company.insert(o.id, seen);
        }
        while self.company.len() > COMPANY_LIMIT {
            let oldest = self.company.iter().min_by_key(|(id, s)| (s.tick, **id)).map(|(id, _)| *id);
            if let Some(id) = oldest {
                self.company.remove(&id);
            }
        }
        if view.is_empty() {
            return;
        }
        let (x0, x1) = (obs.x + view.x0, obs.x + view.x0 + view.w - 1);
        let (y0, y1) = (obs.y + view.y0, obs.y + view.y0 + view.h - 1);
        let in_view = |k: &(i32, i32)| k.1 >= y0 && k.1 <= y1;

        // Refresh remembered water in sight; dry places are forgotten.
        let keys: Vec<(i32, i32)> =
            self.water.range((x0, i32::MIN)..=(x1, i32::MAX)).map(|(k, _)| *k).filter(in_view).collect();
        for k in keys {
            let Some(c) = view.at(k.0 - obs.x, k.1 - obs.y) else { continue };
            if c.drinkable() {
                self.water.insert(k, t);
            } else {
                self.water.remove(&k);
                if !c.water {
                    self.dried += 1;
                }
            }
        }
        let keys: Vec<(i32, i32)> =
            self.cool.range((x0, i32::MIN)..=(x1, i32::MAX)).map(|(k, _)| *k).filter(in_view).collect();
        for k in keys {
            let Some(c) = view.at(k.0 - obs.x, k.1 - obs.y) else { continue };
            if is_cool(c) {
                self.cool.insert(k, t);
            } else {
                self.cool.remove(&k);
            }
        }
        // Refresh remembered food near enough to make out; eaten-bare places
        // are forgotten. Farther, how much is left is not seen.
        let keys: Vec<(i32, i32)> =
            self.food.range((x0, i32::MIN)..=(x1, i32::MAX)).map(|(k, _)| *k).filter(in_view).collect();
        for k in keys {
            let Some(c) = view.at(k.0 - obs.x, k.1 - obs.y).filter(|c| c.food_seen) else { continue };
            if c.food > 0 {
                self.food.insert(k, FoodPlace { species: c.species, units: c.food, seen: t });
            } else {
                self.food.remove(&k);
            }
        }

        // Look around: the nearest water, the most valuable food, and
        // what this region holds.
        // Nearest drinkable cell of each region in sight.
        let (mut water, mut cool) = (PerRegion::new(), PerRegion::new());
        let mut best: Vec<(u64, i32, i32)> = Vec::with_capacity(FOOD_PER_GLANCE + 1);
        let here = region_of(obs.x, obs.y);
        let (mut food, mut plants) = (0u64, 0u64);
        for c in view.cells {
            let (dx, dy) = (i32::from(c.dx), i32::from(c.dy));
            let (x, y) = (obs.x + dx, obs.y + dy);
            // Water that made it sick is not what it remembers of a region.
            if c.drinkable() && !self.bad_water_at((x, y), 1, t) {
                nearest_per_region(&mut water, x, y, dx.abs().max(dy.abs()));
            }
            if is_cool(c) {
                nearest_per_region(&mut cool, x, y, dx.abs().max(dy.abs()));
            }
            if c.food > 0 {
                self.note_species(c.species);
            }
            let mine = region_of(x, y) == here;
            if mine && c.species != NO_SPECIES && self.known_food(c.species) {
                plants += u64::from(self.appeal(c.species));
            }
            if c.food > 0 && c.passable() {
                let w = self.worth(c.species, c.food);
                if mine {
                    food += w;
                }
                if w > 0 && (best.len() < FOOD_PER_GLANCE || best.last().is_some_and(|b| w > b.0)) {
                    let at = best.partition_point(|b| b.0 >= w);
                    best.insert(at, (w, x, y));
                    best.truncate(FOOD_PER_GLANCE);
                }
            }
        }
        // One water place and one cool place per region, so that the
        // memory reaches far.
        note_per_region(&mut self.water, water, t);
        note_per_region(&mut self.cool, cool, t);
        for (_, x, y) in best {
            if let Some(c) = view.at(x - obs.x, y - obs.y) {
                self.food.insert((x, y), FoodPlace { species: c.species, units: c.food, seen: t });
            }
        }
        self.regions.insert(here, Region { seen: t, food, plants });

        forget_oldest(&mut self.water, WATER_LIMIT);
        forget_oldest(&mut self.cool, COOL_LIMIT);
        // The place walked to stays, or the walk there would end at once.
        let walked_to = self.nav.as_ref().map(|n| n.target);
        while self.food.len() > FOOD_LIMIT {
            let worst = self
                .food
                .iter()
                .filter(|(k, _)| Some(**k) != walked_to)
                .min_by_key(|(k, p)| (self.worth(p.species, p.units) / 4 + p.seen / 64, **k))
                .map(|(k, _)| *k);
            let Some(k) = worst else { break };
            self.food.remove(&k);
        }
        while self.regions.len() > REGION_LIMIT {
            let oldest = self.regions.iter().min_by_key(|(k, r)| (r.seen, **k)).map(|(k, _)| *k);
            if let Some(k) = oldest {
                self.regions.remove(&k);
            }
        }
    }

    /// The target of the walk in progress, if `known` still holds it.
    fn walking_to(&self, known: impl Fn(&(i32, i32)) -> bool) -> Option<(i32, i32)> {
        self.nav.as_ref().map(|n| n.target).filter(|t| known(t))
    }

    /// `p` was given up as a target lately.
    pub(crate) fn shuns(&self, p: (i32, i32), tick: Tick) -> bool {
        self.shunned.iter().any(|(q, t)| *q == p && tick.saturating_sub(*t) < SHUN_FOR)
    }

    /// Someone at `p` stands where the agent could not get to lately.
    fn out_of_reach(&self, p: (i32, i32), tick: Tick) -> bool {
        self.shunned.iter().any(|(q, t)| chebyshev(q.0, q.1, p.0, p.1) <= 2 && tick.saturating_sub(*t) < SHUN_FOR)
    }

    /// The nearest water place known. The one already walked to is kept
    /// unless another is much nearer: switching back and forth between
    /// two places gets nowhere. Water that made it sick is left out unless
    /// it is very thirsty, and water beyond the day range unless a need is
    /// critical.
    fn nearest_water(&self, obs: &Observation) -> Option<(i32, i32)> {
        let any = self.bad_water.is_empty() || obs.thirst >= THIRST_DESPERATE;
        self.nearest_in(&self.water, obs, |k| {
            self.in_day_range(k.0, k.1) && (any || !self.bad_water_at(*k, 1, obs.tick))
        })
    }

    pub(crate) fn nearest_in(
        &self,
        map: &BTreeMap<(i32, i32), Tick>,
        obs: &Observation,
        good: impl Fn(&(i32, i32)) -> bool,
    ) -> Option<(i32, i32)> {
        let d = |k: &(i32, i32)| chebyshev(k.0, k.1, obs.x, obs.y);
        let nearest =
            map.keys().filter(|k| !self.shuns(**k, obs.tick) && good(k)).min_by_key(|k| (d(k), k.1, k.0)).copied()?;
        match self.walking_to(|t| map.contains_key(t) && good(t)) {
            Some(t) if d(&t) <= d(&nearest) + SWITCH_CELLS => Some(t),
            _ => Some(nearest),
        }
    }

    fn food_score(&self, obs: &Observation, k: (i32, i32), p: &FoodPlace) -> u64 {
        let d = chebyshev(k.0, k.1, obs.x, obs.y);
        // Others may have eaten there since.
        let age = obs.tick.saturating_sub(p.seen);
        let units = if age > TICKS_PER_DAY { p.units.div_ceil(2) } else { p.units };
        self.worth(p.species, units) * 16 / (d as u64 + 3)
    }

    /// The remembered food place most worth walking to, within the day
    /// range unless a need is critical; the one already walked to is kept
    /// while it is a few steps away or not much worse.
    fn food_target(&self, obs: &Observation) -> Option<(i32, i32)> {
        let (best_score, best) = self
            .food
            .iter()
            .filter(|(k, _)| !self.shuns(**k, obs.tick) && self.in_range(k.0, k.1))
            .map(|(k, p)| (self.food_score(obs, *k, p), *k))
            .filter(|(s, _)| *s > 0)
            .max_by_key(|(s, k)| (*s, core::cmp::Reverse(*k)))?;
        let current = self
            .walking_to(|t| self.food.contains_key(t) && self.in_range(t.0, t.1))
            .map(|t| (self.food_score(obs, t, &self.food[&t]), t))
            .filter(|(s, _)| *s > 0);
        let near = |t: (i32, i32)| chebyshev(t.0, t.1, obs.x, obs.y) <= 3;
        match current {
            Some((s, t)) if near(t) || s.saturating_mul(3) >= best_score.saturating_mul(2) => Some(t),
            _ => Some(best),
        }
    }

    /// The nearest region not seen for a day within the day range, to look
    /// for water.
    pub(crate) fn unseen_region(&self, obs: &Observation, wide: bool) -> Option<(i32, i32)> {
        let here = region_of(obs.x, obs.y);
        let mut best: Option<(i32, (i32, i32))> = None;
        for dy in -4..=4 {
            for dx in -4..=4 {
                let r = (here.0 + dx, here.1 + dy);
                let c = region_center(r);
                let recent = self.regions.get(&r).is_some_and(|g| obs.tick.saturating_sub(g.seen) < TICKS_PER_DAY);
                let near = if wide { self.in_day_range(c.0, c.1) } else { self.in_range(c.0, c.1) };
                if r == here || recent || !near {
                    continue;
                }
                let d = chebyshev(c.0, c.1, obs.x, obs.y);
                if best.is_none_or(|(bd, br)| (d, r) < (bd, br)) {
                    best = Some((d, r));
                }
            }
        }
        best.map(|(_, r)| region_center(r)).or_else(|| self.back_in_range(obs))
    }

    /// A region worth a look when no food is known: one with food plants
    /// not seen for a while, or one never seen; within the day range.
    pub(crate) fn explore_target(&self, obs: &Observation) -> Option<(i32, i32)> {
        let here = region_of(obs.x, obs.y);
        let score = |r: (i32, i32), worth: u64| {
            let (cx, cy) = region_center(r);
            let d = chebyshev(cx, cy, obs.x, obs.y) / REGION;
            worth * 4 / (d as u64 + 2)
        };
        // A curious agent thinks more of the unknown.
        let unseen = UNSEEN_WORTH * (500 + u64::from(self.temperament.curiosity)) / 1000;
        let mut best: Option<(u64, (i32, i32))> = None;
        let mut consider = |s: u64, r: (i32, i32)| {
            if s > 0 && best.is_none_or(|(b, br)| s > b || (s == b && r < br)) {
                best = Some((s, r));
            }
        };
        for (r, reg) in &self.regions {
            let (cx, cy) = region_center(*r);
            if *r == here || !self.in_range(cx, cy) {
                continue;
            }
            let age = obs.tick.saturating_sub(reg.seen).min(STALE);
            let fresh = reg.food.saturating_mul(STALE - age) / STALE;
            let regrown = (reg.plants * 3).max(reg.food) * age / STALE;
            consider(score(*r, fresh.max(regrown)), *r);
        }
        for dy in -2..=2 {
            for dx in -2..=2 {
                let r = (here.0 + dx, here.1 + dy);
                let (cx, cy) = region_center(r);
                if !self.regions.contains_key(&r) && self.in_range(cx, cy) {
                    consider(score(r, unseen), r);
                }
            }
        }
        best.map(|(_, r)| region_center(r)).or_else(|| self.back_in_range(obs))
    }

    /// One step towards `target`: straight on where the way is open,
    /// else round the obstacle, keeping it on one side, until the way
    /// opens closer to the target. A target that comes no closer for a
    /// while, or that the agent walks round in a circle for, is given up:
    /// what it was for (`why`) is then forgotten.
    pub(crate) fn step_towards(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        target: (i32, i32),
        rng: &mut Stream,
        wade: bool,
        why: Why,
    ) -> Action {
        self.cause.target = Some(Target { x: target.0, y: target.1, from: self.target_from(obs, view, target, why) });
        let Some(direct) = Dir::towards(target.0 - obs.x, target.1 - obs.y) else { return Action::Rest };
        let d = chebyshev(target.0, target.1, obs.x, obs.y);
        // Someone walked to who took a step is still the same walk.
        let same = |n: &Nav| {
            n.target == target || (why == Why::Company && chebyshev(n.target.0, n.target.1, target.0, target.1) <= 1)
        };
        let mut nav = match self.nav.take() {
            Some(n) if same(&n) => Nav { target, ..n },
            _ => Nav { target, best: d, since: obs.tick, follow: None, round: Vec::new() },
        };
        if d < nav.best {
            nav.best = d;
            nav.since = obs.tick;
        }
        let open = |dir: Dir| view.dry(dir) || (wade && view.passable(dir));
        // The first of `turns` onto dry ground, else the first open one:
        // no wading where there is a dry way.
        let way = |turns: &[(i32, Dir)]| {
            turns.iter().find(|(_, d)| view.dry(*d)).or_else(|| turns.iter().find(|(_, d)| open(*d))).copied()
        };
        let blocked = [0, 1, -1].into_iter().all(|t| !open(direct.turn(t)));
        let following = nav.follow.is_some_and(|f| !(d < f.from && open(direct)));
        // Going round an obstacle: back on a cell passed on the way round
        // means walking in a circle. (A pause on the spot, to drink or
        // eat on the way, is not.)
        let here = (obs.x, obs.y);
        let round = (following || blocked) && (self.moved || nav.round.last() != Some(&here));
        if (round && nav.round.contains(&here)) || obs.tick.saturating_sub(nav.since) > GIVE_UP {
            let given_up = self.cause.target;
            self.overrule(Rule::GiveUpTarget);
            self.cause.target = given_up;
            self.give_up(target, why, obs.tick);
            return self.wander(view, rng, 1000, wade);
        }
        if round {
            if nav.round.len() == LOOP_CELLS {
                nav.round.remove(0);
            }
            nav.round.push(here);
        }
        if following && let Some(f) = nav.follow {
            // Turn towards the obstacle first, so that it stays beside.
            let turns = [2, 1, 0, -1, -2, -3, 4].map(|t| (t, f.heading.turn(-t * i32::from(f.side))));
            let Some((_, nd)) = way(&turns) else {
                self.nav = Some(nav);
                return Action::Rest;
            };
            nav.follow = Some(Follow { heading: nd, ..f });
            return self.walk(nav, nd);
        }
        nav.follow = None;
        if !blocked && let Some((_, nd)) = way(&[0, 1, -1].map(|t| (t, direct.turn(t)))) {
            return self.walk(nav, nd);
        }
        // Blocked: round the obstacle, on a side picked at random. The
        // side is the way the agent turns off: the obstacle is on the other.
        let first = if chance(rng, 500) { 1 } else { -1 };
        let Some((turn, nd)) = way(&[2, 3, -2, -3, 4].map(|t| (t * first, direct.turn(t * first)))) else {
            self.nav = Some(nav);
            return Action::Rest;
        };
        let side = if turn.abs() == 4 { first } else { turn.signum() } as i8;
        nav.follow = Some(Follow { heading: nd, side, from: d });
        self.walk(nav, nd)
    }

    /// Where the target of a walk came from, for the cause record.
    fn target_from(&self, obs: &Observation, view: &View<'_>, target: (i32, i32), why: Why) -> TargetFrom {
        if self.camp.is_some_and(|c| (c.x, c.y) == target) {
            return TargetFrom::Camp;
        }
        if self.home == Some(target) && why == Why::Roost {
            return TargetFrom::Home;
        }
        let in_sight = view.at(target.0 - obs.x, target.1 - obs.y).is_some();
        match why {
            Why::Roam => TargetFrom::Unexplored,
            Why::Company if in_sight => TargetFrom::Agent,
            Why::Roost | Why::Company => TargetFrom::LastSeen,
            Why::Food | Why::Water | Why::Cool | Why::Spot if in_sight => TargetFrom::Sight,
            Why::Spot => TargetFrom::LastSeen,
            Why::Food | Why::Water | Why::Cool => TargetFrom::Memory,
        }
    }

    /// A step of the walk `nav`, heading `d`.
    fn walk(&mut self, nav: Nav, d: Dir) -> Action {
        self.nav = Some(nav);
        self.heading = Some(d);
        Action::Move(d)
    }

    /// Forgets a target that could not be reached, and keeps it out of
    /// mind for a while.
    fn give_up(&mut self, target: (i32, i32), why: Why, tick: Tick) {
        self.nav = None;
        if matches!(why, Why::Food | Why::Water | Why::Cool | Why::Spot | Why::Company) {
            self.shunned.retain(|(p, t)| *p != target && tick.saturating_sub(*t) < SHUN_FOR);
            if self.shunned.len() == SHUN_LIMIT {
                self.shunned.remove(0);
            }
            self.shunned.push((target, tick));
        }
        match why {
            Why::Food => {
                self.food.remove(&target);
            }
            Why::Water => {
                self.water.remove(&target);
            }
            Why::Cool => {
                self.cool.remove(&target);
            }
            Why::Roam => {
                // As good as seen: look elsewhere first.
                let r = region_of(target.0, target.1);
                let reg = self.regions.get(&r).copied().unwrap_or(Region { seen: 0, food: 0, plants: 0 });
                self.regions.insert(r, Region { seen: tick, ..reg });
                self.roam = None;
            }
            Why::Roost => {
                if self.home == Some(target) {
                    self.home = None;
                }
                self.company.retain(|_, s| (s.x, s.y) != target);
            }
            Why::Company | Why::Spot => {}
        }
    }

    /// Walks on in the same direction most of the time, turning at
    /// obstacles. `move_per_mille` is the chance to move at all.
    pub(crate) fn wander(&mut self, view: &View<'_>, rng: &mut Stream, move_per_mille: u32, wade: bool) -> Action {
        if !chance(rng, move_per_mille) {
            return Action::Rest;
        }
        if let Some(h) = self.heading
            && chance(rng, 800)
            && view.dry(h)
            && self.may_roam(h)
        {
            return Action::Move(h);
        }
        let mut open: Vec<Dir> = Dir::ALL.into_iter().filter(|d| view.dry(*d) && self.may_roam(*d)).collect();
        if open.is_empty() && wade {
            open = Dir::ALL.into_iter().filter(|d| view.passable(*d) && self.may_roam(*d)).collect();
        }
        if open.is_empty() {
            return Action::Rest;
        }
        let d = open[below(rng, open.len() as u32) as usize];
        self.heading = Some(d);
        Action::Move(d)
    }

    /// A step with no target (wandering, downhill) does not take the agent
    /// out of its day range.
    fn may_roam(&self, d: Dir) -> bool {
        let Some((x, y)) = self.last else { return true };
        let (dx, dy) = d.delta();
        self.in_range(x + dx, y + dy) || !self.in_range(x, y)
    }

    /// Water is found low down: with none known, walk downhill.
    pub(crate) fn downhill(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream) -> Action {
        let here = obs.elevation;
        let lowest = Dir::ALL
            .into_iter()
            .filter(|d| view.passable(*d) && self.may_roam(*d))
            .filter_map(|d| view.dir(d).map(|c| (c.elevation, d)))
            .filter(|(e, _)| *e < here)
            .min_by_key(|(e, d)| (*e, *d));
        match lowest {
            Some((_, d)) if !chance(rng, 200) => {
                self.heading = Some(d);
                Action::Move(d)
            }
            _ => self.wander(view, rng, 1000, true),
        }
    }

    /// The camp, while it holds the agent.
    fn own_camp(&self) -> Option<(i32, i32)> {
        self.camp.filter(|c| c.free.is_none()).map(|c| (c.x, c.y))
    }

    /// The camp the day range is counted from. One released by hunger has
    /// none; one looking for the others keeps to the range of the camp it
    /// was left alone at.
    fn range_camp(&self) -> Option<(i32, i32)> {
        self.camp.filter(|c| c.free != Some(Release::Lean)).map(|c| (c.x, c.y))
    }

    /// Within the day range. Nothing is out of range while hunger or
    /// thirst is critical.
    fn in_range(&self, x: i32, y: i32) -> bool {
        let range = if self.lame { CAMP_RADIUS } else { DAY_RANGE };
        self.critical || self.range_camp().is_none_or(|c| chebyshev(x, y, c.0, c.1) <= range)
    }

    /// Within the day range, lame or not (water is walked to anyway).
    fn in_day_range(&self, x: i32, y: i32) -> bool {
        self.critical || self.range_camp().is_none_or(|c| chebyshev(x, y, c.0, c.1) <= DAY_RANGE)
    }

    /// Out of the day range with nothing to look for there: the camp. A
    /// child with the one it is attached to in sight stays with that one
    /// (it goes by its carer, not by a place).
    fn back_in_range(&self, obs: &Observation) -> Option<(i32, i32)> {
        self.range_camp().filter(|_| !self.in_range(obs.x, obs.y) && self.carer_in_sight(obs).is_none())
    }

    /// Where it goes for the night, and how close counts as there: its
    /// camp (`near` cells); left alone at the camp, where it last lay down
    /// beside another (if that was elsewhere), else where it last saw
    /// anyone in the last days, until beside that place: a hill or trees
    /// may hide whoever lies there from farther (sight, #46).
    fn night_place(&self, obs: &Observation, near: i32) -> Option<((i32, i32), i32)> {
        let camp = self.camp?;
        match camp.free {
            None => self.own_camp().map(|c| (c, near)),
            Some(Release::Lean) => self.trail(obs).map(|p| (p, 1)),
            Some(Release::Alone) => {
                self.sought_place(obs, &camp).map(|(p, _)| p).or_else(|| self.trail(obs)).map(|p| (p, 1))
            }
        }
    }

    /// Left alone at `camp`, the place it remembers to have slept among
    /// others, if that is elsewhere: the camp it had before (`true`), else
    /// where it last lay down beside another. A child goes by its carer.
    fn sought_place(&self, obs: &Observation, camp: &Camp) -> Option<((i32, i32), bool)> {
        let elsewhere = |p: &(i32, i32)| chebyshev(p.0, p.1, camp.x, camp.y) > CAMP_RADIUS;
        if self.its_carer(obs).is_some() {
            return None;
        }
        self.old_camp.filter(elsewhere).map(|p| (p, true)).or(self.slept_among.filter(elsewhere).map(|p| (p, false)))
    }

    /// The night `t` belongs to. Nights are told apart half-way between
    /// two of them: six hours before the hour of nightfall it remembers.
    fn night_of(&self, t: Tick) -> u64 {
        let turn = (Tick::from(self.dusk.unwrap_or(0)) + TICKS_PER_DAY - 6 * 60) % TICKS_PER_DAY;
        (t + TICKS_PER_DAY - turn) / TICKS_PER_DAY
    }

    /// What the camp drives go by, at every decision: the share of steps
    /// that moved it, the hour at which night fell (seen awake), whether
    /// a need is critical, and the place of this night's sleep (for one
    /// that slept through nightfall; else see [`Mind::fall_asleep`]).
    fn sense_camp(&mut self, obs: &Observation) {
        // Until its first night the place where it first found itself
        // stands for the camp: the middle of those it sees there and
        // itself (the founders wake into the world side by side: one
        // place for all of them).
        if self.camp.is_none() {
            let grown = obs.size >= kin::CHILD_SIZE;
            let n = obs.others.len() as i32 + 1;
            let (dx, dy) = obs.others.iter().fold((0, 0), |s, o| (s.0 + i32::from(o.dx), s.1 + i32::from(o.dy)));
            let middle = (obs.x + dx.div_euclid(n), obs.y + dy.div_euclid(n));
            self.camp = Some(Camp { nights: 0, ..Camp::new(middle, obs.tick, grown) });
        }
        if self.tried {
            let lost = if self.moved { 0 } else { 1000 };
            self.pace_lost = ((u32::from(self.pace_lost) * 15 + lost) / 16) as u16;
        }
        if !obs.asleep && obs.light < NIGHT && self.light >= NIGHT {
            self.dusk = Some((obs.tick % TICKS_PER_DAY) as u16);
        }
        self.light = obs.light;
        self.hungriest = self.hungriest.max(obs.hunger);
        if let Some(c) = self.camp.filter(|c| !c.met)
            && self.seen_near(obs, (c.x, c.y), ALONE_RANGE, 0, self.its_carer(obs))
        {
            self.camp = Some(Camp { met: true, ..c });
        }
        if obs.hunger >= CRITICAL_HUNGER || obs.thirst >= CRITICAL_THIRST {
            self.critical = true;
        } else if obs.hunger < CRITICAL_OVER_HUNGER && obs.thirst < CRITICAL_OVER_THIRST {
            self.critical = false;
        }
        // «Раненый не уходит от стоянки»: a wound is open, or a small
        // child of its own on foot looks ill, and hunger does not press.
        self.lame = (obs.pain >= PAIN_SPARE || self.ill_walker(obs)) && obs.hunger < HUNGER_ILL_EXPLORE;
        if obs.asleep && obs.light < NIGHT {
            self.note_night(obs);
        }
    }

    /// The one a child goes by: the one it is attached to.
    fn its_carer(&self, obs: &Observation) -> Option<EntityId> {
        self.carer().filter(|_| obs.size < kin::CHILD_SIZE)
    }

    /// Someone is in sight within `within` cells of `at`, or was seen there
    /// in the last `recent` ticks (a sleeper sees nobody). `who`: only that
    /// one counts; else anyone but a child in its own care (it is there
    /// because the agent is).
    fn seen_near(&self, obs: &Observation, at: (i32, i32), within: i32, recent: Tick, who: Option<EntityId>) -> bool {
        let near = |x: i32, y: i32| chebyshev(x, y, at.0, at.1) <= within;
        let counts = |id: EntityId| who.map_or_else(|| !self.in_care(id), |w| w == id);
        obs.others.iter().any(|o| counts(o.id) && near(obs.x + i32::from(o.dx), obs.y + i32::from(o.dy)))
            || self
                .company
                .iter()
                .any(|(id, s)| counts(*id) && obs.tick.saturating_sub(s.tick) <= recent && near(s.x, s.y))
    }

    /// Where it last saw, in the last days, the one it looks for (a child:
    /// the one it is attached to; else anyone but a child in its care).
    fn trail(&self, obs: &Observation) -> Option<(i32, i32)> {
        let who = self.its_carer(obs);
        self.company
            .iter()
            .filter(|(id, s)| {
                who.map_or_else(|| !self.in_care(**id), |w| w == **id)
                    && obs.tick.saturating_sub(s.tick) <= TRAIL_MEMORY
            })
            .max_by_key(|(id, s)| (s.tick, core::cmp::Reverse(**id)))
            .map(|(_, s)| (s.x, s.y))
    }

    /// Lying down or asleep in the dark: the first time each night, the
    /// camp is kept, moved or let go by where and how the agent sleeps.
    fn note_night(&mut self, obs: &Observation) {
        self.note_night_with(obs, LEAN_RELEASE);
    }

    /// [`Mind::note_night`]; `lean_release`: a hungry month lets the camp go.
    fn note_night_with(&mut self, obs: &Observation, lean_release: bool) {
        let night = self.night_of(obs.tick);
        if night == self.night {
            return;
        }
        self.night = night;
        let hungriest = core::mem::take(&mut self.hungriest).max(obs.hunger);
        let (here, t) = ((obs.x, obs.y), obs.tick);
        let grown = obs.size >= kin::CHILD_SIZE;
        let Some(mut c) = self.camp else {
            self.camp = Some(Camp::new(here, t, grown));
            return;
        };
        c.grown = grown;
        let d = chebyshev(here.0, here.1, c.x, c.y);
        // A child goes by the one it is attached to, not by anyone.
        let carer = self.its_carer(obs);
        // Asleep in someone's arms (a toddler is carried until 3) it lies
        // beside its carrier, though it sees no one.
        let beside = obs.carried_by.is_some() || self.seen_near(obs, here, BESIDE, BESIDE_SEEN, carer);
        // A child lying down beside the one it is attached to, away from
        // its camp or while looking for that one: its camp is here (it
        // follows its carer's at once).
        if carer.is_some() && beside && (d > CAMP_RADIUS || c.free.is_some()) {
            self.slept_among = Some(here);
            self.camp = Some(Camp::new(here, t, grown));
            return;
        }
        // A lean night ends a day on which it went hungry, whatever it
        // found in the evening; it lies down fed when it is not hungry now.
        let fed = obs.hunger < FED_HUNGER;
        c.lean = (c.lean << 1 | u32::from(hungriest >= LEAN_HUNGER)) & ((1 << LEAN_WINDOW) - 1);
        let sought = c.free == Some(Release::Alone);
        if beside {
            self.slept_among = Some(here);
        } else if sought && c.away + 1 >= SETTLE_NIGHTS {
            // Nobody sleeps there any more (the place it went to first).
            match self.sought_place(obs, &c) {
                Some((_, true)) => self.old_camp = None,
                _ => self.slept_among = None,
            }
        }
        let moved = match c.free {
            // Released by hunger: the first night slept fed beside another
            // far from the old camp, or the last night it gives itself.
            Some(Release::Lean) => {
                c.away = c.away.saturating_add(1);
                if d > DAY_RANGE && fed && beside {
                    Some(true)
                } else {
                    // In vain for too long: the old camp holds it again, and
                    // a new month begins there.
                    if c.away >= SETTLE_NIGHTS {
                        (c.free, c.away, c.alone, c.lean, c.since) = (None, 0, 0, 0, t);
                    }
                    None
                }
            }
            // Looking for the others: the first night beside one of them;
            // in vain for too long, the camp it was left at holds it again.
            Some(Release::Alone) => {
                c.away = c.away.saturating_add(1);
                if !beside && c.away >= SETTLE_NIGHTS {
                    (c.free, c.away, c.alone) = (None, 0, 0);
                }
                beside.then_some(false)
            }
            None if d <= CAMP_RADIUS => {
                c.nights += 1;
                c.away = 0;
                c.alone = if c.met || beside { 0 } else { c.alone.saturating_add(1) };
                None
            }
            // A night elsewhere beside another: one more at the same other
            // place, or the first at a new one. Alone elsewhere: no habit.
            // A child's camp moves with its carer only; a night elsewhere
            // without that one is a night without that one.
            None => {
                if !beside || carer.is_some() {
                    c.away = 0;
                } else if c.away > 0 && chebyshev(here.0, here.1, c.away_at.0, c.away_at.1) <= CAMP_RADIUS {
                    c.away = c.away.saturating_add(1);
                } else {
                    (c.away, c.away_at) = (1, here);
                }
                c.alone = if carer.is_some() { c.alone.saturating_add(1) } else { 0 };
                (c.away >= AWAY_NIGHTS).then_some(false)
            }
        };
        c.met = false;
        match moved {
            Some(by_hunger) => {
                if d > CAMP_RADIUS {
                    if by_hunger {
                        self.moved_lean += 1;
                    } else {
                        self.moved_other += 1;
                    }
                    if c.nights >= OLD_CAMP_NIGHTS {
                        self.old_camp = Some((c.x, c.y));
                    }
                }
                // A new stay begins (also when it settles where it was).
                let lean = if c.free.is_some() { 0 } else { c.lean };
                c = Camp { lean, ..Camp::new(here, t, grown) };
            }
            None if c.free.is_none() => {
                if lean_release && grown && c.lean_nights() >= LEAN_NIGHTS && t.saturating_sub(c.since) >= MIN_STAY {
                    (c.free, c.away) = (Some(Release::Lean), 0);
                } else if c.alone >= if carer.is_some() { ALONE_NIGHTS_CHILD } else { ALONE_NIGHTS } {
                    (c.free, c.away) = (Some(Release::Alone), 0);
                }
            }
            None => {}
        }
        self.camp = Some(c);
    }

    /// The camp, when it is time to set off for it: the minutes left to
    /// the hour of nightfall it remembers are no more than the walk takes
    /// at its own pace. Not while a need is critical; a carer does not
    /// start while a child of hers in sight is not beside her; a child
    /// with the one it is attached to in sight stays with that one.
    pub(crate) fn homeward(&mut self, obs: &Observation) -> Option<(i32, i32)> {
        let due = self.due_home(obs).filter(|_| self.carer_in_sight(obs).is_none());
        self.returning = due.is_some() && (self.returning || !self.dependant_astray(obs));
        due.filter(|_| self.returning)
    }

    fn due_home(&self, obs: &Observation) -> Option<(i32, i32)> {
        // A need that is critical right now keeps it out; once it has
        // eased, the evening walk is due again.
        let pressed = obs.hunger >= CRITICAL_HUNGER || obs.thirst >= CRITICAL_THIRST;
        let (camp, reached) = self.night_place(obs, CAMP_REACHED).filter(|_| !pressed)?;
        let d = chebyshev(camp.0, camp.1, obs.x, obs.y);
        let dusk = Tick::from(self.dusk?);
        let left = (dusk + TICKS_PER_DAY - obs.tick % TICKS_PER_DAY) % TICKS_PER_DAY;
        let pace = d as Tick * 1000 / Tick::from(1000 - self.pace_lost.min(900));
        // A small child of its own walks along: the walk takes twice as long.
        let walk = if self.small_walker(obs) { 2 * pace } else { pace } + DUSK_MARGIN;
        // Tired towards the evening, with no need that cannot wait: a
        // sleep begun out here would last into the night.
        let tired = left <= TIRED_EVENING
            && obs.energy < if obs.size < kin::CHILD_SIZE { kin::ENERGY_NAP_CHILD } else { ENERGY_NAP }
            && obs.hunger < NIGHT_HUNGER
            && obs.thirst < NIGHT_THIRST;
        (d > reached && (left <= walk || left >= TICKS_PER_DAY - DUSK_PASSED || tired)).then_some(camp)
    }

    pub(crate) fn fall_asleep(&mut self, obs: &Observation) -> Action {
        if obs.light < NIGHT {
            self.note_night(obs);
        }
        self.home = Some((obs.x, obs.y));
        self.goal = None;
        self.roam = None;
        Action::Sleep
    }

    fn sleeping(&mut self, obs: &Observation) -> Action {
        let night = obs.light < NIGHT;
        // Asleep, only what is loud enough to wake is heard: thunder
        // startles it awake; a cry wakes one whose young one is not beside
        // it.
        let woken = obs.heard.iter().any(|h| match h.kind {
            SoundKind::Boom => true,
            SoundKind::CryLike => self.young_astray(obs),
            _ => false,
        });
        if woken && obs.size >= kin::CHILD_SIZE {
            return Action::Idle;
        }
        // At night hunger wakes only when food is known nearby: searching
        // in the dark is no use, and waking for nothing breaks the sleep.
        let hungry = obs.hunger >= WAKE_HUNGER && (!night || self.food_near(obs).is_some());
        let need = (obs.thirst >= WAKE_THIRST || hungry) && obs.energy >= ENERGY_NIGHT_GIVE_UP;
        let overheating = obs.core_temp >= CORE_OVERHEAT && !chills(obs) && obs.energy >= ENERGY_COLLAPSE;
        // Too tired to stay up and move, it would only lie down again.
        if obs.core_temp <= CORE_FREEZING && obs.energy >= ENERGY_COLLAPSE {
            self.why_by(Rule::WokenByCold, Drive::Cold(obs.core_temp));
            self.woke_cold = Some(obs.tick);
            return Action::Idle;
        }
        if need {
            let drive = if obs.thirst >= WAKE_THIRST {
                Drive::Thirst(Drive::percent(obs.thirst))
            } else {
                Drive::Hunger(Drive::percent(obs.hunger))
            };
            self.why_by(Rule::WokenByNeed, drive);
            return Action::Idle;
        }
        if overheating {
            self.why_by(Rule::WokenByHeat, Drive::Heat(obs.core_temp));
            return Action::Idle;
        }
        // Ill or hurt, it sleeps longer by day; so does a small child.
        let rested = if unwell(obs) {
            ENERGY_RESTED_ILL
        } else if obs.size < kin::CHILD_SIZE {
            kin::ENERGY_RESTED_CHILD
        } else {
            ENERGY_RESTED
        };
        if night || obs.energy < rested {
            // At night the dark alone keeps it asleep.
            let drive =
                if night { Drive::Dark(Drive::of_mille(obs.light)) } else { Drive::Energy(Drive::percent(obs.energy)) };
            self.why_by(Rule::KeepsSleeping, drive);
            Action::Sleep
        } else {
            self.why_by(Rule::WakesRested, Drive::Energy(Drive::percent(obs.energy)));
            Action::Idle
        }
    }

    /// The food place worth walking to, if it is within a night's walk.
    fn food_near(&self, obs: &Observation) -> Option<(i32, i32)> {
        self.food_target(obs).filter(|t| chebyshev(t.0, t.1, obs.x, obs.y) <= ROOST_RANGE)
    }

    fn update_goal(&mut self, obs: &Observation, hot: bool) {
        let before = self.goal;
        // Goals hold until the need is well satisfied (hysteresis).
        match self.goal {
            Some(Goal::Drink) if obs.thirst < THIRST_DONE => self.goal = None,
            Some(Goal::Eat) if obs.hunger < HUNGER_DONE => self.goal = None,
            _ => {}
        }
        if self.goal == Some(Goal::Eat) && obs.thirst >= THIRST_URGENT {
            self.goal = Some(Goal::Drink);
        }
        if self.goal.is_none() {
            let thirst_goal = if hot { THIRST_GOAL_HOT } else { THIRST_GOAL };
            if obs.thirst >= thirst_goal {
                self.goal = Some(Goal::Drink);
            } else if obs.hunger >= HUNGER_GOAL {
                self.goal = Some(Goal::Eat);
            }
        }
        if self.goal != before {
            self.roam = None;
        }
    }

    /// Food much better than what is underfoot, a few steps away: the
    /// best such cell (by taste, then the nearest), as an offset.
    fn better_food_near(&self, obs: &Observation, view: &View<'_>, here: u32) -> Option<(i32, i32)> {
        let shunned = |c: &CellObs| self.shuns((obs.x + i32::from(c.dx), obs.y + i32::from(c.dy)), obs.tick);
        view.cells
            .iter()
            .filter(|c| {
                let d = reach(c.dx, c.dy);
                d > 0
                    && d <= 3
                    && c.food > 0
                    && c.passable()
                    && self.appeal(c.species) > here.saturating_mul(3)
                    && !shunned(c)
            })
            .max_by_key(|c| (self.appeal(c.species), core::cmp::Reverse((reach(c.dx, c.dy), c.dy, c.dx))))
            .map(|c| (i32::from(c.dx), i32::from(c.dy)))
    }

    /// What the skin would feel at rest in the open and alone: the felt
    /// temperature without the agent's own walking, the others beside it
    /// and the shade it stands in. Unlike the felt temperature, the
    /// agent's own step does not change it, so a choice made by it holds.
    fn open_air(&self, obs: &Observation, view: &View<'_>) -> i32 {
        let mut t = i32::from(obs.felt_temp);
        if self.moved {
            t -= WARM_WALKING;
        }
        t -= WARM_PER_NEIGHBOUR * beside(obs) as i32;
        if obs.light >= SUN && view.at(0, 0).is_some_and(|c| c.shade) {
            t += SHADE_COOL;
        }
        t
    }

    /// The rule that chose the action (a later call replaces it: the last
    /// rule reached is the one that fired).
    fn why(&mut self, rule: Rule) {
        self.cause.rule = rule;
    }

    /// The rule and the need that drove it.
    fn why_by(&mut self, rule: Rule, drive: Drive) {
        self.cause.rule = rule;
        self.cause.drive = Some(drive);
    }

    /// The rule and the other agent it went by.
    fn why_who(&mut self, rule: Rule, who: EntityId) {
        self.cause.rule = rule;
        self.cause.who = Some(who);
    }

    /// A later rule overrides the plan made so far: the plan is kept as
    /// the alternative set aside.
    fn overrule(&mut self, rule: Rule) {
        let instead = self.cause.rule;
        self.cause = Cause { rule, instead: Some(instead), ..Cause::default() };
    }

    fn decide(&mut self, obs: &Observation, rng: &mut Stream) -> Action {
        self.cause = Cause::default();
        let mut action = self.think(obs, rng);
        // Care comes first: a sore child still follows its carer, a sore
        // carer still goes to her child (and with a child in her arms she
        // is not stopped: measured, stopping her cost more babies to
        // thirst than it saved from infection).
        if matches!(action, Action::Move(_)) && self.care.is_none() && self.sore(obs) {
            self.overrule(Rule::SpareWound);
            self.cause.drive = Some(Drive::Pain(Drive::of_mille(obs.pain)));
            action = Action::Rest;
        }
        self.tried = matches!(action, Action::Move(_));
        if let Action::Feed(c) = action
            && obs.others.iter().any(|o| o.id == c && !o.visibly_ill)
            && let Some(cell) = View::new(obs).at(0, 0)
        {
            self.note_gave(c, cell.species, obs.tick);
        }
        action
    }

    fn think(&mut self, obs: &Observation, rng: &mut Stream) -> Action {
        let view = View::new(obs);
        let air = self.perceive(obs, &view);
        if let Some(a) = self.young(obs, &view) {
            return a;
        }
        if let Some(a) = self.tend(obs, &view) {
            return a;
        }
        if let Some(a) = self.wait_in_dark(obs) {
            self.cause.rule = Rule::ChildWaitsInDark;
            self.cause.who = self.carer();
            return a;
        }
        if let Some(a) = self.close_at_dusk(obs, &view) {
            return a;
        }
        if obs.asleep {
            return self.sleeping(obs);
        }
        let mut action = self.awake(obs, &view, rng, air);
        // Woken by cold: lying down again so soon would only chill it more.
        if action == Action::Sleep
            && self.woke_cold.is_some_and(|t| obs.tick < t + COLD_AWAKE)
            && obs.energy >= ENERGY_COLD_AWAKE
        {
            self.overrule(Rule::WarmUpAfterColdWake);
            self.cause.drive = Some(Drive::Cold(obs.core_temp));
            action = self.warm_up(obs, &view, rng);
        }
        let done = self.keep_young(obs, &view, rng, action);
        // A bite not taken after all (the child came first) teaches nothing.
        if action == Action::Eat && done != Action::Eat {
            self.bite = None;
        }
        done
    }

    /// What every decision starts with, whatever the brain built on this
    /// memory (v0, or mind v1 which reuses it): learning from the last
    /// tick (bites, nausea, a child's illness), memory of places and
    /// others, kin cues, the camp. Returns the felt temperature at rest,
    /// alone ([`Mind::open_air`]).
    pub(crate) fn perceive(&mut self, obs: &Observation, view: &View<'_>) -> i32 {
        self.learn(obs);
        self.learn_fed(obs);
        // Nausea setting in or getting worse: what was eaten and drunk
        // before is to blame.
        if obs.nausea > self.nausea {
            self.blame(obs.tick);
        }
        self.nausea = obs.nausea;
        self.blame_from_child(obs);
        self.now = obs.tick;
        self.update_avoid(obs);
        self.remember(obs, view);
        self.social(obs);
        self.moved = self.last.is_some_and(|p| p != (obs.x, obs.y));
        if obs.asleep && obs.light < NIGHT {
            self.limp = 0;
        } else if self.moved && self.tried && obs.pain >= PAIN_SPARE {
            self.limp = self.limp.saturating_add(1);
        }
        self.sense_camp(obs);
        let air = self.open_air(obs, view);
        self.last = Some((obs.x, obs.y));
        self.last_hunger = obs.hunger;

        if obs.core_temp >= CORE_CHILLED {
            self.woke_cold = None;
        }
        air
    }

    /// The wound aches from the walking of the day ([`LIMP_SORE`]): no step
    /// now, unless a need presses, heat or a chilled body drive it, it
    /// stands in water, or dusk is near and the camp far (the walk to the
    /// others).
    fn sore(&self, obs: &Observation) -> bool {
        if !self.walked_sore(obs) {
            return false;
        }
        let pressed = obs.thirst >= THIRST_URGENT || obs.hunger >= NIGHT_HUNGER;
        let weather = heating(obs) || obs.core_temp < CORE_CHILLED;
        let wet = View::new(obs).at(0, 0).is_some_and(|c| c.water);
        // The evening walk to the camp, when it is due.
        let away = self.own_camp().is_some_and(|c| chebyshev(c.0, c.1, obs.x, obs.y) > CAMP_RADIUS);
        let evening = away && self.due_home(obs).is_some();
        !(pressed || weather || wet || evening)
    }

    /// Whether the action is a step of its own (it counts the steps a wound
    /// is walked on).
    pub(crate) fn note_tried(&mut self, action: Action) {
        self.tried = matches!(action, Action::Move(_));
    }

    /// Busy with care of the young now (its steps of care are not stopped
    /// by a sore wound).
    pub(crate) fn caring(&self) -> bool {
        self.care.is_some()
    }

    /// The wound was walked on enough today to ache: by day, for one on its
    /// own feet and not a small child. A small child goes by its carer:
    /// stopping it would part them. A carer is stopped like anyone else (a
    /// mother who walks her wound open dies of it, and her baby after her);
    /// her steps of care are not (see `decide`).
    pub(crate) fn walked_sore(&self, obs: &Observation) -> bool {
        self.limp >= LIMP_SORE
            && obs.pain >= PAIN_SPARE
            && obs.light >= NIGHT
            && obs.carried_by.is_none()
            && obs.size >= kin::CHILD_SIZE
    }

    /// A bite given by another: a meal of that species (for taste
    /// aversion), and its worth learned like a bite of its own.
    fn learn_fed(&mut self, obs: &Observation) {
        let Some(f) = obs.fed.filter(|f| f.species != NO_SPECIES) else { return };
        self.note_bite(f.species, obs.tick);
        if self.last_hunger < self.n.taste_min_hunger {
            return;
        }
        let gain = self.last_hunger.saturating_sub(obs.hunger);
        let window = self.n.taste_window;
        if let Some(t) = self.tastes.iter_mut().find(|t| t.species == f.species) {
            let n = t.bites.min(window - 1);
            t.value = ((u64::from(t.value) * u64::from(n) + u64::from(gain)) / u64::from(n + 1)) as u32;
            t.bites += 1;
        }
    }

    /// What an awake agent does. `air`: the felt temperature at rest,
    /// alone ([`Mind::open_air`]).
    fn awake(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, air: i32) -> Action {
        let night = obs.light < NIGHT;
        let cold = obs.felt_temp < FEEL_COLD;
        // The hot hours of the day: rest in the shade until they pass. The
        // others lying beside it warm it too (it does not change that by
        // its own step while it rests); a day when even one of them would
        // make it hot is too warm for company.
        let sun = obs.light >= SUN;
        let company = WARM_PER_NEIGHBOUR * beside(obs) as i32;
        let hot = sun && air + company > i32::from(FEEL_HOT);
        let warm = sun && air + WARM_PER_NEIGHBOUR > i32::from(FEEL_HOT);
        let wade = !cold;
        self.update_goal(obs, hot);

        // What is within reach costs no walking, even when tired.
        let drink = self.goal == Some(Goal::Drink) || obs.thirst >= THIRST_SIP;
        let bad_here = obs.thirst < THIRST_DESPERATE && self.bad_water_at((obs.x, obs.y), 0, obs.tick);
        if drink && view.water_near() && !bad_here {
            self.why_by(Rule::DrinkHere, Drive::Thirst(Drive::percent(obs.thirst)));
            self.note_drink(obs);
            return Action::Drink;
        }
        let snow_here = view.at(0, 0).is_some_and(|c| c.snow);
        if snow_here && self.goal == Some(Goal::Drink) && obs.thirst >= THIRST_GOAL && self.water.is_empty() {
            self.why_by(Rule::EatSnow, Drive::Thirst(Drive::percent(obs.thirst)));
            return Action::Drink;
        }
        if let Some(c) = view.at(0, 0)
            && c.food > 0
            && !self.avoids(c.species)
        {
            let value = self.taste(c.species);
            let want = self.goal == Some(Goal::Eat) || obs.hunger >= HUNGER_NIBBLE.max(value);
            if want {
                if self.goal == Some(Goal::Eat)
                    && let Some((dx, dy)) = self.better_food_near(obs, view, value)
                    && let Some(b) = view.at(dx, dy)
                {
                    // Remembered, so that the walk there holds.
                    let t = (obs.x + dx, obs.y + dy);
                    self.food.insert(t, FoodPlace { species: b.species, units: b.food, seen: obs.tick });
                    self.why_by(Rule::GoToBetterFood, Drive::Hunger(Drive::percent(obs.hunger)));
                    self.cause.instead = Some(Rule::EatHere);
                    return self.step_towards(obs, view, t, rng, wade, Why::Food);
                }
                let shared = obs.others.iter().any(|o| o.dx == 0 && o.dy == 0);
                self.bite = Some(Bite { species: c.species, hunger: obs.hunger, shared });
                self.note_bite(c.species, obs.tick);
                self.why_by(Rule::EatHere, Drive::Hunger(Drive::percent(obs.hunger)));
                return Action::Eat;
            }
        }
        // Standing in water chills: out of it when cold or before sleep.
        if (cold || night || obs.energy < ENERGY_COLLAPSE)
            && view.at(0, 0).is_some_and(|c| c.water)
            && let Some(d) = Dir::ALL.into_iter().find(|d| view.dry(*d))
        {
            self.why(Rule::LeaveWater);
            if cold {
                self.cause.drive = Some(Drive::felt(obs.felt_temp));
            }
            return Action::Move(d);
        }
        if obs.energy < ENERGY_COLLAPSE {
            self.why_by(Rule::Collapse, Drive::Energy(Drive::percent(obs.energy)));
            return self.fall_asleep(obs);
        }
        if night {
            return self.night(obs, view, rng, wade, air);
        }
        // A heating body comes first, unless thirst (water cools too) or
        // hunger cannot wait.
        if heating(obs) && self.goal != Some(Goal::Drink) && obs.hunger < NIGHT_HUNGER {
            return self.keep_cool(obs, view, rng);
        }
        // The evening walk to the camp, in time for the dusk it remembers.
        if let Some(camp) = self.homeward(obs) {
            self.why(Rule::WalkToCamp);
            return self.step_towards(obs, view, camp, rng, wade, Why::Roost);
        }
        match self.goal {
            Some(Goal::Drink) => self.go_drink(obs, view, rng, wade),
            Some(Goal::Eat) => self.go_eat(obs, view, rng, wade),
            None => self.idle_day(obs, view, rng, cold, hot || warm),
        }
    }

    fn go_drink(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, wade: bool) -> Action {
        self.cause.drive = Some(Drive::Thirst(Drive::percent(obs.thirst)));
        if let Some(t) = self.nearest_water(obs) {
            self.roam = None;
            self.why(Rule::GoToWater);
            return self.step_towards(obs, view, t, rng, wade, Why::Water);
        }
        // No water known: look where the agent has not been lately.
        if self.roam.is_none_or(|r| chebyshev(r.0, r.1, obs.x, obs.y) <= 2) {
            // Water is looked for over the whole day range, lame or not.
            self.roam = self.unseen_region(obs, true);
        }
        match self.roam {
            Some(t) => {
                self.why(Rule::SearchWater);
                self.step_towards(obs, view, t, rng, wade, Why::Roam)
            }
            None => {
                self.why(Rule::Downhill);
                self.downhill(obs, view, rng)
            }
        }
    }

    fn go_eat(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, wade: bool) -> Action {
        self.cause.drive = Some(Drive::Hunger(Drive::percent(obs.hunger)));
        if let Some(t) = self.food_target(obs) {
            self.roam = None;
            self.why(Rule::GoToFood);
            return self.step_towards(obs, view, t, rng, wade, Why::Food);
        }
        // Ill or lame, it does not go looking for food until hunger presses.
        if (obs.malaise >= MALAISE_ILL || self.lame) && obs.hunger < HUNGER_ILL_EXPLORE {
            self.why(Rule::IllRestsHungry);
            return Action::Rest;
        }
        if self.roam.is_none_or(|r| chebyshev(r.0, r.1, obs.x, obs.y) <= 2) {
            self.roam = self.explore_target(obs);
        }
        match self.roam {
            Some(t) => {
                self.why(Rule::SearchFood);
                self.step_towards(obs, view, t, rng, wade, Why::Roam)
            }
            None => {
                self.why(Rule::WanderForFood);
                self.wander(view, rng, 1000, wade)
            }
        }
    }

    /// Night: what cannot wait, then to the camp, then to the others (or
    /// home) to sleep.
    /// `air`: the felt temperature at rest, alone ([`Mind::open_air`]).
    fn night(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, wade: bool, air: i32) -> Action {
        if obs.thirst >= WAKE_THIRST {
            return self.go_drink(obs, view, rng, wade);
        }
        // A cry in the dark from where its young one may be.
        if let Some(a) = self.go_to_cry(obs, view, None) {
            return a;
        }
        if obs.thirst >= NIGHT_THIRST
            && let Some(t) = self.nearest_water(obs)
            && chebyshev(t.0, t.1, obs.x, obs.y) <= ROOST_RANGE
        {
            self.why_by(Rule::NightWater, Drive::Thirst(Drive::percent(obs.thirst)));
            return self.step_towards(obs, view, t, rng, wade, Why::Water);
        }
        if obs.hunger >= NIGHT_HUNGER
            && let Some(t) = self.food_near(obs)
        {
            self.why_by(Rule::NightFood, Drive::Hunger(Drive::percent(obs.hunger)));
            return self.step_towards(obs, view, t, rng, wade, Why::Food);
        }
        self.night_settle(obs, view, rng, wade, air, true)
    }

    /// Night, once no need sends it off: to the camp, then beside the
    /// others (or home) to sleep. `heat`: a heating body goes to keep
    /// cool first (mind v1 weighs heat itself).
    /// Where the night routine ([`Mind::night_settle`]) would walk before
    /// it lies down, as far as it can tell now: its camp when it is away
    /// from it within reach, else its roost. Pure (mind v1 values the walk
    /// by it); it does not change what the routine does.
    pub(crate) fn night_goal(&self, obs: &Observation) -> Option<(i32, i32)> {
        if self.carer_in_sight(obs).is_some() {
            return None;
        }
        if let Some((camp, reached)) = self.night_place(obs, CAMP_RADIUS) {
            let d = chebyshev(camp.0, camp.1, obs.x, obs.y);
            let sleeper = obs.others.iter().any(|o| o.asleep);
            if d > reached && d <= NIGHT_RETURN && !sleeper && obs.energy >= ENERGY_NIGHT_GIVE_UP {
                return Some(camp);
            }
        }
        if !obs.others.is_empty() || obs.energy < ENERGY_NIGHT_GIVE_UP {
            return None;
        }
        self.roost(obs).filter(|t| *t != (obs.x, obs.y))
    }

    pub(crate) fn night_settle(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        rng: &mut Stream,
        wade: bool,
        air: i32,
        heat: bool,
    ) -> Action {
        let chilled = obs.core_temp < CORE_CHILLED;
        // A night too warm to lie beside anyone: sleep apart, where it is.
        // Judged by the air, not by the felt temperature: lying beside
        // someone warms, and that must not send the agent off again.
        let room = (i32::from(FEEL_HOT) - air) / WARM_PER_NEIGHBOUR;
        if heat && heating(obs) {
            return self.keep_cool(obs, view, rng);
        }
        // Away from its camp (left alone there: from where it last saw the
        // others), not too far: it walks there before it lies down, unless
        // someone in sight is asleep already.
        self.returning = false;
        if let Some((camp, reached)) = self.night_place(obs, CAMP_RADIUS).filter(|_| self.carer_in_sight(obs).is_none())
        {
            let d = chebyshev(camp.0, camp.1, obs.x, obs.y);
            let sleeper = obs.others.iter().any(|o| o.asleep);
            if d > reached && d <= NIGHT_RETURN && !sleeper && obs.energy >= ENERGY_NIGHT_GIVE_UP {
                self.why_by(Rule::NightToCamp, Drive::Dark(Drive::of_mille(obs.light)));
                return self.step_towards(obs, view, camp, rng, wade, Why::Roost);
            }
        }
        if room < 1 {
            return self.keep_cool(obs, view, rng);
        }
        // Someone in sight (at its camp: someone at the camp): lie down
        // next to them (a small child next to the one it is attached to,
        // a carer next to a child of hers).
        let camp = self.own_camp().filter(|c| chebyshev(c.0, c.1, obs.x, obs.y) <= CAMP_RADIUS);
        let at_camp = |o: &&genesis_core::AgentObs| {
            camp.is_none_or(|c| chebyshev(obs.x + i32::from(o.dx), obs.y + i32::from(o.dy), c.0, c.1) <= CAMP_RADIUS)
        };
        let near = self.carer_in_sight(obs).or_else(|| {
            obs.others.iter().filter(at_camp).min_by_key(|o| (!self.in_care(o.id), reach(o.dx, o.dy), !o.asleep, o.id))
        });
        if let Some(o) = near {
            let other = (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy));
            self.cause.who = Some(o.id);
            if reach(o.dx, o.dy) <= 1 {
                // Too cold to sleep: keep moving beside them.
                if chilled {
                    self.why_by(Rule::HuddleShuffle, Drive::Cold(obs.core_temp));
                    return self.shuffle(obs, view, other, rng);
                }
                // Lie where most others are within reach, as many as stay
                // comfortable.
                if let Some(d) = self.snuggle(obs, view, room as usize) {
                    self.why(Rule::Snuggle);
                    return Action::Move(d);
                }
                self.why(Rule::SleepBeside);
                return self.fall_asleep(obs);
            }
            // Someone it could not get to lately (across water): sleep here.
            if self.out_of_reach(other, obs.tick) {
                if chilled {
                    self.why_by(Rule::KeepMovingCold, Drive::Cold(obs.core_temp));
                    return self.wander(view, rng, 1000, false);
                }
                self.why(Rule::SleepHereOutOfReach);
                return self.fall_asleep(obs);
            }
            self.why_by(Rule::GoToSleeper, Drive::Dark(Drive::of_mille(obs.light)));
            return self.step_towards(obs, view, other, rng, wade, Why::Company);
        }
        if obs.energy < ENERGY_NIGHT_GIVE_UP {
            self.why_by(Rule::SleepTired, Drive::Energy(Drive::percent(obs.energy)));
            return self.fall_asleep(obs);
        }
        match self.roost(obs) {
            Some(t) if t != (obs.x, obs.y) => {
                self.why_by(Rule::GoToRoost, Drive::Dark(Drive::of_mille(obs.light)));
                self.step_towards(obs, view, t, rng, wade, Why::Roost)
            }
            _ if chilled => {
                self.why_by(Rule::KeepMovingCold, Drive::Cold(obs.core_temp));
                self.wander(view, rng, 1000, false)
            }
            _ => {
                self.why_by(Rule::SleepHere, Drive::Dark(Drive::of_mille(obs.light)));
                self.fall_asleep(obs)
            }
        }
    }

    /// Where to sleep: where others were seen asleep lately, else home,
    /// else where someone was seen last.
    fn roost(&self, obs: &Observation) -> Option<(i32, i32)> {
        let near = |x: i32, y: i32| chebyshev(x, y, obs.x, obs.y) <= ROOST_RANGE;
        // At its camp only those asleep at the camp draw it: else it
        // sleeps where it is.
        let camp = self.own_camp().filter(|c| chebyshev(c.0, c.1, obs.x, obs.y) <= CAMP_RADIUS);
        let at_camp = |x: i32, y: i32| camp.is_none_or(|c| chebyshev(x, y, c.0, c.1) <= CAMP_RADIUS);
        let recent =
            |s: &Seen, within: Tick| obs.tick.saturating_sub(s.tick) <= within && near(s.x, s.y) && at_camp(s.x, s.y);
        let asleep = self
            .company
            .iter()
            .filter(|(_, s)| s.asleep && recent(s, ROOST_MEMORY))
            .max_by_key(|(id, s)| (s.tick, core::cmp::Reverse(**id)))
            .map(|(_, s)| (s.x, s.y));
        if camp.is_some() {
            return asleep;
        }
        asleep.or(self.home.filter(|h| near(h.0, h.1))).or_else(|| {
            self.company
                .iter()
                .filter(|(_, s)| recent(s, 6 * 60))
                .max_by_key(|(id, s)| (s.tick, core::cmp::Reverse(**id)))
                .map(|(_, s)| (s.x, s.y))
        })
    }

    /// A step to a dry cell with more others around it than here (counting
    /// at most `most`), if any.
    fn snuggle(&self, obs: &Observation, view: &View<'_>, most: usize) -> Option<Dir> {
        let around = |x: i32, y: i32| {
            obs.others
                .iter()
                .filter(|o| (i32::from(o.dx) - x).abs().max((i32::from(o.dy) - y).abs()) <= 1)
                .count()
                .min(most)
        };
        let here = around(0, 0);
        Dir::ALL
            .into_iter()
            .filter(|d| view.dry(*d))
            .map(|d| {
                let (dx, dy) = d.delta();
                (around(dx, dy), d)
            })
            .filter(|(n, _)| *n > here)
            .max_by_key(|(n, d)| (*n, core::cmp::Reverse(*d)))
            .map(|(_, d)| d)
    }

    /// A step that keeps the agent next to `other`, to stay warm.
    /// Up after waking from cold: keep moving (walking warms), beside
    /// someone if anyone is in sight.
    fn warm_up(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream) -> Action {
        let near = obs.others.iter().min_by_key(|o| (reach(o.dx, o.dy), !o.asleep, o.id));
        if let Some(o) = near {
            let other = (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy));
            if reach(o.dx, o.dy) <= 1 {
                self.cause.who = Some(o.id);
                return self.shuffle(obs, view, other, rng);
            }
            if !self.out_of_reach(other, obs.tick) {
                self.cause.who = Some(o.id);
                return self.step_towards(obs, view, other, rng, false, Why::Company);
            }
        }
        self.wander(view, rng, 1000, false)
    }

    fn shuffle(&mut self, obs: &Observation, view: &View<'_>, other: (i32, i32), rng: &mut Stream) -> Action {
        let open: Vec<Dir> = Dir::ALL
            .into_iter()
            .filter(|d| {
                let (dx, dy) = d.delta();
                view.dry(*d) && chebyshev(obs.x + dx, obs.y + dy, other.0, other.1) <= 1
            })
            .collect();
        if open.is_empty() {
            return Action::Rest;
        }
        let d = open[below(rng, open.len() as u32) as usize];
        self.heading = Some(d);
        Action::Move(d)
    }

    /// How much cooler a cell in sight would leave the agent than the
    /// open ground, deci-°C (innate: shade cools in the sun, water cools
    /// a heating body, company and walking warm). `None`: no place to be.
    pub(crate) fn coolness(obs: &Observation, c: &CellObs, heating: bool) -> Option<i32> {
        if !c.passable() || (c.water && !heating) {
            return None;
        }
        let (dx, dy) = (i32::from(c.dx), i32::from(c.dy));
        let mut v = if c.water {
            50
        } else if c.shade && obs.light >= SUN {
            30
        } else {
            0
        };
        let crowd = obs.others.iter().filter(|o| chebyshev(i32::from(o.dx), i32::from(o.dy), dx, dy) <= 1).count();
        v -= 15 * crowd.min(3) as i32;
        // Staying put is free; walking there warms.
        v -= if (dx, dy) == (0, 0) { -10 } else { 4 * reach(c.dx, c.dy) };
        Some(v)
    }

    /// In the heat: the coolest place in sight (shade, or shallow water
    /// once the body heats up), apart from the others; rest there and nap
    /// when tired. A heating body with nothing cool in sight walks to a
    /// cool place it knows nearby; with none, it keeps still.
    fn keep_cool(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream) -> Action {
        let heating = heating(obs);
        let here = view.at(0, 0).and_then(|c| Self::coolness(obs, c, heating));
        let best = view
            .cells
            .iter()
            .filter(|c| !self.shuns((obs.x + i32::from(c.dx), obs.y + i32::from(c.dy)), obs.tick))
            .filter_map(|c| Self::coolness(obs, c, heating).map(|v| (v, c)))
            .max_by_key(|(v, c)| (*v, core::cmp::Reverse((reach(c.dx, c.dy), c.dy, c.dx))));
        if let Some((v, c)) = best
            && (c.dx, c.dy) != (0, 0)
            && here.is_none_or(|h| v > h)
        {
            let t = (obs.x + i32::from(c.dx), obs.y + i32::from(c.dy));
            // Others lying together judge the same way at the same moment:
            // without a pause before setting off they would all move as
            // one, each time away from where the others just were (a
            // heating body pauses less).
            let going = self.nav.as_ref().is_some_and(|n| n.target == t);
            let drive = if heating { Drive::Heat(obs.core_temp) } else { Drive::felt(obs.felt_temp) };
            if going || chance(rng, if heating { COOL_SET_OFF_HEATING } else { COOL_SET_OFF }) {
                self.why_by(Rule::SeekShade, drive);
                return self.step_towards(obs, view, t, rng, heating, Why::Spot);
            }
            self.why_by(Rule::WaitBeforeShade, drive);
            return Action::Rest;
        }
        let cool_here = view.at(0, 0).is_some_and(|c| c.water || (c.shade && obs.light >= SUN));
        if heating
            && !cool_here
            && let Some(t) = self.nearest_in(&self.cool, obs, |_| true)
            && chebyshev(t.0, t.1, obs.x, obs.y) <= COOL_RANGE
        {
            self.why_by(Rule::GoToCoolPlace, Drive::Heat(obs.core_temp));
            return self.step_towards(obs, view, t, rng, true, Why::Cool);
        }
        // At night it sleeps here, apart; by day it naps when tired.
        let night = obs.light < NIGHT;
        if !heating && (night || obs.energy < ENERGY_NAP + 200_000) {
            self.why_by(Rule::NapInHeat, Drive::felt(obs.felt_temp));
            self.fall_asleep(obs)
        } else {
            let drive = if heating { Drive::Heat(obs.core_temp) } else { Drive::felt(obs.felt_temp) };
            self.why_by(Rule::RestInShade, drive);
            Action::Rest
        }
    }

    /// Day with no need pressing: rest in the shade, apart, when hot (or
    /// too warm for company), nap when tired, keep warm when cold, and
    /// stay near the others or home.
    fn idle_day(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, cold: bool, hot: bool) -> Action {
        if hot || heating(obs) {
            return self.keep_cool(obs, view, rng);
        }
        if unwell(obs) || self.lame {
            // Lame, it lies where it is (by the water it came to drink:
            // every walk back to the camp and out again is on the wound;
            // the evening walk takes it home); a small child keeps near
            // its carer.
            if let Some(o) = self.carer_in_sight(obs).filter(|o| reach(o.dx, o.dy) > kin::CHILD_RANGE) {
                let (dx, dy) = (i32::from(o.dx), i32::from(o.dy));
                self.why_who(Rule::LameFollowsCarer, o.id);
                return self.step_near(view, dx, dy, true);
            }
            return self.lie_low(obs, view, rng, cold);
        }
        let nap = if obs.size < kin::CHILD_SIZE { kin::ENERGY_NAP_CHILD } else { ENERGY_NAP };
        if obs.energy < nap && !cold {
            // Tired away from its camp, it goes there to lie down.
            if let Some(camp) = self.own_camp().filter(|c| chebyshev(c.0, c.1, obs.x, obs.y) > CAMP_RADIUS)
                && !self.dependant_astray(obs)
                && self.carer_in_sight(obs).is_none()
            {
                self.why_by(Rule::TiredToCamp, Drive::Energy(Drive::percent(obs.energy)));
                return self.step_towards(obs, view, camp, rng, true, Why::Roost);
            }
            self.why_by(Rule::Nap, Drive::Energy(Drive::percent(obs.energy)));
            return self.fall_asleep(obs);
        }
        self.idle_social(obs, view, rng, cold, true)
    }

    /// The part of an idle day that is about the others: answer a cry,
    /// keep from the ill, keep near the carer, court (`court`: mind v1
    /// never courts before #66), keep near the others (huddle when
    /// `cold`), else go where they were or home, else wander.
    pub(crate) fn idle_social(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        rng: &mut Stream,
        cold: bool,
        court: bool,
    ) -> Action {
        if let Some(a) = self.answer_crying(obs, view, rng) {
            return a;
        }
        if !cold && let Some(a) = self.shy(obs, view, rng) {
            return a;
        }
        if let Some(a) = self.stay_near_carer(obs, view) {
            return a;
        }
        if court
            && !cold
            && let Some(a) = self.court(obs, view)
        {
            return a;
        }
        // Company: those who look well first (the ill are not sought out).
        let near = obs.others.iter().min_by_key(|o| (o.visibly_ill && !cold, reach(o.dx, o.dy), o.id));
        if let Some(o) = near {
            let d = reach(o.dx, o.dy);
            let other = (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy));
            // Someone it could not get to lately (across water) is not
            // walked to again for a while.
            let reachable = !self.out_of_reach(other, obs.tick);
            self.cause.who = Some(o.id);
            if cold {
                self.cause.drive = Some(Drive::felt(obs.felt_temp));
                return if d <= 1 {
                    self.why(Rule::ColdHuddle);
                    self.shuffle(obs, view, other, rng)
                } else if reachable {
                    self.why(Rule::ColdToOthers);
                    self.step_towards(obs, view, other, rng, false, Why::Company)
                } else {
                    self.why(Rule::ColdWander);
                    self.wander(view, rng, 1000, false)
                };
            }
            if d > self.company_range() && reachable {
                self.why(Rule::RejoinCompany);
                return self.step_towards(obs, view, other, rng, true, Why::Company);
            }
            self.why(Rule::IdleNearOthers);
            return self.wander(view, rng, self.idle_wander(), true);
        }
        // Left alone at its camp, it remembers for days where it saw the others.
        let lonely = self.camp.is_some_and(|c| c.free == Some(Release::Alone));
        let last = if lonely {
            self.trail(obs)
        } else {
            self.company
                .iter()
                .filter(|(_, s)| obs.tick.saturating_sub(s.tick) <= COMPANY_MEMORY)
                .max_by_key(|(id, s)| (s.tick, core::cmp::Reverse(**id)))
                .map(|(_, s)| (s.x, s.y))
        };
        if let Some(t) = last {
            // Where the others were seen last: go there and stay around
            // (not off home and back again) until they turn up or the
            // sighting is old.
            self.why(Rule::GoWhereOthersWere);
            if chebyshev(t.0, t.1, obs.x, obs.y) > 2 {
                return self.step_towards(obs, view, t, rng, !cold, Why::Roost);
            }
            self.cause.target = Some(Target { x: t.0, y: t.1, from: TargetFrom::LastSeen });
            return self.wander(view, rng, if cold { 1000 } else { self.idle_wander() }, !cold);
        }
        if let Some(h) = self.own_camp().or(self.home)
            && chebyshev(h.0, h.1, obs.x, obs.y) > HOME_RANGE
        {
            self.why(Rule::GoHome);
            return self.step_towards(obs, view, h, rng, !cold, Why::Roost);
        }
        if cold {
            self.why_by(Rule::ColdWander, Drive::felt(obs.felt_temp));
        } else {
            self.why(Rule::IdleWander);
        }
        self.wander(view, rng, if cold { 1000 } else { 300 }, !cold)
    }

    /// Ill or in pain by day: lie still (rest heals a wound faster) and nap
    /// when tired; an ill agent first gets near water it knows. Cold still
    /// sends it to the others, but it lies beside them instead of stepping
    /// about unless its body has chilled.
    fn lie_low(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, cold: bool) -> Action {
        let chilled = obs.core_temp < CORE_CHILLED;
        if cold {
            if let Some(o) = obs.others.iter().min_by_key(|o| (reach(o.dx, o.dy), o.id)) {
                let other = (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy));
                if reach(o.dx, o.dy) <= 1 {
                    if chilled {
                        self.why_who(Rule::ColdHuddle, o.id);
                        self.cause.drive = Some(Drive::Cold(obs.core_temp));
                        return self.shuffle(obs, view, other, rng);
                    }
                    self.why_who(Rule::LieBesideOthers, o.id);
                    self.cause.drive = Some(Drive::felt(obs.felt_temp));
                    return Action::Rest;
                }
                if !self.out_of_reach(other, obs.tick) {
                    self.why_who(Rule::ColdToOthers, o.id);
                    self.cause.drive = Some(Drive::felt(obs.felt_temp));
                    return self.step_towards(obs, view, other, rng, false, Why::Company);
                }
            }
            if chilled {
                self.why_by(Rule::ColdWander, Drive::Cold(obs.core_temp));
                return self.wander(view, rng, 1000, false);
            }
        }
        if obs.malaise >= MALAISE_ILL
            && let Some(w) = self.nearest_water(obs)
            && chebyshev(w.0, w.1, obs.x, obs.y) > ILL_WATER_RANGE
        {
            self.why_by(Rule::IllToWater, Drive::Malaise(Drive::of_mille(obs.malaise)));
            return self.step_towards(obs, view, w, rng, !cold, Why::Water);
        }
        let nap = if unwell(obs) { ENERGY_NAP_ILL } else { ENERGY_NAP };
        if obs.energy < nap && !cold {
            self.why_by(Rule::NapUnwell, Drive::Energy(Drive::percent(obs.energy)));
            return self.fall_asleep(obs);
        }
        let drive = if obs.pain >= obs.malaise {
            Drive::Pain(Drive::of_mille(obs.pain))
        } else {
            Drive::Malaise(Drive::of_mille(obs.malaise))
        };
        self.why_by(Rule::LieStill, drive);
        Action::Rest
    }

    /// How far from the others an idle agent lets itself be before it
    /// walks back to them: 1 cell for the most sociable, 3 for the least.
    fn company_range(&self) -> i32 {
        1 + (1000 - i32::from(self.temperament.sociability.min(1000))) / 400
    }

    /// Chance per tick, ‰, that an idle agent near the others takes a
    /// step about: more for a curious one.
    fn idle_wander(&self) -> u32 {
        150 * (500 + u32::from(self.temperament.curiosity)) / 1000
    }

    /// Disgust: idle by day and well, the agent now and then steps away
    /// from someone beside it who looks ill.
    fn shy(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream) -> Option<Action> {
        let first = obs.others.iter().filter(|o| o.visibly_ill && reach(o.dx, o.dy) <= 1).min_by_key(|o| o.id)?;
        if !chance(rng, SHY_STEP * (500 + u32::from(self.temperament.fearfulness)) / 1000) {
            return None;
        }
        let clear = |d: &Dir| {
            let (dx, dy) = d.delta();
            obs.others
                .iter()
                .filter(|o| o.visibly_ill)
                .all(|o| (i32::from(o.dx) - dx).abs().max((i32::from(o.dy) - dy).abs()) > 1)
        };
        let open: Vec<Dir> = Dir::ALL.into_iter().filter(|d| view.dry(*d) && clear(d)).collect();
        if open.is_empty() {
            return None;
        }
        self.shied = Some((first.id, obs.tick));
        self.why_who(Rule::ShyFromIll, first.id);
        let d = open[below(rng, open.len() as u32) as usize];
        self.heading = Some(d);
        Some(Action::Move(d))
    }

    /// What it remembers, for the observer.
    pub(crate) fn summary(&self, numbers: &BrainNumbers) -> MemorySummary {
        let mind = self;
        let mut foods: Vec<FoodValue> = mind
            .tastes
            .iter()
            .filter(|t| t.bites > 0)
            .map(|t| FoodValue { species: t.species, relief: t.value, bites: t.bites })
            .collect();
        foods.sort_by_key(|f| (core::cmp::Reverse(f.relief), f.species));
        let t = mind.now;
        let aversions = mind
            .tastes
            .iter()
            .filter(|ts| ts.averse(t, numbers))
            .map(|ts| FoodAversion {
                species: ts.species,
                since: ts.sick_at,
                until: ts.sick_at.saturating_add(ts.hold(numbers)),
                meals: ts.meals,
                sick: ts.sick,
            })
            .collect();
        let bad_water = mind
            .bad_water
            .iter()
            .filter(|(_, at)| t.saturating_sub(*at) < BAD_WATER_FOR)
            .map(|((x, y), at)| BadWater { x: *x, y: *y, since: *at, until: at + BAD_WATER_FOR })
            .collect();
        let avoiding =
            mind.shied.filter(|(_, at)| t.saturating_sub(*at) < SHY_MEMORY).map(|(id, _)| id).into_iter().collect();
        MemorySummary {
            water_places: mind.water.len() as u32,
            food_places: mind.food.len() as u32,
            home: mind.home,
            camp: mind.camp_memory(),
            water_dried: mind.dried,
            foods,
            aversions,
            bad_water,
            avoiding,
            partners: mind.partner_summary(),
            kin: mind.kin_summary(),
            care: mind.care,
            attached_to: mind.carer(),
        }
    }
}

/// A fever raises the body's set point: its hot core is the fever's own
/// heat, not overheating, unless the air itself is hot.
fn chills(obs: &Observation) -> bool {
    obs.fever && obs.felt_temp <= FEEL_HOT
}

/// The core is heating up (not from a fever).
fn heating(obs: &Observation) -> bool {
    obs.core_temp > CORE_HOT && !chills(obs)
}

/// Feels ill or is in pain: sickness behaviour.
fn unwell(obs: &Observation) -> bool {
    obs.malaise >= MALAISE_ILL || obs.pain >= PAIN_SPARE
}

impl Brain for BrainV0 {
    fn describe(&self) -> BrainInfo {
        BrainInfo { name: NAME.into(), version: VERSION, deterministic: true }
    }

    fn number_defs(&self) -> &'static [NumberDef] {
        NUMBERS
    }

    fn set_numbers(&mut self, overrides: &[Override]) -> Result<(), BrainError> {
        self.numbers = BrainNumbers::apply(overrides).map_err(BrainError::Number)?;
        Ok(())
    }

    fn decide_batch(&mut self, tick: Tick, observations: &[Observation]) -> Vec<Decision> {
        self.decide_batch_explained(tick, observations).0
    }

    fn decide_batch_explained(&mut self, tick: Tick, observations: &[Observation]) -> (Vec<Decision>, Vec<Cause>) {
        // Forget the dead.
        let alive: std::collections::BTreeSet<EntityId> = observations.iter().map(|o| o.agent).collect();
        self.minds.retain(|id, _| alive.contains(id));

        let mut causes = Vec::with_capacity(observations.len());
        let decisions = observations
            .iter()
            .map(|obs| {
                let mut rng = stream(self.seed, self.salt, Subsystem::Brain, obs.agent.0, tick);
                let mind = self.minds.entry(obs.agent).or_default();
                mind.n = self.numbers;
                let action = mind.decide(obs, &mut rng);
                causes.push(std::mem::take(&mut mind.cause));
                Decision { agent: obs.agent, action }
            })
            .collect();
        (decisions, causes)
    }

    fn checkpoint(&self) -> Vec<u8> {
        let mut bytes = postcard::to_allocvec(&CheckpointHead { name: NAME.into(), version: VERSION })
            .expect("checkpoint serializes");
        bytes.extend(postcard::to_allocvec(&self.minds).expect("checkpoint serializes"));
        bytes
    }

    fn memory_summary(&self, agent: EntityId) -> Option<MemorySummary> {
        self.minds.get(&agent).map(|m| m.summary(&self.numbers))
    }

    fn restore(&mut self, checkpoint: &[u8]) -> Result<(), BrainError> {
        // The head is read first, so a checkpoint of another version is
        // told apart from a damaged one whatever its layout.
        let (head, rest): (CheckpointHead, &[u8]) =
            postcard::take_from_bytes(checkpoint).map_err(|e| BrainError::BadCheckpoint(e.to_string()))?;
        if head.name != NAME || head.version != VERSION {
            return Err(BrainError::WrongBrain(format!("{} v{}", head.name, head.version)));
        }
        self.minds = postcard::from_bytes(rest).map_err(|e| BrainError::BadCheckpoint(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_core::{AgentObs, EventKind, HormoneObs, TICKS_PER_YEAR, TickInputs, World};

    fn run(seed: u64, ticks: u64) -> (World, BrainV0, Vec<genesis_core::Event>) {
        let (mut world, mut events) = World::genesis(genesis_pack::mvp(seed)).unwrap();
        let mut brain = BrainV0::new(seed, 0);
        for _ in 0..ticks {
            let t = world.tick();
            let decisions = brain.decide_batch(t, &world.observations());
            events.extend(world.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap());
        }
        (world, brain, events)
    }

    #[test]
    fn deterministic() {
        let (a, ba, _) = run(11, 2000);
        let (b, bb, _) = run(11, 2000);
        assert_eq!(a.state_hash(), b.state_hash());
        assert_eq!(ba, bb);
    }

    #[test]
    fn agents_find_water_and_food() {
        for seed in [1, 2, 3] {
            let (world, brain, events) = run(seed, 3 * TICKS_PER_DAY);
            let drank = events.iter().filter(|e| e.kind == EventKind::Drank).count();
            let ate = events.iter().filter(|e| matches!(e.kind, EventKind::Ate { .. })).count();
            assert!(world.alive() >= 8, "seed {seed}: only {} alive", world.alive());
            assert!(drank > 100 && ate > 100, "seed {seed}: drank {drank}, ate {ate}");
            assert!(brain.remembered_places(EntityId(1)) > 0);
        }
    }

    #[test]
    fn agents_sleep_at_night_next_to_others() {
        // Until 03:00 of the fourth day: the third night.
        let (world, brain, events) = run(3, 3 * TICKS_PER_DAY - 180);
        let cal = world.calendar();
        // Dusk counts as night: the light fades for half an hour.
        let night = |t: Tick| {
            let sky = world.climate().day(cal.day(t) as i64);
            let m = cal.minute_of_day(t);
            m + 30 >= sky.sunset || m < sky.sunrise + 30
        };
        let asleep = events.iter().filter(|e| e.kind == EventKind::FellAsleep);
        let at_night = asleep.clone().filter(|e| night(e.tick)).count();
        let all = asleep.count();
        assert!(at_night * 2 > all, "fell asleep at night {at_night} of {all}");
        assert!(brain.memory_summary(EntityId(1)).is_some_and(|m| m.home.is_some()));
        // Huddling: at three in the second, third and fourth night most
        // sleepers lie next to someone (measured on this seed: 10, 5 and
        // 10 of 10; on seeds 1, 7, 42 and 5 never fewer than 7 of 10).
        let (mut huddled, mut sleepers) = (0, 0);
        for night in 2..=4 {
            let (world, _, _) = run(3, night * TICKS_PER_DAY - 180);
            let state = world.state();
            let asleep: Vec<_> = state
                .pos
                .iter()
                .filter(|(id, _)| matches!(state.activity.get(*id), Some(genesis_core::Activity::Asleep { .. })))
                .map(|(_, p)| *p)
                .collect();
            let beside = asleep
                .iter()
                .filter(|p| asleep.iter().filter(|q| (q.x - p.x).abs().max((q.y - p.y).abs()) <= 1).count() > 1)
                .count();
            assert!(beside * 2 >= asleep.len(), "night {night}: huddled {beside} of {} sleepers", asleep.len());
            huddled += beside;
            sleepers += asleep.len();
        }
        assert!(huddled * 3 >= sleepers * 2, "huddled {huddled} of {sleepers} sleepers in three nights");
    }

    #[test]
    fn learns_what_food_is_worth() {
        let (_, brain, _) = run(2, 3 * TICKS_PER_DAY);
        let learned = brain.minds.values().filter(|m| m.tastes.iter().any(|t| t.bites > 0)).count();
        assert!(learned >= 8, "only {learned} agents learned a taste");
        for m in brain.minds.values() {
            for t in m.tastes.iter().filter(|t| t.bites >= 4) {
                assert!(t.value <= 60_000, "taste {t:?}");
            }
        }
    }

    #[test]
    fn registry_numbers_default_to_the_constants() {
        let n = BrainNumbers::default();
        for def in NUMBERS {
            assert!(def.name.starts_with("brain.") && def.min <= def.default && def.default <= def.max, "{}", def.name);
            let value = n.values().into_iter().find(|(name, _)| *name == def.name).unwrap().1;
            assert_eq!(value, def.default, "{}", def.name);
            // Every number is applied.
            let other = if def.default < def.max { def.default + 1 } else { def.default - 1 };
            let set = BrainNumbers::apply(&[Override { name: def.name.into(), value: other }]).unwrap();
            assert_eq!(set.values().into_iter().find(|(name, _)| *name == def.name).unwrap().1, other);
        }
        assert_eq!(n.values().len(), NUMBERS.len());
        assert_eq!((n.meal_gap, n.taste_window, n.aversion_hold), (60, 8, 180 * TICKS_PER_DAY));
        let mut brain = BrainV0::new(1, 0);
        let e = brain.set_numbers(&[Override { name: "brain.nothing".into(), value: 1 }]).unwrap_err();
        assert!(e.to_string().contains("неизвестное число «brain.nothing»"), "{e}");
        let e = brain.set_numbers(&[Override { name: "brain.averse_risk".into(), value: 0 }]).unwrap_err();
        assert!(e.to_string().contains("от 1 до 1000"), "{e}");
        brain.set_numbers(&[Override { name: "brain.meal_gap".into(), value: 30 }]).unwrap();
        assert_eq!(brain.numbers().meal_gap, 30);
    }

    /// A meal gap of one tick makes every bite a meal: the brain reads its
    /// numbers, and the defaults decide as before.
    #[test]
    fn the_meal_gap_is_read_from_the_numbers() {
        let mut mind = Mind::default();
        for k in 0..5 {
            mind.note_bite(6, k * 2);
        }
        assert_eq!(mind.tastes[0].meals, 1);
        let mut mind = Mind { n: BrainNumbers { meal_gap: 1, ..BrainNumbers::default() }, ..Mind::default() };
        for k in 0..5 {
            mind.note_bite(6, k * 2);
        }
        assert_eq!(mind.tastes[0].meals, 5);
    }

    #[test]
    fn checkpoint_restores_the_same_decisions() {
        let (mut world, mut brain, _) = run(5, 700);
        let mut copy = BrainV0::new(5, 0);
        copy.restore(&brain.checkpoint()).unwrap();
        for _ in 0..300 {
            let t = world.tick();
            let obs = world.observations();
            let a = brain.decide_batch(t, &obs);
            let b = copy.decide_batch(t, &obs);
            assert_eq!(a, b);
            world.step(&TickInputs { tick: t, decisions: a, commands: vec![] }).unwrap();
        }
    }

    /// A daylight view of radius 4 around (20, 20): dry, flat, bare land.
    fn view_obs() -> Observation {
        let mut cells = Vec::new();
        for dy in -4..=4i8 {
            for dx in -4..=4i8 {
                cells.push(CellObs {
                    dx,
                    dy,
                    elevation: 10,
                    rugged: 0,
                    water: false,
                    water_depth_dm: 0,
                    frozen: false,
                    stagnant: false,
                    snow: false,
                    shade: false,
                    species: NO_SPECIES,
                    food: 0,
                    food_seen: true,
                });
            }
        }
        Observation {
            agent: EntityId(1),
            tick: 10_000,
            x: 20,
            y: 20,
            elevation: 10,
            hunger: 100_000,
            thirst: 100_000,
            energy: 800_000,
            health: 1_000_000,
            core_temp: 370,
            felt_temp: 200,
            wet: 0,
            light: 1000,
            asleep: false,
            malaise: 0,
            pain: 0,
            fever: false,
            nausea: 0,
            sex: Sex::Female,
            life_stage: LifeStage::Adult,
            size: 1000,
            pregnant: false,
            lactating: false,
            // A grown body whose hormones allow interest.
            hormones: HormoneObs {
                puberty: 1000,
                estradiol: 700,
                progesterone: 50,
                libido: 675,
                balance: 900,
                ..HormoneObs::default()
            },
            carrying: None,
            carried_by: None,
            nursed_by: None,
            fed: None,
            mated: false,
            temperament: Temperament::default(),
            cells,
            others: Vec::new(),
            far: Vec::new(),
            heard: Vec::new(),
            hands: [None, None],
            pieces_here: Vec::new(),
            stocks_here: Vec::new(),
            placed_here: Vec::new(),
            deaths_seen: Vec::new(),
        }
    }

    fn cell(obs: &mut Observation, dx: i8, dy: i8) -> &mut CellObs {
        obs.cells.iter_mut().find(|c| (c.dx, c.dy) == (dx, dy)).unwrap()
    }

    #[test]
    fn walks_to_much_better_food_and_keeps_going() {
        // Roots underfoot are known to give little per bite, nuts two
        // steps away much more: the agent walks to the nuts, and does not
        // turn back to a richer but poorer-tasting place it remembers.
        let mut mind = Mind {
            tastes: vec![
                Taste { species: 2, value: 49_000, bites: 8, ..Taste::default() },
                Taste { species: 3, value: 7_000, bites: 8, ..Taste::default() },
            ],
            ..Mind::default()
        };
        mind.food.insert((20, 30), FoodPlace { species: 3, units: 11, seen: 9_990 });
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut obs = view_obs();
        obs.hunger = 500_000;
        *cell(&mut obs, 0, 0) = CellObs { species: 3, food: 6, ..*cell(&mut obs, 0, 0) };
        // One nut only: by amount the roots here look the better place.
        *cell(&mut obs, 2, 0) = CellObs { species: 2, food: 1, ..*cell(&mut obs, 2, 0) };
        assert_eq!(mind.decide(&obs, &mut rng), Action::Move(Dir::E));
        assert_eq!(mind.cause.rule, Rule::GoToBetterFood);
        assert_eq!(mind.cause.instead, Some(Rule::EatHere));
        assert_eq!(mind.cause.drive, Some(Drive::Hunger(50)));
        assert_eq!(mind.cause.target, Some(Target { x: 22, y: 20, from: TargetFrom::Sight }));
        // One step on, on bare ground, the nuts are still the target.
        let mut next = view_obs();
        next.tick += 1;
        next.x += 1;
        next.hunger = 500_000;
        *cell(&mut next, -1, 0) = CellObs { species: 3, food: 6, ..*cell(&mut next, -1, 0) };
        *cell(&mut next, 1, 0) = CellObs { species: 2, food: 1, ..*cell(&mut next, 1, 0) };
        assert_eq!(mind.decide(&next, &mut rng), Action::Move(Dir::E));
    }

    #[test]
    fn a_heating_body_seeks_shade_apart_from_others() {
        let mut mind = Mind::default();
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut obs = view_obs();
        obs.felt_temp = 380;
        obs.core_temp = 382;
        // Shade one step west, but someone lies there; free shade two steps east.
        cell(&mut obs, -1, 0).shade = true;
        cell(&mut obs, 2, 0).shade = true;
        obs.others.push(AgentObs {
            id: EntityId(2),
            dx: -1,
            dy: 0,
            asleep: false,
            visibly_ill: false,
            life_stage: LifeStage::Adult,
            sex: Sex::Male,
            carried: false,
            distress: false,
            pregnant_visible: false,
            nursed: false,
            harm: Default::default(),
        });
        // It sets off at once or after a short pause.
        let first = (0..5).map(|_| mind.decide(&obs, &mut rng)).find(|a| *a != Action::Rest);
        assert_eq!(first, Some(Action::Move(Dir::E)));
        // In the shade and alone: it keeps still.
        let mut there = view_obs();
        there.felt_temp = 350;
        there.core_temp = 382;
        cell(&mut there, 0, 0).shade = true;
        assert_eq!(mind.decide(&there, &mut rng), Action::Rest);
        // An overheating sleeper wakes up to move.
        let asleep = Observation { asleep: true, cells: Vec::new(), core_temp: 386, ..view_obs() };
        assert_eq!(mind.decide(&asleep, &mut rng), Action::Idle);
    }

    #[test]
    fn hunger_wakes_a_sleeper_at_night_only_for_food_known_nearby() {
        let mut mind = Mind::default();
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let night =
            Observation { asleep: true, cells: Vec::new(), light: 20, hunger: 900_000, energy: 500_000, ..view_obs() };
        assert_eq!(mind.decide(&night, &mut rng), Action::Sleep);
        mind.food.insert((25, 22), FoodPlace { species: 2, units: 5, seen: 9_000 });
        assert_eq!(mind.decide(&night, &mut rng), Action::Idle);
    }

    #[test]
    fn a_sleeper_woken_by_cold_stays_up_to_warm() {
        let mut mind = Mind::default();
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let freezing = Observation { light: 20, core_temp: 350, felt_temp: -80, energy: 140_000, ..view_obs() };
        // Too tired to stay up: cold does not wake it for nothing.
        let asleep = Observation { asleep: true, cells: Vec::new(), ..freezing.clone() };
        assert_eq!(mind.decide(&asleep, &mut rng), Action::Sleep);
        // Rested enough: it wakes, and then keeps moving instead of lying
        // down again at once (it used to flip every minute or two).
        let rested = Observation { energy: 160_000, ..asleep.clone() };
        assert_eq!(mind.decide(&rested, &mut rng), Action::Idle);
        for k in 1..60 {
            let up = Observation { tick: freezing.tick + k, ..freezing.clone() };
            assert_ne!(mind.decide(&up, &mut rng), Action::Sleep, "tick {k}");
        }
        let later = Observation { tick: freezing.tick + 60, ..freezing.clone() };
        assert_eq!(mind.decide(&later, &mut rng), Action::Sleep);
    }

    /// A tiny world for one mind: flat dry land, some shade, others lying
    /// still. The felt temperature follows the core's rules: air, shade in
    /// the sun, walking and company warm.
    struct Sim {
        pos: (i32, i32),
        air: i16,
        light: u16,
        shade: Vec<(i32, i32)>,
        others: Vec<(i32, i32)>,
        tick: Tick,
        moved: bool,
        asleep: bool,
        trail: Vec<(i32, i32)>,
    }

    impl Sim {
        fn new(pos: (i32, i32), air: i16, light: u16) -> Self {
            let (shade, others, trail) = (Vec::new(), Vec::new(), vec![pos]);
            Self { pos, air, light, shade, others, tick: 10_000, moved: false, asleep: false, trail }
        }

        fn obs(&self) -> Observation {
            let mut obs = view_obs();
            (obs.tick, obs.x, obs.y, obs.light, obs.asleep) =
                (self.tick, self.pos.0, self.pos.1, self.light, self.asleep);
            obs.energy = 900_000;
            for c in &mut obs.cells {
                c.shade = self.shade.contains(&(self.pos.0 + i32::from(c.dx), self.pos.1 + i32::from(c.dy)));
            }
            for (i, o) in self.others.iter().enumerate() {
                let (dx, dy) = (o.0 - self.pos.0, o.1 - self.pos.1);
                if dx.abs().max(dy.abs()) <= 4 {
                    obs.others.push(AgentObs {
                        id: EntityId(i as u64 + 2),
                        dx: dx as i8,
                        dy: dy as i8,
                        asleep: true,
                        visibly_ill: false,
                        life_stage: LifeStage::Adult,
                        sex: Sex::Male,
                        carried: false,
                        distress: false,
                        pregnant_visible: false,
                        nursed: false,
                        harm: Default::default(),
                    });
                }
            }
            let mut felt = i32::from(self.air);
            if self.shade.contains(&self.pos) && self.light >= 600 && self.air >= 200 {
                felt -= 30;
            }
            felt += 20 * i32::from(self.moved);
            felt += 15 * obs.others.iter().filter(|o| reach(o.dx, o.dy) <= 1).count().min(3) as i32;
            obs.felt_temp = felt as i16;
            obs
        }

        /// Lets `mind` live `ticks` minutes here.
        fn run(&mut self, mind: &mut Mind, ticks: u64) {
            for _ in 0..ticks {
                let mut rng = stream(1, 0, Subsystem::Brain, 1, self.tick);
                let action = mind.decide(&self.obs(), &mut rng);
                self.moved = false;
                match action {
                    Action::Move(d) if !self.asleep => {
                        let (dx, dy) = d.delta();
                        self.pos = (self.pos.0 + dx, self.pos.1 + dy);
                        self.moved = true;
                    }
                    Action::Sleep => self.asleep = true,
                    _ => self.asleep = false,
                }
                self.tick += 1;
                self.trail.push(self.pos);
            }
        }

        /// Steps straight back to the cell of the tick before.
        fn back_steps(&self) -> usize {
            self.trail.windows(3).filter(|w| w[0] == w[2] && w[0] != w[1]).count()
        }
    }

    #[test]
    fn heat_does_not_send_an_agent_back_and_forth_between_shade_and_sun() {
        // Shade underfoot, sun all around, the camp far away. On a warm day
        // (the open air 26.2 °C) the agent walks to it; in the heat (29 °C)
        // it rests in the shade. Either way it does not step out into the
        // sun and back again because its own step changed what it feels.
        for (air, walks) in [(262, true), (290, false)] {
            let mut mind = Mind { camp: Some(Camp::new((60, 20), 0, true)), ..Mind::default() };
            let mut sim = Sim::new((20, 20), air, 1000);
            sim.shade = vec![(20, 20)];
            sim.run(&mut mind, 120);
            assert!(sim.back_steps() <= 1, "air {air}: {} steps back: {:?}", sim.back_steps(), sim.trail);
            assert_eq!(sim.pos.0 > 30, walks, "air {air}: ended at {:?}", sim.pos);
        }
    }

    #[test]
    fn a_warm_evening_does_not_send_an_agent_back_and_forth_beside_a_sleeper() {
        // Dark, 26.5 °C: lying beside one sleeper stays comfortable, so the
        // agent lies down there and falls asleep.
        let mut mind = Mind::default();
        let mut sim = Sim::new((20, 20), 265, 100);
        sim.others = vec![(23, 20)];
        sim.run(&mut mind, 60);
        assert!(sim.back_steps() <= 1, "{} steps back: {:?}", sim.back_steps(), sim.trail);
        assert!(sim.asleep && reach((sim.pos.0 - 23) as i8, 0) <= 1, "{:?}", sim.trail);
        // 28 °C: too warm for company; it sleeps apart, where it is.
        let mut mind = Mind::default();
        let mut sim = Sim::new((20, 20), 280, 100);
        sim.others = vec![(21, 20)];
        sim.run(&mut mind, 60);
        assert!(sim.back_steps() <= 1, "{} steps back: {:?}", sim.back_steps(), sim.trail);
        assert!(sim.asleep && (sim.pos.0 - 21).abs() > 1, "{:?}", sim.trail);
    }

    #[test]
    fn a_reached_company_place_is_not_left_for_home_and_back() {
        // Others were seen two cells east a moment ago; home is far west.
        let mut mind = Mind { home: Some((10, 20)), ..Mind::default() };
        mind.company.insert(EntityId(2), Seen { x: 42, y: 20, tick: 10_000, asleep: false });
        let mut sim = Sim::new((40, 20), 200, 1000);
        sim.run(&mut mind, 80);
        assert!(sim.back_steps() <= 3, "{} steps back: {:?}", sim.back_steps(), sim.trail);
        assert!((38..=46).contains(&sim.pos.0), "{:?}", sim.pos);
    }

    #[test]
    fn a_full_food_memory_keeps_the_better_food_walked_to() {
        // The memory is full of rich places far away; a single nut two
        // steps off is worth less than any of them, yet it is the food
        // walked to, so it is not forgotten to make room.
        let mut mind = Mind {
            tastes: vec![
                Taste { species: 2, value: 49_000, bites: 8, ..Taste::default() },
                Taste { species: 3, value: 4_600, bites: 8, ..Taste::default() },
            ],
            ..Mind::default()
        };
        for i in 0..FOOD_LIMIT as i32 {
            mind.food.insert((100 + i % 16, 100 + i / 16), FoodPlace { species: 2, units: 12, seen: 9_990 });
        }
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut obs = view_obs();
        obs.hunger = 500_000;
        *cell(&mut obs, 0, 0) = CellObs { species: 3, food: 1, ..*cell(&mut obs, 0, 0) };
        *cell(&mut obs, 2, 0) = CellObs { species: 2, food: 1, ..*cell(&mut obs, 2, 0) };
        assert_eq!(mind.decide(&obs, &mut rng), Action::Move(Dir::E));
        // One step on, the roots behind, the nut ahead: still the target.
        let mut next = view_obs();
        (next.tick, next.x, next.hunger) = (obs.tick + 1, obs.x + 1, 500_000);
        *cell(&mut next, -1, 0) = CellObs { species: 3, food: 1, ..*cell(&mut next, -1, 0) };
        *cell(&mut next, 1, 0) = CellObs { species: 2, food: 1, ..*cell(&mut next, 1, 0) };
        assert_eq!(mind.decide(&next, &mut rng), Action::Move(Dir::E));
        assert!(mind.food.contains_key(&(22, 20)));
        assert!(mind.food.len() <= FOOD_LIMIT);
    }

    #[test]
    fn a_hot_group_in_the_sun_moves_to_free_shade() {
        // Noon, air 27 °C, two others lying beside it: the agent feels 30 °C.
        // Free shade lies 3 cells south: it goes there and stays.
        let mut mind = Mind::default();
        let mut sim = Sim::new((20, 20), 270, 1000);
        sim.others = vec![(21, 20), (19, 20)];
        sim.shade = vec![(20, 23)];
        assert_eq!(sim.obs().felt_temp, 300);
        sim.run(&mut mind, 60);
        let in_sun = sim.trail.iter().filter(|p| !sim.shade.contains(p)).count();
        assert!(sim.shade.contains(&sim.pos), "in the sun at {:?} after 60 ticks: {:?}", sim.pos, sim.trail);
        assert!(in_sun <= 15, "{in_sun} ticks in the sun: {:?}", sim.trail);
        assert!(sim.back_steps() == 0, "{} steps back: {:?}", sim.back_steps(), sim.trail);
    }

    /// Lets a cold (not wading), hungry mind walk for `ticks` minutes on
    /// flat land with shallow water at `water` and food at `food`; `salt`
    /// keys its random stream. Returns the trail and whether it ate.
    fn walk_to_food(
        mind: &mut Mind,
        water: &[(i32, i32)],
        food: (i32, i32),
        ticks: u64,
        salt: u64,
    ) -> (Vec<(i32, i32)>, bool) {
        let mut pos = (20, 20);
        let mut trail = vec![pos];
        for tick in 0..ticks {
            let mut obs = view_obs();
            (obs.tick, obs.x, obs.y, obs.hunger, obs.felt_temp) = (10_000 + tick, pos.0, pos.1, 400_000, 100);
            for c in &mut obs.cells {
                let p = (pos.0 + i32::from(c.dx), pos.1 + i32::from(c.dy));
                if water.contains(&p) {
                    (c.water, c.water_depth_dm) = (true, 2);
                }
                if p == food {
                    (c.species, c.food) = (2, 10);
                }
            }
            let mut rng = stream(1, salt, Subsystem::Brain, 1, obs.tick);
            match mind.decide(&obs, &mut rng) {
                Action::Move(d) => {
                    let (dx, dy) = d.delta();
                    let next = (pos.0 + dx, pos.1 + dy);
                    assert!(!water.contains(&next), "a cold agent waded into {next:?}");
                    pos = next;
                }
                Action::Eat => return (trail, true),
                _ => {}
            }
            trail.push(pos);
        }
        (trail, false)
    }

    /// Steps that close a loop of four cells (a square walked round).
    fn square_steps(trail: &[(i32, i32)]) -> usize {
        trail.windows(5).filter(|w| w[0] == w[4] && (1..4).all(|i| w[i] != w[0])).count()
    }

    #[test]
    fn walks_round_a_pond_to_food() {
        // Rich food 4 cells north, a pond 3 cells wide in between, both
        // sides of it open: the agent goes round, on either side.
        for salt in 0..8 {
            let mut mind = Mind {
                tastes: vec![Taste { species: 2, value: 49_000, bites: 8, ..Taste::default() }],
                ..Mind::default()
            };
            let (trail, ate) = walk_to_food(&mut mind, &[(19, 18), (20, 18), (21, 18)], (20, 16), 90, salt);
            assert!(ate, "never reached the food: {trail:?}");
            assert!(trail.len() <= 12, "a long way round: {trail:?}");
        }
        // A wider pond, bent towards the agent.
        let pond = [(17, 17), (18, 17), (19, 17), (20, 17), (21, 17), (22, 17), (23, 17), (17, 18), (23, 18)];
        for salt in 0..8 {
            let mut mind = Mind {
                tastes: vec![Taste { species: 2, value: 49_000, bites: 8, ..Taste::default() }],
                ..Mind::default()
            };
            let (trail, ate) = walk_to_food(&mut mind, &pond, (20, 15), 120, salt);
            assert!(ate, "never reached the food: {trail:?}");
            assert_eq!(square_steps(&trail), 0, "{trail:?}");
        }
    }

    #[test]
    fn food_out_of_reach_is_given_up_and_left() {
        // Food on an islet in a ring of water, out of reach without
        // wading: the agent does not walk round and round it for hours,
        // and once it gave up it does not take the islet up again at once.
        let food = (20, 15);
        let ring: Vec<(i32, i32)> =
            (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (food.0 + dx, food.1 + dy))).filter(|p| *p != food).collect();
        let mut mind =
            Mind { tastes: vec![Taste { species: 2, value: 49_000, bites: 8, ..Taste::default() }], ..Mind::default() };
        let (trail, ate) = walk_to_food(&mut mind, &ring, food, 240, 0);
        assert!(!ate);
        assert!(square_steps(&trail) <= 4, "{} square steps: {trail:?}", square_steps(&trail));
        let near = trail.iter().skip(90).filter(|p| chebyshev(p.0, p.1, food.0, food.1) <= 3).count();
        assert!(near <= 20, "{near} of the last 150 ticks next to the islet: {trail:?}");
    }

    /// `obs` standing on `food` units of `species`.
    fn on_food(mut obs: Observation, species: u16, food: u16) -> Observation {
        *cell(&mut obs, 0, 0) = CellObs { species, food, ..*cell(&mut obs, 0, 0) };
        obs
    }

    #[test]
    fn a_new_food_followed_by_nausea_is_avoided_a_familiar_one_is_not() {
        // Roots (3) are a staple of many meals; species 6 is new to it.
        let staple = Taste { species: 3, value: 20_000, bites: 8, meals: 30, last_bite: 9_000, ..Taste::default() };
        let mut mind = Mind { tastes: vec![staple], ..Mind::default() };
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let hungry = Observation { hunger: 500_000, ..view_obs() };
        assert_eq!(mind.decide(&on_food(hungry.clone(), 6, 8), &mut rng), Action::Eat);
        let roots = Observation { tick: hungry.tick + 30, ..on_food(hungry.clone(), 3, 8) };
        assert_eq!(mind.decide(&roots, &mut rng), Action::Eat);
        // Two hours later the stomach turns.
        let sick = Observation { tick: hungry.tick + 120, nausea: 300, malaise: 300, ..view_obs() };
        mind.decide(&sick, &mut rng);
        let later = Observation { tick: hungry.tick + 3 * TICKS_PER_DAY, ..hungry.clone() };
        assert_ne!(mind.decide(&on_food(later.clone(), 6, 8), &mut rng), Action::Eat);
        assert_eq!(mind.decide(&on_food(later.clone(), 3, 8), &mut rng), Action::Eat);
        assert_eq!(mind.worth(6, 8), 0);
        // The observer sees what it avoids, and since when.
        let summary = BrainV0 {
            seed: 1,
            salt: 0,
            numbers: BrainNumbers::default(),
            minds: BTreeMap::from([(EntityId(1), mind.clone())]),
        }
        .memory_summary(EntityId(1))
        .unwrap();
        assert_eq!(summary.aversions.len(), 1);
        assert_eq!((summary.aversions[0].species, summary.aversions[0].since), (6, sick.tick));
        assert!(summary.bad_water.is_empty(), "a new food was to blame, not the water");
        // Starving, it eats even that; long after, it tries it again.
        let starving = Observation { hunger: 950_000, ..later.clone() };
        assert_eq!(mind.decide(&on_food(starving, 6, 8), &mut rng), Action::Eat);
        let much_later = Observation { tick: sick.tick + AVERSION_HOLD + 1, ..hungry.clone() };
        assert_eq!(mind.decide(&on_food(much_later, 6, 8), &mut rng), Action::Eat);
    }

    #[test]
    fn a_feverish_agent_on_a_cold_day_rests_instead_of_seeking_cool() {
        // Fever lifts the core above the heat mark; water is one cell away.
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut ill = Observation { malaise: 400, fever: true, core_temp: 381, felt_temp: 50, ..view_obs() };
        let c = cell(&mut ill, 1, 0);
        c.water = true;
        c.water_depth_dm = 2;
        let mut mind = Mind::default();
        mind.water.insert((21, 20), 9_000);
        for k in 0..30 {
            let a = mind.decide(&Observation { tick: ill.tick + k, ..ill.clone() }, &mut rng);
            assert_eq!(a, Action::Rest, "tick {k}");
        }
        // The same heat without a fever is overheating: it moves to cool.
        let mut hot = Mind::default();
        hot.water.insert((21, 20), 9_000);
        let plain = Observation { fever: false, malaise: 0, ..ill.clone() };
        let acts: Vec<Action> =
            (0..30).map(|k| hot.decide(&Observation { tick: ill.tick + k, ..plain.clone() }, &mut rng)).collect();
        assert!(acts.iter().any(|a| matches!(a, Action::Move(_))), "{acts:?}");
    }

    #[test]
    fn a_feverish_agent_sleeps_beside_the_sleepers_at_night() {
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let others = vec![
            AgentObs {
                id: EntityId(2),
                dx: 1,
                dy: 0,
                asleep: true,
                visibly_ill: false,
                life_stage: LifeStage::Adult,
                sex: Sex::Male,
                carried: false,
                distress: false,
                pregnant_visible: false,
                nursed: false,
                harm: Default::default(),
            },
            AgentObs {
                id: EntityId(3),
                dx: 0,
                dy: 1,
                asleep: true,
                visibly_ill: false,
                life_stage: LifeStage::Adult,
                sex: Sex::Male,
                carried: false,
                distress: false,
                pregnant_visible: false,
                nursed: false,
                harm: Default::default(),
            },
        ];
        let night = Observation {
            malaise: 400,
            fever: true,
            core_temp: 381,
            felt_temp: 34,
            light: 0,
            energy: 400_000,
            others,
            ..view_obs()
        };
        let mut mind = Mind::default();
        let acts: Vec<Action> =
            (0..10).map(|k| mind.decide(&Observation { tick: night.tick + k, ..night.clone() }, &mut rng)).collect();
        assert!(acts.iter().all(|a| !matches!(a, Action::Move(_))), "{acts:?}");
        assert!(acts.contains(&Action::Sleep), "{acts:?}");
    }

    #[test]
    fn water_followed_by_nausea_is_avoided_unless_very_thirsty() {
        let mut mind = Mind::default();
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut thirsty = Observation { thirst: 400_000, ..view_obs() };
        // Water beside it; it knows of more six cells east.
        *cell(&mut thirsty, 1, 0) = CellObs { water: true, water_depth_dm: 2, ..*cell(&mut thirsty, 1, 0) };
        mind.water.insert((26, 20), 9_000);
        assert_eq!(mind.decide(&thirsty, &mut rng), Action::Drink);
        // Ten hours later, with nothing eaten, the stomach turns.
        let sick = Observation { tick: thirsty.tick + 600, nausea: 300, thirst: 20_000, ..view_obs() };
        mind.decide(&sick, &mut rng);
        assert_eq!(mind.bad_water.len(), 1);
        // Back there and thirsty: it goes to the other water instead.
        let back = Observation { tick: sick.tick + 60, ..thirsty.clone() };
        let action = mind.decide(&back, &mut rng);
        assert!(matches!(action, Action::Move(d) if d.delta().0 > 0), "{action:?}");
        // Very thirsty, it drinks there all the same.
        let parched = Observation { tick: back.tick + 1, thirst: 700_000, ..thirsty.clone() };
        assert_eq!(mind.decide(&parched, &mut rng), Action::Drink);
    }

    #[test]
    fn an_ill_agent_gets_near_water_and_lies_still() {
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let ill = Observation { malaise: 400, energy: 800_000, ..view_obs() };
        // Water it knows is far: it goes there first.
        let mut mind = Mind::default();
        mind.water.insert((40, 20), 9_000);
        assert_eq!(mind.decide(&ill, &mut rng), Action::Move(Dir::E));
        // Near water: it lies still, tick after tick.
        let mut mind = Mind::default();
        mind.water.insert((24, 20), 9_000);
        for k in 0..30 {
            let obs = Observation { tick: ill.tick + k, ..ill.clone() };
            assert_eq!(mind.decide(&obs, &mut rng), Action::Rest, "tick {k}");
        }
        // Asleep by day it sleeps on, where a healthy agent would get up.
        let asleep = Observation { asleep: true, cells: Vec::new(), energy: 800_000, ..view_obs() };
        assert_eq!(mind.decide(&Observation { malaise: 400, ..asleep.clone() }, &mut rng), Action::Sleep);
        assert_eq!(mind.decide(&asleep, &mut rng), Action::Idle);
    }

    #[test]
    fn a_hurt_agent_does_not_walk_about() {
        // Someone four cells off: a healthy agent walks over, a hurt one stays.
        let other = AgentObs {
            id: EntityId(2),
            dx: 4,
            dy: 0,
            asleep: false,
            visibly_ill: false,
            life_stage: LifeStage::Adult,
            sex: Sex::Male,
            carried: false,
            distress: false,
            pregnant_visible: false,
            nursed: false,
            harm: Default::default(),
        };
        let well = Observation { others: vec![other], ..view_obs() };
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        assert_eq!(Mind::default().decide(&well, &mut rng), Action::Move(Dir::E));
        let mut mind = Mind::default();
        for k in 0..30 {
            let hurt = Observation { tick: well.tick + k, pain: 400, ..well.clone() };
            assert_eq!(mind.decide(&hurt, &mut rng), Action::Rest, "tick {k}");
        }
    }

    #[test]
    fn a_healthy_agent_steps_away_from_one_who_looks_ill() {
        let beside = |visibly_ill: bool| AgentObs {
            id: EntityId(2),
            dx: 1,
            dy: 0,
            asleep: false,
            visibly_ill,
            life_stage: LifeStage::Adult,
            sex: Sex::Male,
            carried: false,
            distress: false,
            pregnant_visible: false,
            nursed: false,
            harm: Default::default(),
        };
        let steps_away = |visibly_ill: bool| {
            let mut mind = Mind::default();
            let mut stepped = 0;
            for k in 0..200 {
                let obs = Observation { tick: 10_000 + k, others: vec![beside(visibly_ill)], ..view_obs() };
                let mut rng = stream(1, 0, Subsystem::Brain, 1, obs.tick);
                if let Action::Move(d) = mind.decide(&obs, &mut rng) {
                    stepped += usize::from(d.delta().0 < 0);
                }
            }
            (stepped, mind)
        };
        let (from_ill, mind) = steps_away(true);
        let (from_well, _) = steps_away(false);
        // Weak: now and then, not at once.
        assert!((10..=60).contains(&from_ill), "stepped away {from_ill} times of 200");
        assert!(from_well < from_ill / 2, "stepped away from a healthy one {from_well} times");
        assert_eq!(mind.shied.map(|(id, _)| id), Some(EntityId(2)));
    }

    /// The cause of one decision of `mind` on `obs`.
    fn decide_why(mind: &mut Mind, obs: &Observation) -> (Action, Cause) {
        let mut rng = stream(1, 0, Subsystem::Brain, obs.agent.0, obs.tick);
        let action = mind.decide(obs, &mut rng);
        (action, std::mem::take(&mut mind.cause))
    }

    #[test]
    fn the_cause_names_the_rule_for_needs_within_reach() {
        // Thirsty beside water: it drinks, because of thirst.
        let mut obs = view_obs();
        obs.thirst = 500_000;
        cell(&mut obs, 1, 0).water = true;
        cell(&mut obs, 1, 0).water_depth_dm = 2;
        let (a, c) = decide_why(&mut Mind::default(), &obs);
        assert_eq!(a, Action::Drink);
        assert_eq!((c.rule, c.drive, c.target), (Rule::DrinkHere, Some(Drive::Thirst(50)), None));
        // Hungry on food: it eats.
        let mut obs = view_obs();
        obs.hunger = 400_000;
        *cell(&mut obs, 0, 0) = CellObs { species: 3, food: 6, ..*cell(&mut obs, 0, 0) };
        let (a, c) = decide_why(&mut Mind::default(), &obs);
        assert_eq!(a, Action::Eat);
        assert_eq!((c.rule, c.drive), (Rule::EatHere, Some(Drive::Hunger(40))));
        // Exhausted: it falls asleep where it is.
        let obs = Observation { energy: 10_000, ..view_obs() };
        let (a, c) = decide_why(&mut Mind::default(), &obs);
        assert_eq!(a, Action::Sleep);
        assert_eq!((c.rule, c.drive), (Rule::Collapse, Some(Drive::Energy(1))));
    }

    #[test]
    fn the_cause_names_a_remembered_target_out_of_sight() {
        // Thirsty, no water in sight, water remembered six cells east: the
        // agent walks there, and the record says the place is remembered.
        let mut mind = Mind::default();
        mind.water.insert((26, 20), 9_000);
        let obs = Observation { thirst: 500_000, ..view_obs() };
        let (a, c) = decide_why(&mut mind, &obs);
        assert_eq!(a, Action::Move(Dir::E));
        assert_eq!(c.rule, Rule::GoToWater);
        assert_eq!(c.drive, Some(Drive::Thirst(50)));
        assert_eq!(c.target, Some(Target { x: 26, y: 20, from: TargetFrom::Memory }));
        // Hungry with no food known: it explores a region not seen lately.
        let obs = Observation { hunger: 600_000, ..view_obs() };
        let (a, c) = decide_why(&mut Mind::default(), &obs);
        assert!(matches!(a, Action::Move(_)), "{a:?}");
        assert_eq!(c.rule, Rule::SearchFood);
        assert_eq!(c.target.map(|t| t.from), Some(TargetFrom::Unexplored));
    }

    #[test]
    fn the_cause_tells_why_a_sleeper_sleeps_on_or_wakes() {
        let night = Observation { asleep: true, light: 0, energy: 900_000, ..view_obs() };
        let (a, c) = decide_why(&mut Mind::default(), &night);
        assert_eq!((a, c.rule), (Action::Sleep, Rule::KeepsSleeping));
        let thirsty = Observation { thirst: WAKE_THIRST, ..night.clone() };
        let (a, c) = decide_why(&mut Mind::default(), &thirsty);
        assert_eq!(a, Action::Idle);
        assert_eq!((c.rule, c.drive), (Rule::WokenByNeed, Some(Drive::Thirst(Drive::percent(WAKE_THIRST)))));
        let day = Observation { asleep: true, energy: 990_000, ..view_obs() };
        let (a, c) = decide_why(&mut Mind::default(), &day);
        assert_eq!((a, c.rule), (Action::Idle, Rule::WakesRested));
    }

    #[test]
    fn a_wound_that_stops_a_step_keeps_the_plan_it_overrode() {
        // Lame from walking, a hungry agent that would walk to food rests:
        // the record names the wound and the walk it set aside.
        let mut mind = Mind { limp: LIMP_SORE, ..Mind::default() };
        mind.food.insert((26, 20), FoodPlace { species: 3, units: 11, seen: 9_990 });
        mind.tastes.push(Taste { species: 3, value: 40_000, bites: 8, ..Taste::default() });
        let obs = Observation { hunger: 300_000, pain: PAIN_SPARE, ..view_obs() };
        let (a, c) = decide_why(&mut mind, &obs);
        assert_eq!(a, Action::Rest);
        assert_eq!(c.rule, Rule::SpareWound);
        assert_eq!(c.instead, Some(Rule::GoToFood));
        assert_eq!(c.drive, Some(Drive::Pain(Drive::of_mille(PAIN_SPARE))));
    }

    #[test]
    fn every_decision_of_a_running_world_has_a_cause_and_the_same_action() {
        let (mut world, _) = World::genesis(genesis_pack::mvp(7)).unwrap();
        let mut plain = BrainV0::new(7, 0);
        let mut told = BrainV0::new(7, 0);
        let mut rules = std::collections::BTreeSet::new();
        for _ in 0..2 * TICKS_PER_DAY {
            let t = world.tick();
            let obs = world.observations();
            let decisions = plain.decide_batch(t, &obs);
            let (same, causes) = told.decide_batch_explained(t, &obs);
            assert_eq!(decisions, same);
            assert_eq!(causes.len(), decisions.len());
            for c in &causes {
                assert_ne!(c.rule, Rule::Unknown, "tick {t}");
                rules.insert(c.rule);
            }
            world.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap();
        }
        assert_eq!(plain, told, "the cause record is not part of the memory");
        assert!(rules.len() >= 15, "only {} rules fired: {rules:?}", rules.len());
    }

    fn agent(id: u64, dx: i8, dy: i8, sex: Sex, stage: LifeStage) -> AgentObs {
        AgentObs {
            id: EntityId(id),
            dx,
            dy,
            asleep: false,
            visibly_ill: false,
            life_stage: stage,
            sex,
            carried: false,
            distress: false,
            pregnant_visible: false,
            nursed: false,
            harm: Default::default(),
        }
    }

    pub(crate) fn at(obs: &Observation, tick: Tick, others: Vec<AgentObs>) -> Observation {
        Observation { tick, others, ..obs.clone() }
    }

    #[test]
    fn a_mother_never_courts_the_son_she_nursed() {
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut mind = Mind::default();
        let base = view_obs();
        // She holds her newborn son (A5) and nurses him.
        let held = Observation {
            carrying: Some(EntityId(5)),
            lactating: true,
            others: vec![AgentObs { carried: true, ..agent(5, 0, 0, Sex::Male, LifeStage::Infant) }],
            ..base.clone()
        };
        for k in 0..120 {
            mind.decide(&Observation { tick: base.tick + k, ..held.clone() }, &mut rng);
        }
        let kin = mind.kin_summary();
        assert!(kin.iter().any(|k| k.agent == EntityId(5) && k.cues.contains(&crate::KinCue::Carried)), "{kin:?}");
        // Grown up, he stands beside her, and so does a stranger (A9).
        let t = base.tick + 20 * genesis_core::TICKS_PER_YEAR;
        mind.urge = 1000;
        let both = vec![agent(5, 1, 0, Sex::Male, LifeStage::Adult), agent(9, -1, 0, Sex::Male, LifeStage::Adult)];
        assert_eq!(mind.decide(&at(&base, t, both), &mut rng), Action::Mate(EntityId(9)));
        // With only her son beside her she courts no one.
        mind.courting = None;
        for k in 1..100 {
            let a = mind.decide(&at(&base, t + k, vec![agent(5, 1, 0, Sex::Male, LifeStage::Adult)]), &mut rng);
            assert_ne!(a, Action::Mate(EntityId(5)));
        }
    }

    #[test]
    fn no_courting_until_the_body_allows_it() {
        let mut rng = stream(1, 0, Subsystem::Brain, 4, 0);
        let mut mind = Mind::default();
        let base = view_obs();
        let stranger = || vec![agent(9, 1, 0, Sex::Male, LifeStage::Adult)];
        // A body before menarche, or in the luteal days, or nursing with
        // high prolactin: the urge is there, but she courts no one.
        for libido in [0, kin::LIBIDO_MIN - 1] {
            let cold = Observation { hormones: HormoneObs { libido, ..base.hormones }, ..base.clone() };
            mind.urge = 1000;
            mind.courting = None;
            for k in 0..100 {
                let a = mind.decide(&at(&cold, base.tick + k, stranger()), &mut rng);
                assert_ne!(a, Action::Mate(EntityId(9)), "libido {libido}");
            }
        }
        // Her hormones allow it: she courts him.
        mind.urge = 1000;
        let t = base.tick + 200;
        assert_eq!(mind.decide(&at(&base, t, stranger()), &mut rng), Action::Mate(EntityId(9)));
    }

    #[test]
    fn a_father_takes_the_infant_of_his_partner_for_his_own() {
        let mut rng = stream(1, 0, Subsystem::Brain, 2, 0);
        let mut mind = Mind::default();
        let base = Observation { sex: Sex::Male, ..view_obs() };
        // He mates with A3.
        mind.courting = Some((EntityId(3), base.tick));
        let partner = vec![agent(3, 1, 0, Sex::Female, LifeStage::Adult)];
        mind.decide(&Observation { mated: true, ..at(&base, base.tick, partner) }, &mut rng);
        // Nine months later he first sees A7, an infant in her arms.
        let t = base.tick + 280 * TICKS_PER_DAY;
        let mother_and_child = vec![
            agent(3, 1, 0, Sex::Female, LifeStage::Adult),
            AgentObs { carried: true, ..agent(7, 1, 0, Sex::Female, LifeStage::Infant) },
        ];
        mind.decide(&at(&base, t, mother_and_child), &mut rng);
        let kin = mind.kin_summary();
        assert!(kin.iter().any(|k| k.agent == EntityId(7) && k.cues == [crate::KinCue::MateInfant]), "{kin:?}");
        // Back after a long time away, he first sees her next one (A6) in
        // her arms at 4 months old: his too.
        let t2 = base.tick + (270 + 120) * TICKS_PER_DAY;
        let later = vec![
            agent(3, 1, 0, Sex::Female, LifeStage::Adult),
            AgentObs { carried: true, ..agent(6, 1, 0, Sex::Female, LifeStage::Infant) },
        ];
        mind.decide(&at(&base, t2, later), &mut rng);
        let kin = mind.kin_summary();
        assert!(kin.iter().any(|k| k.agent == EntityId(6) && k.cues == [crate::KinCue::MateInfant]), "{kin:?}");
        // Grown up, she is never courted; a stranger (A8) is.
        let t = t + 17 * genesis_core::TICKS_PER_YEAR;
        mind.urge = 1000;
        let both = vec![agent(7, 1, 0, Sex::Female, LifeStage::Adult), agent(8, 0, 1, Sex::Female, LifeStage::Adult)];
        assert_eq!(mind.decide(&at(&base, t, both), &mut rng), Action::Mate(EntityId(8)));
        mind.courting = None;
        for k in 1..100 {
            let a = mind.decide(&at(&base, t + k, vec![agent(7, 1, 0, Sex::Female, LifeStage::Adult)]), &mut rng);
            assert_ne!(a, Action::Mate(EntityId(7)));
        }
    }

    #[test]
    fn a_sibling_is_courted_only_after_a_year_without_anyone_else() {
        let mut rng = stream(1, 0, Subsystem::Brain, 3, 0);
        let mut mind = Mind::default();
        let small = Observation { sex: Sex::Male, life_stage: LifeStage::Infant, size: 250, ..view_obs() };
        // An infant, he is carried and nursed by A2.
        for k in 0..100 {
            let o = Observation {
                tick: small.tick + k,
                carried_by: Some(EntityId(2)),
                nursed_by: Some(EntityId(2)),
                others: vec![agent(2, 0, 0, Sex::Female, LifeStage::Adult)],
                ..small.clone()
            };
            mind.decide(&o, &mut rng);
        }
        assert_eq!(mind.carer(), Some(EntityId(2)));
        // At three he first sees A6, a newborn in her arms.
        let t = small.tick + 3 * genesis_core::TICKS_PER_YEAR;
        let child = Observation { life_stage: LifeStage::Child, size: 400, ..small.clone() };
        let newborn = vec![
            agent(2, 1, 0, Sex::Female, LifeStage::Adult),
            AgentObs { carried: true, ..agent(6, 1, 0, Sex::Female, LifeStage::Infant) },
        ];
        mind.decide(&at(&child, t, newborn), &mut rng);
        // Grown up: with a stranger (A8) about, his sister is not courted.
        let grown = Observation { life_stage: LifeStage::Adult, size: 1000, ..small.clone() };
        let t = t + 18 * genesis_core::TICKS_PER_YEAR;
        mind.urge = 1000;
        let both = vec![agent(6, 1, 0, Sex::Female, LifeStage::Adult), agent(8, -1, 0, Sex::Female, LifeStage::Adult)];
        assert_eq!(mind.decide(&at(&grown, t, both), &mut rng), Action::Mate(EntityId(8)));
        mind.courting = None;
        let sister = vec![agent(6, 1, 0, Sex::Female, LifeStage::Adult)];
        for k in 1..100 {
            assert_ne!(mind.decide(&at(&grown, t + k, sister.clone()), &mut rng), Action::Mate(EntityId(6)));
        }
        // A year and more with no one else: the aversion fades.
        let later = t + genesis_core::TICKS_PER_YEAR + 200;
        mind.urge = 1000;
        assert_eq!(mind.decide(&at(&grown, later, sister), &mut rng), Action::Mate(EntityId(6)));
    }

    #[test]
    fn a_toddler_follows_the_one_who_nursed_it() {
        let mut rng = stream(1, 0, Subsystem::Brain, 4, 0);
        let mut mind = Mind::default();
        let small = Observation { life_stage: LifeStage::Infant, size: 250, ..view_obs() };
        for k in 0..100 {
            let o = Observation {
                tick: small.tick + k,
                nursed_by: Some(EntityId(2)),
                others: vec![agent(2, 1, 0, Sex::Female, LifeStage::Adult)],
                ..small.clone()
            };
            mind.decide(&o, &mut rng);
        }
        // Walking now (two years), it goes after her when she is three cells away.
        let toddler = Observation { size: 360, tick: small.tick + 200, ..small.clone() };
        let away = vec![agent(2, 3, 0, Sex::Female, LifeStage::Adult)];
        assert_eq!(mind.decide(&at(&toddler, toddler.tick, away), &mut rng), Action::Move(Dir::E));
        assert_eq!(mind.memory_care(), Some(crate::CareKind::Following));
        assert_eq!((mind.cause.rule, mind.cause.who), (Rule::ChildFollowsCarer, Some(EntityId(2))));
        // Thirsty, it stays by her; only when thirst presses does it go to
        // the water it sees by itself.
        let mut thirsty = Observation {
            thirst: 500_000,
            ..at(&toddler, toddler.tick + 1, vec![agent(2, 1, 0, Sex::Female, LifeStage::Adult)])
        };
        for c in thirsty.cells.iter_mut().filter(|c| c.dx == -3 && c.dy == 0) {
            (c.water, c.water_depth_dm) = (true, 2);
        }
        assert_eq!(mind.decide(&thirsty, &mut rng), Action::Rest);
        assert_eq!(mind.cause.rule, Rule::ChildBesideCarer);
        let pressed = Observation { thirst: 700_000, tick: thirsty.tick + 1, ..thirsty.clone() };
        assert_eq!(mind.decide(&pressed, &mut rng), Action::Move(Dir::W));
        assert_eq!(mind.cause.rule, Rule::GoToWater);
        assert_eq!(mind.cause.drive, Some(Drive::Thirst(70)));
        assert_eq!(mind.cause.target.map(|t| t.from), Some(TargetFrom::Sight));
    }

    #[test]
    fn a_mother_with_milk_nurses_a_crying_orphan_and_takes_it_in() {
        let mut rng = stream(1, 0, Subsystem::Brain, 7, 0);
        let mut mind = Mind::default();
        let base = Observation { lactating: true, ..view_obs() };
        let orphan = |dx| AgentObs { distress: true, ..agent(9, dx, 0, Sex::Male, LifeStage::Infant) };
        // She hears it two cells off and goes to it.
        assert_eq!(mind.decide(&at(&base, base.tick, vec![orphan(2)]), &mut rng), Action::Move(Dir::E));
        // Beside it, she nurses it; after an hour of nursing it is hers.
        let mut nursed = 0;
        for k in 1..400 {
            if mind.decide(&at(&base, base.tick + k, vec![orphan(1)]), &mut rng) == Action::Nurse(EntityId(9)) {
                nursed += 1;
            }
        }
        assert!(nursed >= 60, "nursed {nursed}");
        let kin = mind.kin_summary();
        assert!(kin.iter().any(|k| k.agent == EntityId(9) && k.cues.contains(&crate::KinCue::Nursed)), "{kin:?}");
    }

    /// A carer eats first when starving: a crying child in its arms gets
    /// every other bite while the carer is hungry, every fourth while its
    /// hunger presses.
    #[test]
    fn a_starving_carer_gives_a_crying_child_fewer_bites() {
        let mut base = view_obs();
        let centre = base.cells.iter_mut().find(|c| c.dx == 0 && c.dy == 0).unwrap();
        (centre.species, centre.food) = (0, 5);
        let child = AgentObs { carried: true, distress: true, ..agent(5, 0, 0, Sex::Male, LifeStage::Infant) };
        let bites = |hunger: u32| {
            let mut mind = Mind::default();
            // A food she eats herself.
            mind.note_bite(0, 0);
            (0..40)
                .filter(|k| {
                    let obs =
                        Observation { hunger, carrying: Some(EntityId(5)), ..at(&base, base.tick + k, vec![child]) };
                    mind.tend(&obs, &View::new(&obs)) == Some(Action::Feed(EntityId(5)))
                })
                .count()
        };
        assert_eq!((bites(100_000), bites(300_000), bites(700_000)), (40, 20, 10));
    }

    #[test]
    fn a_mother_picks_up_her_infant_before_walking_off() {
        let mut rng = stream(1, 0, Subsystem::Brain, 5, 0);
        let mut mind = Mind::default();
        let base = view_obs();
        let held = Observation {
            carrying: Some(EntityId(5)),
            others: vec![AgentObs { carried: true, ..agent(5, 0, 0, Sex::Male, LifeStage::Infant) }],
            ..base.clone()
        };
        for k in 0..120 {
            mind.decide(&Observation { tick: base.tick + k, ..held.clone() }, &mut rng);
        }
        // Put down beside her: before a step away she picks him up.
        let down = at(&base, base.tick + 200, vec![agent(5, 1, 0, Sex::Male, LifeStage::Infant)]);
        mind.social(&down);
        assert_eq!(
            mind.keep_young(&down, &View::new(&down), &mut rng, Action::Move(Dir::W)),
            Action::Carry(EntityId(5))
        );
        // Three cells off, she goes to him first.
        let far = at(&base, base.tick + 201, vec![agent(5, 3, 0, Sex::Male, LifeStage::Infant)]);
        mind.social(&far);
        assert_eq!(mind.keep_young(&far, &View::new(&far), &mut rng, Action::Move(Dir::W)), Action::Move(Dir::E));
    }

    /// A mother with a baby in her arms still waits for her walking
    /// toddler, and puts a child of the walking age down.
    #[test]
    fn a_mother_with_a_baby_in_her_arms_waits_for_her_toddler() {
        let mut rng = stream(1, 0, Subsystem::Brain, 6, 0);
        let mut mind = Mind::default();
        let base = view_obs();
        let held = |id: u64, tick: Tick| Observation {
            tick,
            carrying: Some(EntityId(id)),
            others: vec![AgentObs { carried: true, ..agent(id, 0, 0, Sex::Female, LifeStage::Infant) }],
            ..base.clone()
        };
        // Her first child, born in her arms.
        for k in 0..120 {
            mind.social(&held(5, base.tick + k));
        }
        // At the end of the carrying age she puts the child down to walk beside her.
        let two = held(5, base.tick + kin::CARRY_UNTIL + 10);
        mind.social(&two);
        assert_eq!(mind.keep_young(&two, &View::new(&two), &mut rng, Action::Move(Dir::W)), Action::PutDown);
        // A second child is born; the first walks three cells east.
        let t = base.tick + kin::CARRY_UNTIL + 300;
        let mut both = held(6, t);
        both.others.push(agent(5, 3, 0, Sex::Female, LifeStage::Infant));
        for k in 0..3 {
            mind.social(&Observation { tick: t + k, ..both.clone() });
        }
        let now = Observation { tick: t + 3, ..both.clone() };
        mind.social(&now);
        // A step west would leave the toddler four cells behind: she waits.
        assert_eq!(mind.keep_young(&now, &View::new(&now), &mut rng, Action::Move(Dir::W)), Action::Rest);
        assert_eq!(mind.memory_care(), Some(crate::CareKind::Waiting));
    }

    /// On the way to water a mother waits for a toddler under 3, but not
    /// for an older child resting with the others: she comes back for it.
    #[test]
    fn a_mother_going_for_water_leaves_an_older_child_resting() {
        let mut rng = stream(1, 0, Subsystem::Brain, 6, 0);
        let mut mind = Mind::default();
        let base = view_obs();
        let held = Observation {
            carrying: Some(EntityId(5)),
            others: vec![AgentObs { carried: true, ..agent(5, 0, 0, Sex::Female, LifeStage::Infant) }],
            ..base.clone()
        };
        for k in 0..120 {
            mind.social(&Observation { tick: base.tick + k, ..held.clone() });
        }
        // Four years on, the child rests three cells east.
        let t = base.tick + 4 * TICKS_PER_YEAR;
        let child = |stage| agent(5, 3, 0, Sex::Female, stage);
        let resting =
            |stage, k| Observation { tick: t + k, carrying: None, others: vec![child(stage)], ..base.clone() };
        let step = |mind: &mut Mind, obs: &Observation, rng: &mut Stream| {
            mind.social(obs);
            mind.keep_young(obs, &View::new(obs), rng, Action::Move(Dir::W))
        };
        // Not thirsty: she waits for her.
        assert_eq!(step(&mut mind, &resting(LifeStage::Child, 0), &mut rng), Action::Rest);
        // Going for water: she sets off, unless the child is under 3.
        mind.goal = Some(Goal::Drink);
        assert_eq!(step(&mut mind, &resting(LifeStage::Child, 1), &mut rng), Action::Move(Dir::W));
        assert_eq!(step(&mut mind, &resting(LifeStage::Infant, 2), &mut rng), Action::Rest);
    }

    /// A father helps with his toddler while the mother's arms are full,
    /// but never takes it away from her.
    #[test]
    fn a_toddler_carried_by_a_helper_stays_near_its_mother() {
        let mut rng = stream(1, 0, Subsystem::Brain, 8, 0);
        let mut mind = Mind::default();
        let base = Observation { sex: Sex::Male, ..view_obs() };
        let mother = |dx: i8| agent(2, dx, 0, Sex::Female, LifeStage::Adult);
        let held = |id: u64, dx: i8| AgentObs { carried: true, ..agent(id, dx, 0, Sex::Female, LifeStage::Infant) };
        let step = |mind: &mut Mind, rng: &mut Stream, o: &Observation, action: Action| {
            mind.social(o);
            mind.keep_young(o, &View::new(o), rng, action)
        };
        // He mates with her; nine months later he first sees her newborn
        // (A5) in her arms: his own young, and she is its mother.
        mind.courting = Some((EntityId(2), base.tick));
        mind.social(&Observation { mated: true, ..at(&base, base.tick, vec![mother(1)]) });
        let t = base.tick + 9 * 30 * TICKS_PER_DAY;
        mind.social(&at(&base, t, vec![mother(1), held(5, 1)]));
        // A baby in his arms goes back to her as soon as hers are free.
        let o = Observation { carrying: Some(EntityId(5)), ..at(&base, t + 60, vec![held(5, 0), mother(1)]) };
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::PutDown);
        // Two years on, a baby (A7) is in her arms and the toddler walks
        // beside him: he picks it up.
        let t = t + 2 * TICKS_PER_YEAR + 100 * TICKS_PER_DAY;
        let toddler = agent(5, 1, 0, Sex::Female, LifeStage::Infant);
        let o = at(&base, t, vec![mother(2), held(7, 2), toddler]);
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::Carry(EntityId(5)));
        let carrying = |tick: Tick, others: Vec<AgentObs>| Observation {
            carrying: Some(EntityId(5)),
            ..at(&base, tick, [vec![held(5, 0)], others].concat())
        };
        // She walks on: he follows her instead of going his own way.
        let o = carrying(t + 1, vec![mother(3), held(7, 3)]);
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::Move(Dir::E));
        // Beside her, no step away from her.
        let o = carrying(t + 2, vec![mother(1), held(7, 1)]);
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::Rest);
        // Thirst presses: the child is put down beside her before he goes.
        let o = Observation { thirst: 700_000, ..carrying(t + 3, vec![mother(1), held(7, 1)]) };
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::PutDown);
        // Three cells from her when thirst presses: to her first.
        let o = Observation { thirst: 700_000, ..carrying(t + 4, vec![mother(3), held(7, 3)]) };
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::Move(Dir::E));
        // Out of sight at nightfall, worn out: the toddler is put down
        // before he sleeps, not taken to sleep away from her.
        let o = Observation { energy: 100_000, ..carrying(t + 60, vec![]) };
        assert_eq!(step(&mut mind.clone(), &mut rng, &o, Action::Sleep), Action::PutDown);
        // Lost from sight for three days: back to where he last saw her.
        let o = carrying(t + 3 * TICKS_PER_DAY, vec![]);
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::Move(Dir::E));
        // There at last, she long gone: the toddler is put down to walk.
        let o = Observation { x: base.x + 3, ..carrying(t + 3 * TICKS_PER_DAY + 1, vec![]) };
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::PutDown);
        // Beside her with her arms free: the child goes back to her.
        let o = carrying(t + 3 * TICKS_PER_DAY + 2, vec![mother(1)]);
        assert_eq!(step(&mut mind, &mut rng, &o, Action::Move(Dir::W)), Action::PutDown);
    }

    /// A woman with milk nurses a crying toddler whose mother is beside
    /// it, yet it stays its mother's; an orphan (its mother seen to die)
    /// becomes hers once she nurses it.
    #[test]
    fn a_mother_with_milk_does_not_take_a_living_mothers_child() {
        let mut rng = stream(1, 0, Subsystem::Brain, 9, 0);
        let mut mind = Mind::default();
        let base = Observation { lactating: true, ..view_obs() };
        let mother = |dx: i8| agent(2, dx, 0, Sex::Female, LifeStage::Adult);
        let toddler = |distress: bool| AgentObs { distress, ..agent(5, 1, 0, Sex::Male, LifeStage::Infant) };
        // The neighbour's newborn (A5), first seen in its mother's arms.
        let newborn = AgentObs { carried: true, ..agent(5, 2, 0, Sex::Male, LifeStage::Infant) };
        mind.social(&at(&base, base.tick, vec![mother(2), newborn]));
        assert_eq!(mind.bonds[&EntityId(5)].with, Some(EntityId(2)));
        let nurse = |mind: &mut Mind, rng: &mut Stream, from: Tick, others: Vec<AgentObs>| {
            (0..600)
                .filter(|k| {
                    let o = at(&base, from + k, others.clone());
                    mind.social(&o);
                    mind.answer_crying(&o, &View::new(&o), rng) == Some(Action::Nurse(EntityId(5)))
                })
                .count()
        };
        // Two and a half years on it cries beside her, its mother beside
        // it: she nurses it, for more than an hour, yet it is not hers.
        let t = base.tick + 5 * TICKS_PER_YEAR / 2;
        assert!(nurse(&mut mind, &mut rng, t, vec![mother(2), toddler(true)]) >= 60);
        let o = at(&base, t + 600, vec![mother(2), toddler(false)]);
        mind.social(&o);
        assert_eq!(mind.keep_young(&o, &View::new(&o), &mut rng, Action::Move(Dir::W)), Action::Move(Dir::W));
        // Its mother vanishes from beside it (she died): an orphan now.
        let o = at(&base, t + 601, vec![toddler(false)]);
        mind.social(&o);
        assert!(nurse(&mut mind, &mut rng, t + 602, vec![toddler(true)]) > 0);
        let o = at(&base, t + 1300, vec![toddler(false)]);
        mind.social(&o);
        assert_eq!(mind.keep_young(&o, &View::new(&o), &mut rng, Action::Move(Dir::W)), Action::Carry(EntityId(5)));
    }

    /// Whom a young one's mother is, is learned from the one who nurses
    /// it, and corrected only when she has not been seen with it for a day
    /// in which it was in sight.
    #[test]
    fn a_childs_mother_is_learned_from_who_nurses_it() {
        let mut mind = Mind::default();
        let base = Observation { sex: Sex::Male, ..view_obs() };
        let woman = |id: u64, dx: i8| agent(id, dx, 0, Sex::Female, LifeStage::Adult);
        let baby =
            |nursed: bool, carried: bool| AgentObs { nursed, carried, ..agent(5, 2, 0, Sex::Male, LifeStage::Infant) };
        // Lying between two women: who its mother is, is not known yet.
        mind.social(&at(&base, base.tick, vec![woman(3, 1), woman(4, 3), baby(false, false)]));
        assert_eq!(mind.bonds[&EntityId(5)].with, None);
        // At the breast with only A3 beside it.
        mind.social(&at(&base, base.tick + 1, vec![woman(3, 1), woman(4, 4), baby(true, false)]));
        assert_eq!(mind.bonds[&EntityId(5)].with, Some(EntityId(3)));
        // A4 holds it for a while: A3 was with it lately, she stays its mother.
        mind.social(&at(&base, base.tick + 60, vec![woman(4, 2), baby(false, true)]));
        assert_eq!(mind.bonds[&EntityId(5)].with, Some(EntityId(3)));
        // Away for days and back: A4 nurses it, but time out of sight does
        // not count, so A3 stays its mother.
        let t = base.tick + 3 * TICKS_PER_DAY;
        mind.social(&at(&base, t, vec![woman(4, 3), baby(true, false)]));
        assert_eq!(mind.bonds[&EntityId(5)].with, Some(EntityId(3)));
        // A whole day in sight with A4 and never with A3: A4 now.
        for k in 1..=TICKS_PER_DAY {
            mind.social(&at(&base, t + k, vec![woman(4, 3), baby(k % 180 == 0, false)]));
        }
        assert_eq!(mind.bonds[&EntityId(5)].with, Some(EntityId(4)));
    }

    /// A mother keeps near her toddler in a helper's arms and goes back to
    /// where she last saw it however long ago, until she finds the place
    /// without it.
    #[test]
    fn a_mother_keeps_near_and_looks_for_her_toddler_in_a_helpers_arms() {
        let mut rng = stream(1, 0, Subsystem::Brain, 10, 0);
        let mut mind = Mind::default();
        let base = view_obs();
        let held = Observation {
            carrying: Some(EntityId(5)),
            others: vec![AgentObs { carried: true, ..agent(5, 0, 0, Sex::Female, LifeStage::Infant) }],
            ..base.clone()
        };
        for k in 0..120 {
            mind.social(&Observation { tick: base.tick + k, ..held.clone() });
        }
        let step = |mind: &mut Mind, rng: &mut Stream, o: &Observation| {
            mind.social(o);
            mind.keep_young(o, &View::new(o), rng, Action::Move(Dir::W))
        };
        // At two and a half, in its father's arms three cells east: a step
        // west would leave it four cells behind, she waits.
        let t = base.tick + 5 * TICKS_PER_YEAR / 2;
        let father = agent(3, 3, 0, Sex::Male, LifeStage::Adult);
        let in_arms = AgentObs { carried: true, ..agent(5, 3, 0, Sex::Female, LifeStage::Infant) };
        assert_eq!(step(&mut mind, &mut rng, &at(&base, t, vec![father, in_arms])), Action::Rest);
        assert_eq!(mind.memory_care(), Some(crate::CareKind::Waiting));
        // Lost from sight two days ago, eleven cells away: she goes back.
        let away = |tick: Tick| Observation { x: base.x - 8, ..at(&base, tick, vec![]) };
        assert_eq!(step(&mut mind, &mut rng, &away(t + 2 * TICKS_PER_DAY)), Action::Move(Dir::E));
        // Three cells off a small child lying still is not made out: she
        // goes on until beside the place; it is not there: she gives up.
        assert_eq!(step(&mut mind, &mut rng, &at(&base, t + 2 * TICKS_PER_DAY + 1, vec![])), Action::Move(Dir::E));
        let beside = Observation { x: base.x + 2, ..at(&base, t + 2 * TICKS_PER_DAY + 2, vec![]) };
        assert_eq!(step(&mut mind, &mut rng, &beside), Action::Move(Dir::W));
        assert_eq!(step(&mut mind, &mut rng, &away(t + 2 * TICKS_PER_DAY + 3)), Action::Move(Dir::W));
    }

    /// Twins on a trip: the carried one is put down before the other is
    /// left out of reach, and the other is fetched, thirst or not.
    #[test]
    fn twins_go_along_on_a_trip() {
        let mut rng = stream(1, 0, Subsystem::Brain, 11, 0);
        let mut mind = Mind::default();
        let base = view_obs();
        let twin =
            |id: u64, dx: i8, carried: bool| AgentObs { carried, ..agent(id, dx, 0, Sex::Female, LifeStage::Infant) };
        // A5 born in her arms, A6 on her cell the same day.
        let o = Observation {
            carrying: Some(EntityId(5)),
            ..at(&base, base.tick, vec![twin(5, 0, true), twin(6, 0, false)])
        };
        mind.social(&o);
        let step = |mind: &mut Mind, rng: &mut Stream, o: &Observation| {
            mind.social(o);
            mind.keep_young(o, &View::new(o), rng, Action::Move(Dir::W))
        };
        let t = base.tick + 30 * TICKS_PER_DAY;
        let thirsty = |tick: Tick, carrying: Option<u64>, others: Vec<AgentObs>| Observation {
            thirst: 700_000,
            carrying: carrying.map(EntityId),
            ..at(&base, tick, others)
        };
        // A step west leaves A6 lying behind: she goes on with A5, and A6
        // is the one taken next time.
        let o = thirsty(t, Some(5), vec![twin(5, 0, true), twin(6, 1, false)]);
        assert_eq!(step(&mut mind, &mut rng, &o), Action::Move(Dir::W));
        // The next trip: A5 is put down beside A6, and A6 picked up.
        let t = t + TICKS_PER_DAY;
        let o = thirsty(t, Some(5), vec![twin(5, 0, true), twin(6, 1, false)]);
        assert_eq!(step(&mut mind, &mut rng, &o), Action::PutDown);
        let o = thirsty(t + 1, None, vec![twin(5, 0, false), twin(6, 1, false)]);
        assert_eq!(step(&mut mind, &mut rng, &o), Action::Carry(EntityId(6)));
        let o = thirsty(t + 2, Some(6), vec![twin(5, 1, false), twin(6, 0, true)]);
        assert_eq!(step(&mut mind, &mut rng, &o), Action::Move(Dir::W));
        // And on the trip after that A5 is taken again.
        let t = t + TICKS_PER_DAY;
        let o = thirsty(t, Some(6), vec![twin(5, 1, false), twin(6, 0, true)]);
        assert_eq!(step(&mut mind, &mut rng, &o), Action::PutDown);
        // Back from the trip, still a little thirsty (no longer urgent):
        // the one left lying is gone back to.
        let o = Observation { thirst: 500_000, ..thirsty(t + 60, Some(6), vec![twin(5, 3, false), twin(6, 0, true)]) };
        mind.social(&o);
        assert_eq!(mind.keep_young(&o, &View::new(&o), &mut rng, Action::Rest), Action::Move(Dir::E));
    }

    /// A baby too small for solid food does not eat: it cries for milk.
    #[test]
    fn a_baby_under_half_a_year_does_not_eat() {
        let mut base = view_obs();
        let centre = base.cells.iter_mut().find(|c| c.dx == 0 && c.dy == 0).unwrap();
        (centre.species, centre.food) = (0, 5);
        let baby = Observation {
            life_stage: LifeStage::Infant,
            size: 220,
            hunger: 600_000,
            carried_by: Some(EntityId(2)),
            ..base.clone()
        };
        let mut mind = Mind::default();
        assert_ne!(mind.young(&baby, &View::new(&baby)), Some(Action::Eat));
        let older = Observation { size: 300, ..baby };
        assert_eq!(mind.young(&older, &View::new(&older)), Some(Action::Eat));
    }

    #[test]
    fn a_pair_mates_by_mutual_choice() {
        let config = genesis_pack::mvp(3).with_preset(genesis_core::Preset::Pair);
        let (mut world, _) = World::genesis(config).unwrap();
        let mut brain = BrainV0::new(3, 0);
        // The two wander apart on the first night and meet again later.
        let mut mated = 0;
        while mated < 4 && world.tick() < 30 * TICKS_PER_DAY {
            let t = world.tick();
            let decisions = brain.decide_batch(t, &world.observations());
            let events = world.step(&TickInputs { tick: t, decisions, commands: vec![] }).unwrap();
            mated += events.iter().filter(|e| matches!(e.kind, EventKind::Mated { .. })).count();
        }
        // Two events (one for each partner) make one mating; both learn of it
        // in the next tick.
        assert!(mated >= 4, "matings (both partners count) {mated}");
        brain.decide_batch(world.tick(), &world.observations());
        let m = brain.memory_summary(EntityId(1)).unwrap();
        assert_eq!(m.partners.first().map(|p| p.agent), Some(EntityId(2)), "{:?}", m.partners);
        assert!(m.partners[0].mated > 0);
    }

    /// One decision asleep in the dark at `(x, y)` on the night of `day`.
    fn sleep_at(mind: &mut Mind, day: u64, x: i32, y: i32, hunger: u32, others: Vec<AgentObs>) {
        let mut rng = stream(1, 0, Subsystem::Brain, 1, day);
        let tick = day * TICKS_PER_DAY + 1380;
        mind.decide(&Observation { tick, x, y, hunger, light: 0, asleep: true, others, ..view_obs() }, &mut rng);
    }

    fn friend() -> Vec<AgentObs> {
        vec![agent(2, 1, 0, Sex::Male, LifeStage::Adult)]
    }

    #[test]
    fn the_camp_is_the_first_night_and_moves_after_three_nights_elsewhere() {
        let mut mind = Mind::default();
        // Until the first night the camp is where it first found itself;
        // a nap by day elsewhere is not a night.
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        mind.decide(&Observation { tick: TICKS_PER_DAY + 600, ..view_obs() }, &mut rng);
        assert_eq!(mind.camp.map(|c| (c.x, c.y, c.nights)), Some((20, 20, 0)));
        mind.decide(&Observation { tick: TICKS_PER_DAY + 700, x: 90, asleep: true, ..view_obs() }, &mut rng);
        sleep_at(&mut mind, 1, 20, 20, 0, friend());
        assert_eq!(mind.camp.map(|c| (c.x, c.y, c.nights)), Some((20, 20, 1)));
        // Waking and lying down elsewhere in the same night, a night
        // elsewhere, a night a few cells off: the camp stays.
        mind.decide(&Observation { tick: TICKS_PER_DAY + 1400, x: 60, light: 0, asleep: true, ..view_obs() }, &mut rng);
        sleep_at(&mut mind, 2, 50, 20, 0, friend());
        sleep_at(&mut mind, 3, 22, 25, 0, vec![]);
        assert_eq!(mind.own_camp(), Some((20, 20)));
        assert_eq!(mind.camp.unwrap().nights, 2);
        // Three nights in a row at three places far apart: the camp stays.
        for (day, x) in [(4, 50), (5, 80), (6, 110), (7, 140)] {
            sleep_at(&mut mind, day, x, 20, 0, friend());
            assert_eq!(mind.own_camp(), Some((20, 20)));
        }
        // Three nights in a row at one other place: the camp is the last of them.
        // Three nights in a row alone at one other place: the camp stays.
        for day in 8..=11 {
            sleep_at(&mut mind, day, 50, 20, 0, vec![]);
            assert_eq!(mind.own_camp(), Some((20, 20)));
        }
        // Three nights in a row beside another at one other place: the
        // camp is the last of them.
        sleep_at(&mut mind, 12, 50, 20, 0, friend());
        sleep_at(&mut mind, 13, 52, 20, 0, friend());
        assert_eq!(mind.own_camp(), Some((20, 20)));
        sleep_at(&mut mind, 14, 54, 21, 0, friend());
        assert_eq!(mind.own_camp(), Some((54, 21)));
        assert_eq!((mind.moved_other, mind.moved_lean), (1, 0));
        let m = mind.camp_memory().unwrap();
        assert_eq!((m.x, m.y, m.nights, m.lean_nights, m.released, m.child), (54, 21, 1, 0, None, false));
        assert!(m.describe().starts_with("стоянка: участок (54, 21); ночей там — 1;"), "{}", m.describe());
    }

    #[test]
    fn a_childs_camp_is_where_it_lies_down_beside_its_carer_and_it_looks_for_her_after_a_night_without() {
        let mut mind = Mind { carer_id: Some(EntityId(2)), ..Mind::default() };
        let child = |day: u64, x: i32, size: u16, others: Vec<AgentObs>| Observation {
            tick: day * TICKS_PER_DAY + 1380,
            x,
            size,
            light: 0,
            asleep: true,
            life_stage: LifeStage::Child,
            others,
            ..view_obs()
        };
        let carer = || vec![agent(2, 1, 0, Sex::Female, LifeStage::Adult)];
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        // Beside its carer the camp is where they lie down, night by night.
        for (day, x) in [(1, 20), (2, 60), (3, 130)] {
            mind.decide(&child(day, x, 500, carer()), &mut rng);
            assert_eq!(mind.camp.map(|c| (c.x, c.grown)), Some((x, false)));
            assert_eq!(mind.own_camp(), Some((x, 20)));
            assert!(mind.in_range(x + DAY_RANGE, 20) && !mind.in_range(x + DAY_RANGE + 1, 20));
            assert!(mind.camp_memory().unwrap().child);
        }
        // A night without her elsewhere does not move it, but from the
        // next evening on it looks for her: it goes where it last saw her.
        mind.decide(&child(4, 170, 500, vec![]), &mut rng);
        assert_eq!(mind.camp.map(|c| (c.x, c.free)), Some((130, Some(Release::Alone))));
        mind.dusk = Some(1200);
        let evening = Observation { tick: 5 * TICKS_PER_DAY + 1190, x: 170, size: 500, ..view_obs() };
        assert_eq!(mind.homeward(&evening), Some((131, 20)));
        // With her in sight it stays with her and does not set off anywhere.
        assert_eq!(mind.homeward(&Observation { others: carer(), ..evening.clone() }), None);
        // A night beside someone else does not end the search; the first
        // night beside her does: the camp is there.
        mind.decide(&child(5, 210, 500, vec![agent(3, 1, 0, Sex::Male, LifeStage::Adult)]), &mut rng);
        assert_eq!(mind.camp.map(|c| (c.x, c.free)), Some((130, Some(Release::Alone))));
        mind.decide(&child(6, 132, 500, carer()), &mut rng);
        assert_eq!(mind.own_camp(), Some((132, 20)));
        // Grown, the camp holds it as anyone's: a night elsewhere, even
        // beside her, does not move it.
        mind.decide(&child(7, 200, kin::CHILD_SIZE, carer()), &mut rng);
        assert_eq!(mind.own_camp(), Some((132, 20)));
        assert!(!mind.camp_memory().unwrap().child);
    }

    #[test]
    fn food_water_and_new_land_beyond_the_day_range_wait_for_a_critical_need() {
        let mut mind = Mind::default();
        sleep_at(&mut mind, 1, 20, 20, 0, friend());
        let t = 2 * TICKS_PER_DAY + 600;
        mind.note_species(3);
        mind.food.insert((20 + DAY_RANGE + 6, 20), FoodPlace { species: 3, units: 9, seen: t });
        mind.food.insert((40, 20), FoodPlace { species: 3, units: 2, seen: t });
        mind.water.insert((20, 20 + DAY_RANGE + 1), t);
        // At the rim of its range, hungry and thirsty but not badly: the
        // rich place a few steps beyond and the water beyond do not count.
        let rim = Observation { tick: t, x: 20 + DAY_RANGE, hunger: 500_000, thirst: 500_000, ..view_obs() };
        mind.sense_camp(&rim);
        assert_eq!(mind.food_target(&rim), Some((40, 20)));
        assert_eq!(mind.nearest_water(&rim), None);
        for target in [mind.explore_target(&rim).unwrap(), mind.unseen_region(&rim, false).unwrap()] {
            assert!(chebyshev(target.0, target.1, 20, 20) <= DAY_RANGE, "{target:?}");
        }
        // Out of the range with nothing known in it: back towards the camp.
        mind.food.remove(&(40, 20));
        let out = Observation { x: 20 + DAY_RANGE + 40, ..rim.clone() };
        assert_eq!(mind.explore_target(&out), Some((20, 20)));
        // Starving: survival beats the camp, until the need is relieved.
        mind.sense_camp(&Observation { hunger: CRITICAL_HUNGER, ..rim.clone() });
        assert_eq!(mind.food_target(&rim), Some((20 + DAY_RANGE + 6, 20)));
        assert_eq!(mind.nearest_water(&rim), Some((20, 20 + DAY_RANGE + 1)));
        mind.sense_camp(&Observation { hunger: CRITICAL_OVER_HUNGER, ..rim.clone() });
        assert!(mind.critical);
        mind.sense_camp(&Observation { hunger: CRITICAL_OVER_HUNGER - 1, thirst: 0, ..rim.clone() });
        assert_eq!(mind.food_target(&rim), None);
    }

    #[test]
    fn it_sets_off_for_the_camp_in_time_for_the_dusk_it_remembers() {
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut mind = Mind::default();
        // It sees night fall at minute 1200 of the day and sleeps at (20, 20).
        let dusk = TICKS_PER_DAY + 1200;
        mind.decide(&Observation { tick: dusk - 1, ..view_obs() }, &mut rng);
        assert_eq!(mind.dusk, None);
        mind.decide(&Observation { tick: dusk, light: 100, ..view_obs() }, &mut rng);
        assert_eq!(mind.dusk, Some(1200));
        sleep_at(&mut mind, 1, 20, 20, 0, friend());
        // The next day, 40 cells east: two hours before that hour it has
        // time; with 40 minutes of walking and the margin left, it goes.
        let far = Observation { tick: dusk + TICKS_PER_DAY - 120, x: 60, ..view_obs() };
        assert_eq!(mind.homeward(&far), None);
        let due = Observation { tick: dusk + TICKS_PER_DAY - 40 - DUSK_MARGIN, ..far.clone() };
        assert_eq!(mind.homeward(&due), Some((20, 20)));
        assert_eq!(mind.decide(&due, &mut rng), Action::Move(Dir::W));
        // Half of its steps lately got it nowhere: it sets off earlier.
        mind.pace_lost = 500;
        assert_eq!(mind.homeward(&far), Some((20, 20)));
        mind.pace_lost = 0;
        // A need critical right now comes first (once it has eased, the
        // walk is due again); tired within four hours of that hour it
        // goes at once; a few cells from the camp it is there.
        assert_eq!(mind.homeward(&Observation { hunger: CRITICAL_HUNGER, ..due.clone() }), None);
        mind.critical = true;
        assert_eq!(mind.homeward(&Observation { hunger: CRITICAL_HUNGER - 1, ..due.clone() }), Some((20, 20)));
        mind.critical = false;
        let tired = Observation { energy: ENERGY_NAP - 1, ..far.clone() };
        assert_eq!(mind.homeward(&tired), Some((20, 20)));
        assert_eq!(mind.homeward(&Observation { tick: far.tick - TIRED_EVENING, ..tired.clone() }), None);
        assert_eq!(mind.homeward(&Observation { hunger: NIGHT_HUNGER, ..tired }), None);
        assert_eq!(mind.homeward(&Observation { x: 20 + CAMP_REACHED, ..due.clone() }), None);
        // After dark, awake away from the camp with nobody asleep in
        // sight, it walks there; beside a sleeper it lies down.
        let dark = Observation { tick: dusk + TICKS_PER_DAY + 30, light: 0, x: 50, ..view_obs() };
        assert_eq!(mind.decide(&dark, &mut rng), Action::Move(Dir::W));
        let awake = Observation { others: friend(), ..dark.clone() };
        assert_eq!(mind.decide(&awake, &mut rng), Action::Move(Dir::W));
        let sleeper = vec![AgentObs { asleep: true, ..agent(2, 1, 0, Sex::Male, LifeStage::Adult) }];
        assert_eq!(mind.decide(&Observation { others: sleeper, ..dark.clone() }, &mut rng), Action::Sleep);
        // Too far for a night's walk (and from the sleeper it saw): it
        // sleeps where it is.
        let lost = Observation { x: 20, y: 20 + NIGHT_RETURN + 1, ..dark.clone() };
        assert_eq!(mind.decide(&lost, &mut rng), Action::Sleep);
    }

    #[test]
    fn a_carer_does_not_set_off_for_the_camp_while_her_child_is_not_beside_her() {
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut mind = Mind::default();
        let dusk = TICKS_PER_DAY + 1200;
        mind.decide(&Observation { tick: dusk - 1, ..view_obs() }, &mut rng);
        mind.decide(&Observation { tick: dusk, light: 100, ..view_obs() }, &mut rng);
        sleep_at(&mut mind, 1, 20, 20, 0, friend());
        let held = Observation {
            carrying: Some(EntityId(5)),
            others: vec![AgentObs { carried: true, ..agent(5, 0, 0, Sex::Female, LifeStage::Infant) }],
            ..view_obs()
        };
        for k in 0..120 {
            mind.social(&Observation { tick: 2 * TICKS_PER_DAY + k, ..held.clone() });
        }
        // Four years on, time to go: the child is three cells off.
        let t = 4 * TICKS_PER_YEAR + dusk - 30;
        let child = |dx| vec![agent(5, dx, 0, Sex::Female, LifeStage::Child)];
        let due = |k: u64, dx| Observation { tick: t + k, x: 60, others: child(dx), ..view_obs() };
        mind.social(&due(0, 3));
        assert_eq!(mind.homeward(&due(0, 3)), None);
        // Beside her, she starts; once on her way she goes on (and waits
        // for the child as on any walk: `keep_young`).
        mind.social(&due(1, 1));
        assert_eq!(mind.homeward(&due(1, 1)), Some((20, 20)));
        mind.social(&due(2, 2));
        assert_eq!(mind.homeward(&due(2, 2)), Some((20, 20)));
    }

    #[test]
    fn a_hungry_month_lets_the_camp_go_until_a_fed_night_far_away_beside_another() {
        // The rule as it stands behind its switch.
        fn night(mind: &mut Mind, day: u64, x: i32, y: i32, hunger: u32, others: Vec<AgentObs>) {
            let tick = day * TICKS_PER_DAY + 1380;
            let obs = Observation { tick, x, y, hunger, light: 0, asleep: true, others, ..view_obs() };
            mind.note_night_with(&obs, true);
        }
        let mut mind = Mind::default();
        let lean = LEAN_HUNGER;
        // A camp older than a month; the last days its hunger was critical.
        let first_lean = 42 - LEAN_NIGHTS as u64;
        for day in 1..=40 {
            night(&mut mind, day, 20, 20, if day >= first_lean { lean } else { 0 }, friend());
            assert_eq!(mind.own_camp(), Some((20, 20)), "night {day}");
        }
        night(&mut mind, 41, 20, 20, lean - 1, friend());
        assert_eq!(mind.own_camp(), Some((20, 20)));
        night(&mut mind, 42, 20, 20, lean, friend());
        // Eight such days of the last thirty: the camp no longer holds.
        let c = mind.camp.unwrap();
        assert_eq!((c.free, c.lean_nights()), (Some(Release::Lean), LEAN_NIGHTS));
        assert_eq!(mind.own_camp(), None);
        assert!(mind.in_range(20 + 10 * DAY_RANGE, 20));
        assert_eq!(mind.camp_memory().unwrap().released, Some(CampRelease::Lean));
        // A hungry night far away, a fed night near and a fed night far
        // away alone do not settle it; a fed night far away beside another does.
        night(&mut mind, 43, 120, 20, lean, friend());
        night(&mut mind, 44, 20 + DAY_RANGE, 20, 0, friend());
        night(&mut mind, 45, 130, 20, 0, vec![]);
        assert_eq!(mind.camp.unwrap().free, Some(Release::Lean));
        night(&mut mind, 46, 130, 20, 0, friend());
        let c = mind.camp.unwrap();
        assert_eq!((c.x, c.y, c.free, c.lean, c.nights), (130, 20, None, 0, 1));
        assert_eq!((mind.moved_lean, mind.moved_other, mind.old_camp), (1, 0, Some((20, 20))));
        // Not again within a month, however hungry.
        for day in 47..=75 {
            night(&mut mind, day, 130, 20, lean, friend());
            assert_eq!(mind.own_camp(), Some((130, 20)), "night {day}");
        }
        night(&mut mind, 76, 130, 20, lean, friend());
        assert_eq!(mind.camp.unwrap().free, Some(Release::Lean));
        // In vain for six nights: the camp it left holds it again, and a
        // new month begins there.
        for day in 77..=81 {
            night(&mut mind, day, 140, 20, lean, vec![]);
            assert_eq!(mind.own_camp(), None, "night {day}");
        }
        night(&mut mind, 82, 150, 20, lean, vec![]);
        let c = mind.camp.unwrap();
        assert_eq!((mind.own_camp(), c.lean, c.since), (Some((130, 20)), 0, 82 * TICKS_PER_DAY + 1380));
        assert_eq!((mind.moved_lean, mind.moved_other), (1, 0));
        // As it ships in stage 1 the switch is off: hunger never lets the camp go.
        let mut held = Mind::default();
        for day in 1..=45 {
            sleep_at(&mut held, day, 20, 20, lean, friend());
        }
        assert_eq!((held.own_camp(), LEAN_RELEASE), (Some((20, 20)), false));
    }

    #[test]
    fn left_alone_at_a_new_camp_it_goes_back_to_the_one_it_slept_at_for_long() {
        let mut mind = Mind::default();
        for day in 1..=12 {
            sleep_at(&mut mind, day, 20, 20, 0, friend());
        }
        // Three nights beside another at one other place: the camp moves
        // there, the old one is remembered.
        for day in 13..=15 {
            sleep_at(&mut mind, day, 60, 20, 0, friend());
        }
        assert_eq!((mind.own_camp(), mind.old_camp, mind.moved_other), (Some((60, 20)), Some((20, 20)), 1));
        // Alone there night after night: it goes to the old camp for the night.
        for day in 16..=19 {
            sleep_at(&mut mind, day, 60, 20, 0, vec![]);
        }
        assert_eq!(mind.camp.unwrap().free, Some(Release::Alone));
        let idle = Observation { tick: 20 * TICKS_PER_DAY + 600, x: 60, ..view_obs() };
        assert_eq!(mind.night_place(&idle, CAMP_RADIUS), Some(((20, 20), 1)));
        // Beside another there: that is its camp again.
        sleep_at(&mut mind, 20, 21, 20, 0, friend());
        assert_eq!((mind.own_camp(), mind.moved_other), (Some((21, 20)), 2));
    }

    #[test]
    fn the_first_camp_is_the_middle_of_those_it_sees_where_it_first_finds_itself() {
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let others = vec![agent(2, 4, 0, Sex::Male, LifeStage::Adult), agent(3, -1, 3, Sex::Female, LifeStage::Adult)];
        let mut mind = Mind::default();
        mind.decide(&Observation { tick: TICKS_PER_DAY + 600, others, ..view_obs() }, &mut rng);
        assert_eq!(mind.camp.map(|c| (c.x, c.y, c.nights)), Some((21, 21, 0)));
    }

    #[test]
    fn alone_at_the_camp_for_three_nights_it_goes_where_it_last_saw_the_others() {
        let mut rng = stream(1, 0, Subsystem::Brain, 1, 0);
        let mut mind = Mind::default();
        sleep_at(&mut mind, 1, 20, 20, 0, friend());
        // By day it meets another 30 cells east of the camp.
        mind.decide(&Observation { tick: 2 * TICKS_PER_DAY + 900, x: 49, others: friend(), ..view_obs() }, &mut rng);
        sleep_at(&mut mind, 2, 20, 20, 0, vec![]);
        sleep_at(&mut mind, 3, 20, 20, 0, vec![]);
        assert_eq!((mind.camp.unwrap().alone, mind.own_camp()), (2, Some((20, 20))));
        // Idle by day it stays at the camp.
        let idle = Observation { tick: 4 * TICKS_PER_DAY + 600, ..view_obs() };
        assert_ne!(mind.decide(&idle, &mut rng), Action::Move(Dir::E));
        sleep_at(&mut mind, 4, 20, 20, 0, vec![]);
        assert_eq!(mind.camp.unwrap().free, Some(Release::Alone));
        // Now it walks to where it saw the other, days ago; the day range
        // of the camp it was left at still holds.
        let idle = Observation { tick: 5 * TICKS_PER_DAY + 600, ..view_obs() };
        assert_eq!(mind.decide(&idle, &mut rng), Action::Move(Dir::E));
        assert!(mind.in_range(20 + DAY_RANGE, 20) && !mind.in_range(21 + DAY_RANGE, 20));
        assert_eq!(mind.night_place(&idle, CAMP_RADIUS), Some(((50, 20), 1)));
        // A night with nobody beside it does not settle it; the first
        // night beside another does.
        sleep_at(&mut mind, 5, 50, 20, 0, vec![]);
        assert_eq!(mind.own_camp(), None);
        sleep_at(&mut mind, 6, 52, 20, 0, friend());
        assert_eq!(mind.own_camp(), Some((52, 20)));
        assert_eq!((mind.moved_lean, mind.moved_other, mind.slept_among), (0, 1, Some((52, 20))));
        // Alone again, it goes for the night to where it last lay down
        // beside another, if that was elsewhere; in vain for six nights,
        // its camp holds it again and that place is forgotten.
        mind.slept_among = Some((90, 20));
        for day in 7..=10 {
            sleep_at(&mut mind, day, 52, 20, 0, vec![]);
        }
        assert_eq!(mind.camp.unwrap().free, Some(Release::Alone));
        let idle = Observation { tick: 11 * TICKS_PER_DAY + 600, x: 52, ..view_obs() };
        assert_eq!(mind.night_place(&idle, CAMP_RADIUS), Some(((90, 20), 1)));
        for day in 11..=16 {
            assert_eq!(mind.own_camp(), None, "night {day}");
            sleep_at(&mut mind, day, 90, 20, 0, vec![]);
        }
        assert_eq!((mind.own_camp(), mind.slept_among, mind.moved_other), (Some((52, 20)), None, 1));
    }

    #[test]
    fn region_memory_past_its_limit_keeps_the_latest_far_from_the_origin() {
        let mut mind = Mind::default();
        let base = view_obs();
        // A walk through 1 200 regions west of the origin and south of it.
        let n = REGION_LIMIT as i32 + 176;
        for k in 0..n {
            let (x, y) = (-4 - REGION * (k % 40), -100_000 - REGION * (k / 40));
            let o = Observation { tick: base.tick + k as u64, x, y, ..base.clone() };
            mind.remember(&o, &View::new(&o));
        }
        assert_eq!(mind.regions.len(), REGION_LIMIT);
        let seen = |k: i32| mind.regions.contains_key(&region_of(-4 - REGION * (k % 40), -100_000 - REGION * (k / 40)));
        assert!((0..n - REGION_LIMIT as i32).all(|k| !seen(k)), "the oldest are forgotten");
        assert!((n - REGION_LIMIT as i32..n).all(seen), "the latest are kept");
        assert_eq!(region_of(-1, -1), (-1, -1));
        assert_eq!(region_center(region_of(-4, -100_000)), (-4, -99_996));
        // The memory still serves: a region seen long ago is worth a look.
        let last = Observation { tick: base.tick + n as u64 + STALE, x: -4, y: -100_000 - REGION * (n / 40), ..base };
        assert!(mind.explore_target(&last).is_some());
    }

    #[test]
    fn older_checkpoint_is_another_brain() {
        // Version 2 wrote name, version and the minds as one struct.
        #[derive(Serialize)]
        struct Old {
            name: String,
            version: u32,
            minds: BTreeMap<EntityId, u8>,
        }
        let old = postcard::to_allocvec(&Old { name: NAME.into(), version: 2, minds: BTreeMap::new() }).unwrap();
        let mut brain = BrainV0::new(1, 0);
        assert!(matches!(brain.restore(&old), Err(BrainError::WrongBrain(_))));
        // Versions 3 to 7 had the same head but other minds (without the
        // cool places; without the last position; without the targets
        // given up; without waking from cold; without aversions).
        for version in [3, 4, 5, 6, 7] {
            let mut old = postcard::to_allocvec(&CheckpointHead { name: NAME.into(), version }).unwrap();
            old.extend(postcard::to_allocvec(&BTreeMap::<EntityId, u8>::new()).unwrap());
            assert!(matches!(brain.restore(&old), Err(BrainError::WrongBrain(_))));
        }
        assert!(matches!(brain.restore(&[0xff, 0xff]), Err(BrainError::BadCheckpoint(_))));
    }

    /// A small child alone in the dark does not walk: it waits (asleep
    /// when tired) unless a need presses; towards nightfall it goes to its
    /// carer's side while she is in sight.
    #[test]
    fn a_small_child_waits_in_the_dark_and_keeps_beside_its_carer_at_dusk() {
        let mut mind = Mind { carer_id: Some(EntityId(2)), ..Mind::default() };
        let t = 3 * TICKS_PER_DAY;
        let her = |dx: i8| vec![agent(2, dx, 0, Sex::Female, LifeStage::Adult)];
        let child = |minute: Tick, light: u16, others: Vec<AgentObs>| Observation {
            tick: t + minute,
            size: 500,
            light,
            energy: 900_000,
            life_stage: LifeStage::Child,
            others,
            ..view_obs()
        };
        mind.social(&child(600, 1000, her(1)));
        let dark = child(1300, 0, vec![]);
        assert_eq!(mind.wait_in_dark(&dark), Some(Action::Rest));
        assert_eq!(mind.wait_in_dark(&Observation { energy: 600_000, ..dark.clone() }), Some(Action::Sleep));
        assert_eq!(mind.wait_in_dark(&Observation { thirst: THIRST_URGENT, ..dark.clone() }), None);
        assert_eq!(mind.wait_in_dark(&Observation { others: her(1), ..dark.clone() }), None);
        assert_eq!(mind.wait_in_dark(&Observation { size: kin::CHILD_SIZE, ..dark.clone() }), None);
        // Nightfall remembered at 20:00: from 18:30 it goes to her side.
        mind.dusk = Some(1200);
        let early = child(900, 1000, her(3));
        assert_eq!(mind.close_at_dusk(&early, &View::new(&early)), None);
        let late = child(1140, 1000, her(3));
        assert_eq!(mind.close_at_dusk(&late, &View::new(&late)), Some(Action::Move(Dir::E)));
        let beside = child(1140, 1000, her(1));
        assert_eq!(mind.close_at_dusk(&beside, &View::new(&beside)), None);
    }

    /// In the dark a mother goes back for a child of hers lost from sight
    /// a moment ago instead of lying down, but not for one lost long ago;
    /// with a small child walking along she sets off for the camp twice as
    /// early.
    #[test]
    fn a_mother_fetches_a_child_lost_at_nightfall_and_sets_off_early_with_one_on_foot() {
        let mut rng = stream(1, 0, Subsystem::Brain, 6, 0);
        let mut mind = Mind::default();
        let base = view_obs();
        let held = Observation {
            carrying: Some(EntityId(5)),
            others: vec![AgentObs { carried: true, ..agent(5, 0, 0, Sex::Female, LifeStage::Infant) }],
            ..base.clone()
        };
        for k in 0..120 {
            mind.social(&Observation { tick: base.tick + k, ..held.clone() });
        }
        // Four years on the child is three cells west at dusk, then lost
        // from sight in the dark.
        let t = base.tick + 4 * TICKS_PER_YEAR;
        let seen =
            Observation { tick: t, others: vec![agent(5, -3, 0, Sex::Female, LifeStage::Child)], ..base.clone() };
        mind.social(&seen);
        // At night it sees one or two cells around (its last place is out of view).
        let near: Vec<_> = base.cells.iter().filter(|c| c.dx.abs() <= 2 && c.dy.abs() <= 2).cloned().collect();
        let lost = |k: Tick| Observation { tick: t + k, light: 0, others: vec![], cells: near.clone(), ..base.clone() };
        let soon = lost(10);
        mind.social(&soon);
        assert!(matches!(mind.keep_young(&soon, &View::new(&soon), &mut rng, Action::Sleep), Action::Move(_)));
        mind.care = None;
        let late = lost(kin::NIGHT_FETCH + 1);
        mind.social(&late);
        assert_eq!(mind.keep_young(&late, &View::new(&late), &mut rng, Action::Sleep), Action::Sleep);
        // The evening walk: 20 cells from the camp, nightfall at 20:00.
        let night = t / TICKS_PER_DAY + 1;
        sleep_at(&mut mind, night, base.x - 20, base.y, 0, vec![agent(5, 1, 0, Sex::Female, LifeStage::Child)]);
        assert_eq!(mind.own_camp(), Some((base.x - 20, base.y)));
        mind.dusk = Some(1200);
        let day = (night + 1) * TICKS_PER_DAY;
        let evening = |minute: Tick, others: Vec<AgentObs>| Observation { tick: day + minute, others, ..base.clone() };
        let alone = evening(1200 - 20 - DUSK_MARGIN - 10, vec![]);
        assert_eq!(mind.due_home(&alone), None);
        let with = evening(1200 - 20 - DUSK_MARGIN - 10, vec![agent(5, 1, 0, Sex::Female, LifeStage::Child)]);
        mind.social(&with);
        assert_eq!(mind.due_home(&with), Some((base.x - 20, base.y)));
    }

    /// «Не давать ребёнку того, после чего ему стало плохо»: a child she fed
    /// a food she ate once looks ill within the blame window: she shuns
    /// that food. A staple she mostly ate without harm stays good; a child
    /// that looked ill already, or turns ill only after the window, teaches
    /// nothing. «Ребёнку — только то, что ест сама»: a food she never ate
    /// is not given.
    #[test]
    fn a_carer_shuns_a_food_after_the_child_she_fed_it_to_looks_ill() {
        let mut base = Observation { tick: TICKS_PER_YEAR, ..view_obs() };
        let centre = base.cells.iter_mut().find(|c| c.dx == 0 && c.dy == 0).unwrap();
        (centre.species, centre.food) = (6, 5);
        let child = |ill: bool| AgentObs {
            carried: true,
            distress: true,
            visibly_ill: ill,
            ..agent(5, 0, 0, Sex::Male, LifeStage::Infant)
        };
        let held = |k: Tick, ill: bool| Observation {
            carrying: Some(EntityId(5)),
            ..at(&base, base.tick + k, vec![child(ill)])
        };
        let run = |mind: &mut Mind, fed_ill: bool, later: Tick| {
            let mut rng = stream(1, 0, Subsystem::Brain, 8, 0);
            // A child of a year in her arms (first seen as a newborn).
            mind.social(&held(0, fed_ill));
            mind.bonds.get_mut(&EntityId(5)).unwrap().birth = Some(0);
            if mind.tastes.is_empty() {
                assert_ne!(mind.decide(&held(0, fed_ill), &mut rng), Action::Feed(EntityId(5)));
                mind.note_bite(6, 0);
            }
            assert_eq!(mind.decide(&held(1, fed_ill), &mut rng), Action::Feed(EntityId(5)));
            mind.decide(&held(later, true), &mut rng);
            mind.avoids(6)
        };
        let mut new_food = Mind::default();
        assert!(run(&mut new_food, false, 120));
        let mut rng = stream(1, 0, Subsystem::Brain, 8, 1);
        assert_ne!(new_food.decide(&held(122, true), &mut rng), Action::Feed(EntityId(5)));
        let mut staple = Mind::default();
        for k in 0..10 {
            staple.note_bite(6, k * 2 * MEAL_GAP);
        }
        assert!(!run(&mut staple, false, 120));
        // The staple she still eats herself is given to no child for a while.
        let mut rng = stream(1, 0, Subsystem::Brain, 8, 2);
        assert_ne!(staple.decide(&held(130, false), &mut rng), Action::Feed(EntityId(5)));
        assert!(!run(&mut Mind::default(), true, 120));
        assert!(!run(&mut Mind::default(), false, FOOD_BLAME + 2));
    }

    /// «Раненый не уходит от стоянки»: with a wound open, however little it
    /// hurts, food is sought only near the camp until hunger presses; idle,
    /// it lies where it is (no walk back to the camp on the wound). After
    /// forty steps on the wound it takes no more by day, a mother like
    /// anyone else, unless a need presses. A carer whose small child on
    /// foot looks ill keeps to the camp too.
    #[test]
    fn a_wounded_agent_keeps_to_its_camp_and_so_does_the_carer_of_a_child_that_limps() {
        let mut mind = Mind::default();
        sleep_at(&mut mind, 1, 20, 20, 0, friend());
        let t = 2 * TICKS_PER_DAY + 600;
        mind.note_species(3);
        mind.food.insert((40, 20), FoodPlace { species: 3, units: 9, seen: t });
        let hurt = Observation { tick: t, x: 21, y: 20, hunger: 300_000, pain: 50, ..view_obs() };
        mind.sense_camp(&hurt);
        assert_eq!(mind.food_target(&hurt), None);
        mind.sense_camp(&Observation { pain: 0, ..hurt.clone() });
        assert_eq!(mind.food_target(&hurt), Some((40, 20)));
        mind.sense_camp(&Observation { hunger: HUNGER_ILL_EXPLORE, ..hurt.clone() });
        assert_eq!(mind.food_target(&hurt), Some((40, 20)));
        // Idle and hurt 30 cells east of the camp: it lies where it is.
        let mut rng = stream(1, 0, Subsystem::Brain, 9, 0);
        let away = Observation { tick: t, x: 50, y: 20, pain: 50, ..view_obs() };
        for k in 0..30 {
            assert_eq!(mind.decide(&Observation { tick: t + k, ..away.clone() }, &mut rng), Action::Rest, "tick {k}");
        }
        // Thirsty with water known 5 cells east: it walks there, until the
        // wound has been walked on for forty steps; then only when thirst
        // presses. A mother is stopped like anyone else.
        for cares in [false, true] {
            let mut mind = Mind { cares, ..Mind::default() };
            sleep_at(&mut mind, 1, 20, 20, 0, friend());
            mind.water.insert((26, 20), t);
            let thirsty = Observation { tick: t, x: 21, y: 20, thirst: THIRST_GOAL, pain: 50, ..view_obs() };
            assert_eq!(mind.decide(&thirsty, &mut rng), Action::Move(Dir::E), "cares {cares}");
            mind.limp = LIMP_SORE;
            assert_eq!(mind.decide(&Observation { tick: t + 1, ..thirsty.clone() }, &mut rng), Action::Rest);
            let pressed = Observation { tick: t + 2, thirst: THIRST_URGENT, ..thirsty.clone() };
            assert_eq!(mind.decide(&pressed, &mut rng), Action::Move(Dir::E), "cares {cares}");
        }
        // A mother whose child of four, on foot beside her, limps.
        let mut mother = Mind::default();
        let base = view_obs();
        let held = Observation {
            carrying: Some(EntityId(5)),
            others: vec![AgentObs { carried: true, ..agent(5, 0, 0, Sex::Female, LifeStage::Infant) }],
            ..base.clone()
        };
        for k in 0..120 {
            mother.social(&Observation { tick: base.tick + k, ..held.clone() });
        }
        let four = base.tick + 4 * TICKS_PER_YEAR;
        let child = |ill: bool| AgentObs { visibly_ill: ill, ..agent(5, 1, 0, Sex::Female, LifeStage::Child) };
        let well = Observation { tick: four, others: vec![child(false)], ..base.clone() };
        mother.social(&well);
        assert!(!mother.ill_walker(&well));
        let limps = Observation { tick: four + 1, others: vec![child(true)], ..base.clone() };
        mother.social(&limps);
        assert!(mother.ill_walker(&limps));
        mother.sense_camp(&limps);
        assert!(mother.lame);
    }
}
