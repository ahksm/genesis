// Маленькие графики по дням в SVG без сторонних библиотек: ось времени по
// месяцам, ось значений, линии, стопки, полосы, значки; перекрестие с
// подсказкой (общее для всех графиков вкладки), клавиатура, вид таблицей.

import type { WorldCalendar } from './calendar';
import { MONTH_SHORT, MONTH_SHORT_OF } from './calendar';
import { clear, el } from './dom';
import { markAttrs, markPath, markStroked, VIZ, type MarkShape } from './palette';

const NS = 'http://www.w3.org/2000/svg';

export function svg<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number> = {}): SVGElementTagNameMap[K] {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  return e;
}

export interface LegendItem {
  name: string;
  colour: string;
  kind: 'area' | 'line' | 'band' | 'mark';
  shape?: MarkShape;
  /** Линия на графике пунктирная: ключ тоже пунктир. */
  dash?: boolean;
  /** Полоса на графике заштрихована: ключ тоже. */
  hatch?: boolean;
}

export interface TipRow {
  colour?: string;
  kind?: 'line' | 'area' | 'mark';
  shape?: MarkShape;
  dash?: boolean;
  value: string;
  label: string;
}

/** Дни, общие для всех графиков: календарный день и дата словами. */
export interface Days {
  day: number[];
  dateText: string[];
}

export interface DrawCtx {
  plot: SVGGElement;
  strip: SVGGElement | null;
  /** Индекс дня → x, пикселей. */
  x(i: number): number;
  y(v: number): number;
  i0: number;
  i1: number;
  left: number;
  top: number;
  width: number;
  height: number;
  stripTop: number;
  stripHeight: number;
}

export interface ChartSpec {
  title: string;
  subtitle: string;
  height: number;
  legend?: LegendItem[];
  /** Полоса под графиком (смерти, дождь), пикселей. */
  strip?: number;
  stripLabel?: string;
  domain(i0: number, i1: number): [number, number];
  yFormat(v: number): string;
  draw(ctx: DrawCtx): void;
  tooltip(i: number): TipRow[];
  /** Заголовок подсказки вместо даты дня (например, месяц). */
  tipTitle?(i: number): string;
  table: {
    columns: string[];
    row(i: number): string[];
    /** Какие дни периода — строками таблицы (по умолчанию все); новые сверху. */
    rows?(i0: number, i1: number): number[];
    /** Подпись строки вместо даты дня, и заголовок этого столбца. */
    label?(i: number): string;
    labelTitle?: string;
  };
}

/** Где сейчас перекрестие: один день на все графики вкладки. */
export class HoverBus {
  private listeners = new Set<(i: number | null, owner: TimeChart | null) => void>();
  index: number | null = null;
  owner: TimeChart | null = null;

  on(fn: (i: number | null, owner: TimeChart | null) => void): void {
    this.listeners.add(fn);
  }

  set(i: number | null, owner: TimeChart | null): void {
    if (i === this.index && owner === this.owner) return;
    this.index = i;
    this.owner = owner;
    for (const fn of this.listeners) fn(i, owner);
  }
}

/** Сколько делений на оси значений у графика высотой plotH; верх оси (niceMax) считают с тем же числом. */
export function tickCount(plotH: number): number {
  return plotH >= 150 ? 4 : 3;
}

/** Шаг делений 1, 2, 5 × 10^k, не меньше raw. */
function niceStep(raw: number): number {
  const p = Math.pow(10, Math.floor(Math.log10(raw)));
  const m = raw / p;
  return (m <= 1 ? 1 : m <= 2 ? 2 : m <= 5 ? 5 : 10) * p;
}

/** Красивые деления: 1, 2, 5 × 10^k. */
export function niceTicks(lo: number, hi: number, count: number): number[] {
  if (!(hi > lo)) return [lo];
  const step = niceStep((hi - lo) / Math.max(1, count));
  const out: number[] = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-6; v += step) out.push(Math.abs(v) < step * 1e-6 ? 0 : v);
  return out;
}

/**
 * Верх оси: первое деление (шаг 1, 2, 5 × 10^k) не ниже max; floor — наименьший верх.
 * count — как у делений графика (tickCount), иначе верх может остаться без подписи.
 */
export function niceMax(max: number, floor = 1, count = 4): number {
  const m = Math.max(floor, max);
  const step = niceStep(m / count);
  return Math.ceil(m / step - 1e-9) * step;
}

/** Полуширина отметки дня, когда в периоде всего один день: путь из одной точки не виден. */
export const SINGLE_DAY_PX = 5;

const MARGIN = { left: 50, right: 14, top: 10, axis: 34 };

export class TimeChart {
  readonly root: HTMLElement;
  private readonly spec: ChartSpec;
  private readonly cal: WorldCalendar;
  private readonly bus: HoverBus;
  private readonly wrap: HTMLElement;
  private readonly tip: HTMLElement;
  private readonly tableWrap: HTMLElement;
  private readonly tableBtn: HTMLButtonElement;
  private svgEl: SVGSVGElement | null = null;
  private cross: SVGLineElement | null = null;
  private days: Days = { day: [], dateText: [] };
  private i0 = 0;
  private i1 = -1;
  private ctx: DrawCtx | null = null;
  private tableOn = false;
  private lastWidth = 0;

  constructor(spec: ChartSpec, cal: WorldCalendar, bus: HoverBus) {
    this.spec = spec;
    this.cal = cal;
    this.bus = bus;
    this.tableBtn = el('button', { class: 'btn btn-small btn-table', text: 'Таблица', attrs: { type: 'button', 'aria-pressed': 'false' } });
    this.tableBtn.addEventListener('click', () => this.toggleTable());
    const head = el(
      'div',
      { class: 'chart-head' },
      el('div', { class: 'chart-titles' }, el('h3', { class: 'chart-title', text: spec.title }), el('p', { class: 'chart-sub', text: spec.subtitle })),
      this.tableBtn,
    );
    const legend = el('div', { class: 'chart-legend' });
    for (const item of spec.legend ?? []) legend.append(legendKey(item));
    this.wrap = el('div', { class: 'chart-plot', attrs: { tabindex: '0', role: 'img', 'aria-label': `${spec.title}. Стрелки влево и вправо — по дням.` } });
    this.tip = el('div', { class: 'chart-tip', hidden: true });
    this.wrap.append(this.tip);
    this.tableWrap = el('div', { class: 'chart-table', hidden: true });
    this.root = el('figure', { class: 'chart' }, head, (spec.legend?.length ?? 0) > 1 ? legend : null, this.wrap, this.tableWrap);
    this.bindInput();
    bus.on((i, owner) => this.showHover(i, owner === this));
    new ResizeObserver(() => {
      const w = this.wrap.clientWidth;
      if (w > 0 && Math.abs(w - this.lastWidth) >= 1) this.render();
    }).observe(this.wrap);
  }

  setData(days: Days, i0: number, i1: number): void {
    this.days = days;
    this.i0 = i0;
    this.i1 = i1;
    this.render();
    if (this.tableOn) this.renderTable();
  }

  private toggleTable(): void {
    this.tableOn = !this.tableOn;
    this.tableBtn.setAttribute('aria-pressed', String(this.tableOn));
    this.tableBtn.textContent = this.tableOn ? 'График' : 'Таблица';
    this.tableWrap.hidden = !this.tableOn;
    this.wrap.hidden = this.tableOn;
    if (this.tableOn) this.renderTable();
    else this.render();
  }

  private renderTable(): void {
    const box = this.tableWrap;
    clear(box);
    const t = this.spec.table;
    const table = el('table', { class: 'data-table' });
    const head = el('tr', null, el('th', { text: t.labelTitle ?? 'Дата' }));
    for (const c of t.columns) head.append(el('th', { text: c }));
    table.append(el('thead', null, head));
    const body = el('tbody');
    // Новые дни сверху.
    const rows: number[] = [];
    if (t.rows) rows.push(...t.rows(this.i0, this.i1));
    else for (let i = this.i0; i <= this.i1; i++) rows.push(i);
    for (let k = rows.length - 1; k >= 0; k--) {
      const i = rows[k] ?? 0;
      const tr = el('tr', null, el('td', { text: t.label ? t.label(i) : (this.days.dateText[i] ?? '') }));
      for (const v of t.row(i)) tr.append(el('td', { text: v }));
      body.append(tr);
    }
    table.append(body);
    box.append(table);
  }

  private render(): void {
    if (this.tableOn) return;
    const width = this.wrap.clientWidth;
    this.lastWidth = width;
    if (width <= 0) return;
    const spec = this.spec;
    const stripH = spec.strip ?? 0;
    const plotH = spec.height;
    const height = MARGIN.top + plotH + (stripH > 0 ? stripH + 6 : 0) + MARGIN.axis;
    const left = MARGIN.left;
    const plotW = Math.max(10, width - left - MARGIN.right);
    const root = svg('svg', { width, height, viewBox: `0 0 ${width} ${height}`, class: 'chart-svg' });
    const i0 = this.i0;
    const i1 = this.i1;
    const days = this.days.day;
    if (i1 < i0 || days.length === 0) {
      this.replaceSvg(root);
      return;
    }
    const d0 = days[i0] ?? 0;
    const d1 = days[i1] ?? d0;
    const span = Math.max(1, d1 - d0);
    const x = (i: number): number => (d1 === d0 ? left + plotW / 2 : left + (((days[i] ?? d0) - d0) / span) * plotW);
    const [lo, hi] = spec.domain(i0, i1);
    const top = MARGIN.top;
    const y = (v: number): number => top + plotH - ((v - lo) / (hi - lo || 1)) * plotH;
    // Сетка и ось значений.
    const grid = svg('g', { class: 'grid' });
    for (const t of niceTicks(lo, hi, tickCount(plotH))) {
      const yy = Math.round(y(t)) + 0.5;
      grid.append(svg('line', { x1: left, x2: left + plotW, y1: yy, y2: yy, stroke: t === 0 && lo < 0 ? VIZ.axis : VIZ.grid, 'stroke-width': 1 }));
      const label = svg('text', { x: left - 7, y: yy + 4, 'text-anchor': 'end', class: 'tick' });
      label.textContent = spec.yFormat(t);
      grid.append(label);
    }
    root.append(grid);
    const stripTop = top + plotH + 6;
    this.timeAxis(root, i0, i1, left, plotW, stripTop + (stripH > 0 ? stripH : -6));
    const plot = svg('g', {});
    const clipId = `clip-${Math.random().toString(36).slice(2, 9)}`;
    const clip = svg('clipPath', { id: clipId });
    clip.append(svg('rect', { x: left - 4, y: top - 4, width: plotW + 8, height: plotH + 8 }));
    root.append(clip);
    plot.setAttribute('clip-path', `url(#${clipId})`);
    root.append(plot);
    let strip: SVGGElement | null = null;
    if (stripH > 0) {
      strip = svg('g', {});
      root.append(strip);
      const base = Math.round(stripTop + stripH) + 0.5;
      root.append(svg('line', { x1: left, x2: left + plotW, y1: base, y2: base, stroke: VIZ.grid, 'stroke-width': 1 }));
      if (spec.stripLabel) {
        const t = svg('text', { x: left - 7, y: stripTop + stripH / 2 + 4, 'text-anchor': 'end', class: 'tick' });
        t.textContent = spec.stripLabel;
        root.append(t);
      }
    }
    // Нижняя линия графика.
    const base = Math.round(top + plotH) + 0.5;
    root.append(svg('line', { x1: left, x2: left + plotW, y1: base, y2: base, stroke: VIZ.axis, 'stroke-width': 1 }));
    const ctx: DrawCtx = { plot, strip, x, y, i0, i1, left, top, width: plotW, height: plotH, stripTop, stripHeight: stripH };
    spec.draw(ctx);
    this.ctx = ctx;
    this.cross = svg('line', { y1: top, y2: stripTop + (stripH > 0 ? stripH : -6), stroke: VIZ.ink2, 'stroke-width': 1, visibility: 'hidden' });
    root.append(this.cross);
    this.replaceSvg(root);
    this.showHover(this.bus.index, this.bus.owner === this);
  }

  private replaceSvg(root: SVGSVGElement): void {
    if (this.svgEl) this.svgEl.replaceWith(root);
    else this.wrap.prepend(root);
    this.svgEl = root;
  }

  /** Ось времени: начала месяцев (январь — с годом), на коротком отрезке — числа. */
  private timeAxis(root: SVGSVGElement, i0: number, i1: number, left: number, plotW: number, y0: number): void {
    const days = this.days.day;
    const d0 = days[i0] ?? 0;
    const d1 = days[i1] ?? d0;
    const span = d1 - d0;
    const g = svg('g', { class: 'time-axis' });
    const ticks: Array<{ day: number; label: string; year: string | null; month: number; y: number }> = [];
    const first = this.cal.date(d0);
    if (span <= 75) {
      const marks = span <= 35 ? [1, 8, 15, 22] : [1, 15];
      for (let d = d0; d <= d1; d++) {
        const c = this.cal.date(d);
        if (marks.includes(c.day)) ticks.push({ day: d, label: `${c.day} ${MONTH_SHORT_OF[c.month - 1] ?? ''}`, year: c.month === 1 && c.day === 1 ? `${c.year}-й год` : null, month: 0, y: c.year });
      }
    } else {
      let year = first.year;
      let month = first.month;
      for (;;) {
        const day = this.cal.monthStartDay(year, month);
        if (day > d1) break;
        if (day >= d0) ticks.push({ day, label: MONTH_SHORT[month - 1] ?? '', year: month === 1 ? `${year}-й год` : null, month, y: year });
        month += 1;
        if (month > 12) {
          month = 1;
          year += 1;
        }
      }
    }
    const pxPerDay = plotW / Math.max(1, span);
    // Один день — посередине, как и его отметка на графике.
    const toX = (day: number): number => (span === 0 ? left + plotW / 2 : left + (day - d0) * pxPerDay);
    // Подписи не налезают друг на друга: при тесноте подписываем каждый второй, третий…
    // месяц, считая от января, чтобы подпись года не сталкивалась с соседней.
    const minGap = 34;
    let need = 1;
    let gap = Infinity;
    if (ticks.length > 1) {
      gap = (toX(ticks[ticks.length - 1]?.day ?? 0) - toX(ticks[0]?.day ?? 0)) / (ticks.length - 1);
      need = Math.max(1, Math.ceil(minGap / Math.max(0.01, gap)));
    }
    const monthly = ticks.some((t) => t.month > 0);
    const every = monthly ? ([1, 2, 3, 4, 6, 12].find((e) => e >= need) ?? 12) : need;
    // Подпись года («12-й год») шире подписи месяца: годы прореживаем по её ширине.
    const yearLabelGap = 52;
    const pxPerYear = this.cal.daysPerYear * pxPerDay;
    const yearEvery = monthly ? Math.max(1, need > 12 ? Math.ceil(need / 12) : 1, Math.ceil(yearLabelGap / Math.max(0.01, pxPerYear))) : 1;
    const labelled = (t: (typeof ticks)[number], k: number): boolean => {
      if (!monthly) return k % every === 0 || t.year !== null;
      if ((t.month - 1) % every !== 0) return false;
      return yearEvery === 1 || (t.month === 1 && (t.y - 1) % yearEvery === 0);
    };
    // Подпись у края рисунка не обрезается: её прижимает к краю (ширина — на глаз,
    // около 6,5 px на букву при 11 px; рисунок ещё не в документе, измерить нельзя).
    const width = left + plotW + MARGIN.right;
    const fit = (text: SVGTextElement, xx: number, chars: number): void => {
      const half = (chars * 6.5) / 2;
      if (xx + half > width - 1) {
        text.setAttribute('x', String(width - 1));
        text.setAttribute('text-anchor', 'end');
      } else if (xx - half < 1) {
        text.setAttribute('x', '1');
        text.setAttribute('text-anchor', 'start');
      }
    };
    /** Где подпись окажется (с учётом прижатия к краю): левый и правый край. */
    const extent = (xx: number, chars: number): [number, number] => {
      // Буква здесь — около 5,6 px (у fit запас больше: там важно не обрезать).
      const w = chars * 5.6;
      if (xx + (chars * 6.5) / 2 > width - 1) return [width - 1 - w, width - 1];
      if (xx - (chars * 6.5) / 2 < 1) return [1, 1 + w];
      return [xx - w / 2, xx + w / 2];
    };
    // Прижатая к краю подпись не должна налезть на соседнюю: тогда её нет (засечка остаётся).
    let lastRight = -Infinity;
    ticks.forEach((t, k) => {
      const xx = Math.round(toX(t.day)) + 0.5;
      const show = labelled(t, k);
      // Когда месяцы ближе 4 px, засечки сливаются в полосу: остаются только подписанные.
      if (show || gap >= 4) g.append(svg('line', { x1: xx, x2: xx, y1: y0, y2: y0 + 5, stroke: VIZ.axis, 'stroke-width': 1 }));
      if (t.year && show) g.append(svg('line', { x1: xx, x2: xx, y1: MARGIN.top, y2: y0, stroke: VIZ.grid, 'stroke-width': 1 }));
      if (!show) return;
      const [l, r] = extent(xx, Math.max(t.label.length, t.year?.length ?? 0));
      if (l < lastRight + 2) return;
      lastRight = r;
      const label = svg('text', { x: xx, y: y0 + 17, 'text-anchor': 'middle', class: 'tick' });
      label.textContent = t.label;
      fit(label, xx, t.label.length);
      g.append(label);
      if (t.year) {
        const yl = svg('text', { x: xx, y: y0 + 30, 'text-anchor': 'middle', class: 'tick tick-year' });
        yl.textContent = t.year;
        fit(yl, xx, t.year.length);
        g.append(yl);
      }
    });
    root.append(g);
  }

  private bindInput(): void {
    const pick = (clientX: number): void => {
      const ctx = this.ctx;
      if (!ctx || this.i1 < this.i0) return;
      const r = this.wrap.getBoundingClientRect();
      const px = clientX - r.left;
      this.bus.set(this.nearest(px), this);
    };
    this.wrap.addEventListener('pointermove', (e) => pick(e.clientX));
    this.wrap.addEventListener('pointerdown', (e) => pick(e.clientX));
    this.wrap.addEventListener('pointerleave', () => {
      if (document.activeElement !== this.wrap) this.bus.set(null, null);
    });
    this.wrap.addEventListener('blur', () => this.bus.set(null, null));
    this.wrap.addEventListener('focus', () => {
      if (this.i1 >= this.i0) this.bus.set(this.bus.index ?? this.i1, this);
    });
    this.wrap.addEventListener('keydown', (e) => {
      if (this.i1 < this.i0) return;
      const cur = this.bus.index ?? this.i1;
      let next: number | null = cur;
      if (e.key === 'ArrowLeft') next = Math.max(this.i0, cur - (e.shiftKey ? 7 : 1));
      else if (e.key === 'ArrowRight') next = Math.min(this.i1, cur + (e.shiftKey ? 7 : 1));
      else if (e.key === 'Home') next = this.i0;
      else if (e.key === 'End') next = this.i1;
      else if (e.key === 'Escape') next = null;
      else return;
      e.preventDefault();
      this.bus.set(next, next === null ? null : this);
    });
  }

  /** Ближайший к точке день (по x). */
  private nearest(px: number): number {
    const ctx = this.ctx;
    if (!ctx) return this.i1;
    let lo = this.i0;
    let hi = this.i1;
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (ctx.x(mid) < px) lo = mid;
      else hi = mid;
    }
    return Math.abs(ctx.x(lo) - px) <= Math.abs(ctx.x(hi) - px) ? lo : hi;
  }

  private showHover(i: number | null, mine: boolean): void {
    const ctx = this.ctx;
    const cross = this.cross;
    if (!ctx || !cross) return;
    if (i === null || i < this.i0 || i > this.i1) {
      cross.setAttribute('visibility', 'hidden');
      this.tip.hidden = true;
      return;
    }
    const xx = Math.round(ctx.x(i)) + 0.5;
    cross.setAttribute('x1', String(xx));
    cross.setAttribute('x2', String(xx));
    cross.setAttribute('visibility', 'visible');
    if (!mine) {
      this.tip.hidden = true;
      return;
    }
    const tip = this.tip;
    clear(tip);
    tip.append(el('div', { class: 'tip-date', text: this.spec.tipTitle ? this.spec.tipTitle(i) : (this.days.dateText[i] ?? '') }));
    for (const r of this.spec.tooltip(i)) {
      const row = el('div', { class: 'tip-row' });
      if (r.colour) row.append(tipKey(r));
      row.append(el('span', { class: 'tip-value', text: r.value }), el('span', { class: 'tip-label', text: r.label }));
      tip.append(row);
    }
    tip.hidden = false;
    const w = tip.offsetWidth;
    const room = this.wrap.clientWidth;
    let left = xx + 12;
    if (left + w > room - 4) left = xx - w - 12;
    tip.style.transform = `translate(${Math.max(4, left)}px, 6px)`;
  }
}

function legendKey(item: LegendItem): HTMLElement {
  const key = el('span', { class: `key key-${item.kind}${item.dash ? ' key-dash' : ''}${item.hatch ? ' key-hatch' : ''}` });
  if (item.kind === 'mark' && item.shape) {
    const s = svg('svg', { width: 12, height: 12, viewBox: '0 0 12 12' });
    s.append(svg('path', { d: markPath(item.shape, 6, 6, 4), ...markAttrs(item.shape, item.colour) }));
    key.append(s);
  } else {
    key.style.setProperty('--key', item.colour);
  }
  return el('span', { class: 'legend-item' }, key, item.name);
}

function tipKey(r: TipRow): HTMLElement {
  const key = el('span', { class: `tip-key tip-key-${r.kind ?? 'line'}${r.dash ? ' key-dash' : ''}` });
  if (r.kind === 'mark' && r.shape) {
    const s = svg('svg', { width: 10, height: 10, viewBox: '0 0 12 12' });
    s.append(svg('path', { d: markPath(r.shape, 6, 6, 4), ...markAttrs(r.shape, r.colour ?? VIZ.ink) }));
    key.append(s);
  } else {
    key.style.setProperty('--key', r.colour ?? VIZ.ink);
  }
  return key;
}

// ---- пути ----

/** Линия по дням; null — разрыв. Одиночная точка — короткая чёрточка, иначе её не видно. */
export function linePath(ctx: DrawCtx, value: (i: number) => number | null): string {
  let d = '';
  let run: string[] = [];
  let single = '';
  const flush = (): void => {
    d += run.length === 1 ? single : run.join('');
    run = [];
  };
  for (let i = ctx.i0; i <= ctx.i1; i++) {
    const v = value(i);
    if (v === null || !Number.isFinite(v)) {
      flush();
      continue;
    }
    const x = ctx.x(i);
    const y = ctx.y(v).toFixed(1);
    if (run.length === 0) single = `M${(x - SINGLE_DAY_PX).toFixed(1)},${y}H${(x + SINGLE_DAY_PX).toFixed(1)}`;
    run.push(`${run.length === 0 ? 'M' : 'L'}${x.toFixed(1)},${y}`);
  }
  flush();
  return d;
}

/** Полоса между двумя линиями (низ — lo, верх — hi). */
export function bandPath(ctx: DrawCtx, lo: (i: number) => number, hi: (i: number) => number): string {
  if (ctx.i0 === ctx.i1) {
    const x = ctx.x(ctx.i0);
    const [a, b] = [ctx.y(hi(ctx.i0)), ctx.y(lo(ctx.i0))];
    return `M${(x - SINGLE_DAY_PX).toFixed(1)},${a.toFixed(1)}H${(x + SINGLE_DAY_PX).toFixed(1)}V${b.toFixed(1)}H${(x - SINGLE_DAY_PX).toFixed(1)}Z`;
  }
  let top = '';
  let bottom = '';
  for (let i = ctx.i0; i <= ctx.i1; i++) {
    top += `${i === ctx.i0 ? 'M' : 'L'}${ctx.x(i).toFixed(1)},${ctx.y(hi(i)).toFixed(1)}`;
  }
  for (let i = ctx.i1; i >= ctx.i0; i--) {
    bottom += `L${ctx.x(i).toFixed(1)},${ctx.y(lo(i)).toFixed(1)}`;
  }
  return `${top}${bottom}Z`;
}

/** Ступенчатая линия (для целых: живые агенты). */
export function stepPath(ctx: DrawCtx, value: (i: number) => number): string {
  if (ctx.i0 === ctx.i1) {
    const x = ctx.x(ctx.i0);
    return `M${(x - SINGLE_DAY_PX).toFixed(1)},${ctx.y(value(ctx.i0)).toFixed(1)}H${(x + SINGLE_DAY_PX).toFixed(1)}`;
  }
  let d = '';
  for (let i = ctx.i0; i <= ctx.i1; i++) {
    const x = ctx.x(i).toFixed(1);
    const y = ctx.y(value(i)).toFixed(1);
    d += i === ctx.i0 ? `M${x},${y}` : `H${x}V${y}`;
  }
  return d;
}

/** Верхний край ступенчатой полосы: только дни, где полоса не нулевая, и ступени к ним. */
export function stepEdge(ctx: DrawCtx, hi: (i: number) => number, own: (i: number) => number): string {
  if (ctx.i0 === ctx.i1) return own(ctx.i0) > 0 ? stepPath(ctx, hi) : '';
  let d = '';
  let px = NaN;
  let py = NaN;
  const seg = (x0: number, y0: number, x1: number, y1: number): void => {
    if (Number.isNaN(px) || Math.abs(px - x0) > 0.05 || Math.abs(py - y0) > 0.05) d += `M${x0.toFixed(1)},${y0.toFixed(1)}`;
    d += `L${x1.toFixed(1)},${y1.toFixed(1)}`;
    px = x1;
    py = y1;
  };
  for (let i = ctx.i0; i < ctx.i1; i++) {
    const x0 = ctx.x(i);
    const x1 = ctx.x(i + 1);
    const y0 = ctx.y(hi(i));
    const y1 = ctx.y(hi(i + 1));
    if (own(i) > 0) seg(x0, y0, x1, y0);
    if ((own(i) > 0 || own(i + 1) > 0) && Math.abs(y1 - y0) > 0.05) seg(x1, y0, x1, y1);
  }
  return d;
}

/** Ступенчатая полоса между двумя ступенчатыми линиями (как stepPath). */
export function stepBandPath(ctx: DrawCtx, lo: (i: number) => number, hi: (i: number) => number): string {
  if (ctx.i0 === ctx.i1) return bandPath(ctx, lo, hi);
  let d = '';
  for (let i = ctx.i0; i <= ctx.i1; i++) {
    const x = ctx.x(i).toFixed(1);
    const y = ctx.y(hi(i)).toFixed(1);
    d += i === ctx.i0 ? `M${x},${y}` : `H${x}V${y}`;
  }
  d += `V${ctx.y(lo(ctx.i1)).toFixed(1)}`;
  for (let i = ctx.i1 - 1; i >= ctx.i0; i--) d += `V${ctx.y(lo(i)).toFixed(1)}H${ctx.x(i).toFixed(1)}`;
  return `${d}Z`;
}

/**
 * Стопка: серии снизу вверх. Каждая — полоса цвета серии с линией по верхнему
 * краю; между полосами — промежуток цвета фона. step — ступеньками (для целых счётов).
 * solid — сплошная заливка без линии по краю: для порядковой шкалы одного цвета,
 * где серию отличает светлота заливки.
 */
export function drawStack(ctx: DrawCtx, series: Array<{ colour: string; value: (i: number) => number; hatch?: boolean }>, step = false, solid = false): void {
  const n = ctx.i1 - ctx.i0 + 1;
  const acc = new Float64Array(n);
  const paths: Array<{ colour: string; area: string; edge: string; any: boolean; hatch: boolean }> = [];
  for (const s of series) {
    const lower = acc.slice();
    let any = false;
    for (let k = 0; k < n; k++) {
      const v = Math.max(0, s.value(ctx.i0 + k));
      if (v > 0) any = true;
      acc[k] = (acc[k] ?? 0) + v;
    }
    const upper = acc.slice();
    const sub: DrawCtx = ctx;
    const lo = (i: number): number => lower[i - ctx.i0] ?? 0;
    const hi = (i: number): number => upper[i - ctx.i0] ?? 0;
    // Край полосы только там, где она есть: иначе нулевые серии рисуют линию по краю соседней.
    const own = (i: number): number => (i < ctx.i0 || i > ctx.i1 ? 0 : hi(i) - lo(i));
    paths.push({
      colour: s.colour,
      area: step ? stepBandPath(sub, lo, hi) : bandPath(sub, lo, hi),
      edge: step ? stepEdge(sub, hi, own) : linePath(sub, (i) => (own(i) > 0 || own(i - 1) > 0 || own(i + 1) > 0 ? hi(i) : null)),
      any,
      hatch: s.hatch === true,
    });
  }
  for (const p of paths) {
    if (!p.any) continue;
    ctx.plot.append(svg('path', { d: p.area, fill: p.colour, 'fill-opacity': solid ? 1 : 0.34, stroke: 'none' }));
    if (p.hatch) ctx.plot.append(svg('path', { d: p.area, fill: hatchFill(ctx, p.colour), stroke: 'none' }));
  }
  // Края полос: сначала промежуток цвета фона, сверху — линия цвета серии.
  for (const p of paths) {
    if (!p.any) continue;
    ctx.plot.append(svg('path', { d: p.edge, fill: 'none', stroke: VIZ.surface, 'stroke-width': solid ? 2 : 3, 'stroke-linejoin': 'round' }));
    if (!solid) ctx.plot.append(svg('path', { d: p.edge, fill: 'none', stroke: p.colour, 'stroke-width': 1.5, 'stroke-linejoin': 'round', 'stroke-linecap': 'round' }));
  }
}

let hatchSeq = 0;

/**
 * Узор косой штриховки для fill: линии цвета colour поверх бледной заливки;
 * с gap — линии цвета фона поверх сплошной заливки (для узких столбиков).
 */
export function hatchFill(ctx: DrawCtx, colour: string, gap = false): string {
  const id = `chart-hatch-${++hatchSeq}`;
  const step = gap ? 3.5 : 5;
  const p = svg('pattern', { id, width: step, height: step, patternUnits: 'userSpaceOnUse', patternTransform: 'rotate(45)' });
  p.append(svg('rect', { x: 0, y: 0, width: gap ? 1.2 : 1.8, height: step, fill: gap ? VIZ.surface : colour, 'fill-opacity': gap ? 1 : 0.85 }));
  ctx.plot.append(p);
  return `url(#${id})`;
}

/** Значки по дням в полосе под графиком, стопкой вверх (по одному на событие). */
export function drawMarks(ctx: DrawCtx, marks: Array<{ i: number; colour: string; shape: MarkShape; stack: number }>): void {
  const g = ctx.strip;
  if (!g) return;
  for (const m of marks) {
    const x = ctx.x(m.i);
    const y = ctx.stripTop + ctx.stripHeight - 6 - m.stack * 10;
    // Кольцо цвета фона: значки не сливаются, когда стоят рядом.
    const d = markPath(m.shape, x, y, 4);
    if (markStroked(m.shape)) {
      g.append(svg('path', { d, fill: 'none', stroke: VIZ.surface, 'stroke-width': 4.5, 'stroke-linecap': 'round' }));
      g.append(svg('path', { d, ...markAttrs(m.shape, m.colour) }));
    } else {
      g.append(svg('path', { d, fill: m.colour, stroke: VIZ.surface, 'stroke-width': 2, 'paint-order': 'stroke' }));
    }
  }
}
