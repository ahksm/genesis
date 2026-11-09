//! Russian text for people: times, numbers, events. Shared by the
//! command line and the browser view.

use genesis_core::{
    DeathCause, Event, EventKind, MAX_AGENTS, Need, RejectReason, SimTime, TICKS_PER_DAY, TICKS_PER_HOUR, Tick,
};

pub fn when(tick: Tick) -> String {
    let t = SimTime::from_tick(tick);
    format!("год {}, день {}, {:02}:{:02}", t.year, t.day_of_year, t.hour, t.minute)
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
pub fn event(e: &Event) -> String {
    let cause = e.cause.map(|c| format!(" (причина: событие {c})")).unwrap_or_default();
    format!("[{}] {}{}", when(e.tick), event_text(e), cause)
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
        assert_eq!(when(0), "год 1, день 1, 00:00");
        assert_eq!(span(61), "1 ч 1 мин");
        assert_eq!(span(TICKS_PER_DAY * 2 + 120), "2 дн 2 ч");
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
