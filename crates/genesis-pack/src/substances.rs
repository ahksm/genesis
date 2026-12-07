//! The substances table of a pack (`substances.json`), with where every
//! number comes from (`docs/design/material-culture.md`, section 4).
//!
//! The core gets only the values ([`genesis_core::matter::Substance`]); the
//! provenance stays here, for people and for the lab listing.

use crate::{PackError, err, parse_json};
use genesis_core::catalog::Range;
use genesis_core::matter::{
    self, Family, FractureMode, PROPERTY_NAMES, PROPERTY_UNITS, PebblePart, Props, Stock, StockShape, StockSite,
    Substance,
};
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
    /// Loose matter of untouched patches.
    pub stocks: Vec<Stock>,
    /// Per stock: what its numbers rest on (sources, and what is assumed).
    pub stock_basis: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableJson {
    #[serde(default)]
    #[allow(dead_code)]
    about: String,
    references: BTreeMap<String, String>,
    substances: Vec<SubstanceJson>,
    #[serde(default)]
    stocks: Vec<StockJson>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StockJson {
    id: String,
    site: SiteJson,
    #[serde(default)]
    min_drop_dm: Option<u8>,
    per_patch: u32,
    /// What the numbers rest on, in words; "ASSUMED" for placeholders.
    basis: String,
    /// Source keys the basis cites.
    src: Vec<String>,
    #[serde(default)]
    pebbles: Option<Vec<PebbleJson>>,
    #[serde(default)]
    sticks: Option<SticksJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SiteJson {
    Basin,
    Rugged,
    Trees,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PebbleJson {
    substance: String,
    share_permille: u16,
    volume_cm3: [i32; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SticksJson {
    substance: String,
    length_mm: [i32; 2],
    diameter_mm: [i32; 2],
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

    let mut stocks = Vec::new();
    let mut stock_basis = Vec::new();
    for st in &json.stocks {
        let fail = |m: String| err(file, format!("stock {}: {m}", st.id));
        let index = |id: &str| -> Result<u16, PackError> {
            let i =
                substances.iter().position(|s| s.id == id).ok_or_else(|| fail(format!("unknown substance «{id}»")))?;
            if substances[i].props.density.is_none() {
                return Err(fail(format!("substance «{id}» has no density, so its pieces have no mass")));
            }
            Ok(i as u16)
        };
        if st.basis.trim().is_empty() {
            return Err(fail("basis must say what the numbers rest on".into()));
        }
        if let Some(k) = st.src.iter().find(|k| !json.references.contains_key(*k)) {
            return Err(fail(format!("source «{k}» is not in references")));
        }
        let site = match (&st.site, st.min_drop_dm) {
            (SiteJson::Basin, None) => StockSite::Basin,
            (SiteJson::Trees, None) => StockSite::Trees,
            (SiteJson::Rugged, Some(d)) => StockSite::Rugged { min_drop_dm: d },
            (SiteJson::Rugged, None) => return Err(fail("a rugged site needs min_drop_dm".into())),
            (_, Some(_)) => return Err(fail("min_drop_dm is only for a rugged site".into())),
        };
        let range = |r: [i32; 2]| Range { min: r[0], max: r[1] };
        let shape = match (&st.pebbles, &st.sticks) {
            (Some(parts), None) => StockShape::Pebbles(
                parts
                    .iter()
                    .map(|p| {
                        Ok(PebblePart {
                            substance: index(&p.substance)?,
                            share_permille: p.share_permille,
                            volume_cm3: range(p.volume_cm3),
                        })
                    })
                    .collect::<Result<_, PackError>>()?,
            ),
            (None, Some(s)) => StockShape::Sticks {
                substance: index(&s.substance)?,
                length_mm: range(s.length_mm),
                diameter_mm: range(s.diameter_mm),
            },
            _ => return Err(fail("give exactly one of pebbles and sticks".into())),
        };
        stocks.push(Stock { id: st.id.clone(), site, per_patch: st.per_patch, shape });
        stock_basis.push(st.basis.clone());
    }
    matter::validate_stocks(&stocks, &substances).map_err(|m| err(file, m))?;

    let mut used: Vec<&String> = provenance.iter().flatten().map(|p| &p.source).collect();
    used.extend(json.stocks.iter().flat_map(|s| &s.src));
    if let Some(unused) = json.references.keys().find(|k| !used.contains(k)) {
        return Err(err(file, format!("reference «{unused}» is not used by any value")));
    }
    Ok(SubstanceTable { substances, provenance, references: json.references, stocks, stock_basis })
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
        if !self.stocks.is_empty() {
            out.push_str("\nStocks of untouched patches\n");
        }
        for (st, basis) in self.stocks.iter().zip(&self.stock_basis) {
            out.push_str(&format!("{} ({:?}, {} pieces a patch)\n", st.id, st.site, st.per_patch));
            match &st.shape {
                StockShape::Pebbles(parts) => {
                    for p in parts {
                        let s = &self.substances[p.substance as usize];
                        out.push_str(&format!(
                            "  {:<22} {:>4}‰  {}–{} cm³\n",
                            s.id, p.share_permille, p.volume_cm3.min, p.volume_cm3.max
                        ));
                    }
                }
                StockShape::Sticks { substance, length_mm, diameter_mm } => {
                    let s = &self.substances[*substance as usize];
                    out.push_str(&format!(
                        "  {:<22} length {}–{} mm, diameter {}–{} mm\n",
                        s.id, length_mm.min, length_mm.max, diameter_mm.min, diameter_mm.max
                    ));
                }
            }
            out.push_str(&format!("  basis: {basis}\n"));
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
