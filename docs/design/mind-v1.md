# Mind v1: drives, affect, memory, attachment, social and moral layers

Design document for issue #65. Status: proposal for review by the owner.
Nothing in this document changes the world. Implementation follows in
separate issues, step by step (section 9).

Related: #58 (world model, planning, reasoning), #63 (decision log,
"why"), #66 (hormones, puberty, reproductive cycle), #67 (starting band
with kin and shared history), #70 (the traveller), #45–#47 (signal grid,
sight, hearing), #16 (lab).

## Contents

1. Summary
2. The problem: what brain v0 does, and which behaviours are scripted
3. What is not modelled: the soul
4. Principles
5. Architecture
6. The layers, one by one
   - 6.1 Interoception and homeostatic drives
   - 6.2 Learning and control: model-free, model-based, episodic
   - 6.3 Affect by appraisal
   - 6.4 Episodic memory: events, places, individuals
   - 6.5 Fear of the unfamiliar and curiosity
   - 6.6 Attachment
   - 6.7 Sexual motivation and partner choice
   - 6.8 Social cognition: recognition, empathy, reciprocity, reputation
   - 6.9 Moral emotions: guilt, shame, pride; honour and conscience
7. Determinism, purity and cost
8. Explainability: the cause record
9. Implementation order
10. Open questions for the owner
11. References

---

## 1. Summary

Brain v0 is a well-tested set of hand-written rules: about 165 named
constants (105 in `crates/genesis-brain/src/v0.rs`, 60 in
`crates/genesis-brain/src/v0/kin.rs`) that say, in effect, "in situation
S, do A". Many encode real ethology and were tuned by careful
measurement, but they restate behaviour instead of causing it. The
clearest case is mating: any adult who has been fed, watered, rested, well
and comfortable for 480 ticks (eight simulated hours, seconds of wall
time) courts the most appealing adult of the other sex beside it, and a
never-seen stranger is appealing enough. The owner's verdict: do not
account for scenarios; create the conditions so that they really happen.

Mind v1 replaces situation-action rules by a few mechanisms whose
parameters are strengths and rates, never situations: homeostatic drives
whose reduction is the reward (Keramati & Gutkin 2014); choice between
temporally extended options valued by competing model-free, model-based
and episodic controllers (Daw, Niv & Dayan 2005); affect computed by
appraisal (Scherer 2009; Moors et al. 2013) that changes how options are
valued; episodic memory of events, places and individuals; attachment to
specific individuals that fear activates (Bowlby 1969); sexual motivation
as an incentive state gated by the body's hormones (#66) and directed by
familiarity and bond (Toates 2009); and social and moral layers built from
the same parts (empathy, reciprocity, guilt, shame, pride, conscience).
Fear of a stranger, including the traveller of #70, is novelty appraised
as threat, not a rule about strangers. Every decision carries a cause
record for the "why" log (#63). Everything stays integer and
deterministic, within about 4 µs per agent per tick. Implementation is in
nine steps, each runnable, each compared with v0 in the lab, each retiring
named v0 rules.

## 2. The problem: what brain v0 does, and which behaviours are scripted

### 2.1 What v0 is

v0 (`genesis.brain.v0.associative`, version 16) turns each observation
into one action through a fixed priority cascade (`Mind::think` in
`v0.rs`, around line 1825): care of the young (`young`, `tend`), waiting
in the dark, closing in at dusk, sleeping, then `awake`, which itself is a
cascade: drink if thirsty and water is near, eat if hungry and food is
underfoot, get out of cold water, collapse if exhausted, night routine,
keep cool, walk to camp at the remembered hour of dusk, go to the goal
(drink or eat), otherwise `idle_day`. Courting (`court` in `kin.rs`)
fires inside the idle branch.

Several parts of v0 are mechanisms, not scripts, and they carry over:

- navigation: walking to a target, following an obstacle, giving up a
  target that comes no closer, shunning it for a while (`step_towards`,
  `Nav`, `Follow`);
- memory of places: water (forgotten when seen dry), food by species,
  cool places, a coarse map of 8 × 8 regions;
- learned value of foods (running average of hunger relief per bite);
- taste aversion learned from nausea (the Garcia effect), including
  aversion learned from a child's illness after a bite one gave it;
- kin learned from cues (nursing, carrying, growing up together), with a
  Westermarck-like aversion between those reared together, which follows
  the evidence on human kin detection (Lieberman, Tooby & Cosmides 2007).

### 2.2 Scripted behaviours, from the code

A rule is *scripted* here when it names a situation and prescribes an
action or a threshold for it, so that the behaviour is the rule. A
*mechanism* names a signal and a way of learning or valuing, and the
behaviour follows from what the agent experiences. By this test the
following parts of v0 are scripted (constants and functions named as in
the code):

| Behaviour | Where | Rule |
| --- | --- | --- |
| Mating | `kin.rs`: `URGE_SEEK` 480, `URGE_MAX` 1440, `APPEAL_BASE` 100, `APPEAL_MIN` 50, `COURT_TICKS`, `COURT_PAUSE`; `social` (calm counter, line ~540), `court` | Each calm tick (adult, awake, not pregnant, hunger < 25 %, thirst < 35 %, energy ≥ 33 %, well, comfortable) adds one to an urge; at 480 the adult chooses `Mate` toward the most appealing adult of the other sex beside it. A stranger starts at appeal 100, above the minimum 50: so in the "Group" preset (`P3`, ten unrelated adults side by side) courtship starts on the first simulated day. The version note (v0.rs line ~88) calls it "a placeholder until the full drives come". |
| Partner preference | `kin.rs`: `FAMILIAR_MAX`, `MATED_MAX`, `ILL_PENALTY`, `SIBLING_PENALTY`, `REARED_PENALTY`, `PAIR_AWAY`, `PAIR_LAPSE`, `FADE_AFTER` | Appeal is a fixed formula of days together, past matings and illness; a "pair" holds by rule for 3 days away / 30 days without mating. |
| Thirst and hunger | `v0.rs`: `THIRST_GOAL` 350 000 (hot 250 000), `THIRST_DONE`, `THIRST_URGENT`, `THIRST_SIP`, `HUNGER_GOAL`, `HUNGER_DONE`, `HUNGER_NIBBLE`, `NIGHT_*`, `WAKE_*`, `CRITICAL_*` | Fixed thresholds start and stop goals and decide which need wins. |
| Sleep and fatigue | `ENERGY_COLLAPSE`, `ENERGY_NAP`, `ENERGY_RESTED`, `ENERGY_NIGHT_GIVE_UP`, `NIGHT` (light < 300) | Sleep at night, nap below 33 %, wake at 70 %. |
| Heat and cold | `FEEL_COLD`, `FEEL_HOT`, `CORE_*`, `COOL_SET_OFF` 300 ‰, `COOL_SET_OFF_HEATING` 700 ‰, `COLD_AWAKE` | Seek shade apart from others in heat, huddle in cold, stay up an hour when woken by cold. |
| Sickness behaviour | `MALAISE_ILL`, `ENERGY_NAP_ILL`, `ILL_WATER_RANGE` 6, `HUNGER_ILL_EXPLORE` | An ill agent stays within 6 patches of water and rests. |
| Wounds | `PAIN_SPARE`, `LIMP_SORE` 40 | After 40 steps with pain, no own step by day (with listed exceptions). |
| Disgust | `SHY_STEP` 150 ‰ | A healthy idle agent steps away from someone ill beside it with chance 15 % per tick. |
| Camp | `DAY_RANGE` 48, `CAMP_RADIUS`, `AWAY_NIGHTS` 3, `ALONE_NIGHTS` 3, `SETTLE_NIGHTS` 6, `OLD_CAMP_NIGHTS`, `LEAN_*`, `DUSK_MARGIN`, `TIRED_EVENING`, `NIGHT_RETURN` | Where the agent sleeps, how far it ranges, when it moves camp, and when it walks home are each a rule. |
| Company | `COMPANY_MEMORY`, `ROOST_RANGE`, `HOME_RANGE` | Walk to others seen in the last 90 minutes; stay within 10 patches of home. |
| Curiosity | `UNSEEN_WORTH` 400 000, `STALE` 8 days | Unknown or stale regions have a fixed worth. |
| Nursing | `NURSE_EVERY` 180, `NURSE_TICKS` 5, `NURSE_PAUSE`, `NURSE_PAUSE_PRESSED` | Nurse for 5 minutes every 3 hours, or when the child cries. |
| Carrying and waiting | `CARRY_UNTIL` 3 years, `STAY_NEAR_AGE` 8 years, `STAY_NEAR` 3, `HAND_BACK_RANGE`, `HELP_LOST`, `NIGHT_FETCH`, `TODDLER_AGE`, `WALK_AGE` | When to carry, put down, wait, hand back, fetch. |
| Feeding children | `FEED_UNTIL` 12 years, `FEED_EVERY_PRESSED` 4, `SHARE_PERMILLE` 125, `MEAL_UNITS` | Every fourth bite to a crying child when the carer is starving. |
| Adoption | `ORPHAN_AFTER` 3 days, `MOTHER_LAPSE` | Take in a child after 3 days without a mother seen. |
| Paternity | `MATE_YOUNG_MONTHS` (8, 10), `MATE_YOUNG_IN_ARMS` (8, 16) | An infant first seen with a partner mated 8–10 months before is one's own. |
| Children in the dark | `wait_in_dark`, `close_at_dusk` | A small child does not walk in the dark without its carer. |

Each row was introduced for a measured reason, and many of the outcomes
are right. The problem is that the *cause* recorded for any of these
actions can only be "rule R fired". Nothing in the agent wants, fears,
expects or remembers in a way that would let the same behaviour arise in
a new situation, or fail to arise when its cause is absent. Courtship of a
stranger within hours of a world's start is the visible symptom; the
traveller of #70 is the test case that cannot be scripted at all, since
nobody can list in advance every way a visit could go.

### 2.3 What v1 must achieve

No situation-action rules beyond a small, listed innate package (4.3);
every behaviour in the table either arises from the mechanisms or is shown
in the lab not to arise and traced to a missing cause; a truthful cause
record for every decision; determinism and replay as today; 60 agents at
no less than 2 100 ticks per second (the existing floor,
`docs/living-world.md`, item 24).

## 3. What is not modelled: the soul

The owner asked for honour, conscience and feelings, and noted that the
soul is not modelled. We state why, and what stands in its place.

"Soul" has no operational definition: no observable, no measurement, and
no prediction that would differ between an agent with one and an agent
without one. A simulation can only contain what it computes; a variable
called `soul` would be a label on some other computation, and the label
would add nothing that can be tested. The same holds for subjective
experience (whether it is like something to be the agent). The project
makes no claim either way, and nothing in the design depends on it.

What people usually mean when they speak of someone's soul has functional
parts, and these we do model:

| Meant by "soul" | Modelled as | Section |
| --- | --- | --- |
| A continuing self with a history | Persistent memory of episodes, places and people; a stable temperament from genes | 6.4 |
| Feelings | Appraisal-driven affect: valence, arousal, discrete emotional states that change choice | 6.3 |
| Love and loyalty | Attachment bonds to specific individuals, grief at loss | 6.6 |
| Conscience | Anticipated guilt and shame, applied even when unobserved | 6.9 |
| Honour | Sensitivity to one's standing in others' eyes; refusal to be exploited | 6.9 |
| Character | Temperament genes (curiosity, sociability, fearfulness) plus a learning history | 6.5, 6.8 |

These are claims about behaviour and can fail in the lab.

## 4. Principles

### 4.1 Conditions, not scenarios

A parameter may set *how strongly* something is felt or *how fast*
something is learned; it may not name a situation. "Thirst deviation is
weighted by w" is allowed; "drink when thirst > 35 %" is not. If a
behaviour is wanted and does not arise, the remedy is to find the missing
cause (in the body, the senses, the world or the mind), not to add a rule.

### 4.2 Mode C

Agents start with no knowledge of the world. The mind receives only
`Observation` (`crates/genesis-core/src/obs.rs`) and what it remembers.
What water does, which plant is food, who is kin, what a stranger may do:
all are learned from consequences felt in the body.

### 4.3 The innate package

Every animal is born with something. v1 makes the innate part small,
evidence-based and listed (to be recorded in `docs/living-world.md`,
«Врождённое у агентов», as each step lands):

1. Body variables, their set points and the drive function (6.1).
2. The ways of learning: prediction-error learning, taste aversion,
   episodic storage, familiarity by exposure (6.2, 6.4, 6.5).
3. Appraisal: how events are evaluated against needs and expectations
   (6.3). Innate valences for a few cues with strong evidence: pain,
   nausea, an infant's cry as aversive to hear, a sick-looking conspecific
   as mildly aversive (the existing disgust), novelty as both interesting
   and alarming.
4. The attachment system: proximity to a specific attachment figure is
   rewarding and separation is aversive, more so under fear; who the
   figure is, is learned (6.6).
5. Kin detection cues and the co-rearing sexual aversion (already in v0).
6. Sexual incentive gated by hormones from the body (6.7).
7. Empathic coupling: the affect of a seen other enters one's own,
   weighted by the bond (6.8).
8. Temperament genes that scale the above.

No item names a place, a time of day, a person or an action sequence.

## 5. Architecture

### 5.1 Data flow per tick

```
Observation (body, senses)            [core, logged]
   │
   ▼
Interoception: body variables → deviations from set points
   │
   ▼
Appraisal: events of this tick → valence, arousal, emotion tags
   │                       │
   ▼                       ▼
Episodic memory write  ◄── salient events only
   │
   ▼
Valuation of options:
   homeostatic value  (learned: MF cache / MB over memory / episodic)
 + attachment and social value
 + curiosity bonus
 − fear (threat, novelty) − effort − moral cost
   │
   ▼
Selection with commitment (hysteresis), keyed random noise
   │
   ▼
Motor: option → Action (v0 navigation)  → Decision + Cause  [logged]
```

A slower loop runs during sleep or at most once per simulated hour per
agent: consolidation of episodes into place and person knowledge, update
of bonds and reputations, mood, norm learning.

### 5.2 Options

The mind does not choose between primitive actions each tick. It chooses
*options* in the sense of Sutton, Precup & Singh (1999): a temporally
extended course of action with an initiation condition, a policy and a
termination condition. The v0 motor layer (walking to a target, obstacle
following) becomes the policy of the movement options. Option kinds:

- `GoTo(place, purpose)`: a remembered or seen place, with the drive the
  agent expects it to serve.
- `Explore(region)`.
- `Approach(person)`, `StayNear(person)`, `Avoid(person)`, `Flee(from)`.
- `EatHere`, `DrinkHere`, `Rest`, `Sleep`.
- `Care(child)`: nurse, carry, feed, put down (the core actions `Nurse`,
  `Carry`, `Feed`, `PutDown`).
- `Court(person)`: `Mate` toward a person, only when the body permits
  (6.7).
- Later, with core support: `Give(person)`, `Take`, `Threaten`, `Touch`
  (6.8, 6.9).

At most a few dozen options are scored per decision: the current one,
those suggested by perception (things in sight), and the best few
suggested by memory (nearest known water, best known food, camp, bonded
people). The current option continues unless another beats it by a
hysteresis margin or it terminates; this replaces the many v0 fixes
against walking back and forth.

### 5.3 Where it lives

A new module `crates/genesis-brain/src/v1/` behind the existing `Brain`
trait (`describe`, `decide_batch`, `checkpoint`, `restore`). v0 stays
untouched and remains the brain of old worlds. The world passport already
records the brain name and version; a world is created with one or the
other.

## 6. The layers

Each subsection gives: evidence; the minimal mechanism; state variables;
what is needed from body and senses; cost per agent per tick; and a lab
experiment that could falsify it. Scales: needs use the observation scale
0..=1 000 000; affect and weights use signed fixed-point with 16
fractional bits (`i32`, Q16.16) unless stated; per-mille (‰) for genes.

### 6.1 Interoception and homeostatic drives

**Evidence.** Interoception is the sense of the body's physiological
condition, and feelings are grounded in it (Craig 2002). Classic drive
reduction theory captured why needs motivate but not how animals learn
which actions satisfy them; incentive theories captured learning but lost
the link to need (Berridge 2004). Keramati & Gutkin (2014) unify the two:
the drive is a distance of the internal state from its set point, and the
reward of an outcome is the reduction of that distance it causes. A
standard reinforcement learner then learns, without being told, to seek
what restores the body, prefers to correct the most deviated need first
(because of the convexity of the distance), and shows anticipatory
responses. Regulation is in large part predictive (allostasis: Sterling
2012), which in this framework is simply learned value of future
reductions.

**Mechanism.** Let `h_i` be body variables (hunger, thirst, energy, core
temperature, malaise, pain) and `h*_i` their set points. Drive:

    D(h) = Σ_i w_i · d_i²,    d_i = |h*_i − h_i| (scaled)

Reward for the transition from `h_t` to `h_{t+1}`:

    r_t = D(h_t) − D(h_{t+1})

Keramati & Gutkin use `D = (Σ|d_i|^n)^{1/m}` with `n > m > 1`; we take
`n = 2`, `m = 1`, which keeps the convexity (larger deviations dominate)
and needs no root. Weights `w_i` are innate (per variable, and per
temperament where evidence supports it). There are no thresholds: an
agent drinks when the learned value of the drinking option, which carries
the predicted reduction of `D`, is higher than that of everything else.
Thirst at 20 % does matter a little, at 60 % a lot, and the trade-off
with hunger, heat and fatigue follows from the squares.

Sleep is partly homeostatic (energy) and partly circadian. The light cycle
is not a drive; it enters as a state feature, so the agent can learn that
travelling in the dark is costly (falls, getting lost: real costs already
in the world) and that sleeping by day leaves it hungry at night. If that
does not reproduce sleeping at night, a circadian sleep pressure is added
to the body (an interoceptive signal, like hunger), not a rule to the
mind.

Thermal comfort is a deviation of core and skin temperature. v0 needed the
agent to know innately that walking warms and that shade cools, to avoid
dithering; in v1 these are learned values of options (`GoTo(shade)` has
the learned effect of reducing heat deviation), and commitment removes
dithering.

**State.** Six 32-bit deviations, the drive value (`u64`), last reward
(`i64`). Weights are constants in the registry of numbers (#15) so that
the lab can vary them.

**Needs from the body.** Already present: hunger, thirst, energy, health,
core and felt temperature, malaise, pain, nausea, fever. From #66: hormone
levels as interoceptive signals (6.7). Wanted: a circadian sleep pressure
signal if the experiment below shows it is needed.

**Cost.** O(6) integer operations: under 0.05 µs.

**Falsifying experiment.** `drives-vs-thresholds`: v0 against v1-step-1
on the same 6 seeds × 5 years, preset "Group". Indicators: share of time
any need is critical (≥ 80 %), deaths from thirst and hunger, drinks per
day and volume per drink as a function of the distance to the nearest
water. Prediction of the homeostatic model: as water gets farther, drinks
become rarer and larger (the agent tops up), and with two needs deviated
the larger one is corrected first. Variant `brain.drive_exponent=1`
(linear drive) predicts no such priority and more time in critical
states. If v1 spends more time in critical states than v0 on the same
seeds, or if drinking does not depend on distance at all, the mechanism as
implemented is falsified for this world.

### 6.2 Learning and control: model-free, model-based, episodic

**Evidence.** Behaviour is controlled by at least two systems: a cheap
model-free system that caches option values learned from reward
prediction errors (Schultz-style temporal-difference learning), and a
costly model-based system that evaluates options by simulating their
consequences with a learned model. Daw, Niv & Dayan (2005) proposed that
the brain trusts whichever is more certain in a given situation; Keramati,
Dezfouli & Piray (2011) added that deliberation costs time, so it is used
when its expected benefit exceeds its cost. A third system, episodic
control, reuses the outcome of a single remembered episode and is best
early in learning and for rare, important events (Lengyel & Dayan 2007;
Blundell et al. 2016).

**Mechanism.**

*Model-free.* A table `Q[s, k]` for coarse state `s` and option kind `k`.
The coarse state is a small tuple: dominant drive, its magnitude bucket,
light bucket (day/dusk/night), company bucket (alone / with bonded /
with strangers), fear bucket, own life stage. That is under 4 096 states
× 16 option kinds; table entries are `i32` Q16.16. Update after an option
terminates, with a semi-MDP temporal-difference rule and learning rate
`α = 2^{-a}` (a shift). Initial values are 0: nothing is valued before it
is experienced.

*Model-based.* The model is the agent's memory: places with what was found
there and when (v0 already keeps it), learned food values, learned travel
costs, and person knowledge (6.4). For a candidate `GoTo(place)` the model
predicts the outcome (expected units, chance it is still there given age
of the memory, travel time from distance and the agent's step success,
expected drive at arrival) and computes the homeostatic value with the
same `D` as above. This is the v0 food score, rewritten so that every
term is a prediction instead of a constant.

*Episodic.* Salient episodes (6.4) are indexed by place and person. When
an option targets a place or a person with a remembered salient episode,
the episode's outcome is added to the value with a weight that falls as
model-free and model-based experience grows.

*Arbitration.* For each controller and option kind, a running mean of the
absolute prediction error is kept (integer exponential average). The
controller with the lower recent error decides; the model-based
evaluation is computed only when the model-free uncertainty for the
current state is above a threshold or the situation is new (no entry),
which is how the budget is kept: in a familiar routine, the cached value
decides at the cost of a table lookup.

**State.** `Q` table (≤ 16 KB per agent, could be a sorted sparse vector
to save memory), two error averages per option kind, eligibility of the
running option (start tick, start drive).

**Needs.** Nothing new beyond 6.1; the model reuses v0 memory.

**Cost.** Model-free: lookups for ~20 candidate options, under 0.3 µs.
Model-based: evaluating ~10 remembered places, about what v0 spends today
on `food_target` and `nearest_water`, around 1 µs, but only when
triggered. Average target: under 1.5 µs.

**Falsifying experiment.** `devaluation`: the classic test of habits.
Agents live 2 years with a reliable food place; then that plant species is
made nauseating (a world command or registry override in the lab).
Prediction: agents that have visited the place many times (habit,
model-free control) keep going back more often in the first days than
agents with few visits (model-based control), and both stop after
nausea is learned. Variants: `brain.arbitration=mf_only`, `mb_only`,
`adaptive`. If the adaptive variant does not show the visit-count
dependence, or if `mb_only` is not more costly in time, the dual-system
account is not doing work here and the simpler controller should be kept.

### 6.3 Affect by appraisal

**Evidence.** Appraisal theories hold that emotions are elicited by
evaluating events against the organism's concerns along a few dimensions:
relevance, implication for goals (valence), novelty, certainty, coping
potential or control, and agency (who caused it) (Scherer 2009; Moors,
Ellsworth, Scherer & Frijda 2013). Core affect can be summarised by two
dimensions, valence and arousal (Russell 1980). EMA (Marsella & Gratch
2009) is a computational process model in which appraisal runs
continuously over the agent's own representation of its situation and
emotions in turn change attention and coping. In reinforcement learning
terms, valence is closely tied to reward prediction error and its
running average (mood) (Moerland, Broekens & Jonker 2018 survey this
mapping; mood as momentum: Eldar et al. 2016; momentary well-being as a
function of recent expectations and prediction errors: Rutledge et al.
2014). Affect changes decisions (Lerner et al. 2015).

**Mechanism.** Appraisal is computed only for *events*: a change in a
body variable beyond a small step, a new thing or person in sight, a
person leaving sight, pain, a cry, an option ending. For each event:

- *relevance*: the change in `D` it caused or predicts;
- *valence*: the sign and size of the prediction error `δ` (outcome minus
  expectation), so a lean find when expecting nothing is pleasant, the
  same find when expecting plenty is not;
- *novelty*: `1 − familiarity` of the stimulus (6.5);
- *certainty*: inverse of the prediction-error variance for this kind of
  event;
- *control*: whether the agent has a known option with positive value
  that addresses the event (coping potential);
- *agency*: self, a specific other (seen to act), or nobody.

Core affect: valence `v` and arousal `a` are leaky integrators of event
appraisals (half-life of minutes). Mood `m` is a slow average of `δ`
(half-life of a day). Discrete states are regions of the appraisal space,
computed only when needed for choice and the cause record:

| State | Appraisal pattern |
| --- | --- |
| Fear | negative expected outcome, uncertain, low control |
| Distress | negative outcome now, low control (pain, cold, separation) |
| Anger | negative outcome, caused by a specific other, high control |
| Sadness | loss (a bonded person or a valued place gone), low control |
| Disgust | contamination cue (learned nausea, sick-looking other) |
| Contentment | positive outcome, certain, needs low |

Effect on choice (the only reason affect exists here):

- fear adds a threat term to options that approach its source and
  increases the value of proximity to attachment figures (6.6); it
  lowers the curiosity weight;
- arousal lowers the threshold for model-based deliberation in the novel
  case and raises it when time presses (flee now, think later), and
  raises the vigour of the chosen option (the body may later translate
  vigour into running);
- mood shifts expectations up or down (optimism, pessimism), which
  changes exploration;
- sadness lowers the value of exploration and raises that of staying near
  remaining bonded people.

**State.** `v`, `a`, `m` as `i32`; last event appraisal; per event kind an
error-variance estimate (`u32`). About 64 bytes.

**Needs.** From the senses: change events are derived by the mind from
consecutive observations; nothing new. For others' affect (6.8) a visible
expression is needed (section 10, question 4).

**Cost.** Few events per tick; under 0.2 µs.

**Falsifying experiment.** `affect-ablation`: v1 with affect against v1
with `v`, `a`, `m` frozen at 0. A wound received at a place (falls are in
the world) should make that place avoided for longer with affect on (fear
attached to the place through the episode), and a lost companion should
change the next days' ranging (sadness). If none of the measured
behaviours differ between the two variants over 6 seeds, the affect layer
is inert and is removed, not tuned.

### 6.4 Episodic memory: events, places, individuals

**Evidence.** Episodic memory stores specific experienced events with
their time and place, as opposed to general knowledge (Tulving 2002).
What is retained follows the statistics of need: the chance a memory will
be needed falls as a power function of time since last use and rises with
frequency of use (Anderson & Schooler 1991). Emotionally strong events are
retained preferentially (consistent with the episodic-control argument
above). Recognising individuals is the basis of every form of social life
beyond aggregation.

**Mechanism.**

*Episodes.* A fixed ring of up to 256 records per agent:

    Episode { tick, x, y, kind, who: [EntityId; 2], delta: i32,
              arousal: u16, uses: u16, last_use: Tick }

`kind` is an enum of experienced event types: found water, found food of
species S, ate S then nausea, fell, hurt, cold night, saw a birth, saw a
death, lost sight of a bonded person, met a stranger, was fed by P, was
nursed, mated, was approached, was avoided, saw P harm or help Q (when
such acts exist). An episode is written only when the event's appraised
salience (`|δ| × arousal`) passes a threshold, so a calm tick writes
nothing. When the ring is full, the record with the lowest retention
score is overwritten; retention is an integer approximation of the
base-level activation of Anderson & Schooler (log of uses minus a power of
age, computed with `leading_zeros` as integer log2), plus salience.

*Consolidation* during sleep (or hourly): episodes update place knowledge
(v0's food, water, cool places and regions become fields of one place
store with learned values and risks) and person knowledge.

*Persons.* Up to 64 records (a band and its neighbours; human personal
networks are layered, with the close layers in the tens):

    Person { id, first_seen, last_seen, last_x, last_y,
             exposure: u32,      // minutes in sight, for familiarity
             kin_cues: u8,       // as in v0
             bond: i32,          // 6.6
             valence: i32,       // average affect in their presence
             given: i32, received: i32,  // 6.8 ledger
             regard: i32,        // how they have treated me lately
             image: i32,         // seen conduct toward others
             trust: i32 }

**Needs from senses.** Today `AgentObs.id` gives perfect identity of
anyone in sight at any distance. With sight (#46), details are seen only
near. Individual recognition should depend on distance: identity within a
short range, at larger distance "someone" with size, sex and stage. Then
misrecognition, approaching to see who it is, and wariness of an unknown
figure all become possible (question 2).

**Cost.** Writes are rare. Lookups of persons in sight: binary search in a
sorted vector of 64, about 20 ns each, at most ~20 in sight: ~0.4 µs.
Memory per agent: episodes 256 × 32 B = 8 KB, persons 64 × 64 B = 4 KB.

**Falsifying experiment.** `one-shot-avoidance`: a fall with injury at a
place (rugged ground exists) should make the agent avoid that place on the
next occasions, after a single event, and the avoidance should fade with
time and with harmless passes. Variant `brain.episodic=false`. If
avoidance after one event is the same with and without episodic memory,
the layer is not needed at this granularity.

### 6.5 Fear of the unfamiliar and curiosity

**Evidence.** Novelty is both attractive and alarming. Wariness of
strangers appears in human infants in the second half of the first year,
rises into toddlerhood and differs between children (Brooker et al. 2013); a stable trait of
inhibition to the unfamiliar has a biological basis (Kagan, Reznick &
Snidman 1988). Some fears are learned far more readily than others
(preparedness: Öhman & Mineka 2001), and fear is learned by watching
others' fear (Olsson & Phelps 2007). Repeated harmless exposure increases
liking (Zajonc 1968). In chimpanzees, encounters between communities are
often hostile (Wilson & Wrangham 2003); in human foragers, by contrast,
bands contain many unrelated people and membership changes (Hill et al.
2011), so the human stranger response must be able to soften with
experience. Curiosity: computational accounts reward novelty or, better,
learning progress (the decrease of prediction error), which steers
exploration away from both the fully known and the unlearnable (Oudeyer,
Kaplan & Hafner 2007; Oudeyer & Kaplan 2007; Gottlieb et al. 2013).

**Mechanism.**

*Familiarity* of a person: `f = log2(1 + exposure_minutes)` capped,
reduced by negative episodes with that person. Of a place: visits and
time since. Of an object kind (future: animals, the traveller's
belongings): exposures.

*Neophobia.* For any option that brings the agent close to a stimulus with
familiarity `f`, a fear term

    fear = k_f · fearfulness_gene · age_factor · (f_max − f) · (1 − safety)

where `safety` rises with a bonded person near (the secure base, 6.6) and
with the agent's own control (a known escape option). `age_factor` is low
in the first months and peaks in toddlers, from the developmental
evidence; this is innate. It is extinguished by exposure without
negative outcome (mere exposure) and strengthened by negative episodes or
by seeing a bonded person's fear (social learning, once expressions are
visible).

*Curiosity.* For each region and each food species, two running averages
of the absolute prediction error, fast and slow; learning progress
`LP = slow − fast` (positive while errors are falling). The exploration
bonus of `Explore(region)` is `k_c · curiosity_gene · max(LP, novelty
floor)`, reduced by fear and by large drive deviations. This replaces the
fixed `UNSEEN_WORTH` and `STALE`.

*The stranger.* Approaching, staying near, or turning away from an
unfamiliar person are just options. Their values combine the social
baseline (company is valued, 6.6), curiosity (a new person is a large
novelty), neophobia, and any episodes. A fearful child near its mother
looks and stays; a fearful adult alone walks away; a curious, sociable
adult with companions approaches. If the traveller of #70 arrives, the
same arithmetic decides. "Refusing to talk" in #70 is then the choice of
`Avoid` or of not attending, with a cause record that names fear,
unfamiliarity, or a bad episode.

**State.** Familiarity is in the person and place records; LP averages
per region (in the region store) and per species (in the taste store): 8
bytes each.

**Needs.** Recognition range (question 2); visible expressions for social
learning of fear (question 4).

**Cost.** One term per candidate option: under 0.1 µs.

**Falsifying experiment.** `stranger`: a band (#67) lives one year; then
an unrelated adult (a new agent from another seed's band, or a scripted
visitor body used only in the lab) appears at a fixed distance on fixed
days. Indicators: latency to first approach within 1 patch, minimum
distance per encounter, flight events, by age and fearfulness gene.
Predictions: latency falls over repeated harmless visits (habituation);
toddlers keep closer to carers during visits; high fearfulness gives
longer latency; with `brain.neophobia=0` all these dependencies vanish.
If latency does not fall with harmless visits, the familiarity mechanism
is wrong. Curiosity is tested separately (`curiosity-lp-vs-novelty`): in a
world variant with regions whose food is random every day (unlearnable),
LP agents should stop visiting them, novelty agents should not.

### 6.6 Attachment

**Evidence.** Bowlby (1969) described attachment as a behavioural control
system whose set goal is proximity to a specific figure, activated by
fear, illness and separation, and providing a secure base for
exploration. Adult pair bonds show the same features (Hazan & Shaver
1987). Social baseline theory proposes that the brain treats the presence
of trusted others as a resource that lowers the cost of risk and effort,
so that being alone is the costly condition (Coan & Sbarra 2015).
Computational implementations of attachment as a control system exist
(Gagliardi 2022 implements attachment dimensions as set goals in an agent
model; Cañamero's work on motivated autonomous agents is an earlier
line).

On oxytocin: in prairie voles, oxytocin and vasopressin are causally
involved in pair bonding (Young & Wang 2004); in humans, peripheral
oxytocin correlates with parental and pair bonding (Feldman 2012), but
the influential intranasal results on trust did not hold up well under
review (Nave, Camerer & McCullough 2015). The evidence supports a
*bonding gain* that the body can raise in specific states (birth,
lactation, mating), not an oxytocin variable that drives behaviour by
itself. v1 therefore has a bonding learning rate that the body can
modulate later (#66) and no named hormone in the mind.

**Mechanism.**

*Bond.* For each person, `bond` grows when positive affect and need
reduction occur in their presence, and particularly when they are the
cause: warmth from lying beside them, being nursed or fed, being carried,
being comforted after fear (the fear drops in their presence). Growth
rate is the bonding gain (higher in infancy and after birth for a
mother). Bond decays very slowly without contact, and falls with negative
episodes caused by the person.

*Proximity value.* The value of being near a bonded person is
`bond × (baseline + fear + illness)`: with nothing threatening, an adult
does not cling; with fear, the bonded person becomes the safest place.
Separation (a bonded person out of sight for long) is an aversive
deviation of its own, integrated over time, which motivates search (where
they were last seen comes from memory). Loss (seen dead, or not found for
long) produces sadness and slowly lets the bond decay: grief.

*Care.* The cry of an infant is innately aversive to hear (an innate
valence, 4.3), more so the stronger the bond to the infant, and relieving
it (nursing, carrying, feeding, staying) is rewarding through the drop in
that aversion. A mother's bond to her newborn starts high through the
bonding gain at birth. Nursing then happens when the infant cries or when
the learned value of nursing is high, not every 180 ticks; carrying when
the child's distress or the learned cost of leaving it outweighs the
mother's own needs. Kin help because they are bonded to the child and to
its mother. Adoption happens when a woman with milk is bonded to a child
whose distress she hears and nobody relieves.

*Place attachment.* The camp becomes a place with a high learned value for
safety and company (nights there were warm and with others), not a rule
about three nights. The day range follows from travel cost and the value
of returning by dusk.

**State.** In person records: `bond`, separation integrator for the top
few attachment figures. A per-agent bonding gain.

**Needs from the body.** Already present: `nursed_by`, `carried_by`,
`carrying`, `fed`, `distress` of others, deaths seen (as disappearance; a
visible "dead" state would help). From #66: a bonding-gain signal around
birth and lactation. From #67: a band whose members start with bonds and
shared history, so that the first day of a world is not a day of
strangers.

**Cost.** Bond updates for persons in sight: folded into the person
lookup. Proximity values for at most the top 3 attachment figures: under
0.1 µs.

**Falsifying experiment.** `attachment`: band preset (#67), 6 seeds × 10
years, v0 against v1 at step 5. Indicators: infant survival to 1 and 5
years, mother–infant distance distribution by child age, distance under
threat (after a fall, at night, with a stranger present). Predictions of
the attachment model: mean distance grows with age (secure-base
exploration) and shrinks under threat at every age. If distance does not
depend on threat, the fear–attachment coupling is not working. If infant
survival falls below v0's, the cause is traced and recorded before any
change (CONTRIBUTING: numbers are a record with causes, not a target).

### 6.7 Sexual motivation and partner choice

**Evidence.** Sexual motivation is not a homeostatic drive in the sense of
hunger: there is no deficit that grows and must be corrected. It is
better described as an incentive state, in which a hormonally modulated
sensitivity meets an attractive incentive, with excitation and inhibition
acting at several levels (Toates 2009; Berridge 2004 on incentive
motivation). In primates, hormones change motivation rather than ability,
and social context decides whether motivation becomes behaviour (Wallen
2001). In women, within-cycle sexual desire rises with estradiol and falls
with progesterone (Roney & Simmons 2013). Puberty timing and early fertility
depend on energetics (Ellison 2003) and differ between small-scale
societies (Walker et al. 2006). Partner choice in humans favours the
familiar and bonded, with an aversion between those reared together
(Lieberman et al. 2007).

**Mechanism.** Sexual interest toward person `j`:

    S_j = sens(hormones) × incentive_j − inhibition

- `sens` is zero before puberty and follows the body's hormone signals
  after it (#66). It is not a counter that grows with calm.
- `incentive_j` is learned: bond and familiarity with `j`, positive past
  experience with `j`, health cues, minus the co-rearing aversion
  (kept from v0 as an innate learning mechanism).
- `inhibition`: fear (including neophobia toward an unfamiliar `j`),
  pain, illness, large drive deviations, distress of own infant, and,
  once the moral layer exists, anticipated social cost.

`Court(j)` is an option whose value is `S_j` (with the learned reward of
mating as a positive outcome). Mating still requires both to choose `Mate`
toward each other (core rule), so the partner's mind must also find it
valuable.

**Why no mating in the first minutes.** In a world started with the
"Group" preset, all adults are strangers: `incentive_j` is near zero
(no bond, no familiarity) and neophobia inhibits. Hormonal sensitivity is
cyclic and not high every day. Nothing else pushes toward courtship.
Pairs may form over weeks as familiarity and bonds grow. With the band of
#67, existing pairs start with bonds, and they mate when their bodies and
moods allow, as they would.

**Until #66 lands.** Without hormones from the body there is no correct
`sens`. Proposed: in v1 worlds, courtship is disabled until #66 provides
the signals (question 1). Old worlds keep v0.

**State.** Per person: incentive components are part of the record. Per
agent: last hormone readings.

**Needs from the body.** #66: puberty, cycle, pregnancy, lactation as
hormone-like signals in `Observation`; the core rule of mutual `Mate`
stays.

**Cost.** One term per adult of the other sex in sight: negligible.

**Falsifying experiment.** `first-matings`: preset "Group" (strangers)
and band preset (#67), 6 seeds × 3 years, v0 against v1 at step 6.
Indicators: time from world start to first mating per pair, share of
matings between partners who had spent less than N days near each other,
age at first birth against forager data in `docs/research/08-people-start.md`.
Predictions: no mating among strangers in the first days (v0: first
day); matings in the band concentrated in bonded pairs; first births
shift toward the documented ages. If matings occur in the first day among
strangers, something other than the mind drives them, and the cause
record must show what.

### 6.8 Social cognition: recognition, empathy, reciprocity, reputation

**Evidence.** Empathy in the broad sense, from emotional contagion to
concern, rests on the perception of another's state activating one's own
representation of it, and is stronger toward the familiar and bonded
(Preston & de Waal 2002). Prosocial learning (learning which acts benefit
another) has its own prediction-error signals, and its speed relates to
trait empathy (Lockwood et al. 2016). Reciprocal altruism needs
recognition, memory of past exchanges and a response to cheating (Trivers
1971). Indirect reciprocity works through reputation: helping those who
help others (image scoring, Nowak & Sigmund 1998). Human cooperation
with non-kin is sustained by strong reciprocity and by punishment of
defectors (Fehr & Fischbacher 2003), and inequity matters (Fehr & Schmidt
1999).

**Mechanism.**

*Empathy.* When a person `j` is in sight with a visible state (distress
cry, looks ill, later expressions of fear or pain), that state enters the
observer's appraisal as an event with valence scaled by
`empathy_weight × bond_j` (contagion), and options that relieve `j`'s
state earn the relief as reward (concern). Empathy weight is innate,
scaled by the sociability gene.

*Reciprocity ledger.* `given` and `received` per person, in units of
need reduction (a bite given counts the giver's estimate of what it
relieved). The value of helping `j` includes the expected return,
learned from `j`'s history; a large negative balance lowers trust and
the value of helping `j`.

*Image.* What the agent has seen `j` do to others (help or harm) updates
`image_j`. Helping those with a good image is valued above helping those
with a bad one.

*Reputation through others' words* needs language (#54) and is out of
scope for v1.

**Needs from the world.** The social layer is inert unless there are acts
that help or harm and that others can see. Today the only giving act is
`Feed` to a child. Needed (question 3): `Give(person)` (food to any
adjacent agent), seeing that someone gave or took (an observation field),
and later `Take`, `Threaten`, `Touch` (grooming, comforting). Each is a
world rule with its own cost and consequence, recorded in
`docs/living-world.md`.

**Cost.** Per person in sight a few terms: within the person lookup,
total under 0.3 µs.

**Falsifying experiment.** `reciprocity`: with `Give` available, band
preset, 6 seeds × 10 years. Indicator: probability that A gives to B as a
function of B's past giving to A, and of B's giving to others seen by A,
controlling for kinship and bond. Prediction: positive dependence on
both. Variant `brain.ledger=false`: no dependence. If giving among non-kin
is independent of the ledger in the full model, reciprocity is not
operating.

### 6.9 Moral emotions: guilt, shame, pride; honour and conscience

**Evidence.** Guilt, shame and pride are self-conscious emotions that
regulate behaviour toward others (Tangney, Stuewig & Mashek 2007).
In game theory, guilt aversion is the cost one feels for letting down
another's expectations (Battigalli & Dufwenberg 2007). In evolutionary
models, agents that accumulate guilt for defections and pay to change
their behaviour can sustain cooperation; guilt that is "social" (felt only
when the partner also feels guilt) is less exploitable than guilt felt
regardless (Pereira et al. 2017; Cimpeanu, Pereira & Han 2023, arXiv
2302.09859). Shame tracks, across cultures, how much an act or trait
would lower others' valuation of the person (Sznycer et al. 2016), and
pride tracks how much it would raise it (Sznycer et al. 2017). Punishment
of norm violators can stabilise cooperation in groups, and also any other
norm (Boyd & Richerson 1992; Boyd, Gintis, Bowles & Richerson 2003).
Boehm (2012) argues that conscience evolved in egalitarian foragers as
the internalisation of group sanctions: one learns to fear disapproval
before anyone disapproves.

**Mechanism.** No moral rules are written in. Three learned quantities
add terms to the value of options:

1. *Guilt* (anticipated and felt). For an option that affects person `j`,
   the predicted change in `j`'s state (from the agent's own model of
   what the act does to someone, learned from seeing others' reactions)
   weighted by `bond_j` and empathy. When the agent's act was followed by
   `j`'s visible distress, a guilt episode is written (agency = self,
   valence negative through empathy), and the cost of repeating that act
   toward `j` and toward similar others rises. Following Cimpeanu et al.,
   guilt accumulates and, past a level, makes repair options (giving,
   staying near, comforting) valuable: the cost of guilt is paid by
   changing behaviour.
2. *Shame and pride* (social valuation). Each agent tracks its `regard`
   from each person: how they treat it (approach, avoid, give, take,
   threaten). A *norm model* learns, per act kind and context, the
   expected change in regard from witnesses (sum over persons in sight
   weighted by how much the agent values their regard, i.e. bond and
   their standing). Expected loss of regard is a cost (shame), expected
   gain a reward (pride). Felt shame after an act lowers the agent's
   approach to witnesses for a while (hiding), which is the observable
   sign.
3. *Conscience*. The norm model is applied whether or not anyone is in
   sight, with a weight that grows the more consistently the agent has
   seen the act disapproved (internalisation). An act always disapproved
   becomes costly to do even alone; an act whose disapproval was never
   observed costs nothing. This is Boehm's account as an algorithm.

*Honour* is the weight an agent puts on its regard, combined with the
learned value of retaliation: an agent that is harmed and does nothing
learns lower regard from witnesses (others take more); retaliation, when
it exists as an act, can restore regard. Whether a culture of honour
emerges then depends on the world (how easily things can be taken, how
visible acts are), not on a parameter named "honour". The gene-level
parameters are only the regard weight and empathy weight.

*Refusal and fear toward the traveller* also pass through this layer: an
agent who was shamed for approaching strangers (others avoided it after)
learns a social cost for doing so.

**State.** Per person `regard` (already in the record); norm model:
a table `N[act kind, context bucket]` of expected regard change and a
count (≤ 1 KB); guilt accumulator per person for the top few.

**Needs from the world.** Acts with social consequences visible to others
(question 3); expressions (question 4). Until they exist, this layer is
built and tested only in the lab with synthetic observations, and is off
in the world.

**Cost.** One norm lookup per candidate social option: under 0.1 µs.

**Falsifying experiments.** `guilt-ablation`: with `Give` and `Take`
available, compare full v1 with `brain.guilt=0`. Predictions from the
model and from Cimpeanu et al.: guilt-prone populations take less from
bonded others and repair more after taking; the difference is larger
toward bonded than toward unbonded others. `witness`: the frequency of
taking when witnesses are in sight versus alone, as a function of how
long the population has lived together. Shame predicts fewer takings in
front of witnesses from the start; conscience predicts the gap between
witnessed and alone closes over time as norms are internalised. If takings
alone never fall, there is no internalisation, and the conscience
mechanism is falsified in this world.

## 7. Determinism, purity and cost

### 7.1 Determinism

The brain lives outside the core; its decisions enter the world only as
logged inputs, so replay never needs the brain (`crates/genesis-brain/src/lib.rs`).
Even so, v1 keeps the guarantees v0 gives today, because checkpoint and
resume must decide exactly as an uninterrupted run, and because the lab
compares variants on the same seeds:

- **Integer only.** All mind state is integers: needs on the observation
  scale, affect and values in Q16.16 `i32`, accumulators in `i64`,
  genes in ‰. Multiplications are widened to `i64`/`i128` and shifted
  back; every operation that can overflow is saturating; division by
  zero is impossible by construction (`max(1)`). Logarithms are integer
  (`63 − leading_zeros`) with a fixed fractional table if needed; no
  exponentials, softmax or square roots.
- **Keyed randomness.** Exploration noise and tie-breaking draw from
  `rng::stream(seed, salt, Subsystem::Brain, agent, tick)`; a stream has
  no state to save. Noise is added to integer option values (an integer
  Gumbel-like perturbation from a fixed table), then argmax with ties
  broken by option id.
- **Order.** Agents in ascending id; options sorted by kind and target;
  persons and episodes in sorted vectors or `BTreeMap`; no `HashMap`.
- **Checkpoint.** The whole mind state serialises; the format carries the
  brain version; an older version is refused as another brain (as v0
  does).
- **No floats in core.** The core receives only `Decision` and, with #63,
  the cause record, both integer. The purity test
  (`crates/genesis-core/tests/purity.rs`) is unchanged.

### 7.2 Cost

Measured today (`docs/living-world.md`, speed tables): 60 agents with
brain v0 run at about 2 900–3 300 ticks/s, with the brain taking about
30 % of the time, i.e. about 1.7 µs per agent per tick. The floor is
2 100 ticks/s. At 2 100 ticks/s a tick has 476 µs; the non-brain part at
60 agents takes about 230 µs, leaving about 4 µs per agent per tick for
the mind. At 2 100 ticks/s and 60 s per tick the world still runs about
126 000 times faster than real time.

| Part | Per agent per tick (target) | How it is kept small |
| --- | --- | --- |
| Interoception, drives | 0.05 µs | 6 variables |
| Appraisal, affect | 0.2 µs | events only |
| Persons in sight (lookup, bonds, empathy, ledger) | 0.5 µs | sorted vector of 64, binary search |
| Model-free scoring of ~20 options | 0.3 µs | table lookups |
| Model-based evaluation | 1.0 µs on average | only when uncertain or new; otherwise cached |
| Fear, curiosity, moral terms | 0.2 µs | one term per option |
| Motor (v0 navigation) | as today | reused |
| Slow loop (consolidation, norms) | 0.3 µs amortised | during sleep or hourly |
| **Total** | **≈ 2.5–4 µs** | |

Memory: about 30 KB per agent (Q table 16 KB dense or less sparse,
episodes 8 KB, persons 4 KB, rest small); 60 agents need under 2 MB.

Every step in section 9 is measured with `genesis bench --agents 60`; a
step that pushes the 60-agent speed below 2 100 ticks/s is not merged
until the cost is found.

## 8. Explainability: the cause record

Issue #63 asks that every action answer "why?" from the record. Mind v1
produces, with every `Decision`, a `Cause`:

```
Cause {
  option: OptionKind, target: Target,       // what it is doing
  started: Tick,                            // since when (commitment)
  controller: MF | MB | Episodic | Innate,  // who decided
  terms: [(Term, i32); ≤ 8],                // largest terms of the value
  runner_up: (OptionKind, Target), margin: i32,
  memory: [Ref; ≤ 3],                       // episode, place or person ids
  affect: (valence i16, arousal u16, state: EmotionTag),
}
```

`Term` is an enum of the value components: drive reduction per variable
(thirst, hunger, energy, heat, cold, pain, malaise), attachment
(proximity to P, separation from P), care (relief of child C), social
(expected return, image), curiosity (learning progress, novelty), fear
(threat from P or place, novelty), effort, moral (guilt toward P, shame
before witnesses, conscience). Values are the integer contributions.

Rendered for the observer (example): "Going to the pool 2.1 km west
(since 06:40): thirst −310, heat −40, effort +60; decided by habit
(model-free). Instead of: staying with her son (attachment +180), margin
70. Memory: drank there 3 days ago." Or: "Walking away from the
stranger: fear (unfamiliar, never seen before) −420, curiosity +150; no
companion nearby (no secure base)."

The record is a fixed-size integer structure (about 64 bytes), written to
the decision log next to the action when #63 lands, so it replays and is
identical on every machine. It does not enter the world state or the
golden hash beyond the log format. A test checks for each decision that
the recorded terms sum to the chosen option's value and that the
runner-up's value is the recorded margin below it: the cause cannot lie.

## 9. Implementation order

Every step: a new brain version behind the `Brain` trait; v0 untouched;
lab experiment against v0 and against the previous step on the same 6
seeds (short runs of 1 year for each PR, the long 30-year run at the end
of a milestone); mechanical checks (tests, determinism, checkpoint
resume, speed); behavioural indicators recorded with causes, not tuned to
targets. Each step lists what is retired from v0.

| Step | Content | Depends on | Retired from v0 |
| --- | --- | --- | --- |
| 0 | Cause records for v0 (honest "rule R fired"); lab indicators for the mind (time in critical need, distances to carers, matings by familiarity, approach latency) | #63, #16 | nothing |
| 1 | v1 skeleton: options, commitment, interoception, homeostatic drive, model-based valuation over v0's memory, v0 navigation as motor. Social and care behaviour delegated to v0 code, tagged `Innate/legacy` in the cause | 0 | thirst, hunger, fatigue and thermal thresholds (`THIRST_*`, `HUNGER_*`, `ENERGY_*`, `NIGHT_*`, `WAKE_*`, `CRITICAL_*`, `FEEL_*`, `CORE_*` as decision thresholds), sickness-behaviour rules (`ILL_WATER_RANGE`, `HUNGER_ILL_EXPLORE`) |
| 2 | Model-free learning and arbitration; episodic memory and consolidation; one place store | 1 | `COOL_SET_OFF*`, `SWITCH_CELLS`, `UNITS_COUNTED`, `FOOD_PER_GLANCE` as fixed scores |
| 3 | Affect by appraisal; neophobia; curiosity by learning progress | 2 | `UNSEEN_WORTH`, `STALE`; `SHY_STEP` becomes the innate disgust valence; `LIMP_SORE` becomes learned (pain while walking is a cost) |
| 4 | Persons, familiarity, recognition by distance | 3, question 2 | v0 `Bond` fields move into person records |
| 5 | Attachment: bonds, proximity under fear, separation, grief; care through empathic distress at the cry; place attachment | 4, #67 | nursing schedule (`NURSE_*`), carrying and waiting rules (`CARRY_UNTIL`, `STAY_NEAR*`, `HAND_BACK_RANGE`, `HELP_LOST`, `NIGHT_FETCH`, `TODDLER_AGE`), feeding rules (`FEED_*`, `SHARE_PERMILLE`), adoption (`ORPHAN_AFTER`, `MOTHER_LAPSE`), children in the dark (`wait_in_dark`, `close_at_dusk`), camp rules (`AWAY_NIGHTS`, `ALONE_NIGHTS`, `SETTLE_NIGHTS`, `OLD_CAMP_NIGHTS`, `DUSK_MARGIN`, `TIRED_EVENING`, `DAY_RANGE`, `LEAN_*`) |
| 6 | Sexual motivation from hormones and partner incentive | 4, 5, #66 | `URGE_*`, `APPEAL_*`, `FAMILIAR_MAX`, `MATED_MAX`, `ILL_PENALTY`, `PAIR_*`, `COURT_*`; paternity windows (`MATE_YOUNG_*`) become learned association |
| 7 | Social layer: empathy beyond the cry, reciprocity ledger, image | 5, question 3 (`Give`, seen giving) | nothing left in v0 |
| 8 | Moral emotions: guilt, shame, pride, norm model, conscience | 7, questions 3–4 | — |
| 9 | Traveller readiness: the `stranger` experiment passes with a visitor body | 3–8, #70 | — |

Steps 1–3 can be done without any change to the core. Steps 4–8 need the
core changes named in the questions. If a step makes the world worse on a
mechanical check, it is not merged; if it makes a world number worse
(survival, births), the cause is traced and recorded first, and the owner
decides.

The v0 code delegated in step 1 is removed piece by piece in steps 3–6.
At the end of step 6 the innate package of section 4.3 is all that remains
of situation-specific design, and `docs/living-world.md` lists it.

## 10. Open questions for the owner

1. **Mating before #66.** Until the body provides hormones, should v1
   worlds have no courtship at all (recommended: nothing in the mind
   should produce it without a body cause), or keep the v0 urge as a
   tagged legacy rule?
2. **Recognition by distance.** Should the senses give a person's identity
   only within a short range (faces), and only "someone" of a size, sex
   and stage farther away? Recommended: yes. Without it there are no
   strangers at a distance, no misrecognition, and no approach to see who
   it is.
3. **Acts with social consequences.** May the core gain `Give(person)`
   (food to any adjacent agent), a visible "was given / took" event, and
   later `Take`, `Threaten` and `Touch`? Without them the social and moral
   layers have nothing to act on and stay off in the world.
4. **Visible expressions.** Should an agent's affect be visible to others
   (fear, distress, anger, calm), produced through the logged decision as
   an expression channel so that it replays? Recommended: yes; empathy,
   social learning of fear and shame depend on it.
5. **The innate package.** Is the list in section 4.3 acceptable as the
   whole of what agents are born with in v1 (drives, ways of learning,
   appraisal, the attachment system, kin cues, hormonal gating, empathic
   coupling, temperament)?
6. **Speed budget.** Is the floor of 2 100 ticks/s at 60 agents (about
   4 µs per agent per tick for the mind) acceptable, or must v1 hold the
   current 3 000?

## 11. References

Each source below was located and its bibliographic data checked against
the publisher, PubMed/PMC, arXiv or an institutional repository on
6 December 2026. Where a DOI could not be confirmed, none is given.

Anderson, J. R., & Schooler, L. J. (1991). Reflections of the environment
in memory. *Psychological Science*, 2(6), 396–408.
doi:10.1111/j.1467-9280.1991.tb00174.x

Battigalli, P., & Dufwenberg, M. (2007). Guilt in games. *American
Economic Review*, 97(2), 170–176. doi:10.1257/aer.97.2.170

Berridge, K. C. (2004). Motivation concepts in behavioral neuroscience.
*Physiology & Behavior*, 81(2), 179–209.
doi:10.1016/j.physbeh.2004.02.004

Blundell, C., et al. (2016). Model-free episodic
control. arXiv:1606.04460.

Boehm, C. (2012). *Moral Origins: The Evolution of Virtue, Altruism, and
Shame*. New York: Basic Books. ISBN 978-0-465-02048-5.

Bowlby, J. (1969). *Attachment and Loss, Vol. 1: Attachment*. London:
Hogarth Press; New York: Basic Books.

Boyd, R., & Richerson, P. J. (1992). Punishment allows the evolution of
cooperation (or anything else) in sizable groups. *Ethology and
Sociobiology*, 13(3), 171–195. doi:10.1016/0162-3095(92)90032-Y

Boyd, R., Gintis, H., Bowles, S., & Richerson, P. J. (2003). The
evolution of altruistic punishment. *PNAS*, 100(6), 3531–3535.
doi:10.1073/pnas.0630443100

Brooker, R. J., et al. (2013). The development of stranger fear in
infancy and toddlerhood: normative development, individual differences,
antecedents, and outcomes. *Developmental Science*, 16(6), 864–878.
doi:10.1111/desc.12058

Cañamero, D. (1997). Modeling motivations and emotions as a basis for
intelligent behavior. In *Proceedings of the First International
Conference on Autonomous Agents (Agents '97)*, ACM.

Cimpeanu, T., Pereira, L. M., & Han, T. A. (2023). Co-evolution of social
and non-social guilt in structured populations. arXiv:2302.09859.

Coan, J. A., & Sbarra, D. A. (2015). Social baseline theory: the social
regulation of risk and effort. *Current Opinion in Psychology*, 1, 87–91.
doi:10.1016/j.copsyc.2014.12.021

Craig, A. D. (2002). How do you feel? Interoception: the sense of the
physiological condition of the body. *Nature Reviews Neuroscience*, 3,
655–666. doi:10.1038/nrn894

Daw, N. D., Niv, Y., & Dayan, P. (2005). Uncertainty-based competition
between prefrontal and dorsolateral striatal systems for behavioral
control. *Nature Neuroscience*, 8, 1704–1711. doi:10.1038/nn1560

Eldar, E., Rutledge, R. B., Dolan, R. J., & Niv, Y. (2016). Mood as
representation of momentum. *Trends in Cognitive Sciences*, 20(1), 15–24.
doi:10.1016/j.tics.2015.07.010

Ellison, P. T. (2003). Energetics and reproductive effort. *American
Journal of Human Biology*, 15(3), 342–351. doi:10.1002/ajhb.10152

Fehr, E., & Fischbacher, U. (2003). The nature of human altruism.
*Nature*, 425, 785–791. doi:10.1038/nature02043

Fehr, E., & Schmidt, K. M. (1999). A theory of fairness, competition, and
cooperation. *Quarterly Journal of Economics*, 114(3), 817–868.
doi:10.1162/003355399556151

Feldman, R. (2012). Oxytocin and social affiliation in humans. *Hormones
and Behavior*, 61(3), 380–391. doi:10.1016/j.yhbeh.2012.01.008

Gagliardi, M. (2022). Human attachment as a multi-dimensional control
system: a computational implementation. *Frontiers in Psychology*, 13,
844012. doi:10.3389/fpsyg.2022.844012

Gottlieb, J., Oudeyer, P.-Y., Lopes, M., & Baranes, A. (2013).
Information-seeking, curiosity, and attention: computational and neural
mechanisms. *Trends in Cognitive Sciences*, 17(11), 585–593.
doi:10.1016/j.tics.2013.09.001

Hazan, C., & Shaver, P. (1987). Romantic love conceptualized as an
attachment process. *Journal of Personality and Social Psychology*,
52(3), 511–524. doi:10.1037/0022-3514.52.3.511

Hill, K. R., Walker, R. S., et al. (2011). Co-residence patterns in hunter-gatherer societies show unique
human social structure. *Science*, 331, 1286–1289.
doi:10.1126/science.1199071

Kagan, J., Reznick, J. S., & Snidman, N. (1988). Biological bases of
childhood shyness. *Science*, 240(4849), 167–171.
doi:10.1126/science.3353713

Keramati, M., Dezfouli, A., & Piray, P. (2011). Speed/accuracy trade-off
between the habitual and the goal-directed processes. *PLoS Computational
Biology*, 7(5), e1002055. doi:10.1371/journal.pcbi.1002055

Keramati, M., & Gutkin, B. (2014). Homeostatic reinforcement learning for
integrating reward collection and physiological stability. *eLife*, 3,
e04811. doi:10.7554/eLife.04811

Lengyel, M., & Dayan, P. (2007). Hippocampal contributions to control:
the third way. In *Advances in Neural Information Processing Systems 20
(NIPS 2007)*.

Lerner, J. S., Li, Y., Valdesolo, P., & Kassam, K. S. (2015). Emotion and
decision making. *Annual Review of Psychology*, 66, 799–823.
doi:10.1146/annurev-psych-010213-115043

Lieberman, D., Tooby, J., & Cosmides, L. (2007). The architecture of
human kin detection. *Nature*, 445, 727–731. doi:10.1038/nature05510

Lockwood, P. L., Apps, M. A. J., Valton, V., Viding, E., & Roiser, J. P.
(2016). Neurocomputational mechanisms of prosocial learning and links to
empathy. *PNAS*, 113(35), 9763–9768. doi:10.1073/pnas.1603198113

Marsella, S. C., & Gratch, J. (2009). EMA: A process model of appraisal
dynamics. *Cognitive Systems Research*, 10(1), 70–90.
doi:10.1016/j.cogsys.2008.03.005

Moerland, T. M., Broekens, J., & Jonker, C. M. (2018). Emotion in
reinforcement learning agents and robots: a survey. *Machine Learning*,
107, 443–480. doi:10.1007/s10994-017-5666-0

Moors, A., Ellsworth, P. C., Scherer, K. R., & Frijda, N. H. (2013).
Appraisal theories of emotion: state of the art and future development.
*Emotion Review*, 5(2), 119–124. doi:10.1177/1754073912468165

Nave, G., Camerer, C., & McCullough, M. (2015). Does oxytocin increase
trust in humans? A critical review of research. *Perspectives on
Psychological Science*, 10(6), 772–789. doi:10.1177/1745691615600138

Nowak, M. A., & Sigmund, K. (1998). Evolution of indirect reciprocity by
image scoring. *Nature*, 393, 573–577. doi:10.1038/31225

Öhman, A., & Mineka, S. (2001). Fears, phobias, and preparedness: toward
an evolved module of fear and fear learning. *Psychological Review*,
108(3), 483–522. doi:10.1037/0033-295X.108.3.483

Olsson, A., & Phelps, E. A. (2007). Social learning of fear. *Nature
Neuroscience*, 10, 1095–1102. doi:10.1038/nn1968

Oudeyer, P.-Y., & Kaplan, F. (2007). What is intrinsic motivation? A
typology of computational approaches. *Frontiers in Neurorobotics*, 1, 6.
doi:10.3389/neuro.12.006.2007

Oudeyer, P.-Y., Kaplan, F., & Hafner, V. V. (2007). Intrinsic motivation
systems for autonomous mental development. *IEEE Transactions on
Evolutionary Computation*, 11(2), 265–286. doi:10.1109/TEVC.2006.890271

Pereira, L. M., Lenaerts, T., Martinez-Vaquero, L. A., & Han, T. A.
(2017). Social manifestation of guilt leads to stable cooperation in
multi-agent systems. In *Proceedings of the 16th International Conference
on Autonomous Agents and Multiagent Systems (AAMAS 2017)*.

Preston, S. D., & de Waal, F. B. M. (2002). Empathy: its ultimate and
proximate bases. *Behavioral and Brain Sciences*, 25(1), 1–20.
doi:10.1017/S0140525X02000018

Roney, J. R., & Simmons, Z. L. (2013). Hormonal predictors of sexual
motivation in natural menstrual cycles. *Hormones and Behavior*, 63(4),
636–645.

Russell, J. A. (1980). A circumplex model of affect. *Journal of
Personality and Social Psychology*, 39(6), 1161–1178.
doi:10.1037/h0077714

Rutledge, R. B., Skandali, N., Dayan, P., & Dolan, R. J. (2014). A
computational and neural model of momentary subjective well-being.
*PNAS*, 111(33), 12252–12257. doi:10.1073/pnas.1407535111

Scherer, K. R. (2009). The dynamic architecture of emotion: evidence for
the component process model. *Cognition and Emotion*, 23(7), 1307–1351.
doi:10.1080/02699930902928969

Sterling, P. (2012). Allostasis: a model of predictive regulation.
*Physiology & Behavior*, 106(1), 5–15. doi:10.1016/j.physbeh.2011.06.004

Sutton, R. S., Precup, D., & Singh, S. (1999). Between MDPs and
semi-MDPs: a framework for temporal abstraction in reinforcement
learning. *Artificial Intelligence*, 112(1–2), 181–211.
doi:10.1016/S0004-3702(99)00052-1

Sznycer, D., Tooby, J., Cosmides, L., Porat, R., Shalvi, S., & Halperin,
E. (2016). Shame closely tracks the threat of devaluation by others, even
across cultures. *PNAS*, 113(10), 2625–2630.
doi:10.1073/pnas.1514699113

Sznycer, D., et al. (2017). Cross-cultural regularities in the
cognitive architecture of pride. *PNAS*, 114(8), 1874–1879.
doi:10.1073/pnas.1614389114

Tangney, J. P., Stuewig, J., & Mashek, D. J. (2007). Moral emotions and
moral behavior. *Annual Review of Psychology*, 58, 345–372.
doi:10.1146/annurev.psych.56.091103.070145

Toates, F. (2009). An integrative theoretical framework for understanding
sexual motivation, arousal, and behavior. *Journal of Sex Research*,
46(2–3), 168–193. doi:10.1080/00224490902747768

Trivers, R. L. (1971). The evolution of reciprocal altruism. *Quarterly
Review of Biology*, 46(1), 35–57. doi:10.1086/406755

Tulving, E. (2002). Episodic memory: from mind to brain. *Annual Review of
Psychology*, 53, 1–25. doi:10.1146/annurev.psych.53.100901.135114

Walker, R., Gurven, M., Hill, K., et al. (2006). Growth rates and life
histories in twenty-two small-scale societies. *American Journal of Human
Biology*, 18(3), 295–311. doi:10.1002/ajhb.20510

Wallen, K. (2001). Sex and context: hormones and primate sexual
motivation. *Hormones and Behavior*, 40(2), 339–357.
doi:10.1006/hbeh.2001.1696

Wilson, M. L., & Wrangham, R. W. (2003). Intergroup relations in
chimpanzees. *Annual Review of Anthropology*, 32, 363–392.
doi:10.1146/annurev.anthro.32.061002.120046

Young, L. J., & Wang, Z. (2004). The neurobiology of pair bonding.
*Nature Neuroscience*, 7, 1048–1054. doi:10.1038/nn1327

Zajonc, R. B. (1968). Attitudinal effects of mere exposure. *Journal of
Personality and Social Psychology*, 9(2, Pt. 2), 1–27.
doi:10.1037/h0025848
