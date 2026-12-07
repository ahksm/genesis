//! Invariants checked while a lab run lives (issue #16): what must hold in
//! every world whatever its numbers. A violation is a bug of the rules or
//! of the lab, never a result of an experiment.
//!
//! - the tick advances by one each step;
//! - every living agent has a place and a life record, and its needs stay
//!   on their scale (`0..=NEED_MAX`);
//! - the day's count of the living equals the bodies;
//! - stocks counted since the world began (food eaten by species) never
//!   go down: a difference of two days is never negative;
//! - the running hashes of the chunks, of the discovery map and of the dead
//!   equal those worked out anew (`World::check_roots`), every day.
//!
//! The run also keeps a chain of its daily state hashes, so that two runs
//! can be compared day by day by one digest (`--check-replay`).

use genesis_core::{DayStats, NEED_MAX, StateHash, Tick, World};

/// Violations listed one by one at most; the others are only counted.
const LISTED: usize = 10;

#[derive(Clone, Debug, Default)]
pub struct Checks {
    /// The first violations, in words.
    pub violations: Vec<String>,
    /// All violations.
    pub count: u64,
    /// Chain of the state hashes of every day end and of the last tick:
    /// `chain = blake3(chain ‖ state hash)`.
    pub chain: StateHash,
    /// State hash after the last tick.
    pub last: StateHash,
    /// Days whose ends were checked.
    pub days: u64,
}

impl Checks {
    fn fail(&mut self, what: String) {
        self.count += 1;
        if self.violations.len() < LISTED {
            self.violations.push(what);
        }
    }

    fn link(&mut self, hash: &StateHash) {
        let mut h = blake3::Hasher::new_derive_key("genesis.lab.chain.v1");
        h.update(&self.chain);
        h.update(hash);
        self.chain = *h.finalize().as_bytes();
    }

    /// After the step of `tick`.
    pub fn tick(&mut self, world: &World, tick: Tick) {
        if world.tick() != tick + 1 {
            self.fail(format!("такт {tick}: после шага мир на такте {}, а не {}", world.tick(), tick + 1));
        }
        let state = world.state();
        for (id, body) in state.body.iter() {
            if state.pos.get(id).is_none() || state.life.get(id).is_none() {
                self.fail(format!("такт {tick}: у живого {id} нет места или записи о жизни"));
            }
            let needs =
                [("голод", body.hunger), ("жажда", body.thirst), ("силы", body.energy), ("здоровье", body.health)];
            for (name, v) in needs {
                if v > NEED_MAX {
                    self.fail(format!("такт {tick}: у {id} {name} {v} — выше шкалы ({NEED_MAX})"));
                }
            }
        }
    }

    /// At the end of a day: `day` is its statistics, `eaten_before` the
    /// eaten counters of the day before.
    pub fn day(&mut self, world: &World, day: &DayStats, eaten_before: &[u64]) {
        self.days += 1;
        let tick = world.tick();
        let bodies = world.state().body.len();
        if day.alive as usize != bodies {
            self.fail(format!("такт {tick}: живых по итогам дня {}, а тел {bodies}", day.alive));
        }
        for (s, (now, before)) in day.eaten.iter().zip(eaten_before).enumerate() {
            if now < before {
                self.fail(format!("такт {tick}: счёт съеденного вида {s} уменьшился: {before} → {now}"));
            }
        }
        if day.eaten.len() < eaten_before.len() {
            self.fail(format!("такт {tick}: счётчиков съеденного стало меньше"));
        }
        if world.check_roots().is_err() {
            self.fail(format!("такт {tick}: текущие хеши участков, открытий или умерших не сходятся с пересчётом"));
        }
        self.link(&world.state_hash());
    }

    /// After the last tick.
    pub fn finish(&mut self, world: &World) {
        self.last = world.state_hash();
        let last = self.last;
        self.link(&last);
    }
}

/// Lowercase hex of a hash.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
