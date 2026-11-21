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
//! Items 12a and 13 are about the camp, which the brain gets with v16: until
//! then their lines say that there is no camp.

use super::{dec, pct, yes};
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
/// Item 12c: steps in the dark per agent-day, at most twice the top of
/// today's 1.8–2.4.
const DARK_STEPS_MAX: f64 = 4.8;
/// Items 12a and 13 until the brain has a camp.
const NO_CAMP: &str = "нет стоянки (мозг v15)";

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
    /// Item 12b: the carer of each child under [`CHILD_YEARS`] (asked once
    /// an hour), its night in progress, and the nights already closed.
    carers: BTreeMap<u64, Option<u64>>,
    nights: BTreeMap<u64, ChildNight>,
    child_nights: u64,
    child_nights_near: u64,
    orphan_nights: u64,
    child_sleep: u64,
    child_sleep_near: u64,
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
        carer_of: &dyn Fn(EntityId) -> Option<EntityId>,
    ) {
        let state = world.state();
        let agents: Vec<(u64, Pos, bool)> = state
            .pos
            .iter()
            .map(|(id, p)| (id.0, *p, matches!(state.activity.get(id), Some(Activity::Asleep { .. }))))
            .collect();
        let dark = light < DARK;
        if tick.is_multiple_of(TICKS_PER_DAY) {
            self.agent_days += agents.len() as u64;
        }
        let mut bounds = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for &(id, p, asleep) in &agents {
            bounds = (bounds.0.min(p.x), bounds.1.max(p.x), bounds.2.min(p.y), bounds.3.max(p.y));
            if before.get(&id).is_some_and(|b| *b != p) {
                self.steps += 1;
                self.dark_steps += u64::from(dark);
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
        let lines = [
            format!(
                "п. 11: не спит, и в {ALONE_BEYOND} клетках вокруг никого ≤ 5 % времени — {} %: {}",
                dec(alone, 2),
                verdict(alone <= ALONE_MAX)
            ),
            format!(
                "п. 12: сторона квадрата, в который помещается вся группа, ≤ 140 клеток в каждом месяце — в среднем {}, в самый широкий месяц {}, наибольшая {}: {}",
                dec(ratio(self.box_sum, self.box_ticks), 1),
                dec(widest, 1),
                self.box_max,
                verdict(widest <= BOX_MAX)
            ),
            format!("       по месяцам подряд (в скобках неполный месяц, он не оценивается): {}", by_month.join(", ")),
            format!(
                "п. 12: других в {NEAR} клетках вокруг, пока не спит, ≥ 1,3 — {}: {}",
                dec(near, 2),
                verdict(near >= NEAR_MIN)
            ),
            format!(
                "п. 12a: ночёвки взрослых у своей стоянки ≥ 80 %, стоянки спящих рядом совпадают у ≥ 90 % пар, переносов стоянки не от голода ≤ 2 на агента в год — {NO_CAMP}"
            ),
            format!(
                "п. 12b: ночи, когда ребёнок до {CHILD_YEARS} лет спит в {CARER_NEAR} клетках от того, кто о нём заботится, — {children}; ночей без такого взрослого {}: сравнивается с миром до «Планеты»",
                self.orphan_nights
            ),
            format!(
                "п. 12c: шагов в темноте на агента в сутки не больше 4,8 (вдвое против прежних 1,8–2,4) — {}, это {} % всех шагов ({} в сутки): {}",
                dec(dark, 2),
                dec(pct(self.dark_steps, self.steps), 2),
                dec(ratio(self.steps, self.agent_days), 0),
                verdict(dark <= DARK_STEPS_MAX)
            ),
            format!("п. 13: стоянка самой большой группы переносится 0,2–6 раз в год — {NO_CAMP}"),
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
            track.tick(&world, tick, (1, 4), light, &before, &|_| carer);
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
        assert_eq!(out.matches(NO_CAMP).count(), 2, "{out}");
        assert!(!out.contains("не проверяется"));
        let mut unjudged = String::new();
        t.text(false, &mut unjudged);
        assert_eq!(unjudged.matches("не проверяется").count(), 4, "{unjudged}");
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
