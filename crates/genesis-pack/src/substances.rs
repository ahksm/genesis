//! The substances table of a pack (`substances.json`), with where every
//! number comes from (`docs/design/material-culture.md`, section 4).
//!
//! The core gets only the values ([`genesis_core::matter::Substance`]); the
//! provenance stays here, for people and for the lab listing.

use crate::{PackError, err, parse_json};
use genesis_core::catalog::Range;
use genesis_core::matter::{self, Family, FractureMode, PROPERTY_NAMES, PROPERTY_UNITS, Props, Substance};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Where one property value of one substance comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub property: &'static str,
    /// Key into [`SubstanceTable::references`].
    pub source: String,
    /// The value was measured on a related material, named here.
    pub analogue: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubstanceTable {
    pub substances: Vec<Substance>,
    /// Per substance, in the same order: the source of every known value.
    pub provenance: Vec<Vec<Provenance>>,
    /// Source key → full citation.
    pub references: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableJson {
    #[serde(default)]
    #[allow(dead_code)]
    about: String,
    references: BTreeMap<String, String>,
    substances: Vec<SubstanceJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubstanceJson {
    id: String,
    name: String,
    family: FamilyJson,
    fracture: FractureJson,
    colour: String,
    props: BTreeMap<String, ValueJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ValueJson {
    value: [i32; 2],
    src: String,
    #[serde(default)]
    analogue: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum FamilyJson {
    Stone,
    Mineral,
    Wood,
    Plant,
    Animal,
    Earth,
    Liquid,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum FractureJson {
    Conchoidal,
    Irregular,
    Splitting,
    Fibrous,
    Ductile,
    Crumbling,
    None,
}

fn colour(s: &str) -> Result<[u8; 3], String> {
    let hex = s.strip_prefix('#').filter(|h| h.len() == 6).ok_or_else(|| format!("colour «{s}» must be #rrggbb"))?;
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| format!("colour «{s}» must be #rrggbb"));
    Ok([byte(0)?, byte(2)?, byte(4)?])
}

/// Parses and checks a substances table.
pub fn parse(file: &str, text: &str) -> Result<SubstanceTable, PackError> {
    let json: TableJson = parse_json(file, text)?;
    let mut substances = Vec::new();
    let mut provenance = Vec::new();
    for s in json.substances {
        let id = s.id.clone();
        let fail = |m: String| err(file, format!("substance {id}: {m}"));
        let mut props = Props::default();
        let mut from = Vec::new();
        for (key, v) in s.props {
            let Some(&property) = PROPERTY_NAMES.iter().find(|n| **n == key) else {
                return Err(fail(format!("unknown property «{key}» (known: {})", PROPERTY_NAMES.join(", "))));
            };
            if !json.references.contains_key(&v.src) {
                return Err(fail(format!("{key}: source «{}» is not in references", v.src)));
            }
            if v.analogue.as_deref().is_some_and(|a| a.trim().is_empty()) {
                return Err(fail(format!("{key}: analogue must name the material")));
            }
            props.set(property, Range { min: v.value[0], max: v.value[1] });
            from.push(Provenance { property, source: v.src, analogue: v.analogue });
        }
        // Keep the order of the core's property list.
        from.sort_by_key(|p| PROPERTY_NAMES.iter().position(|n| *n == p.property));
        substances.push(Substance {
            id: s.id,
            name: s.name,
            family: match s.family {
                FamilyJson::Stone => Family::Stone,
                FamilyJson::Mineral => Family::Mineral,
                FamilyJson::Wood => Family::Wood,
                FamilyJson::Plant => Family::Plant,
                FamilyJson::Animal => Family::Animal,
                FamilyJson::Earth => Family::Earth,
                FamilyJson::Liquid => Family::Liquid,
            },
            fracture: match s.fracture {
                FractureJson::Conchoidal => FractureMode::Conchoidal,
                FractureJson::Irregular => FractureMode::Irregular,
                FractureJson::Splitting => FractureMode::Splitting,
                FractureJson::Fibrous => FractureMode::Fibrous,
                FractureJson::Ductile => FractureMode::Ductile,
                FractureJson::Crumbling => FractureMode::Crumbling,
                FractureJson::None => FractureMode::None,
            },
            colour: colour(&s.colour).map_err(fail)?,
            props,
        });
        provenance.push(from);
    }
    matter::validate(&substances).map_err(|m| err(file, m))?;
    let used: Vec<&String> = provenance.iter().flatten().map(|p| &p.source).collect();
    if let Some(unused) = json.references.keys().find(|k| !used.contains(k)) {
        return Err(err(file, format!("reference «{unused}» is not used by any value")));
    }
    Ok(SubstanceTable { substances, provenance, references: json.references })
}

impl SubstanceTable {
    /// A plain-text table for people: every substance, every property,
    /// its value and its source; unknown values shown as "—".
    pub fn listing(&self) -> String {
        let mut out = String::new();
        for (s, from) in self.substances.iter().zip(&self.provenance) {
            out.push_str(&format!("{} ({}; {:?}, {:?} fracture)\n", s.name, s.id, s.family, s.fracture));
            for ((name, unit), value) in PROPERTY_NAMES.iter().zip(PROPERTY_UNITS).zip(s.props.all()) {
                match (value, from.iter().find(|p| p.property == *name)) {
                    (Some(r), Some(p)) => {
                        let v = if r.min == r.max { r.min.to_string() } else { format!("{}–{}", r.min, r.max) };
                        let analogue = p.analogue.as_ref().map(|a| format!(", analogue: {a}")).unwrap_or_default();
                        out.push_str(&format!("  {name:<22} {v:>13} {unit:<9} [{}{analogue}]\n", p.source));
                    }
                    _ => out.push_str(&format!("  {name:<22} {:>13} {unit}\n", "—")),
                }
            }
        }
        out.push_str("\nReferences\n");
        for (k, v) in &self.references {
            out.push_str(&format!("  [{k}] {v}\n"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(props: &str) -> String {
        format!(
            r##"{{"references": {{"a": "A 2020"}}, "substances": [{{"id": "x", "name": "X", "family": "stone",
                "fracture": "conchoidal", "colour": "#102030", "props": {{{props}}}}}]}}"##
        )
    }

    #[test]
    fn the_base_table_parses_with_a_source_for_every_value() {
        let t = crate::base_substances();
        assert!(t.substances.len() >= 20);
        for (s, from) in t.substances.iter().zip(&t.provenance) {
            let known = s.props.all().iter().filter(|v| v.is_some()).count();
            assert_eq!(known, from.len(), "{}", s.id);
        }
        let flint = t.substances.iter().find(|s| s.id == "flint").unwrap();
        assert_eq!(flint.props.fracture_toughness, Some(Range { min: 1710, max: 1850 }));
        assert!(t.listing().contains("[nickel2022]"));
    }

    #[test]
    fn a_value_needs_a_known_source() {
        assert!(parse("s.json", &one(r#""density": {"value": [1, 2], "src": "a"}"#)).is_ok());
        let e = parse("s.json", &one(r#""density": {"value": [1, 2], "src": "b"}"#)).unwrap_err();
        assert_eq!(e.message, "substance x: density: source «b» is not in references");
        let e = parse("s.json", &one(r#""colourfulness": {"value": [1, 2], "src": "a"}"#)).unwrap_err();
        assert!(e.message.contains("unknown property «colourfulness»"));
    }

    #[test]
    fn unused_references_and_bad_colours_are_errors() {
        let e = parse("s.json", &one("")).unwrap_err();
        assert_eq!(e.message, "reference «a» is not used by any value");
        let bad = one(r#""density": {"value": [1, 2], "src": "a"}"#).replace("#102030", "red");
        assert!(parse("s.json", &bad).unwrap_err().message.contains("must be #rrggbb"));
    }
}
