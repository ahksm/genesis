// Земля карты: цвет растительности по времени года, вода этого дня, лёд, снег,
// пересохшие пруды. Результат — непрозрачная RGBA W×H для одной текстуры.

import { NO_PLANT, WATER_FROZEN, WATER_SNOW, WATER_STAGNANT, type Plant } from './api';
import type { RGB } from './palette';
import type { Terrain } from './terrain';

/** Классы растительности: у каждого свой цвет в каждое время года. */
const Veg = { Meadow: 0, Greens: 1, Roots: 2, Bush: 3, Forest: 4, Fruit: 5, Nut: 6, Bare: 7 } as const;
type Veg = (typeof Veg)[keyof typeof Veg];
const VEG_COUNT = 8;

const CLASS_OF: Record<string, Veg> = {
  grass: Veg.Meadow,
  greens: Veg.Greens,
  roots: Veg.Roots,
  berry_bush: Veg.Bush,
  tree: Veg.Forest,
  fruit_tree: Veg.Fruit,
  nut_tree: Veg.Nut,
  toxic_berries: Veg.Bush,
  mushroom: Veg.Greens,
  toadstool: Veg.Greens,
};

/** Цвета классов: середина зимы, весны, лета, осени. */
const SEASON_COLOURS: Record<Veg, readonly [RGB, RGB, RGB, RGB]> = {
  [Veg.Meadow]: [
    [138, 128, 106],
    [108, 170, 74],
    [170, 166, 86],
    [178, 142, 76],
  ],
  [Veg.Greens]: [
    [132, 124, 104],
    [92, 178, 86],
    [160, 162, 82],
    [170, 138, 76],
  ],
  [Veg.Roots]: [
    [130, 116, 98],
    [112, 158, 74],
    [160, 150, 84],
    [166, 130, 74],
  ],
  [Veg.Bush]: [
    [114, 104, 90],
    [80, 142, 66],
    [114, 132, 64],
    [146, 108, 62],
  ],
  [Veg.Forest]: [
    [94, 88, 80],
    [62, 124, 60],
    [64, 106, 54],
    [142, 98, 54],
  ],
  [Veg.Fruit]: [
    [106, 96, 86],
    [96, 142, 76],
    [90, 118, 58],
    [170, 120, 52],
  ],
  [Veg.Nut]: [
    [112, 100, 86],
    [92, 140, 66],
    [98, 120, 58],
    [168, 132, 58],
  ],
  [Veg.Bare]: [
    [132, 118, 98],
    [138, 122, 96],
    [150, 128, 98],
    [144, 124, 96],
  ],
};

/** Середины времён года (день года от 0): 15 января, 15 апреля, 15 июля, 15 октября. */
const ANCHORS = [14, 104, 195, 287];

const SNOW: RGB = [234, 239, 247];
const ROCK: RGB = [150, 146, 140];
const DRY_BED: RGB = [166, 154, 126];
const ICE: RGB = [200, 224, 238];
export const WATER_SHALLOW: RGB = [92, 160, 208];
export const WATER_DEEP: RGB = [22, 58, 114];
const MURKY: RGB = [96, 132, 104];
/** Глубина, с которой вода уже «глубокая» по цвету, дм. */
const DEEP_DM = 40;

function mix(a: RGB, b: RGB, k: number): RGB {
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}

/** Цвет класса в день года doy (плавно между серединами времён года). */
function seasonal(veg: Veg, doy: number, daysPerYear: number): RGB {
  const c = SEASON_COLOURS[veg];
  const d = ((doy % daysPerYear) + daysPerYear) % daysPerYear;
  const [a0, a1, a2, a3] = ANCHORS as [number, number, number, number];
  if (d >= a0 && d < a1) return mix(c[0], c[1], (d - a0) / (a1 - a0));
  if (d >= a1 && d < a2) return mix(c[1], c[2], (d - a1) / (a2 - a1));
  if (d >= a2 && d < a3) return mix(c[2], c[3], (d - a2) / (a3 - a2));
  // Осень → зима, через Новый год.
  const span = a0 + daysPerYear - a3;
  const into = d >= a3 ? d - a3 : d + daysPerYear - a3;
  return mix(c[3], c[0], into / span);
}

/** Вода этого дня: глубина (дм) и отметки, как в /v1/layers/water. */
export interface WaterDay {
  depth: Uint8Array;
  flags: Uint8Array;
}

/** Растения: номер вида и богатство, как в /v1/layers/plants. */
export interface PlantsMap {
  species: Uint8Array;
  richness: Uint8Array;
}

export interface GroundInput {
  doy: number;
  water: WaterDay | null;
}

export class Ground {
  readonly width: number;
  readonly height: number;
  readonly rgba: Uint8Array;
  private readonly terrain: Terrain;
  private readonly daysPerYear: number;
  private readonly veg: Uint8Array;
  private readonly richK: Float32Array;
  private readonly shade: Float32Array;
  private readonly lift: Float32Array;
  private readonly rock: Float32Array;
  /** Вода на клетке в самый влажный день, если слоя воды ещё нет: глубина от уровня моря. */
  private readonly fallbackDepth: Uint8Array;

  constructor(terrain: Terrain, seaLevel: number, maxElevation: number, daysPerYear: number) {
    this.terrain = terrain;
    this.width = terrain.width;
    this.height = terrain.height;
    this.daysPerYear = daysPerYear;
    const n = this.width * this.height;
    this.rgba = new Uint8Array(n * 4);
    this.veg = new Uint8Array(n);
    this.richK = new Float32Array(n).fill(1);
    this.shade = new Float32Array(n);
    this.lift = new Float32Array(n);
    this.rock = new Float32Array(n);
    this.fallbackDepth = new Uint8Array(n);
    let landMax = seaLevel + 1;
    for (let i = 0; i < n; i++) {
      const e = terrain.elevation[i] ?? 0;
      if (!terrain.water[i] && e > landMax) landMax = e;
    }
    const top = Math.max(maxElevation * 0.6, landMax);
    const span = Math.max(1, top - seaLevel);
    for (let i = 0; i < n; i++) {
      const e = terrain.elevation[i] ?? 0;
      const h = Math.min(1, Math.max(0, (e - seaLevel) / span));
      // Отмывка 0..255: ровная поверхность при солнце на 45° даёт ≈180, это ≈ 1.0.
      this.shade[i] = 0.46 + 0.7 * ((terrain.hillshade[i] ?? 180) / 255);
      this.lift[i] = (h - 0.4) * 22;
      this.rock[i] = h > 0.72 ? Math.min(0.75, (h - 0.72) * 2.6) : 0;
      this.fallbackDepth[i] = terrain.water[i] ? Math.max(1, Math.min(255, seaLevel - e)) : 0;
    }
  }

  /** Виды растений по клеткам: какой цвет у какой клетки. */
  setPlants(plants: PlantsMap, catalog: Plant[]): void {
    const classOf = new Uint8Array(256).fill(Veg.Bare);
    for (const p of catalog) {
      if (p.index >= 0 && p.index < 255) classOf[p.index] = CLASS_OF[p.id] ?? Veg.Meadow;
    }
    const n = this.width * this.height;
    for (let i = 0; i < n; i++) {
      const s = plants.species[i] ?? NO_PLANT;
      this.veg[i] = s === NO_PLANT ? Veg.Bare : (classOf[s] ?? Veg.Meadow);
      // Богатые клетки чуть темнее и гуще.
      this.richK[i] = 1.04 - 0.12 * ((plants.richness[i] ?? 0) / 255);
    }
  }

  /** Пересчитывает цвета: время года, вода этого дня, лёд, снег. */
  paint(input: GroundInput): void {
    const { doy, water } = input;
    const palette: RGB[] = [];
    for (let v = 0; v < VEG_COUNT; v++) palette.push(seasonal(v as Veg, doy, this.daysPerYear));
    const n = this.width * this.height;
    const out = this.rgba;
    const basin = this.terrain.water;
    for (let i = 0; i < n; i++) {
      const depth = water ? (water.depth[i] ?? 0) : (this.fallbackDepth[i] ?? 0);
      const flags = water ? (water.flags[i] ?? 0) : 0;
      let r: number;
      let g: number;
      let b: number;
      if (depth > 0) {
        if (flags & WATER_FROZEN) {
          const k = Math.min(1, depth / DEEP_DM) * 0.25;
          r = ICE[0] - 40 * k;
          g = ICE[1] - 30 * k;
          b = ICE[2] - 10 * k;
        } else {
          const k = Math.sqrt(Math.min(1, depth / DEEP_DM));
          let c = mix(WATER_SHALLOW, WATER_DEEP, k);
          if (flags & WATER_STAGNANT) c = mix(c, MURKY, 0.35 * (1 - k));
          r = c[0];
          g = c[1];
          b = c[2];
        }
      } else {
        const sh = this.shade[i] ?? 1;
        const lift = this.lift[i] ?? 0;
        let c: RGB;
        if (basin[i]) {
          // Дно пересохшего пруда.
          c = DRY_BED;
        } else {
          const veg = (this.veg[i] ?? Veg.Meadow) as Veg;
          const base = palette[veg] ?? palette[0] ?? DRY_BED;
          const rk = this.richK[i] ?? 1;
          c = [base[0] * rk, base[1] * rk, base[2] * rk];
          const rock = this.rock[i] ?? 0;
          if (rock > 0) c = mix(c, ROCK, rock);
          if (flags & WATER_SNOW) {
            // Под снегом: деревья темнеют сквозь снег, луг белый.
            const through = veg === Veg.Forest || veg === Veg.Fruit || veg === Veg.Nut ? 0.42 : veg === Veg.Bush ? 0.22 : 0.06;
            c = mix(SNOW, c, through);
          }
        }
        r = (c[0] + lift) * sh;
        g = (c[1] + lift) * sh;
        b = (c[2] + lift) * sh;
      }
      const o = i * 4;
      out[o] = r < 0 ? 0 : r > 255 ? 255 : r;
      out[o + 1] = g < 0 ? 0 : g > 255 ? 255 : g;
      out[o + 2] = b < 0 ? 0 : b > 255 ? 255 : b;
      out[o + 3] = 255;
    }
  }

  /** Цвета для легенды в этот день года. */
  swatches(doy: number): { meadow: RGB; forest: RGB; bare: RGB; snow: RGB; ice: RGB; dry: RGB } {
    return {
      meadow: seasonal(Veg.Meadow, doy, this.daysPerYear),
      forest: seasonal(Veg.Forest, doy, this.daysPerYear),
      bare: seasonal(Veg.Bare, doy, this.daysPerYear),
      snow: SNOW,
      ice: ICE,
      dry: DRY_BED,
    };
  }
}

/** Цвета легенды без карты (до загрузки рельефа). */
export function seasonSwatch(id: 'meadow' | 'forest', doy: number, daysPerYear: number): RGB {
  return seasonal(id === 'meadow' ? Veg.Meadow : Veg.Forest, doy, daysPerYear);
}

export const LEGEND_COLOURS = { snow: SNOW, ice: ICE, dry: DRY_BED };
