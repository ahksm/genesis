// Камера сцены: сколько пикселей экрана приходится на клетку и где лежит
// левый верхний угол мира. Приближение идёт целыми ступенями, положение
// встаёт на целый пиксель рисунка — иначе пиксельная картинка «плывёт» (и
// сцену нельзя было бы рисовать в размере рисунка, см. `artDevice`).
//
// Считаем в пикселях УСТРОЙСТВА: при масштабе Windows 125 % или 150 % пиксель
// рисунка должен занимать целое число точек экрана, иначе пиксели выходят
// разной ширины. Наружу камера отдаёт размеры в пикселях страницы (CSS):
// они бывают дробными, но всегда кратны одной точке экрана.
//
// Этим же пользуется мини-карта: центр на клетку, прямоугольник видимого,
// ступени приближения и оповещение о каждом изменении.
//
// У мира нет края. Камеру держат границы открытой местности (`setBounds`:
// открытые куски и ещё один кусок вокруг), а когда туман снят, границ нет.
// Ниже обзорных ступеней (2 точки на участок и больше) есть три дальние:
// 1, 1/2 и 1/4 точки на участок — там мир показан грубой картой.

import { CELL } from './cells';

/** Пикселей обзорной картинки на клетку. */
export const OVERVIEW_PX = 2;
/** Обзорные ступени при масштабе экрана 100 %: точек на клетку. */
const OVERVIEW_BASE = [2, 3, 4, 6, 8];
/** Дальние ступени при масштабе экрана 100 %: точек на участок. Дальше 1/4 камера не отходит. */
const FAR_BASE = [0.25, 0.5, 1];
/** Сколько раз можно увеличить рисунок при масштабе экрана 100 %. */
const DETAIL_MAX = 5;

/** Видимый кусок мира в клетках. */
export interface ViewRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

interface Step {
  /** Точек экрана на клетку. */
  dev: number;
  overview: boolean;
  /** Дальняя ступень: мир показан грубой картой (она тоже обзорная). */
  far: boolean;
}

/** Границы для камеры в участках: x1, y1 — уже за краем. */
export interface CameraBounds {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

function stepsFor(dpr: number): Step[] {
  // На плотных экранах самый мелкий пиксель рисунка — две точки и больше:
  // иначе рисунок вышел бы вдвое мельче, чем на обычном экране.
  const unit = Math.max(1, Math.round(dpr));
  const out: Step[] = FAR_BASE.map((v) => ({ dev: v * unit, overview: true, far: true }));
  for (const v of OVERVIEW_BASE) out.push({ dev: v * unit, overview: true, far: false });
  const top = Math.max(unit, Math.ceil(DETAIL_MAX * dpr - 0.01));
  for (let m = unit; m <= top; m++) out.push({ dev: CELL * m, overview: false, far: false });
  return out;
}

export class Camera {
  /** Пикселей страницы на клетку (всегда одна из ступеней). */
  s = CELL;
  /** Где на странице левый верхний угол мира; кратно пикселю рисунка (а на дробной обзорной ступени — точке экрана). */
  x = 0;
  y = 0;
  viewW = 1;
  viewH = 1;
  /** Куда камере можно: открытая местность с запасом в кусок; null — границ нет (туман снят). */
  bounds: CameraBounds | null = null;
  /** Точек экрана в пикселе страницы. */
  dpr = 1;
  /**
   * На сколько пикселей мир можно увести вниз от верхнего края окна: там
   * лежат переключатели слоёв, и клетки под ними иначе было бы не достать.
   */
  marginTop = 0;
  private steps: Step[] = stepsFor(1);
  private index = FAR_BASE.length + OVERVIEW_BASE.length;
  private readonly handlers = new Set<() => void>();

  onChange(fn: () => void): () => void {
    this.handlers.add(fn);
    return () => this.handlers.delete(fn);
  }

  private changed(): void {
    for (const fn of this.handlers) fn();
  }

  /** Масштаб экрана сменился: ступени пересчитываются, середина остаётся. */
  setDpr(dpr: number): void {
    const d = dpr > 0 ? dpr : 1;
    if (d === this.dpr) return;
    const cx = (this.viewW / 2 - this.x) / this.s;
    const cy = (this.viewH / 2 - this.y) / this.s;
    const wasOverview = this.overview;
    const wasFar = this.far;
    const want = this.s;
    this.dpr = d;
    this.steps = stepsFor(d);
    // Ближайшая по размеру ступень того же рода (обзор остаётся обзором).
    let best = 0;
    let bestD = Infinity;
    this.steps.forEach((st, i) => {
      if (st.overview !== wasOverview || st.far !== wasFar) return;
      const diff = Math.abs(st.dev / d - want);
      if (diff < bestD) {
        bestD = diff;
        best = i;
      }
    });
    this.index = best;
    const s = this.sizeOf(best);
    this.place(s, this.viewW / 2 - cx * s, this.viewH / 2 - cy * s);
  }

  setViewport(w: number, h: number): void {
    this.viewW = Math.max(1, w);
    this.viewH = Math.max(1, h);
    const before = `${this.s}|${this.x}|${this.y}`;
    this.place(this.s, this.x, this.y, this.y > 0);
    // Окно другого размера — это тоже изменение вида, даже если мир не сдвинулся.
    if (before === `${this.s}|${this.x}|${this.y}`) this.changed();
  }

  /** Границы открытой местности сменились: камера остаётся на месте, если она внутри них. */
  setBounds(b: CameraBounds | null): void {
    const was = this.bounds;
    if (was === b || (was && b && was.x0 === b.x0 && was.y0 === b.y0 && was.x1 === b.x1 && was.y1 === b.y1)) return;
    this.bounds = b;
    const before = `${this.x}|${this.y}`;
    this.place(this.s, this.x, this.y, true);
    // Мини-карте и кнопкам границы тоже важны, даже если камера не сдвинулась.
    if (before === `${this.x}|${this.y}`) this.changed();
  }

  private sizeOf(index: number): number {
    return (this.steps[index]?.dev ?? CELL) / this.dpr;
  }

  private indexOf(s: number): number {
    let best = 0;
    let bestD = Infinity;
    this.steps.forEach((st, i) => {
      const diff = Math.abs(st.dev / this.dpr - s);
      if (diff < bestD) {
        bestD = diff;
        best = i;
      }
    });
    return best;
  }

  /** Издали мир показывается обзорной картинкой, а не рисунками. */
  get overview(): boolean {
    return this.steps[this.index]?.overview ?? false;
  }

  /** Дальняя ступень: вместо обзорной картинки — грубая карта, слои участков выключены. */
  get far(): boolean {
    return this.steps[this.index]?.far ?? false;
  }

  /** Во сколько раз увеличен пиксель рисунка, в пикселях страницы. */
  get pixelScale(): number {
    return this.overview ? this.s / OVERVIEW_PX : this.s / CELL;
  }

  /** Точек экрана в пикселе рисунка на ступени (на обзорной ступени «три точки на клетку» — дробное число). */
  private artOf(index: number): number {
    const st = this.steps[index];
    return st ? st.dev / (st.overview ? OVERVIEW_PX : CELL) : 1;
  }

  /**
   * Сколько точек экрана в пикселе рисунка, если их целое число; иначе 0.
   * При целом числе сцена рисует мир в размере рисунка (холст во столько раз
   * меньше окна), а браузер растягивает его целыми пикселями: закрашивать
   * приходится в k² раз меньше точек.
   */
  get artDevice(): number {
    const a = this.artOf(this.index);
    return Number.isInteger(a) && a >= 1 ? a : 0;
  }

  /** Шаг, на который встаёт мир, в пикселях страницы: пиксель рисунка, а если он не из целых точек — одна точка экрана. */
  private gridOf(index: number): number {
    const a = this.artOf(index);
    return (Number.isInteger(a) && a >= 1 ? a : 1) / this.dpr;
  }

  /** Ступень числом для разметки и проверок: точек экрана на клетку. */
  get nominal(): number {
    return this.steps[this.index]?.dev ?? CELL;
  }

  /** Самая мелкая подробная ступень: на ней фигурки совсем малы. */
  get farDetail(): boolean {
    return !this.overview && this.s < CELL * 1.5;
  }

  /** Ближайшая ступень не больше s (а если таких нет — самая мелкая). */
  snap(s: number): number {
    let best = this.sizeOf(0);
    for (let i = 0; i < this.steps.length; i++) {
      const v = this.sizeOf(i);
      if (v <= s + 1e-6) best = v;
    }
    return best;
  }

  /** Подробная ступень, ближайшая к увеличению рисунка в `times` раз. */
  detail(times: number): number {
    let best = CELL;
    let bestD = Infinity;
    for (let i = 0; i < this.steps.length; i++) {
      if (this.steps[i]?.overview) continue;
      const v = this.sizeOf(i);
      const diff = Math.abs(v - CELL * times);
      if (diff < bestD - 1e-6) {
        bestD = diff;
        best = v;
      }
    }
    return best;
  }

  /**
   * Ставит мир. Окно не уходит за границы открытой местности: если она больше
   * окна, за границей ничего не видно, если меньше — она целиком остаётся
   * внутри. Без границ (туман снят) камера свободна. `soft` — карту двигает
   * рука: тогда мир можно увести вниз на полоску под переключателями слоёв
   * (иначе участки под ними было бы не достать).
   */
  place(s: number, x: number, y: number, soft = false): void {
    this.index = this.indexOf(s);
    const size = this.sizeOf(this.index);
    const top = soft && !this.overview ? this.marginTop : 0;
    // Мир встаёт на целый пиксель рисунка и при этом не выходит за границы:
    // если ближайший шаг за границей, берётся соседний внутри неё.
    const u = this.gridOf(this.index);
    const settle = (v: number, lo: number, hi: number): number => {
      if (lo > hi) return Math.round((lo + hi) / 2 / u) * u;
      let r = Math.round(Math.min(hi, Math.max(lo, v)) / u) * u;
      if (r < lo - 1e-6) r = Math.ceil((lo - 1e-6) / u) * u;
      if (r > hi + 1e-6) r = Math.floor((hi + 1e-6) / u) * u;
      return r;
    };
    const b = this.bounds;
    let nx: number;
    let ny: number;
    if (!b) {
      nx = Math.round(x / u) * u;
      ny = Math.round(y / u) * u;
    } else {
      const ww = (b.x1 - b.x0) * size;
      const wh = (b.y1 - b.y0) * size;
      // Положение мира, при котором левый (верхний) край границ стоит у края окна, и то же для правого (нижнего).
      const left = -b.x0 * size;
      const right = this.viewW - b.x1 * size;
      const up = -b.y0 * size;
      const down = this.viewH - b.y1 * size;
      nx = ww >= this.viewW ? settle(x, right, left) : settle(x, left, right);
      ny = wh >= this.viewH ? settle(y, down, up + top) : settle(y, up, down);
    }
    if (size === this.s && nx === this.x && ny === this.y) return;
    this.s = size;
    this.x = nx;
    this.y = ny;
    this.changed();
  }

  /** Сдвиг рукой (мышь, клавиши). */
  moveBy(dx: number, dy: number): void {
    this.place(this.s, this.x + dx, this.y + dy, true);
  }

  /** Приближение на несколько ступеней вокруг точки экрана. */
  zoomBy(steps: number, px?: number, py?: number): void {
    const i = Math.max(0, Math.min(this.steps.length - 1, this.index + steps));
    this.setScale(this.sizeOf(i), px, py);
  }

  /** Ставит ступень приближения, оставляя точку экрана на том же месте мира. */
  setScale(s: number, px?: number, py?: number): void {
    if (s === this.s) return;
    const ax = px ?? this.viewW / 2;
    const ay = py ?? this.viewH / 2;
    const k = s / this.s;
    this.place(s, ax - (ax - this.x) * k, ay - (ay - this.y) * k, this.y > 0);
  }

  get zoomIndex(): number {
    return this.index;
  }

  get canZoomIn(): boolean {
    return this.index < this.steps.length - 1;
  }

  get canZoomOut(): boolean {
    return this.index > 0;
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

  /** Вся ли открытая местность сейчас на виду (тогда мини-карта ни к чему). Без границ — никогда. */
  get seesAll(): boolean {
    const b = this.bounds;
    if (!b) return false;
    return this.x + b.x0 * this.s >= -0.5 && this.y + b.y0 * this.s >= -0.5 && this.x + b.x1 * this.s <= this.viewW + 0.5 && this.y + b.y1 * this.s <= this.viewH + 0.5;
  }

  /** Ставит клетку в середину окна; scale — желаемая ступень. */
  centreOn(cellX: number, cellY: number, scale?: number): void {
    const s = scale === undefined ? this.s : this.snap(scale);
    this.place(s, this.viewW / 2 - (cellX + 0.5) * s, this.viewH / 2 - (cellY + 0.5) * s);
  }

  /** Самая крупная ступень, при которой прямоугольник клеток влезает в окно. */
  stepFor(wCells: number, hCells: number, padPx = 0): number {
    const fitW = (this.viewW - padPx * 2) / Math.max(1, wCells);
    const fitH = (this.viewH - padPx * 2) / Math.max(1, hCells);
    return this.snap(Math.min(fitW, fitH));
  }
}
