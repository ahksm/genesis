// Вкладка «События»: живая лента, фильтры и панель «Почему?».

import { api, ApiError, type WorldEvent } from '../api';
import { button, clear, el } from '../dom';
import { store } from '../state';

type Filter = 'all' | 'important' | 'deaths';

const FILTERS: Array<{ key: Filter; label: string; title: string }> = [
  { key: 'all', label: 'Все', title: 'Все заметные события' },
  { key: 'important', label: 'Важные', title: 'Важные и критические' },
  { key: 'deaths', label: 'Смерти', title: 'Только смерти' },
];

// У need_critical причин не бывает (это первое звено цепочки), поэтому без кнопки.
// У заражения и болезни цепочка ведёт к тому, от кого агент заразился.
const WHY_KINDS = new Set(['died', 'collapsed', 'fell_ill', 'infected']);
const MAX_ROWS = 2000;

function passes(e: WorldEvent, f: Filter): boolean {
  // Пару образуют двое, событие есть у каждого: в общей ленте — один раз, у меньшего номера.
  const partner = e.related?.[0];
  if (e.kind === 'mated' && e.agent !== null && partner !== undefined && e.agent > partner) return false;
  // Открытие нового квадрата местности — служебное событие: в ленте его нет (о дальних переходах говорит летопись).
  if (e.kind === 'chunk_discovered') return false;
  switch (f) {
    case 'all':
      return e.importance >= 1;
    case 'important':
      return e.importance >= 2;
    case 'deaths':
      return e.kind === 'died';
  }
}

export class EventsPanel {
  private readonly list: HTMLElement;
  private readonly why: WhyBox;
  private readonly emptyEl: HTMLElement;
  private readonly filterBtns = new Map<Filter, HTMLButtonElement>();
  private filter: Filter = 'all';
  private shownMaxId = 0;
  private readonly selectAgent: (id: number) => void;

  constructor(root: HTMLElement, selectAgent: (id: number) => void) {
    this.selectAgent = selectAgent;
    const filters = el('div', { class: 'seg filters' });
    for (const f of FILTERS) {
      const b = button(f.label, () => this.setFilter(f.key), 'seg-btn');
      b.title = f.title;
      this.filterBtns.set(f.key, b);
      filters.append(b);
    }
    this.why = new WhyBox();
    this.list = el('div', { class: 'ev-list' });
    this.emptyEl = el('div', { class: 'empty-hint', text: 'Событий пока нет.' });
    root.append(filters, this.why.root, this.emptyEl, this.list);
    this.setFilter('all');
    store.on('events', (fresh) => this.onEvents(fresh));
  }

  private setFilter(f: Filter): void {
    this.filter = f;
    for (const [k, b] of this.filterBtns) b.classList.toggle('active', k === f);
    this.renderAll();
  }

  private onEvents(fresh: WorldEvent[]): void {
    const first = fresh[0];
    if (first && first.id < this.shownMaxId) {
      this.renderAll();
      return;
    }
    // Новые сверху: вставляем по возрастанию id, каждое — в начало.
    for (const e of fresh) {
      this.shownMaxId = Math.max(this.shownMaxId, e.id);
      if (!passes(e, this.filter)) continue;
      this.list.prepend(this.row(e));
    }
    while (this.list.childElementCount > MAX_ROWS) this.list.lastElementChild?.remove();
    this.emptyEl.hidden = this.list.childElementCount > 0;
  }

  private renderAll(): void {
    clear(this.list);
    const rows: HTMLElement[] = [];
    const evs = store.events;
    for (let i = evs.length - 1; i >= 0 && rows.length < MAX_ROWS; i--) {
      const e = evs[i];
      if (e && passes(e, this.filter)) rows.push(this.row(e));
    }
    this.list.append(...rows);
    this.shownMaxId = store.lastEventId;
    this.emptyEl.hidden = rows.length > 0;
    this.emptyEl.textContent = this.filter === 'deaths' ? 'Смертей пока не было.' : 'Событий пока нет.';
  }

  private row(e: WorldEvent): HTMLElement {
    const imp = Math.max(0, Math.min(3, e.importance));
    const row = el(
      'div',
      { class: `ev imp-${imp} kind-${e.kind}` },
      el('span', { class: 'ev-mark', title: ['обычное', 'заметное', 'важное', 'критическое'][imp] ?? '' }),
      el('span', { class: 'ev-time', text: e.time_text }),
      el('span', { class: 'ev-text', text: e.text }),
    );
    if (e.agent !== null) {
      row.classList.add('clickable');
      row.title = 'Показать агента на карте';
      const agent = e.agent;
      row.addEventListener('click', () => this.selectAgent(agent));
    }
    if (WHY_KINDS.has(e.kind)) {
      const b = button(
        'Почему?',
        (ev) => {
          ev.stopPropagation();
          void this.why.open(e.id);
        },
        'btn btn-small btn-why',
      );
      row.append(b);
    }
    return row;
  }
}

/** Панель «Почему?»: цепочка причин события и факты из записей мира. */
export class WhyBox {
  readonly root = el('div', { class: 'why', hidden: true });
  private whyFor: number | null = null;

  async open(eventId: number): Promise<void> {
    this.whyFor = eventId;
    const box = this.root;
    clear(box);
    box.hidden = false;
    box.append(this.header(), el('div', { class: 'muted', text: 'Загружаю…' }));
    box.scrollIntoView({ block: 'nearest' });
    try {
      const why = await api.why(eventId);
      if (this.whyFor !== eventId) return;
      clear(box);
      box.append(
        this.header(),
        el('div', { class: 'why-event' }, el('span', { class: 'ev-time', text: why.event.time_text }), el('span', { class: 'ev-text', text: why.event.text })),
      );
      box.append(el('h4', { text: 'Причины (сначала ближайшая)' }));
      if (why.chain.length === 0) {
        box.append(el('div', { class: 'muted', text: 'Более ранних причин программа не записала.' }));
      } else {
        const ol = el('ol', { class: 'why-chain' });
        for (const c of why.chain) {
          ol.append(el('li', null, el('span', { class: 'ev-time', text: c.time_text }), el('span', { class: 'ev-text', text: c.text })));
        }
        box.append(ol);
      }
      if (why.facts.length > 0) {
        box.append(el('h4', { text: 'Факты' }));
        const ul = el('ul', { class: 'why-facts' });
        for (const f of why.facts) ul.append(el('li', { text: f }));
        box.append(ul);
      }
    } catch (err) {
      if (this.whyFor !== eventId) return;
      clear(box);
      const text = err instanceof ApiError ? err.message : 'Не удалось получить причины.';
      box.append(this.header(), el('div', { class: 'error-box', text }));
    }
  }

  close(): void {
    this.whyFor = null;
    this.root.hidden = true;
    clear(this.root);
  }

  private header(): HTMLElement {
    return el('div', { class: 'why-head' }, el('h3', { text: 'Почему?' }), button('Закрыть', () => this.close(), 'btn btn-small'));
  }
}
