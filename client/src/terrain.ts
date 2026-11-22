// Раскраска слоёв поверх карты. Слой красится по квадрату мира 64 × 64 участка:
// на вход — данные квадрата (`mapapi.ts`: `parseChunk`, `parseLive`,
// `parseCoarse`), на выход — картинка 64 × 64 в RGBA с умноженной альфой.

import { BLOCK_N, BLOCKS, CHUNK_N, type StaticChunk } from './mapapi';
import type { RGB } from './palette';

export { parseChunk, parseCoarse, parseLive } from './mapapi';

/** Байт в картинке слоя одного квадрата. */
export const LAYER_BYTES = CHUNK_N * CHUNK_N * 4;

function clamp255(v: number): number {
  return v < 0 ? 0 : v > 255 ? 255 : Math.round(v);
}

function putPremul(out: Uint8Array, o: number, r: number, g: number, b: number, a: number): void {
  out[o] = clamp255(r * a);
  out[o + 1] = clamp255(g * a);
  out[o + 2] = clamp255(b * a);
  out[o + 3] = clamp255(255 * a);
}

/**
 * Прячет на картинке слоя участки, которых группа ещё не видела: под туманом
 * слой ничего не показывает. `mask` — блоки 8 × 8 (байт — ряд с севера, бит
 * 0 — запад); null — в квадрате не открыто ничего.
 */
export function hideUnseen(out: Uint8Array, mask: Uint8Array | null): void {
  for (let by = 0; by < BLOCKS; by++) {
    const row = mask ? (mask[by] ?? 0) : 0;
    if (row === 255) continue;
    for (let bx = 0; bx < BLOCKS; bx++) {
      if ((row >> bx) & 1) continue;
      for (let ly = 0; ly < BLOCK_N; ly++) {
        const o = ((by * BLOCK_N + ly) * CHUNK_N + bx * BLOCK_N) * 4;
        out.fill(0, o, o + BLOCK_N * 4);
      }
    }
  }
}

/**
 * Еда по видам: цвет — вид растения участка (как в легенде и на графиках),
 * плотность — сколько единиц на участке (от 0 до cap). Еда оператора на
 * участке без растения — своим цветом. Вид без цвета (null) не рисуется.
 */
export function colourFood(units: Uint8Array, species: Uint8Array, colours: ReadonlyArray<RGB | null>, operator: RGB | null, cap: number, out: Uint8Array): void {
  const c = Math.max(1, cap);
  for (let i = 0; i < units.length; i++) {
    const u = units[i] ?? 0;
    const o = i * 4;
    if (u === 0) {
      out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
      continue;
    }
    const s = species[i] ?? 255;
    const col = s === 255 ? operator : (colours[s] ?? null);
    if (!col) {
      out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
      continue;
    }
    const k = Math.min(1, u / c);
    putPremul(out, o, col[0], col[1], col[2], 0.3 + 0.62 * Math.sqrt(k));
  }
}

/** Растения: цвет вида, плотность — богатство участка. */
export function colourPlants(species: Uint8Array, richness: Uint8Array, colours: ReadonlyArray<RGB | null>, out: Uint8Array): void {
  for (let i = 0; i < species.length; i++) {
    const s = species[i] ?? 255;
    const o = i * 4;
    const col = s === 255 ? null : colours[s];
    if (!col) {
      out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
      continue;
    }
    putPremul(out, o, col[0], col[1], col[2], 0.5 + 0.4 * ((richness[i] ?? 0) / 255));
  }
}

const TEMP_COLD: RGB = [57, 135, 229];
const TEMP_HOT: RGB = [230, 103, 103];
const TEMP_MID: RGB = [120, 124, 120];

export interface TempRules {
  /** Воздух на высоте 0, десятые °C. */
  air: number;
  light: number;
  lapsePerKm: number;
  comfortLow: number;
  comfortHigh: number;
  shadeLight: number;
  shadeAir: number;
}

/**
 * Воздух на участке по правилу из /v1/world: минус высота, в тени растения на
 * ярком солнце прохладнее. Вода — прозрачная (`depth` — вода этого дня; пока
 * её нет, водой считается котловина). Цвет: синее ниже удобной полосы,
 * красное выше, серое — удобно.
 */
export function colourTemp(c: StaticChunk, depth: Uint8Array | null, shadeOf: Int16Array, r: TempRules, out: Uint8Array): void {
  for (let i = 0; i < c.elevation.length; i++) {
    const o = i * 4;
    const wet = depth ? (depth[i] ?? 0) > 0 : (c.basin[i] ?? 0) > 0;
    if (wet) {
      out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
      continue;
    }
    const temp = cellAir(c.elevation[i] ?? 0, c.species[i] ?? 255, shadeOf, r);
    if (temp < r.comfortLow) {
      const k = Math.min(1, (r.comfortLow - temp) / 200);
      putPremul(out, o, TEMP_COLD[0], TEMP_COLD[1], TEMP_COLD[2], 0.42 + 0.43 * k);
    } else if (temp > r.comfortHigh) {
      const k = Math.min(1, (temp - r.comfortHigh) / 120);
      putPremul(out, o, TEMP_HOT[0], TEMP_HOT[1], TEMP_HOT[2], 0.42 + 0.43 * k);
    } else {
      // Внутри удобного диапазона — лёгкий оттенок к холоду или жаре: склоны и тень всё равно видны.
      const p = (temp - r.comfortLow) / Math.max(1, r.comfortHigh - r.comfortLow) - 0.5;
      const col = p < 0 ? TEMP_COLD : TEMP_HOT;
      const m = Math.min(1, Math.abs(p) * 2);
      putPremul(out, o, TEMP_MID[0] + (col[0] - TEMP_MID[0]) * m, TEMP_MID[1] + (col[1] - TEMP_MID[1]) * m, TEMP_MID[2] + (col[2] - TEMP_MID[2]) * m, 0.14 + 0.18 * m);
    }
  }
}

/** Воздух на участке, десятые °C (правило temperature из /v1/world). */
export function cellAir(elevation: number, species: number, shadeOf: Int16Array, r: TempRules): number {
  let air = r.air - Math.floor((Math.max(0, elevation) * r.lapsePerKm) / 10000);
  const shade = species === 255 ? 0 : (shadeOf[species] ?? 0);
  if (shade > 0 && r.light >= r.shadeLight && air >= r.shadeAir) air -= shade;
  return air;
}

export const TEMP_LEGEND_CSS = `linear-gradient(90deg, rgba(${TEMP_COLD.join(',')},0.9), rgba(${TEMP_COLD.join(',')},0.5) 30%, rgba(${TEMP_COLD.join(',')},0.3) 31%, rgba(${TEMP_MID.join(',')},0.3) 50%, rgba(${TEMP_HOT.join(',')},0.3) 69%, rgba(${TEMP_HOT.join(',')},0.5) 70%, rgba(${TEMP_HOT.join(',')},0.9))`;

/** Где ходили: от жёлтого к красному, прозрачность по значению. */
export function colourTrail(values: Uint8Array, out: Uint8Array): void {
  for (let i = 0; i < values.length; i++) {
    const v = values[i] ?? 0;
    const o = i * 4;
    if (v === 0) {
      out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
      continue;
    }
    // Корень: редкие посещения тоже заметны, частые — красные.
    const k = Math.sqrt(v / 255);
    putPremul(out, o, 255 - 35 * k, 230 - 200 * k, 60 - 40 * k, 0.45 + 0.5 * k);
  }
}

export const TRAIL_LEGEND_CSS = 'linear-gradient(90deg, rgba(255,230,60,0.5), rgba(220,30,20,0.95))';
