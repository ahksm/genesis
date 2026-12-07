//! Russian text for people: times, numbers, events. Shared by the
//! command line and the browser view.

use genesis_core::{
    CORE_NORMAL, Calendar, Catalog, DeathCause, DiseaseKind, Event, EventKind, Growth, LifeStage, LifeStages,
    MAX_AGENTS, Need, Physiology, Pos, RejectReason, Season, Sex, SimTime, TICKS_PER_DAY, TICKS_PER_HOUR,
    TICKS_PER_YEAR, Tick, Transmission, WeatherKind,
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
        "mate" => "образует пару",
        "nurse" => "кормит грудью",
        "feed" => "кормит ребёнка",
        "carry" => "берёт ребёнка на руки",
        "put_down" => "опускает ребёнка",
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

/// «450 м», «3,2 км», «157 км»: how far `patches` patches are (75 m each).
pub fn distance(patches: u64) -> String {
    let m = patches * u64::from(crate::map::CELL_M);
    if m < 1000 {
        return format!("{m}\u{a0}м");
    }
    // Tenths of a kilometre below 100 km, whole kilometres from there.
    let tenths = (m + 50) / 100;
    if tenths < 1000 {
        format!("{},{}\u{a0}км", tenths / 10, tenths % 10)
    } else {
        format!("{}\u{a0}км", int((m + 500) / 1000))
    }
}

/// Where a patch is, from the start of the world: «3,2 км к востоку,
/// 1,1 км к северу от старта»; «у старта» for the start itself. The y
/// axis grows to the south.
pub fn place(x: i32, y: i32, start: Pos) -> String {
    let (dx, dy) = (i64::from(x) - i64::from(start.x), i64::from(y) - i64::from(start.y));
    let mut parts = Vec::new();
    if dx != 0 {
        parts.push(format!("{} к {}", distance(dx.unsigned_abs()), if dx > 0 { "востоку" } else { "западу" }));
    }
    if dy != 0 {
        parts.push(format!("{} к {}", distance(dy.unsigned_abs()), if dy > 0 { "югу" } else { "северу" }));
    }
    if parts.is_empty() { "у старта".into() } else { format!("{} от старта", parts.join(", ")) }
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

/// A critical need, and what an agent did when it passed (by its sex).
fn need(n: Need, sex: Option<Sex>) -> (&'static str, &'static str) {
    match n {
        Need::Hunger => ("критический голод", by_sex(sex, "утолил голод", "утолила голод")),
        Need::Thirst => ("критическая жажда", by_sex(sex, "утолил жажду", "утолила жажду")),
        Need::Energy => ("критическая усталость", by_sex(sex, "отдохнул", "отдохнула")),
        Need::Cold => ("переохлаждение", by_sex(sex, "согрелся", "согрелась")),
        Need::Heat => ("перегрев", by_sex(sex, "остыл", "остыла")),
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
        DeathCause::Childbirth => "при родах",
    }
}

/// Stable machine name of a sex, as in the API.
pub fn sex_id(s: Sex) -> &'static str {
    match s {
        Sex::Female => "female",
        Sex::Male => "male",
    }
}

/// Who an agent is by sex and age: «женщина, 27 лет», «девочка, 4 года»,
/// «младенец, 3 месяца», «пожилая женщина, 52 года».
pub fn person(sex: Sex, age: u64, stages: &LifeStages) -> String {
    let years = age / TICKS_PER_YEAR;
    if years == 0 {
        let months = age / TICKS_PER_DAY * 12 / 365;
        if months == 0 {
            let d = age / TICKS_PER_DAY;
            if d == 0 {
                return by_sex(Some(sex), "новорождённый мальчик", "новорождённая девочка").to_string();
            }
            return format!("младенец, {d} {}", plural(d, "день", "дня", "дней"));
        }
        return format!("младенец, {months} {}", plural(months, "месяц", "месяца", "месяцев"));
    }
    let word = match (sex, years) {
        (Sex::Female, y) if y < u64::from(stages.adolescent) => "девочка",
        (Sex::Male, y) if y < u64::from(stages.adolescent) => "мальчик",
        (Sex::Female, y) if y < u64::from(stages.adult) => "девушка",
        (Sex::Male, y) if y < u64::from(stages.adult) => "юноша",
        (Sex::Female, y) if y < u64::from(stages.elder) => "женщина",
        (Sex::Male, y) if y < u64::from(stages.elder) => "мужчина",
        (Sex::Female, _) => "пожилая женщина",
        (Sex::Male, _) => "пожилой мужчина",
    };
    format!("{word}, {}", age_text(age))
}

/// «27 лет», «1 год» (only whole years).
fn age_text(age: u64) -> String {
    let years = age / TICKS_PER_YEAR;
    format!("{years} {}", plural(years, "год", "года", "лет"))
}

/// An age with months for the first year: «4 года», «3 месяца», «5 дней».
pub fn age_long(ticks: u64) -> String {
    let years = ticks / TICKS_PER_YEAR;
    let months = ticks / TICKS_PER_DAY * 12 / 365;
    match (years, months) {
        (0, 0) => days(ticks / TICKS_PER_DAY),
        (0, m) => format!("{m} {}", plural(m, "месяц", "месяца", "месяцев")),
        (y, _) => format!("{y} {}", plural(y, "год", "года", "лет")),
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
/// Label of a 5-year band of the population pyramid: «0–4» … «100+».
pub fn pyramid_band(band: usize) -> String {
    if band + 1 >= genesis_core::PYRAMID_BANDS {
        format!("{}+", band * 5)
    } else {
        format!("{}–{}", band * 5, band * 5 + 4)
    }
}

/// Label of an age band of deaths: «до 1», «1–4», «5–9» … «100+».
pub fn death_band(band: usize) -> String {
    match band {
        0 => "до 1".to_string(),
        1 => "1–4".to_string(),
        b if b + 1 >= genesis_core::DEATH_BANDS => format!("{}+", (b - 1) * 5),
        b => format!("{}–{}", (b - 1) * 5, (b - 1) * 5 + 4),
    }
}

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
pub fn transmission(catalog: &Catalog, via: Transmission, sex: Option<Sex>) -> (&'static str, String) {
    match via {
        Transmission::Contact => ("contact", "от другого агента".into()),
        Transmission::Water => ("water", "от стоячей воды".into()),
        Transmission::Food { species } => {
            let name = catalog.plant(species).map_or("растение", |p| p.name.as_str());
            ("food", format!("{}: {name}", by_sex(sex, "съел", "съела")))
        }
        Transmission::Wound => ("wound", "через рану".into()),
        Transmission::Environment => {
            ("environment", format!("не от другого агента — {}", by_sex(sex, "подхватил сам", "подхватила сама")))
        }
        Transmission::Operator => ("operator", "по команде оператора".into()),
    }
}

/// What happened, without the time. Disease and plant names come from
/// the world's catalog; verbs agree with the sex of the event's agent
/// (`sex`; masculine when unknown): «агент A3 уснула». Places are told
/// in metres and kilometres from `start`.
pub fn event_text(e: &Event, catalog: &Catalog, sex: Option<Sex>, start: Pos) -> String {
    let who = e.agent.map(|a| format!("агент {a}")).unwrap_or_default();
    let whose = e.agent.map(|a| format!("агента {a}")).unwrap_or_default();
    let v = |male: &'static str, female: &'static str| by_sex(sex, male, female);
    match &e.kind {
        EventKind::Spawned { x, y } => format!("{who} {} ({})", v("появился", "появилась"), place(*x, *y, start)),
        EventKind::ChunkDiscovered { cx, cy } => {
            // The middle of the chunk: a chunk is 4,8 km wide.
            let half = genesis_core::CHUNK / 2;
            let at = place(cx * genesis_core::CHUNK + half, cy * genesis_core::CHUNK + half, start);
            format!("{who} {} новые места: {at}", v("первым увидел", "первой увидела"))
        }
        EventKind::FellAsleep => format!("{who} {}", v("уснул", "уснула")),
        EventKind::WokeUp { slept_ticks } => {
            format!("{who} {}, {} {}", v("проснулся", "проснулась"), v("спал", "спала"), span(*slept_ticks))
        }
        EventKind::Collapsed => format!("{who} {}", v("обессилел и уснул на месте", "обессилела и уснула на месте")),
        EventKind::Ate { .. } => format!("{who} {}", v("поел", "поела")),
        EventKind::Drank => format!("{who} {}", v("попил", "попила")),
        EventKind::NeedCritical { need: n } => format!("{who}: {}", need(*n, sex).0),
        EventKind::NeedRelieved { need: n } => format!("{who} {}", need(*n, sex).1),
        EventKind::Died { cause, age_ticks } => {
            format!("{who} {} {} в возрасте {}", v("умер", "умерла"), died_of(*cause), age_of(*age_ticks))
        }
        EventKind::Infected { disease, via } => {
            let name = disease_name(catalog, *disease);
            let how = transmission(catalog, *via, sex).1;
            match catalog.disease(*disease).map(|d| d.kind) {
                Some(DiseaseKind::Poisoning) => format!("{who} {} ({how})", v("отравился", "отравилась")),
                Some(DiseaseKind::WoundInfection) if matches!(via, Transmission::Wound) => {
                    format!("в рану {whose} попала зараза")
                }
                Some(DiseaseKind::WoundInfection) => format!("в рану {whose} попала зараза ({how})"),
                _ => format!("{who} {}: {name} ({how})", v("заразился", "заразилась")),
            }
        }
        EventKind::FellIll { disease, severity } => format!(
            "{who} {}: {}, тяжесть {}",
            v("заболел", "заболела"),
            disease_name(catalog, *disease),
            permille(*severity)
        ),
        EventKind::Recovered { disease } => {
            format!("{who} {}: {}", v("выздоровел", "выздоровела"), disease_name(catalog, *disease))
        }
        EventKind::Injured { severity } => {
            format!("{who} {}, тяжесть {}", v("поранился", "поранилась"), permille(*severity))
        }
        EventKind::WoundHealed => format!("у {whose} зажила рана"),
        EventKind::BecameElder => format!("{who}: исполнилось 45 лет, начинается старость"),
        EventKind::Mated { partner } => format!("{who} и агент {partner} образовали пару"),
        EventKind::Conceived { father } => format!("у {whose} началась беременность (отец — агент {father})"),
        EventKind::PregnancyNoticed => format!("у {whose} заметна беременность"),
        EventKind::Born { mother, father, twin, sex } => {
            let child = e.agent.map(|a| a.to_string()).unwrap_or_default();
            let (born, who) = match sex {
                Sex::Female => ("родилась дочь", "она"),
                Sex::Male => ("родился сын", "он"),
            };
            let twin = if *twin { format!(" ({who} из двойни)") } else { String::new() };
            format!("у агента {mother} {born} — агент {child}{twin}; отец — агент {father}")
        }
        EventKind::Miscarried => format!("у {whose} прервалась беременность"),
        EventKind::Weaned => format!("{who} больше не кормится грудью"),
        EventKind::BecameAdult => format!("{who}: исполнилось 16 лет, теперь {}", v("взрослый", "взрослая")),
        EventKind::Picked { piece, stock } => {
            let from = stock
                .and_then(|s| catalog.stocks.get(usize::from(s)))
                .map(|s| format!(" (из запаса «{}»)", s.id))
                .unwrap_or_default();
            format!("{who} {} кусок {piece}{from}", v("подобрал", "подобрала"))
        }
        EventKind::Dropped { piece } => format!("{who} {} кусок {piece}", v("бросил", "бросила")),
        EventKind::CommandApplied { command_id, cells } => {
            if *cells > 0 {
                format!("команда №{command_id} выполнена, участков: {cells}")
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
        RejectReason::OutOfBounds => "место слишком далеко от старта".into(),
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

/// A log line: time, text and the cause reference; `sex` — of the
/// event's agent.
pub fn event(cal: &Calendar, catalog: &Catalog, e: &Event, sex: Option<Sex>, start: Pos) -> String {
    let cause = e.cause.map(|c| format!(" (причина: событие {c})")).unwrap_or_default();
    format!("[{}] {}{}", when(cal, e.tick), event_text(e, catalog, sex, start), cause)
}

/// Stable machine name of an event kind, as in the API.
pub fn event_kind(kind: &EventKind) -> &'static str {
    match kind {
        EventKind::Spawned { .. } => "spawned",
        EventKind::ChunkDiscovered { .. } => "chunk_discovered",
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
        EventKind::Mated { .. } => "mated",
        EventKind::Conceived { .. } => "conceived",
        EventKind::PregnancyNoticed => "pregnancy_noticed",
        EventKind::Born { .. } => "born",
        EventKind::Miscarried => "miscarried",
        EventKind::Weaned => "weaned",
        EventKind::BecameAdult => "became_adult",
        EventKind::Picked { .. } => "picked",
        EventKind::Dropped { .. } => "dropped",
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
        DeathCause::Childbirth => ("childbirth", "роды"),
    }
}

/// A form by sex: `by_sex(Some(Sex::Female), "носил", "носила")`; male when
/// unknown.
pub fn by_sex<'a>(sex: Option<Sex>, male: &'a str, female: &'a str) -> &'a str {
    if sex == Some(Sex::Female) { female } else { male }
}

/// A partner the agent prefers, and why: «A7 — рядом 120 часов,
/// образовывали пару 12 раз».
pub fn partner(p: &genesis_brain::PartnerPreference, sex: Option<Sex>) -> String {
    let mut why = Vec::new();
    let h = u64::from(p.familiar_hours);
    if h > 0 {
        why.push(format!("рядом {} {}", int(h), plural(h, "час", "часа", "часов")));
    }
    let n = u64::from(p.mated);
    if n > 0 {
        why.push(format!("образовывали пару {} {}", int(n), plural(n, "раз", "раза", "раз")));
    }
    if p.looked_ill {
        why.push(by_sex(sex, "недавно выглядел больным", "недавно выглядела больной").to_string());
    }
    if p.reared_together {
        why.push("росли рядом".to_string());
    }
    if why.is_empty() {
        why.push("мало знакомы".to_string());
    }
    format!("{} — {}", genesis_core::EntityId(p.agent.0), why.join(", "))
}

/// Machine name of a kin cue, as in the API.
pub fn kin_cue_id(c: genesis_brain::KinCue) -> &'static str {
    use genesis_brain::KinCue as K;
    match c {
        K::NursedMe => "nursed_me",
        K::CarriedMe => "carried_me",
        K::Nursed => "nursed",
        K::Carried => "carried",
        K::CarerInfant => "carer_infant",
        K::MateInfant => "mate_infant",
        K::RearedTogether => "reared_together",
    }
}

/// How the agent learned another is kin, in words: «A3 кормила её
/// грудью; A3 носила её на руках», «кормила грудью A14», «впервые видела
/// A14 младенцем у A3». `own` — the agent's sex.
pub fn kin(k: &genesis_brain::KinMemory, own: Option<Sex>, sex_of: &dyn Fn(u64) -> Option<Sex>) -> String {
    use genesis_brain::KinCue as K;
    let other = k.agent;
    let them = sex_of(other.0);
    let me = by_sex(own, "его", "её");
    let parts: Vec<String> = k
        .cues
        .iter()
        .map(|c| match c {
            K::NursedMe => format!("{other} кормила {me} грудью"),
            K::CarriedMe => format!("{other} {} {me} на руках", by_sex(them, "носил", "носила")),
            K::Nursed => format!("кормила грудью {other}"),
            K::Carried => format!("{} на руках {other}", by_sex(own, "носил", "носила")),
            K::CarerInfant | K::MateInfant => {
                let seen = by_sex(own, "впервые видел", "впервые видела");
                match k.with {
                    Some(w) if *c == K::MateInfant => {
                        let whom = by_sex(sex_of(w.0), "с которым", "с которой");
                        format!(
                            "{seen} {other} младенцем у {w}, {whom} {} пару",
                            by_sex(own, "образовывал", "образовывала")
                        )
                    }
                    Some(w) => {
                        let raised = by_sex(sex_of(w.0), "который растил", "которая растила");
                        format!("{seen} {other} младенцем у {w}, {} {me}", raised)
                    }
                    None => format!("{seen} {other} младенцем"),
                }
            }
            K::RearedTogether => format!("{} рядом с {other}", by_sex(own, "рос", "росла")),
        })
        .collect();
    parts.join("; ")
}

/// Machine name of a kind of care, as in the API.
pub fn care_id(c: genesis_brain::CareKind) -> &'static str {
    use genesis_brain::CareKind as C;
    match c {
        C::Carrying => "carrying",
        C::Nursing => "nursing",
        C::Feeding => "feeding",
        C::GoingTo => "going_to",
        C::Waiting => "waiting",
        C::PickingUp => "picking_up",
        C::PuttingDown => "putting_down",
        C::Following => "following",
    }
}

/// What the agent is doing for a child now: «несёт на руках A14».
pub fn care(c: genesis_brain::CareKind, child: genesis_core::EntityId) -> String {
    use genesis_brain::CareKind as C;
    match c {
        C::Carrying => format!("несёт на руках {child}"),
        C::Nursing => format!("кормит грудью {child}"),
        C::Feeding => format!("даёт еду {child}"),
        C::GoingTo => format!("идёт к {child}"),
        C::Waiting => format!("ждёт, пока {child} догонит"),
        C::PickingUp => format!("берёт на руки {child}"),
        C::PuttingDown => format!("опускает на землю {child}, чтобы поесть или попить"),
        C::Following => format!("держится рядом с {child}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Pos = Pos { x: 10, y: -20 };

    /// The texts below are told from [`START`].
    fn event_text(e: &Event, catalog: &Catalog, sex: Option<Sex>) -> String {
        super::event_text(e, catalog, sex, START)
    }

    #[test]
    fn places_are_told_in_metres_and_kilometres_from_the_start() {
        assert_eq!(distance(0), "0\u{a0}м");
        assert_eq!(distance(6), "450\u{a0}м");
        assert_eq!(distance(13), "975\u{a0}м");
        assert_eq!(distance(14), "1,1\u{a0}км");
        assert_eq!(distance(43), "3,2\u{a0}км");
        assert_eq!(distance(1333), "100\u{a0}км");
        assert_eq!(distance(2093), "157\u{a0}км");
        assert_eq!(distance(1 << 24), "1 258 291\u{a0}км");
        assert_eq!(place(10, -20, START), "у старта");
        assert_eq!(place(53, -35, START), "3,2\u{a0}км к востоку, 1,1\u{a0}км к северу от старта");
        assert_eq!(place(10, -14, START), "450\u{a0}м к югу от старта");
        assert_eq!(place(-4, -20, START), "1,1\u{a0}км к западу от старта");
        let e = |kind| Event {
            id: genesis_core::EventId(1),
            tick: 0,
            agent: Some(genesis_core::EntityId(3)),
            kind,
            cause: None,
        };
        let c = genesis_pack::base();
        assert_eq!(event_text(&e(EventKind::Spawned { x: 10, y: -20 }), &c, None), "агент A3 появился (у старта)");
        assert_eq!(
            event_text(&e(EventKind::Spawned { x: 16, y: -20 }), &c, Some(Sex::Female)),
            "агент A3 появилась (450\u{a0}м к востоку от старта)"
        );
        // A chunk is named by its middle.
        assert_eq!(
            event_text(&e(EventKind::ChunkDiscovered { cx: 1, cy: -1 }), &c, None),
            "агент A3 первым увидел новые места: 6,5\u{a0}км к востоку, 900\u{a0}м к северу от старта"
        );
        assert_eq!(
            event_text(&e(EventKind::CommandApplied { command_id: 4, cells: 9 }), &c, None),
            "команда №4 выполнена, участков: 9"
        );
        assert_eq!(reject_reason(RejectReason::OutOfBounds), "место слишком далеко от старта");
        for text in [place(999, 999, START), distance(77), reject_reason(RejectReason::OutOfBounds)] {
            assert!(!text.contains("клет") && !text.contains("шаг") && !text.contains("карт"), "{text}");
        }
    }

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
        assert_eq!(event_text(&e(RejectReason::NotLand), &c, None), "команда №3 отклонена: на этом месте вода");
        assert_eq!(
            event_text(&e(RejectReason::TooMany), &c, None),
            "команда №3 отклонена: агентов уже слишком много (не больше 1000)"
        );
        assert_eq!(
            event_text(&e(RejectReason::NoSuchAgent), &c, None),
            "команда №3 отклонена: такого живого агента нет"
        );
        assert_eq!(
            event_text(&e(RejectReason::Immune), &c, None),
            "команда №3 отклонена: у агента иммунитет к этой болезни"
        );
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
        assert_eq!(event_text(&e(cold), &c, None), "агент A3 заразился: простуда (от другого агента)");
        let food = EventKind::Infected { disease: d("poisoning"), via: Transmission::Food { species: berries } };
        assert_eq!(event_text(&e(food), &c, None), "агент A3 отравился (съел: ядовитые ягоды)");
        let wound = EventKind::Infected { disease: d("wound_infection"), via: Transmission::Wound };
        assert_eq!(event_text(&e(wound), &c, None), "в рану агента A3 попала зараза");
        let ordered = EventKind::Infected { disease: d("wound_infection"), via: Transmission::Operator };
        assert_eq!(event_text(&e(ordered), &c, None), "в рану агента A3 попала зараза (по команде оператора)");
        let first = EventKind::Infected { disease: d("cold"), via: Transmission::Environment };
        assert_eq!(
            event_text(&e(first), &c, None),
            "агент A3 заразился: простуда (не от другого агента — подхватил сам)"
        );
        let ill = EventKind::FellIll { disease: d("fever"), severity: 456 };
        assert_eq!(event_text(&e(ill), &c, None), "агент A3 заболел: лихорадка, тяжесть 46\u{a0}%");
        assert_eq!(
            event_text(&e(EventKind::Recovered { disease: d("cold") }), &c, None),
            "агент A3 выздоровел: простуда"
        );
        assert_eq!(event_text(&e(EventKind::WoundHealed), &c, None), "у агента A3 зажила рана");
        let died = EventKind::Died { cause: DeathCause::OldAge, age_ticks: 72 * TICKS_PER_YEAR + 5 };
        assert_eq!(event_text(&e(died), &c, None), "агент A3 умер от старости в возрасте 72 лет");
        assert_eq!(age(21 * TICKS_PER_YEAR), "21 год");
        assert_eq!(age(23 * TICKS_PER_YEAR), "23 года");
        assert_eq!(age(TICKS_PER_DAY * 5), "5 дней");
        assert_eq!(age_of(21 * TICKS_PER_YEAR), "21 года");
        assert_eq!(age_of(11 * TICKS_PER_YEAR), "11 лет");
        assert_eq!(age_of(TICKS_PER_DAY), "1 дня");
        assert_eq!(life_stage(LifeStage::Elder).1, "пожилой");
    }

    #[test]
    fn life_cycle_events_read_well() {
        assert_eq!((pyramid_band(0), pyramid_band(1), pyramid_band(20)), ("0–4".into(), "5–9".into(), "100+".into()));
        assert_eq!((death_band(0), death_band(1), death_band(2)), ("до 1".into(), "1–4".into(), "5–9".into()));
        assert_eq!(death_band(genesis_core::DEATH_BANDS - 1), "100+");
        let c = genesis_pack::base();
        let e = |agent: u64, kind| Event {
            id: genesis_core::EventId(7),
            tick: 0,
            agent: Some(genesis_core::EntityId(agent)),
            kind,
            cause: None,
        };
        let (a3, a7) = (genesis_core::EntityId(3), genesis_core::EntityId(7));
        assert_eq!(
            event_text(&e(3, EventKind::Mated { partner: a7 }), &c, None),
            "агент A3 и агент A7 образовали пару"
        );
        let born = EventKind::Born { mother: a3, father: a7, twin: false, sex: Sex::Female };
        assert_eq!(event_text(&e(14, born), &c, None), "у агента A3 родилась дочь — агент A14; отец — агент A7");
        let twin = EventKind::Born { mother: a3, father: a7, twin: true, sex: Sex::Male };
        assert_eq!(
            event_text(&e(15, twin), &c, None),
            "у агента A3 родился сын — агент A15 (он из двойни); отец — агент A7"
        );
        assert_eq!(event_text(&e(3, EventKind::PregnancyNoticed), &c, None), "у агента A3 заметна беременность");
        let died = EventKind::Died { cause: DeathCause::Childbirth, age_ticks: 24 * TICKS_PER_YEAR };
        assert_eq!(event_text(&e(3, died), &c, Some(Sex::Female)), "агент A3 умерла при родах в возрасте 24 лет");
        let f = Some(Sex::Female);
        assert_eq!(event_text(&e(3, EventKind::FellAsleep), &c, f), "агент A3 уснула");
        assert_eq!(
            event_text(&e(3, EventKind::WokeUp { slept_ticks: 61 }), &c, f),
            "агент A3 проснулась, спала 1 ч 1 мин"
        );
        let relieved = EventKind::NeedRelieved { need: Need::Cold };
        assert_eq!(event_text(&e(3, relieved), &c, f), "агент A3 согрелась");
        assert_eq!(event_text(&e(3, EventKind::BecameAdult), &c, f), "агент A3: исполнилось 16 лет, теперь взрослая");
        assert_eq!(
            event_text(&e(3, EventKind::BecameAdult), &c, None),
            "агент A3: исполнилось 16 лет, теперь взрослый"
        );
        let st = LifeStages::default();
        assert_eq!(person(Sex::Female, 27 * TICKS_PER_YEAR + 9, &st), "женщина, 27 лет");
        assert_eq!(person(Sex::Female, 4 * TICKS_PER_YEAR, &st), "девочка, 4 года");
        assert_eq!(person(Sex::Male, 21 * TICKS_PER_YEAR, &st), "мужчина, 21 год");
        assert_eq!(person(Sex::Male, 14 * TICKS_PER_YEAR, &st), "юноша, 14 лет");
        assert_eq!(person(Sex::Male, 92 * TICKS_PER_DAY, &st), "младенец, 3 месяца");
        assert_eq!(person(Sex::Female, 5 * TICKS_PER_DAY, &st), "младенец, 5 дней");
        assert_eq!(person(Sex::Female, 600, &st), "новорождённая девочка");
        assert_eq!(person(Sex::Female, 52 * TICKS_PER_YEAR, &st), "пожилая женщина, 52 года");
        assert_eq!(person(Sex::Male, 45 * TICKS_PER_YEAR, &st), "пожилой мужчина, 45 лет");
    }
}
