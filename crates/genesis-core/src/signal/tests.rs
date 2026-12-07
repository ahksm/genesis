//! Tests of the signal grid as a whole.

use super::*;
use crate::climate::WeatherKind;

fn open(_: Pos) -> Cover {
    Cover::default()
}

fn forest(_: Pos) -> Cover {
    Cover { forest: true, water: false }
}

fn air(temp: i32, wind: Wind) -> Air {
    Air { temp, humid: false, raining: false, storm: false, wind }
}

fn src(level: Db10, band: Band) -> SoundSource {
    SoundSource { emitter: 1, pos: Pos { x: 0, y: 0 }, level, band }
}

const STILL: Wind = Wind { from_deg: 270, speed_cm_s: 0 };

#[test]
fn sound_falls_six_db_per_doubling() {
    let a = air(100, STILL);
    let s = src(900, Band::Hz63);
    let at = |x| sound::level_at(&s, Pos { x, y: 0 }, &a, &mut open).unwrap();
    for (near, far) in [(1, 2), (2, 4), (4, 8), (8, 16)] {
        let drop = at(near) - at(far);
        // 6.02 dB of spreading plus a hair of absorption at 63 Hz.
        assert!((60..=61).contains(&drop), "{near}→{far}: {drop}");
    }
    // At 1 m reference: 75 m is 37.5 dB down.
    assert_eq!(at(1), 900 - 375);
}

#[test]
fn high_notes_fade_faster_in_air() {
    let a = air(100, STILL);
    let at = |band| sound::level_at(&src(900, band), Pos { x: 20, y: 0 }, &a, &mut open).unwrap();
    // 1.5 km: 8 kHz loses about 178 dB to the air (118 dB/km), 63 Hz almost none.
    assert!(at(Band::Hz63) - at(Band::Hz8k) > 1500);
    assert!(at(Band::Hz500) > at(Band::Hz2k));
}

#[test]
fn forest_attenuates_more_than_open_ground() {
    let a = air(150, STILL);
    let s = src(900, Band::Hz1k);
    let p = Pos { x: 6, y: 0 };
    let open_l = sound::level_at(&s, p, &a, &mut open).unwrap();
    let forest_l = sound::level_at(&s, p, &a, &mut forest).unwrap();
    // 200 m of foliage at 0.06 dB/m: 12 dB (ISO 9613-2 A.1, capped at 200 m).
    assert_eq!(open_l - forest_l, 120);
    // Half the path in forest still muffles, less.
    let mut half = |q: Pos| Cover { forest: q.x >= 3, water: false };
    let half_l = sound::level_at(&s, p, &a, &mut half).unwrap();
    assert!(forest_l <= half_l && half_l < open_l, "{forest_l} {half_l} {open_l}");
    // A short path: less than the cap.
    let near = sound::level_at(&s, Pos { x: 1, y: 0 }, &a, &mut open).unwrap()
        - sound::level_at(&s, Pos { x: 1, y: 0 }, &a, &mut forest).unwrap();
    assert!((1..120).contains(&near), "{near}");
}

#[test]
fn river_noise_masks_a_distant_shout() {
    let a = air(150, Wind { from_deg: 270, speed_cm_s: 300 });
    let shout = SoundSource { emitter: 7, pos: Pos { x: 0, y: 0 }, level: 900, band: Band::Hz500 };
    let listener = Pos { x: 6, y: 0 };
    // Dry open ground: heard, from the west.
    let heard = sound::heard_at(&[shout], listener, 0, &a, &mut open);
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].emitter, 7);
    assert_eq!(heard[0].dir, Some(Dir::W));
    assert_eq!(heard[0].bearing, Some(270));
    // Standing at the water: the same shout drowns.
    let mut river = |q: Pos| Cover { forest: false, water: q.x == 6 };
    let quiet = sound::background_at(listener, &a, &mut open);
    let loud = sound::background_at(listener, &a, &mut river);
    assert!(loud > quiet + 50, "water {loud} dry {quiet}");
    assert!(sound::heard_at(&[shout], listener, 0, &a, &mut river).is_empty());
    // The threshold of the ear works too.
    assert!(sound::heard_at(&[shout], listener, 500, &a, &mut open).is_empty());
}

#[test]
fn wind_and_rain_raise_the_background() {
    let calm = sound::background_at(Pos { x: 0, y: 0 }, &air(150, STILL), &mut open);
    let windy = sound::background_at(Pos { x: 0, y: 0 }, &air(150, Wind { from_deg: 0, speed_cm_s: 800 }), &mut open);
    let wood = sound::background_at(Pos { x: 0, y: 0 }, &air(150, Wind { from_deg: 0, speed_cm_s: 800 }), &mut forest);
    let rain = sound::background_at(Pos { x: 0, y: 0 }, &Air { raining: true, ..air(150, STILL) }, &mut open);
    assert!(calm < windy && windy < wood, "{calm} {windy} {wood}");
    assert!(rain >= 450);
}

#[test]
fn loudest_comes_first_and_levels_add_up() {
    let a = air(150, STILL);
    let p = Pos { x: 0, y: 0 };
    let near = SoundSource { emitter: 3, pos: Pos { x: 1, y: 1 }, level: 800, band: Band::Hz500 };
    let far = SoundSource { emitter: 2, pos: Pos { x: -5, y: 0 }, level: 800, band: Band::Hz500 };
    let heard = sound::heard_at(&[far, near], p, 0, &a, &mut open);
    assert_eq!(heard.iter().map(|h| h.emitter).collect::<Vec<_>>(), vec![3, 2]);
    let total = sound::total_at(&[far, near], p, &a, &mut open);
    assert!(total >= heard[0].level && total <= heard[0].level + 30);
    assert_eq!(total, sound::total_at(&[near, far], p, &a, &mut open), "order of emission does not matter");
}

#[test]
fn odour_moves_downwind_and_not_upwind() {
    let mut plume = Plume::default();
    let west = Wind { from_deg: 270, speed_cm_s: 250 }; // blows east, 2 patches a tick
    let rot = OdourKind::by_id("rot").unwrap();
    for _ in 0..15 {
        plume.add(Pos { x: 0, y: 0 }, rot, 100_000);
        plume.advance(west, |_| true);
    }
    let at = |x, y| plume.at(Pos { x, y }, rot);
    assert!(at(8, 0) > 1000, "downwind {}", at(8, 0));
    assert!(at(20, 0) > 0);
    // Upwind only what diffusion pushes against the wind: little, and none far.
    assert!(at(-2, 0) * 50 < at(2, 0), "upwind {} downwind {}", at(-2, 0), at(2, 0));
    assert_eq!(at(-8, 0), 0);
    // The plume is narrower than it is long.
    assert!(at(0, 6) * 10 < at(6, 0));
}

#[test]
fn odour_decays_and_vanishes() {
    let mut plume = Plume::default();
    let k = OdourKind::SMOKE;
    plume.add(Pos { x: 3, y: -4 }, k, 1_000_000);
    let calm = Wind::default();
    let mut last = plume.total(k);
    for _ in 0..30 {
        plume.advance(calm, |_| true);
        let now = plume.total(k);
        // Loss of 80 ‰ a tick, rounded down per patch: never more is kept.
        assert!(now <= last * 920 / 1000, "{now} after {last}");
        assert!(now < last);
        last = now;
    }
    for _ in 0..400 {
        plume.advance(calm, |_| true);
    }
    assert!(plume.is_empty(), "left {}", plume.total(k));
    // Flowers fade faster than rot.
    let (flower, rot) = (OdourKind::by_id("flower").unwrap(), OdourKind::by_id("rot").unwrap());
    let mut p = Plume::default();
    p.add(Pos { x: 0, y: 0 }, flower, 1_000_000);
    p.add(Pos { x: 0, y: 0 }, rot, 1_000_000);
    for _ in 0..10 {
        p.advance(calm, |_| true);
    }
    assert!(p.total(flower) < p.total(rot));
}

#[test]
fn odour_leaving_the_active_area_is_dropped() {
    let mut plume = Plume::default();
    let k = OdourKind::SMOKE;
    plume.add(Pos { x: 62, y: 10 }, k, 1_000_000);
    let only = ChunkPos { cy: 0, cx: 0 };
    for _ in 0..10 {
        plume.advance(Wind { from_deg: 270, speed_cm_s: 400 }, |c| c == only);
    }
    assert_eq!(plume.at(Pos { x: 64, y: 10 }, k), 0);
    assert_eq!(plume.at(Pos { x: 70, y: 10 }, k), 0);
}

#[test]
fn puffs_are_deterministic_per_seed_and_keep_the_mean() {
    let k = OdourKind::by_id("blood").unwrap();
    let p = Pos { x: -3, y: 9 };
    let mean = 400; // ≈ 10 % of the time there
    let draws = |seed| (0..2000u64).map(|t| plume::puff(seed, 0, t, p, k, mean)).collect::<Vec<_>>();
    let a = draws(11);
    assert_eq!(a, draws(11));
    assert_ne!(a, draws(12));
    let gaps = a.iter().filter(|v| **v == 0).count();
    assert!((1600..1900).contains(&gaps), "gaps {gaps}");
    let avg = a.iter().map(|v| u64::from(*v)).sum::<u64>() / a.len() as u64;
    assert!((300..=500).contains(&avg), "mean over time {avg}");
    // A strong plume is there all the time; no odour is never smelled.
    assert!((0..100u64).all(|t| plume::puff(11, 0, t, p, k, 10_000) == 10_000));
    assert!((0..100u64).all(|t| plume::puff(11, 0, t, p, k, 0) == 0));
    // A different kind on the same patch and tick puffs on its own.
    let other = OdourKind::by_id("animal").unwrap();
    assert_ne!(a, (0..2000u64).map(|t| plume::puff(11, 0, t, p, other, mean)).collect::<Vec<_>>());
}

fn now_at(tick: Tick, weather: WeatherKind) -> Now {
    Now { tick, day: 100, minute: (tick % 1440) as u16, weather, ..Now::default() }
}

#[test]
fn the_field_runs_ticks_and_answers_consumers() {
    let mut f = SignalField::new(5, 0);
    f.begin_tick(&now_at(0, WeatherKind::Clear), |_| true);
    assert!(f.is_quiet());
    assert!(f.wind().speed_cm_s > 0);
    let smoke = OdourKind::SMOKE;
    f.emit_odour(Pos { x: 0, y: 0 }, smoke, 50_000);
    f.emit_sound(SoundSource { emitter: 4, pos: Pos { x: 2, y: 0 }, level: 800, band: Band::Hz1k });
    f.emit_light(LightSource { emitter: 4, pos: Pos { x: 2, y: 0 }, candela: 100 });
    assert!(!f.is_quiet());
    assert!(f.sound_at(Pos { x: 0, y: 0 }, &mut open) > f.noise_at(Pos { x: 0, y: 0 }, &mut open));
    assert_eq!(f.loudest_sources_heard(Pos { x: 0, y: 0 }, 0, &mut open)[0].dir, Some(Dir::E));
    // 100 cd at 150 m: 100 / 150² lx = 4.4 mlx.
    assert_eq!(f.light_at(Pos { x: 0, y: 0 }), 4);
    assert_eq!(f.smoke_at(Pos { x: 0, y: 0 }), 50_000);
    assert_eq!(f.odour_sniff(Pos { x: 0, y: 0 }, smoke), 50_000);
    // Next tick: the sound and light are gone, the smoke has drifted.
    f.begin_tick(&now_at(1, WeatherKind::Clear), |_| true);
    assert!(f.sounds().is_empty());
    assert_eq!(f.light_at(Pos { x: 0, y: 0 }), 0);
    let total = f.plume().total(smoke);
    assert!(total > 0 && total < 50_000);
    assert!(f.odour_toward(Pos { x: 0, y: 0 }, smoke).is_some());
    assert!(f.upwind().is_some());
}

#[test]
fn an_idle_field_stays_idle() {
    let mut f = SignalField::new(1, 0);
    for t in 0..3000 {
        f.begin_tick(&now_at(t, WeatherKind::Rain), |_| true);
        assert!(f.is_quiet());
    }
    assert_eq!(f.tick(), 2999);
}
