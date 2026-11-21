//! Speed of the world without an edge, measured as `genesis bench` does:
//! a world with brain v15 and all logs runs flat out, then the folder is
//! verified by replay without the brain.
//!
//! `cargo run --release -p genesis-runtime --example planet_bench -- <agents> <days> [seed]`
//!
//! It stands in for `genesis bench` while the command line is being moved
//! to the new world (task B), and can be deleted after.

use genesis_access::{Action, Actor, Profile, authorize};
use genesis_brain::v0::BrainV0;
use genesis_core::TICKS_PER_DAY;
use genesis_runtime::{Durability, Options, Pace, Runtime, verify};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u64>());
    let agents = args.next().transpose()?.unwrap_or(10);
    let days = args.next().transpose()?.unwrap_or(7);
    let seed = args.next().transpose()?.unwrap_or(1);
    let mut config = genesis_pack::mvp(seed);
    config.agent_count = agents as u32;
    let ticks = days * TICKS_PER_DAY;
    println!("Замер: агентов {agents}, местность без края, {days} сим. дн. ({ticks} тактов), зерно {seed}");

    let dir = tempfile::tempdir()?;
    let opts = Options { durability: Durability::Day, ..Options::default() };
    let profile = Profile::personal();
    authorize(Actor::Owner, &Action::CreateWorld { preset: Some(config.preset.id().into()) }, &profile)?;
    authorize(Actor::Owner, &Action::RunWorld, &profile)?;
    let started = Instant::now();
    let brain = BrainV0::new(config.seed, config.rng_salt);
    let mut rt = Runtime::create(dir.path(), "bench", config, profile, brain, opts)?;
    println!("  создание мира: {:.3} с", started.elapsed().as_secs_f64());
    let stop = AtomicBool::new(false);
    let stats = rt.run(Pace::Max, Some(ticks), &stop, |_, _| {})?;
    let world = rt.world();
    let state = world.state();
    let records: usize = state.chunks.values().map(|d| d.plants.len()).sum();
    let far = state.pos.iter().map(|(_, p)| (p.x - state.start.x).abs().max((p.y - state.start.y).abs())).max();
    println!(
        "  счёт с мозгом и журналами: {:.2} с → {:.0} тактов/с",
        stats.elapsed.as_secs_f64(),
        stats.ticks as f64 / stats.elapsed.as_secs_f64()
    );
    println!("  живых в конце: {} из {agents}; дальше всех от старта: {} участков", world.alive(), far.unwrap_or(0));
    println!(
        "  участков местности: с записями {} (записей {records}), открыто {}, активных {}, в памяти {}",
        state.chunks.len(),
        state.discovered.len(),
        world.active_chunks().count(),
        world.cache().len()
    );
    rt.close()?;

    let started = Instant::now();
    let report = verify(dir.path())?;
    let secs = started.elapsed().as_secs_f64();
    let verdict = if report.ok() { "хеши совпали" } else { "НЕ СОВПАЛО" };
    println!("  проверка повтором (без мозга): {secs:.2} с → {:.0} тактов/с, {verdict}", report.ticks as f64 / secs);
    let size: u64 = std::fs::read_dir(dir.path())?.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum();
    println!(
        "  размер журналов: {:.1} МБ (≈ {:.0} МБ на сим. год)",
        size as f64 / 1e6,
        size as f64 / 1e6 * 365.0 / days as f64
    );
    if !report.ok() {
        return Err(format!("повтор не совпал: {:?}", report.problem).into());
    }
    Ok(())
}
