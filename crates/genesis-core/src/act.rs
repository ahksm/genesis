//! Handling acts as others see them, and practice of the hand
//! (`docs/design/material-culture.md`, sections 12.1, 12.3 and 12.4).
//!
//! **Acts.** What an agent did with matter in a tick (strike, cut, break,
//! place) is kept until the next one, with what came of it. Others on the
//! same patch who are awake see it the next tick: the kind of handling,
//! the substances of the pieces as the eye tells them, the visible result,
//! and for a blow its angle and depth with the watcher's error. The
//! intended aim is never shown: only where the blow landed, as seen.
//!
//! **Practice.** The aiming error of a blow falls with the number of blows
//! struck, by a hyperbolic learning curve (Mazur & Hastie 1978):
//! `error = floor + (novice − floor) · H / (H + n)`, with `H` the blows
//! that halve the excess error. Novice error, floor and `H` are registry
//! numbers, assumed until fitted to knapping-skill data.

use crate::rng::{self, Stream};
use serde::{Deserialize, Serialize};

/// No substance (a place has no target).
pub const NONE: u16 = u16::MAX;

/// Kinds of handling that others can see. Part of the stored format: only
/// append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ActKind {
    Strike,
    Cut,
    Break,
    Place,
}

/// What came of it, as one can see. Part of the stored format: only append.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActResult {
    /// Nothing to see.
    Nothing,
    /// A flake came off.
    Flake,
    /// The cut went deeper.
    Grooved,
    /// A part was cut off.
    CutThrough,
    /// The stick broke in two.
    Broke,
    /// The placed piece stayed.
    Stayed,
    /// The placed piece fell.
    Fell,
}

/// One act, kept in the state until the agent's next act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handling {
    pub tick: u64,
    pub kind: ActKind,
    /// Substance of the piece in the acting hand.
    pub tool: u16,
    /// Substance of the piece handled ([`NONE`] for a place).
    pub target: u16,
    /// Mass of the piece handled (of the placed piece for a place), g.
    pub target_g: u32,
    /// Where a blow landed: exterior platform angle, degrees, and platform
    /// depth, 0.1 mm (zero for other acts).
    pub epa_deg: u8,
    pub pd_dmm: u16,
    pub result: ActResult,
}

/// An act of another as seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActObs {
    pub kind: ActKind,
    pub tool: u16,
    pub target: u16,
    /// Mass of the piece handled, g, as its size tells.
    pub target_g: u32,
    /// A blow's angle and depth as the watcher judged them (None for other
    /// acts).
    pub blow: Option<(u8, u16)>,
    pub result: ActResult,
}

/// Numbers of seeing acts and of practice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActNumbers {
    /// Largest error of a watcher's judgement of a blow's angle, degrees.
    pub see_error_deg: u32,
    /// Largest error of a watcher's judgement of a blow's depth, ‰.
    pub see_error_pd_permille: u32,
    /// Aiming error left after unlimited practice, ‰ of the novice error.
    pub skill_floor_permille: u32,
    /// Blows that halve the excess error over the floor.
    pub skill_half_blows: u32,
}

/// The act as a watcher sees it; `r` is the watcher's draw.
pub fn seen(act: &Handling, n: &ActNumbers, r: &mut Stream) -> ActObs {
    let blow = (act.kind == ActKind::Strike).then(|| {
        let e = n.see_error_deg;
        let epa = (u32::from(act.epa_deg) + rng::below(r, 2 * e + 1)).saturating_sub(e).min(180) as u8;
        let p = n.see_error_pd_permille;
        let factor = 1000 + rng::below(r, 2 * p + 1) - p;
        let pd = (u32::from(act.pd_dmm) * factor / 1000).min(u32::from(u16::MAX)) as u16;
        (epa, pd)
    });
    ActObs { kind: act.kind, tool: act.tool, target: act.target, target_g: act.target_g, blow, result: act.result }
}

/// A novice's error scaled by practice: `blows` struck so far.
pub fn practised(novice: u32, blows: u32, n: &ActNumbers) -> u32 {
    let floor = novice * n.skill_floor_permille / 1000;
    let h = u64::from(n.skill_half_blows);
    let excess = u64::from(novice - floor) * h / (h + u64::from(blows)).max(1);
    floor + excess as u32
}
