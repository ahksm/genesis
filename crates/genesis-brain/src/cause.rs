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

/// The rule of brain v0 that chose the action. Only append.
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
    pub const ALL: [Rule; 88] = {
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
        ]
    };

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
        }
    }

    /// The level as a number (%; deci-°C for the body, whole °C felt).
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
