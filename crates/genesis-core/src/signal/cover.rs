//! What the ground of a patch does to signals: forest muffles sound,
//! water adds noise. Signals read the ground only through [`CoverMap`],
//! so tests can hand in any map and the grid does not depend on how the
//! ground is stored.

use crate::chunk::chunk_of;
use crate::climate::Now;
use crate::env::{Env, Ground};
use crate::terrain::Patch;
use crate::world::{Pos, World};

/// The parts of a patch that matter to signals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cover {
    /// Trees with a canopy grow here (dense foliage for ISO 9613-2, A.1).
    pub forest: bool,
    /// Unfrozen water: heard as background noise.
    pub water: bool,
}

/// Cover of patches by position.
pub trait CoverMap {
    fn cover(&mut self, p: Pos) -> Cover;
}

impl<F: FnMut(Pos) -> Cover> CoverMap for F {
    fn cover(&mut self, p: Pos) -> Cover {
        self(p)
    }
}

/// Cover of a patch of the ground: a plant that gives shade is a tree
/// (the catalog's trees are the plants with `shade > 0`); water is the
/// water of today, not frozen.
pub fn cover_of(env: &Env<'_>, now: &Now, p: &Patch) -> Cover {
    Cover { forest: env.shade(p) > 0, water: env.water_depth(now, p) > 0 && !env.frozen(now, p) }
}

/// Cover read through a [`Ground`] during a step (for rule systems).
pub struct GroundCover<'g, 'a> {
    pub ground: &'g mut Ground<'a>,
    pub env: Env<'a>,
    pub now: &'g Now,
}

impl CoverMap for GroundCover<'_, '_> {
    fn cover(&mut self, p: Pos) -> Cover {
        let patch = self.ground.patch(p);
        cover_of(&self.env, self.now, &patch)
    }
}

/// Cover read from a world between steps (for observations and tools).
pub struct WorldCover<'w> {
    world: &'w World,
    /// The chunk read last and its patches' cover, so that a line of
    /// patches does not look the chunk up again for every patch.
    last: Option<(crate::chunk::ChunkPos, std::borrow::Cow<'w, crate::chunk::ChunkBase>)>,
}

impl<'w> WorldCover<'w> {
    pub fn new(world: &'w World) -> Self {
        Self { world, last: None }
    }
}

impl CoverMap for WorldCover<'_> {
    fn cover(&mut self, p: Pos) -> Cover {
        let (chunk, li) = chunk_of(p);
        if self.last.as_ref().is_none_or(|(c, _)| *c != chunk) {
            self.last = Some((chunk, self.world.chunk_base(chunk)));
        }
        let base = &self.last.as_ref().expect("just set").1;
        let patch = Patch::of(base, usize::from(li));
        cover_of(&self.world.env(), self.world.now(), &patch)
    }
}
