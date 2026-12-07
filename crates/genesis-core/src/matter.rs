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
