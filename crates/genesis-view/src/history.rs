//! What the server derives from the event and stats logs of the whole
//! world: recent infections (for the «Болезни» layer and «Почему?»), the
//! illnesses each agent fell ill with lately, and the chronicle
//! («Летопись»). Everything here is rebuilt from the logs when the program
//! starts, and it is bounded.

use crate::model::{ChronicleEntry, InfectionOut};
use crate::text;
use genesis_core::{
    Calendar, Catalog, DayStats, DeathCause, Event, EventKind, Need, TICKS_PER_DAY, Tick, Transmission, WeatherKind,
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

/// An epidemic: at least this many agents sick with the same contagious
/// disease at once. It ends when nobody is sick with it any more.
pub const EPIDEMIC_SICK: usize = 3;
/// A heat wave: at least this many days in a row of «жара».
pub const HEAT_DAYS: u64 = 3;
/// Frost: at least this many days in a row with the minimum below 0 °C.
pub const FROST_DAYS: u64 = 3;
/// A drought starts when the water cells fall below this share of the
/// wettest day (‰) and ends when they are back at `DROUGHT_END`.
pub const DROUGHT_START: u64 = 500;
pub const DROUGHT_END: u64 = 600;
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
        | EventKind::BecameElder => true,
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
    /// Water cells on the wettest day (every basin cell).
    water_max: u64,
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
}

impl Chronicle {
    pub fn new(catalog: Catalog, calendar: Calendar, water_max: u64) -> Self {
        Self {
            entries: VecDeque::new(),
            next_id: 1,
            catalog,
            calendar,
            water_max,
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

    /// One event, in the order of the log.
    pub fn event(&mut self, e: &Event) {
        let t = e.tick;
        let agent = e.agent.map(|a| a.0);
        match (&e.kind, agent) {
            (&EventKind::Infected { via, .. }, Some(_)) => {
                self.caught.insert(e.id.0, (t, via));
                let limit = t.saturating_sub(INFECTIONS_FOR);
                self.caught.retain(|_, (at, _)| *at >= limit);
            }
            (&EventKind::FellIll { disease, .. }, Some(a)) => {
                let via = e.cause.and_then(|c| self.caught.remove(&c.0)).map(|(_, v)| v);
                if self.seen.insert(disease) {
                    let how = via.map(|v| format!(" ({})", text::transmission(&self.catalog, v).1)).unwrap_or_default();
                    let text = format!("Впервые в мире: {}. Заболел агент A{a}{how}.", self.name(disease));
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
                let text =
                    format!("Агент A{a} умер {}{what} в возрасте {}.", text::died_of(cause), text::age_of(age_ticks));
                self.add(t, "death", text, Some(a), Some(e.id.0), illness);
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

        // Drought: the water left on the map.
        if let Some(share) = (u64::from(d.water_cells) * 1000).checked_div(self.water_max) {
            match &mut self.drought {
                None if share < DROUGHT_START => {
                    self.drought = Some(Drought { first: d.day, lowest: share });
                    let max = self.water_max;
                    let text = format!(
                        "Засуха: воды на карте осталось меньше половины — {}\u{a0}% ({} из {max} {}).",
                        share / 10,
                        d.water_cells,
                        text::plural(max, "клетки", "клеток", "клеток")
                    );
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

/// Everything the server derives from the logs of the world.
#[derive(Clone, Debug)]
pub struct History {
    pub infections: Infections,
    pub chronicle: Chronicle,
    /// Illnesses each agent fell ill with lately: (tick, disease), newest last.
    pub fell_ill: BTreeMap<u64, VecDeque<(Tick, u16)>>,
}

impl History {
    pub fn new(catalog: Catalog, calendar: Calendar, water_max: u64) -> Self {
        Self {
            infections: Infections::default(),
            chronicle: Chronicle::new(catalog, calendar, water_max),
            fell_ill: BTreeMap::new(),
        }
    }

    pub fn event(&mut self, e: &Event) {
        if !wanted(e) {
            return;
        }
        self.infections.push(e);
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
            _ => {}
        }
        self.chronicle.event(e);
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
    use genesis_core::{CalendarStart, EntityId, EventId, SimTime, Spread};

    fn ev(id: u64, tick: Tick, agent: u64, kind: EventKind, cause: Option<u64>) -> Event {
        Event { id: EventId(id), tick, agent: Some(EntityId(agent)), kind, cause: cause.map(EventId) }
    }

    fn history() -> History {
        let cal = Calendar::new(CalendarStart { day_of_year: 90, hour: 6 });
        History::new(genesis_pack::base(), cal, 1000)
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
        assert_eq!(t[4].1, "Засуха: воды на карте осталось меньше половины — 45\u{a0}% (450 из 1000 клеток).");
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
}
