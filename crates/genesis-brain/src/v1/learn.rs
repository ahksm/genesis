//! Learning and control of mind v1, step 2 of the design
//! (`docs/design/mind-v1.md`, 6.2): model-free values of options learned
//! from what they brought, arbitration between them and the model-based
//! values by uncertainty (Daw, Niv & Dayan 2005), and exploration by
//! uncertainty.
//!
//! *What an option brought.* At each tick the mind compares the drive it
//! has with the drive it would have had if it had done nothing: its body
//! model's drift from the tick before. The difference is the tick's
//! *advantage* over doing nothing, the same quantity the model-based values
//! predict (resting is their zero; Keramati & Gutkin 2014 for the reward as
//! drive reduction). An option chosen at tick `t` is credited with every
//! advantage that follows within the discount horizon, at the hyperbolic
//! weight of its delay, `H / (H + age)`; the sum stops when that weight
//! falls to a quarter, at `3 H` (an n-step return without bootstrapping:
//! Sutton & Barto 2018, 7.1). What follows the option counts too: a walk
//! to food is worth the meal at its end.
//!
//! *Model-free value.* `Q[s, k]` for a coarse state `s` and an option kind
//! `k`: the average of the returns of `k` chosen in `s` (a sample average
//! up to `2^learn_shift` samples, then a running one: Sutton & Barto 2018,
//! 2.4–2.5). Nothing is valued before it is experienced: no entry, no
//! model-free value.
//!
//! *Arbitration.* Each controller's uncertainty is the standard error of
//! its estimate: its mean absolute prediction error over the square root
//! of its samples. The model-free value decides where its uncertainty is
//! below the model's for that option kind (Daw, Niv & Dayan 2005: each
//! controller is trusted where it is more certain).
//!
//! *Exploration.* The value an option is chosen by is a sample around its
//! estimate, as wide as that estimate's uncertainty (Thompson sampling;
//! people explore at random in proportion to the uncertainty of their
//! values: Gershman 2018). Before any return of an option kind is known,
//! the model's value of it is taken to be as uncertain as it is large. The
//! sample is held for a discount horizon, so commitment is kept.
//!
//! *Novelty and progress* (6.5) are reported for curiosity: an option never
//! taken in a state like this is novel by what is at stake (the drive of
//! the need it serves); one whose errors here are falling shows progress.

use super::Opt;
use super::drive::{FULL, Levels, drifted, idx};
use super::numbers::V1Numbers;
use crate::Need;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Number of option kinds.
pub const KINDS: usize = Opt::ALL.len();

/// Which controller's value decided. Only append (it is in the cause record).
pub use crate::Controller;

/// A coarse state of the model-free table (`docs/design/mind-v1.md`, 6.2):
/// the dominant need, its size (under a quarter, a half, the whole scale,
/// beyond), night or day, others in sight or not, and the fear felt (none,
/// some, much).
pub fn coarse(dominant: Need, deviation: i64, night: bool, company: bool, fear: u8) -> u16 {
    let size = match deviation {
        x if x < FULL / 4 => 0,
        x if x < FULL / 2 => 1,
        x if x < FULL => 2,
        _ => 3,
    };
    let s = (idx(dominant) as u16 * 4 + size) * 2 + u16::from(night);
    (s * 2 + u16::from(company)) * 3 + u16::from(fear.min(2))
}

/// An estimate and how far it has been off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Est {
    /// The value (model-free; unused for the model, whose value is computed).
    pub q: i64,
    /// Mean absolute prediction error, and the same averaged over fewer
    /// samples (half the shift): while errors fall, the fast average is
    /// below the slow one, and the difference is the learning progress.
    pub err: i64,
    pub fast: i64,
    /// Returns seen.
    pub n: u32,
    /// The tick of the last return learned from.
    pub at: genesis_core::Tick,
}

impl Est {
    /// The standard error of the estimate: its spread over the root of its
    /// samples.
    pub fn uncertainty(&self) -> i64 {
        self.err / i64::from(self.n.max(1)).isqrt().max(1)
    }

    fn learn(&mut self, g: i64, predicted: i64, shift: u32) {
        self.n = self.n.saturating_add(1);
        let k = i64::from(self.n.min(1 << shift.min(16)));
        let d = g - predicted;
        self.q += (g - self.q) / k;
        self.err += (d.abs() - self.err) / k;
        let kf = i64::from(self.n.min(1 << (shift / 2).min(16)));
        self.fast += (d.abs() - self.fast) / kf;
    }

    /// Learning progress (Oudeyer, Kaplan & Hafner 2007): how much the
    /// errors have been falling, the slow average less the fast one.
    pub fn progress(&self) -> i64 {
        (self.err - self.fast).max(0)
    }
}

/// An option chosen and the advantages credited to it so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Pending {
    state: u16,
    opt: Opt,
    /// The model-based value it had when chosen.
    model: i64,
    age: i64,
    acc: i64,
}

/// At most this many chosen options are followed at once; the oldest is
/// closed early when another comes (a choice a tick for the whole window
/// is not seen: options last).
const FOLLOWED: usize = 64;

/// What the mind learned of the value of its options.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Values {
    table: BTreeMap<(u16, Opt), Est>,
    model: [Est; KINDS],
    pending: VecDeque<Pending>,
    prev: Option<Levels>,
    /// The tick of the last [`Values::tick`].
    now: genesis_core::Tick,
}

impl Values {
    /// The tick's advantage over doing nothing, credited to the options
    /// chosen within the window; those whose window has passed are learned
    /// from. `l` are the levels now, `drift` the body model's.
    pub fn tick(&mut self, now: genesis_core::Tick, l: &Levels, drift: &Levels, n: &V1Numbers) {
        self.now = now;
        if let Some(p) = self.prev {
            let a = super::drive::drive(&drifted(&p, drift, 1), n) - super::drive::drive(l, n);
            let h = n.discount_half.max(1);
            for q in &mut self.pending {
                q.acc += a * h / (h + q.age);
                q.age += 1;
            }
            while self.pending.front().is_some_and(|q| q.age >= 3 * h) {
                let q = self.pending.pop_front().expect("front");
                self.close(q, n);
            }
        }
        self.prev = Some(*l);
    }

    fn close(&mut self, q: Pending, n: &V1Numbers) {
        let e = self.table.entry((q.state, q.opt)).or_default();
        let before = e.q;
        e.learn(q.acc, before, n.learn_shift);
        e.at = self.now;
        let m = &mut self.model[q.opt as usize];
        m.learn(q.acc, q.model, n.learn_shift);
        m.at = self.now;
    }

    /// An option chosen now, in coarse state `state`, with model value `model`.
    pub fn chose(&mut self, state: u16, opt: Opt, model: i64, n: &V1Numbers) {
        if self.pending.len() >= FOLLOWED {
            let q = self.pending.pop_front().expect("full");
            self.close(q, n);
        }
        self.pending.push_back(Pending { state, opt, model, age: 0, acc: 0 });
    }

    /// The value of `opt` in `state`: the model-free one where it is more
    /// certain than the model's, else the model's (`model`); and the
    /// uncertainty of the one taken (`stake` before any return is known).
    pub fn arbitrate(&self, state: u16, opt: Opt, model: i64, stake: i64) -> Arbitrated {
        let m = self.model[opt as usize];
        // A prediction never checked is as uncertain as it is large.
        let mb = if m.n == 0 { model.abs() } else { m.uncertainty() };
        let learned = self.table.get(&(state, opt)).filter(|e| e.n > 0);
        // Novelty: never taken in a state like this, its outcome here is as
        // uncertain as what is at stake. Progress: its errors here falling.
        let novelty = if learned.is_none() { stake } else { 0 };
        let progress = learned.map_or(0, Est::progress);
        match learned {
            Some(e) if e.uncertainty() < mb => {
                Arbitrated { value: e.q, by: Controller::Learned, uncertainty: e.uncertainty(), novelty, progress }
            }
            _ => Arbitrated { value: model, by: Controller::Model, uncertainty: mb, novelty, progress },
        }
    }

    /// The model-free estimate (for tests and the observer).
    pub fn learned(&self, state: u16, opt: Opt) -> Option<Est> {
        self.table.get(&(state, opt)).copied()
    }

    /// Every learned estimate, by coarse state and option kind (for the
    /// observer).
    pub fn table(&self) -> &BTreeMap<(u16, Opt), Est> {
        &self.table
    }

    /// The model's record for an option kind (for tests and the observer).
    pub fn model_record(&self, opt: Opt) -> Est {
        self.model[opt as usize]
    }
}

/// An option's value as arbitrated (drive units).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arbitrated {
    pub value: i64,
    pub by: Controller,
    /// The uncertainty of the value taken.
    pub uncertainty: i64,
    /// Novelty and learning progress of the option in this state
    /// (`docs/design/mind-v1.md`, 6.5).
    pub novelty: i64,
    pub progress: i64,
}

/// A sample in `-1000..=1000` (triangular: the sum of two uniform draws),
/// for each option kind, from a keyed stream: the exploration of one
/// discount horizon.
pub fn draws(rng: &mut genesis_core::rng::Stream) -> [i16; KINDS] {
    let mut out = [0; KINDS];
    for d in &mut out {
        let a = genesis_core::rng::below(rng, 1001) as i16;
        let b = genesis_core::rng::below(rng, 1001) as i16;
        *d = a + b - 1000;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_estimate_averages_its_samples_then_runs() {
        let mut e = Est::default();
        e.learn(100, 0, 5);
        assert_eq!((e.q, e.err, e.n), (100, 100, 1));
        e.learn(200, 100, 5);
        assert_eq!((e.q, e.err), (150, 100));
        assert_eq!(e.uncertainty(), 100);
        for _ in 0..200 {
            e.learn(0, 0, 5);
        }
        // Within the truncation of integer steps of a 32nd.
        assert!(e.q.abs() < 32 && e.err < 32, "{e:?}");
    }

    #[test]
    fn an_option_is_credited_with_what_follows_it_within_the_window() {
        let n = V1Numbers::default();
        let mut v = Values::default();
        let drift = [0; 8];
        let mut l = [0; 8];
        l[idx(Need::Hunger)] = 500_000;
        v.tick(0, &l, &drift, &n);
        v.chose(7, Opt::SearchFood, -5_000, &n);
        // Ten ticks later it eats: hunger 50 % → 30 %.
        for _ in 0..10 {
            v.tick(0, &l, &drift, &n);
        }
        l[idx(Need::Hunger)] = 300_000;
        v.tick(0, &l, &drift, &n);
        for _ in 0..(3 * n.discount_half) {
            v.tick(0, &l, &drift, &n);
        }
        let e = v.learned(7, Opt::SearchFood).expect("learned");
        // 0.25 − 0.09 of a million, at the weight of a delay of 10 ticks.
        assert_eq!(e.q, 160_000 * 120 / 130);
        assert_eq!(e.n, 1);
        let m = v.model_record(Opt::SearchFood);
        assert_eq!(m.err, e.q + 5_000);
        // The model was further off than the learned value is uncertain:
        // the learned value decides.
        let a = v.arbitrate(7, Opt::SearchFood, -5_000, 0);
        assert_eq!((a.value, a.by, a.novelty), (e.q, Controller::Learned, 0));
        // Elsewhere nothing is learned: the model decides, as uncertain as
        // it has been.
        let a = v.arbitrate(8, Opt::SearchFood, -5_000, 9);
        assert_eq!((a.value, a.by, a.uncertainty, a.novelty), (-5_000, Controller::Model, m.err, 9));
        // A kind never measured: as uncertain as its value is large.
        assert_eq!(v.arbitrate(8, Opt::Rest, -7_000, 9).uncertainty, 7_000);
    }

    #[test]
    fn drift_as_predicted_is_no_advantage() {
        let n = V1Numbers::default();
        let mut v = Values::default();
        let mut drift = [0; 8];
        drift[idx(Need::Hunger)] = 250;
        let mut l = [0; 8];
        l[idx(Need::Hunger)] = 500_000;
        v.tick(0, &l, &drift, &n);
        v.chose(3, Opt::Rest, 0, &n);
        for _ in 0..(3 * n.discount_half) {
            l = drifted(&l, &drift, 1);
            v.tick(0, &l, &drift, &n);
        }
        assert_eq!(v.learned(3, Opt::Rest).map(|e| e.q), Some(0));
    }
}
