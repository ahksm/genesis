//! Russian text for people: times, numbers, events. Shared by the
//! command line and the browser view.

use genesis_core::{
    CORE_NORMAL, Calendar, Catalog, DeathCause, DiseaseKind, Event, EventKind, Growth, LifeStage, LifeStages,
    MAX_AGENTS, Need, Physiology, Pos, RejectReason, Season, Sex, SimTime, TICKS_PER_DAY, TICKS_PER_HOUR,
    TICKS_PER_YEAR, Tick, Transmission, WeatherKind,
};

/// Month names in the genitive case, as in a date: «12 апреля».
pub const MONTHS: [&str; 12] = [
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

/// Month names as titles: «Апрель».
pub const MONTH_NAMES: [&str; 12] = [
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

/// «12 апреля, 1-й год».
pub fn day(t: &SimTime) -> String {
    format!("{} {}, year {}", t.day, MONTHS[usize::from(t.month - 1)], t.year)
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
        Season::Spring => "spring",
        Season::Summer => "summer",
        Season::Autumn => "autumn",
        Season::Winter => "winter",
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
        WeatherKind::Clear => "clear",
        WeatherKind::Cloudy => "cloudy",
        WeatherKind::Rain => "rain",
        WeatherKind::Storm => "thunderstorm",
        WeatherKind::Snow => "snow",
        WeatherKind::Fog => "fog",
        WeatherKind::Heat => "heat",
    }
}

/// Tenths of a degree → «+12,5 °C», «−3,0 °C» (a no-break space before
/// the unit, so that it never wraps alone onto the next line).
pub fn temp(deci: i32) -> String {
    let sign = if deci < 0 { "−" } else { "+" };
    let a = deci.unsigned_abs();
    format!("{sign}{}.{}\u{a0}°C", a / 10, a % 10)
}

/// How warm an agent feels: machine name and Russian word. Freezing: the
/// core is below 36.5 °C or the felt temperature 10 °C below the comfort
/// band; overheating: the core is above 37.5 °C. The heat of a fever
/// (`fever`, milli-°C above normal) does not count: it is shown as «жар».
pub fn feels(core_milli: i32, felt: i16, fever: i32, phys: &Physiology) -> (&'static str, &'static str) {
    let core_milli = core_milli - fever.clamp(0, (core_milli - CORE_NORMAL).max(0));
    if core_milli < 36_500 || felt < phys.comfort_low - 100 {
        ("freezing", "freezing")
    } else if core_milli > 37_500 {
        ("overheating", "overheating")
    } else if felt < phys.comfort_low {
        ("cool", "cool")
    } else if felt > phys.comfort_high {
        ("hot", "hot")
    } else {
        ("comfortable", "comfortable")
    }
}

/// What an action of the frame means, in words.
pub fn action_text(action: &str) -> &'static str {
    match action {
        "move" => "walks",
        "eat" => "eats",
        "drink" => "drinks",
        "sleep" => "sleeps",
        "rest" => "rests",
        "mate" => "mates",
        "nurse" => "breastfeeds",
        "feed" => "feeds a child",
        "carry" => "picks up a child",
        "put_down" => "puts a child down",
        _ => "stands still",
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
        (0, 0) => format!("{m} min"),
        (0, _) => format!("{h} h {m} min"),
        _ => format!("{d} d {h} h"),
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

/// English plural: `plural(n, "tick", "ticks", "ticks")` (the middle form
/// is kept for callers written for three forms).
pub fn plural<'a>(n: u64, one: &'a str, _few: &'a str, many: &'a str) -> &'a str {
    if n == 1 { one } else { many }
}

/// «450 м», «3,2 км», «157 км»: how far `patches` patches are (75 m each).
pub fn distance(patches: u64) -> String {
    let m = patches * u64::from(crate::map::CELL_M);
    if m < 1000 {
        return format!("{m}\u{a0}m");
    }
    // Tenths of a kilometre below 100 km, whole kilometres from there.
    let tenths = (m + 50) / 100;
    if tenths < 1000 {
        format!("{}.{}\u{a0}km", tenths / 10, tenths % 10)
    } else {
        format!("{}\u{a0}km", int((m + 500) / 1000))
    }
}

/// Where a patch is, from the start of the world: «3,2 км к востоку,
/// 1,1 км к северу от старта»; «у старта» for the start itself. The y
/// axis grows to the south.
pub fn place(x: i32, y: i32, start: Pos) -> String {
    let (dx, dy) = (i64::from(x) - i64::from(start.x), i64::from(y) - i64::from(start.y));
    let mut parts = Vec::new();
    if dx != 0 {
        parts.push(format!("{} {}", distance(dx.unsigned_abs()), if dx > 0 { "east" } else { "west" }));
    }
    if dy != 0 {
        parts.push(format!("{} {}", distance(dy.unsigned_abs()), if dy > 0 { "south" } else { "north" }));
    }
    if parts.is_empty() { "at the start".into() } else { format!("{} of the start", parts.join(", ")) }
}

/// "1 tick", "3 такта", "25 тактов".
pub fn ticks(n: u64) -> String {
    format!("{} {}", int(n), plural(n, "tick", "ticks", "ticks"))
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
        Need::Hunger => ("critical hunger", by_sex(sex, "relieved hunger", "relieved hunger")),
        Need::Thirst => ("critical thirst", by_sex(sex, "relieved thirst", "relieved thirst")),
        Need::Energy => ("critical fatigue", by_sex(sex, "rested", "rested")),
        Need::Cold => ("hypothermia", by_sex(sex, "warmed up", "warmed up")),
        Need::Heat => ("overheating", by_sex(sex, "cooled down", "cooled down")),
    }
}

/// Short name of a need: «голод», «холод».
pub fn need_name(n: Need) -> &'static str {
    match n {
        Need::Hunger => "hunger",
        Need::Thirst => "thirst",
        Need::Energy => "fatigue",
        Need::Cold => "cold",
        Need::Heat => "heat",
    }
}

/// «27 лет», «1 год», «3 года»; younger than a year: «5 дней».
pub fn age(ticks: u64) -> String {
    let years = ticks / TICKS_PER_YEAR;
    if years > 0 {
        return format!("{years} {}", plural(years, "year", "years", "years"));
    }
    let days = ticks / TICKS_PER_DAY;
    format!("{days} {}", plural(days, "day", "days", "days"))
}

/// Age after «в возрасте»: «72 лет», «21 года», «5 дней».
pub fn age_of(ticks: u64) -> String {
    let years = ticks / TICKS_PER_YEAR;
    if years > 0 {
        let word = if years == 1 { "year" } else { "years" };
        return format!("{years} {word}");
    }
    let days = ticks / TICKS_PER_DAY;
    let word = if days == 1 { "day" } else { "days" };
    format!("{days} {word}")
}

/// «от голода», «от болезни»: what an agent died of.
pub fn died_of(cause: DeathCause) -> &'static str {
    match cause {
        DeathCause::Starvation => "of hunger",
        DeathCause::Dehydration => "of thirst",
        DeathCause::Exhaustion => "of exhaustion",
        DeathCause::Hypothermia => "of hypothermia",
        DeathCause::Heatstroke => "of heat stroke",
        DeathCause::Illness => "of disease",
        DeathCause::OldAge => "of old age",
        DeathCause::Injury => "of a wound",
        DeathCause::Childbirth => "in childbirth",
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
                return by_sex(Some(sex), "newborn boy", "newborn girl").to_string();
            }
            return format!("infant, {d} {}", plural(d, "day", "days", "days"));
        }
        return format!("infant, {months} {}", plural(months, "month", "months", "months"));
    }
    let word = match (sex, years) {
        (Sex::Female, y) if y < u64::from(stages.adolescent) => "girl",
        (Sex::Male, y) if y < u64::from(stages.adolescent) => "boy",
        (Sex::Female, y) if y < u64::from(stages.adult) => "adolescent girl",
        (Sex::Male, y) if y < u64::from(stages.adult) => "adolescent boy",
        (Sex::Female, y) if y < u64::from(stages.elder) => "woman",
        (Sex::Male, y) if y < u64::from(stages.elder) => "man",
        (Sex::Female, _) => "elderly woman",
        (Sex::Male, _) => "elderly man",
    };
    format!("{word}, {}", age_text(age))
}

/// «27 лет», «1 год» (only whole years).
fn age_text(age: u64) -> String {
    let years = age / TICKS_PER_YEAR;
    format!("{years} {}", plural(years, "year", "years", "years"))
}

/// An age with months for the first year: «4 года», «3 месяца», «5 дней».
pub fn age_long(ticks: u64) -> String {
    let years = ticks / TICKS_PER_YEAR;
    let months = ticks / TICKS_PER_DAY * 12 / 365;
    match (years, months) {
        (0, 0) => days(ticks / TICKS_PER_DAY),
        (0, m) => format!("{m} {}", plural(m, "month", "months", "months")),
        (y, _) => format!("{y} {}", plural(y, "year", "years", "years")),
    }
}

/// «5 дней», «1 день», «22 дня».
pub fn days(n: u64) -> String {
    format!("{n} {}", plural(n, "day", "days", "days"))
}

/// «3 агента», «1 агент», «5 агентов».
pub fn agents(n: u64) -> String {
    format!("{n} {}", plural(n, "agent", "agents", "agents"))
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
        return format!("{} to {}", day(&a), day(&b));
    }
    if a.month == b.month {
        return format!("{}–{} {}, year {}", a.day, b.day, month(&b), b.year);
    }
    format!("{} {} to {} {}, year {}", a.day, month(&a), b.day, month(&b), b.year)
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
        0 => "under 1".to_string(),
        1 => "1–4".to_string(),
        b if b + 1 >= genesis_core::DEATH_BANDS => format!("{}+", (b - 1) * 5),
        b => format!("{}–{}", (b - 1) * 5, (b - 1) * 5 + 4),
    }
}

pub fn life_stage(s: LifeStage) -> (&'static str, &'static str) {
    match s {
        LifeStage::Infant => ("infant", "infant"),
        LifeStage::Child => ("child", "child"),
        LifeStage::Adolescent => ("adolescent", "adolescent"),
        LifeStage::Adult => ("adult", "adult"),
        LifeStage::Elder => ("elder", "elder"),
    }
}

/// Name of a disease of the catalog.
pub fn disease_name(catalog: &Catalog, disease: u16) -> &str {
    catalog.disease(disease).map_or("disease", |d| en(&d.name))
}

/// How a disease was caught: machine name and Russian words.
pub fn transmission(catalog: &Catalog, via: Transmission, _sex: Option<Sex>) -> (&'static str, String) {
    match via {
        Transmission::Contact => ("contact", "from another agent".into()),
        Transmission::Water => ("water", "from stagnant water".into()),
        Transmission::Food { species } => {
            let name = catalog.plant(species).map_or("plant", |p| en(&p.name));
            ("food", format!("ate {name}"))
        }
        Transmission::Wound => ("wound", "through a wound".into()),
        Transmission::Environment => {
            ("environment", "not from another agent: caught from the surroundings".to_string())
        }
        Transmission::Operator => ("operator", "by operator command".into()),
    }
}

/// What happened, without the time. Disease and plant names come from
/// the world's catalog; verbs agree with the sex of the event's agent
/// (`sex`; masculine when unknown): «агент A3 уснула». Places are told
/// in metres and kilometres from `start`.
pub fn event_text(e: &Event, catalog: &Catalog, sex: Option<Sex>, start: Pos) -> String {
    let who = e.agent.map(|a| format!("{a}")).unwrap_or_default();
    let whose = e.agent.map(|a| format!("{a}")).unwrap_or_default();
    let v = |male: &'static str, female: &'static str| by_sex(sex, male, female);
    match &e.kind {
        EventKind::Spawned { x, y } => format!("{who} {} ({})", v("appeared", "appeared"), place(*x, *y, start)),
        EventKind::ChunkDiscovered { cx, cy } => {
            // The middle of the chunk: a chunk is 4,8 km wide.
            let half = genesis_core::CHUNK / 2;
            let at = place(cx * genesis_core::CHUNK + half, cy * genesis_core::CHUNK + half, start);
            format!("{who} {} new ground: {at}", v("was the first to see", "was the first to see"))
        }
        EventKind::FellAsleep => format!("{who} {}", v("fell asleep", "fell asleep")),
        EventKind::WokeUp { slept_ticks } => {
            format!("{who} {} after {} {}", v("woke up", "woke up"), v("sleeping", "sleeping"), span(*slept_ticks))
        }
        EventKind::Collapsed => format!(
            "{who} {}",
            v(
                "collapsed from exhaustion and fell asleep on the spot",
                "collapsed from exhaustion and fell asleep on the spot"
            )
        ),
        EventKind::Ate { .. } => format!("{who} {}", v("ate", "ate")),
        EventKind::Drank => format!("{who} {}", v("drank", "drank")),
        EventKind::NeedCritical { need: n } => format!("{who}: {}", need(*n, sex).0),
        EventKind::NeedRelieved { need: n } => format!("{who} {}", need(*n, sex).1),
        EventKind::Died { cause, age_ticks } => {
            format!("{who} {} {} at the age of {}", v("died", "died"), died_of(*cause), age_of(*age_ticks))
        }
        EventKind::Infected { disease, via } => {
            let name = disease_name(catalog, *disease);
            let how = transmission(catalog, *via, sex).1;
            match catalog.disease(*disease).map(|d| d.kind) {
                Some(DiseaseKind::Poisoning) => format!("{who} {} ({how})", v("was poisoned", "was poisoned")),
                Some(DiseaseKind::WoundInfection) if matches!(via, Transmission::Wound) => {
                    format!("the wound of {whose} became infected")
                }
                Some(DiseaseKind::WoundInfection) => format!("the wound of {whose} became infected ({how})"),
                _ => format!("{who} {}: {name} ({how})", v("was infected", "was infected")),
            }
        }
        EventKind::FellIll { disease, severity } => format!(
            "{who} {}: {}, severity {}",
            v("fell ill", "fell ill"),
            disease_name(catalog, *disease),
            permille(*severity)
        ),
        EventKind::Recovered { disease } => {
            format!("{who} {}: {}", v("recovered", "recovered"), disease_name(catalog, *disease))
        }
        EventKind::Injured { severity } => {
            format!("{who} {}, severity {}", v("was injured", "was injured"), permille(*severity))
        }
        EventKind::WoundHealed => format!("the wound of {whose} healed"),
        EventKind::BecameElder => format!("{who} turned 45: old age begins"),
        EventKind::Mated { partner } => format!("{who} and {partner} mated"),
        EventKind::Conceived { father } => format!("{whose} conceived (father {father})"),
        EventKind::PregnancyNoticed => format!("the pregnancy of {whose} became visible"),
        EventKind::Born { mother, father, twin, sex } => {
            let child = e.agent.map(|a| a.to_string()).unwrap_or_default();
            let (born, who) = match sex {
                Sex::Female => ("gave birth to a daughter", "she"),
                Sex::Male => ("gave birth to a son", "he"),
            };
            let twin = if *twin { format!(" ({who} is a twin)") } else { String::new() };
            format!("{mother} {born}, {child}{twin}; father {father}")
        }
        EventKind::Miscarried => format!("{whose} lost the pregnancy"),
        EventKind::Weaned => format!("{who} was weaned"),
        EventKind::BecameAdult => format!("{who} turned 16: now {}", v("an adult", "an adult")),
        EventKind::Picked { piece, stock } => {
            let from = stock
                .and_then(|s| catalog.stocks.get(usize::from(s)))
                .map(|s| format!(" (from the stock «{}»)", s.id))
                .unwrap_or_default();
            format!("{who} picked up piece {piece}{from}")
        }
        EventKind::Dropped { piece } => format!("{who} dropped piece {piece}"),
        EventKind::Struck { hammer, target, flake } => match flake {
            Some(f) => format!("{who} struck piece {target} with piece {hammer}: piece {f} came off"),
            None => format!("{who} struck piece {target} with piece {hammer}"),
        },
        EventKind::CutThrough { tool, target, part } => {
            format!("{who} cut through piece {target} with piece {tool}: piece {part} fell off")
        }
        EventKind::Placed { piece, stayed: true } => format!("{who} placed piece {piece} on the site"),
        EventKind::Placed { piece, stayed: false } => format!("{who} placed piece {piece}; it fell to the ground"),
        EventKind::Fell { piece } => format!("piece {piece} fell: what held it up was taken away"),
        EventKind::Broke { piece, part } => {
            format!("{who} broke piece {piece} over the knee: the other half is piece {part}")
        }
        EventKind::CommandApplied { command_id, cells } => {
            if *cells > 0 {
                format!("command #{command_id} applied, cells: {cells}")
            } else {
                format!("command #{command_id} applied")
            }
        }
        EventKind::CommandRejected { command_id, reason } => {
            format!("command #{command_id} rejected: {}", reject_reason(*reason))
        }
    }
}

/// Why the world did not apply a command.
pub fn reject_reason(reason: RejectReason) -> String {
    match reason {
        RejectReason::OutOfBounds => "the place is too far from the start".into(),
        RejectReason::OutOfRange => "a value is out of range".into(),
        RejectReason::NotLand => "there is water at this place".into(),
        RejectReason::TooMany => format!("too many agents already (at most {MAX_AGENTS})"),
        RejectReason::NoSuchAgent => "no such living agent".into(),
        RejectReason::Immune => "the agent is immune to this disease".into(),
        RejectReason::AlreadyIll => "the agent already has this disease".into(),
        RejectReason::NoSuchDisease => "no such disease".into(),
        RejectReason::NotIll => "the agent is healthy: nothing to cure".into(),
        RejectReason::NoInjury => "the agent has no wound to become infected".into(),
    }
}

/// A log line: time, text and the cause reference; `sex` — of the
/// event's agent.
pub fn event(cal: &Calendar, catalog: &Catalog, e: &Event, sex: Option<Sex>, start: Pos) -> String {
    let cause = e.cause.map(|c| format!(" (cause: event {c})")).unwrap_or_default();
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
        EventKind::Struck { .. } => "struck",
        EventKind::CutThrough { .. } => "cut_through",
        EventKind::Broke { .. } => "broke",
        EventKind::Placed { .. } => "placed",
        EventKind::Fell { .. } => "fell",
    }
}

pub fn death_cause(cause: DeathCause) -> (&'static str, &'static str) {
    match cause {
        DeathCause::Starvation => ("starvation", "starvation"),
        DeathCause::Dehydration => ("dehydration", "dehydration"),
        DeathCause::Exhaustion => ("exhaustion", "exhaustion"),
        DeathCause::Hypothermia => ("hypothermia", "hypothermia"),
        DeathCause::Heatstroke => ("heatstroke", "heat stroke"),
        DeathCause::Illness => ("illness", "disease"),
        DeathCause::OldAge => ("old_age", "old age"),
        DeathCause::Injury => ("injury", "wound"),
        DeathCause::Childbirth => ("childbirth", "childbirth"),
    }
}

/// A form by sex: `by_sex(Some(Sex::Female), "носил", "носила")`; male when
/// unknown.
pub fn by_sex<'a>(sex: Option<Sex>, male: &'a str, female: &'a str) -> &'a str {
    if sex == Some(Sex::Female) { female } else { male }
}

/// A partner the agent prefers, and why: «A7 — рядом 120 часов,
/// образовывали пару 12 раз».
pub fn partner(p: &genesis_brain::PartnerPreference, _sex: Option<Sex>) -> String {
    let mut why = Vec::new();
    let h = u64::from(p.familiar_hours);
    if h > 0 {
        why.push(format!("near for {} {}", int(h), plural(h, "hour", "hours", "hours")));
    }
    let n = u64::from(p.mated);
    if n > 0 {
        why.push(format!("mated {} {}", int(n), plural(n, "time", "times", "times")));
    }
    if p.looked_ill {
        why.push("looked ill lately".to_string());
    }
    if p.reared_together {
        why.push("grew up together".to_string());
    }
    if why.is_empty() {
        why.push("barely acquainted".to_string());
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
    let me = by_sex(own, "him", "her");
    let parts: Vec<String> = k
        .cues
        .iter()
        .map(|c| match c {
            K::NursedMe => format!("{other} breastfed {me}"),
            K::CarriedMe => format!("{other} {} {me}", by_sex(them, "carried", "carried")),
            K::Nursed => format!("breastfed {other}"),
            K::Carried => format!("{} {other}", by_sex(own, "carried", "carried")),
            K::CarerInfant | K::MateInfant => {
                let seen = by_sex(own, "first saw", "first saw");
                match k.with {
                    Some(w) if *c == K::MateInfant => {
                        let whom = by_sex(sex_of(w.0), "with whom", "with whom");
                        format!(
                            "{seen} {other} as an infant with {w}, {whom} {}",
                            by_sex(own, "it had mated", "it had mated")
                        )
                    }
                    Some(w) => {
                        let raised = by_sex(sex_of(w.0), "who raised", "who raised");
                        format!("{seen} {other} as an infant with {w}, {} {me}", raised)
                    }
                    None => format!("{seen} {other} as an infant"),
                }
            }
            K::RearedTogether => format!("{} with {other}", by_sex(own, "grew up", "grew up")),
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
        C::Carrying => format!("carries {child}"),
        C::Nursing => format!("breastfeeds {child}"),
        C::Feeding => format!("gives food to {child}"),
        C::GoingTo => format!("walks to {child}"),
        C::Waiting => format!("waits for {child} to catch up"),
        C::PickingUp => format!("picks up {child}"),
        C::PuttingDown => format!("puts {child} down to eat or drink"),
        C::Following => format!("stays near {child}"),
    }
}

/// English names of the base pack's entries. Worlds keep the catalog they
/// were created with (its digest is part of every state hash), so the names
/// stay in the pack as they are and the page gets them in English here; a
/// name this table does not know is shown as the pack has it.
pub fn en(name: &str) -> &str {
    match name {
        "ягодный куст" => "berry bush",
        "дикая яблоня или груша" => "wild apple or pear",
        "орешник" => "hazel",
        "съедобные корни" => "edible roots",
        "съедобная зелень" => "edible greens",
        "деревья" => "trees",
        "ядовитые ягоды" => "poisonous berries",
        "съедобные грибы" => "edible mushrooms",
        "ядовитые грибы" => "poisonous mushrooms",
        "трава со злаками" => "grass with wild grains",
        "простуда" => "common cold",
        "лихорадка" => "fever",
        "кишечная инфекция" => "intestinal infection",
        "отравление" => "poisoning",
        "воспаление раны" => "wound infection",
        "люди" => "humans",
        "обмен веществ" => "metabolism",
        "размер тела" => "body size",
        "острота зрения" => "visual acuity",
        "иммунитет" => "immunity",
        "стойкость к холоду" => "cold tolerance",
        "плодовитость" => "fertility",
        "долголетие" => "longevity",
        "любопытство" => "curiosity",
        "общительность" => "sociability",
        "пугливость" => "fearfulness",
        "тёплый, сухое лето" => "warm, dry summer",
        "умеренный" => "temperate",
        "суровый" => "harsh",
        "Базовый набор Genesis" => "Genesis base pack",
        other => other,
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
        assert_eq!(distance(0), "0\u{a0}m");
        assert_eq!(distance(6), "450\u{a0}m");
        assert_eq!(distance(13), "975\u{a0}m");
        assert_eq!(distance(14), "1.1\u{a0}km");
        assert_eq!(distance(43), "3.2\u{a0}km");
        assert_eq!(distance(1333), "100\u{a0}km");
        assert_eq!(distance(2093), "157\u{a0}km");
        assert_eq!(distance(1 << 24), "1 258 291\u{a0}km");
        assert_eq!(place(10, -20, START), "at the start");
        assert_eq!(place(53, -35, START), "3.2\u{a0}km east, 1.1\u{a0}km north of the start");
        assert_eq!(place(10, -14, START), "450\u{a0}m south of the start");
        assert_eq!(place(-4, -20, START), "1.1\u{a0}km west of the start");
        let e = |kind| Event {
            id: genesis_core::EventId(1),
            tick: 0,
            agent: Some(genesis_core::EntityId(3)),
            kind,
            cause: None,
        };
        let c = genesis_pack::base();
        assert_eq!(event_text(&e(EventKind::Spawned { x: 10, y: -20 }), &c, None), "A3 appeared (at the start)");
        assert_eq!(
            event_text(&e(EventKind::Spawned { x: 16, y: -20 }), &c, Some(Sex::Female)),
            "A3 appeared (450\u{a0}m east of the start)"
        );
        // A chunk is named by its middle.
        assert_eq!(
            event_text(&e(EventKind::ChunkDiscovered { cx: 1, cy: -1 }), &c, None),
            "A3 was the first to see new ground: 6.5\u{a0}km east, 900\u{a0}m north of the start"
        );
        assert_eq!(
            event_text(&e(EventKind::CommandApplied { command_id: 4, cells: 9 }), &c, None),
            "command #4 applied, cells: 9"
        );
        assert_eq!(reject_reason(RejectReason::OutOfBounds), "the place is too far from the start");
        for text in [place(999, 999, START), distance(77), reject_reason(RejectReason::OutOfBounds)] {
            assert!(!text.contains("клет") && !text.contains("шаг") && !text.contains("карт"), "{text}");
        }
    }

    #[test]
    fn numbers_and_times() {
        assert_eq!(int(1234567), "1 234 567");
        assert_eq!(int(12), "12");
        assert_eq!(ticks(1), "1 tick");
        assert_eq!(ticks(274), "274 ticks");
        assert_eq!(ticks(12), "12 ticks");
        assert_eq!(ticks(1440), "1 440 ticks");
        let cal = Calendar::new(genesis_core::CalendarStart::default());
        assert_eq!(when(&cal, 0), "1 April, year 1, 06:00");
        assert_eq!(when(&cal, 11 * TICKS_PER_DAY), "12 April, year 1, 06:00");
        assert_eq!(when(&cal, 275 * TICKS_PER_DAY - 7 * TICKS_PER_HOUR + 5), "31 December, year 1, 23:05");
        assert_eq!(when(&cal, 275 * TICKS_PER_DAY), "1 January, year 2, 06:00");
        assert_eq!(calendar_day(90), "1 April, year 1");
        assert_eq!(temp(125), "+12.5\u{a0}°C");
        assert_eq!(temp(-30), "−3.0\u{a0}°C");
        assert_eq!(temp(-5), "−0.5\u{a0}°C");
        assert_eq!(span(61), "1 h 1 min");
        assert_eq!(span(TICKS_PER_DAY * 2 + 120), "2 d 2 h");
        assert_eq!(need_percent(973_000), "97\u{a0}%");
    }

    #[test]
    fn how_warm_it_feels() {
        let p = Physiology::default();
        assert_eq!(feels(37_000, 200, 0, &p).1, "comfortable");
        assert_eq!(feels(37_000, 120, 0, &p).1, "cool");
        assert_eq!(feels(37_000, 40, 0, &p).1, "freezing");
        assert_eq!(feels(36_000, 200, 0, &p).1, "freezing");
        assert_eq!(feels(37_000, 300, 0, &p).1, "hot");
        assert_eq!(feels(38_100, 350, 0, &p).1, "overheating");
        assert_eq!(feels(37_000, 50, 0, &p).0, "cool");
        // A fever's own heat is not overheating, and a fever only starting
        // to raise the core is not freezing.
        assert_eq!(feels(37_600, 103, 600, &p).1, "cool");
        assert_eq!(feels(37_100, 200, 600, &p).1, "comfortable");
        assert_eq!(feels(38_400, 350, 600, &p).1, "overheating");
        assert_eq!(feels(36_000, 200, 600, &p).1, "freezing");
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
        assert_eq!(
            event_text(&e(RejectReason::NotLand), &c, None),
            "command #3 rejected: there is water at this place"
        );
        assert_eq!(
            event_text(&e(RejectReason::TooMany), &c, None),
            "command #3 rejected: too many agents already (at most 1000)"
        );
        assert_eq!(event_text(&e(RejectReason::NoSuchAgent), &c, None), "command #3 rejected: no such living agent");
        assert_eq!(
            event_text(&e(RejectReason::Immune), &c, None),
            "command #3 rejected: the agent is immune to this disease"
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
        assert_eq!(event_text(&e(cold), &c, None), "A3 was infected: common cold (from another agent)");
        let food = EventKind::Infected { disease: d("poisoning"), via: Transmission::Food { species: berries } };
        assert_eq!(event_text(&e(food), &c, None), "A3 was poisoned (ate poisonous berries)");
        let wound = EventKind::Infected { disease: d("wound_infection"), via: Transmission::Wound };
        assert_eq!(event_text(&e(wound), &c, None), "the wound of A3 became infected");
        let ordered = EventKind::Infected { disease: d("wound_infection"), via: Transmission::Operator };
        assert_eq!(event_text(&e(ordered), &c, None), "the wound of A3 became infected (by operator command)");
        let first = EventKind::Infected { disease: d("cold"), via: Transmission::Environment };
        assert_eq!(
            event_text(&e(first), &c, None),
            "A3 was infected: common cold (not from another agent: caught from the surroundings)"
        );
        let ill = EventKind::FellIll { disease: d("fever"), severity: 456 };
        assert_eq!(event_text(&e(ill), &c, None), "A3 fell ill: fever, severity 46\u{a0}%");
        assert_eq!(event_text(&e(EventKind::Recovered { disease: d("cold") }), &c, None), "A3 recovered: common cold");
        assert_eq!(event_text(&e(EventKind::WoundHealed), &c, None), "the wound of A3 healed");
        let died = EventKind::Died { cause: DeathCause::OldAge, age_ticks: 72 * TICKS_PER_YEAR + 5 };
        assert_eq!(event_text(&e(died), &c, None), "A3 died of old age at the age of 72 years");
        assert_eq!(age(21 * TICKS_PER_YEAR), "21 years");
        assert_eq!(age(23 * TICKS_PER_YEAR), "23 years");
        assert_eq!(age(TICKS_PER_DAY * 5), "5 days");
        assert_eq!(age_of(21 * TICKS_PER_YEAR), "21 years");
        assert_eq!(age_of(11 * TICKS_PER_YEAR), "11 years");
        assert_eq!(age_of(TICKS_PER_DAY), "1 day");
        assert_eq!(life_stage(LifeStage::Elder).1, "elder");
    }

    #[test]
    fn life_cycle_events_read_well() {
        assert_eq!((pyramid_band(0), pyramid_band(1), pyramid_band(20)), ("0–4".into(), "5–9".into(), "100+".into()));
        assert_eq!((death_band(0), death_band(1), death_band(2)), ("under 1".into(), "1–4".into(), "5–9".into()));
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
        assert_eq!(event_text(&e(3, EventKind::Mated { partner: a7 }), &c, None), "A3 and A7 mated");
        let born = EventKind::Born { mother: a3, father: a7, twin: false, sex: Sex::Female };
        assert_eq!(event_text(&e(14, born), &c, None), "A3 gave birth to a daughter, A14; father A7");
        let twin = EventKind::Born { mother: a3, father: a7, twin: true, sex: Sex::Male };
        assert_eq!(event_text(&e(15, twin), &c, None), "A3 gave birth to a son, A15 (he is a twin); father A7");
        assert_eq!(event_text(&e(3, EventKind::PregnancyNoticed), &c, None), "the pregnancy of A3 became visible");
        let died = EventKind::Died { cause: DeathCause::Childbirth, age_ticks: 24 * TICKS_PER_YEAR };
        assert_eq!(event_text(&e(3, died), &c, Some(Sex::Female)), "A3 died in childbirth at the age of 24 years");
        let f = Some(Sex::Female);
        assert_eq!(event_text(&e(3, EventKind::FellAsleep), &c, f), "A3 fell asleep");
        assert_eq!(
            event_text(&e(3, EventKind::WokeUp { slept_ticks: 61 }), &c, f),
            "A3 woke up after sleeping 1 h 1 min"
        );
        let relieved = EventKind::NeedRelieved { need: Need::Cold };
        assert_eq!(event_text(&e(3, relieved), &c, f), "A3 warmed up");
        assert_eq!(event_text(&e(3, EventKind::BecameAdult), &c, f), "A3 turned 16: now an adult");
        assert_eq!(event_text(&e(3, EventKind::BecameAdult), &c, None), "A3 turned 16: now an adult");
        let st = LifeStages::default();
        assert_eq!(person(Sex::Female, 27 * TICKS_PER_YEAR + 9, &st), "woman, 27 years");
        assert_eq!(person(Sex::Female, 4 * TICKS_PER_YEAR, &st), "girl, 4 years");
        assert_eq!(person(Sex::Male, 21 * TICKS_PER_YEAR, &st), "man, 21 years");
        assert_eq!(person(Sex::Male, 14 * TICKS_PER_YEAR, &st), "adolescent boy, 14 years");
        assert_eq!(person(Sex::Male, 92 * TICKS_PER_DAY, &st), "infant, 3 months");
        assert_eq!(person(Sex::Female, 5 * TICKS_PER_DAY, &st), "infant, 5 days");
        assert_eq!(person(Sex::Female, 600, &st), "newborn girl");
        assert_eq!(person(Sex::Female, 52 * TICKS_PER_YEAR, &st), "elderly woman, 52 years");
        assert_eq!(person(Sex::Male, 45 * TICKS_PER_YEAR, &st), "elderly man, 45 years");
    }
}
