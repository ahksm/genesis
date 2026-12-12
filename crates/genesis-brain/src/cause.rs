//! Why an agent did what it did: the cause record a brain returns with
//! each decision.
//!
//! The record names the fixed rule (branch) of the brain that produced the
//! action, the need that drove it, the target and where the target came
//! from, another agent involved, and the plan that was set aside when a
//! later rule overrode an earlier one. It is written to the input log next
//! to the decision (see `docs/decision-log.md`), so an observer reads the
//! true reason back from the record instead of guessing it. It never
//! enters the world state: replaying a world needs only the decisions.
//!
//! Everything here is integers and enums. The enums are part of the stored
//! format: only append variants, never reorder or remove them.

use genesis_core::EntityId;
use serde::{Deserialize, Serialize};

/// The rule of the brain that chose the action: a branch of brain v0, or
/// (from [`Rule::V1DrinkHere`] on) an option of mind v1. In a world of
/// mind v1, a v0 rule marks innate or legacy behaviour that mind v1 hands
/// to v0's code (care of the young, the night's camp, company): see
/// [`Rule::legacy_in_v1`]. Only append.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rule {
    /// The brain did not say (a brain without cause records).
    #[default]
    Unknown,
    // A young child.
    ChildDrinks,
    ChildEats,
    ChildRestsInArms,
    ChildFollowsCarer,
    ChildBesideCarer,
    ChildLooksForCarer,
    ChildWaitsInDark,
    ChildCloseAtDusk,
    ChildStaysNearCarer,
    // Care for the young.
    Nurse,
    FeedCarriedChild,
    NurseCrier,
    FeedCrier,
    GoToCrier,
    StepTowardCrier,
    PutDownToEat,
    PutDownToWalk,
    PutDownTwin,
    PickUpChild,
    GoToChild,
    FetchChild,
    CarryChildAlong,
    PickUpKinChild,
    GoToKinChild,
    KeepBesideBaby,
    WaitForChild,
    SearchLostChild,
    WaitForWalker,
    ShareBite,
    HelpCarry,
    // Asleep.
    WokenByCold,
    WokenByNeed,
    WokenByHeat,
    KeepsSleeping,
    WakesRested,
    // Awake: needs within reach.
    DrinkHere,
    EatSnow,
    GoToBetterFood,
    EatHere,
    LeaveWater,
    Collapse,
    // Heat.
    SeekShade,
    WaitBeforeShade,
    GoToCoolPlace,
    RestInShade,
    NapInHeat,
    // Walks for water and food.
    WalkToCamp,
    GoToWater,
    SearchWater,
    Downhill,
    GoToFood,
    IllRestsHungry,
    SearchFood,
    WanderForFood,
    // Night.
    NightWater,
    NightFood,
    NightToCamp,
    HuddleShuffle,
    Snuggle,
    SleepBeside,
    SleepHereOutOfReach,
    GoToSleeper,
    SleepTired,
    GoToRoost,
    KeepMovingCold,
    SleepHere,
    WarmUpAfterColdWake,
    // Day, no need pressing.
    LameFollowsCarer,
    ColdToOthers,
    LieBesideOthers,
    ColdWander,
    IllToWater,
    NapUnwell,
    LieStill,
    TiredToCamp,
    Nap,
    ShyFromIll,
    Court,
    GoToPartner,
    ColdHuddle,
    RejoinCompany,
    IdleNearOthers,
    GoWhereOthersWere,
    GoHome,
    IdleWander,
    // Overrides.
    SpareWound,
    GiveUpTarget,
    // Mind v1: options chosen by their value to the drives.
    V1DrinkHere,
    V1EatHere,
    V1GoToWater,
    V1GoToFood,
    V1SearchWater,
    V1SearchFood,
    V1Sleep,
    V1KeepSleeping,
    V1Wake,
    V1SeekCool,
    V1WarmUp,
    V1Rest,
    V1Social,
    V1Night,
    V1Startled,
    // Mind v1, brain version 3: care moved by empathic distress.
    V1Feed,
    V1Tend,
}

/// What a need was when it drove the choice. Levels are whole percent
/// (0..=100) of the need's scale, so that a level that creeps up by a hair
/// does not make a new record every tick; body temperatures are deci-°C,
/// the felt temperature whole °C. Only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Drive {
    /// Hunger, %.
    Hunger(u8),
    /// Thirst, %.
    Thirst(u8),
    /// Energy left, % (low is tired).
    Energy(u8),
    /// Core body temperature, deci-°C, low (cold).
    Cold(i16),
    /// Core body temperature, deci-°C, high (heat).
    Heat(i16),
    /// Felt (skin) temperature, whole °C (it changes with every step and
    /// every gust: tenths would make a new record every tick).
    Felt(i8),
    /// Pain, %.
    Pain(u8),
    /// How unwell it feels, %.
    Malaise(u8),
    /// The mating urge, % of its most.
    Urge(u8),
    /// Daylight, % of full daylight (nightfall).
    Dark(u8),
    /// Mind v1: the drive the chosen option serves most, its deviation
    /// from its set point (‰ of the drive's scale; above 1000 when a need
    /// has been at the top of its sense for a while and the mind reckons
    /// the deficit has gone on growing, up to 2000), the option's value and
    /// its margin over the runner-up, both in drive points (thousandths of
    /// the drive of one need at full deviation and full weight), as they
    /// were when the option was chosen.
    Homeostatic { need: Need, deviation: u16, value: i32, margin: i32 },
    /// Mind v1 from its version 2 (steps 2 and 3 of the design): as
    /// `Homeostatic`, and also which controller's value decided (`by`:
    /// the model's prediction, or the value learned from what the option
    /// brought before), the exploration term in the value (drive points:
    /// a sample within the uncertainty of the estimate), the fear term
    /// taken off it (drive points), and the memory that fear came from.
    Valued {
        need: Need,
        deviation: u16,
        value: i32,
        margin: i32,
        by: Controller,
        explore: i32,
        fear: i32,
        recall: Recall,
    },
    /// Mind v1 from its version 3: a choice for another's sake (feeding
    /// or going to someone hurt or ill). `who` is the other; `distress`
    /// the distress it perceives in them (‰ of a full need: pain, signs of
    /// illness and the hunger it infers), `closeness` how close it is to
    /// them (‰: kin, or time spent near them against the most it spent
    /// near anyone), `kin` whether it takes them for kin; the value and
    /// margin as in `Valued` (drive points: the relief of its own empathic
    /// distress, learned or predicted), and the disgust their signs of
    /// illness took off it.
    Empathic {
        who: EntityId,
        distress: u16,
        closeness: u16,
        kin: bool,
        value: i32,
        margin: i32,
        by: Controller,
        disgust: i32,
    },
}

/// Which controller's value decided a choice of mind v1
/// (`docs/design/mind-v1.md`, 6.2). Only append.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Controller {
    /// Model-based: predicted from the body model and the places it
    /// remembers.
    #[default]
    Model,
    /// Model-free: learned from what the option brought when it was
    /// chosen in a like state before.
    Learned,
}

impl Controller {
    pub fn id(self) -> &'static str {
        match self {
            Controller::Model => "model",
            Controller::Learned => "learned",
        }
    }
}

/// A remembered episode that changed a choice of mind v1 (6.4): its kind
/// and how many days ago it happened. Only append.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Recall {
    #[default]
    None,
    /// It was hurt walking in the dark.
    HurtInTheDark { days: u16 },
    /// It was hurt at or near the place the option leads to.
    HurtThere { days: u16 },
    /// It saw `who` hurt in a fall while walking in the dark (brain
    /// version 3: fear learned by observation).
    SawHurtInTheDark { who: EntityId, days: u16 },
    /// It saw `who` hurt at or near the place the option leads to.
    SawHurtThere { who: EntityId, days: u16 },
    /// It saw `who` die at or near that place.
    SawDieThere { who: EntityId, days: u16 },
    /// It saw `who` ill there (the behavioural immune system: avoidance of
    /// where the sick were).
    SawIllThere { who: EntityId, days: u16 },
}

impl Recall {
    pub fn text(self) -> String {
        match self {
            Recall::None => String::new(),
            Recall::HurtInTheDark { days } => format!("it was hurt walking in the dark {days} days ago"),
            Recall::HurtThere { days } => format!("it was hurt there {days} days ago"),
            Recall::SawHurtInTheDark { who, days } => {
                format!("it saw {who} fall and get hurt walking in the dark {days} days ago")
            }
            Recall::SawHurtThere { who, days } => format!("it saw {who} get hurt there {days} days ago"),
            Recall::SawDieThere { who, days } => format!("it saw {who} die there {days} days ago"),
            Recall::SawIllThere { who, days } => format!("it saw {who} ill there {days} days ago"),
        }
    }
}

/// A body variable mind v1 regulates (its drives, `docs/design/mind-v1.md`,
/// 6.1). Only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Need {
    Thirst,
    Hunger,
    /// Energy spent (low energy is a large deviation).
    Fatigue,
    /// Core above its set point, or the skin above the comfort band.
    Heat,
    /// Core below its set point, or the skin below the comfort band.
    Cold,
    Pain,
    Malaise,
    /// Empathic distress: the distress of others it perceives, felt as its
    /// own (mind v1, brain version 3; `docs/design/mind-v1.md`, 6.8).
    Empathy,
}

impl Need {
    /// Every need, in stored order.
    pub const ALL: [Need; 8] =
        [Need::Thirst, Need::Hunger, Need::Fatigue, Need::Heat, Need::Cold, Need::Pain, Need::Malaise, Need::Empathy];

    pub fn id(self) -> &'static str {
        match self {
            Need::Thirst => "thirst",
            Need::Hunger => "hunger",
            Need::Fatigue => "fatigue",
            Need::Heat => "heat",
            Need::Cold => "cold",
            Need::Pain => "pain",
            Need::Malaise => "malaise",
            Need::Empathy => "empathic_distress",
        }
    }
}

impl Drive {
    /// A need on the 0..=1 000 000 scale of the core, in whole percent.
    pub fn percent(v: u32) -> u8 {
        (v / 10_000).min(100) as u8
    }

    /// A level in ‰, in whole percent, rounded up (any pain at all shows).
    pub fn of_mille(v: u16) -> u8 {
        v.div_ceil(10).min(100) as u8
    }

    /// A felt temperature in deci-°C, in whole °C (rounded to the nearest).
    pub fn felt(t: i16) -> Drive {
        let c = (i32::from(t) + if t < 0 { -5 } else { 5 }) / 10;
        Drive::Felt(c.clamp(-128, 127) as i8)
    }

    /// `v` of `max`, in whole percent.
    pub fn of(v: u16, max: u16) -> u8 {
        (u32::from(v) * 100 / u32::from(max.max(1))).min(100) as u8
    }
}

/// Where a target came from. Only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetFrom {
    /// In sight now.
    Sight,
    /// A place it remembers.
    Memory,
    /// A region it has not seen lately (exploring).
    Unexplored,
    /// Its camp.
    Camp,
    /// Where it last slept.
    Home,
    /// Another agent in sight.
    Agent,
    /// Where it last saw someone.
    LastSeen,
}

/// A place the agent walks to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Target {
    pub x: i32,
    pub y: i32,
    pub from: TargetFrom,
}

/// Why one decision was taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Cause {
    pub rule: Rule,
    /// The need that drove it, at the level it had.
    pub drive: Option<Drive>,
    /// Where it walks to.
    pub target: Option<Target>,
    /// Another agent the rule went by (a child, a carer, a partner,
    /// someone it walks to or away from).
    pub who: Option<EntityId>,
    /// The plan a later rule overrode.
    pub instead: Option<Rule>,
}

impl Rule {
    /// Every rule, in stored order.
    pub const ALL: [Rule; 105] = {
        use Rule::*;
        [
            Unknown,
            ChildDrinks,
            ChildEats,
            ChildRestsInArms,
            ChildFollowsCarer,
            ChildBesideCarer,
            ChildLooksForCarer,
            ChildWaitsInDark,
            ChildCloseAtDusk,
            ChildStaysNearCarer,
            Nurse,
            FeedCarriedChild,
            NurseCrier,
            FeedCrier,
            GoToCrier,
            StepTowardCrier,
            PutDownToEat,
            PutDownToWalk,
            PutDownTwin,
            PickUpChild,
            GoToChild,
            FetchChild,
            CarryChildAlong,
            PickUpKinChild,
            GoToKinChild,
            KeepBesideBaby,
            WaitForChild,
            SearchLostChild,
            WaitForWalker,
            ShareBite,
            HelpCarry,
            WokenByCold,
            WokenByNeed,
            WokenByHeat,
            KeepsSleeping,
            WakesRested,
            DrinkHere,
            EatSnow,
            GoToBetterFood,
            EatHere,
            LeaveWater,
            Collapse,
            SeekShade,
            WaitBeforeShade,
            GoToCoolPlace,
            RestInShade,
            NapInHeat,
            WalkToCamp,
            GoToWater,
            SearchWater,
            Downhill,
            GoToFood,
            IllRestsHungry,
            SearchFood,
            WanderForFood,
            NightWater,
            NightFood,
            NightToCamp,
            HuddleShuffle,
            Snuggle,
            SleepBeside,
            SleepHereOutOfReach,
            GoToSleeper,
            SleepTired,
            GoToRoost,
            KeepMovingCold,
            SleepHere,
            WarmUpAfterColdWake,
            LameFollowsCarer,
            ColdToOthers,
            LieBesideOthers,
            ColdWander,
            IllToWater,
            NapUnwell,
            LieStill,
            TiredToCamp,
            Nap,
            ShyFromIll,
            Court,
            GoToPartner,
            ColdHuddle,
            RejoinCompany,
            IdleNearOthers,
            GoWhereOthersWere,
            GoHome,
            IdleWander,
            SpareWound,
            GiveUpTarget,
            V1DrinkHere,
            V1EatHere,
            V1GoToWater,
            V1GoToFood,
            V1SearchWater,
            V1SearchFood,
            V1Sleep,
            V1KeepSleeping,
            V1Wake,
            V1SeekCool,
            V1WarmUp,
            V1Rest,
            V1Social,
            V1Night,
            V1Startled,
            V1Feed,
            V1Tend,
        ]
    };

    /// A rule of brain v0: in a world of mind v1 it marks innate or legacy
    /// behaviour that mind v1 hands to v0's code (step 1 of
    /// `docs/design/mind-v1.md`, section 9), not a choice by the drives.
    pub fn legacy_in_v1(self) -> bool {
        (self as u32) < (Rule::V1DrinkHere as u32) && self != Rule::Unknown
    }

    /// A stable id for the API (snake case).
    pub fn id(self) -> &'static str {
        self.words().0
    }

    /// The rule in plain English: what the agent does and the reason the
    /// rule stands for.
    pub fn text(self) -> &'static str {
        self.words().1
    }

    fn words(self) -> (&'static str, &'static str) {
        use Rule::*;
        match self {
            Unknown => ("unknown", "the brain gave no reason"),
            ChildDrinks => ("child_drinks", "a thirsty young child drinks the water within reach"),
            ChildEats => ("child_eats", "a hungry young child eats the food under it"),
            ChildRestsInArms => (
                "child_rests_in_arms",
                "a child carried or too small to walk lies still (asleep when tired or at night)",
            ),
            ChildFollowsCarer => ("child_follows_carer", "a small child walks after the one who cares for it"),
            ChildBesideCarer => ("child_beside_carer", "a small child stays beside the one who cares for it"),
            ChildLooksForCarer => {
                ("child_looks_for_carer", "a small child goes to where it last saw the one who cares for it")
            }
            ChildWaitsInDark => {
                ("child_waits_in_dark", "a small child that lost its carer in the dark waits where it is")
            }
            ChildCloseAtDusk => ("child_close_at_dusk", "towards nightfall a small child goes to its carer's side"),
            ChildStaysNearCarer => ("child_stays_near_carer", "a small child keeps within a few steps of its carer"),
            Nurse => ("nurse", "a mother with milk nurses her child, which cries or is due"),
            FeedCarriedChild => ("feed_carried_child", "gives a bite of food to the crying child in its arms"),
            NurseCrier => ("nurse_crier", "a mother with milk nurses a crying infant beside her"),
            FeedCrier => ("feed_crier", "gives a bite of food to a crying child beside it"),
            GoToCrier => ("go_to_crier", "goes to a crying child it treats as kin"),
            StepTowardCrier => ("step_toward_crier", "steps toward a crying child"),
            PutDownToEat => ("put_down_to_eat", "puts the child down to eat or drink beside it"),
            PutDownToWalk => ("put_down_to_walk", "puts down a child old enough to walk beside it"),
            PutDownTwin => ("put_down_twin", "puts one twin down to take the other along, by turns"),
            PickUpChild => ("pick_up_child", "picks up its baby before walking off or lying down"),
            GoToChild => ("go_to_child", "goes back to its baby"),
            FetchChild => ("fetch_child", "goes back to where its baby was left"),
            CarryChildAlong => ("carry_child_along", "a need presses: picks up its small child to carry it along"),
            PickUpKinChild => ("pick_up_kin_child", "picks up a young relative whose mother has her arms full"),
            GoToKinChild => ("go_to_kin_child", "goes to a young relative whose mother has her arms full"),
            KeepBesideBaby => ("keep_beside_baby", "keeps beside its other baby, which cannot walk yet"),
            WaitForChild => ("wait_for_child", "waits instead of stepping away from its baby"),
            SearchLostChild => ("search_lost_child", "goes back to where it last saw its child"),
            WaitForWalker => ("wait_for_walker", "waits for its walking child to keep up"),
            ShareBite => ("share_bite", "gives a bite of its meal to its child"),
            HelpCarry => ("help_carry", "carries a child for its mother and keeps with her"),
            WokenByCold => ("woken_by_cold", "cold woke it: its body is freezing"),
            WokenByNeed => ("woken_by_need", "thirst or hunger woke it"),
            WokenByHeat => ("woken_by_heat", "heat woke it: its body is overheating"),
            KeepsSleeping => ("keeps_sleeping", "sleeps on: it is night or it is not rested yet"),
            WakesRested => ("wakes_rested", "rested, it wakes up"),
            DrinkHere => ("drink_here", "thirsty, it drinks the water within reach"),
            EatSnow => ("eat_snow", "thirsty with no water known, it eats snow"),
            GoToBetterFood => ("go_to_better_food", "much better food lies a few steps away"),
            EatHere => ("eat_here", "hungry, it eats the food under it"),
            LeaveWater => ("leave_water", "standing in water chills it: it steps out"),
            Collapse => ("collapse", "exhausted, it falls asleep where it is"),
            SeekShade => ("seek_shade", "in the heat it walks to the coolest place in sight"),
            WaitBeforeShade => ("wait_before_shade", "in the heat it pauses before setting off for shade"),
            GoToCoolPlace => ("go_to_cool_place", "its body heats up: it walks to a cool place it remembers"),
            RestInShade => ("rest_in_shade", "in the heat it rests where it is coolest"),
            NapInHeat => ("nap_in_heat", "tired in the heat, it naps where it is coolest"),
            WalkToCamp => ("walk_to_camp", "the evening walk back to its camp, in time for the dusk it remembers"),
            GoToWater => ("go_to_water", "thirsty, it walks to water"),
            SearchWater => ("search_water", "thirsty with no water known, it looks where it has not been lately"),
            Downhill => ("downhill", "thirsty with nowhere left to look, it walks downhill (water lies low)"),
            GoToFood => ("go_to_food", "hungry, it walks to the food most worth the walk"),
            IllRestsHungry => ("ill_rests_hungry", "hungry but ill or lame: it rests until hunger presses"),
            SearchFood => ("search_food", "hungry with no food known, it explores a region worth a look"),
            WanderForFood => ("wander_for_food", "hungry with nothing known to look at, it wanders"),
            NightWater => ("night_water", "thirsty at night, it walks to water it knows nearby"),
            NightFood => ("night_food", "hungry at night, it walks to food it knows nearby"),
            NightToCamp => ("night_to_camp", "night has fallen away from its camp: it walks there to sleep"),
            HuddleShuffle => ("huddle_shuffle", "too cold to sleep, it keeps moving beside another"),
            Snuggle => ("snuggle", "steps to lie where more others are within reach"),
            SleepBeside => ("sleep_beside", "lies down to sleep beside another"),
            SleepHereOutOfReach => {
                ("sleep_here_out_of_reach", "the others are where it could not get to lately: it sleeps here")
            }
            GoToSleeper => ("go_to_sleeper", "at night it walks to someone in sight to sleep beside them"),
            SleepTired => ("sleep_tired", "too tired to walk on at night, it sleeps here"),
            GoToRoost => ("go_to_roost", "at night it walks to where others slept or it slept before"),
            KeepMovingCold => ("keep_moving_cold", "chilled at night with no one near, it keeps moving"),
            SleepHere => ("sleep_here", "night: it lies down where it is"),
            WarmUpAfterColdWake => ("warm_up_after_cold_wake", "woken by cold, it keeps moving to warm up"),
            LameFollowsCarer => ("lame_follows_carer", "unwell, a small child still keeps near its carer"),
            ColdToOthers => ("cold_to_others", "unwell and cold, it goes to the others"),
            LieBesideOthers => ("lie_beside_others", "unwell and cold, it lies beside another"),
            ColdWander => ("cold_wander", "cold, it keeps moving to stay warm"),
            IllToWater => ("ill_to_water", "ill, it first gets near water it knows"),
            NapUnwell => ("nap_unwell", "unwell and tired, it sleeps"),
            LieStill => ("lie_still", "ill or in pain, it lies still (rest heals)"),
            TiredToCamp => ("tired_to_camp", "tired away from its camp, it goes there to lie down"),
            Nap => ("nap", "tired, it naps"),
            ShyFromIll => ("shy_from_ill", "steps away from someone beside it who looks ill"),
            Court => ("court", "a strong urge: it chooses to mate with the partner beside it"),
            GoToPartner => ("go_to_partner", "a strong urge: it walks to a partner it prefers"),
            ColdHuddle => ("cold_huddle", "cold, it keeps close beside another"),
            RejoinCompany => ("rejoin_company", "too far from the others, it walks back to them"),
            IdleNearOthers => ("idle_near_others", "nothing presses: it potters about near the others"),
            GoWhereOthersWere => ("go_where_others_were", "alone, it goes where it last saw the others"),
            GoHome => ("go_home", "alone and far from its camp, it walks back"),
            IdleWander => ("idle_wander", "nothing presses and no one in sight: it wanders"),
            SpareWound => ("spare_wound", "its wound aches from walking: it rests instead of the step"),
            GiveUpTarget => ("give_up_target", "the target came no closer for long: it gives it up and wanders"),
            V1DrinkHere => {
                ("v1_drink_here", "drinks the water within reach: worth more to its drives than anything else")
            }
            V1EatHere => ("v1_eat_here", "eats the food under it: worth more to its drives than anything else"),
            V1GoToWater => ("v1_go_to_water", "walks to water it knows: the drink is worth the walk"),
            V1GoToFood => ("v1_go_to_food", "walks to food it knows: the meal is worth the walk"),
            V1SearchWater => ("v1_search_water", "looks for water where it has not been lately: worth the chance"),
            V1SearchFood => ("v1_search_food", "looks for food where it has not been lately: worth the chance"),
            V1Sleep => ("v1_sleep", "lies down to sleep: the rest is worth the time"),
            V1KeepSleeping => ("v1_keep_sleeping", "sleeps on: more sleep is still worth the time"),
            V1Wake => ("v1_wake", "wakes up: something else is now worth more than sleep"),
            V1SeekCool => ("v1_seek_cool", "too hot: goes to, or stays at, the coolest place it knows"),
            V1WarmUp => ("v1_warm_up", "too cold: gets out of water, close to others, or moving"),
            V1Rest => ("v1_rest", "rests where it is: nothing is worth the effort"),
            V1Social => ("v1_social", "no need is worth acting on: it keeps with the others (brain v0's ways)"),
            V1Night => ("v1_night", "no need is worth acting on at night: it settles for the night (brain v0's ways)"),
            V1Startled => ("v1_startled", "a loud sound, or a cry from its young one, woke it (innate startle)"),
            V1Feed => (
                "v1_feed",
                "gives a bite to someone beside who is hurt or ill: it relieves the distress it feels for them",
            ),
            V1Tend => (
                "v1_tend",
                "goes to someone hurt or ill, to food beside them: feeding them would relieve the distress it feels",
            ),
        }
    }
}

impl Drive {
    pub fn id(self) -> &'static str {
        match self {
            Drive::Hunger(_) => "hunger",
            Drive::Thirst(_) => "thirst",
            Drive::Energy(_) => "energy",
            Drive::Cold(_) => "cold",
            Drive::Heat(_) => "heat",
            Drive::Felt(_) => "felt_temperature",
            Drive::Pain(_) => "pain",
            Drive::Malaise(_) => "malaise",
            Drive::Urge(_) => "urge",
            Drive::Dark(_) => "light",
            Drive::Homeostatic { need, .. } | Drive::Valued { need, .. } => need.id(),
            Drive::Empathic { .. } => Need::Empathy.id(),
        }
    }

    /// The level as a number (%; deci-°C for the body, whole °C felt; for
    /// mind v1 the deviation from the set point, %).
    pub fn level(self) -> i32 {
        match self {
            Drive::Hunger(v)
            | Drive::Thirst(v)
            | Drive::Energy(v)
            | Drive::Pain(v)
            | Drive::Malaise(v)
            | Drive::Urge(v)
            | Drive::Dark(v) => i32::from(v),
            Drive::Cold(t) | Drive::Heat(t) => i32::from(t),
            Drive::Felt(t) => i32::from(t),
            Drive::Homeostatic { deviation, .. } | Drive::Valued { deviation, .. } => i32::from(deviation / 10),
            Drive::Empathic { distress, .. } => i32::from(distress / 10),
        }
    }

    /// In plain English: «hunger 62%», «body 35.1 °C».
    pub fn text(self) -> String {
        let pct = |v: u8| format!("{v}%");
        let deg = |t: i16| {
            let sign = if t < 0 { "-" } else { "" };
            let a = i32::from(t).abs();
            format!("{sign}{}.{} °C", a / 10, a % 10)
        };
        match self {
            Drive::Hunger(v) => format!("hunger {}", pct(v)),
            Drive::Thirst(v) => format!("thirst {}", pct(v)),
            Drive::Energy(v) => format!("energy {}", pct(v)),
            Drive::Cold(t) => format!("body cold at {}", deg(t)),
            Drive::Heat(t) => format!("body hot at {}", deg(t)),
            Drive::Felt(t) => format!("feels {t} °C"),
            Drive::Pain(v) => format!("pain {}", pct(v)),
            Drive::Malaise(v) => format!("feels unwell {}", pct(v)),
            Drive::Urge(v) => format!("urge {}", pct(v)),
            Drive::Dark(v) => format!("light {}", pct(v)),
            Drive::Homeostatic { need, deviation, value, margin } => format!(
                "{} {}% off its set point; the option was worth {value}, {margin} more than the next best",
                need.id(),
                deviation / 10
            ),
            Drive::Valued { need, deviation, value, margin, by, explore, fear, recall } => {
                let mut t = format!(
                    "{} {}% off its set point; the option was worth {value} ({} value), {margin} more than the next best",
                    need.id(),
                    deviation / 10,
                    by.id()
                );
                if explore != 0 {
                    t.push_str(&format!("; {explore:+} of it exploration"));
                }
                if fear != 0 {
                    t.push_str(&format!("; fear took {fear} off"));
                }
                if recall != Recall::None {
                    t.push_str(&format!(" ({})", recall.text()));
                }
                t
            }
            Drive::Empathic { who, distress, closeness, kin, value, margin, by, disgust } => {
                let mut t = format!(
                    "for {who}: their distress {}% as it sees it, {}; the relief of its own empathic distress was worth {value} ({} value), {margin} more than the next best",
                    distress / 10,
                    if kin { "kin".to_string() } else { format!("closeness {}%", closeness / 10) },
                    by.id()
                );
                if disgust != 0 {
                    t.push_str(&format!("; disgust at their illness took {disgust} off"));
                }
                t
            }
        }
    }
}

impl TargetFrom {
    pub fn id(self) -> &'static str {
        match self {
            TargetFrom::Sight => "sight",
            TargetFrom::Memory => "memory",
            TargetFrom::Unexplored => "unexplored",
            TargetFrom::Camp => "camp",
            TargetFrom::Home => "home",
            TargetFrom::Agent => "agent",
            TargetFrom::LastSeen => "last_seen",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            TargetFrom::Sight => "a place in sight",
            TargetFrom::Memory => "a place it remembers",
            TargetFrom::Unexplored => "a region it has not seen lately",
            TargetFrom::Camp => "its camp",
            TargetFrom::Home => "where it last slept",
            TargetFrom::Agent => "another agent in sight",
            TargetFrom::LastSeen => "where it last saw someone",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_listed_in_stored_order_with_unique_ids() {
        for (i, r) in Rule::ALL.iter().enumerate() {
            let bytes = postcard::to_allocvec(r).unwrap();
            let back: u32 = postcard::from_bytes(&bytes).unwrap();
            assert_eq!(back as usize, i, "{r:?}");
            assert!(!r.text().is_empty());
        }
        let mut ids: Vec<&str> = Rule::ALL.iter().map(|r| r.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), Rule::ALL.len());
    }

    #[test]
    fn a_cause_is_small_on_disk() {
        let c = Cause {
            rule: Rule::GoToFood,
            drive: Some(Drive::Hunger(62)),
            target: Some(Target { x: -120, y: 75, from: TargetFrom::Memory }),
            who: None,
            instead: None,
        };
        assert_eq!(postcard::to_allocvec(&c).unwrap().len(), 12);
        assert_eq!(Drive::Hunger(62).text(), "hunger 62%");
        assert_eq!(Drive::Cold(-15).text(), "body cold at -1.5 °C");
    }
}
