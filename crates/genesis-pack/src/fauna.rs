//! Animals of an Earth pack: step 1 of `docs/design/animals-v1.md`.
//!
//! Two parts:
//! - [`FaunaCells`]: what the ground of each 1.2 km cell (16 × 16 patches)
//!   offers animals: land and water, land cover shares, rocky ground,
//!   height, distance to water, and the PHYLACINE range cell it lies in.
//!   The Earth pack builder writes it beside the pack (`fauna-cells.bin`),
//!   tied to the pack by its hash.
//! - [`Model`]: how many animals of each species a cell holds, expected
//!   from the species table (`packs/earth-lower-omo/animals.json`) and the
//!   cell, by the density laws of `docs/research/03-animals.md` §4.
//!
//! This is a description of the world for the page and, later, the
//! starting state of animal populations; the world's rules do not read it
//! yet, so it may use floating point.

pub mod pop;
pub mod world;

use crate::PackError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// File of the cells, beside `index.bin` and `tiles.bin`.
pub const CELLS_FILE: &str = "fauna-cells.bin";
/// Format of that file.
pub const CELLS_FORMAT: &str = "genesis.fauna-cells.v1";
/// Patches per side of a cell: 16 × 75 m = 1.2 km, a quarter of a tile.
pub const CELL_PATCHES: i32 = 16;
/// Area of a cell, km².
pub const CELL_KM2: f64 = 1.44;
/// No PHYLACINE range cell.
pub const NO_RANGE: u8 = u8::MAX;
/// A patch whose largest step between 25 m samples is at least this, dm,
/// counts as rocky ground (4 m in 25 m: a slope of about 16 %, outcrops and
/// hillsides). Set by hand; the class of rock-dwellers (klipspringer,
/// hyraxes) is what it is for.
pub const ROCK_STEP_DM: i32 = 40;

/// What the ground of one cell offers animals. Shares are in patches of
/// the 256 of the cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    /// Patches of land (not water).
    pub land: u16,
    /// Patches of water: lakes and rivers.
    pub water: u16,
    /// Land patches by WorldCover class: tree cover (10).
    pub tree: u16,
    /// Shrubland (20).
    pub shrub: u16,
    /// Grassland, cropland, moss (30, 40, 100: no fields in the wild Earth).
    pub grass: u16,
    /// Bare or sparse, built-up, snow (60, 50, 70).
    pub bare: u16,
    /// Herbaceous wetland, mangrove, open water not deep enough to be a
    /// water patch (90, 95, 80).
    pub wet: u16,
    /// Land patches of rocky ground ([`ROCK_STEP_DM`]).
    pub rock: u16,
    /// Mean height of the land (of the water if there is no land), m.
    pub elevation_m: i16,
    /// Distance from this cell to the nearest cell with water, 0.1 km (0:
    /// water in the cell).
    pub water_km10: u16,
    /// The PHYLACINE cell the centre lies in (index into the table's
    /// `cells`), or [`NO_RANGE`].
    pub range: u8,
}

impl Cell {
    /// Distance to water, km.
    pub fn water_km(&self) -> f64 {
        f64::from(self.water_km10) / 10.0
    }

    /// Share of the cell that is land.
    pub fn land_share(&self) -> f64 {
        f64::from(self.land) / 256.0
    }

    /// Share of the land that carries plants (bare ground counts a quarter).
    pub fn plant_cover(&self) -> f64 {
        if self.land == 0 {
            return 0.0;
        }
        let green = f64::from(self.tree + self.shrub + self.grass + self.wet) + 0.25 * f64::from(self.bare);
        (green / f64::from(self.land)).min(1.0)
    }
}

/// The cells of a pack: `n × n` cells whose first covers patches from
/// (`first`, `first`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaunaCells {
    pub format: String,
    /// Hash of the pack these cells were made from (lowercase hex).
    pub pack: String,
    /// Patch coordinate of the first cell's corner, on both axes.
    pub first: i32,
    /// Cells per side.
    pub n: u32,
    /// Row-major, north to south.
    pub cells: Vec<Cell>,
}

impl FaunaCells {
    /// The cell holding patch (`x`, `y`), by its place in `cells`.
    pub fn index_of(&self, x: i32, y: i32) -> Option<usize> {
        let (cx, cy) = ((x - self.first).div_euclid(CELL_PATCHES), (y - self.first).div_euclid(CELL_PATCHES));
        let n = self.n as i32;
        ((0..n).contains(&cx) && (0..n).contains(&cy)).then(|| (cy * n + cx) as usize)
    }

    /// Patch coordinates of the centre of cell `i`.
    pub fn centre(&self, i: usize) -> (i32, i32) {
        let n = self.n as usize;
        let (cx, cy) = ((i % n) as i32, (i / n) as i32);
        (self.first + cx * CELL_PATCHES + CELL_PATCHES / 2, self.first + cy * CELL_PATCHES + CELL_PATCHES / 2)
    }

    pub fn write(&self, dir: &Path) -> Result<(), PackError> {
        let bytes = postcard::to_allocvec(self).map_err(|e| err(e.to_string()))?;
        std::fs::write(dir.join(CELLS_FILE), bytes).map_err(|e| err(e.to_string()))
    }

    /// The cells beside the pack in `dir`, or `None` when the pack has
    /// none. Refused if they were made from another pack.
    pub fn read(dir: &Path, pack_hash: &str) -> Result<Option<FaunaCells>, PackError> {
        let path = dir.join(CELLS_FILE);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(err(e.to_string())),
        };
        let cells: FaunaCells = postcard::from_bytes(&bytes).map_err(|e| err(e.to_string()))?;
        if cells.format != CELLS_FORMAT {
            return Err(err(format!("format «{}», expected «{CELLS_FORMAT}»", cells.format)));
        }
        if cells.pack != pack_hash {
            return Err(err(format!("made from pack {}, not from this one ({pack_hash})", cells.pack)));
        }
        if cells.cells.len() != (cells.n as usize).pow(2) {
            return Err(err("the number of cells does not match the side".into()));
        }
        Ok(Some(cells))
    }
}

fn err(message: String) -> PackError {
    PackError { file: CELLS_FILE.into(), message }
}

// ---------------------------------------------------------------------------
// The species table.

/// `animals.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimalsJson {
    pub format: String,
    pub capacity: Capacity,
    /// PHYLACINE cells (96.5 km) of the region; species ranges index them.
    pub cells: Vec<RangeCell>,
    pub species: Vec<Animal>,
}

/// Capacity of the land for large herbivores (Fritz & Duncan 1994):
/// `log10 Bt = a · log10 P − b`, Bt in kg/km², P rain in mm a year.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Capacity {
    pub rain_mm: f64,
    pub soil: String,
    pub law: String,
    pub a: f64,
    pub b: f64,
}

impl Capacity {
    /// Large herbivores the land can carry, kg/km².
    pub fn biomass(&self) -> f64 {
        10f64.powf(self.a * self.rain_mm.log10() - self.b)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RangeCell {
    pub lat: f64,
    pub lon: f64,
    pub west: f64,
    pub east: f64,
    pub south: f64,
    pub north: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Survey {
    pub km2: f64,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Diet {
    pub plant: f64,
    pub vertebrate: f64,
    pub invertebrate: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Animal {
    pub id: String,
    pub name: Option<String>,
    pub binomial: String,
    pub order: String,
    pub family: String,
    pub mass_kg: f64,
    pub diet: Diet,
    /// grazer, browser, mixed, frugivore, omnivore, carnivore, insectivore.
    pub guild: String,
    /// dependent, moderate, independent, riverine, aquatic.
    pub water: String,
    /// Weights of grass, shrub, tree, bare, wet and rock.
    pub habitat: BTreeMap<String, f64>,
    pub elevation_m: Option<[f64; 2]>,
    /// day, night, dusk, any.
    pub activity: String,
    /// Typical and largest group.
    pub group: [u32; 2],
    /// PHYLACINE cells of the present-natural range.
    pub ranges: Vec<u8>,
    /// PHYLACINE cells of the range today.
    pub today: Vec<u8>,
    /// Animals per km² of water, for those counted by water area.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density_water_km2: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repro: Option<serde_json::Value>,
    /// Prey a carnivore prefers, kg (taken more often than met).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_kg: Option<[f64; 2]>,
    /// Survey densities to compare with, animals per km².
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surveys: Vec<Survey>,
    pub sources: BTreeMap<String, String>,
}

impl AnimalsJson {
    pub fn parse(text: &str) -> Result<AnimalsJson, PackError> {
        let t: AnimalsJson = serde_json::from_str(text)
            .map_err(|e| PackError { file: "animals.json".into(), message: e.to_string() })?;
        let bad = |m: String| PackError { file: "animals.json".into(), message: m };
        for a in &t.species {
            if a.mass_kg.is_nan() || a.mass_kg <= 0.0 {
                return Err(bad(format!("«{}»: mass", a.id)));
            }
            if !["grazer", "browser", "mixed", "frugivore", "omnivore", "carnivore", "insectivore"]
                .contains(&a.guild.as_str())
            {
                return Err(bad(format!("«{}»: guild «{}»", a.id, a.guild)));
            }
            if !["dependent", "moderate", "independent", "riverine", "aquatic"].contains(&a.water.as_str()) {
                return Err(bad(format!("«{}»: water «{}»", a.id, a.water)));
            }
            if !["day", "night", "dusk", "any"].contains(&a.activity.as_str()) {
                return Err(bad(format!("«{}»: activity «{}»", a.id, a.activity)));
            }
            for (k, w) in &a.habitat {
                if !HABITATS.contains(&k.as_str()) || !(0.0..=1.0).contains(w) {
                    return Err(bad(format!("«{}»: habitat «{k}» {w}", a.id)));
                }
            }
            if a.ranges.iter().chain(&a.today).any(|r| usize::from(*r) >= t.cells.len()) {
                return Err(bad(format!("«{}»: range cell out of the table", a.id)));
            }
            if a.group[0] == 0 || a.group[0] > a.group[1] {
                return Err(bad(format!("«{}»: group {:?}", a.id, a.group)));
            }
        }
        Ok(t)
    }

    /// The PHYLACINE cell holding a place, or [`NO_RANGE`].
    pub fn range_at(&self, lat: f64, lon: f64) -> u8 {
        self.cells
            .iter()
            .position(|c| (c.south..c.north).contains(&lat) && (c.west..c.east).contains(&lon))
            .map_or(NO_RANGE, |i| i as u8)
    }
}

const HABITATS: [&str; 6] = ["grass", "shrub", "tree", "bare", "wet", "rock"];

/// The species table of the lower Omo (`packs/earth-lower-omo/animals.json`).
pub fn lower_omo() -> AnimalsJson {
    AnimalsJson::parse(crate::OMO_ANIMALS).expect("built-in animals.json is broken")
}

// ---------------------------------------------------------------------------
// Density.

/// How a species' density is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// Ungulates, elephants and rhinos of 5 kg or more that eat plants:
    /// Damuth's mass law, scaled so that all of them together in an ideal
    /// cell weigh the capacity of the land (Fritz & Duncan 1994).
    LargeHerbivore,
    /// Carnivores of 21.5 kg or more, which live on prey about their own
    /// size or larger (Carbone et al. 1999): 90 kg of carnivore per 10 000 kg
    /// of prey (Carbone & Gittleman 2002), the prey being the cell's large
    /// herbivores.
    LargeCarnivore,
    /// Counted per km² of water (the crocodile).
    Water,
    /// Smaller plant eaters (and omnivores that eat mostly plants):
    /// Damuth's world-average density for the body mass, times the fit.
    SmallHerbivore,
    /// Small carnivores and insect eaters: no density law in our sources
    /// (Damuth's is for plant eaters; Carbone & Gittleman need the biomass
    /// of their prey, which the world does not have yet). Shown where they
    /// may live, with no number.
    Unknown,
}

/// Damuth 1981: plant-eating mammals, individuals per km² from body mass.
pub fn damuth_km2(mass_kg: f64) -> f64 {
    10f64.powf(-0.75 * (mass_kg * 1000.0).log10() + 4.23)
}

/// Distances over which a water-bound species thins out away from water,
/// km (e-folding). Set by hand: Western (1975) showed water-dependent
/// grazers of Amboseli staying within reach of water in the dry season;
/// the distances here are estimates, not his numbers.
const WATER_DEPENDENT_KM: f64 = 8.0;
const WATER_MODERATE_KM: f64 = 20.0;
const WATER_RIVERINE_KM: f64 = 1.5;
/// Hippos graze on land at night, a few km from the water.
const WATER_GRAZE_KM: f64 = 2.0;
/// Carnivore per prey biomass (Carbone & Gittleman 2002).
pub const CARNIVORE_PER_PREY: f64 = 0.009;
/// Large carnivores from prey, kg/km² (Hatton et al. 2015): `a · prey^b`.
pub const HATTON_A: f64 = 0.094;
pub const HATTON_B: f64 = 0.73;

/// Expected animals per cell.
#[derive(Clone, Debug)]
pub struct Model {
    pub table: AnimalsJson,
    pub rules: Vec<Rule>,
    /// Per PHYLACINE cell: the factor that turns Damuth densities of the
    /// large herbivores whose range includes it into the land's capacity.
    k_range: Vec<f64>,
}

impl Model {
    pub fn new(table: AnimalsJson) -> Model {
        let rules: Vec<Rule> = table
            .species
            .iter()
            .map(|a| {
                let plant = matches!(a.guild.as_str(), "grazer" | "browser" | "mixed" | "frugivore");
                if a.density_water_km2.is_some() {
                    Rule::Water
                } else if plant
                    && ["Cetartiodactyla", "Perissodactyla", "Proboscidea"].contains(&a.order.as_str())
                    && a.mass_kg >= 5.0
                {
                    Rule::LargeHerbivore
                } else if a.guild == "carnivore" && a.mass_kg >= 21.5 {
                    Rule::LargeCarnivore
                } else if plant || a.diet.plant >= 50.0 {
                    Rule::SmallHerbivore
                } else {
                    Rule::Unknown
                }
            })
            .collect();
        let bt = table.capacity.biomass();
        let k_range = (0..table.cells.len())
            .map(|c| {
                let raw: f64 = table
                    .species
                    .iter()
                    .zip(&rules)
                    .filter(|(a, r)| **r == Rule::LargeHerbivore && a.ranges.contains(&(c as u8)))
                    .map(|(a, _)| damuth_km2(a.mass_kg) * a.mass_kg)
                    .sum();
                if raw > 0.0 { bt / raw } else { 0.0 }
            })
            .collect();
        Model { table, rules, k_range }
    }

    /// How well a cell suits a species, 0..=1, apart from its area.
    pub fn fit(&self, s: usize, c: &Cell) -> f64 {
        self.fit_at(s, c, 1.0)
    }

    /// [`Model::fit`] with the distances over which water-bound species
    /// thin out multiplied by `reach`: in the rains pools stand everywhere
    /// and they range further from the rivers ([`crate::fauna::pop`]).
    pub fn fit_at(&self, s: usize, c: &Cell, reach: f64) -> f64 {
        let a = &self.table.species[s];
        if c.range == NO_RANGE || !a.ranges.contains(&c.range) {
            return 0.0;
        }
        let elev = match a.elevation_m {
            Some([lo, hi]) => {
                let e = f64::from(c.elevation_m);
                let off = (lo - e).max(e - hi).max(0.0);
                (-off / 200.0).exp()
            }
            None => 1.0,
        };
        let d = c.water_km() / reach;
        let water = match a.water.as_str() {
            "dependent" => (-d / WATER_DEPENDENT_KM).exp(),
            "moderate" => (-d / WATER_MODERATE_KM).exp(),
            "riverine" => (-d / WATER_RIVERINE_KM).exp(),
            "aquatic" if a.guild == "grazer" => (-d / WATER_GRAZE_KM).exp(),
            "aquatic" => f64::from(u8::from(c.water > 0)),
            _ => 1.0,
        };
        let habitat = if a.water == "aquatic" && a.guild != "grazer" {
            1.0
        } else if c.land == 0 {
            0.0
        } else {
            let w = |k: &str| a.habitat.get(k).copied().unwrap_or(0.0);
            let l = f64::from(c.land);
            let cover = w("grass") * f64::from(c.grass)
                + w("shrub") * f64::from(c.shrub)
                + w("tree") * f64::from(c.tree)
                + w("bare") * f64::from(c.bare)
                + w("wet") * f64::from(c.wet);
            (cover / l + w("rock") * f64::from(c.rock) / l).min(1.0)
        };
        elev * water * habitat
    }

    /// Biomass of large herbivores the cell holds, kg per km² of the cell.
    pub fn herbivore_biomass(&self, c: &Cell, densities: &[f64]) -> f64 {
        let _ = c;
        self.table
            .species
            .iter()
            .zip(&self.rules)
            .zip(densities)
            .filter(|((_, r), _)| **r == Rule::LargeHerbivore)
            .map(|((a, _), d)| a.mass_kg * d)
            .sum()
    }

    /// Expected animals of every species, per km² of the cell (land and
    /// water together).
    pub fn densities(&self, c: &Cell) -> Vec<f64> {
        self.densities_at(c, 1.0)
    }

    /// [`Model::densities`] with [`Model::fit_at`]'s `reach`.
    pub fn densities_at(&self, c: &Cell, reach: f64) -> Vec<f64> {
        let mut out = vec![0.0; self.table.species.len()];
        if c.range == NO_RANGE {
            return out;
        }
        let k = self.k_range.get(usize::from(c.range)).copied().unwrap_or(0.0);
        let land = c.land_share() * c.plant_cover();
        for (s, a) in self.table.species.iter().enumerate() {
            out[s] = match self.rules[s] {
                Rule::LargeHerbivore => damuth_km2(a.mass_kg) * k * land * self.fit_at(s, c, reach),
                Rule::Water => {
                    a.density_water_km2.unwrap_or(0.0) * f64::from(c.water) / 256.0 * self.fit_at(s, c, reach)
                }
                Rule::SmallHerbivore => damuth_km2(a.mass_kg) * c.land_share() * self.fit_at(s, c, reach),
                Rule::LargeCarnivore | Rule::Unknown => 0.0,
            };
        }
        // Large carnivores: each would take 90 kg per 10 000 kg of its prey
        // (Carbone & Gittleman 2002), but their prey overlaps, so the sum
        // is held to the biomass all large carnivores reach on that prey
        // in African savannas, 0.094 · prey^0.73 kg/km² (Hatton et al.
        // 2015), and shared out in proportion (research 03 §4, rule 5).
        let prey = self.herbivore_biomass(c, &out);
        let mut alone = 0.0;
        for (s, a) in self.table.species.iter().enumerate() {
            if self.rules[s] == Rule::LargeCarnivore {
                out[s] = CARNIVORE_PER_PREY * prey / a.mass_kg * self.fit_at(s, c, reach);
                alone += out[s] * a.mass_kg;
            }
        }
        if alone > 0.0 {
            let k = (HATTON_A * prey.powf(HATTON_B) / alone).min(1.0);
            for (s, d) in out.iter_mut().enumerate() {
                if self.rules[s] == Rule::LargeCarnivore {
                    *d *= k;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn savanna(range: u8) -> Cell {
        Cell {
            land: 256,
            water: 0,
            tree: 40,
            shrub: 120,
            grass: 90,
            bare: 6,
            wet: 0,
            rock: 10,
            elevation_m: 500,
            water_km10: 20,
            range,
        }
    }

    #[test]
    fn the_lower_omo_table_parses() {
        let t = lower_omo();
        assert!(t.species.len() >= 70);
        assert!(t.species.iter().any(|a| a.id == "crocodylus_niloticus"));
        let ids: std::collections::HashSet<&str> = t.species.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids.len(), t.species.len(), "ids are unique");
    }

    #[test]
    fn an_ideal_cell_carries_the_capacity_and_the_rules_hold() {
        let t = lower_omo();
        let bt = t.capacity.biomass();
        assert!((1500.0..1700.0).contains(&bt), "Fritz & Duncan at 349 mm, medium soils: {bt}");
        let m = Model::new(t);
        let range = m.table.range_at(5.40, 35.93);
        assert_ne!(range, NO_RANGE);
        let c = savanna(range);
        let d = m.densities(&c);
        let herb = m.herbivore_biomass(&c, &d);
        assert!(herb > 0.0 && herb <= bt, "{herb}");
        // Large carnivores: 90 kg per 10 000 kg of prey each, before fit.
        let lion = m.table.species.iter().position(|a| a.id == "panthera_leo").unwrap();
        assert!(d[lion] > 0.0 && d[lion] * 161.5 <= 0.009 * herb + 1e-9);
        let carn: f64 = m
            .table
            .species
            .iter()
            .zip(&m.rules)
            .zip(&d)
            .filter(|((_, r), _)| **r == Rule::LargeCarnivore)
            .map(|((a, _), d)| a.mass_kg * d)
            .sum();
        assert!(carn <= 0.094 * herb.powf(0.73) + 1e-9, "Hatton: {carn}");
        // No law for small carnivores: no number.
        let genet = m.table.species.iter().position(|a| a.id == "genetta_genetta").unwrap();
        assert_eq!((m.rules[genet], d[genet]), (Rule::Unknown, 0.0));
        assert!(m.fit(genet, &c) > 0.0);
        // No water in the cell: no crocodile, no otter.
        let croc = m.table.species.iter().position(|a| a.id == "crocodylus_niloticus").unwrap();
        assert_eq!(d[croc], 0.0);
        // Outside every range cell nothing lives.
        assert!(m.densities(&savanna(NO_RANGE)).iter().all(|d| *d == 0.0));
    }

    #[test]
    fn water_draws_the_water_bound() {
        let m = Model::new(lower_omo());
        let range = m.table.range_at(5.40, 35.93);
        let dry = savanna(range);
        let wet = Cell { water: 64, land: 192, grass: 70, shrub: 80, water_km10: 0, ..dry };
        let waterbuck = m.table.species.iter().position(|a| a.id == "kobus_ellipsiprymnus").unwrap();
        assert!(m.fit(waterbuck, &wet) > 3.0 * m.fit(waterbuck, &dry));
        let croc = m.table.species.iter().position(|a| a.id == "crocodylus_niloticus").unwrap();
        assert!(m.densities(&wet)[croc] > 0.0);
        // A rock-dweller needs rock.
        let klip = m.table.species.iter().position(|a| a.id == "oreotragus_oreotragus").unwrap();
        assert!(m.fit(klip, &Cell { rock: 0, ..dry }) == 0.0 && m.fit(klip, &dry) > 0.0);
    }

    #[test]
    fn cells_are_found_by_patch() {
        let cells = FaunaCells {
            format: CELLS_FORMAT.into(),
            pack: "x".into(),
            first: -32,
            n: 4,
            cells: vec![Cell::default(); 16],
        };
        assert_eq!(cells.index_of(-32, -32), Some(0));
        assert_eq!(cells.index_of(-17, -32), Some(0));
        assert_eq!(cells.index_of(-16, -32), Some(1));
        assert_eq!(cells.index_of(31, 31), Some(15));
        assert_eq!(cells.index_of(32, 0), None);
        assert_eq!(cells.index_of(-33, 0), None);
        assert_eq!(cells.centre(5), (-32 + 16 + 8, -32 + 16 + 8));
    }
}
