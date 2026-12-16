//! What the shell stores. Every type here is part of the on-disk format.

use genesis_brain::{BrainInfo, Cause};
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
/// 7: the decision log. A tick of a brain that tells why it decided is
/// written as [`WalRecord::Explained`]: the inputs and the cause of each
/// decision, a cause repeating the tick before left out (see
/// [`TickWhy`] and `docs/decision-log.md`). Nothing else changed: a world
/// of format 6 still opens and goes on writing plain [`WalRecord::Tick`]
/// records, so the version that made it can still open it.
/// 8: matter (`docs/design/material-culture.md`): the catalog holds the
/// substances and the stocks of loose matter; the state holds the pieces,
/// what agents hold and the matter of touched patches; `Pick` and `Drop`
/// actions; `Picked` and `Dropped` events. Worlds of format 6 and 7 do not
/// open: their catalog and state have none of these.
/// 9: a piece keeps the depth of a groove cut across it (`Cut`); `Strike`,
/// `Cut` and `Break` actions; `Struck`, `CutThrough` and `Broke` events.
/// Worlds of format 8 do not open: their pieces have no groove.
/// 10: pieces can be placed on a site (`Where::Placed`, `PatchMatter`
/// keeps the placed ones), the observation sees them; `Place` action,
/// `Placed` and `Fell` events. Worlds of format 9 do not open.
/// 11: the state keeps each agent's last handling act and the blows it
/// has struck; the observation shows others' acts. Worlds of format 10 do
/// not open.
/// 12: plant foods say whether they are dug (`FoodProps::dug`). Worlds of
/// format 11 do not open.
/// 13: animals: the config may name the table of the world's animals
/// (`animals.bin` beside the world), the state holds their counts. Worlds
/// of format 12 do not open.
pub const FORMAT_VERSION: u32 = 13;

/// The oldest format this version opens.
pub const MIN_FORMAT_VERSION: u32 = 13;

/// The first format whose input log may hold [`WalRecord::Explained`].
pub const EXPLAINED_FORMAT: u32 = 7;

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
    /// A tick with the cause of each decision (format 7 on).
    Explained(TickInputs, TickWhy),
}

/// The causes of the decisions of one tick, in the order of the
/// decisions. Most agents keep the cause of the tick before (a walk to the
/// same place, a sleep), so only new causes are stored, with one bit per
/// decision that says which ones are new. On the first tick of every day
/// (a multiple of `TICKS_PER_DAY`, where the runtime keeps a mark of the
/// record's place in the log) every cause is given, so the causes of any
/// tick are known from the start of its day on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickWhy {
    /// Bit `i % 8` of byte `i / 8` is set when decision `i` has a new
    /// cause (the next one in `causes`); clear: the same cause as this
    /// agent's on the tick before. Empty: every decision has one.
    pub fresh: Vec<u8>,
    pub causes: Vec<Cause>,
}

impl TickWhy {
    /// Every cause given.
    pub fn full(causes: Vec<Cause>) -> Self {
        Self { fresh: Vec::new(), causes }
    }

    /// Stores `causes`, leaving out those `same` says repeat the tick before.
    pub fn new(causes: &[Cause], same: impl Fn(usize) -> bool) -> Self {
        let mut fresh = vec![0u8; causes.len().div_ceil(8)];
        let mut kept = Vec::new();
        for (i, c) in causes.iter().enumerate() {
            if !same(i) {
                fresh[i / 8] |= 1 << (i % 8);
                kept.push(*c);
            }
        }
        if kept.len() == causes.len() { Self::full(kept) } else { Self { fresh, causes: kept } }
    }

    /// The entries of `n` decisions in order: `Some` a new cause, `None`
    /// the same as the tick before (or nothing, if the record is short).
    pub fn entries(&self, n: usize) -> impl Iterator<Item = Option<Cause>> + '_ {
        let mut next = self.causes.iter();
        (0..n).map(move |i| {
            let fresh = self.fresh.is_empty() || self.fresh.get(i / 8).is_some_and(|b| b & (1 << (i % 8)) != 0);
            if fresh { next.next().copied() } else { None }
        })
    }
}

impl WalRecord {
    /// The inputs of a tick record.
    pub fn inputs(&self) -> Option<&TickInputs> {
        match self {
            WalRecord::Tick(inputs) | WalRecord::Explained(inputs, _) => Some(inputs),
            WalRecord::Header(_) => None,
        }
    }

    /// The inputs of a tick record, taken out.
    pub fn into_inputs(self) -> Option<TickInputs> {
        match self {
            WalRecord::Tick(inputs) | WalRecord::Explained(inputs, _) => Some(inputs),
            WalRecord::Header(_) => None,
        }
    }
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
