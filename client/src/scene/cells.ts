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
/**
 * Высота одной ступени склона, дм. Ступени должны быть редкими: иначе поле
 * расчерчено линиями, а не похоже на склон.
 */
export const LEVEL_DM = 70;

export const Kind = { Meadow: 0, Forest: 1, Soil: 2, Sand: 3, Rock: 4, Snow: 5, Mud: 6 } as const;
export type KindId = (typeof Kind)[keyof typeof Kind];

/**
 * Кто кого перекрывает на стыке: подстилка леса заходит на луг, камень — на
 * них обоих, песок — на всё, кроме снега; снег ложится поверх всего.
 */
export const KIND_RANK: Record<KindId, number> = { 0: 1, 1: 2, 2: 3, 3: 5, 4: 4, 5: 6, 6: 5 };

/** Биты обрывов и ступеней вокруг клетки. */
export const DROP_S = 1;
export const DROP_E = 2;
export const DROP_W = 4;
export const DROP_N = 8;
export const STEP_S = 16;
export const STEP_E = 32;
export const STEP_W = 64;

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
  /** Биты обрывов и ступеней (DROP и STEP) вокруг клетки. */
  private edges = new Uint8Array(0);
  private dropS = new Uint8Array(0);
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
    const at = (x: number, y: number): number => (t.elevation[Math.min(this.height - 1, Math.max(0, y)) * this.width + Math.min(this.width - 1, Math.max(0, x))] ?? 0);
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        const i = y * this.width + x;
        const e = at(x, y);
        let bits = 0;
        const south = e - at(x, y + 1);
        const east = e - at(x + 1, y);
        const west = e - at(x - 1, y);
        const north = e - at(x, y - 1);
        if (south >= FALL_DROP_DM && y + 1 < this.height) {
          bits |= DROP_S;
          this.dropS[i] = Math.min(255, south);
        } else if (this.levelOf(e) > this.levelOf(at(x, y + 1))) bits |= STEP_S;
        if (east >= FALL_DROP_DM && x + 1 < this.width) bits |= DROP_E;
        else if (this.levelOf(e) > this.levelOf(at(x + 1, y))) bits |= STEP_E;
        if (west >= FALL_DROP_DM && x > 0) bits |= DROP_W;
        else if (this.levelOf(e) > this.levelOf(at(x - 1, y))) bits |= STEP_W;
        if (north >= FALL_DROP_DM && y > 0) bits |= DROP_N;
        this.edges[i] = bits;
      }
    }
    this.applyPlantsToBase();
  }

  private levelOf(e: number): number {
    return Math.floor(e / LEVEL_DM);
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
    return (this.base[i] ?? Kind.Meadow) as KindId;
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
    switch (cls) {
      case 1: {
        // Дерево стоит не на каждой лесной клетке: между ними должны быть
        // просветы, иначе лес выглядит стеной.
        if (h % 5 === 0) return 0;
        if (skin.bare) return this.tallId(plant(bareShape(h), 11, true, true));
        const shape = ['tree_a', 'tree_b', 'tree_c'][h % 3] ?? 'tree_a';
        return this.tallId(plant(shape, 12, true, true));
      }
      case 2: {
        if (skin.bare) return this.tallId(plant(bareShape(h), 11, true, true));
        const name = crop ? 'fruit_crop' : skin.blossom ? 'fruit_bloom' : 'fruit_plain';
        return this.tallId(plant(name, 11, true, true));
      }
      case 3: {
        if (skin.bare) return this.tallId(plant(bareShape(h), 11, true, true));
        return this.tallId(plant(crop ? 'nut_crop' : 'nut_plain', 11, true, true));
      }
      case 4:
      case 5: {
        // Куст не на каждой клетке: сплошная решётка кустов выглядит садом.
        if (h % 4 === 0) return 0;
        const toxic = cls === 5 ? '_toxic' : '';
        const shape = h & 1 ? 'bush_a' : 'bush_b';
        if (skin.bare) return this.tallId(plant('bush_bare', 8, false, true));
        return this.tallId(plant(`${shape}${toxic}${crop ? '_crop' : ''}`, 8, false, true));
      }
      case 6:
        // Корни заметны не везде: иначе поле рябит одинаковыми кустиками.
        return snow || h % 3 === 0 ? 0 : this.tallId(plant('roots', 0, false, true));
      case 7:
        return crop && !snow ? this.tallId(plant('greens', 6, false, true)) : 0;
      case 8: {
        // Злаки: редкими куртинами, двух видов.
        if (snow) return 0;
        if (h % 4 !== 0 && !(crop && h % 3 === 0)) return 0;
        return this.tallId(plant(h % 8 < 4 ? 'cereal' : 'cereal_b', 0, false, true));
      }
      case 9:
        return crop && !snow ? this.tallId(plant('mushroom', 0, false, true)) : 0;
      case 10:
        return crop && !snow ? this.tallId(plant('toadstool', 0, false, true)) : 0;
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

function plant(frame: string, shadow: number, tall: boolean, mirror: boolean): TallKind {
  return { frame: `p_${frame}`, snowFrame: `p_${frame}_snow`, shadow, tall, mirror };
}

function reed(frame: string): TallKind {
  return { frame: `p_${frame}`, snowFrame: `p_${frame}_snow`, shadow: 0, tall: false, mirror: true };
}
