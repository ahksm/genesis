// Листы с рисунками персонажей — только для разработчика (`npm run
// characters`): на фигурки, лица и портреты нужно смотреть глазами.
//
//   moodSheet     — каждое настроение: спереди, в профиль, со спины и в позах;
//   crowdSheet    — первые 50 агентов рядом (различаются ли они);
//   poseSheet     — три сложения × три вида одежды во всех кадрах;
//   portraitSheet — портреты 12 агентов во всех настроениях.

import { FONT } from './art-beings';
import { BUILDS } from './art-figure';
import { GARMENTS } from './art-garments';
import { composeFigure, FIGURE_FRAMES, lookOf, type CharacterLook, type FigureFrame } from './character';
import { DRAWN_MOODS, type Mood } from './mood';
import { blit, emptyRaster, type Raster } from './pixels';
import { composePortrait } from './portrait';

type RGB3 = readonly [number, number, number];
/** Фон листов: луг летом, снег и ночь — на них фигурки и стоят в мире. */
const GRASS: RGB3 = [85, 140, 74];
const SNOW: RGB3 = [211, 220, 237];
const PANEL: RGB3 = [22, 27, 34];

function fill(r: Raster, x0: number, y0: number, w: number, h: number, c: RGB3): void {
  for (let y = Math.max(0, y0); y < Math.min(r.h, y0 + h); y++) {
    for (let x = Math.max(0, x0); x < Math.min(r.w, x0 + w); x++) {
      const o = (y * r.w + x) * 4;
      r.rgba[o] = c[0];
      r.rgba[o + 1] = c[1];
      r.rgba[o + 2] = c[2];
      r.rgba[o + 3] = 255;
    }
  }
}

function label(r: Raster, text: string, x: number, y: number, c: RGB3 = [244, 241, 232]): void {
  let at = x;
  for (const ch of text) {
    const rows = FONT[ch];
    if (rows) {
      for (let yy = 0; yy < rows.length; yy++) {
        const row = rows[yy] ?? '';
        for (let xx = 0; xx < row.length; xx++) if (row[xx] !== '.') fill(r, at + xx, y + yy, 1, 1, c);
      }
    }
    at += 4;
  }
}

/** Фигурка ногами на линии baseY, серединой в cx. */
function stand(r: Raster, fig: Raster, cx: number, baseY: number): void {
  blit(r, fig, cx - (fig.w >> 1), baseY - fig.h);
}

function extrasFor(mood: Mood): { mood: Mood; sick: boolean; slump: boolean; bandage: boolean } {
  return { mood, sick: mood === 'sick', slump: mood === 'tired', bandage: mood === 'pain' };
}

/** Каждое настроение × (спереди, профиль, спина, сидит, ест, пьёт, лежит) для двух агентов. */
export function moodSheet(ids: readonly number[] = [3, 5]): Raster {
  const moods = DRAWN_MOODS;
  const frames: FigureFrame[] = ['fig_s_stand', 'fig_e_stand', 'fig_n_stand', 'fig_sit', 'fig_eat', 'fig_drink', 'fig_lie'];
  const cw = 22;
  const ch = 24;
  const w = moods.length * cw + 4;
  const blockH = frames.length * ch + 4;
  const out = emptyRaster(w, blockH * ids.length);
  ids.forEach((id, k) => {
    const look = lookOf({ id });
    fill(out, 0, k * blockH, w, blockH, k % 2 === 0 ? GRASS : SNOW);
    moods.forEach((mood, mx) => {
      frames.forEach((frame, fy) => {
        const m: Mood = frame === 'fig_lie' ? 'sleep' : mood;
        stand(out, composeFigure(look, frame, extrasFor(m)), 2 + mx * cw + (cw >> 1), k * blockH + 2 + (fy + 1) * ch - 2);
      });
    });
  });
  return out;
}

/** Первые `count` агентов рядом, спереди, со спокойным лицом. */
export function crowdSheet(count = 50, perRow = 10): Raster {
  const cw = 20;
  const ch = 30;
  const rows = Math.ceil(count / perRow);
  const out = emptyRaster(perRow * cw + 4, rows * ch + 4);
  fill(out, 0, 0, out.w, out.h, GRASS);
  for (let k = 0; k < count; k++) {
    const id = k + 1;
    const cx = 2 + (k % perRow) * cw + (cw >> 1);
    const base = 2 + Math.floor(k / perRow) * ch + 22;
    stand(out, composeFigure(lookOf({ id }), 'fig_s_stand', { mood: 'calm' }), cx, base);
    const text = `A${id}`;
    label(out, text, cx - text.length * 2, base + 2);
  }
  return out;
}

/** Три сложения × виды одежды: все кадры подряд. */
export function poseSheet(): Raster {
  const looks: CharacterLook[] = [];
  let n = 0;
  for (const build of BUILDS) {
    for (const g of GARMENTS) {
      n++;
      looks.push({ ...lookOf({ id: n * 3 }), build, garment: g.id });
    }
  }
  const cw = 22;
  const ch = 24;
  const out = emptyRaster(FIGURE_FRAMES.length * cw + 4, looks.length * ch + 4);
  fill(out, 0, 0, out.w, out.h, GRASS);
  looks.forEach((look, y) => {
    FIGURE_FRAMES.forEach((frame, x) => {
      stand(out, composeFigure(look, frame, { mood: frame === 'fig_lie' ? 'sleep' : 'calm' }), 2 + x * cw + (cw >> 1), 2 + (y + 1) * ch - 2);
    });
  });
  return out;
}

/** Портреты: по строке на агента, по столбцу на настроение. */
export function portraitSheet(ids: readonly number[] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]): Raster {
  const moods = DRAWN_MOODS;
  const cell = 34;
  const out = emptyRaster(moods.length * cell + 2, ids.length * cell + 2);
  fill(out, 0, 0, out.w, out.h, PANEL);
  ids.forEach((id, y) => {
    const look = lookOf({ id });
    moods.forEach((mood, x) => {
      blit(out, composePortrait(look, mood, { bandage: mood === 'pain', sick: mood === 'sick' }), 2 + x * cell, 2 + y * cell);
    });
  });
  return out;
}

/** Крупно: лица всех настроений спереди и в профиль для трёх тонов кожи (по пять в ряд). */
export function faceSheet(ids: readonly number[] = [1, 5, 9]): Raster {
  const moods = DRAWN_MOODS;
  const perRow = 5;
  const cw = 30;
  const ch = 24;
  const rows = Math.ceil(moods.length / perRow);
  const out = emptyRaster(perRow * cw + 2, ids.length * rows * ch + 2);
  ids.forEach((id, k) => {
    const look = lookOf({ id });
    fill(out, 0, k * rows * ch, out.w, rows * ch + 2, k % 2 === 0 ? GRASS : SNOW);
    moods.forEach((mood, m) => {
      const x = 1 + (m % perRow) * cw;
      const y = 1 + (k * rows + Math.floor(m / perRow) + 1) * ch - 2;
      stand(out, composeFigure(look, 'fig_s_stand', extrasFor(mood)), x + 8, y);
      stand(out, composeFigure(look, 'fig_e_stand', extrasFor(mood)), x + 22, y);
    });
  });
  return out;
}

/** Крупно: особые позы (сидит, ест, пьёт, лежит) трёх сложений. */
export function specialSheet(ids: readonly number[] = [3, 5, 13, 4]): Raster {
  const frames: FigureFrame[] = ['fig_sit', 'fig_eat', 'fig_drink', 'fig_lie', 'fig_e_walk1', 'fig_e_walk2', 'fig_s_walk1', 'fig_n_stand'];
  const cw = 22;
  const ch = 24;
  const out = emptyRaster(frames.length * cw + 2, ids.length * ch + 2);
  fill(out, 0, 0, out.w, out.h, GRASS);
  ids.forEach((id, y) => {
    const look = lookOf({ id });
    frames.forEach((frame, x) => {
      stand(out, composeFigure(look, frame, { mood: frame === 'fig_lie' ? 'sleep' : 'calm' }), 1 + x * cw + (cw >> 1), 1 + (y + 1) * ch - 2);
    });
  });
  return out;
}

/** Крупно: портреты двух агентов во всех настроениях, по пять в ряд. */
export function portraitZoomSheet(ids: readonly number[] = [5, 9]): Raster {
  const moods = DRAWN_MOODS;
  const perRow = 5;
  const cell = 34;
  const rows = Math.ceil(moods.length / perRow);
  const out = emptyRaster(perRow * cell + 2, ids.length * rows * cell + 2);
  fill(out, 0, 0, out.w, out.h, PANEL);
  ids.forEach((id, k) => {
    const look = lookOf({ id });
    moods.forEach((mood, m) => {
      blit(out, composePortrait(look, mood, { bandage: mood === 'pain', sick: mood === 'sick' }), 2 + (m % perRow) * cell, 2 + (k * rows + Math.floor(m / perRow)) * cell);
    });
  });
  return out;
}

/**
 * Часть 3: семья. Ряд 1 — женщина и мужчина (крой по полу), подросток,
 * ребёнок, малыш, младенец; ряд 2 — младенец и малыш на руках во всех
 * сторонах; ряд 3 — лица «плачет» и «заботится» у малыша и младенца; ряд 4 —
 * портреты: мать, отец, их дети разного возраста (облик от родителей).
 */
export function familySheet(): Raster {
  const W = 230;
  const r = emptyRaster(W, 150);
  fill(r, 0, 0, W, 150, GRASS);
  const mother = lookOf({ id: 3, sex: 'female' });
  const father = lookOf({ id: 8, sex: 'male' });
  const kid = (id: number, sex: 'female' | 'male', body: CharacterLook['body']): CharacterLook =>
    lookOf({ id, sex, body, ageStage: body === 'adult' ? 'adult' : 'child', mother, father });
  const row1: Array<[CharacterLook, FigureFrame]> = [
    [mother, 'fig_s_stand'],
    [father, 'fig_s_stand'],
    [kid(21, 'female', 'youth'), 'fig_s_stand'],
    [kid(22, 'male', 'child'), 'fig_s_stand'],
    [kid(23, 'female', 'child'), 'fig_e_walk1'],
    [kid(24, 'male', 'toddler'), 'fig_s_stand'],
    [kid(25, 'female', 'toddler'), 'fig_e_walk1'],
    [kid(26, 'male', 'baby'), 'fig_lie'],
  ];
  row1.forEach(([look, frame], i) => stand(r, composeFigure(look, frame, { mood: 'calm' }), 12 + i * 26, 30));
  // Ряд 2: на руках (так же, как ставит сцена).
  const baby = kid(26, 'male', 'baby');
  const tod = kid(24, 'male', 'toddler');
  const held: Array<[CharacterLook, FigureFrame, FigureFrame]> = [
    [baby, 'fig_s_stand', 'fig_held_s'],
    [baby, 'fig_e_walk1', 'fig_held_e'],
    [baby, 'fig_n_stand', 'fig_held_n'],
    [tod, 'fig_s_stand', 'fig_held_s'],
    [tod, 'fig_e_stand', 'fig_held_e'],
    [tod, 'fig_n_walk2', 'fig_held_n'],
  ];
  held.forEach(([child, cf, hf], i) => {
    const big = composeFigure(mother, cf, { mood: cf.startsWith('fig_n') ? null : 'care' });
    const small = composeFigure(child, hf, { mood: 'calm' });
    const px = 16 + i * 34;
    const top = 70 - big.h;
    blit(r, big, px - (big.w >> 1), top);
    const isBaby = child.body === 'baby';
    let left = px - 2;
    let t = top + 8;
    if (hf === 'fig_held_n') {
      left = isBaby ? px + 2 : px - 1;
      t = isBaby ? top + 6 : top + 8;
    } else if (hf === 'fig_held_e') {
      left = isBaby ? px - 4 : px - 3;
      t = isBaby ? top + 10 : top + 8;
    } else if (isBaby) {
      left = px - (small.w >> 1);
      t = top + 10;
    }
    blit(r, small, left, t);
  });
  // Ряд 3: лица маленьких.
  const moods: Mood[] = ['calm', 'cry', 'sleep', 'suffer', 'sick', 'content'];
  moods.forEach((m, i) => {
    stand(r, composeFigure(tod, 'fig_s_stand', { mood: m }), 10 + i * 18, 100);
    stand(r, composeFigure(baby, 'fig_lie', { mood: m }), 120 + i * 18, 100);
  });
  // Ряд 4: портреты (в четверть размера листа: 32×32 пикселя).
  const fam = [mother, father, kid(21, 'female', 'youth'), kid(24, 'male', 'toddler'), kid(26, 'male', 'baby')];
  fam.forEach((l, i) => blit(r, composePortrait(l, i === 3 ? 'cry' : i === 0 ? 'care' : 'calm'), 4 + i * 34, 108));
  return r;
}
