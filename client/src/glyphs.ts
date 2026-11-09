// Растения значками, когда карта приближена: кроны деревьев, кусты с ягодами
// (и похожие на них кусты с тёмными ядовитыми ягодами), орешник, метки корней,
// зелень, злаки, шляпки грибов (съедобные — бурые, ядовитые — красные в крапинку). Рисуется в Canvas 2D кусками
// (TILE×TILE клеток), каждый кусок — отдельная текстура; меняется только кусок,
// где что-то поменялось (время года, урожай на клетке, снег).

import { NO_PLANT, WATER_SNOW, type Plant } from './api';
import type { PlantsMap } from './ground';
import type { RGB } from './palette';

/** Пикселей на клетку в текстуре значков. */
export const GLYPH_PX = 16;
/** Клеток в куске по каждой стороне. */
export const TILE = 32;

type Kind = 'tree' | 'fruit' | 'nut' | 'bush' | 'tbush' | 'roots' | 'greens' | 'grass' | 'mushroom' | 'toadstool' | 'none';

const KIND_OF: Record<string, Kind> = {
  tree: 'tree',
  fruit_tree: 'fruit',
  nut_tree: 'nut',
  berry_bush: 'bush',
  roots: 'roots',
  greens: 'greens',
  grass: 'grass',
  toxic_berries: 'tbush',
  mushroom: 'mushroom',
  toadstool: 'toadstool',
};

/** Цвета по временам года: зима, весна, лето, осень. */
type Seasonal = readonly [RGB, RGB, RGB, RGB];
const CROWN: Record<'tree' | 'fruit' | 'nut' | 'bush' | 'grass', Seasonal> = {
  tree: [
    [108, 98, 88],
    [84, 152, 70],
    [58, 116, 50],
    [176, 116, 56],
  ],
  fruit: [
    [118, 106, 94],
    [104, 160, 84],
    [80, 128, 56],
    [192, 140, 66],
  ],
  nut: [
    [120, 106, 90],
    [104, 156, 72],
    [88, 130, 56],
    [188, 156, 74],
  ],
  bush: [
    [112, 100, 88],
    [86, 150, 70],
    [92, 130, 58],
    [160, 112, 60],
  ],
  grass: [
    [124, 114, 94],
    [92, 150, 62],
    [146, 142, 72],
    [158, 122, 64],
  ],
};
const ANCHORS = [14, 104, 195, 287];

const APPLE: RGB = [226, 74, 58];
const BLOSSOM: RGB = [246, 226, 234];
const BERRY: RGB = [150, 36, 96];
/** Ядовитые ягоды: почти чёрные с синевой. */
const TOXIC_BERRY: RGB = [40, 30, 72];
const CAP: RGB = [168, 118, 72];
const CAP_TOXIC: RGB = [204, 50, 38];
const STEM: RGB = [236, 228, 208];
const NUT: RGB = [148, 102, 52];
const NUT_RIM: RGB = [214, 176, 118];
const SEED: RGB = [226, 194, 98];
const ROOT: RGB = [108, 78, 50];
const SPROUT: RGB = [116, 168, 72];
const LEAF: RGB = [130, 204, 96];
const SNOW_CAP = 'rgba(240, 245, 252, 0.85)';

function css(c: RGB, a = 1): string {
  return `rgba(${c[0] | 0}, ${c[1] | 0}, ${c[2] | 0}, ${a})`;
}

function mix(a: RGB, b: RGB, k: number): RGB {
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}

function seasonal(c: Seasonal, doy: number, dpy: number): RGB {
  const d = ((doy % dpy) + dpy) % dpy;
  const [a0, a1, a2, a3] = ANCHORS as [number, number, number, number];
  if (d >= a0 && d < a1) return mix(c[0], c[1], (d - a0) / (a1 - a0));
  if (d >= a1 && d < a2) return mix(c[1], c[2], (d - a1) / (a2 - a1));
  if (d >= a2 && d < a3) return mix(c[2], c[3], (d - a2) / (a3 - a2));
  const into = d >= a3 ? d - a3 : d + dpy - a3;
  return mix(c[3], c[0], into / (a0 + dpy - a3));
}

/** Псевдослучайное от клетки: одно и то же место всегда выглядит одинаково. */
function hash(x: number, y: number): number {
  let h = (Math.imul(x, 73856093) ^ Math.imul(y, 19349663)) >>> 0;
  h = Math.imul(h ^ (h >>> 15), 2246822507) >>> 0;
  return (h ^ (h >>> 13)) >>> 0;
}

export interface GlyphTile {
  /** Первая клетка куска. */
  x0: number;
  y0: number;
  /** Клеток по ширине и высоте. */
  w: number;
  h: number;
  canvas: HTMLCanvasElement;
  dirty: boolean;
}

export class PlantGlyphs {
  readonly tiles: GlyphTile[] = [];
  private readonly W: number;
  private readonly H: number;
  private readonly kind: Kind[];
  private readonly species: Uint8Array;
  private readonly cap: Uint8Array;
  private readonly dpy: number;
  /** Урожай на клетке: 0 — нет, 1–3 — сколько плодов рисовать. */
  private readonly crop: Uint8Array;
  private readonly snow: Uint8Array;
  private bucket = -1;
  private doy = 0;

  constructor(width: number, height: number, plants: PlantsMap, catalog: Plant[], foodCap: Uint8Array, daysPerYear: number) {
    this.W = width;
    this.H = height;
    this.species = plants.species;
    this.cap = foodCap;
    this.dpy = daysPerYear;
    this.kind = new Array<Kind>(256).fill('none');
    for (const p of catalog) if (p.index >= 0 && p.index < 255) this.kind[p.index] = KIND_OF[p.id] ?? 'none';
    const n = width * height;
    this.crop = new Uint8Array(n);
    this.snow = new Uint8Array(n);
    for (let y0 = 0; y0 < height; y0 += TILE) {
      for (let x0 = 0; x0 < width; x0 += TILE) {
        const w = Math.min(TILE, width - x0);
        const h = Math.min(TILE, height - y0);
        const canvas = document.createElement('canvas');
        canvas.width = w * GLYPH_PX;
        canvas.height = h * GLYPH_PX;
        // Холст в памяти, а не на видеокарте: его загрузка в WebGL — простое копирование,
        // без остановки видеокарты на чтение.
        canvas.getContext('2d', { willReadFrequently: true });
        this.tiles.push({ x0, y0, w, h, canvas, dirty: true });
      }
    }
  }

  /** Клетка поменялась: перерисовать её кусок и соседние (кроны заходят за край клетки). */
  private touch(i: number): void {
    const x = i % this.W;
    const y = Math.floor(i / this.W);
    const cols = Math.ceil(this.W / TILE);
    for (const yy of [y - 1, y, y + 1]) {
      for (const xx of [x - 1, x, x + 1]) {
        if (xx < 0 || yy < 0 || xx >= this.W || yy >= this.H) continue;
        const t = this.tiles[Math.floor(yy / TILE) * cols + Math.floor(xx / TILE)];
        if (t) t.dirty = true;
      }
    }
  }

  /** День года: цвет крон меняется раз в две недели мира. */
  setDay(doy: number): void {
    this.doy = doy;
    const bucket = Math.floor(doy / 14);
    if (bucket === this.bucket) return;
    this.bucket = bucket;
    for (const t of this.tiles) t.dirty = true;
  }

  /** Еда по клеткам (/v1/layers/food): где есть ягоды, плоды, орехи, семена. */
  setFood(units: Uint8Array): void {
    const n = this.W * this.H;
    for (let i = 0; i < n; i++) {
      const u = units[i] ?? 0;
      const cap = Math.max(1, this.cap[i] ?? 1);
      const level = u === 0 ? 0 : u * 3 <= cap ? 1 : u * 3 <= cap * 2 ? 2 : 3;
      if (level !== this.crop[i]) {
        this.crop[i] = level;
        this.touch(i);
      }
    }
  }

  /** Отметки воды: снег на кронах. */
  setSnow(flags: Uint8Array | null): void {
    const n = this.W * this.H;
    for (let i = 0; i < n; i++) {
      const s = flags && (flags[i] ?? 0) & WATER_SNOW ? 1 : 0;
      if (s !== this.snow[i]) {
        this.snow[i] = s;
        this.touch(i);
      }
    }
  }

  /**
   * Перерисовывает один кусок, который видно на экране; возвращает его или null.
   * Куски вне экрана ждут, пока их не станет видно.
   */
  paintOne(visible: (t: GlyphTile) => boolean): GlyphTile | null {
    for (const t of this.tiles) {
      if (!t.dirty || !visible(t)) continue;
      this.paintTile(t);
      t.dirty = false;
      return t;
    }
    return null;
  }

  private paintTile(t: GlyphTile): void {
    const ctx = t.canvas.getContext('2d');
    if (!ctx) return;
    ctx.clearRect(0, 0, t.canvas.width, t.canvas.height);
    const doy = this.doy;
    const colours = {
      tree: css(seasonal(CROWN.tree, doy, this.dpy)),
      fruit: css(seasonal(CROWN.fruit, doy, this.dpy)),
      nut: css(seasonal(CROWN.nut, doy, this.dpy)),
      bush: css(seasonal(CROWN.bush, doy, this.dpy)),
      grass: css(seasonal(CROWN.grass, doy, this.dpy), 0.9),
    };
    const winter = doy < 60 || doy >= 334;
    const blossom = doy >= 95 && doy < 135;
    const P = GLYPH_PX;
    // Сначала тени крон, потом кроны: соседние кроны не затеняют друг друга.
    // Клетки в одну клетку вокруг куска тоже рисуются: их кроны заходят на край куска.
    for (let pass = 0; pass < 2; pass++) {
      for (let cy = -1; cy <= t.h; cy++) {
        for (let cx = -1; cx <= t.w; cx++) {
          const x = t.x0 + cx;
          const y = t.y0 + cy;
          if (x < 0 || y < 0 || x >= this.W || y >= this.H) continue;
          const i = y * this.W + x;
          const s = this.species[i] ?? NO_PLANT;
          if (s === NO_PLANT) continue;
          const kind = this.kind[s] ?? 'none';
          if (kind === 'none') continue;
          const h = hash(x, y);
          const jx = ((h & 7) - 3.5) * 0.45;
          const jy = (((h >>> 3) & 7) - 3.5) * 0.45;
          const px = cx * P + P / 2 + jx;
          const py = cy * P + P / 2 + jy;
          const crop = this.crop[i] ?? 0;
          const snow = (this.snow[i] ?? 0) === 1;
          if (pass === 0) {
            if (kind === 'tree' || kind === 'fruit' || kind === 'nut' || kind === 'bush' || kind === 'tbush') {
              const r = kind === 'bush' || kind === 'tbush' ? 4.2 : kind === 'nut' ? 5.6 : 6.6 + ((h >>> 6) & 3) * 0.35;
              ctx.fillStyle = 'rgba(8, 14, 10, 0.32)';
              ctx.beginPath();
              ctx.arc(px + 1.4, py + 1.8, r, 0, Math.PI * 2);
              ctx.fill();
            }
            continue;
          }
          switch (kind) {
            case 'tree':
            case 'fruit': {
              const r = 6.6 + ((h >>> 6) & 3) * 0.35;
              ctx.fillStyle = kind === 'tree' ? colours.tree : colours.fruit;
              ctx.beginPath();
              ctx.arc(px, py, r, 0, Math.PI * 2);
              ctx.fill();
              // Блик сверху слева: крона выглядит объёмной.
              ctx.fillStyle = winter ? 'rgba(255, 255, 255, 0.08)' : 'rgba(255, 255, 255, 0.13)';
              ctx.beginPath();
              ctx.arc(px - r * 0.3, py - r * 0.32, r * 0.55, 0, Math.PI * 2);
              ctx.fill();
              if (snow) this.snowCap(ctx, px, py, r);
              if (kind === 'fruit') {
                if (blossom) this.dots(ctx, h, px, py, r * 0.62, 4, BLOSSOM, 1.4);
                if (crop > 0) this.dots(ctx, h >>> 5, px, py, r * 0.6, crop + 1, APPLE, 1.7);
              }
              break;
            }
            case 'nut': {
              ctx.fillStyle = colours.nut;
              for (let k = 0; k < 3; k++) {
                const a = (k / 3) * Math.PI * 2 + (h & 15) * 0.3;
                ctx.beginPath();
                ctx.arc(px + Math.cos(a) * 2.5, py + Math.sin(a) * 2.5, 3.7, 0, Math.PI * 2);
                ctx.fill();
              }
              if (snow) this.snowCap(ctx, px, py, 5);
              if (crop > 0) this.dots(ctx, h >>> 7, px, py, 3.6, crop + 1, NUT, 1.6, NUT_RIM);
              break;
            }
            case 'bush':
            case 'tbush': {
              ctx.fillStyle = colours.bush;
              ctx.beginPath();
              ctx.arc(px - 1.4, py + 0.4, 3.4, 0, Math.PI * 2);
              ctx.arc(px + 1.6, py - 0.6, 3.6, 0, Math.PI * 2);
              ctx.fill();
              if (snow) this.snowCap(ctx, px, py, 3.6);
              if (crop > 0) this.dots(ctx, h >>> 4, px, py, 3, crop + 2, kind === 'bush' ? BERRY : TOXIC_BERRY, 1.3);
              break;
            }
            case 'mushroom':
            case 'toadstool': {
              // Грибы видны, только когда выросли (есть еда на клетке).
              if (crop === 0 || snow) break;
              for (let k = 0; k < Math.min(3, crop); k++) {
                const a = (k / 3) * Math.PI * 2 + (h & 7);
                const mx = px + Math.cos(a) * 2.6 * (k > 0 ? 1 : 0.2);
                const my = py + Math.sin(a) * 2.2 * (k > 0 ? 1 : 0.2);
                ctx.fillStyle = css(STEM);
                ctx.fillRect(mx - 0.6, my - 0.2, 1.2, 2.4);
                ctx.fillStyle = css(kind === 'mushroom' ? CAP : CAP_TOXIC);
                ctx.beginPath();
                ctx.ellipse(mx, my - 0.3, 2.1, 1.4, 0, Math.PI, Math.PI * 2);
                ctx.fill();
                if (kind === 'toadstool') {
                  ctx.fillStyle = css(STEM);
                  ctx.fillRect(mx - 1, my - 1.2, 0.6, 0.6);
                  ctx.fillRect(mx + 0.5, my - 1, 0.6, 0.6);
                }
              }
              break;
            }
            case 'roots': {
              ctx.strokeStyle = css(ROOT, 0.9);
              ctx.lineWidth = 1.3;
              ctx.lineCap = 'round';
              ctx.beginPath();
              ctx.moveTo(px, py - 2);
              ctx.lineTo(px, py + 1.5);
              ctx.moveTo(px, py + 0.2);
              ctx.lineTo(px - 2.6, py + 3.6);
              ctx.moveTo(px, py + 0.2);
              ctx.lineTo(px + 2.6, py + 3.6);
              ctx.stroke();
              if (!winter && !snow) {
                ctx.fillStyle = css(SPROUT);
                ctx.beginPath();
                ctx.ellipse(px - 1.3, py - 2.6, 1.6, 0.9, -0.6, 0, Math.PI * 2);
                ctx.ellipse(px + 1.3, py - 2.6, 1.6, 0.9, 0.6, 0, Math.PI * 2);
                ctx.fill();
              }
              break;
            }
            case 'greens': {
              if (crop === 0 || snow) break;
              ctx.fillStyle = css(LEAF, 0.6 + 0.13 * crop);
              for (let k = 0; k < 2 + Math.min(2, crop); k++) {
                const a = (k / 4) * Math.PI * 2 + (h & 7);
                ctx.beginPath();
                ctx.ellipse(px + Math.cos(a) * 2.2, py + Math.sin(a) * 2.2, 2.2, 1, a, 0, Math.PI * 2);
                ctx.fill();
              }
              break;
            }
            case 'grass': {
              if (snow || (h & 3) === 0) break;
              ctx.globalAlpha = 0.75;
              ctx.strokeStyle = colours.grass;
              ctx.lineWidth = 1;
              ctx.lineCap = 'round';
              ctx.beginPath();
              for (let k = -1; k <= 1; k++) {
                ctx.moveTo(px + k * 1.6, py + 3);
                ctx.lineTo(px + k * 2.4, py - 2.4 + Math.abs(k));
              }
              ctx.stroke();
              if (crop > 0) {
                ctx.fillStyle = css(SEED);
                for (let k = -1; k <= 1; k += 2) {
                  ctx.beginPath();
                  ctx.arc(px + k * 2.4, py - 2.2, 0.95, 0, Math.PI * 2);
                  ctx.fill();
                }
              }
              ctx.globalAlpha = 1;
              break;
            }
            default:
              break;
          }
        }
      }
    }
  }

  private snowCap(ctx: CanvasRenderingContext2D, px: number, py: number, r: number): void {
    ctx.fillStyle = SNOW_CAP;
    ctx.beginPath();
    ctx.arc(px - r * 0.2, py - r * 0.25, r * 0.7, 0, Math.PI * 2);
    ctx.fill();
  }

  /** n кружков вокруг центра: ягоды, плоды, орехи. */
  private dots(ctx: CanvasRenderingContext2D, h: number, px: number, py: number, spread: number, n: number, c: RGB, r: number, rim?: RGB): void {
    for (let k = 0; k < n; k++) {
      const a = (k / n) * Math.PI * 2 + (h & 31) * 0.2;
      const d = spread * (0.45 + 0.5 * (((h >>> (k + 2)) & 3) / 3));
      const x = px + Math.cos(a) * d;
      const y = py + Math.sin(a) * d;
      if (rim) {
        ctx.fillStyle = css(rim);
        ctx.beginPath();
        ctx.arc(x, y, r + 0.55, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.fillStyle = css(c);
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fill();
    }
  }
}
