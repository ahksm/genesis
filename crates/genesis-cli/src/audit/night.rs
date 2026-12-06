//! Diagnostic rows beside item 12c: the own steps of grown agents in the
//! dark — what for, at what hour, how far from the camp. The rows have no
//! targets: they turn a guess into a table.
//!
//! The brain does not give the reason of a step to an observer (it names
//! only what it does for a child, `MemorySummary::care`). The purpose is
//! therefore read from what the audit does see, in the order of the brain's
//! own night rules (the numbers below copy `genesis-brain/src/v0.rs`): the
//! body before the step, whom the agent sees, where its camp is, and what
//! the walk ended in (the first thing it did that was not a step).
//!
//! «Dark» is light below [`DARK`] before the step, as in item 12c; a grown
//! agent is one of [`ADULT`] and older.

use super::{dec, pct};
use genesis_brain::CampMemory;
use genesis_core::{Action, EntityId, Event, EventKind, Observation, Pos, TICKS_PER_HOUR, TICKS_PER_YEAR, Tick, World};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const DARK: u16 = 300;
const ADULT: u64 = 15 * TICKS_PER_YEAR;
/// The brain's numbers: the radius of a camp; thirst and hunger that send
/// an agent out at night; how far it goes for water at the lower thirst;
/// the core temperature below which it does not lie down; what it feels as
/// cold and as hot (deci-°C).
const CAMP_RADIUS: i32 = 10;
const NIGHT_RETURN: i32 = 40;
const NIGHT_THIRST: u32 = 450_000;
/// The thirst from which an awake agent sets off to drink by day.
const THIRST_GOAL: u32 = 350_000;
const WAKE_THIRST: u32 = 750_000;
const NIGHT_HUNGER: u32 = 650_000;
const ROOST_RANGE: i32 = 32;
const CORE_CHILLED: i16 = 362;
/// The core temperature that wakes a sleeper (it then keeps moving for an
/// hour), the hunger that wakes it when food is known near, and the hunger
/// from which the world lets shivering cover a third of the cold only.
const CORE_FREEZING: i16 = 354;
const WAKE_HUNGER: u32 = 850_000;
const HUNGER_CRITICAL: u32 = 800_000;
const FEEL_COLD: i16 = 150;
const FEEL_HOT: i16 = 280;
/// A walk that has not ended after this long is closed as it is.
const WALK_MAX: Tick = 4 * TICKS_PER_HOUR;
/// Lying or standing this long without a step ends a walk.
const PAUSE: Tick = 10;
/// How far from a camp water is looked for.
const WATER_FAR: i32 = 64;

const PURPOSES: [&str; 10] = [
    "забота о ребёнке (её называет сам мозг) или ребёнок на руках",
    "выходит из воды (стоял в ней)",
    "к воде: жажда от 75 %, или от 45 % и ход кончился питьём",
    "к еде: голод от 65 % и ход кончился едой",
    "жарко: ощущает выше 28 °C",
    "домой: дальше 10 участков от стоянки, шаг к ней",
    "холод: тело ниже 36,2 °C, или проснулся и зябнет (ниже 15 °C)",
    "перекладывается: в 1 участке кто-то есть",
    "подходит к тому, кого видит дальше 1 участка",
    "никого не видит, нужды нет: к месту ночлега по памяти или иное",
];

/// What a walk ended in: the actions of the audit's table, then the ends
/// that are not an action.
const ENDS: [&str; 12] = [
    "лёг спать один",
    "лежит без сна",
    "стоит",
    "",
    "ест",
    "пьёт",
    "пара",
    "уход за ребёнком",
    "лёг спать рядом с другим",
    "шёл до света",
    "ход дольше 4 часов",
    "умер в пути",
];
const END_BESIDE: usize = 8;
const END_DAWN: usize = 9;
const END_LONG: usize = 10;
const END_DIED: usize = 11;
const END_EAT: usize = 4;
const END_DRINK: usize = 5;

/// One own step of a grown agent in the dark, as the audit saw it.
#[derive(Clone, Copy, Debug, Default)]
struct Step {
    tick: Tick,
    care: bool,
    in_water: bool,
    thirst: u32,
    hunger: u32,
    core: i16,
    felt: i16,
    /// It woke up within the hour before.
    woke: bool,
    /// It saw someone within one patch; it saw someone at all.
    beside: bool,
    seen: bool,
    /// Distance to its camp before and after the step.
    camp: Option<(i32, i32)>,
    /// In the first hour of this darkness; after midnight.
    dusk: bool,
    late: bool,
    /// The month (from 0) and the air, deci-°C.
    month: usize,
    air: i32,
}

const MONTHS: [&str; 12] = ["янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"];
const WATER: usize = 2;
const COLD: usize = 6;

/// The purpose of a step, in the order of the brain's night rules.
fn purpose(s: &Step, end: usize) -> usize {
    let cold = s.core < CORE_CHILLED || (s.woke && s.felt < FEEL_COLD);
    if s.care {
        0
    } else if s.in_water {
        1
    } else if s.thirst >= WAKE_THIRST || (s.thirst >= NIGHT_THIRST && end == END_DRINK) {
        2
    } else if s.hunger >= NIGHT_HUNGER && end == END_EAT {
        3
    } else if s.felt > FEEL_HOT {
        4
    } else if s.camp.is_some_and(|(from, to)| from > CAMP_RADIUS && to < from) {
        5
    } else if cold {
        6
    } else if s.beside {
        7
    } else if s.seen {
        8
    } else {
        9
    }
}

fn cheb(a: Pos, b: (i32, i32)) -> i32 {
    (a.x - b.0).abs().max((a.y - b.1).abs())
}

/// The patches at distance `r` from a centre (corners twice).
fn ring(r: i32) -> impl Iterator<Item = (i32, i32)> {
    (-r..=r).flat_map(move |i| [(i, -r), (i, r), (-r, i), (r, i)])
}

/// What the brain tells of an agent.
pub struct Minds<'a> {
    pub camp_of: &'a dyn Fn(EntityId) -> Option<CampMemory>,
    /// It is doing something for a child now.
    pub cares: &'a dyn Fn(EntityId) -> bool,
}

#[derive(Clone, Debug, Default)]
pub struct NightTrack {
    adult_days: u64,
    steps: u64,
    walks: u64,
    /// By purpose: steps, those within the camp radius, in the first hour
    /// of darkness, before midnight, after it.
    by: [[u64; 5]; 10],
    /// Distance from the camp before the step: up to 2, 3–10, 11–40,
    /// farther, no camp.
    bands: [u64; 5],
    hours: [u64; 24],
    ends: [u64; 12],
    /// Thirst from 45 %, from 75 %, hunger from 65 %, a chilled body,
    /// feeling cold, wet, in pain, woken within the hour, someone within
    /// one patch, someone seen farther, nobody seen.
    flags: [u64; 11],
    /// At midnight, per grown agent with a camp: distance from the camp to
    /// the nearest water (sum, count), camps with water within the camp
    /// radius and within the night range, and with none found.
    water: (u64, u64),
    water_within: [u64; 2],
    water_none: u64,
    /// By month: grown agent-days, steps in the dark, those to water and
    /// those from cold.
    months: [[u64; 4]; 12],
    /// Wakings of grown agents in the dark by what the brain was shown: a
    /// freezing core, thirst, hunger, a child, anything else.
    wakes: [u64; 5],
    /// Wakings by thirst of nursing mothers and of the others, and the
    /// agent-days of nursing mothers.
    thirsty: [u64; 2],
    nursing_days: u64,
    /// Steps from cold with a critically hungry body; the air summed over
    /// the steps from cold and over all steps.
    cold_hungry: u64,
    air: [i64; 2],
    /// Grown agents falling asleep in the dark: how many times, their
    /// thirst summed, those with the thirst that sends an awake agent to
    /// water by day and at night, their hunger summed, those critically
    /// hungry.
    asleep: [u64; 6],
    dark_from: Option<Tick>,
    woke: BTreeMap<u64, Tick>,
    pending: BTreeMap<u64, Vec<Step>>,
}

impl NightTrack {
    /// One tick, after the step: `light` is the light before it, `before`
    /// the places before it, `obs` what the brain was shown, `actions`
    /// what it decided.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        world: &World,
        tick: Tick,
        light: u16,
        before: &BTreeMap<u64, Pos>,
        obs: &[Observation],
        actions: &BTreeMap<u64, Action>,
        events: &[Event],
        minds: &Minds<'_>,
    ) {
        let state = world.state();
        let dark = light < DARK;
        self.dark_from = if dark { self.dark_from.or(Some(tick)) } else { None };
        let dusk = self.dark_from.is_some_and(|from| tick - from < TICKS_PER_HOUR);
        let minute = world.calendar().minute_of_day(tick);
        let month = usize::from(world.calendar().time(tick).month).saturating_sub(1) % 12;
        let grown = |id: EntityId| state.life.get(id).is_some_and(|l| l.age(tick) >= ADULT);
        for e in events {
            if let (EventKind::FellAsleep, Some(a)) = (&e.kind, e.agent)
                && let Some(o) = obs.iter().find(|o| o.agent == a).filter(|_| dark && grown(a))
            {
                let add = [
                    1,
                    u64::from(o.thirst),
                    u64::from(o.thirst >= THIRST_GOAL),
                    u64::from(o.thirst >= NIGHT_THIRST),
                    u64::from(o.hunger),
                    u64::from(o.hunger >= HUNGER_CRITICAL),
                ];
                for (n, x) in self.asleep.iter_mut().zip(add) {
                    *n += x;
                }
            }
            if let (EventKind::WokeUp { .. }, Some(a)) = (&e.kind, e.agent) {
                self.woke.insert(a.0, tick);
                if let Some(o) = obs.iter().find(|o| o.agent == a).filter(|_| dark && grown(a)) {
                    self.wakes[if o.core_temp <= CORE_FREEZING {
                        0
                    } else if o.thirst >= WAKE_THIRST {
                        self.thirsty[usize::from(!o.lactating)] += 1;
                        1
                    } else if o.hunger >= WAKE_HUNGER {
                        2
                    } else if o.carrying.is_some() || (minds.cares)(a) {
                        3
                    } else {
                        4
                    }] += 1;
                }
            }
        }
        if minute == 0 {
            let mut found: BTreeMap<(i32, i32), Option<i32>> = BTreeMap::new();
            for id in state.body.ids() {
                if state.life.get(id).is_none_or(|l| l.age(tick) < ADULT) {
                    continue;
                }
                self.adult_days += 1;
                self.months[month][0] += 1;
                self.nursing_days += u64::from(obs.iter().any(|o| o.agent == id && o.lactating));
                let Some(c) = (minds.camp_of)(id) else { continue };
                let d = *found.entry((c.x, c.y)).or_insert_with(|| {
                    (0..=WATER_FAR).find(|&r| ring(r).any(|(dx, dy)| world.is_water(c.x + dx, c.y + dy)))
                });
                match d {
                    Some(d) => {
                        self.water = (self.water.0 + d as u64, self.water.1 + 1);
                        self.water_within[0] += u64::from(d <= CAMP_RADIUS);
                        self.water_within[1] += u64::from(d <= ROOST_RANGE);
                    }
                    None => self.water_none += 1,
                }
            }
        }

        // Walks that end at this tick: the first thing done that is not a
        // step (lying or standing counts once it lasts).
        let walking: Vec<u64> = self.pending.keys().copied().collect();
        for a in walking {
            let (first, last) = {
                let steps = &self.pending[&a];
                (steps[0].tick, steps[steps.len() - 1].tick)
            };
            let action = actions.get(&a).copied();
            let end = if !state.body.contains(EntityId(a)) {
                Some(END_DIED)
            } else if matches!(action, Some(Action::Move(_)) | None) {
                if !dark {
                    Some(END_DAWN)
                } else if tick - first > WALK_MAX {
                    Some(END_LONG)
                } else {
                    None
                }
            } else {
                let pos = state.pos.get(EntityId(a)).copied();
                let beside = pos.is_some_and(|p| state.pos.iter().any(|(o, q)| o.0 != a && cheb(p, (q.x, q.y)) <= 1));
                match action.map(|x| super::action_index(false, x)) {
                    Some(0) if beside => Some(END_BESIDE),
                    Some(1 | 2) if tick - last < PAUSE => None,
                    i => i,
                }
            };
            if let Some(end) = end {
                self.close(a, end);
            }
        }

        if !dark {
            return;
        }
        for (id, p) in state.pos.iter() {
            let Some(from) = before.get(&id.0).filter(|b| *b != p) else { continue };
            if state.life.get(id).is_none_or(|l| l.age(tick) < ADULT) {
                continue;
            }
            let Some(o) = obs.iter().find(|o| o.agent == id) else { continue };
            if o.carried_by.is_some() {
                continue;
            }
            let others = || o.others.iter().filter(|x| !x.carried);
            let step = Step {
                tick,
                care: o.carrying.is_some() || (minds.cares)(id),
                in_water: world.is_water(from.x, from.y),
                thirst: o.thirst,
                hunger: o.hunger,
                core: o.core_temp,
                felt: o.felt_temp,
                woke: self.woke.get(&id.0).is_some_and(|w| tick - w <= TICKS_PER_HOUR),
                beside: others().any(|x| i32::from(x.dx).abs().max(i32::from(x.dy).abs()) <= 1),
                seen: others().next().is_some(),
                camp: (minds.camp_of)(id).map(|c| (cheb(*from, (c.x, c.y)), cheb(*p, (c.x, c.y)))),
                dusk,
                late: minute < 12 * 60,
                month,
                air: i32::from(world.now().air),
            };
            self.steps += 1;
            self.hours[usize::from(minute / 60) % 24] += 1;
            self.bands[match step.camp.map(|c| c.0) {
                None => 4,
                Some(d) if d <= 2 => 0,
                Some(d) if d <= CAMP_RADIUS => 1,
                Some(d) if d <= NIGHT_RETURN => 2,
                Some(_) => 3,
            }] += 1;
            let flags = [
                step.thirst >= NIGHT_THIRST,
                step.thirst >= WAKE_THIRST,
                step.hunger >= NIGHT_HUNGER,
                step.core < CORE_CHILLED,
                step.felt < FEEL_COLD,
                o.wet > 0,
                o.pain > 0,
                step.woke,
                step.beside,
                step.seen && !step.beside,
                !step.seen,
            ];
            for (n, f) in self.flags.iter_mut().zip(flags) {
                *n += u64::from(f);
            }
            self.pending.entry(id.0).or_default().push(step);
        }
    }

    fn close(&mut self, agent: u64, end: usize) {
        let Some(steps) = self.pending.remove(&agent) else { return };
        self.walks += 1;
        self.ends[end] += steps.len() as u64;
        for s in &steps {
            let p = purpose(s, end);
            self.months[s.month][1] += 1;
            self.months[s.month][2] += u64::from(p == WATER);
            self.months[s.month][3] += u64::from(p == COLD);
            self.air[1] += i64::from(s.air);
            if p == COLD {
                self.cold_hungry += u64::from(s.hunger >= HUNGER_CRITICAL);
                self.air[0] += i64::from(s.air);
            }
            let row = &mut self.by[p];
            row[0] += 1;
            row[1] += u64::from(s.camp.is_some_and(|c| c.0 <= CAMP_RADIUS));
            row[2] += u64::from(s.dusk);
            row[3] += u64::from(!s.late);
            row[4] += u64::from(s.late);
        }
    }

    /// Walks still open at the end of the run are closed as they are.
    pub fn finish(&mut self) {
        let open: Vec<u64> = self.pending.keys().copied().collect();
        for a in open {
            self.close(a, END_LONG);
        }
    }

    pub fn text(&self, out: &mut String) {
        if self.steps == 0 {
            return;
        }
        let per_day = |n: u64| dec(n as f64 / self.adult_days.max(1) as f64, 2);
        let share = |n: u64| dec(pct(n, self.steps), 0);
        let _ = writeln!(
            out,
            "    шаги взрослых (от 15 лет) в темноте — зачем, в какой час, как далеко от стоянки (строки-диагноз к п. 12c, целей нет). Мозг причину шага наружу не отдаёт: назначение выведено по порядку его ночных правил из тела перед шагом, из того, кого агент видит, где его стоянка и чем ход кончился:"
        );
        let _ = writeln!(
            out,
            "      своих шагов в темноте на взрослого в сутки {} ({} шагов за {} взрослых агенто-суток); ходов {}, в ходе в среднем {} шага",
            per_day(self.steps),
            self.steps,
            self.adult_days,
            self.walks,
            dec(self.steps as f64 / self.walks.max(1) as f64, 1)
        );
        let _ = writeln!(
            out,
            "      {:<66} {:>8} {:>7} {:>13} {:>16} {:>13} {:>15}",
            "назначение шага",
            "в сутки",
            "доля %",
            "у стоянки %",
            "1-й час тьмы %",
            "до полуночи %",
            "после полуночи %"
        );
        for (name, row) in PURPOSES.iter().zip(self.by) {
            let of = |n: u64| dec(pct(n, row[0]), 0);
            let _ = writeln!(
                out,
                "      {:<66} {:>8} {:>7} {:>13} {:>16} {:>13} {:>15}",
                name,
                per_day(row[0]),
                share(row[0]),
                of(row[1]),
                of(row[2]),
                of(row[3]),
                of(row[4])
            );
        }
        let [b0, b1, b2, b3, b4] = self.bands.map(share);
        let _ = writeln!(
            out,
            "      расстояние от своей стоянки перед шагом: до 2 участков — {b0} %, 3–{CAMP_RADIUS} — {b1} %, 11–{NIGHT_RETURN} — {b2} %, дальше {NIGHT_RETURN} — {b3} %, стоянки нет — {b4} %"
        );
        let hours: Vec<String> = (0..24)
            .map(|i| (i + 12) % 24)
            .filter(|h| self.hours[*h] * 200 >= self.steps)
            .map(|h| format!("{h} ч — {} %", share(self.hours[h])))
            .collect();
        let _ = writeln!(out, "      час суток (от полудня; часы с долей от 0,5 %): {}", hours.join(", "));
        let mut ends: Vec<(usize, u64)> = self.ends.iter().copied().enumerate().filter(|e| e.1 > 0).collect();
        ends.sort_by_key(|e| (core::cmp::Reverse(e.1), e.0));
        let ends: Vec<String> = ends.iter().map(|(i, n)| format!("{} — {} %", ENDS[*i], share(*n))).collect();
        let _ = writeln!(out, "      чем кончился ход (доля шагов): {}", ends.join(", "));
        let f = self.flags.map(share);
        let _ = writeln!(
            out,
            "      тело и соседи перед шагом (доля шагов): жажда от 45 % — {} %, от 75 % — {} %; голод от 65 % — {} %; тело ниже 36,2 °C — {} %; ощущает ниже 15 °C — {} %; мокрый — {} %; рана болит — {} %; проснулся меньше часа назад — {} %; видит кого-то в 1 участке — {} %, только дальше — {} %, никого — {} %",
            f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9], f[10]
        );
        let cold = self.by[COLD][0];
        let _ = writeln!(
            out,
            "      шаги от холода: при голоде от 80 % (критический: по правилу мира дрожь тогда покрывает втрое меньше холода) — {} %; воздух при них в среднем {} °C, при всех шагах взрослых в темноте {} °C",
            dec(pct(self.cold_hungry, cold), 0),
            dec(self.air[0] as f64 / cold.max(1) as f64 / 10.0, 1),
            dec(self.air[1] as f64 / self.steps as f64 / 10.0, 1)
        );
        let [w0, w1, w2, w3, w4] = self.wakes.map(per_day);
        let _ = writeln!(
            out,
            "      пробуждения взрослых в темноте, на взрослого в сутки: {} — тело остыло до 35,4 °C (мозг будит и час не даёт лечь снова) {w0}, жажда от 75 % {w1}, голод от 85 % {w2}, забота о ребёнке {w3}, прочее {w4}",
            per_day(self.wakes.iter().sum())
        );
        let _ = writeln!(
            out,
            "      из пробуждений от жажды: кормящие матери — {} на кормящую в сутки ({} агенто-суток кормящих, {} % взрослых), прочие взрослые — {} в сутки",
            dec(self.thirsty[0] as f64 / self.nursing_days.max(1) as f64, 2),
            self.nursing_days,
            dec(pct(self.nursing_days, self.adult_days), 0),
            dec(self.thirsty[1] as f64 / (self.adult_days - self.nursing_days).max(1) as f64, 2)
        );
        let lay = self.asleep[0].max(1);
        let _ = writeln!(
            out,
            "      засыпания взрослых в темноте, на взрослого в сутки: {}; жажда при этом в среднем {} %, от 35 % (днём с такой идут пить) — {} % засыпаний, от 45 % — {} %; голод в среднем {} %, от 80 % — {} % засыпаний",
            per_day(self.asleep[0]),
            dec(self.asleep[1] as f64 / lay as f64 / 10_000.0, 0),
            dec(pct(self.asleep[2], lay), 0),
            dec(pct(self.asleep[3], lay), 0),
            dec(self.asleep[4] as f64 / lay as f64 / 10_000.0, 0),
            dec(pct(self.asleep[5], lay), 0)
        );
        let months: Vec<String> = MONTHS
            .iter()
            .zip(self.months)
            .filter(|(_, m)| m[0] > 0)
            .map(|(name, m)| {
                let of = |n: u64| dec(n as f64 / m[0] as f64, 1);
                format!("{name} {} / {} / {}", of(m[1]), of(m[2]), of(m[3]))
            })
            .collect();
        let _ = writeln!(
            out,
            "      по месяцам, шагов в темноте на взрослого в сутки (всего / к воде / от холода): {}",
            months.join(", ")
        );
        let camps = self.water.1 + self.water_none;
        let _ = writeln!(
            out,
            "      от стоянки до ближайшей воды (в полночь, по взрослым со стоянкой): в среднем {} участков; в {CAMP_RADIUS} участках — {} % суток, в {ROOST_RANGE} (докуда мозг идёт ночью пить при жажде от 45 %) — {} %, в {WATER_FAR} нет — {} %",
            dec(self.water.0 as f64 / self.water.1.max(1) as f64, 1),
            dec(pct(self.water_within[0], camps), 0),
            dec(pct(self.water_within[1], camps), 0),
            dec(pct(self.water_none, camps), 0)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_purpose_follows_the_order_of_the_night_rules() {
        let calm = Step { core: 370, felt: 200, ..Step::default() };
        assert_eq!(purpose(&calm, 0), 9);
        assert_eq!(purpose(&Step { seen: true, ..calm }, 0), 8);
        assert_eq!(purpose(&Step { seen: true, beside: true, ..calm }, 0), 7);
        // A chilled body, or one woken and feeling cold.
        assert_eq!(purpose(&Step { core: CORE_CHILLED - 1, beside: true, ..calm }, 0), 6);
        assert_eq!(purpose(&Step { woke: true, felt: FEEL_COLD - 1, ..calm }, 0), 6);
        assert_eq!(purpose(&Step { felt: FEEL_COLD - 1, ..calm }, 0), 9);
        // Home only from beyond the camp radius and only towards it.
        assert_eq!(purpose(&Step { camp: Some((11, 10)), core: 300, ..calm }, 0), 5);
        assert_eq!(purpose(&Step { camp: Some((10, 9)), ..calm }, 0), 9);
        assert_eq!(purpose(&Step { camp: Some((11, 12)), ..calm }, 0), 9);
        assert_eq!(purpose(&Step { felt: FEEL_HOT + 1, camp: Some((11, 10)), ..calm }, 0), 4);
        // Hunger and the lower thirst count only when the walk ended in it.
        assert_eq!(purpose(&Step { hunger: NIGHT_HUNGER, ..calm }, END_EAT), 3);
        assert_eq!(purpose(&Step { hunger: NIGHT_HUNGER, ..calm }, 0), 9);
        assert_eq!(purpose(&Step { thirst: NIGHT_THIRST, hunger: NIGHT_HUNGER, ..calm }, END_DRINK), 2);
        assert_eq!(purpose(&Step { thirst: NIGHT_THIRST, ..calm }, END_EAT), 9);
        assert_eq!(purpose(&Step { thirst: WAKE_THIRST, ..calm }, 0), 2);
        assert_eq!(purpose(&Step { in_water: true, thirst: WAKE_THIRST, ..calm }, 0), 1);
        assert_eq!(purpose(&Step { care: true, in_water: true, ..calm }, 0), 0);
    }

    #[test]
    fn a_ring_holds_every_patch_at_its_distance() {
        let cells: std::collections::BTreeSet<(i32, i32)> = ring(2).collect();
        assert_eq!(cells.len(), 16);
        assert!(cells.iter().all(|(x, y)| x.abs().max(y.abs()) == 2));
        assert_eq!(ring(0).collect::<std::collections::BTreeSet<_>>().len(), 1);
    }

    #[test]
    fn a_closed_walk_is_counted_by_purpose_and_end() {
        let mut t = NightTrack::default();
        let calm = Step { core: 370, felt: 200, ..Step::default() };
        t.pending.insert(
            7,
            vec![
                Step { thirst: NIGHT_THIRST, camp: Some((3, 4)), dusk: true, ..calm },
                Step { thirst: NIGHT_THIRST, camp: Some((12, 13)), late: true, ..calm },
            ],
        );
        t.close(7, END_DRINK);
        assert_eq!((t.walks, t.ends[END_DRINK]), (1, 2));
        assert_eq!(t.by[2], [2, 1, 1, 1, 1]);
        assert!(t.pending.is_empty());
        t.pending.insert(8, vec![Step { core: CORE_CHILLED - 1, hunger: HUNGER_CRITICAL, air: -20, month: 1, ..calm }]);
        t.finish();
        assert_eq!((t.walks, t.ends[END_LONG], t.by[COLD][0]), (2, 1, 1));
        assert_eq!((t.cold_hungry, t.air, t.months[1]), (1, [-20, -20], [0, 1, 0, 1]));
        assert_eq!(t.months[0], [0, 2, 2, 0]);
    }
}
