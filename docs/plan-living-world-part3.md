# "Living world", part 3 — Life cycle (engineering spec)

Read first: `docs/plan-living-world.md` (sections 0 and 1 are binding: determinism, mode C, catalog/data pack, rule systems, Russian text, versioning, performance, balance by measurement), `docs/plan-living-world-part2.md` and `docs/living-world.md` (what parts 1 and 2 built). Part 3 is built on branch living-3, on top of living-2 (part 2).

Goal: the population can renew itself. Agents have a sex, mate by mutual choice, conceive, carry and give birth; infants depend on care (nursing, carrying, feeding); children grow up through life stages and inherit traits from both parents through a small diploid genome. Kinship is recorded and shown (family tree, life story). Two starting presets. Everything deterministic and data-driven so mods can change life-history numbers and genes later.

Wording rule for this part: mating and birth are shown in plain, neutral, non-graphic Russian (biology-textbook register): "A3 and A7 formed a pair", "A3 gave birth to a daughter, A14", "A3 is pregnant". No anatomy, no imagery; agents stay faceless tokens.

## 1. Catalog: life history and genes (`packs/base/life.json`)

Integer-only fields, validated with Russian errors naming the file. One object for the human species (the only species with agents for now):
- `sex_ratio_male` (‰ of births male, 500), `twins` (‰ of births, ~12).
- Stages (years): infant < 3, child < 12, adolescent < 16, adult < 45, elder ≥ 45 (part 2 already has these in code: move them into the pack and keep `LifeStage`).
- Fertility: female fertile from 16 to 45 by an integer table per age year (‰ relative fertility; peak 20–30, falling after 35, 0 from 45); male fertile from 16, slow decline after 50 (table). Conception chance per mating (‰) at peak, multiplied by both partners' fertility, nutrition (hunger above 60 % or health below 50 % cuts it hard), illness (sick: ×0.3) and the fertility gene.
- Pregnancy: `gestation_days` 270 ± `gestation_spread` 10; extra need while pregnant by trimester (‰ of hunger/thirst/energy use); miscarriage hazard per day (‰ × frailty: starvation, severe illness, injury).
- Birth: maternal death chance (‰) with frailty factors (age < 18 or > 40, sick, starving, twins), a «birth exhaustion» of energy and health for the mother; infant birth size.
- Lactation: while nursing, extra hunger/thirst for the mother (‰); lactational infertility: no conception while the youngest child is under `lactation_infertile_months` (default 18) and still nursed in the last day.
- Growth: body size by age (‰ of adult, table per year 0–20) used to scale needs (hunger, thirst, energy use, max health) and food eaten per bite; step success by age (infants 0, toddlers 1–3 slow, children slightly slower than adults).
  - As built (part 3 review): body size by age scales needs and max health, but not the bite — a child takes a whole bite like an adult (only the `size` gene changes a bite). A child still eats less food in total, because its hunger grows more slowly. Stated in `docs/living-world.md` ("Sex, stages and growth").
- Weaning: solid food can be eaten from 6 months; nursing alone covers needs fully until 6 months, partly until 2 years, not after 3.
- Genes: list of ~10 genes `{ id, name, effect, founder_mean, founder_spread, mutation_permille, mutation_step }`, alleles 0–1000, phenotype = mean of the two alleles. Genes and effects (effect strength in ‰ per 1000 of phenotype away from 500, so 500 = average):
  - `metabolism` — hunger and thirst rates ±15 %;
  - `size` — adult max health and food per bite ±10 %;
  - `sight` — ±1 cell at the extremes;
  - `immunity` — illness severity ±20 %;
  - `cold_tolerance` — comfort band shift ±1.5 °C;
  - `fertility` — conception chance ±30 %;
  - `longevity` — old-age hazard shifted ±6 years;
  - `curiosity`, `sociability`, `fearfulness` — temperament, read only by the brain (exploration, staying near others, avoiding danger; fearfulness matters fully in part 4).

## 2. Agent state and rules (genesis-core)

- `Life` gains `sex: Sex { Female, Male }`, `mother: Option<EntityId>`, `father: Option<EntityId>`, `generation` (founders 0, child = max(parents) + 1), and a `Genome` (Vec of allele pairs in catalog gene order). Founders: sex by preset, ages 16–35 as in part 2, alleles drawn from the founder distribution (keyed RNG, new `Subsystem` values appended).
- New component `Reproduction` (per agent, small): `pregnancy: Option<Pregnancy { father, conceived, due, twins }>`, `nursing: Vec<EntityId>` (sorted), `last_birth: Option<Tick>`, `carrying: Option<EntityId>` and `carried_by: Option<EntityId>`.
- New actions appended to `Action`:
  - `Mate(EntityId)`: both agents must choose `Mate` toward each other within a window of `mate_window` ticks (default 10) while within Chebyshev distance 1, both adults (≥ 16), opposite sex, awake, not carried. Success emits `Mated`. Conception is drawn once per successful mating (keyed draw per (female, tick)).
  - `Nurse(EntityId)`: a lactating female feeds an adjacent or carried infant/child under 3: lowers its hunger and thirst, costs her extra hunger/thirst. Lactation starts at birth and stops when no child under 3 has been nursed for `lactation_stop_days`.
  - `Feed(EntityId)`: an agent on a cell with food takes one bite's worth and gives it to an adjacent child aged 6 months–12 years (the child eats it as if it ate that species; the child's brain sees what species it ate, so food preferences can pass on by feeding).
  - `Carry(EntityId)` / `PutDown`: pick up an adjacent agent under 3 years (one at a time); the carried agent moves with the carrier, the carrier's step success drops slightly. Infants under 1 year cannot move by themselves; toddlers 1–3 move slowly.
- New rule system work in `genesis.lifecycle` (part 2 created it): pregnancy progress and miscarriage, births (new agents appear on the mother's cell, carried by her; sex, twins, genome by recombination: each gene takes one random allele from each parent, then mutation), maternal death at birth, growth (size table), stage transitions, lactation start/stop, weaning. Carrying moves in `genesis.actions`. Needs scaling by size in `genesis.metabolism`. Draws keyed by (agent, tick) so agent order never matters.
- Hard cap: no birth when 1000 agents are alive (same cap as `SpawnAgent`); the blocked birth is a miscarriage with a note in docs (practically unreachable).
- Deaths: `DeathCause` appends `Childbirth`. Infants who are not nursed die of hunger/thirst as usual; their "Why?" chain shows the mother's death or absence.
- Events appended (importance in brackets): `Mated { partner }` (1), `Conceived { father }` (1, observer only), `PregnancyNoticed` (1; around day 90, the first moment others could see it), `Born { mother, father, twin: bool }` (3; actor = the child; the mother's feed also shows it), `Miscarried` (2), `Weaned` (1), `BecameAdult` (1, at 16). Cause chains: `Born` ← `Conceived` ← `Mated`; `Died { Childbirth }` ← `Born`.
- Observations: own `sex`, `pregnant` (interoception from day ~60), `lactating`, `carrying`, `carried`; for each perceived agent `AgentObs` gains `sex`, `carried`, `distress` (an infant or child under 3 whose hunger, thirst or cold is above 50 % «cries»: perceivable within `cry_radius` cells even without line of sight), and `pregnant_visible` (after day 120). Kinship is NOT given by the core: the brain learns it (section 4).
- Operator commands appended: `SpawnAgent` gains optional `sex` and `age_years` (append new fields with serde defaults so the stored format stays readable, or a new `SpawnAgentV2`; pick the cleaner one and document it). New features in genesis-access only if a new command kind is added.
- Presets: `genesis new --preset group|pair` (default `group`). "Group" (preset id P3, comparison base): 10 adults, 5 women and 5 men, ages 16–35. "Founding pair" (preset id P1): one woman and one man aged 18–25, starting next to each other near water. Both use the same innate package for now (P1's extra innate knowledge comes with later milestones); it is listed in docs. The manifest records the preset. The public profile already allows P1 and P3.
- State format changes: bump FORMAT_VERSION, RULES_VERSION 4, golden hash updated deliberately with a comment; per-system versions bumped for every system whose outcome changes.

## 3. Stats (runtime derived daily record)

Per day: births (by sex, twins), miscarriages, maternal deaths, pregnant count, nursing mothers, infants/children/adolescents/adults/elders by sex (population pyramid by 5-year bands), max generation, deaths by age band and cause, mean age at first birth, mean interval between births. `/v1/stats` exposes them (docs, OpenAPI, mock updated). The audit tool gets part 3 targets (section 6) and `--preset group|pair`.

## 4. Brain (genesis-brain, bump version)

Innate package additions (list each in `docs/living-world.md`):
- **Mating drive**: adults whose needs are not pressing slowly gain an urge; when it is high they look for an adult of the opposite sex nearby and choose `Mate` toward one who is also close and calm. Partner preference is learned from experience: familiar agents (time spent near each other as adults) and agents seen healthy are preferred.
- **Familiarity from childhood (Westermarck-like)**: agents an agent grew up near before age 6 (time spent close) become strongly less attractive as partners. It is a preference, not a ban: if nobody else has been met for a long time, it fades.
- **Parental care drive**: a mother stays near her infant and toddler, carries an infant under 1 year, nurses when the child is in distress or has not nursed for a few hours, puts the child down to eat and drink. Any adult answers a nearby crying infant weakly (moves toward it); kin learned through co-residence answer strongly. Older children are fed when they are close and hungry-looking.
- **Child attachment**: infants and toddlers follow the agent that nursed or carried them most (learned from those events, not told); children up to ~8 stay near that agent and the group.
- **Learned kin**: the brain records who nursed it, whom it nursed, who carried it, who it grew up near; the view summary can show this memory.
- Children use the same brain with age limits (no mating, slower walking, more sleep) and learn food values from what they are fed and what they eat.
- Temperament genes set brain parameters (curiosity → exploration, sociability → staying near others and huddling, fearfulness → avoidance; small effects).
- Read-only summary for the view: partner preferences (top 3 with reason), learned kin, what the agent is doing for a child now.

## 5. View and page

- Agent card: sex and age ("woman, 27 years"; "girl, 4 years"; "infant, 3 months"), "Family": mother, father, partners, children, siblings (clickable links; dead relatives in grey with "died (m.)"/"died (f.)", never a cross or any other religious sign), generation; "Pregnant, about 5 months", "breastfeeding A14" in neutral wording; "Life history": a vertical timeline of the agent's key events (born, weaned, became adult, paired, children born, illnesses, injuries, death) derived from events, via a bounded endpoint `/v1/agents/{id}/story`.
- Family tree view: from the card, "Family tree" opens a panel with ancestors up to 2 generations and descendants down to 3 generations of the selected agent (schematic boxes with name, sex marker and years; click to select), plus founders' lineages for a small world.
- Map: infants drawn smaller and attached to the carrier; sex shown with a subtle, neutral shape difference of the token (no faces, no gender colour clichés like pink/blue); pregnant agents get a small schematic mark only in the observer view; an optional "Families" layer draws faint lines from children (under 12) to their mother.
- "Statistics": population pyramid (5-year bands by sex, current day and a slider or two dates), births and deaths per month, population over time with generations stacked, mean age at death.
- "Chronicle": first birth, first twins, first grandchild (third generation), mother died in childbirth, population record high, population halved, last founder died, the first child born to two world-born parents.
- Console: "Add agent" gets sex and age.
- Russian texts with correct numeral and gender agreement ("a daughter was born", "a son was born", "died (f.)"/"died (m.)").

## 6. Acceptance (default climate, diseases on, no operator help)

Preset "Group", seeds 1/7/42, 30 sim years each:
- Births ≥ 10 per seed; at least one third-generation birth in every seed where the population survives; population never extinct in at least 2 of 3 seeds; population at year 30 between 6 and 80 in every surviving seed (food and disease must regulate it; no unbounded growth).
- Infant mortality (death before age 1) 5–35 % of births across seeds; death before age 15: 15–55 %; maternal deaths 0.3–4 % of births across seeds; twins appear at most at 3 % of births; sex ratio at birth 40–60 % male across seeds.
- Mean interval between births of the same mother (when the previous child survived 2 years): 2–5 years; mean age at first birth 17–28.
- No mating between a parent and its own child; matings between siblings raised together are < 5 % of matings while an unrelated adult of the opposite sex is alive.
- Heredity: across all births, regression of child phenotype on mid-parent phenotype for `size` and `metabolism` has slope 0.3–0.9; the founders' variance is not lost (phenotype SD at year 30 ≥ 50 % of the founders').
- Care works: infants whose mother is alive at their first birthday survive the first year at least twice as often as infants whose mother died before it.

Preset "Founding pair", seeds 1/7/42, 30 sim years: at least 3 births in every seed; population above 2 at year 30 in at least 2 of 3 seeds.

Everything from parts 1 and 2 still holds on "Group" seeds 1/7/42 over 5 years (possibly with different numbers; their population-based targets count founders only where that is their meaning). Performance: ≥ 10 000 ticks/s with 10 agents, ≥ 3 000 ticks/s with 60 agents (`genesis bench --agents 60`); verify exact; resume across pregnancy and birth exact.
