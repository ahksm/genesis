//! Reading the decision log: what each agent did and why, from the input
//! log (see `docs/decision-log.md`).
//!
//! The causes are stored next to the decisions ([`WalRecord::Explained`]),
//! a cause repeating the tick before left out except on the first tick of
//! a day. A reader therefore starts at the beginning of the day of the
//! first tick it wants and carries the last cause of each agent forward.

use crate::records::{WAL_MAGIC, WalRecord};
use crate::runtime::read_header;
use crate::{Result, RunDir, RuntimeError, decode};
use genesis_brain::Cause;
use genesis_core::{Action, EntityId, TICKS_PER_DAY, Tick};
use genesis_log::FrameReader;
use std::collections::BTreeMap;
use std::path::Path;

/// One decision as recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub tick: Tick,
    pub agent: EntityId,
    pub action: Action,
    /// `None`: the tick was recorded without causes (a world of format 6,
    /// or a brain that does not tell).
    pub cause: Option<Cause>,
}

/// Decisions of ticks `from..=to` (of `agent` only, if given), oldest
/// first, as far as the input log on disk goes. `marks` are offsets of
/// day starts the runtime knows ([`crate::Runtime::day_marks`]): reading
/// begins at the last one at or before the day of `from`; without one the
/// log is read from its start.
pub fn read_decisions(
    root: &Path,
    from: Tick,
    to: Tick,
    agent: Option<EntityId>,
    marks: &[(Tick, u64)],
) -> Result<Vec<Recorded>> {
    let dir = RunDir::new(root);
    if !dir.wal().exists() {
        return Err(RuntimeError::NotFound(root.to_path_buf()));
    }
    let day = from - from % TICKS_PER_DAY;
    let start = marks.iter().rev().find(|(t, _)| *t <= day).copied();
    let mut reader = match start {
        Some((tick, offset)) if tick > 0 => FrameReader::open_at(&dir.wal(), WAL_MAGIC, offset)?,
        _ => {
            let mut reader = FrameReader::open(&dir.wal(), WAL_MAGIC)?;
            read_header(&mut reader)?;
            reader
        }
    };
    let mut last: BTreeMap<EntityId, Cause> = BTreeMap::new();
    let mut out = Vec::new();
    let mut bytes = Vec::new();
    // A frame still being written at the end of the file is a torn tail:
    // reading stops there.
    while reader.next_into(&mut bytes)? {
        let record: WalRecord = decode("журнал ввода", &bytes)?;
        let (inputs, why) = match record {
            WalRecord::Explained(inputs, why) => (inputs, Some(why)),
            WalRecord::Tick(inputs) => (inputs, None),
            WalRecord::Header(_) => continue,
        };
        let tick = inputs.tick;
        if tick > to {
            break;
        }
        // Before the day of `from` nothing is needed: the first tick of
        // that day gives every cause in full.
        if tick < day {
            continue;
        }
        let n = inputs.decisions.len();
        let mut entries = why.as_ref().map(|w| w.entries(n));
        for d in &inputs.decisions {
            let entry = entries.as_mut().and_then(|e| e.next());
            if agent.is_some_and(|a| a != d.agent) {
                continue;
            }
            let cause = match entry {
                Some(Some(c)) => {
                    last.insert(d.agent, c);
                    Some(c)
                }
                Some(None) => last.get(&d.agent).copied(),
                None => {
                    last.remove(&d.agent);
                    None
                }
            };
            if tick >= from {
                out.push(Recorded { tick, agent: d.agent, action: d.action, cause });
            }
        }
    }
    Ok(out)
}
