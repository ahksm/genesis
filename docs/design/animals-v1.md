# Animals v1: living animals in the lower Omo world

Status: design accepted by the owner (2026-12-09, issue #35, «Планета»,
stage 4). Step 1 is implemented (see `docs/earth-lower-omo.md`, «Animals of
the world»); step 2 runs in the lab (`genesis lab fauna`, «Animal
populations over the seasons»); the first part of step 3, the counts far
away in worlds made with `--animals`, is in the core («Animals in the
world»); groups near people and steps 4–8 are not. Numbers and sources come from
[`docs/research/03-animals.md`](../research/03-animals.md) (cited there by
number as `R3 [n]`) and from the catalogue
`packs/earth-lower-omo/fauna.json` (PHYLACINE 1.2.1, CC0), unless a source
is named here.

## Contents

1. Summary
2. What exists now
3. Principles
4. Scope of v1
5. Two levels: counts far away, groups near people
6. How many animals: capacity and the split between species
7. Seasons and the sleeping cells
8. A group near people: body, day, food and water
9. Senses both ways
10. Flight, approach and habituation
11. Predation among animals, carcasses and scavengers
12. Contact with people: danger and hunting
13. Explainability, determinism and cost
14. Boundaries with the other work
15. Implementation order
16. Open questions
17. References

## 1. Summary

The world gets real animals of the lower Omo. Far from people an animal
population is a number per species on a cell of about 1 km, changed once
per season by births, deaths and movement towards green grass. Near people
the number is unfolded into real groups (a herd of 40 tiang, a lion pride,
a lone leopard) that walk, graze, drink, rest, run and hunt on the 75 m
patches, and are folded back into the number when people leave.

Animals are part of the world, like weather and plants. They act by
per-species models taken from behavioural ecology (when to feed, when to
rest, when to run from a threat, which prey to chase), with every number
a pack parameter and a source. Agents are told nothing about them (mode
C): they see, hear and smell bodies of a size and a shape, and they learn
what a body does from what happens. Danger is not a death rate: it is the
outcome of each encounter, computed from bodies, distances, light and
what each side does. The rates in research section 5 are a record to
compare with, not a target.

## 2. What exists now

- The catalogue: 213 living mammals whose present-natural range touches
  the region, 76 of them of 1 kg or more, each with mass, diet, the 16
  PHYLACINE cells it lives in and an expected density (Damuth 1981, scaled
  so that large ungulates sum to the Fritz & Duncan 1994 capacity for
  350 mm of rain on medium soils, 1 616 kg/km²). Shown in the page's
  Species tab; no animal lives in the world.
- Hooks in the core: `SoundKind::Call` (obs.rs), the odour kind `animal`
  in the signal grid (signal/params.rs), the substance family `Animal`
  (matter.rs) and edges that cut animal matter (work.rs).
- Senses of agents: sight with line of sight and Johnson criteria for
  detection, recognition and identification by size and distance
  (sight.rs); hearing on the signal grid (hearing.rs); odours spread by
  wind on a 75 m grid (signal/).
- Injuries with severity, bleeding and wound infection (health.rs), and
  the cause record for deaths.
- The material culture design (#36) gives one core `Strike` on any
  target, «later an animal», and remains (bone, hide) as substances.

## 3. Principles

1. **Conditions, not scenarios.** No rule says «a lion attacks a sleeping
   person» or «a crocodile takes someone at the water's edge». A lion
   chooses prey by what it can see, smell and catch; a crocodile ambushes
   any body of a suitable size that comes into the water where it lies.
   Whether that body is a person follows from where people go.
2. **Mode C.** No agent is told what an animal is, which one is dangerous,
   which is meat, where they drink or when they come back. The observation
   carries what the senses give: a moving shape of some size, a call, an
   odour of `animal` (later per species, see 9).
3. **Causes over tuning.** When an outcome differs from the field records
   (attack rates, flight distances, densities) the cause is looked for and
   written down; constants are not bent until numbers fit a band.
4. **Data and modules.** Every number is in the pack with its source; the
   animal model sits behind one interface so that a finer model (single
   animals everywhere, learned animal minds, agent-based herds) can
   replace it for one species or one region.
5. **Integers and exact replay.** As in the rest of the core: no floats,
   draws from named streams keyed by group and tick.

## 4. Scope of v1

| In v1 | Later |
| --- | --- |
| Terrestrial mammals of 1 kg or more in the catalogue (76 species), as counts and groups | Mammals under 1 kg as counts that only feed predators and fill the odour field (v2) |
| Nile crocodile and hippo at the water, by hand from research (crocodile is not in PHYLACINE) | Snakes with a venom model in health (needs #37) |
| Grazing and browsing take plant food from the same patches agents gather from | Seed dispersal and plant damage feeding back on plant growth |
| Carcasses: meat, bone, hide, fat as substances that spoil | Tsetse, mosquitoes and bees (research 03 §7) |
| Agents can strike an animal (#36 `Strike`) and be struck | Birds (key species by hand), fish as groups, domestication (#57) |

## 5. Two levels: counts far away, groups near people

Research 03 §6 and question 5 propose, and this design keeps, two levels
(the multi-scale principle of the engine design):

**Sleeping level.** For every visited chunk the world keeps, per 1 km cell
(about 13 × 13 patches; exactly 16 × 16 patches = 1.2 km so that a cell is
a quarter of a 64-patch tile), a count per species and age class: young,
subadult, adult female, adult male. Unvisited land has no stored animals:
its counts are computed from the pack when first needed (lazy world, as
for plants). Only changes are stored.

**Awake level.** Within a wake radius of any agent (proposed 3 km, about
twice the sight range of a standing adult over open ground for an
elephant-sized body; a pack parameter) the counts of each cell are
unfolded into groups. A group is one entity:

    Group { species, members: [count per age-sex class], pos (patch + offset),
            heading, spread_dm, activity, condition_permille, alarm,
            memory: [recent encounters], born_tick }

Group sizes are drawn from the species' group-size distribution (PanTHERIA
mean, Urban & Brown's Omo herd sizes, R3 §1–2). When no agent has been
within the radius for a day, groups fold back into their cell's counts
(members added, the group removed), so nothing is lost or invented.
Folding and unfolding conserve every animal; a test checks it.

Why groups and not single animals: a herd moves, grazes and flees as a
whole on the scale of 75 m patches; single animals near people would cost
tens of thousands of entities per band for no observable difference. A
group of one is a single animal (leopard, old buffalo bull); a group can
split (a calf left behind, a wounded animal) and then each part is its own
group.

## 6. How many animals: capacity and the split between species

At pack build time, per 1 km cell:

1. **Herbivore capacity** from rain and soil (Fritz & Duncan 1994, R3 §4):
   `log Bt = a · log P − b` with the three soil classes. The soil class
   comes from the rock map (research 02, GLiM) once available; until then
   medium for the Omo plains and rich on the volcanic rocks by Turkana
   (research question 7, option a), marked as an estimate. Rain P is the
   region's climate table now; per-place rain (CHELSA) when reachable.
2. **Who may live there**: the PHYLACINE present-natural range of the
   species (a 96.5 km mask: «possible», not «present») × a habitat fit of
   the cell from land cover, distance to water, slope and altitude. The
   fit uses traits we have: grazer or browser (diet), water dependence (by
   species from R3 §1, where known; otherwise from body mass and diet,
   marked as an estimate), terrain (klipspringer and hyrax on rocks, hippo
   in water).
3. **Split**: starting density of each species by Damuth's mass law, times
   fit, normalised so that the sum of herbivore biomass equals the
   cell's capacity. Where TetraDENSITY counts from the Omo exist
   (tiang 1.04/km², eland 0.66, buffalo 0.19–0.25, R3 §1) they are shown
   beside the model numbers in the Species tab as a check; they are of an
   already depleted fauna and are not used to set numbers (licence of the
   TetraDENSITY file not yet read; research question 4).
4. **Predators** from the prey that each eats (Carbone & Gittleman 2002:
   about 90 kg of a carnivore per 10 000 kg of its prey), the total of
   the five large carnivores held to Hatton et al. 2015
   (`y = 0.094 · x^0.73`) as a check, not a cap.

What the numbers give for the start window (350 mm, medium soils): about
1.6 t of large herbivores per km² and 4–5 lions per 100 km² (R3 §4
examples). These are the starting state; afterwards populations move with
the seasons and with what happens.

## 7. Seasons and the sleeping cells

Once per season (proposed every 30 days; a parameter), for every stored
cell:

- **Births** by species from gestation, litter size and interbirth
  interval (PanTHERIA, R3 §2 table), timed to the species' birth season
  where known (most grazers calve in the rains), scaled by body condition
  of the cell's population.
- **Deaths**: age (longevity), food shortage when the population exceeds
  what the cell's plants gave this season (grass and browse from the
  plant layer, the same numbers agents gather from), and predation from
  the cell's predators by the prey-preference model of 11. Sinclair, Mduma
  & Brashares (2003) found that in the Serengeti ungulates under about
  150 kg are limited mainly by predators and larger ones mainly by food;
  this falls out of the model if predator preferences are right, and is a
  check on it.
- **Movement**: a share of each population moves to neighbouring cells
  with more green food and water. Urban & Brown (R3 §1) saw no regular
  migration at the Omo, but eland, zebra, elephant and hartebeest came
  after the rains and left as the grass dried, while tiang, oryx and
  Grant's gazelle stayed in the dry season. In the model the difference
  comes from diet and water dependence, not from a calendar per species.

People hunting or scaring animals in a cell change its counts (the dead
are removed; a frightened population shifts away), so a band that hunts
one valley for years thins it, as Tarakini et al. 2014 saw shyer impala
and kudu where they are hunted.

## 8. A group near people: body, day, food and water

Each awake group lives on the 1-minute tick of the world:

- **Activity cycle** per species from EltonTraits (diurnal, nocturnal,
  crepuscular, cathemeral; R3 §2) and heat: in the hot hours grazers rest
  in shade if there is any (shade already exists per plant species).
- **Moving**: daily distance scales with mass (exponent about 0.13 for
  herbivores and 0.44 for carnivores, Carbone et al. 2005; 0.25 in Garland
  1983, R3 §4); walking speed with mass (Rowcliffe et al. 2016). Absolute
  kilometres per species were not found in open sources (R3 §6 rule 11),
  so the constant is set from the few species with known day ranges and
  marked.
- **Food**: grazers take grass, browsers leaves, frugivores fruit from the
  plants of the patch, with intake from body mass (dry-matter intake
  about 2–3 % of body mass a day for ruminants; source to be fixed when
  implementing). This is the same food agents gather: a herd that passed
  leaves less for people, and fruit a baboon troop took is gone.
- **Water**: water-dependent species go to water once a day (or at night
  in the dry season), which makes the river banks a meeting place of
  grazers, predators and people. Water dependence by species is data.
- **Condition** of the group rises with food and water and falls with
  hunger, wounds and running; it sets birth rate, running speed and
  willingness to stand and fight.

## 9. Senses both ways

**Agents perceive animals** with the senses they already have:

- Sight: an animal is a body with a height, a length and a colour pattern;
  the Johnson criteria in sight.rs already say from which distance a body
  of that size is detected, recognised (its kind of shape) or identified
  (this particular kind of animal). A herd of zebra is seen from far
  away; a lion lying in grass, not moving, is caught only at
  recognition range, and later than a standing one (posture height).
  The observation carries shape features (height, length, leg/neck/horn
  outline class, coat pattern class, group count), never a species name.
- Hearing: calls (`SoundKind::Call`), hooves (`Steps`), with source levels
  per species from literature (lion roar heard up to about 8 km is the
  standard figure; to be sourced when implementing).
- Smell: the `animal` odour on the signal grid; v1 adds odour per species
  group (bovid, felid, canid, carrion) so that agents can learn that one
  smell means danger, as people do. Carrion odour is strong and carries
  far, which is how scavengers (and people) find kills.

**Animals perceive agents** through the same physics with species
parameters: eye height and acuity class, hearing, and smell. Many
ungulates and carnivores smell far better than people, so wind direction
matters: a band coming downwind is noticed later. Agents are bodies with
a height (a child is small), a posture (lying or sitting people look
smaller and do not look like a standing threat), a group size and sounds
(voices). Zanette et al. (2023) found that most savanna mammals at
waterholes in Kruger fled more from recorded human voices than from lion
growls; in this model that is not set by hand but should come from the
group's encounter memory (10) where people hunt.

## 10. Flight, approach and habituation

Flight is the economic model of Ydenberg & Dill (1986): an animal runs
when the expected cost of staying (risk of being caught, from the
approacher's size, speed, distance, direction and the animal's own
experience) exceeds the cost of leaving (food and rest lost, energy of
running). Stankowich & Blumstein (2005) reviewed flight decisions across
species: distance grows with the approacher's speed, directness and
group size, with the animal's body size and with past hunting. The model
uses those factors; its constants are fitted so that a lone person
walking straight at a medium antelope makes it leave at 55–70 m (impala,
Flølo et al. 2021, R3 §6), and the chance of fleeing falls by 0.4–2 % per
metre of distance (Yamashita et al. 2018). Other species follow from body
size and the same factors, which is a prediction to check, not a fit.

**Habituation and sensitisation.** Each group keeps a short memory of
encounters with bodies of a kind (people, lions, …): neutral ones lower
its alarm next time, harmful ones (a member killed or wounded) raise it.
Folded into the cell, the memory becomes the cell's shyness, which decays
over years. This gives shy animals where people hunt and tame ones where
they never do, without a rule about people.

**Standing ground.** Large or armed animals (buffalo, elephant cows with
calves, hippo on land between a person and the water) do not run from a
small threat: their cost of staying is low and the threat is high to the
young. They charge. The charge is a move with a contact outcome (12), not
an attack script.

## 11. Predation among animals, carcasses and scavengers

**Choice of prey.** Predators choose by profitability: the food in the
prey over the expected time and risk of the chase, as in optimal foraging
theory (Stephens & Krebs 1986). Hayward & Kerley (2005) found lions
prefer prey of 190–550 kg; Hayward et al. (2006), leopards 10–40 kg.
These preferences are a check that the model's profit and catch
probabilities are right; they are not entered as a list. A lone, small,
sleeping or slow body is easier to catch; a group that stands together is
harder. People are bodies like any other in this choice: a lone child
at night is easy prey, a band awake round a fire is not. The record of
Packer et al. (2005), more attacks where wild prey is scarce (R3 §5), is
what the model should reproduce for that reason, not because of a rule.

**The chase** is computed on the patches: speeds and endurance by species
(sprint for cats, endurance for wild dogs and hyenas), cover, light (most
large predators hunt at night and dusk), terrain. The outcome is a kill,
a wound, or an escape.

**Carcasses** are substances on a patch: meat, fat, marrow in bones, hide,
by body mass and known carcass composition (source to be fixed when
implementing), spoiling with heat (as plant food does now), giving off
carrion odour. Predators eat; hyenas, jackals and vultures (birds by hand,
later) come by smell and sight. Confrontational scavenging by people (taking
a kill from lions or hyenas) is known from the Hadza (O'Connell, Hawkes &
Blurton Jones 1988); here it is possible, never prompted: a kill is food
on the ground guarded by bodies that may or may not leave.

## 12. Contact with people: danger and hunting

**Contact is physics.** When a charging buffalo, a lion or a crocodile
reaches a person, the outcome is computed from the bodies (mass, speed,
weapon: horns, teeth, claws, tusks), the target's body and what the
person is doing (running, standing, holding something, in water), with a
draw from the injury stream. It produces an `Injury` with severity,
bleeding and infection risk, as falls do now, or death, with the animal
in the life record as the cause («killed by an animal it could not
name»; the page names the species for the observer).

**Where encounters happen** follows from where both sides are:

- Crocodile: lies in water and at the edge, ambushes bodies in water or
  at the edge. Research records who was taken and doing what (bathing
  31 %, fishing 22 %, washing and fetching water 18 %, wading 16 %;
  children 51 % of victims; 50–80 % die; R3 §5). The model does not use
  these shares: they are a check on it.
- Hippo: grazes on land at night, runs to water when disturbed; a person
  between it and the water is in its path.
- Elephant: cows with calves and bulls in musth charge at close range.
- Lion, leopard, hyena: hunt by 11. Treves & Naughton-Treves (1999)
  review when large carnivores take people.

**People hunting** uses what the material culture work gives: `Strike`
with a held object on a target within reach, later throwing. An animal
struck takes a wound by the same contact physics; a wounded animal runs,
slows, or turns. Tracking it is possible because it leaves odour and
(later) blood trails. Nothing tells an agent that animals are food: an
agent can find that the meat of a carcass stills hunger by tasting it,
as with plants. Cooking and its effects wait for fire (#36).

**Expected rates** from research (lions in Tanzania, crocodiles in South
Africa and Mozambique) come from populations of millions in farmed land
and are not comparable to 10–60 foragers on the Omo. The lab records
encounters per agent-year by species and cause chain, and these are
compared with the field rates as a record (owner principle of
2026-11-28).

## 13. Explainability, determinism and cost

- **Cause records.** Every animal action that touches an agent (fled,
  charged, struck, took) carries a cause from the animal model («ran:
  risk 0.62 > cost 0.31; approacher 40 m, direct, upwind»), shown in the
  agent's dossier and the event log. The agent's own reaction is the
  mind's business and has the mind's cause.
- **Determinism.** Integer arithmetic; draws from a `Subsystem::Fauna`
  stream keyed by group id and tick; groups processed in id order. The
  golden hash of worlds without animals does not change; worlds with
  animals bump `RULES_VERSION`.
- **Cost.** At 1.6 t/km² of large herbivores, a 3 km wake radius holds
  about 28 km² and 45 t of animals: roughly 150–300 large animals in 20–40
  groups plus a few predators. A group step is cheaper than an agent step,
  so the expected cost is below that of 10 agents. Folding and the
  seasonal update of sleeping cells run once per day and per season. The
  speed floor of the mind work (2 100 ticks/s at 60 agents) is kept.
- **Lab.** Indicators: animals per km² by species and season,
  encounters with people by species and outcome, flight distances
  measured in the world, kills by predators by prey species and mass,
  share of food from animals in the agents' diet. Experiment switches:
  animals on/off, danger off (animals never strike), per-species removal.

## 14. Boundaries with the other work

- **Mind v1** (`docs/design/mind-v1.md`, #85) owns everything about how
  an agent feels about and learns from animals: neophobia toward an
  unfamiliar kind of body (6.5), fear learned from harm, social learning
  of fear from displays (step 7), and what an agent decides to do. This
  design gives it stimuli: animal percepts with features (9) and events
  (charged, struck, a person killed nearby). Mind v1 step 5 introduces
  feature-based percepts of persons; animal percepts use the same form.
- **Brain v0** has no fear of anything. In a v0 world with animals,
  agents would walk into lions and crocodiles because v0 cannot learn
  danger, and the result would say nothing about the world. So animals
  are a world option (`genesis new --animals`), off by default, until mind
  v1 step 4 (affect and neophobia) is merged; v0 worlds with animals can
  still be run as an experiment.
- **Material culture** (#36, `docs/design/material-culture.md`) owns
  `Strike`, held objects, and substances; this design adds animal bodies
  as targets and carcass substances (meat, fat, marrow, hide, bone) to
  the substances table.
- **Senses** (#53) owns the sense models; this design adds animal bodies
  as sources (size, shape, calls, odours) and animals as perceivers with
  their own parameters.

## 15. Implementation order

Each step is a separate PR, small enough to review, with tests and a lab
run.

| Step | Content | Depends on |
| --- | --- | --- |
| 1 | Fauna in the pack: species parameters (body, diet, water need, activity, group sizes, reproduction) with sources; counts per 1.2 km cell from capacity and fit (6); page layer «animals per km²» and live counts in the Species tab. No world change | this design |
| 2 | Sleeping cells: seasonal births, deaths, movement (7); counts stored as changes; lab indicator of populations over 30 years without people | 1 |
| 3 | Awake groups: unfold and fold, activity, movement, food from the plant layer, water (8); groups drawn on the map and in the dossier; `--animals` option | 2 |
| 4 | Senses both ways: animal bodies in sight, calls and per-group odours; animals detect agents (9) | 3, #53 parts in main |
| 5 | Flight, habituation, standing ground (10) | 4 |
| 6 | Predation among animals, chases, carcasses, scavengers (11) | 5, carcass substances from #36 |
| 7 | Contact with people: charges and attacks with injury physics; `Strike` on animals; hunting possible (12) | 6, #36 `Strike`, mind v1 step 4 for v1 worlds |
| 8 | Crocodile and hippo by hand; lab comparison with the field records of R3 §5–6 | 7 |

## 16. Open questions

1. **Groups or single animals near people.** This design unfolds counts
   into groups (5). Single animals everywhere near people would let each
   zebra have its own life record, at many times the cost. Groups are
   proposed.
2. **How animals decide.** Proposed: per-species models from behavioural
   ecology (economic flight, optimal foraging, prey choice) with a small
   memory per group, not learned minds like the agents'. Animal minds of
   the mind-v1 kind could replace them later for one species.
3. **Animals off until mind v1 can learn fear** (14). Proposed: off by
   default until mind v1 step 4 is merged; on as an experiment.
4. **Crocodile in v1.** It is the animal that kills most people in Africa
   (R3 §5) and lives where the band starts. Proposed: in v1, by hand from
   research, since PHYLACINE has only mammals.

## 17. References

Items numbered `R3 [n]` are in `docs/research/03-animals.md` with full
citations. Others:

- Carbone, C. & Gittleman, J. L. (2002). A common rule for the scaling of
  carnivore density. *Science* 295, 2273–2276.
- Damuth, J. (1981). Population density and body size in mammals.
  *Nature* 290, 699–700.
- Faurby, S. et al. (2018). PHYLACINE 1.2: The Phylogenetic Atlas of
  Mammal Macroecology. *Ecology* 99, 2626.
- Fritz, H. & Duncan, P. (1994). On the carrying capacity for large
  ungulates of African savanna ecosystems. *Proc. R. Soc. B* 256, 77–82.
- Hatton, I. A. et al. (2015). The predator-prey power law: biomass
  scaling across terrestrial and aquatic biomes. *Science* 349, aac6284.
- Hayward, M. W. & Kerley, G. I. H. (2005). Prey preferences of the lion
  (*Panthera leo*). *Journal of Zoology* 267, 309–322.
- Hayward, M. W. et al. (2006). Prey preferences of the leopard
  (*Panthera pardus*). *Journal of Zoology* 270, 298–313.
- O'Connell, J. F., Hawkes, K. & Blurton Jones, N. (1988). Hadza
  scavenging: implications for Plio/Pleistocene hominid subsistence.
  *Current Anthropology* 29, 356–363.
- Packer, C. et al. (2005). Lion attacks on humans in Tanzania. *Nature*
  436, 927–928.
- Sinclair, A. R. E., Mduma, S. & Brashares, J. S. (2003). Patterns of
  predation in a diverse predator–prey system. *Nature* 425, 288–290.
- Stankowich, T. & Blumstein, D. T. (2005). Fear in animals: a
  meta-analysis and review of risk assessment. *Proc. R. Soc. B* 272,
  2627–2634.
- Stephens, D. W. & Krebs, J. R. (1986). *Foraging Theory*. Princeton
  University Press.
- Treves, A. & Naughton-Treves, L. (1999). Risk and opportunity for
  humans coexisting with large carnivores. *Journal of Human Evolution*
  36, 275–282.
- Ydenberg, R. C. & Dill, L. M. (1986). The economics of fleeing from
  predators. *Advances in the Study of Behavior* 16, 229–249.
- Zanette, L. Y. et al. (2023). Fear of the human «super predator»
  pervades the South African savanna. *Current Biology* 33, 4689–4696.
