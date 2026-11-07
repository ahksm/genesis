//! Brain v0: drives plus an associative memory of places.
//!
//! Each agent has three drives (thirst, hunger, fatigue) and remembers
//! where it saw water and food. The strongest drive picks a goal; the
//! agent walks to the nearest remembered place that serves it, or
//! explores when it knows none. Memory fades: old places are forgotten
//! first. There is no learning of skills yet; that comes with brain v1.
//!
//! Everything is integer arithmetic with keyed random streams, so the
//! brain is deterministic and a resumed run decides exactly like an
//! uninterrupted one.

use crate::{Brain, BrainError, BrainInfo, MemorySummary};
use genesis_core::rng::{Stream, Subsystem, below, chance, stream};
use genesis_core::{Action, CellObs, Decision, Dir, EntityId, Observation, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const NAME: &str = "genesis.brain.v0.associative";
const VERSION: u32 = 1;
/// Water places remembered per agent. Kept apart from food so that a
/// field of berries cannot push the way to water out of memory.
const WATER_LIMIT: usize = 48;
/// Food places remembered per agent.
const FOOD_LIMIT: usize = 192;
/// Food places noted per glance (the richest ones).
const FOOD_PER_GLANCE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Goal {
    None,
    Drink,
    Eat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Place {
    food: u16,
    water: bool,
    seen: Tick,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Mind {
    places: BTreeMap<(i32, i32), Place>,
    heading: Option<Dir>,
    goal: Goal,
}

impl Default for Mind {
    fn default() -> Self {
        Self { places: BTreeMap::new(), heading: None, goal: Goal::None }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainV0 {
    seed: u64,
    salt: u64,
    minds: BTreeMap<EntityId, Mind>,
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    name: String,
    version: u32,
    minds: BTreeMap<EntityId, Mind>,
}

impl BrainV0 {
    /// `seed` and `salt` key the brain's own random streams.
    pub fn new(seed: u64, salt: u64) -> Self {
        Self { seed, salt, minds: BTreeMap::new() }
    }

    /// Places an agent remembers (for tests and the observer).
    pub fn remembered_places(&self, agent: EntityId) -> usize {
        self.minds.get(&agent).map_or(0, |m| m.places.len())
    }
}

fn cell(obs: &Observation, dx: i32, dy: i32) -> Option<&CellObs> {
    // Cells come row by row; a linear scan over at most 33 × 33 is cheap.
    obs.cells.iter().find(|c| i32::from(c.dx) == dx && i32::from(c.dy) == dy)
}

fn passable(obs: &Observation, dir: Dir) -> bool {
    let (dx, dy) = dir.delta();
    cell(obs, dx, dy).is_some_and(|c| !c.water)
}

fn chebyshev(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    (ax - bx).abs().max((ay - by).abs())
}

impl Mind {
    fn remember(&mut self, obs: &Observation) {
        if obs.cells.is_empty() {
            return;
        }
        let r = obs.cells.iter().map(|c| i32::from(c.dx).abs()).max().unwrap_or(0);
        // Refresh what is in sight: forget eaten food, update amounts.
        let in_view: Vec<(i32, i32)> = self
            .places
            .range((obs.x - r, i32::MIN)..=(obs.x + r, i32::MAX))
            .filter(|((_, y), _)| (y - obs.y).abs() <= r)
            .map(|(k, _)| *k)
            .collect();
        for key in in_view {
            let Some(c) = cell(obs, key.0 - obs.x, key.1 - obs.y) else { continue };
            if c.water || c.food > 0 {
                self.places.insert(key, Place { food: c.food, water: c.water, seen: obs.tick });
            } else {
                self.places.remove(&key);
            }
        }
        // Note the nearest water and the richest food in sight.
        let nearest_water = obs
            .cells
            .iter()
            .filter(|c| c.water)
            .min_by_key(|c| (i32::from(c.dx).abs().max(i32::from(c.dy).abs()), c.dy, c.dx));
        let mut food: Vec<&CellObs> = obs.cells.iter().filter(|c| c.food > 0 && !c.water).collect();
        food.sort_by_key(|c| (core::cmp::Reverse(c.food), c.dy, c.dx));
        for c in nearest_water.into_iter().chain(food.into_iter().take(FOOD_PER_GLANCE)) {
            let key = (obs.x + i32::from(c.dx), obs.y + i32::from(c.dy));
            self.places.insert(key, Place { food: c.food, water: c.water, seen: obs.tick });
        }
        for (water, limit) in [(true, WATER_LIMIT), (false, FOOD_LIMIT)] {
            while self.places.values().filter(|p| p.water == water).count() > limit {
                let oldest = self
                    .places
                    .iter()
                    .filter(|(_, p)| p.water == water)
                    .min_by_key(|(k, p)| (p.seen, **k))
                    .map(|(k, _)| *k);
                if let Some(k) = oldest {
                    self.places.remove(&k);
                }
            }
        }
    }

    fn nearest(&self, obs: &Observation, want: impl Fn(&Place) -> bool) -> Option<(i32, i32)> {
        self.places
            .iter()
            .filter(|(_, p)| want(p))
            .min_by_key(|((x, y), _)| (chebyshev(*x, *y, obs.x, obs.y), *y, *x))
            .map(|(k, _)| *k)
    }

    fn step_towards(&mut self, obs: &Observation, target: (i32, i32), rng: &mut Stream) -> Action {
        let Some(dir) = Dir::towards(target.0 - obs.x, target.1 - obs.y) else { return Action::Idle };
        if !chance(rng, 100) {
            for turn in [0, 1, -1, 2, -2] {
                let d = dir.turn(turn);
                if passable(obs, d) {
                    self.heading = Some(d);
                    return Action::Move(d);
                }
            }
        }
        self.wander(obs, rng, 1000)
    }

    /// Walks on in the same direction most of the time, turning at
    /// obstacles. `move_per_mille` is the chance to move at all.
    fn wander(&mut self, obs: &Observation, rng: &mut Stream, move_per_mille: u32) -> Action {
        if !chance(rng, move_per_mille) {
            return Action::Idle;
        }
        if let Some(h) = self.heading
            && chance(rng, 800)
            && passable(obs, h)
        {
            return Action::Move(h);
        }
        let open: Vec<Dir> = Dir::ALL.into_iter().filter(|d| passable(obs, *d)).collect();
        if open.is_empty() {
            return Action::Idle;
        }
        let d = open[below(rng, open.len() as u32) as usize];
        self.heading = Some(d);
        Action::Move(d)
    }

    fn decide(&mut self, obs: &Observation, rng: &mut Stream) -> Action {
        self.remember(obs);

        if obs.asleep {
            let rested = obs.energy >= 950_000;
            // Waking up with no strength left only leads to collapsing again.
            let emergency = (obs.thirst >= 900_000 || obs.hunger >= 950_000) && obs.energy >= 300_000;
            return if rested || emergency { Action::Idle } else { Action::Sleep };
        }

        // Goals hold until the need is well satisfied (hysteresis).
        match self.goal {
            Goal::Drink if obs.thirst < 50_000 => self.goal = Goal::None,
            Goal::Eat if obs.hunger < 60_000 => self.goal = Goal::None,
            _ => {}
        }
        if self.goal == Goal::Eat && obs.thirst >= 700_000 {
            self.goal = Goal::Drink;
        }
        if self.goal == Goal::None {
            if obs.thirst >= 400_000 {
                self.goal = Goal::Drink;
            } else if obs.hunger >= 350_000 {
                self.goal = Goal::Eat;
            }
        }

        // What is within reach costs no walking, even when tired.
        let water_near = (-1..=1).any(|dy| (-1..=1).any(|dx| cell(obs, dx, dy).is_some_and(|c| c.water)));
        let food_here = cell(obs, 0, 0).is_some_and(|c| c.food > 0);
        match self.goal {
            Goal::Drink if water_near => return Action::Drink,
            Goal::Eat if food_here => return Action::Eat,
            _ => {}
        }
        if obs.energy < 150_000 || (self.goal == Goal::None && obs.energy < 250_000) {
            return Action::Sleep;
        }

        match self.goal {
            Goal::Drink => match self.nearest(obs, |p| p.water) {
                Some(t) => self.step_towards(obs, t, rng),
                None => self.wander(obs, rng, 1000),
            },
            Goal::Eat => match self.nearest(obs, |p| p.food > 0 && !p.water) {
                Some(t) => self.step_towards(obs, t, rng),
                None => self.wander(obs, rng, 1000),
            },
            Goal::None => self.wander(obs, rng, 400),
        }
    }
}

impl Brain for BrainV0 {
    fn describe(&self) -> BrainInfo {
        BrainInfo { name: NAME.into(), version: VERSION, deterministic: true }
    }

    fn decide_batch(&mut self, tick: Tick, observations: &[Observation]) -> Vec<Decision> {
        // Forget the dead.
        let alive: std::collections::BTreeSet<EntityId> = observations.iter().map(|o| o.agent).collect();
        self.minds.retain(|id, _| alive.contains(id));

        observations
            .iter()
            .map(|obs| {
                let mut rng = stream(self.seed, self.salt, Subsystem::Brain, obs.agent.0, tick);
                let mind = self.minds.entry(obs.agent).or_default();
                Decision { agent: obs.agent, action: mind.decide(obs, &mut rng) }
            })
            .collect()
    }

    fn checkpoint(&self) -> Vec<u8> {
        let cp = Checkpoint { name: NAME.into(), version: VERSION, minds: self.minds.clone() };
        postcard::to_allocvec(&cp).expect("checkpoint serializes")
    }

    fn memory_summary(&self, agent: EntityId) -> Option<MemorySummary> {
        let mind = self.minds.get(&agent)?;
        let water = mind.places.values().filter(|p| p.water).count() as u32;
        Some(MemorySummary { water_places: water, food_places: mind.places.len() as u32 - water })
    }

    fn restore(&mut self, checkpoint: &[u8]) -> Result<(), BrainError> {
        let cp: Checkpoint = postcard::from_bytes(checkpoint).map_err(|e| BrainError::BadCheckpoint(e.to_string()))?;
        if cp.name != NAME || cp.version != VERSION {
            return Err(BrainError::WrongBrain(format!("{} v{}", cp.name, cp.version)));
        }
        self.minds = cp.minds;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_core::{EventKind, TICKS_PER_DAY, TickInputs, World, WorldConfig};

    fn run(seed: u64, ticks: u64) -> (World, BrainV0, Vec<genesis_core::Event>) {
        let (mut world, mut events) = World::genesis(WorldConfig::mvp(seed)).unwrap();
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
}
