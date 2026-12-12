//! Mind v1, step 1 (`docs/design/mind-v1.md`, section 9): options with
//! commitment, interoception and a homeostatic drive (Keramati & Gutkin
//! 2014), model-based valuation over brain v0's memory, and v0's
//! navigation as the motor.
//!
//! Every tick the mind reads the body's deviations from their set points
//! ([`drive`]), learns a small model of its own body from what it felt
//! (how fast thirst and hunger grow, how much a tick of drinking or sleep
//! gives back), and values each option it can take now: drink or eat what
//! is within reach, walk to water or food it remembers, look for them
//! where it has not been lately, sleep, get cool or warm, rest, or (when
//! no need is worth acting on) keep with the others as brain v0 does. An
//! option's value is the reduction of the drive it predicts, discounted
//! for the time it takes to get there, minus the effort of the way and the
//! opportunity cost of its ticks. The option under way goes on until it
//! ends or another is worth more by a margin (commitment). There are no
//! thresholds on needs: thirst at 20 % matters a little, at 60 % a lot.
//!
//! What step 1 does not yet do by drives is handed to v0's code, which
//! marks such decisions with its own rules (innate or legacy, see
//! [`crate::Rule::legacy_in_v1`]): care of the young, the night's camp and
//! company. Mind v1 never courts and never chooses `Mate` (decision 1 of
//! the design: no mating in v1 worlds until the body has hormones, #66).
//!
//! Everything is integer arithmetic with keyed random streams (those of
//! v0's motor), so the mind is deterministic and resumes exactly.

pub mod drive;
pub mod learn;
pub mod memory;
pub mod numbers;
pub mod social;

use crate::v0::{BrainNumbers, FoodPlace, Mind, View, Why};
use crate::{Brain, BrainError, BrainInfo, Cause, Controller, Drive, MemorySummary, Need, Recall, Rule};
use drive::{FULL, Levels, MOST, beyond_the_top, consume, discount, drifted, idx, interocept, term};
use genesis_core::numbers::{NumberDef, Override};
use genesis_core::rng::{Stream, Subsystem, stream};
use genesis_core::{Action, Decision, Dir, EntityId, Observation, SoundKind, Tick};
use numbers::V1Numbers;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const NAME: &str = "genesis.brain.v1.homeostatic";
/// 1: step 1 of the design (options, commitment, homeostatic drive,
/// model-based valuation over v0's memory, v0's motor; care, the night's
/// camp and company handed to v0's code).
/// 2: steps 2 and 3 (values learned from what options brought, arbitration
/// and exploration by uncertainty; episodic memory, fear).
/// 3: others' harm (empathic distress as a drive, care by `Feed` and
/// going to food beside the one in distress, fear learned by seeing
/// others hurt or die, disgust at signs of illness).
const VERSION: u32 = 3;

/// Light below which it is night (as in brain v0, whose night routine
/// mind v1 keeps for now).
const NIGHT: u16 = crate::v0::NIGHT;

/// An option: a course of action that lasts until it ends or is replaced.
/// The order breaks ties (the first wins). Only append (it is in the
/// checkpoint).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Opt {
    DrinkHere,
    EatHere,
    GoToWater,
    GoToFood,
    SearchWater,
    SearchFood,
    Sleep,
    KeepSleeping,
    SeekCool,
    WarmUp,
    Rest,
    Social,
    Night,
    /// A bite given to someone beside in distress (brain version 3).
    Feed,
    /// Going to food beside someone in distress, to feed them.
    Tend,
}

impl Opt {
    /// Every option, in stored order.
    pub const ALL: [Opt; 15] = [
        Opt::DrinkHere,
        Opt::EatHere,
        Opt::GoToWater,
        Opt::GoToFood,
        Opt::SearchWater,
        Opt::SearchFood,
        Opt::Sleep,
        Opt::KeepSleeping,
        Opt::SeekCool,
        Opt::WarmUp,
        Opt::Rest,
        Opt::Social,
        Opt::Night,
        Opt::Feed,
        Opt::Tend,
    ];

    /// The rule that names the option in the cause record.
    pub fn rule(self) -> Rule {
        match self {
            Opt::DrinkHere => Rule::V1DrinkHere,
            Opt::EatHere => Rule::V1EatHere,
            Opt::GoToWater => Rule::V1GoToWater,
            Opt::GoToFood => Rule::V1GoToFood,
            Opt::SearchWater => Rule::V1SearchWater,
            Opt::SearchFood => Rule::V1SearchFood,
            Opt::Sleep => Rule::V1Sleep,
            Opt::KeepSleeping => Rule::V1KeepSleeping,
            Opt::SeekCool => Rule::V1SeekCool,
            Opt::WarmUp => Rule::V1WarmUp,
            Opt::Rest => Rule::V1Rest,
            Opt::Social => Rule::V1Social,
            Opt::Night => Rule::V1Night,
            Opt::Feed => Rule::V1Feed,
            Opt::Tend => Rule::V1Tend,
        }
    }

    /// Its target names one place (a remembered one): another place is
    /// another option. The others go where their motor takes them.
    fn placed(self) -> bool {
        matches!(self, Opt::GoToWater | Opt::GoToFood | Opt::Tend)
    }
}

/// An option valued at this decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Valued {
    pub opt: Opt,
    pub target: Option<(i32, i32)>,
    /// Drive units: the value it is chosen by (the controller's, less
    /// fear, with the exploration term).
    pub value: i64,
    /// The variable it serves most.
    pub need: Need,
    /// The model-based value (drive units).
    pub model: i64,
    /// Which controller's value it took.
    pub by: Controller,
    /// The exploration term and the fear term in `value` (drive units).
    pub explore: i64,
    pub fear: i64,
    pub recall: Recall,
    /// The other it is for (care options), and the disgust their signs of
    /// illness cost it (drive units; also on keeping company with the sick).
    pub who: Option<EntityId>,
    pub disgust: i64,
}

/// The option under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Current {
    opt: Opt,
    target: Option<(i32, i32)>,
    who: Option<EntityId>,
    since: Tick,
    /// What the cause record says of the choice, as it was when it was
    /// made: the drive and its deviation, the value and the margin.
    drive: Drive,
    /// The runner-up then.
    instead: Rule,
}

/// What the agent learned of its own body: rates, in the observation's
/// units per tick (integer running averages).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Model {
    thirst_drift: i64,
    hunger_drift: i64,
    /// Energy spent per tick awake.
    fatigue_drift: i64,
    /// Energy spent per tick awake standing still, and on a tick it took a
    /// step: the difference is what a step costs the body.
    still: i64,
    walking: i64,
    drink: i64,
    snow: i64,
    sleep: i64,
    /// Share of the cold deviation that a tick of warming up (moving
    /// about, keeping close to the others) took away, and of the heat
    /// deviation that a tick of seeking the cool did, in millionths: what
    /// these options actually relieve, learned as drinking is.
    warm: i64,
    cool: i64,
    /// Steps it took by day and in the dark, and the pain that set in on
    /// them (the drive of each new pain at its onset, summed): what a step
    /// risks, learned with the light as a feature of the state
    /// (`docs/design/mind-v1.md`, 6.1: travelling in the dark is costly
    /// through falls, a cost the world already has and the agent learns).
    steps: [u32; 2],
    hurt: [i64; 2],
    /// The hunger a patch could take away when it came upon it (its units
    /// at their bite, all of it), on average: what a search finds, learned
    /// from what it found, not from the patches it went back to; 0 until
    /// it first eats.
    found: i64,
}

impl Model {
    fn new(n: &V1Numbers) -> Self {
        Self {
            thirst_drift: n.prior_thirst_drift,
            hunger_drift: n.prior_hunger_drift,
            fatigue_drift: 0,
            still: 0,
            walking: 0,
            drink: n.prior_drink,
            snow: n.prior_snow,
            sleep: n.prior_sleep,
            warm: n.thermal_relief * 1000 / n.thermal_time.max(1),
            cool: n.thermal_relief * 1000 / n.thermal_time.max(1),
            steps: [0; 2],
            hurt: [0; 2],
            found: 0,
        }
    }

    fn drift(&self) -> Levels {
        let mut d = [0; 8];
        d[idx(Need::Thirst)] = self.thirst_drift;
        d[idx(Need::Hunger)] = self.hunger_drift;
        d[idx(Need::Fatigue)] = self.fatigue_drift;
        d
    }
}

/// What it did last tick, to learn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Did {
    Drink,
    Snow,
    Eat,
    Sleep,
    Other,
    Warm,
    Cool,
}

/// Whether it stepped at the last decision, and in what light.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Step {
    None,
    Day,
    Dark,
}

/// One agent's mind: brain v0's memory and motor, and the drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct MindV1 {
    v0: Mind,
    model: Model,
    current: Option<Current>,
    /// The body at the decision before, and what it did then.
    last: Option<(Levels, Did, bool, Step)>,
    /// The drive now, and the reward of the last tick (its reduction).
    drive: i64,
    reward: i64,
    /// What it reckons has accrued of thirst, hunger and energy spent
    /// since their senses reached the top (see [`beyond_the_top`]).
    excess: [i64; 3],
    /// The places it would look for water and for food, as worked out
    /// lately (see [`MindV1::search_target`]).
    sought: [Option<Sought>; 2],
    /// The patch it last came to eat at (see [`Model::found`]).
    patch: Option<(i32, i32)>,
    /// The values it learned of its options ([`learn`]).
    values: learn::Values,
    /// Its episodes, places and fear ([`memory`]).
    memory: memory::Memory,
    /// The exploration samples of the current discount horizon, and that
    /// horizon's number.
    explore: Option<(u64, [i16; learn::KINDS])>,
    /// The coarse state of this decision (see [`learn::coarse`]).
    state: u16,
    /// Others' harm as it perceives it, and its empathic distress
    /// ([`social`]).
    social: social::Social,
    /// The tick of its last decision.
    tick: Tick,
}

/// A place to look for water or food, worked out at `tick` in the region
/// `from` (v0's regions of memory).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Sought {
    tick: Tick,
    from: (i32, i32),
    target: Option<(i32, i32)>,
}

/// Ticks a place to look in is kept, while the agent stays in one region,
/// before it is worked out again (what it knows of the regions changes by
/// the day; working it out every tick for every agent cost a third of the
/// speed).
const SOUGHT_FOR: Tick = 60;

/// Keys the stream of exploration samples apart from the motor's.
const EXPLORE_SALT: u64 = 0x6578_706c_6f72_6521;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrainV1 {
    seed: u64,
    salt: u64,
    v0_numbers: BrainNumbers,
    numbers: V1Numbers,
    minds: BTreeMap<EntityId, MindV1>,
}

#[derive(Serialize, Deserialize)]
struct CheckpointHead {
    name: String,
    version: u32,
}

impl BrainV1 {
    /// `seed` and `salt` key the brain's own random streams.
    pub fn new(seed: u64, salt: u64) -> Self {
        Self { seed, salt, v0_numbers: BrainNumbers::default(), numbers: V1Numbers::default(), minds: BTreeMap::new() }
    }

    /// The numbers of mind v1 it runs with.
    pub fn numbers(&self) -> &V1Numbers {
        &self.numbers
    }

    /// The camp of an agent (v0's camp memory, which mind v1 keeps).
    pub fn camp(&self, agent: EntityId) -> Option<crate::CampMemory> {
        self.minds.get(&agent).and_then(|m| m.v0.camp_memory())
    }

    /// What an agent has learned, as a list for the observer (a pure
    /// accessor; the dossier view): the learned value of each option kind
    /// (averaged over the states it was learned in, by their returns), its
    /// fear of steps in the dark and of places (with the episodes it comes
    /// from, its own and those it saw), and the empathic distress it holds
    /// for others. Values are drive points (thousandths of one need at full
    /// deviation). Empty for an agent it does not know.
    pub fn learned_summary(&self, agent: EntityId) -> Vec<LearnedItem> {
        let Some(m) = self.minds.get(&agent) else { return Vec::new() };
        let now = m.tick;
        let mut out = Vec::new();
        for opt in Opt::ALL {
            let (mut sum, mut visits, mut last) = (0i128, 0u32, 0);
            for ((_, o), e) in m.values.table().range((0, opt)..) {
                if *o != opt {
                    continue;
                }
                sum += i128::from(e.q) * i128::from(e.n);
                visits = visits.saturating_add(e.n);
                last = last.max(e.at);
            }
            if visits > 0 {
                let value = points((sum / i128::from(visits)) as i64);
                out.push(LearnedItem { what: opt.rule().id(), value, visits, last_update: last, sources: Vec::new() });
            }
        }
        let eps = m.memory.episodes();
        let (dark, _) = m.memory.dark_fear(now);
        let dark_eps: Vec<(Tick, &'static str)> = eps
            .iter()
            .filter(|e| e.dark && e.walking && matches!(e.kind, memory::Kind::Hurt | memory::Kind::SeenHurt))
            .map(|e| (e.tick, e.kind.id()))
            .collect();
        if !dark_eps.is_empty() {
            out.push(LearnedItem {
                what: "fear_of_the_dark",
                value: points(dark),
                visits: dark_eps.len() as u32,
                last_update: dark_eps.iter().map(|s| s.0).max().unwrap_or(0),
                sources: dark_eps,
            });
        }
        let places = m.memory.places();
        if !places.is_empty() {
            let mut best = 0;
            for k in places.keys() {
                let c = crate::v0::region_center(*k);
                best = best.max(m.memory.place_fear(now, c).0);
            }
            out.push(LearnedItem {
                what: "fear_of_places",
                value: points(best),
                visits: places.len() as u32,
                last_update: places.values().map(|p| p.tick).max().unwrap_or(0),
                sources: places.values().map(|p| (p.tick, p.kind.id())).collect(),
            });
        }
        let persons = m.social.persons();
        if !persons.is_empty() {
            out.push(LearnedItem {
                what: "empathic_distress",
                value: points(m.social.level),
                visits: persons.values().map(|p| p.given).sum(),
                last_update: persons.values().map(|p| p.seen).max().unwrap_or(0),
                sources: persons
                    .values()
                    .map(|p| {
                        let kind = match (p.dead, p.kin) {
                            (true, _) => "died",
                            (false, true) => "kin_in_distress",
                            (false, false) => "other_in_distress",
                        };
                        (p.seen, kind)
                    })
                    .collect(),
            });
        }
        out
    }

    /// The drive of an agent at its last decision, and the reward of that
    /// tick (for tests and the observer).
    pub fn drive_of(&self, agent: EntityId) -> Option<(i64, i64)> {
        self.minds.get(&agent).map(|m| (m.drive, m.reward))
    }
}

/// One thing an agent has learned ([`BrainV1::learned_summary`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedItem {
    /// What it is: an option's rule id (`v1_go_to_food`), or
    /// `fear_of_the_dark`, `fear_of_places`, `empathic_distress`.
    pub what: &'static str,
    /// Its value now, drive points (fear and distress as positive costs).
    pub value: i32,
    /// Returns it was learned from (options), episodes (fear), places held,
    /// bites given (empathic distress).
    pub visits: u32,
    /// The tick it last changed.
    pub last_update: Tick,
    /// Where it comes from: (tick, kind) of each episode or person
    /// (`hurt`, `saw_hurt`, `saw_death`, `saw_ill`, `kin_in_distress`,
    /// `other_in_distress`, `died`). Empty for option values.
    pub sources: Vec<(Tick, &'static str)>,
}

/// Side of the square whose remembered food cells are valued as one
/// patch (one meal eaten from cell to cell).
const PATCH: i32 = 4;

/// Remembered food in one patch.
struct Patch {
    /// Its nearest cell, and the way there.
    at: (i32, i32),
    steps: i64,
    ticks: i64,
    units: i64,
    /// Units times the relief of a bite of each.
    relief: i64,
    /// Units remembered at the agent's own cell (part of `units`).
    at_units: i64,
}

/// Where a place is from the agent: steps, and ticks at its pace.
fn way(m: &Mind, obs: &Observation, to: (i32, i32)) -> (i64, i64) {
    let d = i64::from((to.0 - obs.x).abs().max((to.1 - obs.y).abs()));
    let lost = i64::from(m.pace_lost.min(900));
    (d, d * 1000 / (1000 - lost))
}

/// Drive points (thousandths of a full need) for the cause record.
fn points(du: i64) -> i32 {
    (du / 1000).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

impl MindV1 {
    fn new(n: &V1Numbers) -> Self {
        Self {
            v0: Mind::default(),
            model: Model::new(n),
            current: None,
            last: None,
            drive: 0,
            reward: 0,
            excess: [0; 3],
            sought: [None; 2],
            patch: None,
            values: learn::Values::default(),
            memory: memory::Memory::default(),
            explore: None,
            state: 0,
            social: social::Social::default(),
            tick: 0,
        }
    }

    /// Learns the body's rates from the change since the last decision.
    fn learn(&mut self, now: &Levels, asleep: bool, n: &V1Numbers) {
        let Some((before, did, was_asleep, step)) = self.last else { return };
        let s = n.learn_shift;
        let avg = |v: &mut i64, sample: i64| *v += (sample - *v) >> s;
        let (t, h, f) = (idx(Need::Thirst), idx(Need::Hunger), idx(Need::Fatigue));
        let m = &mut self.model;
        match did {
            // A drink that did not reach the bottom of the scale tells its relief.
            Did::Drink if now[t] > 0 => avg(&mut m.drink, before[t] - now[t] + m.thirst_drift),
            Did::Snow if now[t] > 0 => avg(&mut m.snow, before[t] - now[t] + m.thirst_drift),
            Did::Drink | Did::Snow => {}
            // At the top of the scale the change says nothing of the rate.
            _ if now[t] >= before[t] && now[t] < FULL => avg(&mut m.thirst_drift, now[t] - before[t]),
            _ => {}
        }
        if did != Did::Eat && now[h] >= before[h] && now[h] < FULL {
            avg(&mut m.hunger_drift, now[h] - before[h]);
        }
        // A step, and any pain that set in on it.
        let k = match step {
            Step::None => None,
            Step::Day => Some(0),
            Step::Dark => Some(1),
        };
        if let Some(k) = k {
            m.steps[k] = m.steps[k].saturating_add(1);
            let p = idx(Need::Pain);
            if now[p] > before[p] {
                let w = n.weight[p];
                m.hurt[k] += term(w, now[p], n.exponent) - term(w, before[p], n.exponent);
            }
        }
        // Sleep that went on (not a collapse it was woken from).
        if was_asleep && asleep && did == Did::Sleep {
            if now[f] > 0 {
                avg(&mut m.sleep, before[f] - now[f]);
            }
        } else if !was_asleep && !asleep && now[f] >= before[f] && now[f] < FULL {
            avg(&mut m.fatigue_drift, now[f] - before[f]);
            avg(if step == Step::None { &mut m.still } else { &mut m.walking }, now[f] - before[f]);
        }
        // What warming up or seeking the cool took away of the deviation it
        // served, as a share of it (none if it grew).
        let share = |need: Need| {
            let (b, a) = (before[idx(need)], now[idx(need)]);
            ((b - a).max(0) * 1_000_000 / b.max(1)).min(1_000_000)
        };
        match did {
            Did::Warm if before[idx(Need::Cold)] > 0 => avg(&mut m.warm, share(Need::Cold)),
            Did::Cool if before[idx(Need::Heat)] > 0 => avg(&mut m.cool, share(Need::Heat)),
            _ => {}
        }
    }

    /// The cost of a step for a body in this state, by day or in the dark
    /// (`dark`): its effort, the pain and malaise it evokes
    /// ([`MindV1::illness`]), and the pain it learned a step risks in that
    /// light (the drive of the pain that set in on its steps, per step: an
    /// injury hurts for days, longer than the discount horizon, so its
    /// drive counts whole).
    fn step_cost(&self, l: &Levels, dark: bool, n: &V1Numbers) -> i64 {
        let k = usize::from(dark);
        // The energy a step spends, at the drive of the fatigue it adds to
        // (as a relief is valued, [`MindV1::ahead`]: at the level fatigue
        // reaches over the discount horizon; it is not given back until it
        // sleeps).
        let f = (l[idx(Need::Fatigue)] + self.model.fatigue_drift.max(0) * n.discount_half).min(MOST);
        let spent = (self.model.walking - self.model.still).max(0);
        let w = n.weight[idx(Need::Fatigue)];
        let effort = term(w, f + spent, n.exponent) - term(w, f, n.exponent);
        let risk = self.model.hurt[k] / i64::from(self.model.steps[k].max(1));
        effort + Self::illness(l, n) + risk
    }

    /// What a tick of moving costs a body in pain or unwell: the pain and
    /// the malaise are felt again with the effort (movement-evoked pain,
    /// Corbett et al. 2019; the recuperative role of pain, Wall 1979;
    /// sickness behaviour, Hart 1988), so a tick of moving adds their drive
    /// for one tick. In the discounted homeostatic value one tick of a
    /// drive `D` weighs `(1 − γ)·D`, with `1 − γ` one over the discount
    /// horizon (Keramati & Gutkin 2014; `brain.v1.discount_half`).
    fn illness(l: &Levels, n: &V1Numbers) -> i64 {
        let felt = |need: Need| term(n.weight[idx(need)], l[idx(need)], n.exponent);
        (felt(Need::Pain) + felt(Need::Malaise)) / n.discount_half.max(1)
    }

    /// How much more a relief of `need` taken now is worth than its first
    /// drive reduction: left alone, the deficit would go on growing over
    /// the meal and the discount horizon, and with a convex drive the same
    /// relief takes away more of a larger deficit (Keramati & Gutkin 2014:
    /// the value of an outcome is the discounted sum of the drive
    /// reductions it brings, not the first one alone). `relief` is what the
    /// act takes away in `ticks` ticks, from the level `l` it starts at.
    fn ahead(&self, l: &Levels, need: Need, relief: i64, ticks: i64, n: &V1Numbers) -> i64 {
        self.ahead_until(l, need, relief, ticks + n.discount_half, n)
    }

    /// [`MindV1::ahead`] with the deficit grown for `horizon` ticks.
    fn ahead_until(&self, l: &Levels, need: Need, relief: i64, horizon: i64, n: &V1Numbers) -> i64 {
        let i = idx(need);
        let (x, w) = (l[i], n.weight[i]);
        let g = relief.clamp(0, x);
        let later = (x + self.model.drift()[i].max(0) * horizon.max(0)).min(MOST);
        let worth = |x: i64| term(w, x, n.exponent) - term(w, x - g, n.exponent);
        (worth(later) - worth(x)).max(0)
    }

    /// What the needs other than `need` grow by in `ticks` ticks it spends
    /// on something else, in drive: the cost of the time an option takes
    /// (the cost of not acting on them meanwhile; Keramati & Gutkin 2014:
    /// the drift is a negative reward every option acts against). It grows
    /// with the deviations, so time is dear when needs press and cheap
    /// when none does.
    fn meanwhile(&self, l: &Levels, need: Option<Need>, ticks: i64, n: &V1Numbers) -> i64 {
        let drift = self.model.drift();
        let grow: i64 = [Need::Thirst, Need::Hunger, Need::Fatigue]
            .into_iter()
            .filter(|j| Some(*j) != need)
            .map(|j| {
                let (x, w) = (l[idx(j)], n.weight[idx(j)]);
                term(w, x + drift[idx(j)].max(0) * ticks.max(0), n.exponent) - term(w, x, n.exponent)
            })
            .sum();
        grow
    }

    /// The value of looking for what serves `need`: the hope of finding it
    /// times what finding it after the walk is worth (`found`, as
    /// [`MindV1::walk_and_consume`] values it), less the walk, whose steps
    /// and time are spent whether it finds it or not.
    #[allow(clippy::too_many_arguments)]
    fn search_value(
        &self,
        l: &Levels,
        need: Need,
        found: i64,
        steps: i64,
        ticks: i64,
        step: i64,
        n: &V1Numbers,
    ) -> i64 {
        if found == i64::MIN {
            return found;
        }
        let time = self.meanwhile(l, Some(need), ticks, n);
        (found + time).max(0) * n.search_hope / 1000 - steps * step - time
    }

    /// The value of walking `steps` (in `ticks`) and then consuming:
    /// `need` lowered by `per_tick` for at most `most` ticks. The relief
    /// (with its worth ahead, [`MindV1::ahead`]) is discounted for the time
    /// until it comes, the walk and half the meal; the effort of the way is
    /// paid now; the time costs what the other needs grow meanwhile (on the
    /// way here, during the meal in [`consume`]).
    #[allow(clippy::too_many_arguments)]
    fn walk_and_consume(
        &self,
        l: &Levels,
        steps: i64,
        ticks: i64,
        need: Need,
        per_tick: i64,
        most: i64,
        step: i64,
        n: &V1Numbers,
    ) -> i64 {
        if !self.can_walk(l, ticks) {
            return i64::MIN;
        }
        let drift = self.model.drift();
        let arrive = drifted(l, &drift, ticks);
        let (gain, eat) = consume(&arrive, need, per_tick, most, &drift, n);
        if eat == 0 {
            return i64::MIN;
        }
        let ahead = self.ahead(&arrive, need, per_tick.max(1) * eat, eat, n);
        discount(gain + ahead, ticks + eat / 2, n) - steps * step - self.meanwhile(l, Some(need), ticks, n)
    }

    /// Whether the energy left lasts a walk of `ticks` ticks at the rate it
    /// learned its energy goes awake: a body that runs out on the way
    /// collapses where it is, so a walk it cannot finish is no option.
    fn can_walk(&self, l: &Levels, ticks: i64) -> bool {
        ticks == 0 || FULL - l[idx(Need::Fatigue)] > ticks * self.model.fatigue_drift.max(1)
    }

    /// The value of a thermal option after a walk: the share of the
    /// deviation of `need` it learned such an option takes away a tick
    /// ([`Model::warm`], [`Model::cool`]), over the thermal time. Warming up
    /// is done by moving about: each of those ticks is a tick of moving.
    #[allow(clippy::too_many_arguments)]
    fn thermal(&self, l: &Levels, need: Need, steps: i64, ticks: i64, step: i64, n: &V1Numbers) -> i64 {
        let x = l[idx(need)];
        // Getting warm or cool takes moving about, even in place.
        if x == 0 || !self.can_walk(l, ticks.max(1)) {
            return i64::MIN;
        }
        let (rate, moving) = if need == Need::Cold { (self.model.warm, n.thermal_time) } else { (self.model.cool, 0) };
        let share = (rate.max(0) * n.thermal_time).min(1_000_000);
        let w = n.weight[idx(need)];
        let gain = term(w, x, n.exponent) - term(w, x - x * share / 1_000_000, n.exponent);
        discount(gain, ticks + n.thermal_time / 2, n)
            - steps * step
            - moving * Self::illness(l, n)
            - self.meanwhile(l, None, ticks + n.thermal_time, n)
    }

    /// The value of sleeping from now on (`onset`: it lies down first).
    /// By day, `night` is the ticks until the nightfall it remembers: it
    /// will sleep then whatever it does now, so the rest a nap gives lasts
    /// only until then (the model of its day; a gap lasting `T` ticks is
    /// worth `T / (H + T)` of a lasting one under the discount `H`), and
    /// fatigue grows ahead only until then.
    fn sleep_value(&self, l: &Levels, onset: bool, night: Option<i64>, n: &V1Numbers) -> i64 {
        let (gain, ticks) = consume(l, Need::Fatigue, self.model.sleep, FULL, &self.model.drift(), n);
        if ticks == 0 {
            return i64::MIN;
        }
        let rest = self.model.sleep.max(1) * ticks;
        let h = n.discount_half.max(1);
        let (ahead, lasts) = match night {
            Some(t) => (self.ahead_until(l, Need::Fatigue, rest, (ticks + h).min(t), n), (t, h + t)),
            None => (self.ahead(l, Need::Fatigue, rest, ticks, n), (1, 1)),
        };
        discount((gain + ahead) * lasts.0 / lasts.1, ticks / 2 + if onset { n.sleep_onset } else { 0 }, n)
    }

    /// Every option it can take now, valued. Options not worth anything
    /// (a meal it would not take a bite of) are left out; the baseline
    /// options (rest, company, the night, sleeping on at night) always
    /// stay.
    fn options(&mut self, obs: &Observation, view: &View<'_>, l: &Levels, n: &V1Numbers) -> Vec<Valued> {
        let mut out = Vec::new();
        // The best value of a known place for each need (water, food).
        let known = [std::cell::Cell::new(i64::MIN), std::cell::Cell::new(i64::MIN)];
        let mut push = |opt: Opt, target: Option<(i32, i32)>, value: i64, need: Need| {
            if value > i64::MIN {
                out.push(Valued {
                    opt,
                    target,
                    value,
                    need,
                    model: value,
                    by: Controller::Model,
                    explore: 0,
                    fear: 0,
                    recall: Recall::None,
                    who: None,
                    disgust: 0,
                });
                if matches!(opt, Opt::DrinkHere | Opt::GoToWater) {
                    known[0].set(known[0].get().max(value));
                } else if matches!(opt, Opt::EatHere | Opt::GoToFood) {
                    known[1].set(known[1].get().max(value));
                }
            }
        };
        let night = obs.light < NIGHT;
        let step = self.step_cost(l, night, n);
        let m = &self.v0;
        let tick = obs.tick;

        // Within reach: no walk.
        if !obs.asleep {
            let water = view.water_near();
            let bad = m.bad_water_at((obs.x, obs.y), 0, tick);
            if water {
                let v = self.walk_and_consume(l, 0, 0, Need::Thirst, self.model.drink, FULL, step, n);
                push(Opt::DrinkHere, None, v.saturating_sub(if bad { n.bad_water_cost } else { 0 }), Need::Thirst);
            } else if view.at(0, 0).is_some_and(|c| c.snow) && m.water.is_empty() {
                let v = self.walk_and_consume(l, 0, 0, Need::Thirst, self.model.snow, FULL, step, n);
                push(Opt::DrinkHere, None, v, Need::Thirst);
            }
        }

        // Remembered water: the best place.
        let mut best: Option<((i32, i32), i64)> = None;
        for k in m.water.keys() {
            let (steps, ticks) = way(m, obs, *k);
            if steps <= 1 || m.shuns(*k, tick) {
                continue;
            }
            let mut v = self.walk_and_consume(l, steps, ticks, Need::Thirst, self.model.drink, FULL, step, n);
            if v == i64::MIN {
                continue;
            }
            if m.bad_water_at(*k, 1, tick) {
                v = v.saturating_sub(n.bad_water_cost);
            }
            if best.is_none_or(|(_, b)| v > b) {
                best = Some((*k, v));
            }
        }
        if let Some((k, v)) = best {
            push(Opt::GoToWater, Some(k), v, Need::Thirst);
        }

        // Remembered food, by patch: the cells it remembers within one
        // square of `PATCH` cells are one meal (it eats its way from cell
        // to cell), walked to at the patch's nearest cell. Others may have
        // eaten there since a day: half of it expected.
        let mut patches: BTreeMap<(i32, i32), Patch> = BTreeMap::new();
        let mut last_species = (u16::MAX, 0);
        for (k, p) in &m.food {
            let FoodPlace { species, units, seen } = *p;
            if m.shuns(*k, tick) {
                continue;
            }
            if last_species.0 != species {
                last_species = (species, i64::from(m.appeal(species)));
            }
            let bite = last_species.1;
            if bite == 0 {
                continue;
            }
            let units = i64::from(if tick.saturating_sub(seen) > genesis_core::TICKS_PER_DAY {
                units.div_ceil(2)
            } else {
                units
            });
            let (steps, ticks) = way(m, obs, *k);
            let patch = patches.entry((k.0.div_euclid(PATCH), k.1.div_euclid(PATCH))).or_insert(Patch {
                at: *k,
                steps,
                ticks,
                units: 0,
                relief: 0,
                at_units: 0,
            });
            if (k.0, k.1) == (obs.x, obs.y) {
                patch.at_units = units;
            }
            patch.units += units;
            patch.relief += units * bite;
            if steps < patch.steps {
                (patch.at, patch.steps, patch.ticks) = (*k, steps, ticks);
            }
        }
        // Food within reach: the meal is this cell and the rest of its
        // patch, eaten at this cell's bite.
        let here = (obs.x.div_euclid(PATCH), obs.y.div_euclid(PATCH));
        let mut eating = false;
        if !obs.asleep
            && let Some(c) = view.at(0, 0).filter(|c| c.food > 0 && !m.avoids(c.species))
        {
            let rest = patches.get(&here).map_or(0, |p| p.units - p.at_units);
            let units = i64::from(c.food) + rest.max(0);
            let bite = i64::from(m.taste(c.species));
            let v = self.walk_and_consume(l, 0, 0, Need::Hunger, bite, units, step, n);
            push(Opt::EatHere, None, v, Need::Hunger);
            eating = v > i64::MIN;
            // Come upon a patch: what it holds is what finding one is
            // worth. Not a patch it went back to (`GoToFood`): what it
            // finds there is what was left of a patch already found, by it
            // or by others, and a search looks where it has not been lately
            // (a forager's estimate of what a search yields is learned from
            // its encounters, Stephens & Krebs 1986, ch. 4).
            let returned = self.current.is_some_and(|c| c.opt == Opt::GoToFood);
            if self.patch != Some(here) {
                self.patch = Some(here);
                let f = &mut self.model.found;
                if !returned || *f == 0 {
                    *f = if *f == 0 { units * bite } else { *f + ((units * bite - *f) >> n.learn_shift) };
                }
            }
        }
        let mut best: Option<((i32, i32), i64)> = None;
        for (key, p) in &patches {
            if p.steps == 0 || p.units == 0 || (eating && *key == here) {
                continue;
            }
            let bite = p.relief / p.units;
            let v = self.walk_and_consume(l, p.steps, p.ticks, Need::Hunger, bite, p.units, step, n);
            if v > i64::MIN && best.is_none_or(|(_, b)| v > b) {
                best = Some((p.at, v));
            }
        }
        if let Some((k, v)) = best {
            push(Opt::GoToFood, Some(k), v, Need::Hunger);
        }
        // A patch it would find: as much as the patches it came to eat at
        // held, on average ([`Model::found`]); before its first meal the
        // prior (`brain.v1.search_meal` units at v0's taste prior). It eats
        // of it as much as its hunger makes worth while ([`consume`]).
        // Not the meals it had: satiety cuts a meal short. Not the patches
        // it remembers: what it remembers of a place is what it left there.
        let bite = i64::from(self.v0.n.taste_prior).max(1);
        let meal = if self.model.found > 0 { self.model.found / bite } else { n.search_meal }.max(1);

        // Water: no known place it can get to. Food: always an option
        // beside the patches it knows (food runs out where it was seen,
        // water seldom; what it remembers of a patch is what it left
        // there), valued against them. Look where it has not been lately,
        // within a day's walk of its camp, if the hope of finding it, times
        // what it would be worth, pays for the walk.
        let hope = |v: i64| if v == i64::MIN { v } else { v.max(0) * n.search_hope / 1000 };
        let water_known = known[0].get();
        // What finding it could be worth at most: the meal a horizon from
        // now, neither discounted nor walked to. Where the hope of that
        // does not pay, the place to look in is not worked out at all.
        let (drift, drink) = (self.model.drift(), self.model.drink);
        let later = drifted(l, &drift, n.discount_half);
        let at_best = |need: Need, bite: i64, most: i64| hope(consume(&later, need, bite, most, &drift, n).0) > 0;
        if water_known == i64::MIN && at_best(Need::Thirst, drink, FULL) {
            let at = self.search_target(obs, true);
            let (steps, ticks) = at.map_or((0, 0), |t| way(&self.v0, obs, t));
            let gain = self.walk_and_consume(l, 0, ticks, Need::Thirst, self.model.drink, FULL, step, n);
            let v = self.search_value(l, Need::Thirst, gain, steps, ticks, step, n);
            if self.can_walk(l, ticks) {
                push(Opt::SearchWater, at, v, Need::Thirst);
            }
        }
        if at_best(Need::Hunger, bite, meal) {
            let at = self.search_target(obs, false);
            let (steps, ticks) = at.map_or((0, 0), |t| way(&self.v0, obs, t));
            let gain = self.walk_and_consume(l, 0, ticks, Need::Hunger, bite, meal, step, n);
            let v = self.search_value(l, Need::Hunger, gain, steps, ticks, step, n);
            if self.can_walk(l, ticks) {
                push(Opt::SearchFood, at, v, Need::Hunger);
            }
        }

        // Sleep. At night the night routine (v0's) is how it lies down;
        // asleep at night the dark keeps it asleep as in v0. By day, the
        // night it remembers is when it will sleep anyway.
        let rest_need = drive::dominant(l, n);
        let till_night = self.v0.dusk().map(|d| {
            let now = (obs.tick % genesis_core::TICKS_PER_DAY) as i64;
            (i64::from(d) - now).rem_euclid(genesis_core::TICKS_PER_DAY as i64)
        });
        match (obs.asleep, night) {
            (true, true) => push(Opt::KeepSleeping, None, self.sleep_value(l, false, None, n).max(0), Need::Fatigue),
            (true, false) => push(Opt::KeepSleeping, None, self.sleep_value(l, false, till_night, n), Need::Fatigue),
            // The night's routine walks to the camp or a roost first: that
            // walk, in the dark, is paid; lying down here is the other way.
            (false, true) => {
                let sleep = self.sleep_value(l, true, None, n).max(0);
                match self.v0.night_goal(obs) {
                    Some(t) => {
                        let (steps, ticks) = way(&self.v0, obs, t);
                        let walk = steps * step + self.meanwhile(l, Some(Need::Fatigue), ticks, n);
                        push(Opt::Night, Some(t), discount(sleep, ticks, n) - walk, Need::Fatigue);
                        push(Opt::Sleep, None, sleep, Need::Fatigue);
                    }
                    None => push(Opt::Night, None, sleep, Need::Fatigue),
                }
            }
            (false, false) => push(Opt::Sleep, None, self.sleep_value(l, true, till_night, n), Need::Fatigue),
        }

        // Heat and cold.
        if l[idx(Need::Heat)] > 0 {
            let at = self.cool_place(obs, view, n);
            let (steps, ticks) = at.map_or((0, 0), |t| way(&self.v0, obs, t));
            push(Opt::SeekCool, at, self.thermal(l, Need::Heat, steps, ticks, step, n), Need::Heat);
        }
        // At night the night routine (v0's: lying down beside the others)
        // is how it gets warm; waking to walk about would cost more.
        if l[idx(Need::Cold)] > 0 && !night {
            let (steps, ticks) = obs
                .others
                .iter()
                .map(|o| (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy)))
                .map(|p| way(&self.v0, obs, p))
                .min()
                .map_or((0, 0), |(s, t)| ((s - 1).max(0), (t - 1).max(0)));
            push(Opt::WarmUp, None, self.thermal(l, Need::Cold, steps, ticks, step, n), Need::Cold);
        }

        // The baseline by day: rest, or keep with the others (asleep, they
        // mean waking up). At night the night routine is the baseline.
        // Resting changes nothing: it is the zero every other option is
        // valued against (what the needs grow meanwhile they grow under
        // every option; an option is worth the relief it brings sooner).
        // Company is worth a little, less the moving about it takes.
        if !night {
            push(Opt::Rest, None, 0, rest_need);
            push(Opt::Social, None, n.company - Self::illness(l, n), rest_need);
        }
        self.care(&mut out, obs, view, l, step, n);
        // Keeping company with someone who shows signs of illness costs the
        // disgust they evoke (the behavioural immune system).
        let sick = obs
            .others
            .iter()
            .filter(|o| o.dx.abs().max(o.dy.abs()) <= 2)
            .filter_map(|o| self.social.person(o.id).map(|p| (o.id, p.ill)))
            .map(|(id, ill)| (social::disgust_of(ill, n.weight[idx(Need::Malaise)], n, obs), id))
            .max();
        if let Some((d, who)) = sick.filter(|(d, _)| *d > 0)
            && let Some(o) = out.iter_mut().find(|o| o.opt == Opt::Social)
        {
            o.disgust = d;
            o.who = Some(who);
        }
        self.arbitrate(&mut out, obs, l, n);
        out
    }

    /// Options for another's sake (brain version 3): a bite given to someone
    /// beside who is in distress, from the food under it; or going to food
    /// beside them. Each is worth the relief of its own empathic distress
    /// that their eating would bring (their inferred hunger lowered by a
    /// bite at its own taste of the food; [`social::Social::relieved`]),
    /// with what that distress would grow to over the discount horizon
    /// (their hunger grows on at its own rate, as it infers), less the
    /// time, the way and the disgust their signs of illness evoke.
    fn care(&self, out: &mut Vec<Valued>, obs: &Observation, view: &View<'_>, l: &Levels, step: i64, n: &V1Numbers) {
        if obs.asleep || self.social.level == 0 {
            return;
        }
        let soc = obs.temperament.sociability;
        let we = n.weight[idx(Need::Empathy)];
        let e = self.social.level;
        let drift = self.model.hunger_drift.max(0);
        let worth = |who: EntityId, bite: i64| -> i64 {
            let after = self.social.relieved(obs.tick, n, soc, who, bite);
            let gain = term(we, e, n.exponent) - term(we, after, n.exponent);
            // Ahead: their hunger grows on over the horizon, at the gain
            // toward them.
            let c = self.social.person(who).map_or(0, |p| social::gain(n, soc, p.closeness));
            let more = drift * n.discount_half * c / 1000;
            (term(we, (e + more).min(MOST), n.exponent) - term(we, (after + more).min(MOST), n.exponent)).max(gain)
        };
        let mw = n.weight[idx(Need::Malaise)];
        let mut best: Option<Valued> = None;
        let mut keep = |v: Valued| {
            if v.value > i64::MIN && best.is_none_or(|b| (v.value, v.opt) > (b.value, b.opt)) {
                best = Some(v);
            }
        };
        let m = &self.v0;
        let food_here = view.at(0, 0).filter(|c| c.food > 0 && !m.avoids(c.species));
        for (id, p) in self.social.persons() {
            if p.dead || p.hunger == 0 || p.closeness == 0 || obs.tick != p.seen {
                continue;
            }
            let Some(o) = obs.others.iter().find(|o| o.id == *id) else { continue };
            if o.asleep || o.carried {
                continue;
            }
            let disgust = social::disgust_of(p.ill, mw, n, obs);
            let base = Valued {
                opt: Opt::Feed,
                target: None,
                value: i64::MIN,
                need: Need::Empathy,
                model: i64::MIN,
                by: Controller::Model,
                explore: 0,
                fear: 0,
                recall: Recall::None,
                who: Some(*id),
                disgust,
            };
            let beside = o.dx.abs().max(o.dy.abs()) <= 1;
            if beside && let Some(c) = food_here {
                let bite = i64::from(m.taste(c.species));
                let v = worth(*id, bite) - self.meanwhile(l, None, 1, n);
                keep(Valued { value: v, model: v, ..base });
                continue;
            }
            // Food beside them: in sight, or remembered.
            let near = |x: i32, y: i32| (x - p.x).abs().max((y - p.y).abs()) <= 1;
            let seen = view
                .cells
                .iter()
                .filter(|c| c.food_seen && c.food > 0 && !m.avoids(c.species))
                .map(|c| ((obs.x + i32::from(c.dx), obs.y + i32::from(c.dy)), c.species))
                .find(|(k, _)| near(k.0, k.1));
            let remembered = || {
                (p.x - 1..=p.x + 1).flat_map(|x| (p.y - 1..=p.y + 1).map(move |y| (x, y))).find_map(|k| {
                    m.food.get(&k).filter(|f| f.units > 0 && !m.avoids(f.species)).map(|f| (k, f.species))
                })
            };
            let Some((at, species)) = seen.or_else(remembered) else { continue };
            let (steps, ticks) = way(m, obs, at);
            if !self.can_walk(l, ticks) {
                continue;
            }
            let bite = i64::from(m.taste(species));
            let v = discount(worth(*id, bite), ticks, n) - steps * step - self.meanwhile(l, None, ticks + 1, n);
            keep(Valued { opt: Opt::Tend, target: Some(at), value: v, model: v, ..base });
        }
        if let Some(b) = best {
            out.push(b);
        }
    }

    /// Each option's value from the controller more certain of it, and the
    /// exploration term within that uncertainty ([`learn`]).
    fn arbitrate(&mut self, out: &mut [Valued], obs: &Observation, l: &Levels, n: &V1Numbers) {
        let dominant = drive::dominant(l, n);
        let night = obs.light < NIGHT;
        // Fear (6.3): of each step in the dark, and of a place where it was
        // hurt; felt now as the fear of a step it might take.
        let (dark, dark_recall) = if night { self.memory.dark_fear(obs.tick) } else { (0, Recall::None) };
        let felt = if dark == 0 {
            0
        } else if dark < self.step_cost(l, night, n) {
            1
        } else {
            2
        };
        self.state = learn::coarse(dominant, l[idx(dominant)], night, !obs.others.is_empty(), felt);
        let draws = self.explore.map_or([0; learn::KINDS], |e| e.1);
        let curious = i64::from(obs.temperament.curiosity);
        let fearful = i64::from(obs.temperament.fearfulness);
        let alone = obs.others.is_empty();
        for o in out.iter_mut() {
            let stake = term(n.weight[idx(o.need)], l[idx(o.need)], n.exponent);
            let a = self.values.arbitrate(self.state, o.opt, o.model, stake);
            let v = a.value;
            o.by = a.by;
            // Exploration: a sample within the uncertainty, and curiosity:
            // the learning progress, or the novelty, of the option here, by
            // the curiosity gene (6.5).
            // Only exploring (looking where it has not been lately) earns it
            // (6.5: the bonus of `Explore(region)`).
            let explores = matches!(o.opt, Opt::SearchFood | Opt::SearchWater);
            o.explore = i64::from(draws[o.opt as usize]) * a.uncertainty / 1000;
            if explores {
                o.explore += a.progress.max(a.novelty) * curious / 1000;
                // Neophobia (6.5): the novelty alarms as much as it
                // attracts, by the fearfulness gene, unless others are near
                // (a secure base).
                o.fear = if alone { a.novelty * fearful / 1000 } else { 0 };
            }
            if let Some(t) = o.target.filter(|t| *t != (obs.x, obs.y)) {
                let steps = i64::from((t.0 - obs.x).abs().max((t.1 - obs.y).abs()));
                let (place, there) = self.memory.place_fear(obs.tick, t);
                let walk = steps * dark;
                o.fear += walk + place;
                o.recall = if place > walk {
                    there
                } else if walk > 0 {
                    dark_recall
                } else {
                    Recall::None
                };
            }
            o.value = v.saturating_add(o.explore).saturating_sub(o.fear).saturating_sub(o.disgust);
        }
    }

    /// A place to look for water (`water`) or food: v0's choice of an
    /// unseen region within a day's walk of the camp, worked out again
    /// after [`SOUGHT_FOR`] ticks or in another region.
    fn search_target(&mut self, obs: &Observation, water: bool) -> Option<(i32, i32)> {
        let m = &mut self.v0;
        if let Some(r) = m.roam.filter(|r| (r.0 - obs.x).abs().max((r.1 - obs.y).abs()) > 2) {
            return Some(r);
        }
        let k = usize::from(!water);
        let region = crate::v0::region_of(obs.x, obs.y);
        if let Some(c) = self.sought[k]
            && obs.tick < c.tick + SOUGHT_FOR
            && c.from == region
        {
            return c.target;
        }
        let target = if water { m.unseen_region(obs, true) } else { m.explore_target(obs) };
        self.sought[k] = Some(Sought { tick: obs.tick, from: region, target });
        target
    }

    /// The coolest place in sight, else a cool place it remembers near.
    fn cool_place(&self, obs: &Observation, view: &View<'_>, n: &V1Numbers) -> Option<(i32, i32)> {
        let m = &self.v0;
        // A core above its set point is cooled by shallow water too.
        let set = n.core_set_point + if obs.fever { n.fever_shift } else { 0 };
        let heating = i64::from(obs.core_temp) > set;
        let here = view.at(0, 0).and_then(|c| Mind::coolness(obs, c, heating));
        let best = view
            .cells
            .iter()
            .filter(|c| !m.shuns((obs.x + i32::from(c.dx), obs.y + i32::from(c.dy)), obs.tick))
            .filter_map(|c| Mind::coolness(obs, c, heating).map(|v| (v, c)))
            .max_by_key(|(v, c)| (*v, core::cmp::Reverse((crate::v0::reach(c.dx, c.dy), c.dy, c.dx))));
        match best {
            Some((v, c)) if (c.dx, c.dy) != (0, 0) && here.is_none_or(|h| v > h) => {
                Some((obs.x + i32::from(c.dx), obs.y + i32::from(c.dy)))
            }
            Some(_) => Some((obs.x, obs.y)),
            None => m
                .nearest_in(&m.cool, obs, |_| true)
                .filter(|t| (t.0 - obs.x).abs().max((t.1 - obs.y).abs()) <= crate::v0::COOL_RANGE),
        }
    }

    /// The option to follow now: the one under way unless another is
    /// worth more by the hysteresis margin, or it ended. Returns the
    /// option and whether it was chosen now.
    fn choose(&mut self, options: &[Valued], tick: Tick, l: &Levels, n: &V1Numbers) -> Valued {
        let best = *options
            .iter()
            .max_by_key(|o| (o.value, core::cmp::Reverse(o.opt), core::cmp::Reverse(o.target)))
            .expect("the baseline options are always there");
        let same =
            |o: &Valued, c: &Current| o.opt == c.opt && (!o.opt.placed() || o.target == c.target) && o.who == c.who;
        if let Some(c) = self.current
            && let Some(cur) = options.iter().find(|o| same(o, &c))
            && best.value <= cur.value.saturating_add(n.hysteresis)
        {
            return Valued { target: cur.target.or(c.target), ..*cur };
        }
        // A new choice: its cause is fixed now, with the runner-up.
        let runner = options
            .iter()
            .filter(|o| !(o.opt == best.opt && o.target == best.target))
            .max_by_key(|o| (o.value, core::cmp::Reverse(o.opt), core::cmp::Reverse(o.target)));
        let margin = runner.map_or(best.value, |r| best.value.saturating_sub(r.value));
        let deviation = (l[idx(best.need)] / 1000).clamp(0, MOST / 1000) as u16;
        let drive = match best.who.and_then(|w| self.social.person(w).map(|p| (w, p))) {
            Some((who, p)) if matches!(best.opt, Opt::Feed | Opt::Tend) => Drive::Empathic {
                who,
                distress: (p.distress() / 1000).clamp(0, 1000) as u16,
                closeness: p.closeness,
                kin: p.kin,
                value: points(best.value),
                margin: points(margin),
                by: best.by,
                disgust: points(best.disgust),
            },
            _ => Drive::Valued {
                need: best.need,
                deviation,
                value: points(best.value),
                margin: points(margin),
                by: best.by,
                explore: points(best.explore),
                fear: points(best.fear + best.disgust),
                recall: best.recall,
            },
        };
        self.current = Some(Current {
            opt: best.opt,
            target: best.target,
            who: best.who,
            since: tick,
            drive,
            instead: runner.map_or(Rule::Unknown, |r| r.opt.rule()),
        });
        self.values.chose(self.state, best.opt, best.model, n);
        best
    }

    fn decide(
        &mut self,
        obs: &Observation,
        rng: &mut Stream,
        keys: (u64, u64),
        v0n: &BrainNumbers,
        n: &V1Numbers,
    ) -> (Action, Cause) {
        let m = &mut self.v0;
        m.n = *v0n;
        m.cause = Cause::default();
        let view = View::new(obs);
        let air = m.perceive(obs, &view);
        // No thresholds of v0 bind the range of a walk (the walk's cost
        // does), nor does a wound keep it at the camp (pain makes walking
        // costly instead).
        m.critical = false;
        m.lame = false;
        // What the senses say (it learns from that), and what it reckons.
        let sensed = interocept(obs, n);
        self.learn(&sensed, obs.asleep, n);
        // Pain that set in is a hurt: an episode (6.4).
        let (stepped, harm) = match self.last {
            Some((before, _, _, step)) => {
                let p = idx(Need::Pain);
                (step, memory::hurt(before[p], sensed[p], n.weight[p], n.exponent))
            }
            None => (Step::None, 0),
        };
        self.memory.tick(
            obs.tick,
            (obs.x, obs.y),
            stepped == Step::Dark,
            stepped != Step::None,
            obs.light < NIGHT,
            harm,
            n.episodes as usize,
        );
        // Others' harm: empathic distress, and what it witnessed.
        let seen = self.social.perceive(obs, &self.v0, n, self.model.hunger_drift);
        self.memory.witness(obs.tick, obs.light < NIGHT, &seen, self.social.seen_dark, n.episodes as usize);
        if obs.asleep {
            self.memory.consolidate();
        }
        self.tick = obs.tick;
        let mut l = sensed;
        l[idx(Need::Empathy)] = self.social.level;
        beyond_the_top(&mut l, &mut self.excess, &self.model.drift(), obs.asleep);
        drive::circadian(&mut l, obs.light < NIGHT, n);
        let d = drive::drive(&l, n);
        self.reward = self.drive - d;
        self.drive = d;
        self.values.tick(obs.tick, &l, &self.model.drift(), n);
        // The exploration of this discount horizon.
        let epoch = obs.tick / n.discount_half.max(1) as u64;
        if self.explore.is_none_or(|e| e.0 != epoch) {
            let mut r = stream(keys.0, keys.1 ^ EXPLORE_SALT, Subsystem::Brain, obs.agent.0, epoch);
            self.explore = Some((epoch, learn::draws(&mut r)));
        }
        let (action, cause, did) = self.act(obs, &view, rng, air, &l, n);
        self.v0.note_tried(action);
        let step = match action {
            Action::Move(_) if obs.light < NIGHT => Step::Dark,
            Action::Move(_) => Step::Day,
            _ => Step::None,
        };
        self.last = Some((sensed, did, obs.asleep, step));
        self.v0.cause = Cause::default();
        (action, cause)
    }

    fn act(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        rng: &mut Stream,
        air: i32,
        l: &Levels,
        n: &V1Numbers,
    ) -> (Action, Cause, Did) {
        let legacy = |m: &mut Mind, a: Action| -> (Action, Cause, Did) {
            let did = match a {
                Action::Drink => Did::Drink,
                Action::Eat => Did::Eat,
                Action::Sleep => Did::Sleep,
                _ => Did::Other,
            };
            (a, std::mem::take(&mut m.cause), did)
        };
        // Innate and legacy: care of the young, a small child's ways (v0).
        let m = &mut self.v0;
        if let Some(a) = m.young(obs, view) {
            self.current = None;
            return legacy(&mut self.v0, a);
        }
        if let Some(a) = m.tend(obs, view) {
            self.current = None;
            return legacy(&mut self.v0, a);
        }
        if let Some(a) = m.wait_in_dark(obs) {
            m.cause = Cause { rule: Rule::ChildWaitsInDark, who: m.carer(), ..Cause::default() };
            self.current = None;
            return legacy(&mut self.v0, a);
        }
        if let Some(a) = m.close_at_dusk(obs, view) {
            self.current = None;
            return legacy(&mut self.v0, a);
        }
        // A sleeper startled awake by thunder, or by a cry while its young
        // one is not beside it (innate, as in v0).
        if obs.asleep
            && obs.size >= crate::v0::CHILD_SIZE
            && obs.heard.iter().any(|h| match h.kind {
                SoundKind::Boom => true,
                SoundKind::CryLike => m.young_astray(obs),
                _ => false,
            })
        {
            self.current = None;
            return (Action::Idle, Cause { rule: Rule::V1Startled, ..Cause::default() }, Did::Other);
        }

        let options = self.options(obs, view, l, n);
        let chosen = self.choose(&options, obs.tick, l, n);
        let cur = self.current.expect("chosen");
        let m = &mut self.v0;
        m.cause = Cause::default();
        let wade = l[idx(Need::Cold)] == 0;
        let (mut action, did) = if obs.asleep {
            match chosen.opt {
                Opt::KeepSleeping => {
                    m.cause.rule = Rule::V1KeepSleeping;
                    (Action::Sleep, Did::Sleep)
                }
                _ => {
                    // Waking takes the tick; the option is taken up awake.
                    m.cause.rule = Rule::V1Wake;
                    (Action::Idle, Did::Other)
                }
            }
        } else {
            self.motor(obs, view, rng, air, wade, chosen, n)
        };
        let m = &mut self.v0;
        let mut cause = std::mem::take(&mut m.cause);
        // Care comes first (v0's): it may replace the action, naming the
        // option it set aside.
        m.cause = Cause { rule: if cause.rule == Rule::Unknown { chosen.opt.rule() } else { cause.rule }, ..cause };
        let done = m.keep_young(obs, view, rng, action);
        if done != action {
            if action == Action::Eat {
                m.bite = None;
            }
            action = done;
            cause = std::mem::take(&mut m.cause);
            self.current = None;
            let did = if done == Action::Sleep { Did::Sleep } else { Did::Other };
            return self.note_feed(obs, view, action, cause, did);
        }
        // A wound walked on enough today aches: it takes no step of its
        // own except for what the drives press for (water, food, getting
        // cool or warm). Innate, as in v0 (step 4 makes it learned).
        let pressing = matches!(
            chosen.opt,
            Opt::DrinkHere
                | Opt::EatHere
                | Opt::GoToWater
                | Opt::GoToFood
                | Opt::SearchWater
                | Opt::SearchFood
                | Opt::SeekCool
                | Opt::WarmUp
        );
        if matches!(action, Action::Move(_))
            && !pressing
            && !m.caring()
            && m.walked_sore(obs)
            && !view.at(0, 0).is_some_and(|c| c.water)
        {
            let cause = Cause {
                rule: Rule::SpareWound,
                drive: Some(Drive::Pain(Drive::of_mille(obs.pain))),
                instead: Some(chosen.opt.rule()),
                ..Cause::default()
            };
            return self.note_feed(obs, view, Action::Rest, cause, Did::Other);
        }
        // The choice: the option's rule (or v0's rule for what v0's code
        // did as the motor of company and the night), the drive, and the
        // runner-up.
        let legacy_motor = matches!(chosen.opt, Opt::Social | Opt::Night) && cause.rule != Rule::Unknown;
        // Waking keeps its own rule: the option is taken up the next tick.
        if !legacy_motor && !matches!(cause.rule, Rule::GiveUpTarget | Rule::V1Wake) {
            cause.rule = chosen.opt.rule();
        }
        if cause.rule == Rule::GiveUpTarget {
            // The way did not lead there: the option ends.
            cause.instead = Some(chosen.opt.rule());
            self.current = None;
        } else {
            cause.instead = Some(cur.instead);
        }
        cause.drive = Some(cur.drive);
        if cur.who.is_some() {
            cause.who = cur.who;
        }
        if matches!(action, Action::Sleep) && !obs.asleep {
            // Lying down ends the option: asleep, it is valued anew.
            self.current = None;
        }
        self.note_feed(obs, view, action, cause, did)
    }

    fn note_feed(&mut self, obs: &Observation, view: &View<'_>, a: Action, c: Cause, did: Did) -> (Action, Cause, Did) {
        if let Action::Feed(child) = a
            && c.rule != Rule::V1Feed
            && obs.others.iter().any(|o| o.id == child && !o.visibly_ill)
            && let Some(cell) = view.at(0, 0)
        {
            self.v0.note_gave(child, cell.species, obs.tick);
        }
        (a, c, did)
    }

    /// The action of an option (v0's navigation and v0's ways for company
    /// and the night).
    #[allow(clippy::too_many_arguments)]
    fn motor(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        rng: &mut Stream,
        air: i32,
        wade: bool,
        chosen: Valued,
        n: &V1Numbers,
    ) -> (Action, Did) {
        let m = &mut self.v0;
        if !matches!(chosen.opt, Opt::SearchWater | Opt::SearchFood) {
            m.roam = None;
        }
        match chosen.opt {
            Opt::DrinkHere => {
                if view.water_near() {
                    m.note_drink(obs);
                    (Action::Drink, Did::Drink)
                } else {
                    (Action::Drink, Did::Snow)
                }
            }
            Opt::EatHere => {
                let Some(c) = view.at(0, 0) else { return (Action::Rest, Did::Other) };
                let shared = obs.others.iter().any(|o| o.dx == 0 && o.dy == 0);
                m.bite = Some(crate::v0::Bite { species: c.species, hunger: obs.hunger, shared });
                m.note_bite(c.species, obs.tick);
                (Action::Eat, Did::Eat)
            }
            Opt::GoToWater | Opt::GoToFood => {
                let why = if chosen.opt == Opt::GoToWater { Why::Water } else { Why::Food };
                let Some(t) = chosen.target else { return (Action::Rest, Did::Other) };
                (m.step_towards(obs, view, t, rng, wade, why), Did::Other)
            }
            Opt::SearchWater | Opt::SearchFood => match chosen.target {
                Some(t) => {
                    m.roam = Some(t);
                    (m.step_towards(obs, view, t, rng, wade, Why::Roam), Did::Other)
                }
                None if chosen.opt == Opt::SearchWater => (m.downhill(obs, view, rng), Did::Other),
                None => (m.wander(view, rng, 1000, wade), Did::Other),
            },
            Opt::Sleep => (m.fall_asleep(obs), Did::Sleep),
            Opt::KeepSleeping => (Action::Sleep, Did::Sleep),
            Opt::SeekCool => match self.cool_place(obs, view, n) {
                Some(t) if t != (obs.x, obs.y) => (self.v0.step_towards(obs, view, t, rng, true, Why::Cool), Did::Cool),
                _ => (Action::Rest, Did::Cool),
            },
            Opt::WarmUp => {
                if view.at(0, 0).is_some_and(|c| c.water)
                    && let Some(d) = Dir::ALL.into_iter().find(|d| view.dry(*d))
                {
                    return (Action::Move(d), Did::Warm);
                }
                (m.idle_social(obs, view, rng, true, false), Did::Warm)
            }
            Opt::Rest => (Action::Rest, Did::Other),
            Opt::Feed => match chosen.who {
                Some(who) => {
                    self.social.gave(who);
                    (Action::Feed(who), Did::Other)
                }
                None => (Action::Rest, Did::Other),
            },
            Opt::Tend => match chosen.target {
                Some(t) if t != (obs.x, obs.y) => (m.step_towards(obs, view, t, rng, wade, Why::Food), Did::Other),
                _ => (Action::Rest, Did::Other),
            },
            Opt::Social => {
                if let Some(camp) = m.homeward(obs) {
                    m.cause.rule = Rule::WalkToCamp;
                    let a = m.step_towards(obs, view, camp, rng, wade, Why::Roost);
                    return (a, Did::Other);
                }
                (m.idle_social(obs, view, rng, false, false), Did::Other)
            }
            Opt::Night => {
                if let Some(a) = m.go_to_cry(obs, view, None) {
                    return (a, Did::Other);
                }
                if view.at(0, 0).is_some_and(|c| c.water)
                    && let Some(d) = Dir::ALL.into_iter().find(|d| view.dry(*d))
                {
                    m.cause.rule = Rule::LeaveWater;
                    return (Action::Move(d), Did::Other);
                }
                let a = m.night_settle(obs, view, rng, wade, air, false);
                let did = if a == Action::Sleep { Did::Sleep } else { Did::Other };
                (a, did)
            }
        }
    }
}

impl Brain for BrainV1 {
    fn describe(&self) -> BrainInfo {
        BrainInfo { name: NAME.into(), version: VERSION, deterministic: true }
    }

    fn number_defs(&self) -> &'static [NumberDef] {
        numbers::NUMBERS.as_slice()
    }

    fn set_numbers(&mut self, overrides: &[Override]) -> Result<(), BrainError> {
        let (own, v0): (Vec<Override>, Vec<Override>) =
            overrides.iter().cloned().partition(|o| genesis_core::numbers::find(numbers::OWN, &o.name).is_some());
        self.v0_numbers = BrainNumbers::apply(&v0).map_err(BrainError::Number)?;
        self.numbers = V1Numbers::apply(&own).map_err(BrainError::Number)?;
        Ok(())
    }

    fn decide_batch(&mut self, tick: Tick, observations: &[Observation]) -> Vec<Decision> {
        self.decide_batch_explained(tick, observations).0
    }

    fn decide_batch_explained(&mut self, tick: Tick, observations: &[Observation]) -> (Vec<Decision>, Vec<Cause>) {
        let alive: std::collections::BTreeSet<EntityId> = observations.iter().map(|o| o.agent).collect();
        self.minds.retain(|id, _| alive.contains(id));
        let (v0n, n) = (self.v0_numbers, self.numbers);
        let mut causes = Vec::with_capacity(observations.len());
        let decisions = observations
            .iter()
            .map(|obs| {
                let mut rng = stream(self.seed, self.salt, Subsystem::Brain, obs.agent.0, tick);
                let mind = self.minds.entry(obs.agent).or_insert_with(|| MindV1::new(&n));
                let (action, cause) = mind.decide(obs, &mut rng, (self.seed, self.salt), &v0n, &n);
                causes.push(cause);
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

    fn restore(&mut self, checkpoint: &[u8]) -> Result<(), BrainError> {
        let (head, rest): (CheckpointHead, &[u8]) =
            postcard::take_from_bytes(checkpoint).map_err(|e| BrainError::BadCheckpoint(e.to_string()))?;
        if head.name != NAME || head.version != VERSION {
            return Err(BrainError::WrongBrain(format!("{} v{}", head.name, head.version)));
        }
        self.minds = postcard::from_bytes(rest).map_err(|e| BrainError::BadCheckpoint(e.to_string()))?;
        Ok(())
    }

    fn memory_summary(&self, agent: EntityId) -> Option<MemorySummary> {
        self.minds.get(&agent).map(|m| m.v0.summary(&self.v0_numbers))
    }
}

#[cfg(test)]
mod tests;
