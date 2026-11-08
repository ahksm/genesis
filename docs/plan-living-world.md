# «Живой мир» (Living World) — engineering spec

Owner feedback (2026-11-08, translated): "Agents achieve nothing. They only eat, sleep and get tired. There are no diseases, nothing at all happens. Food and water are too plentiful and never run out. The interface is far too simple."

Measured on the current build (probe, 10 agents, 1 sim year, seeds 1/7/42): food on the map stays at 99.9 % of capacity all year (an agent eats 13.3 units/day; the map regrows up to ~130 000 units/day, room for ~10 000 agents; with 100 agents still 99.5 %). Water is unlimited and static. Critical needs < 0.01 % of agent time, health never drops, nobody dies. Agent time: sleep 34 %, idle 37 %, wandering 27 %; each agent visits ~97 % of all land in a year; another agent is in sight only 6 % of awake time and agents never interact.

Goal of the milestone: a world that demands things and changes over time (seasons, weather, scarcity, dangers, disease, birth, ageing, death), agents that can achieve things (find, carry, share, build, make fire, hunt, raise children, discover), and an interface that shows this richly. Six parts, each its own PR, stacked in order. This file is the shared architecture for all six; part 1 is specified in full, parts 2–6 in outline (they get a detailed spec before they start).

## 0. Non-negotiable project rules (all parts)

- Core stays a pure deterministic state machine: integers only, no floats in state or rules, BTreeMap/ordered iteration only, keyed ChaCha8 streams from `rng::stream` (add new `Subsystem` values, never renumber), no I/O/clocks/threads in genesis-core (`tests/purity.rs`). Everything that changes the world enters as logged `TickInputs` (decisions + commands). Replay/verify must reproduce identical state hashes.
- Mode C: no pretrained language model anywhere in agent minds. Agents know only what they perceive, what the preset's explicit innate package gives them, and what they learn. Instincts (innate drives and reflexes) are allowed and must be listed explicitly as the preset's innate package.
- Agents are faceless tokens (no faces, no human figures). The operator panel is «Консоль оператора». No religious imagery. «Почему?» never mentions AI.
- All user-facing text is Russian: plain, correct grammar and numeral agreement (use `text::plural`). Code comments short, English, matching existing style.
- Stored formats: enum variants are appended at the end. This milestone changes world rules on purpose: bump `RULES_VERSION` to 2 in part 1 (once for the whole milestone is not possible because each part is merged separately: bump it in every part that changes rules: part 1 → 2, part 2 → 3, …). Bump `FORMAT_VERSION` when the stored layout changes. Opening a world made with older rules gives a clear Russian error («мир создан старой версией правил (vN); создайте новый мир командой genesis new»). Update the golden hash test with the new expected value in the same commit as the version bump, and explain it in the test comment.
- Performance budget on this 4-core machine: preset «Группа» (10 agents) plus up to 100 animals must keep ≥ 10 000 ticks/s with the brain (a sim year ≤ ~55 s); `genesis bench` must report it. Owner default speed is 365× (6 ticks/s), so this is headroom for «Макс».
- Do not write to /mnt/project-files. Do not commit or push (the lead does). Stop background processes you start.

## 1. Architecture that all six parts share

### 1.1 Rule systems
Refactor `World::step` into an ordered list of rule systems. Each system is a Rust type implementing

```rust
pub trait RuleSystem {
    /// Stable id, e.g. "genesis.climate". Part of the manifest.
    fn id(&self) -> &'static str;
    /// Bumped whenever the system's outcome for some tick changes.
    fn version(&self) -> u32;
    fn run(&self, w: &mut WorldMut<'_>, ev: &mut Events<'_>);
}
```

(`WorldMut` = whatever borrow struct gives the system access to config, catalog, terrain, derived climate tables and the mutable state; keep it simple and zero-cost; dynamic dispatch over ~12 systems per tick is fine.) The system list and its order are fixed by the rules version and written into the manifest (`systems: [{id, version}]`, new manifest field; keep `genesis.manifest.v1` format name and add the field, or bump to v2 if the manifest code makes that cleaner). The mods milestone (later) will let data packs and WASM plugins hook into this pipeline, so keep the boundaries clean: a system touches only its own state section plus documented shared components.

Planned order (systems that do not exist yet are simply absent):
1. `genesis.commands` (operator commands)
2. `genesis.climate` (per-tick weather/temperature/light values into a `Now` struct)
3. `genesis.actions` (agent decisions)
4. `genesis.fauna` (part 4)
5. `genesis.encounters` (attacks, hunts; part 4)
6. `genesis.thermo` (body heat)
7. `genesis.metabolism` (hunger/thirst/energy/health, deaths from needs)
8. `genesis.health` (diseases, injuries; part 2)
9. `genesis.lifecycle` (ageing, pregnancy, birth; parts 2–3)
10. `genesis.decay` (spoiling items, fires burning out; parts 1/5)
11. `genesis.flora` (compaction of plant records)

### 1.2 Catalog = built-in data pack
Content is data, not code, so the mods milestone can add data packs. Add `catalog` to the world: plant species, (later) diseases, animal species, item kinds, recipes, climate presets, scenario presets. The built-in pack lives in `packs/base/` as JSON files (`pack.json` with id `genesis.base`, version, and one file per table), embedded with `include_str!` by a small non-core crate or by genesis-runtime, parsed and validated (Russian error texts) into integer-only Rust structs, and stored in the world: the catalog is part of `WorldConfig` (or sits next to it in the run header) so replay uses exactly the catalog the world was created with, and its BLAKE3 digest goes into the config digest/state hash and into the manifest (`data_packs: [{id, version, hash}]`). genesis-core itself only receives the parsed structs (no JSON parsing inside the core is required; if it is simpler to derive `Deserialize` on core types, that is fine, but numbers must be integers). Ids inside the catalog are short stable strings (`"berry_bush"`); the core uses dense `u16` indices assigned in catalog order.

### 1.3 Calendar, time of day
1 tick = 1 sim minute (unchanged). Add a calendar: 365-day year with months (Jan 31 … Dec 31), seasons by month (Mar–May весна, Jun–Aug лето, Sep–Nov осень, Dec–Feb зима). `WorldConfig.start` (day of year + hour; default 1 April, 06:00) gives the calendar offset: `calendar_tick = tick + offset`. `SimTime` gains month and day of month; the CLI, server and page show «12 апреля, 1-й год, 06:00» style dates (keep «такт N» where a tick number is useful). Sunrise/sunset by day of year (table for ~42° N: about 9 h 20 min of daylight at the winter solstice, 15 h at the summer solstice), 30-minute twilight ramps, moon phase on a 29.5-day cycle for night light. `light` 0..1000 per tick. Night shortens sight: light < 100 → radius 1, < 300 → 2, otherwise full (fire, part 5, lights radius 3 around it).

### 1.4 Climate and weather (part 1)
Climate presets in the catalog. Default «тёплый, сухое лето» (Mediterranean-like): monthly mean temperatures (deci-°C) Jan 70, Feb 80, Mar 110, Apr 140, May 180, Jun 230, Jul 260, Aug 260, Sep 220, Oct 170, Nov 120, Dec 80; diurnal swing ±60; rain chance per day by month (‰) Jan 350, Feb 320, Mar 280, Apr 230, May 150, Jun 60, Jul 20, Aug 30, Sep 100, Oct 220, Nov 320, Dec 360. Also «умеренный» (snowy winters: Jan −50 … Jul 210, rain spread through the year, snow when below 0) and «суровый» for experiments. Weather of a day is a pure function of (seed, salt, day, preset): smooth temperature anomaly from 1-D value noise over days (±50, correlation ~5 days), rain draw per day with a slow "wet spell" noise term, kinds: ясно, облачно, дождь, гроза, снег, туман, жара (heat wave from anomaly). Temperature at a tick: monthly means interpolated between mid-months + anomaly + diurnal curve (24-entry integer table, minimum ~05:00, maximum ~15:00, amplitude halved under cloud/rain) − elevation lapse (6.5 °C per km). Because weather is a pure function of the day, nothing about it needs storing; per-day values are cached in a derived table (rebuilt on load, not hashed).

### 1.5 Water that changes (part 1)
Terrain keeps the basin map from generation (water_percent is now the share at the wettest level; default 8). Each basin cell has a depth in decimetres. A global water-table drop `w(day)` (dm, 0..~25) is a pure function of the climate: rolling 60-day balance of rain minus evaporation (temperature-driven). A cell is water on that day iff it is a basin cell with depth > `w(day)`. Shallow ponds dry in summer, lakes shrink, everything refills in the wet season. Cells with water depth ≤ 3 dm are wadeable (passable, extra energy, chills the body); deeper water is impassable. In frost (daily mean < −2 °C for 3 days, «умеренный»/«суровый» only) water with depth < 10 dm freezes: not drinkable, impassable; snow cover appears on land when it snowed and stays while below 0; drinking on a snowy cell melts snow (slow thirst relief, chills). Stagnant water: depth ≤ 10 dm and air > 15 °C (used by diseases in part 2; part 1 just exposes the flag in observations and the layer). Observations give per cell: `water_depth_dm` (0 = dry), `frozen`, `snow`.

### 1.6 Plants: species, patches, seasons, scarcity (part 1)
Replace "every land cell regrows to its cap" with plant species placed in patches at generation (pure function of config + catalog). One species (or none) per cell, with a richness 1..255. Species in the base pack (tune numbers by measurement, see 1.10):
- `grass` «трава со злаками»: widespread, little food (seeds) only late summer–autumn, most of the map.
- `berry_bush` «ягодный куст»: patches near water and forest edges; crop ripens late June → peaks August → rots by mid-October.
- `fruit_tree` «дикая яблоня/груша»: rare, crop September–November, fallen fruit lasts into December.
- `nut_tree` «орешник»: patches on slopes, crop ripens September–October, nuts lie on the ground and keep until March (slow decay) — the main winter reserve.
- `roots` «съедобные корни»: scattered, available all year, slow regrowth, digging by hand gives only a fraction (a digging stick in part 5 multiplies it).
- `greens` «съедобная зелень»: spring (March–May) flush, little food per unit, dies back in summer heat.
- (part 2 adds look-alike toxic species: «ядовитые ягоды», «грибы» some of which poison.)
- `tree` «деревья» (no food; shade lowers felt temperature in summer by 3 °C; source of sticks in part 5; impassable? no, passable).
Two kinds of growth, both evaluated lazily (no per-tick work per cell):
- Fruiting (berries, fruit, nuts): crop per cell per season-year = cap × richness × year factor (from the season's rain) ; ripe fraction r(day) 0..1000 from the species curve (ramp up, hold, decay); available = max(0, crop × r(day) / 1000 − taken_this_season); `taken` resets when the season-year changes.
- Vegetative (grass seeds, greens, roots): stock regrows with a per-species daily growth table derived from temperature/rain (zero below the species' minimum temperature); seasonal cap curve (greens die back in summer).
State keeps only depleted cells (like today's `food` map). `food_at` becomes "edible units here" and observations report species + units. Each species has food properties: hunger relief per unit, thirst relief per unit (fruit/berries quench a little), units eaten per tick of `Eat`, digging factor, (part 2) toxicity.
Scarcity target with the default climate on 128×128: total edible production over a year ≈ 1.5–2.5 × what 10 adults eat (≈ 49 000 units/year), concentrated in late summer/autumn; spring has greens and roots; deep winter has fallen nuts, roots and late fruit only; a group that stays in one place exhausts it and must move. Population limits must come from food, water, season and (later) disease, not from hard caps.

### 1.7 Body heat (part 1)
Body gains `core_temp` (deci-°C, normal 370). Felt temperature = air + modifiers: wet (rain −30, wading −50), wind in storms −30, shade of trees in hot sun −30, each adjacent awake-or-sleeping agent +15 (huddling, up to +45), shelter/fire/clothing in part 5, moving +20 heat production. Comfort band 15–28 °C felt for an adult (tune). Below the band: extra hunger (shivering, proportional to cold) and core temperature drifts down when cold exceeds what extra metabolism covers; above the band: extra thirst (sweat) and core rises when thirsty. Core < 350 → health loss (hypothermia), < 280 → death; core > 395 → health loss (heat stroke) , > 420 → death. New `DeathCause::Hypothermia`, `DeathCause::Heatstroke` (append). New `Need::Cold`, `Need::Heat` (append; `Body::critical` grows accordingly) with NeedCritical/NeedRelieved like the others. With the default climate an agent that seeks warmth (huddles at night, moves, avoids water in cold rain) and shade/water in heat should survive; careless ones get sick (part 2) or die.

### 1.8 Observations and actions (part 1 changes)
`Observation` gains: `light`, `felt_temp` (what the skin feels), `core_temp`, `wet`, and per cell `species` (u16, `u16::MAX` none), `food`, `water_depth_dm`, `frozen`, `snow`, `shade`. `AgentObs` unchanged in part 1. Actions: keep `Eat` (eats from the plant on the agent's cell; for roots it is digging by hand) and `Drink` (adjacent water or snow on own cell). No new actions in part 1 except `Rest` (lie down awake: less energy use, no sleep inertia) — append.

### 1.9 Brain (part 1)
Keep the trait. Upgrade v0 (version bump; checkpoint format may change; restore of an older checkpoint returns WrongBrain and the runtime falls back to replay as today) so agents cope with the new world:
- drives: thirst, hunger, fatigue, cold, heat; a circadian sleep pressure (prefer sleeping at night, being awake by day);
- memory: water places can dry up (forget/update when seen dry), food memory per species with amounts and when seen; a learned per-species value (hunger relief actually observed after eating it, integer running average) so agents come to prefer rich foods; a "home range" anchor (where it slept last) to limit aimless wandering;
- warmth seeking: when cold, move towards remembered or visible agents to huddle (especially for sleep), leave water, keep moving; when hot, seek shade/water and rest at midday;
- seasonality is not told to agents: they react to what they see and feel.
Write the innate package of each preset into `docs/living-world.md` (drives, reflexes, what is NOT innate).

### 1.10 Balance by measurement (part 1 and every later part)
Add `genesis bench --audit` (or a dev binary under `crates/genesis-cli/examples/audit.rs`) that runs presets for N years on several seeds without disk logs and prints the audit numbers: per month alive, births/deaths by cause, food available vs eaten, water cells, mean needs, share of agent time with any critical need, time split by action, distance travelled, mean neighbours in sight, temperatures. Tune catalog numbers until the part's acceptance targets hold, and record the final audit output in the PR description (lead copies it) and in `docs/living-world.md`.

### 1.11 Stats for the interface (part 1)
Runtime writes a derived daily stats record (rebuildable by replay, checked like other derived logs): day, alive, deaths by cause, births (0 until part 3), mean/min of hunger, thirst, energy, health, core temp, total edible food on the map by species, water cells, frozen cells, temperature min/mean/max, rain, weather kind. Server: `GET /v1/stats?from_day=&to_day=` (arrays, newest data included); frames carry the current `weather`, `temperature`, `light`, `season`, calendar date.

### 1.12 Interface (part 1)
Make the page feel alive, not a debug view. Read the `dataviz` skill (Skill tool) before writing chart code.
- Top bar: calendar date «12 апреля, 1-й год», time, season name, weather word + small icon, air temperature «+14 °C». Keep speed controls.
- Map: seasonal palette for vegetation (spring fresh green, summer dry yellow-green, autumn ochre, winter grey-brown or white snow cover), day/night lighting (darken by `light`, cool blue tint at night), rain/snow/fog as a light particle overlay (cheap; respects «уменьшить движение» prefers-reduced-motion), water drawn from the current day's mask (ponds visibly shrink and refill), plants by species as small glyphs or tinted cells when zoomed in (berry bushes, fruit/nut trees, roots, trees), food amount by species in the «Еда» layer, new «Температура» layer.
- Agent card: core temperature and how it feels («мёрзнет», «жарко»), what it is doing now and why, food preferences learned (top species), home place.
- New tab «Статистика» with charts from `/v1/stats`: alive and deaths, food available by species (stacked area) vs eaten, temperature band with rain marks, share of agents with a critical need. Charts follow the dataviz skill (palette, light/dark, axis, hover).
- Legend updated. Russian everywhere. Check at 1920×1080 and 1366×768 with Playwright screenshots.

## 2. Parts 2–6 (outline; detailed spec before each starts)

**Part 2 — Тело и здоровье.** Disease definitions in the catalog (transmission: contact per minute adjacent, contaminated/stagnant water, spoiled or toxic food, wounds; incubation; symptoms as multipliers on needs/energy/health loss; duration; immunity; seasonal factor): «простуда», «лихорадка», «кишечная инфекция», «отравление» (toxic look-alike berries and mushrooms), «воспаление раны». Agents carry infection states (S/E/I/R with timers). Injuries (falls on steep slopes in the dark, later attacks) with healing and reduced mobility. Ageing: age, life stages, senescence (Gompertz-like hazard after ~45 years, max health and immunity decline), death of old age. Founders get ages. Sickness behaviour and learned food/place aversion (Garcia effect) in the brain. Operator: «Заразить агента», «Вылечить агента». UI: health section in the card (illnesses, injuries, immunity), «Болезни» layer, epidemic entries, deaths by cause chart. Chronicle starts.

**Part 3 — Жизненный цикл.** Sex, mating by mutual choice (both choose `Mate` toward each other within a short window), fertility by age/nutrition, pregnancy 270 days, birth (risk to mother), twins rare, infants who cannot feed themselves (nursing by the mother, food given by others), children's smaller needs and slower movement, life stages, diploid genome of ~10 integer genes (metabolism, size, sight, immunity, cold tolerance, fertility, longevity, curiosity, sociability, fearfulness) with recombination and mutation, kinship (mother, father, generation). Presets: «Группа» (10 adults 5+5, ages 16–35), «Пара основателей» (2 adults; innate package listed). Parental care drive is innate. UI: family tree, life story timeline, population pyramid, births chart.

**Part 4 — Животные.** Animal species in the catalog: «заяц» (small prey), «олень» (large prey, herds), «кабан» (dangerous prey), «волк» (predator, packs, night). Simple deterministic animal behaviour inside the core (graze in habitat, flee agents/predators, predators stalk weak/isolated/sleeping prey, avoid groups ≥ 3 and fire), seasonal births, starvation in winter, migration from map edges so species do not vanish forever. Agents can `Attack(target)`; success depends on prey, numbers attacking the same target in the same tick (cooperative hunting), tools (part 5). Carcass with meat (spoils in 2–3 days raw), hide and bones. Predator attacks injure (part 2). Operator: «Добавить животное», «Убрать животное». UI: animals on the map (simple shapes, no faces needed for animals but keep them schematic), hunts and attacks in the chronicle, animal population chart.

**Part 5 — Вещи, укрытие, огонь, открытия.** Items and inventory (food items with freshness, sticks, stones, fibre, hides, bones), actions Pick/Drop/EatItem/Give/Craft/Build/AddFuel/Vocalize. Recipes as data (sharp stone, digging stick, spear, hide clothing, basket, shelter, fire by friction in dry weather; lightning starts wildfires that can be taken). Structures (shelter: warmth, rain protection, sleeping place) and fire (warmth, light radius, cooking: meat keeps longer and is safer, deters predators). Skill by practice. Core events for "first time": world-first and agent-first discovery of each recipe, structure, food species. Brain v1: instincts + learned action values over compact context (tabular, integer), curiosity-driven exploration of affordances, imitation of actions seen nearby (social learning), reciprocity in sharing, alarm-call association with sounds. Operator: «Погода» (rain/drought for N days), «Молния» (start a fire). UI: inventory, structures and fires on the map (with light at night), discoveries in the chronicle, «Открытия» list with who and when, skill bars.

**Part 6 — Интерфейс.** Full design pass: «Летопись» (chronicle grouped by season/year in readable Russian), statistics dashboard complete, layer controls and legend, minimap, follow-agent camera, smooth zoom with detail levels, notifications for key events, family tree navigation, agent life story page, performance with hundreds of entities, accessibility, design review via screenshots at both sizes.

## 3. Acceptance targets

Part 1 (default climate, preset of 10 adults, brain upgraded, seeds 1/7/42, 5 sim years each; no births yet so the population can only fall):
- Food available on the map follows the seasons: the yearly minimum is ≤ 30 % of the yearly maximum; agents eat ≥ 4 different species over a year; in at least one season the group's local food runs out and agents travel to new areas (mean daily distance rises).
- Water: the number of water cells in late summer is ≤ 75 % of late winter; at least one remembered water place dries up per year per agent on average.
- Agents are under real pressure but competent: share of agent time with any critical need between 1 % and 15 %; at least one death over 5 years summed across the three seeds, but at least 5 of 10 agents alive after year 1 in every seed.
- Heat/cold: felt temperature leaves the comfort band on ≥ 20 % of nights or afternoons; huddling observed (mean neighbours within 1 cell while asleep at night > 0.5).
- Performance ≥ 10 000 ticks/s for 10 agents (bench), verify still exact, all existing tests pass (golden updated deliberately).
- Page shows date/season/weather/temperature, day/night, seasonal colours, shrinking ponds, plants by species, the «Статистика» tab with the charts listed above; no console errors; screenshots at 1920×1080 and 1366×768 look finished.
