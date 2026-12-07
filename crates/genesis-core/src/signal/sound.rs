//! Sound: point sources of one tick, heard at once.
//!
//! Sound needs no transport over time here: it crosses a 75 m patch in
//! 0.22 s and the largest range computed ([`SOUND_MAX_RANGE`], 4.8 km) in
//! 14 s, both well inside one tick of 60 s (`time.rs`). A sound made
//! during a tick is therefore heard during the same tick everywhere it
//! reaches.
//!
//! The level at a listener is the source level at 1 m minus
//! - spherical spreading, 20·log10(d / 1 m): −6 dB per doubling;
//! - air absorption α(band, temperature, humidity)·d (ISO 9613-1);
//! - foliage α_f(band)·(path through forest, at most 200 m) (ISO 9613-2 A.1).
//!
//! Ground effect, barriers and refraction by wind and temperature are left
//! out (TODO, with sight's line-of-sight in #46 for barriers).

use super::cover::CoverMap;
use super::math::{add_db, bearing, db20, dir_of, line};
use super::params::*;
use super::wind::Wind;
use crate::climate::{Now, WeatherKind};
use crate::input::Dir;
use crate::world::Pos;

/// Octave band of a sound (index into the tables of `params.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    Hz63,
    Hz125,
    Hz250,
    Hz500,
    Hz1k,
    Hz2k,
    Hz4k,
    Hz8k,
}

impl Band {
    pub const ALL: [Band; 8] =
        [Band::Hz63, Band::Hz125, Band::Hz250, Band::Hz500, Band::Hz1k, Band::Hz2k, Band::Hz4k, Band::Hz8k];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Mid-frequency, Hz.
    pub fn hz(self) -> u32 {
        BAND_HZ[self.index()]
    }
}

/// A sound made during this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoundSource {
    /// Who made it (an entity id), or 0 for the world itself.
    pub emitter: u64,
    pub pos: Pos,
    /// Level at 1 m, `Db10`.
    pub level: Db10,
    /// The band that carries most of its energy.
    pub band: Band,
}

/// A source as one listener gets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heard {
    pub emitter: u64,
    /// Level at the listener, `Db10`.
    pub level: Db10,
    /// How far above the background it is, `Db10`.
    pub above_noise: Db10,
    /// True bearing toward the source, degrees clockwise from north;
    /// `None` on the listener's own patch. The ear's error is hearing's
    /// business (#47).
    pub bearing: Option<u16>,
    pub dir: Option<Dir>,
}

/// The air of this tick as far as sound cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Air {
    /// Air temperature, deci-°C.
    pub temp: i32,
    /// Fog or precipitation: the humid rows of the absorption table.
    pub humid: bool,
    pub raining: bool,
    pub storm: bool,
    pub wind: Wind,
}

impl Air {
    pub fn of(now: &Now, wind: Wind) -> Self {
        Self {
            temp: i32::from(now.air),
            humid: now.raining || now.weather == WeatherKind::Fog,
            raining: now.raining,
            storm: now.storm,
            wind,
        }
    }

    /// Absorption of `band` in this air, hundredths of a dB per km,
    /// interpolated linearly in temperature between the table's rows.
    pub fn absorption(&self, band: Band) -> i64 {
        let rows = if self.humid { &AIR_ABSORPTION[6..12] } else { &AIR_ABSORPTION[0..6] };
        let t = self.temp.clamp(AIR_ROWS_T[0], AIR_ROWS_T[5]);
        let i = AIR_ROWS_T.partition_point(|r| *r <= t).clamp(1, 5) - 1;
        let (t0, t1) = (AIR_ROWS_T[i], AIR_ROWS_T[i + 1]);
        let (a0, a1) = (i64::from(rows[i][band.index()]), i64::from(rows[i + 1][band.index()]));
        a0 + (a1 - a0) * i64::from(t - t0) / i64::from(t1 - t0)
    }
}

/// Distance between the centres of two patches, cm, at least [`NEAR_M`].
pub fn distance_cm(a: Pos, b: Pos) -> i64 {
    let (dx, dy) = (i64::from(a.x - b.x), i64::from(a.y - b.y));
    // In cm² so that the root keeps the fraction of a patch.
    let d = ((dx * dx + dy * dy) as u128 * (PATCH_CM as u128).pow(2)).isqrt() as i64;
    d.max(NEAR_M * 100)
}

/// Level of `src` at the patch `at`, `Db10`; `None` beyond
/// [`SOUND_MAX_RANGE`].
pub fn level_at(src: &SoundSource, at: Pos, air: &Air, cover: &mut impl CoverMap) -> Option<Db10> {
    let (dx, dy) = (at.x - src.pos.x, at.y - src.pos.y);
    if dx.abs().max(dy.abs()) > SOUND_MAX_RANGE {
        return None;
    }
    let d_cm = distance_cm(src.pos, at);
    let spreading = db20(d_cm as u64, 100);
    // α [0.01 dB/km] · d [cm] → tenths of a dB: α·d / 10^6.
    let absorption = (air.absorption(src.band) * d_cm / 1_000_000) as Db10;
    let foliage = if dx == 0 && dy == 0 {
        // Same patch: half the patch's mean distance lies in its own cover.
        if cover.cover(at).forest { i64::from(FOREST_PER_100M[src.band.index()]) * NEAR_M / 100 } else { 0 }
    } else {
        let (mut cells, mut forest) = (0i64, 0i64);
        line((src.pos.x, src.pos.y), (at.x, at.y), |x, y| {
            cells += 1;
            forest += i64::from(cover.cover(Pos { x, y }).forest);
        });
        let path_m = (d_cm / 100 * forest / cells).min(FOREST_MAX_PATH_M);
        i64::from(FOREST_PER_100M[src.band.index()]) * path_m / 100
    } as Db10;
    Some(src.level - spreading - absorption - foliage)
}

/// Background noise at a patch: quiet air, wind (more in a forest), rain,
/// and the nearest open water, added by energy.
pub fn background_at(at: Pos, air: &Air, cover: &mut impl CoverMap) -> Db10 {
    let (air_noise, water) = background_parts(at, air, cover);
    match water {
        Some((_, w)) => add_db(air_noise, w),
        None => air_noise,
    }
}

/// The background at a patch in two parts: the air (quiet air, wind,
/// rain), and the nearest unfrozen water within [`WATER_NOISE_RADIUS`]
/// with its level here (hearing names water as a sound of its own).
pub fn background_parts(at: Pos, air: &Air, cover: &mut impl CoverMap) -> (Db10, Option<(Pos, Db10)>) {
    let here = cover.cover(at);
    let wind_ms10 = air.wind.speed_cm_s as Db10 / 10; // tenths of m/s
    let mut wind = WIND_NOISE_BASE + WIND_NOISE_SLOPE * wind_ms10 / 10;
    if here.forest {
        wind += FOREST_WIND_EXTRA;
    }
    let mut level = add_db(AMBIENT_QUIET, wind);
    if air.storm {
        level = add_db(level, STORM_NOISE);
    } else if air.raining {
        level = add_db(level, RAIN_NOISE);
    }
    // Nearest unfrozen water within the radius (the first in row order
    // among equals): its noise falls by spreading from the patch's mean
    // distance.
    let mut nearest: Option<(i64, Pos)> = None;
    let r = WATER_NOISE_RADIUS;
    for dy in -r..=r {
        for dx in -r..=r {
            let p = Pos { x: at.x + dx, y: at.y + dy };
            let water = if dx == 0 && dy == 0 { here.water } else { cover.cover(p).water };
            if water {
                let d = distance_cm(p, at);
                if nearest.is_none_or(|(n, _)| d < n) {
                    nearest = Some((d, p));
                }
            }
        }
    }
    let water = nearest.map(|(d, p)| (p, WATER_NOISE - db20(d as u64, (NEAR_M * 100) as u64)));
    (level, water)
}

/// Everything heard at a patch, loudest first (ties by emitter, then by
/// the order of the list): sources at or above `threshold` and above the
/// background by [`MASK_MARGIN`].
pub fn heard_at(sources: &[SoundSource], at: Pos, threshold: Db10, air: &Air, cover: &mut impl CoverMap) -> Vec<Heard> {
    if sources.is_empty() {
        return Vec::new();
    }
    let noise = background_at(at, air, cover);
    let mut out: Vec<Heard> = sources
        .iter()
        .filter_map(|s| {
            let level = level_at(s, at, air, cover)?;
            if level < threshold || level < noise + MASK_MARGIN {
                return None;
            }
            let b = bearing(s.pos.x - at.x, s.pos.y - at.y);
            Some(Heard { emitter: s.emitter, level, above_noise: level - noise, bearing: b, dir: b.map(dir_of) })
        })
        .collect();
    out.sort_by(|a, b| b.level.cmp(&a.level).then(a.emitter.cmp(&b.emitter)));
    out
}

/// Total level at a patch: the background and every source, by energy, in
/// a fixed order (loudest first) so that rounding cannot depend on the
/// order sources were made in.
pub fn total_at(sources: &[SoundSource], at: Pos, air: &Air, cover: &mut impl CoverMap) -> Db10 {
    let mut levels: Vec<Db10> = sources.iter().filter_map(|s| level_at(s, at, air, cover)).collect();
    levels.sort_unstable_by(|a, b| b.cmp(a));
    levels.into_iter().fold(background_at(at, air, cover), add_db)
}
