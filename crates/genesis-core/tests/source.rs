//! The procedural ground: purity of generation (the same chunk whatever
//! was generated before), no seams, the far sketch, the start window and
//! the cache of bases.

use genesis_core::chunk::{BASE_CACHE_EXTRA, BaseCache};
use genesis_core::terrain::{
    FlatSource, Patch, ProceduralSource, START_PIT, START_PITS, START_RINGS, START_SIDE, StartSearch, WATER_DIST_CAP,
    find_start, peak_units, source_of, start_windows,
};
use genesis_core::{
    CHUNK, CHUNK_CELLS, COARSE_NO_SPECIES, COARSE_WATER_FULL, Catalog, ChunkBase, ChunkPos, ChunkSource, CoarseTile,
    NO_SPECIES, ProcParams, TerrainSpec, WorldConfig,
};
use genesis_pack::mvp;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

fn source(seed: u64) -> ProceduralSource {
    ProceduralSource::new(seed, ProcParams::default())
}

fn at(cx: i32, cy: i32) -> ChunkPos {
    ChunkPos { cy, cx }
}

/// 200 chunk positions: eight 5 × 5 squares, around the origin, on both
/// sides of zero, far out and at the limit of the coordinates.
fn positions() -> Vec<ChunkPos> {
    let far = 1 << 18;
    let corners = [(-2, -2), (-9, 0), (0, -9), (7, 3), (-40, 25), (1000, -1000), (-far, -far), (far - 5, far - 5)];
    let mut out = Vec::new();
    for (cx, cy) in corners {
        for dy in 0..5 {
            for dx in 0..5 {
                out.push(at(cx + dx, cy + dy));
            }
        }
    }
    assert_eq!(out.len(), 200);
    assert_eq!(out.iter().collect::<std::collections::BTreeSet<_>>().len(), 200);
    assert!(out.iter().any(|p| p.cx < 0 && p.cy < 0) && out.iter().any(|p| p.cx < 0 && p.cy >= 0));
    out
}

/// Every byte of a base, in one buffer.
fn bytes(base: &ChunkBase) -> Vec<u8> {
    let mut out = Vec::with_capacity(CHUNK_CELLS * 9 + 8);
    out.extend(base.pos.cy.to_le_bytes());
    out.extend(base.pos.cx.to_le_bytes());
    out.extend(base.elevation.iter().flat_map(|v| v.to_le_bytes()));
    out.extend(base.basin.iter());
    out.extend(base.rugged.iter());
    out.extend(base.species.iter().flat_map(|v| v.to_le_bytes()));
    out.extend(base.richness.iter());
    out
}

fn digest(base: &ChunkBase) -> [u8; 32] {
    *blake3::hash(&bytes(base)).as_bytes()
}

/// Acceptance item 14, first part: a chunk is the same bytes generated
/// alone, after its neighbours and in reverse order, by any instance.
#[test]
fn a_chunk_is_the_same_whatever_was_generated_before() {
    let catalog = mvp(42).catalog;
    let positions = positions();

    // Alone: a new source for every chunk.
    let alone: BTreeMap<ChunkPos, [u8; 32]> =
        positions.iter().map(|p| (*p, digest(&source(42).generate(*p, &catalog)))).collect();
    assert_eq!(alone.len(), 200);

    // In order, on one instance: each chunk after its western and northern
    // neighbours. Then in reverse, on a boxed instance made from the spec:
    // each chunk after its eastern and southern neighbours.
    let one = source(42);
    for p in &positions {
        assert_eq!(digest(&one.generate(*p, &catalog)), alone[p], "{p:?} in order");
    }
    let other = source_of(&TerrainSpec::default(), 42);
    for p in positions.iter().rev() {
        assert_eq!(digest(&other.generate(*p, &catalog)), alone[p], "{p:?} in reverse order");
    }

    // After all eight neighbours, the far ones included.
    for p in positions.iter().step_by(9) {
        for dy in -1..=1 {
            for dx in -1..=1 {
                if (dx, dy) != (0, 0) {
                    one.generate(at(p.cx + dx, p.cy + dy), &catalog);
                }
            }
        }
        let base = one.generate(*p, &catalog);
        assert_eq!(digest(&base), alone[p], "{p:?} after its neighbours");
        // The same call twice gives equal planes, not only equal digests.
        assert_eq!(base, one.generate(*p, &catalog));
    }

    // Another seed or another number of the ground is other ground.
    let p = at(0, 0);
    assert_ne!(digest(&source(43).generate(p, &catalog)), alone[&at(0, 0)]);
    let rougher = ProceduralSource::new(42, ProcParams { rugged_permille: 1000, ..ProcParams::default() });
    assert_ne!(digest(&rougher.generate(p, &catalog)), alone[&p]);
}

/// Acceptance item 14, second part: the patches on a chunk's border equal
/// the patch computed on its own, so chunks meet without a seam.
#[test]
fn border_patches_equal_the_patch_computed_alone() {
    let catalog = mvp(7).catalog;
    let src = source(7);
    let mut plants = 0;
    let mut water = 0;
    for (n, pos) in positions().into_iter().enumerate() {
        let base = src.generate(pos, &catalog);
        assert_eq!(base.pos, pos);
        // The whole border of every eighth chunk; of the others the four
        // corners and four patches on each side.
        let whole = n % 8 == 0;
        let picked = |k: i32| k == 0 || k == CHUNK - 1 || [7, 22, 41, 58].contains(&((k + n as i32) % CHUNK));
        for ly in 0..CHUNK {
            for lx in 0..CHUNK {
                let (west_east, north_south) = (lx == 0 || lx == CHUNK - 1, ly == 0 || ly == CHUNK - 1);
                if !(west_east || north_south) {
                    continue;
                }
                // Where the patch is along its side.
                let along = if west_east { ly } else { lx };
                if !whole && !picked(along) {
                    continue;
                }
                let li = (ly * CHUNK + lx) as usize;
                let (x, y) = (pos.cx * CHUNK + lx, pos.cy * CHUNK + ly);
                let patch = src.cell_at(x, y, &catalog);
                assert_eq!(Patch::of(&base, li), patch, "chunk {pos:?}, patch ({x}, {y})");
                assert_eq!(patch.elevation, src.elevation_at(x, y));
                plants += usize::from(patch.species != NO_SPECIES);
                water += usize::from(patch.basin > 0);
            }
        }
    }
    // The comparison saw both land with plants and water.
    assert!(plants > 2000 && water > 100, "plants {plants}, water {water}");
}

/// Inside a chunk too: every patch of two chunks, one of them on both
/// sides of zero.
#[test]
fn every_patch_of_a_chunk_equals_the_patch_computed_alone() {
    let catalog = mvp(1).catalog;
    let src = source(1);
    for pos in [at(-1, -1), at(3, -2)] {
        let base = src.generate(pos, &catalog);
        for li in 0..CHUNK_CELLS {
            let (x, y) = (pos.cx * CHUNK + (li as i32 % CHUNK), pos.cy * CHUNK + (li as i32 / CHUNK));
            assert_eq!(Patch::of(&base, li), src.cell_at(x, y, &catalog), "chunk {pos:?}, patch ({x}, {y})");
        }
    }
}

/// What the planes of a generated chunk promise to the rules.
#[test]
fn the_ground_keeps_its_rules() {
    let catalog = mvp(1).catalog;
    let params = ProcParams::default();
    let src = source(1);
    let (mut basin, mut cells, mut far_from_water) = (0usize, 0usize, 0usize);
    let mut seen = vec![0usize; catalog.plants.len()];
    for cy in -3..3 {
        for cx in -3..3 {
            let base = src.generate(at(cx, cy), &catalog);
            for li in 0..CHUNK_CELLS {
                let p = Patch::of(&base, li);
                cells += 1;
                assert!((0..=1000).contains(&p.elevation));
                if p.elevation <= params.water_level_dm {
                    // Water: depth grows towards the bottom, nothing grows.
                    basin += 1;
                    assert_eq!(i32::from(p.basin), (params.water_level_dm - p.elevation + 1).min(255));
                    assert_eq!((p.species, p.richness), (NO_SPECIES, 0));
                } else {
                    assert_eq!(p.basin, 0);
                    // Grass takes every land patch left.
                    let species = catalog.plant(p.species).expect("land has a plant");
                    assert!(p.richness >= 1);
                    seen[usize::from(p.species)] += 1;
                    let _ = species;
                }
            }
            // A habitat by the water is kept: berries (1..=6 from water, or
            // in the forest band) never stand in the water.
            far_from_water += usize::from(base.basin.iter().all(|b| *b == 0));
        }
    }
    // About 8 % of the ground is basin; every species grows somewhere.
    assert!((4..=12).contains(&(basin * 100 / cells)), "basin {} %", basin * 100 / cells);
    assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
    let _ = far_from_water;
    assert_eq!(WATER_DIST_CAP, 16);
}

#[test]
fn rugged_is_the_drop_from_the_highest_neighbour() {
    let catalog = mvp(7).catalog;
    for permille in [600u16, 790, 1000] {
        let src = ProceduralSource::new(7, ProcParams { rugged_permille: permille, ..ProcParams::default() });
        let pos = at(-1, 0);
        let base = src.generate(pos, &catalog);
        let mut marked = 0;
        for li in 0..CHUNK_CELLS {
            let (x, y) = (pos.cx * CHUNK + (li as i32 % CHUNK), pos.cy * CHUNK + (li as i32 / CHUNK));
            let mut highest = i32::MIN;
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                highest = highest.max(src.elevation_at(x + dx, y + dy));
            }
            let below = (highest - base.elevation[li]).max(0);
            assert_eq!(i32::from(base.rugged[li]), (below * i32::from(permille) / 1000).min(255), "({x}, {y})");
            marked += usize::from(base.rugged[li] > 0);
        }
        assert!(marked > CHUNK_CELLS / 2);
    }
}

#[test]
fn the_sketch_is_the_relief_at_the_middle_of_every_block() {
    let catalog = mvp(1).catalog;
    let src = source(1);
    let level = ProcParams::default().water_level_dm;
    let mut wet = 0;
    for pos in [at(0, 0), at(-1, -1), at(-9, 4), at(1 << 18, -(1 << 18)), at(5, -3)] {
        let tile = src.sketch(pos, &catalog);
        let whole = CoarseTile::reduce(&src.generate(pos, &catalog));
        for (b, block) in tile.0.iter().enumerate() {
            let (x, y) = (pos.cx * CHUNK + (b as i32 % 8) * 8 + 4, pos.cy * CHUNK + (b as i32 / 8) * 8 + 4);
            let e = src.elevation_at(x, y);
            assert_eq!(i32::from(block.elevation_m), e.div_euclid(10), "{pos:?} block {b}");
            assert_eq!(block.water, if e <= level { COARSE_WATER_FULL } else { 0 });
            assert_eq!(block.species, COARSE_NO_SPECIES);
            // Near the mean of the block's 64 patches: within 4 m.
            assert!((i32::from(block.elevation_m) - i32::from(whole.0[b].elevation_m)).abs() <= 4, "{pos:?} block {b}");
            wet += usize::from(block.water > 0);
        }
        assert_eq!(tile, src.sketch(pos, &catalog));
    }
    assert!(wet > 0);
}

fn config(seed: u64) -> WorldConfig {
    mvp(seed)
}

#[test]
fn the_start_window_is_found_again_and_keeps_its_bands() {
    let cfg = config(1);
    let src = source(1);
    let start = find_start(&src, &cfg);
    assert_eq!(start, find_start(&source(1), &cfg));
    assert!((0..=START_RINGS).contains(&start.ring));
    assert!(start_windows().contains(&(start.ring, start.chunk)));
    assert_eq!(start.origin().x, start.chunk.cx * CHUNK);
    assert_eq!(START_SIDE, 128);

    // The measures are those of the window's four chunks, counted here.
    let search = StartSearch::new(&src, &cfg);
    let (mut basin, mut deep, mut pits, mut food) = (0u32, 0u32, 0u32, 0u64);
    let mut richness = vec![0u64; cfg.catalog.plants.len()];
    let poisonous: Vec<u16> = cfg.catalog.diseases.iter().flat_map(|d| d.food.iter().map(|f| f.species)).collect();
    for dy in 0..2 {
        for dx in 0..2 {
            let base = src.generate(at(start.chunk.cx + dx, start.chunk.cy + dy), &cfg.catalog);
            for li in 0..CHUNK_CELLS {
                basin += u32::from(base.basin[li] > 0);
                deep += u32::from(base.basin[li] > search.deepest_drop());
                pits += u32::from(base.basin[li] > START_PIT);
                if let Some(p) = cfg.catalog.plant(base.species[li]) {
                    richness[usize::from(base.species[li])] += u64::from(base.richness[li]);
                    if !poisonous.contains(&base.species[li]) {
                        food += u64::from(peak_units(p, base.richness[li]));
                    }
                }
            }
        }
    }
    let m = &start.measures;
    assert_eq!((m.basin, m.deep, m.pits, m.peak_food, &m.richness), (basin, deep, pits, food, &richness));
    assert!(search.deepest_drop() > 0);
    assert_eq!(start.verdict, search.judge(m));
    if start.verdict.accepted() {
        assert_eq!(start.verdict.miss, 0);
        assert!((4 * 16_384..=14 * 16_384).contains(&(basin * 100)));
        assert!(m.shore_land >= 50);
        assert!((59_000..=68_000).contains(&food));
        assert!(deep * 100 >= 30 * basin);
        assert!(u64::from(pits) <= START_PITS);
        for (p, sum) in cfg.catalog.plants.iter().zip(&richness) {
            if let Some(total) = p.placement.richness_total {
                assert!((75 * u64::from(total)..=125 * u64::from(total)).contains(&(sum * 100)), "{}", p.id);
            }
        }
    } else {
        assert!(start.verdict.miss > 0);
    }
}

/// The six seeds of the long audits: where each starts. The band on deep
/// hollows (lead's decision of 28.11.2026) moves seeds 7 and 3 off their
/// broken first windows and leaves the other four where they were; seed 3
/// has no other window within ring 3, so four of the six start within
/// ring 3 (five before the band).
#[test]
fn the_start_window_is_near_the_origin_on_the_audit_seeds() {
    let mut near = 0;
    for (seed, ring, (cx, cy)) in
        [(1, 4, (-3, 3)), (7, 3, (-3, -4)), (42, 3, (-1, 2)), (2, 3, (-4, -1)), (3, 5, (3, 4)), (4, 2, (-1, -3))]
    {
        let cfg = config(seed);
        let start = find_start(&source(seed), &cfg);
        assert!(start.verdict.accepted(), "seed {seed}: no window qualifies, miss {}", start.verdict.miss);
        assert_eq!((start.ring, start.chunk), (ring, at(cx, cy)), "seed {seed}");
        assert!(u64::from(start.measures.pits) <= START_PITS);
        near += usize::from(start.ring <= 3);
    }
    assert_eq!(near, 4);
}

/// The band on deep hollows only skips windows: the first window that
/// keeps the other bands is taken whenever it keeps this one too, and
/// otherwise the next one in the same order that keeps them all.
#[test]
fn the_band_on_deep_hollows_skips_broken_windows_in_the_same_order() {
    for seed in [1, 7, 42, 2, 3, 4] {
        let cfg = config(seed);
        let src = source(seed);
        let mut search = StartSearch::new(&src, &cfg);
        let mut skipped = 0;
        let mut found = None;
        for (ring, chunk) in start_windows() {
            let m = search.measure(chunk);
            let v = search.judge(&m);
            assert_eq!(v.pits, u64::from(m.pits) <= START_PITS);
            assert_eq!(v.accepted(), v.before_pits() && v.pits);
            if v.accepted() {
                found = Some((ring, chunk));
                break;
            }
            skipped += usize::from(v.before_pits());
        }
        let start = find_start(&src, &cfg);
        assert_eq!(found, Some((start.ring, start.chunk)), "seed {seed}");
        // Seeds 7 and 3 skip one or two broken windows, the others none.
        assert_eq!(skipped, [(7, 1), (3, 2)].iter().find(|(s, _)| *s == seed).map_or(0, |(_, n)| *n), "seed {seed}");
    }
}

/// The numbers `genesis bench --calibrate-terrain` fits, on a sample small
/// enough for a test (512 × 512 patches, one seed): loose bands.
#[test]
fn water_and_richness_are_near_their_targets() {
    let catalog = mvp(7).catalog;
    let src = source(7);
    let cells = 64 * CHUNK_CELLS as u64;
    let mut basin = 0u64;
    let mut richness = vec![0u64; catalog.plants.len()];
    for cy in -4..4 {
        for cx in -4..4 {
            let base = src.generate(at(cx, cy), &catalog);
            for li in 0..CHUNK_CELLS {
                basin += u64::from(base.basin[li] > 0);
                if base.species[li] != NO_SPECIES {
                    richness[usize::from(base.species[li])] += u64::from(base.richness[li]);
                }
            }
        }
    }
    // 8 % of the ground on average; this sample has 7.26 %.
    assert!((6 * cells..=10 * cells).contains(&(basin * 100)), "basin {basin} of {cells}");
    for (p, sum) in catalog.plants.iter().zip(&richness) {
        let Some(total) = p.placement.richness_total.map(u64::from) else { continue };
        let per_map = sum * 16_384 / cells;
        // Within 25 % of the target per 16 384 patches on this sample
        // (within 2 % on the 32 × 32 chunks of the calibration).
        assert!((75 * total..=125 * total).contains(&(per_map * 100)), "{}: {per_map} of {total}", p.id);
    }
}

#[test]
fn a_flat_source_is_the_ground_its_function_gives() {
    let catalog = mvp(1).catalog;
    let flat: Box<dyn ChunkSource> = Box::new(FlatSource::new(420));
    for pos in [at(0, 0), at(-3, 5)] {
        let base = flat.generate(pos, &catalog);
        assert_eq!(base.pos, pos);
        assert!((0..CHUNK_CELLS).all(|li| Patch::of(&base, li) == Patch::land(420)));
        assert!(flat.sketch(pos, &catalog).0.iter().all(|b| (b.elevation_m, b.water, b.species) == (42, 0, 255)));
    }
    // A pond west of zero, berries east of it, a ledge at x = 40.
    let ground = FlatSource::with(|x, y| {
        if (-6..0).contains(&x) && (0..4).contains(&y) {
            Patch::water(289, 12)
        } else if x >= 40 {
            Patch { rugged: 35, ..Patch::land(360) }
        } else {
            Patch::land(400).with_plant(0, 200)
        }
    });
    let west = ground.generate(at(-1, 0), &catalog);
    let east = ground.generate(at(0, 0), &catalog);
    let li = |x: i32, y: i32| (y * CHUNK + x.rem_euclid(CHUNK)) as usize;
    assert_eq!(
        Patch::of(&west, li(-6, 3)),
        Patch { elevation: 289, basin: 12, rugged: 0, species: NO_SPECIES, richness: 0 }
    );
    assert_eq!(Patch::of(&west, li(-7, 3)), Patch::land(400).with_plant(0, 200));
    assert_eq!(Patch::of(&west, li(-1, 4)).basin, 0);
    assert_eq!(Patch::of(&east, li(0, 0)), Patch::land(400).with_plant(0, 200));
    assert_eq!(
        Patch::of(&east, li(40, 63)),
        Patch { elevation: 360, basin: 0, rugged: 35, species: NO_SPECIES, richness: 0 }
    );
    assert_eq!(west, ground.generate(at(-1, 0), &catalog));
    // A basin patch always holds some water at the wettest level.
    assert_eq!(Patch::water(300, 0).basin, 1);
}

/// Dry flat ground with one plant, and how many chunks were asked for.
struct Flat {
    spec: TerrainSpec,
    made: AtomicUsize,
}

impl Flat {
    fn new() -> Self {
        Self { spec: TerrainSpec::default(), made: AtomicUsize::new(0) }
    }

    fn made(&self) -> usize {
        self.made.load(Ordering::Relaxed)
    }
}

impl ChunkSource for Flat {
    fn spec(&self) -> &TerrainSpec {
        &self.spec
    }

    fn generate(&self, pos: ChunkPos, _: &Catalog) -> ChunkBase {
        self.made.fetch_add(1, Ordering::Relaxed);
        ChunkBase {
            pos,
            elevation: vec![400 + pos.cx; CHUNK_CELLS].into(),
            basin: vec![0; CHUNK_CELLS].into(),
            rugged: vec![0; CHUNK_CELLS].into(),
            species: vec![0; CHUNK_CELLS].into(),
            richness: vec![9; CHUNK_CELLS].into(),
        }
    }
}

#[test]
fn ground_that_fits_no_band_starts_at_the_origin_and_says_so() {
    let cfg = config(1);
    let flat = Flat::new();
    let start = find_start(&flat, &cfg);
    // No water anywhere: every window misses alike, the first one wins.
    assert!(!start.verdict.accepted());
    assert!(!start.verdict.water && !start.verdict.shore && !start.verdict.food && !start.verdict.richness);
    assert!(start.verdict.miss > 0);
    assert_eq!((start.ring, start.chunk), (0, at(-1, -1)));
    assert_eq!(start.measures.basin, 0);
    // Every chunk of the 13 × 13 windows was looked at once.
    assert_eq!(flat.made(), 14 * 14);
}

#[test]
fn the_cache_keeps_active_bases_and_drops_the_least_recently_used() {
    let catalog = mvp(1).catalog;
    let flat = Flat::new();
    let mut cache = BaseCache::new(3);
    assert_eq!(BaseCache::default().extra(), BASE_CACHE_EXTRA);
    assert!(cache.is_empty());

    // Two active chunks, then five others at ticks 1..=5.
    cache.set_active([at(0, 0), at(1, 0)], 0, &flat, &catalog);
    assert_eq!((cache.len(), cache.active_len(), flat.made()), (2, 2, 2));
    let mut handles = Vec::new();
    for k in 1..=5 {
        handles.push((k, cache.load(at(10 + k, 0), k as u64, &flat, &catalog)));
    }
    // Nothing is dropped before the step is over: every handle is good.
    assert_eq!(cache.len(), 7);
    for (k, slot) in &handles {
        assert_eq!(cache.base(*slot).pos, at(10 + k, 0));
        assert_eq!(cache.base(*slot).elevation[0], 400 + 10 + k);
    }
    cache.trim();
    // Three others stay: the most recently used ones. The active stay.
    assert_eq!((cache.len(), cache.active_len()), (5, 2));
    assert_eq!(cache.positions().collect::<Vec<_>>(), [at(0, 0), at(1, 0), at(13, 0), at(14, 0), at(15, 0)]);
    assert!(cache.is_active(at(1, 0)) && !cache.is_active(at(13, 0)) && !cache.is_active(at(99, 0)));

    // A held base is not generated again, and using it keeps it.
    let made = flat.made();
    let slot = cache.load(at(13, 0), 9, &flat, &catalog);
    assert_eq!(Some(slot), cache.slot(at(13, 0)));
    assert_eq!(flat.made(), made);
    cache.load(at(20, 0), 10, &flat, &catalog);
    cache.trim();
    assert_eq!(cache.positions().collect::<Vec<_>>(), [at(0, 0), at(1, 0), at(13, 0), at(15, 0), at(20, 0)]);
    assert!(cache.get(at(14, 0)).is_none());
    assert_eq!(cache.get(at(20, 0)).unwrap().pos, at(20, 0));

    // The active set moves: the chunk left behind is an ordinary one, used
    // now, and the oldest of the others goes.
    cache.set_active([at(1, 0), at(2, 0)], 11, &flat, &catalog);
    assert_eq!((cache.len(), cache.active_len()), (5, 2));
    assert_eq!(cache.positions().collect::<Vec<_>>(), [at(0, 0), at(1, 0), at(2, 0), at(13, 0), at(20, 0)]);
    assert!(!cache.is_active(at(0, 0)) && cache.is_active(at(2, 0)));

    // Among bases used at the same tick the lowest position goes first.
    let mut even = BaseCache::new(1);
    for cx in [5, 3, 4] {
        even.load(at(cx, 0), 7, &flat, &catalog);
    }
    even.trim();
    assert_eq!(even.positions().collect::<Vec<_>>(), [at(5, 0)]);
}

#[test]
fn a_cache_without_extra_slots_holds_the_active_chunks_only() {
    let catalog = mvp(1).catalog;
    let flat = Flat::new();
    let mut cache = BaseCache::new(0);
    cache.set_active([at(0, 0)], 0, &flat, &catalog);
    let slot = cache.load(at(5, 5), 1, &flat, &catalog);
    assert_eq!(cache.base(slot).pos, at(5, 5));
    cache.trim();
    assert_eq!(cache.positions().collect::<Vec<_>>(), [at(0, 0)]);
    // Asked again, the ground is made again, and it is the same ground.
    let again = cache.load(at(5, 5), 2, &flat, &catalog);
    assert_eq!(*cache.base(again), flat.generate(at(5, 5), &catalog));
    cache.set_active([], 3, &flat, &catalog);
    assert!(cache.is_empty());
    assert_eq!(cache.active_len(), 0);
}

#[test]
fn a_cached_base_keeps_its_settle_mark_until_it_is_dropped() {
    let catalog = mvp(1).catalog;
    let flat = Flat::new();
    let mut cache = BaseCache::new(1);
    cache.set_active([at(0, 0)], 0, &flat, &catalog);
    assert_eq!(cache.settled_through(at(0, 0)), None);
    cache.set_settled_through(at(0, 0), 120);
    // Not held: nothing to remember.
    cache.set_settled_through(at(7, 7), 120);
    assert_eq!(cache.settled_through(at(7, 7)), None);

    // The chunk falls asleep and wakes: the mark is still there.
    cache.set_active([], 200, &flat, &catalog);
    assert_eq!(cache.settled_through(at(0, 0)), Some(120));
    cache.set_active([at(0, 0)], 260, &flat, &catalog);
    assert_eq!(cache.settled_through(at(0, 0)), Some(120));

    // Dropped and made again, it starts without a mark.
    cache.set_active([], 300, &flat, &catalog);
    cache.load(at(9, 9), 301, &flat, &catalog);
    cache.trim();
    assert!(cache.get(at(0, 0)).is_none());
    cache.load(at(0, 0), 302, &flat, &catalog);
    assert_eq!(cache.settled_through(at(0, 0)), None);

    cache.set_settled_through(at(0, 0), 360);
    cache.forget_settled();
    assert_eq!(cache.settled_through(at(0, 0)), None);
}

/// The real source through the cache: what is read is what the source
/// makes, whatever the size of the cache and the order of loading.
#[test]
fn the_cache_is_invisible() {
    let catalog = mvp(42).catalog;
    let src = source(42);
    let wanted: Vec<ChunkPos> = (-2..2).flat_map(|cy| (-2..2).map(move |cx| at(cx, cy))).collect();
    let direct: Vec<ChunkBase> = wanted.iter().map(|p| src.generate(*p, &catalog)).collect();
    for extra in [0, 4, BASE_CACHE_EXTRA] {
        let mut cache = BaseCache::new(extra);
        // Loaded backwards, a few at a time, trimmed in between.
        for (tick, p) in wanted.iter().rev().enumerate() {
            cache.load(*p, tick as u64, &src, &catalog);
            cache.trim();
        }
        for (p, base) in wanted.iter().zip(&direct) {
            let slot = cache.load(*p, 100, &src, &catalog);
            assert_eq!(cache.base(slot), base, "{p:?} with {extra} extra slots");
            cache.trim();
        }
        assert!(cache.len() <= extra.max(1));
    }
}
