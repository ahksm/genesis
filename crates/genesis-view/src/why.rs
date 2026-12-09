//! The decision trail («Why?») and the dossier of an agent.
//!
//! The trail is what each agent did and the cause its brain recorded for
//! it, from the input log (see `docs/decision-log.md`). The last day is
//! kept in memory as runs: consecutive ticks with the same action and the
//! same cause are one run. Older ticks are read from the log on disk.
//!
//! The dossier puts together what the world and its logs say about one
//! agent: birth, age, kin, life events, condition, places and what it
//! learned. Texts here are in English.

use crate::family::Person;
use crate::live::Live;
use crate::model::{CellOut, DateOut};
use crate::text;
use genesis_brain::{Cause, Drive, Rule, Target};
use genesis_core::{Action, Calendar, Decision, Dir, Sex, TICKS_PER_DAY, TICKS_PER_YEAR, Tick};
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};

/// Ticks of the trail kept in memory (one day).
pub const TRAIL_TICKS: Tick = TICKS_PER_DAY;
/// Most runs kept in memory per agent.
pub const TRAIL_RUNS: usize = 2000;
/// Most ticks one `/v1/agents/{id}/decisions` answer covers (one day).
pub const DECISIONS_MAX_TICKS: Tick = TICKS_PER_DAY;

/// Ticks in a row with the same action and the same cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub from: Tick,
    pub to: Tick,
    /// The action of the first tick of the run (a walk keeps its run as
    /// its direction changes).
    pub action: Action,
    /// `None`: recorded without a cause (an old world, or a brain that
    /// does not tell).
    pub cause: Option<Cause>,
}

/// Steps in any direction are one kind of action; the rest must match.
fn same_action(a: Action, b: Action) -> bool {
    matches!((a, b), (Action::Move(_), Action::Move(_))) || a == b
}

impl Run {
    /// Takes in the decision of the tick after the run, if it continues it.
    fn extend(&mut self, tick: Tick, action: Action, cause: Option<Cause>) -> bool {
        if self.to + 1 == tick && same_action(self.action, action) && self.cause == cause {
            self.to = tick;
            true
        } else {
            false
        }
    }
}

/// Folds decisions (oldest first) into runs.
pub fn runs_of(rows: impl IntoIterator<Item = (Tick, Action, Option<Cause>)>) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for (tick, action, cause) in rows {
        if out.last_mut().is_some_and(|r| r.extend(tick, action, cause)) {
            continue;
        }
        out.push(Run { from: tick, to: tick, action, cause });
    }
    out
}

/// The recent trail of every agent.
#[derive(Clone, Debug, Default)]
pub struct Trail {
    runs: BTreeMap<u64, VecDeque<Run>>,
    /// The first tick the trail holds for everyone alive then.
    pub since: Option<Tick>,
    /// The last tick taken in.
    pub last: Option<Tick>,
}

impl Trail {
    /// Takes in the decisions of `tick` and their causes (empty when the
    /// brain does not tell).
    pub fn push(&mut self, tick: Tick, decisions: &[Decision], causes: &[Cause]) {
        for (i, d) in decisions.iter().enumerate() {
            let cause = causes.get(i).copied();
            let list = self.runs.entry(d.agent.0).or_default();
            if list.back_mut().is_some_and(|r| r.extend(tick, d.action, cause)) {
                continue;
            }
            list.push_back(Run { from: tick, to: tick, action: d.action, cause });
            if list.len() > TRAIL_RUNS {
                list.pop_front();
            }
        }
        self.since.get_or_insert(tick);
        self.last = Some(tick);
        // Once a simulated hour the old runs and the dead go.
        if tick.is_multiple_of(60) {
            self.forget_before(tick.saturating_sub(TRAIL_TICKS));
        }
    }

    fn forget_before(&mut self, start: Tick) {
        self.runs.retain(|_, list| {
            while list.front().is_some_and(|r| r.to < start) {
                list.pop_front();
            }
            !list.is_empty()
        });
        if self.since.is_some_and(|s| s < start) {
            self.since = Some(start);
        }
    }

    /// The runs of `agent` that touch `from..=to`, cut to it.
    pub fn runs(&self, agent: u64, from: Tick, to: Tick) -> Vec<Run> {
        let Some(list) = self.runs.get(&agent) else { return Vec::new() };
        list.iter()
            .filter(|r| r.to >= from && r.from <= to)
            .map(|r| Run { from: r.from.max(from), to: r.to.min(to), ..*r })
            .collect()
    }

    /// The latest run of `agent`, if it decided lately.
    pub fn now(&self, agent: u64) -> Option<Run> {
        let run = self.runs.get(&agent)?.back().copied()?;
        (Some(run.to) == self.last).then_some(run)
    }
}

// Words.

fn dir_words(d: Dir) -> &'static str {
    match d {
        Dir::N => "north",
        Dir::NE => "north-east",
        Dir::E => "east",
        Dir::SE => "south-east",
        Dir::S => "south",
        Dir::SW => "south-west",
        Dir::W => "west",
        Dir::NW => "north-west",
    }
}

/// The action in plain English: «walks north-east», «nurses A14».
pub fn action_words(a: Action) -> String {
    match a {
        Action::Idle => "stands still".into(),
        Action::Move(d) => format!("walks {}", dir_words(d)),
        Action::Eat => "eats".into(),
        Action::Drink => "drinks".into(),
        Action::Sleep => "sleeps".into(),
        Action::Rest => "rests".into(),
        Action::Mate(o) => format!("mates with {o}"),
        Action::Nurse(o) => format!("nurses {o}"),
        Action::Feed(o) => format!("feeds {o}"),
        Action::Carry(o) => format!("picks up {o}"),
        Action::PutDown => "puts the child down".into(),
        Action::Pick(genesis_core::PickTarget::Piece(p)) => format!("picks up piece {p}"),
        Action::Pick(genesis_core::PickTarget::Stock(s)) => format!("picks something up from stock {s}"),
        Action::Drop(h) => {
            format!("lets fall what the {} hand holds", if h == genesis_core::Hand::Left { "left" } else { "right" })
        }
        Action::Strike { target, blow, .. } => {
            let on = match target {
                genesis_core::StrikeTarget::OtherHand => "the piece in the other hand".to_string(),
                genesis_core::StrikeTarget::Ground(p) => format!("piece {p} on the ground"),
            };
            format!("strikes {on} (aimed at {}°, {:.1} mm deep)", blow.epa_deg, f64::from(blow.pd_dmm) / 10.0)
        }
        Action::Cut { target, at_permille, .. } => {
            let on = match target {
                genesis_core::StrikeTarget::OtherHand => "the piece in the other hand".to_string(),
                genesis_core::StrikeTarget::Ground(p) => format!("piece {p} on the ground"),
            };
            format!("cuts {on} at {} % of its length", at_permille / 10)
        }
        Action::Place { a, b, .. } => format!(
            "places what it holds from ({:.2}, {:.2}, {:.2}) m to ({:.2}, {:.2}, {:.2}) m on the site",
            f64::from(a[0]) / 4.0,
            f64::from(a[1]) / 4.0,
            f64::from(a[2]) / 4.0,
            f64::from(b[0]) / 4.0,
            f64::from(b[1]) / 4.0,
            f64::from(b[2]) / 4.0
        ),
        Action::Break(h) => {
            format!(
                "bends what the {} hand holds over the knee",
                if h == genesis_core::Hand::Left { "left" } else { "right" }
            )
        }
    }
}

/// The action as in `/v1/state`.
pub fn action_id(a: Action) -> &'static str {
    match a {
        Action::Idle => "idle",
        Action::Move(_) => "move",
        Action::Eat => "eat",
        Action::Drink => "drink",
        Action::Sleep => "sleep",
        Action::Rest => "rest",
        Action::Mate(_) => "mate",
        Action::Nurse(_) => "nurse",
        Action::Feed(_) => "feed",
        Action::Carry(_) => "carry",
        Action::PutDown => "put_down",
        Action::Pick(_) => "pick",
        Action::Drop(_) => "drop",
        Action::Strike { .. } => "strike",
        Action::Cut { .. } => "cut",
        Action::Break(_) => "break",
        Action::Place { .. } => "place",
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// «12 April, year 1, 06:00».
pub fn when(cal: &Calendar, tick: Tick) -> String {
    let t = cal.time(tick);
    let month = MONTHS[usize::from(t.month.clamp(1, 12)) - 1];
    format!("{} {month}, year {}, {:02}:{:02}", t.day, t.year, t.hour, t.minute)
}

/// «12 April, year 1».
pub fn date(cal: &Calendar, tick: Tick) -> String {
    let t = cal.time(tick);
    let month = MONTHS[usize::from(t.month.clamp(1, 12)) - 1];
    format!("{} {month}, year {}", t.day, t.year)
}

fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// An age in English: «27 years», «4 months», «12 days», «3 hours».
pub fn age_words(ticks: Tick) -> String {
    let years = ticks / TICKS_PER_YEAR;
    let days = ticks / TICKS_PER_DAY;
    let months = days * 12 / 365;
    match (years, months, days) {
        (0, 0, 0) => plural(ticks / 60, "hour", "hours"),
        (0, 0, d) => plural(d, "day", "days"),
        (0, m, _) => plural(m, "month", "months"),
        (y, _, _) => {
            let m = (days - y * 365) * 12 / 365;
            if y < 3 && m > 0 {
                format!("{} {}", plural(y, "year", "years"), plural(m, "month", "months"))
            } else {
                plural(y, "year", "years")
            }
        }
    }
}

fn duration_words(ticks: Tick) -> String {
    match ticks {
        0..=1 => "1 minute".into(),
        t if t < 60 => plural(t, "minute", "minutes"),
        t if t < TICKS_PER_DAY => {
            let (h, m) = (t / 60, t % 60);
            if m == 0 {
                plural(h, "hour", "hours")
            } else {
                format!("{} {}", plural(h, "hour", "hours"), plural(m, "minute", "minutes"))
            }
        }
        t => plural(t / TICKS_PER_DAY, "day", "days"),
    }
}

// The trail as served.

#[derive(Clone, Debug, Serialize)]
pub struct RuleOut {
    /// A stable id, see `docs/decision-log.md`.
    pub rule: &'static str,
    pub text: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct DriveOut {
    /// `hunger`, `thirst`, `energy`, `cold`, `heat`, `felt_temperature`,
    /// `pain`, `malaise`, `urge`, `light`.
    pub kind: &'static str,
    /// % of the need's scale; deci-°C for `cold` and `heat`, whole °C for
    /// `felt_temperature`.
    pub level: i32,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TargetOut {
    pub x: i32,
    pub y: i32,
    /// `sight`, `memory`, `unexplored`, `camp`, `home`, `agent`, `last_seen`.
    pub from: &'static str,
    pub from_text: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct CauseOut {
    pub rule: &'static str,
    pub rule_text: &'static str,
    pub drive: Option<DriveOut>,
    pub target: Option<TargetOut>,
    pub who: Option<u64>,
    pub instead: Option<RuleOut>,
}

/// One run of the trail: ticks in a row with the same action and cause.
#[derive(Clone, Debug, Serialize)]
pub struct RunOut {
    pub from_tick: u64,
    pub to_tick: u64,
    pub ticks: u64,
    /// When the run began: «12 April, year 1, 14:05».
    pub time_text: String,
    /// As in `/v1/state`: `move`, `eat`, …
    pub action: &'static str,
    /// «walks north-east».
    pub action_text: String,
    /// `None`: the tick was recorded without a cause.
    pub cause: Option<CauseOut>,
    /// The whole line in plain English.
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DecisionsOut {
    pub agent: u64,
    pub from: u64,
    pub to: u64,
    /// Runs, the oldest first.
    pub runs: Vec<RunOut>,
}

pub fn cause_out(c: &Cause) -> CauseOut {
    CauseOut {
        rule: c.rule.id(),
        rule_text: c.rule.text(),
        drive: c.drive.map(|d: Drive| DriveOut { kind: d.id(), level: d.level(), text: d.text() }),
        target: c.target.map(|t: Target| TargetOut { x: t.x, y: t.y, from: t.from.id(), from_text: t.from.text() }),
        who: c.who.map(|w| w.0),
        instead: c.instead.map(|r: Rule| RuleOut { rule: r.id(), text: r.text() }),
    }
}

/// «Walks north-east for 12 minutes: hungry, it walks to the food most
/// worth the walk (hunger 62%); to (104, -37), a place it remembers.»
pub fn run_text(r: &Run) -> String {
    let ticks = r.to - r.from + 1;
    let mut s = action_words(r.action);
    if let Some(first) = s.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    if ticks > 1 {
        s.push_str(&format!(" for {}", duration_words(ticks)));
    }
    let Some(c) = r.cause else {
        s.push_str(": no cause recorded");
        return s;
    };
    s.push_str(": ");
    s.push_str(c.rule.text());
    if let Some(d) = c.drive {
        s.push_str(&format!(" ({})", d.text()));
    }
    if let Some(t) = c.target {
        s.push_str(&format!("; to ({}, {}), {}", t.x, t.y, t.from.text()));
    }
    if let Some(w) = c.who {
        s.push_str(&format!("; with {w}"));
    }
    if let Some(i) = c.instead {
        s.push_str(&format!("; instead of: {}", i.text()));
    }
    s
}

pub fn run_out(cal: &Calendar, r: &Run) -> RunOut {
    RunOut {
        from_tick: r.from,
        to_tick: r.to,
        ticks: r.to - r.from + 1,
        time_text: when(cal, r.from),
        action: action_id(r.action),
        action_text: action_words(r.action),
        cause: r.cause.as_ref().map(cause_out),
        text: run_text(r),
    }
}

// The dossier.

#[derive(Clone, Debug, Serialize)]
pub struct KinRef {
    pub agent: u64,
    pub sex: &'static str,
    pub alive: bool,
    /// Age now, or at death.
    pub age_years: u64,
    /// `mother`, `father`, `child`, `sibling`, `twin`,
    /// `half_sibling_maternal`, `half_sibling_paternal`, `partner`.
    pub relation: &'static str,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PartnerRef {
    #[serde(flatten)]
    pub kin: KinRef,
    /// Matings seen, children together, first and last mating.
    pub mated: u32,
    pub children: u32,
    pub first_tick: u64,
    pub last_tick: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LifeEventOut {
    pub tick: u64,
    pub date_text: String,
    /// Age then.
    pub age_text: String,
    /// As in `/v1/agents/{id}/story`: `born`, `appeared`, `paired`,
    /// `child_born`, `fell_ill`, `injured`, `relative_died`, `died`, …
    pub kind: &'static str,
    /// Another agent the event names.
    pub agent: Option<u64>,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeathRef {
    pub tick: u64,
    pub date_text: String,
    pub cause: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct IllnessRef {
    pub disease: u16,
    pub name: String,
    /// `incubating` or `sick`.
    pub stage: &'static str,
    pub severity: Option<u16>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConditionNow {
    pub x: i32,
    pub y: i32,
    pub asleep: bool,
    /// Needs, % of their scale (energy: what is left).
    pub hunger: u32,
    pub thirst: u32,
    pub energy: u32,
    pub health: u32,
    pub health_max: u32,
    pub core_temp: Option<i16>,
    pub felt_temp: Option<i16>,
    pub life_stage: &'static str,
    pub pregnant: bool,
    pub illnesses: Vec<IllnessRef>,
    /// Severity of an open wound now, ‰.
    pub injury: Option<u16>,
    /// «hunger 34%, thirst 12%, energy 80%; ill: cold; wounded».
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlacesOut {
    pub water_places: u32,
    pub food_places: u32,
    pub water_dried: u32,
    /// Where it last slept, and its camp.
    pub home: Option<CellOut>,
    pub camp: Option<CellOut>,
    pub camp_nights: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct FoodLearned {
    pub species: u16,
    pub name: String,
    /// Hunger relief felt per bite, ‰ of the scale.
    pub relief: u32,
    pub bites: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct AversionLearned {
    pub species: u16,
    pub name: String,
    pub since_tick: u64,
    pub until_tick: u64,
    pub meals: u32,
    pub sick: u32,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct LearnedOut {
    pub foods: Vec<FoodLearned>,
    pub aversions: Vec<AversionLearned>,
    pub bad_water: Vec<CellOut>,
    /// Others it learned to treat as kin, and the cues.
    pub kin: Vec<KinLearned>,
    /// Partners it prefers now, the most preferred first.
    pub partners: Vec<u64>,
    pub attached_to: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct KinLearned {
    pub agent: u64,
    pub cues: Vec<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DossierOut {
    pub id: u64,
    /// Agents have no names in this world (mode C: nobody gives them one).
    pub name: Option<String>,
    /// «A12».
    pub label: String,
    pub sex: &'static str,
    pub alive: bool,
    /// `born` (in the world), `founder` (one of the first agents) or
    /// `added` (by the operator).
    pub origin: &'static str,
    pub generation: u32,
    /// When it was born. For a founder or an added agent: the tick it
    /// appeared minus its age then.
    pub born_tick: i64,
    pub appeared_tick: u64,
    pub born_date: Option<DateOut>,
    pub born_text: String,
    pub age_ticks: u64,
    pub age_days: u64,
    pub age_years: u64,
    pub age_text: String,
    /// Where it came into the world, when the record says: the place an
    /// agent was added (founders and the operator's); the log keeps no
    /// place for a birth.
    pub birthplace: Option<CellOut>,
    pub death: Option<DeathRef>,
    pub mother: Option<KinRef>,
    pub father: Option<KinRef>,
    pub siblings: Vec<KinRef>,
    pub children: Vec<KinRef>,
    pub partners: Vec<PartnerRef>,
    /// Births, illnesses, injuries, deaths of kin and the rest of its
    /// story, the oldest first (the latest are kept).
    pub life_events: Vec<LifeEventOut>,
    pub life_events_omitted: u32,
    /// Its body and condition now; `None` for the dead.
    pub now: Option<ConditionNow>,
    /// What it is doing now and why (the latest run of its trail).
    pub doing: Option<RunOut>,
    pub places: Option<PlacesOut>,
    pub learned: Option<LearnedOut>,
    /// The whole dossier in a few lines of English.
    pub summary: Vec<String>,
    /// Fields the world does not track (yet) for this agent: they are
    /// `null` or absent above, never guessed.
    pub untracked: Vec<Untracked>,
}

/// A dossier field the world keeps no record of, and why.
#[derive(Clone, Debug, Serialize)]
pub struct Untracked {
    pub field: &'static str,
    pub text: &'static str,
}

/// What the dossier of an agent cannot say, and why.
fn untracked(origin: &str, born_before_world: bool, alive: bool, parents_known: [bool; 2]) -> Vec<Untracked> {
    let mut out = vec![Untracked { field: "name", text: "agents have no names: nobody in the world gives them one" }];
    if origin == "born" {
        out.push(Untracked { field: "birthplace", text: "the logs keep no place for a birth" });
    }
    for (field, known) in [("mother", parents_known[0]), ("father", parents_known[1])] {
        if origin != "born" && !known {
            out.push(Untracked {
                field,
                text: "a parent who died before the world began or lives elsewhere is not kept: \
                       the world holds no one from before tick 0",
            });
        }
    }
    if origin == "founder" {
        out.push(Untracked {
            field: "partners",
            text: "matings before the world began are not kept: a founder's earlier partner is known \
                   only as the other parent of a child in the band",
        });
    }
    if born_before_world {
        out.push(Untracked { field: "born_date", text: "born before the world began; the calendar starts at tick 0" });
    }
    if !alive {
        out.push(Untracked { field: "now", text: "the body of the dead is not kept" });
        out.push(Untracked { field: "places", text: "the memory of the dead is not kept" });
        out.push(Untracked { field: "learned", text: "the memory of the dead is not kept" });
    }
    out.push(Untracked {
        field: "skills",
        text: "the world has no skills yet; what an agent learned (foods, aversions, bad water) is under learned",
    });
    out.push(Untracked {
        field: "relations",
        text: "no bonds but kin, partners and a child's attachment are tracked: no friends, rivals or standing",
    });
    out
}

fn kin_ref(p: &Person, relation: &'static str, now: Tick) -> KinRef {
    let age_years = p.age(now) / TICKS_PER_YEAR;
    let word = match (relation, p.sex) {
        ("mother", _) => "mother",
        ("father", _) => "father",
        ("child", Sex::Female) => "daughter",
        ("child", Sex::Male) => "son",
        ("twin", Sex::Female) => "twin sister",
        ("twin", Sex::Male) => "twin brother",
        ("half_sibling_maternal" | "half_sibling_paternal", Sex::Female) => "half-sister",
        ("half_sibling_maternal" | "half_sibling_paternal", Sex::Male) => "half-brother",
        ("partner", _) => "partner",
        (_, Sex::Female) => "sister",
        (_, Sex::Male) => "brother",
    };
    let state = match p.died {
        Some(_) => format!("died aged {}", age_words(p.age(now))),
        None => format!("{} old", age_words(p.age(now))),
    };
    KinRef {
        agent: p.id,
        sex: text::sex_id(p.sex),
        alive: p.alive(),
        age_years,
        relation,
        text: format!("{word} A{}, {state}", p.id),
    }
}

fn event_words(kind: &str, agent: Option<u64>, disease: Option<&str>) -> String {
    let who = agent.map(|a| format!("A{a}")).unwrap_or_default();
    match kind {
        "born" => format!("Born; mother {who}"),
        "appeared" => "Came into the world".into(),
        "paired" => format!("First paired with {who}"),
        "child_born" => format!("A child was born: {who}"),
        "miscarried" => "A pregnancy ended without a birth".into(),
        "weaned" => "Stopped nursing".into(),
        "became_adult" => "Turned 16: an adult".into(),
        "became_elder" => "Turned 45: old age began".into(),
        "fell_ill" => format!("Fell ill: {}", disease.unwrap_or("an illness")),
        "injured" => "Was injured".into(),
        "relative_died" => format!("A relative died: {who}"),
        "died" => "Died".into(),
        other => other.replace('_', " "),
    }
}

/// The dossier of `id`, from the view's memory of the world.
pub fn dossier(live: &Live, catalog: &genesis_core::Catalog, id: u64) -> Option<DossierOut> {
    let families = &live.history.families;
    let p = families.get(id)?;
    let cal = live.history.calendar();
    let now = live.frame.tick;
    let age = p.age(now);
    let born_tick = p.born as i64 - p.age_at_spawn as i64;
    let origin = if p.born_here() {
        "born"
    } else if p.founder() {
        "founder"
    } else {
        "added"
    };
    let born_date = (born_tick >= 0).then(|| crate::live::date_out(&cal, born_tick as u64));
    let born_text = match origin {
        "born" => format!("born {}", date(&cal, p.born)),
        _ if p.age_at_spawn == 0 => format!("came into the world newborn on {}", date(&cal, p.born)),
        "founder" => format!("one of the first agents, aged {} when the world began", age_words(p.age_at_spawn)),
        _ => format!("added by the operator on {}, aged {}", date(&cal, p.born), age_words(p.age_at_spawn)),
    };
    let rel = |other: Option<u64>, relation| other.and_then(|o| families.get(o)).map(|o| kin_ref(o, relation, now));
    let siblings = families
        .siblings(p)
        .into_iter()
        .filter_map(|(s, kind)| families.get(s).map(|o| kin_ref(o, kind, now)))
        .collect();
    let children = p.children.iter().filter_map(|c| families.get(*c)).map(|o| kin_ref(o, "child", now)).collect();
    let partners = p
        .partners
        .iter()
        .filter_map(|(o, pr)| {
            let other = families.get(*o)?;
            Some(PartnerRef {
                kin: kin_ref(other, "partner", now),
                mated: pr.times,
                children: pr.children,
                first_tick: pr.first,
                last_tick: pr.last,
            })
        })
        .collect();
    let detail = live.agents.get(&id);
    // The illnesses it fell ill with lately, to name them in its story.
    let fell_ill = live.history.fell_ill.get(&id);
    let story = live.history.story_out(id);
    let (life_events, omitted) = story.map_or((Vec::new(), 0), |s| {
        let events = s
            .entries
            .iter()
            .map(|e| {
                let disease = (e.kind == "fell_ill")
                    .then(|| fell_ill.and_then(|l| l.iter().find(|(t, _)| *t == e.tick)))
                    .flatten()
                    .map(|(_, d)| text::disease_name(catalog, *d));
                LifeEventOut {
                    tick: e.tick,
                    date_text: date(&cal, e.tick),
                    age_text: age_words(p.age(e.tick)),
                    kind: e.kind,
                    agent: e.agent,
                    text: event_words(e.kind, e.agent, disease),
                }
            })
            .collect();
        (events, s.omitted)
    });
    let death = p.died.map(|(t, c)| DeathRef { tick: t, date_text: date(&cal, t), cause: text::death_cause(c).0 });
    let alive_detail = detail.filter(|d| d.alive);
    let now_out = alive_detail.map(|d| {
        let pct = |v: Option<u32>| v.unwrap_or(0) / 10_000;
        let (hunger, thirst, energy) = (pct(d.hunger), pct(d.thirst), pct(d.energy));
        let illnesses: Vec<IllnessRef> = d
            .condition
            .iter()
            .flat_map(|c| c.illnesses.iter())
            .map(|i| IllnessRef { disease: i.disease, name: i.name.clone(), stage: i.stage, severity: i.severity })
            .collect();
        let injury = d.condition.as_ref().and_then(|c| c.injury.as_ref()).map(|i| i.severity_now);
        let mut words = format!("hunger {hunger}%, thirst {thirst}%, energy {energy}%");
        let sick: Vec<&str> = illnesses.iter().filter(|i| i.stage == "sick").map(|i| i.name.as_str()).collect();
        if !sick.is_empty() {
            words.push_str(&format!("; ill: {}", sick.join(", ")));
        }
        if injury.is_some() {
            words.push_str("; wounded");
        }
        if d.asleep {
            words.push_str("; asleep");
        }
        ConditionNow {
            x: d.x,
            y: d.y,
            asleep: d.asleep,
            hunger,
            thirst,
            energy,
            health: d.health,
            health_max: d.health_max,
            core_temp: d.core_temp,
            felt_temp: d.felt_temp,
            life_stage: d.life_stage,
            pregnant: d.reproduction.as_ref().is_some_and(|r| r.pregnancy.is_some()),
            illnesses,
            injury,
            text: words,
        }
    });
    let places = alive_detail.and_then(|d| d.memory.as_ref()).map(|m| {
        let camp = alive_detail.and_then(|d| d.camp.as_ref());
        let mut text = format!("remembers {} water and {} food places", m.water_places, m.food_places);
        if let Some(c) = camp {
            text.push_str(&format!("; camp at ({}, {}), {} nights there", c.x, c.y, c.nights));
        }
        PlacesOut {
            water_places: m.water_places,
            food_places: m.food_places,
            water_dried: m.water_dried,
            home: m.home,
            camp: camp.map(|c| CellOut { x: c.x, y: c.y }),
            camp_nights: camp.map(|c| c.nights),
            text,
        }
    });
    let learned = alive_detail.and_then(|d| d.memory.as_ref()).map(|m| LearnedOut {
        foods: m
            .foods
            .iter()
            .map(|f| FoodLearned { species: f.species, name: f.name.clone(), relief: f.relief / 1000, bites: f.bites })
            .collect(),
        aversions: m
            .aversions
            .iter()
            .map(|a| AversionLearned {
                species: a.species,
                name: a.name.clone(),
                since_tick: a.since_tick,
                until_tick: a.until_tick,
                meals: a.meals,
                sick: a.sick,
                text: format!(
                    "avoids {} since {}: sick after {} of {} meals; until {}",
                    a.name,
                    date(&cal, a.since_tick),
                    a.sick,
                    a.meals,
                    date(&cal, a.until_tick)
                ),
            })
            .collect(),
        bad_water: m.bad_water.iter().map(|b| CellOut { x: b.x, y: b.y }).collect(),
        kin: m.kin.iter().map(|k| KinLearned { agent: k.agent, cues: k.cues.clone() }).collect(),
        partners: m.partners.iter().map(|p| p.agent).collect(),
        attached_to: m.attached_to,
    });
    let doing = p.alive().then(|| live.decisions.now(id)).flatten().map(|r| run_out(&cal, &r));
    let birthplace = live.history.appeared_at.get(&id).map(|&(x, y)| CellOut { x, y });

    let sex_word = if p.sex == Sex::Female { "female" } else { "male" };
    let mut summary = vec![match &death {
        None => format!("A{id}, {sex_word}, {} old; {born_text}.", age_words(age)),
        Some(d) => {
            format!("A{id}, {sex_word}; {born_text}; died {} aged {} ({}).", d.date_text, age_words(age), d.cause)
        }
    }];
    let names = |list: &[KinRef]| list.iter().map(|k| k.text.clone()).collect::<Vec<_>>().join("; ");
    let parents: Vec<KinRef> = [rel(p.mother, "mother"), rel(p.father, "father")].into_iter().flatten().collect();
    if !parents.is_empty() {
        summary.push(format!("Parents: {}.", names(&parents)));
    }
    let kids: &Vec<KinRef> = &children;
    if !kids.is_empty() {
        summary.push(format!("Children: {}.", names(kids)));
    }
    if let Some(n) = &now_out {
        summary.push(format!("Now: {}.", n.text));
    }
    if let Some(d) = &doing {
        summary.push(format!("Doing: {}.", d.text));
    }
    Some(DossierOut {
        id,
        name: None,
        label: format!("A{id}"),
        sex: text::sex_id(p.sex),
        alive: p.alive(),
        origin,
        generation: p.generation,
        born_tick,
        appeared_tick: p.born,
        born_date,
        born_text,
        age_ticks: age,
        age_days: age / TICKS_PER_DAY,
        age_years: age / TICKS_PER_YEAR,
        age_text: age_words(age),
        birthplace,
        death,
        mother: rel(p.mother, "mother"),
        father: rel(p.father, "father"),
        siblings,
        children,
        partners,
        life_events,
        life_events_omitted: omitted,
        now: now_out,
        doing,
        places,
        learned,
        summary,
        untracked: untracked(origin, born_tick < 0, p.alive(), [p.mother.is_some(), p.father.is_some()]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_core::EntityId;

    #[test]
    fn runs_fold_ticks_with_the_same_action_and_cause() {
        let c = Cause { rule: Rule::GoToFood, ..Cause::default() };
        let other = Cause { rule: Rule::IdleWander, ..Cause::default() };
        let rows = vec![
            (10, Action::Move(Dir::N), Some(c)),
            (11, Action::Move(Dir::NE), Some(c)),
            (12, Action::Eat, Some(c)),
            (13, Action::Eat, Some(other)),
            (15, Action::Eat, Some(other)),
        ];
        let runs = runs_of(rows);
        assert_eq!(
            runs.iter().map(|r| (r.from, r.to)).collect::<Vec<_>>(),
            vec![(10, 11), (12, 12), (13, 13), (15, 15)]
        );
        let mut trail = Trail::default();
        let d = |a| [Decision { agent: EntityId(1), action: a }];
        trail.push(10, &d(Action::Rest), &[c]);
        trail.push(11, &d(Action::Rest), &[c]);
        trail.push(12, &d(Action::Rest), &[]);
        assert_eq!(trail.runs(1, 0, 100).len(), 2);
        assert_eq!(trail.runs(1, 11, 11)[0].from, 11);
        assert_eq!(trail.now(1).map(|r| r.cause), Some(None));
    }

    #[test]
    fn a_run_reads_as_one_line_of_english() {
        let r = Run {
            from: 0,
            to: 11,
            action: Action::Move(Dir::NE),
            cause: Some(Cause {
                rule: Rule::GoToFood,
                drive: Some(Drive::Hunger(62)),
                target: Some(Target { x: 104, y: -37, from: genesis_brain::TargetFrom::Memory }),
                who: None,
                instead: None,
            }),
        };
        assert_eq!(
            run_text(&r),
            "Walks north-east for 12 minutes: hungry, it walks to the food most worth the walk (hunger 62%); \
             to (104, -37), a place it remembers"
        );
        assert_eq!(age_words(27 * TICKS_PER_YEAR + 40 * TICKS_PER_DAY), "27 years");
        assert_eq!(age_words(TICKS_PER_YEAR + 70 * TICKS_PER_DAY), "1 year 2 months");
        assert_eq!(age_words(5 * TICKS_PER_DAY), "5 days");
    }
}
