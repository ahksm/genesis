//! Others' harm as mind v1 perceives it (brain version 3;
//! `docs/design/mind-v1.md`, 6.5, 6.8 and 6.10): empathic distress and
//! care, fear learned by seeing others hurt, and the behavioural immune
//! system.
//!
//! *Perception.* The core shows what a human eye or ear makes out of
//! another's harm at its distance (`genesis_core::harm`): a limp, a body
//! lying, a wound and signs of illness close by, a moan, a fall, a death,
//! eating and being fed close by. The mind turns them into the other's
//! distress on its own scales (perception-action model: the perceived
//! state of another activates one's own representation of it; Preston &
//! de Waal 2002): their pain (the limp's or the wound's severity, or the
//! moaning level), their illness (the signs' severity), and the hunger it
//! infers by simulation (Gallese & Goldman 1998): watched close by while
//! in distress and not seen to eat, the other grows hungry at the rate
//! its own hunger grows; seen eating or fed, it is not hungry.
//!
//! *Empathic distress* (6.8). The distress perceived in each other, times
//! the empathy number, the sociability gene and how close it is to them
//! (kin, or the time it spent near them against the most it spent near
//! anyone: empathy is stronger toward the familiar and kin, de Waal 2008;
//! Hamilton 1964 for why kin), is felt as its own: a variable of its drive
//! (`Need::Empathy`). What it knew of someone out of sight is kept at the
//! retention of episodic memory (`1/√(1 + days)`), so walking away does
//! not relieve it at once (escape is not free when the other is close:
//! Batson et al. 1981). Options that reduce it (a bite given to the one in
//! distress, going to food beside them) are valued by the same
//! homeostatic valuation as every other option, and learned from what
//! they brought (a care act is credited with the drop of the helper's
//! distress when the other eats or recovers).
//!
//! *Observational fear* (6.5; Olsson & Phelps 2007; Debiec & Olsson 2017).
//! Seeing someone hurt (a fall, with its light, place and whether they
//! were walking) or die is written as an episode of the witness's own,
//! with the harm it saw (the drive its own pain of that severity would
//! have; a death the drive of full pain), times its empathy toward them:
//! weaker than its own hurt unless they are kin, and stronger in the more
//! empathic (Olsson, Nearing & Phelps 2007). Seeing others walk the dark
//! unharmed is exposure without harm (vicarious extinction: Golkar,
//! Selbing, Flygare, Öhman & Olsson 2013), at the same weight.
//!
//! *Behavioural immune system* (Schaller & Park 2011). Signs of illness
//! evoke disgust: the malaise it sees, felt as a cost of going near the
//! sick (its own drive of that malaise, times the disgust number and the
//! fearfulness gene), larger when it feels unwell itself (felt
//! vulnerability). Where it saw someone ill is an episode (avoided as a
//! place). Disgust competes with care in the value of going near someone:
//! the closer they are, the more the empathic relief outweighs it.

use super::drive::{FULL, MOST, term};
use super::numbers::V1Numbers;
use crate::v0::Mind;
use genesis_core::harm::MOAN_PAIN;
use genesis_core::health::VISIBLE_SEVERITY;
use genesis_core::{EntityId, Observation, TICKS_PER_DAY, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One other as the mind knows them now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// When and where it last saw them.
    pub seen: Tick,
    pub x: i32,
    pub y: i32,
    pub asleep: bool,
    /// Their pain and illness as perceived then, and the hunger it infers
    /// (each `0..=FULL`).
    pub pain: i64,
    pub ill: i64,
    pub hunger: i64,
    /// Kin, and closeness ‰ (see [`closeness`]).
    pub kin: bool,
    pub closeness: u16,
    /// Seen to die.
    pub dead: bool,
    /// The day it last wrote an episode of seeing them ill.
    pub ill_day: u64,
    /// Bites it gave them.
    pub given: u32,
}

impl Person {
    /// The distress it perceives in them (`0..=FULL`).
    pub fn distress(&self) -> i64 {
        (self.pain + self.ill + self.hunger).min(FULL)
    }

    /// Their distress as it holds it now: at the retention of the time
    /// since it saw them (`1/√(1 + days)`).
    pub fn held(&self, now: Tick) -> i64 {
        let days = (now.saturating_sub(self.seen) / TICKS_PER_DAY) as i64;
        self.distress() / (1 + days).isqrt().max(1)
    }
}

/// What it witnessed this tick of another's harm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Witnessed {
    /// Someone hurt (a fall) at `at`, walking or not, with the harm it saw
    /// (drive units, empathy applied).
    Hurt {
        who: EntityId,
        at: (i32, i32),
        walking: bool,
        harm: i64,
    },
    Died {
        who: EntityId,
        at: (i32, i32),
        harm: i64,
    },
    Ill {
        who: EntityId,
        at: (i32, i32),
        harm: i64,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Social {
    persons: BTreeMap<EntityId, Person>,
    /// Steps in the dark it saw others take, in thousandths, weighted as
    /// what it learns by seeing (exposure without harm).
    pub seen_dark: u64,
    /// The empathic distress of the last tick (`0..=MOST`).
    pub level: i64,
}

/// Closeness ‰: 1000 for kin, else the time spent near them over the most
/// it spent near anyone.
pub(crate) fn closeness(m: &Mind, id: EntityId, most: u64) -> (bool, u16) {
    let (kin, near) = m.closeness(id);
    if kin {
        return (true, 1000);
    }
    (false, (near * 1000 / most.max(1)).min(1000) as u16)
}

/// The share of another's state it feels as its own toward someone of
/// closeness `c` ‰: the empathy number by the sociability gene (‰ of the
/// average 500), by closeness.
pub fn gain(n: &V1Numbers, sociability: u16, c: u16) -> i64 {
    (n.empathy * i64::from(sociability) / 500).min(1000) * i64::from(c) / 1000
}

impl Social {
    /// The people it knows something of.
    pub fn persons(&self) -> &BTreeMap<EntityId, Person> {
        &self.persons
    }

    pub fn person(&self, id: EntityId) -> Option<&Person> {
        self.persons.get(&id)
    }

    /// Takes in what it sees of others this tick; returns what it
    /// witnessed. `hunger_drift` is its own hunger's rate (simulation of
    /// theirs).
    pub(crate) fn perceive(&mut self, obs: &Observation, m: &Mind, n: &V1Numbers, hunger_drift: i64) -> Vec<Witnessed> {
        let mut out = Vec::new();
        if obs.asleep {
            self.level = self.felt(obs.tick, n, obs.temperament.sociability);
            return out;
        }
        let dark = obs.light < super::NIGHT;
        let soc = obs.temperament.sociability;
        let most = std::cell::OnceCell::new();
        let pain_w = n.weight[super::drive::idx(crate::Need::Pain)];
        let ill_w = n.weight[super::drive::idx(crate::Need::Malaise)];
        let day = obs.tick / TICKS_PER_DAY;
        for o in &obs.others {
            let h = o.harm;
            let at = (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy));
            let moaning = if h.moaning { MOAN_PAIN } else { 0 };
            let pain = i64::from(h.limp.max(h.wound).max(moaning)) * 1000;
            let looks_ill = o.visibly_ill && h.limp == 0 && h.wound == 0 && !h.moaning;
            let ill = i64::from(if h.ill > 0 {
                h.ill
            } else if looks_ill {
                VISIBLE_SEVERITY
            } else {
                0
            }) * 1000;
            if dark && h.moving {
                let (_, c) = closeness(m, o.id, *most.get_or_init(|| m.most_time_near()));
                self.seen_dark += gain(n, soc, c) as u64;
            }
            let known = self.persons.contains_key(&o.id);
            if !known && pain == 0 && ill == 0 && h.hurt == 0 {
                continue;
            }
            let (kin, c) = closeness(m, o.id, *most.get_or_init(|| m.most_time_near()));
            let g = gain(n, soc, c);
            let p = self.persons.entry(o.id).or_default();
            let close = o.dx.abs().max(o.dy.abs()) <= 1;
            // Hunger it infers: watched close by in distress and not eating.
            if h.ate || h.fed {
                p.hunger = 0;
            } else if close && (pain > 0 || ill > 0) {
                p.hunger = (p.hunger + hunger_drift.max(0)).min(FULL);
            } else if pain == 0 && ill == 0 {
                p.hunger = 0;
            }
            *p = Person { seen: obs.tick, x: at.0, y: at.1, asleep: o.asleep, pain, ill, kin, closeness: c, ..*p };
            if h.hurt > 0 {
                let harm = term(pain_w, i64::from(h.hurt) * 1000, n.exponent) * g / 1000;
                out.push(Witnessed::Hurt { who: o.id, at, walking: h.moving, harm });
            }
            if ill > 0 && p.ill_day != day + 1 {
                p.ill_day = day + 1;
                out.push(Witnessed::Ill { who: o.id, at, harm: disgust_of(ill, ill_w, n, obs) });
            }
        }
        for d in &obs.deaths_seen {
            let at = (obs.x + i32::from(d.dx), obs.y + i32::from(d.dy));
            let (kin, c) = closeness(m, d.id, *most.get_or_init(|| m.most_time_near()));
            let g = gain(n, soc, c);
            let p = self.persons.entry(d.id).or_default();
            *p = Person { seen: obs.tick, x: at.0, y: at.1, kin, closeness: c, dead: true, ..*p };
            let harm = term(pain_w, FULL, n.exponent) * g / 1000;
            out.push(Witnessed::Died { who: d.id, at, harm });
        }
        // Forget those whose distress is no longer held.
        let now = obs.tick;
        self.persons.retain(|_, p| p.held(now) > 0 || now < p.seen + TICKS_PER_DAY);
        self.level = self.felt(now, n, soc);
        out
    }

    /// The empathic distress it feels now: each one's distress as held, by
    /// the empathy toward them.
    fn felt(&self, now: Tick, n: &V1Numbers, sociability: u16) -> i64 {
        let sum: i64 = self.persons.values().map(|p| p.held(now) * gain(n, sociability, p.closeness) / 1000).sum();
        sum.min(MOST)
    }

    /// The empathic distress if `who`'s inferred hunger fell by `relief`.
    pub fn relieved(&self, now: Tick, n: &V1Numbers, sociability: u16, who: EntityId, relief: i64) -> i64 {
        let Some(p) = self.persons.get(&who) else { return self.level };
        let before = p.held(now);
        let after = Person { hunger: (p.hunger - relief).max(0), ..*p }.held(now);
        (self.level - (before - after) * gain(n, sociability, p.closeness) / 1000).max(0)
    }

    /// A bite given to `who`.
    pub fn gave(&mut self, who: EntityId) {
        if let Some(p) = self.persons.get_mut(&who) {
            p.given = p.given.saturating_add(1);
        }
    }
}

/// The cost of going near someone with illness signs of severity `ill`
/// (`0..=FULL`), drive units: its own drive of that malaise, by the
/// disgust number and the fearfulness gene (‰ of 500), raised by its own
/// malaise (felt vulnerability: at full malaise, twice).
pub fn disgust_of(ill: i64, w: i64, n: &V1Numbers, obs: &Observation) -> i64 {
    if ill == 0 {
        return 0;
    }
    let gain = (n.disgust * i64::from(obs.temperament.fearfulness) / 500).min(1000);
    term(w, ill, n.exponent) * gain / 1000 * (1000 + i64::from(obs.malaise.min(1000))) / 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distress_held_out_of_sight_fades_with_the_days() {
        let p = Person { seen: 0, pain: 400_000, hunger: 200_000, ..Person::default() };
        assert_eq!(p.distress(), 600_000);
        assert_eq!(p.held(10), 600_000);
        assert_eq!(p.held(3 * TICKS_PER_DAY), 300_000);
    }

    #[test]
    fn empathy_follows_closeness_and_the_sociability_gene() {
        let n = V1Numbers::default();
        assert_eq!(gain(&n, 500, 1000), n.empathy);
        assert_eq!(gain(&n, 500, 500), n.empathy / 2);
        assert_eq!(gain(&n, 1000, 1000), (2 * n.empathy).min(1000));
        assert_eq!(gain(&n, 500, 0), 0);
    }
}
