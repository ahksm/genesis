//! Layout of a world folder.

use genesis_core::Tick;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct RunDir {
    root: PathBuf,
}

impl RunDir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Input log: everything that entered the world, in order.
    pub fn wal(&self) -> PathBuf {
        self.root.join("input.wal")
    }

    pub fn hashes(&self) -> PathBuf {
        self.root.join("state_hashes.log")
    }

    pub fn chain(&self) -> PathBuf {
        self.root.join("chain.log")
    }

    pub fn events(&self) -> PathBuf {
        self.root.join("events.log")
    }

    /// Daily statistics, one record per calendar day.
    pub fn stats(&self) -> PathBuf {
        self.root.join("stats.log")
    }

    pub fn snapshots(&self) -> PathBuf {
        self.root.join("snapshots")
    }

    pub fn lock(&self) -> PathBuf {
        self.root.join("genesis.lock")
    }

    /// Settings in a readable form; the input log holds the binding copy.
    pub fn world_json(&self) -> PathBuf {
        self.root.join("world.json")
    }

    /// Where the ground pack of a world on a pack lies (a hint, not part
    /// of the world: see `ground.rs`).
    pub fn ground_json(&self) -> PathBuf {
        self.root.join("ground.json")
    }

    /// The world passport: what the world is made of.
    pub fn manifest_json(&self) -> PathBuf {
        self.root.join("manifest.json")
    }

    /// The publication profile: what the world may use.
    pub fn profile_json(&self) -> PathBuf {
        self.root.join("profile.json")
    }

    pub fn snapshot(&self, tick: Tick) -> PathBuf {
        self.snapshots().join(format!("snap-{tick:012}.bin"))
    }

    /// Snapshot files, oldest first.
    pub fn list_snapshots(&self) -> Vec<(Tick, PathBuf)> {
        let mut out = Vec::new();
        if let Ok(entries) = std::fs::read_dir(self.snapshots()) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(name) = name.to_str() else { continue };
                let Some(num) = name.strip_prefix("snap-").and_then(|n| n.strip_suffix(".bin")) else { continue };
                if let Ok(tick) = num.parse::<Tick>() {
                    out.push((tick, entry.path()));
                }
            }
        }
        out.sort();
        out
    }
}
