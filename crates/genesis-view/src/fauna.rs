//! Animals expected on the ground of an Earth pack, for the page
//! (`docs/design/animals-v1.md`, step 1): `/v1/species` (the `fauna`
//! part), `/v1/fauna/at` and `/v1/fauna/map`. Read from `fauna-cells.bin`
//! beside the pack; the world's rules do not use them yet.

use genesis_core::{Pos, TerrainSpec, WorldConfig};
use genesis_pack::fauna::{CELL_KM2, CELL_PATCHES, FaunaCells, Model, Rule};
use serde::Serialize;
use std::path::Path;

/// Half the side of the start window, patches (128 × 128 patches, 92 km²,
/// as in the pack builder's report).
const WINDOW_HALF: i32 = 64;

pub struct Fauna {
    pub cells: FaunaCells,
    pub model: Model,
    /// Expected animals of each species in the whole pack.
    pub region: Vec<f64>,
    /// Expected animals of each species in the start window.
    pub window: Vec<f64>,
    pub window_km2: f64,
}

impl Fauna {
    /// The animals of a world on an Earth pack in `dir`; `None` for other
    /// worlds or a pack without cells. A broken or foreign cell file is
    /// reported and left out.
    pub fn load(config: &WorldConfig, dir: Option<&Path>, start: Pos) -> Option<Fauna> {
        let dir = dir?;
        let TerrainSpec::Pack(spec) = &config.terrain else { return None };
        if config.catalog.packs.first().map(|p| p.id.as_str()) != Some(genesis_pack::EARTH_LOWER_OMO_ID) {
            return None;
        }
        let cells = match FaunaCells::read(dir, &spec.hash) {
            Ok(Some(c)) => c,
            Ok(None) => return None,
            Err(e) => {
                eprintln!("animals of the pack left out ({}): {}", e.file, e.message);
                return None;
            }
        };
        let model = Model::new(genesis_pack::fauna::lower_omo());
        let k = model.table.species.len();
        let (mut region, mut window, mut window_km2) = (vec![0.0; k], vec![0.0; k], 0.0);
        for (i, c) in cells.cells.iter().enumerate() {
            let d = model.densities(c);
            let (x, y) = cells.centre(i);
            let near = (x - start.x).abs() < WINDOW_HALF && (y - start.y).abs() < WINDOW_HALF;
            if near {
                window_km2 += CELL_KM2;
            }
            for (s, v) in d.iter().enumerate() {
                region[s] += v * CELL_KM2;
                if near {
                    window[s] += v * CELL_KM2;
                }
            }
        }
        Some(Fauna { cells, model, region, window, window_km2 })
    }

    /// The species part of `/v1/species`.
    pub fn species_out(&self) -> FaunaOut {
        let t = &self.model.table;
        FaunaOut {
            capacity_kg_km2: t.capacity.biomass(),
            capacity_law: t.capacity.law.clone(),
            first: self.cells.first,
            n: self.cells.n,
            cell_patches: CELL_PATCHES,
            cell_km2: CELL_KM2,
            window_km2: self.window_km2,
            species: t
                .species
                .iter()
                .enumerate()
                .map(|(s, a)| AnimalOut {
                    index: s,
                    id: a.id.clone(),
                    name: a.name.clone(),
                    binomial: a.binomial.clone(),
                    family: a.family.clone(),
                    mass_kg: a.mass_kg,
                    guild: a.guild.clone(),
                    water: a.water.clone(),
                    activity: a.activity.clone(),
                    group: a.group,
                    rule: self.model.rules[s],
                    region: (self.model.rules[s] != Rule::Unknown).then_some(self.region[s]),
                    window: (self.model.rules[s] != Rule::Unknown).then_some(self.window[s]),
                    window_km2: (self.model.rules[s] != Rule::Unknown).then_some(self.window[s] / self.window_km2),
                    gone_today: a.ranges.iter().filter(|r| !a.today.contains(r)).count(),
                    surveys: a.surveys.iter().map(|v| SurveyOut { km2: v.km2, source: v.source.clone() }).collect(),
                    repro: a.repro.clone(),
                    sources: a.sources.clone(),
                })
                .collect(),
        }
    }

    /// `/v1/fauna/at`: the cell of patch (`x`, `y`) and what it holds.
    pub fn at(&self, x: i32, y: i32) -> Option<CellOut> {
        let i = self.cells.index_of(x, y)?;
        let c = &self.cells.cells[i];
        let d = self.model.densities(c);
        let mut here: Vec<HereOut> = self
            .model
            .table
            .species
            .iter()
            .enumerate()
            .filter_map(|(s, a)| {
                let fit = self.model.fit(s, c);
                (fit > 0.0 && (d[s] > 0.0 || self.model.rules[s] == Rule::Unknown)).then(|| HereOut {
                    index: s,
                    name: a.name.clone().unwrap_or_else(|| a.binomial.clone()),
                    km2: (self.model.rules[s] != Rule::Unknown).then_some(d[s]),
                    fit,
                })
            })
            .collect();
        here.sort_by(|a, b| b.km2.unwrap_or(-1.0).total_cmp(&a.km2.unwrap_or(-1.0)).then(b.fit.total_cmp(&a.fit)));
        Some(CellOut {
            cell: i,
            land_share: c.land_share(),
            plant_cover: c.plant_cover(),
            water_km: c.water_km(),
            elevation_m: c.elevation_m,
            herbivores_kg_km2: self.model.herbivore_biomass(c, &d),
            species: here,
        })
    }

    /// `/v1/fauna/map`: per cell, the species' expected density (or, for a
    /// species without a density law, how well the cell suits it);
    /// `visible(i)` says which cells the caller may see.
    pub fn map(&self, s: usize, visible: impl Fn(usize) -> bool) -> MapOut {
        let unknown = self.model.rules[s] == Rule::Unknown;
        let values: Vec<f32> = self
            .cells
            .cells
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if !visible(i) {
                    -1.0
                } else if unknown {
                    self.model.fit(s, c) as f32
                } else {
                    self.model.densities(c)[s] as f32
                }
            })
            .collect();
        let max = values.iter().copied().fold(0.0f32, f32::max);
        MapOut {
            first: self.cells.first,
            n: self.cells.n,
            cell_patches: CELL_PATCHES,
            kind: if unknown { "fit" } else { "density" },
            max,
            values,
        }
    }
}

#[derive(Serialize)]
pub struct FaunaOut {
    pub capacity_kg_km2: f64,
    pub capacity_law: String,
    pub first: i32,
    pub n: u32,
    pub cell_patches: i32,
    pub cell_km2: f64,
    pub window_km2: f64,
    pub species: Vec<AnimalOut>,
}

#[derive(Serialize)]
pub struct AnimalOut {
    pub index: usize,
    pub id: String,
    pub name: Option<String>,
    pub binomial: String,
    pub family: String,
    pub mass_kg: f64,
    pub guild: String,
    pub water: String,
    pub activity: String,
    pub group: [u32; 2],
    pub rule: Rule,
    /// Expected animals in the whole pack; `None` without a density law.
    pub region: Option<f64>,
    /// Expected animals in the start window.
    pub window: Option<f64>,
    pub window_km2: Option<f64>,
    /// PHYLACINE cells of the region where the species lives without
    /// people but not today.
    pub gone_today: usize,
    pub surveys: Vec<SurveyOut>,
    pub repro: Option<serde_json::Value>,
    pub sources: std::collections::BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct SurveyOut {
    pub km2: f64,
    pub source: String,
}

#[derive(Serialize)]
pub struct CellOut {
    pub cell: usize,
    pub land_share: f64,
    pub plant_cover: f64,
    pub water_km: f64,
    pub elevation_m: i16,
    pub herbivores_kg_km2: f64,
    pub species: Vec<HereOut>,
}

#[derive(Serialize)]
pub struct HereOut {
    pub index: usize,
    pub name: String,
    pub km2: Option<f64>,
    pub fit: f64,
}

#[derive(Serialize)]
pub struct MapOut {
    pub first: i32,
    pub n: u32,
    pub cell_patches: i32,
    pub kind: &'static str,
    pub max: f32,
    /// Row-major from the north-west; −1 where the caller may not look.
    pub values: Vec<f32>,
}
