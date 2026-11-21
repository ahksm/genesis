//! Who may do what in a Genesis world.
//!
//! - [`profile`]: publication profiles (`profile.json`): which features a
//!   world may use;
//! - [`access`]: [`authorize`], the one place where an action is allowed
//!   or denied;
//! - [`canonical`]: canonical JSON (RFC 8785) and its BLAKE3 hash, used
//!   for the world passport.
//!
//! Pure: no files, clocks or network.

#![forbid(unsafe_code)]

pub mod access;
pub mod canonical;
pub mod profile;

pub use access::{Action, Actor, CommandKind, Denied, DenyCode, FORBIDDABLE, REVEAL_TERRAIN, authorize};
pub use canonical::{CanonicalError, MAX_SAFE_INTEGER, canonical_json, hash_hex};
pub use profile::{FEATURES, FeatureState, PRESETS, Profile, ProfileClass, ProfileError};
