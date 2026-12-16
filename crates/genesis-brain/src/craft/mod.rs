//! The craft mind (`docs/design/material-culture.md`, section 12): what an
//! agent learns about handling matter, from its own trials and from what
//! others leave behind. Nothing here names a tool or a recipe: the agent
//! keeps, per kind of handling, per substance in hand and per substance
//! handled (and, for a blow, per aim), how often it worked.
//!
//! **Curiosity by learning progress** (Oudeyer, Kaplan & Hafner 2007): the
//! interest of an option is how fast the agent's prediction of its outcome
//! is improving, the drop of the prediction error from a slow to a fast
//! running average. Something never tried has a novelty prior; something
//! mastered (always works) or hopeless (never works) becomes dull. Young
//! agents get a weak innate drive to handle objects (object play),
//! accepted by the owner on 7 December 2026, switchable in the parameters.
//!
//! **Emulation** (copying results, not movements): a piece with cutting
//! edges that the agent did not make, or a flake seen coming off in
//! another's hands, raises the interest of striking that substance.
//!
//! **Imitation** (copying the movement): a blow seen up close, with where
//! it landed as the eye judged it (`genesis_core::act`), is kept under the
//! nearest aim bin with whether a flake came off. Aims seen to work are
//! tried first and stay more interesting while the agent's own trials are
//! few. The capacity is an experiment setting per agent (0 switches it
//! off). Whom to watch is not chosen yet: every act seen counts.
//!
//! The module proposes [`CraftOption`]s; a mind (v1) weighs them against
//! its drives. All integers; no random draws: exploration of aims cycles
//! deterministically.

use genesis_core::act::{ActKind, ActObs, ActResult};
use genesis_core::input::{Action, PickTarget, StrikeTarget};
use genesis_core::knap::Blow;
use genesis_core::lifecycle::LifeStage;
use genesis_core::{EntityId, Hand, Need, Observation, PieceObs, Tick};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Kinds of handling the module learns about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Kind {
    Pick,
    Strike,
    Cut,
    Break,
    Place,
}

/// Aims of a blow the agent can try: exterior platform angle, degrees, and
/// platform depth, 0.1 mm. Coarse bins; which work is for the agent to find.
pub const EPA_BINS: [u8; 4] = [40, 55, 70, 85];
pub const PD_BINS_DMM: [u16; 3] = [20, 50, 100];
/// Bins of a blow: `epa index * 3 + pd index`.
pub const BLOW_BINS: u8 = 12;

/// No substance: picking from a stock (the target is the stock), or an
/// empty hand.
pub const NONE: u16 = u16::MAX;
/// Targets that are stocks are kept apart from substances.
const STOCK: u16 = 0x8000;

/// What an option is about: kind, substance in hand, substance handled
/// and its size class ([`size_class`]), aim bin (blows only, else 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Key {
    pub kind: Kind,
    pub tool: u16,
    pub target: u16,
    pub size: u8,
    pub bin: u8,
}

/// Size class of a piece by its mass, as hand and eye tell it: under 25 g
/// (chips and small flakes), under 100 g, under 400 g, and larger
/// (cobbles). Coarse classes, assumed.
pub fn size_class(mass_g: u32) -> u8 {
    match mass_g {
        0..25 => 0,
        25..100 => 1,
        100..400 => 2,
        _ => 3,
    }
}

/// What the agent remembers of one key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub trials: u32,
    pub successes: u32,
    /// Running averages of the prediction error, ‰: fast (1/4) and slow
    /// (1/16).
    pub err_fast: u32,
    pub err_slow: u32,
}

impl Stats {
    /// Predicted chance of success, ‰.
    pub fn predicted(&self) -> u32 {
        (self.successes * 1000).checked_div(self.trials).unwrap_or(500)
    }

    /// Learning progress, ‰: how much faster the error is falling now.
    pub fn progress(&self) -> u32 {
        self.err_slow.saturating_sub(self.err_fast)
    }

    /// Learns one outcome.
    pub fn record(&mut self, success: bool) {
        let outcome = if success { 1000 } else { 0 };
        let err = self.predicted().abs_diff(outcome);
        if self.trials == 0 {
            // The first error starts both averages; the fast one moves on.
            self.err_slow = 1000;
            self.err_fast = 1000;
        }
        self.err_fast = (self.err_fast * 3 + err) / 4;
        self.err_slow = (self.err_slow * 15 + err) / 16;
        self.trials += 1;
        self.successes += u32::from(success);
    }
}

/// Parameters of the module: every one an experiment setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftParams {
    /// Interest of something never tried, ‰ (assumed).
    pub novelty_permille: u32,
    /// Factor of interest for infants, children and adolescents, ‰: the
    /// innate drive to play with objects (1000 switches it off; assumed).
    pub juvenile_play_permille: u32,
    /// Interest added to striking a substance seen worked by others, ‰
    /// (assumed).
    pub emulation_permille: u32,
    /// Pieces on the ground considered as targets at most.
    pub targets_max: usize,
    /// Interest added to an aim seen to work in another's hands, ‰, while
    /// the agent's own trials are few (0: no imitation; assumed).
    pub imitation_permille: u32,
}

impl Default for CraftParams {
    fn default() -> Self {
        Self {
            novelty_permille: 300,
            juvenile_play_permille: 1500,
            emulation_permille: 200,
            targets_max: 8,
            imitation_permille: 400,
        }
    }
}

/// Why the module proposes an option (append-only).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CraftCause {
    /// Never tried: novelty.
    Explore { kind: Kind },
    /// Tried before: its learning progress.
    Affordance { key: Key, trials: u32, successes: u32 },
    /// A worked piece of this substance was seen, not made by the agent.
    Emulate { substance: u16 },
    /// Others were seen doing it: how often, and how often it worked.
    Imitate { key: Key, watched: u32, worked: u32 },
}

/// What the agent saw others do under one key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub watched: u32,
    pub worked: u32,
}

/// An option for the mind to weigh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftOption {
    pub action: Action,
    /// Expected duration, ticks.
    pub ticks: u32,
    /// A need the outcome is known to serve, and by how much, ‰ of its
    /// scale. None yet: handling matter serves no need in today's world.
    pub relief: Option<(Need, i32)>,
    /// Expected learning progress, ‰ (with novelty, play and emulation).
    pub progress: i32,
    /// Expected cost of pain or injury, ‰ (none known yet).
    pub risk: i32,
    pub cause: CraftCause,
}

/// What the agent tried last, to judge it by the next observation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Pending {
    key: Key,
    action: Action,
    target: Option<EntityId>,
    target_groove: u32,
    ground: BTreeSet<EntityId>,
    placed: BTreeSet<EntityId>,
    held: [Option<EntityId>; 2],
}

/// The craft mind of one agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftMind {
    pub params: CraftParams,
    pub stats: BTreeMap<Key, Stats>,
    /// Substances seen worked (pieces with edges not made by the agent, or
    /// struck by another with a flake coming off), with the size class of
    /// the smallest such product: striking a larger piece of that stone
    /// is what made it.
    pub seen_worked: BTreeMap<u16, u8>,
    /// Acts of others seen, by key with the tool left out (imitation).
    pub seen: BTreeMap<Key, Seen>,
    /// Pieces the agent made or worked (flakes it struck off, parts it cut,
    /// cores it struck).
    made: BTreeSet<EntityId>,
    pending: Option<Pending>,
}

/// One line of what the agent knows, for the dossier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowHow {
    pub key: Key,
    pub trials: u32,
    pub successes: u32,
    pub progress: u32,
}

fn hands(obs: &Observation) -> [Option<&PieceObs>; 2] {
    [obs.hands[0].as_ref(), obs.hands[1].as_ref()]
}

fn hand_of(i: usize) -> Hand {
    if i == 0 { Hand::Left } else { Hand::Right }
}

/// The aim bin nearest to a blow seen landing at `epa` degrees and `pd`
/// tenths of a millimetre.
pub fn nearest_bin(epa: u8, pd: u16) -> u8 {
    let e = (0..EPA_BINS.len()).min_by_key(|i| EPA_BINS[*i].abs_diff(epa)).unwrap_or(0);
    let d = (0..PD_BINS_DMM.len()).min_by_key(|i| PD_BINS_DMM[*i].abs_diff(pd)).unwrap_or(0);
    (e * 3 + d) as u8
}

fn juvenile(stage: LifeStage) -> bool {
    !matches!(stage, LifeStage::Adult | LifeStage::Elder)
}

impl CraftMind {
    pub fn new(params: CraftParams) -> Self {
        Self { params, ..Self::default() }
    }

    fn interest(&self, key: &Key, stage: LifeStage) -> (i32, CraftCause) {
        let (mut v, cause) = match self.stats.get(key) {
            None => (self.params.novelty_permille, CraftCause::Explore { kind: key.kind }),
            Some(s) => (s.progress(), CraftCause::Affordance { key: *key, trials: s.trials, successes: s.successes }),
        };
        let mut cause = cause;
        if key.kind == Kind::Strike && self.seen_worked.get(&key.target).is_some_and(|s| key.size > *s) {
            v += self.params.emulation_permille;
            if matches!(cause, CraftCause::Explore { .. }) {
                cause = CraftCause::Emulate { substance: key.target };
            }
        }
        let bonus = self.imitation(key);
        if bonus > 0 {
            v += bonus;
            if !matches!(cause, CraftCause::Affordance { .. }) {
                let s = self.seen[&Key { tool: NONE, ..*key }];
                cause = CraftCause::Imitate { key: *key, watched: s.watched, worked: s.worked };
            }
        }
        if juvenile(stage) {
            v = v * self.params.juvenile_play_permille / 1000;
        }
        (v as i32, cause)
    }

    fn option(&self, key: Key, action: Action, stage: LifeStage) -> CraftOption {
        let (progress, cause) = self.interest(&key, stage);
        CraftOption { action, ticks: 1, relief: None, progress, risk: 0, cause }
    }

    /// Interest from others seen doing `key`: the capacity times the share
    /// that worked (by the rule of succession, (worked + 1) / (watched +
    /// 2), so that one lucky sight counts less than many), fading as the
    /// agent's own trials grow (4 / (4 + n)).
    fn imitation(&self, key: &Key) -> u32 {
        let Some(s) = self.seen.get(&Key { tool: NONE, ..*key }) else { return 0 };
        if s.worked == 0 || self.params.imitation_permille == 0 {
            return 0;
        }
        let own = self.stats.get(key).map_or(0, |t| t.trials);
        let share = u64::from(self.params.imitation_permille) * u64::from(s.worked + 1) / u64::from(s.watched + 2);
        (share * 4 / (4 + u64::from(own))) as u32
    }

    /// The blow to try on (hammer, core): an untried aim seen to work in
    /// others' hands, else the first untried one, else the one of most
    /// interest.
    fn blow_for(&self, tool: u16, target: u16, size: u8) -> (u8, Blow) {
        let key = |bin| Key { kind: Kind::Strike, tool, target, size, bin };
        let untried: Vec<u8> = (0..BLOW_BINS).filter(|b| !self.stats.contains_key(&key(*b))).collect();
        let copied = untried
            .iter()
            .copied()
            .filter(|b| self.imitation(&key(*b)) > 0)
            .max_by_key(|b| (self.imitation(&key(*b)), u8::MAX - b));
        let bin = match (copied, untried.first()) {
            (Some(b), _) => b,
            (None, Some(b)) => *b,
            (None, None) => (0..BLOW_BINS)
                .max_by_key(|b| {
                    let k = key(*b);
                    (self.stats.get(&k).map_or(0, Stats::progress) + self.imitation(&k), u8::MAX - b)
                })
                .unwrap_or(0),
        };
        let blow = Blow {
            epa_deg: EPA_BINS[usize::from(bin / 3)],
            pd_dmm: PD_BINS_DMM[usize::from(bin % 3)],
            force_permille: 1000,
        };
        (bin, blow)
    }

    /// The handling options the observation affords, with their interest.
    pub fn candidates(&self, obs: &Observation, _now: Tick) -> Vec<CraftOption> {
        if obs.asleep {
            return Vec::new();
        }
        let stage = obs.life_stage;
        let mut out = Vec::new();
        let held = hands(obs);
        let free = held.iter().any(|h| h.is_none());
        let ground: Vec<&PieceObs> = obs.pieces_here.iter().take(self.params.targets_max).collect();
        if free {
            for s in &obs.stocks_here {
                let key = Key { kind: Kind::Pick, tool: NONE, target: STOCK | s, size: 0, bin: 0 };
                out.push(self.option(key, Action::Pick(PickTarget::Stock(*s)), stage));
            }
            for p in &ground {
                let key = Key { kind: Kind::Pick, tool: NONE, target: p.substance, size: size_class(p.mass_g), bin: 0 };
                out.push(self.option(key, Action::Pick(PickTarget::Piece(p.id)), stage));
            }
        }
        for (i, h) in held.iter().enumerate() {
            let Some(h) = h else { continue };
            let hand = hand_of(i);
            let other = held[1 - i];
            let mut targets: Vec<(StrikeTarget, &PieceObs)> = Vec::new();
            if let Some(o) = other {
                targets.push((StrikeTarget::OtherHand, o));
            }
            targets.extend(ground.iter().map(|p| (StrikeTarget::Ground(p.id), *p)));
            for (target, t) in &targets {
                let size = size_class(t.mass_g);
                let (bin, blow) = self.blow_for(h.substance, t.substance, size);
                let key = Key { kind: Kind::Strike, tool: h.substance, target: t.substance, size, bin };
                out.push(self.option(key, Action::Strike { hand, target: *target, blow }, stage));
                if h.edges > 0 {
                    let key = Key { kind: Kind::Cut, tool: h.substance, target: t.substance, size, bin: 0 };
                    out.push(self.option(key, Action::Cut { hand, target: *target, at_permille: 500 }, stage));
                }
            }
            if other.is_none() {
                let key = Key {
                    kind: Kind::Break,
                    tool: h.substance,
                    target: h.substance,
                    size: size_class(h.mass_g),
                    bin: 0,
                };
                out.push(self.option(key, Action::Break(hand), stage));
            }
            // Lay it flat on the ground of the site, beside what lies there.
            let cells = (u32::from(h.dims_mm[0]) + 125) / 250;
            if (1..28).contains(&cells) {
                let row = 2 + (obs.placed_here.len() % 28) as u8;
                let a = [2, row, 0];
                let b = [2 + cells as u8, row, 0];
                let key =
                    Key { kind: Kind::Place, tool: h.substance, target: NONE, size: size_class(h.mass_g), bin: 0 };
                out.push(self.option(key, Action::Place { hand, a, b }, stage));
            }
        }
        out
    }

    /// Learns from the observation after the agent's last action, and
    /// notes worked pieces it did not make.
    pub fn observe(&mut self, obs: &Observation, prev_action: Option<Action>, _now: Tick) {
        if let (Some(p), Some(a)) = (self.pending.take(), prev_action)
            && p.action == a
        {
            let success = self.judge(&p, obs);
            self.stats.entry(p.key).or_default().record(success);
        }
        for o in &obs.others {
            if let Some(a) = o.act {
                self.watch(&a);
            }
        }
        for p in &obs.pieces_here {
            if p.edges > 0 && !self.made.contains(&p.id) {
                self.worked(p.substance, size_class(p.mass_g));
            }
        }
    }

    fn worked(&mut self, substance: u16, product: u8) {
        let s = self.seen_worked.entry(substance).or_insert(product);
        *s = (*s).min(product);
    }

    /// Learns from an act of another seen up close.
    fn watch(&mut self, a: &ActObs) {
        if a.kind == ActKind::Strike && a.result == ActResult::Flake {
            // The flake came off a piece of this size: a piece as large
            // or larger will do.
            self.worked(a.target, size_class(a.target_g).saturating_sub(1));
        }
        let (kind, worked) = match a.kind {
            ActKind::Strike => (Kind::Strike, a.result == ActResult::Flake),
            ActKind::Cut => (Kind::Cut, matches!(a.result, ActResult::Grooved | ActResult::CutThrough)),
            ActKind::Break => (Kind::Break, a.result == ActResult::Broke),
            ActKind::Place => (Kind::Place, matches!(a.result, ActResult::Stayed | ActResult::Fell)),
        };
        let bin = match a.blow {
            Some((epa, pd)) => nearest_bin(epa, pd),
            None => 0,
        };
        // The piece in the other's hand is not told apart: a stone struck
        // on this stone, whatever the stone in hand.
        let size = size_class(a.target_g);
        let s = self.seen.entry(Key { kind, tool: NONE, target: a.target, size, bin }).or_default();
        s.watched += 1;
        s.worked += u32::from(worked);
    }

    /// Notes the action chosen now, to judge it by the next observation.
    pub fn chose(&mut self, obs: &Observation, option: &CraftOption) {
        let key = match option.cause {
            CraftCause::Affordance { key, .. } => key,
            _ => match self.key_of(obs, &option.action) {
                Some(k) => k,
                None => return,
            },
        };
        let target = match option.action {
            Action::Strike { target, .. } | Action::Cut { target, .. } => match target {
                StrikeTarget::Ground(id) => Some(id),
                StrikeTarget::OtherHand => None,
            },
            _ => None,
        };
        let target_groove = target
            .and_then(|t| obs.pieces_here.iter().find(|p| p.id == t))
            .or(match option.action {
                Action::Cut { hand, target: StrikeTarget::OtherHand, .. } => {
                    obs.hands[if hand == Hand::Left { 1 } else { 0 }].as_ref()
                }
                _ => None,
            })
            .map_or(0, |p| p.groove_um);
        self.pending = Some(Pending {
            key,
            action: option.action,
            target,
            target_groove,
            ground: obs.pieces_here.iter().map(|p| p.id).collect(),
            placed: obs.placed_here.iter().map(|(p, _, _)| p.id).collect(),
            held: [obs.hands[0].as_ref().map(|p| p.id), obs.hands[1].as_ref().map(|p| p.id)],
        });
    }

    fn key_of(&self, obs: &Observation, action: &Action) -> Option<Key> {
        let held = hands(obs);
        let piece = |h: Hand| held[if h == Hand::Left { 0 } else { 1 }];
        let on = |hand: Hand, t: &StrikeTarget| match t {
            StrikeTarget::OtherHand => piece(if hand == Hand::Left { Hand::Right } else { Hand::Left }),
            StrikeTarget::Ground(id) => obs.pieces_here.iter().find(|p| p.id == *id),
        };
        let key = |kind, tool: u16, t: &PieceObs, bin| Key {
            kind,
            tool,
            target: t.substance,
            size: size_class(t.mass_g),
            bin,
        };
        Some(match *action {
            Action::Pick(PickTarget::Stock(s)) => {
                Key { kind: Kind::Pick, tool: NONE, target: STOCK | s, size: 0, bin: 0 }
            }
            Action::Pick(PickTarget::Piece(id)) => {
                key(Kind::Pick, NONE, obs.pieces_here.iter().find(|p| p.id == id)?, 0)
            }
            Action::Strike { hand, target, blow } => {
                let bin = EPA_BINS.iter().position(|e| *e == blow.epa_deg)? as u8 * 3
                    + PD_BINS_DMM.iter().position(|d| *d == blow.pd_dmm)? as u8;
                key(Kind::Strike, piece(hand)?.substance, on(hand, &target)?, bin)
            }
            Action::Cut { hand, target, .. } => key(Kind::Cut, piece(hand)?.substance, on(hand, &target)?, 0),
            Action::Break(hand) => key(Kind::Break, piece(hand)?.substance, piece(hand)?, 0),
            Action::Place { hand, .. } => Key {
                kind: Kind::Place,
                tool: piece(hand)?.substance,
                target: NONE,
                size: size_class(piece(hand)?.mass_g),
                bin: 0,
            },
            _ => return None,
        })
    }

    /// Whether the handling worked, by what changed.
    fn judge(&mut self, p: &Pending, obs: &Observation) -> bool {
        let new_on_ground: Vec<&PieceObs> = obs.pieces_here.iter().filter(|q| !p.ground.contains(&q.id)).collect();
        let held_now = [obs.hands[0].as_ref().map(|q| q.id), obs.hands[1].as_ref().map(|q| q.id)];
        if matches!(p.key.kind, Kind::Strike | Kind::Cut) {
            // What it struck or cut, and what it held, bear its own work.
            self.made.extend(p.target.iter().chain(p.held.iter().flatten()).copied());
        }
        match p.key.kind {
            Kind::Pick => held_now.iter().flatten().count() > p.held.iter().flatten().count(),
            Kind::Strike => {
                let flakes: Vec<EntityId> = new_on_ground.iter().filter(|q| q.edges > 0).map(|q| q.id).collect();
                self.made.extend(flakes.iter().copied());
                !flakes.is_empty()
            }
            Kind::Cut => {
                let deeper = p.target.and_then(|t| obs.pieces_here.iter().find(|q| q.id == t)).map(|q| q.groove_um);
                self.made.extend(new_on_ground.iter().map(|q| q.id));
                !new_on_ground.is_empty() || deeper.is_some_and(|g| g > p.target_groove)
            }
            Kind::Break => held_now.iter().flatten().count() > p.held.iter().flatten().count(),
            Kind::Place => obs.placed_here.iter().any(|(q, _, _)| !p.placed.contains(&q.id)),
        }
    }

    /// What the agent knows, for the dossier: every key tried, most tried
    /// first.
    pub fn summary(&self) -> Vec<KnowHow> {
        let mut v: Vec<KnowHow> = self
            .stats
            .iter()
            .map(|(k, s)| KnowHow { key: *k, trials: s.trials, successes: s.successes, progress: s.progress() })
            .collect();
        v.sort_by_key(|k| (std::cmp::Reverse(k.trials), k.key));
        v
    }
}
