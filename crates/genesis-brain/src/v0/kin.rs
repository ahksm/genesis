//! Life cycle drives of brain v0 (version 13): the mating urge and the
//! choice of a partner, kin learned from care and from growing up
//! together, the care of the young, and a child's attachment to the one
//! who nursed and carried it. The drives and the ways of learning are
//! innate; who is kin the core never tells: it is learned here.

use super::{
    CORE_CHILLED, CORE_HOT, ENERGY_NAP, FEEL_COLD, FEEL_HOT, HUNGER_GOAL, HUNGER_NIBBLE, Mind, NIGHT, NIGHT_HUNGER,
    ROOST_RANGE, THIRST_DESPERATE, THIRST_GOAL, THIRST_SIP, THIRST_URGENT, View, chebyshev, reach, unwell,
};
use crate::{CareKind, CareNow, KinCue, KinMemory, PartnerPreference};
use genesis_core::rng::{Stream, chance};
use genesis_core::{Action, AgentObs, Dir, EntityId, LifeStage, Observation, Sex, TICKS_PER_DAY, TICKS_PER_YEAR, Tick};
use serde::{Deserialize, Serialize};

// Mating (innate drive; whom to prefer is learned).

/// Each tick of calm (needs met, well, comfortable, not pregnant) adds
/// one to an adult's mating urge, up to [`URGE_MAX`]; from [`URGE_SEEK`]
/// it looks for a partner. A mating empties it.
pub(super) const URGE_SEEK: u16 = 480;
const URGE_MAX: u16 = 1440;
/// Choosing `Mate` toward one partner goes on this long; unanswered, that
/// partner is not courted again for [`COURT_PAUSE`].
const COURT_TICKS: Tick = 20;
const COURT_PAUSE: Tick = 6 * 60;
/// Appeal of a partner: a stranger is worth [`APPEAL_BASE`]; each day
/// (24 hours) spent near each other as adults adds one (up to
/// [`FAMILIAR_MAX`]); matings add up to [`MATED_MAX`] by their share of
/// all its matings: the one it mated with most is preferred, and a pair
/// holds. One seen looking ill lately is worth [`ILL_PENALTY`] less.
/// Courted from [`APPEAL_MIN`].
/// The last one it mated with is its pair: while that one has been seen
/// within [`PAIR_AWAY`] and they mated within [`PAIR_LAPSE`], it chooses
/// no one else.
const PAIR_AWAY: Tick = 3 * TICKS_PER_DAY;
const PAIR_LAPSE: Tick = 30 * TICKS_PER_DAY;
const APPEAL_BASE: i32 = 100;
const APPEAL_MIN: i32 = 50;
const FAMILIAR_MAX: i32 = 100;
const MATED_MAX: i32 = 400;
const ILL_PENALTY: i32 = 150;
const ILL_MEMORY: Tick = 3 * TICKS_PER_DAY;
/// One in sight this much more appealing than the best one beside is
/// walked to.
const APPEAL_WALK: i32 = 50;
/// Grown up together (Westermarck-like): one first seen as an infant with
/// the agent's own carer (a younger sibling, most likely) and one it was
/// close to while small are much less appealing, until no one else of
/// the other sex has been met for [`FADE_AFTER`].
const SIBLING_PENALTY: i32 = 600;
const REARED_PENALTY: i32 = 300;
const FADE_AFTER: Tick = TICKS_PER_YEAR;
/// While its body is smaller than [`REARED_SIZE`] ‰ of an adult's (about
/// 6 years), each awake tick on one cell with another young one counts
/// 4, beside it 1. Reared together: at least [`REARED_MIN`] and
/// [`REARED_SHARE`] ‰ of the count of the closest one.
const REARED_SIZE: u16 = 520;
const REARED_MIN: u32 = 30 * 24 * 60;
const REARED_SHARE: u32 = 250;
/// An hour of care (nursing or carrying, ticks) makes a carer, or one's
/// young.
const CARE_MIN: u32 = 60;
/// An infant first seen with a partner it mated with this long before (a
/// pregnancy ago, in months of 30 days) is taken for its own young.
const MATE_YOUNG_MONTHS: (u32, u32) = (8, 10);
/// The same for an infant in the partner's arms: it may be first seen
/// some months after its birth.
const MATE_YOUNG_IN_ARMS: (u32, u32) = (8, 16);
const MONTH: Tick = 30 * TICKS_PER_DAY;
/// Others remembered.
const BOND_LIMIT: usize = 64;

// Care (innate drive).

/// A lactating mother nurses her young child beside her or in her arms
/// when it cries, and for [`NURSE_TICKS`] every [`NURSE_EVERY`].
const NURSE_EVERY: Tick = 180;
const NURSE_TICKS: Tick = 5;
/// After a bout she nurses again (even a crying child) only after this
/// pause: a starving mother has little milk, and she must eat and drink.
const NURSE_PAUSE: Tick = 30;
/// The pause when hunger or thirst presses her: her milk is failing
/// anyway, and she must find food and water first.
const NURSE_PAUSE_PRESSED: Tick = 120;
/// A young one is carried until this age (counted from its birth), and
/// put down to eat and drink from [`SOLID_AGE`] (it can then eat and drink
/// beside its mother). From this age it walks beside her: it is put down,
/// and carried again only while a need presses her and her arms are free.
const CARRY_UNTIL: Tick = 2 * TICKS_PER_YEAR;
const SOLID_AGE: Tick = TICKS_PER_YEAR / 2;
/// Young ones up to this age are waited for: a step that would leave one
/// farther than [`STAY_NEAR`] cells is not taken (unless a need presses).
/// One too young to walk that lies on the ground (her arms are full) is
/// kept within one cell.
const STAY_NEAR_AGE: Tick = 8 * TICKS_PER_YEAR;
const STAY_NEAR: i32 = 3;
/// One that carries a child for its mother and has lost her, when a need
/// presses: it takes the child back to where it last saw her only from
/// this near; from farther it puts the child down where it is.
const HAND_BACK_RANGE: i32 = 8;
/// A newborn first seen on her own cell within this time of her delivery
/// is hers too (a twin).
const TWIN_SEEN: Tick = TICKS_PER_DAY;
/// One too young to walk is gone back to this long after it was last
/// seen, from any distance.
const BABY_LOOK_FOR: Tick = 2 * TICKS_PER_DAY;
/// Body size (‰ of an adult's, about 10 years) from which kin pick up a
/// young child left on the ground.
const HELP_SIZE: u16 = 680;
/// Eating when not hungry itself (food is plenty), now and then a bite
/// (this chance, ‰) goes to its own child beside it, aged [`SOLID_AGE`]
/// up to [`FEED_UNTIL`]; to one under 3 only when it cries.
const FEED_UNTIL: Tick = 12 * TICKS_PER_YEAR;
/// A starving carer (hunger from [`NIGHT_HUNGER`]) eats first: a crying
/// child gets only every this many bites (a small child needs about a
/// third of an adult's food), not every other one.
const FEED_EVERY_PRESSED: Tick = 4;
const SHARE_PERMILLE: u32 = 125;
/// The youngest is put down for a meal only where it will last: this
/// many bites underfoot, or a long drink.
const MEAL_UNITS: u16 = 4;
/// A crying infant that is not kin: chance per tick to step toward it, ‰.
const CRY_ANSWER_WEAK: u32 = 200;

// Childhood (innate drive; whom to follow is learned).

/// A child walks from this body size (‰ of an adult's, about one year)
/// and keeps near the one it is attached to while smaller than
/// [`CHILD_SIZE`] (about 8 years): within one cell as an infant, within
/// [`CHILD_RANGE`] after.
const WALK_SIZE: u16 = 300;
pub(super) const CHILD_SIZE: u16 = 600;
const CHILD_RANGE: i32 = 2;
/// A small child naps below this energy and sleeps until this one.
pub(super) const ENERGY_NAP_CHILD: u32 = 500_000;
pub(super) const ENERGY_RESTED_CHILD: u32 = 850_000;
/// One not in sight is looked for where it was last seen, this recently.
const LOOK_FOR: Tick = 12 * 60;

/// Learned cues of kinship (bits). [`CUE_BORN`]: born to it (a newborn
/// first seen in its arms, or on its cell at the delivery).
const CUE_CARER_INFANT: u8 = 1;
const CUE_MATE_INFANT: u8 = 2;
const CUE_BORN: u8 = 4;

/// What an agent learned about another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Bond {
    /// When it was first and last seen, and where.
    pub first: Tick,
    pub seen: Tick,
    pub x: i32,
    pub y: i32,
    pub sex: Option<Sex>,
    pub stage: Option<LifeStage>,
    /// Ticks the other nursed it, carried it.
    pub nursed_me: u32,
    pub carried_me: u32,
    /// Ticks it nursed the other, carried it; and when it last nursed it.
    pub nursed: u32,
    pub carried: u32,
    pub nursed_at: Tick,
    /// Closeness while it was small ([`REARED_SIZE`]).
    pub reared: u32,
    /// Ticks within two cells while both were adults.
    pub adult: u32,
    /// Matings with the other, the last one, and the months it mated in
    /// (bit `i`: month `months_at - i`).
    pub mated: u32,
    pub last_mated: Tick,
    pub mated_months: u32,
    pub months_at: u32,
    /// Last seen looking ill.
    pub ill: Option<Tick>,
    /// Kin cues ([`CUE_CARER_INFANT`], [`CUE_MATE_INFANT`]) and with whom
    /// the other was first seen as an infant.
    pub cue: u8,
    pub with: Option<EntityId>,
    /// Its birth, as far as the agent knows (first seen as a newborn).
    pub birth: Option<Tick>,
    /// Last courted without an answer.
    pub courted: Option<Tick>,
    /// Last seen in someone's arms.
    pub held: bool,
}

impl Bond {
    fn new(t: Tick) -> Self {
        Self {
            first: t,
            seen: t,
            x: 0,
            y: 0,
            sex: None,
            stage: None,
            nursed_me: 0,
            carried_me: 0,
            nursed: 0,
            carried: 0,
            nursed_at: 0,
            reared: 0,
            adult: 0,
            mated: 0,
            last_mated: 0,
            mated_months: 0,
            months_at: 0,
            ill: None,
            cue: 0,
            with: None,
            birth: None,
            courted: None,
            held: false,
        }
    }

    fn note_mating(&mut self, t: Tick) {
        self.last_mated = t;
        let m = (t / MONTH) as u32;
        let shift = m.saturating_sub(self.months_at);
        self.mated_months = if shift >= 32 { 0 } else { self.mated_months << shift } | 1;
        self.months_at = m;
    }

    /// It mated with the other between `from` and `to` months ago.
    fn mated_months_ago(&self, t: Tick, from: u32, to: u32) -> bool {
        let now = (t / MONTH) as u32;
        (from..=to).any(|ago| {
            let m = now.saturating_sub(ago);
            m <= self.months_at && self.months_at - m < 32 && self.mated_months >> (self.months_at - m) & 1 == 1
        })
    }

    /// Nursed or carried it (a parent, most likely).
    fn raised_me(&self) -> bool {
        self.nursed_me + self.carried_me >= CARE_MIN
    }

    /// Its own young: born to it, nursed or carried, or first seen as an
    /// infant with a partner.
    fn my_young(&self) -> bool {
        self.in_my_care() || self.cue & CUE_MATE_INFANT != 0
    }

    /// A young one born to it (or one it nursed long). One it only
    /// carried for its mother is not: that one stays hers.
    fn in_my_care(&self) -> bool {
        self.nursed >= CARE_MIN || self.cue & CUE_BORN != 0
    }

    fn sibling(&self) -> bool {
        self.cue & CUE_CARER_INFANT != 0
    }

    /// Young enough to be carried: by its birth, or (an orphan taken in)
    /// an infant by its look.
    fn carry_age(&self, t: Tick) -> bool {
        self.age(t).map_or(self.stage == Some(LifeStage::Infant), |a| a < CARRY_UNTIL)
    }

    /// Age now, if its birth is known.
    fn age(&self, t: Tick) -> Option<Tick> {
        self.birth.map(|b| t.saturating_sub(b))
    }

    /// A partner never chosen: one who raised it, or its own young.
    fn barred(&self) -> bool {
        self.raised_me() || self.my_young() || self.carried >= CARE_MIN
    }

    /// Weight for keeping it in memory.
    fn weight(&self) -> u64 {
        let kin = self.barred() || self.cue != 0;
        u64::from(kin) << 62
            | (u64::from(self.adult / 60) + u64::from(self.reared / 240) + u64::from(self.mated) * 60) << 32
            | self.seen
    }
}

fn adult(s: LifeStage) -> bool {
    matches!(s, LifeStage::Adult | LifeStage::Elder)
}

fn young(s: LifeStage) -> bool {
    matches!(s, LifeStage::Infant | LifeStage::Child)
}

/// Felt temperature and core within the comfortable range.
fn comfortable(obs: &Observation) -> bool {
    (FEEL_COLD..=FEEL_HOT).contains(&obs.felt_temp) && obs.core_temp >= CORE_CHILLED && obs.core_temp <= CORE_HOT
}

fn at(obs: &Observation, o: &AgentObs) -> (i32, i32) {
    (obs.x + i32::from(o.dx), obs.y + i32::from(o.dy))
}

/// The pause between bouts of nursing: longer while a need presses her.
fn nurse_pause(obs: &Observation) -> Tick {
    if obs.hunger >= NIGHT_HUNGER || obs.thirst >= THIRST_URGENT { NURSE_PAUSE_PRESSED } else { NURSE_PAUSE }
}

/// `who` holds a child other than `but`: one in arms on its cell.
fn arms_full(obs: &Observation, who: &AgentObs, but: EntityId) -> bool {
    obs.others.iter().any(|o| o.carried && o.id != but && o.dx == who.dx && o.dy == who.dy)
}

impl Mind {
    fn bond(&mut self, id: EntityId, t: Tick) -> &mut Bond {
        self.bonds.entry(id).or_insert_with(|| Bond::new(t))
    }

    /// The one who nursed and carried it most (nursing counts four times).
    pub(super) fn carer(&self) -> Option<EntityId> {
        self.carer_id
    }

    fn find_carer(&self) -> Option<EntityId> {
        self.bonds
            .iter()
            .filter(|(_, b)| b.raised_me())
            .max_by_key(|(id, b)| (u64::from(b.nursed_me) * 4 + u64::from(b.carried_me), core::cmp::Reverse(**id)))
            .map(|(id, _)| *id)
    }

    /// Its pair: the last one it mated with, lately, and seen lately.
    fn pair(&self, t: Tick) -> Option<EntityId> {
        self.bonds
            .iter()
            .filter(|(_, b)| b.mated > 0)
            .max_by_key(|(id, b)| (b.last_mated, core::cmp::Reverse(**id)))
            .filter(|(_, b)| t < b.last_mated + PAIR_LAPSE && t < b.seen + PAIR_AWAY)
            .map(|(id, _)| *id)
    }

    /// Matings with all the others it remembers.
    fn all_mated(&self) -> u32 {
        self.bonds.values().map(|b| b.mated).sum()
    }

    fn max_reared(&self) -> u32 {
        self.reared_max
    }

    fn reared_with(b: &Bond, max_reared: u32) -> bool {
        b.reared >= REARED_MIN && u64::from(b.reared) * 1000 >= u64::from(REARED_SHARE) * u64::from(max_reared)
    }

    /// Learned kin of any kind.
    fn is_kin(&self, id: EntityId, max_reared: u32) -> bool {
        self.bonds.get(&id).is_some_and(|b| b.barred() || b.sibling() || Self::reared_with(b, max_reared))
    }

    /// How much it wants `b` as a partner now; `None`: never.
    fn partner_appeal(&self, b: &Bond, t: Tick, faded: bool, max_reared: u32, all_mated: u32) -> Option<i32> {
        if b.barred() {
            return None;
        }
        let familiar = (b.adult / (24 * 60)).min(FAMILIAR_MAX as u32) as i32;
        let mated = (u64::from(b.mated) * MATED_MAX as u64 / u64::from(all_mated.max(1))) as i32;
        let mut a = APPEAL_BASE + familiar + mated;
        if b.ill.is_some_and(|i| t < i + ILL_MEMORY) {
            a -= ILL_PENALTY;
        }
        if !faded {
            if b.sibling() {
                a -= SIBLING_PENALTY;
            } else if Self::reared_with(b, max_reared) {
                a -= REARED_PENALTY;
            }
        }
        Some(a)
    }

    /// No one else of the other sex has been met for long: growing up
    /// together no longer counts against a partner.
    fn faded(&self, t: Tick) -> bool {
        t.saturating_sub(self.eligible_seen) > FADE_AFTER
    }

    /// What the agent learns about others in a tick: care given and
    /// received, matings, closeness, newborns and with whom they are
    /// first seen; and the mating urge.
    pub(super) fn social(&mut self, obs: &Observation) {
        let t = obs.tick;
        self.temperament = obs.temperament;
        self.me = Some((obs.sex, obs.life_stage));
        self.care = None;
        let me_adult = adult(obs.life_stage);
        let small = obs.size < REARED_SIZE;
        // Her delivery, if it was lately: a newborn on her cell is a twin.
        let mut delivered = None;
        if let Some(c) = obs.carrying {
            let b = self.bond(c, t);
            // A child first held at once: a newborn in its mother's arms.
            if b.first == t && b.carried == 0 {
                b.birth = Some(t);
                b.cue |= CUE_BORN;
            }
            b.carried += 1;
            b.held = true;
            let cares = b.in_my_care();
            delivered = b.birth.filter(|at| b.cue & CUE_BORN != 0 && t < at + TWIN_SEEN);
            self.cares |= cares;
        }
        if let Some(c) = obs.carried_by {
            self.bond(c, t).carried_me += 1;
        }
        if let Some(n) = obs.nursed_by {
            self.bond(n, t).nursed_me += 1;
        }
        if obs.mated {
            if let Some((p, _)) = self.courting.take() {
                let b = self.bond(p, t);
                b.mated += 1;
                b.note_mating(t);
            }
            self.urge = 0;
        }
        if obs.carried_by.is_some() || obs.nursed_by.is_some() {
            self.carer_id = self.find_carer();
        }
        let carer = self.carer_id;
        let mut reared_max = self.reared_max;
        let mut twins = false;
        for o in &obs.others {
            let d = reach(o.dx, o.dy);
            let unknown = o.life_stage == LifeStage::Infant && !self.bonds.contains_key(&o.id);
            let twin = delivered.filter(|_| unknown && !o.carried && d == 0);
            let new_infant = unknown && !obs.asleep && twin.is_none();
            let (cue, with) = if new_infant { self.newborn_cue(obs, o, carer) } else { (0, None) };
            let (x, y) = at(obs, o);
            let b = self.bond(o.id, t);
            b.seen = t;
            (b.x, b.y) = (x, y);
            b.sex = Some(o.sex);
            b.stage = Some(o.life_stage);
            b.held = o.carried;
            if o.visibly_ill {
                b.ill = Some(t);
            }
            if cue != 0 {
                b.cue |= cue;
                b.with = with;
                b.birth = Some(t);
            }
            if let Some(at) = twin {
                b.cue |= CUE_BORN;
                b.birth = Some(at);
                twins = true;
            }
            if obs.asleep {
                continue;
            }
            if small && d <= 1 && young(o.life_stage) {
                b.reared += if d == 0 { 4 } else { 1 };
                reared_max = reared_max.max(b.reared);
            }
            if me_adult && adult(o.life_stage) && d <= 2 {
                b.adult += 1;
            }
        }
        self.reared_max = reared_max;
        self.cares |= twins;
        if me_adult && !obs.asleep {
            let max_reared = self.max_reared();
            let eligible = obs
                .others
                .iter()
                .any(|o| o.sex != obs.sex && adult(o.life_stage) && !o.visibly_ill && !self.is_kin(o.id, max_reared));
            if eligible {
                self.eligible_seen = t;
            }
        }
        let calm = me_adult
            && !obs.asleep
            && !obs.pregnant
            && obs.hunger < HUNGER_GOAL
            && obs.thirst < THIRST_GOAL
            && obs.energy >= ENERGY_NAP
            && !unwell(obs)
            && comfortable(obs);
        if calm {
            self.urge = (self.urge + 1).min(URGE_MAX);
        }
        if self.bonds.len() > BOND_LIMIT {
            while self.bonds.len() > BOND_LIMIT {
                let least = self.bonds.iter().min_by_key(|(id, b)| (b.weight(), **id)).map(|(id, _)| *id);
                if let Some(id) = least {
                    self.bonds.remove(&id);
                }
            }
            self.carer_id = self.find_carer();
            self.reared_max = self.bonds.values().map(|b| b.reared).max().unwrap_or(0);
            self.cares = self.bonds.values().any(Bond::in_my_care);
        }
    }

    /// A newborn first seen: with its own carer (a younger sibling), or
    /// with a partner of the last years (its own young). In arms it is
    /// with the one on its cell; lying on the ground, with one beside it.
    fn newborn_cue(&self, obs: &Observation, o: &AgentObs, carer: Option<EntityId>) -> (u8, Option<EntityId>) {
        let t = obs.tick;
        let (mut cue, mut with) = (0, None);
        let near = if o.carried { 0 } else { 1 };
        let holders = obs.others.iter().filter(|c| {
            chebyshev(i32::from(c.dx), i32::from(c.dy), i32::from(o.dx), i32::from(o.dy)) <= near
                && c.id != o.id
                && !c.carried
                && c.life_stage != LifeStage::Infant
        });
        for c in holders {
            if Some(c.id) == carer {
                cue |= CUE_CARER_INFANT;
                with = Some(c.id);
            }
            let (from, to) = if o.carried { MATE_YOUNG_IN_ARMS } else { MATE_YOUNG_MONTHS };
            if self.bonds.get(&c.id).is_some_and(|b| b.mated_months_ago(t, from, to)) {
                cue |= CUE_MATE_INFANT;
                with = with.or(Some(c.id));
            }
        }
        (cue, with)
    }

    /// A step toward a place in sight, with no walk to remember: straight
    /// on, or a little to the side, on dry ground (or wading if `wade`).
    pub(super) fn step_near(&mut self, view: &View<'_>, dx: i32, dy: i32, wade: bool) -> Action {
        let Some(direct) = Dir::towards(dx, dy) else { return Action::Rest };
        let open = |d: Dir| view.dry(d) || (wade && view.passable(d));
        match [0, 1, -1].into_iter().map(|t| direct.turn(t)).find(|d| open(*d)) {
            Some(d) => {
                self.heading = Some(d);
                Action::Move(d)
            }
            None => Action::Rest,
        }
    }

    /// Courting: an adult with a strong urge chooses `Mate` toward the
    /// partner it prefers beside it, or walks to a much preferred one in
    /// sight.
    pub(super) fn court(&mut self, obs: &Observation, view: &View<'_>) -> Option<Action> {
        let t = obs.tick;
        if self.urge < URGE_SEEK || !adult(obs.life_stage) || obs.pregnant {
            self.courting = None;
            return None;
        }
        let faded = self.faded(t);
        let max_reared = self.max_reared();
        let all_mated = self.all_mated();
        // A pair holds: while its partner is about, no one else is chosen.
        let pair = self.pair(t);
        let candidates: Vec<(i32, &AgentObs)> = obs
            .others
            .iter()
            .filter(|o| o.sex != obs.sex && adult(o.life_stage) && !o.asleep && !o.carried && !o.visibly_ill)
            .filter_map(|o| {
                let b = self.bonds.get(&o.id)?;
                if b.courted.is_some_and(|c| t < c + COURT_PAUSE) && self.courting.is_none_or(|(p, _)| p != o.id) {
                    return None;
                }
                self.partner_appeal(b, t, faded, max_reared, all_mated).filter(|a| *a >= APPEAL_MIN).map(|a| (a, o))
            })
            .filter(|(_, o)| pair.is_none_or(|p| p == o.id))
            .collect();
        if let Some((p, since)) = self.courting {
            let beside = candidates.iter().any(|(_, o)| o.id == p && reach(o.dx, o.dy) <= 1);
            if beside && t < since + COURT_TICKS {
                return Some(Action::Mate(p));
            }
            if t >= since + COURT_TICKS
                && let Some(b) = self.bonds.get_mut(&p)
            {
                b.courted = Some(t);
            }
            self.courting = None;
            if beside {
                return None;
            }
        }
        let best = |near: bool| {
            candidates
                .iter()
                .filter(|(_, o)| !near || reach(o.dx, o.dy) <= 1)
                .filter(|(_, o)| self.bonds.get(&o.id).is_none_or(|b| b.courted.is_none_or(|c| t >= c + COURT_PAUSE)))
                .max_by_key(|(a, o)| (*a, core::cmp::Reverse(o.id)))
                .map(|(a, o)| (*a, **o))
        };
        match (best(true), best(false)) {
            (Some((a, o)), Some((b, _))) if b < a + APPEAL_WALK => {
                self.courting = Some((o.id, t));
                Some(Action::Mate(o.id))
            }
            (_, Some((_, o))) if reach(o.dx, o.dy) > 1 => {
                Some(self.step_near(view, i32::from(o.dx), i32::from(o.dy), false))
            }
            _ => None,
        }
    }

    /// Care that comes before anything else, even sleep: nursing a young
    /// child beside it or in its arms when it cries or is due, and a bite
    /// for a crying child it holds.
    pub(super) fn tend(&mut self, obs: &Observation, view: &View<'_>) -> Option<Action> {
        let t = obs.tick;
        let crying = |id: EntityId| obs.others.iter().any(|o| o.id == id && o.distress);
        if obs.lactating {
            let beside = obs
                .others
                .iter()
                .filter(|o| o.life_stage == LifeStage::Infant && reach(o.dx, o.dy) <= 1)
                .map(|o| o.id)
                .filter(|id| self.bonds.get(id).is_some_and(Bond::in_my_care));
            let mut kids: Vec<EntityId> = obs.carrying.into_iter().chain(beside).collect();
            kids.dedup();
            let rested = self.nurse_bout.is_none_or(|(_, until)| t >= until + nurse_pause(obs));
            for c in kids {
                let bout = self.nurse_bout.is_some_and(|(k, until)| k == c && t < until);
                let due = !obs.asleep && self.bonds.get(&c).is_none_or(|b| t >= b.nursed_at + NURSE_EVERY);
                if bout || (rested && (crying(c) || due)) {
                    if !bout {
                        self.nurse_bout = Some((c, t + NURSE_TICKS));
                    }
                    let b = self.bond(c, t);
                    b.nursed += 1;
                    b.nursed_at = t;
                    let cares = b.in_my_care();
                    self.cares |= cares;
                    self.care = Some(CareNow { kind: CareKind::Nursing, agent: c });
                    return Some(Action::Nurse(c));
                }
            }
        }
        if obs.asleep {
            return None;
        }
        if let Some(c) = obs.carrying
            && crying(c)
            && self.can_feed(obs, view, c)
        {
            self.care = Some(CareNow { kind: CareKind::Feeding, agent: c });
            return Some(Action::Feed(c));
        }
        None
    }

    /// A bite for a crying child: food underfoot, a child old enough for
    /// it (as far as it knows), and not before its own meal when it is
    /// hungry itself: every other tick then, and only every
    /// [`FEED_EVERY_PRESSED`] while its hunger presses.
    fn can_feed(&self, obs: &Observation, view: &View<'_>, child: EntityId) -> bool {
        let food = view.at(0, 0).is_some_and(|c| c.food > 0 && !self.avoids(c.species));
        let old_enough = self.bonds.get(&child).is_none_or(|b| b.age(obs.tick).is_none_or(|a| a >= SOLID_AGE));
        let every = match obs.hunger {
            h if h >= NIGHT_HUNGER => FEED_EVERY_PRESSED,
            h if h >= HUNGER_GOAL => 2,
            _ => 1,
        };
        food && old_enough && obs.tick.is_multiple_of(every)
    }

    /// Care that overrides what the agent was about to do. A young one of
    /// its own under the walking age is carried: picked up before it walks
    /// off or lies down, put down to eat and drink, gone back to when left
    /// behind; with its arms full, it keeps beside another such one lying
    /// on the ground. From the walking age the child is put down to walk
    /// beside it, waited for and gone back to; while a need presses, it is
    /// carried along if the arms are free. One that carries a child it
    /// cannot nurse keeps beside the child's mother. Kin pick up a young
    /// child left on the ground. At meals a bite now and then goes to a
    /// child of its own.
    pub(super) fn keep_young(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        rng: &mut Stream,
        action: Action,
    ) -> Action {
        // A need that presses comes before the young until it is met: a
        // trip to water or food is not broken off half-way.
        if obs.thirst >= THIRST_URGENT || obs.hunger >= NIGHT_HUNGER {
            self.pressed = true;
        } else if obs.thirst < THIRST_GOAL && obs.hunger < HUNGER_GOAL {
            self.pressed = false;
        }
        if self.care.is_some() || obs.carried_by.is_some() {
            return action;
        }
        let t = obs.tick;
        let pressed = self.pressed;
        let free = matches!(action, Action::Move(_) | Action::Rest | Action::Idle | Action::Sleep);
        // Its own under the walking age, the youngest first.
        let mut babies: Vec<(EntityId, Bond)> = Vec::new();
        if self.cares {
            babies.extend(
                self.bonds
                    .iter()
                    .filter(|(_, b)| b.in_my_care() && b.carry_age(t) && t < b.seen + BABY_LOOK_FOR)
                    .map(|(id, b)| (*id, *b)),
            );
            babies.sort_by_key(|(id, b)| (core::cmp::Reverse(b.birth), *id));
        }
        if let Some(c) = obs.carrying {
            let b = self.bonds.get(&c).copied();
            // The mother of a child it only helps with: it cannot nurse it.
            if let Some(m) = b.and_then(|b| b.with).filter(|_| !obs.lactating) {
                return self.help_carry(obs, view, rng, action, c, m);
            }
            if b.is_none_or(|b| b.carry_age(t)) {
                let long = match action {
                    Action::Eat => view.at(0, 0).is_some_and(|c| c.food >= MEAL_UNITS),
                    Action::Drink => obs.thirst >= THIRST_GOAL,
                    _ => false,
                };
                if long && b.is_some_and(|b| b.age(t).is_some_and(|a| a >= SOLID_AGE)) {
                    self.care = Some(CareNow { kind: CareKind::PuttingDown, agent: c });
                    return Action::PutDown;
                }
            } else if !pressed {
                // Of walking age: down it goes, to walk beside her.
                self.care = Some(CareNow { kind: CareKind::PuttingDown, agent: c });
                return Action::PutDown;
            }
            self.care = Some(CareNow { kind: CareKind::Carrying, agent: c });
        } else if let Some((c, b)) = babies.first().copied() {
            match obs.others.iter().find(|o| o.id == c) {
                Some(o) if o.carried => {}
                Some(o) if reach(o.dx, o.dy) <= 1 => {
                    if matches!(action, Action::Move(_) | Action::Sleep) {
                        self.care = Some(CareNow { kind: CareKind::PickingUp, agent: c });
                        return Action::Carry(c);
                    }
                }
                Some(o) if !pressed => {
                    self.care = Some(CareNow { kind: CareKind::GoingTo, agent: c });
                    return self.step_near(view, i32::from(o.dx), i32::from(o.dy), false);
                }
                None if !pressed && !obs.asleep && (b.x, b.y) != (obs.x, obs.y) => {
                    self.care = Some(CareNow { kind: CareKind::GoingTo, agent: c });
                    let (x, y) = (b.x, b.y);
                    return self.step_towards(obs, view, (x, y), rng, false, super::Why::Spot);
                }
                _ => {}
            }
        }
        if obs.carrying.is_none() && matches!(action, Action::Move(_)) {
            // A need presses and the arms are free: a small child of its
            // own that walks beside it is carried along.
            let own = pressed.then(|| {
                obs.others.iter().find(|o| {
                    o.life_stage == LifeStage::Infant
                        && !o.carried
                        && reach(o.dx, o.dy) <= 1
                        && self.bonds.get(&o.id).is_some_and(Bond::in_my_care)
                })
            });
            if let Some(o) = own.flatten() {
                self.care = Some(CareNow { kind: CareKind::PickingUp, agent: o.id });
                return Action::Carry(o.id);
            }
        }
        // Kin help, by day, when well and no need presses: a young child
        // of its kin (under the child stage) near it while its mother, in
        // sight, has her arms full (a twin, or a toddler with a baby
        // sibling) is picked up (see `help_carry`).
        if obs.carrying.is_none()
            && obs.size >= HELP_SIZE
            && !pressed
            && !obs.asleep
            && obs.light >= NIGHT
            && !unwell(obs)
            && free
        {
            let left = obs
                .others
                .iter()
                .filter(|o| o.life_stage == LifeStage::Infant && !o.carried && reach(o.dx, o.dy) <= STAY_NEAR)
                .filter(|o| {
                    self.bonds.get(&o.id).is_some_and(|b| {
                        (b.my_young() || b.sibling())
                            && b.with
                                .and_then(|m| obs.others.iter().find(|x| x.id == m))
                                .is_some_and(|m| arms_full(obs, m, o.id))
                    })
                })
                .min_by_key(|o| (reach(o.dx, o.dy), o.id));
            if let Some(o) = left {
                if reach(o.dx, o.dy) <= 1 {
                    self.care = Some(CareNow { kind: CareKind::PickingUp, agent: o.id });
                    return Action::Carry(o.id);
                }
                self.care = Some(CareNow { kind: CareKind::GoingTo, agent: o.id });
                return self.step_near(view, i32::from(o.dx), i32::from(o.dy), false);
            }
        }
        // Another one too young to walk, on the ground (the arms are full)
        // or in the arms of one who helps: it keeps beside the one on the
        // ground and near the one held, and goes back to it.
        if !pressed && free {
            for (c, b) in babies.iter().filter(|(c, _)| obs.carrying != Some(*c)) {
                match obs.others.iter().find(|o| o.id == *c) {
                    Some(o) => {
                        let near = if o.carried { STAY_NEAR } else { 1 };
                        if reach(o.dx, o.dy) > near {
                            self.care = Some(CareNow { kind: CareKind::GoingTo, agent: *c });
                            return self.step_near(view, i32::from(o.dx), i32::from(o.dy), false);
                        }
                        if let Action::Move(d) = action {
                            let (dx, dy) = d.delta();
                            if chebyshev(dx, dy, i32::from(o.dx), i32::from(o.dy)) > near {
                                self.care = Some(CareNow { kind: CareKind::Waiting, agent: *c });
                                return Action::Rest;
                            }
                        }
                    }
                    None if !obs.asleep && (b.x, b.y) != (obs.x, obs.y) => {
                        self.care = Some(CareNow { kind: CareKind::GoingTo, agent: *c });
                        let (x, y) = (b.x, b.y);
                        return self.step_towards(obs, view, (x, y), rng, false, super::Why::Spot);
                    }
                    None => {}
                }
            }
        }
        // A young one of its own lost from sight by day: back to where it
        // was last seen, instead of an idle step.
        if self.cares
            && !pressed
            && !obs.asleep
            && obs.light >= NIGHT
            && matches!(action, Action::Move(_) | Action::Rest | Action::Idle)
        {
            let lost = self
                .bonds
                .iter()
                .filter(|(_, b)| b.in_my_care() && !b.held && b.age(t).is_some_and(|a| a < STAY_NEAR_AGE))
                .filter(|(_, b)| b.seen != t && t < b.seen + LOOK_FOR && (b.x, b.y) != (obs.x, obs.y))
                .filter(|(_, b)| chebyshev(b.x, b.y, obs.x, obs.y) <= ROOST_RANGE)
                .max_by_key(|(id, b)| (b.birth, core::cmp::Reverse(**id)))
                .map(|(id, b)| (*id, (b.x, b.y)));
            if let Some((c, spot)) = lost {
                self.care = Some(CareNow { kind: CareKind::GoingTo, agent: c });
                return self.step_towards(obs, view, spot, rng, false, super::Why::Spot);
            }
        }
        // A walking child is waited for unless a need presses right now.
        // On the way to water or food one of 3 or more (it no longer
        // follows by itself) is left with the others and come back for.
        let urgent = obs.thirst >= THIRST_URGENT || obs.hunger >= NIGHT_HUNGER;
        let errand = self.goal.is_some();
        if let Action::Move(d) = action
            && !urgent
        {
            let (dx, dy) = d.delta();
            let lagging = obs.others.iter().find(|o| {
                !o.carried
                    && (o.life_stage == LifeStage::Infant || !errand)
                    && chebyshev(dx, dy, i32::from(o.dx), i32::from(o.dy)) > STAY_NEAR.max(reach(o.dx, o.dy))
                    && self
                        .bonds
                        .get(&o.id)
                        .is_some_and(|b| b.in_my_care() && b.age(t).is_none_or(|a| a < STAY_NEAR_AGE))
            });
            if let Some(o) = lagging {
                self.care = Some(CareNow { kind: CareKind::Waiting, agent: o.id });
                return Action::Rest;
            }
        }
        if action == Action::Eat && obs.hunger < HUNGER_GOAL && chance(rng, SHARE_PERMILLE) {
            let child = obs
                .others
                .iter()
                .filter(|o| reach(o.dx, o.dy) <= 1 && (o.distress || o.life_stage != LifeStage::Infant))
                .filter(|o| {
                    self.bonds
                        .get(&o.id)
                        .is_some_and(|b| b.my_young() && b.age(t).is_some_and(|a| (SOLID_AGE..FEED_UNTIL).contains(&a)))
                })
                .min_by_key(|o| o.id);
            if let Some(o) = child {
                self.care = Some(CareNow { kind: CareKind::Feeding, agent: o.id });
                return Action::Feed(o.id);
            }
        }
        action
    }

    /// Carrying a child it cannot nurse for its mother `m` (kin help): it
    /// never takes the child away from her. Beside her it puts the child
    /// down as soon as her arms are free, and before any trip of its own
    /// (a need presses or it feels unwell); otherwise it keeps beside her
    /// and follows her. Having lost her, it goes back to where it last saw
    /// her, however long ago, and waits there: she comes back for the
    /// child.
    fn help_carry(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        rng: &mut Stream,
        action: Action,
        c: EntityId,
        m: EntityId,
    ) -> Action {
        let go = self.pressed || unwell(obs);
        let free = matches!(action, Action::Move(_) | Action::Rest | Action::Idle | Action::Sleep);
        let worn_out = action == Action::Sleep && obs.energy < ENERGY_NAP;
        let mut put_down = false;
        let mut done = action;
        if let Some(o) = obs.others.iter().find(|o| o.id == m) {
            let d = reach(o.dx, o.dy);
            if d <= 1 && (go || !arms_full(obs, o, c)) {
                put_down = true;
            } else if !worn_out && (d > STAY_NEAR || (d > 1 && free)) {
                done = self.step_near(view, i32::from(o.dx), i32::from(o.dy), false);
                // No way to her while it must go: the child stays in her sight.
                put_down = go && done == Action::Rest;
            } else if let Action::Move(dir) = action {
                let (dx, dy) = dir.delta();
                if chebyshev(dx, dy, i32::from(o.dx), i32::from(o.dy)) > 1 {
                    done = Action::Rest;
                }
            } else if action == Action::Sleep && !o.asleep && !worn_out {
                // It lies down when she does.
                done = Action::Rest;
            }
        } else {
            let spot = self.bonds.get(&m).map(|b| (b.x, b.y)).filter(|p| *p != (obs.x, obs.y));
            match spot {
                // Too far to go there first while a need presses.
                Some(p) if go && chebyshev(p.0, p.1, obs.x, obs.y) > HAND_BACK_RANGE => put_down = true,
                Some(p) if free && !worn_out => {
                    done = self.step_towards(obs, view, p, rng, false, super::Why::Spot);
                }
                Some(_) => {}
                None if go => put_down = true,
                None if matches!(action, Action::Move(_)) => done = Action::Rest,
                None => {}
            }
        }
        let kind = if put_down { CareKind::PuttingDown } else { CareKind::Carrying };
        self.care = Some(CareNow { kind, agent: c });
        if put_down { Action::PutDown } else { done }
    }

    /// A crying infant: kin (and any mother with milk) go to it, nurse it
    /// (when lactating) or give it a bite; others now and then step toward
    /// it.
    pub(super) fn answer_crying(&mut self, obs: &Observation, view: &View<'_>, rng: &mut Stream) -> Option<Action> {
        let max_reared = self.max_reared();
        let crier = obs
            .others
            .iter()
            .filter(|o| o.distress && obs.carrying != Some(o.id))
            .min_by_key(|o| (!self.is_kin(o.id, max_reared), reach(o.dx, o.dy), o.id))?;
        let d = reach(crier.dx, crier.dy);
        // A mother with milk answers any crying infant: an orphan nursed
        // for an hour becomes one of her own.
        let nurse = obs.lactating && crier.life_stage == LifeStage::Infant;
        if nurse || self.is_kin(crier.id, max_reared) {
            if d <= 1 {
                let t = obs.tick;
                let rested = self.nurse_bout.is_none_or(|(_, until)| t >= until + nurse_pause(obs));
                let bout = self.nurse_bout.is_some_and(|(k, until)| k == crier.id && t < until);
                if obs.lactating && (bout || rested) {
                    if !bout {
                        self.nurse_bout = Some((crier.id, t + NURSE_TICKS));
                    }
                    let b = self.bond(crier.id, t);
                    b.nursed += 1;
                    b.nursed_at = t;
                    let cares = b.in_my_care();
                    self.cares |= cares;
                    self.care = Some(CareNow { kind: CareKind::Nursing, agent: crier.id });
                    return Some(Action::Nurse(crier.id));
                }
                if self.can_feed(obs, view, crier.id) {
                    self.care = Some(CareNow { kind: CareKind::Feeding, agent: crier.id });
                    return Some(Action::Feed(crier.id));
                }
                self.care = Some(CareNow { kind: CareKind::GoingTo, agent: crier.id });
                return Some(Action::Rest);
            }
            self.care = Some(CareNow { kind: CareKind::GoingTo, agent: crier.id });
            return Some(self.step_near(view, i32::from(crier.dx), i32::from(crier.dy), false));
        }
        if d > 2 && chance(rng, CRY_ANSWER_WEAK) {
            return Some(self.step_near(view, i32::from(crier.dx), i32::from(crier.dy), false));
        }
        None
    }

    /// A young child: in arms it eats and drinks what is within reach and
    /// otherwise rests; before it walks it stays put; a toddler follows
    /// the one it is attached to, unless thirst (from [`THIRST_GOAL`]) or
    /// hunger (from [`NIGHT_HUNGER`]) sends it to water or food. `None`:
    /// the rest of the brain decides.
    pub(super) fn young(&mut self, obs: &Observation, view: &View<'_>) -> Option<Action> {
        let held = obs.carried_by.is_some();
        if obs.life_stage != LifeStage::Infant && !held {
            return None;
        }
        if obs.asleep {
            return None;
        }
        let night = obs.light < NIGHT;
        let bad_here = obs.thirst < THIRST_DESPERATE && self.bad_water_at((obs.x, obs.y), 0, obs.tick);
        if obs.thirst >= THIRST_SIP && view.water_near() && !bad_here {
            self.note_drink(obs);
            return Some(Action::Drink);
        }
        if obs.hunger >= HUNGER_NIBBLE
            && let Some(c) = view.at(0, 0).filter(|c| c.food > 0 && !self.avoids(c.species))
        {
            let shared = obs.others.iter().any(|o| o.dx == 0 && o.dy == 0);
            self.bite = Some(super::Bite { species: c.species, hunger: obs.hunger, shared });
            self.note_bite(c.species, obs.tick);
            return Some(Action::Eat);
        }
        let tired = obs.energy < ENERGY_RESTED_CHILD;
        if held || obs.size < WALK_SIZE {
            return Some(if night || tired { Action::Sleep } else { Action::Rest });
        }
        // Walking, it goes to water and food itself when the need presses.
        if obs.thirst >= THIRST_URGENT || obs.hunger >= NIGHT_HUNGER {
            return None;
        }
        let carer = self.carer()?;
        if let Some(o) = obs.others.iter().find(|o| o.id == carer) {
            self.care = Some(CareNow { kind: CareKind::Following, agent: carer });
            if reach(o.dx, o.dy) > 1 {
                return Some(self.step_near(view, i32::from(o.dx), i32::from(o.dy), false));
            }
            return Some(if o.asleep || night || obs.energy < ENERGY_NAP_CHILD { Action::Sleep } else { Action::Rest });
        }
        let b = *self.bonds.get(&carer)?;
        if obs.tick < b.seen + LOOK_FOR && (b.x, b.y) != (obs.x, obs.y) {
            self.care = Some(CareNow { kind: CareKind::Following, agent: carer });
            let (dx, dy) = (b.x - obs.x, b.y - obs.y);
            return Some(self.step_near(view, dx, dy, false));
        }
        None
    }

    /// A child (smaller than [`CHILD_SIZE`]) idle by day keeps within a
    /// couple of cells of the one it is attached to.
    pub(super) fn stay_near_carer(&mut self, obs: &Observation, view: &View<'_>) -> Option<Action> {
        if obs.size >= CHILD_SIZE {
            return None;
        }
        let carer = self.carer()?;
        let o = obs.others.iter().find(|o| o.id == carer)?;
        self.care = Some(CareNow { kind: CareKind::Following, agent: carer });
        if reach(o.dx, o.dy) > CHILD_RANGE {
            return Some(self.step_near(view, i32::from(o.dx), i32::from(o.dy), true));
        }
        Some(Action::Rest)
    }

    /// The carer in sight, for a child going to sleep.
    pub(super) fn carer_in_sight<'a>(&self, obs: &'a Observation) -> Option<&'a AgentObs> {
        if obs.size >= CHILD_SIZE {
            return None;
        }
        let carer = self.carer()?;
        obs.others.iter().find(|o| o.id == carer)
    }

    /// What it does for a child at this decision (for tests).
    #[cfg(test)]
    pub(super) fn memory_care(&self) -> Option<CareKind> {
        self.care.map(|c| c.kind)
    }

    /// Partners it prefers now, for the observer: adults of the other sex
    /// seen in the last 30 days, the most appealing first.
    pub(super) fn partner_summary(&self) -> Vec<PartnerPreference> {
        let Some((sex, stage)) = self.me else { return Vec::new() };
        if !adult(stage) {
            return Vec::new();
        }
        let t = self.now;
        let faded = self.faded(t);
        let max_reared = self.max_reared();
        let all_mated = self.all_mated();
        let mut list: Vec<PartnerPreference> = self
            .bonds
            .iter()
            .filter(|(_, b)| b.sex.is_some_and(|s| s != sex) && b.stage.is_some_and(adult))
            .filter(|(_, b)| t.saturating_sub(b.seen) < 30 * TICKS_PER_DAY)
            .filter_map(|(id, b)| {
                let appeal = self.partner_appeal(b, t, faded, max_reared, all_mated)?;
                (appeal >= APPEAL_MIN).then_some(PartnerPreference {
                    agent: *id,
                    appeal,
                    familiar_hours: b.adult / 60,
                    mated: b.mated,
                    looked_ill: b.ill.is_some_and(|i| t < i + ILL_MEMORY),
                    reared_together: b.sibling() || Self::reared_with(b, max_reared),
                })
            })
            .collect();
        list.sort_by_key(|p| (core::cmp::Reverse(p.appeal), p.agent));
        list.truncate(3);
        list
    }

    /// Others it learned to treat as kin, for the observer.
    pub(super) fn kin_summary(&self) -> Vec<KinMemory> {
        let max_reared = self.max_reared();
        self.bonds
            .iter()
            .filter_map(|(id, b)| {
                let mut cues = Vec::new();
                let mut add = |on: bool, c: KinCue| {
                    if on {
                        cues.push(c);
                    }
                };
                add(b.nursed_me > 0, KinCue::NursedMe);
                add(b.carried_me >= CARE_MIN, KinCue::CarriedMe);
                add(b.nursed > 0, KinCue::Nursed);
                add(b.carried >= CARE_MIN, KinCue::Carried);
                add(b.sibling(), KinCue::CarerInfant);
                add(b.cue & CUE_MATE_INFANT != 0, KinCue::MateInfant);
                add(Self::reared_with(b, max_reared), KinCue::RearedTogether);
                (!cues.is_empty()).then_some(KinMemory { agent: *id, cues, since: b.first, with: b.with })
            })
            .collect()
    }
}
