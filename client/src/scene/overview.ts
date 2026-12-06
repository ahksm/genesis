// Вид издали. Когда на участок остаётся меньше восьми точек экрана, рисунки
// уже не разглядеть, и сцена показывает обзорные картинки — те же цвета,
// рельеф, вода и пятна леса, по два пикселя на участок, своя картинка на
// каждый кусок мира 64 × 64 участка. Ещё дальше (одна точка на участок и
// меньше) мир показан грубой картой: пиксель на блок 8 × 8 участков, картинка
// на область 16 × 16 кусков. Чего группа ещё не видела, на картинках нет
// (прозрачно): там сквозь них виден туман. Агенты и отметка старта рисуются
// поверх, в точках экрана, чтобы не пропадать на дальних ступенях.

import { BufferImageSource, Container, Graphics, Sprite, Texture } from 'pixi.js';
import {
  BLOCK_N,
  BLOCKS,
  CHUNK_N,
  COARSE_ABSENT,
  COARSE_MAX_SIDE,
  COARSE_RELIEF,
  COARSE_WATER_FULL,
  FLAG_ICE,
  FLAG_SNOW,
  FLAG_STAGNANT,
  NO_SPECIES,
  chunkKey,
  coarseElevation,
  type CoarseChunk,
} from '../mapapi';
import type { WorldData } from '../worlddata';
import { OVERVIEW_PX, type Camera, type ViewRect } from './camera';
import { ROCK_LINE_DM, ROCK_SPAN_DM, type Cells } from './cells';
import { CLIFF_RAMP, ICE_RAMP, MURK_RAMP, PAL, WATER_RAMP, type Ramp, type RGB, type Skin } from './palette';
import { FOG, emptyRaster } from './pixels';
import { step } from './tiles';

/** Сторона обзорной картинки куска, пикселей. */
const SIDE = CHUNK_N * OVERVIEW_PX;
/** Сторона грубой картинки области, пикселей (по одному на блок). */
const FAR_SIDE = COARSE_MAX_SIDE * BLOCKS;
/** Участков в стороне области грубой карты. */
const REGION_CELLS = COARSE_MAX_SIDE * CHUNK_N;
/** Сколько обзорных картинок кусков держать: 176 × 64 КБ ≈ 11,5 МБ. */
export const RASTER_CAP = 176;
/** Сколько грубых картинок областей держать: 64 × 64 КБ ≈ 4 МБ. */
const FAR_CAP = 64;

function mix(a: RGB, b: RGB, k: number): RGB {
  return [Math.round(a[0] + (b[0] - a[0]) * k), Math.round(a[1] + (b[1] - a[1]) * k), Math.round(a[2] + (b[2] - a[2]) * k)];
}

/** Краски грубой карты: земля этого времени года и вода. */
export interface CoarsePalette {
  meadow: Ramp;
  forest: Ramp;
  soil: Ramp;
  rock: Ramp;
  snow: Ramp;
  /** Мир под снегом: суша белая. */
  snowy: boolean;
  isTree: (species: number) => boolean;
}

export function coarsePalette(skin: Skin, cells: Cells, snowy: boolean): CoarsePalette {
  const g = skin.ground;
  return { meadow: g.meadow, forest: g.forest, soil: g.soil, rock: g.rock, snow: g.snow, snowy, isTree: (s) => cells.isTree(s) };
}

/** Насколько неоткрытая земля уходит в тон тумана: открытая остаётся самой яркой на карте. */
const RELIEF_DIM = 0.4;
/** Перепад высот (метры на два соседних блока), при котором склон неоткрытой земли светлеет или темнеет до предела. */
const RELIEF_SLOPE_M = 16;
const WHITE: RGB = [255, 255, 255];

/**
 * Цвет блока неоткрытой земли: сервер прислал о ней один рельеф (высота и
 * доля воды по четырём точкам блока), растения там не известны. Земля — один
 * ровный тон между голой землёй и лугом; к высоте он плавно, без ступеней,
 * светлеет до камня; склон лишь слегка светлее или темнее (`d` — перепад к
 * западу и северу, метры); берег — по доле воды, четвертями; всё приглушено
 * тоном тумана. Так неоткрытое читается как земля, а не как пёстрый шум.
 */
export function reliefColour(pal: CoarsePalette, e: number, d: number, water: number): RGB {
  const low = pal.snowy ? pal.snow[1] : mix(pal.soil[1], pal.meadow[1], 0.5);
  const high = Math.max(0, Math.min(1, (e * 10 - (ROCK_LINE_DM - ROCK_SPAN_DM / 2)) / ROCK_SPAN_DM));
  let col = mix(low, pal.rock[1], high);
  const s = Math.max(-1, Math.min(1, d / RELIEF_SLOPE_M));
  col = s >= 0 ? mix(col, WHITE, 0.12 * s) : mix(col, FOG, 0.3 * -s);
  col = mix(col, WATER_RAMP[1], Math.min(1, water / COARSE_WATER_FULL));
  return mix(col, FOG, RELIEF_DIM);
}

/**
 * Рисует кусок грубой карты (8 × 8 пикселей, по одному на блок) в картинку
 * `out` шириной `stride` пикселей, левый верхний угол — (px, py). Блок, которого
 * нет в ответе сервера или который не открыт, остаётся прозрачным. Берег
 * мягкий: блок, где воды меньше половины, — мелководье или суша с оттенком.
 * Квадрат, о котором известен один рельеф (`COARSE_RELIEF`: туман снят, а
 * группа там не была), рисуется приглушённо — см. `reliefColour`.
 */
export function paintCoarse(
  out: Uint8Array | Uint8ClampedArray,
  stride: number,
  px: number,
  py: number,
  c: CoarseChunk | undefined,
  shown: Uint8Array | 'all' | null,
  pal: CoarsePalette,
): void {
  const blocks = c && c.presence !== COARSE_ABSENT ? c.blocks : null;
  const relief = c?.presence === COARSE_RELIEF;
  for (let by = 0; by < BLOCKS; by++) {
    const row = shown === 'all' ? 255 : shown ? (shown[by] ?? 0) : 0;
    for (let bx = 0; bx < BLOCKS; bx++) {
      const o = ((py + by) * stride + px + bx) * 4;
      if (!blocks || ((row >> bx) & 1) === 0) {
        out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
        continue;
      }
      const b = by * BLOCKS + bx;
      const e = coarseElevation(blocks, b);
      const water = blocks[b * 4 + 2] ?? 0;
      const sp = blocks[b * 4 + 3] ?? NO_SPECIES;
      // Свет с северо-запада: блок выше соседей с запада и севера смотрит на свет.
      if (relief) {
        // У западного и северного края квадрата соседа нет: склон берётся с другой стороны, чтобы по краям не шёл шов.
        const dw = bx > 0 ? e - coarseElevation(blocks, b - 1) : coarseElevation(blocks, b + 1) - e;
        const dn = by > 0 ? e - coarseElevation(blocks, b - BLOCKS) : coarseElevation(blocks, b + BLOCKS) - e;
        const col = reliefColour(pal, e, dw + dn, water);
        out[o] = col[0];
        out[o + 1] = col[1];
        out[o + 2] = col[2];
        out[o + 3] = 255;
        continue;
      }
      const w = bx > 0 ? coarseElevation(blocks, b - 1) : e;
      const n = by > 0 ? coarseElevation(blocks, b - BLOCKS) : e;
      const d = e - w + (e - n);
      const shade = d > 6 ? 1 : d < -14 ? -2 : d < -4 ? -1 : 0;
      const rock = e * 10 > ROCK_LINE_DM;
      const ramp = rock ? pal.rock : pal.snowy ? pal.snow : sp === NO_SPECIES ? pal.soil : pal.isTree(sp) ? pal.forest : pal.meadow;
      let col = step(ramp, 1, shade);
      const k = water / COARSE_WATER_FULL;
      if (k >= 0.75) col = WATER_RAMP[1];
      else if (k >= 0.35) col = WATER_RAMP[2];
      else if (k >= 0.12) col = mix(col, WATER_RAMP[2], 0.5);
      out[o] = col[0];
      out[o + 1] = col[1];
      out[o + 2] = col[2];
      out[o + 3] = 255;
    }
  }
}

interface Tile {
  kx: number;
  ky: number;
  rgba: Uint8Array;
  source: BufferImageSource;
  sprite: Sprite;
  dirty: boolean;
}

function makeTile(root: Container, side: number): Tile {
  const raster = emptyRaster(side, side);
  const source = new BufferImageSource({
    resource: raster.rgba,
    width: side,
    height: side,
    format: 'rgba8unorm',
    alphaMode: 'no-premultiply-alpha',
    scaleMode: 'nearest',
    autoGenerateMipmaps: false,
    antialias: false,
  });
  const sprite = new Sprite(new Texture({ source }));
  sprite.visible = false;
  root.addChild(sprite);
  return { kx: 0, ky: 0, rgba: raster.rgba, source, sprite, dirty: true };
}

export class Overview {
  /** Обзорные картинки кусков; единица — пиксель картинки (два на участок). */
  readonly root = new Container();
  /** Грубые картинки областей, в тех же единицах. */
  readonly farRoot = new Container();
  /** Точки агентов и отметка старта, в точках экрана. */
  readonly marks = new Container();
  private readonly cells: Cells;
  private readonly data: WorldData;
  private readonly tiles = new Map<number, Tile>();
  private readonly spare: Tile[] = [];
  private readonly regions = new Map<number, Tile>();
  private readonly markerLayer = new Container();
  private readonly markers: Sprite[] = [];
  private markerTex: Texture | null = null;
  private readonly startMark = new Graphics();
  private snowy = false;

  constructor(cells: Cells, data: WorldData) {
    this.cells = cells;
    this.data = data;
    // Отметка старта: светлый ромб в тёмной рамке.
    const ink = 0x241c2b;
    this.startMark
      .poly([0, -8, 8, 0, 0, 8, -8, 0])
      .fill({ color: ink, alpha: 0.9 })
      .poly([0, -5.5, 5.5, 0, 0, 5.5, -5.5, 0])
      .fill({ color: 0xf4f1e8 })
      .circle(0, 0, 1.6)
      .fill({ color: ink });
    this.startMark.visible = false;
    this.marks.addChild(this.startMark, this.markerLayer);
  }

  /** Свет дня и ночи; запоминается: картинки заводятся и позже. */
  setTint(tint: number): void {
    this.root.tint = tint;
    this.farRoot.tint = tint;
  }

  /** Мир под снегом: на грубой карте суша белая. */
  setSnowy(on: boolean): void {
    if (on === this.snowy) return;
    this.snowy = on;
    for (const t of this.regions.values()) t.dirty = true;
  }

  /** Краски сменились (время года) или туман сняли: всё рисуется заново. */
  markAll(): void {
    for (const t of this.tiles.values()) t.dirty = true;
    for (const t of this.regions.values()) t.dirty = true;
  }

  /** Кусок изменился: пришли данные, сменилась вода, открылось новое. */
  markChunk(cx: number, cy: number, region = true): void {
    const t = this.tiles.get(chunkKey(cx, cy));
    if (t) t.dirty = true;
    if (region) this.markRegion(Math.floor(cx / COARSE_MAX_SIDE), Math.floor(cy / COARSE_MAX_SIDE));
  }

  /** Пришла грубая карта области. */
  markRegion(rx: number, ry: number): void {
    const t = this.regions.get(chunkKey(rx, ry));
    if (t) t.dirty = true;
  }

  /** Сколько байт занимают картинки вида издали (без копий в видеопамяти). */
  get memory(): number {
    return (this.tiles.size + this.spare.length) * SIDE * SIDE * 4 + this.regions.size * FAR_SIDE * FAR_SIDE * 4;
  }

  /** Сколько картинок: для проверок. */
  get counts(): { chunks: number; regions: number } {
    return { chunks: this.tiles.size, regions: this.regions.size };
  }

  /**
   * Шаг кадра: заводит картинки для того, что видно (`rect` — в участках),
   * дорисовывает изменившиеся, пока не наступит `until`, выбрасывает лишние.
   * true — на экране что-то изменилось.
   */
  step(rect: ViewRect, far: boolean, until: number): boolean {
    return far ? this.stepFar(rect, until) : this.stepChunks(rect, until);
  }

  private stepChunks(rect: ViewRect, until: number): boolean {
    const data = this.data;
    const cx0 = Math.floor(rect.x / CHUNK_N);
    const cy0 = Math.floor(rect.y / CHUNK_N);
    const cx1 = Math.floor((rect.x + rect.w) / CHUNK_N);
    const cy1 = Math.floor((rect.y + rect.h) / CHUNK_N);
    const midX = (cx0 + cx1) / 2;
    const midY = (cy0 + cy1) / 2;
    let changed = false;
    const todo: Tile[] = [];
    for (let cy = cy0; cy <= cy1; cy++) {
      for (let cx = cx0; cx <= cx1; cx++) {
        const key = chunkKey(cx, cy);
        let t = this.tiles.get(key);
        if (!t) {
          if (!data.static(cx, cy) || !data.shown(cx, cy)) continue;
          t = this.spare.pop() ?? makeTile(this.root, SIDE);
          t.kx = cx;
          t.ky = cy;
          t.dirty = true;
          t.sprite.visible = false;
          t.sprite.position.set(cx * SIDE, cy * SIDE);
          this.tiles.set(key, t);
        }
        if (t.dirty) todo.push(t);
      }
    }
    todo.sort((a, b) => Math.abs(a.kx - midX) + Math.abs(a.ky - midY) - (Math.abs(b.kx - midX) + Math.abs(b.ky - midY)));
    for (const t of todo) {
      if (performance.now() >= until) break;
      if (this.paintChunk(t)) {
        t.sprite.visible = true;
        t.source.update();
      } else t.sprite.visible = false;
      t.dirty = false;
      changed = true;
    }
    // Лишние — самые дальние из тех, что не на экране.
    const cap = Math.max(RASTER_CAP, (cx1 - cx0 + 1) * (cy1 - cy0 + 1));
    if (this.tiles.size > cap) {
      const out = [...this.tiles.values()].filter((t) => t.kx < cx0 || t.kx > cx1 || t.ky < cy0 || t.ky > cy1);
      out.sort((a, b) => Math.abs(b.kx - midX) + Math.abs(b.ky - midY) - (Math.abs(a.kx - midX) + Math.abs(a.ky - midY)));
      for (const t of out) {
        if (this.tiles.size <= cap) break;
        this.tiles.delete(chunkKey(t.kx, t.ky));
        t.sprite.visible = false;
        this.spare.push(t);
      }
    }
    return changed;
  }

  private stepFar(rect: ViewRect, until: number): boolean {
    const rx0 = Math.floor(rect.x / REGION_CELLS);
    const ry0 = Math.floor(rect.y / REGION_CELLS);
    const rx1 = Math.floor((rect.x + rect.w) / REGION_CELLS);
    const ry1 = Math.floor((rect.y + rect.h) / REGION_CELLS);
    let changed = false;
    for (let ry = ry0; ry <= ry1; ry++) {
      for (let rx = rx0; rx <= rx1; rx++) {
        const key = chunkKey(rx, ry);
        let t = this.regions.get(key);
        if (!t) {
          t = makeTile(this.farRoot, FAR_SIDE);
          t.kx = rx;
          t.ky = ry;
          t.sprite.position.set(rx * REGION_CELLS * OVERVIEW_PX, ry * REGION_CELLS * OVERVIEW_PX);
          t.sprite.scale.set(BLOCK_N * OVERVIEW_PX);
          this.regions.set(key, t);
        }
        if (!t.dirty || performance.now() >= until) continue;
        this.paintRegion(t);
        t.dirty = false;
        t.sprite.visible = true;
        t.source.update();
        changed = true;
      }
    }
    if (this.regions.size > FAR_CAP) {
      for (const [key, t] of this.regions) {
        if (this.regions.size <= FAR_CAP) break;
        if (t.kx >= rx0 && t.kx <= rx1 && t.ky >= ry0 && t.ky <= ry1) continue;
        this.regions.delete(key);
        t.sprite.destroy({ texture: true, textureSource: true });
      }
    }
    return changed;
  }

  /** Обзорная картинка куска: по два пикселя на участок. false — рисовать не из чего. */
  private paintChunk(t: Tile): boolean {
    const cells = this.cells;
    const skin = cells.skin;
    const c = this.data.static(t.kx, t.ky);
    const shown = this.data.shown(t.kx, t.ky);
    if (!skin || !c || !shown) return false;
    const live = this.data.live(t.kx, t.ky);
    const g = skin.ground;
    const out = t.rgba;
    const fall = cells.fallDrop;
    const N = CHUNK_N;
    // Открыт ли блок (bx, by) этого куска; за его краем — блок соседнего куска.
    const data = this.data;
    const open = (bx: number, by: number): boolean => {
      if (shown === 'all') return true;
      if (bx >= 0 && by >= 0 && bx < BLOCKS && by < BLOCKS) return (((shown[by] ?? 0) >> bx) & 1) === 1;
      const m = data.shown(t.kx + Math.floor(bx / BLOCKS), t.ky + Math.floor(by / BLOCKS));
      if (m === 'all') return true;
      if (!m) return false;
      return (((m[((by % BLOCKS) + BLOCKS) % BLOCKS] ?? 0) >> (((bx % BLOCKS) + BLOCKS) % BLOCKS)) & 1) === 1;
    };
    // Мягкий край тумана: у закрытого блока открытая земля редеет (сквозь
    // неё виден туман): на соседнем участке — через пиксель, на следующем — один из четырёх.
    const edge = new Uint8Array(BLOCKS * BLOCKS);
    if (shown !== 'all') {
      for (let by = 0; by < BLOCKS; by++) {
        for (let bx = 0; bx < BLOCKS; bx++) {
          let bits = 0;
          let k = 0;
          for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++, k++) if ((dx !== 0 || dy !== 0) && !open(bx + dx, by + dy)) bits |= 1 << (k > 4 ? k - 1 : k);
          edge[by * BLOCKS + bx] = bits;
        }
      }
    }
    const last = BLOCK_N - 1;
    for (let y = 0; y < N; y++) {
      const row = shown === 'all' ? 255 : (shown[y >> 3] ?? 0);
      for (let x = 0; x < N; x++) {
        const i = y * N + x;
        const o = (y * OVERVIEW_PX * SIDE + x * OVERVIEW_PX) * 4;
        if (((row >> (x >> 3)) & 1) === 0) {
          out[o + 3] = out[o + 7] = out[o + SIDE * 4 + 3] = out[o + SIDE * 4 + 7] = 0;
          continue;
        }
        // Расстояние до ближайшего закрытого блока: 0 — вплотную, 1 — через участок.
        let thin = 2;
        const bits = edge[(y >> 3) * BLOCKS + (x >> 3)] ?? 0;
        if (bits !== 0) {
          const u = x & last;
          const v = y & last;
          // Биты: 0 СЗ, 1 С, 2 СВ, 3 З, 4 В, 5 ЮЗ, 6 Ю, 7 ЮВ.
          const w = u;
          const e2 = last - u;
          const n = v;
          const s2 = last - v;
          if (bits & 2) thin = Math.min(thin, n);
          if (bits & 64) thin = Math.min(thin, s2);
          if (bits & 8) thin = Math.min(thin, w);
          if (bits & 16) thin = Math.min(thin, e2);
          if (bits & 1) thin = Math.min(thin, Math.max(n, w));
          if (bits & 4) thin = Math.min(thin, Math.max(n, e2));
          if (bits & 32) thin = Math.min(thin, Math.max(s2, w));
          if (bits & 128) thin = Math.min(thin, Math.max(s2, e2));
        }
        const depth = live ? (live.depth[i] ?? 0) : (c.basin[i] ?? 0);
        const flags = live ? (live.flags[i] ?? 0) : 0;
        let col: RGB;
        let dark: RGB;
        if (depth > 0) {
          const ramp = (flags & FLAG_ICE) !== 0 ? ICE_RAMP : (flags & FLAG_STAGNANT) !== 0 ? MURK_RAMP : WATER_RAMP;
          const k = Math.min(1, depth / 40);
          col = ramp[(k > 0.6 ? 0 : k > 0.25 ? 1 : 2) as 0 | 1 | 2];
          dark = ramp[0];
        } else {
          const e = c.elevation[i] ?? 0;
          const sp = c.species[i] ?? NO_SPECIES;
          const hs = c.hillshade[i] ?? 180;
          const shade = hs >= 214 ? 1 : hs >= 162 ? 0 : hs >= 108 ? -1 : -2;
          const basin = (c.basin[i] ?? 0) > 0;
          const rock = e > ROCK_LINE_DM;
          const forest = !rock && sp !== NO_SPECIES && cells.isTree(sp);
          let ramp: Ramp;
          if ((flags & FLAG_SNOW) !== 0) ramp = g.snow;
          else if (basin) ramp = g.mud;
          else if (rock) ramp = g.rock;
          else if (forest) ramp = g.forest;
          else if (
            // Песок у воды: рядом котловина.
            (x > 0 && (c.basin[i - 1] ?? 0) > 0) ||
            (x < N - 1 && (c.basin[i + 1] ?? 0) > 0) ||
            (y > 0 && (c.basin[i - N] ?? 0) > 0) ||
            (y < N - 1 && (c.basin[i + N] ?? 0) > 0)
          )
            ramp = g.sand;
          else ramp = sp === NO_SPECIES ? g.soil : g.meadow;
          col = step(ramp, 1, shade);
          // Камень чем выше, тем светлее: вершину видно и издали.
          if (rock && ramp === g.rock) col = mix(col, PAL['rock4'] as RGB, Math.min(3, 1 + Math.floor(((e - ROCK_LINE_DM) / ROCK_SPAN_DM) * 3)) * 0.13);
          // Лес заметен крапинкой: один пиксель из четырёх темнее.
          dark = forest && ramp === g.forest ? step(ramp, 0, shade) : col;
          // Обрыв: участок с резким перепадом — камнем.
          if ((c.rugged[i] ?? 0) >= fall) {
            col = CLIFF_RAMP[2];
            dark = CLIFF_RAMP[1];
          }
        }
        for (let p = 0; p < 4; p++) {
          const q = o + ((p >> 1) * SIDE + (p & 1)) * 4;
          const v = p === 3 ? dark : col;
          out[q] = v[0];
          out[q + 1] = v[1];
          out[q + 2] = v[2];
          // У края тумана: вплотную остаются два пикселя из четырёх (шахматкой), через участок — три.
          out[q + 3] = thin === 0 ? (p === 0 || p === 3 ? 255 : 0) : thin === 1 && p === 1 && ((x + y) & 1) === 0 ? 0 : 255;
        }
      }
    }
    return true;
  }

  /** Грубая картинка области 16 × 16 кусков. */
  private paintRegion(t: Tile): void {
    const skin = this.cells.skin;
    if (!skin) return;
    const pal = coarsePalette(skin, this.cells, this.snowy);
    const n = COARSE_MAX_SIDE;
    for (let j = 0; j < n; j++) {
      for (let i = 0; i < n; i++) {
        const cx = t.kx * n + i;
        const cy = t.ky * n + j;
        paintCoarse(t.rgba, FAR_SIDE, i * BLOCKS, j * BLOCKS, this.data.coarseOf(cx, cy), this.data.shown(cx, cy), pal);
      }
    }
  }

  /** Точки агентов и отметка старта поверх картинки, в точках экрана. */
  setAgents(each: (fn: (id: number, x: number, y: number, colour: number, hidden: boolean) => void) => void, cam: Camera): void {
    if (!this.markerTex) this.markerTex = makeMarker();
    const k = Math.max(1, cam.pixelScale);
    let n = 0;
    each((_id, x, y, colour, hidden) => {
      if (hidden) return;
      let s = this.markers[n];
      if (!s) {
        s = new Sprite(this.markerTex ?? Texture.WHITE);
        s.anchor.set(0.5, 0.5);
        this.markerLayer.addChild(s);
        this.markers[n] = s;
      }
      s.visible = true;
      s.tint = colour;
      s.scale.set(k);
      s.position.set(Math.round(cam.x + (x + 0.5) * cam.s), Math.round(cam.y + (y + 0.5) * cam.s));
      n++;
    });
    for (let i = n; i < this.markers.length; i++) {
      const s = this.markers[i];
      if (s) s.visible = false;
    }
    const start = this.data.start;
    this.startMark.visible = true;
    this.startMark.position.set(Math.round(cam.x + (start.x + 0.5) * cam.s), Math.round(cam.y + (start.y + 0.5) * cam.s));
  }

  hideAgents(): void {
    for (const s of this.markers) s.visible = false;
    this.startMark.visible = false;
  }
}

/** Точка агента: светлая середина в тёмной рамке, 4×4. */
function makeMarker(): Texture {
  const r = emptyRaster(4, 4);
  const ink = PAL['ink'] as RGB;
  for (let y = 0; y < 4; y++) {
    for (let x = 0; x < 4; x++) {
      const inner = x >= 1 && x <= 2 && y >= 1 && y <= 2;
      const c = inner ? ([255, 255, 255] as RGB) : ink;
      const o = (y * 4 + x) * 4;
      r.rgba[o] = c[0];
      r.rgba[o + 1] = c[1];
      r.rgba[o + 2] = c[2];
      r.rgba[o + 3] = inner ? 255 : 210;
    }
  }
  const source = new BufferImageSource({
    resource: r.rgba,
    width: 4,
    height: 4,
    format: 'rgba8unorm',
    alphaMode: 'no-premultiply-alpha',
    scaleMode: 'nearest',
    autoGenerateMipmaps: false,
    antialias: false,
  });
  return new Texture({ source });
}
