// Вкладка «Агент»: что делает и почему, тело и тепло, потребности, помощь
// через консоль, память (вода, еда, дом, что любит есть), последние события.

import { api, ApiError, type AgentDetail, type FrameAgent, type Need } from '../api';
import { button, clear, el, setText } from '../dom';
import { agentName, count, formatDecimal, formatInt, formatPercent, formatTemp, toPercent } from '../format';
import { speciesHex } from '../palette';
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

const NEED_WORDS: Record<string, string> = { hunger: 'голод', thirst: 'жажда', energy: 'усталость', cold: 'холод', heat: 'жара' };

/** Кнопки помощи: каждая создаёт предложение tend_agent в консоли оператора. */
const CARE: Array<{ need: Need; label: string; title: string }> = [
  { need: 'hunger', label: 'Накормить', title: 'Голод станет 0 %' },
  { need: 'thirst', label: 'Напоить', title: 'Жажда станет 0 %' },
  { need: 'energy', label: 'Дать отдохнуть', title: 'Силы станут 100 %; спящий агент поспит дальше' },
  { need: 'cold', label: 'Согреть', title: 'Тело согреется до +37 °C и высохнет; на холоде потом снова остынет' },
  { need: 'heat', label: 'Охладить', title: 'Тело остынет до +37 °C; в жару потом снова нагреется' },
];

/** Создаёт предложение и открывает консоль; возвращает текст ошибки или null. */
export type Tend = (agent: number, need: Need) => Promise<string | null>;

const ACTIONS: Record<string, string> = {
  idle: 'стоит на месте',
  move: 'идёт',
  eat: 'ест',
  drink: 'пьёт',
  sleep: 'спит',
  rest: 'отдыхает',
};

/** Шкала ощущаемой температуры на карточке, десятые °C. */
const FELT_MIN = -100;
const FELT_MAX = 400;
/** Свет ниже этого — ночь. */
const NIGHT_LIGHT = 150;

interface View {
  id: number;
  token: HTMLElement;
  title: HTMLElement;
  stateChip: HTMLElement;
  pos: HTMLElement;
  age: HTMLElement;
  gen: HTMLElement;
  action: HTMLElement;
  why: HTMLElement;
  heat: HTMLElement;
  core: HTMLElement;
  felt: HTMLElement;
  feels: HTMLElement;
  wet: HTMLElement;
  feltMarker: HTMLElement;
  bars: Record<BodyKey, Bar>;
  barsBox: HTMLElement;
  care: HTMLElement;
  careButtons: HTMLButtonElement[];
  careError: HTMLElement;
  memory: HTMLElement;
  foods: HTMLElement;
  death: HTMLElement;
  events: HTMLElement;
  error: HTMLElement;
  eventsKey: string;
  memoryKey: string;
}

/** Что сильнее всего движет агентом сейчас — по телу и ощущениям, без догадок о целях. */
function motive(action: string, asleep: boolean, hunger: number, thirst: number, energy: number, d: AgentDetail | null): string {
  const light = store.frame?.weather?.light ?? null;
  const pct = (v: number): string => formatPercent(v);
  const felt = d?.felt_temp ?? null;
  const feels = d?.feels ?? null;
  if (asleep || action === 'sleep') {
    if (light !== null && light < NIGHT_LIGHT) return `ночь; силы ${pct(energy)}`;
    return energy < 500000 ? `устал: силы ${pct(energy)}` : `силы ${pct(energy)}`;
  }
  if (action === 'drink') return `жажда ${pct(thirst)}`;
  if (action === 'eat') return `голод ${pct(hunger)}`;
  if (action === 'rest') {
    if ((feels === 'hot' || feels === 'overheating') && felt !== null) return `пережидает жару: ощущается ${formatTemp(felt)}`;
    return `восстанавливает силы: сейчас ${pct(energy)}`;
  }
  if (feels === 'freezing' && felt !== null) return `мёрзнет: ощущается ${formatTemp(felt)}`;
  const core = d?.core_temp ?? null;
  if (feels === 'overheating' && core !== null) return `перегрелся: тело ${formatTemp(core, 1)}`;
  const fatigue = 1000000 - energy;
  const top = Math.max(thirst, hunger, fatigue);
  if (top >= 500000) {
    if (top === thirst) return `хочет пить: жажда ${pct(thirst)}`;
    if (top === hunger) return `хочет есть: голод ${pct(hunger)}`;
    return `хочет спать: силы ${pct(energy)}`;
  }
  if (feels === 'cool' && felt !== null) return `прохладно: ощущается ${formatTemp(felt)}`;
  if (feels === 'hot' && felt !== null) return `жарко: ощущается ${formatTemp(felt)}`;
  return 'ничего срочного: потребности в норме';
}

export class AgentPanel {
  private readonly root: HTMLElement;
  private readonly centerOn: (id: number) => void;
  private readonly tend: Tend;
  private readonly showCell: (x: number, y: number) => void;
  private careBusy = false;
  private view: View | null = null;
  private detail: AgentDetail | null = null;
  private timer: number | null = null;
  private abort: AbortController | null = null;

  constructor(root: HTMLElement, centerOn: (id: number) => void, tend: Tend, showCell: (x: number, y: number) => void) {
    this.root = root;
    this.centerOn = centerOn;
    this.tend = tend;
    this.showCell = showCell;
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

    // Тепло: ощущаемая температура на шкале с удобной полосой, тело, мокрота.
    const tr = store.world?.temperature;
    const low = tr?.comfort_low ?? 150;
    const high = tr?.comfort_high ?? 280;
    const at = (deci: number): number => ((Math.max(FELT_MIN, Math.min(FELT_MAX, deci)) - FELT_MIN) / (FELT_MAX - FELT_MIN)) * 100;
    const band = el('span', { class: 'felt-band' });
    band.style.left = `${at(low)}%`;
    band.style.width = `${at(high) - at(low)}%`;
    const feltMarker = el('span', { class: 'felt-marker' });
    const feels = el('span', { class: 'feels-chip', text: '—' });
    const felt = el('dd', null);
    const core = el('dd', null);
    const wet = el('dd', null);
    const heat = el(
      'div',
      { class: 'heat', hidden: true },
      el('div', { class: 'heat-head' }, el('span', { class: 'bar-label', text: 'Тепло' }), feels),
      el('div', { class: 'felt-track', title: `Удобно взрослому от ${formatTemp(low)} до ${formatTemp(high)}` }, band, feltMarker),
      el(
        'div',
        { class: 'felt-scale' },
        el('span', { text: formatTemp(FELT_MIN) }),
        el('span', { text: `удобно ${formatTemp(low)}…${formatTemp(high)}` }),
        el('span', { text: formatTemp(FELT_MAX) }),
      ),
      el('dl', { class: 'facts heat-facts' }, el('dt', { text: 'Ощущается' }), felt, el('dt', { text: 'Тело' }), core, el('dt', { text: 'Мокрый' }), wet),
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
      why: el('span', { class: 'why-line', text: '—' }),
      heat,
      felt,
      core,
      wet,
      feels,
      feltMarker,
      bars,
      barsBox,
      care,
      careButtons,
      careError,
      memory: el('div', { class: 'memory', text: '…' }),
      foods: el('div', { class: 'foods' }),
      death: el('div', { class: 'death', hidden: true }),
      events: el('ol', { class: 'recent' }),
      error: el('div', { class: 'error-box', hidden: true }),
      eventsKey: '',
      memoryKey: '',
    };
    this.view = v;
    const showBtn = button('Показать на карте', () => this.centerOn(id), 'btn btn-small');
    this.root.append(
      el('div', { class: 'agent-head' }, v.token, v.title, v.stateChip, showBtn),
      v.error,
      el(
        'dl',
        { class: 'facts' },
        el('dt', { text: 'Сейчас' }),
        el('dd', { class: 'now-line' }, v.action),
        el('dt', { text: 'Почему' }),
        el('dd', null, v.why),
        el('dt', { text: 'Где' }),
        el('dd', null, v.pos),
        el('dt', { text: 'Возраст' }),
        el('dd', null, v.age),
        el('dt', { text: 'Поколение' }),
        el('dd', null, v.gen),
      ),
      v.death,
      heat,
      barsBox,
      care,
      el('h3', { class: 'section-title', text: 'Память' }),
      v.memory,
      el('h3', { class: 'section-title', text: 'Что любит есть' }),
      v.foods,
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
    const action = live?.action ?? d?.action ?? (src.asleep ? 'sleep' : null);
    setText(v.action, !alive || action === null ? '—' : (ACTIONS[action] ?? action));
    const hunger = live?.hunger ?? d?.hunger ?? null;
    const thirst = live?.thirst ?? d?.thirst ?? null;
    const energy = live?.energy ?? d?.energy ?? null;
    const known = alive && action !== null && hunger !== null && thirst !== null && energy !== null;
    setText(v.why, known ? motive(action, src.asleep, hunger, thirst, energy, d) : '—');
    // Тело умершего не хранится: о нём говорит причина смерти.
    v.barsBox.hidden = !alive;
    v.heat.hidden = !alive || !d || d.core_temp === null;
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

  private renderHeat(v: View, d: AgentDetail): void {
    if (d.core_temp === null || d.felt_temp === null) return;
    setText(v.felt, formatTemp(d.felt_temp, 1));
    setText(v.core, `${formatTemp(d.core_temp, 1)} (норма +37 °C)`);
    const wet = d.wet ?? 0;
    setText(v.wet, wet <= 0 ? 'нет, сухой' : `${formatInt(Math.max(1, Math.round(wet / 10)))} %`);
    setText(v.feels, d.feels_text ?? '—');
    v.feels.className = `feels-chip feels-${d.feels ?? 'none'}`;
    const pos = ((Math.max(FELT_MIN, Math.min(FELT_MAX, d.felt_temp)) - FELT_MIN) / (FELT_MAX - FELT_MIN)) * 100;
    v.feltMarker.style.left = `${pos}%`;
    v.feltMarker.className = `felt-marker feels-${d.feels ?? 'none'}`;
    v.feltMarker.title = `ощущается ${formatTemp(d.felt_temp, 1)}`;
  }

  private renderMemory(v: View, d: AgentDetail): void {
    const m = d.memory;
    const key = m ? JSON.stringify(m) : 'none';
    if (key === v.memoryKey) return;
    v.memoryKey = key;
    clear(v.memory);
    clear(v.foods);
    if (!m) {
      v.memory.append(el('span', { class: 'muted', text: 'нет данных' }));
      v.foods.append(el('span', { class: 'muted', text: 'нет данных' }));
      return;
    }
    const home = el('dd', null);
    if (m.home) {
      const { x, y } = m.home;
      home.append(`(${x}, ${y}), где последний раз заснул `, button('на карте', () => this.showCell(x, y), 'btn btn-link'));
    } else {
      home.append(el('span', { class: 'muted', text: 'пока не спал' }));
    }
    v.memory.append(
      el(
        'dl',
        { class: 'facts memory-facts' },
        el('dt', { text: 'Вода' }),
        el('dd', { text: `помнит ${count(m.water_places, ['место', 'места', 'мест'])}` }),
        el('dt', { text: 'Пересохло' }),
        // Счёт с рождения: высохшее место агент забывает, а наполнившееся и снова высохшее считается ещё раз.
        el('dd', { text: m.water_dried > 0 ? `${count(m.water_dried, ['раз', 'раза', 'раз'])} с рождения находил знакомое место с водой сухим` : 'ни разу' }),
        el('dt', { text: 'Еда' }),
        el('dd', { text: `помнит ${count(m.food_places, ['место', 'места', 'мест'])}` }),
        el('dt', { text: 'Дом' }),
        home,
      ),
    );
    if (m.foods.length === 0) {
      v.foods.append(el('span', { class: 'muted', text: 'Пока ничего не пробовал. Что съедобно, агент узнаёт сам.' }));
      return;
    }
    const top = m.foods.slice(0, 5);
    const best = Math.max(1, ...top.map((f) => f.relief));
    for (const f of top) {
      const bar = el('span', { class: 'food-fill' });
      bar.style.width = `${Math.max(4, (f.relief / best) * 100)}%`;
      bar.style.background = speciesHex(f.id);
      const pct = f.relief / 10000;
      v.foods.append(
        el(
          'div',
          { class: 'food-row' },
          el('span', { class: 'food-name', text: f.name }),
          el('span', { class: 'food-value', text: `−${formatDecimal(pct, pct < 10 ? 1 : 0)} % голода за кусок` }),
          el('span', { class: 'food-track' }, bar),
          el('span', { class: 'food-hint', text: `узнал по ${count(f.bites, ['куску', 'кускам', 'кускам'])}` }),
        ),
      );
    }
    if (m.foods.length > top.length) v.foods.append(el('div', { class: 'hint', text: `и ещё ${count(m.foods.length - top.length, ['вид', 'вида', 'видов'])}` }));
  }

  private renderDetail(v: View, d: AgentDetail): void {
    setText(v.age, d.age_text);
    setText(v.gen, d.generation === null ? '—' : formatInt(d.generation));
    this.renderHeat(v, d);
    this.renderMemory(v, d);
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
