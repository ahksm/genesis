//! Russian text for people: times, numbers, events. Shared by the
//! command line and the browser view.

use genesis_core::{
    Calendar, DeathCause, Event, EventKind, Growth, MAX_AGENTS, Need, Physiology, RejectReason, Season, SimTime,
    TICKS_PER_DAY, TICKS_PER_HOUR, Tick, WeatherKind,
};

/// Month names in the genitive case, as in a date: «12 апреля».
pub const MONTHS: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

/// Month names as titles: «Апрель».
pub const MONTH_NAMES: [&str; 12] = [
    "январь",
    "февраль",
    "март",
    "апрель",
    "май",
    "июнь",
    "июль",
    "август",
    "сентябрь",
    "октябрь",
    "ноябрь",
    "декабрь",
];

/// «12 апреля, 1-й год».
pub fn day(t: &SimTime) -> String {
    format!("{} {}, {}-й год", t.day, MONTHS[usize::from(t.month - 1)], t.year)
}

/// «12 апреля, 1-й год, 06:00».
pub fn date(t: &SimTime) -> String {
    format!("{}, {:02}:{:02}", day(t), t.hour, t.minute)
}

/// The world's date and time at a tick: «12 апреля, 1-й год, 06:00».
pub fn when(cal: &Calendar, tick: Tick) -> String {
    date(&cal.time(tick))
}

/// A calendar day (days since 1 January of year 1): «12 апреля, 1-й год».
pub fn calendar_day(d: u64) -> String {
    day(&SimTime::from_calendar_day(d))
}

pub fn season(s: Season) -> &'static str {
    match s {
        Season::Spring => "весна",
        Season::Summer => "лето",
        Season::Autumn => "осень",
        Season::Winter => "зима",
    }
}

/// Stable machine name of a season, as in the API.
pub fn season_id(s: Season) -> &'static str {
    match s {
        Season::Spring => "spring",
        Season::Summer => "summer",
        Season::Autumn => "autumn",
        Season::Winter => "winter",
    }
}

/// Stable machine name of a kind of weather, as in the API.
pub fn weather_id(k: WeatherKind) -> &'static str {
    match k {
        WeatherKind::Clear => "clear",
        WeatherKind::Cloudy => "cloudy",
        WeatherKind::Rain => "rain",
        WeatherKind::Storm => "storm",
        WeatherKind::Snow => "snow",
        WeatherKind::Fog => "fog",
        WeatherKind::Heat => "heat",
    }
}

pub fn weather(k: WeatherKind) -> &'static str {
    match k {
        WeatherKind::Clear => "ясно",
        WeatherKind::Cloudy => "облачно",
        WeatherKind::Rain => "дождь",
        WeatherKind::Storm => "гроза",
        WeatherKind::Snow => "снег",
        WeatherKind::Fog => "туман",
        WeatherKind::Heat => "жара",
    }
}

/// Tenths of a degree → «+12,5 °C», «−3,0 °C».
pub fn temp(deci: i32) -> String {
    let sign = if deci < 0 { "−" } else { "+" };
    let a = deci.unsigned_abs();
    format!("{sign}{},{} °C", a / 10, a % 10)
}

/// How warm an agent feels: machine name and Russian word. Freezing: the
/// core is below 36.5 °C or the felt temperature 10 °C below the comfort
/// band; overheating: the core is above 37.5 °C.
pub fn feels(core_milli: i32, felt: i16, phys: &Physiology) -> (&'static str, &'static str) {
    if core_milli < 36_500 || felt < phys.comfort_low - 100 {
        ("freezing", "мёрзнет")
    } else if core_milli > 37_500 {
        ("overheating", "перегрев")
    } else if felt < phys.comfort_low {
        ("cool", "прохладно")
    } else if felt > phys.comfort_high {
        ("hot", "жарко")
    } else {
        ("comfortable", "комфортно")
    }
}

/// What an action of the frame means, in words.
pub fn action_text(action: &str) -> &'static str {
    match action {
        "move" => "идёт",
        "eat" => "ест",
        "drink" => "пьёт",
        "sleep" => "спит",
        "rest" => "отдыхает",
        _ => "стоит на месте",
    }
}

/// How a plant species grows: `fruiting`, `vegetative` or `none`.
pub fn plant_kind(g: &Growth) -> &'static str {
    match g {
        Growth::None => "none",
        Growth::Fruiting(_) => "fruiting",
        Growth::Vegetative(_) => "vegetative",
    }
}

/// A need value as a whole percentage: «97 %».
pub fn need_percent(v: u32) -> String {
    format!("{} %", v / 10_000)
}

pub fn span(ticks: u64) -> String {
    let (d, h, m) = (ticks / TICKS_PER_DAY, ticks % TICKS_PER_DAY / TICKS_PER_HOUR, ticks % TICKS_PER_HOUR);
    match (d, h) {
        (0, 0) => format!("{m} мин"),
        (0, _) => format!("{h} ч {m} мин"),
        _ => format!("{d} дн {h} ч"),
    }
}

/// 1234567 → "1 234 567".
pub fn int(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Russian plural: `plural(n, "шаг", "шага", "шагов")`.
pub fn plural<'a>(n: u64, one: &'a str, few: &'a str, many: &'a str) -> &'a str {
    match (n % 10, n % 100) {
        (_, 11..=14) => many,
        (1, _) => one,
        (2..=4, _) => few,
        _ => many,
    }
}

/// "1 такт", "3 такта", "25 тактов".
pub fn ticks(n: u64) -> String {
    format!("{} {}", int(n), plural(n, "такт", "такта", "тактов"))
}

pub fn speed(x: f64) -> String {
    if x >= 100.0 { int(x.round() as u64) } else { format!("{x:.1}") }
}

pub fn percent(v: u32) -> String {
    format!("{}%", v / 10_000)
}

fn need(n: Need) -> (&'static str, &'static str) {
    match n {
        Need::Hunger => ("критический голод", "утолил голод"),
        Need::Thirst => ("критическая жажда", "утолил жажду"),
        Need::Energy => ("критическая усталость", "отдохнул"),
        Need::Cold => ("переохлаждение", "согрелся"),
        Need::Heat => ("перегрев", "остыл"),
    }
}

/// Short name of a need: «голод», «холод».
pub fn need_name(n: Need) -> &'static str {
    match n {
        Need::Hunger => "голод",
        Need::Thirst => "жажда",
        Need::Energy => "усталость",
        Need::Cold => "холод",
        Need::Heat => "жара",
    }
}

/// What happened, without the time.
pub fn event_text(e: &Event) -> String {
    let who = e.agent.map(|a| format!("агент {a}")).unwrap_or_default();
    match &e.kind {
        EventKind::Spawned { x, y } => format!("{who} появился в клетке ({x}, {y})"),
        EventKind::FellAsleep => format!("{who} уснул"),
        EventKind::WokeUp { slept_ticks } => format!("{who} проснулся, спал {}", span(*slept_ticks)),
        EventKind::Collapsed => format!("{who} обессилел и уснул на месте"),
        EventKind::Ate { .. } => format!("{who} поел"),
        EventKind::Drank => format!("{who} попил"),
        EventKind::NeedCritical { need: n } => format!("{who}: {}", need(*n).0),
        EventKind::NeedRelieved { need: n } => format!("{who} {}", need(*n).1),
        EventKind::Died { cause, age_ticks } => {
            let c = match cause {
                DeathCause::Starvation => "от голода",
                DeathCause::Dehydration => "от жажды",
                DeathCause::Exhaustion => "от истощения",
                DeathCause::Hypothermia => "от переохлаждения",
                DeathCause::Heatstroke => "от теплового удара",
            };
            format!("{who} умер {c} в возрасте {}", span(*age_ticks))
        }
        EventKind::CommandApplied { command_id, cells } => {
            if *cells > 0 {
                format!("команда №{command_id} выполнена, клеток: {cells}")
            } else {
                format!("команда №{command_id} выполнена")
            }
        }
        EventKind::CommandRejected { command_id, reason } => {
            format!("команда №{command_id} отклонена: {}", reject_reason(*reason))
        }
    }
}

/// Why the world did not apply a command.
pub fn reject_reason(reason: RejectReason) -> String {
    match reason {
        RejectReason::OutOfBounds => "место вне карты".into(),
        RejectReason::OutOfRange => "значение вне допустимых пределов".into(),
        RejectReason::NotLand => "на этом месте вода".into(),
        RejectReason::TooMany => format!("агентов уже слишком много (не больше {MAX_AGENTS})"),
        RejectReason::NoSuchAgent => "такого живого агента нет".into(),
    }
}

/// A log line: time, text and the cause reference.
pub fn event(cal: &Calendar, e: &Event) -> String {
    let cause = e.cause.map(|c| format!(" (причина: событие {c})")).unwrap_or_default();
    format!("[{}] {}{}", when(cal, e.tick), event_text(e), cause)
}

/// Stable machine name of an event kind, as in the API.
pub fn event_kind(kind: &EventKind) -> &'static str {
    match kind {
        EventKind::Spawned { .. } => "spawned",
        EventKind::FellAsleep => "fell_asleep",
        EventKind::WokeUp { .. } => "woke_up",
        EventKind::Collapsed => "collapsed",
        EventKind::Ate { .. } => "ate",
        EventKind::Drank => "drank",
        EventKind::NeedCritical { .. } => "need_critical",
        EventKind::NeedRelieved { .. } => "need_relieved",
        EventKind::Died { .. } => "died",
        EventKind::CommandApplied { .. } => "command_applied",
        EventKind::CommandRejected { .. } => "command_rejected",
    }
}

pub fn death_cause(cause: DeathCause) -> (&'static str, &'static str) {
    match cause {
        DeathCause::Starvation => ("starvation", "голод"),
        DeathCause::Dehydration => ("dehydration", "жажда"),
        DeathCause::Exhaustion => ("exhaustion", "истощение"),
        DeathCause::Hypothermia => ("hypothermia", "переохлаждение"),
        DeathCause::Heatstroke => ("heatstroke", "тепловой удар"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_times() {
        assert_eq!(int(1234567), "1 234 567");
        assert_eq!(int(12), "12");
        assert_eq!(ticks(1), "1 такт");
        assert_eq!(ticks(274), "274 такта");
        assert_eq!(ticks(12), "12 тактов");
        assert_eq!(ticks(1440), "1 440 тактов");
        let cal = Calendar::new(genesis_core::CalendarStart::default());
        assert_eq!(when(&cal, 0), "1 апреля, 1-й год, 06:00");
        assert_eq!(when(&cal, 11 * TICKS_PER_DAY), "12 апреля, 1-й год, 06:00");
        assert_eq!(when(&cal, 275 * TICKS_PER_DAY - 7 * TICKS_PER_HOUR + 5), "31 декабря, 1-й год, 23:05");
        assert_eq!(when(&cal, 275 * TICKS_PER_DAY), "1 января, 2-й год, 06:00");
        assert_eq!(calendar_day(90), "1 апреля, 1-й год");
        assert_eq!(temp(125), "+12,5 °C");
        assert_eq!(temp(-30), "−3,0 °C");
        assert_eq!(temp(-5), "−0,5 °C");
        assert_eq!(span(61), "1 ч 1 мин");
        assert_eq!(span(TICKS_PER_DAY * 2 + 120), "2 дн 2 ч");
        assert_eq!(need_percent(973_000), "97 %");
    }

    #[test]
    fn how_warm_it_feels() {
        let p = Physiology::default();
        assert_eq!(feels(37_000, 200, &p).1, "комфортно");
        assert_eq!(feels(37_000, 120, &p).1, "прохладно");
        assert_eq!(feels(37_000, 40, &p).1, "мёрзнет");
        assert_eq!(feels(36_000, 200, &p).1, "мёрзнет");
        assert_eq!(feels(37_000, 300, &p).1, "жарко");
        assert_eq!(feels(38_100, 350, &p).1, "перегрев");
        assert_eq!(feels(37_000, 50, &p).0, "cool");
    }

    #[test]
    fn rejections_are_explained() {
        let e = |reason| Event {
            id: genesis_core::EventId(7),
            tick: 0,
            agent: None,
            kind: EventKind::CommandRejected { command_id: 3, reason },
            cause: None,
        };
        assert_eq!(event_text(&e(RejectReason::NotLand)), "команда №3 отклонена: на этом месте вода");
        assert_eq!(
            event_text(&e(RejectReason::TooMany)),
            "команда №3 отклонена: агентов уже слишком много (не больше 1000)"
        );
        assert_eq!(event_text(&e(RejectReason::NoSuchAgent)), "команда №3 отклонена: такого живого агента нет");
    }
}
