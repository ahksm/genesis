// Temporary debugging aid (engineer B); not part of the deliverable.
use genesis_brain::Brain;
use genesis_brain::v0::BrainV0;
use genesis_core::{EntityId, TickInputs, World};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args[1].parse().unwrap();
    let agent: u64 = args[2].parse().unwrap();
    let from: u64 = args[3].parse().unwrap();
    let to: u64 = args[4].parse().unwrap();
    let every: u64 = args.get(5).map_or(30, |s| s.parse().unwrap());
    let (mut world, _) = World::genesis(genesis_pack::mvp(seed)).unwrap();
    let mut brain = BrainV0::new(seed, 0);
    let cal = world.calendar();
    while world.tick() < to {
        let t = world.tick();
        let obs = world.observations();
        let d = brain.decide_batch(t, &obs);
        if t >= from && t % every == 0 {
            if let Some(o) = obs.iter().find(|o| o.agent == EntityId(agent)) {
                let a = d.iter().find(|x| x.agent == EntityId(agent)).unwrap().action;
                let foodhere = o.cells.iter().find(|c| c.dx == 0 && c.dy == 0).map(|c| (c.species, c.food));
                let vis: u32 = o.cells.iter().map(|c| c.food as u32).sum();
                println!(
                    "{} t{} ({},{}) h{} th{} e{} core{} felt{} light{} asleep{} others{} {:?} here{:?} visfood{} | {}",
                    { let s = cal.time(t); format!("{}.{:02} {:02}:{:02}", s.day, s.month, s.hour, s.minute) },
                    t,
                    o.x,
                    o.y,
                    o.hunger / 10000,
                    o.thirst / 10000,
                    o.energy / 10000,
                    o.core_temp,
                    o.felt_temp,
                    o.light,
                    o.asleep,
                    o.others.len(),
                    a,
                    foodhere,
                    vis,
                    brain.debug_mind(EntityId(agent))
                );
            }
        }
        world.step(&TickInputs { tick: t, decisions: d, commands: vec![] }).unwrap();
    }
}
