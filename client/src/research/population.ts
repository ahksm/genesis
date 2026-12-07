// Population register: every living agent in one sortable table, with the
// facts a researcher needs at a glance — sex, life stage, date of birth, age,
// what it is doing and the rule of its brain that chose it, the body values
// in numbers, health marks and position. The dead are listed below, from the
// death events. Rows open the agent record; the table exports to CSV.

import { MARK_INCUBATING, MARK_INFECTIOUS, MARK_INJURED, MARK_SICK, type FrameAgent, type WorldEvent } from '../api';
import type { WorldCalendar } from '../calendar';
import { button, clear, el, setText } from '../dom';
import { agentName, healthShare, toPercent } from '../format';
import { store } from '../state';
import { actionWord, ageText, csvDownload, stageWord } from './words';

const UPDATE_MS = 500;
const CRITICAL = 800000;
const DEAD_ROWS = 300;

type Filter = 'all' | 'critical' | 'ill' | 'asleep' | 'young' | 'pregnant';

const FILTERS: Array<{ key: Filter; label: string; title: string; test: (a: FrameAgent) => boolean }> = [
  { key: 'all', label: 'All', title: 'All living agents', test: () => true },
  { key: 'critical', label: 'Critical need', title: 'Hunger or thirst ≥ 80 %, energy ≤ 20 %, or out of its comfortable temperature', test: (a) => needRank(a) >= CRITICAL },
  { key: 'ill', label: 'Ill or injured', title: 'Symptoms, a hidden infection or an open wound', test: (a) => (a.marks & (MARK_SICK | MARK_INCUBATING | MARK_INJURED)) !== 0 },
  { key: 'asleep', label: 'Asleep', title: 'Agents asleep now', test: (a) => a.asleep },
  { key: 'young', label: 'Under 16', title: 'Infants, children and adolescents', test: (a) => a.stage === 'infant' || a.stage === 'child' || a.stage === 'adolescent' },
  { key: 'pregnant', label: 'Pregnant', title: 'Pregnant (the observer knows from conception)', test: (a) => a.pregnant },
];

function needRank(a: FrameAgent): number {
  switch (a.need) {
    case 'hunger':
      return a.hunger;
    case 'thirst':
      return a.thirst;
    case 'energy':
      return 1000000 - a.energy;
    case 'cold':
    case 'heat':
      return 1000000;
    default:
      return 0;
  }
}

interface Col {
  key: string;
  label: string;
  title: string;
  num?: boolean;
  cls?: string;
  /** Sort value. */
  sort: (a: FrameAgent) => number | string;
  /** Cell content. */
  cell: (a: FrameAgent, td: HTMLTableCellElement) => void;
  /** Value for CSV. */
  csv: (a: FrameAgent) => string | number;
}

function bar(td: HTMLTableCellElement, value: number, colour: string, worseHigh: boolean): void {
  const p = toPercent(value);
  const bad = worseHigh ? p >= 80 : p <= 20;
  td.className = `num${bad ? ' bad' : ''}`;
  td.append(`${p}`, el('span', { class: 'cell-bar' }, el('i', { attrs: { style: `width:${p}%;background:${colour}` } })));
}

function tags(a: FrameAgent): Array<{ text: string; cls: string; title: string }> {
  const out: Array<{ text: string; cls: string; title: string }> = [];
  const m = a.marks ?? 0;
  if (m & MARK_SICK) out.push({ text: 'ill', cls: 'bad', title: 'Has symptoms of a disease' });
  else if (m & MARK_INCUBATING) out.push({ text: 'infected', cls: 'warn', title: 'Infected, no symptoms yet' });
  if (m & MARK_INFECTIOUS) out.push({ text: 'infectious', cls: 'bad', title: 'Can infect others now (only the observer sees this)' });
  if (m & MARK_INJURED) out.push({ text: 'wound', cls: 'bad', title: 'An open wound' });
  if (a.pregnant) out.push({ text: a.pregnancy_visible ? 'pregnant' : 'pregnant (not visible)', cls: 'info', title: 'Pregnant' });
  if (a.carried_by !== null && a.carried_by !== undefined) out.push({ text: `carried by ${agentName(a.carried_by)}`, cls: '', title: '' });
  if (a.carrying !== null && a.carrying !== undefined) out.push({ text: `carries ${agentName(a.carrying)}`, cls: '', title: '' });
  return out;
}

export class PopulationView {
  private readonly body: HTMLTableSectionElement;
  private readonly head: HTMLTableRowElement;
  private readonly countEl: HTMLElement;
  private readonly deadBody: HTMLTableSectionElement;
  private readonly deadCount: HTMLElement;
  private readonly search: HTMLInputElement;
  private readonly filterBtns = new Map<Filter, HTMLButtonElement>();
  private readonly cols: Col[];
  private filter: Filter = 'all';
  private sortKey = 'id';
  private desc = false;
  private timer: number | null = null;
  private last = 0;
  private deadDirty = true;

  constructor(root: HTMLElement, calendar: WorldCalendar) {
    const cal = calendar;
    const bornDay = (a: FrameAgent): number | null => {
      const today = store.frame?.date?.calendar_day;
      if (today === undefined || a.age_days === undefined) return null;
      return today - a.age_days;
    };
    this.cols = [
      { key: 'id', label: 'ID', title: 'Agent number', sort: (a) => a.id, cell: (a, td) => { td.className = 'id'; td.textContent = agentName(a.id); }, csv: (a) => agentName(a.id) },
      { key: 'sex', label: 'Sex', title: 'Sex', sort: (a) => a.sex, cell: (a, td) => { td.textContent = a.sex === 'female' ? 'F' : 'M'; }, csv: (a) => a.sex },
      { key: 'stage', label: 'Stage', title: 'Life stage', sort: (a) => a.age_days ?? 0, cell: (a, td) => { td.textContent = stageWord(a.stage); }, csv: (a) => a.stage },
      {
        key: 'born', label: 'Born', title: 'Date of birth (world calendar); before year 1 for founders older than the world', sort: (a) => -(a.age_days ?? 0),
        cell: (a, td) => { const d = bornDay(a); td.className = 'mono'; td.textContent = d === null ? '—' : d < 0 ? 'before yr 1' : cal.compactText(d); },
        csv: (a) => { const d = bornDay(a); return d === null ? '' : d < 0 ? `before year 1 (${d} days)` : cal.dateText(d); },
      },
      { key: 'age', label: 'Age', title: 'Age now', num: true, sort: (a) => a.age_days ?? 0, cell: (a, td) => { td.className = 'num'; td.textContent = ageText(a.age_days); }, csv: (a) => a.age_days ?? '' },
      { key: 'action', label: 'Doing', title: 'Action of this minute', sort: (a) => actionWord(a), cell: (a, td) => { td.textContent = actionWord(a); }, csv: (a) => actionWord(a) },
      {
        key: 'why', label: 'Why (rule of its brain)', title: 'The rule of the agent’s brain that chose this action (docs/decision-log.md). Open the record for the full trail.', sort: (a) => a.why_text ?? '',
        cell: (a, td) => { td.className = 'wrap'; td.textContent = a.why_text ?? '—'; if (!a.why_text) td.classList.add('dim'); }, csv: (a) => a.why_text ?? '',
      },
      { key: 'hunger', label: 'Hunger', title: 'Hunger, % of the scale (higher is worse)', num: true, sort: (a) => a.hunger, cell: (a, td) => bar(td, a.hunger, 'var(--hunger)', true), csv: (a) => toPercent(a.hunger) },
      { key: 'thirst', label: 'Thirst', title: 'Thirst, % of the scale (higher is worse)', num: true, sort: (a) => a.thirst, cell: (a, td) => bar(td, a.thirst, 'var(--thirst)', true), csv: (a) => toPercent(a.thirst) },
      { key: 'energy', label: 'Energy', title: 'Energy, % (lower is worse)', num: true, sort: (a) => a.energy, cell: (a, td) => bar(td, a.energy, 'var(--energy)', false), csv: (a) => toPercent(a.energy) },
      { key: 'health', label: 'Health', title: 'Health, % of the most this body can have now', num: true, sort: (a) => healthShare(a.health, a.health_max), cell: (a, td) => bar(td, healthShare(a.health, a.health_max), 'var(--health)', false), csv: (a) => toPercent(healthShare(a.health, a.health_max)) },
      {
        key: 'marks', label: 'Condition', title: 'Illness, wound, pregnancy, carrying', sort: (a) => a.marks * 2 + (a.pregnant ? 1 : 0),
        cell: (a, td) => { for (const t of tags(a)) td.append(el('span', { class: `tag ${t.cls}`, text: t.text, title: t.title })); },
        csv: (a) => tags(a).map((t) => t.text).join('; '),
      },
      { key: 'mother', label: 'Mother', title: 'Mother, for children under 12', sort: (a) => a.mother ?? -1, cell: (a, td) => { td.className = 'mono'; td.textContent = a.mother !== null && a.mother !== undefined ? agentName(a.mother) : ''; }, csv: (a) => (a.mother !== null && a.mother !== undefined ? agentName(a.mother) : '') },
      { key: 'pos', label: 'Cell (x, y)', title: 'Position on the world grid', num: true, sort: (a) => a.x * 100000 + a.y, cell: (a, td) => { td.className = 'num'; td.textContent = `${a.x}, ${a.y}`; }, csv: (a) => `${a.x} ${a.y}` },
    ];

    const filters = el('div', { class: 'seg' });
    for (const f of FILTERS) {
      const b = button(f.label, () => this.setFilter(f.key), 'seg-btn');
      b.title = f.title;
      this.filterBtns.set(f.key, b);
      filters.append(b);
    }
    this.search = el('input', { class: 'search', attrs: { type: 'search', placeholder: 'Find agent: A12, 12…', 'aria-label': 'Find agent' } });
    this.search.addEventListener('input', () => this.render());
    const exportBtn = button('Export CSV', () => this.exportCsv(), 'btn btn-small');
    this.countEl = el('div', { class: 'view-sub' });
    root.append(
      el('div', { class: 'view-head' }, el('div', null, el('h2', { class: 'view-title', text: 'Population register' }), this.countEl), el('div', { class: 'view-tools' }, this.search, filters, exportBtn)),
    );
    this.head = el('tr');
    for (const c of this.cols) {
      const th = el('th', { text: c.label, title: c.title });
      if (c.num) th.classList.add('num');
      th.dataset['key'] = c.key;
      th.addEventListener('click', () => {
        if (this.sortKey === c.key) this.desc = !this.desc;
        else {
          this.sortKey = c.key;
          this.desc = c.num === true && c.key !== 'age' && c.key !== 'pos';
        }
        this.render();
      });
      this.head.append(th);
    }
    this.body = el('tbody');
    root.append(el('div', { class: 'dtable-wrap' }, el('table', { class: 'dtable' }, el('thead', null, this.head), this.body)));
    root.append(
      el('div', {
        class: 'table-foot',
        text: 'Values are those of the latest frame of the world (live, even while the map shows a replay). Hunger and thirst: higher is worse; energy and health: lower is worse; red marks a critical level. “Why” is the rule of the agent’s brain recorded with this minute’s action.',
      }),
    );
    this.deadCount = el('div', { class: 'view-sub' });
    this.deadBody = el('tbody');
    root.append(
      el('div', { class: 'view-head', attrs: { style: 'margin-top:22px' } }, el('div', null, el('h2', { class: 'view-title', text: 'Deceased' }), this.deadCount)),
      el(
        'div',
        { class: 'dtable-wrap' },
        el('table', { class: 'dtable' }, el('thead', null, el('tr', null, ...['ID', 'Died', 'Record of death'].map((t) => el('th', { class: 'nosort', text: t })))), this.deadBody),
      ),
    );
    this.setFilter('all');
    store.on('frame', () => this.schedule());
    store.on('tab', () => this.schedule());
    store.on('select', () => this.render());
    store.on('events', (evs) => {
      if (evs.some((e) => e.kind === 'died')) {
        this.deadDirty = true;
        this.schedule();
      }
    });
  }

  private get visible(): boolean {
    return store.tab === 'agents' && document.visibilityState === 'visible';
  }

  private setFilter(f: Filter): void {
    this.filter = f;
    for (const [k, b] of this.filterBtns) b.classList.toggle('active', k === f);
    this.render();
  }

  private schedule(): void {
    if (!this.visible || this.timer !== null) return;
    const wait = Math.max(0, UPDATE_MS - (performance.now() - this.last));
    this.timer = window.setTimeout(() => {
      this.timer = null;
      this.render();
    }, wait);
  }

  private rows(): FrameAgent[] {
    const f = store.frame;
    if (!f) return [];
    const test = FILTERS.find((x) => x.key === this.filter)?.test ?? (() => true);
    const q = this.search.value.trim().toLowerCase().replace(/^a/, '');
    const col = this.cols.find((c) => c.key === this.sortKey) ?? this.cols[0];
    const list = f.agents.filter((a) => test(a) && (q === '' || String(a.id).startsWith(q)));
    if (col) {
      list.sort((a, b) => {
        const x = col.sort(a);
        const y = col.sort(b);
        const r = typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y));
        return (this.desc ? -r : r) || a.id - b.id;
      });
    }
    return list;
  }

  private render(): void {
    if (!this.visible) return;
    this.last = performance.now();
    const f = store.frame;
    for (const th of this.head.children) {
      const h = th as HTMLElement;
      h.classList.toggle('sorted', h.dataset['key'] === this.sortKey);
      h.classList.toggle('desc', h.dataset['key'] === this.sortKey && this.desc);
    }
    const rows = this.rows();
    setText(this.countEl, f ? `${f.alive} alive, ${f.dead} dead · ${rows.length} shown · ${f.time_text}` : 'Waiting for the first frame…');
    clear(this.body);
    for (const a of rows) {
      const tr = el('tr');
      if (a.id === store.selected) tr.classList.add('selected');
      for (const c of this.cols) {
        const td = el('td');
        c.cell(a, td);
        tr.append(td);
      }
      tr.addEventListener('click', () => {
        store.select(a.id);
        store.inspect();
      });
      tr.addEventListener('dblclick', () => {
        store.select(a.id, true);
        store.setTab('map');
      });
      this.body.append(tr);
    }
    if (this.deadDirty) this.renderDead();
  }

  private renderDead(): void {
    this.deadDirty = false;
    const deaths: WorldEvent[] = store.events.filter((e) => e.kind === 'died' && e.agent !== null);
    setText(this.deadCount, `${deaths.length} deaths in the event log${deaths.length > DEAD_ROWS ? `, the latest ${DEAD_ROWS} shown` : ''}`);
    clear(this.deadBody);
    for (const e of deaths.slice(-DEAD_ROWS).reverse()) {
      const id = e.agent ?? 0;
      const tr = el('tr', { class: 'dead' }, el('td', { class: 'id', text: agentName(id) }), el('td', { class: 'mono', text: e.time_text }), el('td', { class: 'wrap', text: e.text }));
      tr.addEventListener('click', () => {
        store.select(id);
        store.inspect();
      });
      this.deadBody.append(tr);
    }
  }

  private exportCsv(): void {
    const f = store.frame;
    if (!f) return;
    const rows: Array<Array<string | number>> = [this.cols.map((c) => c.label)];
    for (const a of this.rows()) rows.push(this.cols.map((c) => c.csv(a)));
    csvDownload(`population-tick-${f.tick}.csv`, rows);
  }
}
