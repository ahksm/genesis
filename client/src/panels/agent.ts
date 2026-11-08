// Вкладка «Агент»: тело, потребности, помощь через консоль, память, последние события.

import { api, ApiError, type AgentDetail, type FrameAgent, type Need } from '../api';
import { button, clear, el, setText } from '../dom';
import { agentName, formatInt, formatPercent, toPercent } from '../format';
import { store } from '../state';

interface Bar {
  fill: HTMLElement;
  value: HTMLElement;
}

type BodyKey = 'hunger' | 'thirst' | 'energy' | 'health';

const BARS: Array<{ key: BodyKey; label: string; hint: string; cls: string }> = [
  { key: 'hunger', label: 'Голод', hint: 'больше — хуже', cls: 'bar-hunger' },
  { key: 'thirst', label: 'Жажда', hint: 'больше — хуже', cls: 'bar-thirst' },
  { key: 'energy', label: 'Силы', hint: 'больше — лучше', cls: 'bar-energy' },
  { key: 'health', label: 'Здоровье', hint: 'больше — лучше', cls: 'bar-health' },
];

const NEED_WORDS: Record<string, string> = { hunger: 'голод', thirst: 'жажда', energy: 'усталость' };

/** Кнопки помощи: каждая создаёт предложение tend_agent в консоли оператора. */
const CARE: Array<{ need: Need; label: string; title: string }> = [
  { need: 'hunger', label: 'Накормить', title: 'Голод станет 0 %' },
  { need: 'thirst', label: 'Напоить', title: 'Жажда станет 0 %' },
  { need: 'energy', label: 'Дать отдохнуть', title: 'Силы станут 100 %; спящий агент поспит дальше' },
];

/** Создаёт предложение и открывает консоль; возвращает текст ошибки или null. */
export type Tend = (agent: number, need: Need) => Promise<string | null>;

const ACTIONS: Record<string, string> = {
  idle: 'стоит на месте',
  move: 'идёт',
  eat: 'ест',
  drink: 'пьёт',
  sleep: 'спит',
};

interface View {
  id: number;
  token: HTMLElement;
  title: HTMLElement;
  stateChip: HTMLElement;
  pos: HTMLElement;
  age: HTMLElement;
  gen: HTMLElement;
  action: HTMLElement;
  bars: Record<BodyKey, Bar>;
  barsBox: HTMLElement;
  care: HTMLElement;
  careButtons: HTMLButtonElement[];
  careError: HTMLElement;
  memory: HTMLElement;
  death: HTMLElement;
  events: HTMLElement;
  error: HTMLElement;
  eventsKey: string;
}

export class AgentPanel {
  private readonly root: HTMLElement;
  private readonly centerOn: (id: number) => void;
  private readonly tend: Tend;
  private careBusy = false;
  private view: View | null = null;
  private detail: AgentDetail | null = null;
  private timer: number | null = null;
  private abort: AbortController | null = null;

  constructor(root: HTMLElement, centerOn: (id: number) => void, tend: Tend) {
    this.root = root;
    this.centerOn = centerOn;
    this.tend = tend;
    store.on('select', ({ id }) => this.show(id));
    store.on('frame', () => this.renderBody());
    store.on('auth', () => this.renderBody());
    store.on('offline', () => this.renderBody());
    store.on('tab', () => this.syncPolling());
    document.addEventListener('visibilitychange', () => this.syncPolling());
    this.show(null);
  }

  private show(id: number | null): void {
    this.detail = null;
    this.abort?.abort();
    this.abort = null;
    clear(this.root);
    if (id === null) {
      this.view = null;
      this.root.append(el('div', { class: 'empty-hint', text: 'Нажмите на агента на карте' }));
      this.syncPolling();
      return;
    }
    const bars = {} as Record<BodyKey, Bar>;
    const barsBox = el('div', { class: 'bars' });
    for (const b of BARS) {
      const fill = el('div', { class: `bar-fill ${b.cls}` });
      const value = el('span', { class: 'bar-value', text: '—' });
      barsBox.append(
        el(
          'div',
          { class: 'bar-row' },
          el('div', { class: 'bar-head' }, el('span', { class: 'bar-label', text: b.label }), el('span', { class: 'bar-hint', text: b.hint }), value),
          el('div', { class: 'bar-track' }, fill),
        ),
      );
      bars[b.key] = { fill, value };
    }
    const careError = el('div', { class: 'error-box', hidden: true });
    const careButtons = CARE.map((c) => {
      const b = button(c.label, () => void this.care(id, c.need), 'btn btn-small');
      b.title = `${c.title}. Сначала появится предложение в консоли оператора.`;
      return b;
    });
    const care = el(
      'div',
      { class: 'care', hidden: true },
      el('div', { class: 'care-buttons' }, ...careButtons),
      el('div', { class: 'hint', text: 'Команда появится в консоли оператора; мир изменится после «Подтвердить».' }),
      careError,
    );
    const v: View = {
      id,
      token: el('div', { class: 'agent-token' }),
      title: el('span', { class: 'agent-id', text: agentName(id) }),
      stateChip: el('span', { class: 'chip', text: '…' }),
      pos: el('span', { text: '—' }),
      age: el('span', { text: '—' }),
      gen: el('span', { text: '—' }),
      action: el('span', { text: '—' }),
      bars,
      barsBox,
      care,
      careButtons,
      careError,
      memory: el('div', { class: 'memory', text: '…' }),
      death: el('div', { class: 'death', hidden: true }),
      events: el('ol', { class: 'recent' }),
      error: el('div', { class: 'error-box', hidden: true }),
      eventsKey: '',
    };
    this.view = v;
    const showBtn = button('Показать на карте', () => this.centerOn(id), 'btn btn-small');
    this.root.append(
      el('div', { class: 'agent-head' }, v.token, v.title, v.stateChip, showBtn),
      v.error,
      el(
        'dl',
        { class: 'facts' },
        el('dt', { text: 'Где' }),
        el('dd', null, v.pos),
        el('dt', { text: 'Сейчас' }),
        el('dd', null, v.action),
        el('dt', { text: 'Возраст' }),
        el('dd', null, v.age),
        el('dt', { text: 'Поколение' }),
        el('dd', null, v.gen),
      ),
      v.death,
      barsBox,
      care,
      el('h3', { class: 'section-title', text: 'Память' }),
      v.memory,
      el('h3', { class: 'section-title', text: 'Последние события' }),
      v.events,
    );
    this.renderBody();
    this.syncPolling();
    void this.refresh();
  }

  private syncPolling(): void {
    const want = this.view !== null && store.tab === 'agent' && document.visibilityState === 'visible';
    if (want && this.timer === null) {
      this.timer = window.setInterval(() => void this.refresh(), 1000);
      void this.refresh();
    } else if (!want && this.timer !== null) {
      clearInterval(this.timer);
      this.timer = null;
    }
  }

  private async refresh(): Promise<void> {
    const v = this.view;
    if (!v) return;
    if (this.abort) return; // прошлый запрос ещё идёт
    const ctrl = new AbortController();
    this.abort = ctrl;
    try {
      const d = await api.agent(v.id, ctrl.signal);
      if (this.view !== v) return;
      this.detail = d;
      v.error.hidden = true;
      this.renderDetail(v, d);
    } catch (e) {
      if (ctrl.signal.aborted || this.view !== v) return;
      v.error.hidden = false;
      if (e instanceof ApiError && e.status === 404) setText(v.error, `Агента ${agentName(v.id)} нет в этом мире.`);
      else setText(v.error, e instanceof ApiError ? e.message : 'Не удалось получить данные агента.');
    } finally {
      if (this.abort === ctrl) this.abort = null;
    }
  }

  /** Тело — из каждого кадра (если агент жив), иначе из /v1/agents/{id}. */
  private renderBody(): void {
    const v = this.view;
    if (!v) return;
    const live: FrameAgent | undefined = store.agent(v.id);
    const d = this.detail;
    const src = live ?? d;
    if (!src) return;
    const alive = live ? true : d ? d.alive : true;
    setText(v.pos, `(${src.x}, ${src.y})`);
    const state = !alive ? 'умер' : src.asleep ? 'спит' : 'бодрствует';
    setText(v.stateChip, state);
    v.stateChip.className = `chip ${!alive ? 'chip-dead' : src.asleep ? 'chip-sleep' : 'chip-awake'}`;
    v.token.className = `agent-token need-${live?.need ?? 'none'}${!alive ? ' dead' : src.asleep ? ' asleep' : ''}`;
    v.token.title = live?.need ? `самая острая потребность: ${NEED_WORDS[live.need]}` : 'острых потребностей нет';
    setText(v.action, !alive ? '—' : live ? (ACTIONS[live.action] ?? live.action) : src.asleep ? 'спит' : '—');
    // Тело умершего не хранится: о нём говорит причина смерти.
    v.barsBox.hidden = !alive;
    // Помочь можно только живому.
    v.care.hidden = !alive;
    for (const b of v.careButtons) b.disabled = !store.controlsEnabled || this.careBusy;
    if (!alive) return;
    for (const b of BARS) {
      const value = src[b.key];
      if (value === null) continue;
      const bar = v.bars[b.key];
      bar.fill.style.width = `${toPercent(value)}%`;
      setText(bar.value, formatPercent(value));
      if (b.key === 'health') bar.fill.classList.toggle('low', value < 300000);
    }
  }

  private async care(id: number, need: Need): Promise<void> {
    const v = this.view;
    if (!v || this.careBusy) return;
    this.careBusy = true;
    v.careError.hidden = true;
    this.renderBody();
    try {
      const error = await this.tend(id, need);
      if (this.view === v && error !== null) {
        v.careError.hidden = false;
        setText(v.careError, error);
      }
    } finally {
      this.careBusy = false;
      this.renderBody();
    }
  }

  private renderDetail(v: View, d: AgentDetail): void {
    setText(v.age, d.age_text);
    setText(v.gen, d.generation === null ? '—' : formatInt(d.generation));
    if (d.memory) {
      setText(v.memory, `мест с водой: ${formatInt(d.memory.water_places)} · мест с едой: ${formatInt(d.memory.food_places)}`);
    } else {
      setText(v.memory, 'нет данных');
    }
    if (d.death) {
      v.death.hidden = false;
      setText(v.death, d.death.text);
    } else {
      v.death.hidden = true;
    }
    const evs = [...d.recent_events].sort((a, b) => b.id - a.id);
    const key = evs.map((e) => e.id).join(',');
    if (key !== v.eventsKey) {
      v.eventsKey = key;
      clear(v.events);
      if (evs.length === 0) v.events.append(el('li', { class: 'muted', text: 'Пока ничего.' }));
      for (const e of evs) {
        v.events.append(el('li', null, el('span', { class: 'ev-time', text: e.time_text }), el('span', { class: 'ev-text', text: e.text })));
      }
    }
    this.renderBody();
  }
}
