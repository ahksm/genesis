//! The craft bench (`genesis lab craft`): the craft mind of
//! `genesis_brain::craft` driving one adult on a patch of river pebbles,
//! empty-handed at the start, in a real world. Lab only: no brain uses the
//! module yet (design `docs/design/material-culture.md`, sections 12 and
//! 19).
//!
//! The test policy is the smallest one: each tick the agent does the
//! handling option with the most interest (learning progress, novelty,
//! play). It is never told what a flake is or that one is wanted; the
//! bench counts what came of it.
//!
//! A second part pairs a demonstrator, striking one fixed blow, with a
//! watcher beside it that holds pebbles of the same stone and size class;
//! after 20 blows seen, the watcher plays as above, once with imitation
//! and once without. The bench counts the blows to its first own flake.
//!
//! Checks: the same seed gives the same session; in most seeds the agent
//! strikes off at least one flake by itself; once an aim has been tried
//! many times its interest falls (curiosity moves on); a watcher's first
//! blow copies an aim it saw work in most pairs.

use genesis_brain::craft::{self, CraftCause, CraftMind, CraftParams, Kind};
use genesis_core::knap::Blow;
use genesis_core::matter;
use genesis_core::*;
use std::fmt::Write;

/// What one session gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub seed: u64,
    pub ticks: u32,
    /// Tick of the first flake struck off, from the start of the session.
    pub first_flake: Option<u32>,
    pub flakes: u32,
    pub picks: u32,
    pub mind: CraftMind,
    pub hash: [u8; 32],
}

fn decide(w: &World, agent: EntityId, action: Action) -> TickInputs {
    TickInputs { tick: w.tick(), decisions: vec![Decision { agent, action }], ..Default::default() }
}

/// An adult spawned on the nearest dry patch with river pebbles to the
/// start. In some worlds every pebble patch near the start is under water:
/// then there is no session.
fn spawn(seed: u64) -> Option<(World, EntityId)> {
    let config = genesis_pack::mvp(seed);
    let stock = config.catalog.stocks.iter().position(|s| s.id == "river_pebbles")? as u16;
    let (mut w, _) = World::genesis(config).ok()?;
    let start = w.state().start;
    let candidates: Vec<Pos> = (0..25)
        .flat_map(|r: i32| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))))
        .map(|(dx, dy)| Pos { x: start.x + dx, y: start.y + dy })
        .filter(|p| !w.is_water(p.x, p.y))
        .filter(|p| matter::stocks_of(&w.patch(p.x, p.y), &w.config().catalog).contains(&stock))
        .take(20)
        .collect();
    for (k, at) in candidates.into_iter().enumerate() {
        let id = EntityId(w.state().next_entity);
        let spawn = WorldCommand::SpawnAgent { x: at.x, y: at.y, sex: None, age_years: Some(30) };
        let envelope = CommandEnvelope { id: k as u64 + 1, command: spawn };
        w.step(&TickInputs { tick: w.tick(), commands: vec![envelope], ..Default::default() }).ok()?;
        if w.state().body.contains(id) {
            return Some((w, id));
        }
    }
    None
}

/// The demonstrator's blow.
const SHOWN: Blow = Blow { epa_deg: 55, pd_dmm: 50, force_permille: 1000 };

/// A demonstrator with two pebbles and a watcher beside it with two
/// pebbles of the same stone and size class as the demonstrator's core.
fn pair(seed: u64) -> Option<(World, EntityId, EntityId)> {
    let (mut w, a) = spawn(seed)?;
    let stock = w.config().catalog.stocks.iter().position(|s| s.id == "river_pebbles")? as u16;
    let at = *w.state().pos.get(a)?;
    let b = EntityId(w.state().next_entity);
    let spawn = WorldCommand::SpawnAgent { x: at.x, y: at.y, sex: None, age_years: Some(30) };
    w.step(&TickInputs {
        tick: w.tick(),
        commands: vec![CommandEnvelope { id: 9999, command: spawn }],
        ..Default::default()
    })
    .ok()?;
    let pick = Action::Pick(PickTarget::Stock(stock));
    for _ in 0..300 {
        let h = w.state().hands.get(a).copied().unwrap_or_default();
        if h.left.is_some() && h.right.is_some() {
            break;
        }
        w.step(&decide(&w, a, pick)).ok()?;
    }
    let core = w.state().hands.get(a)?.left?;
    let like = |w: &World, p: EntityId| {
        let (c, q) = (w.state().pieces.get(core), w.state().pieces.get(p));
        c.zip(q).is_some_and(|(c, q)| {
            c.substance == q.substance && craft::size_class(c.mass_g) == craft::size_class(q.mass_g)
        })
    };
    for _ in 0..3000 {
        let h = w.state().hands.get(b).copied().unwrap_or_default();
        let action = match (h.left, h.right) {
            (Some(l), Some(r)) if like(&w, l) && like(&w, r) => return Some((w, a, b)),
            (Some(l), _) if !like(&w, l) => Action::Drop(Hand::Left),
            (_, Some(r)) if !like(&w, r) => Action::Drop(Hand::Right),
            _ => pick,
        };
        w.step(&decide(&w, b, action)).ok()?;
    }
    None
}

/// What a watcher did after 20 blows seen: whether its first blow copied
/// a seen aim, and its blows to its first own flake (within 60).
fn watched(seed: u64, params: CraftParams) -> Option<(bool, Option<u32>)> {
    let (mut w, a, b) = pair(seed)?;
    let mut mind = CraftMind::new(params);
    let strike = Action::Strike { hand: Hand::Right, target: StrikeTarget::OtherHand, blow: SHOWN };
    for _ in 0..20 {
        let obs = w.observe(b)?;
        mind.observe(&obs, None, w.tick());
        w.step(&decide(&w, a, strike)).ok()?;
    }
    let (mut prev, mut first) = (None, None);
    for blows in 1..=60 {
        let obs = w.observe(b)?;
        mind.observe(&obs, prev, w.tick());
        let best = mind
            .candidates(&obs, w.tick())
            .into_iter()
            .filter(|o| matches!(o.action, Action::Strike { .. }))
            .max_by_key(|o| o.progress)?;
        mind.chose(&obs, &best);
        prev = Some(best.action);
        first.get_or_insert(matches!(best.cause, CraftCause::Imitate { .. }));
        let flaked = w
            .step(&decide(&w, b, best.action))
            .ok()?
            .iter()
            .any(|e| e.agent == Some(b) && matches!(e.kind, EventKind::Struck { flake: Some(_), .. }));
        if flaked {
            return Some((first.unwrap_or(false), Some(blows)));
        }
    }
    Some((first.unwrap_or(false), None))
}

/// One session of `ticks` ticks with the default parameters.
pub fn session(seed: u64, ticks: u32) -> Option<Session> {
    let (mut w, id) = spawn(seed)?;
    let mut mind = CraftMind::new(CraftParams::default());
    let (mut prev, mut first_flake, mut flakes, mut picks) = (None, None, 0, 0);
    for t in 0..ticks {
        let obs = w.observe(id)?;
        mind.observe(&obs, prev, w.tick());
        let options = mind.candidates(&obs, w.tick());
        let best = options.iter().max_by_key(|o| o.progress).copied();
        let inputs = match best {
            Some(o) => {
                mind.chose(&obs, &o);
                prev = Some(o.action);
                decide(&w, id, o.action)
            }
            None => {
                prev = None;
                TickInputs { tick: w.tick(), ..Default::default() }
            }
        };
        for e in w.step(&inputs).ok()? {
            if e.agent != Some(id) {
                continue;
            }
            match e.kind {
                EventKind::Struck { flake: Some(_), .. } => {
                    flakes += 1;
                    first_flake.get_or_insert(t);
                }
                EventKind::Picked { .. } => picks += 1,
                _ => {}
            }
        }
    }
    Some(Session { seed, ticks, first_flake, flakes, picks, mind, hash: w.state_hash() })
}

/// The bench report over `seeds` sessions of `ticks` ticks each (seeds
/// from 1 up, skipping worlds without a dry pebble patch).
pub fn report(seeds: u64, ticks: u32) -> String {
    let mut out = String::new();
    let p = CraftParams::default();
    let _ = writeln!(out, "# Craft bench\n");
    let _ = writeln!(
        out,
        "One adult, empty-handed, on a patch of river pebbles; each tick it does the handling option of most \
         interest. Novelty {} ‰, emulation {} ‰, juvenile play ×{} ‰ (assumed). {ticks} ticks per seed.\n",
        p.novelty_permille, p.emulation_permille, p.juvenile_play_permille
    );
    let _ =
        writeln!(out, "| seed | picks | flakes | first flake (tick) | keys tried | best known (kind: tries/works) |");
    let _ = writeln!(out, "|---|---|---|---|---|---|");
    let mut with_flake = 0;
    let mut ran = 0;
    let mut stale_ok = true;
    let mut first_seed = None;
    let mut skipped = Vec::new();
    let mut seed = 0;
    while ran < seeds && seed < seeds * 4 {
        seed += 1;
        let Some(s) = session(seed, ticks) else {
            skipped.push(seed);
            continue;
        };
        ran += 1;
        first_seed.get_or_insert(seed);
        with_flake += u64::from(s.flakes > 0);
        let known = s.mind.summary();
        let best = known
            .iter()
            .filter(|k| k.successes > 0)
            .take(3)
            .map(|k| format!("{:?}: {}/{}", k.key.kind, k.trials, k.successes))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            out,
            "| {seed} | {} | {} | {} | {} | {best} |",
            s.picks,
            s.flakes,
            s.first_flake.map_or("—".into(), |t| t.to_string()),
            known.len()
        );
        // Curiosity moves on: a key tried 40 times or more holds little
        // learning progress.
        if known.iter().any(|k| k.trials >= 40 && k.progress > 100) {
            stale_ok = false;
        }
    }
    if !skipped.is_empty() {
        let list = skipped.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
        let _ = writeln!(out, "\nSeeds without a dry pebble patch near the start (skipped): {list}.");
    }
    let _ = writeln!(out);
    let short = ticks.min(200);
    let same = first_seed.is_some_and(|f| {
        let again = session(f, short);
        again.is_some() && again == session(f, short)
    });
    let mut check = |name: &str, ok: bool| {
        let _ = writeln!(out, "- {name}: {}", if ok { "ok" } else { "FAILED" });
    };
    check("the same seed gives the same session", same);
    check(&format!("a flake struck off in most seeds ({with_flake} of {ran})"), ran > 0 && with_flake * 2 > ran);
    check("interest falls once a key is tried 40 times", stale_ok);
    let _ = writeln!(
        out,
        "\n## Watching\n\nA demonstrator strikes {} blows at {}° and {:.1} mm; the watcher beside it holds pebbles of \
         the same stone and size, then plays.\n",
        20,
        SHOWN.epa_deg,
        f64::from(SHOWN.pd_dmm) / 10.0
    );
    let _ = writeln!(out, "| seed | first blow copied | blows to first flake (imitation) | (no imitation) |");
    let _ = writeln!(out, "|---|---|---|---|");
    let blows = |b: Option<u32>| b.map_or("— (60)".to_string(), |n| n.to_string());
    let (mut pairs, mut copied) = (0, 0);
    for seed in 1..=seeds * 4 {
        if pairs == seeds {
            break;
        }
        let Some((first, with)) = watched(seed, CraftParams::default()) else { continue };
        let off = CraftParams { imitation_permille: 0, ..CraftParams::default() };
        let Some((_, without)) = watched(seed, off) else { continue };
        pairs += 1;
        copied += u64::from(first);
        let _ =
            writeln!(out, "| {seed} | {} | {} | {} |", if first { "yes" } else { "no" }, blows(with), blows(without));
    }
    let _ = writeln!(out);
    let mut check = |name: &str, ok: bool| {
        let _ = writeln!(out, "- {name}: {}", if ok { "ok" } else { "FAILED" });
    };
    check(
        &format!("the watcher's first blow copies a seen aim in most pairs ({copied} of {pairs})"),
        pairs > 0 && copied * 2 > pairs,
    );
    let _ = writeln!(
        out,
        "\nStrikes are counted as kind {:?}; the agent is not told that flakes are wanted.",
        Kind::Strike
    );
    out
}

pub fn passed(report: &str) -> bool {
    !report.contains("FAILED")
}
