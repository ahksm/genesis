//! Simulation time. One tick is one simulated minute.

use serde::{Deserialize, Serialize};

/// Index of a tick, counted from the world's creation.
pub type Tick = u64;

pub const TICKS_PER_HOUR: u64 = 60;
pub const TICKS_PER_DAY: u64 = 24 * TICKS_PER_HOUR;
pub const TICKS_PER_YEAR: u64 = 365 * TICKS_PER_DAY;

/// Log segment that contains `tick`. A segment is one simulated hour.
pub fn segment_of(tick: Tick) -> u64 {
    tick / TICKS_PER_HOUR
}

/// True when `tick` is the last tick of its segment.
pub fn is_segment_end(tick: Tick) -> bool {
    (tick + 1).is_multiple_of(TICKS_PER_HOUR)
}

/// Human calendar view of a tick: day (from 1), hour and minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimTime {
    pub year: u64,
    pub day_of_year: u64,
    pub hour: u8,
    pub minute: u8,
}

impl SimTime {
    pub fn from_tick(tick: Tick) -> Self {
        let year = tick / TICKS_PER_YEAR;
        let in_year = tick % TICKS_PER_YEAR;
        Self {
            year: year + 1,
            day_of_year: in_year / TICKS_PER_DAY + 1,
            hour: ((in_year % TICKS_PER_DAY) / TICKS_PER_HOUR) as u8,
            minute: (in_year % TICKS_PER_HOUR) as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar() {
        let t = SimTime::from_tick(0);
        assert_eq!((t.year, t.day_of_year, t.hour, t.minute), (1, 1, 0, 0));
        let t = SimTime::from_tick(TICKS_PER_YEAR + TICKS_PER_DAY + 61);
        assert_eq!((t.year, t.day_of_year, t.hour, t.minute), (2, 2, 1, 1));
        assert!(is_segment_end(59));
        assert!(!is_segment_end(60));
        assert_eq!(segment_of(119), 1);
    }
}
