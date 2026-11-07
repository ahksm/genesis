//! Russian text for people: times, numbers, events.

use genesis_core::{DeathCause, Event, EventKind, Need, RejectReason, SimTime, TICKS_PER_DAY, TICKS_PER_HOUR, Tick};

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

/// "1 такт", "3 такта", "25 тактов".
pub fn ticks(n: u64) -> String {
    let word = match (n % 10, n % 100) {
        (_, 11..=14) => "тактов",
        (1, _) => "такт",
        (2..=4, _) => "такта",
        _ => "тактов",
    };
    format!("{} {word}", int(n))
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

pub fn event(e: &Event) -> String {
    let who = e.agent.map(|a| format!("агент {a}")).unwrap_or_default();
    let text = match &e.kind {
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
            let r = match reason {
                RejectReason::OutOfBounds => "место вне карты",
                RejectReason::OutOfRange => "значение вне допустимых пределов",
            };
            format!("команда №{command_id} отклонена: {r}")
        }
    };
    let cause = e.cause.map(|c| format!(" (причина: событие {c})")).unwrap_or_default();
    format!("[{}] {}{}", when(e.tick), text, cause)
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
}
