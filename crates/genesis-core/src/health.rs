//! Diseases and injuries (`genesis.health`): infection stages, symptoms,
//! contagion, poisoning, wounds and their healing.
//!
//! Every living agent has a [`Health`] component. Symptoms act through
//! the body's own values (energy, hunger, thirst, health and the core
//! temperature), so metabolism and body heat see them. Random draws come
//! from `Subsystem::Health` streams keyed by the agent and the tick (falls
//! and failed steps from `Subsystem::Injury`), so the order in which
//! agents are visited never changes an outcome.

use crate::catalog::{Catalog, Disease, DiseaseKind};
use crate::event::{DeathCause, EventKind, Transmission};
use crate::ids::{EntityId, EventId};
use crate::life::{GeneEffect, LifeHistory};
use crate::lifecycle::age_frailty;
use crate::params::{CORE_NORMAL, NEED_MAX, Physiology, WorldConfig};
use crate::rng::{Stream, Subsystem, below, between, chance, chance_ppm, stream};
use crate::systems::{Events, RuleSystem, WorldMut, kill};
use crate::time::{TICKS_PER_DAY, TICKS_PER_HOUR, Tick, month_day};
use crate::world::{Activity, Body, Pos};
use serde::{Deserialize, Serialize};

/// Contact chance factor, ‰, by [the susceptible agent is asleep][the
/// infectious one is asleep]: side by side asleep doubles it, sleeping next
/// to someone awake halves it.
pub const CONTACT_FACTOR: [[u32; 2]; 2] = [[1000, 1000], [500, 2000]];
/// Severity from which an illness shows on an agent (a cough, a feverish look).
pub const VISIBLE_SEVERITY: u16 = 250;
/// Fever from which the agent feels feverish, milli-°C above normal.
pub const FEVER_FELT: i32 = 500;
/// Hunger from which a wound heals more slowly and the body counts as frail.
pub const HUNGRY: u32 = 600_000;
/// Injury severity, ‰, above which a wound bleeds and health does not recover.
pub const BLEEDS_ABOVE: u16 = 500;
/// Minute of the day at which first cases from the surroundings are drawn.
pub const INTRODUCTION_MINUTE: u16 = 12 * 60;

/// Keys that keep the streams of one agent and tick apart by purpose.
const KEY_TICK: u64 = 0;
const KEY_CONTACT: u64 = 1;
const KEY_COMMAND: u64 = 2;
const KEY_WORLD: u64 = 1 << 62;

/// Where one disease of one agent stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// Infected, no symptoms yet. A contagious disease is infectious from
    /// `infectious_at`. `dose` counts exposures so far (poisonous food eaten).
    Incubating { infectious_at: Tick, onset_at: Tick, dose: u16 },
    /// Ill from `since` until `until`, with a severity in ‰.
    Sick { since: Tick, until: Tick, severity: u16 },
    /// Recovered and immune until `until`.
    Immune { until: Tick },
}

/// One disease of one agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Illness {
    /// Disease index in the catalog.
    pub disease: u16,
    pub stage: Stage,
    /// The `Infected` event: the cause of the `FellIll` and of infections
    /// passed on to others.
    pub infected: EventId,
    /// The `FellIll` event once ill: the cause of a death from it.
    pub fell_ill: Option<EventId>,
}

/// An open injury.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Injury {
    /// Severity when it happened, ‰.
    pub severity: u16,
    pub since: Tick,
    /// When it heals at the pace so far: rest brings it closer, hunger and
    /// infection push it away.
    pub heals_at: Tick,
    /// A wound infection set in.
    pub infected: bool,
    /// Steps walked since the calendar day began.
    pub walked: u16,
    /// The `Injured` event.
    pub event: EventId,
}

impl Injury {
    /// Severity now, ‰: it falls as the wound heals.
    pub fn severity_at(&self, t: Tick) -> u16 {
        if t >= self.heals_at {
            return 0;
        }
        let total = (self.heals_at - self.since).max(1);
        let left = (self.heals_at - t).min(total);
        (u64::from(self.severity) * left / total) as u16
    }
}

/// Illnesses and the injury of one agent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    /// At most one record per disease, sorted by disease index.
    pub illnesses: Vec<Illness>,
    pub injury: Option<Injury>,
}

/// How an agent feels its own health (interoception).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Feeling {
    /// 0 (well) ..= 1000.
    pub malaise: u16,
    /// 0 ..= 1000.
    pub pain: u16,
    pub fever: bool,
    /// A sick stomach, 0 ..= 1000.
    pub nausea: u16,
}

impl Health {
    /// The record of a disease, if any.
    pub fn get(&self, disease: u16) -> Option<&Illness> {
        self.illnesses.binary_search_by_key(&disease, |i| i.disease).ok().map(|i| &self.illnesses[i])
    }

    fn get_mut(&mut self, disease: u16) -> Option<&mut Illness> {
        self.illnesses.binary_search_by_key(&disease, |i| i.disease).ok().map(|i| &mut self.illnesses[i])
    }

    fn insert(&mut self, ill: Illness) {
        match self.illnesses.binary_search_by_key(&ill.disease, |i| i.disease) {
            Ok(i) => self.illnesses[i] = ill,
            Err(i) => self.illnesses.insert(i, ill),
        }
    }

    fn remove(&mut self, disease: u16) {
        self.illnesses.retain(|i| i.disease != disease);
    }

    /// Ill with symptoms of at least one disease.
    pub fn is_sick(&self) -> bool {
        self.illnesses.iter().any(|i| matches!(i.stage, Stage::Sick { .. }))
    }

    /// A fresh injury above half severity: it bleeds, and health does not recover.
    pub fn is_bleeding(&self, t: Tick) -> bool {
        self.injury.is_some_and(|i| i.severity_at(t) > BLEEDS_ABOVE)
    }

    /// Infected (incubating) or ill with at least one disease, or injured.
    pub fn needs_healing(&self) -> bool {
        self.injury.is_some() || self.illnesses.iter().any(|i| !matches!(i.stage, Stage::Immune { .. }))
    }

    /// Severities of the illnesses with symptoms.
    fn severities(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        self.illnesses.iter().filter_map(|i| match i.stage {
            Stage::Sick { severity, .. } => Some((i.disease, severity)),
            _ => None,
        })
    }

    /// The highest severity of an illness with symptoms, ‰.
    pub fn worst_severity(&self) -> u16 {
        self.severities().map(|(_, s)| s).max().unwrap_or(0)
    }

    /// Infectious with `disease` at tick `t` (it must be contagious).
    pub fn infectious(&self, disease: u16, t: Tick) -> bool {
        self.get(disease).is_some_and(|i| match i.stage {
            Stage::Incubating { infectious_at, .. } => t >= infectious_at,
            Stage::Sick { .. } => true,
            Stage::Immune { .. } => false,
        })
    }

    /// How far the core set point is raised by illness, milli-°C.
    pub fn fever(&self, catalog: &Catalog) -> i32 {
        self.severities()
            .filter_map(|(d, s)| catalog.disease(d).map(|d| i32::from(d.symptoms.fever) * i32::from(s) / 1000))
            .max()
            .unwrap_or(0)
    }

    /// How the agent feels at tick `t`.
    pub fn feeling(&self, catalog: &Catalog, t: Tick) -> Feeling {
        let (mut sum, mut max, mut sick_sum, mut sick_max) = (0u32, 0u32, 0u32, 0u32);
        for (d, s) in self.severities() {
            sum += u32::from(s);
            max = max.max(u32::from(s));
            let n = catalog.disease(d).map_or(0, |d| u32::from(d.symptoms.nausea) * u32::from(s) / 1000);
            sick_sum += n;
            sick_max = sick_max.max(n);
        }
        // The worst one plus half of the rest: a second illness is felt.
        let malaise = (max + (sum - max) / 2).min(1000) as u16;
        let nausea = (sick_max + (sick_sum - sick_max) / 2).min(1000) as u16;
        let pain = self.injury.map_or(0, |i| {
            let infected = if i.infected { 200 } else { 0 };
            (u32::from(i.severity_at(t)) + infected).min(1000) as u16
        });
        Feeling { malaise, pain, fever: self.fever(catalog) >= FEVER_FELT, nausea }
    }

    /// Looks ill to others: noticeably sick, or injured.
    pub fn visibly_ill(&self) -> bool {
        self.worst_severity() >= VISIBLE_SEVERITY || self.injury.is_some()
    }

    /// Chance that a step fails, ‰.
    pub fn stumble(&self, catalog: &Catalog, phys: &Physiology, t: Tick) -> u32 {
        let ill: u32 = self
            .severities()
            .filter_map(|(d, s)| catalog.disease(d).map(|d| u32::from(d.symptoms.stumble) * u32::from(s) / 1000))
            .sum();
        let hurt = self.injury.map_or(0, |i| u32::from(phys.injury_stumble) * u32::from(i.severity_at(t)) / 1000);
        (ill + hurt).min(900)
    }

    /// Cells of sight lost to illness.
    pub fn sight_loss(&self, catalog: &Catalog) -> u8 {
        self.severities()
            .filter_map(|(d, s)| catalog.disease(d).map(|d| (u32::from(d.symptoms.sight) * u32::from(s) + 500) / 1000))
            .max()
            .unwrap_or(0)
            .min(16) as u8
    }
}

/// Counters of the current calendar day (reset at its first tick), for
/// the daily statistics.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayCounts {
    /// New infections, by disease index.
    pub infections: Vec<u32>,
    /// Recoveries, by disease index.
    pub recoveries: Vec<u32>,
    /// New injuries.
    pub injuries: u32,
    /// Children born, by sex; deliveries of twins.
    pub births_female: u32,
    pub births_male: u32,
    pub twin_births: u32,
    pub miscarriages: u32,
    /// Mothers who died giving birth.
    pub maternal_deaths: u32,
    /// Deliveries of mothers giving birth for the first time, and the sum
    /// of their ages, days.
    pub first_births: u32,
    pub first_birth_age_days: u64,
    /// Deliveries after an earlier one of the same mother, and the sum of
    /// the intervals, days.
    pub birth_intervals: u32,
    pub birth_interval_days: u64,
}

impl DayCounts {
    pub fn new(diseases: usize) -> Self {
        Self { infections: vec![0; diseases], recoveries: vec![0; diseases], ..Self::default() }
    }

    pub(crate) fn clear(&mut self) {
        let diseases = self.infections.len();
        *self = Self::new(diseases);
    }
}

/// How frail a body is, ‰: age past 45, hunger above 60 %, a cooling core,
/// another illness and an injury make illness worse.
pub fn frailty(
    body: &Body,
    age: u64,
    health: &Health,
    except: Option<u16>,
    phys: &Physiology,
    life: &LifeHistory,
    t: Tick,
) -> u32 {
    let mut f = age_frailty(age, phys, life);
    if body.hunger > HUNGRY {
        f += (body.hunger - HUNGRY) / 1000;
    }
    let cool = CORE_NORMAL - 500 - body.core;
    if cool > 0 {
        f += (cool as u32 / 5).min(300);
    }
    if health.severities().any(|(d, _)| Some(d) != except) {
        f += 200;
    }
    if let Some(i) = health.injury {
        f += u32::from(i.severity_at(t)) / 4;
    }
    f.min(1000)
}

fn rng(c: &WorldConfig, sub: Subsystem, entity: u64, key: u64, t: Tick) -> Stream {
    stream(c.seed, c.rng_salt, sub, entity | (key << 56), t)
}

/// Ticks drawn from an inclusive range of days.
fn draw_days(r: &mut Stream, days: (u16, u16)) -> u64 {
    let (lo, hi) = (u64::from(days.0) * TICKS_PER_DAY, u64::from(days.1) * TICKS_PER_DAY);
    lo + u64::from(below(r, (hi - lo + 1).min(u64::from(u32::MAX)) as u32))
}

/// What the infection of one agent needs to know about it.
pub(crate) struct Patient<'a> {
    pub id: EntityId,
    pub health: &'a mut Health,
    pub counts: &'a mut DayCounts,
}

impl Patient<'_> {
    /// Starts the incubation of `disease` now.
    #[allow(clippy::too_many_arguments)]
    fn infect(
        &mut self,
        catalog: &Catalog,
        disease: u16,
        t: Tick,
        via: Transmission,
        cause: Option<EventId>,
        r: &mut Stream,
        ev: &mut Events<'_>,
    ) {
        let Some(d) = catalog.disease(disease) else { return };
        let hours = d.incubation_hours;
        let incubation = u64::from(between(r, u32::from(hours.0) * 60, u32::from(hours.1) * 60)).clamp(1, 60 * 24 * 60);
        let onset_at = t + incubation;
        let infectious_at = onset_at.saturating_sub(u64::from(d.infectious_before_hours) * TICKS_PER_HOUR).max(t);
        let event = ev.emit(Some(self.id), EventKind::Infected { disease, via }, cause);
        self.health.insert(Illness {
            disease,
            stage: Stage::Incubating { infectious_at, onset_at, dose: 1 },
            infected: event,
            fell_ill: None,
        });
        if let Some(n) = self.counts.infections.get_mut(usize::from(disease)) {
            *n += 1;
        }
    }

    /// Ends an illness as a recovery would: immunity if the disease gives it.
    pub(crate) fn recover(
        &mut self,
        catalog: &Catalog,
        disease: u16,
        frailty: u32,
        r: &mut Stream,
        ev: &mut Events<'_>,
    ) {
        let Some(ill) = self.health.get(disease).copied() else { return };
        let t = ev.tick();
        ev.emit(Some(self.id), EventKind::Recovered { disease }, ill.fell_ill);
        if let Some(n) = self.counts.recoveries.get_mut(usize::from(disease)) {
            *n += 1;
        }
        let days = catalog.disease(disease).map_or((0, 0), |d| d.immunity_days);
        if days.1 == 0 {
            self.health.remove(disease);
            return;
        }
        // A frail body keeps its immunity for a shorter time.
        let immune = draw_days(r, days) * u64::from(1000 - frailty / 2) / 1000;
        if let Some(rec) = self.health.get_mut(disease) {
            rec.stage = Stage::Immune { until: t + immune.max(1) };
        }
    }

    /// An exposure: a first one starts the incubation, later ones while
    /// infected raise the dose (or the severity once ill).
    #[allow(clippy::too_many_arguments)]
    fn expose(
        &mut self,
        catalog: &Catalog,
        disease: u16,
        t: Tick,
        via: Transmission,
        cause: Option<EventId>,
        r: &mut Stream,
        ev: &mut Events<'_>,
    ) {
        let dose = catalog.disease(disease).map_or(0, |d| d.dose);
        match self.health.get_mut(disease).map(|i| &mut i.stage) {
            None => self.infect(catalog, disease, t, via, cause, r, ev),
            Some(Stage::Incubating { dose: n, .. }) => *n = n.saturating_add(1),
            Some(Stage::Sick { severity, .. }) => *severity = (*severity + dose).min(1000),
            Some(Stage::Immune { .. }) => {}
        }
    }
}

/// Severity of a case at onset, ‰; the immunity gene lowers it (by its
/// effect in ‰).
fn onset_severity(d: &Disease, frailty: u32, dose: u16, r: &mut Stream, immunity: i32) -> u16 {
    let base = between(r, u32::from(d.severity.0), u32::from(d.severity.1));
    let s = (base + u32::from(dose.saturating_sub(1)) * u32::from(d.dose)).min(1000);
    let frail = (1000 - s) * frailty / 1000 * u32::from(d.frailty) / 1000;
    let severity = i64::from(s + frail) * (1000 - i64::from(immunity)).clamp(0, 2000) / 1000;
    severity.clamp(1, 1000) as u16
}

/// Days an injury of `severity` takes to heal, in ticks.
fn heal_ticks(phys: &Physiology, severity: u16) -> u64 {
    let (lo, hi) = (u64::from(phys.heal_days.0), u64::from(phys.heal_days.1));
    ((lo * 1000 + (hi - lo) * u64::from(severity)) * TICKS_PER_DAY / 1000).max(TICKS_PER_HOUR)
}

/// Injures an agent (falls now; attacks in part 4). A second injury adds to
/// an open one.
pub(crate) fn injure(
    phys: &Physiology,
    id: EntityId,
    health: &mut Health,
    counts: &mut DayCounts,
    severity: u16,
    ev: &mut Events<'_>,
) {
    let t = ev.tick();
    let (severity, infected) = match health.injury {
        Some(old) => {
            let now = old.severity_at(t);
            ((now.max(severity) + now.min(severity) / 2).min(1000), old.infected)
        }
        None => (severity, false),
    };
    let event = ev.emit(Some(id), EventKind::Injured { severity }, None);
    let walked = health.injury.map_or(0, |i| i.walked);
    health.injury =
        Some(Injury { severity, since: t, heals_at: t + heal_ticks(phys, severity), infected, walked, event });
    counts.injuries += 1;
}

/// Ends an injury: the wound healed (or the operator healed it).
pub(crate) fn heal_wound(
    catalog: &Catalog,
    patient: &mut Patient<'_>,
    frailty: u32,
    r: &mut Stream,
    ev: &mut Events<'_>,
) {
    let Some(injury) = patient.health.injury.take() else { return };
    ev.emit(Some(patient.id), EventKind::WoundHealed, Some(injury.event));
    // A wound infection ends with the wound.
    let wound: Vec<(u16, bool)> = patient
        .health
        .illnesses
        .iter()
        .filter(|i| catalog.disease(i.disease).is_some_and(|d| d.kind == DiseaseKind::WoundInfection))
        .map(|i| (i.disease, matches!(i.stage, Stage::Sick { .. })))
        .collect();
    for (d, sick) in wound {
        if sick {
            patient.recover(catalog, d, frailty, r, ev);
        } else if !matches!(patient.health.get(d).map(|i| i.stage), Some(Stage::Immune { .. })) {
            patient.health.remove(d);
        }
    }
}

/// The operator's «Заразить агента»: why it cannot be done, if it cannot.
pub fn infect_check(catalog: &Catalog, health: &Health, disease: u16) -> Result<(), crate::RejectReason> {
    use crate::RejectReason;
    let Some(d) = catalog.disease(disease) else { return Err(RejectReason::NoSuchDisease) };
    match health.get(disease).map(|i| i.stage) {
        Some(Stage::Immune { .. }) => return Err(RejectReason::Immune),
        Some(_) => return Err(RejectReason::AlreadyIll),
        None => {}
    }
    if d.kind == DiseaseKind::WoundInfection && health.injury.is_none() {
        return Err(RejectReason::NoInjury);
    }
    Ok(())
}

/// The operator's «Заразить агента», after [`infect_check`].
pub(crate) fn operator_infect(w: &mut WorldMut<'_>, id: EntityId, disease: u16, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let c = w.env.config;
    let mut r = rng(c, Subsystem::Health, id.0, KEY_COMMAND, t);
    let state = &mut *w.state;
    let Some(health) = state.health.get_mut(id) else { return };
    let cause = health.injury.filter(|_| is_wound(&c.catalog, disease)).map(|i| i.event);
    let mut p = Patient { id, health, counts: &mut state.day_counts };
    p.infect(&c.catalog, disease, t, Transmission::Operator, cause, &mut r, ev);
    if is_wound(&c.catalog, disease)
        && let Some(i) = &mut p.health.injury
    {
        i.infected = true;
    }
}

/// The operator's «Вылечить агента»: every illness and the injury end as
/// recoveries would.
pub(crate) fn operator_heal(w: &mut WorldMut<'_>, id: EntityId, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let c = w.env.config;
    let mut r = rng(c, Subsystem::Health, id.0, KEY_COMMAND, t);
    let state = &mut *w.state;
    let age = state.life.get(id).map_or(0, |l| l.age(t));
    let (Some(health), Some(body)) = (state.health.get_mut(id), state.body.get(id)) else { return };
    let frail = frailty(body, age, health, None, &c.physiology, &c.catalog.life, t);
    let mut p = Patient { id, health, counts: &mut state.day_counts };
    let open: Vec<u16> =
        p.health.illnesses.iter().filter(|i| !matches!(i.stage, Stage::Immune { .. })).map(|i| i.disease).collect();
    for d in open {
        p.recover(&c.catalog, d, frail, &mut r, ev);
    }
    heal_wound(&c.catalog, &mut p, frail, &mut r, ev);
}

fn is_wound(catalog: &Catalog, disease: u16) -> bool {
    catalog.disease(disease).is_some_and(|d| d.kind == DiseaseKind::WoundInfection)
}

/// Diseases and injuries of one tick.
pub struct HealthRules;

impl RuleSystem for HealthRules {
    fn id(&self) -> &'static str {
        "genesis.health"
    }
    fn version(&self) -> u32 {
        // 3: a fall is judged by the drop of the step (broken ground of the
        // patch entered, or the steepness between two patches).
        // 2: the immunity gene, frailty from the catalog's elder age.
        3
    }
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
        let ids: Vec<EntityId> = w.state.health.ids().collect();
        for id in &ids {
            own_course(w, *id, ev);
        }
        contact(w, &ids, ev);
        introduce(w, ev);
        for id in ids {
            symptoms(w, id, ev);
        }
    }
}

/// One agent's own course: stages move on, the wound heals or goes bad,
/// falls, and what was eaten or drunk this tick.
fn own_course(w: &mut WorldMut<'_>, id: EntityId, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let c = w.env.config;
    let (catalog, phys) = (&c.catalog, &c.physiology);
    let act = w.scratch.acts.get(&id).copied().unwrap_or_default();
    let asleep = matches!(w.state.activity.get(id), Some(Activity::Asleep { .. }));
    let light = w.now.light;
    let day_end = w.env.calendar.is_day_end(t);
    let state = &mut *w.state;
    let age = state.life.get(id).map_or(0, |l| l.age(t));
    let state_immunity = state.life.get(id).map_or(0, |l| l.genome.effect(&catalog.life, GeneEffect::Immunity));
    let (Some(health), Some(body)) = (state.health.get_mut(id), state.body.get(id)) else { return };
    let mut r: Option<Stream> = None;
    let mut draw = || rng(c, Subsystem::Health, id.0, KEY_TICK, t);
    let mut p = Patient { id, health, counts: &mut state.day_counts };

    // Stages, in disease order (a recovery may remove a record).
    let course: Vec<Illness> = p.health.illnesses.clone();
    for ill in course {
        match ill.stage {
            Stage::Incubating { onset_at, dose, .. } if t >= onset_at => {
                let Some(d) = catalog.disease(ill.disease) else { continue };
                let r = r.get_or_insert_with(&mut draw);
                let frail = frailty(body, age, p.health, Some(ill.disease), phys, &c.catalog.life, t);
                let immunity = state_immunity;
                let severity = onset_severity(d, frail, dose, r, immunity);
                let until =
                    if d.kind == DiseaseKind::WoundInfection { Tick::MAX } else { t + draw_days(r, d.sick_days) };
                let event =
                    ev.emit(Some(id), EventKind::FellIll { disease: ill.disease, severity }, Some(ill.infected));
                if let Some(rec) = p.health.get_mut(ill.disease) {
                    rec.stage = Stage::Sick { since: t, until, severity };
                    rec.fell_ill = Some(event);
                }
            }
            Stage::Sick { until, .. } if t >= until => {
                let r = r.get_or_insert_with(&mut draw);
                let frail = frailty(body, age, p.health, Some(ill.disease), phys, &c.catalog.life, t);
                p.recover(catalog, ill.disease, frail, r, ev);
            }
            _ => {}
        }
    }
    p.health.illnesses.retain(|i| !matches!(i.stage, Stage::Immune { until } if t >= until));

    // The wound: rest heals it twice as fast; hunger and infection slow it.
    if let Some(inj) = &mut p.health.injury {
        if asleep || act.rested {
            inj.heals_at = inj.heals_at.saturating_sub(1);
        }
        if body.hunger >= HUNGRY && t % 2 == 1 {
            inj.heals_at += 1;
        }
        if inj.infected && t.is_multiple_of(2) {
            inj.heals_at += 1;
        }
        if act.moved {
            inj.walked = inj.walked.saturating_add(1);
        }
        if t >= inj.heals_at {
            let r = r.get_or_insert_with(&mut draw);
            let frail = frailty(body, age, p.health, None, phys, &c.catalog.life, t);
            heal_wound(catalog, &mut p, frail, r, ev);
        } else if day_end {
            let (walked, infected, cause) = (inj.walked, inj.infected, inj.event);
            inj.walked = 0;
            if walked > phys.wound_rest_steps && !infected {
                for (d, disease) in catalog.diseases.iter().enumerate() {
                    let d = d as u16;
                    if disease.wound_permille == 0 || p.health.get(d).is_some() {
                        continue;
                    }
                    let r = r.get_or_insert_with(&mut draw);
                    if chance(r, u32::from(disease.wound_permille)) {
                        p.infect(catalog, d, t, Transmission::Wound, Some(cause), r, ev);
                        if let Some(i) = &mut p.health.injury {
                            i.infected = true;
                        }
                    }
                }
            }
        }
    }

    // A step down a steep drop or onto broken ground, in the dark or while
    // exhausted.
    if act.drop >= phys.fall_drop && (light < phys.fall_light || body.energy < phys.fall_energy) {
        let mut fall = rng(c, Subsystem::Injury, id.0, KEY_TICK, t);
        if chance(&mut fall, u32::from(phys.fall_chance)) {
            let severity = between(&mut fall, u32::from(phys.fall_severity.0), u32::from(phys.fall_severity.1));
            injure(phys, id, p.health, p.counts, severity as u16, ev);
        }
    }

    // Food and water.
    if let Some((species, units)) = act.ate {
        for (d, disease) in catalog.diseases.iter().enumerate() {
            let Some(src) = disease.food.iter().find(|f| f.species == species) else { continue };
            for _ in 0..units {
                let r = r.get_or_insert_with(&mut draw);
                if chance(r, u32::from(src.permille)) {
                    p.expose(catalog, d as u16, t, Transmission::Food { species }, None, r, ev);
                }
            }
        }
    }
    if act.drank_stagnant {
        for (d, disease) in catalog.diseases.iter().enumerate() {
            if disease.water_ppm == 0 || p.health.get(d as u16).is_some() {
                continue;
            }
            let r = r.get_or_insert_with(&mut draw);
            if chance_ppm(r, disease.water_ppm) {
                p.infect(catalog, d as u16, t, Transmission::Water, None, r, ev);
            }
        }
    }
}

/// Month (1..=12) of the tick's calendar day.
fn month(w: &WorldMut<'_>) -> usize {
    usize::from(month_day((w.now.day % 365) as u16).0)
}

/// Contagion between agents «near» each other (`world.near_radius`). Who is
/// infectious is taken before anybody is infected in this tick.
fn contact(w: &mut WorldMut<'_>, ids: &[EntityId], ev: &mut Events<'_>) {
    let t = w.state.tick;
    let c = w.env.config;
    let catalog = &c.catalog;
    let season = month(w) - 1;
    struct Source {
        id: EntityId,
        pos: Pos,
        asleep: bool,
        disease: u16,
        infected: EventId,
    }
    let mut sources = Vec::new();
    for (id, h) in w.state.health.iter() {
        for ill in &h.illnesses {
            let contagious = catalog.disease(ill.disease).is_some_and(Disease::contagious);
            if contagious && h.infectious(ill.disease, t) {
                let Some(pos) = w.state.pos.get(id).copied() else { continue };
                let asleep = matches!(w.state.activity.get(id), Some(Activity::Asleep { .. }));
                sources.push(Source { id, pos, asleep, disease: ill.disease, infected: ill.infected });
            }
        }
    }
    if sources.is_empty() {
        return;
    }
    let mut diseases: Vec<u16> = sources.iter().map(|s| s.disease).collect();
    diseases.sort_unstable();
    diseases.dedup();
    for &id in ids {
        let Some(pos) = w.state.pos.get(id).copied() else { continue };
        let asleep = usize::from(matches!(w.state.activity.get(id), Some(Activity::Asleep { .. })));
        let mut r: Option<Stream> = None;
        for &d in &diseases {
            let state = &mut *w.state;
            let Some(health) = state.health.get_mut(id) else { break };
            if health.get(d).is_some() {
                continue;
            }
            let Some(disease) = catalog.disease(d) else { continue };
            let base = u64::from(disease.contact_ppm) * u64::from(disease.season[season]) / 1000;
            // Chances of each source near, and of escaping them all (ppm).
            let mut near: Vec<(u64, EventId)> = Vec::new();
            let mut escape: u64 = 1_000_000;
            for s in sources.iter().filter(|s| s.disease == d && s.id != id) {
                if (s.pos.x - pos.x).abs().max((s.pos.y - pos.y).abs()) > w.numbers.near_radius {
                    continue;
                }
                let p = (base * u64::from(CONTACT_FACTOR[asleep][usize::from(s.asleep)]) / 1000).min(1_000_000);
                escape = escape * (1_000_000 - p) / 1_000_000;
                near.push((p, s.infected));
            }
            let total = 1_000_000 - escape;
            if total == 0 {
                continue;
            }
            let r = r.get_or_insert_with(|| rng(c, Subsystem::Health, id.0, KEY_CONTACT, t));
            if u64::from(below(r, 1_000_000)) >= total {
                continue;
            }
            // Who passed it on, in proportion to their chances.
            let sum: u64 = near.iter().map(|(p, _)| *p).sum();
            let mut pick = u64::from(below(r, sum.clamp(1, u64::from(u32::MAX)) as u32));
            let mut cause = near[0].1;
            for (p, e) in &near {
                if pick < *p {
                    cause = *e;
                    break;
                }
                pick -= p;
            }
            let mut patient = Patient { id, health, counts: &mut state.day_counts };
            patient.infect(catalog, d, t, Transmission::Contact, Some(cause), r, ev);
        }
    }
}

/// First cases: once a day, each disease that can come from the
/// surroundings may reach one awake agent that does not have it.
fn introduce(w: &mut WorldMut<'_>, ev: &mut Events<'_>) {
    let t = w.state.tick;
    if w.env.calendar.minute_of_day(t) != INTRODUCTION_MINUTE {
        return;
    }
    let c = w.env.config;
    let season = month(w) - 1;
    for (d, disease) in c.catalog.diseases.iter().enumerate() {
        if disease.introduction_ppm == 0 {
            continue;
        }
        let d = d as u16;
        let mut r = rng(c, Subsystem::Health, KEY_WORLD | u64::from(d), KEY_TICK, t);
        let p = u64::from(disease.introduction_ppm) * u64::from(disease.season[season]) / 1000;
        if !chance_ppm(&mut r, p.min(1_000_000) as u32) {
            continue;
        }
        let state = &mut *w.state;
        let candidates: Vec<EntityId> = state
            .health
            .iter()
            .filter(|(id, h)| h.get(d).is_none() && !matches!(state.activity.get(*id), Some(Activity::Asleep { .. })))
            .map(|(id, _)| id)
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let id = candidates[below(&mut r, candidates.len() as u32) as usize];
        let Some(health) = state.health.get_mut(id) else { continue };
        let mut p = Patient { id, health, counts: &mut state.day_counts };
        p.infect(&c.catalog, d, t, Transmission::Environment, None, &mut r, ev);
    }
}

/// Health that illnesses and the injury take in tick `t`: the total, and
/// the largest single harm with its cause and cause event.
pub(crate) fn harm(health: &Health, catalog: &Catalog, phys: &Physiology, t: Tick) -> (u64, Option<Harm>) {
    let (mut loss, mut worst) = (0u64, None::<Harm>);
    let mut add = |amount: u64, cause: DeathCause, event: Option<EventId>| {
        loss += amount;
        if amount > 0 && worst.is_none_or(|w| amount > w.amount) {
            worst = Some(Harm { amount, cause, event });
        }
    };
    for ill in &health.illnesses {
        let Stage::Sick { severity, .. } = ill.stage else { continue };
        let Some(d) = catalog.disease(ill.disease) else { continue };
        add(u64::from(d.symptoms.health_loss) * u64::from(severity) / 1000, DeathCause::Illness, ill.fell_ill);
    }
    if let Some(inj) = health.injury {
        let now = u64::from(inj.severity_at(t));
        let over = now.saturating_sub(u64::from(BLEEDS_ABOVE));
        add(u64::from(phys.injury_bleed) * over / u64::from(1000 - BLEEDS_ABOVE), DeathCause::Injury, Some(inj.event));
    }
    (loss, worst)
}

/// One harm to health in a tick: how much, the cause of death it would be,
/// and the event behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Harm {
    pub amount: u64,
    pub cause: DeathCause,
    pub event: Option<EventId>,
}

/// Symptoms act on the body; health lost to illness or a fresh injury can
/// kill. The cause of death is the largest harm of the tick: a need at its
/// limit (from metabolism) wins a tie.
fn symptoms(w: &mut WorldMut<'_>, id: EntityId, ev: &mut Events<'_>) {
    let t = w.state.tick;
    let c = w.env.config;
    let (catalog, phys) = (&c.catalog, &c.physiology);
    let asleep = matches!(w.state.activity.get(id), Some(Activity::Asleep { .. }));
    let need = w.scratch.need_harm.get(&id).copied();
    let state = &mut *w.state;
    let (Some(health), Some(body)) = (state.health.get(id), state.body.get_mut(id)) else { return };
    if health.illnesses.is_empty() && health.injury.is_none() {
        return;
    }
    let (mut energy, mut hunger, mut thirst) = (0u64, 0i64, 0i64);
    for ill in &health.illnesses {
        let Stage::Sick { severity, .. } = ill.stage else { continue };
        let Some(d) = catalog.disease(ill.disease) else { continue };
        let (s, sev) = (&d.symptoms, u64::from(severity));
        if !asleep {
            energy += u64::from(phys.energy_awake_per_tick) * u64::from(s.energy) * sev / 1_000_000;
        }
        hunger += i64::from(phys.hunger_per_tick) * (i64::from(s.hunger) - 1000) * sev as i64 / 1_000_000;
        thirst += i64::from(phys.thirst_per_tick) * (i64::from(s.thirst) - 1000) * sev as i64 / 1_000_000;
    }
    let (loss, worst) = harm(health, catalog, phys, t);
    body.energy = body.energy.saturating_sub(energy.min(u64::from(NEED_MAX)) as u32);
    body.hunger = (i64::from(body.hunger) + hunger).clamp(0, i64::from(NEED_MAX)) as u32;
    body.thirst = (i64::from(body.thirst) + thirst).clamp(0, i64::from(NEED_MAX)) as u32;
    body.health = body.health.saturating_sub(loss.min(u64::from(NEED_MAX)) as u32);
    if body.health == 0
        && let Some(worst) = worst
    {
        let cause = need.filter(|n| n.amount >= worst.amount).unwrap_or(worst);
        kill(w, id, cause.cause, cause.event, ev);
    }
}
