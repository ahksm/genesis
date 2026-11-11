// Атлас: все рисунки сцены, собранные в одну картинку RGBA. Собирается в
// памяти при запуске (и заново, когда время года сдвинулось на шаг), раскладка
// при этом не меняется — меняются только цвета, поэтому текстуры остаются
// теми же.
//
// Заодно здесь получаются производные рисунки: заснеженные кроны (снег ложится
// по верхнему краю), серая рубаха отдельным слоем (её красит цвет агента),
// контуры силуэтов (агента видно сквозь крону) и пузырьки нужды со значками.

import { BEING_ART, FONT, FX_ART, ICON_ART, MARK_ART } from './art-beings';
import { PLANT_ART } from './art-plants';
import { PAL, type RGB, type Skin } from './palette';
import { art, blit, emptyRaster, outlineOf, rasterise, snowOn, type Raster, type Resolve } from './pixels';

export interface AtlasFrame {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Atlas {
  width: number;
  height: number;
  rgba: Uint8Array;
  frames: Record<string, AtlasFrame>;
}

/** Ширина атласа в пикселях (высота подбирается по содержимому). */
const ATLAS_W = 256;
const PAD = 1;

/** Слоты рубахи: из них получается отдельный слой, который красят цветом агента. */
const CLOTH = new Set(['cloth0', 'cloth1', 'cloth2']);

/** Растения, которым нужен заснеженный вариант. */
const SNOWY = [
  'tree_a',
  'tree_b',
  'tree_c',
  'bare_a',
  'bare_b',
  'bare_c',
  'fruit_plain',
  'fruit_bloom',
  'fruit_crop',
  'nut_plain',
  'nut_crop',
  'bush_a',
  'bush_a_crop',
  'bush_a_toxic',
  'bush_a_toxic_crop',
  'bush_b',
  'bush_b_crop',
  'bush_b_toxic',
  'bush_b_toxic_crop',
  'bush_bare',
  'cereal',
  'cereal_b',
  'reed_a',
  'reed_b',
  'pile',
];

/** Кадры агентов, для которых нужен контур (их видно сквозь крону). */
const SILHOUETTES = ['fig_s_stand', 'fig_n_stand', 'fig_e_stand', 'fig_lie', 'fig_sit', 'tok_stand', 'tok_lie'];

function resolverFor(skin: Skin): Resolve {
  return (slot: string): RGB | null => {
    if (slot.startsWith('leaf')) return skin.leaf[Number(slot.slice(4)) as 0 | 1 | 2 | 3] ?? null;
    if (slot.startsWith('bush')) return skin.bush[Number(slot.slice(4)) as 0 | 1 | 2 | 3] ?? null;
    return PAL[slot] ?? null;
  };
}

/** Тот же разбор, но часть слотов пропускается (или только они и берутся). */
function filtered(base: Resolve, keep: (slot: string) => boolean): Resolve {
  return (slot) => (keep(slot) ? base(slot) : null);
}

/** Все рисунки атласа на этот сезон: имя → растр. */
function rasters(skin: Skin): Map<string, Raster> {
  const resolve = resolverFor(skin);
  const out = new Map<string, Raster>();
  const snowLight = PAL['snow3'] as RGB;
  const snowShade = PAL['snow1'] as RGB;

  for (const [name, a] of Object.entries(PLANT_ART)) {
    const r = rasterise(a, resolve);
    out.set(`p_${name}`, r);
    if (SNOWY.includes(name)) out.set(`p_${name}_snow`, snowOn(r, snowLight, snowShade));
  }

  // Агент: слой без рубахи и слой рубахи серым (его красит цвет агента).
  const noCloth = filtered(resolve, (s) => !CLOTH.has(s));
  const onlyCloth = filtered(resolve, (s) => CLOTH.has(s));
  for (const [name, a] of Object.entries(BEING_ART)) {
    out.set(`b_${name}`, rasterise(a, noCloth));
    out.set(`t_${name}`, rasterise(a, onlyCloth));
    if (SILHOUETTES.includes(name)) out.set(`s_${name}`, outlineOf(rasterise(a, resolve), PAL['linen'] as RGB));
  }

  for (const [name, a] of Object.entries(MARK_ART)) out.set(`m_${name}`, rasterise(a, resolve));

  // Пузырьки нужды: рамка плюс значок внутри, цвет значка — цвет нужды.
  const bubble = rasterise(MARK_ART['bubble'] ?? art([], {}), resolve);
  for (const [need, icon] of Object.entries(ICON_ART)) {
    const r = { w: bubble.w, h: bubble.h, rgba: Uint8Array.from(bubble.rgba) };
    const glyph = rasterise(art(icon, { T: need, t: 'paper' }), resolve);
    blit(r, glyph, 2, 2);
    out.set(`u_${need}`, r);
  }

  for (const [name, a] of Object.entries(FX_ART)) out.set(`f_${name}`, rasterise(a, resolve));
  for (const [ch, rows] of Object.entries(FONT)) out.set(`g_${ch}`, rasterise(art(rows, { L: 'linen' }), resolve));
  return out;
}

/**
 * Раскладка атласа: полками сверху вниз, в порядке имён (он не зависит от
 * сезона), поэтому при пересборке кадры остаются на своих местах.
 */
function layout(sizes: Array<{ name: string; w: number; h: number }>): { frames: Record<string, AtlasFrame>; height: number } {
  const frames: Record<string, AtlasFrame> = {};
  let x = PAD;
  let y = PAD;
  let shelf = 0;
  for (const s of [...sizes].sort((a, b) => b.h - a.h || a.name.localeCompare(b.name))) {
    if (x + s.w + PAD > ATLAS_W) {
      x = PAD;
      y += shelf + PAD;
      shelf = 0;
    }
    frames[s.name] = { x, y, w: s.w, h: s.h };
    x += s.w + PAD;
    shelf = Math.max(shelf, s.h);
  }
  const height = y + shelf + PAD;
  // Высота кратна 4: текстура ровнее ложится в видеопамять.
  return { frames, height: Math.ceil(height / 4) * 4 };
}

export function buildAtlas(skin: Skin): Atlas {
  const map = rasters(skin);
  const { frames, height } = layout([...map].map(([name, r]) => ({ name, w: r.w, h: r.h })));
  const sheet = emptyRaster(ATLAS_W, height);
  for (const [name, r] of map) {
    const f = frames[name];
    if (f) blit(sheet, r, f.x, f.y);
  }
  return { width: ATLAS_W, height, rgba: sheet.rgba, frames };
}
