// Что в каждой клетке: какая земля, насколько она освещена, где обрыв и
// ступень склона, что на ней растёт. Отсюда берут данные и выпечка кусков
// земли, и высокие рисунки, и обзорная картинка.

import { NO_PLANT, WATER_FROZEN, WATER_SNOW, WATER_STAGNANT, type Plant } from '../api';
import type { PlantsMap, WaterDay } from '../worlddata';
import type { Terrain } from '../terrain';
import type { Skin } from './palette';
import { hash2 } from './pixels';

/** Пикселей рисунка на клетку. */
export const CELL = 16;
/**
 * С какого перепада высот шаг вниз ранит агента (physiology.fall_drop ядра,
 * дециметры). Такие места сцена показывает обрывом: именно там агенты падают.
 */
export const FALL_DROP_DM = 30;
/** Сколько крутых клеток подряд уже считаются каменистым склоном. */
const SLOPE_MIN = 4;
/**
 * Склон шириной (поперёк спуска) в среднем не больше стольких клеток — узкий
 * уступ: земля на нём остаётся своей (трава, лесная подстилка), видны только
 * каменные кромки уступов, камни и тень у подножия. Залитая осыпью узкая
 * полоса читается дорогой или сухим руслом.
 */
const NARROW_MAX = 3.2;
/** Значение в `slope` для клетки узкого уступа (земля своя, см. `kindAt`). */
const NARROW = 255;
/**
 * Высота одной ступени склона, дм. Ступени должны быть редкими: иначе поле
 * расчерчено линиями, а не похоже на склон. Ступени рисуются по сглаженной
 * высоте (см. `chunks.ts`), поэтому идут плавными дугами, а не по краям клеток.
 */
export const LEVEL_DM = 70;

/**
 * Виды земли. Scree — осыпь каменистого склона на свету (к западу и северу);
 * ScreeDark — она же в тени (склон к востоку).
 */
export const Kind = { Meadow: 0, Forest: 1, Soil: 2, Sand: 3, Rock: 4, Snow: 5, Mud: 6, Scree: 7, ScreeDark: 8 } as const;
export type KindId = (typeof Kind)[keyof typeof Kind];
export const KIND_COUNT = 9;

/**
 * Крутизна клетки: 0 — нет; иначе клетка лежит посреди спуска и целиком
 * каменная. FACE — отвесная стена к югу, E и W — бок склона к востоку и к
 * западу, N — склон к северу.
 */
export const STEEP_FACE = 1;
export const STEEP_E = 2;
export const STEEP_W = 3;
export const STEEP_N = 4;

/** Биты обрывов вокруг клетки: с какой стороны сосед ниже на высоту падения. */
export const DROP_S = 1;
export const DROP_E = 2;
export const DROP_W = 4;
export const DROP_N = 8;

/** Классы растений по их id в каталоге. */
type PlantClass = 'tree' | 'fruit' | 'nut' | 'bush' | 'toxic' | 'roots' | 'greens' | 'grass' | 'mushroom' | 'toadstool' | 'none';

const CLASS_OF: Record<string, PlantClass> = {
  tree: 'tree',
  fruit_tree: 'fruit',
  nut_tree: 'nut',
  berry_bush: 'bush',
  toxic_berries: 'toxic',
  roots: 'roots',
  greens: 'greens',
  grass: 'grass',
  mushroom: 'mushroom',
  toadstool: 'toadstool',
};

/** Незнакомый вид из будущего набора данных: рисуем по его роду. */
function fallbackClass(p: Plant): PlantClass {
  if (p.kind === 'none') return 'tree';
  if (p.kind === 'fruiting') return 'bush';
  return 'greens';
}

/** Имена рисунков высоких вещей; 0 в tall означает «пусто». */
export interface TallKind {
  /** Имя кадра атласа без снега и со снегом. */
  frame: string;
  snowFrame: string;
  /** Ширина тени под вещью, пикселей (0 — тени нет). */
  shadow: number;
  /** Высокая: за ней прячется агент (дерево). */
  tall: boolean;
  /** Можно отражать по горизонтали. */
  mirror: boolean;
  /** Мелочь (зелень, корни, грибы): рядом с главным рисунком — ещё один-два маленьких. */
  extra?: string;
}

/** Где на клетке стоит вещь: сдвиг от середины клетки, пикселей рисунка. */
export interface Spot {
  dx: number;
  dy: number;
  mirror: boolean;
}

/**
 * Сдвиг вещи на клетке. Один и тот же для рисунка и для его тени на земле,
 * поэтому считается в одном месте. n — номер вещи на клетке (0 — главная).
 */
export function spotOf(x: number, y: number, kind: TallKind, n = 0): Spot {
  const h = hash2(x, y, 13 + n * 7);
  if (kind.tall) {
    return { dx: (h % 11) - 5, dy: ((h >>> 4) % 7) - 3, mirror: kind.mirror && ((h >>> 8) & 1) === 1 };
  }
  // Мелкое гуляет по всей клетке: иначе кусты и грибы стоят рядами, как на грядке.
  return { dx: (h % 13) - 6, dy: ((h >>> 4) % 11) - 5, mirror: kind.mirror && ((h >>> 8) & 1) === 1 };
}

/** Сколько маленьких спутников у вещи на этой клетке (0–2). */
export function extrasOf(x: number, y: number, kind: TallKind): number {
  if (!kind.extra) return 0;
  return hash2(x, y, 29) % 3;
}

/**
 * Плавный шум 0…1 с пятнами в несколько клеток: по нему растения собираются в
 * куртины, а не стоят через одну.
 */
export function clump(x: number, y: number, salt: number, period = 4): number {
  const fx = x / period;
  const fy = y / period;
  const ix = Math.floor(fx);
  const iy = Math.floor(fy);
  const tx = fx - ix;
  const ty = fy - iy;
  const sx = tx * tx * (3 - 2 * tx);
  const sy = ty * ty * (3 - 2 * ty);
  const g = (i: number, j: number): number => (hash2(i, j, salt) % 1024) / 1023;
  const a = g(ix, iy) + (g(ix + 1, iy) - g(ix, iy)) * sx;
  const b = g(ix, iy + 1) + (g(ix + 1, iy + 1) - g(ix, iy + 1)) * sx;
  return a + (b - a) * sy;
}

export class Cells {
  width: number;
  height: number;
  terrain: Terrain | null = null;
  plants: PlantsMap | null = null;
  water: WaterDay | null = null;
  food: Uint8Array | null = null;
  catalog: Plant[] = [];
  skin: Skin | null = null;
  seaLevel = 0;
  maxElevation = 1000;
  wadeDepth = 3;

  /** Вид земли без воды и снега. */
  private base = new Uint8Array(0);
  /** Сдвиг освещённости −2…+1. */
  private shadeShift = new Int8Array(0);
  /** Та же отмывка, но без ступеней: по ней земля затеняется плавно. */
  private shadeSoft = new Float32Array(0);
  /** Биты обрывов (DROP) вокруг клетки. */
  private edges = new Uint8Array(0);
  private dropS = new Uint8Array(0);
  /** Крутизна клетки (STEEP_*). */
  private steep = new Uint8Array(0);
  /** Каменистый склон: вид земли (осыпь светлая или тёмная) или 0. */
  private slope = new Uint8Array(0);
  /** Насколько высоко лежит камень: 0–3, чем выше, тем светлее. */
  private lift = new Uint8Array(0);
  /** Котловина или вода: 1. По этому полю рисуется берег. */
  basin = new Uint8Array(0);
  /** Номер высокого рисунка + 1 (0 — ничего). */
  tall = new Uint16Array(0);
  /** Справочник высоких рисунков (индекс = tall − 1). */
  readonly tallKinds: TallKind[] = [];
  private tallIndex = new Map<string, number>();
  private classOf = new Uint8Array(256);

  constructor(width: number, height: number) {
    this.width = width;
    this.height = height;
  }

  get cells(): number {
    return this.width * this.height;
  }

  /** Мир другого размера: всё придётся считать заново. */
  resize(width: number, height: number): void {
    if (width === this.width && height === this.height) return;
    this.width = width;
    this.height = height;
    this.tall = new Uint16Array(width * height);
  }

  setTerrain(t: Terrain): void {
    this.terrain = t;
    const n = this.cells;
    this.base = new Uint8Array(n);
    this.shadeShift = new Int8Array(n);
    this.shadeSoft = new Float32Array(n);
    this.edges = new Uint8Array(n);
    this.dropS = new Uint8Array(n);
    this.tall = new Uint16Array(n);
    const span = Math.max(1, this.maxElevation * 0.75 - this.seaLevel);
    for (let i = 0; i < n; i++) {
      const hs = t.hillshade[i] ?? 180;
      this.shadeShift[i] = hs >= 214 ? 1 : hs >= 162 ? 0 : hs >= 108 ? -1 : -2;
      const h = ((t.elevation[i] ?? 0) - this.seaLevel) / span;
      this.base[i] = h > 0.74 ? Kind.Rock : Kind.Meadow;
    }
    // Плавный свет берём по сглаженной отмывке: от клетки к клетке она скачет,
    // и без сглаживания граница ступеней рассыпается рябью по всему полю.
    const hsAt = (x: number, y: number): number =>
      t.hillshade[Math.min(this.height - 1, Math.max(0, y)) * this.width + Math.min(this.width - 1, Math.max(0, x))] ?? 180;
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        let sum = 0;
        for (let dy = -1; dy <= 1; dy++) {
          for (let dx = -1; dx <= 1; dx++) {
            sum += hsAt(x + dx, y + dy) * (2 - Math.abs(dx)) * (2 - Math.abs(dy));
          }
        }
        this.shadeSoft[y * this.width + x] = softShade(sum / 16);
      }
    }
    // Обрывы и ступени: перепад с соседом.
    this.steep = new Uint8Array(n);
    this.lift = new Uint8Array(n);
    this.basin = new Uint8Array(n);
    const W = this.width;
    const H = this.height;
    const at = (x: number, y: number): number => (t.elevation[Math.min(H - 1, Math.max(0, y)) * W + Math.min(W - 1, Math.max(0, x))] ?? 0);
    const rockLine = this.seaLevel + span * 0.74;
    const rockSpan = Math.max(1, this.maxElevation - rockLine);
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const i = y * W + x;
        const e = at(x, y);
        let bits = 0;
        const south = e - at(x, y + 1);
        const east = e - at(x + 1, y);
        const west = e - at(x - 1, y);
        const north = e - at(x, y - 1);
        if (south >= FALL_DROP_DM && y + 1 < H) {
          bits |= DROP_S;
          this.dropS[i] = Math.min(255, south);
        }
        if (east >= FALL_DROP_DM && x + 1 < W) bits |= DROP_E;
        if (west >= FALL_DROP_DM && x > 0) bits |= DROP_W;
        if (north >= FALL_DROP_DM && y > 0) bits |= DROP_N;
        this.edges[i] = bits;
        // Крутизна — клетка посреди спуска: сосед с одной стороны выше на
        // обрыв, а с другой — ниже на обрыв. К югу такая клетка целиком
        // скала — отвесная стена; вбок и к северу — каменистый склон (осыпь
        // с уступами). Одиночный обрыв клетку не занимает: он рисуется
        // стеной или гранью на её краю.
        let steep = 0;
        if ((bits & DROP_S) !== 0 && y > 0 && -north >= FALL_DROP_DM) steep = STEEP_FACE;
        else if ((bits & DROP_E) !== 0 && x > 0 && -west >= FALL_DROP_DM) steep = STEEP_E;
        else if ((bits & DROP_W) !== 0 && x + 1 < W && -east >= FALL_DROP_DM) steep = STEEP_W;
        else if ((bits & DROP_N) !== 0 && y + 1 < H && -south >= FALL_DROP_DM) steep = STEEP_N;
        this.steep[i] = steep;
        this.lift[i] = e <= rockLine ? 0 : Math.min(3, 1 + Math.floor(((e - rockLine) / rockSpan) * 3));
        this.basin[i] = t.water[i] ? 1 : 0;
      }
    }
    this.markSlopes();
    this.applyPlantsToBase();
  }

  /**
   * Каменистые склоны: крутые клетки вбок и к северу, если их набирается
   * хотя бы SLOPE_MIN подряд (считая и стены рядом). Пятно в две-три клетки
   * посреди луга склоном не выглядит — там остаётся обычная земля.
   */
  private markSlopes(): void {
    const W = this.width;
    const H = this.height;
    const n = this.cells;
    this.slope = new Uint8Array(n);
    const seen = new Uint8Array(n);
    const stack: number[] = [];
    const group: number[] = [];
    for (let start = 0; start < n; start++) {
      if (seen[start] || !this.steep[start]) continue;
      group.length = 0;
      stack.push(start);
      seen[start] = 1;
      while (stack.length > 0) {
        const i = stack.pop() as number;
        group.push(i);
        const x = i % W;
        const y = (i - x) / W;
        for (let dy = -1; dy <= 1; dy++) {
          for (let dx = -1; dx <= 1; dx++) {
            const nx = x + dx;
            const ny = y + dy;
            if (nx < 0 || ny < 0 || nx >= W || ny >= H) continue;
            const j = ny * W + nx;
            if (seen[j] || !this.steep[j]) continue;
            seen[j] = 1;
            stack.push(j);
          }
        }
      }
      if (group.length < SLOPE_MIN) continue;
      const narrow = this.groupWidth(group) <= NARROW_MAX;
      for (const i of group) {
        const steep = this.steep[i] ?? 0;
        if (steep === STEEP_FACE) continue;
        // Свет с северо-запада: склон к востоку в тени, к западу и северу — на свету.
        if (narrow) this.slope[i] = NARROW;
        else if (steep === STEEP_E) this.slope[i] = Kind.ScreeDark;
        else if (steep === STEEP_W || steep === STEEP_N) this.slope[i] = Kind.Scree;
      }
    }
  }

  /**
   * Средняя ширина склона поперёк спуска, клеток: бок к востоку или западу
   * меряется по строкам, склон к северу — по столбцам; стены не в счёт.
   */
  private groupWidth(group: number[]): number {
    const W = this.width;
    const side = (i: number): boolean => {
      const s = this.steep[i] ?? 0;
      return s === STEEP_E || s === STEEP_W;
    };
    const inGroup = new Set(group);
    let runs = 0;
    let cells = 0;
    for (const i of group) {
      const x = i % W;
      if (side(i)) {
        cells++;
        // Начало ряда — слева нет такой же клетки склона.
        if (!(x > 0 && inGroup.has(i - 1) && side(i - 1))) runs++;
      } else if ((this.steep[i] ?? 0) === STEEP_N) {
        cells++;
        if (!(i >= W && inGroup.has(i - W) && this.steep[i - W] === STEEP_N)) runs++;
      }
    }
    return runs > 0 ? cells / runs : 0;
  }

  setPlants(plants: PlantsMap, catalog: Plant[]): void {
    this.plants = plants;
    this.catalog = catalog;
    this.classOf = new Uint8Array(256).fill(0);
    const order: PlantClass[] = ['none', 'tree', 'fruit', 'nut', 'bush', 'toxic', 'roots', 'greens', 'grass', 'mushroom', 'toadstool'];
    for (const p of catalog) {
      if (p.index < 0 || p.index >= 255) continue;
      const cls = CLASS_OF[p.id] ?? fallbackClass(p);
      this.classOf[p.index] = Math.max(0, order.indexOf(cls));
    }
    this.applyPlantsToBase();
  }

  /** Вид земли под растениями: лес темнее луга, голая клетка — земля. */
  private applyPlantsToBase(): void {
    const t = this.terrain;
    if (!t || this.base.length === 0) return;
    const sp = this.plants?.species ?? null;
    for (let i = 0; i < this.cells; i++) {
      if (this.base[i] === Kind.Rock) continue;
      const s = sp ? (sp[i] ?? NO_PLANT) : NO_PLANT;
      if (s === NO_PLANT) {
        this.base[i] = Kind.Soil;
        continue;
      }
      const cls = this.classOf[s] ?? 0;
      // tree(1), fruit(2), nut(3) — лесная подстилка; остальное — луг.
      this.base[i] = cls >= 1 && cls <= 3 ? Kind.Forest : Kind.Meadow;
    }
    // Виды земли идут от того, что растёт в клетке, а растения меняются от
    // клетки к клетке — получается рябь. Берём преобладающий вид в округе:
    // земля складывается в крупные пятна, как и должна.
    const src = Uint8Array.from(this.base);
    const count = new Uint8Array(7);
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        const i = y * this.width + x;
        if (src[i] === Kind.Rock) continue;
        count.fill(0);
        for (let dy = -1; dy <= 1; dy++) {
          for (let dx = -1; dx <= 1; dx++) {
            const nx = x + dx;
            const ny = y + dy;
            if (nx < 0 || ny < 0 || nx >= this.width || ny >= this.height) continue;
            const k = src[ny * this.width + nx] ?? Kind.Meadow;
            count[k] = (count[k] ?? 0) + (dx === 0 && dy === 0 ? 2 : 1);
          }
        }
        let bestKind = src[i] ?? Kind.Meadow;
        let bestN = count[bestKind] ?? 0;
        for (let k = 0; k < 7; k++) {
          const n = count[k] ?? 0;
          if (n > bestN) {
            bestN = n;
            bestKind = k;
          }
        }
        this.base[i] = bestKind;
      }
    }
    // Песок у воды: клетки рядом с котловиной.
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        const i = y * this.width + x;
        if (t.water[i] || this.base[i] === Kind.Rock || this.base[i] === Kind.Forest) continue;
        let near = false;
        for (let dy = -1; dy <= 1 && !near; dy++) {
          for (let dx = -1; dx <= 1; dx++) {
            const nx = x + dx;
            const ny = y + dy;
            if (nx < 0 || ny < 0 || nx >= this.width || ny >= this.height) continue;
            if (t.water[ny * this.width + nx]) {
              near = true;
              break;
            }
          }
        }
        if (near) this.base[i] = Kind.Sand;
      }
    }
  }

  setWater(w: WaterDay | null): void {
    this.water = w;
  }

  setFood(food: Uint8Array): void {
    this.food = food;
  }

  setSkin(skin: Skin): void {
    this.skin = skin;
  }

  // ---- вопросы о клетке ----

  depthAt(i: number): number {
    if (this.water) return this.water.depth[i] ?? 0;
    const t = this.terrain;
    // Пока слой воды не пришёл: котловина полна.
    return t && t.water[i] ? Math.max(1, this.seaLevel - (t.elevation[i] ?? 0)) : 0;
  }

  flagsAt(i: number): number {
    return this.water ? (this.water.flags[i] ?? 0) : 0;
  }

  /** Вид земли с учётом снега и пересохшей котловины; для воды не вызывается. */
  kindAt(i: number): KindId {
    if ((this.flagsAt(i) & WATER_SNOW) !== 0) return Kind.Snow;
    if (this.terrain?.water[i]) return Kind.Mud;
    // Склон вбок и к северу стены не показывает: там осыпь с уступами (на
    // узком уступе — своя земля). Склон к югу рисуется скалой поверх земли
    // (`chunks.ts`).
    const slope = this.slope[i] ?? 0;
    if (slope !== 0 && slope !== NARROW) return slope as KindId;
    return (this.base[i] ?? Kind.Meadow) as KindId;
  }

  /** Клетка каменистого склона (осыпь с уступами или узкий уступ). */
  slopeAt(i: number): boolean {
    return (this.slope[i] ?? 0) !== 0;
  }

  /** Клетка узкого уступа: земля своя, только кромки уступов и камни. */
  narrowAt(i: number): boolean {
    return this.slope[i] === NARROW;
  }

  steepAt(i: number): number {
    return this.steep[i] ?? 0;
  }

  /** Высота камня ступенями 0–3 (для остальной земли — 0). */
  liftAt(i: number): number {
    return this.lift[i] ?? 0;
  }

  /** Котловина (с водой или сухая) — 1, остальная земля — 0; за краем мира — как на краю. */
  basinAt(x: number, y: number): number {
    const cx = x < 0 ? 0 : x >= this.width ? this.width - 1 : x;
    const cy = y < 0 ? 0 : y >= this.height ? this.height - 1 : y;
    const i = cy * this.width + cx;
    return this.basin[i] || this.depthAt(i) > 0 ? 1 : 0;
  }

  shadeAt(i: number): number {
    return this.shadeShift[i] ?? 0;
  }

  /** Отмывка дробным числом (−2…1): по ней склон затеняется без ступеней. */
  shadeSoftAt(x: number, y: number): number {
    const cx = x < 0 ? 0 : x >= this.width ? this.width - 1 : x;
    const cy = y < 0 ? 0 : y >= this.height ? this.height - 1 : y;
    return this.shadeSoft[cy * this.width + cx] ?? 0;
  }

  edgesAt(i: number): number {
    return this.edges[i] ?? 0;
  }

  /** Высота южного обрыва в дециметрах (0 — обрыва нет). */
  dropAt(i: number): number {
    return this.dropS[i] ?? 0;
  }

  elevationAt(i: number): number {
    return this.terrain?.elevation[i] ?? 0;
  }

  // ---- высокие вещи ----

  private tallId(k: TallKind): number {
    const key = k.frame;
    const had = this.tallIndex.get(key);
    if (had !== undefined) return had;
    this.tallKinds.push(k);
    const id = this.tallKinds.length;
    this.tallIndex.set(key, id);
    return id;
  }

  /**
   * Пересчитывает, что стоит на клетках (время года, урожай, снег). Возвращает
   * клетки, где появилось или пропало то, что отбрасывает тень: их куски земли
   * надо перепечь.
   */
  recomputeTalls(): number[] {
    const changed: number[] = [];
    const skin = this.skin;
    const sp = this.plants?.species ?? null;
    if (!skin || this.tall.length !== this.cells) return changed;
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        const i = y * this.width + x;
        const was = this.tall[i] ?? 0;
        const now = this.tallAt(i, x, y, sp, skin);
        if (now !== was) {
          this.tall[i] = now;
          const wasShadow = was > 0 && (this.tallKinds[was - 1]?.shadow ?? 0) > 0;
          const nowShadow = now > 0 && (this.tallKinds[now - 1]?.shadow ?? 0) > 0;
          if (wasShadow !== nowShadow) changed.push(i);
        }
      }
    }
    return changed;
  }

  private tallAt(i: number, x: number, y: number, sp: Uint8Array | null, skin: Skin): number {
    const depth = this.depthAt(i);
    const flags = this.flagsAt(i);
    const snow = (flags & WATER_SNOW) !== 0;
    if (depth > 0) {
      // Камыш у стоячей воды на мелком месте рядом с сушей.
      if ((flags & WATER_STAGNANT) !== 0 && depth <= 12 && (flags & WATER_FROZEN) === 0 && this.nearLand(x, y)) {
        const h = hash2(x, y, 5);
        return this.tallId(reed(h & 1 ? 'reed_a' : 'reed_b'));
      }
      return 0;
    }
    const food = this.food ? (this.food[i] ?? 0) : 0;
    const s = sp ? (sp[i] ?? NO_PLANT) : NO_PLANT;
    if (s === NO_PLANT) {
      // Еда оператора лежит горкой.
      return food > 0 ? this.tallId(plant('pile', 10, false, false)) : 0;
    }
    const cls = this.classOf[s] ?? 0;
    const h = hash2(x, y, 11);
    const crop = food > 0;
    // На отвесной стене ничего не стоит, а на каменистом склоне зелень редкая.
    if ((this.steep[i] ?? 0) === STEEP_FACE) return 0;
    // На узком уступе — почти как вокруг: голая полоса через лес читалась бы просекой.
    const slope = this.slope[i] ?? 0;
    if (slope !== 0 && !crop && (slope === NARROW ? h % 3 === 0 : h % 4 !== 0)) return 0;
    switch (cls) {
      case 1: {
        // Дерево стоит не на каждой лесной клетке: лес идёт куртинами с
        // просветами и полянами, иначе он выглядит стеной.
        if (clump(x, y, 41, 5) < 0.3 || h % 9 === 0) return 0;
        if (skin.bare) return this.tallId(plant(bareShape(h), 11, true, true));
        // Молодые деревца — по краям куртин и изредка внутри.
        const young = clump(x, y, 41, 5) < 0.4 || h % 6 === 1;
        const shape = young ? 'tree_s' : (['tree_a', 'tree_b', 'tree_c'][h % 3] ?? 'tree_a');
        return this.tallId(plant(shape, young ? 8 : 12, true, true));
      }
      case 2: {
        if (!crop && (clump(x, y, 43) < 0.36 || h % 7 === 0)) return 0;
        if (skin.bare) return this.tallId(plant(bareShape(h), 11, true, true));
        const shape = h % 3 === 0 ? 'fruit_b' : 'fruit';
        const state = crop ? 'crop' : skin.blossom ? 'bloom' : 'plain';
        return this.tallId(plant(`${shape}_${state}`, 11, true, true));
      }
      case 3: {
        if (!crop && (clump(x, y, 47) < 0.36 || h % 7 === 0)) return 0;
        if (skin.bare) return this.tallId(plant(bareShape(h + 1), 11, true, true));
        const shape = h % 3 === 0 ? 'nut_b' : 'nut';
        return this.tallId(plant(`${shape}_${crop ? 'crop' : 'plain'}`, 11, true, true));
      }
      case 4:
      case 5: {
        // Кусты куртинами; куст с ягодами виден всегда — это еда.
        if (!crop && clump(x, y, 53) < 0.42) return 0;
        const toxic = cls === 5 ? '_toxic' : '';
        const shape = ['bush_a', 'bush_b', 'bush_s'][h % 3] ?? 'bush_a';
        if (skin.bare) return this.tallId(plant(h % 3 === 2 ? 'bush_s_bare' : 'bush_bare', h % 3 === 2 ? 5 : 8, false, true));
        return this.tallId(plant(`${shape}${toxic}${crop ? '_crop' : ''}`, h % 3 === 2 ? 5 : 8, false, true));
      }
      case 6:
        // Ботва корней заметна не везде: иначе поле рябит одинаковыми кустиками.
        if (snow || (!crop && clump(x, y, 59) < 0.5)) return 0;
        return this.tallId(plant('roots', 0, false, true, 'roots_s'));
      case 7:
        return crop && !snow ? this.tallId(plant('greens', 0, false, true, 'greens_s')) : 0;
      case 8: {
        // Злаки: куртинами, двух видов.
        if (snow) return 0;
        if (clump(x, y, 61) < (crop ? 0.4 : 0.56)) return 0;
        return this.tallId(plant(h % 8 < 4 ? 'cereal' : 'cereal_b', 0, false, true));
      }
      case 9:
        return crop && !snow ? this.tallId(plant('mushroom', 0, false, true, 'mushroom_s')) : 0;
      case 10:
        return crop && !snow ? this.tallId(plant('toadstool', 0, false, true, 'toadstool_s')) : 0;
      default:
        return 0;
    }
  }

  private nearLand(x: number, y: number): boolean {
    for (const [dx, dy] of [
      [1, 0],
      [-1, 0],
      [0, 1],
      [0, -1],
    ] as const) {
      const nx = x + dx;
      const ny = y + dy;
      if (nx < 0 || ny < 0 || nx >= this.width || ny >= this.height) continue;
      if (this.depthAt(ny * this.width + nx) === 0) return true;
    }
    return false;
  }
}

/**
 * Отмывка склона числом: те же ступени, что и у `shadeShift`, но между ними
 * плавно. Границы совпадают, поэтому округление даёт прежний результат.
 */
function softShade(hs: number): number {
  if (hs >= 214) return 0.5 + ((hs - 214) / 41) * 0.5;
  if (hs >= 162) return -0.5 + (hs - 162) / 52;
  if (hs >= 108) return -1.5 + (hs - 108) / 54;
  return -2 + (hs / 108) * 0.5;
}

/** Голое дерево: три роста по номеру клетки. */
function bareShape(h: number): string {
  return ['bare_a', 'bare_b', 'bare_c'][h % 3] ?? 'bare_a';
}

function plant(frame: string, shadow: number, tall: boolean, mirror: boolean, extra?: string): TallKind {
  const k: TallKind = { frame: `p_${frame}`, snowFrame: `p_${frame}_snow`, shadow, tall, mirror };
  if (extra) k.extra = `p_${extra}`;
  return k;
}

function reed(frame: string): TallKind {
  return { frame: `p_${frame}`, snowFrame: `p_${frame}_snow`, shadow: 0, tall: false, mirror: true };
}
