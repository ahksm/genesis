//! The starting band (preset "band"): who is in it, how they are related
//! and what their bodies carry over from before the world began.

use genesis_core::band::{BAND_SIZE, WEAN_DAYS, compose};
use genesis_core::*;
use genesis_pack::mvp;

fn band(seed: u64) -> WorldConfig {
    mvp(seed).with_preset(Preset::Band)
}

const Y: u64 = TICKS_PER_YEAR;

/// Checks one world's founders; returns (infants, children, adolescents,
/// adults, elders, nursing mothers, kin links, households).
fn check(w: &World) -> [usize; 8] {
    let s = w.state();
    let c = w.config();
    let life = &c.catalog.life;
    let n = c.agent_count as usize;
    assert_eq!(s.life.len(), n);
    let mut stages = [0usize; 5];
    let mut links = 0;
    let mut nursing = 0;
    for (id, l) in s.life.iter() {
        assert_eq!((l.born, l.generation), (0, 0));
        assert!(l.age_at_spawn >= TICKS_PER_DAY, "{id:?} is not born before the world");
        stages[l.stage(0, &life.stages).index()] += 1;
        for (parent, sex) in [(l.mother, Sex::Female), (l.father, Sex::Male)] {
            let Some(p) = parent else { continue };
            links += 1;
            let pl = s.life.get(p).expect("a parent in the band is alive");
            assert!(p < id, "parents come first");
            assert_eq!(pl.sex, sex);
            let gap = pl.age_at_spawn - l.age_at_spawn;
            let oldest = if sex == Sex::Female { 46 } else { 56 };
            assert!((16 * Y..oldest * Y).contains(&gap), "{p:?} was {} at the birth of {id:?}", gap / Y);
        }
        // Both parents of one child were a pair: they share a hearth if
        // the child is young.
        if let (Some(m), Some(f)) = (l.mother, l.father)
            && l.age_at_spawn < 16 * Y
        {
            assert_eq!(s.pos.get(m), s.pos.get(f));
        }
        let r = s.reproduction.get(id).unwrap();
        assert!(r.pregnancy.is_none());
        if let Some(&child) = r.nursing.first() {
            nursing += 1;
            assert_eq!(l.sex, Sex::Female);
            assert!(r.is_lactating());
            assert_eq!(r.nursing.len(), 1);
            assert_eq!(r.carrying, Some(child));
            assert_eq!(r.last_birth, Some(0));
            assert!(r.births >= 1);
            let cl = s.life.get(child).unwrap();
            assert_eq!(cl.mother, Some(id));
            assert!(cl.age_at_spawn < u64::from(WEAN_DAYS) * TICKS_PER_DAY);
            let cr = s.reproduction.get(child).unwrap();
            assert_eq!((cr.carried_by, cr.nursed, cr.weaned), (Some(id), Some((0, id)), false));
            assert_eq!(s.pos.get(child), s.pos.get(id));
        } else {
            assert!(!r.is_lactating() && r.carrying.is_none());
        }
        // Every child not yet weaned has its mother in the band, nursing it.
        if l.age_at_spawn < u64::from(WEAN_DAYS) * TICKS_PER_DAY {
            let m = l.mother.expect("an infant has its mother");
            assert_eq!(s.reproduction.get(m).unwrap().nursing, vec![id]);
        }
        if r.carried_by.is_none() && l.age_at_spawn < u64::from(life.solid_food_days) * TICKS_PER_DAY {
            panic!("{id:?} is too young to be left on the ground");
        }
    }
    let homes: std::collections::BTreeSet<(i32, i32)> = s.pos.iter().map(|(_, p)| (p.x, p.y)).collect();
    let [inf, ch, ado, adu, eld] = stages;
    [inf, ch, ado, adu, eld, nursing, links, homes.len()]
}

#[test]
fn a_band_is_a_valid_mixed_age_group_of_kin() {
    let mut totals = [0usize; 8];
    for seed in 1..=40 {
        let (w, events) = World::genesis(band(seed)).unwrap();
        assert_eq!(w.config().agent_count, BAND_SIZE);
        assert_eq!(events.iter().filter(|e| matches!(e.kind, EventKind::Spawned { .. })).count(), BAND_SIZE as usize);
        let counts = check(&w);
        // Young and old, women and men, kin and households in every band.
        assert!(counts[3] >= 4, "seed {seed}: {counts:?}");
        assert!(counts[0] + counts[1] + counts[2] >= 3, "seed {seed}: {counts:?}");
        assert!(counts[6] >= 4 && counts[7] >= 2, "seed {seed}: {counts:?}");
        for (t, c) in totals.iter_mut().zip(counts) {
            *t += c;
        }
    }
    // Over 40 bands: infants nursed, elders, several households.
    let [inf, _, _, _, eld, nursing, _, _] = totals;
    assert!(inf >= 40 && eld >= 40 && (40..=inf).contains(&nursing), "{totals:?}");
}

#[test]
fn a_band_comes_from_the_seed_alone() {
    let a = World::genesis(band(9)).unwrap().0;
    let b = World::genesis(band(9)).unwrap().0;
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(compose(a.config()), compose(b.config()));
    let other = World::genesis(band(10)).unwrap().0;
    assert_ne!(compose(a.config()), compose(other.config()));
    // Another branch salt, another band.
    let mut salted = band(9);
    salted.rng_salt = 1;
    assert_ne!(compose(a.config()), compose(&salted));
}

#[test]
fn bands_of_other_sizes_hold_their_count() {
    for n in [4, 12, 30, 60] {
        let mut c = band(3);
        c.agent_count = n;
        let w = World::genesis(c).unwrap().0;
        assert_eq!(w.state().life.len(), n as usize);
        check(&w);
    }
    let mut c = band(3);
    c.agent_count = 3;
    assert!(World::genesis(c).is_err());
}

/// The band lives through its first days without a brain's help: mothers
/// keep their milk while they nurse, and the world steps.
#[test]
fn a_band_runs() {
    let (mut w, _) = World::genesis(band(5)).unwrap();
    let mothers: Vec<(EntityId, EntityId)> =
        w.state().reproduction.iter().filter_map(|(id, r)| Some((id, *r.nursing.first()?))).collect();
    for _ in 0..2 * TICKS_PER_DAY {
        let tick = w.tick();
        let decisions =
            mothers.iter().map(|&(agent, child)| Decision { agent, action: Action::Nurse(child) }).collect();
        w.step(&TickInputs { tick, decisions, ..Default::default() }).unwrap();
    }
    for (m, _) in mothers {
        if let Some(r) = w.state().reproduction.get(m) {
            assert!(r.is_lactating());
        }
    }
}
