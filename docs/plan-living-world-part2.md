# «Живой мир», часть 2 — Тело и здоровье (engineering spec)

Read first: `docs/plan-living-world.md` (the whole milestone; sections 0 and 1 are binding: determinism, mode C, catalog/data pack, rule systems, Russian text, versioning, performance, balance by measurement) and `docs/living-world.md` (what part 1 built). Part 1 is on branch living-1; part 2 is built on top of it (branch living-2).

Goal: agents can fall ill, get hurt, grow old and die of these causes; the world shows contagion, epidemics, recovery and immunity; agents learn from bad experiences (food and water aversion). Everything stays deterministic and data-driven so that mods can add diseases later.

## 1. Catalog: diseases (`packs/base/diseases.json`)

Integer-only fields, validated with Russian errors naming the file. A disease definition has:
- `id`, `name` (Russian), `kind`: `infection` | `poisoning` | `wound_infection`.
- Transmission (any subset): `contact` (‰ chance per tick for each susceptible agent within Chebyshev distance 1 of an infectious one; ×2 if both are asleep side by side, ×0.5 if the susceptible one is asleep alone… keep a small table), `water` (‰ per drinking tick from a stagnant cell), `food` (list of plant species ids that cause it, ‰ per unit eaten), `wound` (‰ per day while an injury is open and the agent is not resting on that day).
- `season` factor by month (‰, 1000 = normal) for contact transmission (cold season ×2–3 for respiratory illness).
- Timeline: `incubation` min/max (hours), `infectious_before_symptoms` (hours), `sick` min/max (days), `immunity` min/max (days; 0 = none).
- Symptoms while sick, scaled by severity 0..1000: extra energy use (‰ of awake use), hunger and thirst multipliers (‰), health loss per tick at full severity, chance to fail a step (‰), sight minus N cells, fever (core temperature offset in thousandths of °C, so body heat rules see it).
- Severity draw at onset: base range, plus frailty (age, hunger above 60 %, cold stress, other illness, injury) pushes it up; a healthy rested adult rarely dies of «простуда», a frail starving elder can die of «лихорадка».
Base pack diseases (tune numbers by measurement):
- «простуда» (infection, contact, cold months ×3, mild, 4–8 days, immunity 60–120 days).
- «лихорадка» (infection, contact, 7–14 days, serious: health loss and fever, immunity 1–3 years; rare introduction, see 3).
- «кишечная инфекция» (infection, water from stagnant cells and contact at low rate, thirst ×3, 3–6 days, immunity 20–40 days).
- «отравление» (poisoning, food: the new toxic plant species, onset in 1–3 hours, 1–2 days, no immunity, can kill only when the agent eats a lot while weak).
- «воспаление раны» (wound_infection, from open injuries, health loss until the wound heals, no immunity).

New plant species in `plants.json` (part 1 format): «ядовитые ягоды» (look-alike patches near berry bushes, summer–autumn, toxic) and «грибы» (autumn after rain, two species: «съедобные грибы» and «ядовитые грибы», appearing in the same places). Agents perceive each species as a distinct appearance (species id) and are NOT told which is toxic: they must learn (section 5).

## 2. Agent state and rules (genesis-core)

- New component `Health`: per disease at most one record `{ disease, stage: Incubating { infectious_at, onset_at } | Sick { since, until, severity } | Immune { until } }` (small sorted Vec), plus `injury: Option<Injury { severity, since, heals_at, infected: bool }>`. State format changes (bump FORMAT_VERSION, RULES_VERSION 3, golden hash updated deliberately).
- New rule system `genesis.health` (after metabolism): progresses stages, applies symptoms (through the same body variables, so metabolism/thermo see fever and extra needs), draws contagion (keyed RNG `Subsystem::Health`, new value appended; draw per (susceptible agent, tick) so the order of agents never matters), applies wound infection, heals injuries (faster while resting or asleep; slower when hungry), emits events.
- Injuries (`genesis.health` or a small `genesis.injury` system): a step down a steep drop (elevation difference ≥ N dm) in low light or while exhausted has a chance to injure; severity reduces step success and adds pain; heals in days to weeks. Part 4 adds attack injuries through the same component.
- Ageing (`genesis.lifecycle` system, new): `Life` gains the age at the start of the world for founders (founders are adults aged 16–35, drawn per agent; store a signed birth tick or an `age_at_spawn`), life stage function (infant < 3, child < 12, adolescent < 16, adult < 45, elder ≥ 45, used by parts 3 and 6), senescence from 45: maximum health declines slowly, immunity weakens (frailty), a Gompertz-like daily death hazard (integer table by age; median death of old age around 70–75 for agents that never starve or fall ill). Death of old age is its own cause.
- New `DeathCause` variants appended: `Illness`, `OldAge`, `Injury`. The specific disease is reachable through the cause chain (the `FellIll` event is the cause of the critical health / death) and through «Почему?» facts.
- New events appended (importance in brackets): `Infected { disease }` (1; invisible to agents, visible to the observer), `FellIll { disease, severity }` (2), `Recovered { disease }` (1), `Injured { severity }` (2), `WoundHealed` (1), `BecameElder` (1). `Died` keeps its shape.
- Observations: `malaise` (0..1000, interoception: how unwell the agent feels), `pain` (0..1000), `fever` (bool); `AgentObs` gains `visibly_ill` (coughing/limping/feverish look: true while sick with severity above a threshold or injured) and `life_stage`.
- Operator commands appended: `InfectAgent { agent, disease }` (starts incubation now; rejected if immune or already ill with it: new RejectReasons appended with Russian texts), `HealAgent { agent }` (ends all illnesses and injuries; leaves immunity as recovery would). genesis-access: new CommandKinds and features `console.infect_agent` (off in the public profile) and `console.heal_agent`.
- Introduction of infections: contact diseases need a first case. Rule: a small daily chance per world (catalog field `introduction` ‰ per day, seasonal) that one random awake agent catches it «from the environment»; recorded as a normal `Infected` event with no cause. This keeps diseases appearing without operator action and is deterministic.

## 3. Stats (runtime derived daily record, extend part 1's)

Per day: sick count by disease, new infections by disease, recoveries, injuries open, deaths by every cause (new ones included), mean and max age, elders count. `/v1/stats` exposes them (part 1 endpoint, extended; docs, OpenAPI, mock updated).

## 4. Brain (genesis-brain, bump version)

- Sickness behaviour: with malaise above a threshold the agent rests or sleeps more, stays near known water, explores less (innate; list it in the innate package).
- Pain: avoid walking much while injured (innate).
- One-trial taste aversion (Garcia effect, innate learning mechanism): if the agent falls ill with a food-borne or water-borne illness within N hours (catalog-independent brain constant, e.g. 12 h) after eating species X or drinking at place P, its learned value of X drops below "worth eating" for a long time, and P is remembered as bad water (avoided unless very thirsty). This is learning, not innate knowledge: the agent does not know X is toxic until it gets sick.
- Optional: mild avoidance of visibly ill others while healthy (innate disgust-like reflex; keep it weak; document it).
- Read-only summary for the view: learned aversions (species, places), whether the agent is avoiding someone.

## 5. View and page

- Agent card: «Здоровье» section: age and life stage («взрослый, 27 лет»), each illness with stage («скрытый период», «болеет, 3-й день из ~6», «иммунитет до 12 марта»), injury («рана, заживёт примерно через 5 дней», «рана воспалилась»), malaise and pain bars, learned aversions («не ест: ядовитые ягоды — после отравления 14 июня»).
- Map: sick agents get a small schematic mark (no faces), injured ones a limp mark; a «Болезни» layer that highlights infectious agents and recent infection links (who infected whom in the last N days, drawn as faint lines; only the observer sees this).
- «Статистика»: new chart «Болезни» (stacked area: sick by disease, plus new infections marks) and deaths by cause including the new causes; age chart (mean/max age, elders).
- «Летопись» tab (new, simple first version; part 6 polishes it): a readable list of notable world happenings derived from events and stats, newest first, grouped by season: first case of each disease, epidemic start/end (≥ 3 sick with the same disease at once / back to 0), deaths with cause and age, first elder, harsh weather streaks (heat waves, frosts, droughts when water cells fall below a threshold), famine (critical hunger share above a threshold). Server endpoint `/v1/chronicle?before=&limit=` (derived, rebuilt on load from the event and stats logs, bounded).
- Console: «Заразить агента» (disease picker) and «Вылечить агента» in the agent tab and console, with profile gating (403 type disabled-by-publication-profile).
- Russian texts with correct numeral agreement everywhere.

## 6. Acceptance (default climate, 10 adults, seeds 1/7/42, 5 sim years; plus a 60-year ageing run)

- Every base disease occurs at least once across the three seeds; at least one contagion chain of ≥ 3 agents (infected → infected → infected) in every seed.
- Illness and injury matter but do not wipe the group out: share of agent-days sick 2–15 %; at least 2 deaths of illness or injury across the three seeds; at least 4 of 10 alive after 5 years in every seed (no births yet).
- Aversion works: after an agent's food poisoning from species X, it eats ≥ 80 % less of X in the following 60 days than before (audit measures it); bad-water places are avoided.
- Ageing: a 60-year run without births (audit `--years 60`, operator food so nobody starves, diseases on) shows deaths of old age with median age at death 65–80.
- Everything from part 1 still holds (part 1 targets on seeds 1/7/42, possibly with different numbers; deaths from illness count towards "pressure").
- Performance ≥ 10 000 ticks/s with 10 agents; verify exact; resume across stages exact.
