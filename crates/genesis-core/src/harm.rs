//! What others can perceive of a body's harm (rules v13): a limp, a body
//! lying still, a wound, signs of illness, moaning, a fall, a death. Only
//! what a human eye or ear makes out at that distance is given; who it is
//! is the observer's inference (`AgentObs.id` stays the stand-in for
//! recognition until mind v1's step 5).
//!
//! Distances follow `crate::sight` (Johnson criteria for a 1′ eye) and
//! `crate::hearing` (levels at 1 m, spreading and masking):
//!
//! - a **limp** is the gait of a body walking on a wound. Gait is an action
//!   of the whole body: it is told at the recognition level of a standing
//!   person ([`GAIT_RANGE_CM`], about 320 m), and only while it walks.
//!   Its grade is the wound's severity now (how much the step favours the
//!   leg).
//! - a **wound**, a **flushed face, vomiting or shivering**, someone
//!   **eating** or **being given a bite** are small details: they are made
//!   out where food items are, on one's own patch and the eight beside
//!   (`sight::BESIDE`: within the minute of a tick the observer is as close
//!   as an action takes it).
//! - **moaning** is a voice: a body in pain at or above [`MOAN_PAIN`] moans
//!   while awake, a sound of [`MOAN_LEVEL`] at 1 m in the 500 Hz band heard
//!   through the hearing rules (`SoundKind::Voice`). The observer knows who
//!   moans only when it also sees the one moaning.
//! - a **fall** (a new injury) is a gross movement: seen wherever the one
//!   falling is seen.
//! - a **death** is seen as a body lying, by the sight rules of a lying
//!   adult (`Observation::deaths_seen`), in the tick after it.

use crate::sight::{HUMAN_CM, RECOGNISE_X10, range_cm};
use crate::signal::Db10;

/// Range at which a limp is told, cm: the recognition range of a standing
/// adult (4 cycles across 0.75 m for a 1′ eye: Johnson 1958; see
/// `crate::sight`). Recognising an action from the movement of the whole
/// body is taken to need as much detail as recognising the figure.
pub const GAIT_RANGE_CM: i64 = range_cm(HUMAN_CM, RECOGNISE_X10);

/// Pain, ‰, from which a body moans while awake: the lower bound of
/// «moderate» pain on a 0–10 rating (5 of 10), the cut point between mild
/// and moderate pain found for cancer pain by its interference with
/// function (Serlin, Mendoza, Nakamura, Edwards & Cleeland 1995, Pain
/// 61:277–284: mild 1–4, moderate 5–6, severe 7–10). Pain behaviour scales
/// count moaning as a sign of such pain (e.g. the PAINAD scale, Warden,
/// Hurley & Volicer 2003); where on the scale moaning starts was not found
/// measured, so the cut point is taken.
pub const MOAN_PAIN: u16 = 500;

/// Level of a moan at 1 m, `Db10` (A-weighted, 500 Hz band): the «normal»
/// vocal effort of ISO 9921:2003, Table A.1 (60 dB at 1 m; «relaxed» 54,
/// «raised» 66), the same table the cry's level is anchored on
/// (`hearing::CRY_LEVEL`). A moan is a voiced sound with most energy in
/// the band of the voice's fundamental and first formant.
pub const MOAN_LEVEL: Db10 = 600;

/// Whether a body in `pain` (‰) moans now.
pub fn moans(pain: u16, asleep: bool) -> bool {
    !asleep && pain >= MOAN_PAIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limp_is_told_at_about_three_hundred_metres() {
        assert_eq!(GAIT_RANGE_CM, 32_228);
        assert!(moans(500, false) && !moans(499, false) && !moans(900, true));
    }
}
