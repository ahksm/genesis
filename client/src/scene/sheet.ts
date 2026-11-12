// Раскладка всех рисунков сцены одной картинкой: атлас плюс плитки земли.
// Нужна только разработчику: `npm run atlas` увеличивает её в 6 раз и
// сохраняет в PNG, чтобы смотреть на рисунки глазами, а не в коде.

import { TILE_SETS, type TileSetName } from './art-ground';
import { buildAtlas } from './atlas';
import { skinOf, type GroundKind } from './palette';
import { blit, emptyRaster, hash2, type Raster } from './pixels';
import { flowerFor, paintTile, tileColours } from './tiles';

const BG: readonly [number, number, number] = [16, 20, 24];
const GAP = 2;

const KINDS: Array<{ kind: GroundKind; set: TileSetName }> = [
  { kind: 'meadow', set: 'grass' },
  { kind: 'forest', set: 'grass' },
  { kind: 'soil', set: 'soil' },
  { kind: 'sand', set: 'sand' },
  { kind: 'rock', set: 'rock' },
  { kind: 'snow', set: 'snow' },
  { kind: 'mud', set: 'mud' },
];

/** Лист с рисунками на день года doy (1×, увеличивает уже скрипт). */
export function contactSheet(doy: number, daysPerYear = 365, dryness = 0.8): Raster {
  const skin = skinOf(doy, daysPerYear, dryness);
  const atlas = buildAtlas(skin);
  // Плитки: по строке на вид земли (4 варианта), плюс четыре ступени света.
  const tilesW = 4 * (16 + GAP) + 4 * (16 + GAP) + GAP;
  const tilesH = KINDS.length * (16 + GAP) + GAP;
  const w = Math.max(atlas.width, tilesW);
  const h = atlas.height + tilesH + GAP * 2;
  const out = emptyRaster(w, h);
  for (let i = 0; i < w * h; i++) {
    out.rgba[i * 4] = BG[0];
    out.rgba[i * 4 + 1] = BG[1];
    out.rgba[i * 4 + 2] = BG[2];
    out.rgba[i * 4 + 3] = 255;
  }
  blit(out, { w: atlas.width, h: atlas.height, rgba: atlas.rgba }, 0, 0);
  let y = atlas.height + GAP * 2;
  for (const { kind, set } of KINDS) {
    const tiles = TILE_SETS[set];
    for (let v = 0; v < 4; v++) {
      const tile = tiles[v];
      if (!tile) continue;
      const c = tileColours(skin.ground[kind], 0, flowerFor(hash2(v, 7), skin));
      paintTile(out, GAP + v * (16 + GAP), y, tile, c);
    }
    // Те же плитки на четырёх ступенях света: так видно, как читается склон.
    for (let s = -2; s <= 1; s++) {
      const tile = tiles[0];
      if (!tile) continue;
      const c = tileColours(skin.ground[kind], s, flowerFor(hash2(s, 3), skin));
      paintTile(out, GAP + (4 + s + 2) * (16 + GAP), y, tile, c);
    }
    y += 16 + GAP;
  }
  return out;
}
