//! Climate and weather.
//!
//! Weather of a day is a pure function of (seed, salt, calendar day,
//! climate preset): a smooth temperature anomaly from 1-D value noise over
//! days, a rain draw per day with a slow "wet spell" term, and the water
//! table from a rolling balance of rain and evaporation. Nothing of it is
//! stored in the world state: per-day values are cached in a
//! [`ClimateTable`] that is rebuilt on load and not hashed.

use crate::catalog::ClimatePreset;
use crate::rng::{Subsystem, below, stream};
use crate::time::{Calendar, MONTH_DAYS, MONTH_START, TICKS_PER_DAY, Tick};
use serde::{Deserialize, Serialize};

/// Days computed before the world's first day, so that rolling windows
/// and season lookbacks never reach outside the table.
pub const PREHISTORY_DAYS: i64 = 800;

/// Kinds of weather of a day. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WeatherKind {
    Clear,
    Cloudy,
    Rain,
    Storm,
    Snow,
    Fog,
    /// A heat wave: a hot dry day well above the season's normal.
    Heat,
}

impl WeatherKind {
    pub const ALL: [WeatherKind; 7] = [
        WeatherKind::Clear,
        WeatherKind::Cloudy,
        WeatherKind::Rain,
        WeatherKind::Storm,
        WeatherKind::Snow,
        WeatherKind::Fog,
        WeatherKind::Heat,
    ];

    /// Precipitation falls on such a day.
    pub fn wet(self) -> bool {
        matches!(self, WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow)
    }

    /// Daylight under this sky, ‰ of a clear day.
    fn day_light(self) -> u32 {
        match self {
            WeatherKind::Clear | WeatherKind::Heat => 1000,
            WeatherKind::Cloudy => 700,
            WeatherKind::Rain => 550,
            WeatherKind::Storm => 400,
            WeatherKind::Snow => 600,
            WeatherKind::Fog => 500,
        }
    }

    /// Moonlight that gets through, ‰.
    fn night_light(self) -> u32 {
        match self {
            WeatherKind::Clear | WeatherKind::Heat => 1000,
            WeatherKind::Cloudy => 500,
            _ => 300,
        }
    }
}

/// One calendar day of weather.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayClimate {
    /// Daily mean, minimum and maximum air temperature at elevation 0, deci-°C.
    pub mean: i16,
    pub min: i16,
    pub max: i16,
    /// The slow anomaly at noon, deci-°C.
    pub anomaly: i16,
    pub kind: WeatherKind,
    /// Rain (or snow as water) of the day, mm.
    pub rain_mm: u16,
    /// When it rains, minutes of the day: `rain_from..rain_to`.
    pub rain_from: u16,
    pub rain_to: u16,
    /// Diurnal swing of the day, ± deci-°C.
    pub swing: i16,
    /// Water table below the wettest level, dm.
    pub water_drop: u8,
    /// Hard frost: shallow water is frozen.
    pub frost: bool,
    /// Snow lies on the ground.
    pub snow_cover: bool,
    /// Sunrise and sunset, minutes of the day.
    pub sunrise: u16,
    pub sunset: u16,
    /// Lit part of the moon, ‰.
    pub moon: u16,
}

/// Weather and light at one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Now {
    pub tick: Tick,
    /// Calendar day: days since 1 January of year 1.
    pub day: u64,
    /// Minute of the day.
    pub minute: u16,
    /// Air temperature at elevation 0, deci-°C.
    pub air: i16,
    /// Daily mean of today, deci-°C.
    pub day_mean: i16,
    /// 0 (dark night) ..= 1000 (full daylight).
    pub light: u16,
    pub weather: WeatherKind,
    /// Rain, a storm or snow is falling now.
    pub raining: bool,
    /// A thunderstorm is going on now (wind).
    pub storm: bool,
    pub water_drop: u8,
    pub frost: bool,
    pub snow_cover: bool,
}

impl Default for Now {
    fn default() -> Self {
        Self {
            tick: 0,
            day: 0,
            minute: 0,
            air: 150,
            day_mean: 150,
            light: 1000,
            weather: WeatherKind::Clear,
            raining: false,
            storm: false,
            water_drop: 0,
            frost: false,
            snow_cover: false,
        }
    }
}

/// Diurnal curve, ‰ of the swing at each hour: minimum at 05:00, maximum
/// at 15:00, mean zero.
const DIURNAL: [i32; 24] = [
    -434, -623, -782, -901, -975, -1000, -951, -809, -588, -309, 0, 309, 588, 809, 951, 1000, 975, 901, 782, 623, 434,
    223, 0, -223,
];

/// Day length in minutes in the middle of each month at about 42° N:
/// 9 h 20 min at the winter solstice, 15 h at the summer solstice.
const DAY_LENGTH: [i32; 12] = [575, 632, 708, 796, 865, 899, 887, 832, 748, 662, 592, 561];

/// Twilight: light ramps over this many minutes around sunrise and sunset.
const TWILIGHT: i32 = 30;

/// Middle of each month, in minutes since 1 January.
fn mid_month_minute(m: usize) -> i64 {
    (i64::from(MONTH_START[m]) + i64::from(MONTH_DAYS[m]) / 2) * TICKS_PER_DAY as i64 + 720
}

/// A monthly table interpolated linearly between the middles of months;
/// `pos` is minutes since 1 January (wraps around the year).
fn monthly(table: &[i32; 12], pos: i64) -> i32 {
    let year = 365 * TICKS_PER_DAY as i64;
    let pos = pos.rem_euclid(year);
    let next = (0..12).position(|m| mid_month_minute(m) > pos).unwrap_or(12);
    let (a, b) = if next == 0 { (11, 0) } else { (next - 1, next % 12) };
    let (pa, mut pb) = (mid_month_minute(a), mid_month_minute(b));
    let mut p = pos;
    if pb <= pa {
        pb += year;
    }
    if p < pa {
        p += year;
    }
    let (va, vb) = (i64::from(table[a]), i64::from(table[b]));
    (va + (vb - va) * (p - pa) / (pb - pa)) as i32
}

fn smooth(f: i64, spacing: i64) -> i64 {
    const S: i64 = 1024;
    let t = f * S / spacing;
    t * t * (3 * S - 2 * t) / (S * S)
}

/// 1-D value noise over days, -1000..=1000, keyed by channel.
#[derive(Clone, Debug)]
struct Noise1 {
    seed: u64,
    salt: u64,
    channel: u64,
    spacing: i64,
    cache: Option<(i64, i64, i64)>,
}

impl Noise1 {
    fn new(seed: u64, salt: u64, channel: u64, spacing: u16) -> Self {
        Self { seed, salt, channel, spacing: i64::from(spacing.max(1)), cache: None }
    }

    fn lattice(&self, k: i64) -> i64 {
        let mut rng = stream(self.seed, self.salt, Subsystem::Weather, self.channel, k as u64);
        i64::from(below(&mut rng, 2001)) - 1000
    }

    fn at(&mut self, day: i64) -> i64 {
        let k = day.div_euclid(self.spacing);
        let (v0, v1) = match self.cache {
            Some((ck, a, b)) if ck == k => (a, b),
            Some((ck, _, b)) if ck + 1 == k => (b, self.lattice(k + 1)),
            _ => (self.lattice(k), self.lattice(k + 1)),
        };
        self.cache = Some((k, v0, v1));
        let t = smooth(day.rem_euclid(self.spacing), self.spacing);
        v0 + (v1 - v0) * t / 1024
    }
}

/// Lit part of the moon on a calendar day, ‰ (29.5-day cycle).
pub fn moon_phase(day: i64) -> u16 {
    let p = (day * 2 + 7).rem_euclid(59); // half-days into the cycle
    (1000 - (2 * p - 59).abs() * 1000 / 59) as u16
}

/// Sunrise and sunset in minutes of the day, for a 0-based day of the year.
pub fn sun(day_of_year: u16) -> (u16, u16) {
    let len = monthly(&DAY_LENGTH, i64::from(day_of_year) * TICKS_PER_DAY as i64 + 720);
    ((720 - len / 2) as u16, (720 + len / 2) as u16)
}

/// Per-day weather of one world, from long before its first day on.
#[derive(Clone, Debug)]
pub struct ClimateTable {
    preset: ClimatePreset,
    seed: u64,
    salt: u64,
    first_day: i64,
    days: Vec<DayClimate>,
    /// Net water loss of each day, hundredths of a mm (evaporation − rain).
    net: Vec<i64>,
    /// Rain before each day of the table, mm; and the normal amount, hundredths of a mm.
    rain_before: Vec<u64>,
    normal_before: Vec<u64>,
    anomaly: Noise1,
    wet: Noise1,
}

impl ClimateTable {
    /// A table for a world whose calendar starts on `start_day`, covering
    /// up to the day after it.
    pub fn new(preset: &ClimatePreset, seed: u64, salt: u64, start_day: u64) -> Self {
        let first_day = start_day as i64 - PREHISTORY_DAYS;
        let mut t = Self {
            anomaly: Noise1::new(seed, salt, 0, preset.anomaly_days),
            wet: Noise1::new(seed, salt, 1, preset.wet_spell_days),
            preset: preset.clone(),
            seed,
            salt,
            first_day,
            days: Vec::new(),
            net: Vec::new(),
            rain_before: vec![0],
            normal_before: vec![0],
        };
        t.ensure(start_day + 1);
        t
    }

    pub fn preset(&self) -> &ClimatePreset {
        &self.preset
    }

    /// First calendar day in the table (may be before year 1).
    pub fn first_day(&self) -> i64 {
        self.first_day
    }

    /// Last calendar day in the table.
    pub fn last_day(&self) -> i64 {
        self.first_day + self.days.len() as i64 - 1
    }

    /// Extends the table to cover calendar day `day`.
    pub fn ensure(&mut self, day: u64) {
        while self.last_day() < day as i64 {
            let next = self.last_day() + 1;
            self.push_day(next);
        }
    }

    /// A day of the table. Days outside it are clamped to its ends.
    pub fn day(&self, day: i64) -> &DayClimate {
        let i = (day - self.first_day).clamp(0, self.days.len() as i64 - 1);
        &self.days[i as usize]
    }

    /// Rain fallen on days `from..to`, mm (clamped to the table).
    pub fn rain_between(&self, from: i64, to: i64) -> u64 {
        let (a, b) = (self.index(from), self.index(to));
        self.rain_before[b] - self.rain_before[a]
    }

    /// Normal rain for days `from..to` by the preset, mm.
    pub fn normal_rain_between(&self, from: i64, to: i64) -> u64 {
        let (a, b) = (self.index(from), self.index(to));
        (self.normal_before[b] - self.normal_before[a]) / 100
    }

    fn index(&self, day: i64) -> usize {
        (day - self.first_day).clamp(0, self.days.len() as i64) as usize
    }

    /// Seasonal mean temperature at a calendar minute, deci-°C.
    fn seasonal(&self, minute: i64) -> i32 {
        let table = self.preset.monthly_mean.map(i32::from);
        monthly(&table, minute)
    }

    fn push_day(&mut self, day: i64) {
        let p = &self.preset;
        let ticks_per_day = TICKS_PER_DAY as i64;
        let doy = day.rem_euclid(365) as u16;
        let noon = day * ticks_per_day + 720;
        let anomaly = (self.anomaly.at(day) * i64::from(p.anomaly) / 1000) as i32;
        let mean = self.seasonal(noon) + anomaly;
        let wet = self.wet.at(day) * i64::from(p.wet_spell) / 1000;
        let chance_table = p.rain_chance.map(i32::from);
        let rain_chance = (i64::from(monthly(&chance_table, noon)) + wet).clamp(0, 1000) as u32;

        let mut rng = stream(self.seed, self.salt, Subsystem::Weather, 2, day as u64);
        let rains = below(&mut rng, 1000) < rain_chance;
        let mm_span = u32::from(p.rain_mm_max - p.rain_mm_min) + 1;
        let mut rain_mm = (u32::from(p.rain_mm_min) + below(&mut rng, mm_span)) as u16;
        let storm_draw = below(&mut rng, 1000) < u32::from(p.storm_chance);
        let fog_draw = below(&mut rng, 1000) < u32::from(p.fog_chance);
        let cloud_draw = below(&mut rng, 1000) < u32::from(p.cloud_chance);
        let start_draw = below(&mut rng, 1440);
        let len_draw = below(&mut rng, 1000);

        let kind = if rains {
            if p.freezes && mean <= 0 {
                WeatherKind::Snow
            } else if mean >= 150 && storm_draw {
                WeatherKind::Storm
            } else {
                WeatherKind::Rain
            }
        } else if anomaly >= i32::from(p.heat_wave_anomaly) && mean >= i32::from(p.heat_wave_mean) {
            WeatherKind::Heat
        } else if mean < 120 && fog_draw {
            WeatherKind::Fog
        } else if cloud_draw {
            WeatherKind::Cloudy
        } else {
            WeatherKind::Clear
        };
        if !rains {
            rain_mm = 0;
        } else if kind == WeatherKind::Storm {
            rain_mm = rain_mm.saturating_mul(2);
        }
        let (rain_from, rain_to) = match kind {
            WeatherKind::Storm => {
                let from = 780 + start_draw % 240;
                (from, from + 60 + len_draw * 120 / 1000)
            }
            WeatherKind::Rain | WeatherKind::Snow => {
                let len = (120 + u32::from(rain_mm) * 20).min(1440);
                let from = start_draw % (1441 - len);
                (from, from + len)
            }
            _ => (0, 0),
        };
        let swing = match kind {
            WeatherKind::Clear | WeatherKind::Heat => i32::from(p.diurnal_swing),
            _ => i32::from(p.diurnal_swing) / 2,
        };

        // Water table: rolling balance of evaporation and rain.
        let evap = i64::from((mean - i32::from(p.evap_base)).max(0)) * i64::from(p.evap_per_deci);
        let net = evap - i64::from(rain_mm) * 100;
        self.net.push(net);
        let window = usize::from(p.balance_days);
        let from = self.net.len().saturating_sub(window);
        let balance: i64 = self.net[from..].iter().sum();
        let water_drop = (balance / (i64::from(p.mm_per_dm) * 100)).clamp(0, i64::from(p.max_drop)) as u8;

        let prev = self.days.last().copied();
        let prev2 = self.days.len().checked_sub(2).map(|i| self.days[i]);
        let frost =
            p.freezes && mean < -20 && prev.is_some_and(|d| d.mean < -20) && prev2.is_some_and(|d| d.mean < -20);
        let snow_cover = p.freezes && (kind == WeatherKind::Snow || (prev.is_some_and(|d| d.snow_cover) && mean < 0));
        let (sunrise, sunset) = sun(doy);

        self.days.push(DayClimate {
            mean: mean as i16,
            min: (mean - swing) as i16,
            max: (mean + swing) as i16,
            anomaly: anomaly as i16,
            kind,
            rain_mm,
            rain_from: rain_from as u16,
            rain_to: rain_to as u16,
            swing: swing as i16,
            water_drop,
            frost,
            snow_cover,
            sunrise,
            sunset,
            moon: moon_phase(day),
        });
        let normal_mm = u64::from(rain_chance.min(1000)) * u64::from(p.rain_mm_min + p.rain_mm_max) / 20;
        let last_rain = *self.rain_before.last().unwrap_or(&0);
        let last_normal = *self.normal_before.last().unwrap_or(&0);
        self.rain_before.push(last_rain + u64::from(rain_mm));
        self.normal_before.push(last_normal + normal_mm);
    }

    /// Air temperature at a calendar minute, elevation 0, deci-°C.
    fn air(&self, day: i64, minute: u16) -> i32 {
        let ticks_per_day = TICKS_PER_DAY as i64;
        let m = i64::from(minute);
        let today = self.day(day);
        // The anomaly runs smoothly from noon to noon.
        let (a, b, f) = if m < 720 {
            (self.day(day - 1).anomaly, today.anomaly, m + 720)
        } else {
            (today.anomaly, self.day(day + 1).anomaly, m - 720)
        };
        let anomaly = i64::from(a) + (i64::from(b) - i64::from(a)) * f / ticks_per_day;
        // The swing changes from one day's sky to the next over two hours around midnight.
        let mix = |x: i16, y: i16, at: i64| i64::from(x) + (i64::from(y) - i64::from(x)) * at / 120;
        let swing = if m < 60 {
            mix(self.day(day - 1).swing, today.swing, m + 60)
        } else if m >= ticks_per_day - 60 {
            mix(today.swing, self.day(day + 1).swing, m - (ticks_per_day - 60))
        } else {
            i64::from(today.swing)
        };
        let h = usize::from(minute / 60);
        let (d0, d1) = (i64::from(DIURNAL[h]), i64::from(DIURNAL[(h + 1) % 24]));
        let diurnal = d0 + (d1 - d0) * (m % 60) / 60;
        let seasonal = i64::from(self.seasonal(day * ticks_per_day + m));
        (seasonal + anomaly + diurnal * swing / 1000) as i32
    }

    /// Weather and light at a world tick.
    pub fn now(&self, cal: &Calendar, tick: Tick) -> Now {
        let day = cal.day(tick);
        let minute = cal.minute_of_day(tick);
        let d = self.day(day as i64);
        let m = i32::from(minute);
        let (sr, ss) = (i32::from(d.sunrise), i32::from(d.sunset));
        let full = d.kind.day_light() as i32;
        let night = (u32::from(d.moon) * 200 / 1000 * d.kind.night_light() / 1000) as i32;
        let half = TWILIGHT / 2;
        let light = if m < sr - half || m >= ss + half {
            night
        } else if m < sr + half {
            night + (full - night) * (m - (sr - half)) / TWILIGHT
        } else if m < ss - half {
            full
        } else {
            full - (full - night) * (m - (ss - half)) / TWILIGHT
        };
        let raining = d.kind.wet() && (d.rain_from..d.rain_to).contains(&minute);
        Now {
            tick,
            day,
            minute,
            air: self.air(day as i64, minute).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            day_mean: d.mean,
            light: light.clamp(0, 1000) as u16,
            weather: d.kind,
            raining,
            storm: raining && d.kind == WeatherKind::Storm,
            water_drop: d.water_drop,
            frost: d.frost,
            snow_cover: d.snow_cover,
        }
    }
}

/// Cooling with height: 6.5 °C per km. Elevation in dm, result deci-°C.
pub fn lapse(elevation_dm: i32) -> i32 {
    (i64::from(elevation_dm.max(0)) * 65 / 10_000) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn warm() -> ClimatePreset {
        ClimatePreset {
            id: "warm".into(),
            name: "тёплый".into(),
            monthly_mean: [70, 80, 110, 140, 180, 230, 260, 260, 220, 170, 120, 80],
            diurnal_swing: 60,
            anomaly: 50,
            anomaly_days: 5,
            rain_chance: [350, 320, 280, 230, 150, 60, 20, 30, 100, 220, 320, 360],
            wet_spell: 150,
            wet_spell_days: 7,
            rain_mm_min: 2,
            rain_mm_max: 14,
            storm_chance: 250,
            cloud_chance: 250,
            fog_chance: 150,
            heat_wave_anomaly: 30,
            heat_wave_mean: 230,
            freezes: false,
            evap_base: 50,
            evap_per_deci: 2,
            balance_days: 60,
            mm_per_dm: 8,
            max_drop: 25,
        }
    }

    #[test]
    fn interpolation_hits_mid_months() {
        let t = [70, 80, 110, 140, 180, 230, 260, 260, 220, 170, 120, 80];
        assert_eq!(monthly(&t, mid_month_minute(0)), 70);
        assert_eq!(monthly(&t, mid_month_minute(6)), 260);
        // Between 15 December and 15 January.
        let v = monthly(&t, 0);
        assert!((70..=80).contains(&v), "{v}");
    }

    #[test]
    fn weather_is_a_pure_function_of_the_day() {
        let p = warm();
        let a = ClimateTable::new(&p, 7, 0, 90);
        let mut b = ClimateTable::new(&p, 7, 0, 20);
        b.ensure(91);
        for day in 20..=91 {
            assert_eq!(a.day(day), b.day(day), "day {day}");
        }
        let c = ClimateTable::new(&p, 8, 0, 90);
        assert!((0..60).any(|d| a.day(d) != c.day(d)));
    }

    #[test]
    fn seasons_rain_and_water_follow_the_preset() {
        let p = warm();
        let mut t = ClimateTable::new(&p, 1, 0, 0);
        t.ensure(365 * 3);
        let year = |m: usize| (365..730).filter(move |d| crate::time::month_day((*d % 365) as u16).0 as usize == m + 1);
        let mean = |m| year(m).map(|d| i64::from(t.day(d).mean)).sum::<i64>() / year(m).count() as i64;
        assert!(mean(0) < 110 && mean(6) > 220, "Jan {} Jul {}", mean(0), mean(6));
        let rainy = |m| year(m).filter(|d| t.day(*d).kind.wet()).count();
        assert!(rainy(11) > rainy(6) + 3, "Dec {} Jul {}", rainy(11), rainy(6));
        let drop = |m| year(m).map(|d| u32::from(t.day(d).water_drop)).sum::<u32>() / year(m).count() as u32;
        assert!(drop(8) > drop(1) + 5, "Sep {} Feb {}", drop(8), drop(1));
        // Temperature runs smoothly through the day and night.
        let cal = Calendar::new(crate::time::CalendarStart { day_of_year: 0, hour: 0 });
        let mut last = t.now(&cal, 200 * TICKS_PER_DAY).air;
        for tick in 200 * TICKS_PER_DAY + 1..203 * TICKS_PER_DAY {
            let now = t.now(&cal, tick).air;
            assert!((now - last).abs() <= 3, "jump at {tick}: {last} → {now}");
            last = now;
        }
        let noon = t.now(&cal, 200 * TICKS_PER_DAY + 720);
        let midnight = t.now(&cal, 200 * TICKS_PER_DAY);
        assert_eq!(noon.light.max(500), noon.light);
        assert!(midnight.light <= 200);
    }

    #[test]
    fn sun_and_moon() {
        let (r, s) = sun(354);
        assert!((555..=575).contains(&(s - r)), "winter day {}", s - r);
        let (r, s) = sun(171);
        assert!((890..=905).contains(&(s - r)), "summer day {}", s - r);
        let phases: Vec<u16> = (0..30).map(moon_phase).collect();
        assert!(phases.iter().any(|p| *p > 950) && phases.iter().any(|p| *p < 50));
    }
}
