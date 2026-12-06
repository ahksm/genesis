//! Integer helpers of the signal grid: logarithms in decibels, adding
//! levels by energy, bearings. No floating point anywhere.

use super::params::Db10;
use crate::input::Dir;

/// log2(x) in Q16 fixed point (65536 is 1.0), for x ≥ 1; 0 for x = 0.
/// Exact to the last bit on every machine (repeated squaring of the
/// mantissa).
pub fn log2_q16(x: u64) -> i64 {
    if x == 0 {
        return 0;
    }
    let int = 63 - x.leading_zeros();
    // Mantissa in [1, 2) as Q32: [2^32, 2^33).
    let mut m: u128 = (u128::from(x) << 32) >> int;
    let mut frac: i64 = 0;
    for bit in (0..16).rev() {
        m = (m * m) >> 32;
        if m >= 1u128 << 33 {
            m >>= 1;
            frac |= 1 << bit;
        }
    }
    (i64::from(int) << 16) | frac
}

/// 20·log10(num/den) in tenths of a dB (a pressure or distance ratio).
/// 20·log10(2) = 6.0206 dB per doubling.
pub fn db20(num: u64, den: u64) -> Db10 {
    let d = log2_q16(num.max(1)) - log2_q16(den.max(1));
    // Tenths: d / 65536 · 60.206, rounded half away from zero.
    let scaled = d * 60_206;
    let q = 65_536 * 1_000;
    ((scaled + q / 2 * scaled.signum()) / q) as Db10
}

/// 10·log10(1 + 10^(−Δ/10)), hundredths of a dB, for Δ = 0, 1, …, 30 dB.
const ENERGY_ADD: [i32; 32] = [
    301, 254, 212, 176, 146, 119, 97, 79, 64, 51, 41, 33, 27, 21, 17, 14, 11, 9, 7, 5, 4, 3, 3, 2, 2, 1, 1, 1, 1, 1, 0,
    0,
];

/// Two incoherent sound levels added by energy: L = 10·log10(10^(a/10) +
/// 10^(b/10)). Equal levels give +3 dB; a level 30 dB below the other adds
/// nothing.
pub fn add_db(a: Db10, b: Db10) -> Db10 {
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    let d = hi - lo;
    if d >= 300 {
        return hi;
    }
    let (i, f) = ((d / 10) as usize, d % 10);
    let hundredths = ENERGY_ADD[i] + (ENERGY_ADD[i + 1] - ENERGY_ADD[i]) * f / 10;
    hi + (hundredths + 5) / 10
}

/// tan of 0..=45 degrees, ×10 000.
const TAN: [i64; 46] = [
    0, 175, 349, 524, 699, 875, 1051, 1228, 1405, 1584, 1763, 1944, 2126, 2309, 2493, 2679, 2867, 3057, 3249, 3443,
    3640, 3839, 4040, 4245, 4452, 4663, 4877, 5095, 5317, 5543, 5774, 6009, 6249, 6494, 6745, 7002, 7265, 7536, 7813,
    8098, 8391, 8693, 9004, 9325, 9657, 10000,
];

/// sin of 0..=90 degrees, ×10 000.
const SIN: [i32; 91] = [
    0, 175, 349, 523, 698, 872, 1045, 1219, 1392, 1564, 1736, 1908, 2079, 2250, 2419, 2588, 2756, 2924, 3090, 3256,
    3420, 3584, 3746, 3907, 4067, 4226, 4384, 4540, 4695, 4848, 5000, 5150, 5299, 5446, 5592, 5736, 5878, 6018, 6157,
    6293, 6428, 6561, 6691, 6820, 6947, 7071, 7193, 7314, 7431, 7547, 7660, 7771, 7880, 7986, 8090, 8192, 8290, 8387,
    8480, 8572, 8660, 8746, 8829, 8910, 8988, 9063, 9135, 9205, 9272, 9336, 9397, 9455, 9511, 9563, 9613, 9659, 9703,
    9744, 9781, 9816, 9848, 9877, 9903, 9925, 9945, 9962, 9976, 9986, 9994, 9998, 10000,
];

/// sin of whole degrees (any value), ×10 000.
pub fn sin_deg(deg: i32) -> i32 {
    let d = deg.rem_euclid(360);
    match d {
        0..=90 => SIN[d as usize],
        91..=180 => SIN[(180 - d) as usize],
        181..=270 => -SIN[(d - 180) as usize],
        _ => -SIN[(360 - d) as usize],
    }
}

/// cos of whole degrees, ×10 000.
pub fn cos_deg(deg: i32) -> i32 {
    sin_deg(deg + 90)
}

/// Bearing from the origin toward `(dx, dy)` in whole degrees clockwise
/// from north (north is smaller `y`), 0..360; `None` for (0, 0).
pub fn bearing(dx: i32, dy: i32) -> Option<u16> {
    if dx == 0 && dy == 0 {
        return None;
    }
    let (e, n) = (i64::from(dx), -i64::from(dy));
    let (ae, an) = (e.abs(), n.abs());
    let (small, big) = if ae <= an { (ae, an) } else { (an, ae) };
    let ratio = small * 10_000 / big;
    // Nearest whole degree whose tangent matches.
    let k = TAN.partition_point(|t| *t <= ratio).saturating_sub(1);
    let phi = if k < 45 && ratio - TAN[k] > TAN[k + 1] - ratio { k + 1 } else { k } as i64;
    // Angle from the north axis inside the quadrant.
    let a = if ae <= an { phi } else { 90 - phi };
    let deg = match (e >= 0, n >= 0) {
        (true, true) => a,
        (true, false) => 180 - a,
        (false, false) => 180 + a,
        (false, true) => 360 - a,
    };
    Some(deg.rem_euclid(360) as u16)
}

/// The nearest of the eight compass directions to a bearing.
pub fn dir_of(bearing: u16) -> Dir {
    Dir::ALL[usize::from((bearing % 360 + 22) / 45 % 8)]
}

/// Patches on the straight line from `a` to `b`, both ends included
/// (Bresenham), handed to `f` in order from `a`.
pub fn line(a: (i32, i32), b: (i32, i32), mut f: impl FnMut(i32, i32)) {
    let (mut x, mut y) = a;
    let dx = (b.0 - a.0).abs();
    let dy = -(b.1 - a.1).abs();
    let sx = if a.0 < b.0 { 1 } else { -1 };
    let sy = if a.1 < b.1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        f(x, y);
        if (x, y) == b {
            return;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log2_is_exact_on_powers_and_close_between() {
        for k in 0..60 {
            assert_eq!(log2_q16(1 << k), i64::from(k) << 16);
        }
        // log2(3) = 1.5849625 → 103872.6 in Q16.
        assert!((log2_q16(3) - 103_872).abs() <= 1, "{}", log2_q16(3));
        assert!((log2_q16(10) - 217_706).abs() <= 1, "{}", log2_q16(10));
    }

    #[test]
    fn decibels_of_ratios() {
        assert_eq!(db20(2, 1), 60);
        assert_eq!(db20(10, 1), 200);
        assert_eq!(db20(1, 10), -200);
        assert_eq!(db20(100, 1), 400);
        assert_eq!(db20(7, 7), 0);
    }

    #[test]
    fn levels_add_by_energy() {
        assert_eq!(add_db(600, 600), 630);
        assert_eq!(add_db(600, 500), 604);
        assert_eq!(add_db(500, 600), 604);
        assert_eq!(add_db(600, 200), 600);
        assert_eq!(add_db(600, 595), 628); // 0.5 dB apart: +2.76 dB
        assert_eq!(add_db(600, 550), 612); // 5 dB apart: +1.19 dB
    }

    #[test]
    fn bearings_and_directions() {
        assert_eq!(bearing(0, -1), Some(0));
        assert_eq!(bearing(1, 0), Some(90));
        assert_eq!(bearing(0, 1), Some(180));
        assert_eq!(bearing(-1, 0), Some(270));
        assert_eq!(bearing(1, -1), Some(45));
        assert_eq!(bearing(-3, -3), Some(315));
        assert_eq!(bearing(2, -1), Some(63)); // atan(2) = 63.43°
        assert_eq!(bearing(0, 0), None);
        assert_eq!(dir_of(0), Dir::N);
        assert_eq!(dir_of(44), Dir::NE);
        assert_eq!(dir_of(100), Dir::E);
        assert_eq!(dir_of(350), Dir::N);
        assert_eq!(dir_of(225), Dir::SW);
        assert_eq!((sin_deg(30), cos_deg(60), sin_deg(-90), cos_deg(180)), (5000, 5000, -10000, -10000));
    }

    #[test]
    fn lines_cover_both_ends() {
        let mut v = Vec::new();
        line((0, 0), (3, -1), |x, y| v.push((x, y)));
        assert_eq!(v.first(), Some(&(0, 0)));
        assert_eq!(v.last(), Some(&(3, -1)));
        assert_eq!(v.len(), 4);
    }
}
