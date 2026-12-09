# Genesis

**Genesis is a world in which people start from nothing.** Nobody tells
them which berry is poisonous, where to look for water, how to make a
fire or what to call a star in the sky. They are born, grow up, fall ill,
find a partner, raise children and die, and everything they know they
learned themselves: they saw it, tried it, remembered it, or picked it up
from others.

We are building a simulation of the real Earth, with its relief, rivers,
climate, plants, animals, diseases, sky and natural disasters, in the
greatest detail that can be computed honestly. Into it we place the first
people where, according to the scientific evidence, anatomically modern
humans appeared: on the bank of the Omo River in East Africa. Then we
watch what happens.

## Why

The central question of Genesis: **which of the things that make us human
arise on their own, from the body, the environment and experience?** How do
care for children, customs, words, tools, fire and agriculture appear? What
of this is inevitable, and what is chance? What changes if the climate is
harsher, water is farther away, diseases are more severe?

Such questions cannot be answered in the real world: history cannot be
restarted or repeated. In Genesis it can. The world is fully reproducible:
the same seed and the same log give a bit-for-bit identical history on any
computer. So any history can be replayed, branched, changed in one cause
and compared with what came out of it.

### Three principles

- **No built-in knowledge.** There are no language models and no hints in
  the agents' heads ("mode C"). An agent knows only what it has seen, felt
  and remembered; only what is actually innate in humans counts as innate.
- **Not an ideal environment, but a real one.** The world is not tuned to
  produce nice numbers. If something goes wrong, we look for the cause and
  for what the model does not yet account for. Every number in the rules
  has a source.
- **Open to science.** Rules and numbers are data and replaceable modules.
  When science learns something new, it can be built in without breaking
  the rest.

## Who will use it and how

- **Researchers of humans and society**: anthropologists, demographers,
  epidemiologists, linguists. Set the conditions (climate, place, group
  size, diseases), run thousands of worlds on different seeds and get a
  table: how often a group survives, when stable families appear, how a
  disease passes through a small community, how language changes as
  people disperse.
- **A "what if" laboratory.** Change one thing (an extra month of drought,
  a different immunity, a different rule of childcare) and compare "before
  and after" fairly, on many worlds with their spread, not on one lucky
  history.
- **AI researchers.** An environment where learning happens without
  pre-loaded knowledge: how an agent learns by itself to survive,
  communicate and pass on experience.
- **Observers.** Watch the world as a living history: every agent has its
  own face, family, biography and cause of death, which can be examined
  with the "Why?" button. In time, listen to the language the agents have
  invented themselves, the way they hear it.
- **Developers.** An API, extensions and plug-in modules: your own rules,
  your own agent brains, your own ways of looking at the world, as well as
  games and projects built on top of trained Genesis agents.
- **Scientists with their own models.** Plug in a more accurate module
  (say, physiology, soil chemistry or sound propagation) and compute in
  detail exactly the region and the moment where it matters.

## Our ambitions

- **The whole Earth, 1:1.** The world opens up as the agents explore it:
  first the Omo valley, then East Africa, then wherever they get to. Real
  rivers and mountains, the real local climate, real species of plants and
  animals, the real starry sky and eclipses.
- **Culture from nothing.** A full set of senses with their real
  limitations, voice and language, fire, objects and clothing, dwellings,
  ornaments and customs, agriculture and the domestication of animals, all
  of it as the agents' own discovery, not as a menu button.
- **A multi-level engine.** The large world is computed coarsely, and
  where needed in ever finer detail, down to short molecular-level
  calculations; the result of a detailed calculation returns to the world
  and is written to the log. No computer can compute the atoms of the whole
  planet, but the design must allow any required part to be computed
  exactly: today on an ordinary PC, tomorrow on a cluster.
- **A platform for discovery.** So that a researcher can test a hypothesis
  about the human past the way a hypothesis is tested in a laboratory:
  repeatably, with controls and with a record of every step.

This is a long road, and most of it lies ahead. What already works is
described below.

## Project status

The project is under active development. Tasks are in
[Issues](https://github.com/ahksm/genesis/issues) and
[milestones](https://github.com/ahksm/genesis/milestones), the detailed map
is in [`docs/ROADMAP.md`](docs/ROADMAP.md), and the working rules are in
[`CONTRIBUTING.md`](CONTRIBUTING.md).

What is done:

| Part | What it delivered |
| --- | --- |
| Core | Deterministic world, input log, hash chain, snapshots and recovery, world manifest, operator console |
| Living world, part 1 | Calendar, weather and climate, water, plants, body heat |
| Living world, part 2 | Diseases, wounds, ageing, learning from bad experience, the "Chronicle" |
| Living world, part 3 | Sex, pairs, birth, children, inheritance of genes, family tree |
| World in the browser | Pixel-art scene with relief, agent list, faces by state, statistics |
| "Planet", stage 0 | Survey of Earth research in `docs/research/` (sources, data licences) |

## What already works

- **Deterministic core.** The same world seed and the same log give a
  bit-for-bit identical world on any computer. The core has no files,
  clocks, threads or floating-point numbers; a test checks this.
- **A world without an edge** made of 75 × 75 m cells: land is generated in
  4.8 × 4.8 km squares as agents approach it, and only what differs from
  the generated land is stored. Relief, water, plants that are eaten and
  grow back. One tick is one minute of world time; one step moves to a
  neighbouring cell (4.5 km/h).
- **Living world:** a calendar with months and seasons, day and night, the
  moon, weather and climate (three to choose from), water that becomes
  shallow in summer and freezes in frost, ten plant species (among them
  poisonous berries and mushrooms) with their own seasons, and food
  shortages. Details: `docs/living-world.md`.
- **Agents** (25 in a new band) with hunger, thirst, energy, health, body
  temperature and age (a band starts with all ages, from infants to
  elders; the group with adults aged 16–35). They fall ill (cold, fever,
  gut infection, poisoning, wound inflammation), infect each other, acquire
  immunity, get wounded and age. They die of thirst, hunger, exhaustion,
  hypothermia, heat stroke, disease, wounds or old age; each death has a
  chain of causes (for a disease, back to whom the agent caught it from).
- **Life cycle:** agents have a sex; they form pairs, become pregnant, give
  birth (twins occur), breastfeed their children and carry them; children
  grow and inherit traits from both parents (ten genes: metabolism, size,
  vision, immunity, cold tolerance and others). Three world starts: "Band"
  (the default: 25 people of all ages with kin, couples and nursing
  mothers, composed from forager demography; `docs/presets.md`), "Group"
  (`--preset group`) and "Founding pair" (`--preset pair`).
- **Brain v0** behind a common interface: drives plus a memory of places
  where there was water and food. A sick agent lies down and stays near
  water (it does not mistake the heat of fever for overheating, and sleeps
  next to others); a wounded agent protects the wound; after nausea an
  agent stops eating what it ate before it and drinking where it drank
  (nobody told it what is poisonous; it learns by itself). The brain can
  be replaced by brain v1 (a neural network on the GPU) without touching
  the core.
- **Input log.** Everything that enters the world (agents' decisions,
  operator commands) is written to disk before it is applied.
- **Hash chain.** Every hour of world time is closed by a link that depends
  on all previous ones. A modified record is found by `genesis verify`.
- **Switching the computer off is a normal event.** A snapshot is written
  once per world day. After a shutdown, even a crash, the world continues
  from where the log ends and computes onward exactly as it would have
  without the interruption.
- **Speed.** 365× by default (one day is one world year). Unthrottled, on
  this framework with 10 agents, about 23,000 ticks per second: a world
  year in roughly 23 seconds.
- **World in the browser.** A drawn scene that shows the season, day and
  night, rain, snow and fog, water and ice, trees and grasses, slopes and
  cliffs; little human figures with "sick" and "wounded" marks, children in
  adults' arms; the "Food", "Plants", "Temperature", "Where they walked",
  "Diseases" and "Families" layers; each agent's family, life history and
  family tree; charts on the "Statistics" tab; an event feed with a "Why?"
  button, the world chronicle, an operator console with world commands,
  single-stepping while paused and rewinding the last day. The page is
  built into the program; it is served by a local server reachable only
  from this computer.
- **World manifest and publication profile.** Every world has a manifest
  (`manifest.json`: program and rules versions, seed, brain, profile) and a
  publication profile (`profile.json`: what is allowed in this world).
  Their hashes are written to the log at creation, so a substitution is
  noticed by `genesis verify` and when the world is started. Who may do
  what is decided by a single check shared by the command line and the
  page.

## Installation on Windows

1. Install Rust: download `rustup-init.exe` from https://rustup.rs and run
   it. If it offers to install Visual Studio Build Tools (C++), accept:
   without them Rust cannot build programs on Windows.
2. Install Git: https://git-scm.com/download/win
3. In PowerShell:

   ```powershell
   git clone https://github.com/ahksm/genesis.git
   cd genesis
   cargo build --release
   ```

   The program will appear in `target\release\genesis.exe`.

On Linux and macOS it is the same: `cargo build --release`, and the program
is `target/release/genesis`. Rust 1.89 or newer is required. Node.js is
needed only by someone who changes the page in `client/` (`npm install`,
then `npm run build`): the built page is already in `client/dist` and is
embedded in the program.

## Commands

```powershell
# create a world (one seed, always the same world)
.\target\release\genesis.exe new worlds\first --seed 42

# a world with a different climate: temperate (snowy winter) or harsh
.\target\release\genesis.exe new worlds\cold --seed 42 --climate temperate

# world start (docs/presets.md): band (people of all ages with kin; default,
# 25 people, --agents 4 to 200), group (10 unrelated adults, equal numbers of
# women and men) or pair ("Founding pair": a woman and a man near water)
.\target\release\genesis.exe new worlds\group --seed 42 --preset group
.\target\release\genesis.exe new worlds\pair --seed 42 --preset pair

# a world to show to others: publication profile public
.\target\release\genesis.exe new worlds\show --seed 7 --profile public

# world with changed rule numbers (number registry: docs/living-world.md, section «Реестр чисел»)
.\target\release\genesis.exe new worlds\near0 --seed 7 --set world.near_radius=0

# run and watch in the browser (stop with Ctrl+C in the program window)
.\target\release\genesis.exe view worlds\first

# run without the browser: 365× by default, stop with Ctrl+C
.\target\release\genesis.exe run worlds\first

# live 30 world days at maximum speed
.\target\release\genesis.exe run worlds\first --speed max --for 30d

# state of the world and agents, profile and world manifest hash
.\target\release\genesis.exe info worlds\first

# recent events (with --all, eating and drinking too)
.\target\release\genesis.exe events worlds\first --last 50

# verify the whole history by replay from scratch, plus the manifest and profile
.\target\release\genesis.exe verify worlds\first

# ground pack (docs/pack-format.md): build a test pack from the procedural
# terrain, show and check it, create a world on it
.\target\release\genesis.exe pack build-test packs-local\test --seed 1
.\target\release\genesis.exe pack info packs-local\test
.\target\release\genesis.exe new worlds\on-pack --seed 1 --pack packs-local\test

# measure the speed of this computer
.\target\release\genesis.exe bench --days 7

# balance audit: live one year in memory on seeds 1, 7, 42 and print numbers by month
.\target\release\genesis.exe bench --audit --years 1 --seeds 1,7,42

# life cycle: 30 years of the "Founding pair" (one line per year)
.\target\release\genesis.exe bench --audit --years 30 --preset pair

# lab experiment: variants × seeds → one table (plus .result.md and .result.json files beside it)
.\target\release\genesis.exe lab run experiments\example-meal-gap.json --check-replay
```

Duration for `--for`: `90m` (minutes), `6h` (hours), `3d` (days), `1y`
(years) or a number of ticks. Speed: `365`, `1` (real time), `max` or any
number.

## World in the browser

`genesis view worlds\first` starts the world and opens the browser. The
program window prints a link of the form
`http://127.0.0.1:7878/#token=…`: it contains an access key without which
the page can only watch, not control, the world. The key is new on every
start; do not forward the link. Do not close the program window: the world
lives in it, the page only shows it. Stop the world with Ctrl+C in that
window, not with the close button: then a command confirmed while paused
will reach the log in time. Old tabs from previous runs can be closed: they
will say themselves that they are stale.

- **Top bar:** the world's name and its publication profile ("profile:
  personal"), world date and time, season, weather and air temperature, how
  many agents are alive and how many have died, pause, step and speed (1×,
  60×, 365×, 3650×, "Max"). While paused, the "Step" button lives one world
  minute and "+1 h" one hour (60 ticks), and the world stays paused: handy
  for seeing what a command did.
- **Scene:** the world is drawn with pixel-art images, seen from above and
  slightly to the side. Mouse wheel zooms, dragging pans, arrow keys pan
  from the keyboard, "+" and "−" step the zoom, "To the group" puts the
  camera on the agents, "All explored land" shows everything the group has
  already seen. The page opens zoomed in on the agents. Land that nobody
  has seen is covered by fog; the camera cannot be moved more than one
  square beyond explored land, and the world's owner removes the fog with
  the "Show all land" button in the layers panel. From afar all explored
  land is visible at once; up close, grass, trees, bushes, mushrooms and
  reeds. Relief is visible at once: where one could fall from a height and
  be killed there is a stone wall (the higher the cliff, the higher the
  wall), on the side a rocky slope with ledges (a narrow ledge is grass or
  forest with stony edges), and gentle slopes are marked with low steps.
  Shorelines are uneven, and water lies below the bank. Land changes
  colour with the seasons: it blooms in spring, burns out in a dry summer,
  yellows in autumn, is covered with snow in winter, and the trees stand
  bare. At night the world cools under moonlight, at dawn and dusk it
  warms; rain, snow and cloud shadows are drawn on top, fog lies on the
  ground, and people in it are seen clearly (if "reduce motion" is enabled
  in the system, particles stand still). A new image of the land (snow,
  water, seasonal colours) appears on screen whole, at once, not in pieces;
  at high world speed, with a small delay. Water is shallow or deep,
  standing with reeds, or under ice; a dried-up bed is cracked. In the
  corner of the map is a label for the cell under the mouse: how far it is
  from the start, elevation, roughness, the plant and how much food is on
  it, water, snow, temperature. In the lower right corner is the
  **minimap**: explored land and the start, a frame of what is visible now,
  and dots for the agents; clicking or dragging on it moves the view, and
  it can be collapsed. Next to it are zoom buttons and **"Follow"**: the
  camera stays on the selected agent until the map is dragged by hand.
  Layers: "Food" (by plant species), "Plants", "Temperature" (where it is
  cold, where hot), "Where they walked", "Diseases" (who is contagious and
  whom they may infect nearby, who is infected but not yet symptomatic,
  and thin "who infected whom" lines over one day, 7 or 30 days),
  "Families" (thin lines from children under 12 to their mother); while a
  layer is on, agents are drawn above it. Agents are little human figures,
  and each has its own appearance: skin tone, hairstyle and hair colour,
  build, clothing with a stripe of its own colour. Children's appearance is
  composed from their parents': skin between father and mother, hair
  colour from one of them. Women and men differ in silhouette: women have
  longer clothing and longer hair, men a shorter shirt and broader
  shoulders. Children are shorter than adults, infants very small; an
  infant being carried is seen at the chest of the carrier (a toddler on
  the hip) and moves together with them. A small circle with a dot next to
  a woman is a pregnancy, once it is visible from outside. The face shows
  how the agent is feeling right now (see "What the faces express" below);
  the pose shows whether the agent is walking, eating, drinking, sitting
  and resting, or lying and sleeping. A bubble above the head is the most
  pressing need (thirst, hunger, fatigue, cold, heat), a pink ball means
  sick, a white bandage means wounded, and an agent who has gone behind a
  tree crown is seen as a light outline. Hover to see the agent's portrait,
  who it is (sex and age), its expression with the reason, hunger, thirst,
  energy and health; click and the agent is selected: its row in the list
  is highlighted, and from other tabs "Agent" opens. In the public profile
  agents are shown as tokens, without faces or portraits: a circle is a
  woman, a rounded square a man, children smaller. Below the map is the
  legend (hover over an icon and a tooltip says more); in a short window
  (below about 900 pixels) and where the map is cramped, it is collapsed
  into a "Legend" button.
- **"Agents":** the list of the living, the first tab. A row has a small
  portrait with the same face as on the map, name, sex, age (in months for
  infants), what the agent is doing, "sick", "infected" and "wounded"
  marks, the most pressing need and bars for hunger, thirst, energy and
  health. At the top: "Alive N, dead M", quick filters (all, critical need,
  sick or wounded, sleeping, children) and sorting by any column. Clicking
  a row selects the agent and shows it on the map; the "Card" button opens
  the "Agent" tab. At the bottom is a collapsed list of the dead with
  cause, date and age.
- **"Agent":** the header has the agent's portrait and an "Expression" line
  with the reason (for example, "tired: energy 14 %"), below it the agent's
  appearance in words and the "What the faces express" reference. Then:
  who it is (sex and age: "woman, 27 years", "girl, 4 years", "infant, 3
  months"), what the agent is doing now and why, pregnancy and its term,
  whom it is breastfeeding and whom it is carrying, how warm it is
  (perceived temperature, body, whether wet), needs, "Family" (generation,
  parents, partners, children, brothers and sisters; clicking a number
  opens the relative; the dead are shown in grey), "Life history" (birth,
  weaning, coming of age, pairs, births of children, diseases and wounds,
  deaths of relatives, as a timeline from top to bottom), health (age,
  diseases and their stage, wound, immunity, malaise and pain, what the
  agent has learned from bad experience: what it does not eat, where it
  does not drink), memory (how many places with water and food it
  remembers, how many of them have dried up, where its home is; whom the
  agent would choose as a partner and whom it itself considers kin; nobody
  told it this) and what it likes to eat. The "Family tree" button opens a
  tree over the map: ancestors up to grandparents, partners, descendants
  down to great-grandchildren; clicking a person opens their tree. There is
  also "Lineages of the first agents": how many descendants each of the
  world's first agents left and how many of them are alive. A living agent
  has the buttons "Feed", "Give water", "Let rest", "Warm", "Cool",
  "Infect" (with a choice of disease) and "Cure": they create a proposal in
  the operator console.
- **"Events":** what is happening in the world; for deaths, the "Why?"
  button shows the chain of causes and the facts from the world's records.
- **"Statistics":** charts by day: living agents and deaths by cause (and a
  "Deaths by cause" summary for the period), population by generation,
  births and deaths by month, the population pyramid (age and sex on the
  chosen day; the outline is the start of the period), age at death and
  its mean, how many are ill by disease and new infections, age of the
  living, food on the map by plant species and how much was eaten, air
  temperature with rain and snow, the share of agents in distress, water
  and ice. The period ranges from 30 days to the whole time of the world;
  hover to see exact values for a day, and the "Table" button shows the
  same numbers as a table.
- **"Chronicle":** notable events in the world's history by season, newest
  first: the first birth, the first twins, the third generation, the first
  child of parents who were themselves born in the world, a mother's death
  in childbirth, a population record and decline, the death of the last of
  the first agents, the first cases of diseases, epidemics, deaths, the
  first agent to reach old age, famine, heat, frosts and droughts. Older
  entries load on scrolling; an agent's number in an entry opens its tab.
- **"Operator console":** add or remove food at a chosen place, add an
  agent on a land cell (sex and age can be chosen; no more than 1000
  living), infect an agent with a chosen disease or cure it, change plant
  growth. A command first becomes a proposal; the world changes only after
  "Confirm", and the command is written to the world log. If the world's
  profile does not allow a command, the page says so.
- **Bottom bar:** rewinding the last world day. The world keeps living
  meanwhile; "Back to the current time" returns.

### What the faces express

Every agent has its own appearance and its own facial expression. Neither
is random.

- **Appearance**: skin tone, hairstyle and hair colour, build, type of
  clothing (a shirt, a cape over the shoulder or a long shirt of undyed
  fibre) and the colour of its stripe. For the world's first agents the
  appearance is derived from the agent's number: the same number always
  gives the same appearance, and any two of the first fifty differ in at
  least two features. The appearance of those born in the world is
  composed from the parents': skin between mother and father, hair colour
  from one of them (which one is decided by the child's number), while
  hairstyle, type of clothing and its colour are its own, by number. So
  brothers and sisters look alike but not identical. Sex is visible from
  the silhouette: women and girls have knee-length clothing and more often
  long hair, men and boys a shirt above the knee and shorter hair. Height
  follows body size: an infant is a bundle, a toddler is half the height
  of an adult, a child and an adolescent are shorter; the elderly have grey
  hair. The page does not know the build gene, so build is for now taken
  from the number. When agents learn to invent things, the clothing in the
  picture will become what the agent actually wears.
- **Expression** is taken only from the agent's state at this minute:
  hunger, thirst, energy, health, the most pressing need, disease, wound,
  sleep, eating and drinking, a child in arms, feeding. The first row of
  the table from top to bottom that matches applies. The thresholds are the
  same as in the agent list and in the world itself. Every threshold has a
  3 % margin, so the face does not flicker when a number hovers near the
  boundary.

| Expression | When | How it looks |
| --- | --- | --- |
| asleep | the agent is sleeping | eyes closed, lying down |
| crying | a child under 3 whose hunger or thirst is above 50 % or who is cold (adults nearby hear its crying) | eyes squeezed shut, mouth wide open, tears on both sides |
| suffering | hunger or thirst from 80 %, energy no more than 20 % or health below 30 % | eyes squeezed shut, brows raised in the middle, a tear, mouth open |
| in pain | an open wound | one eye squeezed shut, teeth clenched; a bandage on the head |
| sick | there are signs of disease | shadows under the eyes, mouth twisted; skin pale, greenish |
| freezing | the body has cooled: the most pressing need is cold | brows raised in the middle, blue lips; the figure shivers |
| hot | the body has overheated: the most pressing need is heat | eyelids lowered, mouth open, red cheeks; a drop of sweat |
| worried | hunger or thirst above 50 %, but not yet 80 % | brows raised in the middle, corners of the mouth down |
| caring | carrying a child or has just fed it (until its own hunger has risen by 3 %) | eyes half-closed, soft smile, blush |
| tired | energy below 50 % | eyelids lowered, mouth straight; head lowered |
| content | has just eaten or drunk, or hunger and thirst below 30 % and energy above 70 % | smile, blush |
| calm | nothing urgent | eyes open, mouth straight |

The face is seen largest on the portrait: in the header of the agent card
(with the reason in words and as a number), in a row of the "Agents" list
and in the tooltip above the agent on the map. The same table, with
portraits of the selected agent, opens in its card from the "What the faces
express" line. An infant's or toddler's face is small: eyes, mouth, and
tears when it cries. Another expression, "afraid", will appear later. In
the public profile (`public`) there are no faces or portraits: agents are
shown as tokens, and the state is labelled with a word and an icon.

`genesis run worlds\first --view` does the same as `genesis view`. `--port`
chooses the port (7878 by default; if it is busy, the next free one is
taken), `--no-open` does not open the browser automatically.

The page is already built and is in `client/dist`, so building the program
needs only Rust. To change the page itself, see `client/README.md`
(Node.js is required). How the program and the page talk to each other:
`docs/api-v1.md` (the same for programs in OpenAPI format:
`docs/openapi-v1.json`).

`--fsync` chooses how often the logs are flushed to disk: `tick` every tick
(the default), `hour` once per world hour (the default with
`--speed max`), `day` once per world day. The rarer, the faster, but after
a crash the world returns to the last saved point. If `--fsync` is not
given, the mode follows the speed chosen on the page: "Max" means `hour`,
the others `tick`. A tick with a command from the operator console is
flushed to disk immediately in any mode.

## Publication profile and world manifest

The publication profile is chosen when the world is created (`--profile`)
and does not change afterwards:

- `personal` (default): your own world, everything is allowed;
- `public`: a world to show to others: preset P2, the console command
  "Infect agent" and two capabilities that the program does not yet have
  are disabled; the other operator console commands work.

The profile lives in the world folder in `profile.json`, the world manifest
in `manifest.json`. Both files can be read but not edited: the profile
hash is recorded in the manifest, the manifest hash in the header of the
input log. The program will not open a modified file, and
`genesis verify` will report that the world manifest or profile was
changed after creation. The manifest hash is shown by `genesis info` and by
the page (the tooltip on the profile badge).

Worlds created by an earlier version of the program (without a manifest)
are not opened by this version: create a new world with `genesis new`.

## World folder

| File | Contents |
| --- | --- |
| `input.wal` | Input log: the world header, then one record per tick. The main file: everything else is restored from it |
| `manifest.json` | World manifest: what the world is made of (versions, seed, brain, profile). Its hash is recorded in `input.wal` |
| `profile.json` | Publication profile: what is allowed in this world. Its hash is recorded in the manifest |
| `state_hashes.log` | State hash after every tick |
| `chain.log` | Hash chain links, one per world hour |
| `events.log` | Events, one batch per world hour |
| `stats.log` | Summary for every world day: living, deaths, food by species, water, weather |
| `snapshots/` | Snapshots of the world and brain memory, once per world day; the last 7 are kept |
| `world.json` | World settings in readable form |
| `genesis.lock` | Prevents two processes from opening one world at the same time |
| `ground.json` | Only in a world on a ground pack: where the pack lies (a hint, not part of the world; the pack itself is pinned by its hash in the settings) |

To prove later that the history has not been changed, it is enough to
write down the last link of the chain somewhere (it is shown by `info` and
`verify`).

## How the code is organised

| Package | Role |
| --- | --- |
| `genesis-core` | World core: tick, calendar, climate, water, plants, bodies, rules, events, state hash. No input/output |
| `genesis-pack` | Built-in data pack `packs/base` (plant species, climates): reading and validation; ground packs on disk (`docs/pack-format.md`) |
| `genesis-access` | Publication profiles, canonical JSON and the single access check `authorize` |
| `genesis-brain` | Brain interface and brain v0 |
| `genesis-nn` | Small learned networks for agent minds: integer fixed point, online learning, attribution; bit-for-bit repeatable |
| `genesis-log` | Checksummed logs, hash chain, atomic file writes |
| `genesis-runtime` | Shell: running, logs, snapshots, recovery, verification |
| `genesis-view` | Local API v1 server and the embedded page with the map |
| `genesis-lab` | Lab: experiments "variants × seeds → one table" (`lab run`), balance audit (`bench --audit`) and terrain number fitting (`bench --calibrate-terrain`); reports are identical byte for byte with the same settings |
| `genesis-cli` | The `genesis` command |
| `client/` | The page: TypeScript and PixiJS (WebGL), built into `client/dist` |

Rules that keep the world repeatable:

- randomness only from ChaCha8 streams keyed by (seed, branch salt,
  subsystem, entity, tick);
- entities are always traversed in increasing order of number;
- the brain's decisions enter the world only through the log, so replay
  does not need the brain;
- the test `golden_hash_is_stable_across_machines` compares the hash of the
  world's first day with the reference on Windows and Linux on every push.

Checks: `cargo test --workspace`.

## Documents

- `docs/living-world.md`: all the world's rules with numbers and sources,
  acceptance checks, findings and known discrepancies.
- `docs/api-v1.md` and `docs/openapi-v1.json`: the page API contract (the
  single source of truth).
- `docs/presets.md`: the world starts (band, group, pair): composition,
  sources, what is generated and what is not;
- `docs/pack-format.md`: the ground pack: tiles, layers, hash, loading into
  the core.
- `docs/research/`: the survey of Earth research for "Planet": relief and
  water, climate and soils, animals, plants and food, health, the sky,
  natural disasters, humans and the starting site; a table of dataset
  licences.
- `docs/plan-*.md`: plans of completed stages (a history of decisions).
- `client/README.md`: how the page is structured and built.

## What comes next

### 1. Experiment laboratory

Without it no change to the brain or the rules can be measured fairly, so
it comes first. The numbers of the rules and the brain become data; one
command lives a list of variants on a list of seeds and prints one
comparison table with spread and invariant checks:

- the balance audit moves to a separate package `genesis-lab`;
- a registry of world numbers: every number with units and a source, and
  changes as a separate record in the world manifest, so that old worlds
  keep opening;
- the first experiment: food is counted per bite rather than per whole
  meal;
- the laboratory table is visible on the page.

The world's numbers in this project are a record with reasons, not a
target to which the rules are tuned.

### 2. Brain and care

Every change comes with a laboratory table: newborn orphans whom nobody
saw; toddlers aged 2–3 losing their mother at the water; twins in a hungry
February; migration when water dries up; speed with 60+ agents; survival
factors; drawing of cliffs; running under Windows; log size.

### 3. "Planet": the real Earth 1:1

The world moves to a map of the real Earth. It is not loaded as a whole:
only the places agents have reached are computed, and only changes are
stored on disk. A cell is a 75 m plot, a tick is a minute; geography,
climate and calendar are present-day (eclipses are real). The start is the
bank of the lower Omo in southern Ethiopia, near the site of the oldest
finds of anatomically modern humans. As before, agents are told nothing:
which plant heals, which star shows the direction, they learn only from
experience.

| Stage | What it delivers |
| --- | --- |
| 0 | Research survey: sources, numbers, data licences |
| 1 | 75 m scale, a world without an edge, fog of the unexplored, minimap |
| 2 | East Africa data pack: real relief, rivers and lakes, local climate, soils, plants |
| 3 | Sky: Sun, Moon, stars and constellations, eclipses, meteor showers, navigation by the sky |
| 4 | Animals: real species and local abundance |
| 5 | Objects, clothing, fire, inventions, imitation |
| 6 | Health, second round: congenital and rare diseases, medicinal properties of food, effects of weather |
| 7 | Natural disasters: earthquakes, volcanoes, tsunamis, floods, droughts, lightning fires |
| 8 | The whole planet |

Stage 2 can proceed in parallel with the laboratory and the brain: it is a
different part of the code. Only data whose licence permits such use is
taken; the licence table is in `docs/research/README.md`.

### 4. The full set of world capabilities (proposal, awaiting approval)

The plan has been proposed and not yet approved; the order and content may
change. The basis: substances, bodily actions, signal fields (sound,
smell, smoke, light) and discoveries only through the agent's own
experience.

1. **Senses** with real limitations: vision with obstacles, colour,
   darkness and fog; hearing with distance and noise; smell carried by the
   wind; taste before swallowing; touch, pain, warmth.
2. **Voice and language:** agents produce sounds and build a language
   from them themselves; it can be listened to in the browser, "as said"
   and "as heard by the agent"; a "Language" tab where the observer's
   guesses about meanings are marked as guesses.
3. **Substances and the underground world:** stones, clay, ores, caves,
   extraction.
4. **Fire, objects, clothing, buildings, stores** (together with stage 5 of
   "Planet").
5. **Beauty and culture:** ornaments, patterns, customs.
6. **Agriculture and domestication of animals** (after the animals of
   "Planet").

### 5. Multi-level engine

Over time Genesis should become a platform for experiments: the levels
"world → cell → fine level → laboratory", where a detailed calculation
(down to short molecular-level "boxes") is switched on only where and when
it is needed, and its result is written to the log. A common contract for
modules, trust classes for calculations, a laboratory on many computers and
a kit for scientists.

In parallel: brain v1, which learns, instead of brain v0 (behind the same
interface), as well as webhooks and plug-in extensions on top of the API.

## Licence

The code is open for reading but is not distributed under a free licence
(`LicenseRef-Proprietary` in `Cargo.toml`): all rights reserved by the
author.
