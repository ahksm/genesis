//! Every number of the signal grid, in one place, with its unit and its
//! source. Nothing else in `signal/` holds a tuning constant: the named
//! number registry (issue #15) can make these overridable later without
//! hunting through the code.
//!
//! Units used throughout:
//! - sound levels are `Db10`: tenths of a decibel (re 20 µPa);
//! - distances in metres or centimetres, as the name says;
//! - shares in ‰ (per mille);
//! - odour and smoke in plume units (`u32`, relative: a source's strength
//!   is chosen by its emitter, see [`PUFF_FULL`]).

/// Tenths of a decibel.
pub type Db10 = i32;

/// Side of a patch, centimetres (75 m: `chunk.rs`).
pub const PATCH_CM: i64 = 7_500;

/// Distance between a source and a listener on the same patch, metres:
/// the mean distance between two uniform points in a square of side `a`
/// is 0.5214 · a (a known result of geometric probability), 0.5214 · 75 m
/// ≈ 39 m. Used as the floor of every source-to-listener distance.
pub const NEAR_M: i64 = 39;

// ---------------------------------------------------------------------------
// Sound.

/// Octave bands of the tables below, Hz: 63, 125, 250, 500, 1k, 2k, 4k, 8k.
pub const BAND_HZ: [u32; 8] = [63, 125, 250, 500, 1_000, 2_000, 4_000, 8_000];

/// Temperatures of the rows of [`AIR_ABSORPTION`], deci-°C.
pub const AIR_ROWS_T: [i32; 6] = [-100, 0, 100, 200, 300, 400];

/// Atmospheric absorption α, hundredths of a dB per km, by row
/// (temperature, see [`AIR_ROWS_T`]) and octave band (see [`BAND_HZ`]).
/// Rows 0..6 at 70 % relative humidity, rows 6..12 at 95 % (fog, rain).
///
/// Source: ISO 9613-1:1993, equations (3)–(5) (pure-tone absorption by
/// oxygen and nitrogen relaxation and classical absorption) at 101.325 kPa,
/// evaluated at the nominal octave mid-frequencies. The 10 °C / 70 % row
/// agrees with ISO 9613-2:1996, Table 2 (0.1, 0.4, 1.0, 1.9, 3.7, 9.7,
/// 32.8, 117 dB/km). Humidity is not modelled by the climate yet: 70 % is
/// the ISO 9613-2 reference, 95 % stands for fog and rain.
pub const AIR_ABSORPTION: [[u32; 8]; 12] = [
    [15, 33, 82, 264, 919, 2790, 5870, 8645],  // -10 °C, 70 %
    [15, 39, 76, 160, 464, 1621, 5596, 15445], // 0 °C, 70 %
    [12, 41, 104, 192, 366, 970, 3306, 11838], // 10 °C, 70 %
    [9, 33, 112, 279, 498, 904, 2309, 7763],   // 20 °C, 70 %
    [7, 25, 95, 312, 741, 1277, 2318, 5995],   // 30 °C, 70 %
    [5, 19, 74, 276, 866, 1921, 3224, 6101],   // 40 °C, 70 %
    [13, 30, 64, 183, 631, 2176, 6032, 11288], // -10 °C, 95 %
    [12, 36, 76, 143, 350, 1146, 4116, 13496], // 0 °C, 95 %
    [9, 33, 97, 202, 354, 793, 2472, 8898],    // 10 °C, 95 %
    [7, 26, 92, 267, 537, 915, 1988, 6098],    // 20 °C, 95 %
    [5, 19, 73, 260, 725, 1402, 2382, 5303],   // 30 °C, 95 %
    [4, 14, 56, 213, 738, 1942, 3584, 6246],   // 40 °C, 95 %
];

/// Extra attenuation by dense foliage, `Db10` per 100 m of path through
/// it, by octave band.
///
/// Source: ISO 9613-2:1996, Annex A, Table A.1: 0.02, 0.03, 0.04, 0.05,
/// 0.06, 0.08, 0.09, 0.12 dB/m for a path of 20–200 m through foliage.
pub const FOREST_PER_100M: [Db10; 8] = [20, 30, 40, 50, 60, 80, 90, 120];

/// Path through foliage beyond which no more is counted, metres
/// (ISO 9613-2, Annex A: "for distances over 200 m, use the value for
/// 200 m").
pub const FOREST_MAX_PATH_M: i64 = 200;

/// Sources farther than this are not computed at all, patches (4.8 km).
/// A shout of 90 dB at 1 m falls to about 16 dB there by spreading alone,
/// below the quietest natural background ([`AMBIENT_QUIET`]).
pub const SOUND_MAX_RANGE: i32 = 64;

/// Background of a still, dry night far from water, `Db10`.
/// Source: natural ambient levels of 20–30 dBA in quiet rural and
/// wilderness areas (US National Park Service natural sounds monitoring,
/// e.g. Lynch, Joyce, Fristrup 2011, Landscape Ecology 26:1297, L90 often
/// below 25 dBA). The lower end is taken.
pub const AMBIENT_QUIET: Db10 = 200;

/// Wind noise on open ground: `WIND_NOISE_BASE` + `WIND_NOISE_SLOPE` per
/// m/s of wind, `Db10`. An estimate from background regressions used in
/// wind-farm assessment (ETSU-R-97, 1996: rural background L90 rising by
/// about 1.5–3 dB per m/s), slope taken at 2.5 dB per m/s.
pub const WIND_NOISE_BASE: Db10 = 200;
pub const WIND_NOISE_SLOPE: Db10 = 25;
/// Extra wind noise in a forest (leaves rustle), `Db10`. Estimate after
/// Bolin 2009, «Prediction method for wind-induced vegetation noise»,
/// Acta Acustica united with Acustica 95 (vegetation noise grows with wind and
/// foliage; a few dB above open ground at the same wind).
pub const FOREST_WIND_EXTRA: Db10 = 50;

/// Rain on the ground and leaves, `Db10`: light to moderate rain is
/// commonly measured at 40–50 dBA outdoors, a downpour louder. Estimates
/// (no single source; to be checked when weather gets a sound table).
pub const RAIN_NOISE: Db10 = 450;
pub const STORM_NOISE: Db10 = 600;

/// Noise of open water at [`NEAR_M`], `Db10`: a small stream or lapping
/// water is 50–60 dB within a few metres (an estimate), which falls to
/// about 40 dB at a patch's mean distance by spherical spreading.
/// The world has no flowing rivers yet, so every unfrozen water patch
/// counts (TODO: flowing water louder, still lakes quieter, with
/// hydrology).
pub const WATER_NOISE: Db10 = 400;
/// Water patches within this many patches are heard as background.
pub const WATER_NOISE_RADIUS: i32 = 2;

/// A source is heard by the raw query of the grid (`heard_at`) only if
/// its level is at least this far above the background. 0 dB is the plain
/// rule; the ear of the agents (`crate::hearing`, #47) uses critical
/// ratios per band instead.
pub const MASK_MARGIN: Db10 = 0;

// ---------------------------------------------------------------------------
// Wind. The climate has no wind yet: this is a stand-in derived from the
// weather of the day (TODO: the climate module should own wind, #45 plan).

/// Prevailing wind direction (where it blows FROM), degrees clockwise from
/// north: westerlies of the mid-latitudes (the calendar's day length is
/// that of about 42° N, `climate.rs`).
pub const WIND_PREVAILING_FROM: i32 = 270;
/// Swing of the direction with passing weather systems, ± degrees, and
/// their spacing, minutes (synoptic systems pass every 3–5 days).
pub const WIND_SYNOPTIC_SWING: i64 = 150;
pub const WIND_SYNOPTIC_SPACING: i64 = 3 * 1440;
/// Swing of the direction over hours (local veering), ± degrees, and its
/// spacing, minutes.
pub const WIND_LOCAL_SWING: i64 = 40;
pub const WIND_LOCAL_SPACING: i64 = 180;
/// Gusts: ± ‰ of the speed, spacing in minutes.
pub const WIND_GUST: i64 = 250;
pub const WIND_GUST_SPACING: i64 = 30;
/// Mean wind at 2 m by weather of the day, cm/s: Clear, Cloudy, Rain,
/// Storm (between showers), Snow, Fog, Heat. Estimates: mean surface wind
/// over land is 3–5 m/s (Global Wind Atlas, 10 m), less near the ground;
/// fog forms only in near-calm air; a heat wave sits under a high with
/// light winds.
pub const WIND_BY_WEATHER: [u32; 7] = [250, 350, 450, 500, 350, 80, 180];
/// Wind during a thunderstorm squall, cm/s (Beaufort 6–7).
pub const WIND_STORM: u32 = 1_200;
/// Night wind, ‰ of the day's: the ground layer decouples at night and the
/// surface wind drops (a well-known diurnal cycle of surface wind).
pub const WIND_NIGHT: u32 = 600;

// ---------------------------------------------------------------------------
// Odour and smoke plumes.

/// Odour kinds. The order is the kind index; only append.
///
/// `chem_loss` is breakdown in air, ‰ per tick, from the lifetime against
/// OH radicals (Atkinson & Arey 2003, Chem. Rev. 103:4605): flower terpenes
/// such as limonene live about 50 min (≈ 20 ‰/min); the others live hours
/// to days, so a minute changes nothing and the loss is 0.
pub const ODOURS: [OdourSpec; 6] = [
    OdourSpec { id: "smoke", name: "дым", chem_loss: 0, visible: true },
    OdourSpec { id: "rot", name: "гниль", chem_loss: 0, visible: false },
    OdourSpec { id: "ripe_fruit", name: "спелые плоды", chem_loss: 0, visible: false },
    OdourSpec { id: "blood", name: "кровь", chem_loss: 0, visible: false },
    OdourSpec { id: "animal", name: "зверь", chem_loss: 0, visible: false },
    OdourSpec { id: "flower", name: "цветы", chem_loss: 20, visible: false },
];

/// One odour kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OdourSpec {
    pub id: &'static str,
    /// Name for people, in Russian.
    pub name: &'static str,
    /// Breakdown in air, ‰ per tick.
    pub chem_loss: u16,
    /// Also seen (smoke): sight (#46) reads it as haze.
    pub visible: bool,
}

/// Loss from the ground layer by vertical mixing, ‰ per tick. From the
/// vertical spread of a plume in neutral air (Briggs 1973, «Diffusion estimation for small
/// emissions», ATDL 79; Pasquill class D: σz = 0.06 x (1 + 0.0015 x)^-1/2): at 3 m/s the ground concentration
/// of a puff 5–10 minutes old falls by 45–90 ‰ per minute as σz grows.
/// TODO: scale with wind speed and stability.
pub const VERTICAL_LOSS: u16 = 80;

/// Lateral (turbulent) diffusion, ‰ of a patch's content that goes to each
/// of its four neighbours per tick: α = K·dt/dx² with K ≈ 8.7 m²/s, which
/// gives the lateral spread of a plume in neutral air (Briggs 1973, class
/// D: σy ≈ 76 m at 1 km, reached in 333 s at 3 m/s: K = σy²/2t), dt = 60 s,
/// dx = 75 m. Stable while 4α < 1000.
pub const DIFFUSION: u16 = 93;

/// Intermittency of a plume: odour arrives in puffs with gaps between
/// them, and the share of time it is there falls far from the source
/// (Reddy, Murthy, Vergassola 2022, Annu. Rev. Condens. Matter Phys.
/// 13:191; also Celani, Villermaux, Vergassola 2014, PRX 4:041015). A
/// patch whose mean is at least `PUFF_FULL` units has odour all the time;
/// below it, the share of ticks with a puff is mean/`PUFF_FULL`, but never
/// below `PUFF_MIN` ‰. Inside a puff the reading is mean/share, so the
/// mean over time is kept.
pub const PUFF_FULL: u32 = 4_096;
pub const PUFF_MIN: u32 = 30;

/// Side of a plume tile, patches (a chunk holds whole tiles).
pub const TILE: i32 = 16;

// ---------------------------------------------------------------------------
// Light.

/// Light from point sources (fire later) falls as 1/d² (inverse-square
/// law); sources are given in candela, the result is in millilux. Daylight
/// stays `Now::light` (‰ of a clear day). Occlusion is sight's job (#46).
pub const LIGHT_MAX_RANGE: i32 = 32;

const _: () = {
    assert!(4 * DIFFUSION < 1000);
    assert!((VERTICAL_LOSS as u32) < 1000);
    assert!(crate::chunk::CHUNK % TILE == 0);
    assert!(PUFF_MIN > 0 && PUFF_MIN <= 1000);
};
