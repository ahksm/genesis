# Genesis roadmap: where we are and what comes next

State as of 05.12.2026. The live list of tasks is in
[Issues](https://github.com/ahksm/genesis/issues) and
[milestones](https://github.com/ahksm/genesis/milestones); this file is a
map for a newcomer and is updated when a milestone is closed.

## What is done (in `main` or in PR #9)

| Step | PR | What it delivered |
| --- | --- | --- |
| World in the browser | #1 | Local API v1, a page with the map |
| MVP-0 | #2, #4 | Deterministic core, logs, world manifest, console |
| Living world 1 | #3 | Seasons, weather, water, plants, body heat |
| Living world 2 | #5 | Diseases, wounds, ageing, learning from experience, the "Chronicle" |
| New look | #6 | Pixel-art scene with elevation, agent list, faces |
| Living world 3 | #7 | Birth, families, children, inheritance of genes |
| Planet 0 | #8 | Research survey `docs/research/` (sources, licences) |
| Planet 1 | #9 (awaiting merge) | A world without an edge on 75 m cells, fog, minimap, brain v16 |

## The big goal

A literal simulation of the real Earth in the greatest feasible detail, in
which agents without ready-made knowledge (mode C) survive, learn and
spread by themselves; in time, a platform for scientists' experiments (a
multi-level engine: world → cell → fine level → laboratory).

## Order of work

1. **[Milestone 0. Clean slate](https://github.com/ahksm/genesis/milestone/1)**:
   merge #9 (task #10), restore CI (#11), update the owner's PC (#12),
   complete the ageing measurement (#13).
2. **[Milestone 1. Experiment laboratory](https://github.com/ahksm/genesis/milestone/2)**:
   #14 → #15 → #16 → #17, #18. Without it no change to the brain or the
   rules is measured fairly, so it comes first.
3. **[Milestone 2. Brain and care](https://github.com/ahksm/genesis/milestone/3)**:
   debts: orphans (#19), toddlers and twins (#20), migration (#21), speed
   (#22), survival factors (#23), G1–G3 (#24), drawing (#25), Windows
   (#26), storage (#27). Every change comes with a laboratory table.
4. **[Milestone 3. Planet, stage 2](https://github.com/ahksm/genesis/milestone/4)**:
   real relief, water, climate and plants around the start on the Omo
   (#28–#33). The ground pack format and loading it into the core:
   [`pack-format.md`](pack-format.md) (#31). Can proceed in parallel with
   milestones 1–2: a different part of the code.
5. **[Later](https://github.com/ahksm/genesis/milestone/5)**: stages 3–8
   of "Planet" (#34–#39) and steps 6–16 of the engine (#40).

## How two people can split the work

Milestones 1–2 (laboratory, brain) and milestone 3 (Earth data) hardly
touch the same code: the former are `genesis-brain`, the new
`genesis-lab` and the CLI; the latter is `genesis-pack`, the land source in
`genesis-core` and building the pack outside the core. This is a natural
boundary so that two people do not get in each other's way. Working rules
are in [`CONTRIBUTING.md`](../CONTRIBUTING.md).

## Main documents

- `README.md`: what the world can do, commands.
- `docs/living-world.md`: all the world's rules with numbers and sources,
  acceptance checks, findings, known discrepancies.
- `docs/api-v1.md`: the page API contract (the single source of truth).
- `docs/research/`: the survey of Earth research, a table of data
  licences.
- `docs/pack-format.md`: the ground pack: the format of tiles and layers,
  how the data reaches the core without input/output.
- `docs/plan-*.md`: plans of completed stages (a history of decisions).
- `docs/design/`: design documents written before code; `docs/design/mind-v1.md`
  is mind v1: drives, affect, memory, attachment, and the social and moral
  layers (#65).
