# Earth ground pack: the real lower Omo

Task #29 (epic #28, "Planet, stage 2"). The world's ground can now be the
real Earth instead of ground made from the seed. This describes what the
first Earth pack holds, where its numbers come from, what is still
estimated, and how latitude and longitude reach the page.

![The lower Omo pack: relief, water, tree cover](img/earth-lower-omo.png)

*The default pack: 307 × 307 km around the Omo I site, one pixel per
300 m. Lake Turkana at the bottom; the Omo meanders south through the
middle; blue lines are channels found from the relief, green is tree cover.*

## In short

- `genesis pack build-earth <dir> --fetch` downloads the source files
  (about 1 GB) and builds the pack in about half a minute on 4 cores.
- Patch (0, 0) is the Omo I excavation (KHS), 5°24.152′ N, 35°55.812′ E
  (McDougall et al. 2005; Shea 2008). Patch (x, y) lies x · 75 m east and
  y · 75 m south of it.
- Relief: Copernicus DEM GLO-30. Lakes and wide rivers: ESA WorldCover
  2021. Narrow rivers (the Omo at Kibish among them): from the relief, by
  where water flows.
- The pack's index records the Earth reference (index format 2), so the
  pack hash pins it. The page shows the latitude, longitude and nearest
  named place of the patch under the mouse and of the chosen agent.
- On Earth ground the founders start on the land by water nearest the
  origin, not where the bands of the invented map would put them.
- A world on the pack takes the pack's content, `genesis.earth.lower-omo`:
  the climate of the place (Lodwar and Lokitaung stations) and 21 real
  plants of the lower Omo placed by land cover and water
  ([`earth-lower-omo.md`](earth-lower-omo.md)). The invented base plants
  and climates are not used there.

## Commands

```powershell
# list the source files and their addresses
genesis pack build-earth packs-local\omo --list

# download what is missing into earth-sources\ and build
genesis pack build-earth packs-local\omo --fetch

# a smaller box for a quick look: 4 chunks each side (38 × 38 km)
genesis pack build-earth packs-local\omo-small --fetch --half-chunks 4

# a world on it; outside the pack, flat dry land
genesis new worlds\omo --pack packs-local\omo --outside flat
genesis run worlds\omo --view

# the same with the pack's animals (docs/earth-lower-omo.md, «Animals in
# the world»)
genesis new worlds\omo-animals --pack packs-local\omo --outside flat --animals
```

`curl` ships with Windows 10 and later. Downloads go to `--sources`
(default `earth-sources`) and are reused. The pack folder also gets
`preview.bmp`, the picture above; the program does not read it.

## Sources and licences

| What | Dataset | Licence | In the pack |
| --- | --- | --- | --- |
| Relief | Copernicus DEM GLO-30 (AWS open data, `copernicus-dem-30m`) | Copernicus WorldDEM-30 licence: free use, attribution, no endorsement, pass the same duties on (article 6(e)) | elevation, roughness, channels |
| Water and land cover | ESA WorldCover 2021 v200 (AWS open data, `esa-worldcover`) | CC BY 4.0 | lakes, wide rivers, `land_cover` |

Both are "take" in the licence table of
[`research/README.md`](research/README.md). The attribution texts are in
the pack's `pack.json` (`genesis pack info` prints them). HydroSHEDS was
the plan for rivers; its download server is not reachable from the build
machine, and channels from the relief need no extra licence.

## How a patch is made

For each 75 m patch, the builder maps the patch centre to latitude and
longitude and samples the sources in the patch's own frame:

| Layer | How |
| --- | --- |
| `elevation_dm` | mean of 3 × 3 DEM samples 25 m apart, in dm; for water, the surface minus the water depth |
| `rugged` | the largest height step between neighbouring samples of the 3 × 3, dm (the rule written in `plan-planet-stage1.md`) |
| `basin_dm` | water depth, dm (below) |
| `plant_species`, `plant_richness` | the lower Omo plants by land cover, distance to water and clumping, nothing on water or above 1 600 m ([`earth-lower-omo.md`](earth-lower-omo.md)) |
| `land_cover` (new, v1) | the WorldCover class covering most of 8 × 8 samples 9.4 m apart (10 trees, 20 shrubs, 30 grass, 60 bare, 80 water, 90 wetland, …). This version of the rules does not read it |

### Water

- **Lakes and wide rivers.** A patch at least half "permanent water" in
  WorldCover. Depth: 1.5 m at the shore and 1 m deeper per patch inward,
  at most 25.5 m (Turkana's mean depth is 30.2 m). No free bathymetry of
  Turkana or the Omo is in our sources, so this is an estimate.
- **Rivers narrower than a patch.** WorldCover marks almost none of the
  Omo near Kibish (27 water pixels in a 13 × 11 km box). So water is routed
  over the relief: pits are filled (priority flood, Barnes et al. 2014),
  each patch drains to its lowest neighbour, and a patch that drains at
  least 25 km² holds a channel. Depth grows with the area drained: 1.5 m at
  25 km², 1 m more per tenfold area (an estimate in the spirit of hydraulic
  geometry). Channels are one patch wide even where the river is narrower.
- The dry season lowers every basin by the climate's water table, so
  shallow channels dry out and the deep river and the lake stay.

Known flaws, to be fixed with better data rather than tuned away:
channels on very flat ground run in straight parallel lines (a flat has
no direction in the DEM); channel depth and lake depth are estimates; the
Omo's flow from upstream of the box is not counted (the area drained is
only what lies inside the box, still over 10 000 km² at Kibish).

## The Earth reference

The index of a pack tied to the Earth is format 2: format 1 followed by
`GeoRef`: projection (`aeqd-sphere-v1`), origin latitude and longitude in
1e-7 degrees, patch side in mm, the region's name and a list of named
places. Packs without it are still written as format 1, so the hashes of
existing packs do not change. The rules never read the reference: it is
for people. The core holds no floating point; the projection math lives in
`genesis_pack::earth` and in the page (`client/src/geo.ts`).

The projection is azimuthal equidistant on a sphere of radius
6 371 008.8 m centred on the origin: distance and direction from the
origin are exact; elsewhere distances are off by less than 0.4 % within
500 km. A whole-planet world will need tiles of their own projections
(stage 8).

Named places of the lower Omo pack: the KHS, AHS, BNS and PHS sites,
Nakaa'kire on the west bank of the Omo, Omorate, Omo National Park
(coordinates from `research/02` and `research/08`).

## What changed in the program

- `GET /v1/world`: `map.geo` (null off the Earth), see `api-v1.md`.
- `find_start`: on Earth ground, the window centred on the origin; the
  founders' centre is the land patch by water nearest the origin. Worlds on
  procedural ground and on packs without a reference start as before
  (`golden_hash_is_stable_across_machines` is unchanged).
- New command `genesis pack build-earth`. Beside the pack it writes
  `fauna-cells.bin` (what each 1.2 km cell offers animals, tied to the pack
  hash; see `earth-lower-omo.md`, «Animals of the world») and reports the
  animals expected in the start window. A pack built before has no such
  file: the page then shows no animals; rebuild the pack (its hash does not
  change, so worlds on it still open).
- `pack.json` of a ground pack may name its `content`; `genesis new --pack`
  then makes the world with that built-in content pack and its first
  climate (`--climate` still picks another of the pack's climates).

## Checks

- `genesis-pack` (`earth.rs`): projection round trip and distance, place
  descriptions, source names, depth from the shore, drainage down a valley.
- `genesis-core` (`ground_pack.rs`): an index with a reference is format 2
  and round-trips; out-of-range or unknown references are refused; a
  format-1 index is unchanged. `tests/ground_pack.rs`: on Earth ground the
  founders start by the water nearest the origin.
- By hand: a 365-day run of 10 agents on the full pack with the lower Omo
  content (12 alive at the end, none dead; +26 °C at 06:00 in April), and the
  page showing `5.3749° N, 35.9045° E (3.7 km south of BNS site)` under the
  mouse.
