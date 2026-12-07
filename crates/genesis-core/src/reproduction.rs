//! Reproduction and care: mating by mutual choice, conception, pregnancy,
//! birth, nursing, feeding and carrying the young.
//!
//! Every living agent has a [`Reproduction`] component. The actions
//! (`Mate`, `Nurse`, `Feed`, `Carry`, `PutDown`) run in `genesis.actions`;
//! pregnancy, births, lactation and weaning in `genesis.lifecycle`. Random
//! draws come from `Subsystem::Reproduction` streams keyed by the agent
//! (the female for conception) and the tick, so the order in which agents
//! are visited never changes an outcome.

use crate::event::{DeathCause, EventKind};
use crate::health::{Health, frailty};
use crate::ids::{EntityId, EventId};
use crate::life::{Genome, LifeHistory, Sex};
use crate::params::{NEED_MAX, WorldConfig};
use crate::rng::{Stream, Subsystem, below, between, chance, chance_ppm, stream};
use crate::systems::{Events, WorldMut, kill};
use crate::time::{TICKS_PER_DAY, Tick};
use crate::world::{Activity, Body, Life, MAX_AGENTS, Pos, WorldState};
use serde::{Deserialize, Serialize};

/// Keys that keep the streams of one agent and tick apart by purpose.
const KEY_CONCEIVE: u64 = 1;
const KEY_MISCARRY: u64 = 2;
const KEY_BIRTH: u64 = 3;
const KEY_SPAWN: u64 = 4;

pub(crate) fn rng(c: &WorldConfig, entity: EntityId, key: u64, t: Tick) -> Stream {
    stream(c.seed, c.rng_salt, Subsystem::Reproduction, entity.0 | (key << 56), t)
}

/// A pregnancy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pregnancy {
    pub father: EntityId,
    pub conceived: Tick,
    /// The tick of the birth.
    pub due: Tick,
    pub twins: bool,
    /// The father's alleles and generation at conception (he may die before the birth).
    pub father_genome: Genome,
    pub father_generation: u32,
    /// The `Conceived` event: the cause of the births.
    pub event: EventId,
}

impl Pregnancy {
    /// Whole days since conception at tick `t`.
    pub fn day(&self, t: Tick) -> u64 {
        t.saturating_sub(self.conceived) / TICKS_PER_DAY
    }
}

/// Milk: lactation starts at a birth and stops when no child has been
/// nursed for a while.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lactation {
    pub since: Tick,
    /// The last tick she nursed (the birth until she first does).
    pub last_nursed: Tick,
}

/// Reproduction and care of one agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reproduction {
    pub pregnancy: Option<Pregnancy>,
    pub lactation: Option<Lactation>,
    /// Children she nursed while lactating, ascending (pruned of those not
    /// nursed for `lactation_stop_days`).
    pub nursing: Vec<EntityId>,
    /// Her last delivery, and how many deliveries so far.
    pub last_birth: Option<Tick>,
    pub births: u16,
    pub carrying: Option<EntityId>,
    pub carried_by: Option<EntityId>,
    /// A `Mate` choice waiting for the partner's: (partner, tick).
    pub mate_intent: Option<(EntityId, Tick)>,
    /// The last successful mating.
    pub last_mated: Option<Tick>,
    /// As a child: when and by whom it was last nursed, and fed (with the
    /// species of the bite, [`crate::NO_SPECIES`] for operator food).
    pub nursed: Option<(Tick, EntityId)>,
    pub fed: Option<(Tick, EntityId, u16)>,
    /// The `Weaned` event happened.
    pub weaned: bool,
}

impl Reproduction {
    pub fn is_lactating(&self) -> bool {
        self.lactation.is_some()
    }

    /// Of an agent that did not come from a birth (a founder, or one the
    /// operator adds) at the given age in ticks: past the solid-food age
    /// it is weaned already, with no `Weaned` event.
    pub fn arrived(life: &LifeHistory, age: u64) -> Self {
        Self { weaned: age >= u64::from(life.solid_food_days) * TICKS_PER_DAY, ..Self::default() }
    }
}

/// Chebyshev distance of two places.
fn dist(a: Pos, b: Pos) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

fn awake(state: &WorldState, id: EntityId) -> bool {
    matches!(state.activity.get(id), Some(Activity::Awake))
}

/// Whether `id` may choose `Mate` toward `partner` now.
pub(crate) fn can_mate(w: &WorldMut<'_>, id: EntityId, partner: EntityId) -> bool {
    let t = w.state.tick;
    let life = &w.env.config.catalog.life;
    let s = &*w.state;
    let (Some(a), Some(b)) = (s.life.get(id), s.life.get(partner)) else { return false };
    let (Some(pa), Some(pb)) = (s.pos.get(id), s.pos.get(partner)) else { return false };
    let (Some(ra), Some(rb)) = (s.reproduction.get(id), s.reproduction.get(partner)) else { return false };
    let rested = |r: &Reproduction| r.last_mated.is_none_or(|m| t >= m + u64::from(life.mate_rest));
    let adult = life.stages.adult_ticks();
    id != partner
        && a.sex != b.sex
        && a.age(t) >= adult
        && b.age(t) >= adult
        && awake(s, id)
        && awake(s, partner)
        && ra.carried_by.is_none()
        && rb.carried_by.is_none()
        && dist(*pa, *pb) <= w.numbers.near_radius
        && rested(ra)
        && rested(rb)
}

/// Matings of this tick: every pair who chose `Mate` toward each other
/// within the window, one of them in this tick, and are still side by side.
pub(crate) fn resolve_matings(w: &mut WorldMut<'_>, chose: &[EntityId], ev: &mut Events<'_>) {
    let t = w.state.tick;
    let window = u64::from(w.env.config.catalog.life.mate_window);
    let mut pairs: Vec<(EntityId, EntityId)> = Vec::new();
    for &a in chose {
        let Some((b, _)) = w.state.reproduction.get(a).and_then(|r| r.mate_intent) else { continue };
        let Some((back, at)) = w.state.reproduction.get(b).and_then(|r| r.mate_intent) else { continue };
        // Both chose in this tick: the pair is taken once, from the lower id.
        let both_now = at == t;
        if back != a || t.saturating_sub(at) >= window || (both_now && b < a) {
            continue;
        }
        pairs.push((a.min(b), a.max(b)));
    }
    pairs.sort_unstable();
    pairs.dedup();
    for (a, b) in pairs {
        if !can_mate_pair(w, a, b) {
            continue;
        }
        for id in [a, b] {
            if let Some(r) = w.state.reproduction.get_mut(id) {
                r.mate_intent = None;
                r.last_mated = Some(t);
            }
        }
        let ea = ev.emit(Some(a), EventKind::Mated { partner: b }, None);
        let eb = ev.emit(Some(b), EventKind::Mated { partner: a }, None);
        let female_a = w.state.life.get(a).is_some_and(|l| l.sex == Sex::Female);
        let (female, male, cause) = if female_a { (a, b, ea) } else { (b, a, eb) };
        conceive(w, female, male, cause, ev);
    }
}

/// The checks of [`can_mate`] that still hold at the end of the tick.
fn can_mate_pair(w: &WorldMut<'_>, a: EntityId, b: EntityId) -> bool {
    let s = &*w.state;
    let (Some(pa), Some(pb)) = (s.pos.get(a), s.pos.get(b)) else { return false };
    let different = s.life.get(a).zip(s.life.get(b)).is_some_and(|(x, y)| x.sex != y.sex);
    different && dist(*pa, *pb) <= w.numbers.near_radius && awake(s, a) && awake(s, b)
}

/// Chance of conception for one mating, ppm.
pub fn conception_ppm(
    life: &LifeHistory,
    t: Tick,
    (female, fbody, fhealth): (&Life, &Body, &Health),
    (male, mbody, mhealth): (&Life, &Body, &Health),
) -> u64 {
    let mut p = u64::from(life.conception) * 1000;
    p = p * u64::from(life.fertility(Sex::Female, female.age(t))) / 1000;
    p = p * u64::from(life.fertility(Sex::Male, male.age(t))) / 1000;
    if fbody.hunger > life.conception_hunger {
        p = p * u64::from(life.conception_hungry_factor) / 1000;
    }
    if fbody.health < life.conception_health || mbody.health < life.conception_health {
        p = p * u64::from(life.conception_weak_factor) / 1000;
    }
    for h in [fhealth, mhealth] {
        if h.is_sick() {
            p = p * u64::from(life.conception_sick_factor) / 1000;
        }
    }
    let fert = female.genome.effect(life, crate::life::GeneEffect::Fertility)
        + male.genome.effect(life, crate::life::GeneEffect::Fertility);
    (p as i64 * (1000 + i64::from(fert) / 2).max(0) / 1000) as u64
}

/// No conception while the youngest child is young and still nursed.
pub fn lactation_infertile(life: &LifeHistory, r: &Reproduction, t: Tick) -> bool {
    let young = r.last_birth.is_some_and(|b| t < b + u64::from(life.lactation_infertile_days) * TICKS_PER_DAY);
    let nursing = r.lactation.is_some_and(|l| t < l.last_nursed + TICKS_PER_DAY);
    young && nursing
}

fn conceive(w: &mut WorldMut<'_>, female: EntityId, male: EntityId, mated: EventId, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let c = w.env.config;
    let life = &c.catalog.life;
    let s = &*w.state;
    let (Some(fl), Some(ml)) = (s.life.get(female), s.life.get(male)) else { return };
    let (Some(fb), Some(mb)) = (s.body.get(female), s.body.get(male)) else { return };
    let (Some(fh), Some(mh)) = (s.health.get(female), s.health.get(male)) else { return };
    let Some(fr) = s.reproduction.get(female) else { return };
    if fr.pregnancy.is_some() || lactation_infertile(life, fr, t) {
        return;
    }
    let p = conception_ppm(life, t, (fl, fb, fh), (ml, mb, mh));
    let mut r = rng(c, female, KEY_CONCEIVE, t);
    if !chance_ppm(&mut r, p.min(1_000_000) as u32) {
        return;
    }
    let (days, spread) = (u32::from(life.gestation_days), u32::from(life.gestation_spread));
    let length = u64::from(between(&mut r, days - spread, days + spread)) * TICKS_PER_DAY
        + u64::from(below(&mut r, TICKS_PER_DAY as u32));
    let twins = chance(&mut r, u32::from(life.twins));
    let (father_genome, father_generation) = (ml.genome.clone(), ml.generation);
    let event = ev.emit(Some(female), EventKind::Conceived { father: male }, Some(mated));
    if let Some(fr) = w.state.reproduction.get_mut(female) {
        fr.pregnancy = Some(Pregnancy {
            father: male,
            conceived: t,
            due: t + length.max(1),
            twins,
            father_genome,
            father_generation,
            event,
        });
    }
}

/// `Nurse`: a lactating female feeds an adjacent or carried young child.
pub(crate) fn nurse(w: &mut WorldMut<'_>, id: EntityId, child: EntityId) -> bool {
    let t = w.state.tick;
    let life = &w.env.config.catalog.life;
    let s = &*w.state;
    let (Some(r), Some(rc)) = (s.reproduction.get(id), s.reproduction.get(child)) else { return false };
    let (Some(p), Some(pc), Some(lc)) = (s.pos.get(id), s.pos.get(child), s.life.get(child)) else { return false };
    let age = lc.age(t);
    let held = r.carrying == Some(child) || rc.carried_by == Some(id);
    if id == child || !r.is_lactating() || age >= u64::from(life.carry_below_years) * crate::TICKS_PER_YEAR {
        return false;
    }
    if !held && dist(*p, *pc) > w.numbers.near_radius {
        return false;
    }
    // A starving mother's milk feeds little, a parched one's quenches little.
    let (hunger, thirst) = s.body.get(id).map_or((0, 0), |b| (b.hunger, b.thirst));
    let share = u64::from(life.milk_share(age));
    let food = share * u64::from(life.milk_yield(hunger)) / 1000;
    let water = share * u64::from(life.milk_yield(thirst)) / 1000;
    if let Some(b) = w.state.body.get_mut(child) {
        b.hunger = b.hunger.saturating_sub((u64::from(life.nurse_hunger) * food / 1000) as u32);
        b.thirst = b.thirst.saturating_sub((u64::from(life.nurse_thirst) * water / 1000) as u32);
    }
    if let Some(rc) = w.state.reproduction.get_mut(child) {
        rc.nursed = Some((t, id));
    }
    if let Some(r) = w.state.reproduction.get_mut(id) {
        if let Some(l) = &mut r.lactation {
            l.last_nursed = t;
        }
        if let Err(i) = r.nursing.binary_search(&child) {
            r.nursing.insert(i, child);
        }
    }
    true
}

/// Whether `id` may give a bite to `child` now (adjacent or carried, of
/// feeding age).
pub(crate) fn can_feed(w: &WorldMut<'_>, id: EntityId, child: EntityId) -> bool {
    let t = w.state.tick;
    let life = &w.env.config.catalog.life;
    let s = &*w.state;
    let (Some(p), Some(pc), Some(lc)) = (s.pos.get(id), s.pos.get(child), s.life.get(child)) else { return false };
    let held = s.reproduction.get(id).is_some_and(|r| r.carrying == Some(child));
    let age = lc.age(t);
    id != child
        && (held || dist(*p, *pc) <= w.numbers.near_radius)
        && age >= u64::from(life.solid_food_days) * TICKS_PER_DAY
        && age < u64::from(life.feed_until_years) * crate::TICKS_PER_YEAR
}

/// `Carry`: pick up an adjacent young child (one at a time).
pub(crate) fn carry(w: &mut WorldMut<'_>, id: EntityId, child: EntityId) -> bool {
    let t = w.state.tick;
    let life = &w.env.config.catalog.life;
    let s = &*w.state;
    let (Some(r), Some(rc)) = (s.reproduction.get(id), s.reproduction.get(child)) else { return false };
    let (Some(p), Some(pc)) = (s.pos.get(id), s.pos.get(child)) else { return false };
    let (Some(l), Some(lc)) = (s.life.get(id), s.life.get(child)) else { return false };
    let young = lc.age(t) < u64::from(life.carry_below_years) * crate::TICKS_PER_YEAR;
    let able = l.age(t) >= u64::from(life.carry_min_years) * crate::TICKS_PER_YEAR;
    // The child goes into the left arm: it must be free.
    let left_busy = s.hands.get(id).is_some_and(|h| h.left.is_some());
    if id == child
        || !young
        || !able
        || left_busy
        || r.carrying.is_some()
        || r.carried_by.is_some()
        || rc.carried_by.is_some()
        || rc.carrying.is_some()
        || dist(*p, *pc) > w.numbers.near_radius
    {
        return false;
    }
    link(w.state, id, child);
    true
}

fn link(s: &mut WorldState, carrier: EntityId, child: EntityId) {
    if let Some(r) = s.reproduction.get_mut(carrier) {
        r.carrying = Some(child);
    }
    if let Some(r) = s.reproduction.get_mut(child) {
        r.carried_by = Some(carrier);
    }
}

/// Lets go of the child an agent carries, if any.
pub(crate) fn put_down(s: &mut WorldState, carrier: EntityId) -> bool {
    let Some(child) = s.reproduction.get_mut(carrier).and_then(|r| r.carrying.take()) else { return false };
    if let Some(r) = s.reproduction.get_mut(child) {
        r.carried_by = None;
    }
    true
}

/// Carried agents are where their carriers are.
pub(crate) fn follow_carriers(s: &mut WorldState) {
    let moves: Vec<(EntityId, Pos)> =
        s.reproduction.iter().filter_map(|(id, r)| Some((r.carrying?, *s.pos.get(id)?))).collect();
    for (child, pos) in moves {
        if s.pos.contains(child) {
            s.pos.insert(child, pos);
        }
    }
}

/// An agent leaves the world: links of carrying go with it.
pub(crate) fn forget(s: &mut WorldState, id: EntityId) {
    let Some(r) = s.reproduction.remove(id) else { return };
    if let Some(child) = r.carrying
        && let Some(rc) = s.reproduction.get_mut(child)
    {
        rc.carried_by = None;
    }
    if let Some(carrier) = r.carried_by
        && let Some(rp) = s.reproduction.get_mut(carrier)
    {
        rp.carrying = None;
    }
}

/// A new agent's sex, drawn with the given share of males (‰).
pub(crate) fn draw_sex(r: &mut Stream, male_permille: u16) -> Sex {
    if chance(r, u32::from(male_permille)) { Sex::Male } else { Sex::Female }
}

/// Sex and genome of an agent that did not come from a birth: drawn.
pub(crate) fn founder_draw(c: &WorldConfig, id: EntityId, t: Tick, sex: Option<Sex>) -> (Sex, Genome) {
    let mut r = rng(c, id, KEY_SPAWN, t);
    let drawn = draw_sex(&mut r, 500);
    let genome = Genome::founder(&c.catalog.life.genes, &mut r);
    (sex.unwrap_or(drawn), genome)
}

/// Most health a body of this age and genome can have.
pub fn max_health(c: &WorldConfig, life: &Life, t: Tick) -> u32 {
    let l = &c.catalog.life;
    let age = life.age(t);
    let old = crate::lifecycle::max_health(age, &c.physiology, l);
    let size = l.size(age) as i64 * (1000 + i64::from(life.genome.effect(l, crate::life::GeneEffect::Size))) / 1000;
    (i64::from(old) * size.clamp(1, 1000) / 1000) as u32
}

/// Daily work of a mother and a child: lactation stops, the nursing list
/// forgets, weaning, letting go of a child too old to carry.
pub(crate) fn daily(w: &mut WorldMut<'_>, id: EntityId, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let life = &w.env.config.catalog.life;
    let stop = u64::from(life.lactation_stop_days) * TICKS_PER_DAY;
    let carry_ticks = u64::from(life.carry_below_years) * crate::TICKS_PER_YEAR;
    let solid = u64::from(life.solid_food_days) * TICKS_PER_DAY;
    let age = w.state.life.get(id).map_or(0, |l| l.age(t));
    let s = &mut *w.state;
    let alive: Vec<EntityId> = match s.reproduction.get(id) {
        Some(r) => r.nursing.iter().copied().filter(|c| s.body.contains(*c)).collect(),
        None => return,
    };
    let recent: Vec<EntityId> = alive
        .into_iter()
        .filter(|c| s.reproduction.get(*c).and_then(|r| r.nursed).is_some_and(|(at, by)| by == id && t < at + stop))
        .collect();
    let Some(r) = s.reproduction.get_mut(id) else { return };
    r.nursing = recent;
    if r.lactation.is_some_and(|l| t >= l.last_nursed + stop) {
        r.lactation = None;
        r.nursing.clear();
    }
    // Weaned: old enough for solid food and not nursed for a while, or too old for milk.
    if !r.weaned && age >= solid {
        let nursed_lately = r.nursed.is_some_and(|(at, _)| t < at + stop);
        if !nursed_lately || age >= carry_ticks {
            r.weaned = true;
            ev.emit(Some(id), EventKind::Weaned, None);
        }
    }
    if age >= carry_ticks
        && let Some(carrier) = r.carried_by.take()
        && let Some(rc) = s.reproduction.get_mut(carrier)
    {
        rc.carrying = None;
    }
}

/// Pregnancy of one agent in this tick: noticed, miscarried (drawn at the
/// daily minute) or delivered.
pub(crate) fn pregnancy(w: &mut WorldMut<'_>, id: EntityId, daily_draw: bool, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let c = w.env.config;
    let life = &c.catalog.life;
    let Some(p) = w.state.reproduction.get(id).and_then(|r| r.pregnancy.clone()) else { return };
    if t >= p.due {
        return deliver(w, id, p, ev);
    }
    if t == p.conceived + u64::from(life.pregnancy_noticed_days) * TICKS_PER_DAY {
        ev.emit(Some(id), EventKind::PregnancyNoticed, Some(p.event));
    }
    if !daily_draw {
        return;
    }
    let s = &*w.state;
    let (Some(body), Some(health), Some(l)) = (s.body.get(id), s.health.get(id), s.life.get(id)) else { return };
    let frail = frailty(body, l.age(t), health, None, &c.physiology, &c.catalog.life, t);
    let hazard =
        u64::from(life.miscarriage_ppm) * (1000 + u64::from(life.miscarriage_frailty) * u64::from(frail) / 1000) / 1000;
    let mut r = rng(c, id, KEY_MISCARRY, t);
    if chance_ppm(&mut r, hazard.min(1_000_000) as u32) {
        miscarry(w, id, p.event, ev);
    }
}

fn miscarry(w: &mut WorldMut<'_>, id: EntityId, cause: EventId, ev: &mut Events<'_>) {
    if let Some(r) = w.state.reproduction.get_mut(id) {
        r.pregnancy = None;
    }
    w.state.day_counts.miscarriages += 1;
    ev.emit(Some(id), EventKind::Miscarried, Some(cause));
}

/// Chance that a mother dies giving birth, ppm.
pub fn maternal_death_ppm(life: &LifeHistory, age_years: u64, sick: bool, hunger: u32, twins: bool) -> u64 {
    let mut p = u64::from(life.maternal_death) * 1000;
    let mut factor = |on: bool, f: u16| {
        if on {
            p = p * u64::from(f) / 1000;
        }
    };
    factor(age_years < u64::from(life.maternal_young_years), life.maternal_young_factor);
    factor(age_years > u64::from(life.maternal_old_years), life.maternal_old_factor);
    factor(sick, life.maternal_sick_factor);
    factor(hunger >= life.maternal_starving_hunger, life.maternal_starving_factor);
    factor(twins, life.maternal_twins_factor);
    p.min(1_000_000)
}

/// The birth: one child or twins on the mother's cell, the first carried
/// by her; the mother may die.
fn deliver(w: &mut WorldMut<'_>, mother: EntityId, p: Pregnancy, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let c = w.env.config;
    let life = &c.catalog.life;
    if let Some(r) = w.state.reproduction.get_mut(mother) {
        r.pregnancy = None;
    }
    let n = if p.twins { 2 } else { 1 };
    // Practically unreachable: a birth past the limit of agents is lost.
    if w.state.body.len() + n > MAX_AGENTS {
        w.state.day_counts.miscarriages += 1;
        ev.emit(Some(mother), EventKind::Miscarried, Some(p.event));
        return;
    }
    let s = &*w.state;
    let (Some(ml), Some(pos), Some(mb), Some(mh)) =
        (s.life.get(mother).cloned(), s.pos.get(mother).copied(), s.body.get(mother), s.health.get(mother))
    else {
        return;
    };
    let mother_age = ml.age(t);
    let (sick, hunger) = (mh.is_sick(), mb.hunger);
    let mut r = rng(c, mother, KEY_BIRTH, t);
    let generation = ml.generation.max(p.father_generation) + 1;
    let here = w.ground.patch(pos);
    let felt = w.env.air_at(w.now, &here) as i16;
    let father_genome = p.father_genome;
    let mut first_event = None;
    let mut children = Vec::new();
    for _ in 0..n {
        let id = EntityId(w.state.next_entity);
        w.state.next_entity += 1;
        let sex = draw_sex(&mut r, life.sex_ratio_male);
        let genome = Genome::child(&ml.genome, &father_genome, &life.genes, &mut r);
        let child =
            Life { born: t, generation, age_at_spawn: 0, sex, mother: Some(mother), father: Some(p.father), genome };
        let mut body = Body::new(life.newborn_hunger, life.newborn_thirst, NEED_MAX, felt);
        body.health = max_health(c, &child, t);
        let s = &mut *w.state;
        s.pos.insert(id, pos);
        s.body.insert(id, body);
        s.life.insert(id, child);
        s.activity.insert(id, Activity::Awake);
        s.health.insert(id, Health::default());
        s.reproduction.insert(id, Reproduction::default());
        let e = ev.emit(Some(id), EventKind::Born { mother, father: p.father, twin: n == 2, sex }, Some(p.event));
        first_event.get_or_insert(e);
        let counts = &mut s.day_counts;
        match sex {
            Sex::Female => counts.births_female += 1,
            Sex::Male => counts.births_male += 1,
        }
        children.push(id);
    }
    let s = &mut *w.state;
    if n == 2 {
        s.day_counts.twin_births += 1;
    }
    if let Some(r) = s.reproduction.get(mother) {
        match r.last_birth {
            None => {
                s.day_counts.first_births += 1;
                s.day_counts.first_birth_age_days += mother_age / TICKS_PER_DAY;
            }
            Some(b) => {
                s.day_counts.birth_intervals += 1;
                s.day_counts.birth_interval_days += (t - b) / TICKS_PER_DAY;
            }
        }
    }
    put_down(s, mother);
    link(s, mother, children[0]);
    if let Some(r) = s.reproduction.get_mut(mother) {
        r.last_birth = Some(t);
        r.births = r.births.saturating_add(1);
        r.lactation = Some(Lactation { since: t, last_nursed: t });
        for child in &children {
            if let Err(i) = r.nursing.binary_search(child) {
                r.nursing.insert(i, *child);
            }
        }
    }
    let mut worn_out = false;
    if let Some(b) = s.body.get_mut(mother) {
        b.energy = b.energy.saturating_sub(life.birth_energy);
        b.health = b.health.saturating_sub(life.birth_health);
        worn_out = b.health == 0;
    }
    let death = maternal_death_ppm(life, mother_age / crate::TICKS_PER_YEAR, sick, hunger, n == 2);
    if worn_out || chance_ppm(&mut r, death as u32) {
        w.state.day_counts.maternal_deaths += 1;
        kill(w, mother, DeathCause::Childbirth, first_event, ev);
    }
}
