//! Russian text for people: times, numbers, events. Shared by the
//! command line and the browser view.

use genesis_core::{
    CORE_NORMAL, Calendar, Catalog, DeathCause, DiseaseKind, Event, EventKind, Growth, LifeStage, MAX_AGENTS, Need,
    Physiology, RejectReason, Season, SimTime, TICKS_PER_DAY, TICKS_PER_HOUR, TICKS_PER_YEAR, Tick, Transmission,
    WeatherKind,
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

/// Tenths of a degree → «+12,5 °C», «−3,0 °C» (a no-break space before
/// the unit, so that it never wraps alone onto the next line).
pub fn temp(deci: i32) -> String {
    let sign = if deci < 0 { "−" } else { "+" };
    let a = deci.unsigned_abs();
    format!("{sign}{},{}\u{a0}°C", a / 10, a % 10)
}

/// How warm an agent feels: machine name and Russian word. Freezing: the
/// core is below 36.5 °C or the felt temperature 10 °C below the comfort
/// band; overheating: the core is above 37.5 °C. The heat of a fever
/// (`fever`, milli-°C above normal) does not count: it is shown as «жар».
pub fn feels(core_milli: i32, felt: i16, fever: i32, phys: &Physiology) -> (&'static str, &'static str) {
    let core_milli = core_milli - fever.clamp(0, (core_milli - CORE_NORMAL).max(0));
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
    format!("{}\u{a0}%", v / 10_000)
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

/// «27 лет», «1 год», «3 года»; younger than a year: «5 дней».
pub fn age(ticks: u64) -> String {
    let years = ticks / TICKS_PER_YEAR;
    if years > 0 {
        return format!("{years} {}", plural(years, "год", "года", "лет"));
    }
    let days = ticks / TICKS_PER_DAY;
    format!("{days} {}", plural(days, "день", "дня", "дней"))
}

/// Age after «в возрасте»: «72 лет», «21 года», «5 дней».
pub fn age_of(ticks: u64) -> String {
    let years = ticks / TICKS_PER_YEAR;
    if years > 0 {
        let word = if years % 10 == 1 && years % 100 != 11 { "года" } else { "лет" };
        return format!("{years} {word}");
    }
    let days = ticks / TICKS_PER_DAY;
    let word = if days % 10 == 1 && days % 100 != 11 { "дня" } else { "дней" };
    format!("{days} {word}")
}

/// «от голода», «от болезни»: what an agent died of.
pub fn died_of(cause: DeathCause) -> &'static str {
    match cause {
        DeathCause::Starvation => "от голода",
        DeathCause::Dehydration => "от жажды",
        DeathCause::Exhaustion => "от истощения",
        DeathCause::Hypothermia => "от переохлаждения",
        DeathCause::Heatstroke => "от теплового удара",
        DeathCause::Illness => "от болезни",
        DeathCause::OldAge => "от старости",
        DeathCause::Injury => "от раны",
    }
}

/// «5 дней», «1 день», «22 дня».
pub fn days(n: u64) -> String {
    format!("{n} {}", plural(n, "день", "дня", "дней"))
}

/// «3 агента», «1 агент», «5 агентов».
pub fn agents(n: u64) -> String {
    format!("{n} {}", plural(n, "агент", "агента", "агентов"))
}

/// Kind of a disease, as in the API.
pub fn disease_kind(kind: DiseaseKind) -> &'static str {
    match kind {
        DiseaseKind::Infection => "infection",
        DiseaseKind::Poisoning => "poisoning",
        DiseaseKind::WoundInfection => "wound_infection",
    }
}

/// Calendar days `first..=last` in words: «с 3 по 7 июля, 2-й год»,
/// «с 28 июня по 3 июля, 2-й год», «с 28 декабря, 1-й год, по 3 января, 2-й год».
pub fn day_range(first: u64, last: u64) -> String {
    let (a, b) = (SimTime::from_calendar_day(first), SimTime::from_calendar_day(last));
    let month = |t: &SimTime| MONTHS[usize::from(t.month - 1)];
    if first == last {
        return day(&a);
    }
    if a.year != b.year {
        return format!("с {}, по {}", day(&a), day(&b));
    }
    if a.month == b.month {
        return format!("с {} по {} {}, {}-й год", a.day, b.day, month(&b), b.year);
    }
    format!("с {} {} по {} {}, {}-й год", a.day, month(&a), b.day, month(&b), b.year)
}

/// A share in ‰ as whole per cent: «45 %».
pub fn permille(v: u16) -> String {
    format!("{}\u{a0}%", (u32::from(v) + 5) / 10)
}

/// Life stage: machine name and Russian word.
pub fn life_stage(s: LifeStage) -> (&'static str, &'static str) {
    match s {
        LifeStage::Infant => ("infant", "младенец"),
        LifeStage::Child => ("child", "ребёнок"),
        LifeStage::Adolescent => ("adolescent", "подросток"),
        LifeStage::Adult => ("adult", "взрослый"),
        LifeStage::Elder => ("elder", "пожилой"),
    }
}

/// Name of a disease of the catalog.
pub fn disease_name(catalog: &Catalog, disease: u16) -> &str {
    catalog.disease(disease).map_or("болезнь", |d| d.name.as_str())
}

/// How a disease was caught: machine name and Russian words.
pub fn transmission(catalog: &Catalog, via: Transmission) -> (&'static str, String) {
    match via {
        Transmission::Contact => ("contact", "от другого агента".into()),
        Transmission::Water => ("water", "от стоячей воды".into()),
        Transmission::Food { species } => {
            let name = catalog.plant(species).map_or("растение", |p| p.name.as_str());
            ("food", format!("съел: {name}"))
        }
        Transmission::Wound => ("wound", "через рану".into()),
        Transmission::Environment => ("environment", "не от другого агента — подхватил сам".into()),
        Transmission::Operator => ("operator", "по команде оператора".into()),
    }
}

/// What happened, without the time. Disease and plant names come from
/// the world's catalog.
pub fn event_text(e: &Event, catalog: &Catalog) -> String {
    let who = e.agent.map(|a| format!("агент {a}")).unwrap_or_default();
    let whose = e.agent.map(|a| format!("агента {a}")).unwrap_or_default();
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
            format!("{who} умер {} в возрасте {}", died_of(*cause), age_of(*age_ticks))
        }
        EventKind::Infected { disease, via } => {
            let name = disease_name(catalog, *disease);
            let how = transmission(catalog, *via).1;
            match catalog.disease(*disease).map(|d| d.kind) {
                Some(DiseaseKind::Poisoning) => format!("{who} отравился ({how})"),
                Some(DiseaseKind::WoundInfection) if matches!(via, Transmission::Wound) => {
                    format!("в рану {whose} попала зараза")
                }
                Some(DiseaseKind::WoundInfection) => format!("в рану {whose} попала зараза ({how})"),
                _ => format!("{who} заразился: {name} ({how})"),
            }
        }
        EventKind::FellIll { disease, severity } => {
            format!("{who} заболел: {}, тяжесть {}", disease_name(catalog, *disease), permille(*severity))
        }
        EventKind::Recovered { disease } => format!("{who} выздоровел: {}", disease_name(catalog, *disease)),
        EventKind::Injured { severity } => format!("{who} поранился, тяжесть {}", permille(*severity)),
        EventKind::WoundHealed => format!("у {whose} зажила рана"),
        EventKind::BecameElder => format!("{who}: исполнилось 45 лет, начинается старость"),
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
        RejectReason::Immune => "у агента иммунитет к этой болезни".into(),
        RejectReason::AlreadyIll => "агент уже заражён этой болезнью или болен ею".into(),
        RejectReason::NoSuchDisease => "такой болезни нет".into(),
        RejectReason::NotIll => "агент здоров: лечить нечего".into(),
        RejectReason::NoInjury => "у агента нет раны, воспалиться нечему".into(),
    }
}

/// A log line: time, text and the cause reference.
pub fn event(cal: &Calendar, catalog: &Catalog, e: &Event) -> String {
    let cause = e.cause.map(|c| format!(" (причина: событие {c})")).unwrap_or_default();
    format!("[{}] {}{}", when(cal, e.tick), event_text(e, catalog), cause)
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
        EventKind::Infected { .. } => "infected",
        EventKind::FellIll { .. } => "fell_ill",
        EventKind::Recovered { .. } => "recovered",
        EventKind::Injured { .. } => "injured",
        EventKind::WoundHealed => "wound_healed",
        EventKind::BecameElder => "became_elder",
    }
}

pub fn death_cause(cause: DeathCause) -> (&'static str, &'static str) {
    match cause {
        DeathCause::Starvation => ("starvation", "голод"),
        DeathCause::Dehydration => ("dehydration", "жажда"),
        DeathCause::Exhaustion => ("exhaustion", "истощение"),
        DeathCause::Hypothermia => ("hypothermia", "переохлаждение"),
        DeathCause::Heatstroke => ("heatstroke", "тепловой удар"),
        DeathCause::Illness => ("illness", "болезнь"),
        DeathCause::OldAge => ("old_age", "старость"),
        DeathCause::Injury => ("injury", "рана"),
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
        assert_eq!(temp(125), "+12,5\u{a0}°C");
        assert_eq!(temp(-30), "−3,0\u{a0}°C");
        assert_eq!(temp(-5), "−0,5\u{a0}°C");
        assert_eq!(span(61), "1 ч 1 мин");
        assert_eq!(span(TICKS_PER_DAY * 2 + 120), "2 дн 2 ч");
        assert_eq!(need_percent(973_000), "97\u{a0}%");
    }

    #[test]
    fn how_warm_it_feels() {
        let p = Physiology::default();
        assert_eq!(feels(37_000, 200, 0, &p).1, "комфортно");
        assert_eq!(feels(37_000, 120, 0, &p).1, "прохладно");
        assert_eq!(feels(37_000, 40, 0, &p).1, "мёрзнет");
        assert_eq!(feels(36_000, 200, 0, &p).1, "мёрзнет");
        assert_eq!(feels(37_000, 300, 0, &p).1, "жарко");
        assert_eq!(feels(38_100, 350, 0, &p).1, "перегрев");
        assert_eq!(feels(37_000, 50, 0, &p).0, "cool");
        // A fever's own heat is not overheating, and a fever only starting
        // to raise the core is not freezing.
        assert_eq!(feels(37_600, 103, 600, &p).1, "прохладно");
        assert_eq!(feels(37_100, 200, 600, &p).1, "комфортно");
        assert_eq!(feels(38_400, 350, 600, &p).1, "перегрев");
        assert_eq!(feels(36_000, 200, 600, &p).1, "мёрзнет");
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
        let c = genesis_pack::base();
        assert_eq!(event_text(&e(RejectReason::NotLand), &c), "команда №3 отклонена: на этом месте вода");
        assert_eq!(
            event_text(&e(RejectReason::TooMany), &c),
            "команда №3 отклонена: агентов уже слишком много (не больше 1000)"
        );
        assert_eq!(event_text(&e(RejectReason::NoSuchAgent), &c), "команда №3 отклонена: такого живого агента нет");
        assert_eq!(event_text(&e(RejectReason::Immune), &c), "команда №3 отклонена: у агента иммунитет к этой болезни");
    }

    #[test]
    fn health_events_read_well() {
        let c = genesis_pack::base();
        let e = |kind| Event {
            id: genesis_core::EventId(7),
            tick: 0,
            agent: Some(genesis_core::EntityId(3)),
            kind,
            cause: None,
        };
        let d = |id: &str| c.disease_index(id).unwrap();
        let berries = c.plant_index("toxic_berries").unwrap();
        let cold = EventKind::Infected { disease: d("cold"), via: Transmission::Contact };
        assert_eq!(event_text(&e(cold), &c), "агент A3 заразился: простуда (от другого агента)");
        let food = EventKind::Infected { disease: d("poisoning"), via: Transmission::Food { species: berries } };
        assert_eq!(event_text(&e(food), &c), "агент A3 отравился (съел: ядовитые ягоды)");
        let wound = EventKind::Infected { disease: d("wound_infection"), via: Transmission::Wound };
        assert_eq!(event_text(&e(wound), &c), "в рану агента A3 попала зараза");
        let ordered = EventKind::Infected { disease: d("wound_infection"), via: Transmission::Operator };
        assert_eq!(event_text(&e(ordered), &c), "в рану агента A3 попала зараза (по команде оператора)");
        let first = EventKind::Infected { disease: d("cold"), via: Transmission::Environment };
        assert_eq!(event_text(&e(first), &c), "агент A3 заразился: простуда (не от другого агента — подхватил сам)");
        let ill = EventKind::FellIll { disease: d("fever"), severity: 456 };
        assert_eq!(event_text(&e(ill), &c), "агент A3 заболел: лихорадка, тяжесть 46\u{a0}%");
        assert_eq!(event_text(&e(EventKind::Recovered { disease: d("cold") }), &c), "агент A3 выздоровел: простуда");
        assert_eq!(event_text(&e(EventKind::WoundHealed), &c), "у агента A3 зажила рана");
        let died = EventKind::Died { cause: DeathCause::OldAge, age_ticks: 72 * TICKS_PER_YEAR + 5 };
        assert_eq!(event_text(&e(died), &c), "агент A3 умер от старости в возрасте 72 лет");
        assert_eq!(age(21 * TICKS_PER_YEAR), "21 год");
        assert_eq!(age(23 * TICKS_PER_YEAR), "23 года");
        assert_eq!(age(TICKS_PER_DAY * 5), "5 дней");
        assert_eq!(age_of(21 * TICKS_PER_YEAR), "21 года");
        assert_eq!(age_of(11 * TICKS_PER_YEAR), "11 лет");
        assert_eq!(age_of(TICKS_PER_DAY), "1 дня");
        assert_eq!(life_stage(LifeStage::Elder).1, "пожилой");
    }
}
