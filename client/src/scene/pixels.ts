// Пиксельная кухня: рисунки заданы в коде строками («сетками»), по знаку на
// пиксель; знак означает слот палитры. Из сетки получается растр RGBA, из
// растров — атлас и куски земли. Ничего не сглаживается и не размывается:
// только целые пиксели.

import type { RGB } from './palette';

/** Рисунок: строки одинаковой длины и значение каждого знака (слот палитры). */
export interface Art {
  rows: readonly string[];
  /** Знак → слот палитры; можно «слот:прозрачность», например `ink:0.5`. Пробел и точка — пусто. */
  legend: Record<string, string>;
}

export interface Raster {
  w: number;
  h: number;
  /** RGBA без умноженной альфы. */
  rgba: Uint8Array;
}

export type Resolve = (slot: string) => RGB | null;

export function art(rows: readonly string[], legend: Record<string, string>): Art {
  return { rows, legend };
}

export function emptyRaster(w: number, h: number): Raster {
  return { w, h, rgba: new Uint8Array(w * h * 4) };
}

/** Сетка → растр. Неизвестный знак считается пустым. */
export function rasterise(a: Art, resolve: Resolve): Raster {
  const h = a.rows.length;
  const w = a.rows.reduce((m, r) => Math.max(m, r.length), 0);
  const out = emptyRaster(w, h);
  for (let y = 0; y < h; y++) {
    const row = a.rows[y] ?? '';
    for (let x = 0; x < row.length; x++) {
      const ch = row[x] ?? ' ';
      if (ch === ' ' || ch === '.') continue;
      const spec = a.legend[ch];
      if (!spec) continue;
      const [slot, alphaText] = spec.split(':');
      const c = resolve(slot ?? '');
      if (!c) continue;
      const alpha = alphaText === undefined ? 1 : Number(alphaText);
      const o = (y * w + x) * 4;
      out.rgba[o] = c[0];
      out.rgba[o + 1] = c[1];
      out.rgba[o + 2] = c[2];
      out.rgba[o + 3] = Math.round(255 * Math.max(0, Math.min(1, alpha)));
    }
  }
  return out;
}

/** Копия растра. */
export function copyRaster(r: Raster): Raster {
  return { w: r.w, h: r.h, rgba: Uint8Array.from(r.rgba) };
}

/** Отражение по горизонтали (пригодится для разнообразия одинаковых кустов). */
export function mirrorRaster(r: Raster): Raster {
  const out = emptyRaster(r.w, r.h);
  for (let y = 0; y < r.h; y++) {
    for (let x = 0; x < r.w; x++) {
      const from = (y * r.w + x) * 4;
      const to = (y * r.w + (r.w - 1 - x)) * 4;
      out.rgba[to] = r.rgba[from] ?? 0;
      out.rgba[to + 1] = r.rgba[from + 1] ?? 0;
      out.rgba[to + 2] = r.rgba[from + 2] ?? 0;
      out.rgba[to + 3] = r.rgba[from + 3] ?? 0;
    }
  }
  return out;
}

/**
 * Снег сверху: на каждом столбце ложится 1–2 пикселя снега по верхнему краю
 * рисунка (так заснеженная крона получается из той же сетки).
 */
export function snowOn(r: Raster, snowLight: RGB, snowShade: RGB): Raster {
  const out = copyRaster(r);
  for (let x = 0; x < r.w; x++) {
    let top = -1;
    for (let y = 0; y < r.h; y++) {
      if ((r.rgba[(y * r.w + x) * 4 + 3] ?? 0) > 0) {
        top = y;
        break;
      }
    }
    if (top < 0) continue;
    const thick = (x * 7 + top * 3) % 5 === 0 ? 1 : 2;
    for (let k = 0; k < thick; k++) {
      const y = top + k;
      if (y >= r.h) break;
      const o = (y * r.w + x) * 4;
      if ((r.rgba[o + 3] ?? 0) === 0) continue;
      const c = k === 0 ? snowLight : snowShade;
      out.rgba[o] = c[0];
      out.rgba[o + 1] = c[1];
      out.rgba[o + 2] = c[2];
      out.rgba[o + 3] = 255;
    }
  }
  return out;
}

/**
 * Контур силуэта: пиксели по краю рисунка одним цветом. Им агента видно
 * сквозь крону или скалу.
 */
export function outlineOf(r: Raster, colour: RGB): Raster {
  const out = emptyRaster(r.w, r.h);
  const solid = (x: number, y: number): boolean => x >= 0 && y >= 0 && x < r.w && y < r.h && (r.rgba[(y * r.w + x) * 4 + 3] ?? 0) > 128;
  for (let y = 0; y < r.h; y++) {
    for (let x = 0; x < r.w; x++) {
      if (!solid(x, y)) continue;
      if (solid(x - 1, y) && solid(x + 1, y) && solid(x, y - 1) && solid(x, y + 1)) continue;
      const o = (y * r.w + x) * 4;
      out.rgba[o] = colour[0];
      out.rgba[o + 1] = colour[1];
      out.rgba[o + 2] = colour[2];
      out.rgba[o + 3] = 255;
    }
  }
  return out;
}

/** Растр в растр, с обрезкой по краям приёмника; пустые пиксели не копируются. */
export function blit(dst: Raster, src: Raster, atX: number, atY: number): void {
  for (let y = 0; y < src.h; y++) {
    const dy = atY + y;
    if (dy < 0 || dy >= dst.h) continue;
    for (let x = 0; x < src.w; x++) {
      const dx = atX + x;
      if (dx < 0 || dx >= dst.w) continue;
      const so = (y * src.w + x) * 4;
      const a = src.rgba[so + 3] ?? 0;
      if (a === 0) continue;
      const to = (dy * dst.w + dx) * 4;
      if (a === 255) {
        dst.rgba[to] = src.rgba[so] ?? 0;
        dst.rgba[to + 1] = src.rgba[so + 1] ?? 0;
        dst.rgba[to + 2] = src.rgba[so + 2] ?? 0;
        dst.rgba[to + 3] = 255;
        continue;
      }
      const k = a / 255;
      const base = (dst.rgba[to + 3] ?? 0) > 0 ? 1 : 0;
      dst.rgba[to] = Math.round((src.rgba[so] ?? 0) * k + (dst.rgba[to] ?? 0) * (1 - k) * base);
      dst.rgba[to + 1] = Math.round((src.rgba[so + 1] ?? 0) * k + (dst.rgba[to + 1] ?? 0) * (1 - k) * base);
      dst.rgba[to + 2] = Math.round((src.rgba[so + 2] ?? 0) * k + (dst.rgba[to + 2] ?? 0) * (1 - k) * base);
      dst.rgba[to + 3] = Math.max(dst.rgba[to + 3] ?? 0, a);
    }
  }
}

/** Псевдослучайное число от клетки: одно и то же место всегда выглядит одинаково. */
export function hash2(x: number, y: number, salt = 0): number {
  let h = (Math.imul(x + 1, 73856093) ^ Math.imul(y + 1, 19349663) ^ Math.imul(salt + 1, 83492791)) >>> 0;
  h = Math.imul(h ^ (h >>> 15), 2246822507) >>> 0;
  h = Math.imul(h ^ (h >>> 13), 3266489909) >>> 0;
  return (h ^ (h >>> 16)) >>> 0;
}

/** Упорядоченное размывание 4×4 (пороги 0..15): им сделаны мягкие переходы и тени. */
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

export function bayer(x: number, y: number): number {
  return BAYER[(y & 3) * 4 + (x & 3)] ?? 0;
}
