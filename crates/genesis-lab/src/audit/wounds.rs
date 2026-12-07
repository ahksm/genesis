//! Wounds by age: every link of the chain «a step onto dangerous ground →
//! a fall → a wound → the wound walked on → infection → death», counted per
//! age class, so that an audit shows who falls, where, and how it ends
//! (plan «Планета», item 7 of 8.1 and the child deaths of part 3).
//!
//! Definitions (the world's own rules, read from outside):
//! - an own step is a tick in which the agent's place changed while nobody
//!   carried it; a carried step is the same in somebody's arms;
//! - a step is onto dangerous ground when its drop ([`step_drop`]) is at
//!   least `fall_drop`; it can end in a fall only in the dark (light below
//!   `fall_light`, read before the step) or without strength (energy below
//!   `fall_energy`, read after the step);
//! - a wound is «walked on» on a day with more than `wound_rest_steps` own
//!   steps taken with it open: the rule that lets it go bad at the day's end;
//! - a child's carer is the one its brain names as attached to, if alive,
//!   else its living mother (the definition of item 12b);
//! - a death of wound infection is counted in the age class of the
//!   infection, not of the death.

mod infants;

use super::{dec, pct, yes};
use genesis_core::{
    Activity, DeathCause, DiseaseKind, EntityId, Event, EventKind, Pos, TICKS_PER_DAY, TICKS_PER_YEAR, Tick,
    Transmission, World, step_drop,
};
use genesis_view::text;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Age classes, years: the first year of each and the label.
const CLASSES: [(u64, &str); 5] = [(0, "0–1"), (2, "2–3"), (4, "4–6"), (7, "7–14"), (15, "15+")];
const N: usize = CLASSES.len();
/// Classes below this index are children (younger than 15).
const CHILD_CLASSES: usize = 4;
/// «Beside the carer»: within this many patches.
const CARER_NEAR: i32 = 2;
/// Item 7 of 8.1: fall injuries per agent-year and wound infections per year.
const FALLS_BAND: (f64, f64) = (0.45, 1.05);
const INFECTIONS_BAND: (f64, f64) = (2.0, 5.0);
/// The brain's thresholds, read from outside for the split of steps on a
/// clean wound: pain from which it spares the wound (brain v8), hunger and
/// thirst from which it sets off to eat or drink.
const PAIN_SPARE: u16 = 100;
const HUNGER_GOAL: u32 = 250_000;
const THIRST_GOAL: u32 = 350_000;
/// Own steps with the wound since the night after which the brain rests it
/// («натруженная рана болит»), the need that still sends it out, and the
/// age below which a child goes by its carer instead.
const LIMP_SORE: u32 = 40;
const NEED_PRESSED: u32 = 650_000;
const SMALL_CHILD: u64 = 8 * TICKS_PER_YEAR;

fn class_of(age_ticks: u64) -> usize {
    let years = age_ticks / TICKS_PER_YEAR;
    CLASSES.iter().rposition(|(from, _)| years >= *from).unwrap_or(0)
}

/// The counters of one age class.
#[derive(Clone, Debug, Default)]
struct Class {
    ticks: u64,
    awake: u64,
    /// Awake ticks with energy below `fall_energy`.
    spent: u64,
    own_steps: u64,
    carried_steps: u64,
    dark_steps: u64,
    /// Own steps onto dangerous ground: in the light with strength, in the
    /// dark, without strength in the light.
    danger: [u64; 3],
    /// Falls: in the dark, without strength in the light.
    falls: [u64; 2],
    /// Falls onto a wound that was already open.
    falls_on_wound: u64,
    severity: u64,
    /// Children: the fall was beside the carer, away from it, with no
    /// living carer.
    carer: [u64; 3],
    /// Children: own steps in the dark with the carer beside, away and
    /// awake, away and asleep, with no living carer; of them in the
    /// evening (noon to midnight).
    dark_carer: [u64; 4],
    dark_evening: u64,
    /// Children: of the steps with the carer away and asleep, those that
    /// brought the child closer to it.
    dark_toward: u64,
    /// Own steps on a clean open wound: pain below [`PAIN_SPARE`] (the
    /// wound heals), a child within [`CARER_NEAR`] of its carer, hungry or
    /// thirsty, anything else.
    wound_why: [u64; 4],
    /// Own steps on a clean open wound beyond the first [`LIMP_SORE`] of
    /// the day: hunger or thirst presses, a small child, the mother of a
    /// living small child, in the dark, anything else; and the steps
    /// within the first [`LIMP_SORE`].
    sore_why: [u64; 6],
    /// Mothers of a living small child: agent-days that ended with a
    /// clean open wound, and those of them walked on.
    mother_days: [u64; 2],
    /// Children: own steps while the carer carries another one.
    sib_steps: u64,
    wound_ticks: u64,
    wound_steps: u64,
    /// Agent-days that ended with an open wound not yet infected, and
    /// those of them with more than `wound_rest_steps` own steps.
    wound_days: u64,
    walked_days: u64,
    infections: u64,
    fell_ill: u64,
    ill_severity: u64,
    /// Deaths of wound infection, by the class at the infection.
    infection_deaths: u64,
    /// Deaths by cause, at the age of the death.
    deaths: BTreeMap<String, u32>,
}

impl Class {
    fn add(&mut self, o: &Class) {
        self.ticks += o.ticks;
        self.awake += o.awake;
        self.spent += o.spent;
        self.own_steps += o.own_steps;
        self.carried_steps += o.carried_steps;
        self.dark_steps += o.dark_steps;
        for (a, b) in self.danger.iter_mut().zip(o.danger) {
            *a += b;
        }
        for (a, b) in self.falls.iter_mut().zip(o.falls) {
            *a += b;
        }
        self.falls_on_wound += o.falls_on_wound;
        self.severity += o.severity;
        for (a, b) in self.carer.iter_mut().zip(o.carer) {
            *a += b;
        }
        for (a, b) in self.dark_carer.iter_mut().zip(o.dark_carer) {
            *a += b;
        }
        self.dark_evening += o.dark_evening;
        self.dark_toward += o.dark_toward;
        for (a, b) in self.wound_why.iter_mut().zip(o.wound_why) {
            *a += b;
        }
        for (a, b) in self.sore_why.iter_mut().zip(o.sore_why) {
            *a += b;
        }
        for (a, b) in self.mother_days.iter_mut().zip(o.mother_days) {
            *a += b;
        }
        self.sib_steps += o.sib_steps;
        self.wound_ticks += o.wound_ticks;
        self.wound_steps += o.wound_steps;
        self.wound_days += o.wound_days;
        self.walked_days += o.walked_days;
        self.infections += o.infections;
        self.fell_ill += o.fell_ill;
        self.ill_severity += o.ill_severity;
        self.infection_deaths += o.infection_deaths;
        for (cause, n) in &o.deaths {
            *self.deaths.entry(cause.clone()).or_default() += n;
        }
    }

    fn falls(&self) -> u64 {
        self.falls[0] + self.falls[1]
    }
}

/// The wound numbers of one run (or of several, added up).
#[derive(Clone, Debug, Default)]
pub struct WoundTrack {
    by: [Class; N],
    /// Ticks the run lasted.
    ticks: u64,
    fall_drop: u16,
    rest_steps: u16,
    /// Agents with an open wound after the previous tick: is it infected.
    open: BTreeMap<u64, bool>,
    /// Own steps taken today with an open wound.
    walked: BTreeMap<u64, u32>,
    /// `FellIll` events: the disease, and for a wound infection the class
    /// at the infection.
    fell: BTreeMap<u64, (u16, usize)>,
    /// The class at the wound infection that has not shown yet.
    infected: BTreeMap<u64, usize>,
    /// Thirsty babies and their mothers.
    infants: infants::Infants,
}

impl WoundTrack {
    /// One tick, after the step: `light` is the light before it, `before`
    /// the places before it, `carer_of` what the brain names as the one the
    /// agent is attached to.
    pub fn tick(
        &mut self,
        world: &World,
        tick: Tick,
        light: u16,
        before: &BTreeMap<u64, Pos>,
        events: &[Event],
        carer_of: &dyn Fn(EntityId) -> Option<EntityId>,
    ) {
        let state = world.state();
        let phys = &world.config().physiology;
        let catalog = &world.config().catalog;
        (self.fall_drop, self.rest_steps) = (phys.fall_drop, phys.wound_rest_steps);
        self.ticks += 1;
        self.infants.tick(world, tick, before, events, carer_of);
        let dark = light < phys.fall_light;
        let wound_disease = |d: u16| catalog.disease(d).is_some_and(|x| x.kind == DiseaseKind::WoundInfection);

        for e in events {
            let Some(a) = e.agent else { continue };
            match &e.kind {
                EventKind::Injured { severity } => {
                    let Some(life) = state.life.get(a) else { continue };
                    let c = &mut self.by[class_of(life.age(tick))];
                    let spent = state.body.get(a).is_some_and(|b| b.energy < phys.fall_energy);
                    // A fall needs darkness or exhaustion; an injury with
                    // neither is the operator's and is not a fall.
                    if !dark && !spent {
                        continue;
                    }
                    c.falls[usize::from(!dark)] += 1;
                    c.falls_on_wound += u64::from(self.open.contains_key(&a.0));
                    c.severity += u64::from(*severity);
                    if class_of(life.age(tick)) < CHILD_CLASSES {
                        let alive = |c: &EntityId| state.body.contains(*c);
                        let carer = carer_of(a).filter(alive).or_else(|| life.mother.filter(alive));
                        let near = carer
                            .and_then(|k| Some((state.pos.get(k)?, state.pos.get(a)?)))
                            .map(|(k, p)| (k.x - p.x).abs().max((k.y - p.y).abs()) <= CARER_NEAR);
                        c.carer[match near {
                            Some(true) => 0,
                            Some(false) => 1,
                            None => 2,
                        }] += 1;
                    }
                }
                EventKind::Infected { disease, via: Transmission::Wound } if wound_disease(*disease) => {
                    let class = state.life.get(a).map_or(N - 1, |l| class_of(l.age(tick)));
                    self.by[class].infections += 1;
                    self.infected.insert(a.0, class);
                }
                EventKind::FellIll { disease, severity } => {
                    let class = self.infected.remove(&a.0).filter(|_| wound_disease(*disease));
                    if let Some(class) = class {
                        self.by[class].fell_ill += 1;
                        self.by[class].ill_severity += u64::from(*severity);
                    }
                    self.fell.insert(e.id.0, (*disease, class.unwrap_or(N - 1)));
                }
                EventKind::Died { cause, age_ticks } => {
                    let ill = e.cause.and_then(|c| self.fell.get(&c.0)).filter(|_| *cause == DeathCause::Illness);
                    let name = match ill {
                        Some((d, _)) => text::disease_name(catalog, *d).to_string(),
                        None => text::death_cause(*cause).1.to_string(),
                    };
                    if let Some((d, class)) = ill
                        && wound_disease(*d)
                    {
                        self.by[*class].infection_deaths += 1;
                    }
                    *self.by[class_of(*age_ticks)].deaths.entry(name).or_default() += 1;
                    self.infected.remove(&a.0);
                }
                _ => {}
            }
        }

        let day_end = world.calendar().is_day_end(tick);
        let mut open = BTreeMap::new();
        let mother_of_small = |id: EntityId| {
            state.life.iter().any(|(c, l)| l.mother == Some(id) && l.age(tick) < SMALL_CHILD && state.body.contains(c))
        };
        for (id, body) in state.body.iter() {
            let (Some(life), Some(p)) = (state.life.get(id), state.pos.get(id)) else { continue };
            let class = class_of(life.age(tick));
            let c = &mut self.by[class];
            c.ticks += 1;
            let asleep = matches!(state.activity.get(id), Some(Activity::Asleep { .. }));
            let spent = body.energy < phys.fall_energy;
            c.awake += u64::from(!asleep);
            c.spent += u64::from(!asleep && spent);
            let injury = state.health.get(id).and_then(|h| h.injury);
            c.wound_ticks += u64::from(injury.is_some());
            let was_open = self.open.get(&id.0).copied();
            if let Some(from) = before.get(&id.0).filter(|b| *b != p) {
                if state.reproduction.get(id).is_some_and(|r| r.carried_by.is_some()) {
                    c.carried_steps += 1;
                } else {
                    c.own_steps += 1;
                    c.dark_steps += u64::from(dark);
                    let mut beside_carer = false;
                    if class < CHILD_CLASSES {
                        let alive = |k: &EntityId| state.body.contains(*k);
                        let carer = carer_of(id).filter(alive).or_else(|| life.mother.filter(alive));
                        let held = carer.and_then(|k| state.reproduction.get(k)).and_then(|r| r.carrying);
                        c.sib_steps += u64::from(held.is_some_and(|h| h != id));
                        let cpos = carer.and_then(|k| state.pos.get(k));
                        beside_carer = cpos.is_some_and(|q| (q.x - p.x).abs().max((q.y - p.y).abs()) <= CARER_NEAR);
                        if dark {
                            let closer = cpos.is_some_and(|q| {
                                (q.x - p.x).abs().max((q.y - p.y).abs())
                                    < (q.x - from.x).abs().max((q.y - from.y).abs())
                            });
                            let near = carer.and_then(|k| Some((k, state.pos.get(k)?))).map(|(k, q)| {
                                let asleep = matches!(state.activity.get(k), Some(Activity::Asleep { .. }));
                                ((q.x - p.x).abs().max((q.y - p.y).abs()) <= CARER_NEAR, asleep)
                            });
                            c.dark_carer[match near {
                                Some((true, _)) => 0,
                                Some((false, false)) => 1,
                                Some((false, true)) => 2,
                                None => 3,
                            }] += 1;
                            c.dark_toward += u64::from(matches!(near, Some((false, true))) && closer);
                            c.dark_evening += u64::from(tick % TICKS_PER_DAY >= TICKS_PER_DAY / 2);
                        }
                    }
                    let (here, there) = (world.patch(from.x, from.y), world.patch(p.x, p.y));
                    if step_drop(here.elevation, there.elevation, there.rugged) >= phys.fall_drop {
                        c.danger[if dark {
                            1
                        } else if spent {
                            2
                        } else {
                            0
                        }] += 1;
                    }
                    if was_open == Some(false) {
                        let pain = injury.map_or(0, |i| i.severity_at(tick));
                        c.wound_why[if pain < PAIN_SPARE {
                            0
                        } else if beside_carer {
                            1
                        } else if body.hunger >= HUNGER_GOAL || body.thirst >= THIRST_GOAL {
                            2
                        } else {
                            3
                        }] += 1;
                        let so_far = self.walked.get(&id.0).copied().unwrap_or(0);
                        c.sore_why[if so_far < LIMP_SORE {
                            5
                        } else if body.hunger >= NEED_PRESSED || body.thirst >= NEED_PRESSED {
                            0
                        } else if life.age(tick) < SMALL_CHILD {
                            1
                        } else if mother_of_small(id) {
                            2
                        } else if dark {
                            3
                        } else {
                            4
                        }] += 1;
                    }
                    if was_open.is_some() {
                        c.wound_steps += 1;
                        *self.walked.entry(id.0).or_default() += 1;
                    }
                }
            }
            if day_end && was_open == Some(false) {
                c.wound_days += 1;
                let walked = self.walked.get(&id.0).copied().unwrap_or(0) > u32::from(phys.wound_rest_steps);
                c.walked_days += u64::from(walked);
                if mother_of_small(id) {
                    c.mother_days[0] += 1;
                    c.mother_days[1] += u64::from(walked);
                }
            }
            if let Some(i) = injury {
                open.insert(id.0, i.infected);
            }
        }
        if day_end {
            self.walked.clear();
        }
        self.open = open;
    }

    /// Adds the numbers of another run (the per-agent state is not kept).
    pub fn add(&mut self, other: &WoundTrack) {
        for (a, b) in self.by.iter_mut().zip(&other.by) {
            a.add(b);
        }
        self.ticks += other.ticks;
        self.infants.add(&other.infants);
        (self.fall_drop, self.rest_steps) = (other.fall_drop, other.rest_steps);
    }

    fn all(&self) -> Class {
        let mut all = Class::default();
        for c in &self.by {
            all.add(c);
        }
        all
    }

    fn years(&self) -> f64 {
        self.ticks as f64 / TICKS_PER_YEAR as f64
    }

    /// Falls per agent-year and wound infections per year (item 7).
    pub fn item7(&self) -> (f64, f64) {
        let all = self.all();
        let agent_years = all.ticks as f64 / TICKS_PER_YEAR as f64;
        (
            if agent_years > 0.0 { all.falls() as f64 / agent_years } else { 0.0 },
            if self.ticks > 0 { all.infections as f64 / self.years() } else { 0.0 },
        )
    }

    /// The table by age class.
    pub fn text(&self, out: &mut String) {
        let all = self.all();
        let cols: Vec<&Class> = self.by.iter().chain(std::iter::once(&all)).collect();
        let _ = writeln!(
            out,
            "  раны по возрасту (опасный участок — перепад шага ≥ {} дм; рана натружена — больше {} своих шагов за сутки):",
            self.fall_drop, self.rest_steps
        );
        let _ = write!(out, "    {:<58}", "возраст, лет");
        for (_, label) in CLASSES {
            let _ = write!(out, "{label:>9}");
        }
        let _ = writeln!(out, "{:>9}", "все");
        let mut row = |label: &str, f: &dyn Fn(&Class) -> String| {
            let _ = write!(out, "    {label:<58}");
            for c in &cols {
                let _ = write!(out, "{:>9}", f(c));
            }
            let _ = writeln!(out);
        };
        let years = |c: &Class| c.ticks as f64 / TICKS_PER_YEAR as f64;
        let days = |c: &Class| c.ticks as f64 / TICKS_PER_DAY as f64;
        let per = |n: u64, of: f64, places: usize| if of > 0.0 { dec(n as f64 / of, places) } else { "—".into() };
        let share = |n: u64, of: u64| if of > 0 { dec(pct(n, of), 1) } else { "—".into() };
        row("человеко-лет", &|c| dec(years(c), 1));
        row("своих шагов в сутки", &|c| per(c.own_steps, days(c), 0));
        row("шагов на руках в сутки", &|c| per(c.carried_steps, days(c), 0));
        row("своих шагов в темноте в сутки", &|c| per(c.dark_steps, days(c), 2));
        row("  дети: опекун рядом (до 2 участков)", &|c| per(c.dark_carer[0], days(c), 2));
        row("    опекун вдали и не спит", &|c| per(c.dark_carer[1], days(c), 2));
        row("    опекун вдали и спит", &|c| per(c.dark_carer[2], days(c), 2));
        row("      из них шаг к опекуну", &|c| per(c.dark_toward, days(c), 2));
        row("    опекуна нет в живых", &|c| per(c.dark_carer[3], days(c), 2));
        row("    из них вечером (с полудня до полуночи), %", &|c| {
            share(c.dark_evening, c.dark_carer.iter().sum())
        });
        row("дети: своих шагов в сутки, пока опекун несёт другого", &|c| {
            per(c.sib_steps, days(c), 0)
        });
        row("без сил, % времени бодрствования", &|c| share(c.spent, c.awake));
        row("шагов на опасный участок в сутки: на свету и с силами", &|c| {
            per(c.danger[0], days(c), 2)
        });
        row("  в темноте", &|c| per(c.danger[1], days(c), 3));
        row("  без сил на свету", &|c| per(c.danger[2], days(c), 3));
        row("таких шагов в темноте или без сил на человека в год", &|c| {
            per(c.danger[1] + c.danger[2], years(c), 1)
        });
        row("падений на человека в год: в темноте", &|c| per(c.falls[0], years(c), 2));
        row("  без сил на свету", &|c| per(c.falls[1], years(c), 2));
        row("падений всего (в темноте + без сил)", &|c| {
            format!("{}+{}", c.falls[0], c.falls[1])
        });
        row("  из них на ещё открытую рану", &|c| c.falls_on_wound.to_string());
        row("  средняя тяжесть раны, ‰", &|c| per(c.severity, c.falls() as f64, 0));
        row("дети: упал рядом с опекуном (до 2 участков)", &|c| c.carer[0].to_string());
        row("  вдали от опекуна", &|c| c.carer[1].to_string());
        row("  опекуна нет в живых", &|c| c.carer[2].to_string());
        row("дней с открытой раной на человека в год", &|c| {
            per(c.wound_ticks, years(c) * TICKS_PER_DAY as f64, 1)
        });
        row("своих шагов в сутки с открытой раной", &|c| {
            per(c.wound_steps, c.wound_ticks as f64 / TICKS_PER_DAY as f64, 0)
        });
        let wound_days = |c: &Class| c.wound_ticks as f64 / TICKS_PER_DAY as f64;
        row("  с чистой раной: боль слабее 100 (рана подживает)", &|c| {
            per(c.wound_why[0], wound_days(c), 0)
        });
        row("    ребёнок рядом с опекуном (до 2 участков)", &|c| {
            per(c.wound_why[1], wound_days(c), 0)
        });
        row("    голоден (≥ 25 %) или хочет пить (≥ 35 %)", &|c| {
            per(c.wound_why[2], wound_days(c), 0)
        });
        row("    прочие", &|c| per(c.wound_why[3], wound_days(c), 0));
        row("  с чистой раной: первые 40 шагов после ночи", &|c| {
            per(c.sore_why[5], wound_days(c), 0)
        });
        row("    дальше: голод или жажда от 65 %", &|c| per(c.sore_why[0], wound_days(c), 0));
        row("    малыш до 8 лет", &|c| per(c.sore_why[1], wound_days(c), 0));
        row("    мать малыша до 8 лет", &|c| per(c.sore_why[2], wound_days(c), 0));
        row("    в темноте", &|c| per(c.sore_why[3], wound_days(c), 0));
        row("    прочие", &|c| per(c.sore_why[4], wound_days(c), 0));
        row("суток с ещё чистой раной", &|c| c.wound_days.to_string());
        row("  из них рана натружена", &|c| c.walked_days.to_string());
        row("  доля, %", &|c| share(c.walked_days, c.wound_days));
        row("  матери малышей до 8 лет: суток с чистой раной", &|c| {
            c.mother_days[0].to_string()
        });
        row("    из них рана натружена, %", &|c| share(c.mother_days[1], c.mother_days[0]));
        row("воспалений раны", &|c| c.infections.to_string());
        row("  на 100 падений", &|c| per(c.infections * 100, c.falls() as f64, 0));
        row("  дошло до болезни", &|c| c.fell_ill.to_string());
        row("  средняя тяжесть болезни, ‰", &|c| per(c.ill_severity, c.fell_ill as f64, 0));
        row("умерли от воспаления раны (по возрасту заражения)", &|c| {
            c.infection_deaths.to_string()
        });
        row("  доля воспалений, кончившихся смертью, %", &|c| {
            share(c.infection_deaths, c.infections)
        });
        row("умерло всего (по возрасту смерти)", &|c| {
            c.deaths.values().sum::<u32>().to_string()
        });
        let causes: Vec<String> = all.deaths.keys().cloned().collect();
        for cause in &causes {
            row(&format!("  {cause}"), &|c| c.deaths.get(cause).copied().unwrap_or(0).to_string());
        }
        self.infants.text(out);
    }
}

/// The table over all seeds together and item 7 of 8.1, judged on the
/// seeds together (start places on a ground without an edge differ in
/// ruggedness), with the numbers of each seed beside it.
pub fn summary(runs: &[(u64, &WoundTrack)], judge: bool, out: &mut String) {
    let mut pooled = WoundTrack::default();
    for (_, t) in runs {
        pooled.add(t);
    }
    if runs.len() > 1 {
        let _ = writeln!(out, "Раны по возрасту, все зёрна вместе:");
        pooled.text(out);
    }
    let falls = pooled.item7().0;
    let infections = runs.iter().map(|(_, t)| t.item7().1).sum::<f64>() / runs.len().max(1) as f64;
    let each = |f: &dyn Fn(&WoundTrack) -> f64| {
        runs.iter().map(|(seed, t)| format!("зерно {seed} — {}", dec(f(t), 2))).collect::<Vec<_>>().join(", ")
    };
    let verdict = |v: f64, band: (f64, f64)| {
        if judge {
            yes((band.0..=band.1).contains(&v))
        } else {
            "не проверяется (цель прогонов до 5 лет)"
        }
    };
    let _ = writeln!(
        out,
        "п. 7: падений на агента в год 0,45–1,05, по всем зёрнам вместе — {}: {} ({})",
        dec(falls, 2),
        verdict(falls, FALLS_BAND),
        each(&|t| t.item7().0)
    );
    let _ = writeln!(
        out,
        "п. 7: воспалений раны в год 2–5, среднее по зёрнам — {}: {} ({})",
        dec(infections, 2),
        verdict(infections, INFECTIONS_BAND),
        each(&|t| t.item7().1)
    );
}
