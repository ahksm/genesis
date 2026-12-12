# Material culture: substances, body actions, building and invention

Design document for issue #36 (items, clothing, fire, inventions and
imitation), with the substance part of #55. Status: accepted by the owner on
7 December 2026 (section 20). Repository texts are in English; the owner is answered in
Russian.

## Contents

1. Summary
2. What exists today
3. Principles
4. Substances
5. Pieces of matter: items without item types
6. Where matter comes from: stocks of a patch
7. Body actions
8. Physics of outcomes (coarse level)
9. Building: placing pieces, and what a structure does
10. Clothing and carrying
11. Fire (later step, outline only)
12. Discovery, skill and imitation in the mind
13. What counts as an invention, and how it is recorded
14. Experimental controls
15. Lab measurements against published experiments
16. How it is shown in the interface
17. Determinism, storage and speed
18. Implementation order (pull requests)
19. Coordination with mind v1 (#65, #76)
20. Questions to the owner and his decisions
21. References

## 1. Summary

The world gets *matter*: every solid thing an agent can touch is a piece
of a substance with a measured shape. Substances are data (a pack table
with a source for every number). Agents get a small set of body actions
that apply force, motion or contact to pieces: pick up, put down, strike,
rub, cut, break, bind, place, dig, wear. What happens is computed from the
physics of the substances and the shapes involved, never from a recipe.
There is no "knife", "hut" or "spear" in the core. A sharp flake exists
because a hard brittle stone was struck at the right angle; a lean-to
exists because branches were placed so that they cover a floor; both are
useful only because the world's existing rules (food on a patch, body
heat, rain, wind) make them so.

The mind learns which actions on which pieces pay off, by its own trials
and by watching others. Copying is a capacity with measured fidelity, not
a transfer of knowledge. The first time any agent in the world produces a
new kind of outcome is recorded as a discovery with its cause chain
(trial, or copy of whom). The observer sees human-readable labels ("looks
like a scraper"), always marked as the observer's classification and never
given to the agents.

Every number is a registry parameter, every capacity can be switched off
per agent, and each step is measured in the lab against published
experiments (flake formation, cutting by edge angle, shelter performance,
transmission chains).

## 2. What exists today

Checked on `main` at 2394ee8 (rules 7, format 6):

- `Action` (`crates/genesis-core/src/input.rs`) has movement, eating,
  drinking, sleep, rest, mating and four care actions. Nothing acts on
  matter.
- Plants are a species and a food stock per 75 m patch
  (`catalog.rs`, `flora.rs`). Roots are eaten "by digging by hand" with a
  success chance per tick (`FoodProps::gather`): the first place where a
  tool would change an outcome that the world already measures.
- Body heat (`systems.rs`, the felt-temperature block) subtracts fixed
  terms for rain, wading, storm wind and shade, adds huddling and
  movement. There is no shelter and no clothing term.
- Smoke columns and fire light are already seen from afar (`sight.rs`,
  `FarObs`) and the signal grid (`signal/`) carries sound, plume and light,
  but nothing in the world emits fire yet.
- Observation gives patches, others, far smoke and sounds; it says
  nothing about objects, because there are none.
- The research survey records the stone around the start: pebbles from
  the Member I gravels of the Kibish Formation, mostly basalt and
  rhyolite with poor conchoidal fracture, cryptocrystalline silica (chert,
  jasper, chalcedony) everywhere but in small pieces, cores mostly under
  50 cm³ (Shea 2008, in `docs/research/02-climate-land-rocks.md`, table Ж).

## 3. Principles

1. **Conditions, not scenarios.** No technique is written into the core
   or the mind. A technique is a sequence of actions on pieces that an
   agent repeats because it worked.
2. **Mode C.** Agents start knowing no substance, no use and no
   sequence. Innate are only body capacities (grip, strike, reach),
   curiosity and the general learning machinery of mind v1.
3. **Physics decides.** The outcome of an action is computed from the
   substances' properties, the shapes, the force and the agent's motor
   precision. The rules are replaceable modules with a coarse level now
   and room for a fine level (a fracture model, a heat-transfer model)
   later, as in the engine design.
4. **Use comes from the world.** An item is worth something only through
   an existing rule it changes: more food from roots or hard fruits, a
   warmer and drier night, more carried, later meat from carcasses (#35).
   If a tool changes nothing, agents have no reason to keep it, and that
   is the honest result.
5. **Every number has a source or is marked as an assumption.** Deviations
   of the world are recorded with causes, not tuned away.
6. **Every capacity is an experiment parameter** (owner decision of
   7 December, question 3): per agent, switchable in the lab.

## 4. Substances

A new pack table `substances.json` (pack format, #61 registry). One entry
per substance; numbers are integers in SI-derived units; each number
carries a `source` key into the pack's reference list or `assumed`.

| Property | Unit | Used by |
| --- | --- | --- |
| `density` | kg/m³ | mass of a piece, carrying, floating |
| `hardness_mohs_x10` | Mohs × 10 | scratching, abrasion, which edge wears which |
| `elastic_modulus` | MPa | fracture energy, bending |
| `fracture_toughness` (K_IC) | kPa·√m | whether a blow detaches a flake; brittle vs tough |
| `fracture_mode` | enum: `conchoidal`, `irregular`, `splitting`, `fibrous`, `ductile`, `crumbling` | shape of what comes off |
| `isotropy` | ‰ | how predictable fracture is (flint high, coarse basalt low) |
| `flexural_strength` | kPa | breaking sticks and bones |
| `tensile_strength` | kPa | cords, sinew, hide, bark strips |
| `grain_um` | µm | edge sharpness limit, abrasion |
| `thermal_conductivity` | mW/(m·K) | clothing, shelter walls, hot stones |
| `ignition_temp` | °C | fire (later) |
| `heat_of_combustion` | kJ/kg | fire (later) |
| `moisture_equilibrium` | ‰ | drying wood, wet hide |
| `decay_per_day` | ‰ at 25 °C wet | rotting of wood, grass, hide, food stores |
| `water_absorption` | ‰ | wet clothing, clay |
| `plastic_range` | moisture ‰ range | clay can be shaped when wet |
| `taste`, `odour` | as in the senses plan | eating a non-food, smell of hide |
| `colour` | sRGB | sight and drawing |

First set, chosen for the start at the lower Omo (sources in section 21):
chert, jasper, chalcedony, fine basalt, coarse basalt, rhyolite, quartz,
obsidian (rare at Kibish, present in the rift), limestone/calcrete, clay
(montmorillonite), sand, ochre (haematite-rich), dry hardwood (*Acacia*),
green wood, palm leaf and petiole (*Hyphaene*), grass stems, bark fibre,
bone, horn, hide (fresh, dried), sinew, fat, ash, charcoal, water.

Values that exist in the literature are taken from it: for flint, fracture
toughness about 1.7–1.9 MPa·√m, elastic modulus about 75 GPa and strength
about 160 MPa, with toughness falling to about 0.9 MPa·√m after heating to
350 °C (Nickel & Schmidt 2022). Silcrete has the same toughness but a third
of the strength (same source). Obsidian behaves like soda-lime glass, with
a toughness near 0.75 MPa·√m; this is an analogue until a measurement on
obsidian is found and cited. Values for which only ranges exist (wood
strength by species, hide tensile strength) are entered as ranges and the
piece draws its own value deterministically from the range.

Heating changes substance properties (heat treatment of silcrete and
flint): a substance can name a `heated` variant with its temperature, so
that heat treatment becomes discoverable once fire exists.

## 5. Pieces of matter: items without item types

A piece is an entity with:

```text
Piece {
    substance: u16,          // index in the substances table
    mass_g: u32,
    dims_mm: [u16; 3],       // bounding lengths, longest first
    edges: SmallVec<Edge>,   // at most 4 edges kept
    point: Option<Point>,    // a tip: angle and radius
    platforms: SmallVec<Platform>, // places a blow can land (cores)
    cortex_permille: u16,    // rounded weathered surface left
    wear_permille: u16,
    moisture_permille: u16,
    temp_dc: i16,
    made: Option<MadeBy>,    // who, when, by which action from which pieces
    parts: SmallVec<EntityId>, // a bound composite: its pieces
    where_: Where,           // Held(agent, hand) | Worn(agent, slot) |
                             // Ground(patch, local_mm) | Placed(structure, cell)
}
Edge   { length_mm: u16, angle_deg: u8, radius_um: u16 }   // radius: sharpness
Point  { angle_deg: u8, radius_um: u16 }
Platform { epa_deg: u8, depth_mm: u8 }                     // exterior platform angle, depth
```

Nothing here names a use. Whether a piece is a hammer, an anvil, a core
or a cutting tool is a matter of how it is used and what it does. A
composite is pieces with a binder (sinew, fibre, resin later); it breaks
when the binder fails.

Pieces exist only where something touched them. Untouched matter stays in
the patch's stocks (section 6), so the store grows with what agents do,
not with the area of the world (lazy world, «Планета» stage 1).

## 6. Where matter comes from: stocks of a patch

Each 75 m patch gets coarse stocks derived from the ground pack and the
plants, generated deterministically on first visit:

| Stock | From | Example |
| --- | --- | --- |
| Loose stones by size class and rock | river gravels and outcrops (`02-climate-land-rocks.md`, Kibish gravels; lithology layer #30) | Kibish bars: mostly basalt and rhyolite pebbles, chert small |
| Dead wood by diameter class | tree cover and species (`plants.json`), decay | *Acacia* branches |
| Live stems and leaves | plant species stock | palm leaves, grass |
| Fine sediment | soil layer | vertisol clay in the floodplain |
| Pigment | outcrops (reconstructed until a map exists) | ochre |
| Remains | death of agents, later animals (#35) | bone, hide |

A stock is a count per class with finite renewal (wood by fall and decay,
gravel by floods). `Pick` from a stock creates a piece drawn from the
class distribution with a key `(world seed, patch, stock, draw count)`, so
the same pick in a replay gives the same stone. Seen pieces on the ground
are entities; stock contents are not seen individually, only "there are
stones here", with the kinds the eye can tell at its range.

## 7. Body actions

New `Action` variants (appended, format bump). Each names pieces by id
from the observation, plus a few motor parameters chosen by the mind:

| Action | Parameters | What the core does |
| --- | --- | --- |
| `Pick(target)` | a piece on the patch, or a stock class | into a free hand if the mass is within grip and load |
| `Drop(hand)` | | onto the ground of the patch |
| `Strike(hand, target, force, angle)` | target: a piece held in the other hand, a piece on the ground, a plant, later an animal or an agent (mind v1 `Strike` shares this) | contact physics: fracture, crushing, bruising, nothing (8.1) |
| `Rub(hand, target, force)` | | abrasion, polishing, friction heat (fire later) |
| `Cut(hand, target, force)` | an edge against a soft or fibrous target | progress through the target (8.2) |
| `Break(hand)` | both hands on one long piece | bending to failure (8.3) |
| `Bind(a, b, binder)` | three pieces | a composite whose strength is the binder's (8.4) |
| `Place(hand, spot)` | a spot on the patch's local lattice or on a structure | the piece stays there, supported or falling (9) |
| `Dig(hand)` | with a hand or a held piece | soil removal at a rate from the soil and the piece (8.5) |
| `Wear(hand, slot)`, `Remove(slot)` | | clothing (10) |
| `Twist(hand)` | fibres | a cord with a tensile strength from fibre and twist (later) |

Every action takes ticks and energy from the body's existing budget (#24
energy budget). Effort costs are taken from measured metabolic rates
where they exist and are marked as assumptions where not.

The existing `Eat` of roots and hard fruits is extended: if the agent
holds a piece, the success chance of digging or cracking is computed from
the piece (section 8.5) instead of the fixed `gather`. This is the one
link that makes tools matter in today's world without any new reward.

`Give` and `Take` of mind v1 (6.10) generalise from food to any held
piece. The core contract is the same.

## 8. Physics of outcomes (coarse level)

### 8.1 Strike: flake detachment

The controlled experiments of Dibble and colleagues show that flake size
and shape are dominated by the exterior platform angle (EPA) and the
platform depth (PD): larger EPA or PD gives larger, heavier flakes; at a
given PD a larger EPA gives thinner, longer flakes; the force needed
tracks flake mass, and blows harder than that do not change the flake
(Li et al. 2023 synthesis). Hammer material matters little, except that
soft hammers weaken the EPA–PD prediction. Feather terminations come at a
mean EPA near 42°, hinges near 62°, overshoots near 77° (Dibble &
Whittaker 1981 as reported in the synthesis).

Coarse rule, one strike:

1. The blow lands on a platform of the target with an error from the
   agent's motor precision (12.3): actual EPA and PD differ from the
   intended ones.
2. Needed energy `E_need = k · K_IC² / E · area(PD, EPA)`: fracture energy
   from the substance (Griffith) times the fracture area predicted by the
   EPA–PD relation. If the blow's energy (hammer mass, swing speed from
   the body) is below `E_need`, nothing detaches; repeated blows add
   crushing damage to the platform.
3. Otherwise a flake detaches with mass from the EPA–PD relation (fitted
   to the published experimental data, with its scatter kept as noise),
   edge angle and edge length from the mass and EPA, termination by EPA.
   `isotropy` scales the scatter: coarse basalt gives irregular pieces.
4. Substances that do not fracture conchoidally do what their
   `fracture_mode` says: limestone crumbles, wood dents or splits, bone
   splits along its length.

The fine level later: a fracture mechanics model on the piece's shape.

### 8.2 Cut

Progress per tick through a target depends on the edge radius (sharpness),
the edge angle, the hardness ratio of edge to target, force and skill. In
the experiment with 500 handaxes cutting time barely depended on the edge
angle up to about 70° and rose sharply above it (Key et al. 2016); the
coarse rule keeps that shape and its stated limit (other materials and
users may shift the threshold). Edges dull with use by the target's
abrasiveness (`wear_permille`).

### 8.3 Break

A stick breaks when the bending moment exceeds `flexural_strength ·
section modulus`; green wood bends further before failing, dry wood snaps.
Long straight pieces can therefore be had by breaking dead wood, while
cutting green wood needs an edge.

### 8.4 Bind

The composite holds while load stays below the binder's tensile strength
times the number of turns (bounded); wet hide and sinew shrink as they dry,
which tightens the joint (assumption to be sourced before the step).

### 8.5 Digging and cracking food

Today `Eat` of roots has a fixed success chance per tick. With a held
piece the chance depends on the piece's point or edge, its length (lever)
and the soil (vertisol clay is hard when dry, soft when wet). Hard-shelled
fruits (doum palm, *Hyphaene thebaica*, grows at the start) need a blow
above a crushing energy to yield food. Published foraging returns with and
without digging sticks set the size of the effect; numbers are taken from
the foraging literature in the step's PR (Hadza and other forager studies;
the specific values are not yet verified and are marked as such).

*Built (rules v14):* foods marked `dug` take the species' rate (a stick's)
with a held wooden piece at least 400 mm long and `food.dig_bare_permille`
of it without; the default 1000 keeps today's balance until an experiment
sets it. Soil, depth and cracking wait for sources.

## 9. Building: placing pieces, and what a structure does

A building is not a type. It is pieces placed on a local lattice of the
patch. A patch has at most a few occupied *sites* (each 8 × 8 × 4 m at
0.25 m resolution, created when the first piece is placed), so the store
grows only where agents build.

`Place` puts a held piece at a lattice spot. It stays if it is supported:
on the ground, on another piece, or leaning (a long piece whose lower end
rests on the ground and upper end on a support, with the friction angle of
the two substances). An unsupported piece falls and may break. Stability
is re-checked when a supporting piece is taken or decays.

From the occupied lattice the core derives, per site, a few numbers that
the existing rules use:

| Derived number | How | Used by |
| --- | --- | --- |
| Roof cover | share of the floor cells shadowed from above, weighted by each piece's porosity | rain wetting and the rain term of felt temperature; shade |
| Wall cover per side (8 directions) | share of the vertical faces filled | wind term of felt temperature; seeing in and out; sound |
| Enclosed floor | floor cells with roof and at least half the walls | how many can shelter (about 0.5 m² per sleeper, assumption to be sourced) |
| Insulation | conductivity and thickness of the cover | night cooling (later fine level) |
| Height | top of the lattice | visibility from afar |

An agent who rests or sleeps in a site's enclosed floor gets the derived
cover in its felt temperature: rain and wind terms scaled by
`(1 − cover)`, and wetting likewise. Measured: in a full-scale wigwam
replica no indoor wind was recorded while outdoor wind stayed below
3.1 m/s, and at 10.1 m/s outside the inside had 0.4 m/s; without a fire
the inside stayed slightly colder than outside (Fowler et al. 2023). The
lab reproduces this direction: shelter removes wind and rain, not cold by
itself. Warmth inside needs bodies or a fire.

Pieces decay at their substance's rate (grass and leaves fast, wood
slower, stone not at all), so structures age, need repair or are left.
A site with nobody in it for long is not deleted; it decays.

Later on the same basis: clay walls (clay, water, drying), stone walls,
rafts (density below water), bridges (span by flexural strength).

## 10. Clothing and carrying

A piece of hide, bark or woven fibre can be worn on a body slot (torso,
back, feet, head). Its insulation comes from conductivity and thickness,
its rain protection from water absorption, its weight from the mass. The
felt temperature gains an insulation term when the air is below the
comfort band and a heat penalty above it. Wet clothing insulates less.
The research reason for clothing is cold (head-louse divergence dates
clothing to about 170 thousand years ago, Toups et al. 2011), so at the
warm Omo start clothing is expected to be rare until agents reach colder
places or nights. That is a result, not a failure.

Carrying: hands hold two pieces; a piece with a hollow (later a skin bag,
a basket from fibres) holds others, so the load limit follows the body,
not an inventory size.

Clothing also answers the mind-v1 open question A: worn pieces have
colour and shape that others see, so the owner's "red dot" convention
becomes possible once ochre and hide exist.

## 11. Fire (later step, outline only)

Fire is a combustion module on pieces and patch fuel: fuel moisture,
density and size; ignition by lightning (and later lava), by friction
(`Rub` with enough power on a dry wood pair) or by sparks (flint on
pyrite). It emits heat (felt temperature of those near), light and smoke
into the signal grid that sight already reads, cooks food, hardens wood
and clay, heat-treats stone (section 4). It is a separate PR series after
building, because it needs fuel dynamics and the hazard of spreading.

## 12. Discovery, skill and imitation in the mind

### 12.1 What the mind gets from the core

- Pieces in sight with their visible features: size, colour, gloss, edge
  presence and approximate angle up close, held by whom. Touch gives
  sharpness and weight when held (senses plan, «Осязание»).
- Outcomes of its own actions: a new piece, a change in a piece, food
  obtained, a change in felt temperature or wetness.
- Acts of others in sight: actor (as a percept, see mind v1 6.4), action
  kind, the pieces involved as visible features, and the visible outcome.
  Precision falls with distance like the rest of sight. The intended
  motor parameters (angle, force) are never given; only what the eye could
  estimate, with error.

### 12.2 Learning from one's own trials

An *affordance memory* per agent: for an action kind and a coarse feature
key of the pieces involved (substance as perceived, size class, edge
presence), counts and mean of outcomes in the mind's common currency
(need reduction, comfort, effort). It is a contextual bandit over a small
discretised space; its value enters mind v1 valuation as one more source
next to the homeostatic and episodic ones.

Exploration is driven by curiosity measured as learning progress (Oudeyer,
Kaplan & Hafner 2007): pieces and actions whose outcomes are still
changing attract play when needs are low. Juveniles get more play by the
mind-v1 developmental parameters, not by a rule about tools.

### 12.3 Skill

Motor precision per action kind (the error of the landed EPA and PD, of
the cut path, of placement) improves with practice. Practice curves are
often fitted with a power law (Newell & Rosenbloom 1981), though for single
learners an exponential can fit better (Heathcote, Brown & Mewhort 2000);
the form is a module choice and the parameters are registry numbers.
Precision falls back without practice.

### 12.4 Learning from others

Watching an act with a visible outcome updates the watcher's affordance
memory for that action and feature key (emulation: the result is copied)
and, with a separate capacity, the watcher's motor targets toward the
observed ones (imitation: the movement is copied, with perceptual error).
Who is watched and how much is trusted are learned biases with innate
priors set per agent: success, age or prestige, kinship, conformity.
These are the strategies compared in the social-learning-strategies
tournament, where copying paid in a wide range of conditions and
population culture changed sharply once the share of social learning
passed about 0.7 (Rendell et al. 2010; 2011).

In transmission chains of modern people learning Oldowan knapping,
imitation and emulation gave little gain over reverse engineering, while
teaching, especially with language, improved results and slowed the
decline along the chain (Morgan et al. 2015). Our agents have no language
yet, so the expected result is slow spread and frequent loss. Teaching
appears only if the mind finds that showing pays (mind v1 social layer);
it is not added.

### 12.5 Loss

Knowledge is in heads only. When everyone who knew a technique dies or
stops practising, it is gone. In a small group skills should be lost more
often (Henrich 2004); if they never are, the model is missing something.

## 13. What counts as an invention, and how it is recorded

The core does not decide what is an invention. The runtime records, per
world:

- the first piece of each new *outcome class*: a cluster in the feature
  space of pieces (substance family, edge, point, composite, size) or of
  sites (roof, walls);
- the first use that changes a world rule's outcome (more food per tick
  from roots with a held piece; a night with rain under cover);
- for each agent, the first time it does either, with the cause: own trial
  (with the trial count), or watched whom, when.

These go into the decision log (#63) and the Chronicle. The classification
of outcome classes is an observer module; its labels ("flake with a
cutting edge", "lean-to") are shown to people and never to agents.

## 14. Experimental controls

Registry parameters and per-agent capacities (mind v1 7.3 style):

- `matter.*`: every substance number (with its source shown), stock
  densities, decay rates, the EPA–PD fit, cut and break rules.
- `body.grip_g`, `body.load_g`, `body.strike_energy`: from body size and
  genes.
- `mind.cap.manipulate`, `mind.cap.emulate`, `mind.cap.imitate`,
  `mind.cap.place`: on or off per agent.
- `mind.copy_bias.{success,prestige,kin,conformity}`, `mind.play`,
  `mind.skill_rate`, `mind.skill_decay`.

Example experiments: everyone without imitation versus everyone with it;
one innovator (high play) in a group of non-players; a group of 5 versus
50 for loss of techniques; flint-rich start versus basalt-only start.

## 15. Lab measurements against published experiments

Each physics step ships with a lab audit that runs the rule on its own
(no agents) and prints the comparison:

| Audit | Published reference | Pass condition |
| --- | --- | --- |
| `knap-epa-pd` | Li et al. 2023 synthesis: flake mass rises with EPA and PD; shape with EPA | direction and rank order hold over a grid of EPA × PD; feather/hinge/overshoot EPA means within the reported scatter |
| `knap-material` | Nickel & Schmidt 2022: heat-treated flint needs less force | needed force falls with toughness |
| `knap-raw-material` | Shea 2008: chert preferred where available | tool-quality flakes per strike higher for chert than coarse basalt |
| `cut-edge-angle` | Key et al. 2016: flat to about 70°, sharp rise above | the curve has that shape |
| `shelter-wind` | Fowler et al. 2023: indoor 0.4 m/s at 10.1 m/s outside | ratio of the same order for a closed site |
| `chain-transmission` | Morgan et al. 2015: imitation ≈ reverse engineering | with agents: flakes per strike along a chain of learners |
| `small-group-loss` | Henrich 2004 | loss happens more often in smaller groups |

As with the rest of the world: an audit that disagrees is recorded with
its suspected cause; numbers are not tuned to pass.

## 16. How it is shown in the interface

The page shows only what is in the core (plan of 6 December, «Как всё
изображать»), in the research interface style (#68):

- **On the map.** Pieces on the ground drawn from their substance colour
  and texture and their shape silhouette, at the zoom where they make
  sense; held pieces in the agent's hand; worn pieces on the body; sites
  drawn from their occupied lattice (each placed piece visible, decay as
  fading and gaps), so a new kind of structure gets a picture without new
  art. Knapping debris accumulates where agents work: a site of stone
  working is visible as a scatter.
- **Agent dossier.** What it holds and wears; its techniques with counts,
  success and from whom learned (own trial, or watched whom), skill per
  action kind.
- **Discoveries tab.** A timeline and a tree: each first-in-world outcome,
  who made it, how (trial count or copy), and the edges "learned from"
  between agents. Lost techniques are marked with when the last
  practitioner died or stopped.
- **Piece inspector.** Substance with its source, mass, dimensions,
  edges and angles, how it was made (from which pieces by which actions),
  wear. The observer label is shown in italics with "observer's
  classification".
- **Site inspector.** Lattice cut-away, roof and wall cover, who sleeps
  there, age and decay.
- **Lab tables** for the audits of section 15.

## 17. Determinism, storage and speed

- All random draws are keyed (seed, tick, agent, action, piece), as now.
- Pieces and sites are entity stores in ascending id order; the WAL
  records actions, the checkpoint stores pieces and sites. Format bump per
  step that adds state.
- Store size grows with touched matter only. Knapping produces many small
  pieces: debris below a size threshold merges into a per-site debris
  count with a size histogram, as an archaeologist would count it.
- Speed: the actions are local and rare compared with movement; the
  budget of 2 100 ticks/s at 60 agents (decision 6) is measured in each
  PR.

## 18. Implementation order (pull requests)

Each PR is small, against `main`, with tests, determinism and checkpoint
checks, and a lab table.

1. **Design** (this document).
2. **Substances table**: `packs/base/substances.json` with sources,
   loader and validation in `genesis-pack`, registry entries, a lab page
   listing every number with its source. No rule change.
3. **Pieces and stocks**: piece store, patch stocks from the ground pack
   and plants, `Pick`, `Drop`, hands and load, pieces in `Observation`,
   format bump. Brain v0 never picks anything, so old worlds behave the
   same.
4. **Strike, cut, break, bind** with the audits `knap-*`, `cut-edge-angle`;
   held pieces in digging and cracking food (8.5).
5. **Place and sites**: lattice, support, derived cover, shelter terms in
   felt temperature and wetting; audit `shelter-wind`.
6. **Mind**: affordance memory, curiosity by learning progress, skill,
   emulation and imitation, act percepts in `Observation`; experiments
   `chain-transmission`, `small-group-loss`; discoveries in the decision
   log. Built as a module that mind v1 calls (section 19).
7. **Interface**: map drawing, dossier, Discoveries tab, inspectors.
8. **Clothing**, then **fire** as their own series.

Steps 2–5 change only the core and the pack, so they can go in parallel
with mind v1 steps 1–4.

## 19. Coordination with mind v1 (#65, #76)

- The core actions of section 7 are shared with mind v1's acts toward
  others: one `Strike` with a target that may be a piece, a plant, an
  animal or an agent; `Give`/`Take` move any held piece.
- The affordance memory, skill and social learning of section 12 live in
  `crates/genesis-brain/src/craft/` as a self-contained module with one
  interface: options it proposes, outcome updates, observed-act updates.
  Mind v1 scores its options like any other. Brain v0 gets no crafting:
  until v1 step 1 exists the lab drives the module with a minimal test
  policy, used only in lab experiments.
- Act percepts in `Observation` use the same percept-without-id scheme as
  mind v1 step 5.
- Interface as built (step 6, first part): `CraftMind::candidates(obs,
  now)` gives `CraftOption { action, ticks, relief, progress, risk, cause }`;
  the mind calls `chose(obs, option)` for the option it takes and
  `observe(obs, prev_action, now)` each tick; `summary()` feeds the
  dossier. Tables only; genesis-nn may replace a table later.
- Second part (rules v13): handling acts and blows struck are kept in the
  core (`act.rs`), others' acts are seen up close in `AgentObs.act`, the
  module imitates seen aims, and practice narrows the aiming error.

## 20. Questions to the owner and his decisions

The owner accepted all four proposals below on 7 December 2026.

1. **Start without a mind that can use tools.** Steps 2–5 make matter and
   physics real, but in worlds run by brain v0 nobody will pick anything up
   until the mind module (step 6) exists. Is it acceptable that the first
   PRs show results only in the lab and the piece inspector?
2. **Innate object play.** Should juveniles have a weak innate drive to
   handle objects (as in primates), in the innate package, switchable in
   the lab? Proposal: yes, a weak one.
3. **Observer labels.** Show human labels for pieces and sites ("scraper",
   "lean-to") in the interface, marked as the observer's classification?
   Proposal: yes, with a switch to hide them.
4. **Fire before clothing or after.** Proposal: building first (it uses
   today's rain and wind rules), then fire, then clothing, because at the
   Omo start nights are mild and fire changes more.

## 21. References

- Fowler, P., Del Ama Gonzalo, F., Newell, S., Poolman, J., Montero
  Burgos, M. J., & González Lezcano, R. A. (2023). Assessment of indoor
  air quality and comfort by comparing an energy simulation and actual data
  in Native American shelters. *Frontiers in Built Environment* 9:1202965.
  https://doi.org/10.3389/fbuil.2023.1202965
- Heathcote, A., Brown, S., & Mewhort, D. J. K. (2000). The power law
  repealed: the case for an exponential law of practice. *Psychonomic
  Bulletin & Review* 7(2):185–207.
- Henrich, J. (2004). Demography and cultural evolution: how adaptive
  cultural processes can produce maladaptive losses — the Tasmanian case.
  *American Antiquity* 69(2):197–214.
- Key, A. J. M., Proffitt, T., Stefani, E., & Lycett, S. J. (2016).
  Looking at handaxes from another angle: assessing the ergonomic and
  functional importance of edge form in Acheulean bifaces. *Journal of
  Anthropological Archaeology* 44:43–55.
- Li, L., Lin, S. C., McPherron, S. P., Abdolahzadeh, A., Chan, A.,
  Dogandžić, T., Iovita, R., Leader, G. M., Magnani, M., Rezek, Z., &
  Dibble, H. L. (2023). A synthesis of the Dibble et al. controlled
  experiments into the mechanics of lithic production. *Journal of
  Archaeological Method and Theory* 30.
  https://doi.org/10.1007/s10816-022-09586-2
- Mazur, J. E., & Hastie, R. (1978). Learning as accumulation: a
  reexamination of the learning curve. *Psychological Bulletin*
  85(6):1256–1274. https://doi.org/10.1037/0033-2909.85.6.1256
- Morgan, T. J. H., Uomini, N. T., Rendell, L. E., Chouinard-Thuly, L.,
  Street, S. E., Lewis, H. M., Cross, C. P., Evans, C., Kearney, R., de la
  Torre, I., Whiten, A., & Laland, K. N. (2015). Experimental evidence for
  the co-evolution of hominin tool-making teaching and language. *Nature
  Communications* 6:6029. https://doi.org/10.1038/ncomms7029
- Newell, A., & Rosenbloom, P. S. (1981). Mechanisms of skill acquisition
  and the law of practice. In J. R. Anderson (Ed.), *Cognitive skills and
  their acquisition* (pp. 1–55). Erlbaum.
- Nickel, K. G., & Schmidt, P. (2022). Knapping force as a function of
  stone heat treatment. *PLOS ONE* 17(12):e0278643.
  https://doi.org/10.1371/journal.pone.0278643
- Oudeyer, P.-Y., Kaplan, F., & Hafner, V. V. (2007). Intrinsic motivation
  systems for autonomous mental development. *IEEE Transactions on
  Evolutionary Computation* 11(2):265–286.
- Rendell, L., Boyd, R., Cownden, D., Enquist, M., Eriksson, K., Feldman,
  M. W., Fogarty, L., Ghirlanda, S., Lillicrap, T., & Laland, K. N.
  (2010). Why copy others? Insights from the social learning strategies
  tournament. *Science* 328:208–213.
- Rendell, L., Boyd, R., Enquist, M., Feldman, M. W., Fogarty, L., &
  Laland, K. N. (2011). How copying affects the amount, evenness and
  persistence of cultural knowledge: insights from the social learning
  strategies tournament. *Phil. Trans. R. Soc. B* 366:1118–1128.
  https://doi.org/10.1098/rstb.2010.0376
- Shea, J. J. (2008). The Middle Stone Age archaeology of the Lower Omo
  Valley Kibish Formation: excavations, lithic assemblages, and inferred
  patterns of early *Homo sapiens* behavior. *Journal of Human Evolution*
  55(3):448–485 (as used in `docs/research/02-climate-land-rocks.md`).
- Toups, M. A., Kitchen, A., Light, J. E., & Reed, D. L. (2011). Origin of
  clothing lice indicates early clothing use by anatomically modern humans
  in Africa. *Molecular Biology and Evolution* 28(1):29–32.

Values marked as analogues or assumptions above (obsidian toughness from
soda-lime glass, sleeping area per person, binder shrinkage, foraging
returns with digging sticks) are verified and cited in the PR that first
uses them.
