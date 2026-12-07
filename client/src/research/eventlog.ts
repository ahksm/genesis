// Event log: the world's events as a table — time, tick, agent, kind and the
// record — with filters, search by agent, CSV export, and a «Why?» row under
// any event: what the agent was doing before it and which rule of its brain
// chose that (the decision log), and for deaths, illness and collapses the
// chain of causes the world recorded.

import { api, ApiError, type WorldEvent } from '../api';
import { button, clear, el, setText } from '../dom';
import { agentName } from '../format';
import { store } from '../state';
import { csvDownload } from './words';

const MAX_ROWS = 1500;
/** Minutes of decisions shown before an event. */
const BEFORE_TICKS = 180;
/** Events whose causes the world records as a chain (/v1/events/{id}/why). */
const CHAIN_KINDS = new Set(['died', 'collapsed', 'fell_ill', 'infected']);

type Level = 'all' | 'important' | 'deaths';

const LEVELS: Array<{ key: Level; label: string; title: string }> = [
  { key: 'all', label: 'All', title: 'All notable events' },
  { key: 'important', label: 'Important', title: 'Important and critical events' },
  { key: 'deaths', label: 'Deaths', title: 'Deaths only' },
];

const KIND_WORDS: Record<string, string> = {
  spawned: 'appeared',
  fell_asleep: 'fell asleep',
  woke_up: 'woke up',
  collapsed: 'collapsed',
  ate: 'ate',
  drank: 'drank',
  need_critical: 'critical need',
  need_relieved: 'need relieved',
  died: 'death',
  command_applied: 'operator command',
  command_rejected: 'command rejected',
  infected: 'infected',
  fell_ill: 'fell ill',
  recovered: 'recovered',
  injured: 'injured',
  wound_healed: 'wound healed',
  became_elder: 'became elder',
  mated: 'mated',
  conceived: 'conceived',
  pregnancy_noticed: 'pregnancy noticed',
  born: 'birth',
  miscarried: 'miscarriage',
  weaned: 'weaned',
  became_adult: 'came of age',
};
const IMPORTANCE = ['routine', 'notable', 'important', 'critical'];

export function kindWord(kind: string): string {
  return KIND_WORDS[kind] ?? kind.replace(/_/g, ' ');
}

function passes(e: WorldEvent, level: Level, kind: string, agent: number | null): boolean {
  // A pair is one event per partner: the log keeps the one of the lower number.
  const partner = e.related?.[0];
  if (e.kind === 'mated' && e.agent !== null && partner !== undefined && e.agent > partner) return false;
  if (e.kind === 'chunk_discovered') return false;
  if (kind !== '' && e.kind !== kind) return false;
  if (agent !== null && e.agent !== agent && !(e.related ?? []).includes(agent)) return false;
  switch (level) {
    case 'all':
      return e.importance >= 1;
    case 'important':
      return e.importance >= 2;
    case 'deaths':
      return e.kind === 'died';
  }
}

export class EventLogView {
  private readonly body: HTMLTableSectionElement;
  private readonly countEl: HTMLElement;
  private readonly kindSel: HTMLSelectElement;
  private readonly search: HTMLInputElement;
  private readonly levelBtns = new Map<Level, HTMLButtonElement>();
  private level: Level = 'all';
  private open: number | null = null;
  private dirty = true;
  private kinds = new Set<string>();

  constructor(root: HTMLElement) {
    const seg = el('div', { class: 'seg' });
    for (const l of LEVELS) {
      const b = button(l.label, () => {
        this.level = l.key;
        this.render();
      }, 'seg-btn');
      b.title = l.title;
      this.levelBtns.set(l.key, b);
      seg.append(b);
    }
    this.kindSel = el('select', { class: 'sel', attrs: { 'aria-label': 'Kind of event' } });
    this.kindSel.append(el('option', { text: 'Every kind', attrs: { value: '' } }));
    this.kindSel.addEventListener('change', () => this.render());
    this.search = el('input', { class: 'search', attrs: { type: 'search', placeholder: 'Agent: A12', 'aria-label': 'Events of agent' } });
    this.search.addEventListener('input', () => this.render());
    this.countEl = el('div', { class: 'view-sub' });
    root.append(
      el(
        'div',
        { class: 'view-head' },
        el('div', null, el('h2', { class: 'view-title', text: 'Event log' }), this.countEl),
        el('div', { class: 'view-tools' }, this.search, this.kindSel, seg, button('Export CSV', () => this.exportCsv(), 'btn btn-small')),
      ),
    );
    this.body = el('tbody');
    const head = el('tr', null, ...['Time', 'Tick', 'Agent', 'Kind', 'Record', ''].map((t, i) => el('th', { class: `nosort${i === 1 ? ' num' : ''}`, text: t })));
    root.append(el('div', { class: 'dtable-wrap' }, el('table', { class: 'dtable' }, el('thead', null, head), this.body)));
    root.append(
      el('div', {
        class: 'table-foot',
        text: '“Why?” opens what the agent did in the three hours before the event and the rule of its brain behind each action, as written in the world’s input log; for deaths, illnesses and collapses also the chain of causes the world recorded. Nothing there is inferred by the page.',
      }),
    );
    store.on('events', (evs) => {
      for (const e of evs) this.addKind(e.kind);
      this.dirty = true;
      if (store.tab === 'events') this.render();
    });
    store.on('tab', (t) => {
      if (t === 'events' && this.dirty) this.render();
    });
    for (const e of store.events) this.addKind(e.kind);
  }

  private addKind(kind: string): void {
    if (this.kinds.has(kind) || kind === 'chunk_discovered') return;
    this.kinds.add(kind);
    const opts = [...this.kinds].sort((a, b) => kindWord(a).localeCompare(kindWord(b)));
    const cur = this.kindSel.value;
    clear(this.kindSel);
    this.kindSel.append(el('option', { text: 'Every kind', attrs: { value: '' } }));
    for (const k of opts) this.kindSel.append(el('option', { text: kindWord(k), attrs: { value: k } }));
    this.kindSel.value = cur;
  }

  private agentFilter(): number | null {
    const q = this.search.value.trim().replace(/^a/i, '');
    if (q === '') return null;
    const n = Number(q);
    return Number.isInteger(n) ? n : null;
  }

  private shown(): WorldEvent[] {
    const out: WorldEvent[] = [];
    const agent = this.agentFilter();
    const evs = store.events;
    for (let i = evs.length - 1; i >= 0 && out.length < MAX_ROWS; i--) {
      const e = evs[i];
      if (e && passes(e, this.level, this.kindSel.value, agent)) out.push(e);
    }
    return out;
  }

  private render(): void {
    if (store.tab !== 'events') return;
    this.dirty = false;
    for (const [k, b] of this.levelBtns) b.classList.toggle('active', k === this.level);
    const rows = this.shown();
    setText(this.countEl, `${rows.length}${rows.length >= MAX_ROWS ? '+' : ''} events shown · ${store.events.length} kept in this page`);
    const scroll = this.body.closest('.view')?.scrollTop ?? 0;
    clear(this.body);
    for (const e of rows) {
      const imp = Math.max(0, Math.min(3, e.importance));
      const tr = el(
        'tr',
        { class: `imp-${imp}` },
        el('td', { class: 'mono', text: e.time_text }),
        el('td', { class: 'num dim', text: String(e.tick) }),
        el('td', { class: 'id', text: e.agent !== null ? agentName(e.agent) : '' }),
        el('td', { class: imp >= 3 ? 'bad' : imp >= 2 ? 'warn' : '', text: kindWord(e.kind), title: IMPORTANCE[imp] ?? '' }),
        el('td', { class: 'wrap', text: e.text }),
      );
      const whyTd = el('td');
      if (e.agent !== null) {
        whyTd.append(button(this.open === e.id ? 'Hide' : 'Why?', (ev) => {
          ev.stopPropagation();
          this.open = this.open === e.id ? null : e.id;
          this.render();
        }, 'btn btn-small'));
        const id = e.agent;
        tr.addEventListener('click', () => {
          store.select(id);
          store.inspect();
        });
      }
      tr.append(whyTd);
      this.body.append(tr);
      if (this.open === e.id) {
        const box = el('div', { class: 'why-box', text: 'Loading…' });
        this.body.append(el('tr', { class: 'why-row' }, el('td', { attrs: { colspan: '6' } }, box)));
        void this.fillWhy(box, e);
      }
    }
    const view = this.body.closest('.view');
    if (view) view.scrollTop = scroll;
  }

  private async fillWhy(box: HTMLElement, e: WorldEvent): Promise<void> {
    const parts: HTMLElement[] = [];
    try {
      if (e.agent !== null) {
        const d = await api.decisions(e.agent, { from: Math.max(0, e.tick - BEFORE_TICKS), to: e.tick });
        parts.push(el('h4', { text: `What ${agentName(e.agent)} was doing before (decision log)` }));
        if (d.runs.length === 0) parts.push(el('div', { class: 'muted', text: 'No decisions are recorded for these minutes.' }));
        else {
          const ol = el('ol');
          for (const r of d.runs) ol.append(el('li', null, el('span', { class: 'ev-time', text: r.time_text }), r.text));
          parts.push(ol);
        }
      }
      if (CHAIN_KINDS.has(e.kind)) {
        const w = await api.why(e.id);
        parts.push(el('h4', { text: 'Chain of causes (nearest first)' }));
        if (w.chain.length === 0) parts.push(el('div', { class: 'muted', text: 'The world recorded no earlier cause.' }));
        else {
          const ol = el('ol');
          for (const c of w.chain) ol.append(el('li', null, el('span', { class: 'ev-time', text: c.time_text }), c.text));
          parts.push(ol);
        }
        if (w.facts.length > 0) {
          parts.push(el('h4', { text: 'Recorded facts' }));
          const ul = el('ul');
          for (const f of w.facts) ul.append(el('li', { text: f }));
          parts.push(ul);
        }
      }
    } catch (err) {
      parts.push(el('div', { class: 'error-box', text: err instanceof ApiError ? err.message : 'Could not load the causes.' }));
    }
    clear(box);
    box.append(...parts);
  }

  private exportCsv(): void {
    const rows: Array<Array<string | number>> = [['id', 'tick', 'time', 'agent', 'kind', 'importance', 'related', 'text']];
    for (const e of this.shown()) {
      rows.push([e.id, e.tick, e.time_text, e.agent !== null ? agentName(e.agent) : '', e.kind, e.importance, (e.related ?? []).map(agentName).join(' '), e.text]);
    }
    csvDownload(`events-tick-${store.frame?.tick ?? 0}.csv`, rows);
  }
}
