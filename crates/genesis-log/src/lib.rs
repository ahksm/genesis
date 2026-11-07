//! Durable storage primitives for Genesis.
//!
//! - [`frame`]: append-only files made of `length | payload | crc32c`
//!   frames, with recovery that cuts a torn tail after a crash.
//! - [`chain`]: the hash chain over hourly log segments.
//! - [`atomic`]: whole-file writes that are either complete or absent.

#![forbid(unsafe_code)]

pub mod atomic;
pub mod chain;
pub mod frame;

pub use chain::{ChainLink, Hash, SegmentHasher};
pub use frame::{FrameReader, FrameWriter, LogError, ReadOutcome};
