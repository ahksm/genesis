//! Brain v0: innate drives plus memory of places, foods and company.
//!
//! Drives: thirst, hunger, fatigue, cold, heat, and a sleep pressure that
//! follows the light (sleep at night, be awake by day). The strongest
//! drive picks a goal. Memory: water places (forgotten when seen dry),
//! food places with species, amount and when they were seen, a coarse map
//! of the land in 8 × 8 regions (when seen, food and food plants there),
//! where other agents were last seen, and a home place (where the agent
//! last fell asleep). The agent learns how much a bite of each species
//! relieves hunger (an integer running average of what it felt after
//! eating) and comes to prefer rich foods.
//!
//! Nothing about the world is innate: which plants are food, where water
//! is, that seasons exist. The innate package is listed in
//! `docs/living-world.md` («Врождённое у агентов»).
//!
//! Everything is integer arithmetic with keyed random streams, so the
//! brain is deterministic and a resumed run decides exactly like an
//! uninterrupted one.

use crate::{Brain, BrainError, BrainInfo, FoodValue, MemorySummary};
use genesis_core::rng::{Stream, Subsystem, below, chance, stream};
use genesis_core::{Action, CellObs, Decision, Dir, EntityId, NO_SPECIES, Observation, TICKS_PER_DAY, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const NAME: &str = "genesis.brain.v0.associative";
/// 3: drives for cold, heat and night sleep; water memory that notices
/// drying; food memory by species with a learned value; a coarse map;
/// home place; huddling. 2: the living world (wading, changing water,
/// plant species, snow).
const VERSION: u32 = 3;

// Innate package: what the drives react to. Needs use the 0..=1 000 000
// scale of the observation, temperatures deci-°C.

/// Felt temperature below which the agent feels cold.
const FEEL_COLD: i16 = 150;
/// Felt temperature above which the agent feels hot.
const FEEL_HOT: i16 = 280;
/// Light below which it is night for the agent.
const NIGHT: u16 = 300;
/// Light of the sun in which shade helps.
const SUN: u16 = 600;
/// Core temperature below which the agent seeks warmth before sleep.
const CORE_CHILLED: i16 = 362;
/// Core temperature that wakes a sleeper.
const CORE_FREEZING: i16 = 354;
/// Core temperature above which the agent shelters from heat.
const CORE_HOT: i16 = 378;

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

// Memory sizes and ranges.

/// Water places remembered per agent. Kept apart from food so that a
/// field of berries cannot push the way to water out of memory.
const WATER_LIMIT: usize = 64;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Goal {
    Drink,
    Eat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct FoodPlace {
    species: u16,
    units: u16,
    seen: Tick,
}

/// What the agent learned about one species.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Taste {
    species: u16,
    /// Hunger relief per bite, running average.
    value: u32,
    bites: u32,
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
struct Bite {
    species: u16,
    hunger: u32,
}

/// What a walk is for: what to forget if the target cannot be reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Food,
    Water,
    Roam,
    /// A sleeping place or someone seen there: forgotten together.
    Roost,
    Company,
}

/// Following an obstacle on the way to a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Follow {
    heading: Dir,
    /// +1: the obstacle is on the right; −1: on the left.
    side: i8,
    /// Distance to the target when the obstacle was met.
    from: i32,
}

/// The walk to the current target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Nav {
    target: (i32, i32),
    /// Closest the agent came, and when.
    best: i32,
    since: Tick,
    follow: Option<Follow>,
}

/// Map edges seen so far: the first and last column and row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Edges {
    min_x: Option<i32>,
    min_y: Option<i32>,
    max_x: Option<i32>,
    max_y: Option<i32>,
}

impl Edges {
    fn inside(&self, x: i32, y: i32) -> bool {
        self.min_x.is_none_or(|v| x >= v)
            && self.min_y.is_none_or(|v| y >= v)
            && self.max_x.is_none_or(|v| x <= v)
            && self.max_y.is_none_or(|v| y <= v)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Mind {
    water: BTreeMap<(i32, i32), Tick>,
    food: BTreeMap<(i32, i32), FoodPlace>,
    tastes: Vec<Taste>,
    regions: BTreeMap<(i32, i32), Region>,
    edges: Edges,
    company: BTreeMap<EntityId, Seen>,
    home: Option<(i32, i32)>,
    heading: Option<Dir>,
    goal: Option<Goal>,
    /// Where the agent is walking to explore.
    roam: Option<(i32, i32)>,
    nav: Option<Nav>,
    bite: Option<Bite>,
    /// Remembered water places later seen dry.
    dried: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrainV0 {
    seed: u64,
    salt: u64,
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
        Self { seed, salt, minds: BTreeMap::new() }
    }

    #[doc(hidden)]
    pub fn debug_mind(&self, agent: EntityId) -> String {
        let Some(m) = self.minds.get(&agent) else { return "-".into() };
        format!(
            "goal {:?} roam {:?} home {:?} water {} food {} regions {} tastes {:?}",
            m.goal,
            m.roam,
            m.home,
            m.water.len(),
            m.food.len(),
            m.regions.len(),
            m.tastes.iter().map(|t| (t.species, t.value, t.bites)).collect::<Vec<_>>()
        )
    }

    /// Places an agent remembers (for tests and the observer).
    pub fn remembered_places(&self, agent: EntityId) -> usize {
        self.minds.get(&agent).map_or(0, |m| m.water.len() + m.food.len())
    }
}

/// The cells in sight, indexed by offset.
struct View<'a> {
    cells: &'a [CellObs],
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
}

impl<'a> View<'a> {
    fn new(obs: &'a Observation) -> Self {
        let cells = obs.cells.as_slice();
        let (Some(first), Some(last)) = (cells.first(), cells.last()) else {
            return Self { cells, x0: 0, y0: 0, w: 0, h: 0 };
        };
        let (x0, y0) = (i32::from(first.dx), i32::from(first.dy));
        let (w, h) = (i32::from(last.dx) - x0 + 1, i32::from(last.dy) - y0 + 1);
        // Cells come row by row over a rectangle (the square cut by the map edges).
        debug_assert_eq!((w * h) as usize, cells.len());
        Self { cells, x0, y0, w, h }
    }

    fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    fn at(&self, dx: i32, dy: i32) -> Option<&'a CellObs> {
        let (i, j) = (dx - self.x0, dy - self.y0);
        if i < 0 || j < 0 || i >= self.w || j >= self.h {
            return None;
        }
        self.cells.get((j * self.w + i) as usize)
    }

    fn dir(&self, d: Dir) -> Option<&'a CellObs> {
        let (dx, dy) = d.delta();
        self.at(dx, dy)
    }

    /// Passable without wading.
    fn dry(&self, d: Dir) -> bool {
        self.dir(d).is_some_and(|c| c.passable() && !c.water)
    }

    fn passable(&self, d: Dir) -> bool {
        self.dir(d).is_some_and(|c| c.passable())
    }

    fn water_near(&self) -> bool {
        (-1..=1).any(|dy| (-1..=1).any(|dx| self.at(dx, dy).is_some_and(|c| c.drinkable())))
    }
}

fn chebyshev(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    (ax - bx).abs().max((ay - by).abs())
}

fn region_of(x: i32, y: i32) -> (i32, i32) {
    (x.div_euclid(REGION), y.div_euclid(REGION))
}

fn region_center(r: (i32, i32)) -> (i32, i32) {
    (r.0 * REGION + REGION / 2, r.1 * REGION + REGION / 2)
}

fn reach(dx: i8, dy: i8) -> i32 {
    i32::from(dx).abs().max(i32::from(dy).abs())
}

impl Mind {
    /// Learned hunger relief of a bite of `species`, or the innate guess.
    fn taste(&self, species: u16) -> u32 {
        self.tastes.iter().find(|t| t.species == species).map_or(TASTE_PRIOR, |t| t.value)
    }

    /// The species was seen bearing food at least once.
    fn known_food(&self, species: u16) -> bool {
        self.tastes.iter().any(|t| t.species == species)
    }

    fn note_species(&mut self, species: u16) {
        if species != NO_SPECIES && !self.known_food(species) {
            let at = self.tastes.partition_point(|t| t.species < species);
            self.tastes.insert(at, Taste { species, value: TASTE_PRIOR, bites: 0 });
        }
    }

    /// Learns from the bite of the last tick: how much hunger went away.
    fn learn(&mut self, obs: &Observation) {
        let Some(bite) = self.bite.take() else { return };
        if bite.hunger < TASTE_MIN_HUNGER {
            return;
        }
        let gain = bite.hunger.saturating_sub(obs.hunger);
        self.note_species(bite.species);
        if let Some(t) = self.tastes.iter_mut().find(|t| t.species == bite.species) {
            let n = t.bites.min(TASTE_WINDOW - 1);
            t.value = ((u64::from(t.value) * u64::from(n) + u64::from(gain)) / u64::from(n + 1)) as u32;
            t.bites += 1;
        }
    }

    fn worth(&self, species: u16, units: u16) -> u64 {
        u64::from(self.taste(species)) * u64::from(u32::from(units).min(UNITS_COUNTED))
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
        self.note_edges(obs, view);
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
        // Refresh remembered food in sight; eaten-bare places are forgotten.
        let keys: Vec<(i32, i32)> =
            self.food.range((x0, i32::MIN)..=(x1, i32::MAX)).map(|(k, _)| *k).filter(in_view).collect();
        for k in keys {
            let Some(c) = view.at(k.0 - obs.x, k.1 - obs.y) else { continue };
            if c.food > 0 {
                self.food.insert(k, FoodPlace { species: c.species, units: c.food, seen: t });
            } else {
                self.food.remove(&k);
            }
        }

        // Look around: the nearest water, the most valuable food, and
        // what this region holds.
        // Nearest drinkable cell of each region in sight.
        let mut water: Vec<((i32, i32), i32, (i32, i32))> = Vec::new();
        let mut best: Vec<(u64, i32, i32)> = Vec::with_capacity(FOOD_PER_GLANCE + 1);
        let here = region_of(obs.x, obs.y);
        let (mut food, mut plants) = (0u64, 0u64);
        for c in view.cells {
            let (dx, dy) = (i32::from(c.dx), i32::from(c.dy));
            let (x, y) = (obs.x + dx, obs.y + dy);
            if c.drinkable() {
                let (r, d) = (region_of(x, y), dx.abs().max(dy.abs()));
                match water.iter_mut().find(|w| w.0 == r) {
                    Some(w) if d < w.1 => *w = (r, d, (x, y)),
                    Some(_) => {}
                    None => water.push((r, d, (x, y))),
                }
            }
            if c.food > 0 {
                self.note_species(c.species);
            }
            let mine = region_of(x, y) == here;
            if mine && c.species != NO_SPECIES && self.known_food(c.species) {
                plants += u64::from(self.taste(c.species));
            }
            if c.food > 0 && c.passable() {
                let w = self.worth(c.species, c.food);
                if mine {
                    food += w;
                }
                if best.len() < FOOD_PER_GLANCE || best.last().is_some_and(|b| w > b.0) {
                    let at = best.partition_point(|b| b.0 >= w);
                    best.insert(at, (w, x, y));
                    best.truncate(FOOD_PER_GLANCE);
                }
            }
        }
        // One water place per region, so that the memory reaches far.
        for (r, _, k) in water {
            let others: Vec<(i32, i32)> = self
                .water
                .range((r.0 * REGION, i32::MIN)..=(r.0 * REGION + REGION - 1, i32::MAX))
                .map(|(p, _)| *p)
                .filter(|p| region_of(p.0, p.1) == r && *p != k)
                .collect();
            for p in others {
                self.water.remove(&p);
            }
            self.water.insert(k, t);
        }
        for (_, x, y) in best {
            if let Some(c) = view.at(x - obs.x, y - obs.y) {
                self.food.insert((x, y), FoodPlace { species: c.species, units: c.food, seen: t });
            }
        }
        self.regions.insert(here, Region { seen: t, food, plants });

        while self.water.len() > WATER_LIMIT {
            let oldest = self.water.iter().min_by_key(|(k, seen)| (**seen, **k)).map(|(k, _)| *k);
            if let Some(k) = oldest {
                self.water.remove(&k);
            }
        }
        while self.food.len() > FOOD_LIMIT {
            let worst = self
                .food
                .iter()
                .min_by_key(|(k, p)| (self.worth(p.species, p.units) / 4 + p.seen / 64, **k))
                .map(|(k, _)| *k);
            if let Some(k) = worst {
                self.food.remove(&k);
            }
        }
        while self.regions.len() > REGION_LIMIT {
            let oldest = self.regions.iter().min_by_key(|(k, r)| (r.seen, **k)).map(|(k, _)| *k);
            if let Some(k) = oldest {
                self.regions.remove(&k);
            }
        }
    }

    /// A view cut short shows where the map ends.
    fn note_edges(&mut self, obs: &Observation, view: &View<'_>) {
        let r = view.x0.abs().max(view.y0.abs()).max(view.x0 + view.w - 1).max(view.y0 + view.h - 1);
        if view.x0 > -r {
            self.edges.min_x = Some(obs.x + view.x0);
        }
        if view.y0 > -r {
            self.edges.min_y = Some(obs.y + view.y0);
        }
        if view.x0 + view.w - 1 < r {
            self.edges.max_x = Some(obs.x + view.x0 + view.w - 1);
        }
        if view.y0 + view.h - 1 < r {
            self.edges.max_y = Some(obs.y + view.y0 + view.h - 1);
        }
    }

    fn nearest_water(&self, obs: &Observation) -> Option<(i32, i32)> {
        self.water.keys().min_by_key(|(x, y)| (chebyshev(*x, *y, obs.x, obs.y), *y, *x)).copied()
    }

    /// The remembered food place most worth walking to.
    fn food_target(&self, obs: &Observation) -> Option<(i32, i32)> {
        self.food
            .iter()
            .map(|(k, p)| {
                let d = chebyshev(k.0, k.1, obs.x, obs.y);
                // Others may have eaten there since.
                let age = obs.tick.saturating_sub(p.seen);
                let units = if age > TICKS_PER_DAY { p.units.div_ceil(2) } else { p.units };
                let score = self.worth(p.species, units) * 16 / (d as u64 + 3);
                (score, *k)
            })
            .max_by_key(|(s, k)| (*s, core::cmp::Reverse(*k)))
            .map(|(_, k)| k)
    }

    /// The nearest region not seen for a day, to look for water.
    fn unseen_region(&self, obs: &Observation) -> Option<(i32, i32)> {
        let here = region_of(obs.x, obs.y);
        let mut best: Option<(i32, (i32, i32))> = None;
        for dy in -4..=4 {
            for dx in -4..=4 {
                let r = (here.0 + dx, here.1 + dy);
                let c = region_center(r);
                let recent = self.regions.get(&r).is_some_and(|g| obs.tick.saturating_sub(g.seen) < TICKS_PER_DAY);
                if r == here || recent || !self.edges.inside(c.0, c.1) {
                    continue;
                }
                let d = chebyshev(c.0, c.1, obs.x, obs.y);
                if best.is_none_or(|(bd, br)| (d, r) < (bd, br)) {
                    best = Some((d, r));
                }
            }
        }
        best.map(|(_, r)| region_center(r))
    }

    /// A region worth a look when no food is known: one with food plants
    /// not seen for a while, or one never seen.
    fn explore_target(&self, obs: &Observation) -> Option<(i32, i32)> {
        let here = region_of(obs.x, obs.y);
        let score = |r: (i32, i32), worth: u64| {
            let (cx, cy) = region_center(r);
            let d = chebyshev(cx, cy, obs.x, obs.y) / REGION;
            worth * 4 / (d as u64 + 2)
        };
        let mut best: Option<(u64, (i32, i32))> = None;
        let mut consider = |s: u64, r: (i32, i32)| {
            if s > 0 && best.is_none_or(|(b, br)| s > b || (s == b && r < br)) {
                best = Some((s, r));
            }
        };
        for (r, reg) in &self.regions {
            if *r == here {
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
                if !self.regions.contains_key(&r) && self.edges.inside(cx, cy) {
                    consider(score(r, UNSEEN_WORTH), r);
                }
            }
        }
        best.map(|(_, r)| region_center(r))
    }

    /// One step towards `target`: straight on where the way is open,
    /// else along the obstacle (keeping it on one side) until the way
    /// opens closer to the target. A target that comes no closer for a
    /// while is given up; what it was for (`why`) is then forgotten.
    fn step_towards(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        target: (i32, i32),
        rng: &mut Stream,
        wade: bool,
        why: Why,
    ) -> Action {
        let Some(direct) = Dir::towards(target.0 - obs.x, target.1 - obs.y) else { return Action::Rest };
        let d = chebyshev(target.0, target.1, obs.x, obs.y);
        let mut nav = match self.nav {
            Some(n) if n.target == target => n,
            _ => Nav { target, best: d, since: obs.tick, follow: None },
        };
        if d < nav.best {
            nav.best = d;
            nav.since = obs.tick;
        }
        if obs.tick.saturating_sub(nav.since) > GIVE_UP {
            self.nav = None;
            self.give_up(target, why, obs.tick);
            return self.wander(view, rng, 1000, wade);
        }
        let open = |dir: Dir| view.dry(dir) || (wade && view.passable(dir));
        if let Some(f) = nav.follow
            && !(d < f.from && open(direct))
        {
            for turn in [2, 1, 0, -1, -2, -3, 4] {
                let nd = f.heading.turn(turn * i32::from(f.side));
                if open(nd) {
                    nav.follow = Some(Follow { heading: nd, ..f });
                    self.nav = Some(nav);
                    self.heading = Some(nd);
                    return Action::Move(nd);
                }
            }
            self.nav = Some(nav);
            return Action::Rest;
        }
        nav.follow = None;
        for dry_only in [true, false] {
            for turn in [0, 1, -1] {
                let nd = direct.turn(turn);
                if if dry_only { view.dry(nd) } else { open(nd) } {
                    self.nav = Some(nav);
                    self.heading = Some(nd);
                    return Action::Move(nd);
                }
            }
        }
        // Blocked: follow the obstacle, on a side picked at random.
        let side = if chance(rng, 500) { 1 } else { -1 };
        for turn in [2, 1, 0, -1, -2, -3, 4] {
            let nd = direct.turn(turn * i32::from(side));
            if open(nd) {
                nav.follow = Some(Follow { heading: nd, side, from: d });
                self.nav = Some(nav);
                self.heading = Some(nd);
                return Action::Move(nd);
            }
        }
        self.nav = Some(nav);
        Action::Rest
    }

    /// Forgets a target that could not be reached.
    fn give_up(&mut self, target: (i32, i32), why: Why, tick: Tick) {
        match why {
            Why::Food => {
                self.food.remove(&target);
            }
            Why::Water => {
                self.water.remove(&target);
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
            Why::Company => {}
        }
    }

    /// Walks on in the same direction most of the time, turning at
    /// obstacles. `move_per_mille` is the chance to move at all.
    fn wander(&mut self, view: &View<'_>, rng: &mut Stream, move_per_mille: u32, wade: bool) -> Action {
        if !chance(rng, move_per_mille) {
            return Action::Rest;
        }
        if let Some(h) = self.heading
            && chance(rng, 800)
            && view.dry(h)
        {
            return Action::Move(h);
        }
        let mut open: Vec<Dir> = Dir::ALL.into_iter().filter(|d| view.dry(*d)).collect();
        if open.is_empty() && wade {
            open = Dir::ALL.into_iter().filter(|d| view.passable(*d)).collect();
        }
        if open.is_empty() {
            return Action::Rest;
        }
        let d = open[below(rng, open.len() as u32) as usize];
        self.heading = Some(d);
        Action::Move(d)
    }

    /// Water is found low down: with none known, walk downhill.
    fn downhill(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream) -> Action {
        let here = i32::from(obs.elevation);
        let lowest = Dir::ALL
            .into_iter()
            .filter(|d| view.passable(*d))
            .filter_map(|d| view.dir(d).map(|c| (i32::from(c.elevation), d)))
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

    fn fall_asleep(&mut self, obs: &Observation) -> Action {
        self.home = Some((obs.x, obs.y));
        self.goal = None;
        self.roam = None;
        Action::Sleep
    }

    fn sleeping(&self, obs: &Observation) -> Action {
        let need = (obs.thirst >= WAKE_THIRST || obs.hunger >= WAKE_HUNGER) && obs.energy >= ENERGY_NIGHT_GIVE_UP;
        if need || obs.core_temp <= CORE_FREEZING {
            return Action::Idle;
        }
        if obs.light < NIGHT || obs.energy < ENERGY_RESTED { Action::Sleep } else { Action::Idle }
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

    /// Food much better than what is underfoot, a few steps away.
    fn better_food_near(&self, view: &View<'_>, here: u32) -> bool {
        view.cells.iter().any(|c| {
            let d = reach(c.dx, c.dy);
            d > 0 && d <= 3 && c.food > 0 && c.passable() && self.taste(c.species) > here.saturating_mul(3)
        })
    }

    fn decide(&mut self, obs: &Observation, rng: &mut Stream) -> Action {
        let view = View::new(obs);
        self.learn(obs);
        self.remember(obs, &view);

        if obs.asleep {
            return self.sleeping(obs);
        }

        let night = obs.light < NIGHT;
        let cold = obs.felt_temp < FEEL_COLD;
        let hot = obs.felt_temp > FEEL_HOT && obs.light >= SUN;
        let wade = !cold;
        self.update_goal(obs, hot);

        // What is within reach costs no walking, even when tired.
        let drink = self.goal == Some(Goal::Drink) || obs.thirst >= THIRST_SIP;
        if drink && view.water_near() {
            return Action::Drink;
        }
        let snow_here = view.at(0, 0).is_some_and(|c| c.snow);
        if snow_here && self.goal == Some(Goal::Drink) && obs.thirst >= THIRST_GOAL && self.water.is_empty() {
            return Action::Drink;
        }
        if let Some(c) = view.at(0, 0)
            && c.food > 0
        {
            let value = self.taste(c.species);
            let want = self.goal == Some(Goal::Eat) || obs.hunger >= HUNGER_NIBBLE.max(value);
            if want && !(self.goal == Some(Goal::Eat) && self.better_food_near(&view, value)) {
                self.bite = Some(Bite { species: c.species, hunger: obs.hunger });
                return Action::Eat;
            }
        }
        // Standing in water chills: out of it when cold or before sleep.
        if (cold || night || obs.energy < ENERGY_COLLAPSE)
            && view.at(0, 0).is_some_and(|c| c.water)
            && let Some(d) = Dir::ALL.into_iter().find(|d| view.dry(*d))
        {
            return Action::Move(d);
        }
        if obs.energy < ENERGY_COLLAPSE {
            return self.fall_asleep(obs);
        }
        if night {
            return self.night(obs, &view, rng, wade);
        }
        match self.goal {
            Some(Goal::Drink) => self.go_drink(obs, &view, rng, wade),
            Some(Goal::Eat) => self.go_eat(obs, &view, rng, wade),
            None => self.idle_day(obs, &view, rng, cold, hot),
        }
    }

    fn go_drink(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, wade: bool) -> Action {
        if let Some(t) = self.nearest_water(obs) {
            self.roam = None;
            return self.step_towards(obs, view, t, rng, wade, Why::Water);
        }
        // No water known: look where the agent has not been lately.
        if self.roam.is_none_or(|r| chebyshev(r.0, r.1, obs.x, obs.y) <= 2) {
            self.roam = self.unseen_region(obs);
        }
        match self.roam {
            Some(t) => self.step_towards(obs, view, t, rng, wade, Why::Roam),
            None => self.downhill(obs, view, rng),
        }
    }

    fn go_eat(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, wade: bool) -> Action {
        if let Some(t) = self.food_target(obs) {
            self.roam = None;
            return self.step_towards(obs, view, t, rng, wade, Why::Food);
        }
        if self.roam.is_none_or(|r| chebyshev(r.0, r.1, obs.x, obs.y) <= 2) {
            self.roam = self.explore_target(obs);
        }
        match self.roam {
            Some(t) => self.step_towards(obs, view, t, rng, wade, Why::Roam),
            None => self.wander(view, rng, 1000, wade),
        }
    }

    /// Night: what cannot wait, then to the others (or home) to sleep.
    fn night(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, wade: bool) -> Action {
        if obs.thirst >= WAKE_THIRST {
            return self.go_drink(obs, view, rng, wade);
        }
        if obs.thirst >= NIGHT_THIRST
            && let Some(t) = self.nearest_water(obs)
            && chebyshev(t.0, t.1, obs.x, obs.y) <= ROOST_RANGE
        {
            return self.step_towards(obs, view, t, rng, wade, Why::Water);
        }
        if obs.hunger >= NIGHT_HUNGER
            && let Some(t) = self.food_target(obs)
            && chebyshev(t.0, t.1, obs.x, obs.y) <= ROOST_RANGE
        {
            return self.step_towards(obs, view, t, rng, wade, Why::Food);
        }
        let chilled = obs.core_temp < CORE_CHILLED;
        // A hot night: sleep apart.
        if obs.felt_temp > FEEL_HOT || obs.core_temp > CORE_HOT {
            return self.keep_cool(obs, view, rng);
        }
        // Someone in sight: lie down next to them.
        let near = obs.others.iter().min_by_key(|o| (reach(o.dx, o.dy), !o.asleep, o.id));
        if let Some(o) = near {
            let other = (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy));
            if reach(o.dx, o.dy) <= 1 {
                // Too cold to sleep: keep moving beside them.
                if chilled {
                    return self.shuffle(obs, view, other, rng);
                }
                // Lie where most others are within reach.
                if let Some(d) = self.snuggle(obs, view) {
                    return Action::Move(d);
                }
                return self.fall_asleep(obs);
            }
            return self.step_towards(obs, view, other, rng, wade, Why::Company);
        }
        if obs.energy < ENERGY_NIGHT_GIVE_UP {
            return self.fall_asleep(obs);
        }
        match self.roost(obs) {
            Some(t) if t != (obs.x, obs.y) => self.step_towards(obs, view, t, rng, wade, Why::Roost),
            _ if chilled => self.wander(view, rng, 1000, false),
            _ => self.fall_asleep(obs),
        }
    }

    /// Where to sleep: where others were seen asleep lately, else home,
    /// else where someone was seen last.
    fn roost(&self, obs: &Observation) -> Option<(i32, i32)> {
        let near = |x: i32, y: i32| chebyshev(x, y, obs.x, obs.y) <= ROOST_RANGE;
        let recent = |s: &Seen, within: Tick| obs.tick.saturating_sub(s.tick) <= within && near(s.x, s.y);
        let asleep = self
            .company
            .iter()
            .filter(|(_, s)| s.asleep && recent(s, ROOST_MEMORY))
            .max_by_key(|(id, s)| (s.tick, core::cmp::Reverse(**id)))
            .map(|(_, s)| (s.x, s.y));
        asleep.or(self.home.filter(|h| near(h.0, h.1))).or_else(|| {
            self.company
                .iter()
                .filter(|(_, s)| recent(s, 6 * 60))
                .max_by_key(|(id, s)| (s.tick, core::cmp::Reverse(**id)))
                .map(|(_, s)| (s.x, s.y))
        })
    }

    /// A step to a dry cell with more others around it than here, if any.
    fn snuggle(&self, obs: &Observation, view: &View<'_>) -> Option<Dir> {
        let around = |x: i32, y: i32| {
            obs.others.iter().filter(|o| (i32::from(o.dx) - x).abs().max((i32::from(o.dy) - y).abs()) <= 1).count()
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

    /// In the heat: lie in the shade (or in shallow water once the body
    /// heats up), away from the others, and nap there when tired.
    fn keep_cool(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream) -> Action {
        let heating = obs.core_temp > CORE_HOT;
        let alone = |dx: i32, dy: i32| {
            !obs.others.iter().any(|o| (i32::from(o.dx) - dx).abs().max((i32::from(o.dy) - dy).abs()) <= 1)
        };
        let cool = |c: &CellObs| c.passable() && ((c.shade && !c.water) || (heating && c.water));
        let spot = view
            .cells
            .iter()
            .filter(|c| cool(c) && alone(i32::from(c.dx), i32::from(c.dy)))
            .min_by_key(|c| (reach(c.dx, c.dy), c.dy, c.dx));
        match spot {
            Some(c) if (c.dx, c.dy) != (0, 0) => {
                let t = (obs.x + i32::from(c.dx), obs.y + i32::from(c.dy));
                return self.step_towards(obs, view, t, rng, true, Why::Company);
            }
            None if !alone(0, 0) => {
                let away = Dir::ALL.into_iter().find(|d| {
                    let (dx, dy) = d.delta();
                    view.dry(*d) && alone(dx, dy)
                });
                if let Some(d) = away {
                    return Action::Move(d);
                }
            }
            _ => {}
        }
        if obs.energy < ENERGY_NAP + 200_000 { self.fall_asleep(obs) } else { Action::Rest }
    }

    /// Day with no need pressing: rest in the shade when hot, nap when
    /// tired, keep warm when cold, and stay near the others or home.
    fn idle_day(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream, cold: bool, hot: bool) -> Action {
        if hot || obs.core_temp > CORE_HOT {
            return self.keep_cool(obs, view, rng);
        }
        if obs.energy < ENERGY_NAP && !cold {
            return self.fall_asleep(obs);
        }
        let near = obs.others.iter().min_by_key(|o| (reach(o.dx, o.dy), o.id));
        if let Some(o) = near {
            let d = reach(o.dx, o.dy);
            let other = (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy));
            if cold {
                return if d <= 1 {
                    self.shuffle(obs, view, other, rng)
                } else {
                    self.step_towards(obs, view, other, rng, false, Why::Company)
                };
            }
            if d > 2 {
                return self.step_towards(obs, view, other, rng, true, Why::Company);
            }
            return self.wander(view, rng, 150, true);
        }
        let last = self
            .company
            .iter()
            .filter(|(_, s)| obs.tick.saturating_sub(s.tick) <= COMPANY_MEMORY)
            .max_by_key(|(id, s)| (s.tick, core::cmp::Reverse(**id)))
            .map(|(_, s)| (s.x, s.y));
        if let Some(t) = last
            && t != (obs.x, obs.y)
        {
            return self.step_towards(obs, view, t, rng, !cold, Why::Roost);
        }
        if let Some(h) = self.home
            && chebyshev(h.0, h.1, obs.x, obs.y) > HOME_RANGE
        {
            return self.step_towards(obs, view, h, rng, !cold, Why::Roost);
        }
        self.wander(view, rng, if cold { 1000 } else { 300 }, !cold)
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
        let mut bytes = postcard::to_allocvec(&CheckpointHead { name: NAME.into(), version: VERSION })
            .expect("checkpoint serializes");
        bytes.extend(postcard::to_allocvec(&self.minds).expect("checkpoint serializes"));
        bytes
    }

    fn memory_summary(&self, agent: EntityId) -> Option<MemorySummary> {
        let mind = self.minds.get(&agent)?;
        let mut foods: Vec<FoodValue> = mind
            .tastes
            .iter()
            .filter(|t| t.bites > 0)
            .map(|t| FoodValue { species: t.species, relief: t.value, bites: t.bites })
            .collect();
        foods.sort_by_key(|f| (core::cmp::Reverse(f.relief), f.species));
        Some(MemorySummary {
            water_places: mind.water.len() as u32,
            food_places: mind.food.len() as u32,
            home: mind.home,
            water_dried: mind.dried,
            foods,
        })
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
    use genesis_core::{EventKind, TickInputs, World};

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
        // Until 03:00 of the third day: the second night.
        let (world, brain, events) = run(3, 2 * TICKS_PER_DAY - 180);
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
        // Huddling: most sleepers in the second night lie next to someone.
        let state = world.state();
        let sleepers: Vec<_> = state
            .pos
            .iter()
            .filter(|(id, _)| matches!(state.activity.get(*id), Some(genesis_core::Activity::Asleep { .. })))
            .map(|(_, p)| *p)
            .collect();
        let huddled = sleepers
            .iter()
            .filter(|p| sleepers.iter().filter(|q| (q.x - p.x).abs().max((q.y - p.y).abs()) <= 1).count() > 1)
            .count();
        assert!(huddled * 2 > sleepers.len(), "huddled {huddled} of {} sleepers", sleepers.len());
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
        assert!(matches!(brain.restore(&[0xff, 0xff]), Err(BrainError::BadCheckpoint(_))));
    }
}
