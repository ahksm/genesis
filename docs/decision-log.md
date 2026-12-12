# Decision log

Every action an agent takes is decided by its brain. Since file format 7
the brain also says *why*: with each decision it returns a **cause
record**, and the runtime writes that record into the input log
(`input.wal`) next to the decision. An observer reads the reason back from
the record; nothing is guessed after the fact.

This page describes what is recorded, how it is stored, how to read it,
and what it does not tell. The API for it is in [`api-v1.md`](api-v1.md)
(`/v1/agents/{id}/decisions` and `/v1/agents/{id}/dossier`).

## What is recorded

For every decision of every agent on every tick, one cause:

| field | meaning |
|---|---|
| `rule` | the branch of the brain that returned the action (one of the 88 rules of brain v0, or one of the 15 options of mind v1, below) |
| `drive` | the need that drove it, with its level at that moment (optional) |
| `target` | the cell it walks to and where that place came from (optional) |
| `who` | another agent the rule went by: a child, a carer, a partner, someone it walks to or away from (optional) |
| `instead` | the plan a later rule overrode (optional) |

In Rust this is `genesis_brain::Cause` (`crates/genesis-brain/src/cause.rs`).
All of it is integers and enums; the enums are part of the stored format and
are only ever appended to.

**Drives** and their levels:

| `drive.kind` | level |
|---|---|
| `hunger`, `thirst` | whole % of the need's scale |
| `energy` | whole % of energy left (low = tired) |
| `cold`, `heat` | core body temperature, deci-°C |
| `felt_temperature` | felt (skin) temperature, whole °C |
| `pain`, `malaise` | whole % |
| `urge` | the mating urge, whole % of its most |
| `light` | daylight, whole % of full daylight (night falling) |

Levels are rounded on purpose: needs change by a hair every tick, and a
cause that differs only in the third digit would make a new record every
tick (see *Storage* below). When an agent sleeps at night the cause records
the dark, not its energy, since the dark alone keeps it asleep.

**Where a target came from** (`target.from`): `sight` (in sight now),
`memory` (a place it remembers), `unexplored` (a region it has not seen
lately), `camp` (its camp), `home` (where it last slept), `agent` (another
agent in sight), `last_seen` (where it last saw someone).

**`instead`.** A few rules run after the plan is made and can replace it:
a sore wound stops a step (`spare_wound`), an agent woken by cold keeps
moving (`warm_up_after_cold_wake`), care of the young comes first
(`help_carry` and the other care rules), a target that came no closer for
long is given up (`give_up_target`). The replaced plan is kept in
`instead`, so the record shows both what it meant to do and what it did.

## The rules of brain v0

`rule` is a stable snake-case id; the English text is what the API shows
as `rule_text`.

`unknown` means the brain gave no reason (a brain without cause records).

**A young child**

| rule | meaning |
|---|---|
| `child_drinks` | a thirsty young child drinks the water within reach |
| `child_eats` | a hungry young child eats the food under it |
| `child_rests_in_arms` | a child carried or too small to walk lies still (asleep when tired or at night) |
| `child_follows_carer` | a small child walks after the one who cares for it |
| `child_beside_carer` | a small child stays beside the one who cares for it |
| `child_looks_for_carer` | a small child goes to where it last saw the one who cares for it |
| `child_waits_in_dark` | a small child that lost its carer in the dark waits where it is |
| `child_close_at_dusk` | towards nightfall a small child goes to its carer's side |
| `child_stays_near_carer` | a small child keeps within a few steps of its carer |

**Care for the young**

| rule | meaning |
|---|---|
| `nurse` | a mother with milk nurses her child, which cries or is due |
| `feed_carried_child` | gives a bite of food to the crying child in its arms |
| `nurse_crier` | a mother with milk nurses a crying infant beside her |
| `feed_crier` | gives a bite of food to a crying child beside it |
| `go_to_crier` | goes to a crying child it treats as kin |
| `step_toward_crier` | steps toward a crying child |
| `put_down_to_eat` | puts the child down to eat or drink beside it |
| `put_down_to_walk` | puts down a child old enough to walk beside it |
| `put_down_twin` | puts one twin down to take the other along, by turns |
| `pick_up_child` | picks up its baby before walking off or lying down |
| `go_to_child` | goes back to its baby |
| `fetch_child` | goes back to where its baby was left |
| `carry_child_along` | a need presses: picks up its small child to carry it along |
| `pick_up_kin_child` | picks up a young relative whose mother has her arms full |
| `go_to_kin_child` | goes to a young relative whose mother has her arms full |
| `keep_beside_baby` | keeps beside its other baby, which cannot walk yet |
| `wait_for_child` | waits instead of stepping away from its baby |
| `search_lost_child` | goes back to where it last saw its child |
| `wait_for_walker` | waits for its walking child to keep up |
| `share_bite` | gives a bite of its meal to its child |
| `help_carry` | carries a child for its mother and keeps with her |

**Asleep**

| rule | meaning |
|---|---|
| `woken_by_cold` | cold woke it: its body is freezing |
| `woken_by_need` | thirst or hunger woke it |
| `woken_by_heat` | heat woke it: its body is overheating |
| `keeps_sleeping` | sleeps on: it is night or it is not rested yet |
| `wakes_rested` | rested, it wakes up |

**Awake: needs within reach**

| rule | meaning |
|---|---|
| `drink_here` | thirsty, it drinks the water within reach |
| `eat_snow` | thirsty with no water known, it eats snow |
| `go_to_better_food` | much better food lies a few steps away |
| `eat_here` | hungry, it eats the food under it |
| `leave_water` | standing in water chills it: it steps out |
| `collapse` | exhausted, it falls asleep where it is |

**Heat**

| rule | meaning |
|---|---|
| `seek_shade` | in the heat it walks to the coolest place in sight |
| `wait_before_shade` | in the heat it pauses before setting off for shade |
| `go_to_cool_place` | its body heats up: it walks to a cool place it remembers |
| `rest_in_shade` | in the heat it rests where it is coolest |
| `nap_in_heat` | tired in the heat, it naps where it is coolest |

**Walks for water and food**

| rule | meaning |
|---|---|
| `walk_to_camp` | the evening walk back to its camp, in time for the dusk it remembers |
| `go_to_water` | thirsty, it walks to water |
| `search_water` | thirsty with no water known, it looks where it has not been lately |
| `downhill` | thirsty with nowhere left to look, it walks downhill (water lies low) |
| `go_to_food` | hungry, it walks to the food most worth the walk |
| `ill_rests_hungry` | hungry but ill or lame: it rests until hunger presses |
| `search_food` | hungry with no food known, it explores a region worth a look |
| `wander_for_food` | hungry with nothing known to look at, it wanders |

**Night**

| rule | meaning |
|---|---|
| `night_water` | thirsty at night, it walks to water it knows nearby |
| `night_food` | hungry at night, it walks to food it knows nearby |
| `night_to_camp` | night has fallen away from its camp: it walks there to sleep |
| `huddle_shuffle` | too cold to sleep, it keeps moving beside another |
| `snuggle` | steps to lie where more others are within reach |
| `sleep_beside` | lies down to sleep beside another |
| `sleep_here_out_of_reach` | the others are where it could not get to lately: it sleeps here |
| `go_to_sleeper` | at night it walks to someone in sight to sleep beside them |
| `sleep_tired` | too tired to walk on at night, it sleeps here |
| `go_to_roost` | at night it walks to where others slept or it slept before |
| `keep_moving_cold` | chilled at night with no one near, it keeps moving |
| `sleep_here` | night: it lies down where it is |
| `warm_up_after_cold_wake` | woken by cold, it keeps moving to warm up |

**Day, no need pressing**

| rule | meaning |
|---|---|
| `lame_follows_carer` | unwell, a small child still keeps near its carer |
| `cold_to_others` | unwell and cold, it goes to the others |
| `lie_beside_others` | unwell and cold, it lies beside another |
| `cold_wander` | cold, it keeps moving to stay warm |
| `ill_to_water` | ill, it first gets near water it knows |
| `nap_unwell` | unwell and tired, it sleeps |
| `lie_still` | ill or in pain, it lies still (rest heals) |
| `tired_to_camp` | tired away from its camp, it goes there to lie down |
| `nap` | tired, it naps |
| `shy_from_ill` | steps away from someone beside it who looks ill |
| `court` | a strong urge: it chooses to mate with the partner beside it |
| `go_to_partner` | a strong urge: it walks to a partner it prefers |
| `cold_huddle` | cold, it keeps close beside another |
| `rejoin_company` | too far from the others, it walks back to them |
| `idle_near_others` | nothing presses: it potters about near the others |
| `go_where_others_were` | alone, it goes where it last saw the others |
| `go_home` | alone and far from its camp, it walks back |
| `idle_wander` | nothing presses and no one in sight: it wanders |

**Overrides**

| rule | meaning |
|---|---|
| `spare_wound` | its wound aches from walking: it rests instead of the step |
| `give_up_target` | the target came no closer for long: it gives it up and wanders |

## Mind v1 (steps 1–3)

A world made with `genesis new --brain v1` is decided by mind v1
(`genesis.brain.v1.homeostatic`, [`design/mind-v1.md`](design/mind-v1.md),
section 9, step 1). It records the same cause record; what the fields mean
changes:

- **`rule`** names the *option* it chose, valued by its drives (the rules
  below, ids beginning `v1_`). A rule of brain v0 in a mind v1 world marks
  innate or legacy behaviour that step 1 still hands to v0's code: care of
  the young and a small child's ways, the night's camp and huddle (inside
  `v1_night`), company (inside `v1_social`), and `spare_wound` (a wound
  walked on enough today stops steps no drive presses for). Mind v1 never
  courts and never mates.
- **`drive`** is `homeostatic`: the need the option serves most
  (`thirst`, `hunger`, `fatigue`, `heat`, `cold`, `pain`, `malaise`), its
  deviation from its set point in ‰ of the need's scale (above 1000 when
  the sense has been at its top for a while and the mind reckons the
  deficit has gone on growing, up to 2000), the option's value and its
  margin over the runner-up, both in drive points (a thousandth of the
  drive of one need at full deviation and full weight). The API shows
  `drive.kind` = the need and `drive.level` = the deviation in %; the
  value and margin are in the plain-English text.
- **`instead`** is the runner-up option when the choice was made (for
  `give_up_target` and `spare_wound`, the option set aside).
- Drive, value, margin and runner-up are those of the moment the option
  was *chosen*; an option under way is kept until another is worth more by
  the hysteresis margin (`brain.v1.hysteresis`), and its record does not
  change meanwhile. A new record therefore means a new choice.

| rule | meaning |
|---|---|
| `v1_drink_here` | drinks the water within reach: worth more to its drives than anything else |
| `v1_eat_here` | eats the food under it: worth more to its drives than anything else |
| `v1_go_to_water` | walks to water it knows: the drink is worth the walk |
| `v1_go_to_food` | walks to food it knows: the meal is worth the walk |
| `v1_search_water` | looks for water where it has not been lately: worth the chance |
| `v1_search_food` | looks for food where it has not been lately: worth the chance |
| `v1_sleep` | lies down to sleep: the rest is worth the time |
| `v1_keep_sleeping` | sleeps on: more sleep is still worth the time |
| `v1_wake` | wakes up: something else is now worth more than sleep |
| `v1_seek_cool` | too hot: goes to, or stays at, the coolest place it knows |
| `v1_warm_up` | too cold: gets out of water, close to others, or moving |
| `v1_rest` | rests where it is: nothing is worth the effort |
| `v1_social` | no need is worth acting on: it keeps with the others (brain v0's ways) |
| `v1_night` | no need is worth acting on at night: it settles for the night (brain v0's ways) |
| `v1_startled` | a loud sound, or a cry from its young one, woke it (innate startle) |

Values are integers in drive points; how an option is valued (predicted
drive reduction and the deficit it saves from growing, hyperbolic delay
discount, what the other needs grow meanwhile, the fatigue, pain and
malaise a step costs and the injury it risks, the circadian sleep pressure
of a tick awake in the dark; `design/mind-v1.md`, "Step 1 as built") is in `crates/genesis-brain/src/v1/mod.rs`, the drive
itself in `v1/drive.rs`, every number in the registry (`brain.v1.*`,
`genesis info` lists those a world changed).

### From brain version 2 (steps 2 and 3): `drive` is `valued`

A choice of mind v1 version 2 carries `Drive::Valued` instead of
`homeostatic` (the enum is appended to, so old logs read as before). It
has the same need, deviation, value and margin, and also:

- **`by`**: which controller's value decided (`design/mind-v1.md`, 6.2):
  `model` (predicted from the body model and the places it remembers, as
  in step 1) or `learned` (model-free: what this option brought when it
  was chosen in a like state before). The more certain one decides
  (Daw, Niv & Dayan 2005).
- **`explore`**: the exploration term inside the value, in drive points:
  a sample within the uncertainty of the estimate (Thompson sampling), and
  for a search, curiosity (the novelty of the option in this state, or the
  learning progress of its values, by the curiosity gene). A choice made
  because of it shows a large `explore` next to a small margin.
- **`fear`**: drive points taken off the value by fear: of each step it
  would take in the dark after a hurt in the dark, of a place where it was
  hurt, and for a search alone, neophobia (the novelty, by the
  fearfulness gene).
- **`recall`**: the episode the fear came from: `hurt_in_the_dark` or
  `hurt_there`, with how many days ago.

The plain-English text reads, for example: «hunger 31% off its set point;
the option was worth 58 (learned value), 12 more than the next best; fear
took 9 off (it was hurt walking in the dark 4 days ago)».

The night's routine (`v1_night`) now pays the walk it would make in the
dark to the camp or a roost; when that walk is not worth it, `v1_sleep`
at night means it lies down where it is.

### From brain version 3: others' harm, care, fear learned by seeing

Version 3 perceives others' harm (`design/mind-v1.md`, "The social layer
as built") and adds:

| rule | meaning |
|---|---|
| `v1_feed` | gives a bite to someone beside who is hurt or ill: it relieves the distress it feels for them |
| `v1_tend` | goes to someone hurt or ill, to food beside them: feeding them would relieve the distress it feels |

- **Need `empathic_distress`**: the distress it perceives in others (their
  pain, signs of illness and the hunger it infers), by its empathy toward
  each (kin, or closeness) and the sociability gene, felt as a need of its
  own and weighted as pain is. It is a variable of the drive like the
  others, so a choice may serve it.
- **`drive` is `empathic`** for a choice made for another's sake
  (`v1_feed`, `v1_tend`): `who` the other, their distress as it sees it
  (‰), its closeness to them (‰) or kin, the value and margin (the relief
  of its own empathic distress, `by` the learned or the model value) and
  the disgust their signs of illness took off. The text reads, for
  example: «for A4: their distress 42% as it sees it, kin; the relief of
  its own empathic distress was worth 18 (model value), 6 more than the
  next best».
- **`recall`** can now name an episode it saw rather than lived:
  `SawHurtInTheDark` (it saw someone fall walking in the dark: fear of its
  own steps in the dark), `SawHurtThere`, `SawDieThere` and `SawIllThere`
  (fear of, or disgust at, the place), each with whom and how many days
  ago. Fear learned by seeing is weighted by its empathy toward the one it
  saw; others' harmless steps in the dark ease its fear of the dark.

## Storage (file format 7)

The input log gains one record kind, appended to the enum
(`genesis_runtime::WalRecord`):

```
Tick(TickInputs)                    -- format 6, and a brain that gives no causes
Explained(TickInputs, TickWhy)      -- format 7: the inputs and the causes
```

`TickWhy { fresh: bytes, causes: [Cause] }` holds the causes in the order
of the tick's decisions. Most agents keep the cause of the tick before (a
long walk to the same place, a night of sleep), so only new causes are
stored: bit `i % 8` of `fresh[i / 8]` is set when decision `i` has a new
cause (the next one in `causes`); a clear bit means "the same cause as
this agent's on the tick before". On the first tick of each day (a
multiple of `TICKS_PER_DAY`) every cause is stored in full and `fresh` is
empty, and the runtime keeps the offset of that record (a *day mark*), so a
reader can start at any day without reading the log from its beginning.

Records are encoded with postcard like every other record of the log, and
the hash chain (`chain.log`) covers the cause bytes as part of the record.

What does **not** change:

- The world state, the per-tick state hash and the golden hash. A replay
  needs only the decisions; the causes are never read back into the world.
- Brain memory and checkpoints. The cause lives in a field of the agent's
  mind that is skipped by serialization and reset at the start of every
  decision, so the brain version did not change and decisions are the
  same with or without causes (a test compares the two for two days).
- Old worlds. `FORMAT_VERSION` is 7 and `MIN_FORMAT_VERSION` is 6: a
  world of format 6 opens and goes on writing plain `Tick` records and
  format-6 snapshots, so the version that made it can still open it. Its
  trail has no causes (`cause: null` in the API).
- Resuming. When a world is reopened, the runtime rebuilds each agent's
  last cause from the replayed records, so the "same as the tick before"
  compression continues exactly and the log stays byte-identical to an
  uninterrupted run.

Cost, measured with `genesis bench` (release build, 4 cores): no
measurable change in speed; `input.wal` grows by about 1.8 bytes per
agent-tick (+53 % with 10 agents, +62 % with 100), all logs together by
about +23 % with 10 agents. In a 3-day, 10-agent world about 17 % of
decisions carry a new cause; for the rest it is one bit.

## Reading causes

- **Runtime:** `genesis_runtime::read_decisions(root, from, to, agent,
  day_marks)` returns `(tick, agent, action, cause)` for a range of ticks,
  starting at the day mark at or before `from` and carrying each agent's
  last cause forward.
- **API:** `GET /v1/agents/{id}/decisions?from=&to=` returns *runs*:
  ticks in a row with the same action and the same cause, each with a line
  of plain English. The last day is served from memory, older ticks from
  the log on disk; at most a day per answer.
- **Client:** the agent panel shows the «Why?» trail (newest first) and
  the dossier.

A run reads as: action, how long, rule text, then the drive, the target
and where it came from, the other agent, and the plan set aside:

```
Walks north-east for 12 minutes: hungry, it walks to the food most worth
the walk (hunger 62%); to (104, -37), a place it remembers
```

Read it as "the branch *go to food* of brain v0 fired; hunger was 62 %;
the place came from memory". To see why the agent was hungry, or why that
place and not another, look at its condition and memory (the dossier) and
at the rule's code in `crates/genesis-brain/src/v0.rs`.

## Limits

- **Brain v0 causes are rules, not motives.** Brain v0 is a fixed list of
  reflexes checked in order. The record names the reflex that fired and
  the need it went by; it is honest about *that*, and it is all there is
  to tell: there is no deliberation, no goal held over time and no weighing
  of alternatives beyond the order of the rules. Mind v1 records its own
  kind of reasons (see *Mind v1* above).
- **Rules checked earlier and passed over are not listed.** Only the rule
  that returned the action, and the plan an overriding rule replaced, are
  recorded. That a rule ranked higher did not fire (for example "not
  thirsty enough to go for water") follows from the rule order, not from
  the record.
- **Thresholds are not stored.** A need's level is recorded, the
  threshold it crossed is not: thresholds depend on the moment (heat,
  night, illness, whether it was already on its way), so a line like
  "thirst 41 % above the 35 % threshold" would have to be reconstructed
  from the code, and the API does not do that.
- **Levels are rounded** (whole %, whole °C), so a cause that "did not
  change" may hide a small change of the need.
- **Worlds of format 6** and brains that do not implement
  `decide_batch_explained` have no causes; the trail shows `cause: null`.
- **The dossier** says only what the world keeps: agents have no names,
  the logs keep no place for a birth, the body and memory of the dead are
  not kept, there are no skills and no bonds beyond kin, partners and a
  child's attachment. Such fields are listed in the dossier's `untracked`
  with the reason, never guessed.
