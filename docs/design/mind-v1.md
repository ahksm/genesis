# Mind v1: drives, affect, memory, attachment, social and moral layers

Design document for issue #65. Status: proposal, revised on 2026-12-07
after the owner's answers to the open questions; the answers are recorded
as decisions in section 10 and are reflected in sections 4–9. Nothing in
this document changes the world. Implementation follows in separate
issues, step by step (section 9).

Related: #58 (world model, planning, reasoning), #63 (decision log,
"why"), #66 (hormones, puberty, reproductive cycle), #67 (starting band
with kin and shared history), #70 (the traveller), #45–#47 (signal grid,
sight, hearing), #15 (number registry), #16 (lab), #54 (language).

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
   - 6.10 Acts toward others: help, harm, violence and death
   - 6.11 Expression: intensity, display, concealment and leakage
   - 6.12 Deception as an emergent use of signals
7. Determinism, purity, cost and experimental controls
   - 7.1 Determinism
   - 7.2 Cost
   - 7.3 Experimental controls: every trait a per-agent parameter
8. Explainability: the cause record
9. Implementation order
10. Decisions by the owner (2026-12-07)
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
as threat, not a rule about strangers. Who someone is, is never given:
the senses deliver features whose resolution falls with distance
(silhouette, posture, gait, colour, voice, and the face only close), and
identity is an inference the agent learns to make. The repertoire of acts
toward others is complete in kind, from giving and touching to striking
and killing, each with consequences in the body; feelings have graded
intensity, their display is a choice that can fail (leakage), and
deception is not innate but can arise as a learned use of display. Every
innate capacity, bias and temperament value is a parameter that the lab
can set per agent, recorded in the world's passport. Every decision
carries a cause record for the "why" log (#63). Everything stays integer
and deterministic, within about 4 µs per agent per tick. Implementation
is in eleven steps after a preparatory step 0, each runnable, each
compared with v0 in the lab, each retiring named v0 rules. The owner's
decisions of 2026-12-07 are in section 10.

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

The owner accepted this list as the whole of the innate mind in v1
(section 10, decision 5). Three clarifications follow from the other
decisions. First, the senses and the body are not part of the innate
*mind*: what the eyes resolve at a distance (6.4), the ability to move
one's face and body independently of what one feels (6.11), and the acts
the body can perform (6.10) are capacities of body and senses, recorded
in `docs/living-world.md` with the world rules, as walking and seeing are
today. Second, item 7 couples the observer to the *perceived display* of
another, not to the other's true state; what a display means is learned
(6.11). Third, no concept of any use of these capacities is innate: not
recognising a person by her clothes, not threatening, not lying. Each
item and each capacity has a strength that the lab can set per agent,
including zero (7.3).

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
  (6.7); absent from v1 worlds until #66 provides hormones (decision 1).
- `Inspect(figure)`: approach or watch a distant figure until who it is
  becomes clearer (6.4).
- Acts toward others, with core support (6.10): `Give`, `Take`, `Touch`,
  `Threaten`, `Strike`, and `Fight` (repeated striking until the other
  flees, yields or falls).
- Every option carries an expression component: show what is felt, damp
  it, or show something else (6.11).

A "person" as the target of an option is the mind's best hypothesis about
a perceived figure, not an entity id (6.4); the core resolves the target
from the percept the decision refers to.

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

Each state has a graded *intensity* (0..=1 000 ‰), not an on/off tag: the
size of the appraisal that produced it (for anger, the size of the loss
caused by the other times the control the agent appraises; for fear, the
expected harm times uncertainty), integrated and decaying with the same
half-life as arousal. Intensity, not the tag alone, scales the effect on
choice below, how hard the feeling is to hide (6.11) and how strongly an
observer is affected by it (6.8).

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
consecutive observations; nothing new. For others' affect (6.8) the
expression channel of 6.11 (decision 4).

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
             trust: i32,
             profile: Profile,   // expected features, see below
             cue_trust: i32 }    // how far their displays have
                                 // predicted their acts (6.11, 6.12)

*Recognition: identity is an inference* (decision 2). Today
`AgentObs.id` gives the perfect identity of anyone in sight at any
distance. The owner rejected the alternative proposed in the first draft,
a rule that gives identity within a short range and "someone" beyond it.
In life one sees a silhouette at a distance; with good enough sight and a
clear line one can make out more (how a person walks, what they wear, a
bright colour), and one learns by oneself that these can tell who it is.
If people agree beforehand that one of them will wear red, a red dot in
the distance is that person; but nobody is born knowing that a colour can
mean a person. So the design separates two things that `AgentObs.id`
fuses:

1. *Perception* (body and senses, in the core): what features of a figure
   reach the eye or ear, each with a resolution that falls with distance,
   light, obstacles and the observer's acuity.
2. *Identification* (mind): which known individual, if any, those
   features most probably belong to, with an explicit uncertainty, learned
   from experience.

*What the senses deliver.* The sight rules (#46) already use Johnson's
criteria (Johnson 1958): at the eye's daytime acuity of 1′ (one period =
2′), an object is detected at 50 % when its critical size spans 1 period,
its kind is recognised at 4 periods and the individual object identified
at 6.4 periods. For a standing adult (critical size 0.75 m) these give
about 1 290 m, 322 m and 201 m. The same arithmetic, with the feature's
own size and the number of periods it needs, sets the range of each
feature:

| Feature | Resolved when | Range at normal acuity, day (estimate) | Evidence |
| --- | --- | --- | --- |
| A figure, moving or not | detection / recognition criterion (as in #46) | moving: whole sight radius; still: 322 m | Johnson 1958; #46 |
| Size and stature, silhouette, posture (standing, lying, carrying, limping) | recognition criterion on the body | 322 m | Johnson 1958 |
| Gait (stride, speed, rhythm, asymmetry) | identification criterion on the body, only while the figure walks, over several ticks | about 200 m | Biological motion is seen from the movement of the joints alone (Johansson 1973); friends are recognised from point-light walkers without other cues (Cutting & Kozlowski 1977); gait identifies people learned from video, also in dusk-like light and point-light displays, and from a single brief view above chance (Stevenage, Nixon & Vince 1999) |
| Colour of a large patch (body colour, later clothing or body paint) | the patch spans at least half a period of the finest *chromatic* grating; chromatic acuity is about 11–12 cycles/deg, far coarser than luminance acuity (Mullen 1985) | a 0.5 m patch: about 630–690 m (upper bound at high colour contrast); a 0.1 m band: about 130 m; none at night | Mullen 1985 |
| Face (identity, fine expression) | only close | identification of familiar faces falls to 75 % at about 10 m and 25 % at about 23 m in daylight (Loftus & Harley 2005): in the world's grid, own and adjacent patches only | Loftus & Harley 2005 |
| Voice (pitch, timbre) | heard (hearing, #47), whatever the line of sight | by audibility | hearing rules of #47 |

The numbers are estimates to be fixed, with sources, in the core issue
that implements them; the principle is that every feature has a physical
size and a required resolution, and the eye's acuity (the `sight` gene),
light and the line of sight do the rest. Two consequences follow without
any rule: whole-body features carry most of the identity at a distance,
as they do for people (when faces are uninformative, observers recognise
people from the body without being aware of it: Rice et al. 2013); and a
large, saturated, distinctive colour is the feature that carries farthest,
which is what makes the owner's "red dot" possible.

Most of these features need a source in the body: stature, build, sex and
stage exist; posture and limping exist (`carried`, lying, `visibly_ill`);
gait follows from stature, age, load and injury, plus a small heritable
individual signature; face and voice need heritable signatures; colour of
body or hair needs heritable appearance traits, and clothing or body paint
need materials that the world does not yet have (section 10, open
question A).

*What the mind does with them.* Each person record holds a `Profile`:
for each feature, a running mean and spread of what has been seen of that
person, and a learned *validity*: how well this feature, for this person
and in general, has predicted who the figure turned out to be when it was
later seen close (face, voice, or being beside them). For a figure in
sight, the mind scores each known person by how well the resolved
features match the profile (each feature weighted by its validity;
unresolved features contribute nothing), times a prior from where and
with whom the person was last seen and how far they could have gone
since. The result is a short ranked list of hypotheses with integer
confidences, plus "someone unknown". Values of options that depend on who
it is are expectations over these hypotheses. Uncertainty itself has
value: `Inspect(figure)` earns the curiosity bonus of 6.5 for the
information it is expected to give, so approaching "to see who it is"
needs no rule.

Everything in the owner's example then arises from learning, not design.
If a person always shows the same distinctive colour, its validity for
that person rises because it keeps predicting the close-range identity,
and the colour begins to identify her at ranges where nothing else can.
No agreement is needed for that. An *agreed* signal ("I will wear red")
needs a way to say it, which waits for language (#54); conventions of
that kind are known to emerge among people from local interactions
without central coordination (Centola & Baronchelli 2015) and, in
signalling games, from simple reinforcement learning (Lewis 1969;
Skyrms 2010). Misrecognition, approaching a stranger thought to be a
friend, and impersonation (wearing another's colour, once colour can be
worn) follow from the same inference.

*Keeping the mind honest.* The v1 adapter turns `Observation` into
percepts that carry features and no entity id; v1 code never sees
`AgentObs.id` (v0 keeps it, so old worlds are unchanged). A decision that
targets a person refers to a percept of the current observation, and the
core resolves it. A metamorphic test enforces this: renumbering all
entity ids in a world leaves every v1 decision unchanged.

**Cost.** Writes are rare. Identification replaces the lookup by id: for
each figure in sight, a match against the profiles of the persons
plausible from the prior (last seen near, typically a handful), a few
integer terms per feature: about 50 ns per candidate, under 0.6 µs for
~20 figures in sight; a figure seen in the previous tick at an adjacent
position keeps its hypotheses (tracking), so full matching runs only for
new figures. Memory per agent: episodes 256 × 32 B = 8 KB, persons
64 × 96 B = 6 KB.

**Falsifying experiments.** `one-shot-avoidance`: a fall with injury at a
place (rugged ground exists) should make the agent avoid that place on the
next occasions, after a single event, and the avoidance should fade with
time and with harmless passes. Variant `brain.episodic=false`. If
avoidance after one event is the same with and without episodic memory,
the layer is not needed at this granularity.

`recognition-at-distance`: band preset; one founder is given a
distinctive appearance (a per-agent override of an appearance trait,
7.3). Indicators: the distance at which others first act on that
founder's identity (approach a bonded figure, avoid a feared one) against
the same for founders without a distinctive feature; the confusion rate
(acting on the wrong person, recorded by the cause record against the
true id held outside the mind); the validity learned for colour. The
model predicts that the distinctive founder is identified from farther
away after weeks of contact, not from the first day, and that confusions
fall with familiarity and rise at dusk. Variant
`brain.feature_learning=0` (validities fixed at their prior): no gain with
time. If identification range does not change with experience, the
learning is not doing the work and the features alone are.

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

**Needs.** Perceived features and inferred identity (6.4, decision 2):
an unidentified figure counts as unfamiliar in proportion to the
confidence that it is "someone unknown"; expressions (6.11, decision 4)
for social learning of fear.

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
years, v0 against v1 at step 6 (until #66, on the children the band
starts with, over shorter runs; see section 10, open question B).
Indicators: infant survival to 1 and 5 years, mother–infant distance distribution by child age, distance under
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
`sens`. Decided (decision 1): in v1 worlds there is no courtship and no
mating at all until #66 provides the signals; `Court` is not among the v1
options and the v1 brain never emits `Mate`. Old worlds keep v0. A
consequence is that v1 worlds have no conceptions until then, so
population indicators (births, generations) are not compared between v0
and v1 before #66 (section 10, open question B).

**State.** Per person: incentive components are part of the record. Per
agent: last hormone readings.

**Needs from the body.** #66: puberty, cycle, pregnancy, lactation as
hormone-like signals in `Observation`; the core rule of mutual `Mate`
stays.

**Cost.** One term per adult of the other sex in sight: negligible.

**Falsifying experiment.** `first-matings`: preset "Group" (strangers)
and band preset (#67), 6 seeds × 3 years, v0 against v1 at step 10.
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
cry, looks ill, an expression of fear, pain or anger as displayed, 6.11),
that state enters the observer's appraisal as an event with valence
scaled by `empathy_weight × bond_j × intensity × confidence` (contagion),
where `confidence` is how much the observer has learned to trust such a
display from `j` (`cue_trust`) and in general. Options that relieve
`j`'s state earn the relief as reward (concern). Empathy weight is
innate, scaled by the sociability gene.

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
`Feed` to a child. Decided (decision 3): the core gains the whole
repertoire of 6.10, with the act of each agent visible to others at the
resolution of 6.4.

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
(6.10, decision 3); expressions (6.11, decision 4). Until they exist,
this layer is built and tested only in the lab with synthetic
observations, and is off in the world.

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

### 6.10 Acts toward others: help, harm, violence and death

**Decision.** The owner approved `Give`, `Take`, `Threaten` and `Touch`
and asked for more: pain, anger, violence, killing and lying must all be
possible in the world (decision 3). None of them is given to the agent as
a concept; the body can do them, and whether and when an agent does is
learned from consequences. Lying is treated in 6.12.

**Evidence.** Lethal violence between conspecifics is part of the human
inheritance: a phylogenetic reconstruction puts the share of deaths from
interpersonal violence at about 2 % at the origin of humans, against
about 0.3 % for mammals in general, with large later variation by social
organisation (Gómez, Verdú, González-Megías & Méndez 2016). This is an
order of magnitude to compare with, not a target. In the recalibrational
account, anger is a bargaining response that raises the weight another
puts on one's welfare, and people better able to inflict costs anger more
easily and feel more entitled (Sell, Tooby & Cosmides 2009). Punishment
of those who take or defect can sustain cooperation and other norms
(Boyd & Richerson 1992; Fehr & Fischbacher 2003; 6.9).

**Acts (core, world rules).** Each act reaches the agents within "near"
(`world.near_radius`), has a cost to the actor and a consequence in the
body or the world, and is visible to others as an event at the
resolution of 6.4 (who did it is the observer's inference).

| Act | What the world does | Cost and risk to the actor | Seen as |
| --- | --- | --- | --- |
| `Give(p)` | moves food at hand to `p` (generalises `Feed`, which stays for infants) | the food | A gave to B |
| `Take(p)` | tries to take food `p` has at hand; success depends on relative strength and on `p`'s own decision that tick (hold, yield, strike) | effort; retaliation | A took, or tried to take, from B |
| `Touch(p)` | contact: grooming, holding, comforting. No effect on the body by rule; what it means to `p` is `p`'s own appraisal (bond, fear, context) | time | A touched B |
| `Threaten(p)` | a display of attack (posture, approach; voice when voices exist) without contact | energy | an expression of anger toward B (6.11) |
| `Strike(p)` | a blow: a wound to `p` through the existing wound rules (pain, bleeding, infection, injury), severity from relative strength (body size, age, health, energy) and a keyed chance; the actor may be hurt too | energy, own injury | A struck B |
| `Fight(p)` (option) | repeated `Strike` until the other flees, yields or falls, or the actor's own cost outweighs the value of going on | as `Strike` | a fight |

There is no act "kill". Death by violence is death from wounds under the
existing health rules (cause `injury`); the life record gains who dealt
the wounds (a cause `violence` with the other's id, kept outside the mind,
for the observer and the lab). Weapons wait for materials.

**Mind.** No act carries an innate value for the actor. Pain is innately
aversive to the one who feels it (4.3, item 3); seeing pain displayed by a
bonded other costs the actor through empathy (item 7) and guilt (6.9).
The value of `Take`, `Threaten` and `Strike` comes from what they have
brought before: food, the other's retreat, a change in how others treat
the agent. Anger (6.3) raises their value toward the appraised cause in
proportion to its intensity and to the agent's learned estimate of its
own relative formidability (from fights seen and fought, and from seen
size); fear lowers it and raises the value of fleeing or yielding.
Killing then has whatever value the world gives it: food or a mate
gained, a threat removed, against injury, guilt, lost regard with
witnesses, retaliation by the victim's kin and bonded others, and grief
for a bonded victim. Feuds, deterrence and the punishment of thieves can
arise; none is written.

**Needs from the body.** Relative strength from existing body variables;
wounds exist; acts as events in `Observation`; the perpetrator in the life
record.

**Cost.** Act options are scored only toward figures within a few patches:
a few terms each, inside the person processing.

**Falsifying experiment.** `scarcity-aggression`: band preset, 6 seeds ×
3 years, default food against `food.gather_permille=500`. Indicators:
takings, threats, strikes and deaths by violence per person-year, by
relative strength, kinship and bond of the pair. Predictions: all rise
with scarcity, are directed at the weaker and the less bonded, and are
rarer toward kin; variant `brain.guilt=0` gives more harm to bonded
others; variant `brain.cap.strike=0` (7.3) gives none. If violence does
not depend on scarcity, bond or relative strength, the valuation is not
doing the work.

### 6.11 Expression: intensity, display, concealment and leakage

**Decision.** Emotions are visible, but people hide them for many
reasons; agents need motives to show or hide, and the intensity of
feelings must be modelled (decision 4).

**Evidence.** Display rules are socially learned norms for managing
expression: intensifying, de-intensifying, neutralising or masking a
felt emotion (Ekman & Friesen 1969a). Their content differs between
cultures and, within a culture, with the audience: in-group or out-group,
higher or lower status (Matsumoto 1990). In the process model of emotion
regulation, suppression of expression is a late, response-focused
strategy (Gross 1998); it reduces expressive behaviour without reducing
the felt emotion to the same extent and raises sympathetic activation
(Gross & Levenson 1993), so hiding has a cost. Concealment is imperfect:
felt emotion leaks through the face and body (Ekman & Friesen 1969b);
leakage occurred in every participant at least once when masking or
neutralising emotions (Porter & ten Brinke 2008), and lasted longer
when the masked emotion was intense; fear leaked most, happiness least
(Porter, ten Brinke & Wallace 2012). Untrained observers in both studies
told genuine from deceptive expressions at or barely above chance.
Reading others is itself an inference: facial movements are not reliable
or specific enough, across people and contexts, to diagnose an emotion
on their own (Barrett, Adolphs, Marsella, Martinez & Pollak 2019).

**Mechanism.**

*Felt.* The emotional state and its intensity come from appraisal
(6.3).

*Display choice.* Every decision carries a display mode: `Show` (the
spontaneous display of what is felt), `Damp` (shown weaker), `Neutral`, or
`Mask(tag)` (another expression shown). `Threaten` (6.10) is a display
with a target. The value of a mode is its learned social value minus the
effort of hiding. The social value is learned per felt state and per
audience bucket (alone; bonded; kin; unfamiliar; someone who has harmed
the agent; someone whose regard it weights highly): the running average
of what followed showing and not showing (comfort or food received, being
struck, regard gained or lost). This is a display rule learned from
experience: a child whose shown fear brings its mother keeps showing it
to her; an adult whose shown anger brought a stronger one's blow learns
to hide anger in front of him and not elsewhere. The effort of hiding
adds arousal in proportion to the hidden intensity (Gross & Levenson
1993), which feeds back into the agent's own affect.

*Capacity and leakage.* A per-agent capacity `display_control` (‰)
bounds how much can be hidden, and less can be hidden the stronger the
feeling: the hideable part is `display_control × (1000 − intensity) /
1000`; whatever is hidden beyond that leaks, at that intensity, in the
displayed expression, plus a small keyed-random leak. A capable agent
hides a mild feeling completely and an intense one only in part, as in
the evidence.

*Production.* The displayed expression (state, intensity, and channel:
face, body, voice) goes out with the `Decision`, is written to the log and
is shown by the core to others for that tick, so replay is exact. The
core never sees the felt state, only what is displayed. The infant's cry
stays a body signal of distress, outside this choice.

*Reading.* Observers receive a display at the resolution of 6.4: the face
(state and intensity) only close; at a distance, the body (agitation,
approach or withdrawal, threat posture); the voice when heard. What a
display means is learned: per state in general and per individual
(`cue_trust`), how well it has predicted what the other did next. An
angry display followed by a blow strengthens the reading of anger; a calm
display followed by a blow lowers trust in that person's calm. Empathic
coupling (6.8) and social learning of fear (6.5) use the display weighted
by this confidence.

**State.** A display-value table (6 states × 6 audiences × 4 modes,
`i32`: under 1 KB), `display_control`, `cue_trust` in person records.

**Cost.** A few terms per decision; reading is part of person processing:
under 0.1 µs.

**Falsifying experiment.** `display-rules`: band preset; one founder is
made stronger and quicker to strike by per-agent parameters (7.3).
Indicators: displayed intensity of anger and fear by others in that
founder's presence and absence; frequency of leakage against felt
intensity. Predictions: anger displays toward that founder are damped
after the first episodes, and not elsewhere; leakage rises with
intensity. Variant `brain.display_control=0` (everyone shows what they
feel): no presence effect, display equals feeling. Variant
`brain.display_learning=0`: no presence effect. If leakage does not
depend on intensity, the capacity model is wrong.

### 6.12 Deception as an emergent use of signals

**Decision.** Lying must be possible but is not innate: nobody has the
concept at the start, and the world does not give it; for an experiment
it may be given to one agent (decision 3).

**Evidence.** In animal communication, deception is defined functionally:
a signal that misinforms the receiver to the sender's benefit, with no
claim about intent; signals are mostly reliable, which is what lets a
rare deceiver profit (Searcy & Nowicki 2005). Tactical deception in
primates is the use of acts from the normal repertoire in a context where
a familiar individual is likely to misinterpret them, to the agent's
benefit (Whiten & Byrne 1988). Deception has costs: rhesus monkeys who
found food and did not call, and were caught with it, received more
aggression than those who called (Hauser 1992). Robots that evolved
under competition for food learned to suppress a signal that revealed
food, but never completely, because the receivers' response weakened as
the information fell (Mitri, Floreano & Keller 2009). In signalling games,
misleading signals and partial information arise from the dynamics of
learning alone (Skyrms 2010).

**Mechanism.** There is no option "lie". The signals an agent can send in
v1 are its displays (6.11), its threats (6.10) and its visible conduct
(where it goes and what it eats in sight of others). Deception is any use
of these whose learned value comes from its effect on what others do
while it does not match the agent's state or next act: masking fear
before a rival, threatening with no strike to follow, showing calm while
taking, eating out of sight, walking away from a food place while
watched. These are ordinary choices of display and option, reinforced by
others' reactions; no model of others' beliefs is required. Deception in
words waits for language (#54).

The counter-forces are learned too. An observer lowers `cue_trust` toward
a sender whose displays failed to predict their conduct, and lowers
`image` when it sees deceit uncovered (food it was led away from found
eaten); the deceiver loses regard (6.9), and guilt toward a bonded victim
adds a cost. Whether deception stays rare, spreads, or settles at a mixed
level then depends on the world, as in the evidence.

**Parameters.** Two per-agent numbers (7.3) make the owner's experiment
possible: `brain.display_control` (the capacity of 6.11; 0 means the
display always equals the feeling, so that the agent cannot deceive by
display) and `brain.deceit_prior` (the initial value of a display or feint
that does not match state or intent; default 0, meaning no inclination
either way, so that deception, if it appears, is learned; a positive value
gives one agent deception as a strategy it starts with).

**Falsifying experiment.** `one-liar` (the file is in 7.3): all founders
with `display_control=0` except founder 3, who has the capacity and a
positive `deceit_prior`. Indicators: the liar's food intake, fights and
regard against the others', over time; others' `cue_trust` toward the
liar. Predictions: an early advantage that shrinks as others learn not to
trust its displays; variant `brain.cue_learning=0` (receivers cannot
learn): the advantage persists. If the advantage persists equally in both
variants, receiver learning is not working.

## 7. Determinism, purity, cost and experimental controls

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
| Figures in sight (identification, bonds, empathy, ledger, reading displays) | 0.7 µs | tracking keeps hypotheses; full match only for new figures against plausible persons |
| Model-free scoring of ~20 options | 0.3 µs | table lookups |
| Model-based evaluation | 1.0 µs on average | only when uncertain or new; otherwise cached |
| Fear, curiosity, moral terms, acts toward others | 0.2 µs | one term per option |
| Display choice and leakage | 0.1 µs | one small table |
| Motor (v0 navigation) | as today | reused |
| Slow loop (consolidation, norms) | 0.3 µs amortised | during sleep or hourly |
| **Total** | **≈ 3–4 µs** | |

Memory: about 32 KB per agent (Q table 16 KB dense or less sparse,
episodes 8 KB, persons with profiles 6 KB, display table and parameters
under 2 KB); 60 agents need under 2 MB.

The owner accepted the floor of 2 100 ticks/s at 60 agents (decision 6).

Every step in section 9 is measured with `genesis bench --agents 60`; a
step that pushes the 60-agent speed below 2 100 ticks/s is not merged
until the cost is found.

### 7.3 Experimental controls: every trait a per-agent parameter

**Decision.** For experiments, every trait and capacity must be a
parameter that can be set per agent: for example, everyone truthful and
one liar; nobody has the concept of lying at the start, but it may be set
for one agent (decision 3). This extends the number registry (#15) and
the lab (#16), which today set numbers for a whole world.

**What is a parameter.**

1. *Mind numbers* (`brain.*`): every weight, learning rate, innate
   valence, prior and capacity of the v1 mind is registered in the
   brain's `NUMBERS` with default, limits, units and source, as v0 numbers
   are since #15. Nothing in v1 is a hidden constant.
2. *Capacity switches* (`brain.cap.*`): one per option kind and per
   mental capacity (`brain.cap.strike`, `brain.cap.take`,
   `brain.cap.give`, `brain.cap.display_control`, `brain.cap.episodic`,
   ...), 0 or 1. A switched-off option is never considered by that agent's
   mind; the cause record of a decision that would otherwise have gone to
   it says so.
3. *Traits of the body* (a new area `gene.*`): temperament genes, acuity,
   strength, appearance. These are set for founders at creation and pass
   to children by the genetics rules, as any gene does. Rule numbers of
   the core (`body.*`, `food.*`, `world.*`) stay world-wide: a rule of
   physics does not differ between agents.

**Selectors.** `--set name=value` gains an optional target,
`--set name=value@selector`:

| Selector | Agents |
| --- | --- |
| (none) | all, as today |
| `@founder:3`, `@founder:3,5` | founders by number in creation order |
| `@founders` | all founders, not those born later |
| `@sex:female`, `@stage:adult` | founders matching at creation |
| `@lineage:3` | founder 3 and, for mind numbers, every descendant at birth |
| `@sample:k` | k founders chosen by keyed randomness from the world seed and a fixed salt: reproducible |

A more specific selector wins over a less specific one (founder over
sex or stage over all); two overrides of one name with the same
specificity that match the same agent are rejected, and the world is not
created. Agents born later take the defaults and their inherited genes,
unless a `@lineage` selector covers them. An operator's "Add agent"
command may carry overrides; the command is in the input log.

**Lab files.** A variant's `set` list accepts the same syntax. The
owner's example:

```json
{
  "name": "one-liar",
  "about": "Every display follows feeling; founder 3 can control display and starts with deception as a strategy.",
  "preset": "band",
  "years": 3,
  "seeds": [1, 2, 3, 4, 5, 6],
  "variants": [
    { "name": "all_truthful", "set": ["brain.display_control=0"] },
    { "name": "one_liar", "set": [
        "brain.display_control=0",
        "brain.display_control=800@founder:3",
        "brain.deceit_prior=200@founder:3"] }
  ]
}
```

(The values are illustrative; the "band" preset is #67.)

**Recording.** The passport's `overrides` record gains, for each entry,
the selector and the resolved, sorted list of agent ids; entries are
sorted by name and then selector. A world without per-agent overrides has
the same passport as before, as today a world without overrides has no
record. The passport hash is in the input log, so the record cannot be
changed after creation. `genesis info` lists the per-agent overrides.
Gene overrides enter the world's state at creation and its hash; mind
numbers are given to the brain at creation and opening, as now, and are
not in its checkpoint. The cause record (section 8) names a per-agent
parameter as a term when it contributed ("deceit prior, set for this agent
by the experiment"), so that a viewer is never led to read a set value as
learned.

**Determinism.** Selectors are resolved once, at creation, from the
founders' creation order and keyed randomness; nothing depends on thread
order or time. Values are integers within the registry's limits. Each
agent's mind holds its parameters as a fixed struct (about 100 `i32`,
400 bytes) built at opening from the defaults and the passport, so there
is no lookup per tick. Tests: an override equal to the default leaves all
hashes unchanged (the registry already does not record it); a world with
per-agent overrides replays bit for bit from its log and resumes from a
checkpoint as an uninterrupted run; the lab's `--check-replay` covers
each variant.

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
(expected return, image), curiosity (learning progress, novelty, who that
figure is), fear (threat from P or place, novelty), anger (toward P),
effort, moral (guilt toward P, shame before witnesses, conscience),
display (social value of showing or hiding, effort of hiding), and
experimental (a per-agent parameter set by the experiment, 7.3). A
person P in a cause is the mind's hypothesis with its confidence ("P,
probably: gait and colour, 70 %"); the true id, from the core's
resolution of the percept, is added beside it by the viewer, outside the
mind, so that misrecognition is visible. Values are the integer
contributions.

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
of a milestone, once #66 makes births possible in v1 worlds); mechanical
checks (tests, determinism, checkpoint resume, speed); behavioural
indicators recorded with causes, not tuned to targets. Each step lists
what is retired from v0.

| Step | Content | Depends on | Retired from v0 |
| --- | --- | --- | --- |
| 0 | Cause records for v0 (honest "rule R fired"); lab indicators for the mind (time in critical need, distances to carers, approach latency, identification range and confusions, acts toward others, displays and leakage) | #63, #16 | nothing |
| 1 | v1 skeleton: options, commitment, interoception, homeostatic drive, model-based valuation over v0's memory, v0 navigation as motor. Care behaviour delegated to v0 code, tagged `Innate/legacy` in the cause. No courtship and no mating (decision 1): v0's urge is not delegated | 0 | thirst, hunger, fatigue and thermal thresholds (`THIRST_*`, `HUNGER_*`, `ENERGY_*`, `NIGHT_*`, `WAKE_*`, `CRITICAL_*`, `FEEL_*`, `CORE_*` as decision thresholds), sickness-behaviour rules (`ILL_WATER_RANGE`, `HUNGER_ILL_EXPLORE`); in v1 worlds, the mating urge (`URGE_*`, `APPEAL_*`, `COURT_*`) |
| 2 | Experimental controls (7.3): every v1 number in the registry; capacity switches; per-agent selectors in `genesis new --set` and lab files; per-agent record in the passport; `gene.*` overrides for founders | 1, #15, #16 | nothing |
| 3 | Model-free learning and arbitration; episodic memory and consolidation; one place store | 2 | `COOL_SET_OFF*`, `SWITCH_CELLS`, `UNITS_COUNTED`, `FOOD_PER_GLANCE` as fixed scores |
| 4 | Affect by appraisal with graded intensity; neophobia; curiosity by learning progress | 3 | `UNSEEN_WORTH`, `STALE`; `SHY_STEP` becomes the innate disgust valence; `LIMP_SORE` becomes learned (pain while walking is a cost) |
| 5 | Persons as inferred identities: features with distance-limited resolution in `Observation` (core), percepts without ids in the v1 adapter, profiles and learned feature validities, `Inspect`, the id-permutation test | 4, #46, #47; core: features (stature, posture, gait signature; face and voice signatures; appearance traits, open question A) | v0 `Bond` fields move into person records; perfect identity at any distance (`AgentObs.id`) is no longer used by the mind |
| 6 | Attachment: bonds, proximity under fear, separation, grief; care through empathic distress at the cry; place attachment | 5, #67 | nursing schedule (`NURSE_*`), carrying and waiting rules (`CARRY_UNTIL`, `STAY_NEAR*`, `HAND_BACK_RANGE`, `HELP_LOST`, `NIGHT_FETCH`, `TODDLER_AGE`), feeding rules (`FEED_*`, `SHARE_PERMILLE`), adoption (`ORPHAN_AFTER`, `MOTHER_LAPSE`), children in the dark (`wait_in_dark`, `close_at_dusk`), camp rules (`AWAY_NIGHTS`, `ALONE_NIGHTS`, `SETTLE_NIGHTS`, `OLD_CAMP_NIGHTS`, `DUSK_MARGIN`, `TIRED_EVENING`, `DAY_RANGE`, `LEAN_*`) |
| 7 | Expression (6.11): display choice, learned display values, capacity and leakage, reading with `cue_trust`; empathy and social learning of fear through displays | 4, 5; core: expression in `Decision` and `Observation` | nothing |
| 8 | Acts toward others in the core and the mind (6.10): `Give`, `Take`, `Touch`, `Threaten`, `Strike`, `Fight`; injury and death by violence with the perpetrator in the life record; anger; reciprocity ledger and image (6.8) | 6, 7; core: the acts, act events in `Observation`, cause `violence` | nothing left in v0 except mating |
| 9 | Moral emotions: guilt, shame, pride, norm model, conscience; deception (6.12) measured with the `one-liar` experiment | 8 | — |
| 10 | Sexual motivation from hormones and partner incentive; mating returns to v1 worlds | 5, 6, #66 | `FAMILIAR_MAX`, `MATED_MAX`, `ILL_PENALTY`, `PAIR_*` (the urge, `URGE_*`, `APPEAL_*`, `COURT_*`, is already absent from v1 since step 1); paternity windows (`MATE_YOUNG_*`) become learned association |
| 11 | Traveller readiness: the `stranger` experiment passes with a visitor body | 4–10, #70 | — |

Steps 1–4 need no change to the rules of the core (step 2 changes the
runtime, the passport and the lab, and sets founders' genes at creation).
Steps 5, 7 and 8 need the core changes named in the table, each a
separate issue with its own rule version. Step 10 waits for #66 and may
come earlier or later than 7–9; until it lands, v1 worlds have no births
(decision 1), so steps 1–9 are compared with v0 on individual and social
indicators over short runs, not on population indicators. If a step makes
the world worse on a mechanical check, it is not merged; if it makes a
world number worse (survival), the cause is traced and recorded first,
and the owner decides.

The v0 code delegated in step 1 is removed piece by piece in steps 4–8.
At the end of step 10 the innate package of section 4.3 is all that
remains of situation-specific design, and `docs/living-world.md` lists
it.

### Step 1 as built: deviations (PR #85)

What step 1 does differently from the text above, and why. Every number
is in the registry (`brain.v1.*`).

- **No flat cost of time or of a step.** The first version charged each
  tick 1000 du and each step 500 du (`time_cost`, `effort_step`); a walk
  cost the same whatever the body, and v1 founders starved. Options are
  now valued as Keramati & Gutkin's discounted homeostatic reward:
  - the relief counts the deficit that would have grown over the walk and
    the discount horizon (*ahead*);
  - the option pays what the other needs grow during its ticks
    (*meanwhile*: the cost of not acting on them).

  `time_cost` stays only as the stop rule of a meal, a drink or sleep
  (marginal value).
- **A step costs what it does to the body.** That is three things:
  - the fatigue it adds, learned from standing against walking;
  - the pain and malaise it brings back (movement-evoked pain, Corbett et
    al. 2019; Wall 1979; sickness behaviour, Hart 1988), one tick of their
    drive over the discount horizon. This replaces `illness_cost`;
  - the pain onset per step it has learned, by day and in the dark.
    This is the costly dark travel of 6.1, learned. It is too small to
    stop night trips: one agent's few falls are rare events.
- **Thermal relief and the search's find are learned.** Thermal relief is
  learned from what warming up and seeking the cool took away. What a
  search for food hopes to find is learned from the patches it came to eat
  at. It is not learned from its meals, because satiety cuts a meal short.
  `thermal_relief` and `search_meal` are only the priors.
- **A nap by day is worth the rest until the nightfall it remembers**,
  because it sleeps then anyway.
- **Circadian sleep pressure** (6.1: "if that does not reproduce sleeping
  at night, a circadian sleep pressure is added"). A tick awake in the
  dark is felt as `brain.v1.dark_sleepiness` = 12 % of the fatigue scale.
  The source for that size is the circadian modulation in the two-process
  model (Daan, Beersma & Borbély 1984). Darkness releases melatonin and
  light suppresses it (Lewy et al. 1980). The text puts the signal in the
  body; step 1 computes it in the mind's interoception from the light
  seen, so the world's rules and the golden hash do not change. Moving it
  into the body is a core change with a rule version.
- **Searching for food is always an option** next to the known patches,
  not only when none is known (remembered patches are what it left
  there).

**Survival (lab, 6 seeds × 1 year; PR #85 has the tables).** v1 is still
far below v0 on both presets. The traced causes are:

1. **Night trips lead to falls, then infected wounds, then pain, then
   starvation.**
2. **Hungry agents keep company.** `v1_social` at 2 points beats food
   options worth less, so v1 eats 220–275 thousand units of hunger a day
   against the 333 thousand its body uses (v0 eats about 318 thousand).

Both need decisions by the owner; see the PR. Section 9's rule stands:
step 1 is not merged as v0's replacement until they are settled.

### Steps 2 and 3 as built (PR #85, brain version 2)

The owner chose (2026-12-09) to add to PR #85 the learning, memory and
affect of section 9's rows 3 and 4 (model-free learning and arbitration,
episodic memory, consolidation and one place store; affect by appraisal,
neophobia, curiosity by learning progress), so that v1 founders survive by
mechanisms, not rules. Row 2 (per-agent experimental controls) is not in
this PR. Code: `crates/genesis-brain/src/v1/learn.rs`, `v1/memory.rs`,
`v1/mod.rs` (`arbitrate`). What is built, and where it departs from 6.2–6.5:

- **What an option brought.** Each tick the mind compares the drive it has
  with the drive it would have had doing nothing (its body model's drift):
  the tick's *advantage*, the quantity the model-based values predict
  (resting is their zero). An option chosen at `t` is credited with the
  advantages that follow, at the hyperbolic weight `H / (H + age)` of
  `brain.v1.discount_half`, until that weight falls to a quarter (`3 H`):
  an n-step return without bootstrapping (Sutton & Barto 2018, 7.1).
  *Deviation:* 6.2 names a semi-MDP TD rule with bootstrapping; the n-step
  return needs no value of the next state, so the model-free value of a
  walk to food includes the meal at its end without a chain of updates.
  At most 64 chosen options are followed at once (an implementation
  bound; the oldest is closed early).
- **Model-free values** `Q[s, k]`: a sparse table (`BTreeMap`) of the
  states visited. The coarse state is the dominant need, its size (under a
  quarter, a half, the whole scale, beyond), night or day, others in sight,
  and fear felt (none, less than a step's cost, more). *Deviation:* light
  has two buckets, not three; company has two (no bonds yet, step 6); life
  stage is left out (children are run by v0's code). Values are `i64`
  drive units, not Q16.16, so that they compare with the model's.
  Learning: a sample average up to `2^brain.v1.learn_shift` samples, then
  a running one (Sutton & Barto 2018, 2.4–2.5); the rate is the body
  model's, not a new number. Initial: no entry, no model-free value.
- **Arbitration** (Daw, Niv & Dayan 2005): each controller's uncertainty is
  the standard error of its estimate (mean absolute prediction error over
  the root of its samples, per state and kind for the learned value, per
  kind for the model). The more certain decides. The model is computed
  always (the design computes it only when the learned value is
  uncertain, to save time; see the speed table in the PR).
- **Exploration** (7.1's keyed noise): the value an option is chosen by is
  a sample within the uncertainty of the value taken (Thompson sampling;
  random exploration scales with uncertainty in people: Gershman 2018). A
  kind never checked is as uncertain as its model value is large. Samples
  are drawn per option kind from a keyed stream once per discount horizon,
  so commitment holds; they are in the checkpoint.
- **Curiosity and neophobia** (6.5), on the search options only (6.5:
  `Explore(region)`): curiosity is the learning progress of the option's
  values here (slow minus fast mean error; the fast one over half the
  shift: Oudeyer, Kaplan & Hafner 2007), or its novelty (never taken in a
  like state: what is at stake, the drive of the need), times the
  curiosity gene. Neophobia is the same novelty times the fearfulness
  gene, felt only alone (others near are a secure base). *Deviation:* no
  `k_f`, `k_c`, age factor or novelty floor numbers: novelty is measured on
  the value scale, and the two genes set the balance (equal at the
  default, 500 ‰). Region and species learning progress (6.5) wait for the
  place store to hold food and water (below).
- **Episodic memory** (6.4): a hurt (pain that set in) is written as an
  episode: tick, place, light, walking or not, harm (the drive of the pain
  that set in). No other kind is written yet (the design's list waits for
  the events of later steps). The store holds `brain.v1.episodes` (32;
  the design allows 256). Retention is `1/√(1 + days)`: need odds fall as
  a power of time (Anderson & Schooler 1991), with ACT-R's default decay
  0.5 (Anderson et al. 2004); the least retained is overwritten.
- **Consolidation and one place store.** Asleep, new episodes are folded
  into a store of places by v0's regions: the harm met there, when, and
  the ticks spent there since without harm. *Deviation:* v0's maps of
  food, water and cool places stay as they are (they are the model's
  memory); the new store holds only what the episodes add (harm). One
  store for all of it is a refactor of v0's memory that this PR does not
  make.
- **Fear by appraisal** (6.3): fear is the expected harm where the outcome
  is uncertain and out of the agent's control: a step in the dark after a
  hurt in the dark, a place where it was hurt. Its size is the episodic
  estimate (Lengyel & Dayan 2007): the remembered harm over the exposures
  to the same condition since (the hurt among them), times its retention;
  the largest episode counts. It is subtracted from options that walk in
  the dark (per step) or to a feared region, and it sets the fear bucket of
  the coarse state. One hurt is enough (one-shot avoidance); harmless
  exposure extinguishes it. *Deviation:* valence, arousal, mood and the
  discrete states other than fear are not built: in this step no choice
  would use them (6.3 says affect exists only for its effect on choice;
  arousal's effect on deliberation needs the model to be optional,
  sadness needs bonds). Observational fear (Olsson & Phelps 2007) needs
  others' expressions (step 7, decision 4) and is left for then.
- **Circadian process made opponent** (changes step 1's). Step 1 charged a
  tick awake in the dark 12 % of the fatigue scale over the horizon; v1
  stayed nearly arrhythmic (it napped a fifth of the day and was awake half
  the night; 15 % of all its ticks were steps in the dark, v0's 0.3 %). Now
  the felt sleep pressure is shifted by the circadian process, up in the
  dark and down in daylight by `brain.v1.dark_sleepiness` = 100 ‰: the
  two-process model's amplitude `a = 0.10` (Daan, Beersma & Borbély 1984,
  as parametrised by Skeldon, Dijk & Derks 2014), opponent because the
  pacemaker actively keeps a diurnal primate awake by day (Edgar, Dement &
  Fuller 1993: without it, wake comes in bouts of 15 minutes).
- **The night's routine pays its walk.** v0's night routine (delegated)
  walks to the camp or a roost in the dark before lying down; that walk
  was not valued and caused a third of the first falls. `v1_night` is now
  worth the sleep after the walk less the walk (as any walk is valued),
  and lying down where it is (`v1_sleep`) is the other option. v0 gained a
  pure accessor for the place it would walk to (`night_goal`); its
  behaviour and the golden hash do not change.

**Survival after steps 2–3 (lab, 6 seeds × 1 year; tables in the PR).**
Founders alive at the end: group v0 8.8, v1 2.3 (step 1: 0.5); band v0
15.5, v1 5.0 (step 1: 2.2). v1 is still below v0. Sensitivity of the
numbers without a direct source (group, 6 seeds, founders alive; default
2.3): `learn_shift` 3 → 1.0, 7 → 1.8; `dark_sleepiness` 0 → 1.7, 200 →
1.0; `episodes` 8 → 2.0. Reported, not chosen from. The causes still open
are listed in the PR:
first falls in the dark that are fatal through an infected wound before
any learning can act, and night trips for small needs by agents that
wake rested (fear of the dark is individual and fades with harmless
dark steps, and a fall's harm, as the drive values it, is small against
its real consequence days later).

### The social layer as built (brain version 3)

The owner asked that the mind cover what a person lives
through when others are hurt or ill: fear that grows from what one sees,
help given to those in need, and later the search for a cure. Version 3
builds the first two from 6.5, 6.8 and 6.10, on two additions to the core
(rules 13): `AgentObs.harm`, what a human eye or ear makes out of another's
harm at its distance (a limp, a body lying, a wound and signs of illness
close by, a moan, a fall this tick, eating and being fed close by), and
`Observation.deaths_seen`, a death in sight. Nothing the core shows is a
number the agent could not perceive; the mind makes the rest. Code:
`crates/genesis-brain/src/v1/social.rs`, `v1/memory.rs`, `v1/mod.rs`
(`care`, `learned_summary`).

- **Perceived distress.** Each other in sight is turned into a distress on
  the mind's own scales: their pain (the limp's or the wound's severity,
  or the moaning level), their illness (the signs' severity), and the
  hunger it infers by simulation: watched close by while in distress and
  not seen to eat, the other is taken to grow hungry at the rate its own
  hunger grows; seen eating or fed, not hungry (perception-action model:
  Preston & de Waal 2002; simulation: Gallese & Goldman 1998). What it
  knew of someone out of sight is held at episodic retention
  (`1/√(1 + days)`), so walking away does not relieve it at once (escape
  is not free when the other is close: Batson et al. 1981).
- **Empathic distress and care** (6.8, 6.10). The distress perceived in
  each other, times `brain.v1.empathy` (500 ‰), the sociability gene (‰ of
  the average 500) and closeness (1000 ‰ for kin, else the time spent near
  them over the most spent near anyone: empathy is stronger toward the
  familiar and kin, de Waal 2008; Hamilton 1964 for why kin), is felt as a
  need of its own, `empathic_distress`, weighted in the drive as pain is
  (`brain.v1.weight_empathy` = pain's: seeing another in pain engages the
  affective part of one's own pain network, Singer et al. 2004; Lamm,
  Decety & Singer 2011). Two options reduce it: `v1_feed`, a bite from
  the food under it given to someone beside who is in distress, and
  `v1_tend`, going to food beside them. They are valued by the same
  homeostatic valuation as every other option (the relief of its own
  empathic distress that the other's eating would bring, with its growth
  over the horizon, less the time, the way and the disgust below) and
  learned from what they brought. There is no rule to help: an agent
  helps when, and as much as, the relief is worth it.
- **Observational fear and vicarious extinction** (6.5; Olsson & Phelps
  2007; Debiec & Olsson 2017). Seeing someone fall or die is written as an
  episode of its own (`saw_hurt`, `saw_death`) with the harm it saw (the
  drive its own pain of that severity would have; a death, full pain),
  times its empathy toward them: weaker than its own hurt unless they are
  kin, stronger in the more empathic (Olsson, Nearing & Phelps 2007). A
  fall seen in the dark of someone walking feeds its fear of steps in the
  dark; a hurt, a death or an illness seen feeds fear of the place. Steps
  in the dark it sees others take unharmed count as exposures, at the same
  weight (vicarious extinction: Golkar et al. 2013).
- **Behavioural immune system** (Schaller & Park 2011). Signs of illness
  evoke disgust: the malaise it sees, felt as a cost of going near the sick
  (its own drive of that malaise, by `brain.v1.disgust` = 500 ‰ and the
  fearfulness gene), larger when it feels unwell itself (felt
  vulnerability: at full malaise, twice). Where it saw someone ill is an
  episode (`saw_ill`), avoided as a place. Disgust competes with care in
  the value of going near someone: the closer they are, the more the
  empathic relief outweighs it.
- **What it learned, for the observer.** `BrainV1::learned_summary(agent)`
  is a pure accessor listing the learned value of each option kind, its
  fear of the dark and of places with the episodes they come from (its own
  and those it saw, and whose), and the empathic distress it holds for
  each person. The cause record names the person a choice was for
  (`Drive::Empathic`) and the episode a fear came from (`Recall::Saw*`).

**What the lab says** (6 seeds × 1 year, founders alive at the end).
Group: v0 8.8, v1 2.7 (version 2: 2.3); band: v0 15.5, v1 4.0 (version 2:
5.0). The seed-to-seed spread is larger than either change: six other
seeds (7–12) give 3.3 in the group. Sensitivity of the two numbers without
a measured size (group, seeds 1–6): `brain.v1.empathy` 0 → 1.7, 1000 →
1.7; `brain.v1.disgust` 0 → 2.8. A diagnostic run (counts the lab table
does not show) explains why the social layer does not yet raise survival:

1. Most deaths come early: in the group (12 seeds), 62 of 84 founders'
   deaths fall in days 9–65, 48 of them by starvation and 13 by disease,
   of the injured and of some never injured. The
   healthy ones starve beside remembered patches that are eaten out: a
   search alone is worth about nothing, because neophobia (novelty times
   the fearfulness gene) cancels curiosity (novelty times the curiosity
   gene) and the model's hope of a search is learned from the poor patches
   it came to.
2. Care does not reach the dying. They are alone most of the time they are
   in pain (on average 19 hours beside someone out of 288; at most a
   quarter of the time), and a bite can be given only from food under the
   helper to someone beside it; there is no carrying food yet. Two of the
   62 early dead received any bite. Care costs the helper nothing
   measurable (its hunger averages 2–7 % when it feeds), so its cost is
   not what holds it back.
3. Falls are still many (41 injuries a year in the group, 28 of them in
   the dark; v0 about one),
   mostly on the way to water for a small thirst (0–15 % at the fall).
   Fear learned from a fall, one's own or seen, is spread over every step
   in the dark, and steps in the dark are many: it fades within nights.

Tried and not kept (the lab did not show a gain): (a) learned values put
on the model's scale (each learned value less resting's in the same
state: injured agents rested with a learned value above a walk to food);
(b) fear of footing: a fall's fear tied to how far down the step went and
extinguished only by steps as deep (stimulus-specific fear, Bouton 2004;
generalization to stronger stimuli, Ghirlanda & Enquist 2003), and in the
dark a feared step traded for one beside it when the fear is worth more
than the way lost: injuries fell by 41 % in the group and 12 % in the band
over 12 seeds, founders alive 3.0 → 2.3 (group) and 4.8 → 5.6 (band), no
net gain; (c) hunger quieting neophobia in proportion (Pliner, Eng &
Krishnan 1995): no gain. Falls are therefore not the binding cause; early
foraging alone, and care without carrying, are. Provisioning of the
incapacitated is what keeps them alive among foragers (Sugiyama 2004;
Gurven et al. 2000); it needs food carried to them (step 8 and the core's
carrying), not a rule.

### Cure-seeking (next PR)

The owner's third case: when ill, people look for something that helps.
The design keeps the same rule as the rest of v1: conditions, not
scenarios, and no innate knowledge of cures.

- **What the world must hold first.** Real pharmacology per plant species
  in the flora pack: for each species, the substances its parts carry and
  what each does to a body, with the strength of evidence
  (`docs/research/04-plants-food-medicine.md`, 4.8: honey on burns and
  wounds, salicin against pain, clay against toxins and diarrhoea, bitter
  pith and rough leaves against worms, cardiac glycosides as poison). A
  species without measured action does nothing. The agent never sees the
  table: only taste, smell and what follows in its own body.
- **Trying plants when ill.** Malaise and pain raise the value of trying a
  plant not eaten before or eaten rarely: the same novelty term that
  drives search, with the need being malaise or pain, and neophobia lowered
  as the need presses (sick animals widen their diet: Huffman 2003; de
  Roode, Lefèvre & Hunter 2013). No species is marked as medicine.
- **Learning from relief.** A bite followed within the post-ingestive
  window by a fall of malaise or pain beyond what the illness's course
  predicts is credited to that species, as the drop of nausea is debited
  in v0's taste aversion (the Garcia effect, Garcia & Koelling 1966).
  Sheep learn to eat a medicine only when ill and only the one that
  relieves that illness (Villalba, Provenza & Shaw 2006); the learned
  value is therefore per species and per kind of malaise the agent can
  tell apart (gut, fever, wound, pain), not one "medicine" value.
- **Relief observed.** Seeing someone ill eat a plant and then recover is
  written as an episode of its own at the weight of empathy, as fear
  learned by seeing is; it raises the value of that species for that
  illness (social learning of diet: Galef & Laland 2005). Children learn
  it from kin first (their closeness is highest).
- **Measured, not tuned.** The falsifying experiment: in a world whose
  pack has no active plants, agents that eat strange plants when ill must
  do no better than those that do not; with active plants, the share of
  illnesses that end in recovery must rise only for illnesses the plants
  act on.

## 10. Decisions by the owner (2026-12-07)

The first draft ended with six questions. The owner's answers, and what
they change in this design:

1. **Mating before #66.** Until the body has hormones (#66), no mating
   at all in v1 worlds. The v1 brain has no `Court` option and never
   emits `Mate`; v0's urge is not kept as a legacy rule. Changed: 5.2,
   6.7, section 9 (steps 1 and 10).
2. **Recognition at a distance.** Not a rule that gives identity within
   a short range. As in life: at a distance one sees a silhouette; with
   good sight and a clear line one can make out gait, build, what and how
   a person wears, a colour; if people agreed that someone would wear
   bright red, the red dot in the distance is that person. This is not to
   be introduced as a rule: it must come from built-in capacities, and
   the agent must work out by itself that its abilities can be used this
   way. Changed: perception delivers features with resolution limited by
   size, distance, light, obstacles and acuity; identity is a learned
   inference with uncertainty; conventions arise only when agents can
   communicate and learn (6.4, 6.5, 5.2, section 9, step 5).
3. **Acts with social consequences.** Yes to `Give`, `Take`, `Threaten`
   and `Touch`, and more: pain, anger, violence, killing and lying must
   all be implementable. No concept, lying included, is given innately.
   For experiments every trait and capacity is a tunable parameter per
   agent ("make everyone truthful and put in one liar"; "nobody has the
   concept of lying at the start, we do not set it, but we may set it for
   one agent"). Changed: 6.10 (acts, injury and death), 6.12 (deception),
   7.3 (experimental controls), section 9 (steps 2, 8, 9).
4. **Visible expressions.** Yes, emotions are visible, but people may
   hide them for many reasons; agents need motives to express or hide,
   and the intensity of feelings must be modelled. Changed: graded
   intensity (6.3), expression as a learned choice with a cost, leakage
   at high intensity and reading with uncertainty (6.11), section 9
   (step 7).
5. **The innate package.** The list in section 4.3 is accepted. Its
   scope is clarified in 4.3.
6. **Speed budget.** The floor of 2 100 ticks/s at 60 agents (about 4 µs
   per agent per tick for the mind) is accepted (7.2).

### Open questions

These are new questions raised by the decisions above.

A. **Appearance traits and adornment.** Recognition at a distance needs
   features that differ between individuals. Stature, build, sex, stage,
   posture and gait follow from the body; faces and voices need heritable
   signatures. Colour needs more: should the genome gain a few heritable
   appearance traits (skin, hair), visible at a distance, now, with step
   5? Clothing and body paint, which carry the owner's "red dot" best,
   need materials (fibre, hide, ochre) that the world does not yet have:
   should they be planned as a separate world issue, or wait for the
   material culture of a later part?
B. **v1 worlds without births until #66.** By decision 1, v1 worlds have
   no conceptions until #66. Is it acceptable that, until then, v1 is
   compared with v0 only over short runs and on individual and social
   indicators, with the 30-year population runs deferred to after #66?
C. **Per-agent settings and descendants.** Section 7.3 proposes that a
   per-agent mind setting applies to the chosen founders only, and to
   their descendants only when the experiment says so (`@lineage`), while
   gene settings pass to children through inheritance. Is this the
   intended meaning of "set it for one agent", or should a mind setting
   given to a founder always pass to its descendants?

## 11. References

Each source below was located and its bibliographic data checked against
the publisher, PubMed/PMC, arXiv or an institutional repository on
6 December 2026. Sources added with the owner's
decisions (6.4, 6.10–6.12) were checked the same way on 7 December 2026.
Where a DOI could not be confirmed, none is given.

Anderson, J. R., & Schooler, L. J. (1991). Reflections of the environment
in memory. *Psychological Science*, 2(6), 396–408.
doi:10.1111/j.1467-9280.1991.tb00174.x

Barrett, L. F., Adolphs, R., Marsella, S., Martinez, A. M., & Pollak, S. D.
(2019). Emotional expressions reconsidered: challenges to inferring
emotion from human facial movements. *Psychological Science in the Public
Interest*, 20(1), 1–68. doi:10.1177/1529100619832930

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

Centola, D., & Baronchelli, A. (2015). The spontaneous emergence of
conventions: an experimental study of cultural evolution. *PNAS*, 112(7),
1989–1994. doi:10.1073/pnas.1418838112

Cimpeanu, T., Pereira, L. M., & Han, T. A. (2023). Co-evolution of social
and non-social guilt in structured populations. arXiv:2302.09859.

Coan, J. A., & Sbarra, D. A. (2015). Social baseline theory: the social
regulation of risk and effort. *Current Opinion in Psychology*, 1, 87–91.
doi:10.1016/j.copsyc.2014.12.021

Craig, A. D. (2002). How do you feel? Interoception: the sense of the
physiological condition of the body. *Nature Reviews Neuroscience*, 3,
655–666. doi:10.1038/nrn894

Cutting, J. E., & Kozlowski, L. T. (1977). Recognizing friends by their
walk: gait perception without familiarity cues. *Bulletin of the
Psychonomic Society*, 9(5), 353–356. doi:10.3758/BF03337021

Daw, N. D., Niv, Y., & Dayan, P. (2005). Uncertainty-based competition
between prefrontal and dorsolateral striatal systems for behavioral
control. *Nature Neuroscience*, 8, 1704–1711. doi:10.1038/nn1560

Ekman, P., & Friesen, W. V. (1969a). The repertoire of nonverbal
behavior: categories, origins, usage, and coding. *Semiotica*, 1(1),
49–98. doi:10.1515/semi.1969.1.1.49

Ekman, P., & Friesen, W. V. (1969b). Nonverbal leakage and clues to
deception. *Psychiatry*, 32(1), 88–106.
doi:10.1080/00332747.1969.11023575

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

Gómez, J. M., Verdú, M., González-Megías, A., & Méndez, M. (2016). The
phylogenetic roots of human lethal violence. *Nature*, 538, 233–237.
doi:10.1038/nature19758

Gottlieb, J., Oudeyer, P.-Y., Lopes, M., & Baranes, A. (2013).
Information-seeking, curiosity, and attention: computational and neural
mechanisms. *Trends in Cognitive Sciences*, 17(11), 585–593.
doi:10.1016/j.tics.2013.09.001

Gross, J. J. (1998). The emerging field of emotion regulation: an
integrative review. *Review of General Psychology*, 2(3), 271–299.
doi:10.1037/1089-2680.2.3.271

Gross, J. J., & Levenson, R. W. (1993). Emotional suppression:
physiology, self-report, and expressive behavior. *Journal of Personality
and Social Psychology*, 64(6), 970–986. doi:10.1037/0022-3514.64.6.970

Hauser, M. D. (1992). Costs of deception: cheaters are punished in rhesus
monkeys (*Macaca mulatta*). *PNAS*, 89(24), 12137–12139.
doi:10.1073/pnas.89.24.12137

Hazan, C., & Shaver, P. (1987). Romantic love conceptualized as an
attachment process. *Journal of Personality and Social Psychology*,
52(3), 511–524. doi:10.1037/0022-3514.52.3.511

Hill, K. R., Walker, R. S., et al. (2011). Co-residence patterns in hunter-gatherer societies show unique
human social structure. *Science*, 331, 1286–1289.
doi:10.1126/science.1199071

Johansson, G. (1973). Visual perception of biological motion and a model
for its analysis. *Perception & Psychophysics*, 14, 201–211.
doi:10.3758/BF03212378

Johnson, J. (1958). Analysis of image forming systems. In *Image
Intensifier Symposium*, AD 220160, 244–273. Fort Belvoir, VA: U.S. Army
Engineer Research and Development Laboratories.

Kagan, J., Reznick, J. S., & Snidman, N. (1988). Biological bases of
childhood shyness. *Science*, 240(4849), 167–171.
doi:10.1126/science.3353713

Keramati, M., & Gutkin, B. (2014). Homeostatic reinforcement learning for
integrating reward collection and physiological stability. *eLife*, 3,
e04811. doi:10.7554/eLife.04811

Keramati, M., Dezfouli, A., & Piray, P. (2011). Speed/accuracy trade-off
between the habitual and the goal-directed processes. *PLoS Computational
Biology*, 7(5), e1002055. doi:10.1371/journal.pcbi.1002055

Lengyel, M., & Dayan, P. (2007). Hippocampal contributions to control:
the third way. In *Advances in Neural Information Processing Systems 20
(NIPS 2007)*.

Lerner, J. S., Li, Y., Valdesolo, P., & Kassam, K. S. (2015). Emotion and
decision making. *Annual Review of Psychology*, 66, 799–823.
doi:10.1146/annurev-psych-010213-115043

Lewis, D. (1969). *Convention: A Philosophical Study*. Cambridge, MA:
Harvard University Press.

Lieberman, D., Tooby, J., & Cosmides, L. (2007). The architecture of
human kin detection. *Nature*, 445, 727–731. doi:10.1038/nature05510

Lockwood, P. L., Apps, M. A. J., Valton, V., Viding, E., & Roiser, J. P.
(2016). Neurocomputational mechanisms of prosocial learning and links to
empathy. *PNAS*, 113(35), 9763–9768. doi:10.1073/pnas.1603198113

Loftus, G. R., & Harley, E. M. (2005). Why is it easier to identify
someone close than far away? *Psychonomic Bulletin & Review*, 12(1),
43–65. doi:10.3758/BF03196348

Marsella, S. C., & Gratch, J. (2009). EMA: A process model of appraisal
dynamics. *Cognitive Systems Research*, 10(1), 70–90.
doi:10.1016/j.cogsys.2008.03.005

Matsumoto, D. (1990). Cultural similarities and differences in display
rules. *Motivation and Emotion*, 14(3), 195–214. doi:10.1007/BF00995569

Mitri, S., Floreano, D., & Keller, L. (2009). The evolution of
information suppression in communicating robots with conflicting
interests. *PNAS*, 106(37), 15786–15790. doi:10.1073/pnas.0903152106

Moerland, T. M., Broekens, J., & Jonker, C. M. (2018). Emotion in
reinforcement learning agents and robots: a survey. *Machine Learning*,
107, 443–480. doi:10.1007/s10994-017-5666-0

Moors, A., Ellsworth, P. C., Scherer, K. R., & Frijda, N. H. (2013).
Appraisal theories of emotion: state of the art and future development.
*Emotion Review*, 5(2), 119–124. doi:10.1177/1754073912468165

Mullen, K. T. (1985). The contrast sensitivity of human colour vision to
red-green and blue-yellow chromatic gratings. *Journal of Physiology*,
359, 381–400. doi:10.1113/jphysiol.1985.sp015591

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

Porter, S., & ten Brinke, L. (2008). Reading between the lies: identifying
concealed and falsified emotions in universal facial expressions.
*Psychological Science*, 19(5), 508–514.
doi:10.1111/j.1467-9280.2008.02116.x

Porter, S., ten Brinke, L., & Wallace, B. (2012). Secrets and lies:
involuntary leakage in deceptive facial expressions as a function of
emotional intensity. *Journal of Nonverbal Behavior*, 36, 23–37.
doi:10.1007/s10919-011-0120-7

Preston, S. D., & de Waal, F. B. M. (2002). Empathy: its ultimate and
proximate bases. *Behavioral and Brain Sciences*, 25(1), 1–20.
doi:10.1017/S0140525X02000018

Rice, A., Phillips, P. J., Natu, V., An, X., & O'Toole, A. J. (2013).
Unaware person recognition from the body when face identification fails.
*Psychological Science*, 24(11), 2235–2243.
doi:10.1177/0956797613492986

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

Searcy, W. A., & Nowicki, S. (2005). *The Evolution of Animal
Communication: Reliability and Deception in Signaling Systems*.
Princeton, NJ: Princeton University Press (Monographs in Behavior and
Ecology).

Sell, A., Tooby, J., & Cosmides, L. (2009). Formidability and the logic
of human anger. *PNAS*, 106(35), 15073–15078.
doi:10.1073/pnas.0904312106

Skyrms, B. (2010). *Signals: Evolution, Learning, and Information*.
Oxford: Oxford University Press. ISBN 978-0-19-958294-5.

Sterling, P. (2012). Allostasis: a model of predictive regulation.
*Physiology & Behavior*, 106(1), 5–15. doi:10.1016/j.physbeh.2011.06.004

Stevenage, S. V., Nixon, M. S., & Vince, K. (1999). Visual analysis of
gait as a cue to identity. *Applied Cognitive Psychology*, 13(6),
513–526. doi:10.1002/(SICI)1099-0720(199912)13:6<513::AID-ACP616>3.0.CO;2-8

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

Whiten, A., & Byrne, R. W. (1988). Tactical deception in primates.
*Behavioral and Brain Sciences*, 11(2), 233–244.
doi:10.1017/S0140525X00049682

Wilson, M. L., & Wrangham, R. W. (2003). Intergroup relations in
chimpanzees. *Annual Review of Anthropology*, 32, 363–392.
doi:10.1146/annurev.anthro.32.061002.120046

Young, L. J., & Wang, Z. (2004). The neurobiology of pair bonding.
*Nature Neuroscience*, 7, 1048–1054. doi:10.1038/nn1327

Zajonc, R. B. (1968). Attitudinal effects of mere exposure. *Journal of
Personality and Social Psychology*, 9(2, Pt. 2), 1–27.
doi:10.1037/h0025848

### Added with the social layer and the cure-seeking design (not yet checked against the publisher)

- Batson, C. D., Duncan, B. D., Ackerman, P., Buckley, T., & Birch, K.
  (1981). Is empathic emotion a source of altruistic motivation? *Journal
  of Personality and Social Psychology*, 40(2), 290–302.
- Bouton, M. E. (2004). Context and behavioral processes in extinction.
  *Learning & Memory*, 11(5), 485–494.
- de Roode, J. C., Lefèvre, T., & Hunter, M. D. (2013). Self-medication in
  animals. *Science*, 340(6129), 150–151.
- de Waal, F. B. M. (2008). Putting the altruism back into altruism: the
  evolution of empathy. *Annual Review of Psychology*, 59, 279–300.
- Debiec, J., & Olsson, A. (2017). Social fear learning: from animal models
  to human function. *Trends in Cognitive Sciences*, 21(7), 546–555.
- Galef, B. G., & Laland, K. N. (2005). Social learning in animals:
  empirical studies and theoretical models. *BioScience*, 55(6), 489–499.
- Gallese, V., & Goldman, A. (1998). Mirror neurons and the simulation
  theory of mind-reading. *Trends in Cognitive Sciences*, 2(12), 493–501.
- Garcia, J., & Koelling, R. A. (1966). Relation of cue to consequence in
  avoidance learning. *Psychonomic Science*, 4, 123–124.
- Ghirlanda, S., & Enquist, M. (2003). A century of generalization.
  *Animal Behaviour*, 66(1), 15–36.
- Golkar, A., Selbing, I., Flygare, O., Öhman, A., & Olsson, A. (2013).
  Other people as means to a safe end: vicarious extinction blocks the
  return of learned fear. *Psychological Science*, 24(11), 2182–2190.
- Gurven, M., Allen-Arave, W., Hill, K., & Hurtado, M. (2000). "It's a
  wonderful life": signaling generosity among the Ache of Paraguay.
  *Evolution and Human Behavior*, 21(4), 263–282.
- Hamilton, W. D. (1964). The genetical evolution of social behaviour. I.
  *Journal of Theoretical Biology*, 7(1), 1–16.
- Huffman, M. A. (2003). Animal self-medication and ethno-medicine:
  exploration and exploitation of the medicinal properties of plants.
  *Proceedings of the Nutrition Society*, 62(2), 371–381.
- Lamm, C., Decety, J., & Singer, T. (2011). Meta-analytic evidence for
  common and distinct neural networks associated with directly
  experienced pain and empathy for pain. *NeuroImage*, 54(3), 2492–2502.
- Olsson, A., Nearing, K. I., & Phelps, E. A. (2007). Learning fears by
  observing others: the neural systems of social fear transmission.
  *Social Cognitive and Affective Neuroscience*, 2(1), 3–11.
- Pliner, P., Eng, A., & Krishnan, K. (1995). The effects of fear and
  hunger on responses to novel foods in young children. *Appetite*, 25(1),
  77–87.
- Schaller, M., & Park, J. H. (2011). The behavioral immune system (and
  why it matters). *Current Directions in Psychological Science*, 20(2),
  99–103.
- Singer, T., Seymour, B., O'Doherty, J., Kaube, H., Dolan, R. J., & Frith,
  C. D. (2004). Empathy for pain involves the affective but not sensory
  components of pain. *Science*, 303(5661), 1157–1162.
- Sugiyama, L. S. (2004). Illness, injury, and disability among Shiwiar
  forager-horticulturalists: implications of health-risk buffering for
  the evolution of human life history. *American Journal of Physical
  Anthropology*, 123(4), 371–389.
- Villalba, J. J., Provenza, F. D., & Shaw, R. (2006). Sheep self-medicate
  when challenged with illness-inducing foods. *Animal Behaviour*, 71(5),
  1131–1139.

### Added with steps 2–3 as built (checked against the publisher or PubMed Central)

- Anderson, J. R., Bothell, D., Byrne, M. D., Douglass, S., Lebiere, C., &
  Qin, Y. (2004). An integrated theory of the mind. *Psychological
  Review*, 111(4), 1036–1060. (Decay `d`: «.5 has emerged as the default
  value», p. 1043.)
- Edgar, D. M., Dement, W. C., & Fuller, C. A. (1993). Effect of SCN
  lesions on sleep in squirrel monkeys: evidence for opponent processes in
  sleep-wake regulation. *Journal of Neuroscience*, 13(3), 1065–1079.
- Gershman, S. J. (2018). Deconstructing the human algorithms for
  exploration. *Cognition*, 173, 34–42.
- Skeldon, A. C., Dijk, D.-J., & Derks, G. (2014). Mathematical models for
  sleep-wake dynamics: comparison of the two-process model and a mutual
  inhibition neuronal model. *PLoS ONE*, 9(8), e103877 (arXiv 1311.1734;
  parameters after Daan et al. 1984: lower threshold 0.17, circadian
  amplitude 0.10).
- Sutton, R. S., & Barto, A. G. (2018). *Reinforcement Learning: An
  Introduction* (2nd ed.). MIT Press.

### Added with step 1 as built (not yet checked against the publisher)

- Borbély, A. A. (1982). A two process model of sleep regulation. *Human
  Neurobiology*, 1, 195–204.
- Corbett, D. B., Simon, C. B., Manini, T. M., George, S. Z., Riley, J. L.,
  & Fillingim, R. B. (2019). Movement-evoked pain: transforming the way we
  understand and measure pain. *Pain*, 160(4), 757–761.
- Daan, S., Beersma, D. G. M., & Borbély, A. A. (1984). Timing of human
  sleep: recovery process gated by a circadian pacemaker. *American Journal
  of Physiology*, 246, R161–R183.
- Hart, B. L. (1988). Biological basis of the behavior of sick animals.
  *Neuroscience & Biobehavioral Reviews*, 12(2), 123–137.
- Lewy, A. J., Wehr, T. A., Goodwin, F. K., Newsome, D. A., & Markey, S. P.
  (1980). Light suppresses melatonin secretion in humans. *Science*, 210,
  1267–1269.
