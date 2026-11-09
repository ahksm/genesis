// Разбор двоичного рельефа (/v1/terrain) и раскраска слоёв поверх карты.

import type { RGB } from './palette';

export interface Terrain {
  width: number;
  height: number;
  /** Высота клетки, дециметры. */
  elevation: Int16Array;
  /** Котловина: 1 — под водой в самый влажный день, 0 — всегда суша. */
  water: Uint8Array;
  /** Отмывка рельефа 0..255. */
  hillshade: Uint8Array;
  /** Сколько еды держит растение клетки в разгар своего сезона в обычный год. */
  foodCap: Uint8Array;
}

export class TerrainError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'TerrainError';
  }
}

const HEADER = 10;

/** Разбирает ответ строго по таблице договора: GNTR, версия 1, little-endian. */
export function parseTerrain(buf: ArrayBuffer): Terrain {
  if (buf.byteLength < HEADER) {
    throw new TerrainError(`ответ слишком короткий (${buf.byteLength} байт)`);
  }
  const dv = new DataView(buf);
  const magic = String.fromCharCode(dv.getUint8(0), dv.getUint8(1), dv.getUint8(2), dv.getUint8(3));
  if (magic !== 'GNTR') throw new TerrainError('нет метки GNTR в начале');
  const version = dv.getUint16(4, true);
  if (version !== 1) throw new TerrainError(`неизвестная версия ${version}, ожидалась 1`);
  const width = dv.getUint16(6, true);
  const height = dv.getUint16(8, true);
  const cells = width * height;
  if (cells === 0) throw new TerrainError('пустая карта (ширина или высота 0)');
  const expected = HEADER + 5 * cells;
  if (buf.byteLength !== expected) {
    throw new TerrainError(`размер ${buf.byteLength} байт, а для ${width}×${height} нужно ${expected}`);
  }
  const elevation = new Int16Array(cells);
  for (let i = 0; i < cells; i++) elevation[i] = dv.getInt16(HEADER + 2 * i, true);
  const water = new Uint8Array(buf.slice(HEADER + 2 * cells, HEADER + 3 * cells));
  const hillshade = new Uint8Array(buf.slice(HEADER + 3 * cells, HEADER + 4 * cells));
  const foodCap = new Uint8Array(buf.slice(HEADER + 4 * cells, HEADER + 5 * cells));
  return { width, height, elevation, water, hillshade, foodCap };
}

function clamp255(v: number): number {
  return v < 0 ? 0 : v > 255 ? 255 : Math.round(v);
}

// ---- слои (RGBA с уже умноженной альфой) ----

function putPremul(out: Uint8Array, o: number, r: number, g: number, b: number, a: number): void {
  out[o] = clamp255(r * a);
  out[o + 1] = clamp255(g * a);
  out[o + 2] = clamp255(b * a);
  out[o + 3] = clamp255(255 * a);
}

/**
 * Еда по видам: цвет — вид растения клетки (как в легенде и на графиках),
 * прозрачность — сколько единиц на клетке (от 0 до cap). Еда оператора на
 * клетке без растения — своим цветом.
 */
/** Еда: цвет вида (или оператора), плотность — сколько единиц. Вид без цвета (null) не рисуется. */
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

/** Растения: цвет вида, плотность — богатство клетки. */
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
 * Воздух в клетке по правилу из /v1/world: минус высота, в тени растения на
 * ярком солнце прохладнее. Вода — прозрачная. Цвет: синее ниже удобной полосы,
 * красное выше, серое — удобно.
 */
export function colourTemp(t: Terrain, water: Uint8Array | null, species: Uint8Array | null, shadeOf: Int16Array, r: TempRules, out: Uint8Array): void {
  for (let i = 0; i < t.elevation.length; i++) {
    const o = i * 4;
    const wet = water ? (water[i] ?? 0) > 0 : t.water[i] === 1;
    if (wet) {
      out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
      continue;
    }
    const temp = cellAir(t.elevation[i] ?? 0, species ? (species[i] ?? 255) : 255, shadeOf, r);
    if (temp < r.comfortLow) {
      const k = Math.min(1, (r.comfortLow - temp) / 200);
      putPremul(out, o, TEMP_COLD[0], TEMP_COLD[1], TEMP_COLD[2], 0.42 + 0.43 * k);
    } else if (temp > r.comfortHigh) {
      const k = Math.min(1, (temp - r.comfortHigh) / 120);
      putPremul(out, o, TEMP_HOT[0], TEMP_HOT[1], TEMP_HOT[2], 0.42 + 0.43 * k);
    } else {
      // Внутри удобного диапазона — лёгкий оттенок к холоду или жаре: склоны и тень всё равно видны.
      const p = (temp - r.comfortLow) / Math.max(1, r.comfortHigh - r.comfortLow) - 0.5;
      const c = p < 0 ? TEMP_COLD : TEMP_HOT;
      const m = Math.min(1, Math.abs(p) * 2);
      putPremul(out, o, TEMP_MID[0] + (c[0] - TEMP_MID[0]) * m, TEMP_MID[1] + (c[1] - TEMP_MID[1]) * m, TEMP_MID[2] + (c[2] - TEMP_MID[2]) * m, 0.14 + 0.18 * m);
    }
  }
}

/** Воздух в клетке, десятые °C (правило temperature из /v1/world). */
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
