//! Hormones (#66): the cycle and its fertile window, puberty that waits for
//! a fed body, lactational amenorrhoea, menopause, and the body deciding
//! who can mate.

use genesis_core::endocrine::{self, PUBERTY_DONE, WINDOW_PPM};
use genesis_core::rng::{Stream, Subsystem, stream};
use genesis_core::*;
use genesis_pack::mvp;

const DAY: u64 = TICKS_PER_DAY;
const YEAR: u64 = TICKS_PER_YEAR;

fn n() -> EndocrineNumbers {
    Physiology::default().endocrine
}

fn rng(k: u64) -> Stream {
    stream(7, 0, Subsystem::Endocrine, k, 0)
}

/// A grown woman, `since` days after menarche, in good condition.
fn woman(since: u32) -> Endocrine {
    Endocrine { balance: 900, puberty: PUBERTY_DONE, since_menarche: since, ..Endocrine::default() }
}

/// Lives one body `days` days at a fixed hunger; `f` sees it after each day.
#[allow(clippy::too_many_arguments)]
fn live(
    en: &mut Endocrine,
    r: &mut Stream,
    sex: Sex,
    age: &mut u64,
    hunger: u32,
    days: u64,
    repro: (bool, Option<Tick>),
    mut f: impl FnMut(&Endocrine, u64),
) {
    for _ in 0..days {
        *age += DAY;
        endocrine::day(en, r, (sex, *age), (hunger, 1000), repro, *age, &n());
        f(en, *age);
    }
}

#[test]
fn a_cycle_has_its_phases_and_a_fertile_window() {
    let mut en = woman(10 * 365);
    let (mut r, mut age) = (rng(1), 25 * YEAR);
    let man = endocrine::arrived(&mvp(1), EntityId(2), Sex::Male, 25 * YEAR, 0);
    let (mut starts, mut lengths, mut ovulatory) = (0, Vec::new(), 0);
    let (mut fertile_days, mut barren_days) = (0, 0);
    let (mut libido_follicular, mut libido_luteal) = (Vec::new(), Vec::new());
    live(&mut en, &mut r, Sex::Female, &mut age, 100_000, 3 * 365, (false, None), |en, age| {
        let c = en.cycle.expect("a grown, fed woman cycles");
        if c.day == 0 {
            starts += 1;
            lengths.push(c.length);
            ovulatory += u32::from(c.ovulatory);
        }
        let p = endocrine::conception_ppm(en, age, &man, &n());
        match c.window_day() {
            Some(i) => {
                fertile_days += 1;
                assert_eq!(p, u64::from(WINDOW_PPM[i]) * u64::from(c.luteal) / 1000, "{c:?}");
                assert!(c.ovulatory && c.day + 5 >= c.ovulation && c.day <= c.ovulation);
            }
            None => {
                barren_days += 1;
                assert_eq!(p, 0, "no conception outside the window: {c:?}");
            }
        }
        if c.ovulatory {
            let (e, pr) = endocrine::cycle_levels(&c);
            if c.day + 1 == c.ovulation {
                assert_eq!(e, 1000, "estradiol peaks the day before ovulation");
            }
            if c.day < c.ovulation {
                assert!(pr <= 50);
                libido_follicular.push(en.libido);
            } else if c.day == c.ovulation + (c.length - c.ovulation) / 2 {
                assert!(pr > 800, "progesterone peaks mid-luteal: {pr}");
                libido_luteal.push(en.libido);
            }
        }
    });
    // Mean length 17 + 12 = 29 days (Bull et al. 2019: 29.3), within the spread.
    assert!(starts > 30, "{starts}");
    assert!(lengths.iter().all(|l| (26..=32).contains(l)), "{lengths:?}");
    let mean = lengths.iter().map(|l| u32::from(*l)).sum::<u32>() * 10 / lengths.len() as u32;
    assert!((280..=300).contains(&mean), "{mean}");
    // Ten years after menarche every cycle of a fed woman is ovulatory: six fertile days each.
    assert_eq!(ovulatory, starts);
    assert!(fertile_days > 5 * (starts - 1) && barren_days > fertile_days);
    let avg = |v: &[u16]| v.iter().map(|x| u32::from(*x)).sum::<u32>() / v.len().max(1) as u32;
    assert!(avg(&libido_follicular) > 500 && avg(&libido_luteal) < 200, "{libido_follicular:?} {libido_luteal:?}");
}

#[test]
fn soon_after_menarche_few_cycles_are_ovulatory() {
    let share = |days| {
        let mut en = woman(days);
        let (mut r, mut age) = (rng(2), 15 * YEAR);
        let (mut cycles, mut ovulatory) = (0u32, 0u32);
        // Many cycles at the same gynaecological age: put it back each day.
        live(&mut en, &mut r, Sex::Female, &mut age, 100_000, 30 * 365, (false, None), |_, _| {});
        let _ = &mut en;
        let mut en = woman(days);
        for k in 0..20_000u64 {
            en.since_menarche = days;
            age += DAY;
            endocrine::day(&mut en, &mut r, (Sex::Female, age), (100_000, 1000), (false, None), k, &n());
            if let Some(c) = en.cycle
                && c.day == 0
            {
                cycles += 1;
                ovulatory += u32::from(c.ovulatory);
            }
        }
        ovulatory * 1000 / cycles
    };
    let (first, third, sixth) = (share(0), share(2 * 365), share(6 * 365));
    assert!((150..=250).contains(&first), "{first}");
    assert!((560..=700).contains(&third), "{third}");
    assert!(sixth > 950, "{sixth}");
}

/// Age at menarche of a girl who lives on a fixed hunger, years × 10.
fn menarche(hunger: u32, seed: u64) -> u64 {
    let mut en = endocrine::newborn(&n());
    let (mut r, mut age) = (rng(seed), 0);
    let mut at = None;
    live(&mut en, &mut r, Sex::Female, &mut age, hunger, 30 * 365, (false, None), |en, age| {
        if at.is_none() && en.puberty >= PUBERTY_DONE {
            at = Some(age);
        }
    });
    at.expect("menarche comes") * 10 / YEAR
}

#[test]
fn puberty_waits_for_a_fed_body() {
    // Well fed: about 12.6 years, as in well-fed populations.
    let fed = menarche(100_000, 3);
    assert!((120..=130).contains(&fed), "{fed}");
    // Lean, as foragers often are: later (Hadza 16.0, !Kung 16.6).
    let lean = menarche(450_000, 3);
    assert!((150..=175).contains(&lean), "{lean}");
    let starving = menarche(700_000, 3);
    assert!(starving > lean, "{starving} {lean}");
    // A boy goes through puberty a year later and makes sperm before it ends.
    let mut boy = endocrine::newborn(&n());
    let (mut r, mut age) = (rng(4), 0);
    let mut sperm = None;
    live(&mut boy, &mut r, Sex::Male, &mut age, 100_000, 20 * 365, (false, None), |en, age| {
        if sperm.is_none() && en.mature(Sex::Male, &n()) {
            sperm = Some(age * 10 / YEAR);
        }
    });
    assert!(matches!(sperm, Some(120..=136)), "{sperm:?}");
    assert!(boy.testosterone > 900 && boy.libido == boy.testosterone);
}

#[test]
fn illness_slows_puberty() {
    let mut well = endocrine::newborn(&n());
    let mut ill = endocrine::newborn(&n());
    let (mut r, mut age) = (rng(5), 10 * YEAR);
    for _ in 0..365 {
        age += DAY;
        endocrine::day(&mut well, &mut r, (Sex::Female, age), (100_000, 1000), (false, None), age, &n());
        endocrine::day(&mut ill, &mut r, (Sex::Female, age), (100_000, 300), (false, None), age, &n());
    }
    assert!(ill.puberty * 2 < well.puberty, "{} {}", ill.puberty, well.puberty);
}

/// Days after a birth until the first cycle, for a mother whose child
/// takes `suckling(day)` ‰ of its food from her milk, at `hunger`.
fn amenorrhoea(hunger: u32, suckling: impl Fn(u64) -> u32) -> u64 {
    let mut en = woman(5 * 365);
    en.balance = (1000 - hunger / 1000) as u16;
    en.cycle = None;
    let (mut r, mut t) = (rng(6), 0);
    let birth = t;
    for d in 0..4000 {
        en.suckling_today = suckling(d);
        t += DAY;
        endocrine::day(&mut en, &mut r, (Sex::Female, 25 * YEAR + t), (hunger, 1000), (false, Some(birth)), t, &n());
        if en.cycle.is_some() {
            return d + 1;
        }
    }
    panic!("no cycle");
}

/// Milk share of a child by its age in days (the base pack's curve: all
/// its food to half a year, 30 % at two years, none at three).
fn milk_curve(d: u64) -> u32 {
    let life = mvp(1).catalog.life;
    life.milk_share(d * DAY)
}

#[test]
fn nursing_holds_the_cycle_back_longer_in_a_lean_mother() {
    // Not nursing: cycles come back after the postpartum days.
    assert_eq!(amenorrhoea(100_000, |_| 0), u64::from(n().postpartum_days));
    // Nursing a child who lives on milk: well fed about 11 months (Toba
    // women 10.2), lean about 20 (Valeggia & Ellison 2009).
    let fed = amenorrhoea(100_000, milk_curve);
    let lean = amenorrhoea(550_000, milk_curve);
    assert!((300..=360).contains(&fed), "{fed}");
    assert!((560..=640).contains(&lean), "{lean}");
    // Weaned early: cycles come back soon after.
    let weaned = amenorrhoea(100_000, |d| if d < 90 { milk_curve(d) } else { 0 });
    assert!(weaned < 120, "{weaned}");
}

#[test]
fn a_pregnancy_and_menopause_stop_the_cycle() {
    let mut en = woman(5 * 365);
    let (mut r, mut age) = (rng(8), 30 * YEAR);
    live(&mut en, &mut r, Sex::Female, &mut age, 100_000, 40, (false, None), |_, _| {});
    assert!(en.cycle.is_some());
    live(&mut en, &mut r, Sex::Female, &mut age, 100_000, 1, (true, None), |_, _| {});
    assert_eq!((en.cycle, en.estradiol, en.progesterone), (None, 1000, 1000));
    let mut en = woman(30 * 365);
    let mut age = 49 * YEAR + 360 * DAY;
    live(&mut en, &mut r, Sex::Female, &mut age, 100_000, 10, (false, None), |_, _| {});
    assert!(en.menopause && en.cycle.is_none() && en.libido < 100);
    // The chance to conceive falls with age (Hawkes & Smith 2010).
    assert_eq!(endocrine::age_fertility(25 * YEAR), 1000);
    assert_eq!(endocrine::age_fertility(40 * YEAR), 400);
    assert_eq!(endocrine::age_fertility(47 * YEAR), 0);
    assert!(endocrine::age_fertility(42 * YEAR) < endocrine::age_fertility(38 * YEAR));
}

#[test]
fn lean_cycles_are_less_fertile() {
    let count = |hunger: u32| {
        let mut en = woman(10 * 365);
        en.balance = (1000 - hunger / 1000) as u16;
        let (mut r, mut age) = (rng(9), 25 * YEAR);
        let (mut cycles, mut ovulatory, mut luteal) = (0u32, 0u32, 0u32);
        live(&mut en, &mut r, Sex::Female, &mut age, hunger, 6 * 365, (false, None), |en, _| {
            if let Some(c) = en.cycle
                && c.day == 0
            {
                cycles += 1;
                ovulatory += u32::from(c.ovulatory);
                luteal = u32::from(c.luteal);
            }
        });
        (ovulatory * 1000 / cycles.max(1), luteal)
    };
    let (fed, fed_luteal) = count(100_000);
    let (thin, thin_luteal) = count(400_000);
    let (starving, _) = count(600_000);
    assert_eq!((fed, fed_luteal), (1000, 1000));
    assert!(thin < 800 && thin > 200 && thin_luteal < 900, "{thin} {thin_luteal}");
    assert_eq!(starving, 0);
}

fn calm(seed: u64, preset: Preset) -> WorldConfig {
    let mut c = mvp(seed).with_preset(preset);
    let p = &mut c.physiology;
    (p.hunger_per_tick, p.thirst_per_tick, p.energy_awake_per_tick, p.energy_rest_per_tick) = (0, 0, 0, 0);
    (p.hunger_per_cold, p.thirst_per_heat) = (0, 0);
    for d in &mut c.catalog.diseases {
        d.introduction_ppm = 0;
    }
    c
}

fn idle(w: &World) -> TickInputs {
    TickInputs { tick: w.tick(), ..Default::default() }
}

#[test]
fn founders_arrive_grown_and_children_are_not_ready() {
    let (w, _) = World::genesis(calm(1, Preset::Group)).unwrap();
    let s = w.state();
    for (id, l) in s.life.iter() {
        let en = &s.reproduction.get(id).unwrap().endocrine;
        assert!(en.mature(l.sex, &n()), "founders of 16 to 35 are past puberty");
        assert_eq!(en.since_menarche as u64, (l.age(0).saturating_sub(16 * YEAR)) / DAY);
        if l.sex == Sex::Female {
            assert!(en.cycle.is_some());
        }
        let o = w.observe(id).unwrap();
        assert_eq!((o.hormones.puberty, o.hormones.libido), (1000, en.libido));
    }
    // A child of 11 arrives part way through puberty: it cannot mate.
    let f = s.life.iter().find(|(_, l)| l.sex == Sex::Female).map(|(id, _)| id).unwrap();
    let pos = *s.pos.get(f).unwrap();
    let mut w = w;
    let cmd = WorldCommand::SpawnAgent { x: pos.x, y: pos.y, sex: Some(Sex::Male), age_years: Some(11) };
    let tick = w.tick();
    let events = w
        .step(&TickInputs { tick, commands: vec![CommandEnvelope { id: 1, command: cmd }], ..Default::default() })
        .unwrap();
    let boy = events.iter().find_map(|e| matches!(e.kind, EventKind::Spawned { .. }).then_some(e.agent)).flatten();
    let boy = boy.expect("added");
    let en = w.state().reproduction.get(boy).unwrap().endocrine.clone();
    assert!(en.puberty > 0 && !en.mature(Sex::Male, &n()) && en.libido == 0, "{en:?}");
    let decisions =
        vec![Decision { agent: f, action: Action::Mate(boy) }, Decision { agent: boy, action: Action::Mate(f) }];
    let tick = w.tick();
    let events = w.step(&TickInputs { tick, decisions, ..Default::default() }).unwrap();
    assert!(!events.iter().any(|e| matches!(e.kind, EventKind::Mated { .. })), "a body before puberty does not mate");
}

#[test]
fn hormones_are_deterministic_and_survive_a_reload() {
    let run = || {
        let (mut w, _) = World::genesis(calm(2, Preset::Group)).unwrap();
        let mut seen = Vec::new();
        while w.tick() < 70 * DAY {
            w.step(&idle(&w)).unwrap();
            if w.tick() % (5 * DAY) == 0 {
                let s = w.state();
                seen.push(s.reproduction.iter().map(|(_, r)| r.endocrine.clone()).collect::<Vec<_>>());
            }
        }
        (w, seen)
    };
    let (a, seen_a) = run();
    let (b, seen_b) = run();
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(seen_a, seen_b);
    // The cycles move: a woman's estradiol is not the same every five days.
    let women: Vec<usize> =
        a.state().life.iter().enumerate().filter(|(_, (_, l))| l.sex == Sex::Female).map(|(i, _)| i).collect();
    for i in women {
        let levels: std::collections::BTreeSet<u16> = seen_a.iter().map(|day| day[i].estradiol).collect();
        assert!(levels.len() > 3, "{levels:?}");
    }
    // A reloaded world goes on the same.
    let bytes = postcard::to_allocvec(a.state()).unwrap();
    let mut c = World::from_state(a.config().clone(), postcard::from_bytes(&bytes).unwrap()).unwrap();
    let mut a = a;
    for _ in 0..3 * DAY {
        let i = idle(&a);
        assert_eq!(a.step(&i).unwrap(), c.step(&i).unwrap());
    }
    assert_eq!(a.state_hash(), c.state_hash());
}

#[test]
fn a_mating_off_the_fertile_days_never_conceives() {
    let mut c = calm(3, Preset::Pair);
    c.physiology.endocrine.conception_scale = 10_000;
    let (w, _) = World::genesis(c).unwrap();
    let s = w.state();
    let by = |sex| s.life.iter().find(|(_, l)| l.sex == sex).map(|(id, _)| id).unwrap();
    let (f, m) = (by(Sex::Female), by(Sex::Male));
    let set = |w: &World, day: u8| {
        let mut state = w.state().clone();
        let en = &mut state.reproduction.get_mut(f).unwrap().endocrine;
        en.cycle = Some(Cycle { day, length: 29, ovulation: 16, ovulatory: true, luteal: 1000 });
        World::from_state(w.config().clone(), state).unwrap()
    };
    let mate = |w: &mut World| {
        let decisions =
            vec![Decision { agent: f, action: Action::Mate(m) }, Decision { agent: m, action: Action::Mate(f) }];
        let tick = w.tick();
        w.step(&TickInputs { tick, decisions, ..Default::default() }).unwrap()
    };
    let conceived = |e: &[Event]| e.iter().any(|e| matches!(e.kind, EventKind::Conceived { .. }));
    // Luteal days: mated, never conceived.
    let mut late = set(&w, 22);
    let events = mate(&mut late);
    assert!(events.iter().any(|e| matches!(e.kind, EventKind::Mated { .. })) && !conceived(&events));
    // The day before ovulation: conceived.
    let mut near = set(&w, 15);
    assert!(conceived(&mate(&mut near)));
}
