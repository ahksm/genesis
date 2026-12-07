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
pub mod numbers;

use crate::v0::{BrainNumbers, FoodPlace, Mind, View, Why};
use crate::{Brain, BrainError, BrainInfo, Cause, Drive, MemorySummary, Need, Rule};
use drive::{FULL, Levels, consume, discount, drifted, idx, interocept, term};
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
const VERSION: u32 = 1;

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
}

impl Opt {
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
        }
    }

    /// Its target names one place (a remembered one): another place is
    /// another option. The others go where their motor takes them.
    fn placed(self) -> bool {
        matches!(self, Opt::GoToWater | Opt::GoToFood)
    }
}

/// An option valued at this decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Valued {
    pub opt: Opt,
    pub target: Option<(i32, i32)>,
    /// Drive units.
    pub value: i64,
    /// The variable it serves most.
    pub need: Need,
}

/// The option under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Current {
    opt: Opt,
    target: Option<(i32, i32)>,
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
    drink: i64,
    snow: i64,
    sleep: i64,
}

impl Model {
    fn new(n: &V1Numbers) -> Self {
        Self {
            thirst_drift: n.prior_thirst_drift,
            hunger_drift: n.prior_hunger_drift,
            fatigue_drift: 0,
            drink: n.prior_drink,
            snow: n.prior_snow,
            sleep: n.prior_sleep,
        }
    }

    fn drift(&self) -> Levels {
        let mut d = [0; 7];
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
}

/// One agent's mind: brain v0's memory and motor, and the drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct MindV1 {
    v0: Mind,
    model: Model,
    current: Option<Current>,
    /// The body at the decision before, and what it did then.
    last: Option<(Levels, Did, bool)>,
    /// The drive now, and the reward of the last tick (its reduction).
    drive: i64,
    reward: i64,
}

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

    /// The drive of an agent at its last decision, and the reward of that
    /// tick (for tests and the observer).
    pub fn drive_of(&self, agent: EntityId) -> Option<(i64, i64)> {
        self.minds.get(&agent).map(|m| (m.drive, m.reward))
    }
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
        Self { v0: Mind::default(), model: Model::new(n), current: None, last: None, drive: 0, reward: 0 }
    }

    /// Learns the body's rates from the change since the last decision.
    fn learn(&mut self, now: &Levels, asleep: bool, n: &V1Numbers) {
        let Some((before, did, was_asleep)) = self.last else { return };
        let s = n.learn_shift;
        let avg = |v: &mut i64, sample: i64| *v += (sample - *v) >> s;
        let (t, h, f) = (idx(Need::Thirst), idx(Need::Hunger), idx(Need::Fatigue));
        let m = &mut self.model;
        match did {
            // A drink that did not reach the bottom of the scale tells its relief.
            Did::Drink if now[t] > 0 => avg(&mut m.drink, before[t] - now[t] + m.thirst_drift),
            Did::Snow if now[t] > 0 => avg(&mut m.snow, before[t] - now[t] + m.thirst_drift),
            Did::Drink | Did::Snow => {}
            _ if now[t] >= before[t] => avg(&mut m.thirst_drift, now[t] - before[t]),
            _ => {}
        }
        if did != Did::Eat && now[h] >= before[h] {
            avg(&mut m.hunger_drift, now[h] - before[h]);
        }
        if was_asleep && asleep {
            if now[f] > 0 {
                avg(&mut m.sleep, before[f] - now[f]);
            }
        } else if !was_asleep && !asleep && now[f] >= before[f] {
            avg(&mut m.fatigue_drift, now[f] - before[f]);
        }
    }

    /// The cost of `steps` steps for a body in this state.
    fn effort(steps: i64, l: &Levels, n: &V1Numbers) -> i64 {
        steps * (n.effort_step + Self::illness(l, n))
    }

    /// What pain and malaise add to the cost of moving.
    fn illness(l: &Levels, n: &V1Numbers) -> i64 {
        let ill = (l[idx(Need::Pain)] + l[idx(Need::Malaise)]) / 1000;
        n.illness_cost * ill.min(1000) / 1000
    }

    /// The value of walking `steps` (in `ticks`) and then consuming:
    /// `need` lowered by `per_tick` for at most `most` ticks.
    #[allow(clippy::too_many_arguments)]
    fn walk_and_consume(
        &self,
        l: &Levels,
        steps: i64,
        ticks: i64,
        need: Need,
        per_tick: i64,
        most: i64,
        n: &V1Numbers,
    ) -> i64 {
        let drift = self.model.drift();
        let arrive = drifted(l, &drift, ticks);
        let (gain, eat) = consume(&arrive, need, per_tick, most, &drift, n);
        if eat == 0 {
            return i64::MIN;
        }
        discount(gain, ticks, n) - Self::effort(steps, l, n) - n.time_cost * (ticks + eat)
    }

    /// The value of a thermal option: it expects the deviation of `need`
    /// to fall by the thermal relief within the thermal time, after a walk.
    fn thermal(&self, l: &Levels, need: Need, steps: i64, ticks: i64, n: &V1Numbers) -> i64 {
        let x = l[idx(need)];
        if x == 0 {
            return i64::MIN;
        }
        let w = n.weight[idx(need)];
        let gain = term(w, x, n.exponent) - term(w, x - x * n.thermal_relief / 1000, n.exponent);
        discount(gain, ticks, n) - Self::effort(steps, l, n) - n.time_cost * n.thermal_time
    }

    /// The value of sleeping from now on (`onset`: it lies down first).
    fn sleep_value(&self, l: &Levels, onset: bool, n: &V1Numbers) -> i64 {
        let (gain, ticks) = consume(l, Need::Fatigue, self.model.sleep, FULL, &self.model.drift(), n);
        if ticks == 0 {
            return i64::MIN;
        }
        gain - n.time_cost * (ticks + if onset { n.sleep_onset } else { 0 })
    }

    /// Every option it can take now, valued. Options not worth anything
    /// (a meal it would not take a bite of) are left out; the baseline
    /// options (rest, company, the night, sleeping on at night) always
    /// stay.
    fn options(&mut self, obs: &Observation, view: &View<'_>, l: &Levels, n: &V1Numbers) -> Vec<Valued> {
        let mut out = Vec::new();
        let mut push = |opt: Opt, target: Option<(i32, i32)>, value: i64, need: Need| {
            if value > i64::MIN {
                out.push(Valued { opt, target, value, need });
            }
        };
        let night = obs.light < NIGHT;
        let m = &self.v0;
        let tick = obs.tick;

        // Within reach: no walk.
        if !obs.asleep {
            let water = view.water_near();
            let bad = m.bad_water_at((obs.x, obs.y), 0, tick);
            if water {
                let v = self.walk_and_consume(l, 0, 0, Need::Thirst, self.model.drink, FULL, n);
                push(Opt::DrinkHere, None, v.saturating_sub(if bad { n.bad_water_cost } else { 0 }), Need::Thirst);
            } else if view.at(0, 0).is_some_and(|c| c.snow) && m.water.is_empty() {
                let v = self.walk_and_consume(l, 0, 0, Need::Thirst, self.model.snow, FULL, n);
                push(Opt::DrinkHere, None, v, Need::Thirst);
            }
            if let Some(c) = view.at(0, 0).filter(|c| c.food > 0 && !m.avoids(c.species)) {
                let v =
                    self.walk_and_consume(l, 0, 0, Need::Hunger, i64::from(m.taste(c.species)), i64::from(c.food), n);
                push(Opt::EatHere, None, v, Need::Hunger);
            }
        }

        // Remembered water: the best place.
        let mut best: Option<((i32, i32), i64)> = None;
        for k in m.water.keys() {
            let (steps, ticks) = way(m, obs, *k);
            if steps <= 1 || m.shuns(*k, tick) {
                continue;
            }
            let mut v = self.walk_and_consume(l, steps, ticks, Need::Thirst, self.model.drink, FULL, n);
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

        // Remembered food: the best place (others may have eaten there
        // since a day: half of it expected).
        let mut best: Option<((i32, i32), i64)> = None;
        let mut last_species = (u16::MAX, 0);
        for (k, p) in &m.food {
            let FoodPlace { species, units, seen } = *p;
            let (steps, ticks) = way(m, obs, *k);
            if steps == 0 || m.shuns(*k, tick) {
                continue;
            }
            if last_species.0 != species {
                last_species = (species, i64::from(m.appeal(species)));
            }
            let bite = last_species.1;
            if bite == 0 {
                continue;
            }
            let units = if tick.saturating_sub(seen) > genesis_core::TICKS_PER_DAY { units.div_ceil(2) } else { units };
            let v = self.walk_and_consume(l, steps, ticks, Need::Hunger, bite, i64::from(units), n);
            if v > i64::MIN && best.is_none_or(|(_, b)| v > b) {
                best = Some((*k, v));
            }
        }
        if let Some((k, v)) = best {
            push(Opt::GoToFood, Some(k), v, Need::Hunger);
        }

        // Nothing known: look where it has not been lately (the hope of
        // finding it, times what it would be worth).
        let hope = |v: i64| if v == i64::MIN { v } else { v.max(0) * n.search_hope / 1000 };
        if m.water.is_empty() {
            let at = self.search_target(obs, true);
            let (steps, ticks) = at.map_or((0, 0), |t| way(&self.v0, obs, t));
            let gain = self.walk_and_consume(l, 0, ticks, Need::Thirst, self.model.drink, FULL, n);
            let v = hope(gain.saturating_add(n.time_cost * ticks));
            if v > i64::MIN {
                push(Opt::SearchWater, at, v - Self::effort(steps, l, n) - n.time_cost * ticks, Need::Thirst);
            }
        }
        if self.v0.food.is_empty() {
            let at = self.search_target(obs, false);
            let (steps, ticks) = at.map_or((0, 0), |t| way(&self.v0, obs, t));
            let bite = i64::from(self.v0.n.taste_prior);
            let gain = self.walk_and_consume(l, 0, ticks, Need::Hunger, bite, FULL, n);
            let v = hope(gain.saturating_add(n.time_cost * ticks));
            if v > i64::MIN {
                push(Opt::SearchFood, at, v - Self::effort(steps, l, n) - n.time_cost * ticks, Need::Hunger);
            }
        }

        // Sleep. At night the night routine (v0's) is how it lies down;
        // asleep at night the dark keeps it asleep as in v0.
        let rest_need = drive::dominant(l, n);
        match (obs.asleep, night) {
            (true, true) => push(Opt::KeepSleeping, None, self.sleep_value(l, false, n).max(0), Need::Fatigue),
            (true, false) => push(Opt::KeepSleeping, None, self.sleep_value(l, false, n), Need::Fatigue),
            (false, true) => push(Opt::Night, None, self.sleep_value(l, true, n).max(0), Need::Fatigue),
            (false, false) => push(Opt::Sleep, None, self.sleep_value(l, true, n), Need::Fatigue),
        }

        // Heat and cold.
        if l[idx(Need::Heat)] > 0 {
            let (steps, ticks) = self.cool_place(obs, view, n).map_or((0, 0), |t| way(&self.v0, obs, t));
            push(Opt::SeekCool, None, self.thermal(l, Need::Heat, steps, ticks, n), Need::Heat);
        }
        if l[idx(Need::Cold)] > 0 {
            let (steps, ticks) = obs
                .others
                .iter()
                .map(|o| (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy)))
                .map(|p| way(&self.v0, obs, p))
                .min()
                .map_or((0, 0), |(s, t)| ((s - 1).max(0), (t - 1).max(0)));
            push(Opt::WarmUp, None, self.thermal(l, Need::Cold, steps, ticks, n), Need::Cold);
        }

        // The baseline by day: rest, or keep with the others (asleep, they
        // mean waking up). At night the night routine is the baseline.
        if !night {
            push(Opt::Rest, None, 0, rest_need);
            push(Opt::Social, None, n.company - Self::illness(l, n), rest_need);
        }
        out
    }

    /// A place to look for water (`water`) or food: v0's choice of an
    /// unseen region, any distance from the camp (the walk's cost decides).
    fn search_target(&mut self, obs: &Observation, water: bool) -> Option<(i32, i32)> {
        let m = &mut self.v0;
        if let Some(r) = m.roam.filter(|r| (r.0 - obs.x).abs().max((r.1 - obs.y).abs()) > 2) {
            return Some(r);
        }
        let critical = m.critical;
        m.critical = true;
        let t = if water { m.unseen_region(obs, true) } else { m.explore_target(obs) };
        m.critical = critical;
        t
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
        let same = |o: &Valued, c: &Current| o.opt == c.opt && (!o.opt.placed() || o.target == c.target);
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
        let deviation = (l[idx(best.need)] / 1000).clamp(0, 1000) as u16;
        self.current = Some(Current {
            opt: best.opt,
            target: best.target,
            since: tick,
            drive: Drive::Homeostatic { need: best.need, deviation, value: points(best.value), margin: points(margin) },
            instead: runner.map_or(Rule::Unknown, |r| r.opt.rule()),
        });
        best
    }

    fn decide(&mut self, obs: &Observation, rng: &mut Stream, v0n: &BrainNumbers, n: &V1Numbers) -> (Action, Cause) {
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
        let l = interocept(obs, n);
        self.learn(&l, obs.asleep, n);
        let d = drive::drive(&l, n);
        self.reward = self.drive - d;
        self.drive = d;
        let (action, cause, did) = self.act(obs, &view, rng, air, &l, n);
        self.last = Some((l, did, obs.asleep));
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
        // The choice: the option's rule (or v0's rule for what v0's code
        // did as the motor of company and the night), the drive, and the
        // runner-up.
        let legacy_motor = matches!(chosen.opt, Opt::Social | Opt::Night) && cause.rule != Rule::Unknown;
        if !legacy_motor && cause.rule != Rule::GiveUpTarget {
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
        if matches!(action, Action::Sleep) && !obs.asleep {
            // Lying down ends the option: asleep, it is valued anew.
            self.current = None;
        }
        self.note_feed(obs, view, action, cause, did)
    }

    fn note_feed(&mut self, obs: &Observation, view: &View<'_>, a: Action, c: Cause, did: Did) -> (Action, Cause, Did) {
        if let Action::Feed(child) = a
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
                Some(t) if t != (obs.x, obs.y) => {
                    (self.v0.step_towards(obs, view, t, rng, true, Why::Cool), Did::Other)
                }
                _ => (Action::Rest, Did::Other),
            },
            Opt::WarmUp => {
                if view.at(0, 0).is_some_and(|c| c.water)
                    && let Some(d) = Dir::ALL.into_iter().find(|d| view.dry(*d))
                {
                    return (Action::Move(d), Did::Other);
                }
                (m.idle_social(obs, view, rng, true, false), Did::Other)
            }
            Opt::Rest => (Action::Rest, Did::Other),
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
                let (action, cause) = mind.decide(obs, &mut rng, &v0n, &n);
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
