// Атлас: все рисунки сцены, собранные в одну картинку RGBA. Собирается в
// памяти при запуске (и заново, когда время года сдвинулось на шаг), раскладка
// при этом не меняется — меняются только цвета, поэтому текстуры остаются
// теми же.
//
// Заодно здесь получаются производные рисунки: заснеженные кроны (снег ложится
// по верхнему краю), серая рубаха отдельным слоем (её красит цвет агента),
// глаза отдельным слоем (вид агента с лицом или без),
// контуры силуэтов (агента видно сквозь крону) и пузырьки нужды со значками.

import { bandageOf, BEING_ART, faceOf, FONT, FX_ART, ICON_ART, MARK_ART } from './art-beings';
import { PLANT_ART } from './art-plants';
import { overlayRasters } from './character';
import { PAL, type RGB, type Skin } from './palette';
import { art, blit, emptyRaster, ghostOf, rasterise, snowOn, type Raster, type Resolve } from './pixels';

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
/** Слоты волос: тоже отдельный слой, у каждого агента свой цвет волос. */
const HAIR = new Set(['hairL', 'hairD']);

/** Растения, которым нужен заснеженный вариант. */
const SNOWY = [
  'tree_a',
  'tree_b',
  'tree_c',
  'tree_s',
  'bare_a',
  'bare_b',
  'bare_c',
  'fruit_plain',
  'fruit_bloom',
  'fruit_crop',
  'fruit_b_plain',
  'fruit_b_bloom',
  'fruit_b_crop',
  'nut_plain',
  'nut_crop',
  'nut_b_plain',
  'nut_b_crop',
  'bush_a',
  'bush_a_crop',
  'bush_a_toxic',
  'bush_a_toxic_crop',
  'bush_b',
  'bush_b_crop',
  'bush_b_toxic',
  'bush_b_toxic_crop',
  'bush_s',
  'bush_s_crop',
  'bush_s_toxic',
  'bush_s_toxic_crop',
  'bush_bare',
  'bush_s_bare',
  'cereal',
  'cereal_b',
  'reed_a',
  'reed_b',
  'pile',
];

/** Кадры агентов, для которых нужен контур (их видно сквозь крону). */
const SILHOUETTES = [
  'fig_s_stand',
  'fig_n_stand',
  'fig_e_stand',
  'fig_lie',
  'fig_sit',
  'fig_eat',
  'fig_drink',
  'tok_stand',
  'tok_lie',
  'tok_m_stand',
  'tok_m_lie',
  'tok_c_stand',
  'tok_cm_stand',
  'tok_b_stand',
  'tok_bm_stand',
];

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

  // Агент: тело, рубаха серым и волосы серым (их красит цвет агента),
  // повязка раненого и контур с заливкой — им агента видно сквозь крону.
  const body = filtered(resolve, (s) => !CLOTH.has(s) && !HAIR.has(s));
  const onlyCloth = filtered(resolve, (s) => CLOTH.has(s));
  const onlyHair = filtered(resolve, (s) => HAIR.has(s));
  const linen = PAL['linen'] as RGB;
  for (const [name, a] of Object.entries(BEING_ART)) {
    const whole = rasterise(a, resolve);
    out.set(`b_${name}`, rasterise(a, body));
    out.set(`t_${name}`, rasterise(a, onlyCloth));
    out.set(`h_${name}`, rasterise(a, onlyHair));
    const band = emptyRaster(whole.w, whole.h);
    for (const [x, y] of bandageOf(name)) {
      if (x < 0 || y < 0 || x >= band.w || y >= band.h) continue;
      const o = (y * band.w + x) * 4;
      band.rgba[o] = linen[0];
      band.rgba[o + 1] = linen[1];
      band.rgba[o + 2] = linen[2];
      band.rgba[o + 3] = 255;
    }
    out.set(`x_${name}`, band);
    // Простое лицо — тоже отдельный слой: его показывает вид `figure_face`.
    const eyes = faceOf(name);
    if (eyes.length > 0) {
      const face = emptyRaster(whole.w, whole.h);
      const dark = name === 'fig_lie' ? (PAL['skin0'] as RGB) : (PAL['ink'] as RGB);
      for (const [x, y] of eyes) {
        if (x < 0 || y < 0 || x >= face.w || y >= face.h) continue;
        const o = (y * face.w + x) * 4;
        face.rgba[o] = Math.round(dark[0] * (name === 'fig_lie' ? 0.55 : 1));
        face.rgba[o + 1] = Math.round(dark[1] * (name === 'fig_lie' ? 0.55 : 1));
        face.rgba[o + 2] = Math.round(dark[2] * (name === 'fig_lie' ? 0.55 : 1));
        face.rgba[o + 3] = 255;
      }
      out.set(`e_${name}`, face);
    }
    if (SILHOUETTES.includes(name)) {
      const ghost = ghostOf(whole, PAL['ghost'] as RGB, PAL['ink'] as RGB);
      out.set(`s_${name}`, ghost.line);
      out.set(`sf_${name}`, ghost.fill);
    }
  }

  for (const [name, a] of Object.entries(MARK_ART)) out.set(`m_${name}`, rasterise(a, resolve));

  // [персонажи] Лица по настроениям, повязки и капля пота — слои поверх
  // собранных фигурок (сами фигурки собирает `character.ts` в свой кеш).
  for (const [name, r] of overlayRasters()) out.set(name, r);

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
