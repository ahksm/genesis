//! Striking stone on stone: flake detachment, coarse level
//! (`docs/design/material-culture.md`, section 8.1).
//!
//! What is sourced: flake size grows with the exterior platform angle
//! (EPA) and the platform depth (PD), and at a given PD a larger EPA gives
//! thinner, longer flakes; blows harder than needed do not change the
//! flake; hammer mass and speed change whether a flake comes off, not its
//! size (Dibble & Pelcin 1995; Li et al. 2023). Feather terminations come
//! at a mean EPA of 41.8°, hinges at 61.5°, overshoots at 76.7° (Dibble &
//! Whittaker 1981, in Li et al. 2023); the boundaries here are the
//! midpoints. The energy needed scales with the fracture energy
//! G = K_IC² / E of the substance and the area that breaks.
//!
//! What is ASSUMED (registry numbers, to be fitted when the original data
//! are at hand): the volume factor `matter.flake_k_milli` of
//! V = k · PT³ · tan(EPA) with PT = PD · sin(EPA); the factor
//! `matter.fracture_factor` between the fracture energy of the new
//! surface and the energy of the blow that is needed (most of a blow is
//! lost); the swing speed and the aiming error of a body; the shape and
//! sharpness of the new edges.

use crate::matter::{Edge, FractureMode, Piece, Substance, icbrt};
use crate::rng::{self, Stream};
use serde::{Deserialize, Serialize};

/// sin of whole degrees 0..=90, × 10 000.
pub const SIN_X10K: [u32; 91] = [
    0, 175, 349, 523, 698, 872, 1045, 1219, 1392, 1564, 1736, 1908, 2079, 2250, 2419, 2588, 2756, 2924, 3090, 3256,
    3420, 3584, 3746, 3907, 4067, 4226, 4384, 4540, 4695, 4848, 5000, 5150, 5299, 5446, 5592, 5736, 5878, 6018, 6157,
    6293, 6428, 6561, 6691, 6820, 6947, 7071, 7193, 7314, 7431, 7547, 7660, 7771, 7880, 7986, 8090, 8192, 8290, 8387,
    8480, 8572, 8660, 8746, 8829, 8910, 8988, 9063, 9135, 9205, 9272, 9336, 9397, 9455, 9511, 9563, 9613, 9659, 9703,
    9744, 9781, 9816, 9848, 9877, 9903, 9925, 9945, 9962, 9976, 9986, 9994, 9998, 10000,
];
/// tan of whole degrees 0..=89, × 10 000.
pub const TAN_X10K: [u32; 90] = [
    0, 175, 349, 524, 699, 875, 1051, 1228, 1405, 1584, 1763, 1944, 2126, 2309, 2493, 2679, 2867, 3057, 3249, 3443,
    3640, 3839, 4040, 4245, 4452, 4663, 4877, 5095, 5317, 5543, 5774, 6009, 6249, 6494, 6745, 7002, 7265, 7536, 7813,
    8098, 8391, 8693, 9004, 9325, 9657, 10000, 10355, 10724, 11106, 11504, 11918, 12349, 12799, 13270, 13764, 14281,
    14826, 15399, 16003, 16643, 17321, 18040, 18807, 19626, 20503, 21445, 22460, 23559, 24751, 26051, 27475, 29042,
    30777, 32709, 34874, 37321, 40108, 43315, 47046, 51446, 56713, 63138, 71154, 81443, 95144, 114301, 143007, 190811,
    286363, 572900,
];

/// Mean EPA of feather, hinge and overshoot terminations (Dibble &
/// Whittaker 1981, as reported by Li et al. 2023), degrees.
pub const TERMINATION_MEAN_EPA: [u32; 3] = [42, 62, 77];
/// Below this landed EPA a flake ends in a feather (midpoint of 41.8° and 61.5°).
pub const HINGE_FROM_DEG: u32 = 52;
/// From this landed EPA on, an overshoot (midpoint of 61.5° and 76.7°).
pub const OVERSHOOT_FROM_DEG: u32 = 69;
/// No flake comes off a platform at this angle or above: the blow meets a
/// face, not an edge.
pub const NO_FLAKE_FROM_DEG: u32 = 90;

/// Numbers of the rule, from the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct KnapNumbers {
    /// k × 1000 in V = k · PT³ · tan(EPA).
    pub flake_k_milli: u32,
    /// Blow energy needed per unit of fracture energy of the new surface.
    pub fracture_factor: u32,
    /// Speed of a full swing of an adult's hand, mm/s.
    pub swing_mm_s: u32,
    /// Largest aiming error of the angle, degrees, and of the depth, ‰.
    pub error_deg: u32,
    pub error_pd_permille: u32,
}

/// What the striker means to do. The core adds the aiming error.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blow {
    /// Exterior platform angle aimed at, degrees.
    pub epa_deg: u8,
    /// Platform depth aimed at: distance of the blow from the edge, 0.1 mm.
    pub pd_dmm: u16,
    /// Strength of the swing, ‰ of a full one.
    pub force_permille: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Termination {
    Feather,
    Hinge,
    Overshoot,
}

/// What a blow did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A property the rule needs is unknown for one of the substances.
    Unknown,
    /// The struck piece does not break like stone (wood, hide, clay…).
    NotBrittle,
    /// The blow met a face (EPA at or above 90°) or landed too deep in the
    /// piece: it only bruised the platform.
    Bruised,
    /// Too weak to detach the flake it would have made.
    TooWeak { needed_uj: u64, blow_uj: u64 },
    /// A flake came off. `flake.at` is the core's place; the caller moves it.
    Flake { flake: Piece, termination: Termination, core: Piece, epa_deg: u32, pd_um: u64 },
}

fn mid(r: Option<crate::catalog::Range>) -> Option<u64> {
    r.map(|r| (i64::from(r.min) + i64::from(r.max)).max(0) as u64 / 2)
}

fn sin(deg: u32) -> u64 {
    u64::from(SIN_X10K[deg.min(90) as usize])
}

fn tan(deg: u32) -> u64 {
    u64::from(TAN_X10K[deg.min(89) as usize])
}

/// Energy of a blow, µJ: ½ m v² with `mass_g` and `speed_mm_s`.
pub fn blow_energy_uj(mass_g: u32, speed_mm_s: u32) -> u64 {
    u64::from(mass_g) * u64::from(speed_mm_s) * u64::from(speed_mm_s) / 2_000
}

/// Volume of the flake a platform gives, mm³, for a landed EPA (degrees)
/// and PD (µm).
pub fn flake_volume_mm3(epa_deg: u32, pd_um: u64, k_milli: u32) -> u64 {
    let pt_um = pd_um * sin(epa_deg) / 10_000;
    // k/1000 · PT³ · tan / 10⁴, µm³ → mm³ (/10⁹).
    let v_um3 = u128::from(pt_um).pow(3) * u128::from(tan(epa_deg)) * u128::from(k_milli) / 10_000_000;
    (v_um3 / 1_000_000_000) as u64
}

/// One blow of `hammer` on `core`, landing at `epa_deg` and `pd_um` (the
/// aim with its error already added), at `speed_mm_s`. Pure: the random
/// draws (shape of the new edges) come from `r`.
#[allow(clippy::too_many_arguments)]
pub fn strike(
    hammer: &Piece,
    core: &Piece,
    substances: &[Substance],
    epa_deg: u32,
    pd_um: u64,
    speed_mm_s: u32,
    n: &KnapNumbers,
    r: &mut Stream,
) -> Outcome {
    let s = &substances[usize::from(core.substance)];
    let brittle = matches!(s.fracture, FractureMode::Conchoidal | FractureMode::Irregular);
    if !brittle {
        return Outcome::NotBrittle;
    }
    let (Some(k_ic), Some(e), Some(rho)) =
        (mid(s.props.fracture_toughness), mid(s.props.elastic_modulus), mid(s.props.density))
    else {
        return Outcome::Unknown;
    };
    // A platform deeper than half the thinnest side breaks the piece
    // through, not a flake off it: here only a bruise.
    let thin_um = u64::from(core.dims_mm[2]) * 1000;
    if epa_deg >= NO_FLAKE_FROM_DEG || pd_um == 0 || pd_um * 2 > thin_um {
        return Outcome::Bruised;
    }
    let v_mm3 = flake_volume_mm3(epa_deg, pd_um, n.flake_k_milli).max(1);
    let mut mass_g = (v_mm3 * rho / 1_000_000).max(1) as u32;
    let termination = if epa_deg < HINGE_FROM_DEG {
        Termination::Feather
    } else if epa_deg < OVERSHOOT_FROM_DEG {
        Termination::Hinge
    } else {
        Termination::Overshoot
    };
    if termination == Termination::Hinge {
        // A hinge stops short: assumed 60 % of the full flake.
        mass_g = (mass_g * 6 / 10).max(1);
    }
    if mass_g >= core.mass_g {
        return Outcome::Bruised;
    }
    // Fracture energy G = K_IC² / E: kPa·√m and MPa give J/m² = µJ/mm².
    let g = k_ic * k_ic / e.max(1);
    let pt_um = (pd_um * sin(epa_deg) / 10_000).max(1);
    let area_mm2 = v_mm3 * 1000 / pt_um;
    let needed_uj = g * area_mm2 * u64::from(n.fracture_factor);
    let blow_uj = blow_energy_uj(hammer.mass_g, speed_mm_s);
    if blow_uj < needed_uj {
        return Outcome::TooWeak { needed_uj, blow_uj };
    }
    // Shape: thickness PT; length / width grows with EPA (tan / 2, 1–3).
    let thick_mm = (pt_um / 1000).max(1);
    let elong_x100 = (tan(epa_deg) / 200).clamp(100, 300);
    let width_mm = isqrt(area_mm2 * 100 / elong_x100).max(1);
    let length_mm = (width_mm * elong_x100 / 100).max(1);
    let (angle, radius) = match s.fracture {
        FractureMode::Conchoidal => ((15, 45), (1, 5)),
        _ => ((35, 70), (20, 80)),
    };
    let edge = |r: &mut Stream, length_mm: u64| Edge {
        length_mm: length_mm.min(65_535) as u16,
        angle_deg: rng::between(r, angle.0, angle.1) as u8,
        radius_um: rng::between(r, radius.0, radius.1) as u16,
    };
    let mut dims = [length_mm, width_mm, thick_mm];
    dims.sort_unstable_by(|a, b| b.cmp(a));
    let flake = Piece {
        substance: core.substance,
        mass_g,
        dims_mm: dims.map(|d| d.min(65_535) as u16),
        edges: vec![edge(r, length_mm), edge(r, length_mm)],
        cortex_permille: 0,
        wear_permille: 0,
        groove_um: 0,
        from_stock: None,
        at: core.at,
    };
    // The core: lighter, smaller by the cube root of the mass left, less
    // cortex (assumed 100 ‰ a removal), and a new edge where the scar
    // meets the platform, at the landed angle.
    let left = core.mass_g - mass_g;
    let scale_x1000 = icbrt(u64::from(left) * 1_000_000_000 / u64::from(core.mass_g.max(1)));
    let mut c = core.clone();
    c.mass_g = left;
    c.dims_mm = core.dims_mm.map(|d| (u64::from(d) * scale_x1000 / 1000).max(1) as u16);
    c.cortex_permille = core.cortex_permille.saturating_sub(100);
    let mut scar = edge(r, width_mm);
    scar.angle_deg = epa_deg.min(89) as u8;
    c.edges.push(scar);
    if c.edges.len() > 4 {
        // Keep the four sharpest edges.
        c.edges.sort_by_key(|e| (e.radius_um, e.angle_deg));
        c.edges.truncate(4);
    }
    Outcome::Flake { flake, termination, core: c, epa_deg, pd_um }
}

/// Integer square root.
pub fn isqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    // Newton's method from above: integers only.
    let mut x = n;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Where the blow lands: the aim plus the body's error, drawn from `r`.
pub fn landed(blow: &Blow, n: &KnapNumbers, r: &mut Stream) -> (u32, u64) {
    let err = n.error_deg;
    let epa = (u32::from(blow.epa_deg) + rng::below(r, 2 * err + 1)).saturating_sub(err);
    let pd_um = u64::from(blow.pd_dmm) * 100;
    let e = n.error_pd_permille;
    let factor = 1000 + u64::from(rng::below(r, 2 * e + 1)) - u64::from(e);
    (epa, pd_um * factor / 1000)
}
