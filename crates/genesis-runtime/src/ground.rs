//! Where the untouched ground of a world comes from, for this run of the
//! program.
//!
//! A procedural world needs nothing: the core makes its ground from the
//! seed. A world on a ground pack needs the pack: its path is kept beside
//! the world in `ground.json` (a hint, not part of the world: the pack may
//! move, and `--pack` names the new place), and the pack found there must
//! have the hash the world's config holds, or the world is not opened.

use crate::{Result, RunDir, RuntimeError};
use genesis_core::fauna::FaunaTable;
use genesis_core::{ChunkSource, Event, PackSource, TerrainSpec, World, WorldConfig, WorldState, source_of};
use genesis_pack::ground::GroundPack;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The table of a world's animals, beside the world: part of the world
/// (its hash is in the config), made once from the pack when the world is
/// made (`genesis_core::fauna`).
pub const ANIMALS_FILE: &str = "animals.bin";

/// `ground.json`: where the pack of a world on a pack was found last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundJson {
    /// Folder of the ground pack.
    pub pack: PathBuf,
}

/// The ground of one world, ready to make sources for it.
pub enum Ground {
    Procedural,
    /// On a ground pack: its folder and the opened source.
    Pack {
        dir: PathBuf,
        source: PackSource,
        /// The table of the world's animals, for a world with animals.
        fauna: Option<Arc<FaunaTable>>,
    },
}

impl Ground {
    /// The ground of a world whose config is `config` in the folder `dir`:
    /// for a world on a pack, the pack in `pack` or, without it, where
    /// `ground.json` says.
    pub fn resolve(dir: &RunDir, config: &WorldConfig, pack: Option<&Path>) -> Result<Ground> {
        let TerrainSpec::Pack(spec) = &config.terrain else {
            if let Some(p) = pack {
                return Err(RuntimeError::Ground(format!(
                    "мир строит местность из зерна, пакет местности {} ему не нужен",
                    p.display()
                )));
            }
            return Ok(Ground::Procedural);
        };
        let at = match pack {
            Some(p) => p.to_path_buf(),
            None => read_ground_json(dir)?.ok_or_else(|| {
                RuntimeError::Ground(format!(
                    "мир стоит на пакете местности «{}» v{}, но не записано, где пакет: укажите папку пакета \
                     (--pack <папка>)",
                    spec.id, spec.version
                ))
            })?,
        };
        let ground = Ground::open_pack(&at, config)?;
        if config.animals.is_none() {
            return Ok(ground);
        }
        let path = dir.root().join(ANIMALS_FILE);
        let bytes = std::fs::read(&path).map_err(|source| RuntimeError::Io { path: path.clone(), source })?;
        let table: FaunaTable = postcard::from_bytes(&bytes)
            .map_err(|e| RuntimeError::Ground(format!("{} does not read: {e}", path.display())))?;
        Ok(ground.with_fauna(Arc::new(table)))
    }

    /// The same ground with the table of the world's animals.
    pub fn with_fauna(self, table: Arc<FaunaTable>) -> Ground {
        match self {
            Ground::Pack { dir, source, .. } => Ground::Pack { dir, source, fauna: Some(table) },
            other => other,
        }
    }

    /// Makes the table of the animals of a new world from the pack's animal
    /// cells and writes it beside the world.
    pub fn make_animals(&self, dir: &RunDir, config: &WorldConfig) -> Result<FaunaTable> {
        let (Ground::Pack { dir: pack, .. }, TerrainSpec::Pack(spec)) = (self, &config.terrain) else {
            return Err(RuntimeError::Ground("animals live only on the ground of a pack".into()));
        };
        let hash = &spec.hash;
        let cells = genesis_pack::fauna::FaunaCells::read(pack, hash)
            .map_err(|e| RuntimeError::Ground(format!("{}: {}", e.file, e.message)))?
            .ok_or_else(|| {
                RuntimeError::Ground(format!(
                    "the pack in {} has no animal cells: rebuild it with `genesis pack build-earth`",
                    pack.display()
                ))
            })?;
        let model = genesis_pack::fauna::Model::new(genesis_pack::fauna::lower_omo());
        let table = genesis_pack::fauna::world::table(&model, &cells);
        let bytes = postcard::to_allocvec(&table).expect("a fauna table serializes");
        genesis_log::atomic::write(&dir.root().join(ANIMALS_FILE), &bytes)?;
        Ok(table)
    }

    /// The ground of a world on the pack in `at`: refused when the pack is
    /// not the one the config names.
    pub fn open_pack(at: &Path, config: &WorldConfig) -> Result<Ground> {
        let opened = GroundPack::open(at).map_err(|e| {
            RuntimeError::Ground(format!(
                "пакет местности в папке {} не открывается (файл {}): {}",
                at.display(),
                e.file,
                e.message
            ))
        })?;
        let source = opened.source(&config.terrain, config.seed).map_err(|e| {
            RuntimeError::Ground(format!("{e} (папка {}); укажите нужный пакет: --pack <папка>", at.display()))
        })?;
        let dir = at.canonicalize().unwrap_or_else(|_| at.to_path_buf());
        Ok(Ground::Pack { dir, source, fauna: None })
    }

    /// A source for a world of `config`.
    pub fn source(&self, config: &WorldConfig) -> Box<dyn ChunkSource> {
        match self {
            Ground::Procedural => source_of(&config.terrain, config.seed).expect("a procedural world"),
            Ground::Pack { source, .. } => Box::new(source.clone()),
        }
    }

    /// [`World::genesis`] on this ground.
    pub fn genesis(&self, config: &WorldConfig) -> Result<(World, Vec<Event>)> {
        let (world, events) = World::genesis_on(config.clone(), self.source(config))?;
        Ok((self.animals(world)?, events))
    }

    /// A world of this ground given the table of its animals, if it has
    /// them.
    fn animals(&self, world: World) -> Result<World> {
        match self {
            Ground::Pack { fauna: Some(t), .. } if world.config().animals.is_some() => Ok(world.with_fauna(t.clone())?),
            _ => Ok(world),
        }
    }

    /// [`World::from_state`] on this ground.
    pub fn from_state(&self, config: &WorldConfig, state: WorldState) -> Result<World> {
        config.validate().map_err(genesis_core::world::WorldError::BadConfig)?;
        let world = World::from_state_with_source(config.clone(), self.source(config), state)?;
        self.animals(world)
    }

    /// Reads every tile of the pack and checks it against the index (a
    /// world reads only the tiles it needs, when it needs them). Returns
    /// the number of tiles; 0 for procedural ground.
    pub fn check_tiles(&self, config: &WorldConfig) -> Result<usize> {
        let Ground::Pack { source, .. } = self else { return Ok(0) };
        for t in &source.index().tiles {
            source.try_generate(t.pos, &config.catalog).map_err(RuntimeError::Ground)?;
        }
        Ok(source.index().tiles.len())
    }

    /// Folder of the pack, for a world on a pack.
    pub fn pack_dir(&self) -> Option<&Path> {
        match self {
            Ground::Procedural => None,
            Ground::Pack { dir, .. } => Some(dir),
        }
    }

    /// Remembers where the pack is, beside the world.
    pub(crate) fn remember(&self, dir: &RunDir) -> Result<()> {
        if let Some(pack) = self.pack_dir() {
            if read_ground_json(dir).ok().flatten().as_deref() == Some(pack) {
                return Ok(());
            }
            let mut json = serde_json::to_vec_pretty(&GroundJson { pack: pack.to_path_buf() }).expect("serializes");
            json.push(b'\n');
            genesis_log::atomic::write(&dir.ground_json(), &json)?;
        }
        Ok(())
    }
}

/// Where `ground.json` says the pack is; `None` when there is no file.
pub fn read_ground_json(dir: &RunDir) -> Result<Option<PathBuf>> {
    let path = dir.ground_json();
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(RuntimeError::Io { path, source }),
    };
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    let json: GroundJson =
        serde_json::from_slice(text).map_err(|e| RuntimeError::Ground(format!("файл ground.json не читается: {e}")))?;
    Ok(Some(json.pack))
}
