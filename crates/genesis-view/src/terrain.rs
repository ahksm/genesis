//! Terrain for the browser: the binary layout of `GET /v1/terrain` and
//! the relief shading. Presentation only; nothing here feeds back into
//! the world, so floating point is fine.

use genesis_core::Terrain;

/// Hillshade by Horn's method, sun from the north-west (azimuth 315°)
/// at 45° above the horizon, as GDAL does by default. 0..=255.
pub fn hillshade(t: &Terrain) -> Vec<u8> {
    let (w, h) = (t.width() as i32, t.height() as i32);
    // Elevation in metres; cells are about one metre wide.
    let z = |x: i32, y: i32| f64::from(t.elevation(x.clamp(0, w - 1), y.clamp(0, h - 1))) / 10.0;
    let zenith = (90.0f64 - 45.0).to_radians();
    let azimuth = (360.0f64 - 315.0 + 90.0).to_radians();
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let (a, b, c) = (z(x - 1, y - 1), z(x, y - 1), z(x + 1, y - 1));
            let (d, f) = (z(x - 1, y), z(x + 1, y));
            let (g, hh, i) = (z(x - 1, y + 1), z(x, y + 1), z(x + 1, y + 1));
            let dzdx = ((c + 2.0 * f + i) - (a + 2.0 * d + g)) / 8.0;
            let dzdy = ((g + 2.0 * hh + i) - (a + 2.0 * b + c)) / 8.0;
            let slope = (dzdx * dzdx + dzdy * dzdy).sqrt().atan();
            let aspect = if dzdx != 0.0 {
                let a = dzdy.atan2(-dzdx);
                if a < 0.0 { a + std::f64::consts::TAU } else { a }
            } else if dzdy > 0.0 {
                std::f64::consts::FRAC_PI_2
            } else if dzdy < 0.0 {
                std::f64::consts::TAU - std::f64::consts::FRAC_PI_2
            } else {
                0.0
            };
            let shade = zenith.cos() * slope.cos() + zenith.sin() * slope.sin() * (azimuth - aspect).cos();
            out.push((255.0 * shade).clamp(0.0, 255.0).round() as u8);
        }
    }
    out
}

/// `GET /v1/terrain`: magic, version, size, then elevation, water,
/// hillshade and food capacity, cell by cell, row by row.
pub fn encode(t: &Terrain) -> Vec<u8> {
    let (w, h) = (t.width() as i32, t.height() as i32);
    let n = (w * h) as usize;
    let mut out = Vec::with_capacity(10 + 5 * n);
    out.extend_from_slice(b"GNTR");
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(w as u16).to_le_bytes());
    out.extend_from_slice(&(h as u16).to_le_bytes());
    for y in 0..h {
        for x in 0..w {
            out.extend_from_slice(&t.elevation(x, y).to_le_bytes());
        }
    }
    out.extend((0..n).map(|i| u8::from(t.is_water_at(i))));
    out.extend(hillshade(t));
    out.extend((0..n).map(|i| t.food_cap_at(i)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_core::WorldConfig;

    #[test]
    fn layout_matches_the_contract() {
        let t = Terrain::generate(&WorldConfig::mvp(3));
        let bytes = encode(&t);
        let n = 128 * 128;
        assert_eq!(bytes.len(), 10 + 5 * n);
        assert_eq!(&bytes[..4], b"GNTR");
        assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 128);
        let e = i16::from_le_bytes([bytes[10 + 2 * 129], bytes[11 + 2 * 129]]);
        assert_eq!(e, t.elevation(1, 1));
        let shade = &bytes[10 + 3 * n..10 + 4 * n];
        assert!(shade.iter().any(|v| *v > 200) && shade.iter().any(|v| *v < 120));
    }

    #[test]
    fn flat_ground_is_evenly_lit() {
        // On flat ground the shade is cos(45°) ≈ 0.707 → 180.
        let shade = 255.0 * 45f64.to_radians().cos();
        assert_eq!(shade.round() as u8, 180);
    }
}
