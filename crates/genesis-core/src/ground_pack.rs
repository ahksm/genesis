//! Ground packs: the untouched ground read from data instead of made from
//! the seed (`docs/pack-format.md`).
//!
//! A pack is an index and a blob of tiles, one tile per chunk of
//! [`CHUNK`] × [`CHUNK`] patches. A tile holds named, versioned layers of
//! integers, each compressed on its own. The index holds, per tile, where
//! it lies in the blob and its BLAKE3 hash; the hash of the index is the
//! hash of the pack and goes into the world's config, so the config digest
//! and every state hash are bound to the pack's content.
//!
//! The core does no I/O. The shell reads the index and hands it over with
//! a [`TileBytes`] reader; a tile is read only when the world asks for its
//! chunk, and its bytes are checked against the index before they are
//! used. Whatever the reader is, the ground is a pure function of the pack
//! hash: a reader that cannot give the right bytes stops the world instead
//! of letting it go another way.
//!
//! Chunks the pack has no tile for, and layers a tile lacks, come from the
//! fallback of the [`PackSpec`]: the procedural ground or flat land.

use crate::catalog::{Catalog, NO_SPECIES};
use crate::chunk::{CHUNK, CHUNK_CELLS, ChunkBase, ChunkPos, ChunkSource, CoarseTile};
use crate::params::{Fallback, PackSpec, TerrainSpec};
use crate::terrain::{FlatSource, Patch, ProceduralSource};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Version of the index format of a pack without an Earth reference.
pub const INDEX_FORMAT: u32 = 1;
/// Version of the index format of a pack tied to the Earth: format 1 and
/// then [`GeoRef`]. A pack without one is still written as format 1, so the
/// hashes of existing packs do not change.
pub const INDEX_FORMAT_GEO: u32 = 2;
/// Key of the pack hash.
const PACK_HASH_KEY: &str = "genesis.ground-pack.index.v1";
/// Key of a tile hash.
const TILE_HASH_KEY: &str = "genesis.ground-pack.tile.v1";

/// Height, dm (`ChunkBase::elevation`).
pub const LAYER_ELEVATION: &str = "elevation_dm";
/// Depth of the basin, dm; 0 is land (`ChunkBase::basin`).
pub const LAYER_BASIN: &str = "basin_dm";
/// How broken the ground is (`ChunkBase::rugged`).
pub const LAYER_RUGGED: &str = "rugged";
/// Plant species: an index into [`PackIndex::species`], or
/// [`PACK_NO_SPECIES`] (`ChunkBase::species`).
pub const LAYER_SPECIES: &str = "plant_species";
/// How much of the species the patch can carry (`ChunkBase::richness`).
pub const LAYER_RICHNESS: &str = "plant_richness";
/// [`LAYER_SPECIES`]: no plant.
pub const PACK_NO_SPECIES: i64 = u16::MAX as i64;

/// A layer this program reads: its name, the one version it understands
/// and the range of its values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownLayer {
    pub name: &'static str,
    pub version: u32,
    pub min: i64,
    pub max: i64,
}

/// The layers the ground of a chunk is made of, in the order of
/// [`ChunkBase`]. A layer of another name is carried in the pack and not
/// read by this program; a known name with another version is refused.
pub const KNOWN_LAYERS: [KnownLayer; 5] = [
    KnownLayer { name: LAYER_ELEVATION, version: 1, min: -1_000_000, max: 1_000_000 },
    KnownLayer { name: LAYER_BASIN, version: 1, min: 0, max: 255 },
    KnownLayer { name: LAYER_RUGGED, version: 1, min: 0, max: 255 },
    KnownLayer { name: LAYER_SPECIES, version: 1, min: 0, max: PACK_NO_SPECIES },
    KnownLayer { name: LAYER_RICHNESS, version: 1, min: 0, max: 255 },
];

/// A layer of a pack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerInfo {
    pub name: String,
    pub version: u32,
}

/// Where a tile lies in the blob and what its bytes hash to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileEntry {
    pub pos: ChunkPos,
    pub offset: u64,
    pub len: u32,
    pub hash: [u8; 32],
}

/// The index of a pack (`index.bin`, postcard). Field order is the format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackIndex {
    /// [`INDEX_FORMAT`].
    pub format: u32,
    pub id: String,
    pub version: u32,
    /// Layers a tile may hold; a tile names them by their place here.
    pub layers: Vec<LayerInfo>,
    /// Plant species ids of [`LAYER_SPECIES`]: matched against the
    /// world's catalog by id, so the catalog may add species.
    pub species: Vec<String>,
    /// Sorted by position (map order), one per chunk.
    pub tiles: Vec<TileEntry>,
    /// Where on the Earth the patches lie (format 2); `None` for ground
    /// that is not the Earth's (format 1).
    pub geo: Option<GeoRef>,
}

/// Where the patches of a pack lie on the Earth. It is for people (the
/// page shows latitude, longitude and the nearest named place): the world's
/// rules do not read it. Angles are in 1e-7 degrees, so the index holds no
/// floating point.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoRef {
    /// How a patch maps to the Earth: [`PROJECTION_AEQD_SPHERE`].
    pub projection: String,
    /// Latitude of the centre of patch (0, 0), 1e-7 degrees, north positive.
    pub origin_lat_e7: i32,
    /// Longitude of the centre of patch (0, 0), 1e-7 degrees, east positive.
    pub origin_lon_e7: i32,
    /// Side of a patch on the ground, mm.
    pub patch_mm: u32,
    /// Name of the region the pack covers, for people.
    pub region: String,
    /// Named places, for «12 km north-west of …».
    pub places: Vec<GeoPlace>,
}

/// Patch (x, y) is x · side metres east and y · side metres south of the
/// origin, measured as an azimuthal equidistant projection of a sphere of
/// radius 6 371 008.8 m (the IUGG mean radius) centred on the origin:
/// distances and directions from the origin are true, other distances are
/// off by less than 0.4 % within 500 km of it. The math is in the shell
/// (`genesis_pack::earth`) and in the page: the core holds no floating point.
pub const PROJECTION_AEQD_SPHERE: &str = "aeqd-sphere-v1";

/// A named place of a [`GeoRef`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoPlace {
    pub name: String,
    /// What it is: `site`, `river`, `lake`, `park`, `country`, …
    pub kind: String,
    pub lat_e7: i32,
    pub lon_e7: i32,
}

/// Format 1 of the index: [`PackIndex`] without `geo`.
#[derive(Serialize, Deserialize)]
struct IndexV1 {
    format: u32,
    id: String,
    version: u32,
    layers: Vec<LayerInfo>,
    species: Vec<String>,
    tiles: Vec<TileEntry>,
}

impl PackIndex {
    pub fn encode(&self) -> Vec<u8> {
        match &self.geo {
            None => postcard::to_allocvec(&IndexV1 {
                format: self.format,
                id: self.id.clone(),
                version: self.version,
                layers: self.layers.clone(),
                species: self.species.clone(),
                tiles: self.tiles.clone(),
            }),
            Some(_) => postcard::to_allocvec(self),
        }
        .expect("an index serializes")
    }

    /// Reads and checks an index.
    pub fn decode(bytes: &[u8]) -> Result<PackIndex, String> {
        let unreadable = |e: postcard::Error| format!("оглавление пакета не читается: {e}");
        let format: u32 = postcard::take_from_bytes::<u32>(bytes).map_err(unreadable)?.0;
        let index = match format {
            INDEX_FORMAT => {
                let (v1, rest): (IndexV1, _) = postcard::take_from_bytes(bytes).map_err(unreadable)?;
                if !rest.is_empty() {
                    return Err("после оглавления пакета лишние байты".into());
                }
                PackIndex {
                    format: v1.format,
                    id: v1.id,
                    version: v1.version,
                    layers: v1.layers,
                    species: v1.species,
                    tiles: v1.tiles,
                    geo: None,
                }
            }
            INDEX_FORMAT_GEO => {
                let (index, rest): (PackIndex, _) = postcard::take_from_bytes(bytes).map_err(unreadable)?;
                if !rest.is_empty() {
                    return Err("после оглавления пакета лишние байты".into());
                }
                let Some(geo) = &index.geo else {
                    return Err("an index of format 2 must hold its Earth reference".into());
                };
                if geo.projection != PROJECTION_AEQD_SPHERE {
                    return Err(format!("unknown projection «{}» of the Earth reference", geo.projection));
                }
                if geo.patch_mm == 0
                    || !(-900_000_000..=900_000_000).contains(&geo.origin_lat_e7)
                    || !(-1_800_000_000..=1_800_000_000).contains(&geo.origin_lon_e7)
                {
                    return Err("the Earth reference of the pack is out of range".into());
                }
                index
            }
            other => {
                return Err(format!(
                    "оглавление пакета в формате v{other}, эта программа понимает v{INDEX_FORMAT} и v{INDEX_FORMAT_GEO}"
                ));
            }
        };
        for (i, layer) in index.layers.iter().enumerate() {
            if index.layers[..i].iter().any(|l| l.name == layer.name) {
                return Err(format!("слой «{}» указан в пакете дважды", layer.name));
            }
            if let Some(known) = KNOWN_LAYERS.iter().find(|k| k.name == layer.name)
                && known.version != layer.version
            {
                return Err(format!(
                    "слой «{}» в пакете версии {}, эта программа читает версию {}",
                    layer.name, layer.version, known.version
                ));
            }
        }
        if index.layers.len() > usize::from(u16::MAX) || index.species.len() >= PACK_NO_SPECIES as usize {
            return Err("в пакете слишком много слоёв или видов".into());
        }
        if !index.tiles.windows(2).all(|w| w[0].pos < w[1].pos) {
            return Err("плитки в оглавлении пакета не по порядку или повторяются".into());
        }
        Ok(index)
    }

    /// The tile of a chunk, if the pack has one.
    pub fn find(&self, pos: ChunkPos) -> Option<&TileEntry> {
        self.tiles.binary_search_by(|t| t.pos.cmp(&pos)).ok().map(|i| &self.tiles[i])
    }

    /// Place of a layer in [`PackIndex::layers`].
    pub fn layer(&self, name: &str) -> Option<u16> {
        self.layers.iter().position(|l| l.name == name).map(|i| i as u16)
    }
}

/// The hash of a pack: BLAKE3 of its index bytes.
pub fn pack_hash(index_bytes: &[u8]) -> [u8; 32] {
    blake3::derive_key(PACK_HASH_KEY, index_bytes)
}

/// The hash of a tile's bytes, as the index holds it.
pub fn tile_hash(tile_bytes: &[u8]) -> [u8; 32] {
    blake3::derive_key(TILE_HASH_KEY, tile_bytes)
}

/// Lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Tiles.
// ---------------------------------------------------------------------------

/// One layer of a tile: the place of the layer in the index, the
/// compressed plane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct TilePlane {
    layer: u16,
    data: Vec<u8>,
}

/// A tile as stored (postcard).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct TileFile {
    planes: Vec<TilePlane>,
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn get_varint(bytes: &[u8], at: &mut usize) -> Result<u64, String> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *bytes.get(*at).ok_or("плоскость слоя оборвана")?;
        *at += 1;
        v |= u64::from(b & 0x7f) << shift;
        if b < 0x80 {
            return Ok(v);
        }
    }
    Err("число в плоскости слоя слишком длинное".into())
}

/// How a plane is packed: its first byte.
///
/// - [`PACK_DELTA`]: each value minus its west neighbour (at the west edge
///   its north neighbour; the first value minus 0), zigzag, LEB128.
///   Smooth relief: one or two bytes a patch.
/// - [`PACK_OFFSET`]: the least value (zigzag, LEB128), then each value
///   minus it, LEB128. Sparse layers and classes.
/// - [`PACK_BYTES`]: the least value, then one byte a patch, the value
///   minus it. Noise of small numbers.
///
/// In the first two a 0 token starts a run: the next number is its length
/// minus one, of zero differences (delta) or of least values (offset).
const PACK_DELTA: u8 = 0;
const PACK_OFFSET: u8 = 1;
const PACK_BYTES: u8 = 2;

fn zigzag(d: i64) -> u64 {
    ((d << 1) ^ (d >> 63)) as u64
}

fn unzigzag(z: u64) -> i64 {
    ((z >> 1) as i64) ^ -((z & 1) as i64)
}

/// The west neighbour, at the west edge the north one, 0 for the first.
fn neighbour(values: &[i64], li: usize) -> i64 {
    let side = CHUNK as usize;
    if !li.is_multiple_of(side) {
        values[li - 1]
    } else if li >= side {
        values[li - side]
    } else {
        0
    }
}

/// Tokens of numbers ≥ 0 where 0 starts a run of zeros.
fn put_runs(out: &mut Vec<u8>, numbers: impl Iterator<Item = u64>) {
    let mut zeros = 0u64;
    for n in numbers {
        if n == 0 {
            zeros += 1;
            continue;
        }
        if zeros > 0 {
            out.push(0);
            put_varint(out, zeros - 1);
            zeros = 0;
        }
        put_varint(out, n);
    }
    if zeros > 0 {
        out.push(0);
        put_varint(out, zeros - 1);
    }
}

/// A plane of [`CHUNK_CELLS`] values, compressed the shortest of three
/// ways ([`PACK_DELTA`], [`PACK_OFFSET`], [`PACK_BYTES`]). A constant
/// layer takes a few bytes.
pub fn encode_plane(values: &[i64]) -> Vec<u8> {
    assert_eq!(values.len(), CHUNK_CELLS, "a plane has one value per patch");
    let mut delta = vec![PACK_DELTA];
    put_runs(&mut delta, (0..CHUNK_CELLS).map(|li| zigzag(values[li].wrapping_sub(neighbour(values, li)))));
    let least = values.iter().copied().min().unwrap_or(0);
    let mut offset = vec![PACK_OFFSET];
    put_varint(&mut offset, zigzag(least));
    put_runs(&mut offset, values.iter().map(|v| v.wrapping_sub(least) as u64));
    let mut best = if offset.len() < delta.len() { offset } else { delta };
    if values.iter().all(|v| v.wrapping_sub(least) <= 255) && CHUNK_CELLS + 11 < best.len() {
        best = vec![PACK_BYTES];
        put_varint(&mut best, zigzag(least));
        best.extend(values.iter().map(|v| v.wrapping_sub(least) as u8));
    }
    best
}

/// The inverse of [`encode_plane`]; refuses anything that is not exactly
/// one plane.
pub fn decode_plane(bytes: &[u8]) -> Result<Vec<i64>, String> {
    let (&mode, bytes) = bytes.split_first().ok_or("пустая плоскость слоя")?;
    let mut at = 0;
    let least = match mode {
        PACK_DELTA => 0,
        PACK_OFFSET | PACK_BYTES => unzigzag(get_varint(bytes, &mut at)?),
        _ => return Err(format!("неизвестный способ сжатия плоскости слоя: {mode}")),
    };
    if mode == PACK_BYTES {
        if bytes.len() - at != CHUNK_CELLS {
            return Err("в плоскости слоя не столько значений, сколько участков в квадрате".into());
        }
        return Ok(bytes[at..].iter().map(|b| least.wrapping_add(i64::from(*b))).collect());
    }
    let mut values = Vec::with_capacity(CHUNK_CELLS);
    while at < bytes.len() {
        let token = get_varint(bytes, &mut at)?;
        let (n, run) = if token == 0 { (0, get_varint(bytes, &mut at)?.saturating_add(1)) } else { (token, 1) };
        if run > (CHUNK_CELLS - values.len()) as u64 {
            return Err("в плоскости слоя больше значений, чем участков в квадрате".into());
        }
        for _ in 0..run {
            let v = if mode == PACK_DELTA {
                neighbour(&values, values.len()).wrapping_add(unzigzag(n))
            } else {
                least.wrapping_add(n as i64)
            };
            values.push(v);
        }
    }
    if values.len() != CHUNK_CELLS {
        return Err("в плоскости слоя меньше значений, чем участков в квадрате".into());
    }
    Ok(values)
}

/// Reads the bytes of the tile blob: the shell's side of a pack (a file,
/// or memory in tests). Must give the same bytes for the same range every
/// time; the core checks them against the index anyway.
pub trait TileBytes: Send + Sync {
    fn read(&self, offset: u64, len: u32) -> Result<Vec<u8>, String>;
}

/// A blob held in memory.
impl TileBytes for Vec<u8> {
    fn read(&self, offset: u64, len: u32) -> Result<Vec<u8>, String> {
        let start = usize::try_from(offset).map_err(|_| "смещение плитки вне файла".to_string())?;
        start
            .checked_add(len as usize)
            .and_then(|end| self.get(start..end))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| "плитка за концом файла плиток".to_string())
    }
}

/// Makes a pack tile by tile: the pure half of a pack builder. The shell
/// appends the bytes [`PackBuilder::add`] returns to the blob, in the order
/// they come, and writes [`PackBuilder::finish`] as the index.
#[derive(Clone, Debug)]
pub struct PackBuilder {
    index: PackIndex,
    end: u64,
}

impl PackBuilder {
    /// A pack whose species layer names the species of `species` (ids, in
    /// the order of the values).
    pub fn new(id: &str, version: u32, species: Vec<String>) -> Self {
        let index = PackIndex {
            format: INDEX_FORMAT,
            id: id.into(),
            version,
            layers: Vec::new(),
            species,
            tiles: Vec::new(),
            geo: None,
        };
        Self { index, end: 0 }
    }

    /// Ties the pack to the Earth (index format 2).
    pub fn geo(&mut self, geo: GeoRef) {
        self.index.format = INDEX_FORMAT_GEO;
        self.index.geo = Some(geo);
    }

    /// Declares a layer (a known one must have its known version) and
    /// returns its place.
    pub fn layer(&mut self, name: &str, version: u32) -> Result<u16, String> {
        if let Some(at) = self.index.layer(name) {
            return if self.index.layers[usize::from(at)].version == version {
                Ok(at)
            } else {
                Err(format!("слой «{name}» уже объявлен с другой версией"))
            };
        }
        if KNOWN_LAYERS.iter().any(|k| k.name == name && k.version != version) {
            return Err(format!("слой «{name}» этой программой читается в другой версии"));
        }
        self.index.layers.push(LayerInfo { name: name.into(), version });
        Ok((self.index.layers.len() - 1) as u16)
    }

    /// Adds the tile of a chunk from its planes (place of the layer,
    /// values) and returns the bytes to append to the blob.
    pub fn add(&mut self, pos: ChunkPos, planes: &[(u16, &[i64])]) -> Result<Vec<u8>, String> {
        if self.index.tiles.iter().any(|t| t.pos == pos) {
            return Err(format!("квадрат ({}, {}) уже есть в пакете", pos.cx, pos.cy));
        }
        let mut tile = TileFile { planes: Vec::with_capacity(planes.len()) };
        for (layer, values) in planes {
            let info = self.index.layers.get(usize::from(*layer)).ok_or("слой не объявлен")?;
            if values.len() != CHUNK_CELLS {
                return Err(format!("в слое «{}» не {CHUNK_CELLS} значений", info.name));
            }
            if let Some(k) = KNOWN_LAYERS.iter().find(|k| k.name == info.name)
                && values.iter().any(|v| !(k.min..=k.max).contains(v))
            {
                return Err(format!("значение слоя «{}» вне {}..={}", k.name, k.min, k.max));
            }
            if info.name == LAYER_SPECIES
                && values.iter().any(|v| *v != PACK_NO_SPECIES && *v >= self.index.species.len() as i64)
            {
                return Err("номер вида вне списка видов пакета".into());
            }
            tile.planes.push(TilePlane { layer: *layer, data: encode_plane(values) });
        }
        let bytes = postcard::to_allocvec(&tile).expect("a tile serializes");
        let len = u32::try_from(bytes.len()).map_err(|_| "плитка больше 4 ГБ".to_string())?;
        self.index.tiles.push(TileEntry { pos, offset: self.end, len, hash: tile_hash(&bytes) });
        self.end += u64::from(len);
        Ok(bytes)
    }

    /// Adds a generated chunk: the known layers named in `layers` (all of
    /// them for a full copy). Species are written as indexes into the
    /// builder's species list, matched by the catalog's ids.
    pub fn add_base(&mut self, base: &ChunkBase, catalog: &Catalog, layers: &[&str]) -> Result<Vec<u8>, String> {
        let mut planes: Vec<(u16, Vec<i64>)> = Vec::new();
        for name in layers {
            let values: Vec<i64> = match *name {
                LAYER_ELEVATION => base.elevation.iter().map(|v| i64::from(*v)).collect(),
                LAYER_BASIN => base.basin.iter().map(|v| i64::from(*v)).collect(),
                LAYER_RUGGED => base.rugged.iter().map(|v| i64::from(*v)).collect(),
                LAYER_RICHNESS => base.richness.iter().map(|v| i64::from(*v)).collect(),
                LAYER_SPECIES => {
                    let mut values = Vec::with_capacity(CHUNK_CELLS);
                    for s in base.species.iter() {
                        let v = match catalog.plant(*s) {
                            None => PACK_NO_SPECIES,
                            Some(p) => self
                                .index
                                .species
                                .iter()
                                .position(|id| *id == p.id)
                                .ok_or_else(|| format!("вида «{}» нет в списке видов пакета", p.id))?
                                as i64,
                        };
                        values.push(v);
                    }
                    values
                }
                other => return Err(format!("слой «{other}» не берётся из квадрата местности")),
            };
            let version = KNOWN_LAYERS.iter().find(|k| k.name == *name).map_or(1, |k| k.version);
            planes.push((self.layer(name, version)?, values));
        }
        let refs: Vec<(u16, &[i64])> = planes.iter().map(|(l, v)| (*l, v.as_slice())).collect();
        self.add(base.pos, &refs)
    }

    /// The index, tiles sorted by position, and its bytes.
    pub fn finish(mut self) -> (PackIndex, Vec<u8>) {
        self.index.tiles.sort_by_key(|t| t.pos);
        let bytes = self.index.encode();
        (self.index, bytes)
    }
}

// ---------------------------------------------------------------------------
// The source.
// ---------------------------------------------------------------------------

/// The ground where the pack has none.
#[derive(Clone)]
enum Outside {
    Procedural(Box<ProceduralSource>),
    Flat(i32),
}

impl Outside {
    fn generate(&self, pos: ChunkPos, catalog: &Catalog) -> ChunkBase {
        match self {
            Outside::Procedural(source) => source.generate(pos, catalog),
            Outside::Flat(elevation) => {
                let e = *elevation;
                FlatSource::with(move |_, _| Patch::land(e)).generate(pos, catalog)
            }
        }
    }
}

/// Ground from a pack, bound to it by the hash of its index.
#[derive(Clone)]
pub struct PackSource {
    spec: TerrainSpec,
    index: Arc<PackIndex>,
    bytes: Arc<dyn TileBytes>,
    outside: Outside,
    /// Places in the index of the five known layers, in [`KNOWN_LAYERS`] order.
    slots: [Option<u16>; 5],
}

impl std::fmt::Debug for PackSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackSource").field("spec", &self.spec).field("tiles", &self.index.tiles.len()).finish()
    }
}

impl PackSource {
    /// The source of a world whose terrain spec is `spec`, on the pack
    /// whose index the shell has read. Refused if the index is not the one
    /// the spec names.
    pub fn open(spec: &TerrainSpec, seed: u64, index_bytes: &[u8], bytes: Arc<dyn TileBytes>) -> Result<Self, String> {
        let TerrainSpec::Pack(PackSpec { id, version, hash, fallback }) = spec else {
            return Err("мир не на пакете местности".into());
        };
        let found = hex(&pack_hash(index_bytes));
        if found != *hash {
            return Err(format!(
                "пакет местности не тот, на котором создан мир: у мира «{id}» v{version} с хешем {hash}, у пакета \
                 хеш {found}"
            ));
        }
        let index = PackIndex::decode(index_bytes)?;
        if index.id != *id || index.version != *version {
            return Err(format!(
                "в пакете с нужным хешем записаны «{}» v{}, а мир ждёт «{id}» v{version}",
                index.id, index.version
            ));
        }
        let slots = KNOWN_LAYERS.map(|k| index.layer(k.name));
        let outside = match fallback {
            Fallback::Procedural(params) => Outside::Procedural(Box::new(ProceduralSource::new(seed, *params))),
            Fallback::Flat { elevation_dm } => Outside::Flat(*elevation_dm),
        };
        Ok(Self { spec: spec.clone(), index: Arc::new(index), bytes, outside, slots })
    }

    pub fn index(&self) -> &PackIndex {
        &self.index
    }

    /// The planes of the known layers of a tile, by place of layer, or why
    /// the tile is not the one the index names.
    fn planes(&self, entry: &TileEntry) -> Result<Vec<(u16, Vec<i64>)>, String> {
        let bytes = self.bytes.read(entry.offset, entry.len)?;
        if bytes.len() != entry.len as usize || tile_hash(&bytes) != entry.hash {
            return Err("её байты не совпадают с хешем в оглавлении (файл изменён или повреждён)".into());
        }
        let tile: TileFile = postcard::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let mut planes = Vec::with_capacity(tile.planes.len());
        for plane in tile.planes {
            let info = self.index.layers.get(usize::from(plane.layer)).ok_or("слой вне оглавления")?;
            // Layers this program does not read are not even unpacked.
            let Some(known) = KNOWN_LAYERS.iter().find(|k| k.name == info.name) else { continue };
            let values = decode_plane(&plane.data)?;
            if values.iter().any(|v| !(known.min..=known.max).contains(v)) {
                return Err(format!("значение слоя «{}» вне допустимого", known.name));
            }
            planes.push((plane.layer, values));
        }
        Ok(planes)
    }

    /// The ground of a chunk, or why its tile cannot be read. A world
    /// calls [`ChunkSource::generate`], which stops on a broken tile: the
    /// world cannot go on another way and stay the same world.
    pub fn try_generate(&self, pos: ChunkPos, catalog: &Catalog) -> Result<ChunkBase, String> {
        let Some(entry) = self.index.find(pos) else { return Ok(self.outside.generate(pos, catalog)) };
        let planes = self.planes(entry).map_err(|why| {
            format!("пакет местности «{}»: плитка квадрата ({}, {}) не читается: {why}", self.index.id, pos.cx, pos.cy)
        })?;
        let plane =
            |k: usize| self.slots[k].and_then(|slot| planes.iter().find(|(layer, _)| *layer == slot)).map(|(_, v)| v);
        // A layer the tile lacks comes from the fallback ground.
        let mut base = if (0..KNOWN_LAYERS.len()).all(|k| plane(k).is_some()) {
            ChunkBase {
                pos,
                elevation: vec![0; CHUNK_CELLS].into(),
                basin: vec![0; CHUNK_CELLS].into(),
                rugged: vec![0; CHUNK_CELLS].into(),
                species: vec![NO_SPECIES; CHUNK_CELLS].into(),
                richness: vec![0; CHUNK_CELLS].into(),
            }
        } else {
            self.outside.generate(pos, catalog)
        };
        // Values were range-checked when the tile was read.
        if let Some(v) = plane(0) {
            base.elevation.iter_mut().zip(v).for_each(|(o, v)| *o = *v as i32);
        }
        if let Some(v) = plane(1) {
            base.basin.iter_mut().zip(v).for_each(|(o, v)| *o = *v as u8);
        }
        if let Some(v) = plane(2) {
            base.rugged.iter_mut().zip(v).for_each(|(o, v)| *o = *v as u8);
        }
        if let Some(v) = plane(3) {
            // The pack's species by id in the world's catalog; one the
            // catalog does not have grows nowhere.
            let map: Vec<u16> = self
                .index
                .species
                .iter()
                .map(|id| catalog.plants.iter().position(|p| p.id == *id).map_or(NO_SPECIES, |s| s as u16))
                .collect();
            base.species.iter_mut().zip(v).for_each(|(o, v)| *o = map.get(*v as usize).copied().unwrap_or(NO_SPECIES));
        }
        if let Some(v) = plane(4) {
            base.richness.iter_mut().zip(v).for_each(|(o, v)| *o = *v as u8);
        }
        Ok(base)
    }
}

impl ChunkSource for PackSource {
    fn spec(&self) -> &TerrainSpec {
        &self.spec
    }

    fn geo(&self) -> Option<&GeoRef> {
        self.index.geo.as_ref()
    }

    fn generate(&self, pos: ChunkPos, catalog: &Catalog) -> ChunkBase {
        self.try_generate(pos, catalog).unwrap_or_else(|why| panic!("{why}"))
    }

    fn sketch(&self, pos: ChunkPos, catalog: &Catalog) -> CoarseTile {
        match (&self.outside, self.index.find(pos)) {
            (Outside::Procedural(source), None) => source.sketch(pos, catalog),
            _ => CoarseTile::reduce(&self.generate(pos, catalog)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plane(f: impl Fn(usize) -> i64) -> Vec<i64> {
        (0..CHUNK_CELLS).map(f).collect()
    }

    #[test]
    fn planes_round_trip() {
        let cases = [
            plane(|_| 0),
            plane(|_| -7),
            plane(|li| (li as i64 * 7919) % 1001 - 500),
            plane(|li| (li / 64) as i64 * 3 + (li % 64) as i64),
            plane(|li| if li % 3 == 0 { 1_000_000 } else { -1_000_000 }),
            plane(|li| if li == 4095 { i64::from(u16::MAX) } else { 0 }),
            plane(|li| (li as i64 * 7919) % 250 - 3),
            plane(|li| if li % 97 == 0 { 300 } else { 1 }),
            plane(|li| if li % 2 == 0 { i64::from(i32::MIN) } else { i64::from(i32::MAX) }),
        ];
        for values in cases {
            let bytes = encode_plane(&values);
            assert_eq!(decode_plane(&bytes).unwrap(), values);
        }
        // A constant layer takes a few bytes.
        assert!(encode_plane(&plane(|_| 255)).len() <= 7);
        assert!(encode_plane(&plane(|_| 0)).len() <= 4);
        // Noise of small numbers: one byte a patch, not two.
        let noisy = plane(|li| (li as i64 * 7919) % 250 - 3);
        assert!(encode_plane(&noisy).len() <= CHUNK_CELLS + 3);
        assert_eq!(encode_plane(&noisy)[0], PACK_BYTES);
        assert_eq!(encode_plane(&plane(|li| li as i64 * 1000))[0], PACK_DELTA);
        // A sparse layer: a few values in a sea of the least one.
        let sparse = plane(|li| if li % 97 == 0 { 300 } else { 1 });
        assert_eq!(encode_plane(&sparse)[0], PACK_OFFSET);
        assert!(encode_plane(&sparse).len() < 200);
    }

    #[test]
    fn broken_planes_are_refused() {
        let bytes = encode_plane(&plane(|li| li as i64));
        assert!(decode_plane(&bytes[..bytes.len() - 1]).is_err());
        let mut longer = bytes.clone();
        longer.push(2);
        assert!(decode_plane(&longer).is_err());
        assert!(decode_plane(&[0, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80]).is_err());
        assert!(decode_plane(&[]).is_err());
        assert!(decode_plane(&[0]).is_err());
        let mut other = bytes.clone();
        other[0] = 7;
        assert!(decode_plane(&other).is_err());
        let raw = encode_plane(&plane(|li| (li as i64 * 7919) % 250));
        assert_eq!(raw[0], PACK_BYTES);
        assert!(decode_plane(&raw[..raw.len() - 1]).is_err());
    }

    #[test]
    fn the_index_is_checked() {
        let mut b = PackBuilder::new("t", 1, vec!["a".into()]);
        let l = b.layer(LAYER_BASIN, 1).unwrap();
        assert!(b.layer(LAYER_BASIN, 2).is_err());
        assert!(b.layer(LAYER_RUGGED, 2).is_err());
        assert_eq!(b.layer("soil_class", 3).unwrap(), 1);
        let zeros = plane(|_| 0);
        b.add(ChunkPos { cy: 1, cx: 0 }, &[(l, &zeros)]).unwrap();
        b.add(ChunkPos { cy: 0, cx: 5 }, &[(l, &zeros)]).unwrap();
        assert!(b.add(ChunkPos { cy: 0, cx: 5 }, &[(l, &zeros)]).is_err());
        assert!(b.add(ChunkPos { cy: 2, cx: 5 }, &[(l, &plane(|_| 256))]).is_err());
        let (index, bytes) = b.finish();
        assert_eq!(index.tiles[0].pos, ChunkPos { cy: 0, cx: 5 });
        assert_eq!(PackIndex::decode(&bytes).unwrap(), index);
        assert!(index.find(ChunkPos { cy: 1, cx: 0 }).is_some());
        assert!(index.find(ChunkPos { cy: 1, cx: 1 }).is_none());
        let mut bad = index.clone();
        bad.tiles.swap(0, 1);
        assert!(PackIndex::decode(&bad.encode()).is_err());
        let mut bad = index.clone();
        bad.layers[0].version = 9;
        assert!(PackIndex::decode(&bad.encode()).is_err());
        let mut bad = index.clone();
        bad.format = 2;
        assert!(PackIndex::decode(&bad.encode()).is_err());
        let mut bad = index;
        bad.format = 3;
        assert!(PackIndex::decode(&bad.encode()).is_err());
    }

    #[test]
    fn an_earth_reference_makes_format_2() {
        let mut b = PackBuilder::new("t", 1, vec![]);
        let (plain, plain_bytes) = PackBuilder::new("t", 1, vec![]).finish();
        assert_eq!(plain.format, INDEX_FORMAT);
        let geo = GeoRef {
            projection: PROJECTION_AEQD_SPHERE.into(),
            origin_lat_e7: 54_025_333,
            origin_lon_e7: 359_302_000,
            patch_mm: 75_000,
            region: "Lower Omo".into(),
            places: vec![GeoPlace { name: "KHS".into(), kind: "site".into(), lat_e7: 54_025_333, lon_e7: 359_302_000 }],
        };
        b.geo(geo.clone());
        let (index, bytes) = b.finish();
        assert_eq!(index.format, INDEX_FORMAT_GEO);
        let back = PackIndex::decode(&bytes).unwrap();
        assert_eq!(back.geo.as_ref(), Some(&geo));
        assert_ne!(pack_hash(&bytes), pack_hash(&plain_bytes));
        // A format-1 index stays byte for byte what it was.
        assert_eq!(PackIndex::decode(&plain_bytes).unwrap().geo, None);
        let mut far = index.clone();
        far.geo.as_mut().unwrap().origin_lat_e7 = 900_000_001;
        assert!(PackIndex::decode(&far.encode()).is_err());
        let mut odd = index;
        odd.geo.as_mut().unwrap().projection = "mercator".into();
        assert!(PackIndex::decode(&odd.encode()).is_err());
    }
}
