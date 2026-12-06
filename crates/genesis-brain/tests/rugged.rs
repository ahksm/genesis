//! The brain gets `rugged` (how broken the ground of a patch is) in what it
//! sees and does nothing with it: no innate reaction (plan «Планета»,
//! stage 1, section 6 and acceptance item 19).

use genesis_brain::Brain;
use genesis_brain::v0::BrainV0;
use genesis_core::{Preset, TICKS_PER_DAY, TickInputs, World};

/// Two brains of one seed live the same three days and nights (the first
/// camp, the walk back in the evening, the night at the camp, the first
/// remembered dusk); one of them is shown other `rugged` numbers on every
/// patch at every tick. They decide the same at every tick and remember
/// the same at the end.
#[test]
fn decisions_do_not_depend_on_how_broken_the_ground_is() {
    for seed in [1, 42] {
        let (mut w, _) = World::genesis(genesis_pack::mvp(seed).with_preset(Preset::Group)).unwrap();
        let (mut plain, mut other) = (BrainV0::new(seed, 0), BrainV0::new(seed, 0));
        let (mut differed, mut uneven) = (0u64, false);
        for _ in 0..3 * TICKS_PER_DAY {
            let tick = w.tick();
            let seen = w.observations();
            uneven |= seen.iter().flat_map(|o| o.cells.iter()).any(|c| c.rugged > 0);
            let mut changed = seen.clone();
            for cell in changed.iter_mut().flat_map(|o| o.cells.iter_mut()) {
                cell.rugged = cell.rugged.wrapping_mul(7).wrapping_add(tick as u8 | 1);
            }
            differed += u64::from(changed != seen);
            let decisions = plain.decide_batch(tick, &seen);
            assert_eq!(decisions, other.decide_batch(tick, &changed), "seed {seed}, tick {tick}");
            w.step(&TickInputs { tick, decisions, commands: vec![] }).unwrap();
        }
        // Sleepers see nothing; whoever is awake saw other numbers all day.
        assert!(differed > 3 * TICKS_PER_DAY / 3, "seed {seed}: {differed}");
        assert!(uneven, "seed {seed}: the ground in sight was never broken");
        assert!(plain.checkpoint() == other.checkpoint(), "seed {seed}");
        for id in w.state().pos.iter().map(|(id, _)| id) {
            assert_eq!(plain.camp(id), other.camp(id), "seed {seed}, {id:?}");
        }
    }
}
