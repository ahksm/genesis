//! What the server derives from the event and stats logs of the whole
//! world: recent infections (for the «Болезни» layer and «Почему?»), the
//! illnesses each agent fell ill with lately, and the chronicle
//! («Летопись»). Everything here is rebuilt from the logs when the program
//! starts, and it is bounded.

use crate::family::Families;
use crate::model::{ChronicleEntry, InfectionOut, StoryEntryOut, StoryOut};
use crate::text;
use genesis_core::{
    CHUNK, Calendar, Catalog, DayStats, DeathCause, Event, EventKind, Need, Pos, Sex, TICKS_PER_DAY, Tick,
    Transmission, WeatherKind,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Infections are kept this long: the layer shows up to 30 days, and the
/// source of an infection was infected earlier.
pub const INFECTIONS_FOR: Tick = 60 * TICKS_PER_DAY;
const INFECTIONS_KEPT: usize = 50_000;
/// Illnesses kept per agent, newest last.
const FELL_ILL_KEPT: usize = 16;
/// Entries the chronicle keeps (the oldest go first).
pub const CHRONICLE_KEPT: usize = 5000;
/// Entries of a life story kept per agent: the first one (birth) and the newest.
pub const STORY_KEPT: usize = 150;
/// A new population record is written when the population is at least
/// this share (‰) above the last record written (and at least one more).
pub const RECORD_STEP: u64 = 200;
/// The population halved: at most half of the record, from a record of at least this.
pub const HALVED_FROM: u32 = 4;

/// An epidemic: at least this many agents sick with the same contagious
/// disease at once. It ends when nobody is sick with it any more.
pub const EPIDEMIC_SICK: usize = 3;
/// A heat wave: at least this many days in a row of «жара».
pub const HEAT_DAYS: u64 = 3;
/// Frost: at least this many days in a row with the minimum below 0 °C.
pub const FROST_DAYS: u64 = 3;
/// A drought starts when the patches with water around the group fall
/// below this share of the basin patches there (‰) and ends when they
/// are back at `DROUGHT_END`.
pub const DROUGHT_START: u64 = 500;
pub const DROUGHT_END: u64 = 600;
/// «Группа ушла на N км от старта»: the marks, kilometres.
pub const FAR_KM: [u32; 4] = [10, 25, 50, 100];
/// A famine starts on a day when at least this share (‰) of the agents
/// alive that day, and at least two of them, were critically hungry; it
/// ends on a day when fewer than `FAMINE_END` were.
pub const FAMINE_START: u64 = 300;
pub const FAMINE_END: u64 = 100;

/// Events the history needs; the rest is not kept for it.
pub fn wanted(e: &Event) -> bool {
    match e.kind {
        EventKind::Infected { .. }
        | EventKind::FellIll { .. }
        | EventKind::Recovered { .. }
        | EventKind::Died { .. }
        | EventKind::BecameElder
        | EventKind::Injured { .. }
        | EventKind::WoundHealed
        | EventKind::Mated { .. }
        | EventKind::Born { .. }
        | EventKind::Miscarried
        | EventKind::Weaned
        | EventKind::BecameAdult
        | EventKind::Spawned { .. } => true,
        EventKind::NeedCritical { need } | EventKind::NeedRelieved { need } => need == Need::Hunger,
        _ => false,
    }
}

/// One infection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Infection {
    pub event: u64,
    pub tick: Tick,
    pub agent: u64,
    pub disease: u16,
    pub via: Transmission,
    /// Contact: the agent it came from.
    pub from: Option<u64>,
}

impl Infection {
    pub fn out(&self) -> InfectionOut {
        InfectionOut {
            event: self.event,
            tick: self.tick,
            agent: self.agent,
            disease: self.disease,
            via: via_id(self.via),
            from: self.from,
            species: match self.via {
                Transmission::Food { species } => Some(species),
                _ => None,
            },
        }
    }
}

/// Machine name of a way to catch a disease.
pub fn via_id(via: Transmission) -> &'static str {
    match via {
        Transmission::Contact => "contact",
        Transmission::Water => "water",
        Transmission::Food { .. } => "food",
        Transmission::Wound => "wound",
        Transmission::Environment => "environment",
        Transmission::Operator => "operator",
    }
}

/// Infections of the last [`INFECTIONS_FOR`] ticks, oldest first.
#[derive(Clone, Debug, Default)]
pub struct Infections {
    list: VecDeque<Infection>,
}

impl Infections {
    /// Adds an `Infected` event; the source of a contact is the agent of
    /// the event it points to.
    pub fn push(&mut self, e: &Event) {
        let (&EventKind::Infected { disease, via }, Some(agent)) = (&e.kind, e.agent) else { return };
        let from = match via {
            Transmission::Contact => e.cause.and_then(|c| self.get(c.0)).map(|i| i.agent),
            _ => None,
        };
        self.list.push_back(Infection { event: e.id.0, tick: e.tick, agent: agent.0, disease, via, from });
        let limit = e.tick.saturating_sub(INFECTIONS_FOR);
        while self.list.front().is_some_and(|i| i.tick < limit) || self.list.len() > INFECTIONS_KEPT {
            self.list.pop_front();
        }
    }

    /// The infection of an `Infected` event, if still kept (ids ascend).
    pub fn get(&self, event: u64) -> Option<&Infection> {
        let (a, b) = self.list.as_slices();
        a.binary_search_by_key(&event, |i| i.event)
            .ok()
            .map(|i| &a[i])
            .or_else(|| b.binary_search_by_key(&event, |i| i.event).ok().map(|i| &b[i]))
    }

    /// Infections from tick `from` on, oldest first.
    pub fn since(&self, from: Tick) -> impl DoubleEndedIterator<Item = &Infection> {
        let start = self.list.partition_point(|i| i.tick < from);
        self.list.range(start..)
    }
}

/// An epidemic under way.
#[derive(Clone, Debug)]
struct Epidemic {
    start: Tick,
    /// Everyone who fell ill with it since it began (the first ones included).
    agents: BTreeSet<u64>,
    peak: usize,
    deaths: u64,
}

/// A run of days with the same weather mark.
#[derive(Clone, Copy, Debug)]
struct Streak {
    first: u64,
    last: u64,
    /// Highest maximum (heat) or lowest minimum (frost), deci-°C.
    extreme: i16,
}

#[derive(Clone, Copy, Debug)]
struct Drought {
    first: u64,
    /// Lowest share of water, ‰.
    lowest: u64,
}

#[derive(Clone, Copy, Debug)]
struct Famine {
    first: u64,
    deaths: u64,
}

/// The chronicle and what it needs to remember to write it.
#[derive(Clone, Debug)]
pub struct Chronicle {
    entries: VecDeque<ChronicleEntry>,
    next_id: u64,
    catalog: Catalog,
    calendar: Calendar,
    /// The patch the first agents were placed around.
    start: Pos,
    /// How many of [`FAR_KM`] the group has gone beyond.
    far: usize,
    seen: BTreeSet<u16>,
    /// Open infections: `Infected` event → how it was caught (until the agent falls ill).
    caught: BTreeMap<u64, (Tick, Transmission)>,
    /// Open illnesses with symptoms: `FellIll` event → agent and disease.
    open: BTreeMap<u64, (u64, u16)>,
    sick: BTreeMap<u16, BTreeSet<u64>>,
    epidemics: BTreeMap<u16, Epidemic>,
    elder_seen: bool,
    hungry: BTreeSet<u64>,
    hungry_today: BTreeSet<u64>,
    famine: Option<Famine>,
    heat: Option<Streak>,
    frost: Option<Streak>,
    drought: Option<Drought>,
    last_day: Option<u64>,
    life: LifeMarks,
}

/// What the chronicle remembers about births and the population.
#[derive(Clone, Debug, Default)]
struct LifeMarks {
    first_birth: bool,
    first_twins: bool,
    first_grandchild: bool,
    world_born_parents: bool,
    /// The entry of the first twins, its mother and tick: the second twin
    /// is added to it.
    twins_entry: Option<(u64, u64, Tick)>,
    /// Recent births: (`Born` event, child), for a mother who died giving birth.
    births: VecDeque<(u64, u64)>,
    founders_dead: usize,
    /// Highest population at the end of a day, and that day.
    peak: Option<(u32, u64)>,
    /// The last record written.
    record_written: Option<u32>,
    halved: bool,
    last_alive: u32,
}

impl Chronicle {
    pub fn new(catalog: Catalog, calendar: Calendar, start: Pos) -> Self {
        Self {
            entries: VecDeque::new(),
            next_id: 1,
            catalog,
            calendar,
            start,
            far: 0,
            seen: BTreeSet::new(),
            caught: BTreeMap::new(),
            open: BTreeMap::new(),
            sick: BTreeMap::new(),
            epidemics: BTreeMap::new(),
            elder_seen: false,
            hungry: BTreeSet::new(),
            hungry_today: BTreeSet::new(),
            famine: None,
            heat: None,
            frost: None,
            drought: None,
            last_day: None,
            life: LifeMarks::default(),
        }
    }

    /// Entries kept, oldest first.
    pub fn entries(&self) -> &VecDeque<ChronicleEntry> {
        &self.entries
    }

    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        tick: Tick,
        kind: &'static str,
        text: String,
        agent: Option<u64>,
        event: Option<u64>,
        disease: Option<u16>,
    ) {
        let day = self.calendar.day(tick);
        let entry = ChronicleEntry {
            id: self.next_id,
            tick,
            day,
            date_text: text::calendar_day(day),
            kind,
            text,
            agent,
            event,
            disease,
        };
        self.next_id += 1;
        self.entries.push_back(entry);
        while self.entries.len() > CHRONICLE_KEPT {
            self.entries.pop_front();
        }
    }

    fn contagious(&self, d: u16) -> bool {
        self.catalog.disease(d).is_some_and(genesis_core::Disease::contagious)
    }

    fn name(&self, d: u16) -> String {
        text::disease_name(&self.catalog, d).to_string()
    }

    /// One event, in the order of the log; `families` knows everyone who
    /// ever lived.
    pub fn event(&mut self, e: &Event, families: &Families) {
        let t = e.tick;
        let agent = e.agent.map(|a| a.0);
        let sex = agent.and_then(|a| families.sex(a));
        match (&e.kind, agent) {
            (&EventKind::Infected { via, .. }, Some(_)) => {
                self.caught.insert(e.id.0, (t, via));
                let limit = t.saturating_sub(INFECTIONS_FOR);
                self.caught.retain(|_, (at, _)| *at >= limit);
            }
            (&EventKind::FellIll { disease, .. }, Some(a)) => {
                let via = e.cause.and_then(|c| self.caught.remove(&c.0)).map(|(_, v)| v);
                if self.seen.insert(disease) {
                    let how =
                        via.map(|v| format!(" ({})", text::transmission(&self.catalog, v, sex).1)).unwrap_or_default();
                    let verb = text::by_sex(sex, "Заболел", "Заболела");
                    let text = format!("Впервые в мире: {}. {verb} агент A{a}{how}.", self.name(disease));
                    self.add(t, "first_case", text, Some(a), Some(e.id.0), Some(disease));
                }
                self.open.insert(e.id.0, (a, disease));
                let sick = self.sick.entry(disease).or_default();
                sick.insert(a);
                let now = sick.len();
                if let Some(ep) = self.epidemics.get_mut(&disease) {
                    ep.agents.insert(a);
                    ep.peak = ep.peak.max(now);
                } else if now >= EPIDEMIC_SICK && self.contagious(disease) {
                    let agents = self.sick[&disease].clone();
                    self.epidemics.insert(disease, Epidemic { start: t, agents, peak: now, deaths: 0 });
                    let n = now as u64;
                    let verb = text::plural(n, "болен", "больны", "больны");
                    let text = format!("Началась эпидемия: {} — {verb} {} сразу.", self.name(disease), text::agents(n));
                    self.add(t, "epidemic_start", text, None, Some(e.id.0), Some(disease));
                }
            }
            (EventKind::Recovered { .. }, Some(_)) => {
                if let Some((a, d)) = e.cause.and_then(|c| self.open.remove(&c.0)) {
                    self.well(a, d, t, Some(e.id.0));
                }
            }
            (&EventKind::Died { cause, age_ticks }, Some(a)) => {
                let illness = match cause {
                    DeathCause::Illness => e.cause.and_then(|c| self.open.get(&c.0)).map(|(_, d)| *d),
                    _ => None,
                };
                let ill: Vec<(u64, u16)> =
                    self.open.iter().filter(|(_, (who, _))| *who == a).map(|(id, (_, d))| (*id, *d)).collect();
                for (id, d) in ill {
                    self.open.remove(&id);
                    if Some(d) == illness
                        && let Some(ep) = self.epidemics.get_mut(&d)
                    {
                        ep.deaths += 1;
                    }
                    self.well(a, d, t, Some(e.id.0));
                }
                self.hungry.remove(&a);
                if cause == DeathCause::Starvation
                    && let Some(f) = &mut self.famine
                {
                    f.deaths += 1;
                }
                let what = illness.map(|d| format!(" ({})", self.name(d))).unwrap_or_default();
                let died = text::by_sex(sex, "умер", "умерла");
                let mut text =
                    format!("Агент A{a} {died} {}{what} в возрасте {}", text::died_of(cause), text::age_of(age_ticks));
                let kind = if cause == DeathCause::Childbirth {
                    let first = e.cause.and_then(|c| self.life.births.iter().position(|(ev, _)| *ev == c.0));
                    let children: Vec<String> = first
                        .map(|i| {
                            let mother = families.get(self.life.births[i].1).and_then(|c| c.mother);
                            self.life
                                .births
                                .iter()
                                .skip(i)
                                .filter(|(_, c)| families.get(*c).is_none_or(|p| p.mother == mother))
                                .take(2)
                                .map(|(_, c)| format!("A{c}"))
                                .collect()
                        })
                        .unwrap_or_default();
                    match children.len() {
                        0 => {}
                        1 => text.push_str(&format!("; ребёнок — {}", children[0])),
                        _ => text.push_str(&format!("; дети — {}", children.join(" и "))),
                    }
                    "maternal_death"
                } else {
                    "death"
                };
                text.push('.');
                self.add(t, kind, text, Some(a), Some(e.id.0), illness);
                if families.get(a).is_some_and(|p| p.founder()) {
                    self.life.founders_dead += 1;
                    let founders = families.iter().filter(|p| p.founder()).count();
                    if self.life.founders_dead == founders {
                        let text = format!(
                            "Из первых агентов мира не осталось никого: {} A{a}, в возрасте {}.",
                            text::by_sex(sex, "последним умер", "последней умерла"),
                            text::age_of(age_ticks)
                        );
                        self.add(t, "last_founder_died", text, Some(a), Some(e.id.0), None);
                    }
                }
            }
            (&EventKind::Born { mother, father, twin, sex: child_sex }, Some(c)) => {
                self.born(e, c, mother.0, father.0, twin, child_sex, families);
            }
            (EventKind::BecameElder, Some(a)) if !self.elder_seen => {
                self.elder_seen = true;
                let text = format!("Впервые агент дожил до старости: агенту A{a} исполнилось 45 лет.");
                self.add(t, "first_elder", text, Some(a), Some(e.id.0), None);
            }
            (EventKind::NeedCritical { need: Need::Hunger }, Some(a)) => {
                self.hungry.insert(a);
                self.hungry_today.insert(a);
            }
            (EventKind::NeedRelieved { need: Need::Hunger }, Some(a)) => {
                self.hungry.remove(&a);
            }
            _ => {}
        }
    }

    /// A birth: the firsts of the world.
    #[allow(clippy::too_many_arguments)]
    fn born(&mut self, e: &Event, c: u64, mother: u64, father: u64, twin: bool, sex: Sex, families: &Families) {
        let t = e.tick;
        let id = Some(e.id.0);
        self.life.births.push_back((e.id.0, c));
        while self.life.births.len() > 8 {
            self.life.births.pop_front();
        }
        let born = text::by_sex(Some(sex), "родился сын", "родилась дочь");
        let parents = |p: u64| families.get(p);
        if !self.life.first_birth {
            self.life.first_birth = true;
            let text = format!("Впервые в мире родился ребёнок: у A{mother} {born} A{c}, отец — A{father}.");
            self.add(t, "first_birth", text, Some(c), id, None);
        }
        if twin {
            let child = text::by_sex(Some(sex), "сын", "дочь");
            match self.life.twins_entry {
                None if !self.life.first_twins => {
                    self.life.first_twins = true;
                    self.life.twins_entry = Some((self.next_id, mother, t));
                    let text = format!("Впервые родилась двойня: у A{mother} — {child} A{c}, отец — A{father}.");
                    self.add(t, "first_twins", text, Some(mother), id, None);
                }
                Some((entry, m, at)) if m == mother && at == t => {
                    self.life.twins_entry = None;
                    if let Some(en) = self.entries.iter_mut().rev().find(|en| en.id == entry) {
                        en.text = en.text.replace(", отец", &format!(" и {child} A{c}, отец"));
                    }
                }
                _ => {}
            }
        }
        let generation = families.get(c).map_or(0, |p| p.generation);
        if generation >= 2 && !self.life.first_grandchild {
            self.life.first_grandchild = true;
            let text = match sex {
                Sex::Female => {
                    format!("Родилась первая внучка — A{c}, дочь A{mother} и A{father}: в мире третье поколение.")
                }
                Sex::Male => format!("Родился первый внук — A{c}, сын A{mother} и A{father}: в мире третье поколение."),
            };
            self.add(t, "first_grandchild", text, Some(c), id, None);
        }
        let here = |p: u64| parents(p).is_some_and(|p| p.born_here());
        if here(mother) && here(father) && !self.life.world_born_parents {
            self.life.world_born_parents = true;
            let text = format!("Впервые у ребёнка оба родителя родились в мире: у A{mother} и A{father} {born} A{c}.");
            self.add(t, "world_born_parents", text, Some(c), id, None);
        }
    }

    /// The population at the end of a day: records, halving, extinction.
    fn population(&mut self, d: &DayStats, t: Tick) {
        let alive = d.alive;
        let m = &mut self.life;
        let last_alive = std::mem::replace(&mut m.last_alive, alive);
        let Some((peak, peak_day)) = m.peak else {
            // The first day: where the world starts from.
            m.peak = Some((alive, d.day));
            m.record_written = Some(alive);
            return;
        };
        if alive > peak {
            m.peak = Some((alive, d.day));
            m.halved = false;
            let last = m.record_written.unwrap_or(0);
            // At least 20 % more, rounded up: 6 -> 8, not 7.
            let step = (u64::from(last) * RECORD_STEP).div_ceil(1000).max(1) as u32;
            if alive >= last + step || (last == 0 && alive > 0) {
                m.record_written = Some(alive);
                let text =
                    format!("Население мира — {}: больше, чем когда-либо раньше.", text::agents(u64::from(alive)));
                self.add(t, "population_record", text, None, None, None);
            }
        } else if !m.halved && peak >= HALVED_FROM && alive * 2 <= peak && alive > 0 {
            m.halved = true;
            let text = format!(
                "Население сократилось вдвое: {} {}, а больше всего было {peak} ({}).",
                text::plural(u64::from(alive), "жив", "живы", "живы"),
                text::agents(u64::from(alive)),
                text::calendar_day(peak_day)
            );
            self.add(t, "population_halved", text, None, None, None);
        }
        if alive == 0 && last_alive > 0 {
            self.add(t, "extinct", "В мире не осталось ни одного живого агента.".to_string(), None, None, None);
        }
    }

    /// An agent is no longer sick with `d`: maybe the epidemic is over.
    fn well(&mut self, a: u64, d: u16, t: Tick, event: Option<u64>) {
        let Some(sick) = self.sick.get_mut(&d) else { return };
        sick.remove(&a);
        if !sick.is_empty() {
            return;
        }
        let Some(ep) = self.epidemics.remove(&d) else { return };
        let lasted = (t - ep.start).div_ceil(TICKS_PER_DAY).max(1);
        let ill = ep.agents.len() as u64;
        let word = text::plural(ill, "переболел", "переболели", "переболели");
        let died = match ep.deaths {
            0 => String::new(),
            n => format!(" (из них {} {n})", text::plural(n, "умер", "умерли", "умерли")),
        };
        let text = format!(
            "Эпидемия кончилась: {}. Она длилась {}, {word} {}{died}, больше всего больных сразу — {}.",
            self.name(d),
            text::days(lasted),
            text::agents(ill),
            ep.peak
        );
        self.add(t, "epidemic_end", text, None, event, Some(d));
    }

    /// The last tick of a calendar day.
    fn day_end(&self, day: u64) -> Tick {
        ((day + 1) * TICKS_PER_DAY).saturating_sub(self.calendar.offset() + 1)
    }

    /// The record of a finished day, after the events of that day.
    pub fn day(&mut self, d: &DayStats) {
        if self.last_day.is_some_and(|l| d.day <= l) {
            return;
        }
        self.last_day = Some(d.day);
        let t = self.day_end(d.day);
        self.population(d, t);

        // Famine: critically hungry agents among those alive that day.
        let died: u32 = d.deaths.iter().map(|(_, n)| *n).sum();
        let living = u64::from(d.alive + died).max(1);
        let hungry = self.hungry_today.len() as u64;
        let share = hungry * 1000 / living;
        match self.famine {
            None if hungry >= 2 && share >= FAMINE_START => {
                self.famine = Some(Famine { first: d.day, deaths: 0 });
                let verb = text::plural(hungry, "голодал", "голодали", "голодали");
                let text = format!("Голод: за день критически {verb} {} из {living}.", text::agents(hungry));
                self.add(t, "famine_start", text, None, None, None);
            }
            Some(f) if share < FAMINE_END => {
                self.famine = None;
                // This day is the first without famine: it does not count.
                let lasted = d.day - f.first;
                let deaths = match f.deaths {
                    0 => "никто не умер от голода".to_string(),
                    n => format!("от голода {} {}", text::plural(n, "умер", "умерли", "умерли"), text::agents(n)),
                };
                let text = format!("Голод кончился. Он длился {}, {deaths}.", text::days(lasted));
                self.add(t, "famine_end", text, None, None, None);
            }
            _ => {}
        }
        self.hungry_today = self.hungry.clone();

        // Heat waves and frost: written on the day the run ends, so that the
        // chronicle stays in order of time.
        let hot = d.weather == WeatherKind::Heat;
        if let Some(s) = streak(&mut self.heat, hot, d.day, d.temp_max, i16::max)
            && s.last - s.first + 1 >= HEAT_DAYS
        {
            let n = s.last - s.first + 1;
            let text = format!(
                "Жара: {}, {} подряд, до {}.",
                text::day_range(s.first, s.last),
                text::days(n),
                text::temp(i32::from(s.extreme))
            );
            self.add(t, "heat_wave", text, None, None, None);
        }
        let cold = d.temp_min < 0;
        if let Some(s) = streak(&mut self.frost, cold, d.day, d.temp_min, i16::min)
            && s.last - s.first + 1 >= FROST_DAYS
        {
            let n = s.last - s.first + 1;
            let text = format!(
                "Морозы: {}, {} подряд ниже нуля, до {}.",
                text::day_range(s.first, s.last),
                text::days(n),
                text::temp(i32::from(s.extreme))
            );
            self.add(t, "frost", text, None, None, None);
        }

        // Drought: the water left around the group, as a share of the
        // basins of the day's census window (it does not jump when the
        // window moves).
        if let Some(share) = (u64::from(d.water_cells) * 1000).checked_div(u64::from(d.basin_cells)) {
            match &mut self.drought {
                None if share < DROUGHT_START => {
                    self.drought = Some(Drought { first: d.day, lowest: share });
                    let text = format!("Засуха: воды вокруг группы осталось меньше половины — {}\u{a0}%.", share / 10);
                    self.add(t, "drought_start", text, None, None, None);
                }
                Some(dr) if share >= DROUGHT_END => {
                    let (first, lowest) = (dr.first, dr.lowest);
                    self.drought = None;
                    let text = format!(
                        "Засуха кончилась: воды снова {}\u{a0}%. Она длилась {}; меньше всего воды было {}\u{a0}%.",
                        share / 10,
                        text::days(d.day - first),
                        lowest / 10
                    );
                    self.add(t, "drought_end", text, None, None, None);
                }
                Some(dr) => dr.lowest = dr.lowest.min(share),
                None => {}
            }
        }

        // How far the group has gone: the middle of the day's census
        // window (the 2 × 2 chunks around the group) from the start, in a
        // straight line. One entry per mark, the furthest of a day.
        let (mx, my) = ((d.area.cx + 1) * CHUNK, (d.area.cy + 1) * CHUNK);
        let (dx, dy) = (f64::from(mx) - f64::from(self.start.x), f64::from(my) - f64::from(self.start.y));
        let km = dx.hypot(dy) * f64::from(crate::map::CELL_M) / 1000.0;
        let reached = FAR_KM.iter().take_while(|mark| km >= f64::from(**mark)).count();
        if reached > self.far {
            self.far = reached;
            let text = format!("Группа ушла на {}\u{a0}км от старта.", FAR_KM[reached - 1]);
            self.add(t, "group_far", text, None, None, None);
        }
    }
}

/// Extends or starts a run of marked days; returns the run that just
/// ended, if any.
fn streak(run: &mut Option<Streak>, marked: bool, day: u64, value: i16, pick: fn(i16, i16) -> i16) -> Option<Streak> {
    match run {
        Some(s) if marked && day == s.last + 1 => {
            s.last = day;
            s.extreme = pick(s.extreme, value);
            None
        }
        _ => {
            let ended = run.take();
            if marked {
                *run = Some(Streak { first: day, last: day, extreme: value });
            }
            ended
        }
    }
}

/// One entry of a life story.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryItem {
    pub tick: Tick,
    pub kind: &'static str,
    pub text: String,
    pub event: Option<u64>,
    /// Another agent the entry names.
    pub agent: Option<u64>,
}

/// The life story of one agent: its first entry and the newest.
#[derive(Clone, Debug, Default)]
pub struct Story {
    pub items: VecDeque<StoryItem>,
    /// Entries dropped to keep it at [`STORY_KEPT`].
    pub omitted: u32,
}

/// Everything the server derives from the logs of the world.
#[derive(Clone, Debug)]
pub struct History {
    pub infections: Infections,
    pub chronicle: Chronicle,
    /// Illnesses each agent fell ill with lately: (tick, disease), newest last.
    pub fell_ill: BTreeMap<u64, VecDeque<(Tick, u16)>>,
    /// Everyone who ever lived and their kin; synced from the world
    /// before the events that name them come in.
    pub families: Families,
    pub stories: BTreeMap<u64, Story>,
    /// Where agents that did not come by birth (founders, the operator's)
    /// were placed.
    pub appeared_at: BTreeMap<u64, (i32, i32)>,
}

impl History {
    pub fn new(catalog: Catalog, calendar: Calendar, start: Pos) -> Self {
        Self {
            infections: Infections::default(),
            chronicle: Chronicle::new(catalog, calendar, start),
            fell_ill: BTreeMap::new(),
            families: Families::default(),
            stories: BTreeMap::new(),
            appeared_at: BTreeMap::new(),
        }
    }

    pub fn event(&mut self, e: &Event) {
        if !wanted(e) {
            return;
        }
        if let (EventKind::Spawned { x, y }, Some(a)) = (&e.kind, e.agent) {
            self.appeared_at.insert(a.0, (*x, *y));
            return;
        }
        self.infections.push(e);
        let mut first_pair = false;
        match (&e.kind, e.agent) {
            (&EventKind::FellIll { disease, .. }, Some(a)) => {
                let list = self.fell_ill.entry(a.0).or_default();
                list.push_back((e.tick, disease));
                while list.len() > FELL_ILL_KEPT {
                    list.pop_front();
                }
            }
            (EventKind::Died { .. }, Some(a)) => {
                self.fell_ill.remove(&a.0);
            }
            (EventKind::Mated { partner }, Some(a)) => first_pair = self.families.mated(a.0, partner.0, e.tick),
            (EventKind::Born { mother, father, .. }, Some(_)) => self.families.born(mother.0, father.0, e.tick),
            _ => {}
        }
        self.story(e, first_pair);
        self.chronicle.event(e, &self.families);
    }

    fn tell(&mut self, agent: u64, item: StoryItem) {
        // One not born in the world also gets `appeared` on output: it counts.
        let kept = if self.families.get(agent).is_none_or(|p| p.born_here()) { STORY_KEPT } else { STORY_KEPT - 1 };
        let st = self.stories.entry(agent).or_default();
        st.items.push_back(item);
        while st.items.len() > kept {
            // Illnesses and wounds go first, the oldest first; then the
            // oldest of the rest. The birth stays: it starts the story.
            let at = st
                .items
                .iter()
                .position(|i| matches!(i.kind, "fell_ill" | "injured"))
                .or_else(|| st.items.iter().position(|i| i.kind != "born"))
                .unwrap_or(0);
            st.items.remove(at);
            st.omitted += 1;
        }
    }

    /// Adds to the entry of `event` in the story of `agent` (an illness
    /// or a wound that ended).
    fn amend(&mut self, agent: u64, event: Option<u64>, tick: Tick, f: impl FnOnce(u64) -> String) {
        let Some(item) = self
            .stories
            .get_mut(&agent)
            .and_then(|st| st.items.iter_mut().rev().find(|i| event.is_some() && i.event == event))
        else {
            return;
        };
        let days = (tick - item.tick).div_ceil(TICKS_PER_DAY).max(1);
        item.text.push_str(&f(days));
    }

    /// The key events of lives: the agent's own and its closest kin's.
    fn story(&mut self, e: &Event, first_pair: bool) {
        let Some(a) = e.agent.map(|a| a.0) else { return };
        let sex = self.families.sex(a);
        let v = |male: &'static str, female: &'static str| text::by_sex(sex, male, female);
        let (t, event) = (e.tick, Some(e.id.0));
        let item =
            |kind: &'static str, text: String, agent: Option<u64>| StoryItem { tick: t, kind, text, event, agent };
        match e.kind {
            EventKind::Born { mother, father, twin, sex: child } => {
                let one = if twin {
                    text::by_sex(Some(child), " (один из двойни)", " (одна из двойни)")
                } else {
                    ""
                };
                let text = format!("{}{one}; мать — {mother}, отец — {father}", v("Родился", "Родилась"));
                self.tell(a, item("born", text, Some(mother.0)));
                let born = text::by_sex(Some(child), "Родился сын", "Родилась дочь");
                let twins = if twin { " (двойня)" } else { "" };
                for parent in [mother.0, father.0] {
                    self.tell(parent, item("child_born", format!("{born} A{a}{twins}"), Some(a)));
                }
            }
            EventKind::Mated { partner } if first_pair => {
                let text = format!("{} пару с {partner}", v("Впервые образовал", "Впервые образовала"));
                self.tell(a, item("paired", text, Some(partner.0)));
            }
            EventKind::Miscarried => self.tell(a, item("miscarried", "Беременность прервалась".into(), None)),
            // The core also marks agents that came into the world weaned
            // already (founders): only a child born here was weaned.
            EventKind::Weaned if self.families.get(a).is_some_and(|p| p.born_here()) => {
                let text = v("Перестал кормиться грудью", "Перестала кормиться грудью").to_string();
                self.tell(a, item("weaned", text, None));
            }
            EventKind::BecameAdult => {
                let text = format!("Исполнилось 16 лет: {}", v("стал взрослым", "стала взрослой"));
                self.tell(a, item("became_adult", text, None));
            }
            EventKind::BecameElder => {
                self.tell(a, item("became_elder", "Исполнилось 45 лет: началась старость".into(), None));
            }
            EventKind::FellIll { disease, severity } => {
                let name = text::disease_name(&self.chronicle.catalog, disease);
                let text = format!("{}: {name}, тяжесть {}", v("Заболел", "Заболела"), text::permille(severity));
                self.tell(a, item("fell_ill", text, None));
            }
            EventKind::Recovered { .. } => {
                let well = v("выздоровел", "выздоровела");
                self.amend(a, e.cause.map(|c| c.0), t, |d| format!("; {well} через {}", text::days(d)));
            }
            EventKind::Injured { severity } => {
                let text = format!("{}, тяжесть {}", v("Поранился", "Поранилась"), text::permille(severity));
                self.tell(a, item("injured", text, None));
            }
            EventKind::WoundHealed => {
                self.amend(a, e.cause.map(|c| c.0), t, |d| format!("; рана зажила через {}", text::days(d)));
            }
            EventKind::Died { cause, age_ticks } => {
                let illness = match cause {
                    DeathCause::Illness => e.cause.and_then(|c| self.chronicle.open.get(&c.0)).map(|(_, d)| *d),
                    _ => None,
                };
                let what = illness
                    .map(|d| format!(" ({})", text::disease_name(&self.chronicle.catalog, d)))
                    .unwrap_or_default();
                let of = text::died_of(cause);
                let text = format!("{} {of}{what} в возрасте {}", v("Умер", "Умерла"), text::age_of(age_ticks));
                self.tell(a, item("died", text, None));
                // Parents, children and partners who had children with it.
                let Some(p) = self.families.get(a).cloned() else { return };
                let female = p.sex == Sex::Female;
                let mut kin: Vec<(u64, &'static str)> = Vec::new();
                for parent in [p.mother, p.father].into_iter().flatten() {
                    kin.push((parent, if female { "Умерла дочь" } else { "Умер сын" }));
                }
                let as_parent = if female { "Умерла мать" } else { "Умер отец" };
                kin.extend(p.children.iter().map(|c| (*c, as_parent)));
                let as_partner = if female { "Умерла партнёрша" } else { "Умер партнёр" };
                kin.extend(p.partners.iter().filter(|(_, pr)| pr.children > 0).map(|(o, _)| (*o, as_partner)));
                for (other, words) in kin {
                    if self.families.get(other).is_some_and(|o| o.alive_at(t)) {
                        self.tell(other, item("relative_died", format!("{words} — A{a} ({of})"), Some(a)));
                    }
                }
            }
            _ => {}
        }
    }

    /// The life story of `id`: an entry for how it came into
    /// the world when it was not born here, then what was kept.
    pub fn story_out(&self, id: u64) -> Option<StoryOut> {
        let p = self.families.get(id)?;
        let cal = &self.chronicle.calendar;
        let entry = |i: &StoryItem| StoryEntryOut {
            tick: i.tick,
            date_text: text::day(&cal.time(i.tick)),
            age_text: text::age_long(p.age(i.tick)),
            kind: i.kind,
            text: i.text.clone(),
            event: i.event,
            agent: i.agent,
        };
        let mut entries = Vec::new();
        if !p.born_here() {
            let came = text::by_sex(Some(p.sex), "Появился в мире", "Появилась в мире");
            let how = if p.founder() {
                "вместе с первыми агентами"
            } else {
                "по команде оператора"
            };
            let age = match p.age_at_spawn {
                0 => text::by_sex(Some(p.sex), "новорождённым", "новорождённой").to_string(),
                a => format!("в возрасте {}", text::age_of(a)),
            };
            let first = StoryItem {
                tick: p.born,
                kind: "appeared",
                text: format!("{came} {how}, {age}"),
                event: None,
                agent: None,
            };
            entries.push(entry(&first));
        }
        let (items, omitted) =
            self.stories.get(&id).map_or((Vec::new(), 0), |st| (st.items.iter().map(entry).collect(), st.omitted));
        entries.extend(items);
        Some(StoryOut { agent: id, alive: p.alive(), entries, omitted, max_entries: STORY_KEPT })
    }

    /// Events and day records in the order they happened: the events of a
    /// day come before its record.
    pub fn feed<'a>(&mut self, events: impl IntoIterator<Item = &'a Event>, days: &[DayStats]) {
        let cal = self.chronicle.calendar;
        let mut events = events.into_iter().peekable();
        for d in days {
            while let Some(e) = events.next_if(|e| cal.day(e.tick) <= d.day) {
                self.event(e);
            }
            self.chronicle.day(d);
        }
        for e in events {
            self.event(e);
        }
    }

    pub fn calendar(&self) -> Calendar {
        self.chronicle.calendar
    }

    /// The patch the first agents were placed around: places are told
    /// from it.
    pub fn start(&self) -> Pos {
        self.chronicle.start
    }

    /// The latest illness of `agent` that began at or before `tick` and no
    /// more than `within` ticks earlier.
    pub fn illness_before(&self, agent: u64, tick: Tick, within: Tick) -> Option<u16> {
        let list = self.fell_ill.get(&agent)?;
        list.iter().rev().find(|(at, _)| *at <= tick && tick - at <= within).map(|(_, d)| *d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_core::Sex;
    use genesis_core::{CalendarStart, EntityId, EventId, SimTime, Spread};

    fn ev(id: u64, tick: Tick, agent: u64, kind: EventKind, cause: Option<u64>) -> Event {
        Event { id: EventId(id), tick, agent: Some(EntityId(agent)), kind, cause: cause.map(EventId) }
    }

    fn history() -> History {
        let cal = Calendar::new(CalendarStart { day_of_year: 90, hour: 6 });
        History::new(genesis_pack::base(), cal, Pos { x: 0, y: 0 })
    }

    fn day(d: u64, weather: WeatherKind, min: i16, max: i16, water: u32) -> DayStats {
        DayStats {
            day: d,
            date: SimTime::from_calendar_day(d),
            alive: 10,
            deaths: vec![],
            births: 0,
            hunger: Spread::default(),
            thirst: Spread::default(),
            energy: Spread::default(),
            health: Spread::default(),
            core_temp: Spread::default(),
            critical: 0,
            food: vec![],
            food_extra: 0,
            eaten: vec![],
            water_cells: water,
            frozen_cells: 0,
            snow_cover: false,
            temp_min: min,
            temp_mean: (min + max) / 2,
            temp_max: max,
            rain_mm: 0,
            weather,
            sick: vec![],
            incubating: vec![],
            immune: vec![],
            infections: vec![],
            recoveries: vec![],
            sick_agents: 0,
            injured: 0,
            injuries: 0,
            age_days: Spread::default(),
            elders: 0,

            births_by_sex: [0, 0],
            twin_births: 0,
            miscarriages: 0,
            maternal_deaths: 0,
            pregnant: 0,
            nursing_mothers: 0,
            stages: vec![],
            pyramid: vec![],
            max_generation: 0,
            death_ages: vec![],
            first_births: 0,
            first_birth_age_days: 0,
            birth_intervals: 0,
            birth_interval_days: 0,
            // The window around the start, with 1 000 basin patches.
            area: genesis_core::ChunkPos { cy: -1, cx: -1 },
            food_peak: vec![],
            basin_cells: 1000,
            stored_chunks: 0,
            records: 0,
            discovered_chunks: 0,
        }
    }

    fn texts(h: &History) -> Vec<(&'static str, String)> {
        h.chronicle.entries().iter().map(|e| (e.kind, e.text.clone())).collect()
    }

    #[test]
    fn an_epidemic_starts_at_three_and_ends_at_none() {
        let mut h = history();
        let cold = 0;
        let mut events =
            vec![ev(1, 10, 1, EventKind::Infected { disease: cold, via: Transmission::Environment }, None)];
        events.push(ev(2, 100, 1, EventKind::FellIll { disease: cold, severity: 200 }, Some(1)));
        // Agents 2..=4 catch it from 1 and from each other.
        for (k, a) in [2u64, 3, 4].iter().enumerate() {
            let id = 10 + 2 * k as u64;
            events.push(ev(
                id,
                200 + k as u64,
                *a,
                EventKind::Infected { disease: cold, via: Transmission::Contact },
                Some(1),
            ));
            events.push(ev(id + 1, 300 + k as u64, *a, EventKind::FellIll { disease: cold, severity: 200 }, Some(id)));
        }
        let fell = [2u64, 11, 13, 15];
        for (k, f) in fell.iter().enumerate() {
            let a = [1u64, 2, 3, 4][k];
            events.push(ev(20 + k as u64, 9000 + k as u64, a, EventKind::Recovered { disease: cold }, Some(*f)));
        }
        h.feed(&events, &[]);
        let t = texts(&h);
        assert_eq!(
            t[0],
            ("first_case", "Впервые в мире: простуда. Заболел агент A1 (не от другого агента — подхватил сам).".into())
        );
        assert_eq!(t[1], ("epidemic_start", "Началась эпидемия: простуда — больны 3 агента сразу.".into()));
        let end =
            "Эпидемия кончилась: простуда. Она длилась 7 дней, переболели 4 агента, больше всего больных сразу — 4.";
        assert_eq!(t[2], ("epidemic_end", end.into()));
        assert_eq!(t.len(), 3);
        // Contacts know their source.
        let i = h.infections.get(12).unwrap();
        assert_eq!((i.agent, i.from), (3, Some(1)));
        assert_eq!(h.illness_before(3, 5000, TICKS_PER_DAY * 5), Some(cold));
        assert_eq!(h.illness_before(3, 200, TICKS_PER_DAY), None);
    }

    #[test]
    fn deaths_name_the_disease_and_the_age() {
        let mut h = history();
        let fever = 1;
        let events = [
            ev(1, 10, 7, EventKind::Infected { disease: fever, via: Transmission::Operator }, None),
            ev(2, 20, 7, EventKind::FellIll { disease: fever, severity: 900 }, Some(1)),
            ev(
                3,
                30,
                7,
                EventKind::Died { cause: DeathCause::Illness, age_ticks: 72 * genesis_core::TICKS_PER_YEAR },
                Some(2),
            ),
            ev(
                4,
                40,
                8,
                EventKind::Died { cause: DeathCause::Injury, age_ticks: 31 * genesis_core::TICKS_PER_YEAR },
                None,
            ),
            ev(5, 50, 9, EventKind::BecameElder, None),
            ev(6, 60, 2, EventKind::BecameElder, None),
        ];
        h.feed(&events, &[]);
        let t = texts(&h);
        assert_eq!(t[1].1, "Агент A7 умер от болезни (лихорадка) в возрасте 72 лет.");
        assert_eq!(t[2].1, "Агент A8 умер от раны в возрасте 31 года.");
        assert_eq!(t[3], ("first_elder", "Впервые агент дожил до старости: агенту A9 исполнилось 45 лет.".into()));
        assert_eq!(t.len(), 4);
        assert!(h.fell_ill.is_empty(), "the dead are forgotten");
    }

    #[test]
    fn weather_streaks_droughts_and_famines() {
        let mut h = history();
        let mut days = Vec::new();
        // 1–4 July: «жара»; then 5 days of drought; frost in January.
        for d in 181..=186 {
            let w = if d <= 184 { WeatherKind::Heat } else { WeatherKind::Clear };
            days.push(day(d, w, 200, 350 + d as i16 - 181, if d >= 185 { 450 } else { 700 }));
        }
        days.push(day(187, WeatherKind::Clear, 200, 300, 620));
        for d in 365..=369 {
            days.push(day(d, WeatherKind::Cloudy, if d < 368 { -20 - d as i16 + 365 } else { 10 }, 80, 900));
        }
        let ticks = |d: u64| (d * TICKS_PER_DAY).saturating_sub(90 * TICKS_PER_DAY + 360);
        // Three of ten critically hungry on one day, nobody two days later.
        let hunger =
            |id: u64, a: u64, d: u64| ev(id, ticks(d) + 100, a, EventKind::NeedCritical { need: Need::Hunger }, None);
        let fed =
            |id: u64, a: u64, d: u64| ev(id, ticks(d) + 200, a, EventKind::NeedRelieved { need: Need::Hunger }, None);
        let mut events = vec![hunger(1, 1, 182), hunger(2, 2, 182), hunger(3, 3, 182)];
        events.extend([fed(4, 1, 183), fed(5, 2, 183), fed(6, 3, 183)]);
        let starved = EventKind::Died { cause: DeathCause::Starvation, age_ticks: 30 * genesis_core::TICKS_PER_YEAR };
        events.push(ev(7, ticks(183) + 300, 4, starved, None));
        h.feed(&events, &days);
        let t = texts(&h);
        let kinds: Vec<&str> = t.iter().map(|(k, _)| *k).collect();
        assert_eq!(
            kinds,
            ["famine_start", "death", "famine_end", "heat_wave", "drought_start", "drought_end", "frost"],
            "{t:?}"
        );
        assert_eq!(t[0].1, "Голод: за день критически голодали 3 агента из 10.");
        assert_eq!(t[2].1, "Голод кончился. Он длился 2 дня, от голода умер 1 агент.");
        assert_eq!(t[3].1, "Жара: с 1 по 4 июля, 1-й год, 4 дня подряд, до +35,3\u{a0}°C.");
        assert_eq!(t[4].1, "Засуха: воды вокруг группы осталось меньше половины — 45\u{a0}%.");
        assert_eq!(
            t[5].1,
            "Засуха кончилась: воды снова 62\u{a0}%. Она длилась 2 дня; меньше всего воды было 45\u{a0}%."
        );
        assert_eq!(t[6].1, "Морозы: с 1 по 3 января, 2-й год, 3 дня подряд ниже нуля, до −2,2\u{a0}°C.");
        // A heat wave is dated by the day it ended.
        let heat = &h.chronicle.entries()[3];
        assert_eq!(heat.day, 185);
        assert_eq!(heat.date_text, "5 июля, 1-й год");
        let e = h.chronicle.entries();
        assert!(e.iter().zip(e.iter().skip(1)).all(|(a, b)| a.tick <= b.tick));
        // The same day twice changes nothing.
        let n = h.chronicle.entries().len();
        h.chronicle.day(&days[0]);
        assert_eq!(h.chronicle.entries().len(), n);
    }

    #[test]
    fn a_famine_of_one_day_lasted_one_day() {
        let mut h = history();
        let days: Vec<DayStats> = (182..=183).map(|d| day(d, WeatherKind::Clear, 200, 300, 900)).collect();
        let at = |d: u64| (d * TICKS_PER_DAY).saturating_sub(90 * TICKS_PER_DAY + 360);
        let hungry = |a: u64| ev(a, at(182) + 100, a, EventKind::NeedCritical { need: Need::Hunger }, None);
        let fed = |a: u64| ev(a + 3, at(182) + 200, a, EventKind::NeedRelieved { need: Need::Hunger }, None);
        let events: Vec<Event> = (1..=3).map(hungry).chain((1..=3).map(fed)).collect();
        h.feed(&events, &days);
        let t = texts(&h);
        assert_eq!(t.len(), 2, "{t:?}");
        assert_eq!(t[1].1, "Голод кончился. Он длился 1 день, никто не умер от голода.");
    }

    /// A long life: illnesses are trimmed first, family entries stay, and
    /// `appeared` counts in the cap.
    #[test]
    fn a_long_story_keeps_family_events() {
        use crate::family::tests::person;
        use genesis_core::Sex::{Female as F, Male as M};
        let mut h = history();
        let people = vec![person(1, F, 0, None, 0), person(2, M, 0, None, 0), person(5, F, 100, Some((1, 2)), 1)];
        h.families.add(people);
        let e = |a: u64| EntityId(a);
        let mut events = vec![
            ev(1, 50, 1, EventKind::Mated { partner: e(2) }, None),
            ev(2, 50, 2, EventKind::Mated { partner: e(1) }, None),
            ev(4, 100, 5, EventKind::Born { mother: e(1), father: e(2), twin: false, sex: F }, None),
        ];
        // 40 years of colds, four a year.
        for k in 0..160u64 {
            let t = 1000 + k * 90 * TICKS_PER_DAY;
            events.push(ev(10 + 2 * k, t, 1, EventKind::FellIll { disease: 0, severity: 200 }, None));
            events.push(ev(
                11 + 2 * k,
                t + 3 * TICKS_PER_DAY,
                1,
                EventKind::Recovered { disease: 0 },
                Some(10 + 2 * k),
            ));
        }
        h.feed(&events, &[]);
        let s = h.story_out(1).unwrap();
        let count = |k: &str| s.entries.iter().filter(|x| x.kind == k).count();
        assert_eq!(s.entries.len(), STORY_KEPT);
        assert_eq!(s.entries[0].kind, "appeared");
        assert_eq!((count("paired"), count("child_born")), (1, 1));
        assert_eq!(count("fell_ill") + 3, STORY_KEPT);
        assert_eq!(s.omitted, 160 + 2 - (STORY_KEPT as u32 - 1));
    }

    #[test]
    fn births_firsts_and_life_stories() {
        use crate::family::tests::person;
        use genesis_core::Sex::{Female as F, Male as M};
        use genesis_core::TICKS_PER_YEAR as Y;
        let mut h = history();
        let mut people = vec![
            person(1, F, 0, None, 0),
            person(2, M, 0, None, 0),
            person(3, F, 0, None, 0),
            person(4, M, 0, None, 0),
            person(5, F, 100, Some((1, 2)), 1),
            person(6, M, 200, Some((3, 4)), 1),
            person(7, F, 200, Some((3, 4)), 1),
            person(8, M, 300, Some((5, 6)), 2),
        ];
        people[2].died = Some((200, DeathCause::Childbirth));
        people[0].died = Some((400, DeathCause::OldAge));
        people[1].died = Some((500, DeathCause::OldAge));
        people[3].died = Some((600, DeathCause::OldAge));
        h.families.add(people);
        let e = |a: u64| EntityId(a);
        let born = |mother: u64, father: u64, twin: bool, sex: Sex| EventKind::Born {
            mother: e(mother),
            father: e(father),
            twin,
            sex,
        };
        let died = |cause: DeathCause, years: u64| EventKind::Died { cause, age_ticks: years * Y };
        let events = [
            ev(1, 50, 1, EventKind::Mated { partner: e(2) }, None),
            ev(2, 50, 2, EventKind::Mated { partner: e(1) }, None),
            ev(4, 100, 5, born(1, 2, false, F), None),
            ev(5, 200, 6, born(3, 4, true, M), None),
            ev(6, 200, 7, born(3, 4, true, F), None),
            ev(7, 200, 3, died(DeathCause::Childbirth, 24), Some(5)),
            ev(8, 290, 5, EventKind::Mated { partner: e(6) }, None),
            ev(9, 291, 5, EventKind::Mated { partner: e(6) }, None),
            ev(10, 300, 8, born(5, 6, false, M), None),
            ev(11, 310, 5, EventKind::FellIll { disease: 0, severity: 200 }, None),
            ev(12, 310 + 3 * TICKS_PER_DAY, 5, EventKind::Recovered { disease: 0 }, Some(11)),
            ev(13, 400, 1, died(DeathCause::OldAge, 70), None),
            ev(14, 500, 2, died(DeathCause::OldAge, 71), None),
            ev(15, 600, 4, died(DeathCause::OldAge, 72), None),
        ];
        h.feed(&events, &[]);
        let t = texts(&h);
        let want = [
            ("first_birth", "Впервые в мире родился ребёнок: у A1 родилась дочь A5, отец — A2."),
            ("first_twins", "Впервые родилась двойня: у A3 — сын A6 и дочь A7, отец — A4."),
            ("maternal_death", "Агент A3 умерла при родах в возрасте 24 лет; дети — A6 и A7."),
            ("first_grandchild", "Родился первый внук — A8, сын A5 и A6: в мире третье поколение."),
            ("world_born_parents", "Впервые у ребёнка оба родителя родились в мире: у A5 и A6 родился сын A8."),
            ("first_case", "Впервые в мире: простуда. Заболела агент A5."),
            ("death", "Агент A1 умерла от старости в возрасте 70 лет."),
            ("death", "Агент A2 умер от старости в возрасте 71 года."),
            ("death", "Агент A4 умер от старости в возрасте 72 лет."),
            ("last_founder_died", "Из первых агентов мира не осталось никого: последним умер A4, в возрасте 72 лет."),
        ];
        let got: Vec<(&str, &str)> = t.iter().map(|(k, s)| (*k, s.as_str())).collect();
        assert_eq!(got, want);
        let entries = h.chronicle.entries();
        assert_eq!((entries[1].agent, entries[1].event), (Some(3), Some(5)));

        let story = |id: u64| -> Vec<(&'static str, String)> {
            h.story_out(id).unwrap().entries.iter().map(|e| (e.kind, e.text.clone())).collect()
        };
        assert_eq!(
            story(5),
            [
                ("born", "Родилась; мать — A1, отец — A2".to_string()),
                ("paired", "Впервые образовала пару с A6".to_string()),
                ("child_born", "Родился сын A8".to_string()),
                ("fell_ill", "Заболела: простуда, тяжесть 20\u{a0}%; выздоровела через 3 дня".to_string()),
                ("relative_died", "Умерла мать — A1 (от старости)".to_string()),
                ("relative_died", "Умер отец — A2 (от старости)".to_string()),
            ]
        );
        assert_eq!(story(6)[0].1, "Родился (один из двойни); мать — A3, отец — A4");
        assert_eq!(story(6)[1], ("relative_died", "Умерла мать — A3 (при родах)".to_string()));
        let four = story(4);
        assert_eq!(four[0], ("appeared", "Появился в мире вместе с первыми агентами, в возрасте 20 лет".to_string()));
        assert!(four.contains(&("relative_died", "Умерла партнёрша — A3 (при родах)".to_string())), "{four:?}");
        assert_eq!(four.last().unwrap(), &("died", "Умер от старости в возрасте 72 лет".to_string()));
        let one = h.story_out(1).unwrap();
        assert_eq!(one.entries[1].kind, "paired");
        assert_eq!(one.entries[0].age_text, "20 лет");
        assert!(!one.alive);
        assert!(h.story_out(99).is_none());
        // The partners of each, from the pairings and the births.
        let p = h.families.get(5).unwrap().partners[&6];
        assert_eq!((p.times, p.children, p.first), (2, 1, 290));
    }

    #[test]
    fn the_population_sets_records_halves_and_dies_out() {
        let mut h = history();
        let mut days = Vec::new();
        for (i, alive) in [10, 11, 12, 13, 15, 9, 7, 8, 0].into_iter().enumerate() {
            let mut d = day(200 + i as u64, WeatherKind::Clear, 100, 200, 900);
            d.alive = alive;
            days.push(d);
        }
        h.feed(&[], &days);
        let t = texts(&h);
        let got: Vec<(&str, &str)> = t.iter().map(|(k, s)| (*k, s.as_str())).collect();
        assert_eq!(
            got,
            [
                ("population_record", "Население мира — 12 агентов: больше, чем когда-либо раньше."),
                ("population_record", "Население мира — 15 агентов: больше, чем когда-либо раньше."),
                (
                    "population_halved",
                    "Население сократилось вдвое: живы 7 агентов, а больше всего было 15 (24 июля, 1-й год)."
                ),
                ("extinct", "В мире не осталось ни одного живого агента."),
            ]
        );
    }

    #[test]
    fn the_chronicle_tells_how_far_the_group_has_gone() {
        let mut h = history();
        let at = |d: u64, cx: i32, cy: i32| {
            let mut day = day(d, WeatherKind::Clear, 100, 200, 900);
            day.area = genesis_core::ChunkPos { cy, cx };
            day
        };
        // The window around the start, then its middle 9,6 km east (not
        // yet 10), 14,4 km, 52,8 km (25 and 50 in one day: only the
        // furthest is written), back home, and far to the north-west.
        let days =
            [at(100, -1, -1), at(101, 1, -1), at(102, 2, -1), at(103, 10, -1), at(104, -1, -1), at(105, -16, -16)];
        h.feed(&[], &days);
        let t = texts(&h);
        let far: Vec<&str> = t.iter().filter(|(k, _)| *k == "group_far").map(|(_, text)| text.as_str()).collect();
        assert_eq!(
            far,
            [
                "Группа ушла на 10\u{a0}км от старта.",
                "Группа ушла на 50\u{a0}км от старта.",
                "Группа ушла на 100\u{a0}км от старта."
            ]
        );
        assert_eq!(h.chronicle.entries().iter().find(|e| e.kind == "group_far").map(|e| e.day), Some(102));
    }
}
