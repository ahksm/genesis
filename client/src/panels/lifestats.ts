// «Статистика», жизненный цикл: пирамида населения (возраст и пол на выбранный
// день, контуром — начало периода) и возраст при смерти за период. Оба рисунка
// — по сводке /v1/stats; день пирамиды выбирает ползунок, а наведение на
// любой график по времени показывает пирамиду этого дня.

import type { DeathCause } from '../api';
import { HoverBus, niceMax, niceTicks, svg } from '../charts';
import { clear, el, setText } from '../dom';
import { count, formatInt, plural } from '../format';
import { DEATH_CAUSES, VIZ } from '../palette';

/** Цвета жизненного цикла: население — синяя ступенчатая шкала, рождения и смерти — два цвета палитры. */
export const LIFE = {
  population: '#3987e5',
  births: '#199e70',
  deaths: '#d95926',
  /** Поколения 0, 1, 2… — от тёмного к светлому (порядок проверен как порядковая шкала). */
  generations: ['#184f95', '#2f78d6', '#5f9de9', '#8fbcf1', '#bcd8f8', '#e3effd'],
};

/** Что нужно рисункам от сводки панели. */
export interface LifeData {
  day: number[];
  dateText: string[];
  pyrF: number[][];
  pyrM: number[][];
  pyramidBands: string[];
  deathBands: string[];
  deathAges: Array<Array<{ cause: DeathCause; band: number; count: number }>>;
}

/** Общая оболочка: заголовок, подпись, «Таблица», место рисунка, подсказка, таблица. */
class Figure {
  readonly root: HTMLElement;
  protected readonly sub: HTMLElement;
  protected readonly legend: HTMLElement;
  protected readonly controls: HTMLElement;
  protected readonly wrap: HTMLElement;
  protected readonly tip: HTMLElement;
  protected readonly tableWrap: HTMLElement;
  private readonly tableBtn: HTMLButtonElement;
  protected tableOn = false;
  private lastWidth = 0;

  constructor(title: string) {
    this.sub = el('p', { class: 'chart-sub' });
    this.tableBtn = el('button', { class: 'btn btn-small btn-table', text: 'Таблица', attrs: { type: 'button', 'aria-pressed': 'false' } });
    this.tableBtn.addEventListener('click', () => {
      this.tableOn = !this.tableOn;
      this.tableBtn.setAttribute('aria-pressed', String(this.tableOn));
      this.tableBtn.textContent = this.tableOn ? 'График' : 'Таблица';
      this.tableWrap.hidden = !this.tableOn;
      this.wrap.hidden = this.tableOn;
      this.render();
    });
    this.legend = el('div', { class: 'chart-legend' });
    this.controls = el('div', { class: 'fig-controls' });
    this.wrap = el('div', { class: 'chart-plot fig-plot', attrs: { tabindex: '0', role: 'img', 'aria-label': title } });
    this.tip = el('div', { class: 'chart-tip', hidden: true });
    this.wrap.append(this.tip);
    this.tableWrap = el('div', { class: 'chart-table', hidden: true });
    this.root = el(
      'figure',
      { class: 'chart' },
      el('div', { class: 'chart-head' }, el('div', { class: 'chart-titles' }, el('h3', { class: 'chart-title', text: title }), this.sub), this.tableBtn),
      this.legend,
      this.controls,
      this.wrap,
      this.tableWrap,
    );
    this.wrap.addEventListener('pointerleave', () => {
      this.tip.hidden = true;
    });
    new ResizeObserver(() => {
      const w = this.wrap.clientWidth;
      if (w > 0 && Math.abs(w - this.lastWidth) >= 1) this.render();
    }).observe(this.wrap);
  }

  protected get width(): number {
    this.lastWidth = this.wrap.clientWidth;
    return this.lastWidth;
  }

  protected replaceSvg(s: SVGSVGElement): void {
    const old = this.wrap.querySelector('svg.chart-svg');
    if (old) old.replaceWith(s);
    else this.wrap.prepend(s);
  }

  protected showTip(title: string, rows: Array<{ value: string; label: string }>, x: number, y: number): void {
    const tip = this.tip;
    clear(tip);
    tip.append(el('div', { class: 'tip-date', text: title }));
    for (const r of rows) tip.append(el('div', { class: 'tip-row' }, el('span', { class: 'tip-value', text: r.value }), el('span', { class: 'tip-label', text: r.label })));
    tip.hidden = false;
    const w = tip.offsetWidth;
    const room = this.wrap.clientWidth;
    let left = x + 14;
    if (left + w > room - 4) left = x - w - 14;
    tip.style.transform = `translate(${Math.max(4, left)}px, ${Math.max(4, y - 10)}px)`;
  }

  protected table(columns: string[], rows: string[][]): void {
    clear(this.tableWrap);
    const t = el('table', { class: 'data-table' });
    const head = el('tr');
    for (const c of columns) head.append(el('th', { text: c }));
    t.append(el('thead', null, head));
    const body = el('tbody');
    for (const r of rows) {
      const tr = el('tr');
      for (const v of r) tr.append(el('td', { text: v }));
      body.append(tr);
    }
    t.append(body);
    this.tableWrap.append(t);
  }

  render(): void {
    // В наследниках.
  }
}

/** Пирамида: слева женщины, справа мужчины, полосы по 5 лет, старшие сверху. */
export class PyramidFigure extends Figure {
  private readonly slider: HTMLInputElement;
  private readonly dateLabel: HTMLElement;
  private data: LifeData | null = null;
  private i0 = 0;
  private i1 = -1;
  /** Выбранный ползунком день (индекс); null — последний день периода. */
  private picked: number | null = null;
  /** День, на который навели мышь в другом графике. */
  private hovered: number | null = null;

  constructor(bus: HoverBus) {
    super('Население по возрасту и полу');
    this.slider = el('input', { class: 'range fig-range', attrs: { type: 'range', min: '0', max: '0', step: '1', value: '0', 'aria-label': 'День пирамиды' } });
    this.dateLabel = el('span', { class: 'fig-date' });
    this.slider.addEventListener('input', () => {
      const v = Number(this.slider.value);
      this.picked = v >= this.i1 ? null : v;
      this.render();
    });
    this.controls.append(el('span', { class: 'tools-title', text: 'День:' }), this.slider, this.dateLabel);
    bus.on((i) => {
      const next = i !== null && i >= this.i0 && i <= this.i1 ? i : null;
      if (next === this.hovered) return;
      this.hovered = next;
      this.render();
    });
  }

  setData(d: LifeData, i0: number, i1: number): void {
    const wasLast = this.picked === null;
    this.data = d;
    this.i0 = i0;
    this.i1 = i1;
    if (!wasLast && this.picked !== null && (this.picked < i0 || this.picked > i1)) this.picked = null;
    this.slider.min = String(i0);
    this.slider.max = String(Math.max(i0, i1));
    this.slider.value = String(this.picked ?? i1);
    this.slider.disabled = i1 <= i0;
    this.render();
  }

  private day(): number {
    return this.hovered ?? this.picked ?? this.i1;
  }

  override render(): void {
    const d = this.data;
    if (!d || this.i1 < this.i0) return;
    const day = this.day();
    const base = this.i0;
    const bands = d.pyramidBands;
    const at = (arr: number[][], b: number, i: number): number => arr[b]?.[i] ?? 0;
    // Полосы — до самой старшей, где за период кто-то был (не меньше 0–19 лет).
    let top = 3;
    let most = 1;
    for (let b = 0; b < bands.length; b++) {
      for (let i = this.i0; i <= this.i1; i++) {
        const f = at(d.pyrF, b, i);
        const m = at(d.pyrM, b, i);
        if (f + m > 0) top = Math.max(top, b);
        most = Math.max(most, f, m);
      }
    }
    let women = 0;
    let men = 0;
    for (let b = 0; b < bands.length; b++) {
      women += at(d.pyrF, b, day);
      men += at(d.pyrM, b, day);
    }
    const date = d.dateText[day] ?? '';
    const first = d.dateText[base] ?? '';
    setText(this.dateLabel, this.hovered !== null ? `${date} (наведение)` : date);
    setText(
      this.sub,
      `слева женщины, справа мужчины, по пятилетним группам возраста, старшие сверху; на ${date}: ${count(women, ['женщина', 'женщины', 'женщин'])} и ${count(men, ['мужчина', 'мужчины', 'мужчин'])}${day !== base ? `; контур — ${first}` : ''}`,
    );
    clear(this.legend);
    this.legend.append(legendItem('area', LIFE.population, date));
    if (day !== base) this.legend.append(legendItem('outline', VIZ.ink2, `${first} (начало периода)`));
    const rows = [];
    for (let b = top; b >= 0; b--) rows.push(b);
    if (this.tableOn) {
      this.table(
        ['Возраст', `Женщин, ${date}`, `Мужчин, ${date}`, `Женщин, ${first}`, `Мужчин, ${first}`],
        rows.map((b) => [bands[b] ?? '', formatInt(at(d.pyrF, b, day)), formatInt(at(d.pyrM, b, day)), formatInt(at(d.pyrF, b, base)), formatInt(at(d.pyrM, b, base))]),
      );
      return;
    }
    const width = this.width;
    if (width <= 0) return;
    const rowH = 15;
    const gap = 3;
    const headH = 18;
    const axisH = 22;
    const height = headH + rows.length * (rowH + gap) + axisH;
    const mid = width / 2;
    const label = 52;
    const half = Math.max(20, mid - label / 2 - 8);
    const max = niceMax(most, 2, 3);
    const sx = (v: number): number => (v / max) * half;
    const s = svg('svg', { width, height, viewBox: `0 0 ${width} ${height}`, class: 'chart-svg' });
    const leftEdge = mid - label / 2;
    const rightEdge = mid + label / 2;
    // Сетка: деления по обе стороны.
    for (const t of niceTicks(0, max, 3)) {
      for (const x of [leftEdge - sx(t), rightEdge + sx(t)]) {
        const xx = Math.round(x) + 0.5;
        s.append(svg('line', { x1: xx, x2: xx, y1: headH - 2, y2: height - axisH + 2, stroke: t === 0 ? VIZ.axis : VIZ.grid, 'stroke-width': 1 }));
        const tl = svg('text', { x: xx, y: height - 6, 'text-anchor': 'middle', class: 'tick' });
        tl.textContent = formatInt(t);
        s.append(tl);
      }
    }
    const hl = svg('text', { x: leftEdge - 4, y: 12, 'text-anchor': 'end', class: 'tick fig-side' });
    hl.textContent = 'женщины';
    const hr = svg('text', { x: rightEdge + 4, y: 12, 'text-anchor': 'start', class: 'tick fig-side' });
    hr.textContent = 'мужчины';
    s.append(hl, hr);
    const bandAt: Array<{ b: number; y: number }> = [];
    let outlineL = '';
    let outlineR = '';
    rows.forEach((b, k) => {
      const y = headH + k * (rowH + gap);
      bandAt.push({ b, y });
      const f = at(d.pyrF, b, day);
      const m = at(d.pyrM, b, day);
      if (f > 0) s.append(svg('path', { d: bar(leftEdge, y, sx(f), rowH, -1), fill: LIFE.population }));
      if (m > 0) s.append(svg('path', { d: bar(rightEdge, y, sx(m), rowH, 1), fill: LIFE.population }));
      const t = svg('text', { x: mid, y: y + rowH - 3.5, 'text-anchor': 'middle', class: 'tick' });
      t.textContent = bands[b] ?? '';
      s.append(t);
      if (day !== base) {
        const fx = leftEdge - sx(at(d.pyrF, b, base));
        const mx = rightEdge + sx(at(d.pyrM, b, base));
        outlineL += `${k === 0 ? 'M' : 'L'}${fx.toFixed(1)},${y - gap / 2}V${y + rowH + gap / 2}`;
        outlineR += `${k === 0 ? 'M' : 'L'}${mx.toFixed(1)},${y - gap / 2}V${y + rowH + gap / 2}`;
      }
    });
    if (day !== base) {
      for (const p of [outlineL, outlineR]) {
        s.append(svg('path', { d: p, fill: 'none', stroke: VIZ.surface, 'stroke-width': 3.5, 'stroke-linejoin': 'round' }));
        s.append(svg('path', { d: p, fill: 'none', stroke: VIZ.ink2, 'stroke-width': 1.5, 'stroke-linejoin': 'round' }));
      }
    }
    s.addEventListener('pointermove', (e) => {
      const r = this.wrap.getBoundingClientRect();
      const y = e.clientY - r.top;
      const row = bandAt.find((q) => y >= q.y - gap / 2 && y < q.y + rowH + gap / 2);
      if (!row) {
        this.tip.hidden = true;
        return;
      }
      const tipRows = [
        { value: formatInt(at(d.pyrF, row.b, day)), label: plural(at(d.pyrF, row.b, day), ['женщина', 'женщины', 'женщин']) },
        { value: formatInt(at(d.pyrM, row.b, day)), label: plural(at(d.pyrM, row.b, day), ['мужчина', 'мужчины', 'мужчин']) },
      ];
      if (day !== base) tipRows.push({ value: `${formatInt(at(d.pyrF, row.b, base))} и ${formatInt(at(d.pyrM, row.b, base))}`, label: `женщин и мужчин на ${first}` });
      this.showTip(`${bandYears(bands[row.b] ?? '')}, ${date}`, tipRows, e.clientX - r.left, y);
    });
    this.replaceSvg(s);
  }
}

/** Возраст при смерти за период: столбик на группу возраста, пунктир — средний. */
export class DeathAgeFigure extends Figure {
  private data: LifeData | null = null;
  private i0 = 0;
  private i1 = -1;

  constructor() {
    super('Возраст при смерти');
    this.legend.append(legendItem('area', LIFE.deaths, 'смерти'), legendItem('dash', VIZ.ink, 'средний возраст при смерти'));
  }

  setData(d: LifeData, i0: number, i1: number): void {
    this.data = d;
    this.i0 = i0;
    this.i1 = i1;
    this.render();
  }

  override render(): void {
    const d = this.data;
    if (!d || this.i1 < this.i0) return;
    const bands = d.deathBands;
    const n = bands.length;
    const by: number[] = new Array<number>(n).fill(0);
    const causes: Array<Map<string, number>> = Array.from({ length: n }, () => new Map());
    for (let i = this.i0; i <= this.i1; i++) {
      for (const x of d.deathAges[i] ?? []) {
        if (x.band < 0 || x.band >= n) continue;
        by[x.band] = (by[x.band] ?? 0) + x.count;
        const m = causes[x.band];
        if (m) m.set(x.cause, (m.get(x.cause) ?? 0) + x.count);
      }
    }
    const total = by.reduce((a, v) => a + v, 0);
    let sum = 0;
    by.forEach((v, b) => {
      sum += v * bandMid(b, n);
    });
    const mean = total > 0 ? sum / total : null;
    const infants = by[0] ?? 0;
    setText(
      this.sub,
      total === 0
        ? 'за выбранный период никто не умер'
        : `${count(total, ['смерть', 'смерти', 'смертей'])} за период по возрасту умерших; в среднем ${meanWords(mean ?? 0)} (по серединам групп возраста)${infants > 0 ? `, до года — ${formatInt(infants)}` : ''}`,
    );
    const causeText = (b: number): string =>
      DEATH_CAUSES.filter((c) => (causes[b]?.get(c.id) ?? 0) > 0)
        .map((c) => `${c.from} ${formatInt(causes[b]?.get(c.id) ?? 0)}`)
        .join(', ');
    let last = 9;
    by.forEach((v, b) => {
      if (v > 0) last = Math.max(last, b);
    });
    const shown: number[] = [];
    for (let b = 0; b <= Math.min(n - 1, last); b++) shown.push(b);
    if (this.tableOn) {
      this.table(
        ['Возраст', 'Смертей', 'Причины'],
        shown.filter((b) => (by[b] ?? 0) > 0).map((b) => [bands[b] ?? '', formatInt(by[b] ?? 0), causeText(b)]),
      );
      return;
    }
    const width = this.width;
    if (width <= 0) return;
    const left = 50;
    const right = 14;
    // Над графиком — место для подписи среднего: она не ложится на столбики.
    const top = 24;
    const plotH = 110;
    const axisH = 34;
    const height = top + plotH + axisH;
    const plotW = Math.max(40, width - left - right);
    const max = niceMax(Math.max(...by, 1), 2, 3);
    const y = (v: number): number => top + plotH - (v / max) * plotH;
    const step = plotW / shown.length;
    const s = svg('svg', { width, height, viewBox: `0 0 ${width} ${height}`, class: 'chart-svg' });
    for (const t of niceTicks(0, max, 3)) {
      const yy = Math.round(y(t)) + 0.5;
      s.append(svg('line', { x1: left, x2: left + plotW, y1: yy, y2: yy, stroke: t === 0 ? VIZ.axis : VIZ.grid, 'stroke-width': 1 }));
      const tl = svg('text', { x: left - 7, y: yy + 4, 'text-anchor': 'end', class: 'tick' });
      tl.textContent = formatInt(t);
      s.append(tl);
    }
    // Подписи групп: при тесноте — через одну, две…
    const every = Math.max(1, Math.ceil(40 / step));
    shown.forEach((b, k) => {
      const x = left + k * step;
      const v = by[b] ?? 0;
      const w = Math.max(2, step - 2);
      if (v > 0) s.append(svg('path', { d: bar(top + plotH, x + 1, y(0) - y(v), w, -2), fill: LIFE.deaths }));
      if (k % every === 0) {
        const tl = svg('text', { x: x + step / 2, y: top + plotH + 15, 'text-anchor': 'middle', class: 'tick' });
        tl.textContent = bands[b] ?? '';
        s.append(tl);
      }
    });
    const yl = svg('text', { x: left + plotW, y: top + plotH + 30, 'text-anchor': 'end', class: 'tick' });
    yl.textContent = 'возраст, лет';
    s.append(yl);
    if (mean !== null) {
      // Где на оси средний возраст: внутри своей группы — по её годам.
      const xm = left + bandPos(mean, n) * step;
      const xx = Math.round(xm) + 0.5;
      s.append(svg('line', { x1: xx, x2: xx, y1: top - 4, y2: top + plotH, stroke: VIZ.ink, 'stroke-width': 1.5, 'stroke-dasharray': '4 3' }));
      // Подпись — над графиком, у верха линии; у правого края — влево от неё.
      const toLeft = xm > left + plotW * 0.7;
      const label = svg('text', { x: toLeft ? xx - 4 : xx + 4, y: top - 8, 'text-anchor': toLeft ? 'end' : 'start', class: 'tick fig-mean' });
      label.textContent = mean < 1 ? 'в среднем меньше года' : `в среднем ≈ ${count(Math.round(mean), ['год', 'года', 'лет'])}`;
      s.append(label);
    }
    s.addEventListener('pointermove', (e) => {
      const r = this.wrap.getBoundingClientRect();
      const x = e.clientX - r.left;
      const k = Math.floor((x - left) / step);
      const b = shown[k];
      if (b === undefined || x < left) {
        this.tip.hidden = true;
        return;
      }
      const v = by[b] ?? 0;
      const rows = [{ value: formatInt(v), label: plural(v, ['смерть', 'смерти', 'смертей']) }];
      const why = causeText(b);
      if (why) rows.push({ value: '', label: why });
      this.showTip(bandYears(bands[b] ?? ''), rows, x, e.clientY - r.top);
    });
    this.replaceSvg(s);
  }
}

/** Середина группы возраста при смерти, лет: до 1, 1–4, 5–9 … 100+. */
/** «меньше года» или «около 26 лет»: средний возраст при смерти словами. */
function meanWords(mean: number): string {
  return mean < 1 ? 'меньше года' : `около ${count(Math.round(mean), ['года', 'лет', 'лет'])}`;
}

function bandMid(b: number, n: number): number {
  if (b === 0) return 0.5;
  if (b === 1) return 3;
  if (b === n - 1) return 5 * (b - 1) + 2.5;
  return 5 * (b - 1) + 2.5;
}

/** Положение возраста на оси групп (в долях группы от левого края). */
function bandPos(age: number, n: number): number {
  if (age < 1) return age;
  if (age < 5) return 1 + (age - 1) / 4;
  return Math.min(n, 2 + (age - 5) / 5);
}

/** «20–24» → «20–24 лет», «до 1» → «до 1 года». */
function bandYears(label: string): string {
  if (/года?$|лет$/.test(label)) return label;
  const m = /(\d+)\D*$/.exec(label);
  const last = m ? Number(m[1]) : 0;
  if (label.startsWith('до')) return `${label} ${plural(last, ['года', 'лет', 'лет'])}`;
  return `${label} ${plural(last, ['год', 'года', 'лет'])}`;
}

/**
 * Полоса со скруглённым концом 4 px. Для пирамиды: от края x0 на длину len
 * влево (dir −1) или вправо (1), y — верх, h — высота. Для столбика (dir −2):
 * x0 — низ (базовая линия), y — левый край, len — высота, h — ширина.
 */
function bar(x0: number, y: number, len: number, h: number, dir: number): string {
  const r = Math.min(4, Math.abs(len), h / 2);
  if (dir === -2) {
    const base = x0;
    const x = y;
    const w = h;
    const top = base - len;
    return `M${x},${base}V${top + r}Q${x},${top} ${x + r},${top}H${x + w - r}Q${x + w},${top} ${x + w},${top + r}V${base}Z`;
  }
  if (dir > 0) {
    const x1 = x0 + len;
    return `M${x0},${y}H${x1 - r}Q${x1},${y} ${x1},${y + r}V${y + h - r}Q${x1},${y + h} ${x1 - r},${y + h}H${x0}Z`;
  }
  const x1 = x0 - len;
  return `M${x0},${y}H${x1 + r}Q${x1},${y} ${x1},${y + r}V${y + h - r}Q${x1},${y + h} ${x1 + r},${y + h}H${x0}Z`;
}

function legendItem(kind: 'area' | 'outline' | 'dash', colour: string, name: string): HTMLElement {
  const key = el('span', { class: `key ${kind === 'area' ? 'key-area' : kind === 'dash' ? 'key-line key-dash' : 'key-outline'}` });
  key.style.setProperty('--key', colour);
  return el('span', { class: 'legend-item' }, key, name);
}

/** Сколько людей каждого поколения живы в конце каждого дня (по /v1/lineages). */
export function generationCounts(
  people: Array<{ generation: number; born_tick: number; died_tick: number | null }>,
  days: number[],
  endTick: (calendarDay: number) => number,
  maxShown: number,
): number[][] {
  const n = days.length;
  const out: number[][] = [];
  const ends = days.map(endTick);
  const firstAtOrAfter = (tick: number): number => {
    let lo = 0;
    let hi = n;
    while (lo < hi) {
      const m = (lo + hi) >> 1;
      if ((ends[m] ?? 0) >= tick) hi = m;
      else lo = m + 1;
    }
    return lo;
  };
  const diff: number[][] = [];
  for (const p of people) {
    const g = Math.min(maxShown, Math.max(0, p.generation));
    const row = (diff[g] ??= new Array<number>(n + 1).fill(0));
    const a = firstAtOrAfter(p.born_tick);
    const b = p.died_tick === null ? n : firstAtOrAfter(p.died_tick);
    if (b <= a) continue;
    row[a] = (row[a] ?? 0) + 1;
    row[b] = (row[b] ?? 0) - 1;
  }
  for (let g = 0; g < diff.length; g++) {
    const row = diff[g];
    const vals = new Array<number>(n).fill(0);
    if (row) {
      let acc = 0;
      for (let i = 0; i < n; i++) {
        acc += row[i] ?? 0;
        vals[i] = acc;
      }
    }
    out.push(vals);
  }
  return out;
}
