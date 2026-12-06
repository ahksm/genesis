//! What the shell stores. Every type here is part of the on-disk format.

use genesis_brain::BrainInfo;
use genesis_core::{Event, StateHash, Tick, TickInputs, WorldConfig, WorldState};
use genesis_log::Hash;
use serde::{Deserialize, Serialize};

/// Version of the file formats written by the shell. 2: the header holds
/// the passport hash, the folder holds `manifest.json` and `profile.json`.
/// 3: rules v2 (the catalog inside the config, body heat in the state),
/// daily statistics in `stats.log`.
/// 4: rules v3 (diseases in the catalog; health, ages and day counters in
/// the state; health and ages in the daily statistics).
/// 5: rules v4 (life history in the catalog, the preset in the config;
/// sexes, kinship, genes and reproduction in the state; `SpawnAgent`
/// with sex and age; births and the population in the daily statistics).
/// 6: rules v5 («Планета», stage 1: the ground has no edge). The config
/// names the source of the ground instead of a map size; the state holds
/// the start, plant records by chunk, the discovery map, the census
/// window and the sweep mark in place of the flat plant map; the daily
/// statistics refer to the census window. A snapshot holds the agents,
/// the global systems, the chunk differences and the discovery map, and
/// never the generated ground.
pub const FORMAT_VERSION: u32 = 6;

pub const WAL_MAGIC: &[u8; 8] = b"GNWAL001";
pub const HASHES_MAGIC: &[u8; 8] = b"GNHSH001";
pub const CHAIN_MAGIC: &[u8; 8] = b"GNCHN001";
pub const EVENTS_MAGIC: &[u8; 8] = b"GNEVT001";
pub const SNAPSHOT_MAGIC: &[u8; 8] = b"GNSNP001";
pub const STATS_MAGIC: &[u8; 8] = b"GNSTA001";

/// First record of the input log: what world this is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunHeader {
    pub format_version: u32,
    pub rules_version: u32,
    pub config: WorldConfig,
    /// The brain that started the world. Decisions are in the log, so a
    /// replay does not need it.
    pub brain: BrainInfo,
    pub created_by: String,
    /// Hash of `manifest.json` (canonical JSON, BLAKE3, hex).
    pub manifest_hash: String,
}

/// A record of the input log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WalRecord {
    /// Boxed: the header carries the whole config. Serialized the same as
    /// an unboxed one.
    Header(Box<RunHeader>),
    Tick(TickInputs),
}

/// State hash after a tick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickHash {
    pub tick: Tick,
    pub hash: StateHash,
}

/// Events of one closed segment (simulated hour).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventBatch {
    pub segment: u64,
    pub events: Vec<Event>,
}

/// A saved world at a segment boundary, with the brain's memory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub format_version: u32,
    /// The next tick to run (the world has run `tick` ticks).
    pub tick: Tick,
    pub state_hash: StateHash,
    /// Chain link of the last closed segment.
    pub prev_link: Hash,
    pub world: WorldState,
    pub brain: BrainInfo,
    pub brain_checkpoint: Vec<u8>,
}
