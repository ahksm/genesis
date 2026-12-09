# Genesis API v1 (local, owner only)

This API is served by the `genesis` program started with `genesis view`
(or `genesis run --view`). It listens only on `127.0.0.1` and is needed by
the page that shows the world's land; later, extensions and games will
work on it as well. All fields and values are in English; texts for people
(`text`, `summary`, `facts`, `error`) are in Russian.

The same contract for programs is described in OpenAPI 3.1 format:
`docs/openapi-v1.json` (also served at `GET /v1/openapi.json`). If they
disagree, this document is right.

Note on this translation: the JSON examples show the texts exactly as the
server sends them today, in Russian. Where the prose quotes a server text,
it gives an English rendering, sometimes with the Russian original in
«guillemets».

## Protection

- The server accepts requests only if the `Host` header equals
  `127.0.0.1:<port>` or `localhost:<port>`. Otherwise `403`. This protects
  against DNS rebinding.
- Who may do what is decided by a single check in the program (`authorize`
  in the `genesis-access` package); the command line asks the same check.
  Every address names its action: view the world, control the passage of
  time, propose a command, confirm a command, reject a proposal.
- The **owner** is whoever sent the header `X-Genesis-Token: <token>` with
  the key of this run; everyone else is a **viewer**. The key is random,
  new on every start, printed in a link of the form
  `http://127.0.0.1:7878/#token=<token>` and compared in constant time. A
  foreign web page cannot add this header to a request, so it cannot
  control the world.
- A viewer can only watch: all `GET` requests are open. Any `POST` without
  the key (or with a wrong key) gives `401` with the text
  «нет ключа доступа: откройте ссылку из окна программы genesis» ("no access
  key: open the link from the genesis program window").
- The owner is allowed everything that the world's **publication profile**
  does not forbid (`profile.json` in the world folder, chosen at creation:
  `genesis new --profile personal|public`). A profile can switch off a
  console command (the capability `console.<command>` in state `off`) or
  forbid an action entirely (the `forbids` list: `control_clock`,
  `propose`, `confirm`). Then the answer is `403`:

  ```json
  {"error": "профиль публикации «public-strict» не разрешает команду «новый агент»",
   "type": "disabled-by-publication-profile"}
  ```

  The `type` field is present only in this kind of refusal; by it the page
  tells it apart from a refusal by `Host`. The state `gated` is for now
  treated as permission (later it will mean "needs a separate
  confirmation"). The built-in profile `personal` allows all console
  commands; `public` switches off "Infect agent" (`console.infect_agent`)
  and allows "Cure agent" (`console.heal_agent`). A capability that is
  absent from `profile.json` (the profile was written before it appeared)
  is on in a personal profile (class `personal`) and off in the others.
- Order of checks. For `/v1/control`, access is checked before the body is
  parsed; only the size is checked before it: a body over 2 MB gives `413`.
  `.../reject` does not read a body, and access is checked first. For
  `.../confirm`, the proposal is looked up first (a bad number gives `400`,
  a missing one `404`), then access is checked. For `POST /v1/proposals`,
  the whole command is read first: a body over 2 MB gives `413`, a body
  that is not JSON `400`, a body that does not follow the contract (unknown
  `type`, missing field, field of the wrong type, `need` not in the list)
  `422`, and all this even without the key and even if the profile has
  switched the command off. Then access is checked, and after it the value
  limits (place within the world and on land, radius, amount of food,
  plant growth, number of agents, whether the agent is alive, whether such
  a disease exists, whether the agent is ill).
- The server sends no CORS headers: foreign pages cannot read the answers.
- Errors: JSON `{"error": "<text in Russian>"}` with the code:
  `400`: the request body is not JSON, or a bad address parameter;
  `401`, `403`: see above (`403` may have a `type` field:
  `"disabled-by-publication-profile"` is a refusal by the publication
  profile, `"undiscovered"` is a land square that nobody has seen yet);
  `404`: no such address or object;
  `405`: the address exists but does not accept this method (for example,
  `GET /v1/control`);
  `409`: a repeated action, or a step while not paused; `413`: the request
  body is larger than 2 MB; `422`: JSON not following the contract
  (unknown `type`, missing field, a fraction instead of an integer, a
  string instead of a number) or values out of range.

## Time and units

- A tick is one minute of world time. `tick` is the tick number since the
  world was created.
- Needs and the body are integers from 0 to 1,000,000: `hunger` (0 fed,
  1,000,000 dying of hunger), `thirst` (likewise), `energy` (1,000,000 full
  of energy, 0 exhausted), `health` (1,000,000 healthy, 0 death; a child
  and an old person have a lower maximum health, see `health_max` in the
  frame).
- The land has no edge. A **cell** is a 75 × 75 m plot; its coordinates
  `x` (grows to the east) and `y` (grows to the south) are integers, can be
  negative, and have absolute value no more than 16,777,216 (2²⁴). A
  **square** (chunk) is 64 × 64 cells (4.8 km): the square of a cell is
  `cx = ⌊x / 64⌋`, `cy = ⌊y / 64⌋` (division rounding down), and the cell
  inside the square has the index `(y − cy·64)·64 + (x − cx·64)`. A
  **block** is 8 × 8 cells (600 m): explored land and the coarse map are
  measured in blocks. The **start** is the cell around which the first
  agents appeared (`map.start` in `/v1/world`): texts for people name
  places relative to it, in metres and kilometres («3,2 км к востоку, 1,1
  км к северу от старта», "3.2 km east, 1.1 km north of the start"; «у
  старта», "at the start"), and distances as «450 м», «3,2 км», without
  tenths from 100 km.
- Elevations and water depth are in decimetres.
- Calendar: a year has 365 days, months as usual, no leap years. A
  **calendar day** is how many days have passed since 1 January of year 1:
  1 April of year 1 is day 90, 1 January of year 2 is day 365. This is how
  `/v1/stats` and `date.calendar_day` in the frame count.
- Temperature is in tenths of a degree Celsius: `142` is +14.2 °C, `-35` is
  −3.5 °C. Body (core) temperature likewise: `370` is +37.0 °C.
- Light is from 0 (dark night) to 1000 (full day).
- In ready-made texts (`text`, "Why?" facts, the "Chronicle") there is a
  non-breaking space (U+00A0) between a number and its unit: «45 %»,
  «+12,5 °C». This keeps the unit from wrapping alone onto the next line.
  In the examples below it looks like an ordinary space.
- Food is in units of its plant species. How much hunger a unit relieves
  is given by the species' `hunger_relief` in `/v1/world`. The standard
  unit of food is 25,000 hunger; to compare and add different species,
  multiply the units by `hunger_relief` and divide by 25,000.

## Addresses

### `GET /` , `GET /index.html`, `GET /app.js`, `GET /app.css`

The page with the land, built into the program. `GET /favicon.ico` is an
empty `204` response. `app.js` and `app.css` arrive compressed
(`Content-Encoding: gzip`) if the request accepts it (an `Accept-Encoding`
header with `gzip`, which any browser sends): about 250 KB instead of 860.
The compressed copy is made once, when the program is built; without
`Accept-Encoding` the plain file arrives.

### `GET /v1/health`

`{"ok": true}`

### `GET /v1/world`

Constant information about the world.

```json
{
  "instance": "5f0c2a9e41d7b3a8",
  "name": "first",
  "seed": 42,
  "salt": 0,
  "map": {
    "cell_m": 75, "chunk": 64, "block": 8, "start": {"x": 12, "y": -7},
    "source": {"kind": "procedural", "version": 1},
    "fall_drop_dm": 30, "max_food_cap": 110, "reveal": true, "geo": null
  },
  "rules_version": 5,
  "brain": {"name": "genesis.brain.v0.associative", "version": 12},
  "created_by": "genesis 0.1.0",
  "ticks_per_hour": 60,
  "ticks_per_day": 1440,
  "track_ticks": 1440,
  "profile": {"id": "personal", "class": "personal", "version": 1},
  "manifest_hash": "6f1c…64 hex",
  "calendar": {
    "start": {"calendar_day": 90, "hour": 6, "text": "1 апреля, 1-й год, 06:00"},
    "days_per_year": 365,
    "months": [
      {"name": "январь", "genitive": "января", "days": 31, "season": "winter"},
      {"name": "февраль", "genitive": "февраля", "days": 28, "season": "winter"},
      "… все 12 месяцев, с января …"
    ],
    "seasons": [
      {"id": "spring", "name": "весна", "months": [3, 4, 5]},
      {"id": "summer", "name": "лето", "months": [6, 7, 8]},
      {"id": "autumn", "name": "осень", "months": [9, 10, 11]},
      {"id": "winter", "name": "зима", "months": [1, 2, 12]}
    ]
  },
  "climate": {
    "id": "warm_dry_summer",
    "name": "тёплый, сухое лето",
    "freezes": false,
    "monthly_mean": [70, 80, 110, 140, 180, 230, 260, 260, 220, 170, 120, 80],
    "diurnal_swing": 60
  },
  "plants": [
    {"index": 0, "id": "berry_bush", "name": "ягодный куст", "kind": "fruiting",
     "hunger_relief": 25000, "thirst_relief": 15000, "shade": 0},
    {"index": 5, "id": "tree", "name": "деревья", "kind": "none",
     "hunger_relief": 0, "thirst_relief": 0, "shade": 30},
    "… все виды каталога по порядку номеров …"
  ],
  "diseases": [
    {"index": 0, "id": "cold", "name": "простуда", "kind": "infection", "contagious": true,
     "via": ["contact", "environment"], "food": [], "sick_days": [4, 8], "immunity_days": [60, 120]},
    {"index": 3, "id": "poisoning", "name": "отравление", "kind": "poisoning", "contagious": false,
     "via": ["food"], "food": [6, 8], "sick_days": [1, 2], "immunity_days": [0, 0]},
    {"index": 4, "id": "wound_infection", "name": "воспаление раны", "kind": "wound_infection",
     "contagious": false, "via": ["wound"], "food": [], "sick_days": [0, 0], "immunity_days": [0, 0]},
    "… все болезни каталога по порядку номеров …"
  ],
  "life_stages": [
    {"id": "infant", "name": "младенец", "from_years": 0},
    {"id": "child", "name": "ребёнок", "from_years": 3},
    {"id": "adolescent", "name": "подросток", "from_years": 12},
    {"id": "adult", "name": "взрослый", "from_years": 16},
    {"id": "elder", "name": "пожилой", "from_years": 45}
  ],
  "weather_kinds": [
    {"id": "clear", "name": "ясно"},
    {"id": "cloudy", "name": "облачно"},
    {"id": "rain", "name": "дождь"},
    {"id": "storm", "name": "гроза"},
    {"id": "snow", "name": "снег"},
    {"id": "fog", "name": "туман"},
    {"id": "heat", "name": "жара"}
  ],
  "temperature": {"lapse_per_km": 65, "comfort_low": 150, "comfort_high": 280,
                  "shade_light": 600, "shade_air": 200},
  "water": {"wade_depth": 3, "freeze_depth": 10, "stagnant_depth": 10, "stagnant_temp": 150},
  "stats_max_days": 730
}
```

`map` is land without an edge (the world has no size): `cell_m` is the side
of a cell in metres, `chunk` the side of a square in cells, `block` the
side of a block of the exploration map in cells, `start` the cell around
which the first agents appeared (distances in texts are counted from it),
`source` what the land is built from (`procedural`: from the world seed,
`pack`: from a ground pack, see [`pack-format.md`](pack-format.md)), `fall_drop_dm` the drop in
decimetres from which a step down may end in a fall (where a cell's
"roughness" is at least this, the page draws a cliff). `max_food_cap` is
how much food the richest cell holds at the height of its season in an
ordinary year (the largest value of the last layer of `/v1/map/chunk`); in
a bumper year and with food added by the operator a cell can hold more.
`geo` is where on the Earth the cells lie, for a world on an Earth ground
pack, and `null` otherwise: cell (x, y) is x · `patch_m` metres east and
y · `patch_m` metres south of (`origin_lat`, `origin_lon`) on an azimuthal
equidistant projection of a sphere of radius `radius_m`; `region` names the
area and `places` lists named places with their `lat`, `lon` and `kind`
(see [`earth-pack.md`](earth-pack.md)).
`reveal` is whether **the one asking** may view land that nobody in the
world has seen yet (`reveal=1` in the map addresses, "Show all land" on the
page): `true` only for the owner (a request with the `X-Genesis-Token`
key) in a world whose publication profile leaves the capability
`ui.reveal_terrain` on; in the `personal` profile it is on, in `public`
off. The rest of the answer does not depend on the key.

`track_ticks` is how many recent ticks the display track (rewind) keeps.

`profile` is the world's publication profile: name, class (`personal`,
`research`, `public`) and version. The full profile is in `profile.json`
in the world folder.

`manifest_hash` is the hash of the world manifest (`/v1/manifest`): BLAKE3
of its canonical JSON (RFC 8785), 64 hexadecimal characters. The same hash
is written in the header of the input log and printed by `genesis info`.

`calendar` is the world's calendar:

- `start`: the date and hour of tick 0: calendar day (`calendar_day`),
  hour and the date in words;
- `months`: 12 months from January: name, name as used in a date
  («12 апреля», "12 April"), how many days it has, season;
- `seasons`: the seasons: `spring` (March–May), `summer` (June–August),
  `autumn` (September–November), `winter` (December–February).

`climate` is the world's climate chosen at creation
(`genesis new --climate`): id, name, `freezes` (whether there is frost: ice
on shallow water, snow on the ground), `monthly_mean` (mean air temperature
in the middle of each month from January), `diurnal_swing` (the range of
the daily cycle on a clear day, ±, tenths of °C). This is the climate
norm; the weather of each day deviates from it.

`plants` are the plant species of the catalog in order. `index` is the
species number: this is how the species is written in the species layer of
`/v1/map/chunk` and how the food arrays in `/v1/stats` are ordered.
`kind`: `fruiting` (berries, fruit, nuts: a crop per season; what is eaten
does not come back until the next season), `vegetative` (cereals, greens,
roots: what is eaten slowly grows back), `none` (gives no food: trees).
`hunger_relief`, `thirst_relief` are how much hunger and thirst a unit of
food relieves (scale 1,000,000). `shade` is how much cooler it is in the
shade of this plant in bright sun, tenths of °C.

`diseases` are the diseases of the catalog in order. `index` is the
disease number: this is how the disease arrays in `/v1/stats` are ordered
and how a disease is named in `/v1/layers/disease`. In the base catalog:
`cold`, `fever`, `gut_infection`, `poisoning`, `wound_infection`. `kind`:
`infection` (a contagious disease), `poisoning` (food poisoning),
`wound_infection` (inflammation of an open wound). `contagious`: passes
from agent to agent. `via` is how one catches it: `contact` (from a sick
agent nearby), `water` (from stagnant water), `food` (by eating a plant
from `food`, species numbers in `plants`), `wound` (through a wound that
was not protected), `environment` (the agent picks the disease up by
itself, not from another agent: this is how the first cases of cold and
fever appear, in their season). The operator can infect with any disease
(`infect_agent`). `sick_days` is how many days the disease lasts, from and
to (wound inflammation lasts until the wound heals: `[0, 0]`);
`immunity_days` is how many days after recovery the agent will not fall
ill with it again (`[0, 0]`: no immunity). The disease is more severe and
the immunity after it shorter in a weak body: in the elderly (from 45
years), the hungry (hunger above 60 %), the frozen, those ill with another
disease and the wounded.

`life_stages` are the stages of life: `id`, the word, and the completed
year at which it begins. The world's first agents are adults.

`weather_kinds` are all kinds of weather and their words.

`temperature` is how temperature varies over the land. There is no
separate temperature layer: air on cells differs only by elevation, so the
page computes it itself. Air on a cell = `weather.air` of the frame minus
the cell's elevation (dm, a negative one counts as 0) × `lapse_per_km` /
10,000, discarding the fractional part (0.65 °C for every 100 m of
elevation). In the shade of a plant (`shade` above 0) it feels `shade`
cooler when the light is at least `shade_light` and the air on the cell is
not below `shade_air`. An adult is comfortable when the felt temperature
is from `comfort_low` to `comfort_high`.

`water` holds the water thresholds, dm: water up to `wade_depth` is a ford
(passable); in frost, water shallower than `freeze_depth` freezes (cannot
be drunk or crossed); water up to `stagnant_depth` is stagnant when the
mean temperature of the day is above `stagnant_temp`.

`stats_max_days` is the largest number of days in one `/v1/stats` answer.

`instance` is a random number of this run of the program, new on every
start. It is not an access key. The same number is in every frame
(`/v1/state`, the `frame` event): if it is different, the program has been
restarted (perhaps with a different world), and everything the page loaded
before is stale.

### `GET /v1/manifest`

The world manifest: the content of `manifest.json` from the world folder,
as the program checked it when opening the world (the world will not open
with a manifest changed after creation). Format `genesis.manifest.v1`:

```json
{
  "format": "genesis.manifest.v1",
  "world": "first",
  "branch": "main",
  "parent": null,
  "rng_salt": "0",
  "lineage_class": "research",
  "mode": "C",
  "core": {"version": "0.1.0", "rules_version": 4, "format_version": 5,
           "det_profile": "det-v1", "target": "x86_64-windows"},
  "systems": [{"id": "genesis.commands", "version": 2}, "…"],
  "scenario": {"preset": "P3", "config": {"seed": "42", "preset": "P3", "...": "..."}},
  "innate_package": [],
  "seed": "42",
  "rng": "chacha8/rand_chacha-0.10/derive-v1",
  "plugins": [],
  "data_packs": [{"id": "genesis.base", "version": 1, "hash": "9c0d…64 hex"}],
  "brain": {"name": "genesis.brain.v0.associative", "version": 12},
  "publication_profile": {"id": "personal", "class": "personal", "version": 1,
                          "hash": "443e…64 hex", "features_used": []}
}
```

64-bit numbers (`seed`, `rng_salt`) are written as decimal strings:
canonical JSON holds integers only up to 2^53. BLAKE3 of the canonical
JSON of this object equals `manifest_hash` from `/v1/world`;
`publication_profile.hash` is the same kind of hash of the `profile.json`
file.

### `GET /v1/openapi.json`

This contract in OpenAPI 3.1 format (the file `docs/openapi-v1.json`,
built into the program): all addresses, parameters, request and response
bodies.

### Land: four map addresses

The world has no edge and is built square by square as agents come
closer. The page learns what has already been explored
(`/v1/map/discovered`) and fetches the squares it needs: the unchanging
land of a square (`/v1/map/chunk`), what changes in the squares
(`/v1/map/live`), and the coarse map for distant zoom levels
(`/v1/map/coarse`). Binary answers are `application/octet-stream`, all
numbers little-endian; layers go row by row from the north, and cell
`(x, y)` of a square lies at index `(y − cy·64)·64 + (x − cx·64)`.

**One fog rule for all map addresses.** A square in which nobody has seen
anything yet is served only to someone allowed to view unexplored land
(`map.reveal` in `/v1/world`: the owner with the key, in a world whose
profile allows it) who asked for it with the parameter `reveal=1`. To
others, `/v1/map/chunk` answers `403` with `"type": "undiscovered"`,
`/v1/map/live` skips such a square, and `/v1/map/coarse` marks it absent.
`reveal=1` without the right: `/v1/map/chunk` answers `401` (no key) or
`403` with `"type": "disabled-by-publication-profile"` (the world's profile
does not allow it); `live` and `coarse` simply do not show anything extra.
The fog over not-yet-seen blocks inside an explored square is drawn by the
page itself, from the block mask. This is a display rule, not a secret:
the world seed (`seed`) is open, and anyone can build the land from it.
Viewing is not exploring: map requests change neither the world, nor the
exploration map, nor the state hashes.

A bad request gives `400` with a text: the square number is not an
integer, the square is outside −262,145…262,144 («квадрат слишком далеко
от старта», "the square is too far from the start"; this is the coordinate
limit of 2²⁴ cells: in the west and north an agent standing at the limit
sees one more square beyond it), `chunks` does not contain 1 to 16 squares
of the form `cx:cy`, the coarse-map rectangle is not from 1 × 1 to
16 × 16, bad `since` or `after`.

### `GET /v1/map/discovered[?since=<version>][&after=cx:cy]`

What has already been seen in the world, one record per square.

```json
{
  "version": 412,
  "tick": 123456,
  "full": true,
  "bounds": {"cx0": -3, "cy0": -2, "cx1": 4, "cy1": 3},
  "chunks": [[0, 0, 0, 3, "ffffffffffffffff"], [1, 0, 2210, 7, "0103070f1f3f7fff"]]
}
```

- A record is `[cx, cy, tick of first sighting, who saw it first, block
  mask]`. The mask is 16 hexadecimal characters, that is 8 bytes: a byte is
  a row of 8 × 8-cell blocks, starting from the north; bit 0 of the byte is
  the western block. A block is explored when at least one of its cells
  has been in the field of view of an awake agent (in the light of that
  tick). Records go in map order: row by row from the north, within a row
  from the west.
- `bounds` are the outermost explored squares, inclusive; `null` while
  nothing has been explored.
- `version` is how many blocks are explored in the whole world. The number
  only grows and is the same after a program restart. It also arrives in
  every frame (`map.version`): when it has grown, it is time for the page
  to ask what has changed.
- `since=<version>` sends only records changed after this version; then
  `full: false`. Change marks live in the program's memory: after a restart
  every record counts as changed. A `since` larger than the current version
  (the page outlived a restart with an older world) gets a full answer,
  `full: true`.
- One answer has no more than 4,096 records. If more remain, the answer has
  `next: [cx, cy]`, the last square of this answer; continue with the same
  request with `after=cx:cy` until `next` disappears.
- `tick` is the tick the answer is for. The server receives the state of
  the land from the world once a second (and immediately after a step while
  paused), so `tick` may be slightly older than the frame's tick.

### `GET /v1/map/chunk/{cx}/{cy}[?reveal=1]`

The unchanging land of one square: 16 + 10 × 4,096 = 40,976 bytes.

| Offset | Size | What |
| --- | --- | --- |
| 0 | 4 | tag `GNCK` |
| 4 | 2 | version, `u16` = `1` |
| 6 | 2 | side of the square `N`, `u16` = `64` |
| 8 | 4 | `cx`, `i32` |
| 12 | 4 | `cy`, `i32` |
| 16 | 4 × 4 096 | elevation of the cell, `i32`, decimetres above sea level |
| 16 400 | 4 096 | basin, `u8`: water depth on the cell on the wettest day, dm; `0` is always land |
| 20 496 | 4 096 | roughness, `u8`: the largest sharp drop within the cell, dm (`255` is 25.5 m or more) |
| 24 592 | 4 096 | hillshade (Horn's method, azimuth 315°, altitude 45°), 0–255; flat ground is 180 |
| 28 688 | 4 096 | plant species (`index` from `plants` in `/v1/world`), `255` means no plant (basin, bare ground) |
| 32 784 | 4 096 | richness of the cell, 1–255 (`0` means no plant): the larger, the more food it gives |
| 36 880 | 4 096 | how much food the cell's plant holds at the height of its season in an ordinary year, 0–255 (no more than `map.max_food_cap`) |

Untouched land does not change over the life of the world, so the answer
has an `ETag`, `"<first 12 characters of the world manifest hash>-<cx>-<cy>"`,
and `Cache-Control: no-cache`: the browser keeps the square and asks each
time (`If-None-Match`) whether it is the same; on a match the server
answers `304` without a body (the fog rule is checked then too). How much
water is in the basins today and how much food is on the cells now is told
by `/v1/map/live`. There is no temperature layer: how to compute it per
cell is described in `temperature` in `/v1/world`. A step down is
dangerous where the roughness is at least `map.fall_drop_dm`.

### `GET /v1/map/live?chunks=cx:cy,…[&reveal=1]`

What changes in the squares: food, water and trails. `chunks` holds 1 to
16 squares separated by commas; the whole answer is for one tick. A 24-byte
header and 8 + 4 × 4,096 = 16,392 bytes for each square served, in request
order (no more than 262,296 bytes):

| Offset | Size | What |
| --- | --- | --- |
| 0 | 4 | tag `GNLV` |
| 4 | 2 | version, `u16` = `1` |
| 6 | 2 | `N`, `u16` = `64` |
| 8 | 8 | tick, `u64` |
| 16 | 4 | water version, `u32` (as `water.version` of the frame) |
| 20 | 2 | how many squares are in the answer, `u16` |
| 22 | 2 | `0` |

and for each square:

| Offset | Size | What |
| --- | --- | --- |
| 0 | 4 + 4 | `cx`, `cy`, `i32` |
| 8 | 4 096 | food: how many units are on the cell at this tick: what the plant gives (ripe berries, fruit, nuts; regrown cereals, greens, roots) plus operator food; `255` means this much or more |
| 4 104 | 4 096 | water depth on the cell today, dm: `0` is dry; water under ice counts too |
| 8 200 | 4 096 | marks: bit 0 ice, bit 1 stagnant water, bit 2 land under snow |
| 12 296 | 4 096 | trails: `255 × √(min(n, 24) / 24)`, where `n` is how many ticks during the last world day some agent stood on the cell; at least `1` where someone stood, `0` where nobody did |

An answer may contain fewer squares than requested: unexplored ones are
skipped (see the fog rule). A cell is water if its basin is deeper than
`water.drop` of the frame: in summer shallow ponds dry up and lakes shrink;
in autumn and winter everything fills up again. A depth up to `wade_depth`
(3 dm) is a ford. Water changes no more than once per world day, together
with something in the frame's `water`; then `water.version` grows. Food
changes with the seasons: in summer and autumn there is plenty on bushes
and trees, by spring almost nothing. A square everyone has left is not
recomputed by the world ("asleep"); its food in the answer is shown as it
would have become by this tick, the same that a returning agent will find.

### `GET /v1/map/coarse?cx0=&cy0=&w=&h=[&reveal=1]`

A coarse map of a rectangle of squares, in blocks of 8 × 8 cells (600 m):
for distant zoom levels and the minimap. `cx0`, `cy0` are the north-west
square, `w` and `h` from 1 to 16 squares. A 20-byte header, then the
squares row by row from the north (no more than 20 + 256 × 257 = 65,812
bytes):

| Offset | Size | What |
| --- | --- | --- |
| 0 | 4 | tag `GNCO` |
| 4 | 2 | version, `u16` = `1` |
| 6 | 2 | `N`, `u16` = `64` |
| 8 | 4 + 4 | `cx0`, `cy0`, `i32` |
| 16 | 2 + 2 | `w`, `h`, `u16` |

For each square there is a presence byte: `0` means the square is absent
(nobody has seen it yet), `1` full, `2` relief only (an unexplored square
served with `reveal=1`). If the square is present, the byte is followed by
64 blocks of 4 bytes each, row by row from the north:

| Offset | Size | What |
| --- | --- | --- |
| 0 | 2 | mean elevation of the block, `i16`, metres |
| 2 | 1 | water: how many of the block's 64 cells are basins, 0–64 |
| 3 | 1 | prevailing plant species, `255` means none or not computed (always for "relief only") |

An explored square is reduced to blocks from its real land; "relief only"
is a quick sketch: elevation and water from one sample per block, without
plants.

### `GET /v1/layers/disease?days=<1..30>`

The "Diseases" layer: who is ill now and who caught what from whom during
the last `days` days (7 by default). This is JSON, not a binary layer:
there are few sick agents. The server derives it from `infected` events
(their cause chains) and keeps the infections of the last 60 days,
including those lived before the program was started. `days` not from 1 to
30, or not an integer, gives `400`.

```json
{
  "tick": 325440,
  "days": 7,
  "from_tick": 315360,
  "agents": [
    {"id": 5, "alive": true, "x": 62, "y": 54, "marks": 11,
     "illnesses": [{"disease": 1, "stage": "sick", "severity": 358, "infectious": true}]},
    {"id": 9, "alive": true, "x": 63, "y": 52, "marks": 16,
     "illnesses": [{"disease": 1, "stage": "incubating", "severity": null, "infectious": false}]}
  ],
  "infections": [
    {"event": 63651, "tick": 316800, "agent": 5, "disease": 1, "via": "operator", "from": null, "species": null},
    {"event": 64638, "tick": 322525, "agent": 9, "disease": 1, "via": "contact", "from": 5, "species": null}
  ]
}
```

- `tick` is the tick after which the layer was taken (as the frame's
  `tick`); `from_tick` is the tick from which infections are counted
  (`tick` − `days` days).
- `agents` are everyone who is now infected, ill or wounded, and everyone
  named in `infections` (including those already healthy and the dead), in
  increasing order of `id`: where it stands now (a dead agent: where it
  died), `marks` (marks, as in the frame), `illnesses` (infections and
  diseases now, without immunity): `disease` is the number from `diseases`
  in `/v1/world`, `stage` is `incubating` (latent period, no signs) or
  `sick` (ill), `severity` is severity in ‰ (only for `sick`),
  `infectious` means it can infect others now.
- `infections` are the infections of these days, oldest first, no more
  than 1,000 (if more, the latest): `event` is the number of the `infected`
  event, `agent` who was infected, `disease`, `via` how (`contact`,
  `water`, `food`, `wound`, `environment`, `operator` by an operator
  command), `from` from whom (only for `contact`; `null` if the server no
  longer remembers the source's infection), `species` what it ate (only for
  `food`). The "who infected whom" line goes from `from` to `agent`.

Other agents can see an agent's disease only when it "looks ill" (bit 1 of
`marks`); contagiousness and the latent period are seen only by the
observer.

### `GET /v1/state`

The latest frame. The same object arrives in the stream as the `frame`
event.

```json
{
  "instance": "5f0c2a9e41d7b3a8",
  "tick": 4755,
  "time": {"year": 1, "day": 94, "hour": 13, "minute": 15},
  "time_text": "4 апреля, 1-й год, 13:15",
  "date": {
    "year": 1, "month": 4, "day": 4, "hour": 13, "minute": 15,
    "day_of_year": 94, "calendar_day": 93,
    "season": "spring", "season_text": "весна",
    "text": "4 апреля, 1-й год, 13:15"
  },
  "weather": {"kind": "cloudy", "text": "облачно", "air": 168, "light": 700,
              "raining": false, "snowing": false, "storm": false},
  "water": {"drop": 3, "frost": false, "snow_cover": false, "stagnant": false, "version": 2},
  "paused": false,
  "speed": {"requested": 365.0, "max": false, "actual": 364.2},
  "alive": 10,
  "dead": 0,
  "agents": [
    {
      "id": 1,
      "x": 34,
      "y": 56,
      "asleep": false,
      "action": "move",
      "hunger": 230000,
      "thirst": 410000,
      "energy": 770000,
      "health": 1000000,
      "health_max": 1000000,
      "need": "thirst",
      "marks": 0,
      "sex": "female",
      "stage": "adult",
      "size": 1000,
      "carried_by": null,
      "carrying": 14,
      "pregnant": false,
      "mother": null,
      "pregnancy_visible": false,
      "age_days": 9890
    }
  ],
  "last_link": {"segment": 78, "hash": "3f2a…64 hex"},
  "map": {"version": 412, "chunks": 9}
}
```

- `instance` is the number of this program run, as in `/v1/world`.
- `time`: year, day of the year (from 1), hour and minute; `time_text` is
  the date in words, as `date.text`.
- `date`: the calendar date: year (from 1), month (1–12), day of the month,
  hour, minute, day of the year (from 1), calendar day (as in `/v1/stats`),
  season (`spring`, `summer`, `autumn`, `winter`) and its name, the date in
  words («4 апреля, 1-й год, 13:15»).
- `weather`: the weather now: `kind` (`clear`, `cloudy`, `rain`, `storm`
  thunderstorm, `snow`, `fog`, `heat`) and the word `text`; `air` is the
  air at elevation 0, tenths of °C (`168` is +16.8 °C; for a cell at
  elevation see `temperature` in `/v1/world`); `light` is light 0–1000:
  400–1000 by day depending on the weather, at night only the moon (up to
  200), half an hour of twilight at sunrise and sunset; `raining`: it is
  raining (also in a thunderstorm), `snowing`: it is snowing, `storm`: a
  thunderstorm with wind. The weather is for the whole day, while rain
  falls for a few hours: on a rainy day `raining` can also be `false`.
- `water`: the water of this day: `drop` is how many decimetres the water
  level is below the wettest one (`0`: the basins are full); `frost`:
  water shallower than 10 dm is under ice; `snow_cover`: snow lies on the
  land; `stagnant`: shallow water stands and warms up (the mean temperature
  of the day is above +15 °C); `version` grows when any of these changes,
  that is the water in `/v1/map/live`. None of this changes more often
  than once per world day.
- `map`: the exploration map: `version` is how many blocks are explored in
  the whole world (as in `/v1/map/discovered`; when the number has grown,
  it is time for the page to ask what changed), `chunks` is in how many
  squares something has been explored. Updated once a second.
- `speed.requested` is the requested speed (world minutes per minute),
  irrelevant with `max: true`; `actual` is the actual speed over the last
  seconds; `0` while there is no measurement (right after start or a speed
  change). A change of speed or pause produces a new frame at once, without
  waiting for a tick.
- `action` is what the agent did on the last tick: `idle`, `move`, `eat`,
  `drink`, `sleep`, `rest` (lying without falling asleep); life cycle:
  `mate` (chooses a partner), `nurse` (breastfeeds), `feed` (gives a child
  food), `carry` (picks up a child), `put_down` (puts it down); matter:
  `pick` (takes a piece of stone or wood into a hand), `drop` (lets it
  fall), `strike` (hits a piece with the one in a hand), `cut` (cuts a
  piece with the edge of the one in a hand), `break` (bends a stick over
  the knee), `place` (puts a piece on the site of the patch). Until the
  first tick after the program starts: `sleep` for those asleep and `idle`
  for the rest.
- `health_max` is the largest health the body can have now: 1,000,000 in
  an adult, less in a child according to body size (about 200,000 in a
  newborn), lower in old age. A healthy agent has `health` equal to
  `health_max`; the share of `health` in `health_max` is what the page
  shows as "Health" in percent.
- `need` is the most pressing need if it is above 500,000: `hunger`,
  `thirst`, `energy`, `cold` (the body has cooled: core below +35.75 °C) or
  `heat` (overheated: core above +38.56 °C); otherwise `null`. Used for the
  colour on the map.
- `marks` are health marks for the map, bits: 0 (`1`) ill (there are signs
  of disease), 1 (`2`) looks ill (disease severity from 25 % or an open
  wound; other agents see this too), 2 (`4`) wounded, 3 (`8`) contagious
  now (can pass on a contagious disease; only the observer sees this), 4
  (`16`) infected, no signs yet. `0` means healthy. Details are in
  `condition` of the agent card and in `/v1/layers/disease`.
- Life cycle (part 3): `sex` (`female`, `male`); `stage` is the stage of
  life (`infant`, `child`, `adolescent`, `adult`, `elder`, see
  `life_stages` in `/v1/world`); `size` is body size in per mille of an
  adult (newborn 200, at 10 years 680, from 19 years 1000; from the data
  pack table): small ones are drawn smaller. `carried_by` is who carries the
  agent in their arms (`null` if nobody: then it stands by itself),
  `carrying` is whom the agent itself carries. `pregnant`: is pregnant (the
  observer knows from conception; she herself feels it from about day 60,
  others see it from day 120). `mother`: for a child under 12, the number
  of its mother (alive or already dead) for the "Families" layer, `null`
  for others. `pregnancy_visible`: the pregnancy is already visible from
  outside (from the same day as `visible` in the card, by
  `pregnancy.visible_day` of the data pack, usually from day 120): only then
  does the page draw the pregnancy mark on the map. `age_days` is the age in
  whole days (as in the agent card): for the "Age" column in the agent
  list.
- `last_link` is the last link of the hash chain, or `null`.

### `GET /v1/stream`

A stream of Server-Sent Events. Events:

- `frame`: an object as in `/v1/state`. No more than 10 times a second; at
  slow speed, every tick.
- `events`: an array of new events (see below) with importance from 1, in
  order of appearance.

After reconnecting, the client itself requests what it missed via
`/v1/events?after=<last id>`.

The stream needs no key and never ends, and a browser allows no more than
6 connections to one address across all tabs. So the page closes the
stream while its tab is hidden and opens it again (with a catch-up request)
when the tab is visible. A frame with a different `instance` means the
program has been restarted: the page closes the stream for good and asks
to open the new link from the program window.

### Event

```json
{
  "id": 1234,
  "tick": 4700,
  "time_text": "4 апреля, 1-й год, 12:20",
  "agent": 5,
  "kind": "died",
  "importance": 3,
  "text": "агент A5 умер от жажды в возрасте 27 лет",
  "cause": 1200,
  "command_id": null,
  "related": []
}
```

`kind`: `spawned`, `fell_asleep`, `woke_up`, `collapsed`, `ate`, `drank`,
`need_critical`, `need_relieved`, `died`, `command_applied`,
`command_rejected`, `infected` (caught an infection; the agent does not see
this, only the observer), `fell_ill` (fell ill: "agent A3 fell ill: fever,
severity 46 %"), `recovered`, `injured` (got hurt), `wound_healed`,
`became_elder` (turned 45); life cycle (part 3): `mated` (a pair: "agent A3
and agent A7 formed a pair"; each of the two has its own event; in the
page's common feed and in `genesis events` the pair is shown once, by the
event of the agent with the smaller number, and in each agent's card by
its own), `conceived` (a pregnancy began; agents do not see it, only the
observer), `pregnancy_noticed` (the pregnancy became noticeable, around day
90), `born` (`agent` is the child: "agent A3 gave birth to a daughter,
agent A14; the father is agent A7"), `miscarried` (the pregnancy ended),
`weaned` (the child is no longer breastfed), `became_adult` (turned 16);
matter: `picked` (took a piece into a hand, from the ground or new from a
stock of the patch), `dropped` (let a piece fall; also when the holder died);
both have `importance` 0; `struck` (hit a piece with another: "agent A3
struck piece 812 with piece 790: piece 815 came off"; `importance` 1 when a
flake came off, else 0); `cut_through` (cut a piece through: "agent A3 cut
through piece 812 with piece 790: piece 815 fell off") and `broke` (broke a
stick over the knee), both with `importance` 1; `placed` (put a piece on the
site of the patch; "it fell to the ground" when nothing held it) and `fell`
(a placed piece fell when what held it up was taken away), both with
`importance` 0;
land: `chunk_discovered` (an agent was the first to see something in a new
square: "agent A3 was the first to see new places: 6.5 km east, 900 m
north of the start"; the place is the middle of the square; such an event
has the fields `cx` and `cy`, other events do not; its `importance` is 0,
so such events are not in the default list or in the agent card, and with
`min_importance=0` they are visible). The birth chain: `born` ←
`conceived` ← `mated`; death in childbirth (`died` with cause
`childbirth`) leads to the `born` of the first child. `related` are other
agents the event is about: the partner for `mated`, the father for
`conceived`, the mother and father for `born`; an empty array for the
others. A birth (`born`) also goes into the `recent_events` of the mother
and the father. Verbs in `text` agree with the sex of the event's agent
(Russian marks grammatical gender on past-tense verbs): «агент A3 уснула»
("agent A3 fell asleep", feminine), «агент A7 проснулся, спал 7 ч 2 мин»
("agent A7 woke up, slept 7 h 2 min", masculine), «агент A3 умерла при
родах в возрасте 24 лет» ("agent A3 died in childbirth aged 24"), as in
«врач Иванова пришла» ("doctor Ivanova arrived", feminine verb with a
grammatically masculine noun). `importance`: 0 ordinary (eating,
drinking), 1 notable (sleep, relief), 2 important, 3 critical (death).
`agent` and `cause` may be `null`. `command_id` is the command number for
`command_applied` and `command_rejected`, `null` for the others. The
server keeps the last 5,000 events with importance from 1. When the
program starts, it takes them from disk, together with the events of the
world hour not yet closed. `need_critical` events pointed to by `cause`
are kept longer, the last 20,000, as are `infected`, `fell_ill`,
`injured`, and also `recovered`, `became_elder`, `born`, `conceived` and
the `mated` from which a pregnancy began: "Chronicle" entries (end of an
epidemic, first elder, births) and birth chains point to them.
`need_critical` itself has no cause: it is the first link of the chain.
The disease chain: `died` ← `fell_ill` ← `infected` ← the `infected` of
the agent it caught the disease from, and so on to the first case (it has
no cause: "not from another agent, caught it by itself") or to an operator
command. A death from an inflamed wound leads to `injured`. Deaths
(`died`) together with their cause chains are kept by the server for the
whole time of the world, even when they are older than the last 5,000
events.

### `GET /v1/events?after=<id>&min_importance=<0..3>&limit=<1..1000>`

`{"events": [...]}`: events with `id > after`, in increasing order of
`id`. Defaults: `after=0`, `min_importance=1`, `limit=200`; if there are
more events than `limit`, the latest are returned. Deaths older than the
last 5,000 events are also included in the answer (before the others, by
`id`).

### `GET /v1/events/{id}/why`

The chain of causes ("Why?"), without a language model.

```json
{
  "event": {"id": 1234, "kind": "died", "...": "..."},
  "chain": [{"id": 1200, "kind": "need_critical", "...": "..."}],
  "facts": [
    "До ближайшей воды было 1,1 км.",
    "Агент помнил мест с водой: 0.",
    "Последний раз пил: 11 апреля, 1-й год, 08:12, за 15 ч 48 мин до смерти."
  ]
}
```

`chain` goes from the nearest cause to the most distant. `facts` exist for
deaths that happened while the server was running; otherwise an empty
array. If the operator fed, gave water to, warmed, cooled or let the agent
rest (`tend_agent`), the facts mention this too: "The operator gave the
agent water: 3 April, year 1, 10:00, 2 d 4 h before death." The distance
to water is to the water of that day: a dried-up pond does not count.
`404` if the event is not in the server's memory.

For a death from hypothermia (`hypothermia`) or heat stroke
(`heatstroke`), the facts are about the weather and the body:

```json
[
  "Воздух в момент смерти: −25,9 °C, погода: ясно; с начала суток от −25,9 °C до −22,3 °C.",
  "Перед смертью: тело +28,0 °C, ощущалось −25,9 °C.",
  "Других агентов рядом (не дальше 75 м): 0.",
  "Переохлаждение длилось 2 ч 57 мин.",
  "Возраст: 27 лет."
]
```

The air is on the agent's cell (corrected for elevation), from midnight to
the death. Distances in the facts are in metres and kilometres: "The
nearest water was 450 m away.", "The water was where the agent died.",
"There was no water within 4.8 km." (water is searched for within 4.8 km,
food within 3 km: "The nearest food was 1.1 km away."). "Hunger before
death: 97 %; a hungry agent shivers less and freezes faster." appears only
if hunger was critical; "The body was wet" if wetness was at least half;
"The agent was standing in water." if it was. For heat stroke, instead of
hunger, thirst ("Thirst before death: 95 %; without water, sweat hardly
cools."), instead of neighbours, shade ("The agent was in the shade of
trees." or "There was no shade where the agent died.") and the distance to
water; "The overheating lasted 40 min." How long the danger lasted is
known if it began while the server was running.

For a death from disease (`illness`) or a wound (`injury`), the facts are
about the agent's diseases and wound before death, then about what made
them worse, and when the agent last ate and drank:

```json
[
  "Болезнь: лихорадка, тяжесть 52 %; заболел 3 мая, 2-й год, 10:00, за 4 дн 2 ч до смерти.",
  "Заразился 30 апреля, 2-й год, 14:12: от агента A3.",
  "Голод перед смертью: 71 %; голодному болезнь тяжелее, а рана заживает медленнее.",
  "С 45 лет болезни тяжелее, а иммунитет после них короче.",
  "Последний раз ел: 6 мая, 2-й год, 18:40, за 15 ч 20 мин до смерти.",
  "Последний раз пил: 7 мая, 2-й год, 07:02, за 2 ч 58 мин до смерти.",
  "Возраст: 52 года."
]
```

- For each disease: "Disease: …, severity …; fell ill …, … before death."
  (or "Infected: cold, no signs yet.") and where it came from: "Caught it
  …: from agent A3." ("from another agent." if the server no longer
  remembers the source's infection), "Caught it …: from stagnant water.",
  "Was poisoned …: ate poisonous berries.", "Infection got into the wound
  ….", "Caught it …: not from another agent, picked it up by itself.",
  "Caught it …: by an operator command."
- For a wound: "Wound: severity 80 % (62 % before death); got hurt …, …
  before death."; for a death from a wound also "A fresh severe wound
  (more severe than 50 %) bleeds: health drains until it begins to heal;
  in sleep and at rest a wound heals twice as fast."
- "Hunger before death: …" if hunger was above 60 %; "Thirst before
  death: …" if thirst was critical; the line about 45 years if the agent
  was 45 or older.

For a death of old age (`old_age`):

```json
[
  "Смерть от старости: с 45 лет шанс умереть растёт с каждым годом.",
  "В 72 года шанс умереть от старости — около 6 % в год.",
  "Наибольшее здоровье в этом возрасте: 78 %.",
  "Возраст: 72 года."
]
```

The chance per year is "less than 1 %", "about N %" or "more than 99 %";
the largest health declines with age. If the agent was ill or wounded
before death, the same facts about the disease and wound as above come
before the age.

For a death in childbirth (`childbirth`): the children of this birth, what
made the birth harder (judged by the mother before the birth) and the
chance of dying in such a birth:

```json
[
  "Роды двойней: сын — агент A14, дочь — агент A15.",
  "Смерть при родах: роды тяжелее у очень молодых и немолодых матерей, у больных, голодных и при двойне.",
  "Возраст матери — 41 год: после 40 лет роды опаснее.",
  "Двойня: роды двойней опаснее.",
  "Шанс умереть при таких родах — около 4,0 %.",
  "Возраст: 41 год."
]
```

Other possible facts are "Mother's age, 17: births under 18 are more
dangerous.", "The mother was ill: fever; a birth is more dangerous for a
sick mother.", "Mother's hunger: 85 %; a birth is more dangerous for a
hungry mother." (hunger from 70 %) and "The birth took the mother's last
strength: health was 12 %, and a birth takes 15 %.". The chance is "about
0.8 %", "about 35 %", "less than 0.1 %". For an infant or a child under 3
who died of hunger or thirst: where the mother was ("The mother (agent A3)
was 300 m away.", "The mother (agent A3) died in childbirth (2 May, year
3, 06:10).") and "Last breastfed: …, by agent A3, 1 d 4 h before death."
(or "Was never breastfed in its whole life."). Verbs in the facts agree
with the sex of the deceased («Последний раз пила: …», «Заразилась …»,
«Не ела ни разу …» are feminine forms).

A birth (`born`, the child's event) also has facts:

```json
[
  "Мать — агент A3, 24 года; отец — агент A7, 31 год.",
  "Беременность длилась 268 дней: зачатие — 3 мая, 2-й год, 14:20.",
  "Двойня: вместе с ней родился брат — агент A15.",
  "Это 2-е роды матери; прошлые были 14 марта, 1-й год, 1 год назад.",
  "Мать при родах голодала: голод 82 %.",
  "Мать умерла при родах.",
  "Поколение: 1 (у первых агентов мира — 0)."
]
```

A father who died before the birth: "father: agent A7 (died 2 May, year 3,
10:00, 4 d 3 h before the birth)". "This is the mother's first birth." if
she had not given birth before. Hunger if it was from 70 %; "The mother
was ill at the birth: cold." if she was ill. The birth chain is
`conceived`, `mated`.

The server knows diseases and wounds if they ran while the server was
running; where a disease came from, if the infection was no earlier than
60 days before death (including before the program was started). The last
fact of any death is the age: "Age: 72 years."

### `GET /v1/agents/{id}`

```json
{
  "id": 5,
  "alive": true,
  "x": 11,
  "y": 69,
  "asleep": false,
  "hunger": 280000,
  "thirst": 20000,
  "energy": 620000,
  "health": 1000000,
  "health_max": 1000000,
  "action": "move",
  "action_text": "идёт",
  "core_temp": 369,
  "felt_temp": 132,
  "wet": 0,
  "feels": "cool",
  "feels_text": "прохладно",
  "born_tick": 0,
  "age_text": "27 лет",
  "age_days": 9890,
  "age_years": 27,
  "life_stage": "adult",
  "life_stage_text": "взрослый",
  "life_text": "женщина, 27 лет",
  "sex": "female",
  "generation": 0,
  "family": {
    "generation": 0,
    "founder": true,
    "born_here": false,
    "generation_text": "поколение 0, из первых агентов мира",
    "mother": null,
    "father": null,
    "partners": [
      {"agent": 6, "sex": "male", "alive": true, "kind": "partner", "relation": "партнёр",
       "life_text": "мужчина, 31 год", "died_tick": null, "death_cause": null, "death_text": null,
       "text": "партнёр — A6, мужчина, 31 год; образовывали пару 12 раз, общих детей: 1",
       "mated": 12, "first_tick": 2210, "last_tick": 300050, "children": 1}
    ],
    "children": [
      {"agent": 14, "sex": "female", "alive": true, "kind": "child", "relation": "дочь",
       "life_text": "младенец, 3 месяца", "died_tick": null, "death_cause": null, "death_text": null,
       "text": "дочь — A14, младенец, 3 месяца; отец — A6", "other_parent": 6}
    ],
    "siblings": [],
    "descendants": 1,
    "living_descendants": 1
  },
  "reproduction": {
    "pregnancy": null,
    "lactating": true,
    "nursing": [14],
    "carrying": 14,
    "carried_by": null,
    "nursed_by": null,
    "nursed_tick": null,
    "weaned": true,
    "births": 1,
    "last_birth_tick": 300100,
    "texts": ["кормит грудью A14", "несёт на руках A14"]
  },
  "condition": {
    "malaise": 358,
    "pain": 0,
    "nausea": 0,
    "fever": true,
    "sick": true,
    "looks_ill": true,
    "infectious": true,
    "illnesses": [
      {"disease": 1, "id": "fever", "name": "лихорадка", "stage": "sick",
       "onset_tick": null, "since_tick": 323443, "until_tick": 338659,
       "severity": 358, "day": 2, "days": 11, "infectious": true,
       "infected_event": 63651, "fell_ill_event": 64822,
       "text": "болеет, 2-й день из ~11"},
      {"disease": 0, "id": "cold", "name": "простуда", "stage": "incubating",
       "onset_tick": 326100, "since_tick": null, "until_tick": null,
       "severity": null, "day": null, "days": null, "infectious": false,
       "infected_event": 64990, "fell_ill_event": null,
       "text": "скрытый период"}
    ],
    "immunities": [
      {"disease": 2, "id": "gut_infection", "name": "кишечная инфекция",
       "until_tick": 345600, "text": "иммунитет до 2 декабря, 1-й год"}
    ],
    "injury": {"severity": 600, "severity_now": 540, "since_tick": 323000,
               "heals_tick": 331000, "days_left": 3, "infected": false,
               "event": 64700, "text": "рана, заживёт примерно через 3 дня"},
    "text": "болен: лихорадка; заражён: простуда, признаков ещё нет; ранен"
  },
  "memory": {
    "water_places": 3,
    "food_places": 40,
    "water_dried": 2,
    "home": {"x": 14, "y": 66},
    "foods": [
      {"species": 2, "id": "nut_tree", "name": "орешник", "relief": 49800, "bites": 8},
      {"species": 0, "id": "berry_bush", "name": "ягодный куст", "relief": 25000, "bites": 8}
    ],
    "aversions": [
      {"species": 6, "id": "toxic_berries", "name": "ядовитые ягоды",
       "since_tick": 117441, "until_tick": 376641, "meals": 1, "sick": 1,
       "illness": "poisoning", "text": "не ест: ядовитые ягоды — после отравления 21 июня, 1-й год"}
    ],
    "bad_water": [
      {"x": 113, "y": 20, "since_tick": 289819, "until_tick": 549019,
       "text": "не пьёт воду в одном месте (3,2 км к востоку, 1,1 км к северу от старта) — после болезни (кишечная инфекция) 19 октября, 1-й год"}
    ],
    "avoiding": [9],
    "partners": [
      {"agent": 6, "appeal": 260, "familiar_hours": 121, "mated": 12,
       "looked_ill": false, "reared_together": false,
       "text": "A6 — рядом 121 час, образовывали пару 12 раз"},
      {"agent": 8, "appeal": 100, "familiar_hours": 0, "mated": 0,
       "looked_ill": false, "reared_together": false, "text": "A8 — мало знакомы"}
    ],
    "kin": [
      {"agent": 14, "cues": ["mate_infant"], "since_tick": 300100, "with": 6,
       "text": "впервые видел A14 младенцем у A6, с которой образовывал пару"}
    ],
    "care": {"kind": "going_to", "agent": 14, "text": "идёт к A14"},
    "attached_to": null
  },
  "camp": {"x": 40, "y": -19, "nights": 12, "lean_nights": 3,
           "text": "стоянка: 2,1 км к востоку, 900 м к северу от старта; ночей там — 12; голодных ночей из последних 30 — 3"},
  "recent_events": [{"id": 1180, "kind": "woke_up", "...": "..."}],
  "death": null
}
```

- `health_max` is the largest health of the body now, as in the frame; for
  a dead agent, as it was last seen (1,000,000 if it was never seen alive).
- `action` is what the agent did on the last tick, as in the frame;
  `action_text` is the same in words: "standing still", "walking",
  "eating", "drinking", "sleeping", "resting".
- `core_temp` is the body (core) temperature, tenths of °C, normal 370;
  `felt_temp` is how warm it actually is for the agent: air plus wetness,
  water around, wind, shade, neighbours nearby, movement; `wet` is how wet
  it is, 0–1000.
- `feels` is how it feels: `freezing` (core below +36.5 °C or felt below
  +5 °C: the comfort band minus 10 °C), `overheating` (core above
  +37.5 °C), `cool` (felt below the comfort band, +15 °C), `hot` (above
  +28 °C), otherwise `comfortable`. The band limits are `temperature` in
  `/v1/world`. The heat of a fever does not count here: the amount by
  which fever raises the core is subtracted from it (but not below
  +37 °C), so a sick agent with fever in the cold is "freezing" or "cool",
  not "overheating". The fever itself is `condition.fever`.
- `born_tick` is the tick when the agent appeared in the world; `age_text`
  is the age in words ("27 years"). The world's first agents are adults
  aged 16–35. `age_days`, `age_years` are the age in days and in whole
  years (for a dead agent, on the day of death); `life_stage` is the stage
  of life (`infant`, `child`, `adolescent`, `adult`, `elder`, see
  `life_stages` in `/v1/world`), `life_stage_text` its word; `life_text` is
  who the agent is by sex and age: "woman, 27 years", "man, 31 years",
  "girl (teenage), 14 years", "boy, 4 years", "infant, 3 months", "newborn
  girl" (younger than a day), "elderly woman, 52 years" (from 45). `sex`
  is `female` or `male`.
- `generation`: the world's first agents and those added by the operator
  are 0, a child is 1 more than the older of its parents.
- `family` is "Family": kinship from the world's records (not what the
  brain has learned; that is in `memory.kin`). `founder`: one of the
  world's first agents; `born_here`: born in the world; `generation_text`:
  "generation 2", "generation 0, one of the world's first agents",
  "generation 0, added by the operator". `mother`, `father` (or `null`),
  `partners`, `children`, `siblings` are relatives; each has `agent`,
  `sex`, `alive`, `kind` (`mother`, `father`, `partner`, `child`,
  `sibling` (brother or sister of the same parents), `twin`,
  `half_sibling_maternal` (of the same mother), `half_sibling_paternal`
  (of the same father)), `relation`, the relation in words ("mother",
  "father", "partner" in masculine and feminine forms, "daughter", "son",
  "sister", "brother", "twin sister", "twin brother", "maternal
  half-sister", "paternal half-brother"), `life_text` (sex and age now or on
  the day of death), `died_tick`, `death_cause`, `death_text` ("died in
  childbirth aged 24"; `null` for the living), `text`, all together:
  "mother: A3, woman, 45 years", "father: A7, died of old age aged 63";
  `other_parent`: for a child, the other parent (not the agent itself) if
  known, and then `text` ends with it: "daughter: A14, infant, 3 months;
  father: A6"; `null` for other relatives. The page shows dead relatives in
  grey, with the word "died". Partners are those with whom the agent formed
  a pair (by `mated` events) or with whom it has children, no more than 20
  (the most recent), from first to last, with also `mated` (how many times
  they formed a pair), `first_tick`, `last_tick`, `children` (common
  children). Children and brothers and sisters go from oldest to youngest
  (full siblings first, then by one parent). `descendants`,
  `living_descendants` are descendants of all generations and how many of
  them are alive.
- `reproduction`: pregnancy, milk and a child in arms, as the observer
  sees them (`null` for a dead agent). `pregnancy` (or `null`):
  `conceived_tick`, `day` (whole days since conception), `due_tick` (when
  the birth is due), `father`, `twins` (there will be twins), `felt` (she
  already feels the pregnancy, from about day 60), `visible` (others
  already see it, from day 120), `event` (the `conceived` event), `text`:
  "pregnant, 12 days; does not feel it yet herself", "pregnant, about 3
  months; not yet visible to others", "pregnant, about 7 months, twins".
  `lactating`: has milk; `nursing`: the children she breastfeeds;
  `carrying`: whom the agent carries; `carried_by`: who carries the agent;
  for a child, `nursed_by`, `nursed_tick` (who last breastfed it and when),
  `weaned` (no longer breastfed; also `true` for the world's first agents);
  `births`, `last_birth_tick`: how many births there have been and when the
  last one was. `texts` is the same in words, in order: the pregnancy,
  "breastfeeding A14" ("… A14 and A15"), "carrying A14", "carried by A3",
  "breastfed by A3" (if breastfed during the last day).
- `condition` is health as the observer sees it (`null` for a dead agent):
  - `malaise` is how unwell the agent feels, 0–1000 (from the most severe
    disease and half of the others); `pain` is pain from a wound (stronger
    if it is infected), 0–1000; `nausea`, 0–1000 (with poisoning and gut
    infection); `fever`; the agent feels all of these itself;
  - `sick`: there are signs of disease; `looks_ill`: looks ill to others
    (severity from 25 % or a wound); `infectious`: can infect others now
    (only the observer sees this);
  - `illnesses` are infections and diseases in catalog order: `stage` is
    `incubating` (infected, latent period: no signs, but it may already be
    contagious) or `sick`. `incubating` has `onset_tick`, when the signs
    will begin; `sick` has `since_tick` (from which tick it is ill),
    `until_tick` (when it will pass; `null` for wound inflammation: it
    passes when the wound heals), `severity` (‰), `day` (which day of the
    disease, from 1) and `days` (how many days it is to last).
    `infected_event` is the `infected` event (where "Why?" starts),
    `fell_ill_event` the `fell_ill` event, when signs appeared. `text` in
    words: "latent period", "latent period, already contagious", "ill, day
    3 of ~6", "ill, day 2; will pass when the wound heals";
  - `immunities`: what the agent is immune to and until which tick:
    "immune until 12 March, year 2";
  - `injury`: an open wound or `null`: `severity` at the time of injury,
    `severity_now` now (falls as the wound heals), ‰; `heals_tick` is when
    it will heal if healing continues the same way (rest brings it closer,
    hunger and inflammation push it away), `days_left` how many days until
    then, rounded to whole days (0 means less than half a day); `infected`:
    infection has got into the wound (wound inflammation in its latent
    period or already under way); `event` is the `injured` event; `text`:
    "wound, will heal in about 5 days", "wound, will heal soon", "infection
    got into the wound, will heal in about 9 days" (inflammation still
    latent), "the wound is inflamed, will heal in about 8 days"
    (inflammation under way);
  - `text`, all together: "healthy", "ill: cold", "ill: fever, wound
    inflammation; infected: cold, no signs yet; wounded".
- `camp` is a living agent's camp: the place it returns to for the night
  (reported by the brain, from version 16): cell `x`, `y`, `nights` (how
  many nights it has spent there), `lean_nights` (how many of the last 30
  nights it went to sleep hungry), `text` (the same in words, with the
  place in kilometres from the start, and why the camp no longer holds it,
  if that is the case). `null` means there is no camp; for brains before
  version 16 and for the dead, always `null`.
- `memory` is what the agent remembers (reported by the brain, read-only):
  places with water and with food; `water_dried` is how many times since
  birth it found a remembered water place dry (it forgets such a place, and
  one that refilled and dried up again counts once more); `home` is where
  it last fell asleep (or `null`); `foods` are the species it knows by
  taste, the most filling first: `relief` is how much hunger actually goes
  per bite (scale 1,000,000, the mean over the last bites; 25,000 is the
  standard unit), `bites` is from how many bites it learned this. The agent
  was not told that a species is edible or how much it gives: it learns
  this itself. `aversions` is the food it does not eat now because it felt
  unwell (nausea) after it: `since_tick` is when nausea last came after
  this food, `until_tick` until which tick it will avoid it, `meals` how
  many times it ate it, `sick` after how many of them it was nauseous;
  `illness` is which disease made it unwell then (`id` from `diseases`,
  `null` if the server did not see it); `text`: "does not eat: poisonous
  berries, after poisoning on 21 June, year 1". The agent does not know
  that the berries are poisonous: it linked the nausea with what it ate
  shortly before, so it sometimes also avoids harmless food eaten the same
  day. `bad_water` are water places where it does not drink for the same
  reason (cell, until which tick, `text`: "does not drink water in one
  place (3.2 km east, 1.1 km north of the start), after illness (gut
  infection) on 19 October, year 1"). `avoiding` are the numbers of agents
  who look ill and whom it moved away from during the last hour.
  `partners` is whom it would now prefer as a partner (learned, not told):
  adults of the other sex it has seen during the last 30 days, no more than
  three, the most preferred first. `appeal` is how much (a stranger is 100,
  the larger the stronger; below 50 it does not choose a partner),
  `familiar_hours` how many hours they have spent near each other as
  adults, `mated` how many times they formed a pair, `looked_ill` recently
  looked ill, `reared_together` grew up near each other when small (it
  almost never chooses such agents until it has met nobody else for a
  whole year). `text`: "A6: nearby for 121 hours, formed a pair 12 times",
  "A8: barely acquainted". Those who raised it and its own children are not
  in this list: it does not choose them as partners.
  `kin` is whom it has learned to consider kin, by agent number: `cues`,
  by what: `nursed_me` (that agent breastfed this one); `carried_me` (that
  agent carried this one); `nursed` (this agent breastfed that one);
  `carried` (this agent carried that one); `carer_infant` (this agent
  first saw that one as an infant with whoever raised this agent);
  `mate_infant` (first saw it as an infant with someone it formed a pair
  with in the last two years); `reared_together` (they grew up near each
  other when small); `since_tick` is when it first saw it, `with` with
  whom (for `carer_infant` and `mate_infant`, otherwise `null`); `text`:
  "A2 breastfed her; A2 carried her", "breastfed A14; carried A14", "first
  saw A14 as an infant with A6, with whom he formed a pair", "grew up next
  to A9". The agent was not told who is whose parent: it learns this only
  in this way.
  `care` is what it is doing for a child now (or `null`): `kind` is
  `carrying` "carrying A14", `nursing` "breastfeeding A14", `feeding`
  "giving food to A14", `going_to` "going to A14", `waiting` "waiting for
  A14 to catch up", `picking_up` "picking up A14", `putting_down` "putting
  A14 down to eat or drink"; for a small child, `following` "staying close
  to A3" (to the one it is attached to); `agent` is the number in the text,
  `text` the words.
  `attached_to`: for a child, whom it is attached to (who breastfed and
  carried it most), otherwise `null`.

For a dead agent: `alive: false`, `x`, `y` where it died, `health: 0`,
`death`: `{"tick": 17280, "cause": "dehydration", "text": "…"}`; `cause` is
`starvation`, `dehydration`, `exhaustion`, `hypothermia`, `heatstroke`,
`illness`, `old_age`, `injury` or `childbirth`. The body of a dead agent is
not kept, so `hunger`, `thirst`, `energy`, `action`, `action_text`,
`core_temp`, `felt_temp`, `wet`, `feels`, `feels_text` and `condition` are
`null` for it. The world keeps sex, generation and family for the dead
too, so they are present even for an agent who died before this run of
the program; `reproduction` is `null` for a dead agent. If the agent died
before this run, `memory` is `null` too. `memory` may also be `null` for a
living agent if the brain does not report memory. `404` if there was no
such agent.

### `GET /v1/agents/{id}/story`

"Life history": the main events of the agent's life, oldest first, from
the event log (the server rebuilds it on every program start, so it also
contains what happened before the start).

```json
{
  "agent": 14,
  "alive": true,
  "entries": [
    {"tick": 300100, "date_text": "3 февраля, 2-й год", "age_text": "0 дней",
     "kind": "born", "text": "Родилась; мать — A3, отец — A6", "event": 61200, "agent": 3},
    {"tick": 1100000, "date_text": "9 июля, 3-й год", "age_text": "1 год",
     "kind": "fell_ill", "text": "Заболела: простуда, тяжесть 22 %; выздоровела через 6 дней",
     "event": 220311, "agent": null},
    {"tick": 1500000, "date_text": "13 апреля, 4-й год", "age_text": "2 года",
     "kind": "weaned", "text": "Перестала кормиться грудью", "event": 301122, "agent": null},
    {"tick": 1600000, "date_text": "21 июня, 4-й год", "age_text": "2 года",
     "kind": "relative_died", "text": "Умер отец — A6 (от болезни)", "event": 320410, "agent": 6}
  ],
  "omitted": 0,
  "max_entries": 150
}
```

- `entries` are the records: `tick`, `date_text` (the day), `age_text`
  (the agent's age then: "4 years", "3 months", "0 days"), `kind`, `text`,
  `event` (the event from which "Why?" can be asked), `agent` (another
  agent the record is about, for a link). Verbs agree with the agent's sex.
- `kind` and `text`:
  - `appeared`: the agent was not born in the world: "Appeared in the world
    with the first agents, aged 24", "Appeared in the world by an operator
    command, aged 30" ("…, as a newborn"); `event` is `null`;
  - `born`: "Was born; mother: A3, father: A6" ("Was born (one of twins);
    …");
  - `weaned`: "Stopped breastfeeding" (only for those born in the world);
  - `became_adult`: "Turned 16: became an adult"; `became_elder`: "Turned
    45: old age began";
  - `paired`: the first pair with each partner: "First formed a pair with
    A6";
  - `child_born`, for the mother and the father: "A daughter, A14, was
    born", "A son, A15, was born (twins)"; `miscarried`: "The pregnancy
    ended";
  - `fell_ill`: "Fell ill: cold, severity 22 %", after recovery "; recovered
    after 6 days" is appended; `injured`: "Got hurt, severity 30 %", later
    "; the wound healed after 4 days";
  - `relative_died`: the death of a parent, a child or a partner with whom
    there were common children: "Mother died: A3 (in childbirth)", "Son
    died: A15 (of thirst)", "Partner died: A3 (of disease)";
  - `died`: "Died of disease (fever) aged 52".
- No more than 150 records per agent are kept, including the first one
  (`born` or `appeared`): when there are more, the oldest diseases and
  wounds (`fell_ill`, `injured`) go first, and when there are none, the
  oldest of the rest; the first always stays. `omitted` is how many records
  are no longer kept, `max_entries` is 150. `404` if there was no such
  agent.

### `GET /v1/agents/{id}/tree`

"Family tree": the agent, its parents and their parents (two generations
up), the partners with whom it has children, and its descendants three
generations down (children, grandchildren, great-grandchildren). No more
than 200 people: if there are more descendants, the distant ones are left
out (`truncated: true`).

```json
{
  "agent": 3,
  "people": [
    {"id": 3, "sex": "female", "alive": true, "generation": 0, "mother": null, "father": null,
     "founder": true, "born_here": false, "born_tick": 0, "died_tick": null, "death_cause": null,
     "from_year": 1, "to_year": null, "years_text": "с 1-го года", "life_text": "женщина, 27 лет",
     "children": 1, "depth": 0, "relation": null},
    {"id": 6, "sex": "male", "alive": false, "generation": 0, "mother": null, "father": null,
     "founder": true, "born_here": false, "born_tick": 0, "died_tick": 1600000, "death_cause": "illness",
     "from_year": 1, "to_year": 4, "years_text": "годы 1–4", "life_text": "мужчина, 34 года",
     "children": 1, "depth": 0, "relation": "партнёр"},
    {"id": 14, "sex": "female", "alive": true, "generation": 1, "mother": 3, "father": 6,
     "founder": false, "born_here": true, "born_tick": 300100, "died_tick": null, "death_cause": null,
     "from_year": 2, "to_year": null, "years_text": "со 2-го года", "life_text": "девочка, 3 года",
     "children": 0, "depth": 1, "relation": "дочь"}
  ],
  "truncated": false,
  "max_people": 200
}
```

- `people` are the people of the tree: first the agent itself, then the
  parents (`depth` −1), their parents (−2), partners (0), children (1),
  grandchildren (2), great-grandchildren (3). `relation` is how the person
  is related to the agent: "mother", "father", "grandmother",
  "grandfather", "partner" (masculine and feminine forms), "daughter",
  "son", "granddaughter", "grandson", "great-granddaughter",
  "great-grandson"; `null` for the agent itself. The page draws the lines
  by `mother` and `father` (if they are in the list).
- Each has: sex, whether alive, generation, parents, `founder` (one of the
  world's first agents), `born_here` (born in the world), `born_tick`
  (when it appeared) and `died_tick`, `death_cause`; `from_year`, `to_year`
  are the world years when it appeared and when it died; `years_text`:
  "from year 3", "years 3–34", "year 3" (appeared and died in the same
  year); `life_text` is sex and age now or on the day of death; `children`
  is how many children it has in total.
- `404` if there was no such agent.

### `GET /v1/agents/{id}/decisions?from=<tick>&to=<tick>`

The decision trail («Why?»): what the agent did on each tick and the
cause its brain recorded for it in the input log, next to the decision.
Ticks in a row with the same action and the same cause are one run. At
most 1440 ticks (a day) per answer; by default the last 60 ticks (`to` is
the last tick decided, `from` is `to − 59`). Older ticks are read from the
input log on disk, the last day from memory. Texts are in English. The
rules, the needs and where targets come from are listed in
[`decision-log.md`](decision-log.md).

```json
{
  "agent": 3,
  "from": 86340,
  "to": 86399,
  "runs": [
    {"from_tick": 86340, "to_tick": 86351, "ticks": 12,
     "time_text": "30 June, year 1, 14:00",
     "action": "move", "action_text": "walks north-east",
     "cause": {"rule": "go_to_food",
               "rule_text": "hungry, it walks to the food most worth the walk",
               "drive": {"kind": "hunger", "level": 62, "text": "hunger 62%"},
               "target": {"x": 104, "y": -37, "from": "memory", "from_text": "a place it remembers"},
               "who": null, "instead": null},
     "text": "Walks north-east for 12 minutes: hungry, it walks to the food most worth the walk (hunger 62%); to (104, -37), a place it remembers"}
  ]
}
```

- `cause` — `null` for ticks recorded without a cause (a world of file
  format 6, or a brain that does not tell). `rule` — the branch of the
  brain that chose the action; `drive` — the need that drove it, with its
  level (% of the scale; `cold`/`heat` in deci-°C, `felt_temperature` in
  whole °C); `target` — where it walks to and where that place came from
  (`sight`, `memory`, `unexplored`, `camp`, `home`, `agent`,
  `last_seen`); `who` — another agent the rule went by; `instead` — the
  plan a later rule overrode (a sore wound, care of a child, a target given
  up).
- `404` if the agent never lived.

### `GET /v1/agents/{id}/dossier`

The dossier: everything the world and its logs say about one agent, in
English. Assembled from the world's records (sex, birth, kin, death), the
event log (life story), the agent's body now and its brain's memory
summary, and the decision trail.

```json
{
  "id": 14, "name": null, "label": "A14", "sex": "female", "alive": true,
  "origin": "born", "generation": 1,
  "born_tick": 300100, "appeared_tick": 300100,
  "born_date": {"year": 2, "month": 2, "day": 3, "...": "as date in /v1/state"},
  "born_text": "born 3 February, year 2",
  "age_ticks": 1300000, "age_days": 902, "age_years": 2, "age_text": "2 years 5 months",
  "birthplace": null, "death": null,
  "mother": {"agent": 3, "sex": "female", "alive": true, "age_years": 27,
             "relation": "mother", "text": "mother A3, 27 years old"},
  "father": {"agent": 6, "sex": "male", "alive": false, "age_years": 41,
             "relation": "father", "text": "father A6, died aged 41 years"},
  "siblings": [], "children": [], "partners": [],
  "life_events": [{"tick": 300100, "date_text": "3 February, year 2", "age_text": "0 hours",
                   "kind": "born", "agent": 3, "text": "Born; mother A3"}],
  "life_events_omitted": 0,
  "now": {"x": 12, "y": -4, "asleep": false, "hunger": 34, "thirst": 12, "energy": 80,
          "health": 1000000, "health_max": 1000000, "core_temp": 371, "felt_temp": 182,
          "life_stage": "child", "pregnant": false, "illnesses": [], "injury": null,
          "text": "hunger 34%, thirst 12%, energy 80%"},
  "doing": {"from_tick": 1600000, "...": "the latest run of /v1/agents/{id}/decisions"},
  "places": {"water_places": 4, "food_places": 9, "water_dried": 0,
             "home": {"x": 10, "y": -3}, "camp": {"x": 10, "y": -3}, "camp_nights": 310,
             "text": "remembers 4 water and 9 food places; camp at (10, -3), 310 nights there"},
  "learned": {"foods": [{"species": 2, "name": "…", "relief": 49, "bites": 120}],
              "aversions": [], "bad_water": [], "kin": [{"agent": 3, "cues": ["nursed_me"]}],
              "partners": [], "attached_to": 3},
  "summary": ["A14, female, 2 years 5 months old; born 3 February, year 2.", "…"],
  "untracked": [{"field": "name", "text": "agents have no names: nobody in the world gives them one"},
                {"field": "birthplace", "text": "the logs keep no place for a birth"}, "…"]
}
```

- `origin` — `born` (in the world, has parents), `founder` (one of the
  first agents) or `added` (by the operator). `born_tick` is the tick of
  birth; for a founder or an added agent it is the tick it appeared minus
  its age then (negative if it was born before the world began; then
  `born_date` is `null`).
- `birthplace` — where it was placed, for founders and added agents; the
  logs keep no place for a birth, so for one born in the world it is
  `null`.
- `life_events` — the life story of `/v1/agents/{id}/story` (births,
  pairings, children, illnesses, injuries, deaths of kin, …) with English
  texts; `kind` as there.
- `now`, `places` and `learned` are `null` for the dead (the body and the
  memory are not kept). `learned.foods[].relief` is the hunger relief per
  bite, ‰ of the scale.
- `untracked` — what the world keeps no record of for this agent, each
  with a reason: `name` (agents have no names), `birthplace` (for one born
  in the world), `born_date` (born before the world began), `now`,
  `places`, `learned` (for the dead), `skills` (no skill system yet) and
  `relations` (no bonds but kin, partners and a child's attachment). Such
  fields are `null` or empty above, never guessed.
- `404` if the agent never lived.

### `GET /v1/lineages`

Lineages of the first agents: agents without parents (the world's first
agents and those added by the operator) and their descendants. For a small
world, everyone who has ever lived, so that the page can draw all lineages
at once.

```json
{
  "founders": [
    {"agent": 1, "sex": "female", "alive": false, "founder": true, "descendants": 23,
     "living_descendants": 8, "generations": 3,
     "text": "A1: 23 потомка, из них живы 8, до 3-го поколения"},
    {"agent": 2, "sex": "male", "alive": true, "founder": true, "descendants": 0,
     "living_descendants": 0, "generations": 0, "text": "A2: потомков нет"}
  ],
  "people": [{"id": 1, "sex": "female", "...": "как в /v1/agents/{id}/tree, без depth и relation"}],
  "complete": true,
  "total": 45,
  "max_people": 300
}
```

`founders` are ordered by number; `descendants` are descendants of all
generations, `living_descendants` how many of them are alive,
`generations` the oldest generation among the descendants. `people` is
everyone who has lived in the world, by number, if there are no more than
300 (`complete: true`); otherwise an empty array and `complete: false`.
`total` is how many agents in all have lived in the world.

### `GET /v1/track?from=<tick>&to=<tick>`

The display track for rewinding: agents' positions at every tick of the
last `track_ticks`. A tick is labelled the same way as a frame: positions
after `tick` ticks have been lived, so the last tick of the track equals
the `tick` of the last frame. The track is kept only in memory and starts
when the program starts. The range is clipped to what is kept; no more
than 1,440 ticks per request.

```json
{
  "from": 3316,
  "to": 4755,
  "agents": [1, 2, 3],
  "frames": [[[34, 56, 0], [12, 70, 1], [0, 0, 2]]]
}
```

`frames[i]` is tick `from + i`; it holds a triple for each agent from
`agents`: `x`, `y`, flags (bit 0 asleep, bit 1 already dead or not yet
born, bit 2 ill, bit 3 wounded, bit 4 being carried).

### `GET /v1/stats?from_day=<day>&to_day=<day>`

A summary by day for charts: one record for each calendar day the world
has lived. The program writes it to `stats.log` in the world folder,
replay restores it, and `genesis verify` checks it. A day enters the
summary when it ends (at 23:59); the world's first day is incomplete (from
06:00), and today is not yet in the summary.

`from_day` and `to_day` are calendar days (days since 1 January of year 1;
1 April of year 1 is 90), inclusive. Without them, the last 730 days
(`max_days`, two years; an answer for 730 days is about 380 KB). Only
`to_day`: the 730 days that end with it; only `from_day`: the 730 days
that begin with it; if there are more than 730 days between them, the
first 730 are returned, starting from `from_day`. The rest comes with the
next request with `from_day` = the answer's `to_day` + 1. `from_day`
greater than `to_day`, or not an integer, gives `400`.

```json
{
  "first_day": 90,
  "last_day": 129,
  "from_day": 90,
  "to_day": 92,
  "max_days": 730,
  "species": [
    {"index": 0, "id": "berry_bush", "name": "ягодный куст", "kind": "fruiting",
     "hunger_relief": 25000, "thirst_relief": 15000, "shade": 0},
    "… все виды, как plants в /v1/world …"
  ],
  "weather_kinds": [{"id": "clear", "name": "ясно"}, "… как в /v1/world …"],
  "day": [90, 91, 92],
  "date_text": ["1 апреля, 1-й год", "2 апреля, 1-й год", "3 апреля, 1-й год"],
  "year": [1, 1, 1],
  "month": [4, 4, 4],
  "day_of_month": [1, 2, 3],
  "alive": [10, 10, 10],
  "births": [0, 0, 0],
  "deaths": {
    "dehydration": [0, 0, 0],
    "exhaustion": [0, 0, 0],
    "heatstroke": [0, 0, 0],
    "hypothermia": [0, 0, 0],
    "illness": [0, 0, 0],
    "injury": [0, 0, 0],
    "old_age": [0, 0, 0],
    "starvation": [0, 0, 0],
    "childbirth": [0, 0, 0]
  },
  "critical": [0, 0, 0],
  "hunger": {"mean": [203652, 221785, 242428], "min": [175437, 193785, 210768], "max": [246550, 298536, 268984]},
  "thirst": {"mean": [403182, 412838, 367081], "min": [306237, 285426, 299114], "max": [553192, 537746, 569010]},
  "energy": {"mean": [1000000, 1000000, 1000000], "min": [1000000, 1000000, 1000000], "max": [1000000, 1000000, 1000000]},
  "health": {"mean": [1000000, 1000000, 1000000], "min": [1000000, 1000000, 1000000], "max": [1000000, 1000000, 1000000]},
  "core_temp": {"mean": [370, 370, 370], "min": [370, 370, 370], "max": [370, 370, 370]},
  "food": [[0, 0, 0], [0, 0, 0], [0, 0, 0], [3464, 3391, 3312], [3951, 3859, 3816], [0, 0, 0], [0, 0, 0]],
  "food_operator": [0, 0, 0],
  "eaten": [[0, 0, 0], [0, 0, 0], [0, 0, 0], [53, 73, 79], [193, 124, 96], [0, 0, 0], [0, 0, 0]],
  "eaten_operator": [0, 0, 0],
  "water_cells": [1314, 1314, 1314],
  "frozen_cells": [0, 0, 0],
  "area": [[-1, -1], [-1, -1], [-1, -1]],
  "food_peak": [412300, 412300, 412300],
  "basin_cells": [1410, 1410, 1410],
  "food_share": [17, 17, 17],
  "water_share": [931, 931, 931],
  "stored_chunks": [4, 4, 5],
  "discovered_chunks": [9, 9, 10],
  "records": [310, 655, 912],
  "snow_cover": [false, false, false],
  "temp_min": [142, 112, 113],
  "temp_mean": [172, 172, 173],
  "temp_max": [202, 232, 233],
  "rain_mm": [0, 0, 0],
  "weather": ["cloudy", "clear", "clear"],
  "diseases": [
    {"index": 0, "id": "cold", "name": "простуда", "kind": "infection", "contagious": true,
     "via": ["contact", "environment"], "food": [], "sick_days": [4, 8], "immunity_days": [60, 120]},
    "… все болезни, как diseases в /v1/world …"
  ],
  "sick": [[1, 3, 3], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
  "incubating": [[3, 1, 1], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
  "immune": [[1, 1, 1], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
  "infections": [[2, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
  "recoveries": [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
  "sick_agents": [1, 3, 3],
  "injured": [0, 0, 0],
  "injuries": [0, 0, 0],
  "age_days": {"mean": [9748, 9749, 9750], "min": [6050, 6051, 6052], "max": [12805, 12806, 12807]},
  "elders": [0, 0, 0],
  "births_female": [0, 0, 0],
  "births_male": [0, 0, 0],
  "twin_births": [0, 0, 0],
  "miscarriages": [0, 0, 0],
  "maternal_deaths": [0, 0, 0],
  "pregnant": [0, 0, 1],
  "nursing_mothers": [0, 0, 0],
  "stages": [{"id": "infant", "name": "младенец"}, {"id": "child", "name": "ребёнок"},
             {"id": "adolescent", "name": "подросток"}, {"id": "adult", "name": "взрослый"},
             {"id": "elder", "name": "пожилой"}],
  "stage_female": [[0, 0, 0], [0, 0, 0], [0, 0, 0], [5, 5, 5], [0, 0, 0]],
  "stage_male": [[0, 0, 0], [0, 0, 0], [0, 0, 0], [5, 5, 5], [0, 0, 0]],
  "pyramid_bands": ["0–4", "5–9", "10–14", "15–19", "20–24", "… по 5 лет …", "95–99", "100+"],
  "pyramid_female": [[0, 0, 0], [0, 0, 0], [0, 0, 0], [2, 2, 2], [1, 1, 1], "… 21 полоса …"],
  "pyramid_male": [[0, 0, 0], [0, 0, 0], [0, 0, 0], [1, 1, 1], [2, 2, 2], "… 21 полоса …"],
  "max_generation": [0, 0, 0],
  "death_bands": ["до 1", "1–4", "5–9", "10–14", "… по 5 лет …", "95–99", "100+"],
  "deaths_by_age": [[0, 0, 0], [0, 0, 0], "… 22 полосы …"],
  "death_ages": [[], [], []],
  "first_births": [0, 0, 0],
  "first_birth_age_days": [0, 0, 0],
  "birth_intervals": [0, 0, 0],
  "birth_interval_days": [0, 0, 0]
}
```

All arrays over days have one value per day, in the order of `day`.

- `first_day`, `last_day` are the first and last day of the world's whole
  summary (`null` until the first day has ended); `from_day`, `to_day` are
  the first and last day of this answer (`null` if the range has no days).
- `species` are the plant species, as `plants` in `/v1/world`: `food[i]`
  and `eaten[i]` are about the species with `index` = i. `weather_kinds`
  are the words for `weather`.
- `day` is the calendar day; `date_text` the date in words; `year`,
  `month`, `day_of_month` are the year, month (1–12) and day.
- `alive`: living agents at the end of the day; `births`: children born
  during the day (twins count as two); `deaths`: deaths during the day by
  cause (`starvation`, `dehydration`, `exhaustion`, `hypothermia`,
  `heatstroke`, `illness`, `old_age`, `injury`, `childbirth`; all causes,
  zeros too); `critical`: how many agents at the end of the day have at
  least one critical need (hunger, thirst, fatigue, cold or heat; the share
  is `critical` / `alive`).
- `hunger`, `thirst`, `energy`, `health`: mean, minimum and maximum over
  the living at the end of the day, scale 0–1,000,000, as in the frame;
  `core_temp` is core temperature, tenths of °C. If nobody is alive,
  zeros.
- The world has no edge, so food and water are counted not "on the whole
  map" but in the day's **census window**: a window of 2 × 2 squares
  (9.6 × 9.6 km) around the group; `area[day]` is its north-west square
  `[cx, cy]`. The window moves at the end of the day when the middle of the
  group (the median over x and over y) has left it. So that the numbers do
  not jump when it moves, charts and texts use shares: `food_share` is the
  food of the window's plants as a share of `food_peak` (how many units the
  window's plants hold at the height of the season in an ordinary year), in
  per mille; `water_share` is the cells with water as a share of
  `basin_cells` (the window's basin cells), in per mille.
- `stored_chunks`: in how many squares of the whole world a difference from
  untouched land is stored; `records`: how many plant records they hold;
  `discovered_chunks`: in how many squares something has been explored.
- `food[i]`: units of food of species i in the census window at the end of
  the day (what can be eaten now, not what will grow); `food_operator`:
  food put down by the operator (in the window). Units of different species
  differ: to add species, multiply the units by the species'
  `hunger_relief` and divide by 25,000 (the standard unit). `eaten[i]`:
  how many units of species i were eaten during the day, `eaten_operator`:
  of operator food.
- `water_cells`: cells with water (including under ice) in the census
  window, `frozen_cells`: under ice, `snow_cover`: whether snow lay on the
  land.
- `temp_min`, `temp_mean`, `temp_max`: air during the day at elevation 0,
  tenths of °C; `rain_mm`: rain during the day (snow as water equivalent),
  mm; `weather`: the weather of the day.
- `diseases` are the diseases, as `diseases` in `/v1/world`: `sick[i]` and
  the other disease arrays are about the disease with `index` = i, each
  with one value per day. `sick[i]`: how many of the living are ill with it
  at the end of the day (with signs), `incubating[i]`: infected, no signs
  yet, `immune[i]`: immune to it; `infections[i]`: new infections during
  the day (including those who later died), `recoveries[i]`: recoveries
  during the day.
- `sick_agents`: how many of the living are ill with anything at the end
  of the day (the share is `sick_agents` / `alive`); `injured`: with an
  open wound at the end of the day, `injuries`: new wounds during the day.
- `age_days`: the age of the living at the end of the day, in days: mean,
  minimum, maximum (zeros if nobody is alive); `elders`: the living aged 45
  and over.
- Life cycle (part 3). `births_female`, `births_male`: girls and boys born
  during the day; `twin_births`: twin births during the day;
  `miscarriages`: pregnancies that ended; `maternal_deaths`: mothers who
  died in childbirth (also counted in `deaths.childbirth`). `pregnant` and
  `nursing_mothers`: pregnant and breastfeeding women at the end of the
  day.
- `stages` are the stages of life in order (`infant` under 3, `child`
  3–11, `adolescent` 12–15, `adult` 16–44, `elder` from 45, from the data
  pack); `stage_female[i]`, `stage_male[i]`: the living at the end of the
  day in stage i, women and men.
- `pyramid_bands` are the labels of 21 age bands of 5 years (the last is
  100 years and older); `pyramid_female[i]`, `pyramid_male[i]`: the living
  at the end of the day in band i (the population pyramid).
- `max_generation`: the oldest generation among the living (founders are
  0, their children 1).
- `death_bands` are the labels of 22 bands of age at death («до 1»,
  "under 1", «1–4», then 5-year bands, the last 100 and older);
  `deaths_by_age[i]`: deaths during the day in band i (all causes).
  `death_ages`, by day: a list of `{"cause": "dehydration", "band": 0,
  "count": 1}`, deaths during the day by cause and band, only those that
  occurred.
- `first_births`, `first_birth_age_days`: mothers who gave birth for the
  first time during the day, and the sum of their ages at that moment, in
  days; `birth_intervals`, `birth_interval_days`: births to those who had
  given birth before, and the sum of days since their previous births. The
  mean age at first birth over a period is Σ `first_birth_age_days` /
  Σ `first_births`, the mean interval between births is
  Σ `birth_interval_days` / Σ `birth_intervals`.

### `GET /v1/chronicle?before=<id>&limit=<1..200>`

The world chronicle: notable events of its history in words, newest first,
by season. The server derives it from the event log and the daily summary
(`stats.log`) and rebuilds it on every program start, so it also contains
what happened before the start. The last 5,000 entries are kept.

`before` is an entry number: entries with `id` less than it are returned
(by default, the newest); `limit` is the largest number of entries (50 by
default). The next, older, page is requested with `before` = the answer's
`next_before`. `limit` not from 1 to 200, or a parameter that is not an
integer, gives `400`.

```json
{
  "seasons": [
    {
      "key": "1-autumn",
      "year": 1,
      "season": "autumn",
      "title": "Осень, 1-й год",
      "entries": [
        {"id": 8, "tick": 290519, "day": 300, "date_text": "28 октября, 1-й год",
         "kind": "epidemic_end",
         "text": "Эпидемия кончилась: простуда. Она длилась 14 дней, переболели 6 агентов, больше всего больных сразу — 5.",
         "agent": null, "event": 59874, "disease": 0},
        {"id": 7, "tick": 271210, "day": 286, "date_text": "14 октября, 1-й год",
         "kind": "epidemic_start",
         "text": "Началась эпидемия: простуда — больны 3 агента сразу.",
         "agent": null, "event": 58610, "disease": 0}
      ]
    },
    {
      "key": "1-summer",
      "year": 1,
      "season": "summer",
      "title": "Лето, 1-й год",
      "entries": [
        {"id": 4, "tick": 126359, "day": 177, "date_text": "27 июня, 1-й год",
         "kind": "heat_wave",
         "text": "Жара: с 23 по 26 июня, 1-й год, 4 дня подряд, до +34,3 °C.",
         "agent": null, "event": null, "disease": null},
        {"id": 3, "tick": 117440, "day": 171, "date_text": "21 июня, 1-й год",
         "kind": "first_case",
         "text": "Впервые в мире: отравление. Заболел агент A5 (съел: ядовитые ягоды).",
         "agent": 5, "event": 29605, "disease": 3}
      ]
    }
  ],
  "next_before": 3,
  "total": 9
}
```

- `seasons` are the page's entries by season, newest first; an empty
  season is not shown. `key` is the year and season (`1-autumn`); winter
  belongs to the year of its January: December of year 1 is «Зима, 1-й —
  2-й год» ("Winter, years 1–2") with `key` `2-winter`.
- `id` is the entry number, which grows over time; `tick`, `day` (calendar
  day), `date_text`: when. `agent` is whom the entry is about (if about one
  agent), `event` is the event from which "Why?" can be asked (for an
  epidemic, the `fell_ill` it began with; for its end, the last recovery or
  death), `disease` is the disease number (for a death, if the agent died
  of a disease).
- `next_before` is the `before` for the next page, or `null` if there are
  no older entries; `total` is how many entries are kept in all.

Entries (`kind`) and when they appear (the `text` examples are given in
English; the server writes them in Russian):

| `kind` | When | Example `text` |
| --- | --- | --- |
| `first_case` | the first case of a disease in the world (the first `fell_ill` with it) | "First in the world: cold. Agent A9 fell ill (not from another agent: picked it up by itself)." |
| `epidemic_start` | 3 or more living agents are ill (with signs) with a contagious disease at the same time | "An epidemic has begun: cold; 3 agents are ill at once." |
| `epidemic_end` | the number ill with this disease is 0 again | "The epidemic is over: cold. It lasted 14 days, 6 agents fell ill (1 of them died), the most ill at once was 5." |
| `death` | an agent's death (except death in childbirth) | "Agent A7 died of disease (fever) aged 72.", "Agent A3 died of thirst aged 30." |
| `maternal_death` | a mother died in childbirth (instead of `death`) | "Agent A3 died in childbirth aged 24; the child: A14." ("…; the children: A14 and A15." for twins) |
| `last_founder_died` | the last of the world's first agents died (following its `death`) | "None of the world's first agents remain: the last to die was A5, aged 61." |
| `first_birth` | the first birth in the world | "The first child in the world was born: A3 gave birth to a daughter, A14; the father is A7." |
| `first_twins` | the first twins | "The first twins were born: to A3, a son A14 and a daughter A15; the father is A7." |
| `first_grandchild` | the first child of the third generation was born (a grandchild of the first agents) | "The first granddaughter was born: A30, daughter of A14 and A9; the world has a third generation." |
| `world_born_parents` | the first child whose mother and father were both born in the world | "For the first time both of a child's parents were born in the world: A14 and A21 had a son, A40." |
| `population_record` | the living at the end of the day are more than ever before, and at least 20 % (and at least one) more than at the previous such entry (the first: more than at the start of the world) | "The world's population is 12 agents: more than ever before." |
| `population_halved` | the living at the end of the day are no more than half the record (the record is from 4); again only after a new record | "The population has halved: 7 agents are alive, and the most there ever were was 15 (24 July, year 3)." |
| `extinct` | at the end of the day not a single living agent is left | "Not a single living agent is left in the world." |
| `group_far` | the middle of the census window (2 × 2 squares around the group) is for the first time at least 10, 25, 50 or 100 km from the start in a straight line; one entry per day, about the farthest mark. The window stays in place while the middle of the group is in it, so the entry may lag by a few kilometres of travel | "The group has gone 25 km from the start." |
| `first_elder` | the first agent in the world to reach 45 (`became_elder`) | "For the first time an agent has reached old age: agent A9 turned 45." |
| `famine_start` | during the day at least 2 agents and at least 30 % of those alive that day were critically hungry (`need_critical` of hunger) | "Famine: during the day 3 agents of 10 were critically hungry." |
| `famine_end` | during the day fewer than 10 % were that hungry | "The famine is over. It lasted 18 days; 4 agents died of hunger." |
| `heat_wave` | a run of 3 or more consecutive days with "heat" weather has ended | "Heat: from 23 to 26 June, year 1, 4 days in a row, up to +34.3 °C." |
| `frost` | a run of 3 or more consecutive days when the air fell below 0 °C has ended | "Frosts: from 5 to 19 November, year 1, 15 days in a row below zero, down to −3.7 °C." |
| `drought_start` | cells with water around the group (`water_cells`) are fewer than 50 % of the basin cells there (`basin_cells`; both values are for the day's census window) | "Drought: less than half the water around the group is left: 45 %." |
| `drought_end` | water is again at least 60 % | "The drought is over: water is at 62 % again. It lasted 40 days; the least water was 31 %." |

Entries about days (famine, heat, frost, drought) appear when the day has
ended and are dated with that day (23:59); heat and frost with the day
they ended, and the text says from which day to which they lasted. The end
of a famine or drought is recorded on the first day without it; that day
is not counted in "lasted". An epidemic is counted only for contagious
diseases. The temperature in the entries is the air at elevation 0, as in
`/v1/stats`. Entries about births give `agent`, the child (for the first
twins, the mother), and `event`, its `born`; entries about population are
based on the day's totals, like famine. Verbs agree with the agent's sex:
«Заболела агент A9 (…)», «Агент A3 умерла …» (feminine forms).

### `GET /v1/species`

The living things of the world, for people (agents are told none of it):
`content` is the id of the world's content pack; `plants` lists the plants
of the catalog (`index`, `id`, `name`, `kind`, `cap` units on a fully
stocked cell, `ripe_days` the first and last day of the year a fruit is
fully ripe or `null`, `gather_permille`, `hunger_relief`, `thirst_relief`,
`shade`, and `note`: where its numbers come from, `null` in the base pack);
`animals` is `null`, or for a world on the lower Omo content the mammal
table of [`earth-lower-omo.md`](earth-lower-omo.md): `source`,
`density_note`, `cells` (PHYLACINE range cells with `west`, `east`,
`south`, `north` in degrees) and `species` (`binomial`, `name`, `order`,
`family`, `mass_g`, `diet`, diet shares, `terrestrial`, `freshwater`,
`aerial`, `iucn`, `cells_present_natural`, `cells_current` as indexes into
`cells`, `density_km2`, `density_rule`); `fauna` is `null`, or for a world
on an Earth pack built with animal cells the animals expected on its ground
(`earth-lower-omo.md`, «Animals of the world»): `capacity_kg_km2`,
`capacity_law`, the cell grid (`first` patch, `n` cells per side,
`cell_patches`, `cell_km2`), `window_km2` (the start window), and `species`
(`index`, `id`, `name`, `binomial`, `family`, `mass_kg`, `guild`, `water`,
`activity`, `group` [typical, largest], `rule` — `large_herbivore`,
`large_carnivore`, `water`, `small_herbivore` or `unknown` —, expected
animals in the `region` and the start `window` and `window_km2`, `null` for
`unknown`; `gone_today`, `surveys` [{`km2`, `source`}], `repro`, `sources`).

### `GET /v1/fauna/at?x=&y=`

The animals expected in the 1.2 km cell of patch (`x`, `y`): `cell`,
`land_share`, `plant_cover`, `water_km`, `elevation_m`,
`herbivores_kg_km2`, and `species` [{`index`, `name`, `km2` (null without a
density law), `fit`}] most numerous first. 404 when the world has no animal
cells or the patch is outside them; ground nobody has seen needs the right
to reveal it.

### `GET /v1/fauna/map?species=<id>`

One species over every cell: `first`, `n`, `cell_patches`, `kind`
(`density` per km², or `fit` 0–1 for a species without a density law),
`max`, and `values` row-major from the north-west, −1 for cells of ground
the caller may not see.

### `POST /v1/control`

The body is one of:

```json
{"action": "pause"}
{"action": "resume"}
{"action": "speed", "speed": 365}
{"action": "speed", "speed": "max"}
{"action": "step"}
{"action": "step", "ticks": 60}
```

`speed` is a number from 0.1 to 1,000,000 or `"max"`. Answer:
`{"paused": false, "speed": {"requested": 365.0, "max": false}}`.

`step` is a step while paused: the world lives exactly `ticks` ticks (an
integer from 1 to 1,440, default 1) as fast as it can and stays paused.
Confirmed commands are applied on the first of these ticks, events and
frames arrive as usual, the last frame after the last tick. The answer
arrives at once, and the ticks run after it; the frames show when the step
has finished. When not paused: `409` «шаг возможен только на паузе» ("a
step is possible only while paused"). Several steps in a row add up;
`pause` and `resume` cancel the ticks of a step not yet lived.

### `POST /v1/proposals`

A proposal of a world command. It changes nothing until it is confirmed.

```json
{"command": {"type": "add_food", "x": 10, "y": 20, "radius": 3, "units": 20}}
{"command": {"type": "set_regrowth", "percent": 50}}
{"command": {"type": "clear_food", "x": 10, "y": 20, "radius": 3}}
{"command": {"type": "spawn_agent", "x": 10, "y": 20}}
{"command": {"type": "spawn_agent", "x": 10, "y": 20, "sex": "female", "age_years": 27}}
{"command": {"type": "tend_agent", "agent": 5, "need": "thirst"}}
{"command": {"type": "tend_agent", "agent": 5, "need": "cold"}}
{"command": {"type": "infect_agent", "agent": 5, "disease": "fever"}}
{"command": {"type": "heal_agent", "agent": 5}}
```

| Command | What it does | Limits |
| --- | --- | --- |
| `add_food` | puts `units` of food on every land cell no more than `radius` cells from the chosen one along each axis (a square with side `2·radius + 1`) (no more than 250 per cell) | the cell is no more than 16,777,216 from zero in `x` and in `y`, `radius` 0–16 (up to 1.2 km), `units` 1–250, the square has land |
| `set_regrowth` | the rate at which eaten plants (grass, greens, roots) grow back, in percent of normal; acts from this tick, what has already grown does not change. The crop of berries, fruit and nuts is set by the season and does not depend on it | `percent` 0–1000 (100 is normal growth, 0 is drought: what is eaten does not grow back) |
| `clear_food` | removes all food from land on the same kind of square: cereals, greens and roots then grow back from zero, the crop of berries, fruit and nuts is lost until the next season | the cell is within the world, `radius` 0–16, the square has land |
| `spawn_agent` | a new agent on the cell: fed and rested (hunger and thirst 200,000, energy 900,000, full health), generation 0, without parents. Optional `sex` (`female` or `male`; without it, random, as for those born) and `age_years` (without it, an adult of random age, like the founders of "Group"; with it, that many whole years plus a random part of a year, and 0 is a newborn). An agent older than half a year appears already weaned, without a `weaned` event | a land cell; fewer than 1,000 living agents; `age_years` 0–100 |
| `tend_agent` | immediately relieves one need of a living agent: `hunger` sets hunger to 0, `thirst` thirst to 0, `energy` restores full energy (a sleeping agent keeps sleeping), `cold` warms the body to +37 °C and dries it, `heat` cools the body to +37 °C (in cold or heat it will later cool or warm again) | the agent is alive |
| `infect_agent` | "Infect agent": a living agent is infected with the disease `disease` (`id` from `diseases` in `/v1/world`): a latent period begins, as with an ordinary infection (1–3 hours for poisoning), then the disease runs its course; others catch it from the agent as usual | the agent is alive; such a disease exists; the agent is not yet infected with or ill with it and has no immunity to it; for `wound_infection`, the agent has a wound. Switched off in the `public` profile |
| `heal_agent` | "Cure agent": all infections and diseases of a living agent end in recovery (with immunity, as after the disease), the wound heals. The command does not change health (`health`) | the agent is alive and ill, infected or wounded |

The limits are the same as those checked by the world core, and so are the
error texts: «на этом месте вода» ("there is water at this place"),
«агентов уже слишком много (не больше 1000)» ("there are already too many
agents (no more than 1000)"), «такого живого агента нет» ("there is no
such living agent"), «такой болезни нет» ("there is no such disease"),
«агент уже заражён этой болезнью или болен ею» ("the agent is already
infected with or ill with this disease"), «у агента иммунитет к этой
болезни» ("the agent is immune to this disease"), «у агента нет раны,
воспалиться нечему» ("the agent has no wound, nothing can become
inflamed"), «агент здоров: лечить нечего» ("the agent is healthy: nothing
to cure"). Land and water are as on that day of the world (water depth in
`/v1/map/live`): a cell of a dried-up pond is land, food can be put on it
and an agent placed there; a cell with water (including under ice) cannot.
The place can be anywhere within the world, explored by someone or not:
the command does not explore land and does not wake a sleeping square.
Beyond the coordinate limit: «место слишком далеко от старта» ("the place
is too far from the start"); `radius` outside 0–16: «радиус должен быть от
0 до 16 участков (до 1,2 км)» ("the radius must be from 0 to 16 cells (up
to 1.2 km)"). Bad values give `422`, as does JSON not following the
contract (for example, `need` not in the list). The world checks the
command again when it applies it: the agent may have died before
confirmation, and a pond may have filled by the next day; then a
`command_rejected` arrives.

Answer `201`:

```json
{
  "id": 7,
  "command": {"type": "add_food", "x": 10, "y": 20, "radius": 3, "units": 20},
  "summary": "Добавить по 20 ед. еды на 37 участков суши вокруг места: 150 м к западу, 2,0 км к югу от старта",
  "status": "pending",
  "command_id": null,
  "result": null
}
```

With `radius: 0`: `"Добавить 20 ед. еды на участок: 150 м к западу, 2,0 км
к югу от старта"` ("Add 20 units of food to the cell: 150 m west, 2.0 km
south of the start"). Places in `summary` are named from the start
(`map.start`), in metres and kilometres; at the start itself, «у старта»
("at the start"). Other `summary` texts (in English rendering):

| Command | `summary` |
| --- | --- |
| `set_regrowth` | "Plant growth: 50 % of normal, now 100 %" (at 0, with the addition "(drought: eaten plants do not grow back)") |
| `clear_food` | "Remove food from 37 land cells around the place: 150 m west, 2.0 km south of the start", with `radius: 0` "Remove food from the cell: 150 m west, 2.0 km south of the start" |
| `spawn_agent` | "New agent: 150 m west, 2.0 km south of the start"; with sex or age, "New agent: at the start: woman, 27 years", "…: boy, 4 years", "…: newborn girl", "…: man" (without age), "…: age 30 years" (without sex) |
| `tend_agent` | "Feed agent A5", "Give water to agent A5", "Let agent A5 rest", "Warm agent A5", "Cool agent A5" |
| `infect_agent` | "Infect agent A5: fever" |
| `heal_agent` | "Cure agent A5: cold, wound": what the agent is ill with, infected with or wounded by now |

For `spawn_agent` the world first gives the `spawned` event of the new
agent (without a cause), then `command_applied`. For `tend_agent`, if the
need was critical, a `need_relieved` event (without a cause), then
`command_applied`. For `infect_agent`, an `infected` event (how it was
infected: "by an operator command"; for wound inflammation its cause is
`injured`), then `command_applied`. For `heal_agent`, `recovered` for each
disease (its cause is its `fell_ill`; one that had not yet begun has none)
and `wound_healed` for the wound, then `command_applied`.

`status`: `pending` (awaiting confirmation), `queued` (confirmed, will be
applied on the next tick and written to the log), `rejected` (cancelled).
While paused, the next tick is the first after the pause or the first tick
of a step (`{"action": "step"}`). If the program is stopped earlier
(Ctrl+C, the end of `--for`), it lives one more tick so that the command
gets into the log and is applied. A tick with a command is flushed to disk
immediately with any `--fsync`.

`result` is what the world did with a confirmed command, once that is
known, otherwise `null`:
`{"applied": true, "text": "команда №1 выполнена, участков: 37", "event": 1250}`
("command no. 1 applied, cells: 37"). `applied: false` means the world
rejected the command (for example, there is water at the place), and
`text` says why; `event` is the number of the `command_applied` or
`command_rejected` event.

### `GET /v1/proposals`

`{"proposals": [...]}`: the last 50, newest at the end.

### `POST /v1/proposals/{id}/confirm`, `POST /v1/proposals/{id}/reject`

Confirm or cancel a proposal with status `pending`. The answer is the
proposal with its new status; a confirmed one has `command_id`, the number
of the command in the log, by which a `command_applied` or
`command_rejected` event will arrive in the stream. A repeated
confirmation gives `409`.
