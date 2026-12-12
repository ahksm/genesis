//! Interoception and the homeostatic drive of mind v1
//! (`docs/design/mind-v1.md`, 6.1; Keramati & Gutkin 2014).
//!
//! Each body variable `h_i` deviates from its set point by `d_i`, kept in
//! the units of the observation (0..=1 000 000 for a whole scale). The
//! drive is `D = Σ w_i · (d_i / 1000)^n / 1000^(n−1)` in *drive units*
//! (du), so that one need at full deviation and full weight (1000 ‰) is
//! 1 000 000 du whatever the exponent `n` (2 by default: larger
//! deviations dominate; 1: linear). The reward of a change of the body
//! is the reduction of the drive it causes, `r = D(h_t) − D(h_{t+1})`.
//! Everything is integer.

use super::numbers::V1Numbers;
use crate::Need;
use genesis_core::Observation;

/// Full scale of a deviation, in the units of the observation.
pub const FULL: i64 = 1_000_000;

/// The largest deviation the mind reckons with. The senses of thirst,
/// hunger and energy stop at the top of their scale, but the body's
/// deficit goes on growing there (and harms it): the mind adds what it
/// expects has accrued since the sense reached the top (see
/// [`beyond_the_top`]), up to twice the scale.
pub const MOST: i64 = 2 * FULL;

/// Deviations of the body variables from their set points, in the order
/// of [`Need::ALL`], each `0..=FULL`.
pub type Levels = [i64; 8];

pub fn idx(n: Need) -> usize {
    n as usize
}

/// What the body tells the mind: each variable's deviation from its set
/// point. Needs are the observation's own scale; temperatures are turned
/// into deviations by the set point of the core (raised by a fever) and
/// the comfort band of the skin.
pub fn interocept(obs: &Observation, n: &V1Numbers) -> Levels {
    let need = |v: u32| i64::from(v).min(FULL);
    let set = n.core_set_point + if obs.fever { n.fever_shift } else { 0 };
    let core = i64::from(obs.core_temp);
    let skin = i64::from(obs.felt_temp);
    let per_mille = |v: i64| (v * 1000).clamp(0, FULL);
    let heat = per_mille((core - set) * n.core_scale).max(per_mille((skin - n.skin_high) * n.skin_scale));
    let cold = per_mille((set - core) * n.core_scale).max(per_mille((n.skin_low - skin) * n.skin_scale));
    let mut l = [0; 8];
    l[idx(Need::Thirst)] = need(obs.thirst);
    l[idx(Need::Hunger)] = need(obs.hunger);
    l[idx(Need::Fatigue)] = FULL - need(obs.energy);
    l[idx(Need::Heat)] = heat;
    l[idx(Need::Cold)] = cold;
    l[idx(Need::Pain)] = i64::from(obs.pain).min(1000) * 1000;
    l[idx(Need::Malaise)] = i64::from(obs.malaise).min(1000) * 1000;
    l
}

/// Adds to the needs whose sense is at the top of its scale (thirst,
/// hunger, energy spent) the deficit it expects has accrued since: `excess`
/// holds it per need and grows by the learned `drift` each tick at the top
/// (by none for fatigue while asleep); below the top it is cleared.
pub fn beyond_the_top(l: &mut Levels, excess: &mut [i64; 3], drift: &Levels, asleep: bool) {
    for (k, need) in [Need::Thirst, Need::Hunger, Need::Fatigue].into_iter().enumerate() {
        let i = idx(need);
        if l[i] < FULL {
            excess[k] = 0;
            continue;
        }
        if !(asleep && need == Need::Fatigue) {
            excess[k] = (excess[k] + drift[i].max(0)).min(MOST - FULL);
        }
        l[i] = FULL + excess[k];
    }
}

/// The circadian process of the two-process model of sleep (Borbély 1982;
/// Daan, Beersma & Borbély 1984): the sleep pressure felt is the
/// homeostatic one (energy spent) shifted by a circadian signal of
/// amplitude `brain.v1.dark_sleepiness`, a tenth of the homeostatic range
/// in the model's parameters (Skeldon, Dijk & Derks 2014, after Daan et
/// al. 1984). It is opponent: in the dark the felt pressure is raised
/// (darkness releases melatonin, light suppresses it: Lewy et al. 1980), in
/// daylight it is lowered, because the circadian pacemaker actively keeps
/// a diurnal primate awake by day (Edgar, Dement & Fuller 1993: without it,
/// wake comes in bouts of minutes and the animal naps through the day).
/// The phase is read from the light seen, as the pacemaker is entrained by
/// it.
pub fn circadian(l: &mut Levels, dark: bool, n: &V1Numbers) {
    let i = idx(Need::Fatigue);
    let c = n.dark_sleepiness * 1000;
    l[i] = if dark { (l[i] + c).min(MOST) } else { (l[i] - c).max(0) };
}

/// The drive of one variable with weight `w` (‰) at deviation `x`.
pub fn term(w: i64, x: i64, exponent: u32) -> i64 {
    let x = x.clamp(0, MOST);
    match exponent {
        1 => w * x / 1000,
        // w · x² / 10⁹: at most 4000 · 4·10¹² / 10⁹, well inside i64.
        _ => w * (x * x / 1000) / 1_000_000,
    }
}

/// The whole drive.
pub fn drive(l: &Levels, n: &V1Numbers) -> i64 {
    l.iter().zip(n.weight).map(|(x, w)| term(w, *x, n.exponent)).sum()
}

/// The reward of going from `before` to `after`: the reduction of the drive.
pub fn reward(before: &Levels, after: &Levels, n: &V1Numbers) -> i64 {
    drive(before, n) - drive(after, n)
}

/// The variable whose weighted deviation is largest (the first on a tie).
pub fn dominant(l: &Levels, n: &V1Numbers) -> Need {
    let mut best = (Need::Thirst, -1);
    for need in Need::ALL {
        let t = term(n.weight[idx(need)], l[idx(need)], n.exponent);
        if t > best.1 {
            best = (need, t);
        }
    }
    best.0
}

/// A consummatory act on variable `need` that lowers it by `per_tick`
/// each tick, for at most `most` ticks, while the other variables grow by
/// `drift` per tick. It goes on while the next tick still lowers the drive
/// by more than the time cost (the marginal value theorem: Charnov 1976).
/// Returns the drive gained (net of the others' growth, before the time
/// cost) and the ticks it takes.
pub fn consume(l: &Levels, need: Need, per_tick: i64, most: i64, drift: &Levels, n: &V1Numbers) -> (i64, i64) {
    let i = idx(need);
    let (w, e) = (n.weight[i], n.exponent);
    let per_tick = per_tick.max(1);
    let x = l[i];
    // The level below which a tick gains less than it costs.
    let stop = match e {
        1 => {
            if term(w, per_tick, 1) > n.time_cost {
                0
            } else {
                x
            }
        }
        _ => {
            // w·g·(2x − g)/10⁹ > c  ⇔  x > (c·10⁹/(w·g) + g)/2.
            let wg = (w * per_tick).max(1);
            let c = i128::from(n.time_cost) * 1_000_000_000 / i128::from(wg);
            ((c + i128::from(per_tick)) / 2).min(i128::from(FULL)) as i64
        }
    };
    if x <= stop {
        return (0, 0);
    }
    let ticks = ((x - stop + per_tick - 1) / per_tick).min(most.max(0));
    if ticks == 0 {
        return (0, 0);
    }
    let mut after = *l;
    after[i] = (x - per_tick * ticks).max(0);
    for (j, a) in after.iter_mut().enumerate() {
        if j != i {
            *a = (*a + drift[j] * ticks).min(MOST);
        }
    }
    (drive(l, n) - drive(&after, n), ticks)
}

/// `v` delayed by `t` ticks: hyperbolic discounting, `v · H / (H + t)`.
pub fn discount(v: i64, t: i64, n: &V1Numbers) -> i64 {
    let h = n.discount_half.max(1);
    v * h / (h + t.max(0))
}

/// The levels after `t` ticks of drift.
pub fn drifted(l: &Levels, drift: &Levels, t: i64) -> Levels {
    let mut out = *l;
    for (x, d) in out.iter_mut().zip(drift) {
        *x = (*x + d * t.max(0)).min(MOST);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n() -> V1Numbers {
        V1Numbers::default()
    }

    fn levels(thirst: i64, hunger: i64) -> Levels {
        let mut l = [0; 8];
        l[idx(Need::Thirst)] = thirst;
        l[idx(Need::Hunger)] = hunger;
        l
    }

    #[test]
    fn one_need_at_full_deviation_is_a_million_with_either_exponent() {
        assert_eq!(term(1000, FULL, 2), 1_000_000);
        assert_eq!(term(1000, FULL, 1), 1_000_000);
        assert_eq!(term(1000, FULL / 2, 2), 250_000);
        assert_eq!(term(1000, FULL / 2, 1), 500_000);
        assert_eq!(term(500, 400_000, 2), 80_000);
        assert_eq!(term(1000, 0, 2), 0);
        // Beyond the top of the sense the drive goes on growing, up to
        // twice the scale; out of range is clamped.
        assert_eq!(term(1000, 2 * FULL, 2), 4_000_000);
        assert_eq!(term(1000, 3 * FULL, 2), 4_000_000);
        assert_eq!(term(1000, -5, 2), 0);
    }

    #[test]
    fn a_need_at_the_top_of_its_sense_goes_on_growing_in_the_mind() {
        let mut drift = [0; 8];
        drift[idx(Need::Hunger)] = 250;
        drift[idx(Need::Fatigue)] = 1000;
        let mut excess = [0; 3];
        let mut l = levels(500_000, FULL);
        l[idx(Need::Fatigue)] = FULL;
        for _ in 0..4 {
            let mut now = l;
            beyond_the_top(&mut now, &mut excess, &drift, true);
            assert_eq!(now[idx(Need::Thirst)], 500_000);
            // Asleep, the energy spent does not grow.
            assert_eq!(now[idx(Need::Fatigue)], FULL);
        }
        assert_eq!(excess, [0, 1000, 0]);
        let mut now = l;
        beyond_the_top(&mut now, &mut excess, &drift, false);
        assert_eq!((now[idx(Need::Hunger)], now[idx(Need::Fatigue)]), (FULL + 1250, FULL + 1000));
        // Below the top it is forgotten; the excess never passes the most.
        let mut low = levels(0, 900_000);
        beyond_the_top(&mut low, &mut excess, &drift, false);
        assert_eq!((low[idx(Need::Hunger)], excess[1]), (900_000, 0));
        let mut big = [0, 10_000_000, 0];
        let mut top = levels(0, FULL);
        beyond_the_top(&mut top, &mut big, &drift, false);
        assert_eq!(top[idx(Need::Hunger)], MOST);
    }

    #[test]
    fn the_reward_is_the_reduction_of_the_drive() {
        let n = n();
        let before = levels(400_000, 100_000);
        let after = levels(100_000, 100_000);
        // 0.4² − 0.1² of a million.
        assert_eq!(reward(&before, &after, &n), 160_000 - 10_000);
        assert_eq!(reward(&after, &before, &n), -150_000);
        assert_eq!(reward(&before, &before, &n), 0);
    }

    #[test]
    fn convexity_makes_the_larger_deviation_count_more() {
        let n = n();
        // The same relief is worth more on the more deviated need.
        let l = levels(600_000, 200_000);
        let thirst = reward(&l, &levels(500_000, 200_000), &n);
        let hunger = reward(&l, &levels(600_000, 100_000), &n);
        assert!(thirst > 3 * hunger, "{thirst} {hunger}");
        assert_eq!(dominant(&l, &n), Need::Thirst);
        // A linear drive does not prefer either.
        let lin = V1Numbers { exponent: 1, ..n };
        assert_eq!(reward(&l, &levels(500_000, 200_000), &lin), reward(&l, &levels(600_000, 100_000), &lin));
    }

    #[test]
    fn drinking_stops_where_a_tick_gains_less_than_it_costs() {
        let n = n();
        let none = [0; 8];
        // 10 % thirst, 100 000 a tick: one tick, all of it.
        let (gain, ticks) = consume(&levels(100_000, 0), Need::Thirst, 100_000, 100, &none, &n);
        assert_eq!((gain, ticks), (10_000, 1));
        // Below the stopping level (5.5 % with the defaults) it is not worth a tick.
        assert_eq!(consume(&levels(50_000, 0), Need::Thirst, 100_000, 100, &none, &n), (0, 0));
        // 60 %: six ticks, down to 0.
        let (gain, ticks) = consume(&levels(600_000, 0), Need::Thirst, 100_000, 100, &none, &n);
        assert_eq!((gain, ticks), (360_000, 6));
        // At most what there is (food units).
        let (_, ticks) = consume(&levels(0, 600_000), Need::Hunger, 10_000, 4, &none, &n);
        assert_eq!(ticks, 4);
    }

    #[test]
    fn the_others_grow_while_it_consumes() {
        let n = n();
        let mut drift = [0; 8];
        drift[idx(Need::Thirst)] = 1_000;
        // Sleep 2 000 a tick from 50 % fatigue while thirst grows.
        let mut l = levels(300_000, 0);
        l[idx(Need::Fatigue)] = 500_000;
        let (gain, ticks) = consume(&l, Need::Fatigue, 2_000, 1_000, &[0; 8], &n);
        let (thirsty, same) = consume(&l, Need::Fatigue, 2_000, 1_000, &drift, &n);
        assert_eq!(ticks, same);
        assert!(thirsty < gain);
    }

    #[test]
    fn a_fever_raises_the_set_point_and_the_skin_has_a_comfort_band() {
        let n = n();
        let mut obs = genesis_core::Observation {
            agent: genesis_core::EntityId(1),
            tick: 0,
            x: 0,
            y: 0,
            elevation: 0,
            hunger: 0,
            thirst: 0,
            energy: 1_000_000,
            health: 1_000_000,
            core_temp: 380,
            felt_temp: 200,
            wet: 0,
            light: 1000,
            asleep: false,
            hormones: Default::default(),
            hands: [None, None],
            pieces_here: Vec::new(),
            stocks_here: Vec::new(),
            placed_here: Vec::new(),
            deaths_seen: Vec::new(),
            malaise: 0,
            pain: 0,
            fever: false,
            nausea: 0,
            sex: genesis_core::Sex::Female,
            life_stage: genesis_core::LifeStage::Adult,
            size: 1000,
            pregnant: false,
            lactating: false,
            carrying: None,
            carried_by: None,
            nursed_by: None,
            fed: None,
            mated: false,
            temperament: genesis_core::Temperament::default(),
            cells: Vec::new(),
            others: Vec::new(),
            far: Vec::new(),
            heard: Vec::new(),
        };
        // One degree over 37.0: 10 × 40 ‰.
        assert_eq!(interocept(&obs, &n)[idx(Need::Heat)], 400_000);
        assert_eq!(interocept(&obs, &n)[idx(Need::Cold)], 0);
        // With a fever the set point is 38.5: the same core feels cold (chills).
        obs.fever = true;
        assert_eq!(interocept(&obs, &n)[idx(Need::Heat)], 0);
        assert_eq!(interocept(&obs, &n)[idx(Need::Cold)], 200_000);
        // Skin 33.0 °C: 5 °C over the band, 50 × 3 ‰; the core is normal.
        obs.fever = false;
        obs.core_temp = 370;
        obs.felt_temp = 330;
        assert_eq!(interocept(&obs, &n)[idx(Need::Heat)], 150_000);
        obs.felt_temp = 200;
        assert_eq!(interocept(&obs, &n), [0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn delay_discounts_hyperbolically() {
        let n = n();
        assert_eq!(discount(1000, 0, &n), 1000);
        assert_eq!(discount(1000, n.discount_half, &n), 500);
        assert_eq!(discount(1000, 3 * n.discount_half, &n), 250);
    }
}
