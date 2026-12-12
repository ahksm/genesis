//! Life cycle drives of brain v0 (version 15): the mating urge and the
//! choice of a partner, kin learned from care and from growing up
//! together, the care of the young, and a child's attachment to the one
//! who nursed and carried it. The drives and the ways of learning are
//! innate; who is kin the core never tells: it is learned here.

use super::{
    CORE_CHILLED, CORE_HOT, ENERGY_NAP, FEEL_COLD, FEEL_HOT, HUNGER_GOAL, HUNGER_NIBBLE, Mind, NIGHT, NIGHT_HUNGER,
    ROOST_RANGE, THIRST_DESPERATE, THIRST_GOAL, THIRST_SIP, THIRST_URGENT, View, Why, chebyshev, reach, unwell,
};
use crate::{CareKind, CareNow, Drive, KinCue, KinMemory, PartnerPreference, Rule};
use genesis_core::rng::{Stream, chance};
use genesis_core::signal::math::{cos_deg, sin_deg};
use genesis_core::{
    Action, AgentObs, Dir, EntityId, LifeStage, Observation, Sex, SoundKind, TICKS_PER_DAY, TICKS_PER_YEAR, Tick,
};
use serde::{Deserialize, Serialize};

// Mating (innate drive; whom to prefer is learned).

/// Each tick of calm (needs met, well, comfortable, not pregnant) adds
/// one to an adult's mating urge, up to [`URGE_MAX`]; from [`URGE_SEEK`]
/// it looks for a partner. A mating empties it.
pub(super) const URGE_SEEK: u16 = 480;
const URGE_MAX: u16 = 1440;
/// Courting needs a body whose hormones allow sexual interest
/// (`Observation::hormones.libido`, ‰): a body before puberty, a woman in
/// her luteal days or in lactational amenorrhoea, or after menopause, is
/// below it (see `docs/body-reproduction.md`, «The brain»).
pub(super) const LIBIDO_MIN: u16 = 300;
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
/// An hour of care (nursing or carrying, ticks) makes a carer; an orphan
/// nursed this long becomes one's young.
const CARE_MIN: u32 = 60;
/// A young one no other woman was seen nursing or holding (nor its mother
/// beside it) for this long while it was in sight has no mother.
const ORPHAN_AFTER: Tick = 3 * TICKS_PER_DAY;
/// The woman taken for a young one's mother is another one seen nursing
/// or holding it only when she herself was not seen doing so this long.
const MOTHER_LAPSE: Tick = TICKS_PER_DAY;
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
pub(super) const CARRY_UNTIL: Tick = 3 * TICKS_PER_YEAR;
/// A small child of its own on foot that looked ill at its last sighting,
/// this recently (minutes), keeps the carer's day short (see `Mind::lame`).
const ILL_WALKER_SEEN: Tick = 60;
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
/// One that carries a child for its mother and has not seen her this long
/// (or the child cries) puts a child that walks down by water or beside
/// others; with one that does not walk it stays where it lost her.
const HELP_LOST: Tick = 3 * 60;
/// In the dark a carer goes back only for a young one lost from sight
/// this recently (minutes), and only from [`HAND_BACK_RANGE`].
pub(super) const NIGHT_FETCH: Tick = 60;
/// A young one walks from about this age (by its birth, as far as known).
const WALK_AGE: Tick = TICKS_PER_YEAR;
/// A child under this age is waited for and looked for in a helper's arms
/// too, and looked for however long ago it was lost from sight (until its
/// last place is seen without it).
const TODDLER_AGE: Tick = 3 * TICKS_PER_YEAR;
/// A newborn first seen on her own cell within this time of her delivery
/// is hers too (a twin).
const TWIN_SEEN: Tick = TICKS_PER_DAY;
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
/// A cry heard from out of sight is walked toward as to a point this many
/// patches off along its bearing (the step is redone every tick as the
/// bearing is heard anew).
const CRY_AIM: i32 = 4;
/// A cry at least this loud (tenths of a dB) is near: a cry of 78 dB at
/// 1 m (`hearing::CRY_LEVEL`) falls to about 10 dB some 450 m (6 patches,
/// the radius within which a cry used to be perceived, `cry_radius`) off
/// with 150 m of forest in between (in the open: about 25 dB there).
const CRY_NEAR: i32 = 100;

// Childhood (innate drive; whom to follow is learned).

/// A child walks from this body size (‰ of an adult's, about one year)
/// and keeps near the one it is attached to while smaller than
/// [`CHILD_SIZE`] (about 8 years): within one cell as an infant, within
/// [`CHILD_RANGE`] after.
const WALK_SIZE: u16 = 300;
pub(crate) const CHILD_SIZE: u16 = 600;
pub(super) const CHILD_RANGE: i32 = 2;
/// A small child keeps beside the one it is attached to from this long
/// before the hour of nightfall (minutes).
pub(super) const CHILD_DUSK: Tick = 90;
/// A small child naps below this energy and sleeps until this one.
pub(super) const ENERGY_NAP_CHILD: u32 = 500_000;
pub(super) const ENERGY_RESTED_CHILD: u32 = 850_000;
/// One not in sight is looked for where it was last seen, this recently
/// (a child under [`TODDLER_AGE`] of its own: however long ago).
const LOOK_FOR: Tick = 12 * 60;
/// A small child looks for the one it is attached to where it last saw
/// that one this long: a night waited through in the dark (see
/// `wait_in_dark`) and the next day.
const LOOK_FOR_CARER: Tick = TICKS_PER_DAY;
/// A baby too young to walk: below this body size (‰ of an adult's, about
/// half a year) it does not eat (only milk), it cries for the breast.
const SOLID_SIZE: u16 = 250;

/// Learned cues of kinship (bits). [`CUE_BORN`]: born to it (a newborn
/// first seen in its arms, or on its cell at the delivery);
/// [`CUE_ADOPTED`]: an orphan it nursed for an hour.
const CUE_CARER_INFANT: u8 = 1;
const CUE_MATE_INFANT: u8 = 2;
const CUE_BORN: u8 = 4;
const CUE_ADOPTED: u8 = 8;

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
    /// Kin cues ([`CUE_CARER_INFANT`], [`CUE_MATE_INFANT`], ...).
    pub cue: u8,
    /// A young one's mother, as far as it knows: the woman seen nursing or
    /// holding it, and when she was last seen doing so or beside it (time
    /// out of sight not counted).
    pub with: Option<EntityId>,
    pub with_at: Tick,
    /// When some woman other than itself was last seen nursing or holding
    /// it, or its mother beside it (no one for [`ORPHAN_AFTER`] while it
    /// was in sight: an orphan; 0: its mother was seen to die).
    pub mothered: Tick,
    /// Its birth, as far as the agent knows (first seen as a newborn).
    pub birth: Option<Tick>,
    /// Last courted without an answer.
    pub courted: Option<Tick>,
    /// Last seen in someone's arms.
    pub held: bool,
    /// Its last place was seen without it (it is not there).
    pub gone: bool,
}

impl Bond {
    pub(crate) fn new(t: Tick) -> Self {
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
            with_at: t,
            mothered: t,
            birth: None,
            courted: None,
            held: false,
            gone: false,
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

    /// A young one born to it, or an orphan it nursed for an hour. One it
    /// only carried or nursed for its mother is not: that one stays hers.
    fn in_my_care(&self) -> bool {
        self.cue & (CUE_BORN | CUE_ADOPTED) != 0
    }

    /// Too young to walk, by its birth as far as known.
    fn too_young_to_walk(&self, t: Tick) -> bool {
        self.age(t).is_some_and(|a| a < WALK_AGE)
    }

    fn sibling(&self) -> bool {
        self.cue & CUE_CARER_INFANT != 0
    }

    /// Young enough to be carried: by its birth, or (an orphan taken in)
    /// an infant by its look.
    fn carry_age(&self, t: Tick) -> bool {
        self.age(t).map_or(self.stage == Some(LifeStage::Infant), |a| a < CARRY_UNTIL)
    }

    /// It looked ill (limping, feverish) at its last sighting.
    fn looks_ill(&self) -> bool {
        self.ill == Some(self.seen)
    }

    /// Age now, if its birth is known.
    fn age(&self, t: Tick) -> Option<Tick> {
        self.birth.map(|b| t.saturating_sub(b))
    }

    /// A partner never chosen: one who raised it, or its own young (and
    /// one it nursed or carried for its mother).
    fn barred(&self) -> bool {
        self.raised_me() || self.my_young() || self.carried >= CARE_MIN || self.nursed >= CARE_MIN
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

    /// How close it is to `id`, for mind v1's empathy (a pure accessor;
    /// v0 does not use it): whether it takes them for kin (one who raised
    /// it or whom it raised, its own young, a sibling or another kin cue:
    /// cues of rearing and co-residence, Lieberman, Tooby & Cosmides 2007),
    /// and the time spent near them (ticks within two cells as adults, and
    /// closeness while it was small).
    pub(crate) fn closeness(&self, id: EntityId) -> (bool, u64) {
        match self.bonds.get(&id) {
            Some(b) => (b.barred() || b.cue != 0, u64::from(b.adult) + u64::from(b.reared)),
            None => (false, 0),
        }
    }

    /// The most time it spent near any one other (see [`Mind::closeness`]).
    pub(crate) fn most_time_near(&self) -> u64 {
        self.bonds.values().map(|b| u64::from(b.adult) + u64::from(b.reared)).max().unwrap_or(0)
    }

    /// The one who nursed and carried it most (nursing counts four times).
    pub(crate) fn carer(&self) -> Option<EntityId> {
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
            let cue = if new_infant { self.newborn_cue(obs, o, carer) } else { 0 };
            let (x, y) = at(obs, o);
            let b = self.bond(o.id, t);
            // Time without its mother counts only while it is in sight.
            if b.seen + 1 < t {
                let gap = t - b.seen - 1;
                b.with_at = (b.with_at + gap).min(t);
                if b.mothered > 0 {
                    b.mothered = (b.mothered + gap).min(t);
                }
            }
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
        if !obs.asleep {
            self.learn_mothers(obs);
            self.notice_gone(obs);
        }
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
    /// (Whom it takes for the newborn's mother is learned in
    /// [`Mind::learn_mothers`].)
    fn newborn_cue(&self, obs: &Observation, o: &AgentObs, carer: Option<EntityId>) -> u8 {
        let t = obs.tick;
        let mut cue = 0;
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
            }
            let (from, to) = if o.carried { MATE_YOUNG_IN_ARMS } else { MATE_YOUNG_MONTHS };
            if self.bonds.get(&c.id).is_some_and(|b| b.mated_months_ago(t, from, to)) {
                cue |= CUE_MATE_INFANT;
            }
        }
        cue
    }

    /// Who mothers the young ones in sight (not its own): a grown woman
    /// holding one, or the only woman beside one at the breast (not
    /// itself). She is taken for its mother, unless the one taken for it
    /// before was seen nursing or holding it within [`MOTHER_LAPSE`]. Its
    /// mother beside it counts as mothering it too.
    fn learn_mothers(&mut self, obs: &Observation) {
        let t = obs.tick;
        for o in obs.others.iter().filter(|o| o.life_stage == LifeStage::Infant) {
            let Some(b) = self.bonds.get(&o.id) else { continue };
            if b.in_my_care() {
                continue;
            }
            let woman = |c: &AgentObs| {
                c.id != o.id
                    && !c.carried
                    && c.sex == Sex::Female
                    && !matches!(c.life_stage, LifeStage::Infant | LifeStage::Child)
            };
            let mut mother = None;
            if o.carried && obs.carrying != Some(o.id) {
                let mut on = obs.others.iter().filter(|c| c.dx == o.dx && c.dy == o.dy && c.id != o.id && !c.carried);
                if let (Some(h), None) = (on.next(), on.next())
                    && woman(h)
                    && adult(h.life_stage)
                {
                    mother = Some(h.id);
                }
            }
            if mother.is_none() && o.nursed && b.nursed_at + 1 != t {
                let mut by = obs.others.iter().filter(|c| {
                    woman(c) && chebyshev(i32::from(c.dx), i32::from(c.dy), i32::from(o.dx), i32::from(o.dy)) <= 1
                });
                if let (Some(n), None) = (by.next(), by.next()) {
                    mother = Some(n.id);
                }
            }
            let beside = b.with.and_then(|m| obs.others.iter().find(|c| c.id == m)).is_some_and(|m| {
                !m.carried && chebyshev(i32::from(m.dx), i32::from(m.dy), i32::from(o.dx), i32::from(o.dy)) <= 1
            });
            let b = self.bond(o.id, t);
            if let Some(m) = mother {
                b.mothered = t;
                if b.with == Some(m) || b.with.is_none() || t >= b.with_at + MOTHER_LAPSE {
                    b.with = Some(m);
                    b.with_at = t;
                }
            } else if beside {
                (b.mothered, b.with_at) = (t, t);
            }
        }
    }

    /// Others lost from sight: one whose last place is beside it now (in
    /// full sight: farther, a small one lying still is not made out, sight
    /// #46), or two patches off for a grown one, is not there (`gone`). One seen the tick before beside it that
    /// vanished though every patch around its last place is in sight has
    /// died: a young one whose mother (as it knows her) died has no mother
    /// now.
    fn notice_gone(&mut self, obs: &Observation) {
        if obs.cells.is_empty() {
            return;
        }
        let view = View::new(obs);
        let t = obs.tick;
        let mut died = Vec::new();
        for (id, b) in self.bonds.iter_mut() {
            if b.seen == t {
                b.gone = false;
                continue;
            }
            let (dx, dy) = (b.x - obs.x, b.y - obs.y);
            // A grown one is made out two patches off, standing or lying
            // (Johnson recognition of an adult: 320 m; lying, 170 m).
            let grown = b.stage.is_some_and(|s| !young(s));
            if b.gone || dx.abs().max(dy.abs()) > if grown { 2 } else { 1 } || view.at(dx, dy).is_none() {
                continue;
            }
            b.gone = true;
            if b.seen + 1 == t && (-1..=1).all(|i| (-1..=1).all(|j| view.at(dx + i, dy + j).is_some())) {
                died.push(*id);
            }
        }
        if died.is_empty() {
            return;
        }
        for b in self.bonds.values_mut() {
            if b.with.is_some_and(|m| died.contains(&m)) {
                b.with = None;
                b.mothered = 0;
            }
        }
    }

    /// One more tick of nursing `c`: an orphan (see [`ORPHAN_AFTER`])
    /// nursed for [`CARE_MIN`] becomes one of its own.
    fn note_nursing(&mut self, c: EntityId, t: Tick) {
        let b = self.bond(c, t);
        b.nursed += 1;
        b.nursed_at = t;
        if b.nursed >= CARE_MIN && t >= b.mothered + ORPHAN_AFTER {
            b.cue |= CUE_ADOPTED;
        }
        let cares = b.in_my_care();
        self.cares |= cares;
    }

    /// A step toward a place in sight, with no walk to remember: straight
    /// on, or a little to the side, on dry ground (or wading if `wade`).
    /// Care overrides the plan made so far, for the young one `who`.
    fn overrule_for(&mut self, rule: Rule, who: EntityId) {
        self.overrule(rule);
        self.cause.who = Some(who);
    }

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
        if self.urge < URGE_SEEK || !adult(obs.life_stage) || obs.pregnant || obs.hormones.libido < LIBIDO_MIN {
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
                self.why_who(Rule::Court, p);
                self.cause.drive = Some(Drive::Urge(Drive::of(self.urge, URGE_MAX)));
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
                self.why_who(Rule::Court, o.id);
                self.cause.drive = Some(Drive::Urge(Drive::of(self.urge, URGE_MAX)));
                Some(Action::Mate(o.id))
            }
            (_, Some((_, o))) if reach(o.dx, o.dy) > 1 => {
                self.why_who(Rule::GoToPartner, o.id);
                self.cause.drive = Some(Drive::Urge(Drive::of(self.urge, URGE_MAX)));
                Some(self.step_near(view, i32::from(o.dx), i32::from(o.dy), false))
            }
            _ => None,
        }
    }

    /// Care that comes before anything else, even sleep: nursing a young
    /// child beside it or in its arms when it cries or is due, and a bite
    /// for a crying child it holds.
    pub(crate) fn tend(&mut self, obs: &Observation, view: &View<'_>) -> Option<Action> {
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
                    self.note_nursing(c, t);
                    self.care = Some(CareNow { kind: CareKind::Nursing, agent: c });
                    self.why_who(Rule::Nurse, c);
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
            self.why_who(Rule::FeedCarriedChild, c);
            return Some(Action::Feed(c));
        }
        None
    }

    /// A bite for a crying child: food underfoot that it eats itself
    /// («Ребёнку — только то, что ест сама»: a species it never ate is not
    /// given, nor one it avoids), a child old enough for it (as far as it
    /// knows), and not before its own meal when it is hungry itself: every
    /// other tick then, and only every [`FEED_EVERY_PRESSED`] while its
    /// hunger presses.
    fn can_feed(&self, obs: &Observation, view: &View<'_>, child: EntityId) -> bool {
        let food = view.at(0, 0).is_some_and(|c| c.food > 0 && !self.avoids(c.species) && self.own_food(c.species));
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
    /// on the ground, and on a trip takes one and leaves the other lying,
    /// by turns (twins). From the walking age the child is put down to walk beside
    /// it, waited for and gone back to; while a need presses, it is
    /// carried along if the arms are free. One that carries another's
    /// child keeps beside the child's mother. Kin pick up a young child
    /// left on the ground. At meals a bite now and then goes to a child of
    /// its own.
    pub(crate) fn keep_young(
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
        let urgent = obs.thirst >= THIRST_URGENT || obs.hunger >= NIGHT_HUNGER;
        // While a need presses but is not urgent right now, a baby too young
        // to walk is still gone back to.
        let back = |b: &Bond| b.too_young_to_walk(t) && !urgent;
        // Its own under the walking age, the youngest first (not given up
        // until its last place is seen without it).
        let mut babies: Vec<(EntityId, Bond)> = Vec::new();
        if self.cares {
            babies.extend(
                self.bonds.iter().filter(|(_, b)| b.in_my_care() && b.carry_age(t) && !b.gone).map(|(id, b)| (*id, *b)),
            );
            babies.sort_by_key(|(id, b)| (core::cmp::Reverse(b.birth), *id));
        }
        if let Some(c) = obs.carrying {
            let b = self.bonds.get(&c).copied();
            // A child it only helps with: it stays its mother's.
            if b.is_some_and(|b| !b.in_my_care()) {
                let done = self.help_carry(obs, view, rng, action, c, b.and_then(|b| b.with));
                if done != action {
                    let target = self.cause.target.filter(|_| matches!(done, Action::Move(_)));
                    self.overrule(Rule::HelpCarry);
                    self.cause.who = Some(c);
                    self.cause.target = target;
                }
                return done;
            }
            if b.is_none_or(|b| b.carry_age(t)) {
                let long = match action {
                    Action::Eat => view.at(0, 0).is_some_and(|c| c.food >= MEAL_UNITS),
                    Action::Drink => obs.thirst >= THIRST_GOAL,
                    _ => false,
                };
                if long && b.is_some_and(|b| b.age(t).is_some_and(|a| a >= SOLID_AGE)) {
                    self.care = Some(CareNow { kind: CareKind::PuttingDown, agent: c });
                    self.overrule_for(Rule::PutDownToEat, c);
                    return Action::PutDown;
                }
            } else if !pressed {
                // Of walking age: down it goes, to walk beside her.
                self.care = Some(CareNow { kind: CareKind::PuttingDown, agent: c });
                self.overrule_for(Rule::PutDownToWalk, c);
                return Action::PutDown;
            }
            // Twins: on a trip one is taken and the other (too young to
            // walk) left lying where it is, by turns: the one left last
            // time is taken now (this one is put down beside it first).
            if pressed && let Action::Move(d) = action {
                let (dx, dy) = d.delta();
                let left = babies
                    .iter()
                    .filter(|(k, b)| *k != c && b.too_young_to_walk(t))
                    .find_map(|(k, _)| obs.others.iter().find(|o| o.id == *k && !o.carried && reach(o.dx, o.dy) <= 1));
                if let Some(o) = left.filter(|o| chebyshev(dx, dy, i32::from(o.dx), i32::from(o.dy)) > 1) {
                    if self.swap == Some(o.id) {
                        self.care = Some(CareNow { kind: CareKind::PuttingDown, agent: c });
                        self.overrule_for(Rule::PutDownTwin, c);
                        return Action::PutDown;
                    }
                    self.swap = Some(o.id);
                }
            }
            self.care = Some(CareNow { kind: CareKind::Carrying, agent: c });
        } else if let Some((c, b)) = babies.iter().find(|(k, _)| Some(*k) == self.swap).or(babies.first()).copied() {
            match obs.others.iter().find(|o| o.id == c) {
                Some(o) if o.carried => {}
                Some(o) if reach(o.dx, o.dy) <= 1 => {
                    if matches!(action, Action::Move(_) | Action::Sleep) {
                        self.care = Some(CareNow { kind: CareKind::PickingUp, agent: c });
                        self.overrule_for(Rule::PickUpChild, c);
                        return Action::Carry(c);
                    }
                }
                // One too young to walk is gone back to as soon as no need
                // is urgent right now.
                Some(o) if !pressed || (free && back(&b)) => {
                    self.care = Some(CareNow { kind: CareKind::GoingTo, agent: c });
                    self.overrule_for(Rule::GoToChild, c);
                    return self.step_near(view, i32::from(o.dx), i32::from(o.dy), false);
                }
                None if (!pressed || (free && back(&b))) && !obs.asleep && (b.x, b.y) != (obs.x, obs.y) => {
                    self.care = Some(CareNow { kind: CareKind::GoingTo, agent: c });
                    self.overrule_for(Rule::FetchChild, c);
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
                self.overrule_for(Rule::CarryChildAlong, o.id);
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
                    self.overrule_for(Rule::PickUpKinChild, o.id);
                    return Action::Carry(o.id);
                }
                self.care = Some(CareNow { kind: CareKind::GoingTo, agent: o.id });
                self.overrule_for(Rule::GoToKinChild, o.id);
                return self.step_near(view, i32::from(o.dx), i32::from(o.dy), false);
            }
        }
        // Another one too young to walk, on the ground (the arms are full)
        // or in the arms of one who helps: it keeps beside the one on the
        // ground and near the one held, and goes back to it; while a need
        // presses, too (not on the move: see the trip with twins above),
        // so that it never lies down to sleep away from it.
        if free {
            for (c, b) in babies.iter().filter(|(c, _)| obs.carrying != Some(*c)) {
                // On the move while a need presses: one is taken, one left (above).
                if pressed && (!back(b) || matches!(action, Action::Move(_))) {
                    continue;
                }
                match obs.others.iter().find(|o| o.id == *c) {
                    Some(o) => {
                        let near = if o.carried { STAY_NEAR } else { 1 };
                        if reach(o.dx, o.dy) > near {
                            self.care = Some(CareNow { kind: CareKind::GoingTo, agent: *c });
                            self.overrule_for(Rule::KeepBesideBaby, *c);
                            return self.step_near(view, i32::from(o.dx), i32::from(o.dy), false);
                        }
                        if let Action::Move(d) = action {
                            let (dx, dy) = d.delta();
                            if chebyshev(dx, dy, i32::from(o.dx), i32::from(o.dy)) > near {
                                self.care = Some(CareNow { kind: CareKind::Waiting, agent: *c });
                                self.overrule_for(Rule::WaitForChild, *c);
                                return Action::Rest;
                            }
                        }
                    }
                    None if !obs.asleep && (b.x, b.y) != (obs.x, obs.y) => {
                        self.care = Some(CareNow { kind: CareKind::GoingTo, agent: *c });
                        self.overrule_for(Rule::KeepBesideBaby, *c);
                        let (x, y) = (b.x, b.y);
                        return self.step_towards(obs, view, (x, y), rng, false, super::Why::Spot);
                    }
                    None => {}
                }
            }
        }
        // A young one of its own lost from sight: back to where it was
        // last seen, instead of an idle step; in the dark also instead of
        // lying down (a small child waits in the dark where it lost its
        // carer: see `wait_in_dark`).
        let dark = obs.light < NIGHT;
        if self.cares
            && !pressed
            && !obs.asleep
            && (matches!(action, Action::Move(_) | Action::Rest | Action::Idle) || (dark && action == Action::Sleep))
        {
            let lost = self
                .bonds
                .iter()
                .filter(|(_, b)| b.in_my_care() && !b.gone && b.age(t).is_some_and(|a| a < STAY_NEAR_AGE))
                .filter(|(_, b)| {
                    // Under 3 also in a helper's arms, however long ago.
                    let toddler = b.age(t).is_some_and(|a| a < TODDLER_AGE);
                    (toddler || (!b.held && t < b.seen + LOOK_FOR)) && b.seen != t && (b.x, b.y) != (obs.x, obs.y)
                })
                .filter(|(_, b)| chebyshev(b.x, b.y, obs.x, obs.y) <= ROOST_RANGE)
                // In the dark only one lost from sight a moment ago, close by.
                .filter(|(_, b)| {
                    !dark || (t < b.seen + NIGHT_FETCH && chebyshev(b.x, b.y, obs.x, obs.y) <= HAND_BACK_RANGE)
                })
                .max_by_key(|(id, b)| (b.birth, core::cmp::Reverse(**id)))
                .map(|(id, b)| (*id, (b.x, b.y)));
            if let Some((c, spot)) = lost {
                self.care = Some(CareNow { kind: CareKind::GoingTo, agent: c });
                self.overrule_for(Rule::SearchLostChild, c);
                return self.step_towards(obs, view, spot, rng, false, super::Why::Spot);
            }
        }
        // A walking child is waited for unless a need presses right now
        // (one under 3 in a helper's arms too). On the way to water or
        // food one of 3 or more (it no longer follows by itself) is left
        // with the others and come back for.
        let errand = self.goal.is_some();
        if let Action::Move(d) = action
            && !urgent
        {
            let (dx, dy) = d.delta();
            let lagging = obs.others.iter().find(|o| {
                obs.carrying != Some(o.id)
                    && (!o.carried || o.life_stage == LifeStage::Infant)
                    && (o.life_stage == LifeStage::Infant || !errand)
                    && chebyshev(dx, dy, i32::from(o.dx), i32::from(o.dy)) > STAY_NEAR.max(reach(o.dx, o.dy))
                    && self
                        .bonds
                        .get(&o.id)
                        .is_some_and(|b| b.in_my_care() && b.age(t).is_none_or(|a| a < STAY_NEAR_AGE))
            });
            if let Some(o) = lagging {
                self.care = Some(CareNow { kind: CareKind::Waiting, agent: o.id });
                self.overrule_for(Rule::WaitForWalker, o.id);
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
                self.overrule_for(Rule::ShareBite, o.id);
                return Action::Feed(o.id);
            }
        }
        action
    }

    /// Carrying a child for its mother `m` (kin help, or one it nursed for
    /// her): it never takes the child away from her. Beside her it puts
    /// the child down as soon as her arms are free, before any trip of its
    /// own (a need presses or it feels unwell) and before it sleeps;
    /// otherwise it keeps beside her and follows her. Having lost her with
    /// a child that walks, it goes back to where it last saw her and waits
    /// there; not having seen her for [`HELP_LOST`] (or with the child
    /// crying) it puts the child down by water or beside others. With a
    /// baby that does not walk it stays where it lost her (she comes back
    /// to where she last saw the baby) and puts the baby down there before
    /// a trip or sleep; a child that walks is put down before it sleeps.
    /// One whose mother it does not know (or saw die) it takes to the
    /// others.
    fn help_carry(
        &mut self,
        obs: &Observation,
        view: &View<'_>,
        rng: &mut Stream,
        action: Action,
        c: EntityId,
        m: Option<EntityId>,
    ) -> Action {
        let t = obs.tick;
        let go = self.pressed || unwell(obs);
        let free = matches!(action, Action::Move(_) | Action::Rest | Action::Idle | Action::Sleep);
        let sleep = action == Action::Sleep;
        let worn_out = sleep && obs.energy < ENERGY_NAP;
        let walks = self.bonds.get(&c).is_none_or(|b| !b.too_young_to_walk(t));
        let mut put_down = false;
        let mut done = action;
        if let Some(o) = m.and_then(|m| obs.others.iter().find(|o| o.id == m)) {
            let d = reach(o.dx, o.dy);
            if d <= 1 && (go || !arms_full(obs, o, c) || (sleep && o.asleep)) {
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
            } else if sleep && !o.asleep && !worn_out {
                // It lies down when she does.
                done = Action::Rest;
            } else if sleep {
                // Worn out a few cells from her: the child stays in her sight.
                put_down = true;
            }
        } else {
            let her = m.and_then(|m| self.bonds.get(&m)).copied();
            let crying = obs.others.iter().any(|o| o.id == c && o.distress);
            let lost = her.is_none_or(|b| t >= b.seen + HELP_LOST);
            // The others in sight (awake, grown enough to help), the nearest first.
            let company = obs
                .others
                .iter()
                .filter(|o| o.id != c && !o.carried && !o.asleep && !young(o.life_stage))
                .min_by_key(|o| (reach(o.dx, o.dy), o.id));
            let near_company = company.is_some_and(|o| reach(o.dx, o.dy) <= 2);
            let spot = her.map(|b| (b.x, b.y)).filter(|p| *p != (obs.x, obs.y));
            if !walks && her.is_some() {
                // A baby: it stays where she last saw it.
                if go || sleep {
                    put_down = true;
                } else if matches!(action, Action::Move(_)) {
                    done = Action::Rest;
                }
            } else if walks && sleep {
                // It never sleeps away from her with the child in its arms.
                put_down = true;
            } else if (lost || crying) && walks && (view.water_near() || near_company) {
                put_down = true;
            } else if (lost || crying)
                && free
                && !worn_out
                && let Some(o) = company.filter(|o| reach(o.dx, o.dy) > 2)
            {
                done = self.step_near(view, i32::from(o.dx), i32::from(o.dy), false);
            } else if lost
                && walks
                && free
                && !worn_out
                && let Some(w) = self.nearest_in(&self.water, obs, |_| true).filter(|w| *w != (obs.x, obs.y))
            {
                // No one in sight: on to water it knows.
                done = self.step_towards(obs, view, w, rng, false, Why::Water);
            } else {
                match spot {
                    // Too far to go there first while a need presses.
                    Some(p) if go && chebyshev(p.0, p.1, obs.x, obs.y) > HAND_BACK_RANGE => put_down = true,
                    Some(p) if free && !worn_out => {
                        done = self.step_towards(obs, view, p, rng, false, Why::Spot);
                    }
                    Some(_) => {}
                    // At her last place long since: a child that walks goes down.
                    None if go || (lost && walks) => put_down = true,
                    None if matches!(action, Action::Move(_)) => done = Action::Rest,
                    None => {}
                }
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
            .min_by_key(|o| (!self.is_kin(o.id, max_reared), reach(o.dx, o.dy), o.id));
        let Some(crier) = crier else { return self.go_to_cry(obs, view, Some(rng)) };
        let d = reach(crier.dx, crier.dy);
        // A mother with milk answers any crying infant: an orphan (no other
        // woman seen nursing or holding it for days, or its mother seen to
        // die) nursed for an hour becomes one of her own.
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
                    self.note_nursing(crier.id, t);
                    self.care = Some(CareNow { kind: CareKind::Nursing, agent: crier.id });
                    self.why_who(Rule::NurseCrier, crier.id);
                    return Some(Action::Nurse(crier.id));
                }
                if self.can_feed(obs, view, crier.id) {
                    self.care = Some(CareNow { kind: CareKind::Feeding, agent: crier.id });
                    self.why_who(Rule::FeedCrier, crier.id);
                    return Some(Action::Feed(crier.id));
                }
                self.care = Some(CareNow { kind: CareKind::GoingTo, agent: crier.id });
                self.why_who(Rule::GoToCrier, crier.id);
                return Some(Action::Rest);
            }
            self.care = Some(CareNow { kind: CareKind::GoingTo, agent: crier.id });
            self.why_who(Rule::GoToCrier, crier.id);
            return Some(self.step_near(view, i32::from(crier.dx), i32::from(crier.dy), false));
        }
        if d > 2 && chance(rng, CRY_ANSWER_WEAK) {
            self.why_who(Rule::StepTowardCrier, crier.id);
            return Some(self.step_near(view, i32::from(crier.dx), i32::from(crier.dy), false));
        }
        None
    }

    /// A young one in its care (under [`CARRY_UNTIL`] as far as it knows,
    /// seen within [`LOOK_FOR`]) that is not in its arms and out of sight
    /// now (asleep, when it sees nothing: last seen farther than beside).
    pub(crate) fn young_astray(&self, obs: &Observation) -> bool {
        self.bonds.iter().any(|(id, b)| {
            let away = if obs.asleep {
                chebyshev(b.x, b.y, obs.x, obs.y) > 1
            } else {
                !obs.others.iter().any(|o| o.id == *id)
            };
            b.in_my_care()
                && b.age(obs.tick).is_some_and(|a| a < CARRY_UNTIL)
                && obs.tick < b.seen + LOOK_FOR
                && obs.carrying != Some(*id)
                && away
        })
    }

    /// Toward a cry heard from out of sight (the loudest one with a
    /// bearing): one whose young one is out of sight goes, whoever made
    /// it (the ear does not say whose it is), and so does a mother with
    /// milk when the cry is near; anyone else, given `rng`, now and then
    /// steps that way.
    pub(crate) fn go_to_cry(&mut self, obs: &Observation, view: &View<'_>, rng: Option<&mut Stream>) -> Option<Action> {
        let cry = obs.heard.iter().find(|h| h.kind == SoundKind::CryLike && h.bearing.is_some())?;
        let deg = i32::from(cry.bearing?);
        // North is −y.
        let (dx, dy) = (sin_deg(deg) * CRY_AIM / 10_000, -cos_deg(deg) * CRY_AIM / 10_000);
        // A mother with milk answers any crying infant (as one in sight)
        // when the cry is near by its loudness.
        let near = obs.lactating && cry.level >= CRY_NEAR;
        if near || self.young_astray(obs) {
            return Some(self.step_near(view, dx, dy, false));
        }
        if rng.is_some_and(|rng| chance(rng, CRY_ANSWER_WEAK)) {
            return Some(self.step_near(view, dx, dy, false));
        }
        None
    }

    /// A young child: in arms it eats (from about half a year) and drinks
    /// what is within reach and otherwise rests; before it walks it stays
    /// put; a toddler follows
    /// the one it is attached to, unless thirst (from [`THIRST_GOAL`]) or
    /// hunger (from [`NIGHT_HUNGER`]) sends it to water or food. `None`:
    /// the rest of the brain decides.
    pub(crate) fn young(&mut self, obs: &Observation, view: &View<'_>) -> Option<Action> {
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
            self.why_by(Rule::ChildDrinks, Drive::Thirst(Drive::percent(obs.thirst)));
            return Some(Action::Drink);
        }
        // Too small for solid food: it cries for the breast instead.
        if obs.hunger >= HUNGER_NIBBLE
            && obs.size >= SOLID_SIZE
            && let Some(c) = view.at(0, 0).filter(|c| c.food > 0 && !self.avoids(c.species))
        {
            let shared = obs.others.iter().any(|o| o.dx == 0 && o.dy == 0);
            self.bite = Some(super::Bite { species: c.species, hunger: obs.hunger, shared });
            self.note_bite(c.species, obs.tick);
            self.why_by(Rule::ChildEats, Drive::Hunger(Drive::percent(obs.hunger)));
            return Some(Action::Eat);
        }
        let tired = obs.energy < ENERGY_RESTED_CHILD;
        if held || obs.size < WALK_SIZE {
            self.why_by(Rule::ChildRestsInArms, Drive::Energy(Drive::percent(obs.energy)));
            self.cause.who = obs.carried_by;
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
                self.why_who(Rule::ChildFollowsCarer, carer);
                return Some(self.step_near(view, i32::from(o.dx), i32::from(o.dy), false));
            }
            self.why_who(Rule::ChildBesideCarer, carer);
            return Some(if o.asleep || night || obs.energy < ENERGY_NAP_CHILD { Action::Sleep } else { Action::Rest });
        }
        if let Some(a) = self.wait_in_dark(obs) {
            self.why_who(Rule::ChildWaitsInDark, carer);
            return Some(a);
        }
        let b = *self.bonds.get(&carer)?;
        if obs.tick < b.seen + LOOK_FOR_CARER && (b.x, b.y) != (obs.x, obs.y) {
            self.care = Some(CareNow { kind: CareKind::Following, agent: carer });
            self.why_who(Rule::ChildLooksForCarer, carer);
            self.cause.target = Some(crate::Target { x: b.x, y: b.y, from: crate::TargetFrom::LastSeen });
            let (dx, dy) = (b.x - obs.x, b.y - obs.y);
            return Some(self.step_near(view, dx, dy, false));
        }
        None
    }

    /// A small child (smaller than [`CHILD_SIZE`]) awake in the dark with
    /// the one it is attached to out of sight does not walk: it waits where
    /// it is (asleep when tired) until that one comes back for it or the
    /// light returns. A need that presses still sends it to water or food.
    pub(crate) fn wait_in_dark(&self, obs: &Observation) -> Option<Action> {
        if obs.asleep || obs.light >= NIGHT || obs.size >= CHILD_SIZE || obs.carried_by.is_some() {
            return None;
        }
        if obs.thirst >= THIRST_URGENT || obs.hunger >= NIGHT_HUNGER {
            return None;
        }
        let carer = self.carer()?;
        // Its carer walking off in the dark leaves its last place in view
        // without it (`gone`): still waited for, unless not seen for a day.
        let lost = |b: &Bond| obs.tick >= b.seen + LOOK_FOR_CARER;
        if self.bonds.get(&carer).is_none_or(lost) || obs.others.iter().any(|o| o.id == carer) {
            return None;
        }
        Some(if obs.energy < ENERGY_RESTED_CHILD { Action::Sleep } else { Action::Rest })
    }

    /// Towards nightfall (within [`CHILD_DUSK`] of the hour it remembers,
    /// or just after it) a small child with the one it is attached to in
    /// sight goes to that one's side: farther off it would lose it from
    /// sight when the light goes.
    pub(crate) fn close_at_dusk(&mut self, obs: &Observation, view: &View<'_>) -> Option<Action> {
        if obs.asleep || obs.size >= CHILD_SIZE || obs.carried_by.is_some() || obs.light < NIGHT {
            return None;
        }
        if obs.thirst >= THIRST_URGENT || obs.hunger >= NIGHT_HUNGER {
            return None;
        }
        let dusk = Tick::from(self.dusk?);
        let left = (dusk + TICKS_PER_DAY - obs.tick % TICKS_PER_DAY) % TICKS_PER_DAY;
        if left > CHILD_DUSK && left < TICKS_PER_DAY - super::DUSK_PASSED {
            return None;
        }
        let carer = self.carer()?;
        let o = obs.others.iter().find(|o| o.id == carer)?;
        if reach(o.dx, o.dy) <= 1 {
            return None;
        }
        self.care = Some(CareNow { kind: CareKind::Following, agent: carer });
        self.why_who(Rule::ChildCloseAtDusk, carer);
        self.cause.drive = Some(Drive::Dark(Drive::of_mille(obs.light)));
        Some(self.step_near(view, i32::from(o.dx), i32::from(o.dy), false))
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
        self.why_who(Rule::ChildStaysNearCarer, carer);
        if reach(o.dx, o.dy) > CHILD_RANGE {
            return Some(self.step_near(view, i32::from(o.dx), i32::from(o.dy), true));
        }
        Some(Action::Rest)
    }

    /// `id` is a child in its care.
    pub(super) fn in_care(&self, id: EntityId) -> bool {
        self.bonds.get(&id).is_some_and(|b| b.in_my_care() && !b.gone)
    }

    /// A child of its own (under [`STAY_NEAR_AGE`]) is in sight and neither
    /// beside it nor in its arms: no time to walk off to the camp.
    pub(super) fn dependant_astray(&self, obs: &Observation) -> bool {
        self.cares
            && obs.others.iter().any(|o| {
                reach(o.dx, o.dy) > 1
                    && obs.carrying != Some(o.id)
                    && self
                        .bonds
                        .get(&o.id)
                        .is_some_and(|b| b.in_my_care() && !b.gone && b.age(obs.tick).is_none_or(|a| a < STAY_NEAR_AGE))
            })
    }

    /// A small child of its own (under [`STAY_NEAR_AGE`]) walks with it:
    /// in sight, on the ground, not in its arms.
    pub(super) fn small_walker(&self, obs: &Observation) -> bool {
        self.cares
            && obs.others.iter().any(|o| {
                !o.carried
                    && obs.carrying != Some(o.id)
                    && self.bonds.get(&o.id).is_some_and(|b| {
                        b.in_my_care() && !b.gone && b.age(obs.tick).is_some_and(|a| a < STAY_NEAR_AGE)
                    })
            })
    }

    /// A small child of its own (under [`STAY_NEAR_AGE`]) on foot looked
    /// ill at its last sighting, within [`ILL_WALKER_SEEN`]: its day is
    /// kept short (it would walk a wound open following her).
    pub(super) fn ill_walker(&self, obs: &Observation) -> bool {
        let t = obs.tick;
        self.cares
            && self.bonds.values().any(|b| {
                b.in_my_care()
                    && !b.gone
                    && !b.held
                    && b.looks_ill()
                    && t < b.seen + ILL_WALKER_SEEN
                    && b.age(t).is_some_and(|a| a < STAY_NEAR_AGE)
            })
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
