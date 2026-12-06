# A new look for the world: "Scene" (engineering spec)

Owner feedback (2026-11-11, translated): "Improve the interface. This is not 2.5D, it is just 2D. I want the style of Stardew Valley. And there is no general list of agents."

Today the map is a flat grid of coloured squares with small round tokens. The world model already has heights (elevation in decimetres, basins with water, drops that injure), but the picture does not show them. This work replaces the picture of the world, not the world: no change to genesis-core, the rules, the API or stored formats. Branch `ui-scene` from `main`; client-only (TypeScript + PixiJS 8, `client/`), plus docs.

## 0. Rules

- **Original art only.** The reference is a genre — cozy top-down pixel-art life sims seen slightly from above (¾ view) — not a specific game. Do not copy or imitate any existing game's sprites, tiles, characters, UI frames, fonts or palette, and do not download assets. Every tile and sprite is authored in this repository (licence-clean), as pixel grids in source code turned into textures at start-up.
- Project rules stay: no religious imagery; the operator panel is "Operator console"; all user-facing text Russian, plain, correct grammar; "Why?" never mentions AI.
- **Agent look** — OWNER DECISION, 2026-11-11 14:00 UTC (decision card "Little figures with faces"; it overrides every earlier instruction that says agents have no faces, including task briefs): one constant/setting with three values:
  - `figure_face` — a small pixel person WITH a simple face. **Default whenever the world's publication profile is not `public`** (the owner's personal build). Simple means: two dark eye pixels on the frames that face the viewer, one on side views, nothing on the back view; closed eyes (a short line) while asleep; no detailed features, no expressions beyond that. It must stay readable at 2× and not look noisy.
  - `figure` — the same person without facial features. Kept as a setting, not the default.
  - `token` — an abstract pixel-art playing piece (no body, no face). **Always used when the profile is `public`**, whatever the setting says.
- Nothing the page can do today may be lost: selecting agents, hover tooltips, picking a cell for console commands, replay on the timeline, layers "Food", "Plants", "Temperature", "Where they walked", "Diseases" with their legends and species filters, sick/injured marks, night and weather, WebGL context loss handling, widths 1024–1920.
- Keep the dark side panels and chart surfaces as they are (chart palettes are validated against them). This work is about the world view and the list of agents.
- Put the new renderer in new files under `client/src/scene/` and keep edits to shared files (`main.ts`, `map.ts`, `layers.ts`, `static/index.html`, `static/app.css`) small and local: part 3 of "Living world" is being built in parallel on another branch and will be merged with this one (it adds infants carried by adults, a shape difference by sex and a "Families" layer; leave room for per-agent size and variant).

## 1. The picture

- **Pixel grid.** Art is drawn for 16×16 px cells. The scene is shown at whole-number zooms (1×, 2×, 3×, 4×, 5×: 16–80 screen px per cell) with nearest-neighbour filtering; the camera snaps to whole screen pixels. One shared palette file (about 48 colours: warm lights, shadows shifted towards blue-violet), used by every sprite, with seasonal ramps.
- **Ground.** Tiles for meadow, dry grass, bare soil, sand at shores, rock on steep or high ground, snow; 3–4 variants each chosen by a cell hash so the ground does not look tiled; soft transitions between ground kinds (edge tiles or ordered dithering); seasonal colours (fresh spring with small flowers, yellowing dry summer in the default climate, autumn, winter).
- **Height (the 2.5D part).** The land must read as relief at a glance:
  - a rock **cliff face** wherever a cell's southern neighbour is lower by at least the injury drop (`fall_drop`, 30 dm): the face is drawn on the lower cell, taller for bigger drops; east/west drops of that size get a rock edge, northern ones a dark rim. These are exactly the places where agents get hurt, so they must be obvious;
  - **terraces**: elevation quantised into display levels; where neighbours cross a level, a low ledge line (1–3 px), so slopes show as steps;
  - light from the north-west: slope shading from the existing hillshade, slightly lighter high ground, soft contact shadows under tall things.
- **Water.** Animated (3–4 frames), darker with depth, a bright shore line and sand rim; stagnant water visibly murky and green with reeds (it is the water that makes agents ill); ice when frozen; cracked mud in dried basins; basins sit visibly lower than their banks.
- **Plants as things, not colours.** One sprite set per catalog species with season and crop states: trees taller than a cell (broadleaf, wild fruit tree with blossom and fruit, nut tree), berry bush with berries only while it has a crop, the toxic look-alike bush (darker berries), roots, greens, cereal grass, edible and toxic mushrooms; bare or snowy in winter; operator food as a small pile. Unknown species from future data packs get a neutral generic sprite by kind. Tall sprites overlap the cells behind them and are depth-sorted with agents (an agent south of a tree is in front of it, north of it behind the crown).
- **Agents are never lost**: an agent hidden behind a crown or cliff shows through as an outline, and the selected agent always has a ground ring and a label.
- **Agents.** Per the agent look setting. Each agent has its own stable clothing/piece colour from its id. States readable without the side panel: walking (2-frame step, facing by movement), standing, eating, drinking, resting, asleep (lying, «z»), sick mark, injured mark (limp or bandage mark), a small bubble with the pressing need (drop, food, «z», snowflake, sun), low health. Movement between cells is interpolated as now.
- **Time and weather.** Colour grading by the light value (dawn, day, dusk, moonlit night, dark night) that keeps agents readable at night; rain streaks with ripples on water, falling snow, fog, drifting cloud shadows, in the same pixel style. Snow cover on ground and crowns where the snow flag is set.
- **Layers** stay as translucent per-cell overlays on top of the scene (and the "Diseases" squares and links); legends unchanged except where their text describes the old colours. The legend strip under the map is rewritten for the new look (what the cliff, murky water, sprites and bubbles mean).
- **Far zoom.** Below about 8 px per cell the scene switches to an overview: a pre-rendered picture built from the same palette (ground colour, relief, water, forests as texture) with agents as bright markers. "Fit to window" shows the overview.
- **Camera.** Drag to pan, wheel zooms by whole steps around the cursor, keyboard arrows pan. The page opens zoomed in (3× if it fits the group) on the living agents, not on the whole map. A **minimap** in a corner of the map (whole world, viewport rectangle, agent dots; click or drag to move the view; can be collapsed). **"Follow"**: a toggle that keeps the camera on the selected agent.
- **Performance.** Ground and small plants baked into chunk textures redrawn only when their cells change; tall sprites and agents as culled sprites. At "Max" speed the page must stay responsive: frame time not worse than 1.5× the current renderer in the same headless test, and no growth of memory over 10 minutes.

## 2. List of agents

A new tab **"Agents"** (first in the tab row): everyone at a glance.
- Header: "Alive N, dead M"; quick filters: all, with a critical need, sick or wounded, sleeping.
- One row per living agent, built from the live frame (no new server endpoint): colour marker and name (A1), what it is doing now, chips for sick/injured, mini bars for hunger, thirst, energy, health (value on hover and for screen readers), the pressing need. Sort by any column (default by number); the order is stable while values tick.
- Click a row: the agent is selected and the map centres on it; the row is highlighted (also when the agent is selected on the map). A small button on the row opens the "Agent" card.
- "The dead": a collapsed section listing the dead with cause, date and age (from existing events or chronicle endpoints; bounded).
- Works with 1000 agents (rows updated in place, at most a few times per second) and at 1024 px width (bars compress, columns never overlap). In replay the list shows the replayed moment or says that it shows the present; pick one and state it in the UI.
- Leave room for sex, age and family columns that part 3 will bring.

## 3. Acceptance

- Screenshots at 1920×1080 and 1366×768, looked at: spring, dry summer, autumn, snowy winter; day, dusk, night; rain and snow; zooms overview, 2×, 4×; cliffs and terraces visible on a hilly area; a pond with shore, a stagnant pond, a frozen pond, a dried basin; forest with agents in front of and behind trees; every agent state; all layers on. They must look like a finished, coherent pixel-art world, not coloured squares.
- All three agent looks work; a non-public profile shows figures with simple faces by default; the `public` profile forces tokens.
- All existing interactions work (selection, hover, cell picking for commands, replay, layers and species filters, disease links), on the mock and on the real binary; no console errors; width sweep 1024–1920 without overlaps; six tabs fit.
- `npm run check`, `npm run build`; `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo build --release -p genesis-cli` still pass (client/dist is committed and embedded).
- README and `client/README.md` describe the new view, the agent look setting and the list; `docs/api-v1.md` unchanged (no API change).

## 4. Characters: faces, emotions, individual looks (owner, 2026-11-11 14:02 UTC)

Owner's words (translated): "Let the faces express some emotions. Everything must be meaningful, not random. Every agent must have its own unique design. They should be able to invent things, for example clothing, and copy things from each other." Inventing and copying are rule work for part 5 of "Living world"; this section makes the picture ready for it and delivers faces, emotions and unique looks now. Client-only, like the rest of this spec.

### 4.1 Nothing random
Every visible feature of an agent comes from a named source through one function each, so later parts can swap the source without touching the drawing code:
- `lookOf(agent)` → `CharacterLook { skin, hairStyle, hairColour, build, garment, garmentColour, ageStage }`. Today the only stable fact the page has is the agent's number, so the look is derived from it deterministically (documented as interim in the code and README). Part 3 will feed inherited genes (skin, hair, build), sex, age (children smaller, elders grey); part 5 will feed what the agent actually wears and carries (garment kind = the item worn, so an invented piece of clothing becomes visible and its spread from agent to agent can be watched).
- `moodOf(agent)` → `{ mood, reason }` from the agent's real state in the frame only (hunger, thirst, energy, health, pressing need incl. cold and heat, sick/injured marks, asleep, action). Fixed priority, thresholds equal to the ones the page and server already use (critical need, health below 30 %), hysteresis so the face does not flicker. No timers, no random numbers. `reason` is a Russian phrase with the number: "tired: energy 14 %", "wound hurts", "freezing".
- Moods (about ten): asleep, suffering (critical need or very low health), in pain, sick, freezing, hot, worried (hungry or thirsty, not yet critical), tired, content (just ate or drank, or all needs low), calm. Leave named slots for fear (part 4) and care (part 3) without drawing them.

### 4.2 Layered character art
- The figure is composed from layers and cached per combination: body and build (3), skin tone (6), hair (5 styles × 6 colours; plus grey reserved for elders), garment (default: a simple wrap or tunic in undyed fibre tones with a band in the agent's own accent colour, so agents stay distinguishable; garment kinds are a table that part 5 extends), face (eyes, brows, mouth by mood), state overlays (bandage, pale or greenish skin when sick, shiver when cold, sweat drop when hot, slump when tired).
- Faces at sprite scale: eyes are 1–2 dark pixels each (open, half-closed, closed line, wide), brows a one-pixel slant for pain or distress, mouth 1–3 pixels (flat, up, down, open). Front view shows the whole face, side views one eye and the mouth, back view nothing. Readable at 3× and 4×; at 2× only the eyes need to read. The body always stays clothed.
- Any two of the first 50 agents differ in at least two visible features (check it in code and on a contact sheet).
- Look values: `figure_face` (default for non-public profiles) draws faces; `figure` omits them; `token` is unchanged and is forced for the `public` profile (no face, mood shown only as a text and icon).

### 4.3 Portraits
A bust portrait (drawn on a 32×32 grid from the same look and mood, shown crisp at 3×–4×) in the "Agent" card header with a line "Expression: … — reason", a small portrait in each "Agents" list row, and in the map hover tooltip. This is where emotions are clearly visible.

### 4.4 Words
A short table "What the faces express" in the legend area or card help and in README: each mood and the state that causes it.

### 4.5 Acceptance
- Contact sheets looked at: every mood × front/side/back at ×6; 50 agents side by side; portraits of 12 agents in every mood.
- On the mock, one screenshot per mood showing the sprite, the portrait and the card values that explain it.
- No flicker: over two minutes at 365× a calm agent's mood changes only when its state crosses a threshold.
- Texture count bounded (cache by combination), frame time unchanged within noise.
