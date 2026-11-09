//! Logs that are fully derived from the input log (state hashes, events,
//! chain links). On resume the replay recomputes their entries and checks
//! them against what is on disk before writing anything new.

use crate::{Result, RuntimeError, decode, encode};
use genesis_log::{ChainLink, FrameReader, FrameWriter};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::VecDeque;
use std::path::Path;

pub(crate) trait Keyed {
    fn key(&self) -> u64;
}

impl Keyed for crate::TickHash {
    fn key(&self) -> u64 {
        self.tick
    }
}

impl Keyed for crate::EventBatch {
    fn key(&self) -> u64 {
        self.segment
    }
}

impl Keyed for genesis_core::DayStats {
    fn key(&self) -> u64 {
        self.day
    }
}

impl Keyed for ChainLink {
    fn key(&self) -> u64 {
        self.segment
    }
}

pub(crate) struct Derived<T> {
    name: &'static str,
    writer: FrameWriter,
    /// Entries on disk that the replay has not reached yet, with offsets.
    pending: VecDeque<(u64, T)>,
}

impl<T: Serialize + DeserializeOwned + PartialEq + Keyed> Derived<T> {
    pub fn create(name: &'static str, path: &Path, magic: &[u8; 8]) -> Result<Self> {
        Ok(Self { name, writer: FrameWriter::create(path, magic)?, pending: VecDeque::new() })
    }

    /// Opens an existing log, keeping entries with key `>= from`. A
    /// missing file is created empty.
    pub fn open(name: &'static str, path: &Path, magic: &[u8; 8], from: u64) -> Result<Self> {
        Ok(Self::open_keeping(name, path, magic, from)?.0)
    }

    /// Like [`Derived::open`], and also returns the entries before `from`.
    pub fn open_keeping(name: &'static str, path: &Path, magic: &[u8; 8], from: u64) -> Result<(Self, Vec<T>)> {
        if !path.exists() {
            return Ok((Self::create(name, path, magic)?, Vec::new()));
        }
        let mut reader = FrameReader::open(path, magic)?;
        let mut pending = VecDeque::new();
        let mut before = Vec::new();
        loop {
            let offset = reader.offset();
            let Some(bytes) = reader.next_frame()? else { break };
            let item: T = decode(name, &bytes)?;
            if item.key() >= from {
                pending.push_back((offset, item));
            } else {
                before.push(item);
            }
        }
        let writer = FrameWriter::open_at(path, reader.offset())?;
        Ok((Self { name, writer, pending }, before))
    }

    /// Adds an entry, or checks it against the stored one.
    pub fn push(&mut self, item: T) -> Result<()> {
        match self.pending.pop_front() {
            Some((_, stored)) if stored == item => Ok(()),
            Some(_) => Err(RuntimeError::Divergence { log: self.name, key: item.key() }),
            None => Ok(self.writer.append(&encode(&item))?),
        }
    }

    /// Drops stored entries the replay did not reach. Returns how many.
    pub fn finish_recovery(&mut self) -> Result<u64> {
        let Some((offset, _)) = self.pending.front() else { return Ok(0) };
        let (offset, dropped) = (*offset, self.pending.len() as u64);
        self.writer.truncate(offset)?;
        self.pending.clear();
        Ok(dropped)
    }

    pub fn flush(&mut self) -> Result<()> {
        Ok(self.writer.flush()?)
    }

    pub fn sync(&mut self) -> Result<()> {
        Ok(self.writer.sync()?)
    }

    pub fn discard(self) {
        self.writer.discard();
    }
}
