//! The lab: tools that live worlds in memory and measure them, outside the
//! world's core. Floating point and the clock are fine here: nothing feeds
//! back into a world.
//!
//! - [`audit`]: the balance audit (`genesis bench --audit`), a report as a
//!   `String` that the same options reproduce byte for byte;
//! - [`calibrate`]: the numbers of the procedural ground
//!   (`genesis bench --calibrate-terrain`).

pub mod audit;
pub mod calibrate;

/// Side of a patch of ground, metres.
pub const PATCH_M: i64 = 75;

/// A distance for a reader: «750 м», «1,2 км», «57 км».
pub fn distance(metres: i64) -> String {
    match metres.abs() {
        m if m < 1000 => format!("{m} м"),
        m if m < 10_000 => format!("{},{} км", m / 1000, m % 1000 / 100),
        m => format!("{} км", (m + 500) / 1000),
    }
}
