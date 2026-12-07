//! Wind near the ground: direction and speed at a tick.
//!
//! The climate has no wind yet (only `Now::storm`). Until it does, wind is
//! a pure function of (seed, branch salt, calendar minute, weather now):
//! a prevailing direction swung by slow value noise (passing weather
//! systems) and fast value noise (local veering), and a speed set by the
//! weather of the day, the time of day and gusts. It draws only from its
//! own keyed stream ([`Subsystem::Wind`]), so nothing else in the world
//! moves; and nothing in the world reads it yet, so the golden hash stays.
//!
//! TODO(climate): the climate module should own wind (and humidity), with
//! the same API; this module would then only read it.

use super::math::{cos_deg, sin_deg};
use super::params::*;
use crate::climate::{Now, WeatherKind};
use crate::rng::{Subsystem, below, stream};
use crate::time::TICKS_PER_DAY;

/// Wind at one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Wind {
    /// Where the wind blows FROM, degrees clockwise from north (the
    /// meteorological convention), 0..360.
    pub from_deg: u16,
    /// Speed, cm/s.
    pub speed_cm_s: u32,
}

impl Wind {
    /// Where the wind blows TO, degrees clockwise from north.
    pub fn toward_deg(self) -> u16 {
        (self.from_deg + 180) % 360
    }

    /// Displacement of air in one tick (60 s), 1/256 of a patch, as
    /// (east, south): `+x` is east, `+y` is south.
    pub fn drift_per_tick(self) -> (i64, i64) {
        let to = i32::from(self.toward_deg());
        // cm in a tick × 256 / cm per patch.
        let run = i64::from(self.speed_cm_s) * 60 * 256;
        let east = run * i64::from(sin_deg(to)) / (10_000 * PATCH_CM);
        let north = run * i64::from(cos_deg(to)) / (10_000 * PATCH_CM);
        (east, -north)
    }
}

fn smooth(f: i64, spacing: i64) -> i64 {
    const S: i64 = 1024;
    let t = f * S / spacing;
    t * t * (3 * S - 2 * t) / (S * S)
}

/// One channel of 1-D value noise over calendar minutes, −1000..=1000,
/// with the last lattice pair cached.
#[derive(Clone, Debug)]
struct Channel {
    channel: u64,
    spacing: i64,
    cache: Option<(i64, i64, i64)>,
}

impl Channel {
    const fn new(channel: u64, spacing: i64) -> Self {
        Self { channel, spacing, cache: None }
    }

    fn lattice(&self, seed: u64, salt: u64, k: i64) -> i64 {
        let mut rng = stream(seed, salt, Subsystem::Wind, self.channel, k as u64);
        i64::from(below(&mut rng, 2001)) - 1000
    }

    fn at(&mut self, seed: u64, salt: u64, minute: i64) -> i64 {
        let k = minute.div_euclid(self.spacing);
        let (v0, v1) = match self.cache {
            Some((ck, a, b)) if ck == k => (a, b),
            Some((ck, _, b)) if ck + 1 == k => (b, self.lattice(seed, salt, k + 1)),
            _ => (self.lattice(seed, salt, k), self.lattice(seed, salt, k + 1)),
        };
        self.cache = Some((k, v0, v1));
        v0 + (v1 - v0) * smooth(minute.rem_euclid(self.spacing), self.spacing) / 1024
    }
}

/// The wind of one world. Holds only a cache: [`WindModel::at`] gives the
/// same answer for the same tick whatever was asked before.
#[derive(Clone, Debug)]
pub struct WindModel {
    seed: u64,
    salt: u64,
    synoptic: Channel,
    local: Channel,
    gust: Channel,
}

impl WindModel {
    pub fn new(seed: u64, salt: u64) -> Self {
        Self {
            seed,
            salt,
            synoptic: Channel::new(0, WIND_SYNOPTIC_SPACING),
            local: Channel::new(1, WIND_LOCAL_SPACING),
            gust: Channel::new(2, WIND_GUST_SPACING),
        }
    }

    /// Wind at the time and weather of `now`.
    pub fn at(&mut self, now: &Now) -> Wind {
        let (seed, salt) = (self.seed, self.salt);
        let minute = now.day as i64 * TICKS_PER_DAY as i64 + i64::from(now.minute);
        let swing = self.synoptic.at(seed, salt, minute) * WIND_SYNOPTIC_SWING / 1000
            + self.local.at(seed, salt, minute) * WIND_LOCAL_SWING / 1000;
        let from = (i64::from(WIND_PREVAILING_FROM) + swing).rem_euclid(360) as u16;
        let base = if now.storm {
            WIND_STORM
        } else {
            let i = WeatherKind::ALL.iter().position(|k| *k == now.weather).unwrap_or(0);
            WIND_BY_WEATHER[i]
        };
        // Night (no daylight) to day: WIND_NIGHT ‰ .. 1000 ‰.
        let diurnal = WIND_NIGHT + (1000 - WIND_NIGHT) * u32::from(now.light.min(1000)) / 1000;
        let gust = (1000 + self.gust.at(seed, salt, minute) * WIND_GUST / 1000) as u32;
        let speed = u64::from(base) * u64::from(diurnal) / 1000 * u64::from(gust) / 1000;
        Wind { from_deg: from, speed_cm_s: speed as u32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now_at(day: u64, minute: u16, weather: WeatherKind) -> Now {
        Now {
            tick: day * TICKS_PER_DAY + u64::from(minute),
            day,
            minute,
            weather,
            light: 1000,
            storm: weather == WeatherKind::Storm,
            ..Now::default()
        }
    }

    #[test]
    fn wind_is_a_pure_function_of_the_time() {
        let mut a = WindModel::new(5, 0);
        let mut b = WindModel::new(5, 0);
        let n = now_at(40, 600, WeatherKind::Clear);
        // b is asked out of order first: its cache must not matter.
        let _ = b.at(&now_at(3, 10, WeatherKind::Rain));
        assert_eq!(a.at(&n), b.at(&n));
        let mut c = WindModel::new(6, 0);
        let differs = (0..50).any(|d| {
            WindModel::new(5, 0).at(&now_at(d, 0, WeatherKind::Clear)) != c.at(&now_at(d, 0, WeatherKind::Clear))
        });
        assert!(differs);
    }

    #[test]
    fn wind_turns_slowly_and_storms_blow_harder() {
        let mut m = WindModel::new(1, 0);
        let mut last = m.at(&now_at(10, 0, WeatherKind::Clear));
        let mut turned = 0;
        for minute in 1..1440 {
            let w = m.at(&now_at(10, minute, WeatherKind::Clear));
            let d = (i32::from(w.from_deg) - i32::from(last.from_deg)).rem_euclid(360);
            assert!(d.min(360 - d) <= 3, "jump at {minute}: {last:?} → {w:?}");
            turned += d.min(360 - d);
            last = w;
        }
        assert!(turned > 0);
        let calm = m.at(&now_at(10, 600, WeatherKind::Fog)).speed_cm_s;
        let storm = m.at(&now_at(10, 600, WeatherKind::Storm)).speed_cm_s;
        assert!(storm > 5 * calm, "storm {storm} fog {calm}");
    }

    #[test]
    fn drift_points_downwind() {
        // Wind from the west blows east: +x.
        let w = Wind { from_deg: 270, speed_cm_s: 300 };
        let (e, s) = w.drift_per_tick();
        assert_eq!((e, s), (300 * 60 * 256 / 7500, 0));
        let (e, s) = Wind { from_deg: 0, speed_cm_s: 300 }.drift_per_tick();
        assert_eq!(e, 0);
        assert!(s > 0, "a north wind blows south");
    }
}
