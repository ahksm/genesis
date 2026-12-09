# Learned psyche: where neural networks go in Genesis

Status: approved by the owner on 2026-12-09 (the hybrid plan). This file
records the boundary and the order of work; each step lands in its own PR.

## The boundary: the agent's skin

Everything outside an agent's mind is computed by laws with sources and
replays bit for bit. Everything inside the mind may learn from the agent's
own experience.

| Layer | How it is computed | Replay |
| --- | --- | --- |
| World: relief, climate, water, plants, animals, sky | Laws with sources, integers (`genesis-core`) | Bit for bit |
| Body: metabolism, illness, wounds, hormones | Physiology with sources | Bit for bit |
| Senses | Signal physics and the limits of each organ | Bit for bit |
| Psyche: appraisal, fear, attachment, choice | Mind v1 mechanisms plus small learned networks per agent (`genesis-nn`) | Bit for bit (integer fixed point) |
| Language and signals | Learned inside the agent from use | Bit for bit |
| Fine detail on request (chemistry, fine weather) | Fine modules; neural accelerators only where checked against the exact computation | Journaled |
| Outside the world: traveller's translator, observer's narrator, scientist's helper | Large language models | Answers journaled; nothing enters an agent's head |

What happened (a fall, a wound, cold) is decided by the world. What it means
to the agent (the dark is dangerous) is learned by the agent's own network.
Why it acts is explained by the cause record plus the network's attribution
(`Mlp::attribution`: how much each input pushed the judgement).

## Why not a neural world or an LLM mind

- A generative world model (video world models such as Genie 3) stays
  consistent for minutes, not decades, and cannot be replayed or changed in
  one cause.
- An LLM as game master or as the agent's mind brings knowledge from its
  training text (breaks mode C), is hard to validate (Larooij & Verhagen
  2025), and at 1 day = 1 year with 60 agents would need about 31 million
  calls per real day per world.
- A hybrid where learning replaces only the unknown part, and the laws stay,
  is how NeuralGCM (Kochkov et al. 2024) beat both pure physics and pure ML
  in climate modelling.

## `genesis-nn`

A multilayer perceptron in fixed point (Q16.16 in `i32`, `i64` sums,
round to nearest), piecewise-linear activations, online SGD on chosen
outputs (a temporal-difference target is one output and one target), weights
drawn from a seed, gradient × input attribution, BLAKE3 fingerprint, serde.
No floating point, hash maps, clocks or I/O (`tests/purity.rs`).

Speed on the 4-core work machine, release build (`--example bench`; the first row comes from a later run, and timings vary between runs by up to about 2x):

| Shape | Parameters | Forward | Train step |
| --- | --- | --- | --- |
| 30-16-10 (mind v1's option values) | 666 | 0.3 µs | 0.7 µs |
| 16-32-8 | 808 | 0.6 µs | 1.7 µs |
| 32-64-16 | 3 152 | 1.4 µs | 3.9 µs |
| 64-128-16 | 10 384 | 5.4 µs | 13.9 µs |

At 60 agents one 16-32-8 decision each costs about 36 µs a tick, about 8 %
of the 2,100 ticks/s floor.

## Order

1. The brain contract (`Brain` in `genesis-brain`) already lets a new mind
   stand beside v0 and v1.
2. `genesis-nn` (this step).
3. Mind v1 learns what options deliver and what harms (its design steps 3–4,
   owned by the mind v1 work, issue #65), using `genesis-nn` where a function
   approximator helps.
4. Lab: v0, v1 and v1 with learning on the same seeds; read the causes, not
   only survival.
5. Dossier panel "what the agent learned": fears, habits, attachments, and
   the experience they grew from.
6. Language and signals learned from use.
7. Large language models outside the world only: the traveller's translator
   (#70) translates only what the agent knows and said; a narrator retells
   the cause record.
8. Neural accelerators for fine world physics, later, inside the multi-level
   engine, always checked against the exact computation.

## References

- He, K., Zhang, X., Ren, S., Sun, J. (2015). Delving deep into rectifiers.
  ICCV. (weight initialisation)
- Sutton, R. S., Barto, A. G. (2018). Reinforcement Learning: An
  Introduction, 2nd ed., ch. 9. (online value approximation)
- Shrikumar, A. et al. (2016). Not just a black box: learning important
  features through propagating activation differences. arXiv:1605.01713.
- Ancona, M. et al. (2018). Towards better understanding of gradient-based
  attribution methods for deep neural networks. ICLR.
- Kochkov, D. et al. (2024). Neural general circulation models for weather
  and climate. Nature 632. arXiv:2311.07222.
- Larooij, M., Verhagen, H. (2025). Do large language models solve the
  problems of agent-based modeling? arXiv:2504.03274.
- Hafner, D. et al. (2025). Mastering diverse control tasks through world
  models (DreamerV3). Nature 640. arXiv:2301.04104.
- Genie 3: a new frontier for world models. Google DeepMind, 2025.
