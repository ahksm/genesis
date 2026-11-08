// Temporary profiling aid (engineer B); not part of the deliverable.
use genesis_brain::Brain;
use genesis_brain::v0::BrainV0;
use genesis_core::{TickInputs, World};
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args[1].parse().unwrap();
    let days: u64 = args[2].parse().unwrap();
    let (mut world, _) = World::genesis(genesis_pack::mvp(seed)).unwrap();
    let mut brain = BrainV0::new(seed, 0);
    let (mut to, mut tb, mut ts, mut th) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut chunk = Instant::now();
    for i in 0..days * 1440 {
        let t = world.tick();
        let a = Instant::now();
        let obs = world.observations();
        let b = Instant::now();
        let d = brain.decide_batch(t, &obs);
        let c = Instant::now();
        world.step(&TickInputs { tick: t, decisions: d, commands: vec![] }).unwrap();
        let e = Instant::now();
        let _ = world.state_hash();
        th += e.elapsed();
        to += b - a;
        tb += c - b;
        ts += e - c;
        if (i + 1) % (30 * 1440) == 0 {
            println!("day {} alive {} plants {} obs {:?} brain {:?} step {:?} hash {:?} | last 30d {:.0} t/s", (i + 1) / 1440, world.alive(), world.state().plants.len(), to, tb, ts, th, 30.0 * 1440.0 / chunk.elapsed().as_secs_f64());
            chunk = Instant::now();
        }
    }
    let _ = world.state_hash();
    if days * 1440 % (30 * 1440) != 0 {
        println!("obs {:?} brain {:?} step {:?}", to, tb, ts);
    }
}
