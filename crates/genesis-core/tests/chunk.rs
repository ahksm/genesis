//! The chunk source trait, used the way the world will use it: boxed, with
//! the real catalog.

use genesis_core::{
    CHUNK_CELLS, COARSE_WATER_FULL, Catalog, ChunkBase, ChunkPos, ChunkSource, CoarseTile, NO_SPECIES, ProcParams,
    TerrainSpec,
};
use genesis_pack::mvp;

/// Flat ground: land in chunks of even column, a lake in the others.
struct Flat(TerrainSpec);

impl ChunkSource for Flat {
    fn spec(&self) -> &TerrainSpec {
        &self.0
    }

    fn generate(&self, pos: ChunkPos, _: &Catalog) -> ChunkBase {
        let lake = pos.cx.rem_euclid(2) == 1;
        ChunkBase {
            pos,
            elevation: vec![if lake { 290 } else { 420 }; CHUNK_CELLS].into(),
            basin: vec![if lake { 11 } else { 0 }; CHUNK_CELLS].into(),
            rugged: vec![0; CHUNK_CELLS].into(),
            species: vec![if lake { NO_SPECIES } else { 2 }; CHUNK_CELLS].into(),
            richness: vec![if lake { 0 } else { 9 }; CHUNK_CELLS].into(),
        }
    }
}

#[test]
fn the_default_terrain_is_procedural_with_the_plan_numbers() {
    assert_eq!(
        TerrainSpec::default(),
        TerrainSpec::Procedural(ProcParams { water_level_dm: 300, rugged_permille: 790 })
    );
}

#[test]
fn a_boxed_source_generates_and_sketches_on_both_sides_of_zero() {
    let source: Box<dyn ChunkSource> = Box::new(Flat(TerrainSpec::default()));
    let catalog = mvp(1).catalog;
    assert_eq!(*source.spec(), TerrainSpec::default());
    for pos in [ChunkPos { cy: 0, cx: 0 }, ChunkPos { cy: -7, cx: -1 }, ChunkPos { cy: 1 << 18, cx: -(1 << 18) }] {
        let base = source.generate(pos, &catalog);
        assert_eq!(base.pos, pos);
        // The same chunk again is the same ground: a source keeps no state.
        assert_eq!(base, source.generate(pos, &catalog));
        for plane in
            [base.basin.len(), base.rugged.len(), base.richness.len(), base.elevation.len(), base.species.len()]
        {
            assert_eq!(plane, CHUNK_CELLS);
        }
        // Without an answer of its own, a source sketches by reducing the chunk.
        let tile = source.sketch(pos, &catalog);
        assert_eq!(tile, CoarseTile::reduce(&base));
        let lake = pos.cx.rem_euclid(2) == 1;
        for block in tile.0 {
            assert_eq!(block.elevation_m, if lake { 29 } else { 42 });
            assert_eq!(block.water, if lake { COARSE_WATER_FULL } else { 0 });
            assert_eq!(block.species, if lake { 255 } else { 2 });
        }
    }
}
