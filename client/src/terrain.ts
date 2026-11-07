// Разбор двоичного рельефа (/v1/terrain) и раскраска карты и слоёв.

export interface Terrain {
  width: number;
  height: number;
  /** Высота клетки, дециметры. */
  elevation: Int16Array;
  /** 1 — вода, 0 — суша. */
  water: Uint8Array;
  /** Отмывка рельефа 0..255. */
  hillshade: Uint8Array;
  /** Сколько еды клетка держит, когда полностью отросла. */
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

// ---- цвета ----

type RGB = readonly [number, number, number];

/** Гипсометрическая шкала суши: низко — зелень, середина — олива и охра, высоко — бурый и серый. */
export const LAND_STOPS: ReadonlyArray<readonly [number, RGB]> = [
  [0.0, [86, 150, 76]],
  [0.18, [120, 168, 82]],
  [0.38, [166, 172, 96]],
  [0.56, [196, 170, 112]],
  [0.74, [160, 120, 84]],
  [0.9, [134, 118, 108]],
  [1.0, [176, 172, 168]],
];

const WATER_SHALLOW: RGB = [84, 148, 204];
const WATER_DEEP: RGB = [22, 56, 112];

function ramp(stops: ReadonlyArray<readonly [number, RGB]>, t: number): RGB {
  const first = stops[0];
  if (!first) return [0, 0, 0];
  if (t <= first[0]) return first[1];
  for (let i = 1; i < stops.length; i++) {
    const b = stops[i];
    const a = stops[i - 1];
    if (!a || !b) break;
    if (t <= b[0]) {
      const k = (t - a[0]) / (b[0] - a[0] || 1);
      return [a[1][0] + (b[1][0] - a[1][0]) * k, a[1][1] + (b[1][1] - a[1][1]) * k, a[1][2] + (b[1][2] - a[1][2]) * k];
    }
  }
  const last = stops[stops.length - 1];
  return last ? last[1] : first[1];
}

function clamp255(v: number): number {
  return v < 0 ? 0 : v > 255 ? 255 : Math.round(v);
}

export interface TerrainColouring {
  rgba: Uint8Array;
  /** Высоты суши (м) для подписи легенды. */
  landMin: number;
  landMax: number;
  maxDepth: number;
}

/**
 * Суша: цвет по высоте, умноженный на отмывку; вода: синяя, темнее там, где глубже
 * (sea_level − elevation). Результат — RGBA, непрозрачный.
 */
export function colourTerrain(t: Terrain, seaLevel: number, maxElevation: number): TerrainColouring {
  const n = t.width * t.height;
  const rgba = new Uint8Array(n * 4);
  let maxDepth = 1;
  let landMinDm = Infinity;
  let landMaxDm = -Infinity;
  for (let i = 0; i < n; i++) {
    const e = t.elevation[i] ?? 0;
    if (t.water[i]) {
      maxDepth = Math.max(maxDepth, seaLevel - e);
    } else {
      if (e < landMinDm) landMinDm = e;
      if (e > landMaxDm) landMaxDm = e;
    }
  }
  const top = Math.max(maxElevation, landMaxDm === -Infinity ? seaLevel + 1 : landMaxDm);
  const span = Math.max(1, top - seaLevel);
  for (let i = 0; i < n; i++) {
    const e = t.elevation[i] ?? 0;
    const o = i * 4;
    let c: RGB;
    let shade: number;
    if (t.water[i]) {
      const depth = Math.max(0, seaLevel - e) / maxDepth;
      const k = Math.sqrt(Math.min(1, depth));
      c = [
        WATER_SHALLOW[0] + (WATER_DEEP[0] - WATER_SHALLOW[0]) * k,
        WATER_SHALLOW[1] + (WATER_DEEP[1] - WATER_SHALLOW[1]) * k,
        WATER_SHALLOW[2] + (WATER_DEEP[2] - WATER_SHALLOW[2]) * k,
      ];
      shade = 1;
    } else {
      const h = (e - seaLevel) / span;
      c = ramp(LAND_STOPS, h < 0 ? 0 : h > 1 ? 1 : h);
      // Отмывка 0..255: ровная поверхность при солнце на 45° даёт ≈180, это ≈ 1.0.
      shade = 0.38 + 0.78 * ((t.hillshade[i] ?? 180) / 255);
    }
    rgba[o] = clamp255(c[0] * shade);
    rgba[o + 1] = clamp255(c[1] * shade);
    rgba[o + 2] = clamp255(c[2] * shade);
    rgba[o + 3] = 255;
  }
  return {
    rgba,
    landMin: landMinDm === Infinity ? seaLevel / 10 : landMinDm / 10,
    landMax: landMaxDm === -Infinity ? seaLevel / 10 : landMaxDm / 10,
    maxDepth: maxDepth / 10,
  };
}

/** CSS-градиент той же шкалы для легенды. */
export function landGradientCss(): string {
  const parts = LAND_STOPS.map(([p, c]) => `rgb(${c[0]},${c[1]},${c[2]}) ${Math.round(p * 100)}%`);
  return `linear-gradient(90deg, ${parts.join(', ')})`;
}

export function waterGradientCss(): string {
  return `linear-gradient(90deg, rgb(${WATER_SHALLOW.join(',')}), rgb(${WATER_DEEP.join(',')}))`;
}

// ---- слои (RGBA с уже умноженной альфой) ----

function putPremul(out: Uint8Array, o: number, r: number, g: number, b: number, a: number): void {
  out[o] = clamp255(r * a);
  out[o + 1] = clamp255(g * a);
  out[o + 2] = clamp255(b * a);
  out[o + 3] = clamp255(255 * a);
}

/** Еда: зелёный, прозрачность по units / max_food_cap; выше предела — ярче. */
export function colourFood(units: Uint8Array, cap: number, out: Uint8Array): void {
  const c = Math.max(1, cap);
  for (let i = 0; i < units.length; i++) {
    const u = units[i] ?? 0;
    const o = i * 4;
    if (u === 0) {
      out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
    } else if (u <= c) {
      putPremul(out, o, 30, 255, 110, 0.12 + 0.5 * (u / c));
    } else {
      const extra = Math.min(1, (u - c) / Math.max(1, 250 - c));
      putPremul(out, o, 170 + 70 * extra, 255, 170 + 70 * extra, 0.7 + 0.2 * extra);
    }
  }
}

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

export const FOOD_LEGEND_CSS = 'linear-gradient(90deg, rgba(30,255,110,0.15), rgba(30,255,110,0.62) 75%, rgb(220,255,220))';
export const TRAIL_LEGEND_CSS = 'linear-gradient(90deg, rgba(255,230,60,0.5), rgba(220,30,20,0.95))';
