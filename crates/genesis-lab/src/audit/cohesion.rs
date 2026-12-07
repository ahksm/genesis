//! Cohesion of the group: the measures of section 8.2 of
//! `docs/plan-planet-stage1.md` (items 11–13), printed by `bench --audit`.
//!
//! The definitions are those of the scratch probes that measured today's
//! world, so that a later world compares with today's number for number:
//! - positions and sleep are read after the tick's step, the light before it;
//! - «dark» is light below [`DARK`], the brain's `NIGHT`;
//! - distances are Chebyshev, in cells;
//! - every agent counts, a carried infant too (it moves when its carrier does).
//!
//! Items 12a and 13 are about the camp of brain v16. What the brain tells of
//! a camp is read once a day at noon; where the agents then sleep is the
//! world's own record:
//! - a night (noon to noon) of a grown agent is «at the camp» when at least
//!   half of its dark sleep was within [`CAMP_RADIUS`] of the camp it had at
//!   the noon before (a camp moved that very night does not count as kept);
//! - a pair is two grown agents asleep within one cell of each other at a
//!   dark full hour, both held by a camp;
//! - camps are clustered at noon: camps within [`CLUSTER_LINK`] of each other
//!   (through others, too) are one cluster; the camp of the largest cluster
//!   is the mean of its camps; it has moved when it lies farther than
//!   [`SITE_MOVED`] from where it was for [`SITE_DAYS`] noons in a row.
//!
//! Items 1 and 3 of section 8.1 are counted by the audit on the census
//! window (the start area). Beside them the same two ratios are counted
//! here at noon over the square of 129 × 129 cells around the camp of the
//! largest cluster (the ground the group really lives on: its day range).

use super::{dec, pct, yes};
use genesis_brain::CampMemory;
use genesis_core::{Activity, EntityId, Pos, TICKS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_YEAR, Tick, World};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Light below which it is dark (the brain's `NIGHT`).
const DARK: u16 = 300;
/// Item 11: an awake agent is alone with nobody within this many cells,
/// for at most [`ALONE_MAX`] per cent of the awake time.
const ALONE_BEYOND: i32 = 32;
const ALONE_MAX: f64 = 5.0;
/// Item 12: the mean side of the group's bounding box in every month, and
/// the others within [`NEAR`] cells of an awake agent.
const BOX_MAX: f64 = 140.0;
const NEAR: i32 = 4;
const NEAR_MIN: f64 = 1.3;
/// A month with fewer ticks than this (the few hours of a month in which a
/// run ends) is shown in brackets and not judged.
const SHORT_MONTH: u64 = 10 * TICKS_PER_DAY;
/// Item 12b: a child younger than this many years sleeps within
/// [`CARER_NEAR`] cells of its carer.
const CHILD_YEARS: u64 = 6;
const CARER_NEAR: i32 = 2;
/// Item 12c: steps in the dark per agent-day, at most twice those of the
/// world before «Планета». The number grows with the length of a run, so
/// it is judged against a run of the same length only: whole years, the
/// bar, the old number in words (two years: 1.81–2.44 on the seeds 1, 7
/// and 42; five years: 2.90 on seed 1).
const DARK_STEPS_MAX: [(u64, f64, &str); 2] = [(2, 4.8, "1,8–2,4 за 2 года"), (5, 5.8, "2,9 за 5 лет")];
/// Item 12c of a run that is neither two years long nor five.
const DARK_STEPS_OTHER_LENGTH: &str =
    "сравнивается только с прогоном той же длины (за 2 года — не больше 4,8, за 5 лет — не больше 5,8)";
/// The first hour of a darkness, for the split of item 12c.
const DUSK_HOUR: Tick = TICKS_PER_HOUR;
/// Items 12a and 13 for a brain without a camp.
const NO_CAMP: &str = "стоянок нет";
/// Item 12a: the brain's `CAMP_RADIUS`, and the three targets.
const CAMP_RADIUS: i32 = 10;
const AT_CAMP_MIN: f64 = 80.0;
const SAME_CAMP_MIN: f64 = 90.0;
const OTHER_MOVES_MAX: f64 = 2.0;
/// Item 13: camps this close are one cluster; the camp of the largest
/// cluster has moved when it is farther than [`SITE_MOVED`] from its place
/// for [`SITE_DAYS`] noons in a row; moves per year wanted.
const CLUSTER_LINK: i32 = 2 * CAMP_RADIUS;
const SITE_MOVED: i32 = 2 * CAMP_RADIUS;
const SITE_DAYS: u8 = 3;
const SITE_MOVES: (f64, f64) = (0.2, 6.0);
/// Half the side of the square around the camp: 129 × 129 cells, the
/// size of the map before «Планета» (the brain's day range, 48 cells,
/// lies inside it).
const BOX_HALF: i32 = 64;
/// The analogue of items 1 and 3 of section 8.1 in that square.
const FOOD_MIN_MAX: f64 = 30.0;
const WATER_AUGUST_MAX: f64 = 75.0;

fn cheb(a: Pos, b: Pos) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

fn ratio(sum: u64, n: u64) -> f64 {
    if n == 0 { 0.0 } else { sum as f64 / n as f64 }
}

/// The dark sleep of one child in one night (noon to noon), in ticks.
#[derive(Clone, Copy, Default)]
struct ChildNight {
    night: u64,
    asleep: u32,
    /// Of them with a living carer, and with that carer within [`CARER_NEAR`].
    cared: u32,
    near: u32,
}

/// The dark sleep of one grown agent in one night, in ticks.
#[derive(Clone, Copy, Default)]
struct CampNight {
    night: u64,
    asleep: u32,
    /// Of them within [`CAMP_RADIUS`] of the camp it had at noon.
    near: u32,
}

/// The clusters of `camps` (agent, x, y): how many there are, the size of
/// the largest (of equal ones, that of the lowest agent) and its centre.
fn clusters(camps: &[(u64, i32, i32)]) -> Option<(usize, usize, (i32, i32))> {
    let mut group: Vec<usize> = (0..camps.len()).collect();
    loop {
        let mut changed = false;
        for i in 0..camps.len() {
            for j in i + 1..camps.len() {
                let near = (camps[i].1 - camps[j].1).abs().max((camps[i].2 - camps[j].2).abs()) <= CLUSTER_LINK;
                if near && group[i] != group[j] {
                    let g = group[i].min(group[j]);
                    (group[i], group[j]) = (g, g);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut sizes: BTreeMap<usize, usize> = BTreeMap::new();
    for g in &group {
        *sizes.entry(*g).or_default() += 1;
    }
    let (&largest, &size) = sizes.iter().max_by_key(|(g, n)| (**n, core::cmp::Reverse(**g)))?;
    let (mut x, mut y) = (0i64, 0i64);
    for (c, _) in camps.iter().zip(&group).filter(|(_, g)| **g == largest) {
        x += i64::from(c.1);
        y += i64::from(c.2);
    }
    let n = size as i64;
    Some((sizes.len(), size, (x.div_euclid(n) as i32, y.div_euclid(n) as i32)))
}

/// Food and water in the square around the camp over one year of the run.
#[derive(Clone, Copy, Default)]
struct BoxYear {
    food_min: u64,
    food_max: u64,
    days: u64,
    /// Water cells summed over the last days of February and of August.
    february: (u64, u64),
    august: (u64, u64),
}

/// What the audit reads from the brain: the one a child is attached to,
/// and the camp of an agent.
pub struct Minds<'a> {
    pub carer_of: &'a dyn Fn(EntityId) -> Option<EntityId>,
    pub camp_of: &'a dyn Fn(EntityId) -> Option<CampMemory>,
}

/// The counters of one run.
#[derive(Clone, Default)]
pub struct CohesionTrack {
    /// Item 11: awake agent-ticks, and those with nobody within [`ALONE_BEYOND`].
    awake: u64,
    alone: u64,
    /// Item 12: other agents within [`NEAR`], summed over awake agent-ticks.
    near: u64,
    /// Item 12: the larger side of the box around all agents, summed over
    /// the ticks with at least two of them; the same per calendar month.
    box_sum: u64,
    box_ticks: u64,
    box_max: i32,
    months: Vec<((u64, u8), u64, u64)>,
    /// Item 12c: changes of place, those in the dark, and agent-days (the
    /// agents present at the first tick of each day).
    steps: u64,
    dark_steps: u64,
    agent_days: u64,
    /// Where the steps in the dark come from: the tick at which this
    /// darkness began, the steps within [`DUSK_HOUR`] of it, those of
    /// agents with no camp of a grown one at noon (children, walking or
    /// carried), and those of grown agents that end farther than
    /// [`CAMP_RADIUS`] from their camp.
    dark_from: Option<Tick>,
    dark_dusk: u64,
    dark_child: u64,
    dark_away: u64,
    /// Item 12b: the carer of each child under [`CHILD_YEARS`] (asked once
    /// an hour), its night in progress, and the nights already closed.
    carers: BTreeMap<u64, Option<u64>>,
    nights: BTreeMap<u64, ChildNight>,
    child_nights: u64,
    child_nights_near: u64,
    orphan_nights: u64,
    child_sleep: u64,
    child_sleep_near: u64,
    /// Item 12a: the camps of the grown agents at the last noon, their
    /// nights in progress, the nights closed and those at the camp.
    noon_camps: BTreeMap<u64, (i32, i32)>,
    camp_open: BTreeMap<u64, CampNight>,
    camp_nights: u64,
    camp_nights_near: u64,
    /// Item 12a: pairs asleep side by side at a dark full hour, and those
    /// whose camps are within [`CAMP_RADIUS`] of each other.
    pairs: u64,
    pairs_same: u64,
    /// Item 12a: what each brain counted of its camp's moves (after a
    /// hungry month, otherwise), and the days grown agents had a camp
    /// (of them released from it).
    camp_moves: BTreeMap<u64, (u32, u32)>,
    camp_days: u64,
    released_days: u64,
    /// Item 13: where the camp of the largest cluster is, for how many
    /// noons it has been found elsewhere, its moves (tick, cells), the
    /// noons with camps, with two clusters or more, and the share of the
    /// camps in the largest cluster summed over them, ‰.
    site: Option<(i32, i32)>,
    site_off: u8,
    site_moves: Vec<(Tick, i32)>,
    cluster_days: u64,
    split_days: u64,
    largest_share: u64,
    /// The square around the camp, by year of the run.
    box_years: Vec<BoxYear>,
    /// Ticks of the run.
    ticks: u64,
}

impl CohesionTrack {
    /// One tick, after the world's step. `month` is the calendar month of
    /// the tick, `light` the light before the step, `before` where every
    /// agent stood before it. `carer_of` asks the brain whom a child holds
    /// to; if it names nobody alive, the living mother is the carer.
    pub fn tick(
        &mut self,
        world: &World,
        tick: Tick,
        month: (u64, u8),
        light: u16,
        before: &BTreeMap<u64, Pos>,
        minds: &Minds<'_>,
    ) {
        let (carer_of, camp_of) = (minds.carer_of, minds.camp_of);
        let state = world.state();
        let agents: Vec<(u64, Pos, bool)> = state
            .pos
            .iter()
            .map(|(id, p)| (id.0, *p, matches!(state.activity.get(id), Some(Activity::Asleep { .. }))))
            .collect();
        let dark = light < DARK;
        self.dark_from = if dark { self.dark_from.or(Some(tick)) } else { None };
        let dusk = self.dark_from.is_some_and(|from| tick - from < DUSK_HOUR);
        if tick.is_multiple_of(TICKS_PER_DAY) {
            self.agent_days += agents.len() as u64;
        }
        self.ticks += 1;
        self.camps(world, tick, dark, &agents, camp_of);
        let mut bounds = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for &(id, p, asleep) in &agents {
            bounds = (bounds.0.min(p.x), bounds.1.max(p.x), bounds.2.min(p.y), bounds.3.max(p.y));
            if before.get(&id).is_some_and(|b| *b != p) {
                self.steps += 1;
                if dark {
                    self.dark_steps += 1;
                    self.dark_dusk += u64::from(dusk);
                    match self.noon_camps.get(&id) {
                        Some(&(cx, cy)) => {
                            self.dark_away += u64::from((p.x - cx).abs().max((p.y - cy).abs()) > CAMP_RADIUS);
                        }
                        None => self.dark_child += 1,
                    }
                }
            }
            if !asleep {
                let (mut company, mut near) = (false, 0);
                for o in agents.iter().filter(|o| o.0 != id) {
                    let d = cheb(o.1, p);
                    company |= d <= ALONE_BEYOND;
                    near += u64::from(d <= NEAR);
                }
                self.awake += 1;
                self.alone += u64::from(!company);
                self.near += near;
            }
        }
        if agents.len() > 1 {
            let side = (bounds.1 - bounds.0).max(bounds.3 - bounds.2);
            if self.months.last().is_none_or(|m| m.0 != month) {
                self.months.push((month, 0, 0));
            }
            for (sum, n) in [(&mut self.box_sum, &mut self.box_ticks), {
                let m = self.months.last_mut().expect("pushed above");
                (&mut m.1, &mut m.2)
            }] {
                *sum += side as u64;
                *n += 1;
            }
            self.box_max = self.box_max.max(side);
        }

        // Item 12b: children asleep in the dark, and where their carers are.
        let night = (tick + TICKS_PER_DAY / 2) / TICKS_PER_DAY;
        for (id, life) in state.life.iter() {
            if life.age(tick) >= CHILD_YEARS * TICKS_PER_YEAR {
                continue;
            }
            let Some(&(_, p, asleep)) = agents.iter().find(|a| a.0 == id.0) else { continue };
            if tick.is_multiple_of(TICKS_PER_HOUR) || !self.carers.contains_key(&id.0) {
                let alive = |c: &u64| agents.iter().any(|a| a.0 == *c);
                let carer = carer_of(id).map(|c| c.0).filter(alive).or_else(|| life.mother.map(|m| m.0).filter(alive));
                self.carers.insert(id.0, carer);
            }
            if !(asleep && dark) {
                continue;
            }
            let mut n = self.nights.get(&id.0).copied().unwrap_or(ChildNight { night, ..ChildNight::default() });
            if n.night != night {
                self.close(n);
                n = ChildNight { night, ..ChildNight::default() };
            }
            n.asleep += 1;
            let carer = self.carers.get(&id.0).copied().flatten();
            if let Some(o) = carer.and_then(|c| agents.iter().find(|a| a.0 == c)) {
                n.cared += 1;
                n.near += u32::from(cheb(o.1, p) <= CARER_NEAR);
            }
            self.nights.insert(id.0, n);
        }
    }

    /// The camp measures of one tick (items 12a and 13, the square around
    /// the camp).
    fn camps(
        &mut self,
        world: &World,
        tick: Tick,
        dark: bool,
        agents: &[(u64, Pos, bool)],
        camp_of: &dyn Fn(EntityId) -> Option<CampMemory>,
    ) {
        let cal = world.calendar();
        let minute = cal.minute_of_day(tick);
        if minute == 720 {
            self.noon(world, tick, agents, camp_of);
        }
        if !dark {
            return;
        }
        let night = (cal.calendar_tick(tick) + TICKS_PER_DAY / 2) / TICKS_PER_DAY;
        for &(id, p, asleep) in agents {
            let Some(&(cx, cy)) = self.noon_camps.get(&id).filter(|_| asleep) else { continue };
            let mut n = self.camp_open.get(&id).copied().unwrap_or(CampNight { night, ..CampNight::default() });
            if n.night != night {
                self.close_camp_night(n);
                n = CampNight { night, ..CampNight::default() };
            }
            n.asleep += 1;
            n.near += u32::from((p.x - cx).abs().max((p.y - cy).abs()) <= CAMP_RADIUS);
            self.camp_open.insert(id, n);
        }
        if minute.is_multiple_of(60) {
            let held: Vec<(Pos, CampMemory)> = agents
                .iter()
                .filter(|a| a.2)
                .filter_map(|a| camp_of(EntityId(a.0)).filter(|c| !c.child && c.released.is_none()).map(|c| (a.1, c)))
                .collect();
            for (i, a) in held.iter().enumerate() {
                for b in held[i + 1..].iter().filter(|b| cheb(a.0, b.0) <= 1) {
                    self.pairs += 1;
                    self.pairs_same += u64::from((a.1.x - b.1.x).abs().max((a.1.y - b.1.y).abs()) <= CAMP_RADIUS);
                }
            }
        }
    }

    /// Noon: the camps are read, clustered, and the square around the camp
    /// of the largest cluster is counted.
    fn noon(
        &mut self,
        world: &World,
        tick: Tick,
        agents: &[(u64, Pos, bool)],
        camp_of: &dyn Fn(EntityId) -> Option<CampMemory>,
    ) {
        self.noon_camps.clear();
        let mut held: Vec<(u64, i32, i32)> = Vec::new();
        for &(id, _, _) in agents {
            let Some(c) = camp_of(EntityId(id)) else { continue };
            self.camp_moves.insert(id, (c.moved_lean, c.moved_other));
            if c.child {
                continue;
            }
            self.camp_days += 1;
            self.noon_camps.insert(id, (c.x, c.y));
            if c.released.is_none() {
                held.push((id, c.x, c.y));
            } else {
                self.released_days += 1;
            }
        }
        if let Some((n, size, centre)) = clusters(&held) {
            self.cluster_days += 1;
            self.split_days += u64::from(n > 1);
            self.largest_share += (size * 1000 / held.len()) as u64;
            self.site_at(tick, centre);
        }
        // The square around the camp (around the agents until there is one).
        let centre = self.site.or_else(|| {
            let n = agents.len() as i64;
            let (x, y) = agents.iter().fold((0i64, 0i64), |s, a| (s.0 + i64::from(a.1.x), s.1 + i64::from(a.1.y)));
            (n > 0).then(|| ((x / n) as i32, (y / n) as i32))
        });
        let Some((cx, cy)) = centre else { return };
        let (mut food, mut water) = (0u64, 0u64);
        for y in cy - BOX_HALF..=cy + BOX_HALF {
            for x in cx - BOX_HALF..=cx + BOX_HALF {
                food += u64::from(world.food_at(x, y));
                water += u64::from(world.is_water(x, y));
            }
        }
        let year = (tick / TICKS_PER_YEAR) as usize;
        if self.box_years.len() <= year {
            self.box_years.resize(year + 1, BoxYear::default());
        }
        let b = &mut self.box_years[year];
        b.food_min = if b.days == 0 { food } else { b.food_min.min(food) };
        b.food_max = b.food_max.max(food);
        b.days += 1;
        // The same days as the whole-map water target of the audit.
        let date = world.calendar().time(tick);
        if date.month == 2 && date.day >= 19 {
            b.february = (b.february.0 + water, b.february.1 + 1);
        }
        if date.month == 8 && date.day >= 22 {
            b.august = (b.august.0 + water, b.august.1 + 1);
        }
    }

    /// The camp of the largest cluster is at `centre` this noon.
    fn site_at(&mut self, tick: Tick, centre: (i32, i32)) {
        let Some(site) = self.site else {
            self.site = Some(centre);
            return;
        };
        let d = (centre.0 - site.0).abs().max((centre.1 - site.1).abs());
        if d <= SITE_MOVED {
            self.site_off = 0;
            return;
        }
        self.site_off += 1;
        if self.site_off >= SITE_DAYS {
            self.site_moves.push((tick, d));
            self.site = Some(centre);
            self.site_off = 0;
        }
    }

    fn close_camp_night(&mut self, n: CampNight) {
        if n.asleep > 0 {
            self.camp_nights += 1;
            self.camp_nights_near += u64::from(n.near * 2 >= n.asleep);
        }
    }

    /// A finished night of a child. It is a night without a carer if the
    /// child had none alive for most of its dark sleep; otherwise it is a
    /// night beside the carer if at least half of that sleep was within
    /// [`CARER_NEAR`] cells of the carer.
    fn close(&mut self, n: ChildNight) {
        if n.asleep == 0 {
            return;
        }
        self.child_sleep += u64::from(n.cared);
        self.child_sleep_near += u64::from(n.near);
        if n.cared * 2 < n.asleep {
            self.orphan_nights += 1;
        } else {
            self.child_nights += 1;
            self.child_nights_near += u64::from(n.near * 2 >= n.cared);
        }
    }

    /// The end of the run: the nights in progress are closed.
    pub fn finish(&mut self) {
        for n in std::mem::take(&mut self.nights).into_values() {
            self.close(n);
        }
        for n in std::mem::take(&mut self.camp_open).into_values() {
            self.close_camp_night(n);
        }
    }

    /// Item 12a: nights of grown agents at their camp, %; pairs asleep
    /// side by side whose camps coincide, %; camp moves per agent-year
    /// after a hungry month and otherwise.
    pub fn camp_measures(&self) -> (f64, f64, f64, f64) {
        let (lean, other) =
            self.camp_moves.values().fold((0u64, 0u64), |s, m| (s.0 + u64::from(m.0), s.1 + u64::from(m.1)));
        let years = self.camp_days as f64 / 365.0;
        let per_year = |n: u64| if years > 0.0 { n as f64 / years } else { 0.0 };
        (
            pct(self.camp_nights_near, self.camp_nights),
            pct(self.pairs_same, self.pairs),
            per_year(lean),
            per_year(other),
        )
    }

    /// Item 13: moves of the camp of the largest cluster per year.
    pub fn site_moves_per_year(&self) -> f64 {
        ratio(self.site_moves.len() as u64 * TICKS_PER_YEAR, self.ticks)
    }

    /// The square around the camp: the worst year's food minimum as a
    /// share of its maximum, %, and its late-August water as a share of
    /// late February's, % (whole years only; `None` without one).
    pub fn box_worst(&self) -> (Option<f64>, Option<f64>) {
        let whole = |b: &&BoxYear| b.days >= 360;
        let food = self.box_years.iter().filter(whole).map(|b| pct(b.food_min, b.food_max)).reduce(f64::max);
        let water = self
            .box_years
            .iter()
            .filter(|b| b.february.1 > 0 && b.august.1 > 0)
            .map(|b| pct(b.august.0 * b.february.1, b.february.0 * b.august.1))
            .reduce(f64::max);
        (food, water)
    }

    /// Item 11: awake time with nobody within [`ALONE_BEYOND`] cells, %.
    pub fn alone_percent(&self) -> f64 {
        pct(self.alone, self.awake)
    }

    /// Item 12: others within [`NEAR`] cells of an awake agent, mean.
    pub fn near_mean(&self) -> f64 {
        ratio(self.near, self.awake)
    }

    /// Item 12: the mean side of the group's box per month in order, and
    /// whether the month is long enough to be judged.
    pub fn box_months(&self) -> Vec<(f64, bool)> {
        let any_whole = self.months.iter().any(|m| m.2 >= SHORT_MONTH);
        self.months.iter().map(|m| (ratio(m.1, m.2), m.2 >= SHORT_MONTH || !any_whole)).collect()
    }

    /// Item 12b: nights of children under [`CHILD_YEARS`] beside the carer,
    /// and all their nights with a carer.
    pub fn child_nights(&self) -> (u64, u64) {
        (self.child_nights_near, self.child_nights)
    }

    /// Item 12c: steps in the dark per agent-day.
    pub fn dark_steps_per_day(&self) -> f64 {
        ratio(self.dark_steps, self.agent_days)
    }

    /// The lines of one seed. `judge`: the targets are those of «Группа»
    /// living without the operator's help.
    pub fn text(&self, judge: bool, out: &mut String) {
        let verdict = |ok: bool| {
            if judge { yes(ok) } else { "не проверяется (цель «Группы» без --feed)" }
        };
        let alone = self.alone_percent();
        let near = self.near_mean();
        let months = self.box_months();
        let widest = months.iter().filter(|m| m.1).map(|m| m.0).fold(0.0, f64::max);
        let by_month: Vec<String> =
            months.iter().map(|m| if m.1 { dec(m.0, 0) } else { format!("({})", dec(m.0, 0)) }).collect();
        let (beside, nights) = self.child_nights();
        let children = if nights == 0 {
            format!("детей до {CHILD_YEARS} лет с тем, кто о них заботится, не было")
        } else {
            format!(
                "{} % ({beside} из {nights} ночей; по минутам ночного сна {} %)",
                dec(pct(beside, nights), 2),
                dec(pct(self.child_sleep_near, self.child_sleep), 2)
            )
        };
        let dark = self.dark_steps_per_day();
        let (at_camp, same_camp, lean_moves, other_moves) = self.camp_measures();
        let camp = if self.camp_days == 0 {
            NO_CAMP.to_string()
        } else {
            let (lean, other) =
                self.camp_moves.values().fold((0u64, 0u64), |s, m| (s.0 + u64::from(m.0), s.1 + u64::from(m.1)));
            format!(
                "{} % ({} из {} ночей), {} % ({} из {} пар по часам), {} ({other} переносов; после голодного месяца ещё {lean}, это {} на агента в год; отпущен со стоянки {} % дней): {}",
                dec(at_camp, 1),
                self.camp_nights_near,
                self.camp_nights,
                dec(same_camp, 1),
                self.pairs_same,
                self.pairs,
                dec(other_moves, 2),
                dec(lean_moves, 2),
                dec(pct(self.released_days, self.camp_days), 1),
                verdict(at_camp >= AT_CAMP_MIN && same_camp >= SAME_CAMP_MIN && other_moves <= OTHER_MOVES_MAX)
            )
        };
        let site = if self.cluster_days == 0 {
            NO_CAMP.to_string()
        } else {
            let rate = self.site_moves_per_year();
            let lengths: Vec<String> = self.site_moves.iter().map(|m| m.1.to_string()).collect();
            format!(
                "{} в год ({} за {} г.; длина переносов, участков: {}); дней с двумя и более группами стоянок {} из {}, в самой большой в среднем {} % стоянок: {}",
                dec(rate, 2),
                self.site_moves.len(),
                dec(self.ticks as f64 / TICKS_PER_YEAR as f64, 1),
                if lengths.is_empty() { "—".to_string() } else { lengths.join(", ") },
                self.split_days,
                self.cluster_days,
                dec(self.largest_share as f64 / 10.0 / self.cluster_days as f64, 0),
                verdict((SITE_MOVES.0..=SITE_MOVES.1).contains(&rate))
            )
        };
        let (box_food, box_water) = self.box_worst();
        let by_year: Vec<String> = self.box_years.iter().map(|b| dec(pct(b.food_min, b.food_max), 0)).collect();
        let around = format!(
            "вокруг стоянки (окно 129 × 129 участков, рядом с п. 1 и 3 раздела 8.1): еда, минимум года ≤ 30 % максимума — {}; вода в конце августа ≤ 75 % конца февраля — {}",
            match box_food {
                Some(v) => format!(
                    "худший год {} % (по годам: {}): {}",
                    dec(v, 0),
                    by_year.join(", "),
                    verdict(v <= FOOD_MIN_MAX)
                ),
                None => "нет целого года".to_string(),
            },
            match box_water {
                Some(v) => format!("худший год {} %: {}", dec(v, 0), verdict(v <= WATER_AUGUST_MAX)),
                None => "нет года с февралём и августом".to_string(),
            }
        );
        // Item 12c against the old world's run of the same length (a day of slack: the last tick).
        let same_length = DARK_STEPS_MAX.iter().find(|b| self.ticks.abs_diff(b.0 * TICKS_PER_YEAR) <= TICKS_PER_DAY);
        let (dark_bar, dark_verdict) = match same_length {
            Some((_, max, old)) => {
                (format!(" не больше {} (вдвое против прежних {old})", dec(*max, 1)), verdict(dark <= *max))
            }
            None if judge => (String::new(), DARK_STEPS_OTHER_LENGTH),
            None => (String::new(), verdict(true)),
        };
        let lines = [
            format!(
                "п. 11: не спит, и в {ALONE_BEYOND} участках вокруг никого ≤ 5 % времени — {} %: {}",
                dec(alone, 2),
                verdict(alone <= ALONE_MAX)
            ),
            format!(
                "п. 12: сторона рамки, в которую помещается вся группа, ≤ 140 участков в каждом месяце — в среднем {}, в самый широкий месяц {}, наибольшая {}: {}",
                dec(ratio(self.box_sum, self.box_ticks), 1),
                dec(widest, 1),
                self.box_max,
                verdict(widest <= BOX_MAX)
            ),
            format!("       по месяцам подряд (в скобках неполный месяц, он не оценивается): {}", by_month.join(", ")),
            format!(
                "п. 12: других в {NEAR} участках вокруг, пока не спит, ≥ 1,3 — {}: {}",
                dec(near, 2),
                verdict(near >= NEAR_MIN)
            ),
            format!(
                "п. 12a: ночёвки взрослых у своей стоянки ≥ 80 %, стоянки спящих рядом совпадают у ≥ 90 % пар, переносов стоянки не от голода ≤ 2 на агента в год — {camp}"
            ),
            format!(
                "п. 12b: ночи, когда ребёнок до {CHILD_YEARS} лет спит в {CARER_NEAR} участках от того, кто о нём заботится, — {children}; ночей без такого взрослого {}: сравнивается с миром до «Планеты»",
                self.orphan_nights
            ),
            format!(
                "п. 12c: шагов в темноте на агента в сутки{dark_bar} — {}, это {} % всех шагов ({} в сутки): {dark_verdict}",
                dec(dark, 2),
                dec(pct(self.dark_steps, self.steps), 2),
                dec(ratio(self.steps, self.agent_days), 0)
            ),
            format!(
                "        из них в первый час темноты {} %; у детей (своей взрослой стоянки нет; на руках тоже считается) {} %; у взрослых дальше {CAMP_RADIUS} участков от своей стоянки {} %",
                dec(pct(self.dark_dusk, self.dark_steps), 0),
                dec(pct(self.dark_child, self.dark_steps), 0),
                dec(pct(self.dark_away, self.dark_steps), 0)
            ),
            format!("п. 13: стоянка самой большой группы переносится 0,2–6 раз в год — {site}"),
            around,
        ];
        let _ = writeln!(out, "  сплочённость (план «Планета», этап 1, раздел 8.2; цели на 2 года):");
        for l in lines {
            let _ = writeln!(out, "    {l}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_brain::Brain;
    use genesis_brain::v0::BrainV0;
    use genesis_core::{CommandEnvelope, TickInputs, WorldCommand};

    const DAYS: u64 = 2;

    /// Two days of «Группа» on seed 1 with a two-year-old put beside the
    /// first founder at the start; `carer` is what the brain would name.
    fn two_days(carer: Option<EntityId>) -> (CohesionTrack, u64) {
        let (mut world, _) = World::genesis(genesis_pack::mvp(1)).unwrap();
        let mut brain = BrainV0::new(1, 0);
        let mut track = CohesionTrack::default();
        let first = *world.state().pos.iter().next().unwrap().1;
        for tick in 0..DAYS * TICKS_PER_DAY {
            let obs = world.observations();
            let decisions = brain.decide_batch(tick, &obs);
            let before: BTreeMap<u64, Pos> = world.state().pos.iter().map(|(id, p)| (id.0, *p)).collect();
            let light = world.now().light;
            let commands = if tick == 0 {
                let command = WorldCommand::SpawnAgent { x: first.x, y: first.y, sex: None, age_years: Some(2) };
                vec![CommandEnvelope { id: 1, command }]
            } else {
                vec![]
            };
            world.step(&TickInputs { tick, decisions, commands }).unwrap();
            let minds = Minds { carer_of: &|_| carer, camp_of: &|id| brain.camp(id) };
            track.tick(&world, tick, (1, 4), light, &before, &minds);
        }
        track.finish();
        (track, world.state().pos.len() as u64)
    }

    #[test]
    fn a_short_run_is_counted_whole() {
        let founder = EntityId(World::genesis(genesis_pack::mvp(1)).unwrap().0.state().pos.ids().next().unwrap().0);
        let (t, alive) = two_days(Some(founder));
        assert_eq!(alive, 11, "ten founders and the child");
        assert_eq!(t.agent_days, alive * DAYS);
        assert_eq!(t.box_ticks, DAYS * TICKS_PER_DAY);
        assert_eq!(t.months.len(), 1);
        assert_eq!(t.months[0], ((1, 4), t.box_sum, t.box_ticks));
        // Two days are not a whole month, but the only one there is: judged.
        assert_eq!(t.box_months(), [(ratio(t.box_sum, t.box_ticks), true)]);
        assert!((1..=127).contains(&t.box_max));
        assert!(t.awake > 0 && t.alone <= t.awake);
        assert!(t.steps > 0 && t.dark_steps <= t.steps);
        assert!(t.steps <= t.agent_days * TICKS_PER_DAY);
        // Only the child is under six; it slept in the dark on both nights
        // and the brain's carer was alive all the while.
        assert!(t.nights.is_empty());
        assert_eq!(t.orphan_nights, 0);
        assert!((1..=DAYS + 1).contains(&t.child_nights), "{}", t.child_nights);
        assert!(t.child_nights_near <= t.child_nights);
        assert!(t.child_sleep > 0 && t.child_sleep_near <= t.child_sleep);

        let mut out = String::new();
        t.text(true, &mut out);
        for item in ["п. 11:", "п. 12:", "п. 12a:", "п. 12b:", "п. 12c:", "п. 13:"] {
            assert!(out.contains(item), "{item} в\n{out}");
        }
        // Brain v16: every founder has a camp from its first decision on
        // (where it first found itself), read at both noons.
        assert!(!out.contains(NO_CAMP), "{out}");
        assert_eq!(t.camp_days, 20, "ten founders at two noons");
        assert!(t.camp_nights >= 8 && t.camp_nights_near <= t.camp_nights, "{}", t.camp_nights);
        assert!(t.pairs_same <= t.pairs);
        assert_eq!((t.cluster_days, t.site_moves.len()), (2, 0));
        assert!(t.site.is_some());
        assert_eq!(t.box_years.len(), 1);
        assert_eq!(t.box_years[0].days, DAYS);
        assert!(t.box_years[0].food_min <= t.box_years[0].food_max && t.box_years[0].food_max > 0);
        assert!(out.contains("нет целого года") && out.contains("нет года с февралём и августом"), "{out}");
        assert!(!out.contains("не проверяется"));
        let mut unjudged = String::new();
        t.text(false, &mut unjudged);
        assert_eq!(unjudged.matches("не проверяется").count(), 6, "{unjudged}");
    }

    #[test]
    fn camps_close_to_each_other_are_one_cluster_and_its_camp_moves_after_three_noons() {
        assert_eq!(clusters(&[]), None);
        // Three camps in a chain of 20-cell links and one far away.
        let camps = [(1, 100, 100), (2, 120, 100), (3, 140, 110), (4, 300, 300)];
        assert_eq!(clusters(&camps), Some((2, 3, (120, 103))));
        // Two clusters of equal size: that of the lowest agent.
        assert_eq!(clusters(&[(1, 0, 0), (2, 300, 0), (3, 5, 0), (4, 305, 0)]), Some((2, 2, (2, 0))));
        let mut t = CohesionTrack::default();
        t.site_at(0, (100, 100));
        // A shift within 20 cells, and two noons elsewhere, are not a move.
        for (day, centre) in [(1, (120, 100)), (2, (160, 100)), (3, (160, 100)), (4, (100, 100))] {
            t.site_at(day * TICKS_PER_DAY, centre);
        }
        assert_eq!((t.site, t.site_moves.len()), (Some((100, 100)), 0));
        // Three noons in a row elsewhere are one move, of that length.
        for day in 5..=9 {
            t.site_at(day * TICKS_PER_DAY, (100, 190));
        }
        assert_eq!((t.site, t.site_moves.clone()), (Some((100, 190)), vec![(7 * TICKS_PER_DAY, 90)]));
        t.ticks = TICKS_PER_YEAR / 2;
        assert_eq!(t.site_moves_per_year(), 2.0);
    }

    #[test]
    fn a_night_is_at_the_camp_by_half_of_its_sleep_and_a_year_of_the_square_by_its_days() {
        let mut t = CohesionTrack::default();
        t.close_camp_night(CampNight::default());
        t.close_camp_night(CampNight { night: 1, asleep: 400, near: 200 });
        t.close_camp_night(CampNight { night: 2, asleep: 400, near: 199 });
        t.camp_days = 730;
        t.camp_moves.insert(1, (1, 3));
        t.camp_moves.insert(2, (0, 1));
        assert_eq!(t.camp_measures(), (50.0, 0.0, 0.5, 2.0));
        // The first year is whole, the second is not judged for food.
        let year = BoxYear { food_min: 20, food_max: 100, days: 365, february: (1000, 10), august: (300, 5) };
        t.box_years = vec![year, BoxYear { food_min: 90, food_max: 100, days: 40, ..BoxYear::default() }];
        assert_eq!(t.box_worst(), (Some(20.0), Some(60.0)));
    }

    #[test]
    fn a_child_nobody_cares_for_has_nights_without_a_carer() {
        // The brain names nobody and a spawned child has no mother.
        let (t, _) = two_days(None);
        assert_eq!(t.child_nights(), (0, 0));
        assert_eq!(t.child_sleep, 0);
        assert!(t.orphan_nights >= 1);
        let mut out = String::new();
        t.text(true, &mut out);
        assert!(out.contains("детей до 6 лет с тем, кто о них заботится, не было"), "{out}");
    }

    #[test]
    fn steps_in_the_dark_are_judged_against_a_run_of_the_same_length() {
        let line = |years: u64, dark_steps: u64, judge: bool| {
            let t = CohesionTrack {
                ticks: years * TICKS_PER_YEAR,
                agent_days: 100,
                steps: 10_000,
                dark_steps,
                ..CohesionTrack::default()
            };
            let mut out = String::new();
            t.text(judge, &mut out);
            out.lines().find(|l| l.contains("п. 12c:")).unwrap().trim().to_string()
        };
        // Two years: twice the old 1.8–2.4.
        let two = line(2, 480, true);
        assert!(two.starts_with("п. 12c: шагов в темноте на агента в сутки не больше 4,8 (вдвое против прежних 1,8–2,4 за 2 года) — 4,80,"), "{two}");
        assert!(two.ends_with(": да"), "{two}");
        assert!(line(2, 481, true).ends_with(": НЕТ"));
        // Five years: twice the old 2.9, so 5.0 passes there.
        let five = line(5, 580, true);
        assert!(
            five.contains("не больше 5,8 (вдвое против прежних 2,9 за 5 лет) — 5,80,") && five.ends_with(": да"),
            "{five}"
        );
        assert!(line(5, 500, true).ends_with(": да"));
        assert!(line(5, 581, true).ends_with(": НЕТ"));
        // Any other length: the number without a verdict.
        let three = line(3, 700, true);
        assert!(three.starts_with("п. 12c: шагов в темноте на агента в сутки — 7,00,"), "{three}");
        assert!(three.ends_with(DARK_STEPS_OTHER_LENGTH), "{three}");
        // Not a run of «Группа» on its own: never judged.
        assert!(line(2, 480, false).contains("не проверяется"));
        assert!(line(3, 480, false).contains("не проверяется"));
    }

    #[test]
    fn a_night_is_beside_the_carer_by_half_of_its_sleep() {
        let mut t = CohesionTrack::default();
        // Nothing slept: no night.
        t.close(ChildNight::default());
        // Half of the sleep beside the carer is a night beside it.
        t.close(ChildNight { night: 1, asleep: 400, cared: 400, near: 200 });
        // A minute less is not.
        t.close(ChildNight { night: 2, asleep: 400, cared: 400, near: 199 });
        // The carer died early in the night: a night without a carer.
        t.close(ChildNight { night: 3, asleep: 400, cared: 199, near: 199 });
        // The carer lived for half of it and was near then.
        t.close(ChildNight { night: 4, asleep: 400, cared: 200, near: 100 });
        assert_eq!(t.child_nights(), (2, 3));
        assert_eq!(t.orphan_nights, 1);
        assert_eq!((t.child_sleep, t.child_sleep_near), (1199, 698));
    }

    #[test]
    fn the_hours_of_a_last_month_are_shown_and_not_judged() {
        let whole = 30 * TICKS_PER_DAY;
        let mut t = CohesionTrack {
            months: vec![((1, 4), 60 * whole, whole), ((1, 5), 90 * whole, whole), ((1, 6), 130 * 360, 360)],
            ..CohesionTrack::default()
        };
        assert_eq!(t.box_months(), [(60.0, true), (90.0, true), (130.0, false)]);
        let mut out = String::new();
        t.text(true, &mut out);
        assert!(out.contains("в самый широкий месяц 90,0"), "{out}");
        assert!(out.contains(": 60, 90, (130)"), "{out}");
        // A whole month wider than the limit fails the item.
        t.months[0].1 = 141 * whole;
        out.clear();
        t.text(true, &mut out);
        assert!(out.contains("в самый широкий месяц 141,0, наибольшая 0: НЕТ"), "{out}");
    }
}
