//! Deterministic randomness.
//!
//! There is no shared global generator. Every random draw comes from a
//! ChaCha8 stream keyed by (world seed, branch salt, subsystem, entity);
//! the tick selects the stream within that key. A stream therefore has no
//! state to save: the same key and tick always give the same numbers, and
//! adding a new subsystem or entity never shifts anybody else's draws.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;

pub use rand_chacha::rand_core::Rng;

/// A keyed random stream.
pub type Stream = ChaCha8Rng;

/// Who draws the numbers. Values are part of the persisted format: never
/// renumber, only add.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Subsystem {
    /// The noise of the bounded map. Retired with it: never reused.
    Terrain = 1,
    Spawn = 2,
    Physiology = 3,
    /// Weather of the days (pure function of the calendar day).
    Weather = 4,
    /// Plant placement on the bounded map. Retired with it: never reused.
    Flora = 5,
    /// Diseases: contagion, onset, recovery, first cases.
    Health = 6,
    /// Falls and failed steps.
    Injury = 7,
    /// Ages of new agents, old-age deaths.
    Lifecycle = 8,
    /// Sex and genes of new agents, conception, miscarriage, births.
    Reproduction = 9,
    /// Steps of the young and of those carrying a child.
    Growth = 10,
    /// The noise lattices of the ground without an edge: one key per layer,
    /// the lattice row selects the stream, the lattice column the word.
    Lattice = 11,
    /// Plant thinning of one chunk: one key per species, the chunk selects
    /// the stream, the patch the word.
    ChunkFlora = 12,
    /// Signals: the puffs of odour plumes, keyed by patch; the kind and
    /// the tick select the stream.
    Signal = 13,
    /// Wind near the ground (a stand-in until the climate owns it): one
    /// key per noise channel, the lattice step selects the stream.
    Wind = 14,
    /// Hearing: thunder claps (keyed by chunk) and the ear's bearing
    /// error (keyed by listener); the tick selects the stream.
    Hearing = 15,
    /// Pieces taken from the stocks of a patch: one key per patch and
    /// stock, the count taken selects the stream.
    Matter = 16,
    /// Hormones: the length of each ovarian cycle and whether it is
    /// ovulatory (keyed by agent); the tick selects the stream.
    Endocrine = 17,
    /// Blows of stone on stone: the aiming error and the new edges, keyed
    /// by the striker; the tick selects the stream.
    Knap = 18,
    /// Cutting: whether a tick of cutting blunts the edge, keyed by the
    /// cutter; the tick selects the stream.
    Work = 19,
    /// Watching acts: a watcher's judgement of another's blow, keyed by
    /// the watcher; the tick selects the stream, the one watched the word.
    ActSight = 20,
    /// Animal populations of the month: one key per species and part of
    /// the month's update; the month selects the stream.
    Fauna = 21,
    /// Reserved for brains that run outside the core.
    Brain = 100,
}

/// Random stream for one (subsystem, entity) at one tick.
pub fn stream(seed: u64, salt: u64, subsystem: Subsystem, entity: u64, tick: u64) -> Stream {
    let mut h = blake3::Hasher::new_derive_key("genesis.rng.v1");
    h.update(&seed.to_le_bytes());
    h.update(&salt.to_le_bytes());
    h.update(&(subsystem as u32).to_le_bytes());
    h.update(&entity.to_le_bytes());
    let key: [u8; 32] = h.finalize().into();
    let mut rng = ChaCha8Rng::from_seed(key);
    rng.set_stream(tick);
    rng
}

/// Uniform integer in `0..n` without modulo bias (Lemire's method).
/// Returns 0 when `n` is 0.
pub fn below<R: Rng + ?Sized>(rng: &mut R, n: u32) -> u32 {
    if n == 0 {
        return 0;
    }
    let threshold = n.wrapping_neg() % n;
    loop {
        let m = u64::from(rng.next_u32()) * u64::from(n);
        if (m as u32) >= threshold {
            return (m >> 32) as u32;
        }
    }
}

/// True with probability `per_mille / 1000`.
pub fn chance<R: Rng + ?Sized>(rng: &mut R, per_mille: u32) -> bool {
    below(rng, 1000) < per_mille
}

/// True with probability `ppm / 1 000 000`.
pub fn chance_ppm<R: Rng + ?Sized>(rng: &mut R, ppm: u32) -> bool {
    below(rng, 1_000_000) < ppm
}

/// Uniform integer in the inclusive range `lo..=hi` (`lo` if `hi < lo`).
pub fn between<R: Rng + ?Sized>(rng: &mut R, lo: u32, hi: u32) -> u32 {
    lo + below(rng, hi.saturating_sub(lo).saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_key_same_numbers() {
        let mut a = stream(42, 0, Subsystem::Spawn, 7, 100);
        let mut b = stream(42, 0, Subsystem::Spawn, 7, 100);
        for _ in 0..16 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn any_key_part_changes_numbers() {
        let base = stream(42, 0, Subsystem::Spawn, 7, 100).next_u64();
        assert_ne!(base, stream(43, 0, Subsystem::Spawn, 7, 100).next_u64());
        assert_ne!(base, stream(42, 1, Subsystem::Spawn, 7, 100).next_u64());
        assert_ne!(base, stream(42, 0, Subsystem::Terrain, 7, 100).next_u64());
        assert_ne!(base, stream(42, 0, Subsystem::Spawn, 8, 100).next_u64());
        assert_ne!(base, stream(42, 0, Subsystem::Spawn, 7, 101).next_u64());
    }

    #[test]
    fn below_stays_in_range() {
        let mut r = stream(1, 0, Subsystem::Spawn, 0, 0);
        for n in [1u32, 2, 3, 7, 1000, u32::MAX] {
            for _ in 0..200 {
                assert!(below(&mut r, n) < n);
            }
        }
        assert_eq!(below(&mut r, 0), 0);
    }
}
