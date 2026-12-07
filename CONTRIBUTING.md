# How to work on Genesis

This file is for everyone who writes code in the project: people and
Claude. Where the project is now and what comes next is in
[`docs/ROADMAP.md`](docs/ROADMAP.md).

## Getting started

1. Install Rust (the version from `rust-version` in `Cargo.toml`, currently
   1.89+). Node.js is needed only if you change the page in `client/`.
2. `cargo test --workspace`: all tests must pass.
3. Read `README.md` (what the world can do, and the commands) and the
   sections of `docs/living-world.md` that concern your task. That file is
   the main description of the world's rules: every number in it has a
   source.
4. Take a task (issue): assign it to yourself (Assignees) so that two
   people do not do the same thing.

## Tasks (issues)

- All tasks live in Issues. A task without an assignee is free.
- Labels: `area:*` is the part of the code, `type:*` the kind of work,
  `prio:*` the urgency, `size:*` the volume (S: up to a day, M: several
  days, L: a week or more; an L task is better split first).
- `needs-owner`: the task can be decided or done only by the owner (a
  decision, a payment, the owner's computer). `blocked`: waiting for
  another task, named in the text.
- Milestones are the large steps of the roadmap.
- Found a bug or have an idea? Open an issue from a template; do not keep
  it in your head.

## Branches and pull requests (PRs)

- `main` always works. Nobody commits directly to `main`.
- One task, one branch from a fresh `main`, named
  `<who>/<issue-number>-<short>`, for example `ali/14-meal-on-bite`.
- A PR is opened against `main` (not against another branch), with
  `Closes #<number>` in the text. Fill in the PR template.
- The history of a published branch is not rewritten (no force-push): only
  new commits. A fresh `main` is brought in with a merge.
- The owner (or someone the owner has delegated this to) merges into
  `main`, after a review by a second person.
- CI on GitHub does not run at the moment (an account billing
  limitation). While this is so, the check is `cargo test --workspace`
  run locally, and the result is written in the PR.

## Code rules that must not be broken

The world must be **bit-for-bit repeatable**: one seed and one log give the
same world on any computer.

- `genesis-core` has no input/output, clocks, threads, `HashMap`/`HashSet`
  or floating-point numbers. This is checked by
  `crates/genesis-core/tests/purity.rs`.
- Randomness only from ChaCha8 streams keyed by (seed, branch salt,
  subsystem, entity, tick). Entities are traversed in increasing order of
  number.
- The brain's decisions enter the world only through the log.
- The test `golden_hash_is_stable_across_machines` holds the reference
  hash of the first day. If the world's rules or the brain change
  **deliberately**, bump `RULES_VERSION` (and `FORMAT_VERSION` if the file
  format changes), update the reference and explain why in the PR. If the
  reference changed by accident, that is a bug.
- Old worlds with other rules versions do not open: this is normal, but
  it is stated in the PR.

## World numbers

The world's numbers (mortality, fertility, how far agents walk and so on)
are **a record with reasons, not a target**. Rules are not tuned to a
desired number. Every rule rests on a source (see `docs/research/`), and a
deviation from reality is recorded as a finding with its cause. Only
checks of mechanics (tests, determinism, speed) block merging a PR, not
"nice" numbers.

## Mode C

There are no language models and no ready-made knowledge in the agents'
heads. An agent knows only what it has seen, felt and learned by itself.
The agent must not be "told" which berry is poisonous or which star points
north. Innate behaviour is listed in `docs/living-world.md`, section
"Innate in agents" (until that file is translated, its heading is
"Врождённое у агентов"); anything new that is innate is added only with
an entry there.

## Data

We use only data whose licence permits commercial use. The licence table
is `docs/research/README.md`. Data under a conditional licence is used
only to derive our own numbers.

## Language

The project language is English (decided on 2026-12-06): documents, code
names, code comments, commit messages, PR texts and the program's
messages are written in English. Russian is kept only as a translation of
the interface.
