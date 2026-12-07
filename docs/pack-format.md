# Ground pack: format and loading into the core

Task #31 (milestone "Planet, stage 2", epic #28). This describes how a
ground pack is structured and how its data enters the world without
breaking repeatability. The Earth data itself (Copernicus relief,
HydroSHEDS/HydroLAKES water, CHELSA climate, soils, land cover, ecoregions)
is put into the pack by tasks #29, #30 and #32; here we cover the container
and the loading path. Sources and licences are in
[`research/README.md`](research/README.md).

## In short

- A ground pack is a folder with three files: `pack.json`, `index.bin`,
  `tiles.bin`.
- One tile is one square of 64 × 64 cells (4.8 × 4.8 km). A tile holds
  named, versioned layers of integers; each layer is compressed separately.
- The pack hash is the BLAKE3 of the file `index.bin`, and the index records
  the hash of every tile. So the pack hash pins all of its content.
- The pack hash is recorded in the world settings (`terrain` → `Pack`), in
  the world manifest (`data_packs`, an entry with `"kind": "ground"`) and,
  through the settings, in every state hash. A world will not open with a
  different pack.
- The core does not read files. The shell reads a tile, and only when the
  world has asked for that square. The core checks the tile bytes against
  the hash in the index and only then unpacks them.
- A square missing from the pack, and a layer missing from a tile, are
  taken from the world's fallback terrain: procedural (from the seed) or
  flat dry land. Which one is chosen is recorded in the world settings
  (`fallback`).

## Pack files

| File | Contents |
| --- | --- |
| `pack.json` | For people: `format` (`genesis.ground.v1`), `id`, `version`, `name`, `sources` (where the data comes from and under which licence) |
| `index.bin` | The index (postcard): index format version, `id`, `version`, list of layers (name and version), list of plant species (their `id`), and for each tile: the square, offset and length in `tiles.bin`, hash |
| `tiles.bin` | Tiles one after another, in the order the builder wrote them |

Example `pack.json` of the test pack (the program writes `name` and
`sources` in Russian; in English: "Test pack: procedural terrain of seed 1"
and "Genesis procedural terrain (seed 1, …): not Earth data"):

```json
{
  "format": "genesis.ground.v1",
  "id": "genesis.test-ground",
  "version": 1,
  "name": "Проверочный пакет: процедурная местность зерна 1",
  "sources": ["процедурная местность Genesis (зерно 1, …): не данные Земли"]
}
```

`id` and `version` in `pack.json` and in the index must match.
Tiles in the index go in increasing order of square (first row `cy`, then
column `cx`), each square at most once.

Hashes (BLAKE3 with a context key):

- pack hash: `derive_key("genesis.ground-pack.index.v1", index.bin)`;
- tile hash: `derive_key("genesis.ground-pack.tile.v1", tile bytes)`.

## Tile

A tile is a postcard record: a list of planes, each with the layer's number
in the index and the compressed bytes. A plane has 4096 values, cell by
cell, row by row (like `ChunkBase` in the core). Values are signed integers
(`i64`); the allowed range is set by the layer.

### Plane compression

The first byte says how the plane is compressed. The builder picks the
shortest of three methods:

| Byte | Method | Suits |
| --- | --- | --- |
| 0 | difference from the western neighbour (at the western edge, from the northern one), zigzag, LEB128 | smooth relief: 1–2 bytes per cell |
| 1 | the smallest value, then "value minus smallest", LEB128 | sparse layers and classes: water, species, soils |
| 2 | the smallest value, then one byte per cell | noise of small numbers (ruggedness, richness) |

In methods 0 and 1, token 0 starts a run: the next number is the run
length minus one (a run of zero differences or of smallest values). A
constant layer takes a few bytes.

Why this and not zstd/deflate: nothing is added to the core's dependencies
(unpacking happens in the core, after the hash check); the code is short,
integer-only and repeatable on any machine. A new compression method is a
new value of the first byte, not a new format. If this turns out not to be
enough for real data, a "deflate" method can be added (pure Rust;
`miniz_oxide` is already in `Cargo.lock` for the page).

How much it takes (test pack of seed 1, 36 squares; procedural terrain is
the worst case for compression, it has a lot of noise):

| Layer | Per square | Uncompressed |
| --- | --- | --- |
| `elevation_dm` | 4.2 KB | 16 KB |
| `basin_dm` | 0.4 KB | 4 KB |
| `rugged` | 4.1 KB | 4 KB |
| `plant_species` | 2.5 KB | 8 KB |
| `plant_richness` | 4.1 KB | 4 KB |
| total | 15.3 KB | 36 KB |

## Layers

A layer has a name and a version. Layers that this version of the program
reads:

| Layer | Version | Values | What it is (`ChunkBase` field) |
| --- | --- | --- | --- |
| `elevation_dm` | 1 | −1 000 000…1 000 000 | cell height, dm (`elevation`) |
| `basin_dm` | 1 | 0…255 | basin depth, dm; 0 is dry land (`basin`) |
| `rugged` | 1 | 0…255 | cell roughness (`rugged`) |
| `plant_species` | 1 | 0…65535 | plant species: number in the pack's species list, 65535 is no plant (`species`) |
| `plant_richness` | 1 | 0…255 | how much of the species the cell holds (`richness`) |

Rules so that #29, #30 and #32 can add layers without breaking the format:

- **A new layer** (for example `soil_class`, `land_cover`, `ecoregion`,
  `river_order`, `climate_zone`) is simply a new name in the index. This
  version of the program does not unpack it and the world does not depend on
  it; `genesis pack info` shows it as "a layer this version does not read".
  When the world's rules start reading it, that is a rules change
  (`RULES_VERSION`), and the layer is added to the table above.
- **A different meaning of the same layer** is a new layer version. The
  program will not open a layer with a known name and an unknown version: a
  refusal is better than a world that quietly computes differently.
- **A layer missing from a tile** (or from the whole pack): its values are
  taken from the fallback terrain (`fallback`) of that square. So a
  "relief only" pack (#29) already gives a world: water and plants stay
  procedural for now.
- **Plant species** are recorded in the index by `id`, and in the world they
  are matched to the catalogue by `id`. A species missing from the world's
  catalogue grows nowhere; the order of species in the catalogue may change.
- Derived layers (roughness from the DEM, distance to water, water in
  basins) are computed **by the pack builder in advance**, not by the core
  on the fly: the core only reads.

Where on the Earth the patches lie is recorded in the index (format 2,
[`earth-pack.md`](earth-pack.md)); a pack without it stays format 1.
Layers coarser than 75 m (1 km climate) can be stored as ordinary layers:
identical values compress into runs to almost nothing (#30).

## How the data reaches the core

The core (`genesis-core`) does not read files, look at the clock or start
threads; the `purity.rs` test checks this. The world's land is built through
the `ChunkSource` trait (`chunk.rs`): "give me the square at this place".
Before there was one source, the procedural one (`terrain.rs`). Now there is
a second one, `PackSource` (`ground_pack.rs`):

1. The shell (`genesis-runtime`, `genesis-pack`) finds the pack, reads
   `pack.json` and `index.bin`, and hands the core the index bytes and a
   "tile reader": an object with the `TileBytes` trait (read `len` bytes at
   position `offset`).
2. The core computes the index hash and checks it against the hash in the
   world settings. If it does not match, the world does not open: "the
   ground pack is not the one the world was created on".
3. When the world needs a square (agents came near, the square cache
   `BaseCache` builds it in advance), `PackSource` finds the tile in the
   index, asks the reader for its bytes, checks their hash against the index
   and only then unpacks them. If the square is not in the pack, the
   fallback terrain provides it and no files are read.
4. If the bytes are wrong (the file was changed or is corrupted), the world
   stops with an error: carrying on "as best it can" would mean becoming a
   different world. `genesis verify` and `genesis pack info` check all the
   tiles in advance.

Why not the log, and why not load the whole pack into memory:

- **Not the log.** The input log stores what happened in the world during
  its life (brain decisions, commands). The pack is part of what the world
  is made of, like the `packs/base` catalogue: it is set at creation and
  pinned by its hash in the settings. Writing tiles to the log would mean
  copying gigabytes of the pack into every world and every replay. The hash
  gives the same guarantee: replaying the log with the same pack gives the
  same world, and a different pack will not open.
- **Not everything into memory in advance.** The East Africa box is about
  6.5 × 10⁸ cells, ≈ 158 thousand squares; it is not known in advance where
  the agents will go. So a tile is read only when needed; memory holds the
  index (≈ 50 bytes per square, about 8 MB) and the cache of built squares,
  as in the procedural world.
- What the reader returns cannot change the world: the core accepts only
  bytes with the right hash. So the world's land is a pure function of the
  pack hash, whatever lies between the core and the disk.

The world remembers the pack folder in the file `ground.json` next to the
log. It is a hint, not part of the world (it is not in the hash): the pack
can be moved and the new location given with `--pack`, and the world will
remember it.

## Commands

```powershell
# build the test pack: the start window of seed 1 plus 2 squares around it
# (36 squares; this is procedural terrain, not Earth data)
genesis pack build-test packs-local\test --seed 1

# relief only: the world takes the other layers from the fallback terrain
genesis pack build-test packs-local\relief --seed 1 --layers elevation_dm

# show the pack and check all tiles
genesis pack info packs-local\test

# a world on the pack; outside the pack, terrain from the seed (default) or flat land
genesis new worlds\pack --seed 1 --pack packs-local\test
genesis new worlds\pack-flat --seed 1 --pack packs-local\test --outside flat

# run, verify, info: the pack is looked for where it was at creation;
# if it was moved, --pack <new folder>
genesis run worlds\pack --for 3d --speed max
genesis verify worlds\pack
genesis info worlds\pack
```

`genesis info` shows the terrain source and the pack hash; `genesis verify`
shows how many pack tiles were checked.

## What does not change

- Procedural worlds are the same: the `Pack` variant is added at the end of
  `TerrainSpec`, and the encoding of the procedural variant is unchanged.
  The reference hash of the first day
  (`golden_hash_is_stable_across_machines`) has not changed, and
  `RULES_VERSION` (5) and `FORMAT_VERSION` were not raised: the world's
  rules are the same and old files are read. Old worlds open: their settings
  say `Procedural`, and they do not need `ground.json`.
- A world on a pack is a different world, even if the pack is an exact copy
  of the procedural terrain: the settings hash differs, so the state hashes
  differ too. But the states match tick for tick; this is the main check
  (below).

## Checks

- `crates/genesis-core/tests/ground_pack.rs`: a copy of procedural squares
  in a pack gives the same squares; a missing layer and square are taken
  from the fallback terrain; species are matched by `id`; a foreign pack and
  a modified tile are rejected; a world on a copy of its own terrain
  (outside the pack, flat land, so that any square not from the pack would
  be noticed) goes through the same states as the procedural one.
- `crates/genesis-runtime/tests/ground_pack.rs`: the same through the shell
  with brain v0: 5 days of two worlds with identical events and states,
  `verify` checking all 36 tiles, refusal on a foreign pack, moving the pack
  (`--pack`) and continuing for one more day, a corrupted tile is found.
- `crates/genesis-cli/tests/ground_pack.rs`: the commands `pack build-test`,
  `pack info`, `new --pack --outside`, `run`, `verify`, `info`.
- In the core: compressing planes there and back, refusal on corrupted
  planes and index.
