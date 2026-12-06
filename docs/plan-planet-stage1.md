# "Planet", stage 1 — Scale and a world that opens up (engineering spec)

Read first: `docs/plan-living-world.md` (sections 0 and 1 are binding: determinism, mode C, catalog, Russian text, versioning, balance by measurement), `docs/living-world.md`, and the research compendium on branch planet (`/home/user/genesis-planet/docs/research/`: README "Stage 1", `01-relief-water.md`, `04-plants-food-medicine.md`, `08-people-start.md`; cited as R01, R04, R08). Built on branch planet-1 (= main 767768b: rules 4, format 5, brain v15); «today» means measured on that commit (scratch folder `planet1/understand/`). Final text after two adversarial reviews (section 11).

Goal: the same group of ten lives on ground that has no edge. A cell becomes a 75 × 75 m patch, a tick stays one minute, the world is generated chunk by chunk as agents come near, only what differs from the generated ground is stored, and the page shows a map of what has been discovered. Terrain content stays invented; real Earth data arrives in stage 2 through the interface defined here.

Terms. *Patch* = cell = 75 × 75 m = 0.5625 ha. *Chunk* = 64 × 64 patches = 4.8 km square. *Block* = 8 × 8 patches = 600 m (grain of the discovery map). *Base* = what a source generates for a chunk. *Delta* = stored difference from the base. *Active* chunk = near a living agent; otherwise *asleep*. *Settle* = the catch-up of a chunk's delta.

## 1. Goals, non-goals, what the owner sees

Goals: lead decisions 1–10: the patch (section 2), chunks behind one trait (3), sleep and exact catch-up (4), deltas, hashes and the discovery map (5), the page (7), audits, speed and size (8).

Non-goals: real relief, rivers, regional climate, latitude/longitude (stage 2); sky and the day length of the start latitude (stage 3; the 42° N table stays); animals, items, fire, hazards; a food cost of walking, slower gathering, tighter contact distances (recorded as gaps in 2.4); planet wrap-around (stage 8).

One change goes beyond «structure, not content» and is stated plainly: **the map edge was the only thing that kept the group together and made food scarce.** Measured on a 1024 × 1024 stand-in: the group spreads over 360–540 cells, 15–21 % of waking time is spent with nobody within 32 cells, and three part 1–2 targets fail within two years. Lead decisions 1 and 2 cannot both hold. Stage 1 therefore adds one innate tendency to the brain: a camp with a day range of the size of today's map (section 6).

What the owner sees: the same ten people; the ground continues in every direction; ground nobody has seen lies under fog; the minimap and the overview show the discovered area growing as trails and blobs; "Show all land" lifts the fog; the tooltip says "3.2 km east, 1.1 km north of the start"; a scale bar shows 1 km; "Chronicle" notes how far the group has gone.

## 2. The patch model

### 2.1 Attributes

Generated (`ChunkBase`: memory only, never stored, never hashed):

| Field | Type | Meaning |
|---|---|---|
| `elevation` | `i32` | mean height of the patch, dm above sea level |
| `basin` | `u8` | water depth at the wettest level, dm; 0 = land. A basin patch is wholly water (stage 2 adds water narrower than a patch) |
| `rugged` | `u8` | largest abrupt drop a walker meets inside the patch, dm; 255 = 25.5 m or more |
| `species`, `richness` | `u16`, `u8` | as today |

Used only during generation: distance to water, slope, forest noise. Derived on read, as today: peak food, shade, water depth (`basin − now.water_drop`), ice, snow, stagnant, air (`now.air − lapse(elevation)`), food now. Stored per patch: only `PlantRecord` (type unchanged).

`elevation` becomes `i32` wherever it was `i16` dm (terrain, `lapse`, `Observation`, `CellObs`, view): `i16` dm ends at 3 276 m. `CellObs` gains `rugged: u8`: agents can see broken ground; nothing innate is attached to it.

### 2.2 The fall rule

Today (`health.rs:626-632`): a step with `elevation(from) − elevation(to) ≥ fall_drop` (30 dm), taken in the dark (light < 300) or exhausted (energy < 150 000), is a fall with chance 10 ‰. Between patch centres 75 m apart, 3 m is a 4 % slope.

Stage 1: `Act.descent` becomes `Act.drop: u16` (dm):

```
drop = if elevation(to) < elevation(from)
          { max(rugged(to), (elevation(from) − elevation(to)) / STEEP_DIV) } else { 0 }     // STEEP_DIV = 25
```

The first term is danger inside the patch entered; the second is danger between patches: a mean descent of 75 m per patch (45°, "rock face" in R01:189) gives 750 / 25 = 30. The test keeps its form (`drop ≥ fall_drop` and dark or exhausted) and all five `fall_*` numbers. Going up never causes a fall.

Procedural source: `rugged(c) = min(255, R(c) × rugged_permille / 1000)`, where `R(c)` = how far the patch lies below its highest 8-neighbour, dm. Stage 2 supplies `rugged` from real relief (largest drop between adjacent 30 m samples inside the patch, rock type); the rule does not change.

Calibration (method binding, numbers are starting values):
1. Reference: 2.4–2.5 % of directed land→land neighbour steps descend ≥ 30 dm on a large sample; agents meet such a step in the dark or exhausted 61–99 times per agent-year; 0.53–0.96 injuries per agent-year.
2. `genesis bench --calibrate-terrain` (new) prints, for 512 × 512 patches around the origin, seeds 1/7/42, the share of directed land→land steps with `drop ≥ fall_drop` for ten values of `rugged_permille` (600…1000). Default 790: an emulation of the noise (design notes, `quant_out.txt`) gives `R ≥ 38 dm` ⇔ 2.3–2.5 %. The tail is steep (share × 0.73 per 2 dm of threshold; 1 dm ≈ 17 % of injuries), so the parameter is never scaled by a ratio.
3. Binding criterion: item 7 of 8.1, measured by task F once brain v16 is frozen: the evening return changes dark walking, and the new rule marks whole patches (valley floors and shores, where agents go) where today's marks steep pairs. If outside the band: wanted share = present share × target / measured, `rugged_permille` read off the table; at most three rounds. `fall_chance` is not touched. The audit prints dangerous steps met in the dark or exhausted per agent-year (today 61–99).

### 2.3 Rule numbers

| Rule | Today | Stage 1 | Why |
|---|---|---|---|
| Step; carrier | 1 cell per tick; 950 ‰ | same = 4.5 km/h; 4.3 km/h | 1.25 m/s, lower end of 1.27–1.46; load × ~0.9 (R08 D) |
| Hunger | 231/tick = 13.3 standard units/day | same | 1 unit ≙ 165 kcal at 2 200 kcal/day |
| Step energy, climb | 150; 40 per dm up | same, on `i32` dm | fatigue scale, not kcal; invented relief keeps its numbers; re-fit with real relief |
| Fall | descent ≥ 30 dm between cells | `drop ≥ 30` (2.2) | lead decision 3 |
| Wade, freeze, stagnant | 3 / 10 / 10 dm | same | already real depths |
| Drink; eat | deepest water in the 3 × 3; own cell, 1 unit per tick | same | water within 150 m; gap G2 |
| Patch stock (cap at richness 255) | fruit 110, berry 55, nut 36, greens 15, roots 11, mushroom 6, grass 4 | same | 2.4 |
| Sight; night; cry | 4; 1–2; 6 cells | same = 300 m; 75–150 m; 450 m | no reference contradicts |
| Contact, huddle, mate, nurse, feed, carry | Chebyshev ≤ 1 | same, read as «in the same camp, up to 150 m» | gap G3 |
| Mother and child (`STAY_NEAR`, `CHILD_RANGE`, `HAND_BACK_RANGE`) | 3; 2; 8 cells | same = 225; 150; 600 m | gap G3 |
| Bad water; death-fact search; audit care tables | 2; 64 and 40; 3, 5, 10 cells | same = 150 m; 4.8 and 3 km; 225–750 m | read in metres |
| Wound rest | 120 steps/day | same = 9 km | more plausible than before |
| Founders | 13 × 13 scatter, pair adjacent, land ≤ 3 cells from water | same, inside the start window (3.5) | |
| Water level | 8th percentile of the map (`water_percent`) | fixed `water_level_dm = 300`, 8 % on average | no whole map (3.4) |
| Richness | `richness_total` by map-wide normalisation | `richness_scale` ‰ per species, same mean per 16 384 patches | no whole map (3.4) |
| Placement (`patch_spacing`, `water_dist`, slope, height) | cells, dm | same numbers; `water_dist` exact to 16, «far» beyond | invented ground keeps its look |
| World size | `width`, `height` 16..=4096 | none; `|x|, |y| ≤ MAX_COORD = 1 << 24` | lead decision 4 |

### 2.4 Plausibility against the research

- Area: today's map read as patches is 9.6 × 9.6 km = 92 km² = 9 216 ha; ten agents = 0.11 persons/km².
- Yield: 99 942–105 108 standard units per year on it = 10.8–11.4 units/ha/year ≈ 1 800 kcal/ha/year ≈ 5 kcal/ha/day. One adult needs the growth of about 440 ha: 0.22 adults/km² at full harvest. Hadza: 0.24–0.30 persons/km², 100–125 km² per camp of 30 (R08 C). Lean, in range: keep.
- Full patches: berry 55 units = 4.1 adult-days = 9 100 kcal per patch = 16 000 kcal/ha (6–10 kg per patch, 11–18 kg/ha, at 92–145 kcal/100 g, R04 4.4); fruit 110 = 9.9 adult-days, a few trees' worth (a dum palm gives 50 kg a year, R04:274); nut 36 = 5.4; roots 11 = 1.0; grass 4 = 0.14. Keep.
- Day range: bounding box of a day 34–43 cells = 2.6–3.2 km; tubers within 5 km, berries 4–6 km (R08 D). Keep.
- One day range (129 × 129 patches, 93 km²) grows food for about 20 adults at full harvest: a larger group has to move more often or split (section 6).

Known gaps, written into `docs/living-world.md`, not fixed in stage 1:
- G1. Daily path 255–282 steps = 19–21 km (37–41 km in lean months) against 6–8 km (women) and 11–14 km (men): walking costs no food. The lever, if the lead reopens it: walking is 6.7–11 % of a Hadza day's energy for 5.8–11.4 km (R08 D) = 240–290 hunger per step; it prices roaming without a fence, raises food need by about 19 % and so re-balances parts 1–3.
- G2. A unit per minute = 9 900 kcal/h on berries against 1 400–4 000 (roots at 3 000 are inside 900–3 500, R04:136-140). Time on food (walking 3.6–4.3 h, eating 13 min) is near "foraging ~4 h a day" on the yearly mean; in lean months walking takes 8–9 h.
- G3. «Adjacent» spans up to 150 m, a child «beside» its mother up to 225 m; Hadza nearest neighbour is 3 m (women), 63 m (men).

## 3. Coordinates, chunks, source

### 3.1 Types (new `genesis-core/src/chunk.rs`)

```rust
pub const CHUNK: i32 = 64;  pub const CHUNK_CELLS: usize = 4096;
pub const BLOCK: i32 = 8;             // 8 × 8 blocks per chunk = one u64
pub const ACTIVE_RADIUS: i32 = 16;    // = largest sight, cry and command radius
pub const MAX_COORD: i32 = 1 << 24;   // 1.26 million km

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChunkPos { pub cy: i32, pub cx: i32 }      // field order = map order (row-major)
pub fn chunk_of(p: Pos) -> (ChunkPos, u16)            // cx = x >> 6; li = (y & 63) * 64 + (x & 63)
pub fn pack2(a: i32, b: i32) -> u64                   // (a as u32 as u64) << 32 | (b as u32 as u64)
```

`Pos { x: i32, y: i32 }` is unchanged. Divisions are arithmetic shifts or `div_euclid`. A move, spawn or command beyond `MAX_COORD` is refused (`RejectReason::OutOfBounds`, kept for this alone).

### 3.2 Chunk size N = 64

- Multiple of 16 (the scene's bake tiles); 4 096 cells fit a `u16` local index; 8 × 8 blocks fit one `u64`. An agent's active box (33 × 33) touches at most 2 × 2 chunks, and 2 × 2 chunks are exactly today's 128 × 128 map: the start window and the daily statistics use that (3.5, 5.4).
- Generation 0.8–1.6 ms at today's cost per cell (128²: 3–6 ms = 30–60 ticks); page payload 41 KB against 164 KB. With 32: four times the entries and requests for no gain.

### 3.3 The source trait

```rust
pub struct ChunkBase { pub pos: ChunkPos,
    pub elevation: Box<[i32]>, pub basin: Box<[u8]>, pub rugged: Box<[u8]>,
    pub species: Box<[u16]>, pub richness: Box<[u8]> }           // CHUNK_CELLS each, row-major
pub trait ChunkSource: Send + Sync {
    fn spec(&self) -> &TerrainSpec;        // kind, version, content hash: part of the config digest
    /// A pure function of (self, pos, catalog): no interior state, no dependence on
    /// which other chunks were generated, or when.
    fn generate(&self, pos: ChunkPos, catalog: &Catalog) -> ChunkBase;
    /// Relief and water of the 64 blocks without generating the chunk (page, far zoom).
    /// Default: reduce `generate`. Procedural: 64 point samples of the elevation noise.
    fn sketch(&self, pos: ChunkPos, catalog: &Catalog) -> CoarseTile;
}
pub struct CoarseTile(pub [CoarseBlock; 64]);   // elevation_m: i16, water: u8 (share), species: u8 (255 = none or not computed)
pub enum TerrainSpec {                     // params.rs, append-only; replaces width, height, water_percent
    Procedural(ProcParams),                // stage 2: Earth { pack: PackRef, content_hash: [u8; 32] }
}
pub struct ProcParams { pub water_level_dm: i32 /* 300 */, pub rugged_permille: u16 /* 790 */ }
```

`World` owns `source: Box<dyn ChunkSource>` built from `config.terrain`, and a `BaseCache` (3.6); `genesis-view` builds a second instance for its own thread. Stage 2 adds `EarthSource` (a ~1 km data pack and the seed → 75 m patches; its `sketch` is the pack itself) and one enum variant; `content_hash` binds the data file into `config_digest`: a changed file is another world, not a late divergence. `ChunkBase` is never stored, so stage 2 may add fields without a format bump. Tests use a `FlatSource` through `World::with_source`.

### 3.4 Procedural source (`terrain.rs`)

Everything is computed from absolute cell coordinates: seams do not exist and load order cannot matter.

- **Noise.** `lattice_row(layer, ly, lx0, n) → n values 0..=1000` is the only access to the noise. One ChaCha8 generator per layer (`stream(seed, 0, Subsystem::Lattice, layer_key, 0)`, built once); per row `set_stream(ly as u32 as u64)` and `set_word_pos((lx0 as u32 ^ 0x8000_0000) as u128)`, then exactly one `next_u32` per point, value = `(word as u64 × 1001) >> 32` (`below` may draw twice and is not used). A point's value depends on (layer, lx, ly) alone, never on earlier draws (`set_stream` keeps the word position, hence the explicit one); a row costs one seek, not one per point. `lx = x.div_euclid(spacing)`. Layers: elevation octaves 0–2 (spacing 32/16/8, weights 4 : 2 : 1, sum / 7), forest 11 (spacing 20), one per species keyed by `id_key(id)` or shared through `patch_of`. `smooth` is unchanged.
- **Water.** `basin = min(water_level_dm − e + 1, 255)` where `e ≤ water_level_dm`. 300 dm is the 8th percentile of this noise.
- **Distance to water** = Manhattan distance to the nearest basin patch, exact up to `WATER_DIST_CAP = 16` from a 16-cell halo, `WATER_FAR` beyond. The pack loader refuses a finite `water_dist` bound above 16 (Russian error naming the file); open ranges accept `WATER_FAR`. Slope and `R(c)` use a one-cell halo.
- **Thinning.** One stream per species and chunk, `stream(seed, 0, Subsystem::ChunkFlora, id_key(species), pack2(cx, cy))`, one draw per cell in row order, used or not (adding a species still moves nothing). Species choice: first fit in catalog order, as today.
- **Richness.** `raw` as today; `richness = clamp(raw × richness_scale / 1000, 1, 255)`. `richness_scale` (new pack field; `richness_total` stays as the documented target «per 16 384 patches») comes from `--calibrate-terrain`: over 32 × 32 chunks, seeds 1/7/42, the mean richness sum per 16 384 patches equals `richness_total` within 2 %.
- `Subsystem` gains `Lattice = 11`, `ChunkFlora = 12`; `Terrain = 1` and `Flora = 5` are retired, never reused. No rule stream is keyed by cell or iteration order (all are per agent and tick, or per day), so chunk order cannot leak into rules.
- Cost target ≤ 0.6 ms per chunk: interpolate along rows, evaluate species layers for land only.

### 3.5 Start area and presets

`find_start(config)` runs once at genesis.
1. Candidates are windows of 2 × 2 chunks. Window 0 is chunks (−1..=0, −1..=0), centred on the origin; the others shift it by whole chunks, ring by ring up to ring 6, row-major inside a ring.
2. The first window wins in which (a) basin patches are 4–14 %; (b) at least 50 land patches lie within 3 of water; (c) peak edible food is 59 000–68 000 units (95–110 % of today's maps, 62 000; the pack's nominal is 68 000); (d) every species' richness sum is 75–125 % of its `richness_total` (winter foods are present); (e) at least 30 % of the basin patches are deeper than the largest `water_drop` of the first year (today 31–71 % of the water is left in late August). If none qualifies, the smallest summed relative miss wins and `genesis new` says so.
3. Inside the window today's rule runs unchanged: candidates in row-major order, the centre drawn from `stream(seed, 0, Spawn, 0, 0)`, the group scattered ±6, the pair side by side. **`WorldState.start` is this drawn centre** (the page's "start"; test: at tick 0 every founder is within 6 patches of it). The window itself is the first census window (5.4) and is not stored separately.

"Group" and "Founding pair" keep ids, numbers and innate package. `genesis new --size` is removed ("the --size option is no longer needed: the world has no edge").

### 3.6 Base cache

A slab of bases and a `BTreeMap<ChunkPos, slot>`: every active chunk plus up to `BASE_CACHE_EXTRA = 192` others, evicted by least recent use in ticks (36.9 KB per base). A lookup outside the cache generates on demand. A cached base keeps its settle mark (`settled_through`, 4.3), so a chunk that toggles on a border is not rescanned on every wake. The cache is invisible: not hashed, not stored; a run with no extra slots gives the same hashes. Hot paths resolve the chunk once per row of a sight box or per `CellCache` box; `Env` methods take `Pos` or a resolved `(&ChunkBase, li)`, never `idx: usize`.

## 4. Chunk life cycle

### 4.1 Active set

`active(state)` = the chunks that intersect the Chebyshev box of radius 16 around any living agent, asleep or awake. It is a pure function of the positions in the hashed state: no hysteresis, no memory (hysteresis lives in the cache only). At most 4 chunks per agent. It is recomputed in every step once positions are final (after Lifecycle), before the next observations. Implementation (all three are caches of pure functions of hashed state, kept in scratch): each agent's last chunk box (four integers), and the set is rebuilt only when a box changed; settle runs at hour ends and on waking; discovery runs only for agents whose position, sight radius or sleep state changed since the previous tick. 16 is enough: within a tick an agent reads its sight box (≤ 16), hears cries (≤ 16), tests the cell it steps to, the 3 × 3 around it for water and warmth, and its own cell for food.

### 4.2 What sleeps

| Thing | State per patch | Asleep |
|---|---|---|
| Water depth, ice, snow, air, light | none: `f(base, Now)` | nothing to do |
| Plant, untouched | none: `f(species, richness, day)` | nothing to do |
| Plant, eaten from | `eaten { units, since, season }` | self-timed: closed form in (`since`, now, flora table) |
| Operator food | `extra` | does not grow or spoil |
| Corpses | none: `dead` is a global list with positions | not affected |
| Agents | global stores | never asleep: they make chunks active |

Global systems need no cells: `ClimateTable` and `FloraTable` are pure functions of (config, day), kept from 800 days before the start; `Now` is computed once per tick for the whole world, wherever the agents are; a patch applies it through its base. Sky (stage 3) and hazards (stage 7) take the same shape: a global table by day, applied per patch on read.

### 4.3 The one rule that is not self-timed

Today the Flora system drops, at every hour end, each record that equals the untouched plant: a fruiting record of a past season, an empty record, a vegetative record with `units + grown ≥ cap of the day`. For vegetative plants this is a rule, not housekeeping: once dropped on a day with a low cap, the plant is full when the cap rises. A sleeping chunk that skipped it would offer less food than a ticking one.

`settle(delta, base, upto)` (new, `flora.rs`) reproduces it. For each record, with `H` = the hour ends in `[since, upto]`:
- `extra > 0`: keep. No `eaten`, no `extra`: drop. Fruiting: drop iff `season ≠ season(day(upto))`.
- Vegetative: drop iff some `h ∈ H` has `units + grown(since → h) × richness × regrowth / 25 500 000 ≥ cap(day(h))`. `grown` is monotone and the cap constant within a day, so only the last hour end of each calendar day is tested, and the scan stops at the first hit. An in-memory mark per cached chunk (`settled_through`) limits `H` to hours not yet tested; with no mark the scan starts at `since`.

The Flora system becomes: at the end of every step, settle every active chunk that has a delta up to the last hour end, and remove a delta that became empty. Companion rules:
- A command at tick `t` (`AddFood`, `ClearFood`: the chunks it touches; `SetRegrowth`: every stored chunk, bases on demand) first settles through the hour ends strictly before `t`; the step's own pass then tests `t`. This is today's order: commands run before Flora. Commands neither wake nor discover.
- When a record's `extra` reaches 0, the `eaten` part of a **vegetative** record is re-based to `{ units: stock now, since: now }`, so that «every hour end since `since`» is exactly the set of hours at which the clean-up could have acted (operator food only; may differ from today by one unit of rounding). A fruiting record is left as it is: its `units` is the amount taken this season.
- **Sweep.** `WorldState.sweep: ChunkPos` is a cursor. At every hour end, after the active chunks, the next `SWEEP = 2` stored chunks after it in map order (wrapping) are settled through that hour end and the cursor moves on. A function of hashed state only (never of load order or cache); at most two base generations per hour. Without it droppable records wait for ever on ground nobody returns to. With it every stored chunk is visited every `stored / 48` days and the store holds live differences only: about one season of eating (at most ≈ 17 000 records, 220 KB, at 10–15 agents).

### 4.4 Proof sketch

A. *Inputs.* `settle` reads the record, the base (pure in config and position), `regrowth_percent` (constant since `since`, because `SetRegrowth` settles and re-bases) and the flora table (pure in config and day): the result depends on (state at sleep, wake tick, global history), never on the cache, the clock or another chunk.

B. *Same food as a world where every chunk ticks.* There a vegetative record is dropped at the first hour end `h*` where the condition holds. Here it is dropped at the first step end at or after `h*` at which its chunk is active or swept, which precedes any observation or action that can read the patch (4.1). Between the two nothing reads it: rules read food only in active chunks, commands settle first, statistics and the page use `would_drop` (the same predicate, no mutation). Before `h*` both worlds evaluate the same closed form; after the drop both read the untouched plant; a fruiting record of a past season is ignored by the reader, dropped or not. So every food value a rule reads is equal, and so is every trajectory.

C. *Idempotent.* Invariant after every step: no record of an active chunk meets the condition at any hour end in `[since, last hour end]`. A world loaded from a snapshot has no marks, scans from `since`, finds nothing and continues identically: the snapshot needs no list of who was awake. The stored record set differs from the always-ticking world (a droppable record waits in a sleeping chunk until the sweep reaches it) but is a pure function of positions, commands and the sweep cursor, all hashed.

Cost: one test per record per hour in active chunks (as today); on waking at most one test per record per day asleep, normally ending within the plant's regrowth time. Limit: settle of one chunk ≤ 1 ms (8.4); if exceeded, add a per-species range-minimum table over day caps (exact, O(log days)).

Contract for later stages (herds, fire, floods): a delta field carries its own clock, or the chunk delta stores `asleep_since`; catch-up is a function of (delta, that tick, wake tick, global tables); exact where possible, otherwise the approximation and its error are written into `docs/living-world.md`.

## 5. Storage and determinism

### 5.1 State

```rust
pub struct WorldState {                                  // field order = snapshot format
    tick, next_entity, next_event, pos, body, life, activity, health, reproduction,   // unchanged
    pub start: Pos,                                      // new
    pub chunks: BTreeMap<ChunkPos, ChunkDelta>,          // replaces plants
    pub discovered: BTreeMap<ChunkPos, Discovery>,       // new
    pub census: ChunkPos,                                // new (5.4)
    pub sweep: ChunkPos,                                 // new (4.3)
    regrowth_percent, eaten, day_counts, dead,           // unchanged
}
pub struct ChunkDelta { pub plants: BTreeMap<u16, PlantRecord> }      // key = local index; never empty
pub struct Discovery { pub tick: Tick, pub by: EntityId, pub blocks: [u8; 8] }   // bit (ly/8)*8 + lx/8
```

A chunk without a delta has no entry: zero bytes in the snapshot and in the hash. `from_state` checks local index < 4096, no empty delta, `by < next_entity`, coordinates within `MAX_COORD`, and generates only the active chunks.

**Discovery** is operator knowledge. At the end of each step the blocks that intersect the sight box of each awake agent (radius of that tick's light and its sight gene) are OR-ed into `discovered`. A chunk's first entry records the tick and the lowest id among the agents who saw it that tick, and emits `EventKind::ChunkDiscovered { cx, cy }` (appended, importance 1, never observed by agents; several in one tick are emitted in ascending `ChunkPos`, because event ids are hashed). No rule system and no `observe` path may read `discovered` (a test like `tests/purity.rs` checks).

### 5.2 Hash

`state_hash = BLAKE3(derive "genesis.state.v3"; RULES_VERSION ‖ config_digest ‖ postcard(HashedState))`. `HashedState` = the `WorldState` fields in order with three replacements: `chunks` → `chunks_len: u32, chunks_root: [u8; 32]`; `discovered` → `discovered_len, discovered_root`; `dead` → `dead_len, dead_digest` (chain: `d₀ = 0`, `dₙ₊₁ = BLAKE3("genesis.dead.v1"; dₙ ‖ postcard(entryₙ))`), which takes the ever-growing list out of the per-tick serialisation.

A root is a set hash: the sum (four little-endian `u64` lanes, wrapping) of `BLAKE3("genesis.chunk.v1" or "genesis.seen.v1"; cx ‖ cy ‖ postcard(entry))` over all entries. A change costs one subtraction and one addition (entry digests cached in `World`, rebuilt on load), and no order is involved. `Scratch::plants_changed` becomes `dirty_chunks: BTreeSet<ChunkPos>`; debug builds recompute both roots every tick and assert.

An incremental sum does not heal, so at every snapshot write both roots are recomputed from the entries, in release builds too (O(entries), once a day); a mismatch stops the run ("internal error: the cell checksum did not match, the world is stopped"). A snapshot above the 64 MiB frame limit stops the run with a Russian error instead of writing a file no reader accepts; `genesis run` and `open` print each unreadable snapshot instead of only counting it. Limit, written into `docs/living-world.md`: four 64-bit lanes guard against accidents, not a forger (about 2³¹ work with 2¹⁵ forged entries); `verify` replays from genesis and never trusts a snapshot.

Not hashed, as today: bases, cache, climate and flora tables, `now`, settle marks, brain memory.

### 5.3 Replay, verify, versions

- Lazy generation is safe because a base is a pure function of (config, position), the active set is a pure function of hashed state, and sleeping state carries its own clock: replay from genesis (`verify`), from any snapshot (resume) and an uninterrupted run reach the same hashes.
- `RULES_VERSION = 5`, `FORMAT_VERSION = 6`, brain `VERSION = 16`, pack.json version 4. A rules 4 / format 5 world is refused with the existing `OldRules` text ("the world was created by an old rules version (v4); create a new world with genesis new …"); `genesis-runtime/tests/runtime.rs:494-521` gains that case. `GOLDEN_DAY_ONE` is re-pinned with a paragraph naming stage 1 and the old value. System versions of Actions, HealthRules and Flora are bumped. Flora keeps its place and does the settle; a last system `genesis.chunks` (discovery, base cache) is appended. The active set is computed once per step, after Lifecycle, and shared by both.
- Unchanged: `RunHeader` layout, `WalRecord`, `TickInputs`, frames, chain formula, hourly segments. The passport's `config_json` lists `terrain` instead of `width`, `height`.

### 5.4 Daily statistics without a map

`DayStats.food`, `water_cells`, `frozen_cells` were whole-map totals, and `verify` compares them. New domain: the **census window**, 2 × 2 chunks around the group. At day end the lower median of the living agents' x and of their y is taken; if that point lies outside the current window, `census` is re-anchored to the 2 × 2 block centred nearest to it. `DayStats` gains `area: ChunkPos`, `food_peak`, `basin_cells`, `stored_chunks`, `discovered_chunks`, `records`. Records of sleeping chunks are read through `would_drop`. The audit and the chronicle use ratios (`food / food_peak`, `water_cells / basin_cells`), which do not jump when the window moves; the audit's `production()` and species tables use the start window.

### 5.5 Expected sizes

- Untouched chunk 0 bytes; plant record 11–14 bytes plus ≈ 6 per chunk entry; discovery entry ≈ 21 bytes per chunk (23 km²).
- Snapshot: today 37 KB at day 30, about 95 KB at one year. On open ground expect 200–250 KB at one to two years with 10–15 agents: the brain checkpoint grows to 8–12 KB per mind and records add 60–100 KB; 1–1.5 MB at 60–80 agents; seven are kept. Everything is bounded (regions evict, minds of the dead are dropped, the sweep bounds records). The 64 MiB frame holds about 3 million discovered chunks.
- Memory: core bases ≤ (4 × agents + 192) × 36.9 KB = 8.6 MB at 10 agents, 16 MB at 60; view 256 bases (9.4 MB) and 16 384 coarse tiles (4 MB).
- Folder: 44 MB per simulated year at 10 agents (WAL 19.5, hash log 22.6, chain 1.3, events 1.1), none of it terrain. 100 years ≈ 4.4 GB at a constant 10 agents, ≈ 11 GB at 60; stage 1 adds under 1 MB. `genesis bench` prints the folder recursively per file and this extrapolation.
- Opening: `Derived::open` collects every entry before the snapshot into a vector it then drops (`derived.rs:54-78`): 2.1 GB of transient memory at 100 years. Task B makes it skip them unread.

## 6. Brain (v16)

Place memory is keyed by absolute signed coordinates and capped by constants (`water` 64, `food` 160, `regions` 1024 of 8 × 8 cells, …); `region_of` uses `div_euclid`. Needed: `View::new` always gets the full square; `Edges` and `note_edges` are removed; elevations are `i32`; `CellObs.rugged` is carried and unused (test: decisions are identical on two runs that differ only in `rugged`). New test: region memory filled past 1 024.

**What keeps the group together: an innate attachment to a camp.** Today `Edges::inside` limits `unseen_region` and `explore_target`: a permanent boundary all agents share. It is replaced by one each adult carries:

```rust
struct Camp { x: i32, y: i32, since: Tick, lean: u32 /* last 30 nights, a bit each */, away: u8, alone: u8, free: bool,
              dusk: Option<u16> /* minute of day of the last nightfall it saw */ }
const DAY_RANGE: i32 = 64;         // "an hour's walk", 4.8 km: tubers within 5 km, berries 4–6 km (R08 D)
const CAMP_RADIUS: i32 = 10;       // = HOME_RANGE
const AWAY_NIGHTS: u8 = 3;    const ALONE_NIGHTS: u8 = 3;    const SETTLE_NIGHTS: u8 = 6;
const LEAN_HUNGER: u32 = 600_000;  const LEAN_NIGHTS: u32 = 8;    const MIN_STAY: Tick = 30 * TICKS_PER_DAY;
const DUSK_MARGIN: Tick = 20;      const TRAIL_MEMORY: Tick = 3 * TICKS_PER_DAY;
```

1. **Camp** = the first place the agent falls asleep at night (naps do not count; today `fall_asleep` rewrites `home` on every sleep). It is sticky: one night elsewhere never moves it. It moves only (a) by a lean release (rule 4), or (b) after `AWAY_NIGHTS` consecutive nights slept farther than `CAMP_RADIUS` from it, in company or not: then it is the place of the last of them. Agents tell each other nothing: camps coincide because agents come back to the same place and sleep side by side.
2. **Day range.** `in_range` = within `DAY_RANGE` of the camp. It filters what `Edges::inside` filtered, and remembered food and water targets unless hunger or thirst is critical: survival beats attachment. The range box is 129 × 129 patches, the size of today's map, so the group eats down an area like today's; whether the balance carries over is measured (8.1, 8.2), not assumed.
3. **Evening return, by a learned hour.** Light gives no warning: it is flat until 15 minutes before sunset and at night level 30 minutes later, and its day value depends on the weather. So the agent remembers the minute of day at which it last saw the light fall below `NIGHT` (its own experience; `obs.tick` is observed) and, with no critical need, sets off for the camp when `minutes left ≤ distance to camp ÷ own pace + DUSK_MARGIN` (pace = the share of its recent move attempts that moved it; weather shifts dusk by up to 14 minutes), or when tired. Before a first dusk is remembered it behaves as v15. In `night()`: needs that cannot wait come first, as today; then, away from the camp and within `DAY_RANGE + 16` of it, walking to the camp outranks «lie down beside someone in sight» unless that one is asleep; within `CAMP_RADIUS` today's code runs unchanged.
4. **Moving camp.** Each night's sleep records whether hunger was ≥ `LEAN_HUNGER`. With `LEAN_NIGHTS` lean nights among the last 30 and a camp at least `MIN_STAY` old, the agent is *free*: range and return stop binding. Its new camp is the first place it falls asleep at night fed and farther than `DAY_RANGE` from the old one, or else the place of its `SETTLE_NIGHTS`-th night away; the lean bits are cleared and `MIN_STAY` starts again. A camp is thus left only after scarcity has been lived through, and not again for a month: **the scarcity targets of part 1 stay binding as they are, and migration gives way**.
5. **Finding the others.** After `ALONE_NIGHTS` nights at the camp with nobody within `CAMP_RADIUS` the agent is free too, walks to where it last saw a known agent (remembered for `TRAIL_MEMORY`, not 90 ticks), and its camp is the first place it sleeps beside another.
6. **Children and carers.** An agent below `kin::CHILD_SIZE` (about 8 years) has no camp, range or return: `tend()` and `stay_near_carer` stand as today and outrank every camp drive; it gets a camp the first night it sleeps at that size or above. A carer does not start the return while a dependant of hers is in sight and not beside her. Test in `tests/care.rs`: mother lean and free, child fed, the camp moves: together on each of the next 10 nights.

Honest limits. Free agents leave on different days and nothing in v15 keeps walkers together by day, so the group can split with no promise of a reunion: items 12a–13 measure it, part 3 judges it. The constants are starting values, tuned by task C. **Gate:** if the moving camp cannot meet 8.1 and 8.2, stage 1 ships with rule 4 switched off (a camp that hunger never moves: an honest invisible fence of today's size); the owner is then told that the group stays within about 10 km and the ground beyond is seen only with "Show all land". Mode C is intact: no agent is told what is food, kin or danger; the camp is a place it slept at itself.

Innate package (C hands the text to F): added "Attachment to the camp", "Daily round within an hour's walk", "Return by evening at the usual hour", "Moving camp after a hungry month", "Memory of where kin were seen"; removed "Map edges"; `rugged` is listed under "what the agent sees", not here. The memory summary shows the camp, nights there, lean nights.

## 7. API and page

`/v1` is kept with breaking changes, as in parts 1–3; `docs/api-v1.md`, `docs/openapi-v1.json`, `tests/api.rs` and the mock change together (the route-table test checks both directions).

### 7.1 Server (`genesis-view`)

Removed: `GET /v1/terrain`, `GET /v1/layers/plants|food|water|trail`; `WorldInfo.width`, `height`, `sea_level`, `max_elevation`. Kept: `/v1/layers/disease`, `/v1/track`, frames with absolute `i32` positions. Binary answers are little-endian.

`GET /v1/world` gains
```json
"map": { "cell_m": 75, "chunk": 64, "block": 8, "start": {"x": 12, "y": -7},
         "source": {"kind": "procedural", "version": 1},
         "fall_drop_dm": 30, "max_food_cap": 110, "reveal": true }
```
`reveal`: this caller may see undiscovered ground = owner key and profile feature `ui.reveal_terrain` (new in genesis-access; on for class `personal`, off for `public` by the missing-feature rule).

**One fog rule for every map route:** a chunk without a discovery entry is served only to a caller with `map.reveal` who asks `reveal=1`. Otherwise the chunk route answers 403 `type: "undiscovered"` (`disabled-by-publication-profile` when `reveal=1` is asked without the right), live skips the chunk, coarse marks it absent. Fog over unseen blocks inside a discovered chunk is drawn by the page from the mask. It is a display rule, not secrecy: `seed` is public, so invented ground can be computed by anyone.

`GET /v1/map/discovered[?since=<version>][&after=cx:cy]`
```json
{ "version": 412, "tick": 123456, "full": true, "bounds": {"cx0": -3, "cy0": -2, "cx1": 4, "cy1": 3},
  "chunks": [[0, 0, 0, 3, "ffffffffffffffff"], [1, 0, 2210, 7, "0103070f1f3f7fff"]] }
```
Entry: `cx, cy, first_seen_tick, by_agent, blocks` (16 hex digits = 8 bytes; byte = block row from the north, bit 0 = west). `bounds` are inclusive. `version` = the number of set block bits in the world, so it survives restarts. With `since`: only entries changed after that version, `full: false` (change marks live in memory; after a restart every entry counts as changed; a `since` above the current version gets a full answer). At most 4 096 entries per answer, in map order; `next: [cx, cy]` when more remain (continue with `after`). `Frame` gains `map: { version, chunks }`; the page refetches when the version moves.

`GET /v1/map/chunk/{cx}/{cy}[?reveal=1]` → 16 + 10 × 4096 = 40 976 bytes: `"GNCK"`, `u16` version 1, `u16` N, `i32` cx, `i32` cy, then planes in row order: elevation `i32` dm, basin `u8`, rugged `u8`, hillshade `u8`, species `u8` (255 none), richness `u8`, food cap `u8`. Static: `ETag` (config digest prefix and coordinates), `Cache-Control: no-cache`.

`GET /v1/map/live?chunks=cx:cy,…[&reveal=1]` (1–16 chunks; more, or a malformed list → 400) → 24 bytes `"GNLV"`, `u16` version 1, `u16` N, `u64` tick, `u32` water version, `u16` count, `u16` 0; per served chunk `i32` cx, `i32` cy and four planes of 4 096 `u8`: food units (255 = that or more), water depth dm, flags (bit 0 ice, 1 stagnant, 2 snow), trail = `255 × √(min(visits, 24) / 24)`, at least 1 where visited. ≤ 262 KB; one tick for the whole answer.

`GET /v1/map/coarse?cx0=&cy0=&w=&h=[&reveal=1]` (`w, h ≤ 16`) → 20 bytes `"GNCO"`, `u16` version 1, `u16` N, `i32` cx0, `i32` cy0, `u16` w, `u16` h; per chunk in row order a presence byte (0 absent, 1 full, 2 relief only) and, if present, 64 blocks × 4 bytes (mean elevation `i16` m, water share `u8`, dominant species `u8`, 255 = none or not computed): ≤ 66 KB. Discovered chunks are reduced from their base (1); undiscovered ones, for a revealing caller, come from `ChunkSource::sketch` (2) and never cost a full base.

`GET /v1/stats`: `food[species][day]`, `water_cells`, `frozen_cells` become values of that day's census window (5.4). Added per day: `area` (`[cx, cy]`), `food_peak`, `basin_cells`, `food_share`, `water_share` (‰), `stored_chunks`, `discovered_chunks`, `records`. Charts and texts use the shares, which do not jump when the window moves ("Drought: less than half the water around the group is left — N %", without "of max cells"). Events gain the kind `chunk_discovered` (`cx`, `cy`, the finder), hidden from the default list. Agent detail gains the camp, nights there, lean nights.

Threads. The HTTP thread still never touches `World`. `Shared` holds its own `ChunkSource`, climate and flora tables, a base cache (256 chunks) and a coarse-tile cache (16 384 tiles, filled whenever a base is generated). `publish` (simulation thread, once a second) hands over raw state only and **never touches the core's base cache**: the tick, `now`, `regrowth_percent`, an `Arc` of each chunk delta and discovery entry changed since the last publish (`World` keeps that set, unhashed) and the keys removed. The handler computes food for the chunks of its own request with pure core functions (`record_units`, `would_drop`, `untouched_units`): sleeping chunks show caught-up food. Generation in handlers runs under `spawn_blocking`. `trail_counts` becomes a sparse map per chunk; `cell()`, `land_around`, `nearest` read through the view's cache. Operator commands are accepted at any coordinate within `MAX_COORD`, discovered or not; they create a delta and do not discover ("outside the W×H map" → "too far from the start"). Hillshade: Horn's formula on a one-cell halo with today's vertical scale, a visual constant. Texts in "steps", "cells" switch to metres and kilometres. The chronicle gains "The group has gone N km from the start" (10, 25, 50, 100 km).

### 7.2 Client

- `api.ts`: the four map routes, `WorldInfo.map`, `Frame.map`, new stats fields; terrain and layer calls removed. `terrain.ts`: `parseChunk`, `parseLive`, `parseCoarse`; colouring on a window.
- `worlddata.ts`: a chunk store: static chunks (LRU 256 ≈ 10 MB), coarse tiles, the discovery list, live planes: 16 chunks per request, one request per second, nearest the screen centre first.
- `scene/cells.ts`: a sliding window of K × K chunks (K = 5 at detail zoom) with a world-cell origin, `i = (y − oy)·W + (x − ox)`; position-seeded art (`spotOf`, `clump`, `hash2`) takes world coordinates; cliff art where `rugged ≥ fall_drop_dm`.
- `scene/chunks.ts`: tiles keyed by world tile coordinates, allocated when first visible, evicted outside the window (cap 160 tiles ≈ 42 MB); border tiles re-bake when the neighbour chunk arrives.
- `scene/camera.ts`: bounds = discovered extent + one chunk (none with the switch on); far steps 1, 1/2, 1/4 px per cell below today's 2 px.
- `scene/overview.ts`, `scene/minimap.ts`: per-chunk rasters at 2 px per cell for today's overview steps; far steps and minimap from coarse data; fog = flat dark tone with a soft edge over unseen blocks. Minimap extent = the discovered bounds, from 3 × 3 up to 16 × 16 chunks (77 km); beyond that a square of that size centred on the camera, the start mark pinned to the rim.
- `scene/view.ts`: window management, fog edge instead of edge mist, "Fit to window" → "To the group" (largest cluster if the group is split) and "All explored land", a 1 km scale bar; pick hints without "beyond the map edge" and raw cells.
- `layers.ts`: cell layers (plants, food, temperature, trails, diseases) at detail and overview steps from the loaded chunks; off at far steps with the hint "Zoom in to see the layer"; legends say "on the cell".
- `main.ts`: tooltip "3.2 km east, 1.1 km north of the start · elevation 62 m · roughness 1.4 m"; `panels/agent.ts`: position and camp in km from the start, nights at the camp, lean nights; `panels/stats.ts`: shares and the window's place; `panels/console.ts`: "Radius (0–16 cells, up to 1.2 km)"; `index.html`: "Show all land" in the layers panel, shown only when `map.reveal`.
- `mock/server.mjs`: unbounded hashed-lattice terrain, the four routes with the fog rule, discovery growing as mock agents walk, `GENESIS_PROFILE=public` → `reveal: false`. `client/dist` rebuilt and committed.

## 8. Acceptance

Default climate, diseases on, no operator help, "Group" unless said, seeds 1/7/42. Every report puts today's value beside the new one.

### 8.1 Parts 1–3 targets that must still hold

Parts 1–2 (`genesis bench --audit --years 5`):
1. Food: yearly minimum ≤ 30 % of the maximum, as `food / food_peak` of the census window; species eaten per year ≥ 4.
2. Distinct cells per day in the leanest month ≥ 1.5 × the richest.
3. Water in late August ≤ 75 % of late February, as `water_cells / basin_cells`; dried remembered water places ≥ 1 per agent-year.
4. Critical need 1–15 % of the founders' time; founders alive ≥ 5 after year 1, ≥ 4 at the end.
5. Outside the comfort band ≥ 20 % of nights or days; neighbours beside a sleeper at night > 0.5.
6. Part 2 as documented: infection chain ≥ 3; time ill 2–15 %; aversion ≥ 80 %; bad water visited half as often; death from old age at 65–80 (60-year run).
7. Fall injuries 0.45–1.05 per agent-year; wound infections 2–5 per year (today 0.53–0.96; 3–4). Binding for 2.2; measured with brain v16 frozen.

Part 3 (30 years):
8. "Group" on six seeds (1, 7, 42, 2, 3, 4; today 16 / 12 / 6 alive on the first three: no margin): not extinct and 6–80 alive at year 30 on ≥ 5 of 6; births ≥ 10 and a third generation on ≥ 5 of 6.
9. Death before age 1 in 5–35 % of births, before 15 in 15–55 %; maternal deaths 0.3–4 %; twins ≤ 3 %; boys 40–60 %; birth interval 2–5 years; first birth at 17–28; no parent–child mating, sibling matings < 5 %; heredity slope 0.3–0.9, SD ≥ 50 %; infants with a living mother survive twice as often.
10. "Founding pair": ≥ 3 births per seed; more than 2 alive at year 30 in ≥ 2 of 3 seeds.

### 8.2 Cohesion and camp (2 years; item 13 over 5)

11. Awake with nobody within 32 cells ≤ 5 % of agent-time (today 1.7–2.6 %; without an edge 15–21 %).
12. Mean side of the group's bounding box ≤ 140 cells over all months (months with a camp move listed separately); others within 4 cells while awake ≥ 1.3 (today 1.5–1.8).
12a. Adult nights slept within `CAMP_RADIUS` of the own camp ≥ 80 %; camps of agents sleeping side by side at most `CAMP_RADIUS` apart in ≥ 90 % of such pairs; camp moves outside lean releases ≤ 2 per agent-year.
12b. Nights a child under 6 sleeps within 2 cells of its carer: not below today's share (measured on main first).
12c. Steps in the dark per agent-day: reported, at most twice today's 1.8–2.4.
13. Migration: the camp of the largest cluster moves 0.2–6 times per year on ≥ 2 of 3 seeds (a seed without a lean month, as 42 today, is reported). Reported too: length of the moves, days with two or more clusters.

### 8.3 Determinism

14. Base purity: for 200 chunk positions (negative included) `generate` gives the same bytes alone, after its neighbours and in reverse order; border cells equal a direct `cell_at(x, y)`; two source instances agree; a lattice point read after 0, 3 and 64 other draws has the same value.
15. Cache independence: 30 days with 0, 4 and 192 extra cache slots and with bases pre-generated in shuffled order → the same state hash at every tick.
16. Reopen: resume from a snapshot taken while chunks with deltas are asleep → every later hash equals the uninterrupted run; `verify` passes on both.
17. Settle: property test over random records, all species, sleeps up to 3 years: «settle on waking» = «tested every hour»; a core run equals, in every food value read, one whose `ACTIVE_RADIUS` is so large that nothing sleeps and one with `SWEEP = 0`.
18. View neutrality: a run with a client fetching chunk, live and coarse routes with `reveal=1` has the same hashes as one without a page.
19. Versions: new `GOLDEN_DAY_ONE`; a rules 4 / format 5 folder is refused in Russian; `discovered` is unreachable from `observe` and rule systems; the brain is blind to `rugged`.

### 8.4 Migration (`genesis bench --march 40`, new)

A scripted decision source walks ten agents 40 km east (533 patches) and back, eating where there is food; then brain v16 runs 30 days.
20. Active chunks ≤ 4 per agent at every tick; cached bases ≤ 4 × agents + 192; resident memory at the end within 20 MB of the start.
21. Chunk deltas at the far end ≤ 40; 30 days after the return no stored record has been droppable for more than 7 days, live ones are counted and printed; the stall of one `SetRegrowth` is printed.
22. Discovered chunks 9–40; logs (WAL, hashes, chain, events, stats) within 100 KB of a run of the same length without the walk, snapshots printed separately; `verify` passes; settle of any chunk ≤ 1 ms; no tick above 5 ms.

### 8.5 Speed and size (release, the 4-core baseline machine)

23. 10 agents with brain and logs: ≥ 10 000 ticks/s over 60 days (today 17 576) and over one year (today 13 900: the binding figure, margin 1.39 ×).
24. 60 agents, 7 days: ≥ 2 100 ticks/s (today 2 215, 5 % noise); replay without brain ≥ 8 500 (today 8 912).
25. `genesis new` ≤ 0.2 s; opening a 1-year world not slower than today; chunk generation ≤ 0.6 ms (hard limit 1.2 ms); `sketch` ≤ 20 µs.
26. Reported: folder after 1 and 2 years per file and the 100-year figure (≈ 4.4 GB at 10 agents); time and peak memory of opening the 2-year folder, extrapolated to 100 years.

### 8.6 Page at 1920 × 1080 (Chrome; mock and release binary)

27. First picture ≤ 2 s; the group centred; no request above 300 KB.
28. With the switch on, dragging 20 km any way shows no edge and no hole; with it off the camera stops one chunk beyond the discovered ground and shows fog, not a hole. Frame time ≤ 20 ms while panning at detail zoom; tile memory ≤ 60 MB.
29. Fog covers unseen blocks at every zoom; minimap and far overview show the discovered area, agents and start. The area visibly grows during the first simulated month of a fresh world; a `--march` world opens with its whole strip and a usable minimap.
30. "Show all land" lifts the fog for the owner (personal profile) and is absent for a keyless viewer of a `public` world, to whom the chunk, live and coarse routes give no undiscovered chunk (tested on all three).
31. Tooltip, agent card and list, legends, console and event texts give metres or kilometres from the start; no text says "cell", "steps", "N×N map"; the scale bar is right at every zoom; negative coordinates draw and pick correctly.
32. Layers, families, diseases, the replay timeline and console commands work across chunk borders.

## 9. Work breakdown

| Task | Owns | Needs | Done when |
|---|---|---|---|
| **L0 Day-0 commit (lead)** | `chunk.rs` types, `TerrainSpec` and `ProcParams` in `params.rs`, `lib.rs` exports; stubs `genesis-cli/src/calibrate.rs`, `march.rs` and their flags in `main.rs`; the measures of 8.2 moved from the scratch probes into `genesis-cli/src/audit/cohesion.rs`, on main as well | — | builds; `bench --audit` prints 8.2 for today's world |
| **A1 Source and chunks** | core `chunk.rs`, `terrain.rs`, `catalog.rs`, `rng.rs`; `genesis-pack` (`richness_scale`, loader checks); `calibrate.rs` | L0 | item 14; the table of 2.2 printed (790 the default); water 8 ± 0.5 %, richness within 2 %; `find_start` accepts within ring 3 on ≥ 5 of the six seeds (else the bands of 3.5 go back to the lead); ≤ 0.6 ms per chunk |
| **A2 World without an edge** | core `world.rs`, `env.rs`, `systems.rs`, `flora.rs`, `health.rs`, `obs.rs`, `params.rs`, `climate.rs`, `input.rs`, `stats.rs`, `reproduction.rs`, `event.rs`, `lib.rs`, `tests/*` | A1 types (`FlatSource` on day 1) | items 15, 17; no `in_bounds`, `idx: usize` or whole-map loop left; items 23–24 with brain v15, which spreads on open ground (the hard case), 23 over one year |
| **B Storage and tools** | `genesis-runtime`, `genesis-log` (size check); `genesis-cli` `main.rs`, `audit.rs`, `audit/health.rs`, `audit/life.rs`, `march.rs` | A2 | items 16, 19, 20–22, 26; audit on census and start windows; `open` in bounded memory |
| **C Brain v16** | `genesis-brain`; `audit/cohesion.rs` | L0; prototype at once on main with `--size 2048`; port after A2 | 8.2 and the 2-year part 1–2 targets on the stand-in, then on the real world; the gate of section 6 decided in the first week |
| **D View server** | `genesis-view/src/*` (`terrain.rs` → `map.rs`), `tests/api.rs`, `genesis-access`, `docs/api-v1.md`, `docs/openapi-v1.json` | A1 trait, A2 state | route-table test; item 18; layouts, limits and errors of 7.1 tested; the fog rule tested on three routes |
| **E Client and mock** | `client/src/**` (panels included), `client/mock/server.mjs`, `client/dist` | this spec (starts on the mock) | 8.6 on the mock, then on the binary |
| **F Audits and docs** (lead with B, C) | `docs/living-world.md` (sole owner: scale, rule table, gaps, innate text from C, audit tables); the final `GOLDEN_DAY_ONE` | all | 8.1–8.5 filled in |

Order: L0; then A1, C (prototype) and E (mock) together; A2 the same day on A1's types; B and D when A2 compiles; C ports when A2 lands. F last: `--calibrate-terrain`; audit 2 years × 3 seeds (falls with v16 frozen, cohesion); 5 years × 3; 30 years × 6 seeds "Group" and × 3 "Pair"; bench 10 and 60 agents; `--march 40`; page sweep. `GOLDEN_DAY_ONE` moves with A2, with brain v16 and with each calibration: whoever moves it updates the constant in a one-line commit naming the cause (the test stays alive); F pins and documents it once at the end. The stand-in has edges: C's audit prints the smallest distance of any agent to an edge, and a run that comes within 64 cells of one is not evidence. Nobody has run 30 years on a stand-in yet: C does in its first days, as it is the largest unknown.

Risks and fallbacks:
1. Cohesion or scarcity targets fail with the camp → shorter `DAY_RANGE` (48), stiffer release; last, the gate of section 6.
2. Part 3 shifts because places differ in richness → narrower bands in 3.5, re-fit `richness_scale`; life-cycle numbers stay.
3. Speed: two-level lookups in observation (26 % of a 10-agent tick); open ground alone costs 6–21 % of a 39 % margin → resolve the ≤ 4 chunks of a sight box once per agent, keep `CellCache`, the caches of 4.1. Generation spikes when a group fans out → larger cache, cheaper species layers (no threads in the core).
4. Long settle scans after years asleep with growth switched off → the range-minimum table of 4.4.
5. Client scope (sliding window, seams, memory) → detail zoom with fog and the coarse minimap first, far overview second.
6. The set hash is judged too weak → 1 024 lanes of `u16` from BLAKE3's extended output (the same O(1) update), or a flat root recomputed on change.

## 10. Open decisions for the lead

**Lead decisions (21.11.2026): all eleven are taken as recommended.** In particular: the camp tendency is accepted as a new innate drive and is listed honestly in the innate package (1); the part 1 scarcity targets stay binding and migration gives way, the gate of section 6 is used only after task C has tried `DAY_RANGE = 48` and a stiffer release and shown the numbers, and the owner is told the outcome either way (2); G1–G3 are recorded as gaps for the energy budget of stage 6 (3); part 3 runs on six seeds, pass = 5 of 6 (4). The text below is kept as the record of what was asked.

1. **Lead decisions 1 and 2 conflict.** Recommendation: accept the camp tendency (section 6, brain v16).
2. **Scarcity or migration: which gives way.** Recommendation: the part 1 targets stay; the camp moves only after a lean month. If even that breaks 8.1 or 8.2, ship with a camp hunger never moves. The lead confirms that stage 1 may ship with little or no migration on a rich seed, and that the owner is told so.
3. **Walking costs no food (G1), gathering is too fast (G2).** Recommendation: record now; the step cost of 2.4 is the real answer to roaming without a fence, re-balances parts 1–3 and belongs with the energy budget of stage 6.
4. **Part 3 on six seeds, pass = 5 of 6** (nine 30-year runs instead of six). Recommendation: yes; today's margin is zero on seed 42.
5. **Fog is a display rule** enforced by the server on every map route; `seed` stays public. Alternative: hide `seed` in the public profile. Recommendation: display rule.
6. **Discovery.** Recommendation: chunk plus the 600 m block mask (trails, not squares); seen = the sight box of an awake agent at that tick's light; ties to the lowest id.
7. **Statistics and the page's food.** Recommendation: census window with shares; sleeping ground shown caught up to now.
8. **Set hash.** Recommendation: four 64-bit lanes, recomputed at every snapshot write, limit documented; wide lanes only if snapshots must be forgery-proof.
9. **Hash log** is half of the 100-year folder (2.2 of 4.4 GB). Recommendation: keep per-tick hashes now; decide hourly hashes with the opening numbers of item 26.
10. **Far zoom ends at 1/4 px per cell** (576 × 324 km on a 1920 × 1080 screen). Recommendation: yes; a world map is stage 8.
11. **Taken unless the lead objects:** «adjacent» stays up to 150 m, worded "in one camp" (G3); operator commands work on undiscovered and sleeping ground and neither discover nor wake; agents see `rugged` with no innate reaction; heights are `i32` dm, air referenced to sea level; the start window is «like today's map» (3.5); `--size` and the edge tests are deleted; `/v1` with breaking changes; today's hillshade and cliff look until real relief.

## 11. Review log

D = review of determinism, persistence, performance; R = review of rules, balance, brain, page. Every cited line was checked against the code and stood: nothing is rejected outright; a line says where a proposed fix was not taken as written.

- D1 major: fixed (7.1): `publish` hands over raw changed deltas; the handler values its own chunks.
- D2 major: fixed (4.3, 5.2, item 21): sweep cursor in the hashed state; 64 MiB check on writing.
- D3 minor: fixed (4.3, 5.1): only vegetative records re-based; commands settle the hours before their tick; discovery events in `ChunkPos` order.
- D4 minor: fixed in part (5.2): roots recomputed at each snapshot write, bad snapshots printed. Lanes not widened: limit documented, `verify` never trusts a snapshot (risk 6, decision 8).
- D5 minor: fixed (3.4, item 14): `lattice_row`, a stream per row, explicit word position.
- D6 minor: fixed (3.6, 4.1, item 23): cached boxes, settle marks kept, the one-year speed binds.
- D7 minor: fixed (5.5, 6, item 22): sizes corrected, logs compared, region-eviction test.
- D8 minor: fixed (5.5, item 26): `open` skips entries unread; opening time and memory reported.
- D9 minor: fixed (3.3, 7.1): coarse-tile cache, `w, h ≤ 16`, `sketch`.
- R1 blocker: fixed (6 rule 3, items 12a, 12c): return by a learned dusk minute; margin 20 minutes, not the proposed 10 (weather alone shifts dusk by 14).
- R2 blocker: fixed (6 rule 1, items 12, 12a): the camp moves only by a lean release or three nights away; «by construction» removed.
- R3 major: fixed (6 rule 4, item 13, 2.4): scarcity binds, migration gives way; gate; step-cost lever. Not taken: «targets per stay» (loosens part 1); lower bound 0.2 moves a year, not 0.5 (the release is stiffer).
- R4 major: fixed (6 rule 6, item 12b): children have no camp drives, carers wait; care test.
- R5 major: fixed (2.2, item 7): table printed, share scaled, parameter read off, v16 frozen first.
- R6 major: fixed (3.5, item 8): window tests (c)–(e); part 3 on six seeds, 5 of 6.
- R7 major: fixed (7.1, 7.2, item 30): one fog rule on three routes, a display rule; coarse limits; far zoom ends at 1/4 px per cell. `seed` stays public (decision 5).
- R8 major: fixed (7.1): `/v1/stats`, event kind, version from state, mask bits, paging, byte layouts, errors, trail scale.
- R9 major: fixed (9): day-0 commit, file owners, stand-in edge check. Changed: the golden hash is updated by whoever moves it and pinned for good by F.
- R10 minor: fixed (7.1, 7.2): live ≤ 16 chunks, round-robin refresh, layers off at far steps.
- R11 minor: fixed (7.2, item 31): agent card, legends, hints.
- R12 minor: fixed (2.3, 2.4): rows added, three sentences corrected.
- R13 minor: fixed (6, item 19): `rugged`-blind brain test.
- R14 minor: fixed (7.2): minimap capped at 16 × 16 chunks.
- R15 minor: fixed (3.5): `start` = the founders' drawn centre.
- R16 minor: fixed (items 28, 29): reworded.

## 12. The owner's word of 28.11.2026: numbers are a record, not a gate

On 28.11.2026 the owner set the principle the rest of the project follows: "we are not building an ideal environment. We need to look for the cause-and-effect links of all problems; perhaps our model does not account for something that affects the condition". The platform is a simulator and an environment for experiments: its structure must take a new discovery without a rewrite, and people with more computing power must be able to refine any part of it while the whole keeps working.

What this changes in the stage:

1. **Acceptance splits in two.** The mechanics still gate the merge: determinism (8.3), storage and the march (8.4), the page (8.6), tests, replay and `verify`. The world outcomes (8.1 items 1–10, 8.2 items 11–13, and the speed of 8.5 as far as it depends on the brain) no longer gate anything. They are measured, printed beside their references and written into `docs/living-world.md` as findings: the value, the reference, the causal chain found in the logs, and what the model seems to leave out.
2. **A rule or a number is changed only when a cause has been found**, never to move a figure into a band. The three rounds on child deaths stand because each change answers a cause seen in the logs (a two-year-old put down and left behind at dusk; a wound walked on for food and water; a mother who never rested a wound because a flag was never cleared). The figure that came out of them is reported as it is.
3. **The environment is not chosen to pass.** A band of `find_start` that kept the start window off ground with many deep hollows was written and then taken back. Groups that start on such ground fall often and may die out: that is a result. The comparison of the same seeds on both windows is kept as an experiment, not as the default.
4. **Left out of the stage and listed as open:** migration (item 13: with one fixed camp the group cannot leave a bad place) and the speed pass at 60 agents (item 24). Each becomes a small step of its own.
5. **Missing factors named by the findings** (candidates, each to be tried as an experiment and kept only if it is a real mechanism): no memory of the place where one was hurt; a group that cannot leave bad ground; nobody nurses an orphan; a wound goes bad only by being walked on; frailty is one number per age.

What follows the stage, in this order:

- **The experiment lab.** Every number of the rules and of the brain is data, not code. One command takes a list of variants (which numbers to change) and a list of seeds, runs them all and prints one comparison table with the invariants checked (replay, conservation of what must be conserved, bounds). A finding of this stage becomes a file of that lab that anybody can re-run.
- **Levels of detail as an architecture rule.** Every system (ground, weather, plants, body, illness, mind) sits behind one interface and may have several implementations of different detail. A finer implementation must agree with the coarse one in aggregate over the same region and time, or the lab shows where and by how much they part. A single region or a single system can then be computed finely (down to chemistry, where somebody has the machine for it) while the rest of the world stays coarse. A whole planet at atomic detail is not computable by anyone; the structure only has to make the fine part replaceable without touching the rest.
