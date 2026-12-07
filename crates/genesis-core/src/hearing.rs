//! Hearing: what an agent's ears catch of the sounds around it.
//!
//! Sounds are not stored: every source is derived from the hashed state
//! of the world when the observation is made (who moved in the last tick,
//! which young child cries, whether a thunderstorm is going on, where the
//! water is), so a world reloaded from its state hears exactly what the
//! running one would. The level of a source at the ear comes from the
//! signal grid (`signal::sound`: spreading, air absorption, forest).
//!
//! The ear then decides what it catches:
//! - a band's level must reach the absolute threshold of hearing
//!   (ISO 389-7), raised by age (ISO 7029) and by illness;
//! - and the masked threshold set by the background noise: the noise's
//!   spectrum level plus the critical ratio of the band (Fletcher's
//!   critical band; Hawkins & Stevens 1950);
//! - asleep, a sound must also be loud enough to wake (arousal
//!   thresholds, Bruck); a child's cry wakes at a lower level.
//!
//! What is caught comes with a coarse kind (only when it is clearly above
//! the threshold: otherwise «something»), its level, and a bearing whose
//! error grows as the sound sinks toward the noise. Never the maker.
//!
//! Integer arithmetic only. Every number has its source here and in
//! `docs/living-world.md` («Слух»).

use crate::chunk::{CHUNK, ChunkPos, pack2};
use crate::life::Sex;
use crate::obs::SoundKind;
use crate::rng::{Subsystem, below, stream};
use crate::signal::Db10;
use crate::signal::sound::Band;
use crate::world::Pos;

// ---------------------------------------------------------------------------
// The ear.

/// Absolute threshold of hearing of young adults with normal hearing,
/// free field, frontal incidence, `Db10`, by octave band (63 Hz … 8 kHz).
/// Source: ISO 389-7:2005, Table 1 (reference threshold of hearing under
/// free-field listening conditions): 37.5, 22.1, 11.4, 4.4, 2.4, −1.3,
/// −5.4, 12.6 dB.
pub const HEAR_ZERO: [Db10; 8] = [375, 221, 114, 44, 24, -13, -54, 126];

/// Age-related hearing loss (presbycusis), median of an otologically
/// normal population: H = α·(Y − 18)² dB for age Y in years. α in units
/// of 0.0001 dB/year², by octave band (63 Hz takes the 125 Hz value).
/// Source: ISO 7029:2000, Table 1 (50th percentile), men and women.
/// ISO 7029 covers 18–70 years; older ages extrapolate the same formula
/// (up to [`PRESBY_AGE_MAX`]).
pub const PRESBY_MALE: [i64; 8] = [30, 30, 30, 35, 40, 70, 160, 220];
pub const PRESBY_FEMALE: [i64; 8] = [30, 30, 30, 35, 40, 60, 90, 150];
/// Age at which presbycusis begins in ISO 7029, years.
pub const PRESBY_FROM: u32 = 18;
/// Ages beyond this count as this (the formula is a fit to 70 years).
pub const PRESBY_AGE_MAX: u32 = 90;

/// Loss of hearing at the worst of an illness, `Db10`, scaled by its
/// severity (‰). An estimate: a cold or a fever with catarrh blocks the
/// Eustachian tube and fills the middle ear; otitis media with effusion
/// gives a conductive loss of about 25 dB on average (Fria, Cantekin,
/// Eichler 1985, Arch. Otolaryngol. 111:10). Illness in the world has no
/// ear of its own, so every illness counts by its severity.
pub const ILL_LOSS: Db10 = 250;

/// Critical ratio by octave band, `Db10`: how far a tone must stand above
/// the spectrum level (per Hz) of a broadband noise to be heard in it.
/// Source: Hawkins & Stevens 1950, «The masking of pure tones and of
/// speech by white noise», JASA 22:6, Fig. 3 (read off the curve: about
/// 17 dB up to 500 Hz, 18 at 1 kHz, 21 at 2 kHz, 25 at 4 kHz, 29 at
/// 8 kHz).
pub const CRITICAL_RATIO: [Db10; 8] = [170, 170, 170, 170, 180, 210, 250, 290];

/// The background's overall level spread evenly over 5 kHz of bandwidth:
/// its spectrum level is the overall level minus 10·log10(5000) = 37 dB.
/// A simplification (natural noise has more energy low down, which makes
/// mid-frequency sounds easier to hear than this says).
pub const NOISE_BANDWIDTH: Db10 = 370;

/// How far above its threshold a sound must be to be told apart by kind;
/// closer to the threshold it is only «something». After Gygi, Kidd &
/// Watson 2004 (JASA 115:1252): environmental sounds are identified
/// reliably some 5–10 dB above their detection threshold. 6 dB taken.
pub const CLASSIFY_MARGIN: Db10 = 60;

/// Asleep, a sound must also reach this level to wake an adult, `Db10`.
/// Bruck & Ball 2007 (Human Factors 49:585): most sober young adults woke
/// to alarm signals at 55 dBA or less at the pillow.
pub const AROUSAL_ADULT: Db10 = 550;
/// …and a child or teenager (below [`AROUSAL_CHILD_BELOW`] years), who
/// sleeps far deeper: in Bruck 1999 (Fire Safety Journal 32:369) most
/// children 6–17 slept through an 89 dBA alarm. 80 dB taken.
pub const AROUSAL_CHILD: Db10 = 800;
pub const AROUSAL_CHILD_BELOW: u32 = 16;
/// A child's cry wakes at a lower level than a neutral sound: meaningful
/// sounds wake more readily (Oswald, Taylor & Treisman 1960, Brain
/// 83:440, one's own name), and mothers wake to their own infant's cry
/// (Formby 1967, Dev. Med. Child Neurol. 9:293). An estimate: 30 dB.
pub const AROUSAL_CRY: Db10 = 300;

/// Error of the bearing to a sound, degrees (standard deviation): about
/// 8° for a clear broadband sound around the head (Makous & Middlebrooks
/// 1990, JASA 87:2188: 2° ahead, up to 20° to the sides), unchanged down
/// to about 9 dB above the masked threshold and rising steeply below it
/// (Lorenzi, Gatehouse & Lever 1999, JASA 105:1810). Linear from
/// [`BEARING_SD_CLEAR`] at [`BEARING_CLEAR_AT`] above the threshold to
/// [`BEARING_SD_NOISY`] at the threshold (an estimate of the shape).
pub const BEARING_SD_CLEAR: u32 = 8;
pub const BEARING_SD_NOISY: u32 = 45;
pub const BEARING_CLEAR_AT: Db10 = 90;

/// At most this many sounds in one observation (the loudest).
pub const HEARD_MAX: usize = 8;

// ---------------------------------------------------------------------------
// Sources.

/// Footsteps of a walking adult at 1 m, `Db10`, in the 2 kHz band. An
/// estimate: footsteps on hard ground are commonly measured at 50–60 dBA
/// at 1 m (indoor footfall measurements; outdoors on dry ground and
/// litter much the same).
pub const STEP_LEVEL: Db10 = 550;
/// Soft ground (forest litter, snow) muffles steps, `Db10` (estimate).
pub const STEP_SOFT: Db10 = -100;
/// Wading splashes, `Db10` (estimate).
pub const STEP_WADE: Db10 = 50;
/// A small body (under half an adult's size) treads lighter, `Db10`
/// (estimate).
pub const STEP_SMALL: Db10 = -60;
/// Running is louder, `Db10` (estimate; nobody runs yet: a hook).
pub const STEP_RUN: Db10 = 60;

/// A crying child at 1 m, `Db10`, in the 1 kHz band. Infant cries have
/// their fundamental at 250–700 Hz with strong harmonics above. The level
/// is an estimate anchored on the vocal efforts of ISO 9921:2003, Table
/// A.1 (A-weighted speech level at 1 m: «loud» 72 dB, «very loud» 78 dB,
/// «shout» 84 dB): a full cry is taken as «very loud», 78 dB. No measured
/// level of infant cries at a stated distance was found for this issue
/// (TODO: a source).
pub const CRY_LEVEL: Db10 = 780;

/// A thunderclap at 1 m (as from a point), `Db10`, in the 125 Hz band:
/// about 100 dB at 100 m and 80 dB at 1 km. An estimate after acoustic
/// measurements of thunder (Holmes, Brook, Krehbiel & McCrory 1971, JGR
/// 76:2106: peak spectral energy at 50–250 Hz).
pub const THUNDER_LEVEL: Db10 = 1400;
/// During a thunderstorm, the chance per tick that thunder cracks from a
/// strike somewhere in a given chunk (64 × 64 patches, 23 km²), ‰. An
/// estimate: a thunderstorm gives a few flashes per minute over an area
/// of some tens of km².
pub const THUNDER_PER_TICK: u32 = 300;

const _: () = {
    assert!(BEARING_SD_NOISY > BEARING_SD_CLEAR);
    assert!(BEARING_CLEAR_AT > 0);
    assert!(PRESBY_AGE_MAX > PRESBY_FROM);
};

// ---------------------------------------------------------------------------
// The ear of one listener.

/// The thresholds of one listener now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ear {
    /// Absolute threshold by band, `Db10`.
    pub zero: [Db10; 8],
    /// Asleep: what it takes to wake (neutral sounds, a cry); `None` awake.
    pub arousal: Option<(Db10, Db10)>,
}

impl Ear {
    /// The ear of a listener of `age` whole years and `sex`, with an
    /// illness of `ill` ‰ severity (0 when well), asleep or not.
    pub fn of(age: u32, sex: Sex, ill: u16, asleep: bool) -> Ear {
        let alpha = match sex {
            Sex::Male => &PRESBY_MALE,
            Sex::Female => &PRESBY_FEMALE,
        };
        let years = i64::from(age.min(PRESBY_AGE_MAX).saturating_sub(PRESBY_FROM));
        let ill = ILL_LOSS * Db10::from(ill.min(1000)) / 1000;
        let mut zero = HEAR_ZERO;
        for (z, a) in zero.iter_mut().zip(alpha) {
            // α [0.0001 dB/yr²] · years² → tenths of a dB: / 1000.
            *z += (a * years * years / 1000) as Db10 + ill;
        }
        let arousal = asleep.then(|| {
            let neutral = if age < AROUSAL_CHILD_BELOW { AROUSAL_CHILD } else { AROUSAL_ADULT };
            (neutral, AROUSAL_CRY)
        });
        Ear { zero, arousal }
    }

    /// The lowest level at which an awake ear catches a sound in `band` in a
    /// background of `noise`, `Db10` (what it is told apart by).
    pub fn awake_need(&self, band: Band, noise: Db10) -> Db10 {
        self.zero[band.index()].max(masked(noise, band))
    }

    /// The lowest level at which a sound of `kind` in `band` is caught in a
    /// background of `noise`, `Db10`: asleep, also loud enough to wake.
    pub fn need(&self, band: Band, kind: SoundKind, noise: Db10) -> Db10 {
        let mut need = self.awake_need(band, noise);
        if let Some((neutral, cry)) = self.arousal {
            need = need.max(if kind == SoundKind::CryLike { cry } else { neutral });
        }
        need
    }
}

/// The masked threshold of a band in a broadband background of `noise`
/// (overall level), `Db10`.
pub fn masked(noise: Db10, band: Band) -> Db10 {
    noise - NOISE_BANDWIDTH + CRITICAL_RATIO[band.index()]
}

/// The kind as heard: the true kind once the sound is clearly above what
/// the ear needs, «something» below that.
pub fn kind_heard(kind: SoundKind, level: Db10, need: Db10) -> SoundKind {
    if level >= need + CLASSIFY_MARGIN { kind } else { SoundKind::Unknown }
}

/// Standard deviation of the bearing error, degrees, for a sound `margin`
/// above what the ear needs.
pub fn bearing_sd(margin: Db10) -> u32 {
    if margin >= BEARING_CLEAR_AT {
        return BEARING_SD_CLEAR;
    }
    let m = margin.max(0) as u32;
    let span = BEARING_SD_NOISY - BEARING_SD_CLEAR;
    BEARING_SD_NOISY - span * m / BEARING_CLEAR_AT as u32
}

/// The bearing as heard: the true one moved by an error drawn uniformly
/// within ±√3·sd (the uniform law with that standard deviation). Draws
/// from the listener's hearing stream of this tick; `nth` tells the sounds
/// of one observation apart.
pub fn blur(seed: u64, salt: u64, listener: u64, tick: u64, nth: u32, bearing: u16, margin: Db10) -> u16 {
    let half = bearing_sd(margin) * 1732 / 1000;
    let mut rng = stream(seed, salt, Subsystem::Hearing, listener, (tick << 9) | u64::from(nth) << 1);
    let err = below(&mut rng, 2 * half + 1) as i32 - half as i32;
    (i32::from(bearing) + err).rem_euclid(360) as u16
}

/// Footsteps of a body that moved, at 1 m, `Db10`.
pub fn step_level(soft: bool, wading: bool, small: bool, running: bool) -> Db10 {
    let mut l = STEP_LEVEL;
    if soft {
        l += STEP_SOFT;
    }
    if wading {
        l += STEP_WADE;
    }
    if small {
        l += STEP_SMALL;
    }
    if running {
        l += STEP_RUN;
    }
    l
}

/// Where thunder cracks this tick in a chunk during a thunderstorm, if it
/// does.
pub fn thunder(seed: u64, salt: u64, chunk: ChunkPos, tick: u64) -> Option<Pos> {
    let mut rng = stream(seed, salt, Subsystem::Hearing, pack2(chunk.cx, chunk.cy), (tick << 9) | 1);
    if below(&mut rng, 1000) >= THUNDER_PER_TICK {
        return None;
    }
    let (x, y) = (below(&mut rng, CHUNK as u32) as i32, below(&mut rng, CHUNK as u32) as i32);
    Some(Pos { x: chunk.cx * CHUNK + x, y: chunk.cy * CHUNK + y })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn young_ear_is_iso_389_7_and_age_raises_high_bands_most() {
        let young = Ear::of(18, Sex::Male, 0, false);
        assert_eq!(young.zero, HEAR_ZERO);
        let old = Ear::of(70, Sex::Male, 0, false);
        // ISO 7029, men, 70 years, 4 kHz: 0.016 · 52² = 43.3 dB.
        assert_eq!(old.zero[6] - HEAR_ZERO[6], 432);
        // 1 kHz: 0.004 · 52² = 10.8 dB.
        assert_eq!(old.zero[4] - HEAR_ZERO[4], 108);
        let woman = Ear::of(70, Sex::Female, 0, false);
        assert!(woman.zero[6] < old.zero[6]);
        // Illness at full severity: +25 dB everywhere.
        let ill = Ear::of(18, Sex::Female, 1000, false);
        assert_eq!(ill.zero[4], HEAR_ZERO[4] + ILL_LOSS);
    }

    #[test]
    fn masking_and_sleep() {
        let ear = Ear::of(30, Sex::Female, 0, false);
        // Quiet night (25 dB): the absolute threshold rules at 1 kHz? The
        // masked threshold is 25 − 37 + 18 = 6 dB, above 2.4 + age.
        assert_eq!(ear.need(Band::Hz1k, SoundKind::Steps, 250), 60);
        // Rain (45 dB): 26 dB.
        assert_eq!(ear.need(Band::Hz1k, SoundKind::CryLike, 450), 260);
        let asleep = Ear::of(30, Sex::Female, 0, true);
        assert_eq!(asleep.need(Band::Hz2k, SoundKind::Steps, 250), AROUSAL_ADULT);
        assert_eq!(asleep.need(Band::Hz1k, SoundKind::CryLike, 250), AROUSAL_CRY);
        let child = Ear::of(8, Sex::Male, 0, true);
        assert_eq!(child.need(Band::Hz125, SoundKind::Boom, 250), AROUSAL_CHILD);
    }

    #[test]
    fn kind_and_bearing_error() {
        assert_eq!(kind_heard(SoundKind::CryLike, 300, 250), SoundKind::Unknown);
        assert_eq!(kind_heard(SoundKind::CryLike, 310, 250), SoundKind::CryLike);
        assert_eq!(bearing_sd(200), BEARING_SD_CLEAR);
        assert_eq!(bearing_sd(0), BEARING_SD_NOISY);
        assert_eq!(bearing_sd(-50), BEARING_SD_NOISY);
        let (mut near, mut far) = (0u32, 0u32);
        for t in 0..400 {
            let clear = blur(1, 0, 7, t, 0, 90, 200);
            let noisy = blur(1, 0, 7, t, 0, 90, 0);
            assert!(clear.abs_diff(90) <= 14 && noisy.abs_diff(90) <= 78);
            near += u32::from(clear.abs_diff(90));
            far += u32::from(noisy.abs_diff(90));
        }
        assert!(far > 3 * near);
        assert_eq!(blur(1, 0, 7, 5, 0, 90, 0), blur(1, 0, 7, 5, 0, 90, 0));
    }

    #[test]
    fn steps_and_thunder() {
        assert_eq!(step_level(false, false, false, false), STEP_LEVEL);
        assert!(step_level(true, false, false, false) < STEP_LEVEL);
        assert!(step_level(false, false, false, true) > STEP_LEVEL);
        let chunk = ChunkPos { cx: -1, cy: 2 };
        let claps: Vec<Pos> = (0..1000).filter_map(|t| thunder(3, 0, chunk, t)).collect();
        assert!((250..350).contains(&claps.len()), "{}", claps.len());
        for p in claps {
            assert!((-64..0).contains(&p.x) && (128..192).contains(&p.y));
        }
    }
}
