//! The ground for the browser: the view's own source of chunks with its
//! caches, the byte layouts of the map routes (`/v1/map/chunk`, `live`,
//! `coarse`), the list of discovered ground and the relief shading.
//!
//! Nothing here reads the `World`. The server makes ground with its own
//! source instance (a pure function of the world's settings) and values
//! food with the same pure functions as the core, from the raw state the
//! simulation thread hands over once a second ([`GroundLive`]): the core's
//! own cache of generated ground is never read or filled for the page, so
//! a page cannot change what a run computes. Presentation only: floating
//! point is fine here.

use genesis_core::chunk::chunk_of;
use genesis_core::env::{frozen_at, snow_at, stagnant_at};
use genesis_core::flora::hour_end_at_or_before;
use genesis_core::{
    CHUNK, CHUNK_CELLS, Calendar, ChunkBase, ChunkDelta, ChunkPos, ChunkSource, ClimateTable, CoarseTile, Discovery,
    Env, FloraTable, MAX_COORD, NO_SPECIES, Now, Patch, Pos, ProceduralSource, TerrainSpec, Tick, WorldConfig,
    WorldState, peak_units, source_of,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::ops::Bound;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// Side of a patch, metres.
pub const CELL_M: u32 = 75;
/// Version of the binary layouts below.
pub const FORMAT: u16 = 1;
/// `/v1/map/chunk`: "GNCK", version, N, cx, cy.
pub const CHUNK_HEADER: usize = 16;
/// Height `i32` and six planes of `u8` per patch.
pub const CHUNK_BYTES: usize = CHUNK_HEADER + 10 * CHUNK_CELLS;
/// `/v1/map/live`: "GNLV", version, N, tick, water version, count, 0.
pub const LIVE_HEADER: usize = 24;
/// cx, cy and four planes of `u8`: food, water depth, flags, trail.
pub const LIVE_ENTRY: usize = 8 + 4 * CHUNK_CELLS;
/// Most chunks one live request may name.
pub const LIVE_MAX_CHUNKS: usize = 16;
/// `/v1/map/coarse`: "GNCO", version, N, cx0, cy0, w, h.
pub const COARSE_HEADER: usize = 20;
/// Longest side of a coarse rectangle, chunks.
pub const COARSE_MAX_SIDE: i64 = 16;
/// 64 blocks × (mean height `i16` m, water `u8`, species `u8`).
pub const COARSE_TILE_BYTES: usize = 64 * 4;
/// Presence byte of a chunk in a coarse answer.
pub const COARSE_ABSENT: u8 = 0;
pub const COARSE_FULL: u8 = 1;
/// Relief only: an undiscovered chunk, for a caller who may see it.
pub const COARSE_RELIEF: u8 = 2;
/// Most entries one `/v1/map/discovered` answer holds.
pub const DISCOVERED_MAX_ENTRIES: usize = 4096;
/// Visits of a patch in the last day that give the brightest trail.
pub const TRAIL_VISITS_FULL: u32 = 24;
/// Generated chunks the view keeps (45 KB each).
pub const BASES_KEPT: usize = 256;
/// Coarse tiles the view keeps (256 bytes each).
pub const COARSE_KEPT: usize = 16_384;
/// Chunks further than this from the origin do not exist.
pub const MAX_CHUNK: i32 = MAX_COORD / CHUNK;
/// Version of the procedural source, as `/v1/world` names it.
pub const SOURCE_VERSION: u32 = 1;
/// Flags of a patch in the live answer.
pub const FLAG_ICE: u8 = 1;
pub const FLAG_STAGNANT: u8 = 2;
pub const FLAG_SNOW: u8 = 4;
/// Vertical scale of the relief shading: a visual constant. Slopes are
/// read as metres of height per patch, as the page before «Планета» did.
pub const SHADE_SLOPE: f64 = 1.0;

/// A chunk exists: patches within [`MAX_COORD`] of the origin lie in it,
/// or an agent standing on the limit can see into it. On the west and the
/// north the limit `-MAX_COORD` is the first patch of chunk `-MAX_CHUNK`,
/// and the core discovers chunk `-MAX_CHUNK - 1` beside it; on the east
/// and the south the limit `MAX_COORD` is the first patch of chunk
/// `MAX_CHUNK`, so nothing beyond it is ever seen.
pub fn chunk_in_world(cx: i64, cy: i64) -> bool {
    let range = -i64::from(MAX_CHUNK) - 1..=i64::from(MAX_CHUNK);
    range.contains(&cx) && range.contains(&cy)
}

/// `GET /v1/world`, `map`: the scale of the ground and what this caller
/// may see of it.
#[derive(Clone, Debug, Serialize)]
pub struct MapInfo {
    /// Side of a patch, metres.
    pub cell_m: u32,
    /// Side of a chunk, patches.
    pub chunk: i32,
    /// Side of a block of the discovery map, patches.
    pub block: i32,
    /// The patch the first agents were placed around: «старт».
    pub start: XY,
    pub source: SourceOut,
    /// A step down at least this far (dm) may end in a fall.
    pub fall_drop_dm: u16,
    /// Units the richest patch holds at the peak of a normal year.
    pub max_food_cap: u8,
    /// This caller may ask for ground nobody has seen (`reveal=1`).
    pub reveal: bool,
    /// Where on the Earth the patches lie: `null` for ground that is not
    /// the Earth's (procedural, or a pack without a reference).
    pub geo: Option<GeoOut>,
}

/// `map.geo`: patch (x, y) is x · `patch_m` metres east and y · `patch_m`
/// metres south of the origin on an azimuthal equidistant projection of a
/// sphere of radius `radius_m` centred on the origin.
#[derive(Clone, Debug, Serialize)]
pub struct GeoOut {
    pub projection: String,
    pub radius_m: f64,
    pub origin_lat: f64,
    pub origin_lon: f64,
    pub patch_m: f64,
    pub region: String,
    pub places: Vec<PlaceOut>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlaceOut {
    pub name: String,
    pub kind: String,
    pub lat: f64,
    pub lon: f64,
}

impl GeoOut {
    pub fn of(geo: &genesis_core::ground_pack::GeoRef) -> Self {
        GeoOut {
            projection: geo.projection.clone(),
            radius_m: 6_371_008.8,
            origin_lat: f64::from(geo.origin_lat_e7) / 1e7,
            origin_lon: f64::from(geo.origin_lon_e7) / 1e7,
            patch_m: f64::from(geo.patch_mm) / 1000.0,
            region: geo.region.clone(),
            places: geo
                .places
                .iter()
                .map(|p| PlaceOut {
                    name: p.name.clone(),
                    kind: p.kind.clone(),
                    lat: f64::from(p.lat_e7) / 1e7,
                    lon: f64::from(p.lon_e7) / 1e7,
                })
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct XY {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct SourceOut {
    pub kind: &'static str,
    pub version: u32,
}

/// `Frame.map`: the page asks for the discovery list again when the
/// version moves.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct FrameMap {
    pub version: u64,
    pub chunks: usize,
}

/// Inclusive bounds of the discovered chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BoundsOut {
    pub cx0: i32,
    pub cy0: i32,
    pub cx1: i32,
    pub cy1: i32,
}

/// `GET /v1/map/discovered`. An entry is `cx, cy, first_seen_tick,
/// by_agent, blocks` (16 hex digits: a byte per block row from the north,
/// bit 0 the west).
#[derive(Clone, Debug, Serialize)]
pub struct DiscoveredOut {
    pub version: u64,
    pub tick: Tick,
    pub full: bool,
    pub bounds: Option<BoundsOut>,
    pub chunks: Vec<(i32, i32, Tick, u64, String)>,
    /// More entries remain: ask again with `after=cx:cy`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<[i32; 2]>,
}

/// What has been seen of one chunk, and the version of the map at the
/// publish that last changed it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub entry: Discovery,
    pub changed: u64,
}

/// The raw state of the ground, as the simulation thread hands it over:
/// the tick, the weather of that tick and the stored differences of each
/// chunk. A chunk that did not change since the last hand-over keeps its
/// `Arc`.
#[derive(Clone, Debug)]
pub struct GroundLive {
    pub tick: Tick,
    pub now: Now,
    pub regrowth_percent: u16,
    pub deltas: BTreeMap<ChunkPos, Arc<ChunkDelta>>,
    pub seen: BTreeMap<ChunkPos, Seen>,
    /// Blocks seen in the whole world: it only grows, and it is the same
    /// after a restart.
    pub version: u64,
    pub bounds: Option<BoundsOut>,
}

impl GroundLive {
    pub fn new(state: &WorldState, now: &Now) -> Self {
        let mut out = Self {
            tick: state.tick,
            now: *now,
            regrowth_percent: state.regrowth_percent,
            deltas: BTreeMap::new(),
            seen: BTreeMap::new(),
            version: 0,
            bounds: None,
        };
        out.take(state, now);
        out
    }

    /// Takes over what changed in the stored ground and in the discovery
    /// map. Reads the state only: no ground is generated and no cache is
    /// asked.
    pub fn take(&mut self, state: &WorldState, now: &Now) {
        self.tick = state.tick;
        self.now = *now;
        self.regrowth_percent = state.regrowth_percent;
        if self.deltas.len() > state.chunks.len() || self.deltas.keys().any(|pos| !state.chunks.contains_key(pos)) {
            self.deltas.retain(|pos, _| state.chunks.contains_key(pos));
        }
        for (pos, delta) in &state.chunks {
            if self.deltas.get(pos).is_none_or(|old| **old != *delta) {
                self.deltas.insert(*pos, Arc::new(delta.clone()));
            }
        }
        let version: u64 = state.discovered.values().map(|d| u64::from(d.count())).sum();
        let mut moved = self.seen.len() != state.discovered.len();
        if moved {
            self.seen.retain(|pos, _| state.discovered.contains_key(pos));
        }
        for (pos, entry) in &state.discovered {
            if self.seen.get(pos).is_none_or(|s| s.entry != *entry) {
                self.seen.insert(*pos, Seen { entry: *entry, changed: version });
                moved = true;
            }
        }
        self.version = version;
        if moved {
            self.bounds = self.seen.keys().fold(None, |b: Option<BoundsOut>, pos| {
                Some(match b {
                    None => BoundsOut { cx0: pos.cx, cy0: pos.cy, cx1: pos.cx, cy1: pos.cy },
                    Some(b) => BoundsOut {
                        cx0: b.cx0.min(pos.cx),
                        cy0: b.cy0.min(pos.cy),
                        cx1: b.cx1.max(pos.cx),
                        cy1: b.cy1.max(pos.cy),
                    },
                })
            });
        }
    }

    pub fn frame_map(&self) -> FrameMap {
        FrameMap { version: self.version, chunks: self.seen.len() }
    }

    /// The discovery list: everything, or with `since` what changed after
    /// that version; in map order, after the chunk `after`.
    pub fn discovered(&self, since: Option<u64>, after: Option<ChunkPos>) -> DiscoveredOut {
        // A version from the future (the page outlived a restart of an
        // older world) gets everything.
        let full = since.is_none_or(|s| s > self.version);
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        let mut picked =
            self.seen.range((from, Bound::Unbounded)).filter(|(_, s)| full || since.is_some_and(|v| s.changed > v));
        let chunks: Vec<(i32, i32, Tick, u64, String)> = picked
            .by_ref()
            .take(DISCOVERED_MAX_ENTRIES)
            .map(|(pos, s)| (pos.cx, pos.cy, s.entry.tick, s.entry.by.0, mask_hex(&s.entry.blocks)))
            .collect();
        let next = picked.next().and_then(|_| chunks.last()).map(|last| [last.0, last.1]);
        DiscoveredOut { version: self.version, tick: self.tick, full, bounds: self.bounds, chunks, next }
    }
}

/// The block mask of a chunk as 16 hex digits: a byte per block row from
/// the north, bit 0 the west.
pub fn mask_hex(blocks: &[u8; 8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    blocks.iter().flat_map(|row| [HEX[usize::from(row >> 4)], HEX[usize::from(row & 15)]]).map(char::from).collect()
}

/// What a live answer is made from: one tick of the handed-over state and
/// the chunks asked for (those the caller may see).
pub struct LiveAsk {
    pub tick: Tick,
    pub now: Now,
    pub regrowth_percent: u16,
    pub water_version: u32,
    pub chunks: Vec<LiveChunk>,
}

/// One chunk of a live answer.
pub struct LiveChunk {
    pub pos: ChunkPos,
    /// What is stored of the chunk: `None` for untouched ground.
    pub delta: Option<Arc<ChunkDelta>>,
    /// The patches visited in the last day (index in the chunk, visits).
    pub trail: Vec<(u16, u32)>,
}

/// A map from keys to values that forgets what was used longest ago.
struct Lru<K, V> {
    map: BTreeMap<K, (V, u64)>,
    clock: u64,
    cap: usize,
}

impl<K: Ord + Copy, V: Clone> Lru<K, V> {
    fn new(cap: usize) -> Self {
        Self { map: BTreeMap::new(), clock: 0, cap: cap.max(1) }
    }

    fn get(&mut self, key: &K) -> Option<V> {
        self.clock += 1;
        let clock = self.clock;
        self.map.get_mut(key).map(|e| {
            e.1 = clock;
            e.0.clone()
        })
    }

    /// Without counting as a use.
    fn peek(&self, key: &K) -> Option<V> {
        self.map.get(key).map(|e| e.0.clone())
    }

    fn put(&mut self, key: K, value: V) {
        self.clock += 1;
        self.map.insert(key, (value, self.clock));
        if self.map.len() > self.cap {
            // One pass drops an eighth: the entries used longest ago.
            let mut stamps: Vec<u64> = self.map.values().map(|e| e.1).collect();
            stamps.sort_unstable();
            let drop = (self.map.len() - self.cap + self.cap / 8).min(stamps.len() - 1);
            let limit = stamps[drop.saturating_sub(1)];
            self.map.retain(|_, e| e.1 > limit);
        }
    }
}

/// A generated chunk with what the page draws from it.
pub struct StaticChunk {
    pub base: ChunkBase,
    /// Relief shading (Horn, sun from the north-west at 45°), 0..=255.
    pub shade: Box<[u8]>,
    /// Units the plant of each patch holds at the peak of a normal year
    /// (255: that or more).
    pub cap: Box<[u8]>,
}

struct Tables {
    climate: ClimateTable,
    flora: FloraTable,
}

type Tile = Arc<[u8; COARSE_TILE_BYTES]>;

/// The view's own ground: a source instance, the growth tables and two
/// caches. Shared by the request handlers (under `spawn_blocking` when a
/// chunk may have to be made) and by the simulation thread for the facts
/// of a death.
pub struct Ground {
    config: WorldConfig,
    calendar: Calendar,
    source: Arc<dyn ChunkSource>,
    /// Height of any patch, dm, without making its chunk: for the one-patch
    /// halo of the shading. `None`: the halo is read from the neighbours.
    height: Option<Box<dyn Fn(i32, i32) -> i32 + Send + Sync>>,
    tables: RwLock<Tables>,
    bases: Mutex<Lru<ChunkPos, Arc<StaticChunk>>>,
    /// Coarse tiles by chunk; the flag is «relief only» (a sketch).
    coarse: Mutex<Lru<(ChunkPos, bool), Tile>>,
    /// Prefix of the `ETag` of a chunk: it names the world.
    etag: String,
    generated: AtomicU64,
}

impl Ground {
    /// The ground of a world with these settings. `etag` names the world
    /// (a prefix of its passport hash); `tick` is where the world is now.
    pub fn new(config: &WorldConfig, etag: &str, tick: Tick) -> Self {
        let source = source_of(&config.terrain, config.seed).expect("a world on a pack is viewed with its source");
        Self::with_source(config, Arc::from(source), etag, tick)
    }

    /// The ground of a world on the ground `source` makes (the world's own,
    /// [`genesis_core::World::shared_source`]).
    pub fn with_source(config: &WorldConfig, source: Arc<dyn ChunkSource>, etag: &str, tick: Tick) -> Self {
        let calendar = Calendar::new(config.start);
        let preset = config.catalog.climate(&config.climate).expect("a world's climate is in its catalog");
        let mut climate = ClimateTable::new(preset, config.seed, config.rng_salt, calendar.day(0));
        let today = calendar.day(tick);
        climate.ensure(today + 1);
        let mut flora = FloraTable::new(&config.catalog, &climate, calendar.day(0));
        flora.ensure(&climate, today + 1);
        let height: Option<Box<dyn Fn(i32, i32) -> i32 + Send + Sync>> = match &config.terrain {
            TerrainSpec::Procedural(params) => {
                let relief = ProceduralSource::new(config.seed, *params);
                Some(Box::new(move |x, y| relief.elevation_at(x, y)))
            }
            TerrainSpec::Pack(_) => None,
        };
        Self {
            source,
            height,
            config: config.clone(),
            calendar,
            tables: RwLock::new(Tables { climate, flora }),
            bases: Mutex::new(Lru::new(BASES_KEPT)),
            coarse: Mutex::new(Lru::new(COARSE_KEPT)),
            etag: etag.chars().take(12).collect(),
            generated: AtomicU64::new(0),
        }
    }

    pub fn config(&self) -> &WorldConfig {
        &self.config
    }

    /// Chunks this view has generated since the program started.
    pub fn generated(&self) -> u64 {
        self.generated.load(Ordering::Relaxed)
    }

    /// `ETag` of a chunk: the world and the coordinates. The untouched
    /// ground of a world never changes.
    pub fn etag(&self, pos: ChunkPos) -> String {
        format!("\"{}-{}-{}\"", self.etag, pos.cx, pos.cy)
    }

    /// `/v1/world`, `map`, for a caller who may (or may not) see
    /// undiscovered ground.
    pub fn info(&self, start: Pos, reveal: bool) -> MapInfo {
        let kind = match &self.config.terrain {
            TerrainSpec::Procedural(_) => "procedural",
            TerrainSpec::Pack(_) => "pack",
        };
        let richest = self.config.catalog.plants.iter().map(|p| peak_units(p, 255)).max().unwrap_or(0);
        MapInfo {
            cell_m: CELL_M,
            chunk: CHUNK,
            block: genesis_core::BLOCK,
            start: XY { x: start.x, y: start.y },
            source: SourceOut { kind, version: SOURCE_VERSION },
            fall_drop_dm: self.config.physiology.fall_drop,
            max_food_cap: richest.min(255) as u8,
            reveal,
            geo: self.source.geo().map(GeoOut::of),
        }
    }

    fn lock<'a, T>(m: &'a Mutex<T>) -> std::sync::MutexGuard<'a, T> {
        m.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn tile_bytes(tile: &CoarseTile) -> Tile {
        let mut out = [0u8; COARSE_TILE_BYTES];
        for (b, block) in tile.0.iter().enumerate() {
            out[b * 4..b * 4 + 2].copy_from_slice(&block.elevation_m.to_le_bytes());
            out[b * 4 + 2] = block.water;
            out[b * 4 + 3] = block.species;
        }
        Arc::new(out)
    }

    /// A chunk as its source makes it, with shading and food capacity:
    /// from the cache, or generated now (which takes about a millisecond:
    /// handlers call this under `spawn_blocking`).
    pub fn chunk(&self, pos: ChunkPos) -> Arc<StaticChunk> {
        if let Some(found) = Self::lock(&self.bases).get(&pos) {
            return found;
        }
        let made = Arc::new(self.make(pos));
        // Whenever a chunk is generated its coarse tile is kept too.
        Self::lock(&self.coarse).put((pos, false), Self::tile_bytes(&CoarseTile::reduce(&made.base)));
        Self::lock(&self.bases).put(pos, made.clone());
        made
    }

    fn make(&self, pos: ChunkPos) -> StaticChunk {
        self.generated.fetch_add(1, Ordering::Relaxed);
        let base = self.source.generate(pos, &self.config.catalog);
        let plants = &self.config.catalog;
        let cap = (0..CHUNK_CELLS)
            .map(|li| plants.plant(base.species[li]).map_or(0, |s| peak_units(s, base.richness[li]).min(255) as u8))
            .collect();
        let shade = self.shade(&base);
        StaticChunk { base, shade, cap }
    }

    /// Hillshade by Horn's method, sun from the north-west (azimuth 315°)
    /// at 45° above the horizon, as GDAL does by default. The patches
    /// around the chunk come from the source, so neighbours meet without
    /// a seam.
    fn shade(&self, base: &ChunkBase) -> Box<[u8]> {
        const N: usize = CHUNK as usize;
        const G: usize = N + 2;
        let (x0, y0) = (base.pos.cx * CHUNK - 1, base.pos.cy * CHUNK - 1);
        let mut grid = vec![0f64; G * G];
        // Neighbour chunks of a source without a cheap height, made once.
        let mut around: BTreeMap<ChunkPos, ChunkBase> = BTreeMap::new();
        let mut halo = |x: i32, y: i32| match &self.height {
            Some(height) => height(x, y),
            None => {
                let (pos, li) = genesis_core::chunk_of(Pos { x, y });
                around.entry(pos).or_insert_with(|| self.source.generate(pos, &self.config.catalog)).elevation
                    [usize::from(li)]
            }
        };
        for gy in 0..G {
            for gx in 0..G {
                let inside = (1..=N).contains(&gx) && (1..=N).contains(&gy);
                let dm =
                    if inside { base.elevation[(gy - 1) * N + gx - 1] } else { halo(x0 + gx as i32, y0 + gy as i32) };
                grid[gy * G + gx] = f64::from(dm) / 10.0 * SHADE_SLOPE;
            }
        }
        let zenith = (90.0f64 - 45.0).to_radians();
        let azimuth = (360.0f64 - 315.0 + 90.0).to_radians();
        let mut out = Vec::with_capacity(CHUNK_CELLS);
        for y in 1..=N {
            for x in 1..=N {
                let z = |dx: usize, dy: usize| grid[(y + dy - 1) * G + x + dx - 1];
                let (a, b, c) = (z(0, 0), z(1, 0), z(2, 0));
                let (d, f) = (z(0, 1), z(2, 1));
                let (g, h, i) = (z(0, 2), z(1, 2), z(2, 2));
                let dzdx = ((c + 2.0 * f + i) - (a + 2.0 * d + g)) / 8.0;
                let dzdy = ((g + 2.0 * h + i) - (a + 2.0 * b + c)) / 8.0;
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
                let lit = zenith.cos() * slope.cos() + zenith.sin() * slope.sin() * (azimuth - aspect).cos();
                out.push((255.0 * lit).clamp(0.0, 255.0).round() as u8);
            }
        }
        out.into_boxed_slice()
    }

    /// The coarse tile of a chunk: reduced from the generated chunk, or
    /// (`relief`) a sketch that never costs a generated chunk.
    fn tile(&self, pos: ChunkPos, relief: bool) -> Tile {
        if let Some(found) = Self::lock(&self.coarse).get(&(pos, relief)) {
            return found;
        }
        let tile = if relief {
            self.source.sketch(pos, &self.config.catalog)
        } else {
            // A far view asks for hundreds of chunks: one made for it is
            // not kept among the chunks of the near view.
            match Self::lock(&self.bases).peek(&pos) {
                Some(chunk) => CoarseTile::reduce(&chunk.base),
                None => {
                    self.generated.fetch_add(1, Ordering::Relaxed);
                    CoarseTile::reduce(&self.source.generate(pos, &self.config.catalog))
                }
            }
        };
        let bytes = Self::tile_bytes(&tile);
        Self::lock(&self.coarse).put((pos, relief), bytes.clone());
        bytes
    }

    /// Runs `f` with the rules of the place (water, frost, plants) and
    /// growth tables that reach calendar day `day`.
    pub fn with_env<R>(&self, day: u64, f: impl FnOnce(&Env<'_>) -> R) -> R {
        let need = (day + 1) as i64;
        let env = |t: &Tables| {
            f(&Env { config: &self.config, climate: &t.climate, flora: &t.flora, calendar: self.calendar })
        };
        {
            let t = self.tables.read().unwrap_or_else(|p| p.into_inner());
            if t.climate.last_day() >= need && t.flora.last_day() >= need {
                return env(&t);
            }
        }
        let mut t = self.tables.write().unwrap_or_else(|p| p.into_inner());
        let Tables { climate, flora } = &mut *t;
        climate.ensure(day + 1);
        flora.ensure(climate, day + 1);
        env(&t)
    }

    /// `GET /v1/map/chunk/{cx}/{cy}`: header, then the planes row by row:
    /// height `i32` dm, basin, rugged, hillshade, species (255 none),
    /// richness, food capacity.
    pub fn encode_chunk(&self, pos: ChunkPos) -> Vec<u8> {
        let chunk = self.chunk(pos);
        let b = &chunk.base;
        let mut out = Vec::with_capacity(CHUNK_BYTES);
        out.extend_from_slice(b"GNCK");
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.extend_from_slice(&(CHUNK as u16).to_le_bytes());
        out.extend_from_slice(&pos.cx.to_le_bytes());
        out.extend_from_slice(&pos.cy.to_le_bytes());
        for e in b.elevation.iter() {
            out.extend_from_slice(&e.to_le_bytes());
        }
        out.extend_from_slice(&b.basin);
        out.extend_from_slice(&b.rugged);
        out.extend_from_slice(&chunk.shade);
        out.extend(b.species.iter().map(|s| if *s == NO_SPECIES { 255 } else { (*s).min(254) as u8 }));
        out.extend_from_slice(&b.richness);
        out.extend_from_slice(&chunk.cap);
        out
    }

    /// `GET /v1/map/live`: header, then per chunk its coordinates and four
    /// planes: food units (255: that or more), water depth dm, flags
    /// (bit 0 ice, 1 stagnant water, 2 snow), trail. Food of ground that
    /// sleeps is shown caught up to the tick of the answer.
    pub fn encode_live(&self, ask: &LiveAsk) -> Vec<u8> {
        let n = CHUNK_CELLS;
        let mut out = vec![0u8; LIVE_HEADER + ask.chunks.len() * LIVE_ENTRY];
        out[..4].copy_from_slice(b"GNLV");
        out[4..6].copy_from_slice(&FORMAT.to_le_bytes());
        out[6..8].copy_from_slice(&(CHUNK as u16).to_le_bytes());
        out[8..16].copy_from_slice(&ask.tick.to_le_bytes());
        out[16..20].copy_from_slice(&ask.water_version.to_le_bytes());
        out[20..22].copy_from_slice(&(ask.chunks.len() as u16).to_le_bytes());
        let bases: Vec<Arc<StaticChunk>> = ask.chunks.iter().map(|c| self.chunk(c.pos)).collect();
        self.with_env(ask.now.day, |env| {
            // Hour ends through this one have been cleaned up wherever a
            // chunk is awake; a chunk that sleeps is read as if they had.
            let upto = ask.tick.checked_sub(1).and_then(hour_end_at_or_before);
            let settle = env.settle(ask.regrowth_percent);
            for (k, (asked, chunk)) in ask.chunks.iter().zip(&bases).enumerate() {
                let LiveChunk { pos, delta, trail } = asked;
                let at = LIVE_HEADER + k * LIVE_ENTRY;
                out[at..at + 4].copy_from_slice(&pos.cx.to_le_bytes());
                out[at + 4..at + 8].copy_from_slice(&pos.cy.to_le_bytes());
                let planes = &mut out[at + 8..at + LIVE_ENTRY];
                let mut records = delta.as_ref().map(|d| d.plants.iter().peekable());
                for li in 0..n {
                    let patch = Patch::of(&chunk.base, li);
                    let record = records
                        .as_mut()
                        .and_then(|r| r.next_if(|(i, _)| usize::from(**i) == li))
                        .map(|(_, r)| r)
                        .filter(|r| upto.is_none_or(|u| !settle.would_drop(r, patch.species, patch.richness, None, u)));
                    let depth = env.water_depth(&ask.now, &patch);
                    planes[li] = env.food_with(record, ask.regrowth_percent, &ask.now, &patch).min(255) as u8;
                    planes[n + li] = depth;
                    planes[2 * n + li] = (u8::from(frozen_at(&ask.now, depth)) * FLAG_ICE)
                        | (u8::from(stagnant_at(&ask.now, depth)) * FLAG_STAGNANT)
                        | (u8::from(snow_at(&ask.now, depth)) * FLAG_SNOW);
                }
                for (li, visits) in trail {
                    planes[3 * n + usize::from(*li)] = trail_byte(*visits);
                }
            }
        });
        out
    }

    /// `GET /v1/map/coarse`: header, then per chunk in row order a
    /// presence byte (as `presence` says: absent, full or relief only)
    /// and, unless absent, its 64 blocks.
    pub fn encode_coarse(&self, cx0: i32, cy0: i32, w: u16, h: u16, presence: impl Fn(ChunkPos) -> u8) -> Vec<u8> {
        let mut out = Vec::with_capacity(COARSE_HEADER + usize::from(w) * usize::from(h) * (1 + COARSE_TILE_BYTES));
        out.extend_from_slice(b"GNCO");
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.extend_from_slice(&(CHUNK as u16).to_le_bytes());
        out.extend_from_slice(&cx0.to_le_bytes());
        out.extend_from_slice(&cy0.to_le_bytes());
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        for cy in cy0..cy0 + i32::from(h) {
            for cx in cx0..cx0 + i32::from(w) {
                let pos = ChunkPos { cy, cx };
                let kind = presence(pos);
                out.push(kind);
                if kind != COARSE_ABSENT {
                    out.extend_from_slice(&self.tile(pos, kind == COARSE_RELIEF)[..]);
                }
            }
        }
        out
    }

    /// Reads patches of the untouched ground through the view's cache.
    pub fn reader(&self) -> Reader<'_> {
        Reader { ground: self, last: None }
    }
}

/// Reads patches one after another; remembers the chunk read last.
pub struct Reader<'a> {
    ground: &'a Ground,
    last: Option<Arc<StaticChunk>>,
}

impl Reader<'_> {
    pub fn patch(&mut self, x: i32, y: i32) -> Patch {
        let (pos, li) = chunk_of(Pos { x, y });
        if self.last.as_ref().is_none_or(|c| c.base.pos != pos) {
            self.last = Some(self.ground.chunk(pos));
        }
        Patch::of(&self.last.as_ref().expect("just set").base, usize::from(li))
    }

    /// Edible units on a patch at `now`, as the rules would find them:
    /// the plant, what was eaten of it (a record the hourly clean-up
    /// would have dropped by now counts as dropped) and operator food.
    pub fn food(&mut self, env: &Env<'_>, state: &WorldState, now: &Now, x: i32, y: i32) -> u16 {
        let patch = self.patch(x, y);
        let (pos, li) = chunk_of(Pos { x, y });
        let upto = state.tick.checked_sub(1).and_then(hour_end_at_or_before);
        let settle = env.settle(state.regrowth_percent);
        let record = state
            .chunks
            .get(&pos)
            .and_then(|d| d.plants.get(&li))
            .filter(|r| upto.is_none_or(|u| !settle.would_drop(r, patch.species, patch.richness, None, u)));
        env.food_with(record, state.regrowth_percent, now, &patch)
    }
}

/// The trail of a patch visited `visits` times in the last day:
/// `255 × √(min(visits, 24) / 24)`, at least 1 where anybody walked.
pub fn trail_byte(visits: u32) -> u8 {
    if visits == 0 {
        return 0;
    }
    let share = f64::from(visits.min(TRAIL_VISITS_FULL)) / f64::from(TRAIL_VISITS_FULL);
    (255.0 * share.sqrt()).round().clamp(1.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use genesis_core::{EntityId, World};

    fn ground() -> Ground {
        Ground::new(&genesis_pack::mvp(3), "0123456789abcdef", 0)
    }

    /// A world on a pack that copies its procedural ground looks the same:
    /// the planes and the shading, whose halo comes from the neighbours.
    #[test]
    fn a_pack_copy_of_the_ground_looks_the_same() {
        use genesis_core::ground_pack::{KNOWN_LAYERS, PackBuilder, hex, pack_hash};
        use genesis_core::{Fallback, PackSource, PackSpec, ProcParams};
        let config = genesis_pack::mvp(3);
        let procedural = ProceduralSource::new(3, ProcParams::default());
        let species = config.catalog.plants.iter().map(|p| p.id.clone()).collect();
        let mut builder = PackBuilder::new("t", 1, species);
        let layers: Vec<&str> = KNOWN_LAYERS.iter().map(|k| k.name).collect();
        let mut blob = Vec::new();
        for cy in -1..=1 {
            for cx in 4..=6 {
                let base = procedural.generate(ChunkPos { cy, cx }, &config.catalog);
                blob.extend(builder.add_base(&base, &config.catalog, &layers).unwrap());
            }
        }
        let index = builder.finish().1;
        let mut on_pack = config.clone();
        // Flat land outside: the halo must come from the pack's neighbours.
        let fallback = Fallback::Flat { elevation_dm: 0 };
        on_pack.terrain =
            TerrainSpec::Pack(PackSpec { id: "t".into(), version: 1, hash: hex(&pack_hash(&index)), fallback });
        let source = PackSource::open(&on_pack.terrain, 3, &index, Arc::new(blob)).unwrap();
        let g = Ground::with_source(&on_pack, Arc::new(source), "0123456789abcdef", 0);
        let pos = ChunkPos { cy: 0, cx: 5 };
        assert_eq!(g.encode_chunk(pos), ground().encode_chunk(pos));
        assert_eq!(g.info(Pos { x: 0, y: 0 }, false).source.kind, "pack");
        // At the edge of the pack the halo is the flat land.
        assert_ne!(g.encode_chunk(ChunkPos { cy: 1, cx: 6 }), ground().encode_chunk(ChunkPos { cy: 1, cx: 6 }));
    }

    #[test]
    fn the_chunk_layout_matches_the_contract() {
        let g = ground();
        let pos = ChunkPos { cy: -2, cx: 5 };
        let bytes = g.encode_chunk(pos);
        let n = CHUNK_CELLS;
        assert_eq!(bytes.len(), 40_976);
        assert_eq!(&bytes[..4], b"GNCK");
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 1);
        assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 64);
        assert_eq!(i32::from_le_bytes(bytes[8..12].try_into().unwrap()), 5);
        assert_eq!(i32::from_le_bytes(bytes[12..16].try_into().unwrap()), -2);
        // The planes are the source's, patch by patch, row by row.
        let base = g.source.generate(pos, &g.config.catalog);
        let li = 64 * 7 + 3;
        assert_eq!(i32::from_le_bytes(bytes[16 + 4 * li..20 + 4 * li].try_into().unwrap()), base.elevation[li]);
        let plane = |k: usize| &bytes[16 + 4 * n + k * n..16 + 4 * n + (k + 1) * n];
        assert_eq!(plane(0), &base.basin[..]);
        assert_eq!(plane(1), &base.rugged[..]);
        assert_eq!(plane(4), &base.richness[..]);
        for li in 0..n {
            let species = plane(3)[li];
            assert_eq!(species == 255, base.species[li] == NO_SPECIES);
            let cap = g.config.catalog.plant(base.species[li]).map_or(0, |s| peak_units(s, base.richness[li]));
            assert_eq!(u16::from(plane(5)[li]), cap.min(255));
            assert!(plane(5)[li] <= g.info(Pos { x: 0, y: 0 }, false).max_food_cap);
        }
        let shade = plane(2);
        assert!(shade.iter().any(|v| *v > 200) && shade.iter().any(|v| *v < 150), "the relief is shaded");
        assert_eq!(g.etag(pos), "\"0123456789ab-5--2\"");
    }

    #[test]
    fn the_halo_of_the_shading_is_the_neighbour_chunk() {
        let g = ground();
        for (pos, dx, dy) in [(ChunkPos { cy: 0, cx: 1 }, 64, 0), (ChunkPos { cy: -1, cx: -1 }, -64, -64)] {
            let base = g.chunk(pos);
            for li in [0usize, 63, 64 * 63, CHUNK_CELLS - 1, 64 * 20 + 31] {
                let (x, y) = (dx + (li % 64) as i32, dy + (li / 64) as i32);
                assert_eq!((g.height.as_ref().unwrap())(x, y), base.base.elevation[li], "({x}, {y})");
            }
        }
        // Flat ground is evenly lit: cos 45° of 255.
        assert_eq!((255.0 * 45f64.to_radians().cos()).round() as u8, 180);
    }

    #[test]
    fn caches_forget_what_was_used_longest_ago() {
        let mut lru: Lru<u32, u32> = Lru::new(8);
        for k in 0..8 {
            lru.put(k, k);
        }
        assert_eq!(lru.get(&0), Some(0));
        lru.put(8, 8);
        assert_eq!(lru.map.len(), 7, "one more than fits drops an eighth and the surplus");
        assert_eq!(lru.peek(&0), Some(0), "used lately");
        assert_eq!(lru.peek(&1), None);
        assert_eq!(lru.peek(&2), None);
        assert_eq!(lru.peek(&8), Some(8));

        let g = ground();
        let pos = ChunkPos { cy: 3, cx: 3 };
        g.chunk(pos);
        g.chunk(pos);
        assert_eq!(g.generated(), 1, "the second read comes from the cache");
        // Its coarse tile was kept when it was made; a sketch makes no chunk.
        g.encode_coarse(3, 3, 1, 1, |_| COARSE_FULL);
        g.encode_coarse(40, 40, 2, 2, |_| COARSE_RELIEF);
        assert_eq!(g.generated(), 1);
        g.encode_coarse(50, 50, 1, 1, |_| COARSE_FULL);
        assert_eq!(g.generated(), 2);
        assert!(Ground::lock(&g.bases).peek(&ChunkPos { cy: 50, cx: 50 }).is_none());
    }

    #[test]
    fn the_coarse_layout_matches_the_contract() {
        let g = ground();
        let bytes = g.encode_coarse(-1, 2, 3, 2, |pos| match pos.cx {
            -1 => COARSE_FULL,
            0 => COARSE_ABSENT,
            _ => COARSE_RELIEF,
        });
        assert_eq!(&bytes[..4], b"GNCO");
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 1);
        assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 64);
        assert_eq!(i32::from_le_bytes(bytes[8..12].try_into().unwrap()), -1);
        assert_eq!(i32::from_le_bytes(bytes[12..16].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes([bytes[16], bytes[17]]), 3);
        assert_eq!(u16::from_le_bytes([bytes[18], bytes[19]]), 2);
        assert_eq!(bytes.len(), 20 + 2 * (1 + 256 + 1 + 1 + 256));
        assert_eq!((bytes[20], bytes[20 + 257], bytes[20 + 258]), (COARSE_FULL, COARSE_ABSENT, COARSE_RELIEF));
        // A full tile is the generated chunk reduced to its blocks.
        let tile = CoarseTile::reduce(&g.chunk(ChunkPos { cy: 2, cx: -1 }).base);
        for (b, block) in tile.0.iter().enumerate() {
            let at = 21 + b * 4;
            assert_eq!(i16::from_le_bytes([bytes[at], bytes[at + 1]]), block.elevation_m);
            assert_eq!((bytes[at + 2], bytes[at + 3]), (block.water, block.species));
            assert!(block.water <= genesis_core::COARSE_WATER_FULL);
        }
    }

    #[test]
    fn the_live_layout_and_the_food_of_the_core() {
        let (world, _) = World::genesis(genesis_pack::mvp(3)).unwrap();
        let g = Ground::new(world.config(), "x", world.tick());
        let live = GroundLive::new(world.state(), world.now());
        let start = world.state().start;
        let (pos, _) = chunk_of(start);
        let trail = vec![(0u16, 1u32), (65, 6), (130, 24), (131, 500)];
        let ask = LiveAsk {
            tick: live.tick,
            now: live.now,
            regrowth_percent: live.regrowth_percent,
            water_version: 7,
            chunks: vec![
                LiveChunk { pos, delta: None, trail },
                LiveChunk { pos: ChunkPos { cy: pos.cy - 1, cx: pos.cx }, delta: None, trail: Vec::new() },
            ],
        };
        let bytes = g.encode_live(&ask);
        let n = CHUNK_CELLS;
        assert_eq!(bytes.len(), 24 + 2 * (8 + 4 * n));
        assert_eq!(&bytes[..4], b"GNLV");
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 1);
        assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 64);
        assert_eq!(u64::from_le_bytes(bytes[8..16].try_into().unwrap()), world.tick());
        assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()), 7);
        assert_eq!(u16::from_le_bytes([bytes[20], bytes[21]]), 2);
        assert_eq!(&bytes[22..24], &[0, 0]);
        assert_eq!(i32::from_le_bytes(bytes[24..28].try_into().unwrap()), pos.cx);
        assert_eq!(i32::from_le_bytes(bytes[28..32].try_into().unwrap()), pos.cy);
        let second = 24 + 8 + 4 * n;
        assert_eq!(i32::from_le_bytes(bytes[second + 4..second + 8].try_into().unwrap()), pos.cy - 1);
        // Food, water and flags are what the core says of each patch.
        let (env, now) = (world.env(), world.now());
        let mut food_seen = 0u32;
        for li in 0..n {
            let (x, y) = (pos.cx * 64 + (li % 64) as i32, pos.cy * 64 + (li / 64) as i32);
            let at = 32 + li;
            assert_eq!(u16::from(bytes[at]), world.food_at(x, y).min(255), "food at ({x}, {y})");
            let depth = world.water_depth(x, y);
            assert_eq!(bytes[at + n], depth);
            let patch = world.patch(x, y);
            let flags = u8::from(env.frozen(now, &patch))
                | u8::from(env.stagnant(now, &patch)) << 1
                | u8::from(env.snow(now, &patch)) << 2;
            assert_eq!(bytes[at + 2 * n], flags);
            food_seen += u32::from(bytes[at] > 0);
        }
        assert!(food_seen > 0, "the start has food");
        let trail = &bytes[32 + 3 * n..32 + 4 * n];
        assert_eq!((trail[0], trail[65], trail[130], trail[131], trail[1]), (52, 128, 255, 255, 0));
        assert_eq!((trail_byte(0), trail_byte(1), trail_byte(24), trail_byte(u32::MAX)), (0, 52, 255, 255));
    }

    #[test]
    fn the_discovery_list_pages_and_tells_what_changed() {
        let (world, _) = World::genesis(genesis_pack::mvp(3)).unwrap();
        let mut state = world.state().clone();
        state.discovered.clear();
        let mut live = GroundLive::new(&state, world.now());
        assert_eq!((live.version, live.bounds), (0, None));
        let empty = live.discovered(None, None);
        assert!(empty.full && empty.chunks.is_empty() && empty.next.is_none());
        assert_eq!(serde_json::to_value(&empty).unwrap()["bounds"], serde_json::Value::Null);

        let seen = |tick: Tick, by: u64, blocks: [u8; 8]| Discovery { tick, by: EntityId(by), blocks };
        state.discovered.insert(ChunkPos { cy: 0, cx: 0 }, seen(0, 3, [0xff; 8]));
        state.discovered.insert(ChunkPos { cy: 0, cx: 1 }, seen(2210, 7, [1, 3, 7, 15, 31, 63, 127, 255]));
        state.discovered.insert(ChunkPos { cy: -2, cx: 4 }, seen(5, 1, [0, 0, 0, 0, 0, 0, 0, 0x80]));
        live.take(&state, world.now());
        assert_eq!(live.version, 64 + 36 + 1);
        assert_eq!(live.bounds, Some(BoundsOut { cx0: 0, cy0: -2, cx1: 4, cy1: 0 }));
        assert_eq!((live.frame_map().version, live.frame_map().chunks), (101, 3));
        let all = live.discovered(None, None);
        let v = serde_json::to_value(&all).unwrap();
        // Map order: by row, then by column.
        assert_eq!(
            v["chunks"],
            serde_json::json!([
                [4, -2, 5, 1, "0000000000000080"],
                [0, 0, 0, 3, "ffffffffffffffff"],
                [1, 0, 2210, 7, "0103070f1f3f7fff"]
            ])
        );
        assert_eq!(v["version"], 101);
        assert_eq!(v["full"], true);
        assert!(v.get("next").is_none());

        // One more block: only that entry is new to a page at version 101.
        state.discovered.get_mut(&ChunkPos { cy: -2, cx: 4 }).unwrap().blocks[0] = 1;
        live.take(&state, world.now());
        let since = live.discovered(Some(101), None);
        assert!(!since.full);
        assert_eq!(since.version, 102);
        assert_eq!(since.chunks.len(), 1);
        assert_eq!(since.chunks[0].4, "0100000000000080");
        assert!(live.discovered(Some(102), None).chunks.is_empty());
        // A version from the future gets everything.
        let future = live.discovered(Some(5000), None);
        assert!(future.full && future.chunks.len() == 3);
        // After a restart every entry counts as changed.
        let restarted = GroundLive::new(&state, world.now());
        assert_eq!(restarted.version, 102);
        assert_eq!(restarted.discovered(Some(101), None).chunks.len(), 3);
        assert!(restarted.discovered(Some(102), None).chunks.is_empty());

        // 4 096 entries an answer, the rest after `next`.
        for i in 0..5000 {
            state.discovered.insert(ChunkPos { cy: 10 + i / 100, cx: i % 100 }, seen(9, 2, [1, 0, 0, 0, 0, 0, 0, 0]));
        }
        live.take(&state, world.now());
        let first = live.discovered(None, None);
        assert_eq!(first.chunks.len(), DISCOVERED_MAX_ENTRIES);
        let next = first.next.expect("more remain");
        assert_eq!(next, [first.chunks[4095].0, first.chunks[4095].1]);
        let rest = live.discovered(None, Some(ChunkPos { cy: next[1], cx: next[0] }));
        assert_eq!(rest.chunks.len(), 5003 - 4096);
        assert!(rest.next.is_none());
        assert_ne!((rest.chunks[0].0, rest.chunks[0].1), (next[0], next[1]));
    }

    #[test]
    fn handing_over_keeps_what_did_not_change() {
        let (world, _) = World::genesis(genesis_pack::mvp(3)).unwrap();
        let mut state = world.state().clone();
        let record = genesis_core::PlantRecord { eaten: None, extra: 5 };
        for cx in 0..3 {
            let delta = ChunkDelta { plants: [(7u16, record)].into_iter().collect() };
            state.chunks.insert(ChunkPos { cy: 0, cx }, delta);
        }
        let mut live = GroundLive::new(&state, world.now());
        let before: Vec<Arc<ChunkDelta>> = live.deltas.values().cloned().collect();
        state.chunks.get_mut(&ChunkPos { cy: 0, cx: 1 }).unwrap().plants.insert(8, record);
        state.chunks.remove(&ChunkPos { cy: 0, cx: 2 });
        live.take(&state, world.now());
        assert_eq!(live.deltas.len(), 2);
        assert!(Arc::ptr_eq(&live.deltas[&ChunkPos { cy: 0, cx: 0 }], &before[0]));
        assert!(!Arc::ptr_eq(&live.deltas[&ChunkPos { cy: 0, cx: 1 }], &before[1]));
        assert_eq!(live.deltas[&ChunkPos { cy: 0, cx: 1 }].plants.len(), 2);
    }
}
