//! Hash chain over log segments.
//!
//! A segment is one simulated hour of input records. Its hash covers the
//! exact bytes of those records. Each closed segment adds a link:
//!
//! `link = BLAKE3(prev link ‖ segment ‖ first tick ‖ last tick ‖ records ‖
//! segment hash ‖ state hash at the end of the segment)`
//!
//! Changing any past record, or the state it led to, breaks every later
//! link, so a copy of the last link is enough to check a whole history.

use serde::{Deserialize, Serialize};

pub type Hash = [u8; 32];

/// Accumulates the records of one open segment.
#[derive(Clone)]
pub struct SegmentHasher {
    hasher: blake3::Hasher,
    records: u32,
}

impl SegmentHasher {
    pub fn new(segment: u64) -> Self {
        let mut hasher = blake3::Hasher::new_derive_key("genesis.segment.v1");
        hasher.update(&segment.to_le_bytes());
        Self { hasher, records: 0 }
    }

    pub fn add_record(&mut self, bytes: &[u8]) {
        self.hasher.update(&(bytes.len() as u64).to_le_bytes());
        self.hasher.update(bytes);
        self.records += 1;
    }

    pub fn records(&self) -> u32 {
        self.records
    }

    pub fn finish(&self) -> Hash {
        self.hasher.finalize().into()
    }
}

/// One link of the chain, stored in the chain log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainLink {
    pub segment: u64,
    pub first_tick: u64,
    pub last_tick: u64,
    pub records: u32,
    pub segment_hash: Hash,
    pub end_state_hash: Hash,
    pub prev: Hash,
    pub link: Hash,
}

impl ChainLink {
    pub fn new(
        prev: Hash,
        segment: u64,
        first_tick: u64,
        last_tick: u64,
        records: u32,
        segment_hash: Hash,
        end_state_hash: Hash,
    ) -> Self {
        let mut h = blake3::Hasher::new_derive_key("genesis.chain.v1");
        h.update(&prev);
        h.update(&segment.to_le_bytes());
        h.update(&first_tick.to_le_bytes());
        h.update(&last_tick.to_le_bytes());
        h.update(&records.to_le_bytes());
        h.update(&segment_hash);
        h.update(&end_state_hash);
        let link = h.finalize().into();
        Self { segment, first_tick, last_tick, records, segment_hash, end_state_hash, prev, link }
    }

    /// True when `link` matches the other fields.
    pub fn is_consistent(&self) -> bool {
        let again = Self::new(
            self.prev,
            self.segment,
            self.first_tick,
            self.last_tick,
            self.records,
            self.segment_hash,
            self.end_state_hash,
        );
        again.link == self.link
    }
}

/// The link before the first segment, bound to the run header bytes.
pub fn genesis_link(header: &[u8]) -> Hash {
    blake3::derive_key("genesis.chain.genesis.v1", header)
}

/// Lowercase hex of a hash, for people.
pub fn hex(hash: &Hash) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_depend_on_every_field() {
        let mut s = SegmentHasher::new(0);
        s.add_record(b"a");
        let base = ChainLink::new([1; 32], 0, 0, 59, 1, s.finish(), [2; 32]);
        assert!(base.is_consistent());
        let variants = [
            ChainLink::new([9; 32], 0, 0, 59, 1, s.finish(), [2; 32]),
            ChainLink::new([1; 32], 1, 0, 59, 1, s.finish(), [2; 32]),
            ChainLink::new([1; 32], 0, 1, 59, 1, s.finish(), [2; 32]),
            ChainLink::new([1; 32], 0, 0, 58, 1, s.finish(), [2; 32]),
            ChainLink::new([1; 32], 0, 0, 59, 2, s.finish(), [2; 32]),
            ChainLink::new([1; 32], 0, 0, 59, 1, [3; 32], [2; 32]),
            ChainLink::new([1; 32], 0, 0, 59, 1, s.finish(), [4; 32]),
        ];
        for v in variants {
            assert_ne!(v.link, base.link);
        }
        let mut forged = base.clone();
        forged.end_state_hash = [5; 32];
        assert!(!forged.is_consistent());
    }

    #[test]
    fn record_boundaries_matter() {
        let mut a = SegmentHasher::new(0);
        a.add_record(b"ab");
        a.add_record(b"c");
        let mut b = SegmentHasher::new(0);
        b.add_record(b"a");
        b.add_record(b"bc");
        assert_ne!(a.finish(), b.finish());
    }
}
