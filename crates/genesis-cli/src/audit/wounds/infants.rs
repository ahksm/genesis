//! Thirsty babies: where the mother is while a child under two cries of
//! thirst, and whether she has milk (a child under the solid-food age
//! drinks nothing else). Read from outside, by the world's own rules:
//! - a baby is thirsty from the cry level (`distress`);
//! - its mother is the living mother, else the living one its brain names
//!   as attached to; «beside» is within one patch (she can nurse it);
//! - her milk carries less water from the first value of `milk_fails` of
//!   her own thirst and none from the second;
//! - every baby that dies of thirst gets a line about the hours since its
//!   thirst last rose above the cry level.

use super::super::{dec, pct};
use genesis_core::{Activity, DeathCause, EntityId, Event, EventKind, Pos, TICKS_PER_DAY, TICKS_PER_YEAR, Tick, World};
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Age columns: from this many days, with the label.
const AGES: [(u64, &str); 3] = [(0, "до 6 мес"), (183, "6–12 мес"), (365, "1–2 года")];
const N: usize = AGES.len();
const BABY: Tick = 2 * TICKS_PER_YEAR;
/// A sibling that keeps its mother at the camp when it looks ill: on
/// foot and younger than this (the brain's small child, about 8 years).
const SMALL: Tick = 8 * TICKS_PER_YEAR;
/// Water is looked for this far around the mother when her baby dies.
const WATER_LOOK: i32 = 24;
/// At most this many deaths are told one by one.
const CASES: usize = 40;

fn far(a: Pos, b: Pos) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

#[derive(Clone, Debug, Default)]
struct Col {
    ticks: u64,
    nursed: u64,
    /// Nursed while the mother's thirst left no water in the milk.
    nursed_dry: u64,
    /// Baby ticks with a living mother, and those with her thirst at or
    /// above the first and the second value of `milk_fails`.
    mother: u64,
    mother_parched: [u64; 2],
    thirsty: u64,
    no_mother: u64,
    /// Mother asleep: beside, away.
    asleep: [u64; 2],
    /// Mother awake beside: nursing right now, not lactating, her thirst
    /// leaves no water in the milk, her thirst thins the milk, other.
    beside: [u64; 5],
    away: u64,
    away_far: u64,
    /// Thirsty ticks with a living mother: sums of her thirst and hunger
    /// (‰ of the scale), ticks with her wound open, with an illness that
    /// shows, with another small child of hers on foot looking ill.
    m_thirst: u64,
    m_hunger: u64,
    m_wound: u64,
    m_ill: u64,
    sib_ill: u64,
    /// In the mother's arms, in another's, on the ground.
    held: [u64; 3],
    deaths: u32,
}

impl Col {
    fn add(&mut self, o: &Col) {
        self.ticks += o.ticks;
        self.nursed += o.nursed;
        self.nursed_dry += o.nursed_dry;
        self.mother += o.mother;
        self.thirsty += o.thirsty;
        self.no_mother += o.no_mother;
        self.away += o.away;
        self.away_far += o.away_far;
        self.m_thirst += o.m_thirst;
        self.m_hunger += o.m_hunger;
        self.m_wound += o.m_wound;
        self.m_ill += o.m_ill;
        self.sib_ill += o.sib_ill;
        self.deaths += o.deaths;
        for (a, b) in self.mother_parched.iter_mut().zip(o.mother_parched) {
            *a += b;
        }
        for (a, b) in self.asleep.iter_mut().zip(o.asleep) {
            *a += b;
        }
        for (a, b) in self.beside.iter_mut().zip(o.beside) {
            *a += b;
        }
        for (a, b) in self.held.iter_mut().zip(o.held) {
            *a += b;
        }
    }
}

/// The hours since a baby's thirst last rose above the cry level.
#[derive(Clone, Debug, Default)]
struct Episode {
    ticks: u32,
    nursed: u32,
    no_mother: u32,
    asleep: u32,
    beside: u32,
    away: u32,
    wound: u32,
    sib_ill: u32,
    in_arms: u32,
    steps: u32,
    /// The mother's thirst: at the start, the highest, the last; her last
    /// hunger, place and whether she still had milk.
    thirst: [u32; 3],
    hunger: u32,
    at: Option<Pos>,
    name: Option<EntityId>,
    lactating: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Infants {
    by: [Col; N],
    episodes: BTreeMap<u64, Episode>,
    cases: Vec<String>,
}

impl Infants {
    pub fn tick(
        &mut self,
        world: &World,
        tick: Tick,
        before: &BTreeMap<u64, Pos>,
        events: &[Event],
        carer_of: &dyn Fn(EntityId) -> Option<EntityId>,
    ) {
        let state = world.state();
        let life = &world.config().catalog.life;
        for e in events {
            let (Some(a), EventKind::Died { cause: DeathCause::Dehydration, age_ticks }) = (e.agent, &e.kind) else {
                continue;
            };
            if *age_ticks >= BABY {
                continue;
            }
            self.by[col_of(*age_ticks)].deaths += 1;
            let ep = self.episodes.remove(&a.0).unwrap_or_default();
            if self.cases.len() < CASES {
                self.cases.push(case(world, a, *age_ticks, &ep));
            }
        }
        let mut seen = Vec::new();
        for (id, l) in state.life.iter() {
            let age = l.age(tick);
            let (Some(body), Some(p)) = (state.body.get(id), state.pos.get(id)) else { continue };
            if age >= BABY {
                continue;
            }
            let c = &mut self.by[col_of(age)];
            c.ticks += 1;
            let alive = |k: &EntityId| state.body.contains(*k);
            let m = l.mother.filter(alive).or_else(|| carer_of(id).filter(alive));
            let mother = m.and_then(|m| Some((m, state.body.get(m)?, *state.pos.get(m)?)));
            let nursed = state.reproduction.get(id).and_then(|r| r.nursed).is_some_and(|(t, _)| t == tick);
            c.nursed += u64::from(nursed);
            if let Some((_, mb, _)) = mother {
                c.mother += 1;
                c.mother_parched[0] += u64::from(mb.thirst >= life.milk_fails.0);
                c.mother_parched[1] += u64::from(mb.thirst >= life.milk_fails.1);
                c.nursed_dry += u64::from(nursed && mb.thirst >= life.milk_fails.1);
            }
            if body.thirst < life.distress {
                continue;
            }
            seen.push(id.0);
            c.thirsty += 1;
            let ep = self.episodes.entry(id.0).or_default();
            ep.ticks += 1;
            ep.nursed += u32::from(nursed);
            let held = state.reproduction.get(id).and_then(|r| r.carried_by);
            let Some((m, mb, mp)) = mother else {
                c.no_mother += 1;
                c.held[if held.is_some() { 1 } else { 2 }] += 1;
                ep.no_mother += 1;
                continue;
            };
            c.held[match held {
                Some(h) if h == m => 0,
                Some(_) => 1,
                None => 2,
            }] += 1;
            let asleep = matches!(state.activity.get(m), Some(Activity::Asleep { .. }));
            let near = far(mp, *p) <= 1;
            let lactating = state.reproduction.get(m).is_some_and(|r| r.is_lactating());
            let health = state.health.get(m);
            let wound = health.is_some_and(|h| h.injury.is_some());
            let sib_ill = state.life.iter().any(|(s, sl)| {
                s != id
                    && sl.mother == Some(m)
                    && sl.age(tick) < SMALL
                    && state.reproduction.get(s).is_none_or(|r| r.carried_by.is_none())
                    && state.health.get(s).is_some_and(|h| h.visibly_ill())
            });
            c.m_thirst += u64::from(mb.thirst / 1000);
            c.m_hunger += u64::from(mb.hunger / 1000);
            c.m_wound += u64::from(wound);
            c.m_ill += u64::from(!wound && health.is_some_and(|h| h.visibly_ill()));
            c.sib_ill += u64::from(sib_ill);
            if asleep {
                c.asleep[usize::from(!near)] += 1;
                ep.asleep += 1;
            } else if near {
                c.beside[if nursed {
                    0
                } else if !lactating {
                    1
                } else if mb.thirst >= life.milk_fails.1 {
                    2
                } else if mb.thirst >= life.milk_fails.0 {
                    3
                } else {
                    4
                }] += 1;
                ep.beside += 1;
            } else {
                c.away += 1;
                c.away_far += far(mp, *p) as u64;
                ep.away += 1;
            }
            if ep.ticks == 1 {
                ep.thirst[0] = mb.thirst;
            }
            ep.thirst[1] = ep.thirst[1].max(mb.thirst);
            ep.thirst[2] = mb.thirst;
            ep.hunger = mb.hunger;
            ep.wound += u32::from(wound);
            ep.sib_ill += u32::from(sib_ill);
            ep.in_arms += u32::from(held == Some(m));
            ep.steps += u32::from(before.get(&m.0).is_some_and(|b| *b != mp));
            ep.at = Some(mp);
            ep.name = Some(m);
            ep.lactating = lactating;
        }
        self.episodes.retain(|id, _| seen.contains(id));
    }

    pub fn add(&mut self, other: &Infants) {
        for (a, b) in self.by.iter_mut().zip(&other.by) {
            a.add(b);
        }
        self.cases.extend(other.cases.iter().cloned());
    }

    pub fn text(&self, out: &mut String) {
        let mut all = Col::default();
        for c in &self.by {
            all.add(c);
        }
        let cols: Vec<&Col> = self.by.iter().chain(std::iter::once(&all)).collect();
        let _ = writeln!(
            out,
            "  жажда грудных (плач — жажда от 50 %; мать рядом — не дальше 1 участка; молоко без воды — жажда матери от 90 %, убывает от 60 %):"
        );
        let _ = write!(out, "    {:<58}", "возраст");
        for (_, label) in AGES {
            let _ = write!(out, "{label:>10}");
        }
        let _ = writeln!(out, "{:>10}", "все");
        let mut row = |label: &str, f: &dyn Fn(&Col) -> String| {
            let _ = write!(out, "    {label:<58}");
            for c in &cols {
                let _ = write!(out, "{:>10}", f(c));
            }
            let _ = writeln!(out);
        };
        let days = |c: &Col| c.ticks as f64 / TICKS_PER_DAY as f64;
        let per = |n: u64, of: f64, places: usize| if of > 0.0 { dec(n as f64 / of, places) } else { "—".into() };
        let hours = |n: u64| dec(n as f64 / 60.0, 0);
        let share = |n: u64, of: u64| if of > 0 { dec(pct(n, of), 1) } else { "—".into() };
        let with = |c: &Col| c.thirsty - c.no_mother;
        row("детей-суток", &|c| dec(days(c), 0));
        row("минут у груди в сутки", &|c| per(c.nursed, days(c), 1));
        row("  из них молоко без воды, %", &|c| share(c.nursed_dry, c.nursed));
        row("мать жива: её жажда от 60 %, % времени", &|c| {
            share(c.mother_parched[0], c.mother)
        });
        row("  от 90 %, % времени", &|c| share(c.mother_parched[1], c.mother));
        row("часов с жаждой от 50 % (плач)", &|c| hours(c.thirsty));
        row("  на ребёнка в сутки", &|c| per(c.thirsty, days(c) * 60.0, 2));
        row("  матери нет в живых, ч", &|c| hours(c.no_mother));
        row("  мать спит рядом, ч", &|c| hours(c.asleep[0]));
        row("  мать спит вдали, ч", &|c| hours(c.asleep[1]));
        row("  мать не спит, рядом: кормит в эту минуту, ч", &|c| hours(c.beside[0]));
        row("    молока нет (не кормящая), ч", &|c| hours(c.beside[1]));
        row("    её жажда от 90 % (молоко без воды), ч", &|c| hours(c.beside[2]));
        row("    её жажда 60–90 % (воды в молоке мало), ч", &|c| hours(c.beside[3]));
        row("    не кормит по другой причине (пауза, занята), ч", &|c| {
            hours(c.beside[4])
        });
        row("  мать не спит, вдали, ч", &|c| hours(c.away));
        row("    в среднем участков до неё", &|c| per(c.away_far, c.away as f64, 1));
        row("в эти часы (мать жива): её жажда, %", &|c| {
            per(c.m_thirst, with(c) as f64 * 10.0, 0)
        });
        row("  её голод, %", &|c| per(c.m_hunger, with(c) as f64 * 10.0, 0));
        row("  у неё открытая рана, % часов", &|c| share(c.m_wound, with(c)));
        row("  у неё видимая болезнь, % часов", &|c| share(c.m_ill, with(c)));
        row("  другой её малыш на ногах выглядит больным, % часов", &|c| {
            share(c.sib_ill, with(c))
        });
        row("  ребёнок на руках у матери, % часов", &|c| share(c.held[0], c.thirsty));
        row("  на руках у другого, % часов", &|c| share(c.held[1], c.thirsty));
        row("  на земле, % часов", &|c| share(c.held[2], c.thirsty));
        row("умерли от жажды", &|c| c.deaths.to_string());
        for line in &self.cases {
            let _ = writeln!(out, "    {line}");
        }
    }
}

fn col_of(age: Tick) -> usize {
    let days = age / TICKS_PER_DAY;
    AGES.iter().rposition(|(from, _)| days >= *from).unwrap_or(0)
}

/// One death of thirst, told from the hours since the cry began.
fn case(world: &World, id: EntityId, age: Tick, ep: &Episode) -> String {
    let h = |n: u32| dec(f64::from(n) / 60.0, 1);
    let p = |v: u32| v / 10_000;
    let water = ep.at.map(|at| {
        let mut best: Option<i32> = None;
        for dy in -WATER_LOOK..=WATER_LOOK {
            for dx in -WATER_LOOK..=WATER_LOOK {
                let d = dx.abs().max(dy.abs());
                if best.is_none_or(|b| d < b) && world.is_water(at.x + dx, at.y + dy) {
                    best = Some(d);
                }
            }
        }
        match best {
            Some(d) => format!("вода от матери в {d} уч."),
            None => format!("воды нет в {WATER_LOOK} уч. от матери"),
        }
    });
    let mother = match ep.name {
        Some(m) => format!(
            "мать A{}: не спит рядом {} ч, спит {} ч, вдали {} ч, нет в живых {} ч; у груди {} мин; её жажда {} → до {} → {} %, голод {} %, {}; рана у неё {} ч, больной малыш на ногах {} ч; её шагов {}; у неё на руках {} ч; {}",
            m.0,
            h(ep.beside),
            h(ep.asleep),
            h(ep.away),
            h(ep.no_mother),
            ep.nursed,
            p(ep.thirst[0]),
            p(ep.thirst[1]),
            p(ep.thirst[2]),
            p(ep.hunger),
            if ep.lactating { "кормящая" } else { "молока нет" },
            h(ep.wound),
            h(ep.sib_ill),
            ep.steps,
            h(ep.in_arms),
            water.unwrap_or_default(),
        ),
        None => format!("матери нет в живых {} ч; у груди {} мин", h(ep.no_mother), ep.nursed),
    };
    format!("A{}, {} дн.: плач от жажды {} ч; {mother}", id.0, age / TICKS_PER_DAY, h(ep.ticks))
}
