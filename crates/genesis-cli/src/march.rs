//! `genesis bench --march <km>`: a group walked in one direction for that
//! many kilometres, to see what a world without an edge costs in time,
//! memory and disk. A stub until the world has no edge.

use anyhow::{Result, bail};

pub fn march(km: u32) -> Result<()> {
    bail!("--march {km}: ещё не готово — переход группы на {km} км появится вместе с миром без края")
}
