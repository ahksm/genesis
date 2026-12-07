//! Ground packs on disk (`docs/pack-format.md`): the shell's half.
//!
//! A ground pack is a folder:
//!
//! - `pack.json` — format, id, version, name and sources, for people;
//! - `index.bin` — the index ([`PackIndex`]): layers, species, and per
//!   tile its place in `tiles.bin` and its hash. The hash of this file is
//!   the hash of the pack;
//! - `tiles.bin` — the tiles, one after another.
//!
//! The index is read whole when a pack is opened; a tile is read only when
//! the world asks for its chunk ([`FileTiles`]). The core checks every
//! tile against the index, so nothing here can change a world unnoticed.

use crate::PackError;
use genesis_core::ground_pack::{KNOWN_LAYERS, PackBuilder, PackIndex, hex, pack_hash};
use genesis_core::{
    CHUNK_CELLS, ChunkPos, ChunkSource, Fallback, PackSource, PackSpec, ProcParams, ProceduralSource, TerrainSpec,
    TileBytes, WorldConfig, find_start,
};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Format of a ground pack's `pack.json`.
pub const GROUND_FORMAT: &str = "genesis.ground.v1";
pub const PACK_JSON: &str = "pack.json";
pub const INDEX_BIN: &str = "index.bin";
pub const TILES_BIN: &str = "tiles.bin";
/// Id of the test pack `genesis pack build-test` makes.
pub const TEST_ID: &str = "genesis.test-ground";

/// `pack.json` of a ground pack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundMeta {
    /// [`GROUND_FORMAT`].
    pub format: String,
    pub id: String,
    pub version: u32,
    /// Name for people, in Russian.
    pub name: String,
    /// Where the data come from, with their licences: shown to people.
    #[serde(default)]
    pub sources: Vec<String>,
    /// The built-in content pack (plants, climate, diseases) a world on
    /// this ground should use: its plant layer names that pack's species.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

fn err(file: &str, message: impl Into<String>) -> PackError {
    PackError { file: file.into(), message: message.into() }
}

/// The OS text of an I/O error is English; the owner reads Russian.
fn io_err(file: &str, e: &std::io::Error) -> PackError {
    let why = match e.kind() {
        std::io::ErrorKind::NotFound => "нет файла",
        std::io::ErrorKind::PermissionDenied => "нет прав на чтение или запись",
        std::io::ErrorKind::UnexpectedEof => "файл короче, чем записано в оглавлении",
        _ => "файл не читается или не пишется",
    };
    err(file, format!("{why} ({e})"))
}

/// The tiles file, read a tile at a time.
pub struct FileTiles {
    file: Mutex<File>,
}

impl TileBytes for FileTiles {
    fn read(&self, offset: u64, len: u32) -> Result<Vec<u8>, String> {
        let mut file = self.file.lock().unwrap_or_else(|p| p.into_inner());
        let mut out = vec![0u8; len as usize];
        file.seek(SeekFrom::Start(offset))
            .and_then(|_| file.read_exact(&mut out))
            .map_err(|e| io_err(TILES_BIN, &e).message)?;
        Ok(out)
    }
}

/// An opened ground pack: its description, its index, its hash, and the
/// tiles file kept open.
pub struct GroundPack {
    pub dir: PathBuf,
    pub meta: GroundMeta,
    pub index: PackIndex,
    index_bytes: Vec<u8>,
    /// Hash of the pack, lowercase hex.
    pub hash: String,
    tiles: Arc<FileTiles>,
    /// Size of `tiles.bin`, bytes.
    pub tiles_len: u64,
}

impl GroundPack {
    /// Opens the pack in `dir` and checks its description and index (not
    /// the tiles: see [`GroundPack::check_tiles`]).
    pub fn open(dir: &Path) -> Result<GroundPack, PackError> {
        if !dir.join(PACK_JSON).is_file() {
            return Err(err(PACK_JSON, format!("нет файла: в папке {} нет пакета местности", dir.display())));
        }
        let text = std::fs::read_to_string(dir.join(PACK_JSON)).map_err(|e| io_err(PACK_JSON, &e))?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let meta: GroundMeta = serde_json::from_str(text)
            .map_err(|e| err(PACK_JSON, format!("не тот JSON (строка {}, столбец {}): {e}", e.line(), e.column())))?;
        if meta.format != GROUND_FORMAT {
            return Err(err(
                PACK_JSON,
                format!("формат «{}», а эта программа читает пакеты местности «{GROUND_FORMAT}»", meta.format),
            ));
        }
        let index_bytes = std::fs::read(dir.join(INDEX_BIN)).map_err(|e| io_err(INDEX_BIN, &e))?;
        let index = PackIndex::decode(&index_bytes).map_err(|m| err(INDEX_BIN, m))?;
        if index.id != meta.id || index.version != meta.version {
            return Err(err(
                INDEX_BIN,
                format!(
                    "в оглавлении «{}» v{}, а в {PACK_JSON} «{}» v{}",
                    index.id, index.version, meta.id, meta.version
                ),
            ));
        }
        let file = File::open(dir.join(TILES_BIN)).map_err(|e| io_err(TILES_BIN, &e))?;
        let tiles_len = file.metadata().map_err(|e| io_err(TILES_BIN, &e))?.len();
        if let Some(t) = index.tiles.iter().find(|t| t.offset.saturating_add(u64::from(t.len)) > tiles_len) {
            return Err(err(
                TILES_BIN,
                format!("файл короче, чем записано в оглавлении (плитка квадрата ({}, {}))", t.pos.cx, t.pos.cy),
            ));
        }
        Ok(GroundPack {
            dir: dir.to_path_buf(),
            hash: hex(&pack_hash(&index_bytes)),
            meta,
            index,
            index_bytes,
            tiles: Arc::new(FileTiles { file: Mutex::new(file) }),
            tiles_len,
        })
    }

    /// The terrain spec of a world on this pack.
    pub fn spec(&self, fallback: Fallback) -> TerrainSpec {
        TerrainSpec::Pack(PackSpec {
            id: self.meta.id.clone(),
            version: self.meta.version,
            hash: self.hash.clone(),
            fallback,
        })
    }

    /// The source of a world whose terrain is `spec`: refused when the
    /// spec names another pack.
    pub fn source(&self, spec: &TerrainSpec, seed: u64) -> Result<PackSource, String> {
        PackSource::open(spec, seed, &self.index_bytes, self.tiles.clone())
    }

    /// Reads every tile and checks it against the index: what a world on
    /// the pack would find. Returns the number of tiles.
    pub fn check_tiles(&self, catalog: &genesis_core::Catalog) -> Result<usize, PackError> {
        let spec = self.spec(Fallback::Flat { elevation_dm: 0 });
        let source = self.source(&spec, 0).map_err(|m| err(INDEX_BIN, m))?;
        for t in &self.index.tiles {
            source.try_generate(t.pos, catalog).map_err(|m| err(TILES_BIN, m))?;
        }
        Ok(self.index.tiles.len())
    }

    /// Layers of the pack this program reads, and the others (carried,
    /// not read).
    pub fn layers(&self) -> (Vec<String>, Vec<String>) {
        let (mut known, mut other) = (Vec::new(), Vec::new());
        for l in &self.index.layers {
            let name = format!("{} v{}", l.name, l.version);
            if KNOWN_LAYERS.iter().any(|k| k.name == l.name) { known.push(name) } else { other.push(name) }
        }
        (known, other)
    }
}

/// Writes a pack tile by tile, so that a pack larger than memory can be
/// made: the tiles go to `tiles.bin` as they come, the index and
/// `pack.json` are written at the end.
pub struct PackWriter {
    dir: PathBuf,
    meta: GroundMeta,
    builder: PackBuilder,
    tiles: BufWriter<File>,
}

impl PackWriter {
    /// Starts a pack in `dir` (made if missing; must hold no pack). Its
    /// species layer names the species `species` (ids, in value order).
    pub fn create(dir: &Path, meta: GroundMeta, species: Vec<String>) -> Result<PackWriter, PackError> {
        if meta.format != GROUND_FORMAT || meta.id.is_empty() {
            return Err(err(PACK_JSON, format!("у пакета должны быть формат «{GROUND_FORMAT}» и имя")));
        }
        if dir.join(PACK_JSON).exists() || dir.join(INDEX_BIN).exists() || dir.join(TILES_BIN).exists() {
            return Err(err(PACK_JSON, format!("в папке {} уже есть пакет", dir.display())));
        }
        std::fs::create_dir_all(dir).map_err(|e| io_err(TILES_BIN, &e))?;
        let tiles = BufWriter::new(File::create(dir.join(TILES_BIN)).map_err(|e| io_err(TILES_BIN, &e))?);
        let builder = PackBuilder::new(&meta.id, meta.version, species);
        Ok(PackWriter { dir: dir.to_path_buf(), meta, builder, tiles })
    }

    /// Ties the pack to the Earth: see [`PackBuilder::geo`].
    pub fn geo(&mut self, geo: genesis_core::ground_pack::GeoRef) {
        self.builder.geo(geo);
    }

    /// Declares a layer: see [`PackBuilder::layer`].
    pub fn layer(&mut self, name: &str, version: u32) -> Result<u16, PackError> {
        self.builder.layer(name, version).map_err(|m| err(INDEX_BIN, m))
    }

    /// Adds the tile of a chunk from its planes: see [`PackBuilder::add`].
    pub fn add(&mut self, pos: ChunkPos, planes: &[(u16, &[i64])]) -> Result<(), PackError> {
        let bytes = self.builder.add(pos, planes).map_err(|m| err(TILES_BIN, m))?;
        self.tiles.write_all(&bytes).map_err(|e| io_err(TILES_BIN, &e))
    }

    /// Adds a generated chunk: see [`PackBuilder::add_base`].
    pub fn add_base(
        &mut self,
        base: &genesis_core::ChunkBase,
        catalog: &genesis_core::Catalog,
        layers: &[&str],
    ) -> Result<(), PackError> {
        let bytes = self.builder.add_base(base, catalog, layers).map_err(|m| err(TILES_BIN, m))?;
        self.tiles.write_all(&bytes).map_err(|e| io_err(TILES_BIN, &e))
    }

    /// Writes the index and `pack.json` and opens the pack.
    pub fn finish(self) -> Result<GroundPack, PackError> {
        let file = self.tiles.into_inner().map_err(|e| io_err(TILES_BIN, e.error()))?;
        file.sync_all().map_err(|e| io_err(TILES_BIN, &e))?;
        let (_, index) = self.builder.finish();
        std::fs::write(self.dir.join(INDEX_BIN), &index).map_err(|e| io_err(INDEX_BIN, &e))?;
        let mut json = serde_json::to_vec_pretty(&self.meta).expect("meta serializes");
        json.push(b'\n');
        std::fs::write(self.dir.join(PACK_JSON), json).map_err(|e| io_err(PACK_JSON, &e))?;
        GroundPack::open(&self.dir)
    }
}

/// The chunks of the test pack: the start window the procedural ground of
/// `config` gives, and `margin` chunks around it.
pub fn test_chunks(config: &WorldConfig, margin: i32) -> Result<Vec<ChunkPos>, String> {
    let TerrainSpec::Procedural(params) = &config.terrain else {
        return Err("проверочный пакет делается из процедурной местности".into());
    };
    let source = ProceduralSource::new(config.seed, *params);
    let window = find_start(&source, config).chunk;
    let mut chunks = Vec::new();
    for cy in window.cy - margin..=window.cy + 1 + margin {
        for cx in window.cx - margin..=window.cx + 1 + margin {
            chunks.push(ChunkPos { cy, cx });
        }
    }
    Ok(chunks)
}

/// A test pack: the procedural ground of `config` copied chunk by chunk
/// with the layers `layers` (every known one for a full copy). Not data of
/// the Earth: it checks the way from a pack into a world.
pub fn build_test(
    dir: &Path,
    config: &WorldConfig,
    chunks: &[ChunkPos],
    layers: &[&str],
) -> Result<GroundPack, PackError> {
    let TerrainSpec::Procedural(params) = &config.terrain else {
        return Err(err(PACK_JSON, "проверочный пакет делается из процедурной местности"));
    };
    let params: ProcParams = *params;
    let source = ProceduralSource::new(config.seed, params);
    let catalog = &config.catalog;
    let meta = GroundMeta {
        format: GROUND_FORMAT.into(),
        id: TEST_ID.into(),
        version: 1,
        name: format!("Проверочный пакет: процедурная местность зерна {}", config.seed),
        sources: vec![format!(
            "процедурная местность Genesis (зерно {}, уровень воды {} дм, изрезанность {} ‰): не данные Земли",
            config.seed, params.water_level_dm, params.rugged_permille
        )],
        content: None,
    };
    let species = catalog.plants.iter().map(|p| p.id.clone()).collect();
    let mut writer = PackWriter::create(dir, meta, species)?;
    for pos in chunks {
        writer.add_base(&source.generate(*pos, catalog), catalog, layers)?;
    }
    writer.finish()
}

/// Names of every layer this program reads, for a full copy.
pub fn all_layers() -> Vec<&'static str> {
    KNOWN_LAYERS.iter().map(|k| k.name).collect()
}

/// Bytes a chunk takes without compression, for the pack report: four
/// bytes of height and one byte for each other plane, two for species.
pub const RAW_CHUNK_BYTES: usize = CHUNK_CELLS * (4 + 1 + 1 + 2 + 1);
