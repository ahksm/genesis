//! Cutting and breaking (`docs/design/material-culture.md`, sections 8.2
//! and 8.3), on integers only.
//!
//! **Cut.** Each tick of cutting deepens a groove across the target by a
//! rate set by the sharpest edge of the tool. Up to an edge angle of about
//! 70° the angle barely changes cutting time, and above it cutting gets
//! sharply worse: Key, Proffitt, Stefani & Lycett 2016 (500 handaxes,
//! cutting time on cardboard, rope and neoprene; the threshold is
//! approximate and they report no slope). The rule keeps that shape: full
//! rate up to `angle_limit_deg`, falling to nothing at 90°. A blunter edge
//! (larger radius) cuts slower in proportion. The groove goes through when
//! it is as deep as the piece is thick; the piece then parts in two. Edges
//! dull with use. The base rate, the sharp radius, the linear fall above
//! the limit and the wear are **assumed** registry numbers.
//!
//! **Break.** A stick bent over the knee breaks when the bending moment
//! of the hands, F · span / 4 (three-point bending), reaches the modulus of
//! rupture times the section modulus of a round stick, π d³ / 32. The
//! modulus of rupture is the substance's measured flexural strength; the
//! force and span of the hands are **assumed** registry numbers.

use crate::matter::{Edge, Family, Piece, Substance};
use serde::Serialize;

/// Numbers of the rule, from the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct WorkNumbers {
    /// Groove depth one tick of cutting adds with a sharp edge, µm.
    pub cut_um_per_tick: u32,
    /// Edge radius at or below which an edge counts as sharp, µm.
    pub sharp_um: u32,
    /// Edge angle up to which the angle does not slow cutting, degrees.
    pub angle_limit_deg: u32,
    /// Chance in ‰ that a tick of cutting blunts the edge by 1 µm.
    pub wear_permille: u32,
    /// Force an adult bends a stick with, N.
    pub break_force_n: u32,
    /// Longest span between the hands when bending, mm.
    pub break_span_mm: u32,
}

/// The sharpest edge of a piece: the smallest radius, then the smallest
/// angle.
pub fn sharpest(p: &Piece) -> Option<Edge> {
    p.edges.iter().copied().min_by_key(|e| (e.radius_um, e.angle_deg))
}

/// What an edge can cut: wood, plant and animal matter, not stone.
pub fn cuttable(s: &Substance) -> bool {
    matches!(s.family, Family::Wood | Family::Plant | Family::Animal)
}

/// Groove depth one tick of cutting with `edge` adds, µm.
pub fn cut_rate_um(edge: &Edge, n: &WorkNumbers) -> u32 {
    let angle = u32::from(edge.angle_deg);
    let limit = n.angle_limit_deg.min(89);
    let angle_permille = if angle <= limit { 1000 } else { 1000 * 90u32.saturating_sub(angle) / (90 - limit) };
    let radius = u32::from(edge.radius_um).max(1);
    let sharp = u64::from(n.cut_um_per_tick) * u64::from(n.sharp_um.max(1)) / u64::from(radius.max(n.sharp_um.max(1)));
    (sharp * u64::from(angle_permille) / 1000) as u32
}

/// Thickness a groove must reach to part the piece, µm: its smallest side.
pub fn through_um(p: &Piece) -> u32 {
    u32::from(p.dims_mm[2]) * 1000
}

/// Parts a piece across its longest side at `at_permille` of it: the first
/// part keeps the piece's place and history, the second is new (no stock).
/// Mass goes by length. A groove is gone once the piece has parted.
pub fn split(p: &Piece, at_permille: u32) -> (Piece, Piece) {
    let at = at_permille.clamp(1, 999);
    let len = u32::from(p.dims_mm[0]);
    let a_len = (len * at / 1000).max(1);
    let b_len = len.saturating_sub(a_len).max(1);
    let a_mass = ((u64::from(p.mass_g) * u64::from(at) / 1000) as u32).clamp(1, p.mass_g.saturating_sub(1).max(1));
    let b_mass = p.mass_g.saturating_sub(a_mass).max(1);
    let shape = |l: u32| {
        let mut d = [l.min(65_535) as u16, p.dims_mm[1], p.dims_mm[2]];
        d.sort_unstable_by(|x, y| y.cmp(x));
        d
    };
    let mut a = p.clone();
    a.mass_g = a_mass;
    a.dims_mm = shape(a_len);
    a.groove_um = 0;
    let mut b = a.clone();
    b.mass_g = b_mass;
    b.dims_mm = shape(b_len);
    b.from_stock = None;
    (a, b)
}

/// What bending a piece does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bend {
    /// The substance has no measured flexural strength, or is not wood.
    Unknown,
    /// The hands' moment is short of the one the stick takes, N·mm.
    Holds {
        needed_nmm: u64,
        applied_nmm: u64,
    },
    Breaks,
}

/// Whether hands with `force_n` over `span_mm` break `p` over the knee.
pub fn bend(p: &Piece, substances: &[Substance], force_n: u32, span_mm: u32) -> Bend {
    let s = &substances[usize::from(p.substance)];
    let (Some(mor), Family::Wood) = (s.props.flexural_strength, s.family) else { return Bend::Unknown };
    let mor_kpa = (i64::from(mor.min) + i64::from(mor.max)).max(0) as u64 / 2;
    let d = u64::from(p.dims_mm[1].max(p.dims_mm[2]));
    // π d³ / 32 with π as 3142 / 1000.
    let z_mm3 = 3142 * d * d * d / 32_000;
    let needed_nmm = mor_kpa * z_mm3 / 1000;
    let span = u64::from(span_mm.min(u32::from(p.dims_mm[0])));
    let applied_nmm = u64::from(force_n) * span / 4;
    if applied_nmm >= needed_nmm { Bend::Breaks } else { Bend::Holds { needed_nmm, applied_nmm } }
}

/// A digging stick (section 8.5): a piece of wood at least `min_mm` long.
/// Its point and lever are not modelled yet.
pub fn digging_stick(p: &Piece, substances: &[Substance], min_mm: u32) -> bool {
    substances.get(usize::from(p.substance)).is_some_and(|s| s.family == Family::Wood)
        && p.dims_mm.iter().map(|d| u32::from(*d)).max().unwrap_or(0) >= min_mm
}

/// Chance in ‰ that one tick of `Eat` gets a plant food: the species'
/// rate times the registry factor; for a dug food without a stick, times
/// `dig_bare_permille` as well (the species' rate is a stick's).
pub fn gather_permille(food: &crate::catalog::FoodProps, factor: u32, dig_bare_permille: u32, stick: bool) -> u32 {
    let g = u32::from(food.gather) * factor / 1000;
    if food.dug && !stick { g * dig_bare_permille / 1000 } else { g }
}
