// Data map: a plain cartographic picture of the explored world, drawn over
// the scene (which still handles the camera, clicks and tooltips). Land is
// tinted by elevation and shaded by relief, water by depth, vegetation by
// how rich it is; unexplored ground is dark. Agents are dots with their
// numbers; a kilometre grid is labelled from the start point. Nothing here
// is decorative: every colour is a value of the world.

import { MARK_INJURED, MARK_SICK, NO_PLANT, WATER_FROZEN, type WorldInfo } from '../api';
import { BLOCK_N, BLOCKS, CHUNK_N, chunkOf, COARSE_BLOCK_BYTES, COARSE_WATER_FULL } from '../mapapi';
import type { SceneView } from '../scene/view';
import { store } from '../state';
import type { WorldData } from '../worlddata';

type RGB = [number, number, number];

/** Hypsometric tints (m → colour), muted. */
const HYPSO: Array<[number, RGB]> = [
  [-50, [86, 104, 92]],
  [0, [104, 122, 98]],
  [200, [122, 134, 100]],
  [600, [146, 146, 108]],
  [1200, [158, 144, 116]],
  [2000, [160, 148, 136]],
  [3500, [196, 194, 190]],
];
const UNSEEN: RGB = [24, 27, 30];
const LOADING: RGB = [36, 40, 44];
const WATER_SHALLOW: RGB = [92, 132, 160];
const WATER_DEEP: RGB = [40, 72, 108];
const ICE: RGB = [196, 214, 226];
const VEG: RGB = [70, 104, 62];

function lerp(a: RGB, b: RGB, t: number): RGB {
  return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
}

function hypso(m: number): RGB {
  const first = HYPSO[0];
  if (!first || m <= first[0]) return first ? first[1] : [0, 0, 0];
  for (let i = 1; i < HYPSO.length; i++) {
    const a = HYPSO[i - 1];
    const b = HYPSO[i];
    if (a && b && m <= b[0]) return lerp(a[1], b[1], (m - a[0]) / (b[0] - a[0]));
  }
  return HYPSO[HYPSO.length - 1]?.[1] ?? [0, 0, 0];
}

const GRID_KM = [0.25, 0.5, 1, 2, 5, 10, 20, 50, 100, 200, 500];

export class DataMap {
  private readonly ctx: CanvasRenderingContext2D;
  private readonly img = document.createElement('canvas');
  private readonly imgCtx: CanvasRenderingContext2D;
  private on = false;
  private queued = false;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly view: SceneView,
    private readonly data: WorldData,
    private readonly world: WorldInfo,
  ) {
    const c = canvas.getContext('2d');
    const ic = this.img.getContext('2d');
    if (!c || !ic) throw new Error('2D canvas is not available');
    this.ctx = c;
    this.imgCtx = ic;
    const again = (): void => this.queue();
    view.onCameraChange(again);
    store.on('frame', again);
    store.on('select', again);
    data.on('chunk', again);
    data.on('live', again);
    data.on('discovered', again);
    data.on('coarse', again);
    data.on('reveal', again);
    new ResizeObserver(again).observe(canvas);
  }

  setOn(on: boolean): void {
    this.on = on;
    this.canvas.hidden = !on;
    this.queue();
  }

  private queue(): void {
    if (!this.on || this.queued) return;
    this.queued = true;
    requestAnimationFrame(() => {
      this.queued = false;
      this.draw();
    });
  }

  private draw(): void {
    const cv = this.canvas;
    const dpr = window.devicePixelRatio || 1;
    const w = cv.clientWidth;
    const h = cv.clientHeight;
    if (w === 0 || h === 0) return;
    if (cv.width !== Math.round(w * dpr) || cv.height !== Math.round(h * dpr)) {
      cv.width = Math.round(w * dpr);
      cv.height = Math.round(h * dpr);
    }
    const ctx = this.ctx;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = `rgb(${UNSEEN.join(',')})`;
    ctx.fillRect(0, 0, w, h);
    const r = this.view.viewCells();
    const s = this.view.cellPx;
    // Coarse blocks when a cell is under a pixel: the cells are not loaded then.
    const unit = s < 1.5 ? BLOCK_N : 1;
    const x0 = Math.floor(r.x / unit) * unit;
    const y0 = Math.floor(r.y / unit) * unit;
    const nx = Math.ceil((r.x + r.w - x0) / unit) + 1;
    const ny = Math.ceil((r.y + r.h - y0) / unit) + 1;
    if (nx <= 0 || ny <= 0 || nx * ny > 4_000_000) return;
    this.img.width = nx;
    this.img.height = ny;
    const id = this.imgCtx.createImageData(nx, ny);
    const px = id.data;
    for (let j = 0; j < ny; j++) {
      for (let i = 0; i < nx; i++) {
        const c = unit === 1 ? this.cellColour(x0 + i, y0 + j) : this.blockColour(x0 + i * unit, y0 + j * unit);
        const o = (j * nx + i) * 4;
        px[o] = c[0];
        px[o + 1] = c[1];
        px[o + 2] = c[2];
        px[o + 3] = 255;
      }
    }
    this.imgCtx.putImageData(id, 0, 0);
    const origin = this.screen(x0, y0);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(this.img, origin.x, origin.y, nx * unit * s, ny * unit * s);
    this.drawGrid(w, h, s);
    this.drawAgents(s);
  }

  /** Screen point of a cell's north-west corner. */
  private screen(x: number, y: number): { x: number; y: number } {
    const c = this.view.camera.screenOf(x, y);
    const s = this.view.cellPx;
    return { x: c.x - s / 2, y: c.y - s / 2 };
  }

  private cellColour(x: number, y: number): RGB {
    if (!this.data.seenAt(x, y)) return UNSEEN;
    const c = this.data.cell(x, y);
    if (!c) return LOADING;
    const cx = chunkOf(x);
    const cy = chunkOf(y);
    const st = this.data.static(cx, cy);
    const i = (y - cy * CHUNK_N) * CHUNK_N + (x - cx * CHUNK_N);
    const shade = st ? (st.hillshade[i] ?? 128) : 128;
    const depth = c.depth ?? c.basin;
    if (depth > 0) {
      if (c.flags & WATER_FROZEN) return ICE;
      return lerp(WATER_SHALLOW, WATER_DEEP, Math.min(1, depth / 60));
    }
    let col = hypso(c.elevation / 10);
    if (c.species !== NO_PLANT && st) {
      const rich = (st.richness[i] ?? 0) / 255;
      col = lerp(col, VEG, 0.25 + 0.45 * rich);
    }
    // Relief: hillshade 0..255 with 128 for flat ground.
    const k = 0.72 + (shade / 255) * 0.56;
    return [Math.min(255, col[0] * k), Math.min(255, col[1] * k), Math.min(255, col[2] * k)];
  }

  private blockColour(x: number, y: number): RGB {
    const cx = chunkOf(x);
    const cy = chunkOf(y);
    const co = this.data.coarseOf(cx, cy);
    if (!co || !co.blocks) return UNSEEN;
    const bx = Math.floor((x - cx * CHUNK_N) / BLOCK_N);
    const by = Math.floor((y - cy * CHUNK_N) / BLOCK_N);
    const o = (by * BLOCKS + bx) * COARSE_BLOCK_BYTES;
    const b = co.blocks;
    const elev = ((b[o + 1] ?? 0) << 8) | (b[o] ?? 0);
    const m = elev >= 0x8000 ? elev - 0x10000 : elev;
    const water = (b[o + 2] ?? 0) / COARSE_WATER_FULL;
    let col = hypso(m);
    if ((b[o + 3] ?? 255) !== 255) col = lerp(col, VEG, 0.4);
    if (water > 0) col = lerp(col, WATER_SHALLOW, Math.min(1, water * 1.5));
    if (!this.data.seenAt(x + 4, y + 4)) col = lerp(col, UNSEEN, 0.55);
    return col;
  }

  private drawGrid(w: number, h: number, s: number): void {
    const ctx = this.ctx;
    const cellM = this.world.map.cell_m;
    const pxPerKm = (s * 1000) / cellM;
    let km = GRID_KM[GRID_KM.length - 1] ?? 500;
    for (const v of GRID_KM) {
      if (v * pxPerKm >= 110) {
        km = v;
        break;
      }
    }
    const stepCells = (km * 1000) / cellM;
    const start = this.data.start;
    const r = this.view.viewCells();
    ctx.lineWidth = 1;
    ctx.strokeStyle = 'rgba(255,255,255,0.10)';
    ctx.fillStyle = 'rgba(230,232,234,0.55)';
    ctx.font = '10.5px ui-monospace, Consolas, monospace';
    const label = (v: number, axis: 'x' | 'y'): string => {
      const k = Math.round(v * km * 100) / 100;
      if (k === 0) return '0';
      return axis === 'x' ? `${Math.abs(k)} km ${k > 0 ? 'E' : 'W'}` : `${Math.abs(k)} km ${k > 0 ? 'S' : 'N'}`;
    };
    const i0 = Math.floor((r.x - start.x) / stepCells);
    const i1 = Math.ceil((r.x + r.w - start.x) / stepCells);
    ctx.beginPath();
    for (let i = i0; i <= i1; i++) {
      const sx = Math.round(this.screen(start.x + i * stepCells, 0).x) + 0.5;
      ctx.moveTo(sx, 0);
      ctx.lineTo(sx, h);
    }
    const j0 = Math.floor((r.y - start.y) / stepCells);
    const j1 = Math.ceil((r.y + r.h - start.y) / stepCells);
    for (let j = j0; j <= j1; j++) {
      const sy = Math.round(this.screen(0, start.y + j * stepCells).y) + 0.5;
      ctx.moveTo(0, sy);
      ctx.lineTo(w, sy);
    }
    ctx.stroke();
    ctx.textBaseline = 'bottom';
    for (let i = i0; i <= i1; i++) {
      const sx = this.screen(start.x + i * stepCells, 0).x;
      ctx.fillText(label(i, 'x'), sx + 3, h - 30);
    }
    ctx.textBaseline = 'top';
    for (let j = j0; j <= j1; j++) {
      const sy = this.screen(0, start.y + j * stepCells).y;
      ctx.fillText(label(j, 'y'), 6, sy + 3);
    }
    // The start point.
    const st = this.view.camera.screenOf(start.x, start.y);
    ctx.strokeStyle = 'rgba(255,255,255,0.5)';
    ctx.beginPath();
    ctx.moveTo(st.x - 6, st.y);
    ctx.lineTo(st.x + 6, st.y);
    ctx.moveTo(st.x, st.y - 6);
    ctx.lineTo(st.x, st.y + 6);
    ctx.stroke();
  }

  private drawAgents(s: number): void {
    const f = store.frame;
    if (!f) return;
    const ctx = this.ctx;
    const labels = s >= 3 || f.agents.length <= 150;
    ctx.font = '600 11px ui-monospace, Consolas, monospace';
    ctx.textBaseline = 'middle';
    const sel = store.selected;
    let selected: { x: number; y: number; label: string } | null = null;
    // Labels that do not fit beside their dot are left out (the register has them all).
    const taken: Array<[number, number, number, number]> = [];
    const free = (x: number, y: number, w: number, h: number): boolean => !taken.some(([a, b, c, d]) => x < a + c && a < x + w && y < b + d && b < y + h);
    const shown = f.agents.filter((a) => a.carried_by === null || a.carried_by === undefined);
    for (const a of shown) {
      const p = this.view.camera.screenOf(a.x, a.y);
      const ill = (a.marks & (MARK_SICK | MARK_INJURED)) !== 0;
      const r = a.stage === 'infant' || a.stage === 'child' ? 3.2 : 4.4;
      // Shape by sex, as everywhere on the page: female a circle, male a square.
      ctx.beginPath();
      if (a.sex === 'female') ctx.arc(p.x, p.y, r, 0, Math.PI * 2);
      else ctx.rect(p.x - r * 0.9, p.y - r * 0.9, r * 1.8, r * 1.8);
      ctx.fillStyle = a.asleep ? '#7d858d' : a.need ? '#f2b33d' : '#e8ecef';
      ctx.fill();
      ctx.lineWidth = ill ? 2 : 1;
      ctx.strokeStyle = ill ? '#ff5c7a' : 'rgba(0,0,0,0.8)';
      ctx.stroke();
      taken.push([p.x - r, p.y - r, 2 * r, 2 * r]);
    }
    for (const a of shown) {
      const p = this.view.camera.screenOf(a.x, a.y);
      const label = a.carrying !== null && a.carrying !== undefined ? `A${a.id}+A${a.carrying}` : `A${a.id}`;
      if (a.id === sel) {
        selected = { x: p.x, y: p.y, label };
        continue;
      }
      if (!labels) continue;
      const w = ctx.measureText(label).width;
      if (!free(p.x + 6, p.y - 6, w, 12)) continue;
      taken.push([p.x + 6, p.y - 6, w, 12]);
      ctx.fillStyle = 'rgba(0,0,0,0.6)';
      ctx.fillText(label, p.x + 7, p.y + 1);
      ctx.fillStyle = 'rgba(236,238,240,0.92)';
      ctx.fillText(label, p.x + 6, p.y);
    }
    if (selected) {
      ctx.beginPath();
      ctx.arc(selected.x, selected.y, 9, 0, Math.PI * 2);
      ctx.lineWidth = 2;
      ctx.strokeStyle = '#6aa8d8';
      ctx.stroke();
      const tw = ctx.measureText(selected.label).width;
      ctx.fillStyle = '#6aa8d8';
      ctx.fillRect(selected.x + 11, selected.y - 8, tw + 8, 16);
      ctx.fillStyle = '#08121b';
      ctx.fillText(selected.label, selected.x + 15, selected.y);
    }
  }
}
