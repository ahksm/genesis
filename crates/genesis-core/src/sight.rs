//! Sight: what an agent's eyes catch from the patches and agents around it.
//!
//! The world's sight radius (cut by the light and illness, `sight_now`)
//! stays the outer bound. Inside it an agent sees a patch, another agent
//! or a smoke column only if
//! - a straight line from its eyes to the target clears the ground and
//!   the trees between them (line of sight over the heightmap, Bresenham
//!   over patches, the ray's height interpolated along the line); a
//!   forest blocks once the path through it under the canopy exceeds the
//!   depth one can see into a forest ([`FOREST_SIGHT_M`]); and
//! - the target is large enough at its distance to be caught by an eye of
//!   1 arcminute acuity: the Johnson criteria give how many resolved
//!   cycles across a target's critical dimension it takes to detect,
//!   recognise or identify it ([`range_cm`]). Moving agents are caught at
//!   the detection level, still ones only when their shape can be told
//!   from the bushes and stones around (recognition). The amount of food
//!   on a patch needs the food items themselves resolved; the species of
//!   a plant needs the plant identified.
//!
//! Everything is integer arithmetic. Every number has its source here and
//! in `docs/living-world.md` («Зрение»).

use crate::NO_SPECIES;
use crate::obs::CellObs;

// ---------------------------------------------------------------------------
// Numbers.

/// Eye height of a standing adult, dm. Mean adult stature is about 1.7 m
/// and the eyes are about 0.1 m below the top of the head
/// (anthropometry, e.g. NASA-STD-3000 / Pheasant «Bodyspace»: eye height
/// standing ≈ 93 % of stature). Children's eyes are lower in proportion
/// to body size.
pub const EYE_ADULT_DM: i32 = 16;
/// Eye height of a carried child, dm: on the hip or chest of an adult.
pub const EYE_CARRIED_DM: i32 = 12;
/// Lowest eye height (a small child sitting), dm.
pub const EYE_MIN_DM: i32 = 3;
/// Stature of a standing adult, dm (top of the head: the highest point
/// a line of sight can catch).
pub const STATURE_DM: i32 = 17;
/// Height of a lying body above the ground, dm.
pub const LYING_DM: i32 = 3;

/// Height of the forest canopy above the ground, dm. An estimate for the
/// mixed broadleaf woods and orchards of the catalog (canopy heights of
/// temperate forests are 15–30 m; hazel and wild apple 5–10 m). Only lines
/// passing below it are blocked by a forest patch.
pub const CANOPY_DM: i32 = 150;
/// Depth of forest one sees through, metres: the distance at which a free
/// line of sight inside a stand has a 50 % chance. Lang, Kuusk, Vennik et
/// al. 2021, «Horizontal visibility in forests», Remote Sensing 13:4455:
/// 25 m (laser scans) to 35 m (simulation) in a pine stand, 20–40 m in
/// birch with and without understory; human visibility in most
/// hemiboreal forests is under 100 m. The upper value of the birch stand
/// is taken.
pub const FOREST_SIGHT_M: i64 = 40;

/// Minimum angle of resolution of a normal eye in daylight, arcminutes
/// (Snellen 6/6: a letter of 5′ with strokes of 1′). One resolved cycle
/// (a dark and a light bar) takes twice this.
pub const ACUITY_ARCMIN: i64 = 1;
/// Arcminutes in a radian ×10 (3437.75′), for the small-angle range.
const ARCMIN_PER_RAD_X10: i64 = 34_377;

/// Johnson criteria (Johnson 1958, «Analysis of image forming systems»,
/// Image Intensifier Symposium, Fort Belvoir), cycles across the critical
/// dimension ×10 for a 50 % chance: detection 1.0, recognition 4.0,
/// identification 6.4.
pub const DETECT_X10: i64 = 10;
pub const RECOGNISE_X10: i64 = 40;
pub const IDENTIFY_X10: i64 = 64;

/// Critical dimension of a standing adult, cm: the size used for a human
/// target in the range performance of observation devices (a man of
/// 1.8 × 0.5 m taken as a target of 0.75 m; e.g. NATO STANAG 4347).
/// Children scale with body size.
pub const HUMAN_CM: i64 = 75;
/// Critical dimension of a lying adult seen from eye height, cm: its
/// height above the grass and foreshortened length (an estimate).
pub const LYING_CM: i64 = 40;
/// Critical dimension of a food item, cm: berries are 1 cm, nuts 2 cm,
/// apples, mushrooms and leaves of greens 5–7 cm. The amount of food on a
/// patch needs the items detected; 5 cm is taken for all.
pub const FOOD_ITEM_CM: i64 = 5;
/// Critical dimension of a plant, cm, for telling its species: a tree's
/// crown (5 m) and a bush, a stand of greens or grass (1 m).
pub const TREE_CM: i64 = 500;
pub const PLANT_CM: i64 = 100;

/// Range at which a target of critical dimension `size_cm` is caught at
/// the Johnson level `cycles_x10`, cm: each cycle takes 2 × 1′ at the eye,
/// so range = size / (cycles · 2′).
pub const fn range_cm(size_cm: i64, cycles_x10: i64) -> i64 {
    size_cm * ARCMIN_PER_RAD_X10 * 10 / (cycles_x10 * 2 * ACUITY_ARCMIN * 10)
}

/// Side of a patch, cm, and the distance from a patch's centre to its
/// edge (half the side): the path through one's own forest patch.
const PATCH_CM: i64 = crate::signal::params::PATCH_CM;
const HALF_PATCH_M: i64 = PATCH_CM / 200;

/// Distance between the centres of two patches `dx`, `dy` apart, cm,
/// with the same floor as the signal grid (the mean distance between two
/// points of one patch).
pub fn distance_cm(dx: i32, dy: i32) -> i64 {
    let (dx, dy) = (i64::from(dx), i64::from(dy));
    let d = ((dx * dx + dy * dy) as u128 * (PATCH_CM as u128).pow(2)).isqrt() as i64;
    d.max(crate::signal::params::NEAR_M * 100)
}

/// Whether the centres of two patches `dx`, `dy` apart are at most
/// `range_cm` apart ([`distance_cm`] without the root).
pub fn within(dx: i32, dy: i32, range_cm: i64) -> bool {
    let (dx, dy) = (i64::from(dx), i64::from(dy));
    let d2 = (dx * dx + dy * dy) * PATCH_CM * PATCH_CM;
    let floor = crate::signal::params::NEAR_M * 100;
    range_cm >= floor && d2 <= range_cm * range_cm
}

/// Eye height of an agent of `size` ‰ of an adult, dm.
pub fn eye_dm(size: u32, carried: bool) -> i32 {
    if carried {
        return EYE_CARRIED_DM;
    }
    (EYE_ADULT_DM * size.min(1000) as i32 / 1000).max(EYE_MIN_DM)
}

/// How another agent shows itself to eyes: the highest point of it and
/// how far it can be caught.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Highest point above its ground, dm.
    pub top_dm: i32,
    /// Range at which it is noticed now, cm.
    pub range_cm: i64,
}

impl Look {
    /// An agent of `size` ‰ of an adult, lying or standing, moving or
    /// still. A carried child shows as its carrier does.
    pub fn of(size: u32, lying: bool, moving: bool) -> Self {
        let size = i64::from(size.min(1000));
        let (top_dm, crit) = if lying {
            (LYING_DM, LYING_CM * size / 1000)
        } else {
            (STATURE_DM * size as i32 / 1000, HUMAN_CM * size / 1000)
        };
        let cycles = if moving { DETECT_X10 } else { RECOGNISE_X10 };
        Self { top_dm: top_dm.max(1), range_cm: range_cm(crit.max(1), cycles) }
    }
}

/// The ground under a line of sight: elevation (dm) and forest of a patch.
pub trait Terrain {
    fn ground(&mut self, x: i32, y: i32) -> (i32, bool);
}

impl<F: FnMut(i32, i32) -> (i32, bool)> Terrain for F {
    fn ground(&mut self, x: i32, y: i32) -> (i32, bool) {
        self(x, y)
    }
}

/// Whether eyes at `eye_abs_dm` (absolute height) on patch `from` see the
/// point `target_dm` above the ground of patch `to`.
///
/// The line runs from patch centre to patch centre (Bresenham); at each
/// patch between them the height of the ray is interpolated by the step
/// along the line. The ground of a patch blocks when it is higher than
/// the ray; a forest patch blocks the part of the ray below its canopy,
/// and the path under canopies (half a patch of one's own forest, then a
/// step's length per forest patch passed) may not exceed
/// [`FOREST_SIGHT_M`]. The target's own patch blocks nothing: what is
/// seen of it is its near side. The Earth's curvature is left out: it
/// hides 1 dm at 1.1 km.
pub fn line_clear(
    terrain: &mut impl Terrain,
    from: (i32, i32),
    eye_abs_dm: i32,
    to: (i32, i32),
    target_dm: i32,
) -> bool {
    let n = (to.0 - from.0).abs().max((to.1 - from.1).abs());
    if n <= 1 {
        return true;
    }
    let (_, own_forest) = terrain.ground(from.0, from.1);
    let (to_elev, _) = terrain.ground(to.0, to.1);
    let target_abs = i64::from(to_elev) + i64::from(target_dm);
    let eye = i64::from(eye_abs_dm);
    // Length of a step along the line, m (worked out at the first forest).
    let mut step_m = 0;
    let mut forest_m = if own_forest { HALF_PATCH_M } else { 0 };
    let mut i = 0i64;
    let mut clear = true;
    crate::signal::math::line(from, to, |x, y| {
        let k = i;
        i += 1;
        if !clear || k == 0 || (x, y) == to {
            return;
        }
        // Height of the ray over this patch, dm (rounded down).
        let ray = eye + (target_abs - eye) * k / i64::from(n);
        let (elev, forest) = terrain.ground(x, y);
        let elev = i64::from(elev);
        if elev > ray {
            clear = false;
        } else if forest && elev + i64::from(CANOPY_DM) > ray {
            if step_m == 0 {
                step_m = distance_cm(to.0 - from.0, to.1 - from.1) / 100 / i64::from(n);
            }
            forest_m += step_m;
            if forest_m > FOREST_SIGHT_M {
                clear = false;
            }
        }
    });
    clear
}

/// Patches within this Chebyshev distance are in sight in full, whatever
/// the size of what is on them: the world's actions reach the eight
/// patches beside an agent (drink, nurse, feed, carry, mate), so within
/// the minute of a tick the agent is as close to them as the action
/// takes it. Farther, the ranges below apply.
pub const BESIDE: i32 = 1;

/// Whether a patch `dx`, `dy` away is beside the agent ([`BESIDE`]).
pub fn beside(dx: i32, dy: i32) -> bool {
    dx.abs().max(dy.abs()) <= BESIDE
}

/// Ranges at which the details of a patch are caught, cm.
pub const FOOD_RANGE_CM: i64 = range_cm(FOOD_ITEM_CM, DETECT_X10);
pub const TREE_ID_RANGE_CM: i64 = range_cm(TREE_CM, IDENTIFY_X10);
pub const PLANT_ID_RANGE_CM: i64 = range_cm(PLANT_CM, IDENTIFY_X10);

/// What the eyes catch of the full square of patches of radius `r`
/// around the agent (row by row, the agent in the middle): the patches
/// whose ground is in sight, in the same order, with the details too far
/// to make out taken away (food: amount unknown, `food_seen` false;
/// species: [`NO_SPECIES`]). The patches beside the agent keep everything.
pub fn seen_cells(square: Vec<CellObs>, r: i32, eye_dm: i32) -> Vec<CellObs> {
    let w = 2 * r + 1;
    if square.len() != (w * w) as usize {
        return square;
    }
    let at = |dx: i32, dy: i32| ((dy + r) * w + dx + r) as usize;
    let own = square[at(0, 0)].elevation;
    let mut terrain = |x: i32, y: i32| {
        let c = &square[at(x, y)];
        (c.elevation, c.shade)
    };
    let mut keep = vec![false; square.len()];
    for dy in -r..=r {
        for dx in -r..=r {
            keep[at(dx, dy)] = line_clear(&mut terrain, (0, 0), own + eye_dm, (dx, dy), 0);
        }
    }
    square
        .into_iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(mut c, _)| {
            let (dx, dy) = (i32::from(c.dx), i32::from(c.dy));
            if beside(dx, dy) {
                return c;
            }
            if !within(dx, dy, FOOD_RANGE_CM) {
                c.food = 0;
                c.food_seen = false;
            }
            let id_range = if c.shade { TREE_ID_RANGE_CM } else { PLANT_ID_RANGE_CM };
            if !within(dx, dy, id_range) {
                c.species = NO_SPECIES;
            }
            c
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Smoke and fire.

/// Mean smoke on a patch (plume units) from which a column is seen. Units
/// are relative until the first emitter (fire) is wired; a sixteenth of
/// a steady plume ([`crate::signal::params::PUFF_FULL`]) is taken.
pub const SMOKE_SEEN: u32 = crate::signal::params::PUFF_FULL / 16;
/// Plume units that stand for a campfire of [`CAMPFIRE_F_MILLI`].
pub const SMOKE_UNITS_REF: u32 = crate::signal::params::PUFF_FULL;
/// Buoyancy flux of a campfire, thousandths of m⁴/s³: F = g·Q / (π·ρ·cp·T)
/// with a convective heat release Q ≈ 50 kW (a campfire), ρ·cp ≈ 1.2 kJ/(m³·K),
/// T ≈ 290 K → F ≈ 0.45 m⁴/s³ (Briggs 1975, «Plume rise predictions»,
/// in Lectures on Air Pollution and Environmental Impact Analyses, AMS).
pub const CAMPFIRE_F_MILLI: u64 = 450;
/// Distance downwind at which the height of the column is taken, m.
pub const SMOKE_RISE_AT_M: i64 = 100;
/// Highest column counted, dm (a large fire's plume reaches kilometres;
/// beyond this it does not change what is in sight within range).
pub const SMOKE_TOP_MAX_DM: i32 = 10_000;
/// How far a smoke column or a fire is looked for, patches (2.4 km). A
/// column of tens of metres is a large target (detected by the Johnson
/// criterion at several km); the plume does not reach farther than the
/// active area anyway.
pub const FAR_SIGHT: i32 = 32;
/// Light (‰ of a clear day) from which smoke is seen and below which a
/// fire's light stands out from far: the light at which the world's sight
/// radius is full (`sight_now`).
pub const DAYLIGHT: u16 = 300;
/// Height of the flames of a fire above the ground, dm (a campfire).
pub const FLAME_DM: i32 = 10;

/// Integer cube root.
fn icbrt(v: u64) -> u64 {
    let mut x = 0u64;
    let mut bit = 1u64 << 21;
    while bit > 0 {
        let t = x | bit;
        if t.checked_pow(3).is_some_and(|c| c <= v) {
            x = t;
        }
        bit >>= 1;
    }
    x
}

/// Height of a smoke column above its patch, dm, from the mean smoke there
/// and the wind (cm/s): the 2/3 law of buoyant plume rise (Briggs 1975):
/// Δh = 1.6 · F^(1/3) · x^(2/3) / u at x = [`SMOKE_RISE_AT_M`], with the
/// buoyancy flux F taken in proportion to the smoke and the wind at least
/// 1 m/s (in a calm the column stands up until it cools).
pub fn smoke_top_dm(units: u32, wind_cm_s: u32) -> i32 {
    let f_milli = CAMPFIRE_F_MILLI * u64::from(units) / u64::from(SMOKE_UNITS_REF);
    // F^(1/3) in thousandths.
    let f13 = icbrt(f_milli * 1_000_000);
    // x^(2/3) in hundredths.
    let x23 = icbrt((SMOKE_RISE_AT_M * SMOKE_RISE_AT_M) as u64 * 1_000_000);
    let u = u64::from(wind_cm_s.max(100));
    // 1.6 · F^(1/3) · x^(2/3) / u in dm: 1.6 · f13/1000 · x23/100 · 100/u · 10.
    let dm = 16 * f13 * x23 / (1000 * u);
    (dm as i32).min(SMOKE_TOP_MAX_DM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn johnson_ranges() {
        // A standing adult: detected at 1.29 km, recognised at 322 m.
        assert_eq!(range_cm(HUMAN_CM, DETECT_X10) / 100, 1289);
        assert_eq!(range_cm(HUMAN_CM, RECOGNISE_X10) / 100, 322);
        // Food items within about one patch, a bush's species within three.
        assert_eq!(FOOD_RANGE_CM / 100, 85);
        assert_eq!(PLANT_ID_RANGE_CM / 100, 268);
        const { assert!(TREE_ID_RANGE_CM > 16 * PATCH_CM) };
    }

    #[test]
    fn cube_roots() {
        assert_eq!(icbrt(0), 0);
        assert_eq!(icbrt(27), 3);
        assert_eq!(icbrt(26), 2);
        assert_eq!(icbrt(1_000_000_000), 1000);
    }

    #[test]
    fn a_campfire_column_rises_some_metres_and_less_in_wind() {
        let calm = smoke_top_dm(SMOKE_UNITS_REF, 0);
        let windy = smoke_top_dm(SMOKE_UNITS_REF, 300);
        // Δh = 1.6 · 0.766 · 21.5 / u: 26 m at 1 m/s, 8.8 m at 3 m/s.
        assert!((255..=270).contains(&calm), "{calm}");
        assert!((84..=92).contains(&windy), "{windy}");
        // Eight times the heat, twice the rise.
        assert!((smoke_top_dm(8 * SMOKE_UNITS_REF, 300) - 2 * windy).abs() <= 2);
    }

    fn flat(h: i32) -> impl FnMut(i32, i32) -> (i32, bool) {
        move |_, _| (h, false)
    }

    #[test]
    fn a_ridge_hides_what_is_behind_it() {
        let mut ridge = |x: i32, _y: i32| (if x == 2 { 100 } else { 0 }, false);
        assert!(line_clear(&mut ridge, (0, 0), 16, (2, 0), 0));
        assert!(!line_clear(&mut ridge, (0, 0), 16, (3, 0), 0));
        assert!(!line_clear(&mut ridge, (0, 0), 16, (4, 0), STATURE_DM));
        // From on top of the ridge everything is in sight.
        assert!(line_clear(&mut ridge, (2, 0), 116, (4, 0), 0));
        // Something tall behind the ridge shows above it: a smoke column.
        assert!(line_clear(&mut ridge, (0, 0), 16, (4, 0), 400));
        assert!(line_clear(&mut flat(0), (0, 0), 16, (4, 3), 0));
    }

    #[test]
    fn a_forest_hides_beyond_its_edge_but_not_from_above() {
        let mut wood = |x: i32, _y: i32| (0, (1..=2).contains(&x));
        assert!(line_clear(&mut wood, (0, 0), 16, (1, 0), 0), "the forest edge is seen");
        assert!(!line_clear(&mut wood, (0, 0), 16, (2, 0), 0), "75 m of forest is too deep");
        assert!(!line_clear(&mut wood, (0, 0), 16, (3, 0), 0));
        // From a hill over the canopy the far side is seen.
        let mut hill = |x: i32, _y: i32| (if x == 0 { 400 } else { 0 }, (1..=2).contains(&x));
        assert!(line_clear(&mut hill, (0, 0), 416, (6, 0), 0));
        // Standing in a forest one sees out to a clearing beside it but not
        // through another forest patch.
        let mut inside = |x: i32, _y: i32| (0, x == 0 || x == 2);
        assert!(line_clear(&mut inside, (0, 0), 16, (2, 0), 0));
        assert!(!line_clear(&mut inside, (0, 0), 16, (3, 0), 0));
    }

    #[test]
    fn small_and_still_things_are_seen_only_near() {
        let adult_walking = Look::of(1000, false, true);
        let adult_still = Look::of(1000, false, false);
        let infant_still = Look::of(300, false, false);
        let adult_lying = Look::of(1000, true, false);
        assert!(adult_walking.range_cm > 4 * PATCH_CM * 3 / 2);
        assert!(adult_still.range_cm > 4 * PATCH_CM && adult_still.range_cm < 5 * PATCH_CM);
        assert!(adult_lying.range_cm < 3 * PATCH_CM);
        assert!(infant_still.range_cm < 2 * PATCH_CM);
        assert_eq!((eye_dm(1000, false), eye_dm(500, false), eye_dm(100, false), eye_dm(100, true)), (16, 8, 3, 12));
    }
}
