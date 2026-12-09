//! Ground packs made from Earth data (`docs/earth-pack.md`).
//!
//! The ground of a region of the real Earth: relief from Copernicus DEM
//! GLO-30 and water and land cover from ESA WorldCover 2021, resampled to
//! the world's 75 m patches. Patch (x, y) lies x · 75 m east and y · 75 m
//! south of the region's origin, on an azimuthal equidistant projection
//! of a sphere centred on the origin ([`PROJECTION_AEQD_SPHERE`]); the
//! pack's index records the origin, so the page can show the latitude and
//! longitude of every patch and the nearest named place.
//!
//! Everything here runs in the shell, before a world exists: the core only
//! reads the finished pack and checks its hashes.

use crate::PackError;
use crate::ground::{GROUND_FORMAT, GroundMeta, GroundPack, PackWriter};
use genesis_core::ground_pack::{
    GeoPlace, GeoRef, LAYER_BASIN, LAYER_ELEVATION, LAYER_RICHNESS, LAYER_RUGGED, LAYER_SPECIES, PACK_NO_SPECIES,
    PROJECTION_AEQD_SPHERE,
};
use genesis_core::{CHUNK, CHUNK_CELLS, Catalog, ChunkPos};
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;

/// Mean radius of the Earth (IUGG), m: the sphere of [`PROJECTION_AEQD_SPHERE`].
pub const EARTH_RADIUS_M: f64 = 6_371_008.8;
/// Side of a patch, m.
pub const PATCH_M: f64 = 75.0;
/// The layer of land cover: the ESA WorldCover class that covers most of
/// the patch (10 tree cover, 20 shrubland, 30 grassland, 40 cropland, 50
/// built-up, 60 bare or sparse vegetation, 70 snow and ice, 80 permanent
/// water, 90 herbaceous wetland, 95 mangroves, 100 moss and lichen; 0 no
/// data). The rules of this version do not read it: the plants of the
/// next step will.
pub const LAYER_LAND_COVER: &str = "land_cover";
/// WorldCover class of permanent water bodies.
pub const COVER_WATER: u8 = 80;

// ---------------------------------------------------------------------------
// The projection.
// ---------------------------------------------------------------------------

/// A point on the sphere, degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

/// Degrees in 1e-7 units, as the index holds them.
pub fn e7(deg: f64) -> i32 {
    (deg * 1e7).round() as i32
}

/// The origin of a [`GeoRef`].
pub fn origin(geo: &GeoRef) -> LatLon {
    LatLon { lat: f64::from(geo.origin_lat_e7) / 1e7, lon: f64::from(geo.origin_lon_e7) / 1e7 }
}

/// Where a point lies from `origin`: metres east and metres south on the
/// azimuthal equidistant projection.
pub fn forward(origin: LatLon, p: LatLon) -> (f64, f64) {
    let (f0, l0) = (origin.lat.to_radians(), origin.lon.to_radians());
    let (f, l) = (p.lat.to_radians(), p.lon.to_radians());
    let dl = l - l0;
    let cos_c = (f0.sin() * f.sin() + f0.cos() * f.cos() * dl.cos()).clamp(-1.0, 1.0);
    let c = cos_c.acos();
    if c < 1e-12 {
        return (0.0, 0.0);
    }
    let k = c / c.sin();
    let east = EARTH_RADIUS_M * k * f.cos() * dl.sin();
    let north = EARTH_RADIUS_M * k * (f0.cos() * f.sin() - f0.sin() * f.cos() * dl.cos());
    (east, -north)
}

/// The point `east` metres east and `south` metres south of `origin` on the
/// azimuthal equidistant projection.
pub fn inverse(origin: LatLon, east: f64, south: f64) -> LatLon {
    let (f0, l0) = (origin.lat.to_radians(), origin.lon.to_radians());
    let (x, y) = (east, -south);
    let rho = x.hypot(y);
    if rho < 1e-9 {
        return origin;
    }
    let c = rho / EARTH_RADIUS_M;
    let f = (c.cos() * f0.sin() + y * c.sin() * f0.cos() / rho).clamp(-1.0, 1.0).asin();
    let l = l0 + (x * c.sin()).atan2(rho * f0.cos() * c.cos() - y * f0.sin() * c.sin());
    let mut lon = l.to_degrees();
    if lon > 180.0 {
        lon -= 360.0;
    } else if lon < -180.0 {
        lon += 360.0;
    }
    LatLon { lat: f.to_degrees(), lon }
}

/// The centre of patch (x, y).
pub fn patch_centre(geo: &GeoRef, x: i32, y: i32) -> LatLon {
    let side = f64::from(geo.patch_mm) / 1000.0;
    inverse(origin(geo), f64::from(x) * side, f64::from(y) * side)
}

/// Great-circle distance, m.
pub fn distance_m(a: LatLon, b: LatLon) -> f64 {
    let (f1, f2) = (a.lat.to_radians(), b.lat.to_radians());
    let (df, dl) = (f2 - f1, (b.lon - a.lon).to_radians());
    let h = (df / 2.0).sin().powi(2) + f1.cos() * f2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().min(1.0).asin()
}

/// Initial bearing from `a` to `b`, degrees clockwise from north.
pub fn bearing(a: LatLon, b: LatLon) -> f64 {
    let (f1, f2) = (a.lat.to_radians(), b.lat.to_radians());
    let dl = (b.lon - a.lon).to_radians();
    let y = dl.sin() * f2.cos();
    let x = f1.cos() * f2.sin() - f1.sin() * f2.cos() * dl.cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

/// `5.4025° N, 35.9302° E`.
pub fn format_lat_lon(p: LatLon) -> String {
    let ns = if p.lat >= 0.0 { 'N' } else { 'S' };
    let ew = if p.lon >= 0.0 { 'E' } else { 'W' };
    format!("{:.4}° {ns}, {:.4}° {ew}", p.lat.abs(), p.lon.abs())
}

/// `12.3 km north-west of Omo I site`, or `at Omo I site` within 500 m.
pub fn describe(geo: &GeoRef, p: LatLon) -> Option<String> {
    let place = geo.places.iter().min_by(|a, b| {
        let at = |g: &GeoPlace| LatLon { lat: f64::from(g.lat_e7) / 1e7, lon: f64::from(g.lon_e7) / 1e7 };
        distance_m(p, at(a)).total_cmp(&distance_m(p, at(b)))
    })?;
    let at = LatLon { lat: f64::from(place.lat_e7) / 1e7, lon: f64::from(place.lon_e7) / 1e7 };
    let d = distance_m(p, at);
    if d < 500.0 {
        return Some(format!("at {}", place.name));
    }
    const POINTS: [&str; 8] =
        ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"];
    let dir = POINTS[(((bearing(at, p) + 22.5) / 45.0) as usize) % 8];
    Some(format!("{:.1} km {dir} of {}", d / 1000.0, place.name))
}

// ---------------------------------------------------------------------------
// Regions.
// ---------------------------------------------------------------------------

/// A region to build a pack of.
#[derive(Clone, Debug)]
pub struct Region {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub origin: LatLon,
    /// Chunks on each side of the origin: the pack holds
    /// `2 · half_chunks` × `2 · half_chunks` chunks.
    pub half_chunks: i32,
    pub places: Vec<GeoPlace>,
}

fn place(name: &str, kind: &str, lat: f64, lon: f64) -> GeoPlace {
    GeoPlace { name: name.into(), kind: kind.into(), lat_e7: e7(lat), lon_e7: e7(lon) }
}

/// The start region: the lower Omo valley around the Omo I site (KHS),
/// southern Ethiopia (`docs/research/08-people-start.md`). The origin is
/// the KHS excavation, 5°24.152′ N, 35°55.812′ E (McDougall et al. 2005;
/// Shea 2008). `half_chunks` 32 gives 307 × 307 km: north to Omo National
/// Park, south past the Omo delta into the north end of Lake Turkana.
pub fn lower_omo(half_chunks: i32) -> Region {
    let km = f64::from(half_chunks) * f64::from(CHUNK) * PATCH_M * 2.0 / 1000.0;
    Region {
        id: "genesis.earth.lower-omo".into(),
        version: 1,
        name: format!("Lower Omo valley, southern Ethiopia: {km:.0} × {km:.0} km around the Omo I site"),
        origin: LatLon { lat: 5.0 + 24.152 / 60.0, lon: 35.0 + 55.812 / 60.0 },
        half_chunks,
        places: vec![
            // Shea 2008, table 1 (docs/research/02-climate-land-rocks.md).
            place("Omo I site (KHS)", "site", 5.0 + 24.152 / 60.0, 35.0 + 55.812 / 60.0),
            place("AHS site", "site", 5.0 + 26.037 / 60.0, 35.0 + 55.171 / 60.0),
            place("BNS site", "site", 5.0 + 24.462 / 60.0, 35.0 + 53.975 / 60.0),
            // McDougall et al. 2005 (docs/research/08-people-start.md).
            place("Omo II site (PHS)", "site", 5.0 + 24.55 / 60.0, 35.0 + 54.07 / 60.0),
            place("Nakaa'kire, west bank of the Omo", "river", 5.0 + 24.60 / 60.0, 35.0 + 54.50 / 60.0),
            // docs/research/02-climate-land-rocks.md.
            place("Omorate", "town", 4.803, 36.0538),
            // docs/research/03-animals.md (PHYLACINE cell of the park).
            place("Omo National Park", "park", 5.92, 35.76),
        ],
    }
}

// ---------------------------------------------------------------------------
// Source rasters.
// ---------------------------------------------------------------------------

/// A source file of a region: where it is kept and where it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    pub name: String,
    pub url: String,
    pub kind: SourceKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// Copernicus DEM GLO-30, a 1° tile.
    Dem,
    /// ESA WorldCover 2021 v200, a 3° tile.
    Cover,
}

fn hemi(v: i32, pos: char, neg: char, width: usize) -> String {
    format!("{}{:0width$}", if v >= 0 { pos } else { neg }, v.unsigned_abs())
}

/// The latitude and longitude box a region covers, degrees, with a margin.
pub fn bounds(region: &Region) -> (LatLon, LatLon) {
    let half = f64::from(region.half_chunks * CHUNK) * PATCH_M + 500.0;
    let (mut lo, mut hi) = (LatLon { lat: 90.0, lon: 180.0 }, LatLon { lat: -90.0, lon: -180.0 });
    for i in 0..=16 {
        let t = -half + 2.0 * half * f64::from(i) / 16.0;
        for (e, s) in [(t, -half), (t, half), (-half, t), (half, t)] {
            let p = inverse(region.origin, e, s);
            lo = LatLon { lat: lo.lat.min(p.lat), lon: lo.lon.min(p.lon) };
            hi = LatLon { lat: hi.lat.max(p.lat), lon: hi.lon.max(p.lon) };
        }
    }
    (lo, hi)
}

/// The source files a region needs.
pub fn sources(region: &Region) -> Vec<SourceFile> {
    let (lo, hi) = bounds(region);
    let mut out = Vec::new();
    for lat in lo.lat.floor() as i32..=hi.lat.floor() as i32 {
        for lon in lo.lon.floor() as i32..=hi.lon.floor() as i32 {
            let name = format!("Copernicus_DSM_COG_10_{}_00_{}_00_DEM", hemi(lat, 'N', 'S', 2), hemi(lon, 'E', 'W', 3));
            out.push(SourceFile {
                url: format!("https://copernicus-dem-30m.s3.amazonaws.com/{name}/{name}.tif"),
                name: format!("{name}.tif"),
                kind: SourceKind::Dem,
            });
        }
    }
    let step = |v: f64| (v / 3.0).floor() as i32 * 3;
    let mut lat = step(lo.lat);
    while lat <= hi.lat.floor() as i32 {
        let mut lon = step(lo.lon);
        while lon <= hi.lon.floor() as i32 {
            let name =
                format!("ESA_WorldCover_10m_2021_v200_{}{}_Map.tif", hemi(lat, 'N', 'S', 2), hemi(lon, 'E', 'W', 3));
            out.push(SourceFile {
                url: format!("https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/{name}"),
                name,
                kind: SourceKind::Cover,
            });
            lon += 3;
        }
        lat += 3;
    }
    out
}

/// Downloads the missing source files into `dir` with `curl` (on Windows
/// 10 and later it ships with the system). A file the server does not have
/// (a DEM tile of open sea) is skipped.
pub fn fetch(files: &[SourceFile], dir: &Path, say: &mut dyn FnMut(&str)) -> Result<(), PackError> {
    std::fs::create_dir_all(dir).map_err(|e| PackError { file: dir.display().to_string(), message: e.to_string() })?;
    for f in files {
        let at = dir.join(&f.name);
        if at.exists() {
            continue;
        }
        say(&format!("downloading {}", f.url));
        let part = dir.join(format!("{}.part", f.name));
        let status = std::process::Command::new("curl")
            .args(["-sS", "-f", "-L", "--retry", "3", "-o"])
            .arg(&part)
            .arg(&f.url)
            .status()
            .map_err(|e| PackError { file: f.name.clone(), message: format!("curl does not start: {e}") })?;
        if status.success() {
            std::fs::rename(&part, &at).map_err(|e| PackError { file: f.name.clone(), message: e.to_string() })?;
        } else {
            let _ = std::fs::remove_file(&part);
            say(&format!("  not on the server (open sea?): {}", f.name));
        }
    }
    Ok(())
}

/// Samples of one block of a raster.
enum Samples {
    U8(Vec<u8>),
    F32(Vec<f32>),
}

/// One GeoTIFF in geographic coordinates, read a block at a time.
struct Raster {
    decoder: Decoder<BufReader<File>>,
    /// Longitude and latitude of the outer corner of pixel (0, 0).
    west: f64,
    north: f64,
    /// Pixel size, degrees.
    dx: f64,
    dy: f64,
    width: u32,
    height: u32,
    block_w: u32,
    block_h: u32,
    blocks_across: u32,
    cache: HashMap<u32, Arc<(u32, Samples)>>,
    order: std::collections::VecDeque<u32>,
    /// For 8-bit rasters with a colour palette (WorldCover), which the
    /// decoder refuses: the file and where each block lies in it, read and
    /// inflated here.
    raw: Option<RawBlocks>,
}

struct RawBlocks {
    file: File,
    offsets: Vec<u64>,
    counts: Vec<u64>,
}

/// Blocks kept per raster.
const BLOCK_CACHE: usize = 48;

impl Raster {
    fn open(path: &Path) -> Result<Raster, String> {
        let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut decoder = Decoder::new(BufReader::new(file))
            .map_err(|e| format!("{}: {e}", path.display()))?
            .with_limits(Limits::unlimited());
        let (width, height) = decoder.dimensions().map_err(|e| e.to_string())?;
        let scale = decoder.get_tag_f64_vec(Tag::ModelPixelScaleTag).map_err(|e| format!("{}: {e}", path.display()))?;
        let tie = decoder.get_tag_f64_vec(Tag::ModelTiepointTag).map_err(|e| format!("{}: {e}", path.display()))?;
        if scale.len() < 2 || tie.len() < 6 {
            return Err(format!("{}: no georeference", path.display()));
        }
        let (block_w, block_h) = decoder.chunk_dimensions();
        let palette = decoder.get_tag_u32(Tag::PhotometricInterpretation).map_err(|e| e.to_string())? == 3;
        let raw = if palette {
            if decoder.get_tag_u32(Tag::Compression).map_err(|e| e.to_string())? != 8
                || decoder
                    .find_tag(Tag::Predictor)
                    .map_err(|e| e.to_string())?
                    .is_some_and(|p| p.into_u32().ok() != Some(1))
                || decoder.get_tag_u32_vec(Tag::BitsPerSample).map_err(|e| e.to_string())? != [8]
            {
                return Err(format!("{}: a palette raster must be 8-bit, deflate, without predictor", path.display()));
            }
            Some(RawBlocks {
                file: File::open(path).map_err(|e| format!("{}: {e}", path.display()))?,
                offsets: decoder.get_tag_u64_vec(Tag::TileOffsets).map_err(|e| e.to_string())?,
                counts: decoder.get_tag_u64_vec(Tag::TileByteCounts).map_err(|e| e.to_string())?,
            })
        } else {
            None
        };
        // Tie point (i, j) ↔ (lon, lat); both sources mark pixels as areas,
        // so the tie point is the outer corner of the pixel.
        let west = tie[3] - tie[0] * scale[0];
        let north = tie[4] + tie[1] * scale[1];
        Ok(Raster {
            decoder,
            west,
            north,
            dx: scale[0],
            dy: scale[1],
            width,
            height,
            block_w,
            block_h,
            blocks_across: width.div_ceil(block_w),
            cache: HashMap::new(),
            order: std::collections::VecDeque::new(),
            raw,
        })
    }

    fn contains(&self, p: LatLon) -> bool {
        p.lon >= self.west
            && p.lon < self.west + self.dx * f64::from(self.width)
            && p.lat <= self.north
            && p.lat > self.north - self.dy * f64::from(self.height)
    }

    fn block(&mut self, index: u32) -> Result<Arc<(u32, Samples)>, String> {
        if let Some(b) = self.cache.get(&index) {
            return Ok(b.clone());
        }
        let (w, samples) = if let Some(raw) = &mut self.raw {
            use std::io::{Read, Seek, SeekFrom};
            let i = index as usize;
            let (offset, count) = (raw.offsets[i], raw.counts[i]);
            let mut packed = vec![0u8; count as usize];
            raw.file
                .seek(SeekFrom::Start(offset))
                .and_then(|_| raw.file.read_exact(&mut packed))
                .map_err(|e| e.to_string())?;
            let mut out = Vec::with_capacity((self.block_w * self.block_h) as usize);
            flate2::read::ZlibDecoder::new(&packed[..]).read_to_end(&mut out).map_err(|e| e.to_string())?;
            if out.len() < (self.block_w * self.block_h) as usize {
                return Err("a raster block is shorter than its size".into());
            }
            (self.block_w, Samples::U8(out))
        } else {
            let (w, _) = self.decoder.chunk_data_dimensions(index);
            let samples = match self.decoder.read_chunk(index).map_err(|e| e.to_string())? {
                DecodingResult::U8(v) => Samples::U8(v),
                DecodingResult::F32(v) => Samples::F32(v),
                _ => return Err("unexpected sample type".into()),
            };
            (w, samples)
        };
        let b = Arc::new((w, samples));
        if self.order.len() >= BLOCK_CACHE
            && let Some(old) = self.order.pop_front()
        {
            self.cache.remove(&old);
        }
        self.order.push_back(index);
        self.cache.insert(index, b.clone());
        Ok(b)
    }

    /// The pixel a point falls in.
    fn sample(&mut self, p: LatLon) -> Result<f32, String> {
        let col = (((p.lon - self.west) / self.dx) as u32).min(self.width - 1);
        let row = (((self.north - p.lat) / self.dy) as u32).min(self.height - 1);
        let index = (row / self.block_h) * self.blocks_across + col / self.block_w;
        let b = self.block(index)?;
        let at = ((row % self.block_h) * b.0 + col % self.block_w) as usize;
        Ok(match &b.1 {
            Samples::U8(v) => f32::from(v[at]),
            Samples::F32(v) => v[at],
        })
    }
}

/// The rasters of one kind, found by the point they cover.
struct Mosaic {
    rasters: Vec<Raster>,
    last: usize,
}

impl Mosaic {
    fn open(dir: &Path, files: &[SourceFile], kind: SourceKind) -> Result<Mosaic, String> {
        let mut rasters = Vec::new();
        for f in files.iter().filter(|f| f.kind == kind) {
            let at = dir.join(&f.name);
            if at.exists() {
                rasters.push(Raster::open(&at)?);
            }
        }
        Ok(Mosaic { rasters, last: 0 })
    }

    /// The value at a point; `None` where no file covers it.
    fn sample(&mut self, p: LatLon) -> Result<Option<f32>, String> {
        if self.rasters.get(self.last).is_some_and(|r| r.contains(p)) {
            return self.rasters[self.last].sample(p).map(Some);
        }
        match self.rasters.iter().position(|r| r.contains(p)) {
            Some(i) => {
                self.last = i;
                self.rasters[i].sample(p).map(Some)
            }
            None => Ok(None),
        }
    }
}

// ---------------------------------------------------------------------------
// Resampling.
// ---------------------------------------------------------------------------

/// What the sources say about one patch.
#[derive(Clone, Copy, Debug, Default)]
struct Raw {
    /// Mean height of the ground or water surface, dm.
    surface_dm: i32,
    /// Largest step between neighbouring 25 m samples, dm.
    rugged_dm: i32,
    /// Samples (of 64) that are permanent water.
    water: u8,
    /// The most common WorldCover class.
    cover: u8,
}

/// DEM samples per side of a patch: 25 m apart, about the 30 m of the DEM.
const DEM_SIDE: usize = 3;
/// Cover samples per side of a patch: 9.4 m apart, about the 10 m of
/// WorldCover.
const COVER_SIDE: usize = 8;

fn resample_patch(origin: LatLon, x: i32, y: i32, dem: &mut Mosaic, cover: &mut Mosaic) -> Result<Raw, String> {
    let (cx, cy) = (f64::from(x) * PATCH_M, f64::from(y) * PATCH_M);
    // Local frame of the patch: the projection is smooth, so a patch is
    // mapped by its centre and the derivatives there.
    let c = inverse(origin, cx, cy);
    let ex = inverse(origin, cx + 1.0, cy);
    let sy = inverse(origin, cx, cy + 1.0);
    let at = |e: f64, s: f64| LatLon {
        lat: c.lat + e * (ex.lat - c.lat) + s * (sy.lat - c.lat),
        lon: c.lon + e * (ex.lon - c.lon) + s * (sy.lon - c.lon),
    };
    let mut h = [[0f32; DEM_SIDE]; DEM_SIDE];
    let step = PATCH_M / DEM_SIDE as f64;
    for (j, row) in h.iter_mut().enumerate() {
        for (i, v) in row.iter_mut().enumerate() {
            let p = at((i as f64 + 0.5) * step - PATCH_M / 2.0, (j as f64 + 0.5) * step - PATCH_M / 2.0);
            *v = dem.sample(p)?.unwrap_or(0.0);
        }
    }
    let mean = h.iter().flatten().map(|v| f64::from(*v)).sum::<f64>() / (DEM_SIDE * DEM_SIDE) as f64;
    let mut rugged = 0f32;
    for j in 0..DEM_SIDE {
        for i in 0..DEM_SIDE {
            if i + 1 < DEM_SIDE {
                rugged = rugged.max((h[j][i] - h[j][i + 1]).abs());
            }
            if j + 1 < DEM_SIDE {
                rugged = rugged.max((h[j][i] - h[j + 1][i]).abs());
            }
        }
    }
    let mut counts = [0u8; 256];
    let step = PATCH_M / COVER_SIDE as f64;
    for j in 0..COVER_SIDE {
        for i in 0..COVER_SIDE {
            let p = at((i as f64 + 0.5) * step - PATCH_M / 2.0, (j as f64 + 0.5) * step - PATCH_M / 2.0);
            let class = cover.sample(p)?.unwrap_or(0.0) as u8;
            counts[usize::from(class)] += 1;
        }
    }
    let (cover_class, _) = counts.iter().enumerate().max_by_key(|(i, n)| (**n, std::cmp::Reverse(*i))).unwrap();
    Ok(Raw {
        surface_dm: (mean * 10.0).round() as i32,
        rugged_dm: (f64::from(rugged) * 10.0).round() as i32,
        water: counts[usize::from(COVER_WATER)],
        cover: cover_class as u8,
    })
}

/// Water depth of a water patch `steps` patches (4-neighbourhood) from the
/// nearest land, dm. No free bathymetry of the Omo or of Lake Turkana is
/// in the pack's sources (`docs/research/01-relief-water.md`), so the depth
/// is an estimate: 1.5 m at the shore, 1 m deeper per patch inward, at
/// most 25.5 m (Turkana's mean depth is 30.2 m). It decides where a walker
/// wades and how long water lasts in the dry season.
pub fn water_depth_dm(steps: u32) -> u8 {
    (15 + 10 * (steps.max(1) - 1)).min(255) as u8
}

/// Upstream area that makes a channel, km². Seasonal streams included:
/// the dry season lowers the water of every basin
/// (`ClimatePreset::water_table`), so a shallow channel dries out.
pub const RIVER_KM2: f64 = 25.0;

/// Depth of a channel draining `km2`, dm: 1.5 m at [`RIVER_KM2`], 1 m more
/// for every tenfold area (the Omo, over 10 000 km² inside the region, gets
/// 4 m). An estimate in the spirit of hydraulic geometry (depth grows with
/// discharge to a power of about 0.4), not a measurement.
pub fn river_depth_dm(km2: f64) -> u8 {
    (15.0 + 10.0 * (km2 / RIVER_KM2).max(1.0).log10()).round().min(255.0) as u8
}

/// For each patch, how many patches drain through it (itself included),
/// following steepest descent on the relief with its pits filled (priority
/// flood, Barnes et al. 2014: flats drain in the order they are reached
/// from the outlet). Water leaves at the edge of the grid.
fn drainage(surface: &[i32], side: usize) -> Vec<u32> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let n = surface.len();
    let mut seen = vec![false; n];
    let mut parent = vec![u32::MAX; n];
    let mut order: Vec<u32> = Vec::with_capacity(n);
    let mut heap = BinaryHeap::new();
    let mut seq = 0u64;
    for i in 0..n {
        let (x, y) = (i % side, i / side);
        if x == 0 || y == 0 || x + 1 == side || y + 1 == side {
            seen[i] = true;
            heap.push(Reverse((surface[i], seq, i as u32)));
            seq += 1;
        }
    }
    while let Some(Reverse((h, _, c))) = heap.pop() {
        order.push(c);
        let c = c as usize;
        let (x, y) = ((c % side) as i64, (c / side) as i64);
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= side as i64 || ny >= side as i64 {
                continue;
            }
            let ni = ny as usize * side + nx as usize;
            if !seen[ni] {
                seen[ni] = true;
                parent[ni] = c as u32;
                heap.push(Reverse((surface[ni].max(h), seq, ni as u32)));
                seq += 1;
            }
        }
    }
    let mut acc = vec![1u32; n];
    for &c in order.iter().rev() {
        let p = parent[c as usize];
        if p != u32::MAX {
            acc[p as usize] = acc[p as usize].saturating_add(acc[c as usize]);
        }
    }
    acc
}

/// Options of [`build`].
pub struct BuildOptions {
    /// Folder of the source files.
    pub sources: PathBuf,
    pub threads: usize,
}

/// Where a plant of the region grows (`packs/earth-lower-omo/habitats.json`).
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HabitatsJson {
    pub format: String,
    pub species: Vec<SpeciesHabitat>,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeciesHabitat {
    pub id: String,
    /// Weight of the species on each WorldCover class (by its code).
    pub cover: std::collections::BTreeMap<String, f64>,
    /// Patches to the nearest water, inclusive.
    pub water_dist: [u32; 2],
    /// Where the numbers come from.
    pub note: String,
}

/// Patches above this height get no plant of the lowland list: the lower
/// Omo species were recorded at 400-1540 m (`research/04`, `research/03`);
/// the highlands at the north edge of the box need their own list.
pub const LOWLAND_TOP_DM: i32 = 16_000;
/// Weight of «no food plant» on a patch: bare ground between bushes.
const BARE_WEIGHT: f64 = 0.6;

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A number in [0, 1) fixed by the position and a salt.
fn unit(x: i32, y: i32, salt: u64) -> f64 {
    let h = mix(((x as u32 as u64) | ((y as u32 as u64) << 32)) ^ mix(salt));
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth clumping of a species: value noise on an 8-patch lattice,
/// 0.2..1.8, so groves and thickets come in patches.
fn clump(x: i32, y: i32, salt: u64) -> f64 {
    let (gx, gy) = (x.div_euclid(8), y.div_euclid(8));
    let (fx, fy) = (f64::from(x.rem_euclid(8)) / 8.0, f64::from(y.rem_euclid(8)) / 8.0);
    let v = |i: i32, j: i32| unit(gx + i, gy + j, salt);
    let top = v(0, 0) * (1.0 - fx) + v(1, 0) * fx;
    let bottom = v(0, 1) * (1.0 - fx) + v(1, 1) * fx;
    0.2 + 1.6 * (top * (1.0 - fy) + bottom * fy)
}

/// Steps (4-neighbourhood) from each patch to the nearest water patch, at
/// most `cap`; 0 on water.
fn distance_to_water(wet: &[bool], side: usize, cap: u32) -> Vec<u32> {
    let land: Vec<bool> = wet.iter().map(|w| !w).collect();
    // Steps to the nearest water = steps to the nearest «not land».
    distance_to_land(&land, side).into_iter().map(|d| if d == 0 { 0 } else { d.min(cap) }).collect()
}

/// Builds the ground pack of `region` in `dir`.
pub fn build(
    dir: &Path,
    region: &Region,
    catalog: &Catalog,
    opts: &BuildOptions,
    say: &mut dyn FnMut(&str),
) -> Result<GroundPack, PackError> {
    let fail = |m: String| PackError { file: "sources".into(), message: m };
    let files = sources(region);
    let missing: Vec<&str> =
        files.iter().filter(|f| !opts.sources.join(&f.name).exists()).map(|f| f.name.as_str()).collect();
    if files.iter().filter(|f| f.kind == SourceKind::Cover).all(|f| !opts.sources.join(&f.name).exists()) {
        return Err(fail(format!("no WorldCover file in {}: run with --fetch", opts.sources.display())));
    }
    if !missing.is_empty() {
        say(&format!(
            "{} source files are missing (open sea is read as water at 0 m): {}",
            missing.len(),
            missing.join(", ")
        ));
    }
    let side = (2 * region.half_chunks * CHUNK) as usize;
    let first = -region.half_chunks * CHUNK;
    let mut raw = vec![Raw::default(); side * side];
    let rows_done = std::sync::atomic::AtomicUsize::new(0);
    let threads = opts.threads.max(1);
    say(&format!("resampling {side} × {side} patches on {threads} threads"));
    std::thread::scope(|scope| -> Result<(), PackError> {
        let mut handles = Vec::new();
        for (t, part) in raw.chunks_mut(side * side.div_ceil(threads)).enumerate() {
            let files = &files;
            let rows_done = &rows_done;
            let row0 = t * side.div_ceil(threads);
            handles.push(scope.spawn(move || -> Result<(), String> {
                let mut dem = Mosaic::open(&opts.sources, files, SourceKind::Dem)?;
                let mut cover = Mosaic::open(&opts.sources, files, SourceKind::Cover)?;
                for (r, row) in part.chunks_mut(side).enumerate() {
                    let y = first + (row0 + r) as i32;
                    for (i, cell) in row.iter_mut().enumerate() {
                        *cell = resample_patch(region.origin, first + i as i32, y, &mut dem, &mut cover)?;
                    }
                    rows_done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                Ok(())
            }));
        }
        let mut shown = 0;
        while handles.iter().any(|h| !h.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let done = rows_done.load(std::sync::atomic::Ordering::Relaxed) * 100 / side;
            if done >= shown + 10 {
                shown = done / 10 * 10;
                say(&format!("  {shown} %"));
            }
        }
        for h in handles {
            h.join().expect("a resampling thread panicked").map_err(fail)?;
        }
        Ok(())
    })?;

    // Water. Lakes and wide rivers: a patch at least half permanent water
    // in WorldCover, its depth from how far it lies from land. Rivers
    // narrower than a patch (the Omo at Kibish is one of them: WorldCover
    // marks almost none of it) come from the relief: water flows down the
    // filled DEM, and a patch that drains at least `RIVER_KM2` holds a
    // channel.
    let lake: Vec<bool> = raw.iter().map(|r| usize::from(r.water) * 2 >= COVER_SIDE * COVER_SIDE).collect();
    let steps = distance_to_land(&lake, side);
    let surface: Vec<i32> = raw.iter().map(|r| r.surface_dm).collect();
    let drains = drainage(&surface, side);
    let channel = |i: usize| f64::from(drains[i]) * PATCH_M * PATCH_M / 1e6 >= RIVER_KM2;
    let depth_of = |i: usize| -> u8 {
        if lake[i] {
            water_depth_dm(steps[i])
        } else if channel(i) {
            river_depth_dm(f64::from(drains[i]) * PATCH_M * PATCH_M / 1e6)
        } else {
            0
        }
    };
    let wet: Vec<bool> = (0..raw.len()).map(|i| depth_of(i) > 0).collect();
    say(&format!(
        "water: {} lake patches, {} river patches",
        lake.iter().filter(|w| **w).count(),
        (0..raw.len()).filter(|i| !lake[*i] && channel(*i)).count()
    ));

    let origin = region.origin;
    let geo = GeoRef {
        projection: PROJECTION_AEQD_SPHERE.into(),
        origin_lat_e7: e7(origin.lat),
        origin_lon_e7: e7(origin.lon),
        patch_mm: (PATCH_M * 1000.0) as u32,
        region: region.name.clone(),
        places: region.places.clone(),
    };
    let meta = GroundMeta {
        format: GROUND_FORMAT.into(),
        id: region.id.clone(),
        version: region.version,
        name: region.name.clone(),
        sources: vec![
            "Relief: produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH \
             2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved. The EU and ESA \
             are not liable for any use of the data and do not endorse this product."
                .into(),
            "Water and land cover: © ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) \
             processed by ESA WorldCover consortium (CC BY 4.0)."
                .into(),
            "Plants: the food plants recorded in the lower Omo (Teklehaymanot & Giday 2010 and the sources of \
             docs/research/04), placed by land cover and distance to water; densities and yields partly estimated \
             (packs/earth-lower-omo/habitats.json)."
                .into(),
        ],
        content: Some(crate::EARTH_LOWER_OMO_ID.into()),
    };
    let species: Vec<String> = catalog.plants.iter().map(|p| p.id.clone()).collect();
    let habitats: HabitatsJson =
        serde_json::from_str(crate::OMO_HABITATS).map_err(|e| fail(format!("habitats.json: {e}")))?;
    // Habitat of each species of the catalog, in catalog order.
    let mut by_species = Vec::new();
    for (s, id) in species.iter().enumerate() {
        let h = habitats.species.iter().find(|h| &h.id == id).ok_or_else(|| fail(format!("no habitat for «{id}»")))?;
        let mut cover = [0f64; 256];
        for (class, w) in &h.cover {
            let class: u8 = class.parse().map_err(|_| fail(format!("«{id}»: land cover class «{class}»")))?;
            cover[usize::from(class)] = *w;
        }
        by_species.push((s, cover, h.water_dist));
    }
    let water_dist = distance_to_water(&wet, side, 16);
    let mut writer = PackWriter::create(dir, meta, species)?;
    writer.geo(geo);
    let l_elev = writer.layer(LAYER_ELEVATION, 1)?;
    let l_basin = writer.layer(LAYER_BASIN, 1)?;
    let l_rugged = writer.layer(LAYER_RUGGED, 1)?;
    let l_species = writer.layer(LAYER_SPECIES, 1)?;
    let l_rich = writer.layer(LAYER_RICHNESS, 1)?;
    let l_cover = writer.layer(LAYER_LAND_COVER, 1)?;
    let n = 2 * region.half_chunks;
    let mut weights = vec![0f64; by_species.len()];
    // Food at the peak of each species' season inside the start window
    // (128 × 128 patches around the origin), for the report.
    let mut window_food = 0u64;
    let mut window_species = vec![0u32; by_species.len()];
    for cy in 0..n {
        for cx in 0..n {
            let pos = ChunkPos { cx: cx - region.half_chunks, cy: cy - region.half_chunks };
            let mut planes: [Vec<i64>; 6] = std::array::from_fn(|_| Vec::with_capacity(CHUNK_CELLS));
            for ly in 0..CHUNK as usize {
                for lx in 0..CHUNK as usize {
                    let at = (cy as usize * CHUNK as usize + ly) * side + cx as usize * CHUNK as usize + lx;
                    let (x, y) = (pos.cx * CHUNK + lx as i32, pos.cy * CHUNK + ly as i32);
                    let r = raw[at];
                    let depth = depth_of(at);
                    planes[0].push(i64::from(r.surface_dm) - i64::from(depth));
                    planes[1].push(i64::from(depth));
                    planes[2].push(i64::from(r.rugged_dm.clamp(0, 255)));
                    let (s, rich) = if depth > 0 || r.surface_dm > LOWLAND_TOP_DM {
                        (PACK_NO_SPECIES, 0)
                    } else {
                        let wd = water_dist[at];
                        let mut total = BARE_WEIGHT;
                        for (w, (s, cover, range)) in weights.iter_mut().zip(&by_species) {
                            let fits = (range[0]..=range[1]).contains(&wd);
                            *w = if fits { cover[usize::from(r.cover)] * clump(x, y, *s as u64 + 1) } else { 0.0 };
                            total += *w;
                        }
                        let mut pick = unit(x, y, 0x5eed) * total;
                        let mut chosen = None;
                        for (i, w) in weights.iter().enumerate() {
                            if pick < *w {
                                chosen = Some(i);
                                break;
                            }
                            pick -= w;
                        }
                        match chosen {
                            // Richness: how much of the patch the species
                            // holds, from how well the place suits it.
                            Some(i) => {
                                let w = weights[i];
                                let rich = (255.0 * (w / 1.8).min(1.0) * (0.5 + 0.5 * unit(x, y, 0x41c4))).round();
                                let rich = rich.clamp(1.0, 255.0) as u8;
                                if (-64..64).contains(&x) && (-64..64).contains(&y) {
                                    window_food += u64::from(genesis_core::peak_units(&catalog.plants[i], rich));
                                    window_species[i] += 1;
                                }
                                (i64::from(by_species[i].0 as u16), rich)
                            }
                            None => (PACK_NO_SPECIES, 0),
                        }
                    };
                    planes[3].push(s);
                    planes[4].push(i64::from(rich));
                    planes[5].push(i64::from(r.cover));
                }
            }
            let layers = [l_elev, l_basin, l_rugged, l_species, l_rich, l_cover];
            let refs: Vec<(u16, &[i64])> = layers.iter().zip(planes.iter()).map(|(l, p)| (*l, p.as_slice())).collect();
            writer.add(pos, &refs)?;
        }
    }
    let km2 = 128.0 * 128.0 * PATCH_M * PATCH_M / 1e6;
    say(&format!(
        "start window ({km2:.0} km²): {:.0} units of food at the peaks of the seasons, {:.0} kcal per hectare",
        window_food as f64,
        window_food as f64 * 165.0 / (km2 * 100.0)
    ));
    let mut counts: Vec<(u32, &str)> =
        window_species.iter().zip(&catalog.plants).map(|(n, p)| (*n, p.id.as_str())).filter(|(n, _)| *n > 0).collect();
    counts.sort_by_key(|c| std::cmp::Reverse(c.0));
    say(&format!(
        "  patches by species: {}",
        counts.iter().map(|(n, id)| format!("{id} {n}")).collect::<Vec<_>>().join(", ")
    ));
    let pack = writer.finish()?;
    write_preview(&dir.join("preview.bmp"), &raw, &wet, side).map_err(|e| fail(format!("preview.bmp: {e}")))?;
    let animals = crate::fauna::lower_omo();
    let cells = fauna_cells(&raw, &wet, side, first, origin, &animals, &pack.hash);
    report_fauna(&cells, &animals, say);
    cells.write(dir)?;
    Ok(pack)
}

/// What each 1.2 km cell offers animals ([`crate::fauna::Cell`]).
fn fauna_cells(
    raw: &[Raw],
    wet: &[bool],
    side: usize,
    first: i32,
    origin: LatLon,
    animals: &crate::fauna::AnimalsJson,
    pack_hash: &str,
) -> crate::fauna::FaunaCells {
    use crate::fauna::{CELL_PATCHES, CELLS_FORMAT, Cell, FaunaCells, ROCK_STEP_DM};
    let cp = CELL_PATCHES as usize;
    let n = side / cp;
    let mut cells = vec![Cell::default(); n * n];
    for (i, c) in cells.iter_mut().enumerate() {
        let (cx, cy) = (i % n, i / n);
        let (mut elev_land, mut elev_all) = (0i64, 0i64);
        for y in cy * cp..cy * cp + cp {
            for x in cx * cp..cx * cp + cp {
                let at = y * side + x;
                let r = raw[at];
                elev_all += i64::from(r.surface_dm);
                if wet[at] {
                    c.water += 1;
                    continue;
                }
                c.land += 1;
                elev_land += i64::from(r.surface_dm);
                match r.cover {
                    10 => c.tree += 1,
                    20 => c.shrub += 1,
                    30 | 40 | 100 => c.grass += 1,
                    80 | 90 | 95 => c.wet += 1,
                    _ => c.bare += 1,
                }
                if r.rugged_dm >= ROCK_STEP_DM {
                    c.rock += 1;
                }
            }
        }
        let mean_dm = if c.land > 0 { elev_land / i64::from(c.land) } else { elev_all / (cp * cp) as i64 };
        c.elevation_m = (mean_dm / 10).clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
        let (px, py) = (first + (cx * cp + cp / 2) as i32, first + (cy * cp + cp / 2) as i32);
        let at = inverse(origin, f64::from(px) * PATCH_M, f64::from(py) * PATCH_M);
        c.range = animals.range_at(at.lat, at.lon);
    }
    // Distance to the nearest cell with water: two chamfer passes (1 and
    // √2 cells), in 0.1 km.
    let step = CELL_PATCHES as f64 * PATCH_M / 100.0;
    let mut dist: Vec<f64> = cells.iter().map(|c| if c.water > 0 { 0.0 } else { f64::INFINITY }).collect();
    let pass = |dist: &mut Vec<f64>, order: &mut dyn Iterator<Item = usize>, back: bool| {
        for i in order {
            let (x, y) = ((i % n) as i64, (i / n) as i64);
            let s = if back { 1 } else { -1 };
            for (dx, dy, w) in
                [(s, 0, 1.0), (0, s, 1.0), (s, s, std::f64::consts::SQRT_2), (-s, s, std::f64::consts::SQRT_2)]
            {
                let (nx, ny) = (x + dx, y + dy);
                if (0..n as i64).contains(&nx) && (0..n as i64).contains(&ny) {
                    let d = dist[ny as usize * n + nx as usize] + w * step;
                    if d < dist[i] {
                        dist[i] = d;
                    }
                }
            }
        }
    };
    pass(&mut dist, &mut (0..n * n), false);
    pass(&mut dist, &mut (0..n * n).rev(), true);
    for (c, d) in cells.iter_mut().zip(&dist) {
        c.water_km10 = d.round().min(f64::from(u16::MAX)) as u16;
    }
    FaunaCells { format: CELLS_FORMAT.into(), pack: pack_hash.into(), first, n: n as u32, cells }
}

/// The animals the start window is expected to hold, for the report: a
/// record to compare with the counts of research 03, not a target.
fn report_fauna(cells: &crate::fauna::FaunaCells, animals: &crate::fauna::AnimalsJson, say: &mut dyn FnMut(&str)) {
    use crate::fauna::{CELL_KM2, Model, Rule};
    let model = Model::new(animals.clone());
    let mut total = vec![0f64; animals.species.len()];
    let (mut area, mut herb, mut carn) = (0f64, 0f64, 0f64);
    for (i, c) in cells.cells.iter().enumerate() {
        let (x, y) = cells.centre(i);
        if !((-64..64).contains(&x) && (-64..64).contains(&y)) {
            continue;
        }
        let d = model.densities(c);
        area += CELL_KM2;
        herb += model.herbivore_biomass(c, &d) * CELL_KM2;
        for (s, v) in d.iter().enumerate() {
            total[s] += v * CELL_KM2;
            if model.rules[s] == Rule::LargeCarnivore {
                carn += v * animals.species[s].mass_kg * CELL_KM2;
            }
        }
    }
    if area == 0.0 {
        return;
    }
    let (herb, carn) = (herb / area, carn / area);
    say(&format!(
        "animals in the start window ({area:.0} km²): large herbivores {herb:.0} kg/km² (capacity {:.0}); large \
         carnivores {carn:.1} kg/km² (Hatton et al. 2015 for that prey: {:.1})",
        animals.capacity.biomass(),
        0.094 * herb.powf(0.73)
    ));
    let mut top: Vec<(f64, &str)> =
        total.iter().zip(&animals.species).map(|(n, a)| (*n, a.name.as_deref().unwrap_or(&a.id))).collect();
    top.sort_by(|a, b| b.0.total_cmp(&a.0));
    say(&format!(
        "  most numerous: {}",
        top.iter().take(12).map(|(n, id)| format!("{id} {n:.0}")).collect::<Vec<_>>().join(", ")
    ));
}

/// A picture of the pack for people, one pixel per 4 × 4 patches (300 m):
/// water blue (a block with any water patch, so one-patch rivers show), land shaded by height, tree cover greener. Not read by
/// the program.
fn write_preview(path: &Path, raw: &[Raw], wet: &[bool], side: usize) -> std::io::Result<()> {
    const B: usize = 4;
    let n = side / B;
    let (lo, hi) = raw.iter().fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r.surface_dm), b.max(r.surface_dm)));
    let row_bytes = (n * 3).div_ceil(4) * 4;
    let mut out = Vec::with_capacity(54 + row_bytes * n);
    let size = (54 + row_bytes * n) as u32;
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0]);
    out.extend_from_slice(&(n as i32).to_le_bytes());
    out.extend_from_slice(&(-(n as i32)).to_le_bytes());
    out.extend_from_slice(&[1, 0, 24, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&((row_bytes * n) as u32).to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    for by in 0..n {
        let start = out.len();
        for bx in 0..n {
            let (mut water, mut trees, mut h) = (0, 0, 0i64);
            for y in by * B..by * B + B {
                for x in bx * B..bx * B + B {
                    let i = y * side + x;
                    water += usize::from(wet[i]);
                    trees += usize::from(raw[i].cover == 10);
                    h += i64::from(raw[i].surface_dm);
                }
            }
            let t = ((h / (B * B) as i64 - i64::from(lo)) * 255 / i64::from((hi - lo).max(1))) as i32;
            let (r, g, b) = if water >= 1 {
                (40, 90, 200)
            } else if trees * 2 >= B * B {
                (40 + t / 3, 110 + t / 3, 40 + t / 4)
            } else {
                (120 + t / 2, 105 + t / 2, 70 + t / 2)
            };
            out.extend_from_slice(&[b.clamp(0, 255) as u8, g.clamp(0, 255) as u8, r.clamp(0, 255) as u8]);
        }
        out.resize(start + row_bytes, 0);
    }
    std::fs::write(path, out)
}

/// For each water patch, steps (4-neighbourhood) to the nearest land patch,
/// 1 next to land; 0 on land. Outside the grid counts as water.
fn distance_to_land(wet: &[bool], side: usize) -> Vec<u32> {
    let far = u32::MAX / 2;
    let mut d: Vec<u32> = wet.iter().map(|w| if *w { far } else { 0 }).collect();
    for y in 0..side {
        for x in 0..side {
            let i = y * side + x;
            if d[i] == 0 {
                continue;
            }
            let up = if y > 0 { d[i - side] } else { far };
            let left = if x > 0 { d[i - 1] } else { far };
            d[i] = d[i].min(up.saturating_add(1)).min(left.saturating_add(1));
        }
    }
    for y in (0..side).rev() {
        for x in (0..side).rev() {
            let i = y * side + x;
            if d[i] == 0 {
                continue;
            }
            let down = if y + 1 < side { d[i + side] } else { far };
            let right = if x + 1 < side { d[i + 1] } else { far };
            d[i] = d[i].min(down.saturating_add(1)).min(right.saturating_add(1));
        }
    }
    d.iter().map(|v| (*v).min(10_000)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_round_trips_and_keeps_distance() {
        let o = lower_omo(32).origin;
        for (e, s) in [(0.0, 0.0), (75.0, 0.0), (-150_000.0, 120_000.0), (153_600.0, -153_600.0)] {
            let p = inverse(o, e, s);
            let (e2, s2) = forward(o, p);
            assert!((e - e2).abs() < 1e-3 && (s - s2).abs() < 1e-3, "{e},{s} -> {e2},{s2}");
            assert!((distance_m(o, p) - f64::hypot(e, s)).abs() < 1e-3);
        }
        // South is south: 100 km south lowers the latitude by ~0.9°.
        let p = inverse(o, 0.0, 100_000.0);
        assert!((o.lat - p.lat - 0.8993).abs() < 1e-3 && (p.lon - o.lon).abs() < 1e-9);
    }

    #[test]
    fn places_are_described() {
        let r = lower_omo(32);
        let geo = GeoRef {
            projection: PROJECTION_AEQD_SPHERE.into(),
            origin_lat_e7: e7(r.origin.lat),
            origin_lon_e7: e7(r.origin.lon),
            patch_mm: 75_000,
            region: r.name.clone(),
            places: r.places.clone(),
        };
        assert_eq!(describe(&geo, patch_centre(&geo, 0, 0)).unwrap(), "at Omo I site (KHS)");
        let east = patch_centre(&geo, 400, 0);
        assert_eq!(describe(&geo, east).unwrap(), "30.0 km east of Omo I site (KHS)");
        assert_eq!(format_lat_lon(patch_centre(&geo, 0, 0)), "5.4025° N, 35.9302° E");
    }

    #[test]
    fn source_names() {
        let names: Vec<String> = sources(&lower_omo(32)).into_iter().map(|f| f.name).collect();
        assert!(names.contains(&"Copernicus_DSM_COG_10_N05_00_E035_00_DEM.tif".to_string()));
        assert!(names.contains(&"ESA_WorldCover_10m_2021_v200_N03E033_Map.tif".to_string()));
        assert!(names.contains(&"ESA_WorldCover_10m_2021_v200_N06E036_Map.tif".to_string()));
    }

    #[test]
    fn depth_grows_from_the_shore() {
        let side = 5;
        let wet: Vec<bool> = (0..25).map(|i| i % 5 != 0).collect();
        let d = distance_to_land(&wet, side);
        assert_eq!(&d[0..5], &[0, 1, 2, 3, 4]);
        assert_eq!(water_depth_dm(1), 15);
        assert_eq!(water_depth_dm(100), 255);
    }

    #[test]
    fn every_plant_of_the_lower_omo_has_a_habitat() {
        let catalog = crate::try_earth_lower_omo().unwrap();
        let h: HabitatsJson = serde_json::from_str(crate::OMO_HABITATS).unwrap();
        assert_eq!(h.format, "genesis.earth-habitats.v1");
        for p in &catalog.plants {
            let hab = h.species.iter().find(|s| s.id == p.id).unwrap_or_else(|| panic!("{}", p.id));
            assert!(hab.water_dist[0] <= hab.water_dist[1] && !hab.cover.is_empty() && !hab.note.is_empty());
        }
        assert_eq!(h.species.len(), catalog.plants.len());
    }

    #[test]
    fn clumps_and_water_distance() {
        for (x, y) in [(0, 0), (-7, 3), (1000, -1000), (5, 9)] {
            let c = clump(x, y, 3);
            assert!((0.2..=1.8).contains(&c));
            assert_eq!(c, clump(x, y, 3));
        }
        let wet: Vec<bool> = (0..25).map(|i| i == 12).collect();
        let d = distance_to_water(&wet, 5, 16);
        assert_eq!((d[12], d[11], d[10], d[0]), (0, 1, 2, 4));
    }

    #[test]
    fn water_runs_down_the_valley() {
        // A V valley sloping south: everything drains to the bottom middle.
        let side = 9;
        let surface: Vec<i32> = (0..81).map(|i| ((i % 9) - 4i32).abs() * 100 + (8 - (i / 9)) * 10).collect();
        let acc = drainage(&surface, side);
        // The middle column gathers its own row and the inner rows' sides.
        assert!(acc[8 * 9 + 4] > acc[4 * 9 + 4] && acc[4 * 9 + 4] > acc[9 + 4]);
        assert_eq!(river_depth_dm(RIVER_KM2), 15);
        assert_eq!(river_depth_dm(RIVER_KM2 * 100.0), 35);
    }
}
