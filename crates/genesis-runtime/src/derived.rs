//! Logs that are fully derived from the input log (state hashes, events,
//! chain links, daily statistics). On resume the replay recomputes their
//! entries and checks them against what is on disk before writing
//! anything new.
//!
//! Opening a log takes memory that does not grow with its length: entries
//! before the point the replay starts from are passed over without being
//! decoded or kept (only their checksum and their key are looked at), and
//! the entries the replay will meet are read from the file one at a time.

use crate::{Result, RuntimeError, decode, encode};
use genesis_log::{ChainLink, FrameReader, FrameWriter};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::marker::PhantomData;
use std::path::Path;

pub(crate) trait Keyed {
    fn key(&self) -> u64;

    /// The key of a stored entry without decoding the entry. Every keyed
    /// record begins with its key (a `u64`), which a test pins.
    fn key_of(bytes: &[u8]) -> Option<u64> {
        postcard::take_from_bytes::<u64>(bytes).ok().map(|(key, _)| key)
    }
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
    /// Reads the entries on disk that the replay has not reached yet;
    /// `None` once they are used up (or when there were none).
    stored: Option<FrameReader>,
    buf: Vec<u8>,
    _entries: PhantomData<T>,
}

impl<T: Serialize + DeserializeOwned + PartialEq + Keyed> Derived<T> {
    pub fn create(name: &'static str, path: &Path, magic: &[u8; 8]) -> Result<Self> {
        Ok(Self {
            name,
            writer: FrameWriter::create(path, magic)?,
            stored: None,
            buf: Vec::new(),
            _entries: PhantomData,
        })
    }

    /// Opens an existing log; the replay will check the entries with key
    /// `>= from`. The earlier ones are passed over unread. A missing file
    /// is created empty.
    pub fn open(name: &'static str, path: &Path, magic: &[u8; 8], from: u64) -> Result<Self> {
        Ok(Self::open_with(name, path, magic, from, false)?.0)
    }

    /// Like [`Derived::open`], and also returns the entries before `from`.
    pub fn open_keeping(name: &'static str, path: &Path, magic: &[u8; 8], from: u64) -> Result<(Self, Vec<T>)> {
        Self::open_with(name, path, magic, from, true)
    }

    fn open_with(name: &'static str, path: &Path, magic: &[u8; 8], from: u64, keep: bool) -> Result<(Self, Vec<T>)> {
        if !path.exists() {
            return Ok((Self::create(name, path, magic)?, Vec::new()));
        }
        // One pass finds where the entries of the replay begin and where
        // the file validly ends. Nothing is collected.
        let mut reader = FrameReader::open(path, magic)?;
        let mut buf = Vec::new();
        let mut before = Vec::new();
        let mut first_pending = None;
        loop {
            let offset = reader.offset();
            if !reader.next_into(&mut buf)? {
                break;
            }
            if first_pending.is_some() {
                continue;
            }
            let key = match T::key_of(&buf) {
                Some(key) => key,
                None => decode::<T>(name, &buf)?.key(),
            };
            if key >= from {
                first_pending = Some(offset);
            } else if keep {
                before.push(decode::<T>(name, &buf)?);
            }
        }
        let valid_len = reader.offset();
        drop(reader);
        // Cuts a torn tail, so the reader below ends where the log does.
        let writer = FrameWriter::open_at(path, valid_len)?;
        let stored = match first_pending {
            Some(offset) => Some(FrameReader::open_at(path, magic, offset)?),
            None => None,
        };
        Ok((Self { name, writer, stored, buf, _entries: PhantomData }, before))
    }

    /// The next entry on disk the replay has not reached, if any.
    fn next_stored(&mut self) -> Result<Option<T>> {
        let Some(reader) = self.stored.as_mut() else { return Ok(None) };
        if reader.next_into(&mut self.buf)? {
            Ok(Some(decode(self.name, &self.buf)?))
        } else {
            self.stored = None;
            Ok(None)
        }
    }

    /// Adds an entry, or checks it against the stored one.
    pub fn push(&mut self, item: T) -> Result<()> {
        match self.next_stored()? {
            Some(stored) if stored == item => Ok(()),
            Some(_) => Err(RuntimeError::Divergence { log: self.name, key: item.key() }),
            None => Ok(self.writer.append(&encode(&item))?),
        }
    }

    /// Drops stored entries the replay did not reach. Returns how many.
    pub fn finish_recovery(&mut self) -> Result<u64> {
        let Some(mut reader) = self.stored.take() else { return Ok(0) };
        let offset = reader.offset();
        let mut dropped = 0;
        while reader.next_into(&mut self.buf)? {
            dropped += 1;
        }
        drop(reader);
        if dropped > 0 {
            self.writer.truncate(offset)?;
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::HASHES_MAGIC;
    use crate::{EventBatch, TickHash};
    use genesis_core::{DayStats, SimTime};

    fn hash(tick: u64) -> TickHash {
        TickHash { tick, hash: [tick as u8; 32] }
    }

    #[test]
    fn every_keyed_record_begins_with_its_key() {
        for key in [0u64, 1, 127, 128, 70_000, 52_600_000, u64::MAX] {
            let h = TickHash { tick: key, hash: [9; 32] };
            assert_eq!(TickHash::key_of(&encode(&h)), Some(h.key()));
            let e = EventBatch { segment: key, events: Vec::new() };
            assert_eq!(EventBatch::key_of(&encode(&e)), Some(e.key()));
            let link = ChainLink::new([1; 32], key, 60 * (key % 1000), 60 * (key % 1000) + 59, 60, [2; 32], [3; 32]);
            assert_eq!(ChainLink::key_of(&encode(&link)), Some(link.key()));
        }
        let mut world = genesis_core::World::genesis(genesis_pack::mvp(5)).unwrap().0;
        world.step(&genesis_core::TickInputs { tick: 0, decisions: Vec::new(), commands: Vec::new() }).unwrap();
        let day: DayStats = world.day_stats();
        assert_eq!(day.date, SimTime::from_calendar_day(day.day));
        assert_eq!(DayStats::key_of(&encode(&day)), Some(day.key()));
    }

    #[test]
    fn opening_passes_over_what_the_replay_will_not_meet() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state_hashes.log");
        let mut log = Derived::<TickHash>::create("state_hashes.log", &path, HASHES_MAGIC).unwrap();
        for tick in 0..1000 {
            log.push(hash(tick)).unwrap();
        }
        log.sync().unwrap();
        drop(log);
        let len = std::fs::metadata(&path).unwrap().len();

        // The replay starts at 900: it meets 900..1000 and then appends.
        let mut log = Derived::<TickHash>::open("state_hashes.log", &path, HASHES_MAGIC, 900).unwrap();
        for tick in 900..1000 {
            log.push(hash(tick)).unwrap();
        }
        log.push(hash(1000)).unwrap();
        assert_eq!(log.finish_recovery().unwrap(), 0);
        log.sync().unwrap();
        drop(log);
        assert!(std::fs::metadata(&path).unwrap().len() > len);

        // A different entry is a divergence, named by its key.
        let mut log = Derived::<TickHash>::open("state_hashes.log", &path, HASHES_MAGIC, 990).unwrap();
        log.push(hash(990)).unwrap();
        let wrong = TickHash { tick: 991, hash: [0; 32] };
        assert!(matches!(log.push(wrong), Err(RuntimeError::Divergence { log: "state_hashes.log", key: 991 })));
        drop(log);

        // Entries beyond what the replay reached are cut off.
        let mut log = Derived::<TickHash>::open("state_hashes.log", &path, HASHES_MAGIC, 995).unwrap();
        for tick in 995..998 {
            log.push(hash(tick)).unwrap();
        }
        assert_eq!(log.finish_recovery().unwrap(), 3);
        log.push(hash(998)).unwrap();
        log.sync().unwrap();
        drop(log);
        let (log, before) = Derived::<TickHash>::open_keeping("state_hashes.log", &path, HASHES_MAGIC, 997).unwrap();
        assert_eq!(before.len(), 997);
        assert_eq!(before[996], hash(996));
        drop(log);
    }
}
