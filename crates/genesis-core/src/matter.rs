//! Substances: what solid things in the world are made of
//! (`docs/design/material-culture.md`, section 4).
//!
//! A substance is described only by measured properties; nothing here
//! names a use. Each property is a range `[min, max]` in integer SI-derived
//! units, or unknown. A piece of a substance (a later step) draws its own
//! value from the range, so two flint nodules differ as they do in life.
//! Where a number comes from is kept by the pack (`genesis-pack`), not here:
//! the core needs only the values.

use crate::catalog::Range;
use serde::{Deserialize, Serialize};

/// Broad kind of a substance, used for drawing and for the observer's
/// classification. Not a rule: the physics reads the properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Family {
    Stone,
    Mineral,
    Wood,
    Plant,
    Animal,
    Earth,
    Liquid,
}

/// How a piece of the substance breaks under a blow or a bend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FractureMode {
    /// Shell-like smooth fracture with sharp edges (flint, obsidian).
    Conchoidal,
    /// Rough, uneven fracture (coarse basalt, granite).
    Irregular,
    /// Splits along planes or grain (slate, wood along the grain, bone).
    Splitting,
    /// Tears into fibres (green wood across the grain, bark, sinew).
    Fibrous,
    /// Deforms before it breaks (fresh hide, wet clay).
    Ductile,
    /// Falls apart into grains (sandstone, dry earth, chalky limestone).
    Crumbling,
    /// Has no fracture (a liquid).
    None,
}

/// Measured properties. `None`: not known yet; a rule that needs it must
/// not run on this substance until a sourced value is entered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Props {
    /// kg/m³.
    pub density: Option<Range>,
    /// Mohs scale × 10 (flint 70).
    pub hardness_mohs_x10: Option<Range>,
    /// Young's modulus, MPa.
    pub elastic_modulus: Option<Range>,
    /// Mode I fracture toughness K_IC, kPa·√m (flint about 1 800).
    pub fracture_toughness: Option<Range>,
    /// Flexural (bending) strength, kPa.
    pub flexural_strength: Option<Range>,
    /// Tensile strength, kPa.
    pub tensile_strength: Option<Range>,
    /// Thermal conductivity, mW/(m·K).
    pub thermal_conductivity: Option<Range>,
}

/// Names of the properties, in the order of [`Props`]; also their keys in
/// the pack.
pub const PROPERTY_NAMES: [&str; 7] = [
    "density",
    "hardness_mohs_x10",
    "elastic_modulus",
    "fracture_toughness",
    "flexural_strength",
    "tensile_strength",
    "thermal_conductivity",
];

/// Units of the properties, in the order of [`PROPERTY_NAMES`].
pub const PROPERTY_UNITS: [&str; 7] = ["kg/m³", "Mohs×10", "MPa", "kPa·√m", "kPa", "kPa", "mW/(m·K)"];

impl Props {
    /// The properties in the order of [`PROPERTY_NAMES`].
    pub fn all(&self) -> [Option<Range>; 7] {
        [
            self.density,
            self.hardness_mohs_x10,
            self.elastic_modulus,
            self.fracture_toughness,
            self.flexural_strength,
            self.tensile_strength,
            self.thermal_conductivity,
        ]
    }

    /// Sets a property by its name; false if there is no such property.
    pub fn set(&mut self, name: &str, value: Range) -> bool {
        let slot = match name {
            "density" => &mut self.density,
            "hardness_mohs_x10" => &mut self.hardness_mohs_x10,
            "elastic_modulus" => &mut self.elastic_modulus,
            "fracture_toughness" => &mut self.fracture_toughness,
            "flexural_strength" => &mut self.flexural_strength,
            "tensile_strength" => &mut self.tensile_strength,
            "thermal_conductivity" => &mut self.thermal_conductivity,
            _ => return false,
        };
        *slot = Some(value);
        true
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Substance {
    /// Stable id, e.g. `flint`.
    pub id: String,
    /// Name for people, in English.
    pub name: String,
    pub family: Family,
    pub fracture: FractureMode,
    /// Typical colour, sRGB.
    pub colour: [u8; 3],
    pub props: Props,
}

/// Checks that apply whatever the pack: unique ids, ranges ordered and
/// within physical limits.
pub fn validate(substances: &[Substance]) -> Result<(), String> {
    for (i, s) in substances.iter().enumerate() {
        if s.id.is_empty() || s.name.trim().is_empty() {
            return Err(format!("substance #{i}: id and name are required"));
        }
        if substances[..i].iter().any(|o| o.id == s.id) {
            return Err(format!("substance {}: id is repeated", s.id));
        }
        for (name, value) in PROPERTY_NAMES.iter().zip(s.props.all()) {
            let Some(r) = value else { continue };
            if r.min > r.max {
                return Err(format!("substance {}: {name}: min {} is above max {}", s.id, r.min, r.max));
            }
            if r.min < 0 {
                return Err(format!("substance {}: {name}: negative value {}", s.id, r.min));
            }
            if *name == "hardness_mohs_x10" && r.max > 100 {
                return Err(format!("substance {}: hardness above Mohs 10", s.id));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// Pieces of matter (design, section 5) and the stocks of a patch (6).

use crate::ids::EntityId;
use crate::rng::{self, Subsystem};

/// A hand. A child in arms takes the left one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Hand {
    Left,
    Right,
}

impl Hand {
    pub const BOTH: [Hand; 2] = [Hand::Left, Hand::Right];
}

/// A cutting edge of a piece. Natural pebbles and sticks have none; the
/// strike rule (a later step) makes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub length_mm: u16,
    pub angle_deg: u8,
    /// Radius of the edge, µm: smaller is sharper.
    pub radius_um: u16,
}

/// Where a piece is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Where {
    /// On the ground of a patch.
    Ground { x: i32, y: i32 },
    /// In a hand of a living agent.
    Held { agent: EntityId, hand: Hand },
    /// Placed on the site lattice of a patch, from spot `a` to spot `b`
    /// (`crate::site`).
    Placed { x: i32, y: i32, a: crate::site::Spot, b: crate::site::Spot },
}

/// A piece of one substance with a measured shape. Nothing names its use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// Index in the catalog's substances.
    pub substance: u16,
    pub mass_g: u32,
    /// Bounding lengths, mm, longest first.
    pub dims_mm: [u16; 3],
    pub edges: Vec<Edge>,
    /// Share of the surface still the weathered natural skin, ‰.
    pub cortex_permille: u16,
    pub wear_permille: u16,
    /// Depth of a groove cut across the piece, µm (`crate::work`).
    pub groove_um: u32,
    /// The stock it was taken from (index in the catalog's stocks), if any.
    pub from_stock: Option<u16>,
    pub at: Where,
}

/// What an agent holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hands {
    pub left: Option<EntityId>,
    pub right: Option<EntityId>,
}

impl Hands {
    pub fn get(&self, hand: Hand) -> Option<EntityId> {
        match hand {
            Hand::Left => self.left,
            Hand::Right => self.right,
        }
    }

    pub fn set(&mut self, hand: Hand, piece: Option<EntityId>) {
        match hand {
            Hand::Left => self.left = piece,
            Hand::Right => self.right = piece,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.left.is_none() && self.right.is_none()
    }
}

/// What matter of a patch differs from the untouched ground: how many
/// pieces were taken from each stock, and the pieces lying there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchMatter {
    /// (stock index, pieces taken), ascending by stock.
    pub taken: Vec<(u16, u32)>,
    /// Pieces on the ground here, ascending.
    pub pieces: Vec<EntityId>,
    /// Pieces placed on the site lattice here, ascending.
    pub placed: Vec<EntityId>,
}

impl PatchMatter {
    pub fn taken(&self, stock: u16) -> u32 {
        self.taken.iter().find(|(s, _)| *s == stock).map_or(0, |(_, n)| *n)
    }

    pub fn take(&mut self, stock: u16) {
        match self.taken.iter_mut().find(|(s, _)| *s == stock) {
            Some((_, n)) => *n += 1,
            None => {
                self.taken.push((stock, 1));
                self.taken.sort_unstable();
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.taken.is_empty() && self.pieces.is_empty() && self.placed.is_empty()
    }
}

/// Which patches hold a stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StockSite {
    /// The bed of a river or lake (a basin patch): gravel bars and banks.
    Basin,
    /// Broken ground with drops of at least `min_drop_dm` (outcrops, cliffs).
    Rugged { min_drop_dm: u8 },
    /// Patches whose plant gives shade (trees).
    Trees,
}

/// One kind of stone in a stock of pebbles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PebblePart {
    pub substance: u16,
    /// Share of the stock's pieces, ‰; the parts of a stock add up to 1000.
    pub share_permille: u16,
    /// Volume of one pebble, cm³.
    pub volume_cm3: Range,
}

/// What the pieces of a stock are like.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StockShape {
    /// Rounded stones, an ellipsoid with axes 1 : 3/4 : 1/2.
    Pebbles(Vec<PebblePart>),
    /// Straight lengths of wood.
    Sticks { substance: u16, length_mm: Range, diameter_mm: Range },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    pub id: String,
    pub site: StockSite,
    /// Pieces an untouched patch holds.
    pub per_patch: u32,
    pub shape: StockShape,
}

/// Integer cube root (the largest `r` with `r³ ≤ n`).
pub fn icbrt(n: u64) -> u64 {
    let (mut lo, mut hi) = (0u64, 2_642_245u64); // 2 642 245³ < 2⁶⁴
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if mid.saturating_mul(mid).saturating_mul(mid) <= n {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

fn draw(r: &mut rng::Stream, range: Range) -> u32 {
    rng::between(r, range.min.max(0) as u32, range.max.max(0) as u32)
}

/// Mean density of a substance, kg/m³, or 1000 if not known.
fn density(r: &mut rng::Stream, s: &Substance) -> u64 {
    u64::from(s.props.density.map_or(1000, |d| draw(r, d)))
}

/// The `n`-th piece taken from `stock` at patch `(x, y)`: a pure function
/// of the world's seed and salt, the patch, the stock and `n`.
pub fn stock_piece(
    seed: u64,
    salt: u64,
    substances: &[Substance],
    stock_index: u16,
    stock: &Stock,
    (x, y): (i32, i32),
    n: u32,
) -> Piece {
    // One key per patch and stock; `n` selects the stream.
    let key = ((x as u32 as u64) << 32 | (y as u32 as u64)) ^ (u64::from(stock_index) << 56);
    let mut r = rng::stream(seed, salt, Subsystem::Matter, key, u64::from(n));
    let (substance, mass_g, dims_mm) = match &stock.shape {
        StockShape::Pebbles(parts) => {
            let mut roll = rng::below(&mut r, 1000) as u16;
            let part = parts
                .iter()
                .find(|p| {
                    if roll < p.share_permille {
                        true
                    } else {
                        roll -= p.share_permille;
                        false
                    }
                })
                .unwrap_or(&parts[parts.len() - 1]);
            let volume_mm3 = u64::from(draw(&mut r, part.volume_cm3)) * 1000;
            let s = &substances[part.substance as usize];
            let mass_g = (volume_mm3 * density(&mut r, s) / 1_000_000) as u32;
            // V = π/6 · a · (3a/4) · (a/2) = π a³ / 16.
            let a = icbrt(volume_mm3 * 16 * 1000 / 3142).max(1);
            (part.substance, mass_g.max(1), [a as u16, (a * 3 / 4).max(1) as u16, (a / 2).max(1) as u16])
        }
        StockShape::Sticks { substance, length_mm, diameter_mm } => {
            let len = u64::from(draw(&mut r, *length_mm)).max(1);
            let d = u64::from(draw(&mut r, *diameter_mm)).max(1);
            let s = &substances[*substance as usize];
            // V = π/4 · d² · L.
            let volume_mm3 = 3142 * d * d * len / 4000;
            let mass_g = (volume_mm3 * density(&mut r, s) / 1_000_000) as u32;
            (*substance, mass_g.max(1), [len as u16, d as u16, d as u16])
        }
    };
    Piece {
        substance,
        mass_g,
        dims_mm,
        edges: Vec::new(),
        cortex_permille: 1000,
        wear_permille: 0,
        groove_um: 0,
        from_stock: Some(stock_index),
        at: Where::Ground { x, y },
    }
}

/// Checks of the stocks against the substances.
pub fn validate_stocks(stocks: &[Stock], substances: &[Substance]) -> Result<(), String> {
    for (i, st) in stocks.iter().enumerate() {
        if stocks[..i].iter().any(|o| o.id == st.id) {
            return Err(format!("stock {}: id is repeated", st.id));
        }
        let known = |s: u16| (s as usize) < substances.len();
        let ordered = |r: &Range| r.min >= 1 && r.min <= r.max;
        match &st.shape {
            StockShape::Pebbles(parts) => {
                if parts.is_empty() {
                    return Err(format!("stock {}: no parts", st.id));
                }
                let total: u32 = parts.iter().map(|p| u32::from(p.share_permille)).sum();
                if total != 1000 {
                    return Err(format!("stock {}: shares add up to {total}‰, not 1000", st.id));
                }
                for p in parts {
                    if !known(p.substance) || !ordered(&p.volume_cm3) {
                        return Err(format!("stock {}: bad part", st.id));
                    }
                }
            }
            StockShape::Sticks { substance, length_mm, diameter_mm } => {
                if !known(*substance) || !ordered(length_mm) || !ordered(diameter_mm) || length_mm.max > 65_535 {
                    return Err(format!("stock {}: bad sticks", st.id));
                }
            }
        }
    }
    Ok(())
}

/// Which stocks of `stocks` an untouched patch holds.
pub fn stocks_of(patch: &crate::terrain::Patch, catalog: &crate::catalog::Catalog) -> Vec<u16> {
    let shade = catalog.plant(patch.species).is_some_and(|p| p.shade > 0);
    let mut out = Vec::new();
    for (i, st) in catalog.stocks.iter().enumerate() {
        let here = match st.site {
            StockSite::Basin => patch.basin > 0,
            StockSite::Rugged { min_drop_dm } => patch.rugged >= min_drop_dm,
            StockSite::Trees => shade,
        };
        if here && st.per_patch > 0 {
            out.push(i as u16);
        }
    }
    out
}

/// Pieces left in `stock` at a patch whose matter is `m`.
pub fn left_in(stock: &Stock, index: u16, m: Option<&PatchMatter>) -> u32 {
    stock.per_patch.saturating_sub(m.map_or(0, |m| m.taken(index)))
}

/// Consistency of the matter in a saved state.
pub fn check_state(state: &crate::world::WorldState, substances: usize, stocks: usize) -> Result<(), &'static str> {
    for (id, p) in state.pieces.iter() {
        if usize::from(p.substance) >= substances || p.from_stock.is_some_and(|s| usize::from(s) >= stocks) {
            return Err("piece of an unknown substance or stock");
        }
        if id.0 >= state.next_entity {
            return Err("piece id beyond the next entity");
        }
        let placed = match p.at {
            Where::Ground { x, y } => state.matter.get(&(x, y)).is_some_and(|m| m.pieces.contains(&id)),
            Where::Held { agent, hand } => state.hands.get(agent).is_some_and(|h| h.get(hand) == Some(id)),
            Where::Placed { x, y, a, b } => {
                crate::site::fits(p, a, b) && state.matter.get(&(x, y)).is_some_and(|m| m.placed.contains(&id))
            }
        };
        if !placed {
            return Err("piece is not where it says it is");
        }
    }
    for (agent, h) in state.hands.iter() {
        if h.is_empty() || !state.body.contains(agent) {
            return Err("hands of a missing agent, or empty hands stored");
        }
        for hand in Hand::BOTH {
            if let Some(p) = h.get(hand)
                && state.pieces.get(p).map(|p| p.at) != Some(Where::Held { agent, hand })
            {
                return Err("held piece is not held");
            }
        }
    }
    for ((x, y), m) in &state.matter {
        if m.is_empty() || m.taken.iter().any(|(s, _)| usize::from(*s) >= stocks) {
            return Err("empty or unknown patch matter stored");
        }
        if m.pieces.windows(2).any(|w| w[0] >= w[1])
            || m.pieces.iter().any(|p| state.pieces.get(*p).map(|p| p.at) != Some(Where::Ground { x: *x, y: *y }))
        {
            return Err("pieces on a patch do not match");
        }
        let placed_here = |p: &EntityId| matches!(state.pieces.get(*p).map(|p| p.at), Some(Where::Placed { x: px, y: py, .. }) if (px, py) == (*x, *y));
        if m.placed.windows(2).any(|w| w[0] >= w[1]) || !m.placed.iter().all(placed_here) {
            return Err("placed pieces on a patch do not match");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stone(id: &str) -> Substance {
        Substance {
            id: id.into(),
            name: id.into(),
            family: Family::Stone,
            fracture: FractureMode::Conchoidal,
            colour: [0, 0, 0],
            props: Props::default(),
        }
    }

    #[test]
    fn ids_must_be_unique() {
        assert!(validate(&[stone("a"), stone("b")]).is_ok());
        assert_eq!(validate(&[stone("a"), stone("a")]).unwrap_err(), "substance a: id is repeated");
    }

    #[test]
    fn ranges_are_checked() {
        let mut s = stone("a");
        assert!(s.props.set("density", Range { min: 2700, max: 2600 }));
        assert!(validate(&[s.clone()]).unwrap_err().contains("min 2700 is above max 2600"));
        s.props.density = None;
        s.props.set("hardness_mohs_x10", Range { min: 70, max: 110 });
        assert!(validate(&[s]).unwrap_err().contains("Mohs 10"));
        assert!(!stone("a").props.set("colour", Range { min: 0, max: 0 }));
    }
}
