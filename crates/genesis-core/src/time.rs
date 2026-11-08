//! Simulation time and the calendar. One tick is one simulated minute.
//!
//! The calendar has 365 days and twelve months. A world starts on a
//! configured date ([`CalendarStart`]); the calendar tick is the world tick
//! plus that offset, so tick 0 can be 1 April, 06:00 of year 1.

use serde::{Deserialize, Serialize};

/// Index of a tick, counted from the world's creation.
pub type Tick = u64;

pub const TICKS_PER_HOUR: u64 = 60;
pub const TICKS_PER_DAY: u64 = 24 * TICKS_PER_HOUR;
pub const TICKS_PER_YEAR: u64 = 365 * TICKS_PER_DAY;
pub const DAYS_PER_YEAR: u64 = 365;

/// Days in each month, January first.
pub const MONTH_DAYS: [u16; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Day of the year (0-based) on which each month starts.
pub const MONTH_START: [u16; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];

/// Log segment that contains `tick`. A segment is one simulated hour.
pub fn segment_of(tick: Tick) -> u64 {
    tick / TICKS_PER_HOUR
}

/// True when `tick` is the last tick of its segment.
pub fn is_segment_end(tick: Tick) -> bool {
    (tick + 1).is_multiple_of(TICKS_PER_HOUR)
}

/// Seasons by month: March–May spring, June–August summer, September–
/// November autumn, December–February winter. Part of the stored format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    /// Season of a month, 1..=12.
    pub fn of_month(month: u8) -> Season {
        match month {
            3..=5 => Season::Spring,
            6..=8 => Season::Summer,
            9..=11 => Season::Autumn,
            _ => Season::Winter,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Month (1..=12) and day of month (1..=31) of a 0-based day of the year.
pub fn month_day(day_of_year: u16) -> (u8, u8) {
    let d = day_of_year % 365;
    let m = MONTH_START.iter().rposition(|s| *s <= d).unwrap_or(0);
    (m as u8 + 1, (d - MONTH_START[m]) as u8 + 1)
}

/// 0-based day of the year of a month (1..=12) and day (1..=31), if valid.
pub fn day_of_year(month: u8, day: u8) -> Option<u16> {
    if !(1..=12).contains(&month) || day == 0 || u16::from(day) > MONTH_DAYS[usize::from(month) - 1] {
        return None;
    }
    Some(MONTH_START[usize::from(month) - 1] + u16::from(day) - 1)
}

/// Where a world's calendar starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarStart {
    /// 0-based day of the year: 0 is 1 January, 90 is 1 April.
    pub day_of_year: u16,
    pub hour: u8,
}

impl Default for CalendarStart {
    /// 1 April, 06:00.
    fn default() -> Self {
        Self { day_of_year: 90, hour: 6 }
    }
}

impl CalendarStart {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.day_of_year >= 365 || self.hour >= 24 {
            return Err("дата начала мира должна быть днём года 0–364 и часом 0–23");
        }
        Ok(())
    }
}

/// Converts world ticks to calendar time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calendar {
    offset: u64,
}

impl Calendar {
    pub fn new(start: CalendarStart) -> Self {
        Self { offset: u64::from(start.day_of_year) * TICKS_PER_DAY + u64::from(start.hour) * TICKS_PER_HOUR }
    }

    /// Calendar ticks of world tick 0.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Calendar tick of a world tick: minutes since 1 January, 00:00 of year 1.
    pub fn calendar_tick(&self, tick: Tick) -> u64 {
        tick + self.offset
    }

    /// Calendar day of a world tick: days since 1 January of year 1.
    pub fn day(&self, tick: Tick) -> u64 {
        self.calendar_tick(tick) / TICKS_PER_DAY
    }

    /// Minute of the day, 0..1440.
    pub fn minute_of_day(&self, tick: Tick) -> u16 {
        (self.calendar_tick(tick) % TICKS_PER_DAY) as u16
    }

    pub fn time(&self, tick: Tick) -> SimTime {
        SimTime::from_calendar_tick(self.calendar_tick(tick))
    }

    /// True when `tick` is the last tick of a calendar day (23:59).
    pub fn is_day_end(&self, tick: Tick) -> bool {
        (self.calendar_tick(tick) + 1).is_multiple_of(TICKS_PER_DAY)
    }
}

/// Human calendar view of a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimTime {
    /// Calendar year, from 1.
    pub year: u64,
    /// Day of the year, from 1.
    pub day_of_year: u64,
    /// Month, 1..=12.
    pub month: u8,
    /// Day of the month, from 1.
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub season: Season,
}

impl SimTime {
    /// From minutes since 1 January, 00:00 of year 1.
    pub fn from_calendar_tick(ct: u64) -> Self {
        let year = ct / TICKS_PER_YEAR;
        let in_year = ct % TICKS_PER_YEAR;
        let doy = (in_year / TICKS_PER_DAY) as u16;
        let (month, day) = month_day(doy);
        Self {
            year: year + 1,
            day_of_year: u64::from(doy) + 1,
            month,
            day,
            hour: ((in_year % TICKS_PER_DAY) / TICKS_PER_HOUR) as u8,
            minute: (in_year % TICKS_PER_HOUR) as u8,
            season: Season::of_month(month),
        }
    }

    /// From a calendar day (days since 1 January of year 1), at midnight.
    pub fn from_calendar_day(day: u64) -> Self {
        Self::from_calendar_tick(day * TICKS_PER_DAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar() {
        let t = SimTime::from_calendar_tick(0);
        assert_eq!((t.year, t.day_of_year, t.month, t.day, t.hour, t.minute), (1, 1, 1, 1, 0, 0));
        assert_eq!(t.season, Season::Winter);
        let t = SimTime::from_calendar_tick(TICKS_PER_YEAR + TICKS_PER_DAY + 61);
        assert_eq!((t.year, t.day_of_year, t.month, t.day, t.hour, t.minute), (2, 2, 1, 2, 1, 1));
        assert!(is_segment_end(59));
        assert!(!is_segment_end(60));
        assert_eq!(segment_of(119), 1);
    }

    #[test]
    fn months_and_start() {
        assert_eq!(month_day(0), (1, 1));
        assert_eq!(month_day(31), (2, 1));
        assert_eq!(month_day(90), (4, 1));
        assert_eq!(month_day(364), (12, 31));
        assert_eq!(day_of_year(4, 1), Some(90));
        assert_eq!(day_of_year(2, 29), None);
        for d in 0..365u16 {
            let (m, dd) = month_day(d);
            assert_eq!(day_of_year(m, dd), Some(d));
        }
        let cal = Calendar::new(CalendarStart::default());
        let t = cal.time(0);
        assert_eq!((t.month, t.day, t.hour, t.year), (4, 1, 6, 1));
        assert_eq!(t.season, Season::Spring);
        // 1 January of year 2.
        let t = cal.time(275 * TICKS_PER_DAY - 6 * TICKS_PER_HOUR);
        assert_eq!((t.year, t.month, t.day, t.hour), (2, 1, 1, 0));
        assert!(cal.is_day_end(18 * TICKS_PER_HOUR - 1));
        assert_eq!(cal.day(0), 90);
    }
}
