// Камера сцены: сколько пикселей экрана приходится на клетку и где лежит
// левый верхний угол мира. Приближение идёт целыми ступенями, положение
// округляется до целого пикселя — иначе пиксельная картинка «плывёт».
//
// Этим же пользуется мини-карта: центр на клетку, прямоугольник видимого,
// ступени приближения и оповещение о каждом изменении.

import { CELL } from './cells';

/** Пикселей обзорной картинки на клетку. */
export const OVERVIEW_PX = 2;
/** Обзорные ступени (вся земля целиком) и подробные (1×–5× рисунка). */
export const OVERVIEW_STEPS = [2, 3, 4, 6, 8];
export const DETAIL_STEPS = [16, 32, 48, 64, 80];
export const ZOOM_STEPS = [...OVERVIEW_STEPS, ...DETAIL_STEPS];

/** Видимый кусок мира в клетках. */
export interface ViewRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export class Camera {
  /** Пикселей экрана на клетку (всегда одна из ступеней ZOOM_STEPS). */
  s = DETAIL_STEPS[0] as number;
  /** Где на экране левый верхний угол мира, целые пиксели. */
  x = 0;
  y = 0;
  viewW = 1;
  viewH = 1;
  worldW = 1;
  worldH = 1;
  private readonly handlers = new Set<() => void>();

  onChange(fn: () => void): () => void {
    this.handlers.add(fn);
    return () => this.handlers.delete(fn);
  }

  private changed(): void {
    for (const fn of this.handlers) fn();
  }

  setViewport(w: number, h: number): void {
    this.viewW = Math.max(1, w);
    this.viewH = Math.max(1, h);
    this.changed();
  }

  setWorld(w: number, h: number): void {
    this.worldW = Math.max(1, w);
    this.worldH = Math.max(1, h);
  }

  /** Издали мир показывается обзорной картинкой, а не рисунками. */
  get overview(): boolean {
    return this.s < (DETAIL_STEPS[0] ?? 16);
  }

  /** Во сколько раз увеличен пиксель рисунка (целое число). */
  get pixelScale(): number {
    return this.overview ? this.s / OVERVIEW_PX : this.s / CELL;
  }

  /** Ближайшая ступень не больше s (а если таких нет — самая мелкая). */
  static snap(s: number): number {
    let best = ZOOM_STEPS[0] as number;
    for (const step of ZOOM_STEPS) if (step <= s + 1e-6) best = step;
    return best;
  }

  place(s: number, x: number, y: number): void {
    this.s = s;
    this.x = Math.round(x);
    this.y = Math.round(y);
    this.changed();
  }

  moveBy(dx: number, dy: number): void {
    this.place(this.s, this.x + dx, this.y + dy);
  }

  /** Приближение на несколько ступеней вокруг точки экрана. */
  zoomBy(steps: number, px?: number, py?: number): void {
    const at = ZOOM_STEPS.indexOf(this.s);
    const i = Math.max(0, Math.min(ZOOM_STEPS.length - 1, (at < 0 ? 0 : at) + steps));
    this.setScale(ZOOM_STEPS[i] ?? this.s, px, py);
  }

  /** Ставит ступень приближения, оставляя точку экрана на том же месте мира. */
  setScale(s: number, px?: number, py?: number): void {
    if (s === this.s) return;
    const ax = px ?? this.viewW / 2;
    const ay = py ?? this.viewH / 2;
    const k = s / this.s;
    this.place(s, ax - (ax - this.x) * k, ay - (ay - this.y) * k);
  }

  get zoomIndex(): number {
    return Math.max(0, ZOOM_STEPS.indexOf(this.s));
  }

  /** Клетка под точкой экрана (может оказаться за краем мира). */
  cellAt(px: number, py: number): { x: number; y: number } {
    return { x: Math.floor((px - this.x) / this.s), y: Math.floor((py - this.y) / this.s) };
  }

  /** Точка экрана для середины клетки. */
  screenOf(cellX: number, cellY: number): { x: number; y: number } {
    return { x: this.x + (cellX + 0.5) * this.s, y: this.y + (cellY + 0.5) * this.s };
  }

  /** Что сейчас видно, в клетках. */
  rect(): ViewRect {
    const x0 = (0 - this.x) / this.s;
    const y0 = (0 - this.y) / this.s;
    return { x: x0, y: y0, w: this.viewW / this.s, h: this.viewH / this.s };
  }

  /** Ставит клетку в середину окна; scale — желаемая ступень. */
  centreOn(cellX: number, cellY: number, scale?: number): void {
    const s = scale === undefined ? this.s : Camera.snap(scale);
    this.place(s, this.viewW / 2 - (cellX + 0.5) * s, this.viewH / 2 - (cellY + 0.5) * s);
  }

  /** Самая крупная ступень, при которой прямоугольник клеток влезает в окно. */
  stepFor(wCells: number, hCells: number, padPx = 0): number {
    const fitW = (this.viewW - padPx * 2) / Math.max(1, wCells);
    const fitH = (this.viewH - padPx * 2) / Math.max(1, hCells);
    return Camera.snap(Math.min(fitW, fitH));
  }
}
