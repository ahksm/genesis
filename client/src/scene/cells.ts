// Что в каждой клетке: какая земля, насколько она освещена, где обрыв и
// ступень склона, что на ней растёт. Отсюда берут данные и выпечка кусков
// земли, и высокие рисунки, и обзорная картинка.

import { NO_PLANT, WATER_FROZEN, WATER_SNOW, WATER_STAGNANT, type Plant } from '../api';
import { BLOCK_N, BLOCKS, CHUNK_N, type LiveChunk, type StaticChunk } from '../mapapi';
import type { Skin } from './palette';
import { hash2 } from './pixels';

/** Пикселей рисунка на клетку. */
export const CELL = 16;
/**
 * С какой «неровности» участка шаг вниз ранит агента (WorldInfo.map.fall_drop_dm,
 * дециметры; это значение — на случай, если сервер его не назвал). Такие места
 * сцена показывает обрывом: именно там агенты падают.
 */
export const FALL_DROP_DM = 30;
/** Выше этой высоты (дм) земля — камень: как раньше, 74 % пути от воды (300 дм) до трёх четвертей самой большой высоты. */
export const ROCK_LINE_DM = 633;
export const ROCK_SPAN_DM = 367;
/** На сколько участков вокруг изменившегося места пересчитывается всё, что зависит от соседей. */
const MARGIN = 6;
/** Куда от участка с обрывом смотрит самый высокий сосед (0 — обрыва нет). */
const UP_N = 1;
const UP_W = 2;
const UP_E = 3;
const UP_S = 4;
/** Сколько крутых клеток подряд уже считаются каменистым склоном. */
const SLOPE_MIN = 4;
/**
 * Склон шириной (поперёк спуска) в среднем не больше стольких клеток — узкий
 * уступ: земля на нём остаётся своей (трава, лесная подстилка), видны только
 * каменные кромки уступов, камни и тень у подножия. Залитая осыпью узкая
 * полоса читается дорогой или сухим руслом.
 */
const NARROW_MAX = 3;
/** Дальше стольких участков в каждую сторону ширину склона не меряем. */
const NARROW_RUN = 4;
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

type Plane = Uint8Array | Int8Array | Uint16Array | Int32Array | Float32Array;

/** Переносит прямоугольную сетку в новую со сдвигом (dx, dy); чего не было — нули. */
function shifted<T extends Plane>(old: T, fresh: T, w0: number, h0: number, w1: number, h1: number, dx: number, dy: number): T {
  const xa = Math.max(0, dx);
  const xb = Math.min(w1, w0 + dx);
  if (xb <= xa) return fresh;
  for (let y = Math.max(0, dy); y < Math.min(h1, h0 + dy); y++) {
    const from = (y - dy) * w0;
    fresh.set(old.subarray(from + xa - dx, from + xb - dx) as never, y * w1 + xa);
  }
  return fresh;
}

/**
 * Окно мира вокруг камеры: K × K кусков по 64 участка. Участок окна — номер
 * `i = (y − oy)·width + (x − ox)`; всё, что рисуется по месту в мире (пятна,
 * сдвиги вещей), берёт мировые координаты, поэтому картинка не меняется,
 * когда окно сдвигается.
 */
export class Cells {
  /** Левый верхний участок окна в мире (кратно куску). */
  ox = 0;
  oy = 0;
  /** Сторона окна в кусках и в участках. */
  k = 0;
  width = 0;
  height = 0;
  catalog: Plant[] = [];
  skin: Skin | null = null;
  wadeDepth = 3;
  fallDrop = FALL_DROP_DM;

  // С сервера, по участку окна.
  private elevation = new Int32Array(0);
  /** Глубина котловины в самый влажный день, дм; 0 — суша. */
  private basinDepth = new Uint8Array(0);
  private rugged = new Uint8Array(0);
  private hillshade = new Uint8Array(0);
  private species = new Uint8Array(0);
  private depth = new Uint8Array(0);
  private flags = new Uint8Array(0);
  private food = new Uint8Array(0);
  /** Кусок этого участка загружен. */
  known = new Uint8Array(0);
  /** Участок открыт (или туман снят). */
  seen = new Uint8Array(0);
  /** По куску окна: пришли ли еда и вода; надо ли пересчитать высокие вещи. */
  private live = new Uint8Array(0);
  private tallDirty = new Uint8Array(0);

  /** Вид земли без воды и снега: до сглаживания и после. */
  private baseRaw = new Uint8Array(0);
  private base = new Uint8Array(0);
  /** Сдвиг освещённости −2…+1. */
  private shadeShift = new Int8Array(0);
  /** Та же отмывка, но без ступеней: по ней земля затеняется плавно. */
  private shadeSoft = new Float32Array(0);
  /** Где у участка с обрывом самый высокий сосед (UP_*). */
  private up = new Uint8Array(0);
  /** Биты обрывов (DROP) вокруг клетки. */
  private edges = new Uint8Array(0);
  private dropS = new Uint8Array(0);
  /** Крутизна клетки (STEEP_*). */
  private steep = new Uint8Array(0);
  /** Каменистый склон: вид земли (осыпь светлая или тёмная) или 0. */
  private slope = new Uint8Array(0);
  /** Насколько высоко лежит камень: 0–3, чем выше, тем светлее. */
  private lift = new Uint8Array(0);
  /** Котловина: 1. По этому полю рисуется берег. */
  basin = new Uint8Array(0);
  /** Номер высокого рисунка + 1 (0 — ничего). */
  tall = new Uint16Array(0);
  /** Справочник высоких рисунков (индекс = tall − 1). */
  readonly tallKinds: TallKind[] = [];
  private tallIndex = new Map<string, number>();
  private classOf = new Uint8Array(256);

  get cells(): number {
    return this.width * this.height;
  }

  /** Окно задано (и есть краски): можно печь землю. */
  get ready(): boolean {
    return this.k > 0;
  }

  /** Номер участка окна по месту в мире (место должно быть внутри окна). */
  idx(x: number, y: number): number {
    return (y - this.oy) * this.width + (x - this.ox);
  }

  inside(x: number, y: number): boolean {
    return x >= this.ox && y >= this.oy && x < this.ox + this.width && y < this.oy + this.height;
  }

  /** Данные участка загружены. */
  knownAt(x: number, y: number): boolean {
    return this.inside(x, y) && this.known[this.idx(x, y)] === 1;
  }

  /** Участок виден (кусок загружен и блок открыт). */
  seenAt(x: number, y: number): boolean {
    if (!this.inside(x, y)) return false;
    const i = this.idx(x, y);
    return this.known[i] === 1 && this.seen[i] === 1;
  }

  /** В куске выпечки со стороной `side` участков (левый верхний — x, y) открыт хоть один блок. */
  tileSeen(x: number, y: number, side: number): boolean {
    for (let dy = 0; dy < side; dy += BLOCK_N) for (let dx = 0; dx < side; dx += BLOCK_N) if (this.seenAt(x + dx, y + dy)) return true;
    return false;
  }

  private slotOf(cx: number, cy: number): number {
    const sx = cx - this.ox / CHUNK_N;
    const sy = cy - this.oy / CHUNK_N;
    return sx < 0 || sy < 0 || sx >= this.k || sy >= this.k ? -1 : sy * this.k + sx;
  }

  /** Кусок лежит в окне. */
  holds(cx: number, cy: number): boolean {
    return this.slotOf(cx, cy) >= 0;
  }

  /** В окне уже есть неизменная часть этого куска. */
  loaded(cx: number, cy: number): boolean {
    return this.holds(cx, cy) && this.known[this.idx(cx * CHUNK_N, cy * CHUNK_N)] === 1;
  }

  /**
   * Ставит окно: k × k кусков с левым верхним участком (ox, oy). То, что было
   * в прежнем окне и осталось в новом, переносится; остальное пусто, пока не
   * придут куски. true — окно сменилось.
   */
  setWindow(k: number, ox: number, oy: number): boolean {
    if (k === this.k && ox === this.ox && oy === this.oy) return false;
    const w0 = this.width;
    const h0 = this.height;
    const k0 = this.k;
    const w1 = k * CHUNK_N;
    const n = w1 * w1;
    const dx = this.ox - ox;
    const dy = this.oy - oy;
    const cell = <T extends Plane>(old: T, fresh: T): T => shifted(old, fresh, w0, h0, w1, w1, dx, dy);
    this.elevation = cell(this.elevation, new Int32Array(n));
    this.basinDepth = cell(this.basinDepth, new Uint8Array(n));
    this.rugged = cell(this.rugged, new Uint8Array(n));
    this.hillshade = cell(this.hillshade, new Uint8Array(n));
    this.species = cell(this.species, new Uint8Array(n));
    this.depth = cell(this.depth, new Uint8Array(n));
    this.flags = cell(this.flags, new Uint8Array(n));
    this.food = cell(this.food, new Uint8Array(n));
    this.known = cell(this.known, new Uint8Array(n));
    this.seen = cell(this.seen, new Uint8Array(n));
    this.baseRaw = cell(this.baseRaw, new Uint8Array(n));
    this.base = cell(this.base, new Uint8Array(n));
    this.shadeShift = cell(this.shadeShift, new Int8Array(n));
    this.shadeSoft = cell(this.shadeSoft, new Float32Array(n));
    this.up = cell(this.up, new Uint8Array(n));
    this.edges = cell(this.edges, new Uint8Array(n));
    this.dropS = cell(this.dropS, new Uint8Array(n));
    this.steep = cell(this.steep, new Uint8Array(n));
    this.slope = cell(this.slope, new Uint8Array(n));
    this.lift = cell(this.lift, new Uint8Array(n));
    this.basin = cell(this.basin, new Uint8Array(n));
    this.tall = cell(this.tall, new Uint16Array(n));
    this.live = shifted(this.live, new Uint8Array(k * k), k0, k0, k, k, dx / CHUNK_N, dy / CHUNK_N);
    this.tallDirty = shifted(this.tallDirty, new Uint8Array(k * k).fill(1), k0, k0, k, k, dx / CHUNK_N, dy / CHUNK_N);
    this.k = k;
    this.width = w1;
    this.height = w1;
    this.ox = ox;
    this.oy = oy;
    return true;
  }

  /** Неизменная часть куска пришла с сервера. false — кусок не в окне. */
  putStatic(c: StaticChunk): boolean {
    const slot = this.slotOf(c.cx, c.cy);
    if (slot < 0) return false;
    const W = this.width;
    const x0 = c.cx * CHUNK_N - this.ox;
    const y0 = c.cy * CHUNK_N - this.oy;
    for (let ly = 0; ly < CHUNK_N; ly++) {
      const from = ly * CHUNK_N;
      const to = (y0 + ly) * W + x0;
      this.elevation.set(c.elevation.subarray(from, from + CHUNK_N), to);
      this.basinDepth.set(c.basin.subarray(from, from + CHUNK_N), to);
      this.rugged.set(c.rugged.subarray(from, from + CHUNK_N), to);
      this.hillshade.set(c.hillshade.subarray(from, from + CHUNK_N), to);
      this.species.set(c.species.subarray(from, from + CHUNK_N), to);
      this.known.fill(1, to, to + CHUNK_N);
      for (let lx = 0; lx < CHUNK_N; lx++) this.basin[to + lx] = (c.basin[from + lx] ?? 0) > 0 ? 1 : 0;
    }
    this.derive(x0 - MARGIN, y0 - MARGIN, x0 + CHUNK_N + MARGIN, y0 + CHUNK_N + MARGIN);
    const sx = slot % this.k;
    const sy = (slot - sx) / this.k;
    for (let j = Math.max(0, sy - 1); j <= Math.min(this.k - 1, sy + 1); j++) {
      for (let i = Math.max(0, sx - 1); i <= Math.min(this.k - 1, sx + 1); i++) this.tallDirty[j * this.k + i] = 1;
    }
    return true;
  }

  /**
   * Еда и вода куска на этот такт. Возвращает куски земли 16 × 16 (в мировых
   * номерах кусков выпечки), где изменилась вода или снег: их надо перепечь.
   */
  putLive(c: LiveChunk, tile: number): Array<[number, number]> {
    const slot = this.slotOf(c.cx, c.cy);
    const out: Array<[number, number]> = [];
    if (slot < 0) return out;
    const W = this.width;
    const x0 = c.cx * CHUNK_N - this.ox;
    const y0 = c.cy * CHUNK_N - this.oy;
    const had = this.live[slot] === 1;
    for (let ty = 0; ty < CHUNK_N; ty += tile) {
      for (let tx = 0; tx < CHUNK_N; tx += tile) {
        let changed = false;
        for (let ly = ty; ly < ty + tile && !changed; ly++) {
          for (let lx = tx; lx < tx + tile; lx++) {
            const i = (y0 + ly) * W + x0 + lx;
            const from = ly * CHUNK_N + lx;
            const was = had ? (this.depth[i] ?? 0) : (this.basinDepth[i] ?? 0);
            if (was !== c.depth[from] || (had ? this.flags[i] : 0) !== c.flags[from]) {
              changed = true;
              break;
            }
          }
        }
        if (changed) out.push([(c.cx * CHUNK_N + tx) / tile, (c.cy * CHUNK_N + ty) / tile]);
      }
    }
    for (let ly = 0; ly < CHUNK_N; ly++) {
      const from = ly * CHUNK_N;
      const to = (y0 + ly) * W + x0;
      this.depth.set(c.depth.subarray(from, from + CHUNK_N), to);
      this.flags.set(c.flags.subarray(from, from + CHUNK_N), to);
      this.food.set(c.food.subarray(from, from + CHUNK_N), to);
    }
    this.live[slot] = 1;
    this.tallDirty[slot] = 1;
    return out;
  }

  /**
   * Что в куске открыто: маска блоков 8 × 8 (байт — ряд с севера, бит 0 —
   * запад), 'all' — всё (туман снят), null — ничего. Возвращает прямоугольник
   * участков мира, где видимость изменилась, или null.
   */
  setSeen(cx: number, cy: number, mask: Uint8Array | 'all' | null): { x0: number; y0: number; x1: number; y1: number } | null {
    const slot = this.slotOf(cx, cy);
    if (slot < 0) return null;
    const W = this.width;
    const x0 = cx * CHUNK_N - this.ox;
    const y0 = cy * CHUNK_N - this.oy;
    let bx0 = BLOCKS;
    let by0 = BLOCKS;
    let bx1 = -1;
    let by1 = -1;
    for (let by = 0; by < BLOCKS; by++) {
      const row = mask === 'all' ? 255 : mask ? (mask[by] ?? 0) : 0;
      for (let bx = 0; bx < BLOCKS; bx++) {
        const now = (row >> bx) & 1;
        const at = (y0 + by * BLOCK_N) * W + x0 + bx * BLOCK_N;
        if (this.seen[at] === now) continue;
        for (let ly = 0; ly < BLOCK_N; ly++) this.seen.fill(now, at + ly * W, at + ly * W + BLOCK_N);
        bx0 = Math.min(bx0, bx);
        by0 = Math.min(by0, by);
        bx1 = Math.max(bx1, bx);
        by1 = Math.max(by1, by);
      }
    }
    if (bx1 < 0) return null;
    this.tallDirty[slot] = 1;
    return {
      x0: cx * CHUNK_N + bx0 * BLOCK_N,
      y0: cy * CHUNK_N + by0 * BLOCK_N,
      x1: cx * CHUNK_N + (bx1 + 1) * BLOCK_N,
      y1: cy * CHUNK_N + (by1 + 1) * BLOCK_N,
    };
  }

  /**
   * Всё, что зависит от соседей (свет, обрывы, склоны, вид земли), для
   * прямоугольника окна. Значение зависит только от данных с сервера, поэтому
   * пересчёт в любом порядке даёт одно и то же; сосед из ещё не загруженного
   * куска считается таким же, как сам участок.
   */
  private derive(ax0: number, ay0: number, ax1: number, ay1: number): void {
    const W = this.width;
    const H = this.height;
    const clampRect = (m: number): [number, number, number, number] => [Math.max(0, ax0 - m), Math.max(0, ay0 - m), Math.min(W, ax1 + m), Math.min(H, ay1 + m)];
    const known = this.known;
    const elev = this.elevation;
    // Высота соседа; неизвестный сосед — как сам участок.
    const eAt = (x: number, y: number, own: number): number => {
      if (x < 0 || y < 0 || x >= W || y >= H) return own;
      const j = y * W + x;
      return known[j] ? (elev[j] ?? own) : own;
    };
    // 1. Куда смотрит обрыв и вид земли до сглаживания.
    let [x0, y0, x1, y1] = clampRect(4);
    for (let y = y0; y < y1; y++) {
      for (let x = x0; x < x1; x++) {
        const i = y * W + x;
        if (!known[i]) continue;
        const e = elev[i] ?? 0;
        let up = 0;
        if ((this.rugged[i] ?? 0) >= this.fallDrop) {
          let top = e;
          const n = eAt(x, y - 1, e);
          const w = eAt(x - 1, y, e);
          const ea = eAt(x + 1, y, e);
          const so = eAt(x, y + 1, e);
          if (n > top) [top, up] = [n, UP_N];
          if (w > top) [top, up] = [w, UP_W];
          if (ea > top) [top, up] = [ea, UP_E];
          if (so > top) [top, up] = [so, UP_S];
        }
        this.up[i] = up;
        const s = this.species[i] ?? NO_PLANT;
        const cls = s === NO_PLANT ? 0 : (this.classOf[s] ?? 0);
        // tree(1), fruit(2), nut(3) — лесная подстилка; остальное — луг; без растения — земля.
        this.baseRaw[i] = e > ROCK_LINE_DM ? Kind.Rock : s === NO_PLANT ? Kind.Soil : cls >= 1 && cls <= 3 ? Kind.Forest : Kind.Meadow;
        this.lift[i] = e <= ROCK_LINE_DM ? 0 : Math.min(3, 1 + Math.floor(((e - ROCK_LINE_DM) / ROCK_SPAN_DM) * 3));
        const hs = this.hillshade[i] ?? 180;
        this.shadeShift[i] = hs >= 214 ? 1 : hs >= 162 ? 0 : hs >= 108 ? -1 : -2;
      }
    }
    // 2. Обрывы на краях участка и крутизна.
    const upAt = (x: number, y: number): number => (x < 0 || y < 0 || x >= W || y >= H ? 0 : (this.up[y * W + x] ?? 0));
    [x0, y0, x1, y1] = clampRect(3);
    for (let y = y0; y < y1; y++) {
      for (let x = x0; x < x1; x++) {
        const i = y * W + x;
        if (!known[i]) continue;
        let bits = 0;
        this.dropS[i] = 0;
        // Сосед — участок с обрывом, и самый высокий его сосед — этот участок.
        if (upAt(x, y + 1) === UP_N) {
          bits |= DROP_S;
          this.dropS[i] = Math.min(255, this.rugged[i + W] ?? 0);
        }
        if (upAt(x + 1, y) === UP_W) bits |= DROP_E;
        if (upAt(x - 1, y) === UP_E) bits |= DROP_W;
        if (upAt(x, y - 1) === UP_S) bits |= DROP_N;
        this.edges[i] = bits;
        // Крутизна — участок посреди спуска: и сам под обрывом, и под ним обрыв
        // в ту же сторону. К югу такой участок целиком скала — отвесная стена;
        // вбок и к северу — каменистый склон. Одиночный обрыв участок не
        // занимает: он рисуется стеной или гранью на его краю.
        const up = this.up[i] ?? 0;
        let steep = 0;
        if ((bits & DROP_S) !== 0 && up === UP_N) steep = STEEP_FACE;
        else if ((bits & DROP_E) !== 0 && up === UP_W) steep = STEEP_E;
        else if ((bits & DROP_W) !== 0 && up === UP_E) steep = STEEP_W;
        else if ((bits & DROP_N) !== 0 && up === UP_S) steep = STEEP_N;
        this.steep[i] = steep;
      }
    }
    // 3. Каменистые склоны, плавный свет, вид земли крупными пятнами, песок у воды.
    const steepAt = (x: number, y: number): number => (x < 0 || y < 0 || x >= W || y >= H ? 0 : (this.steep[y * W + x] ?? 0));
    const side = (s: number): boolean => s === STEEP_E || s === STEEP_W;
    const count = new Uint8Array(KIND_COUNT);
    [x0, y0, x1, y1] = clampRect(0);
    for (let y = y0; y < y1; y++) {
      for (let x = x0; x < x1; x++) {
        const i = y * W + x;
        if (!known[i]) continue;
        // Склон: крутых участков рядом набирается хотя бы SLOPE_MIN. Пятно в
        // две-три клетки посреди луга склоном не выглядит.
        const steep = this.steep[i] ?? 0;
        let slope = 0;
        if (steep !== 0 && steep !== STEEP_FACE) {
          let near = 0;
          for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) if (steepAt(x + dx, y + dy) !== 0) near++;
          if (near >= SLOPE_MIN) {
            // Ширина поперёк спуска: бок меряется по строке, склон к северу — по столбцу.
            let run = 1;
            if (side(steep)) {
              for (let d = 1; d <= NARROW_RUN && side(steepAt(x - d, y)); d++) run++;
              for (let d = 1; d <= NARROW_RUN && side(steepAt(x + d, y)); d++) run++;
            } else {
              for (let d = 1; d <= NARROW_RUN && steepAt(x, y - d) === STEEP_N; d++) run++;
              for (let d = 1; d <= NARROW_RUN && steepAt(x, y + d) === STEEP_N; d++) run++;
            }
            // Свет с северо-запада: склон к востоку в тени, к западу и северу — на свету.
            slope = run <= NARROW_MAX ? NARROW : steep === STEEP_E ? Kind.ScreeDark : Kind.Scree;
          }
        }
        this.slope[i] = slope;
        // Плавный свет — по сглаженной отмывке: от клетки к клетке она скачет.
        const own = this.hillshade[i] ?? 180;
        let sum = 0;
        for (let dy = -1; dy <= 1; dy++) {
          for (let dx = -1; dx <= 1; dx++) {
            const nx = x + dx;
            const ny = y + dy;
            const j = ny * W + nx;
            const hs = nx < 0 || ny < 0 || nx >= W || ny >= H || !known[j] ? own : (this.hillshade[j] ?? own);
            sum += hs * (2 - Math.abs(dx)) * (2 - Math.abs(dy));
          }
        }
        this.shadeSoft[i] = softShade(sum / 16);
        // Вид земли: преобладающий в округе (иначе рябь от клетки к клетке).
        const raw = this.baseRaw[i] ?? Kind.Meadow;
        let kind = raw;
        if (raw !== Kind.Rock) {
          count.fill(0);
          let wet = false;
          for (let dy = -1; dy <= 1; dy++) {
            for (let dx = -1; dx <= 1; dx++) {
              const nx = x + dx;
              const ny = y + dy;
              if (nx < 0 || ny < 0 || nx >= W || ny >= H) continue;
              const j = ny * W + nx;
              if (!known[j]) continue;
              const k = this.baseRaw[j] ?? Kind.Meadow;
              count[k] = (count[k] ?? 0) + (dx === 0 && dy === 0 ? 2 : 1);
              if (this.basin[j]) wet = true;
            }
          }
          let bestN = count[kind] ?? 0;
          for (let k = 0; k < 7; k++) {
            const n = count[k] ?? 0;
            if (n > bestN) {
              bestN = n;
              kind = k;
            }
          }
          // Песок у воды: участки рядом с котловиной.
          if (wet && !this.basin[i] && kind !== Kind.Rock && kind !== Kind.Forest) kind = Kind.Sand;
        }
        this.base[i] = kind;
      }
    }
  }

  /** Виды растений мира: по ним лес отличается от луга. Зовётся до первых кусков. */
  setCatalog(catalog: Plant[]): void {
    this.catalog = catalog;
    this.classOf = new Uint8Array(256).fill(0);
    const order: PlantClass[] = ['none', 'tree', 'fruit', 'nut', 'bush', 'toxic', 'roots', 'greens', 'grass', 'mushroom', 'toadstool'];
    for (const p of catalog) {
      if (p.index < 0 || p.index >= 255) continue;
      const cls = CLASS_OF[p.id] ?? fallbackClass(p);
      this.classOf[p.index] = Math.max(0, order.indexOf(cls));
    }
  }

  /** Вид растения — дерево: на обзорной картинке такой участок — лес. */
  isTree(species: number): boolean {
    const cls = this.classOf[species] ?? 0;
    return cls >= 1 && cls <= 3;
  }

  setSkin(skin: Skin): void {
    if (this.skin !== skin) this.tallDirty.fill(1);
    this.skin = skin;
  }

  // ---- вопросы о клетке (i — номер участка окна) ----

  private liveAt(i: number): boolean {
    const W = this.width;
    const x = i % W;
    return this.live[(((i - x) / W) >> 6) * this.k + (x >> 6)] === 1;
  }

  depthAt(i: number): number {
    // Пока вода этого дня не пришла: котловина полна.
    return this.liveAt(i) ? (this.depth[i] ?? 0) : (this.basinDepth[i] ?? 0);
  }

  flagsAt(i: number): number {
    return this.liveAt(i) ? (this.flags[i] ?? 0) : 0;
  }

  foodAt(i: number): number {
    return this.liveAt(i) ? (this.food[i] ?? 0) : 0;
  }

  /** Вид земли с учётом снега и пересохшей котловины; для воды не вызывается. */
  kindAt(i: number): KindId {
    if ((this.flagsAt(i) & WATER_SNOW) !== 0) return Kind.Snow;
    if (this.basin[i]) return Kind.Mud;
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

  /** Место в мире, прижатое к окну. */
  private near(x: number, y: number): number {
    const lx = x < this.ox ? 0 : x >= this.ox + this.width ? this.width - 1 : x - this.ox;
    const ly = y < this.oy ? 0 : y >= this.oy + this.height ? this.height - 1 : y - this.oy;
    return ly * this.width + lx;
  }

  /** Котловина (с водой или сухая) — 1, остальная земля — 0; за краем окна — как на краю. */
  basinAt(x: number, y: number): number {
    const i = this.near(x, y);
    return this.basin[i] || this.depthAt(i) > 0 ? 1 : 0;
  }

  shadeAt(i: number): number {
    return this.shadeShift[i] ?? 0;
  }

  /** Отмывка дробным числом (−2…1): по ней склон затеняется без ступеней. */
  shadeSoftAt(x: number, y: number): number {
    return this.shadeSoft[this.near(x, y)] ?? 0;
  }

  edgesAt(i: number): number {
    return this.edges[i] ?? 0;
  }

  /** Высота южного обрыва в дециметрах (0 — обрыва нет). */
  dropAt(i: number): number {
    return this.dropS[i] ?? 0;
  }

  elevationAt(i: number): number {
    return this.elevation[i] ?? 0;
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
   * Пересчитывает, что стоит на участках (время года, урожай, снег), в кусках
   * окна, которые задевает прямоугольник мира и где что-то менялось.
   * Возвращает участки окна, где появилось или пропало то, что отбрасывает
   * тень: их куски земли надо перепечь.
   */
  recomputeTalls(x0: number, y0: number, x1: number, y1: number): number[] {
    const changed: number[] = [];
    const skin = this.skin;
    if (!skin || this.k === 0) return changed;
    const W = this.width;
    const sx0 = Math.max(0, Math.floor((x0 - this.ox) / CHUNK_N));
    const sy0 = Math.max(0, Math.floor((y0 - this.oy) / CHUNK_N));
    const sx1 = Math.min(this.k - 1, Math.floor((x1 - this.ox) / CHUNK_N));
    const sy1 = Math.min(this.k - 1, Math.floor((y1 - this.oy) / CHUNK_N));
    for (let sy = sy0; sy <= sy1; sy++) {
      for (let sx = sx0; sx <= sx1; sx++) {
        const slot = sy * this.k + sx;
        if (!this.tallDirty[slot]) continue;
        this.tallDirty[slot] = 0;
        for (let ly = sy * CHUNK_N; ly < (sy + 1) * CHUNK_N; ly++) {
          for (let lx = sx * CHUNK_N; lx < (sx + 1) * CHUNK_N; lx++) {
            const i = ly * W + lx;
            const was = this.tall[i] ?? 0;
            const now = this.tallAt(i, lx, ly, lx + this.ox, ly + this.oy, skin);
            if (now !== was) {
              this.tall[i] = now;
              const wasShadow = was > 0 && (this.tallKinds[was - 1]?.shadow ?? 0) > 0;
              const nowShadow = now > 0 && (this.tallKinds[now - 1]?.shadow ?? 0) > 0;
              if (wasShadow !== nowShadow) changed.push(i);
            }
          }
        }
      }
    }
    return changed;
  }

  private tallAt(i: number, lx: number, ly: number, x: number, y: number, skin: Skin): number {
    if (!this.known[i] || !this.seen[i]) return 0;
    const depth = this.depthAt(i);
    const flags = this.flagsAt(i);
    const snow = (flags & WATER_SNOW) !== 0;
    if (depth > 0) {
      // Камыш у стоячей воды на мелком месте рядом с сушей.
      if ((flags & WATER_STAGNANT) !== 0 && depth <= 12 && (flags & WATER_FROZEN) === 0 && this.nearLand(lx, ly)) {
        const h = hash2(x, y, 5);
        return this.tallId(reed(h & 1 ? 'reed_a' : 'reed_b'));
      }
      return 0;
    }
    const food = this.foodAt(i);
    const s = this.species[i] ?? NO_PLANT;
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
