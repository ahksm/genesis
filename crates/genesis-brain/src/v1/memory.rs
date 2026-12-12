//! Episodic memory and fear of mind v1 (`docs/design/mind-v1.md`, 6.3 and
//! 6.4; steps 2 and 3 of this PR).
//!
//! *Episodes.* A hurt is an event the mind appraises without learning to:
//! pain is innately aversive (4.3, item 3). When pain sets in, the mind
//! writes an episode: when, where, in what light, whether it was walking,
//! and the harm (the drive of the pain that set in). Nothing else is
//! written: a calm tick writes nothing. The store holds
//! `brain.v1.episodes` records; when it is full the one least likely to be needed again is
//! overwritten (retention below).
//!
//! *Retention.* The odds that a memory is needed fall as a power of the
//! time since it was made, `t^-d` with `d = 0.5` (Anderson & Schooler
//! 1991; the decay of ACT-R's base-level activation, whose default is 0.5:
//! Anderson et al. 2004). Time is counted in days, from one.
//!
//! *Consolidation.* Asleep, the mind folds its new episodes into one store
//! of places (by region of v0's memory): the harm met there, when, and the
//! passes through it since without harm. Places are what the options walk
//! to, so fear of a place is read there.
//!
//! *Fear by appraisal.* Fear is the expected harm of an option where its
//! outcome is uncertain and the agent has no control of it (6.3): a step it
//! cannot see in the dark, a place where it was hurt. Its size is the
//! episodic estimate of the harm (Lengyel & Dayan 2007): a remembered harm
//! over the exposures to the same condition since, the episode among them,
//! times its retention. It fades with time and with harmless exposure
//! (extinction), and it is renewed by another hurt. A single event is
//! enough to make it, as one-shot avoidance needs (6.4, the falsifying
//! experiment `one-shot-avoidance`).
//!
//! *What it saw of others* (brain version 3, [`super::social`]): seeing
//! someone hurt or die, or ill, is written as an episode of its own with
//! the harm it saw (empathy applied) and who it was. A fall seen in the
//! dark of someone walking makes fear of its own steps in the dark; a hurt,
//! a death or an illness seen makes fear of the place. Steps in the dark
//! it saw others take unharmed count as exposures, at the weight of what
//! it learns by seeing.

use super::drive::FULL;
use super::social::Witnessed;
use crate::Recall;
use genesis_core::{EntityId, TICKS_PER_DAY, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Side of a region of the place store, in cells (as v0's regions).
fn region(x: i32, y: i32) -> (i32, i32) {
    crate::v0::region_of(x, y)
}

/// A remembered event. Only append to [`Kind`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Pain set in.
    #[default]
    Hurt,
    /// It saw someone hurt (a fall).
    SeenHurt,
    /// It saw someone die.
    SeenDeath,
    /// It saw someone with signs of illness.
    SeenIll,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Hurt => "hurt",
            Kind::SeenHurt => "saw_hurt",
            Kind::SeenDeath => "saw_death",
            Kind::SeenIll => "saw_ill",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Episode {
    pub tick: Tick,
    pub x: i32,
    pub y: i32,
    pub kind: Kind,
    /// It was dark.
    pub dark: bool,
    /// It took a step on the tick it happened.
    pub walking: bool,
    /// The drive it cost (drive units).
    pub harm: i64,
    /// Its steps in the dark before it (see [`Memory::dark_steps`]), and
    /// those it saw others take (thousandths, weighted).
    pub after: u64,
    pub seen_after: u64,
    /// Whom it saw (episodes of others' harm).
    pub who: Option<EntityId>,
    /// Folded into the place store.
    pub consolidated: bool,
}

/// What it knows of a region: the harm met there, when, and the ticks it
/// spent there since without harm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub harm: i64,
    pub tick: Tick,
    pub passes: u32,
    /// What the harm was, and whose.
    pub kind: Kind,
    pub who: Option<EntityId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    episodes: Vec<Episode>,
    places: BTreeMap<(i32, i32), Place>,
    /// Steps it took in the dark, all told.
    dark_steps: u64,
    /// Steps in the dark it saw others take, thousandths (weighted).
    seen_dark: u64,
}

/// `v` at the retention of an event `age` ticks old: `v / √(1 + days)`.
fn retained(v: i64, age: Tick) -> i64 {
    let days = (age / TICKS_PER_DAY) as i64;
    v / (1 + days).isqrt().max(1)
}

impl Memory {
    /// A tick: what it did (a step, in what light), and whether pain set in
    /// (`harm` > 0). Writes the episode of a hurt; counts exposures.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        now: Tick,
        at: (i32, i32),
        stepped_dark: bool,
        walking: bool,
        dark: bool,
        harm: i64,
        capacity: usize,
    ) {
        if stepped_dark {
            self.dark_steps += 1;
        }
        let r = region(at.0, at.1);
        if harm > 0 {
            let after = self.dark_steps.saturating_sub(u64::from(stepped_dark));
            let e = Episode {
                tick: now,
                x: at.0,
                y: at.1,
                kind: Kind::Hurt,
                dark,
                walking,
                harm,
                after,
                seen_after: self.seen_dark,
                who: None,
                consolidated: false,
            };
            self.write(e, capacity);
        } else if let Some(p) = self.places.get_mut(&r) {
            p.passes = p.passes.saturating_add(1);
        }
    }

    /// What it saw of others' harm this tick, and the steps in the dark it
    /// has seen others take so far (thousandths, weighted).
    pub fn witness(&mut self, now: Tick, dark: bool, seen: &[Witnessed], seen_dark: u64, capacity: usize) {
        self.seen_dark = seen_dark;
        for w in seen {
            let (kind, who, at, walking, harm) = match *w {
                Witnessed::Hurt { who, at, walking, harm } => (Kind::SeenHurt, who, at, walking, harm),
                Witnessed::Died { who, at, harm } => (Kind::SeenDeath, who, at, false, harm),
                Witnessed::Ill { who, at, harm } => (Kind::SeenIll, who, at, false, harm),
            };
            if harm <= 0 {
                continue;
            }
            let e = Episode {
                tick: now,
                x: at.0,
                y: at.1,
                kind,
                dark,
                walking,
                harm,
                after: self.dark_steps,
                seen_after: self.seen_dark,
                who: Some(who),
                consolidated: false,
            };
            self.write(e, capacity);
        }
    }

    fn write(&mut self, e: Episode, capacity: usize) {
        let now = e.tick;
        if self.episodes.len() >= capacity.max(1) {
            // Overwrite the one least retained.
            let (i, _) = self
                .episodes
                .iter()
                .enumerate()
                .min_by_key(|(i, e)| (retained(e.harm, now.saturating_sub(e.tick)), *i))
                .expect("full");
            self.episodes.remove(i);
        }
        self.episodes.push(e);
    }

    /// Asleep: new episodes go into the place store.
    pub fn consolidate(&mut self) {
        for e in self.episodes.iter_mut().filter(|e| !e.consolidated) {
            e.consolidated = true;
            let p = self.places.entry(region(e.x, e.y)).or_default();
            // The harm there, renewed by the latest hurt: the larger of what
            // is left of the old one and the new one.
            let old = retained(p.harm, e.tick.saturating_sub(p.tick)) / (1 + i64::from(p.passes));
            let (kind, who) = if e.harm >= old { (e.kind, e.who) } else { (p.kind, p.who) };
            *p = Place { harm: old.max(e.harm), tick: e.tick, passes: 0, kind, who };
        }
    }

    /// Fear of a step in the dark: the harm of each hurt met walking in
    /// the dark over its dark steps since (it included), retained; the
    /// largest, and the episode it comes from.
    pub fn dark_fear(&self, now: Tick) -> (i64, Recall) {
        let mut best = (0, Recall::None);
        for e in self.episodes.iter().filter(|e| e.dark && e.walking && matches!(e.kind, Kind::Hurt | Kind::SeenHurt)) {
            let own = self.dark_steps.saturating_sub(e.after);
            let seen = self.seen_dark.saturating_sub(e.seen_after) / 1000;
            let since = (own + seen).max(1) as i64;
            let f = retained(e.harm, now.saturating_sub(e.tick)) / since;
            if f > best.0 {
                let days = (now.saturating_sub(e.tick) / TICKS_PER_DAY).min(u64::from(u16::MAX)) as u16;
                best = (
                    f,
                    match e.who {
                        Some(who) => Recall::SawHurtInTheDark { who, days },
                        None => Recall::HurtInTheDark { days },
                    },
                );
            }
        }
        best
    }

    /// Fear of going to `to`: the harm met in its region over the passes
    /// through it since (the hurt among them), retained.
    pub fn place_fear(&self, now: Tick, to: (i32, i32)) -> (i64, Recall) {
        match self.places.get(&region(to.0, to.1)) {
            Some(p) if p.harm > 0 => {
                let f = retained(p.harm, now.saturating_sub(p.tick)) / (1 + i64::from(p.passes));
                let days = (now.saturating_sub(p.tick) / TICKS_PER_DAY).min(u64::from(u16::MAX)) as u16;
                (f, recall_of(p.kind, p.who, days))
            }
            _ => (0, Recall::None),
        }
    }

    /// Episodes held (for tests and the observer).
    pub fn episodes(&self) -> &[Episode] {
        &self.episodes
    }

    /// The place store (for the observer).
    pub fn places(&self) -> &BTreeMap<(i32, i32), Place> {
        &self.places
    }
}

/// The recall of a place's harm of `kind` (whose, `days` ago).
fn recall_of(kind: Kind, who: Option<EntityId>, days: u16) -> Recall {
    match (kind, who) {
        (Kind::SeenHurt, Some(who)) => Recall::SawHurtThere { who, days },
        (Kind::SeenDeath, Some(who)) => Recall::SawDieThere { who, days },
        (Kind::SeenIll, Some(who)) => Recall::SawIllThere { who, days },
        _ => Recall::HurtThere { days },
    }
}

/// The harm of pain that set in between two levels of pain (deviations),
/// in drive units with weight `w` (‰) and exponent `e`: none if it did not
/// rise.
pub fn hurt(before: i64, now: i64, w: i64, e: u32) -> i64 {
    if now <= before {
        return 0;
    }
    super::drive::term(w, now.min(FULL), e) - super::drive::term(w, before.min(FULL), e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_hurt_in_the_dark_is_feared_and_the_fear_fades_with_harmless_steps_and_time() {
        let mut m = Memory::default();
        for t in 0..100 {
            m.tick(t, (0, 0), true, true, true, 0, 32);
        }
        assert_eq!(m.dark_fear(100).0, 0);
        m.tick(100, (0, 0), true, true, true, 180_000, 32);
        let (f, r) = m.dark_fear(100);
        assert_eq!((f, r), (180_000, Recall::HurtInTheDark { days: 0 }));
        // 99 harmless steps in the dark: a hundredth.
        for t in 101..200 {
            m.tick(t, (0, 0), true, true, true, 0, 32);
        }
        assert_eq!(m.dark_fear(200).0, 1_800);
        // Three days on, half of that (1/√4).
        assert_eq!(m.dark_fear(200 + 3 * TICKS_PER_DAY).0, 900);
        // Steps by day do not extinguish it.
        for t in 200..300 {
            m.tick(t, (0, 0), false, true, false, 0, 32);
        }
        assert_eq!(m.dark_fear(300).0, 1_800);
    }

    #[test]
    fn a_hurt_is_put_to_its_place_in_sleep_and_passes_without_harm_ease_it() {
        let mut m = Memory::default();
        m.tick(10, (5, 5), false, true, false, 100_000, 32);
        assert_eq!(m.place_fear(10, (5, 5)).0, 0, "not yet consolidated");
        m.consolidate();
        assert_eq!(m.place_fear(10, (6, 6)), (100_000, Recall::HurtThere { days: 0 }));
        for t in 11..20 {
            m.tick(t, (5, 5), false, false, false, 0, 32);
        }
        assert_eq!(m.place_fear(20, (5, 5)).0, 10_000);
        // Not a step in the dark: no fear of the dark.
        assert_eq!(m.dark_fear(20).0, 0);
    }

    #[test]
    fn the_store_keeps_the_most_retained() {
        let mut m = Memory::default();
        for k in 0..37u64 {
            m.tick(k * TICKS_PER_DAY, (0, 0), false, false, false, 1000 + k as i64, 32);
        }
        assert_eq!(m.episodes().len(), 32);
        assert!(m.episodes().iter().all(|e| e.harm >= 1005));
    }
}
