// Вкладка «Агент»: кто он (пол и возраст), что делает и почему, беременность
// и дети на руках, тело и тепло, потребности, помощь через консоль, «Семья»
// (родные по записям мира, «Семейное древо»), «История жизни», здоровье
// (болезни, рана, иммунитет, самочувствие, чему научился, «Заразить» и
// «Вылечить»), память (вода, еда, дом, кого выбрал бы в пару, кого считает
// родными), что любит есть, последние события.

import { fromStartText } from '../mapapi';
import { placeText } from '../geo';
import { api, ApiError, type AgentDetail, type AgentMemory, type Command, type Condition, type Disease, type Family, type FrameAgent, type Need, type Partner, type Relative, type Story } from '../api';
import { button, clear, el, setText } from '../dom';
import { agentName, count, formatDecimal, formatInt, formatPercent, formatTemp, healthShare, NO_BREAK, toPercent } from '../format';
import { looks } from '../scene/kinlook';
import { agentLink, bySex, descendantsText, linkify, sexMark, smallChildDoing, stateWord } from '../kin';
import { diseaseHex, speciesHex } from '../palette';
import { store } from '../state';
import { buildCardFace, pageLook, renderCardFace, type CardFace } from './faces'; // [персонажи]
import { renderDossier, renderTrail } from './dossier';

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

/** Создаёт предложение команды и открывает консоль; возвращает текст ошибки или null. */
export type Propose = (command: Command) => Promise<string | null>;

/** Самочувствие на карточке: 0–1000 с сервера. */
const FEEL: Array<{ key: 'malaise' | 'pain' | 'nausea'; label: string; hint: string; cls: string; always: boolean }> = [
  { key: 'malaise', label: 'Недомогание', hint: 'насколько плохо себя чувствует', cls: 'bar-malaise', always: true },
  { key: 'pain', label: 'Боль', hint: 'от раны', cls: 'bar-pain', always: true },
  { key: 'nausea', label: 'Тошнота', hint: 'после еды или воды', cls: 'bar-nausea', always: false },
];

interface Health {
  box: HTMLElement;
  chip: HTMLElement;
  life: HTMLElement;
  list: HTMLElement;
  feel: HTMLElement;
  feelBars: Record<'malaise' | 'pain' | 'nausea', { row: HTMLElement; fill: HTMLElement; value: HTMLElement }>;
  fever: HTMLElement;
  learned: HTMLElement;
  learnedTitle: HTMLElement;
  tools: HTMLElement;
  disease: HTMLSelectElement;
  infectBtn: HTMLButtonElement;
  healBtn: HTMLButtonElement;
  offNote: HTMLElement;
  error: HTMLElement;
  key: string;
  learnedKey: string;
  optionsKey: string;
}

const ACTIONS: Record<string, string> = {
  idle: 'стоит на месте',
  move: 'идёт',
  eat: 'ест',
  drink: 'пьёт',
  sleep: 'спит',
  rest: 'отдыхает',
  mate: 'выбирает пару',
  nurse: 'кормит грудью',
  feed: 'кормит ребёнка',
  carry: 'берёт ребёнка на руки',
  put_down: 'опускает ребёнка',
};

/** Шкала ощущаемой температуры на карточке, десятые °C. */
const FELT_MIN = -100;
const FELT_MAX = 400;
/** Свет ниже этого — ночь: как у мозга агентов (NIGHT в genesis-brain); луна даёт до 200, день — от 400. */
const NIGHT_LIGHT = 300;

interface View {
  id: number;
  token: HTMLElement;
  /** [персонажи] Портрет, строка «Выражение» и облик. */
  face: CardFace;
  title: HTMLElement;
  stateChip: HTMLElement;
  who: HTMLElement;
  pos: HTMLElement;
  action: HTMLElement;
  /** Беременность, молоко, ребёнок на руках — строками сервера. */
  lifeLines: HTMLElement;
  family: HTMLElement;
  story: HTMLElement;
  others: HTMLElement;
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
  health: Health;
  memory: HTMLElement;
  foods: HTMLElement;
  death: HTMLElement;
  events: HTMLElement;
  error: HTMLElement;
  eventsKey: string;
  memoryKey: string;
  lifeKey: string;
  familyKey: string;
  othersKey: string;
  storyKey: string;
  /** Вся история или только начало и последние записи. */
  storyAll: boolean;
  story_: Story | null;
  storyAt: number;
  storyBusy: boolean;
  /** The dossier and the «Why?» trail, and when they were last asked for. */
  dossier: HTMLElement;
  trail: HTMLElement;
  whyAt: number;
  whyBusy: boolean;
  /** The latest recorded cause, for the «Почему» line. */
  whyNow: string | null;
}

/** The dossier and the «Why?» trail are asked for at most this often, ms. */
const WHY_GAP_MS = 2000;

/** Сколько последних записей «Истории жизни» видно, пока она свёрнута (плюс первая). */
const STORY_SHORT = 10;
/** «История жизни» обновляется не чаще, мс. */
const STORY_GAP_MS = 5000;

/** Что сильнее всего движет агентом сейчас — по телу и ощущениям, без догадок о целях. */
/** Слово (по полу) и цвет значка здоровья: «болен», «ранена», «заражён», «здорова». */
function healthChip(c: Condition, sex: string): [string, string] {
  const ill = c.illnesses.some((x) => x.stage === 'sick');
  const hidden = c.illnesses.some((x) => x.stage === 'incubating');
  const w = (key: Parameters<typeof stateWord>[1]): string => stateWord(sex, key);
  if (ill && c.injury) return [`${w('sick')} и ${w('hurt')}`, 'chip-sick'];
  if (ill) return [c.infectious ? `${w('sick')}, ${w('infectious')}` : w('sick'), 'chip-sick'];
  if (c.injury) return [w('hurt'), 'chip-hurt'];
  if (hidden) return [c.infectious ? `${w('infected')}, ${w('infectious')}` : w('infected'), 'chip-incubating'];
  return [w('healthy'), 'chip-awake'];
}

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

/** Старт мира: от него карточка отсчитывает расстояния. */
function startOf(): { x: number; y: number } {
  return store.world?.map.start ?? { x: 0, y: 0 };
}

export class AgentPanel {
  private readonly root: HTMLElement;
  private readonly centerOn: (id: number) => void;
  private readonly propose: Propose;
  private readonly showCell: (x: number, y: number) => void;
  private readonly diseases: Disease[];
  private careBusy = false;
  private view: View | null = null;
  private detail: AgentDetail | null = null;
  private timer: number | null = null;
  private abort: AbortController | null = null;

  private readonly openTree: (id: number) => void;

  constructor(root: HTMLElement, centerOn: (id: number) => void, propose: Propose, showCell: (x: number, y: number) => void, openTree: (id: number) => void) {
    this.root = root;
    this.centerOn = centerOn;
    this.propose = propose;
    this.showCell = showCell;
    this.openTree = openTree;
    this.diseases = [...(store.world?.diseases ?? [])].sort((a, b) => a.index - b.index);
    store.on('off', () => this.renderBody());
    store.on('select', ({ id }) => this.show(id));
    store.on('frame', () => this.renderBody());
    looks.onChange(() => this.renderBody()); // [персонажи]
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
    this.root.scrollTop = 0;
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
      token: el('div', { class: 'agent-token', hidden: pageLook() !== 'token' }),
      face: buildCardFace(id),
      title: el('span', { class: 'agent-id', text: agentName(id) }),
      stateChip: el('span', { class: 'chip', text: '…' }),
      who: el('span', { text: '—' }),
      pos: el('span', { text: '—' }),
      action: el('span', { text: '—' }),
      lifeLines: el('ul', { class: 'life-lines', hidden: true }),
      family: el('div', { class: 'family', text: '…' }),
      story: el('div', { class: 'story-box', text: '…' }),
      others: el('div', { class: 'others' }),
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
      health: this.buildHealth(id),
      eventsKey: '',
      memoryKey: '',
      lifeKey: '',
      familyKey: '',
      othersKey: '',
      storyKey: '',
      storyAll: false,
      story_: null,
      storyAt: 0,
      storyBusy: false,
      dossier: el('div', { class: 'dossier', text: '…' }),
      trail: el('div', { class: 'why-box', text: '…' }),
      whyAt: 0,
      whyBusy: false,
      whyNow: null,
    };
    this.view = v;
    const showBtn = button('Показать на карте', () => this.centerOn(id), 'btn btn-small');
    this.root.append(
      // [персонажи] В шапке — портрет агента (у жетонов — прежний кружок), под именем — его выражение.
      el(
        'div',
        { class: 'agent-head' },
        v.token,
        v.face.face,
        el('div', { class: 'agent-head-main' }, el('div', { class: 'agent-head-top' }, v.title, v.stateChip), v.face.line),
      ),
      // Кнопка — отдельной строкой под портретом: рядом с ним она переносилась как попало.
      el('div', { class: 'agent-show' }, showBtn),
      v.face.more,
      v.error,
      el(
        'dl',
        { class: 'facts' },
        el('dt', { text: 'Кто' }),
        el('dd', { class: 'who-line' }, v.who),
        el('dt', { text: 'Сейчас' }),
        el('dd', { class: 'now-line' }, v.action),
        el('dt', { text: 'Почему' }),
        el('dd', null, v.why),
        el('dt', { text: 'Где' }),
        el('dd', null, v.pos),
      ),
      v.lifeLines,
      v.death,
      heat,
      barsBox,
      care,
      el('h3', { class: 'section-title', text: 'Why? (recent actions)' }),
      v.trail,
      el('h3', { class: 'section-title', text: 'Dossier' }),
      v.dossier,
      el('h3', { class: 'section-title', text: 'Семья' }),
      v.family,
      el('h3', { class: 'section-title', text: 'История жизни' }),
      v.story,
      el('h3', { class: 'section-title', text: 'Здоровье' }),
      v.health.box,
      el('h3', { class: 'section-title', text: 'Память' }),
      v.memory,
      v.others,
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
    const where = placeText(src.x, src.y);
    setText(v.pos, where ? `${where}; ${fromStartText(src.x, src.y, startOf())}` : fromStartText(src.x, src.y, startOf()));
    const sex = live?.sex ?? d?.sex ?? '';
    const state = !alive ? stateWord(sex, 'dead') : src.asleep ? 'спит' : 'бодрствует';
    setText(v.stateChip, state);
    v.stateChip.className = `chip ${!alive ? 'chip-dead' : src.asleep ? 'chip-sleep' : 'chip-awake'}`;
    v.token.className = `agent-token need-${live?.need ?? 'none'}${sex === 'male' ? ' male' : ''}${!alive ? ' dead' : src.asleep ? ' asleep' : ''}`;
    v.token.title = live?.need ? `самая острая потребность: ${NEED_WORDS[live.need]}` : 'острых потребностей нет';
    renderCardFace(v.face, v.id, alive, live); // [персонажи]
    const action = live?.action ?? d?.action ?? (src.asleep ? 'sleep' : null);
    const small = alive && live ? smallChildDoing(live) : null;
    setText(v.action, !alive || action === null ? '—' : (small ?? ACTIONS[action] ?? action));
    const hunger = live?.hunger ?? d?.hunger ?? null;
    const thirst = live?.thirst ?? d?.thirst ?? null;
    const energy = live?.energy ?? d?.energy ?? null;
    const known = alive && action !== null && hunger !== null && thirst !== null && energy !== null;
    // The cause the brain recorded, when the log has it; else a reading of the body.
    setText(v.why, known ? (v.whyNow ?? motive(action, src.asleep, hunger, thirst, energy, d)) : '—');
    // Тело умершего не хранится: о нём говорит причина смерти.
    v.barsBox.hidden = !alive;
    v.heat.hidden = !alive || !d || d.core_temp === null;
    // Помочь можно только живому.
    v.care.hidden = !alive;
    for (const b of v.careButtons) b.disabled = !store.controlsEnabled || this.careBusy;
    this.renderHealthTools(v, alive);
    if (!alive) return;
    for (const b of BARS) {
      const raw = src[b.key];
      if (raw === null) continue;
      // Здоровье — от наибольшего для этого тела: у здорового младенца оно полное.
      const value = b.key === 'health' ? healthShare(raw, src.health_max) : raw;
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
      const error = await this.propose({ type: 'tend_agent', agent: id, need });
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
      home.append(`${fromStartText(x, y, startOf())}, где последний раз ${bySex(d.sex, ['заснул', 'заснула'])} `, button('на карте', () => this.showCell(x, y), 'btn btn-link'));
    } else {
      home.append(el('span', { class: 'muted', text: bySex(d.sex, ['пока не спал', 'пока не спала']) }));
    }
    // Стоянка: место, где агент ночует сейчас, сколько ночей подряд и сколько из них впроголодь.
    const camp = el('dd', null);
    if (d.camp) {
      const { x, y, nights, lean_nights, text } = d.camp;
      // Сервер говорит то же словами и добавляет, почему агент ищет новую стоянку: тогда показываем его текст.
      const words = text ? text.replace(/^стоянка:\s*/, '') : `${fromStartText(x, y, startOf())}; ночей здесь: ${formatInt(nights)}, из них впроголодь: ${formatInt(lean_nights)}`;
      camp.append(
        `${words} `,
        button('на карте', () => this.showCell(x, y), 'btn btn-link'),
      );
    } else {
      camp.append(el('span', { class: 'muted', text: 'стоянки пока нет' }));
    }
    v.memory.append(
      el(
        'dl',
        { class: 'facts memory-facts' },
        el('dt', { text: 'Вода' }),
        el('dd', { text: `помнит ${count(m.water_places, ['место', 'места', 'мест'])}` }),
        el('dt', { text: 'Пересохло' }),
        // Счёт с рождения: высохшее место агент забывает, а наполнившееся и снова высохшее считается ещё раз.
        el('dd', { text: m.water_dried > 0 ? `${count(m.water_dried, ['раз', 'раза', 'раз'])} с рождения ${bySex(d.sex, ['находил', 'находила'])} знакомое место с водой сухим` : 'ни разу' }),
        el('dt', { text: 'Еда' }),
        el('dd', { text: `помнит ${count(m.food_places, ['место', 'места', 'мест'])}` }),
        el('dt', { text: 'Дом' }),
        home,
        el('dt', { text: 'Стоянка' }),
        camp,
      ),
    );
    if (m.foods.length === 0) {
      v.foods.append(el('span', { class: 'muted', text: `Пока ничего не ${bySex(d.sex, ['пробовал', 'пробовала'])}. Что съедобно, агент узнаёт сам.` }));
      return;
    }
    // То, что агент сейчас не ест (см. «Чему научился»), он не любит.
    const refused = new Set((m.aversions ?? []).map((a) => a.species));
    const liked = m.foods.filter((f) => !refused.has(f.species));
    if (liked.length === 0) {
      v.foods.append(el('span', { class: 'muted', text: `Всё, что ${bySex(d.sex, ['пробовал', 'пробовала'])}, сейчас не ест.` }));
      return;
    }
    const top = liked.slice(0, 5);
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
          el('span', { class: 'food-hint', text: `${bySex(d.sex, ['узнал', 'узнала'])} по ${count(f.bites, ['куску', 'кускам', 'кускам'])}` }),
        ),
      );
    }
    if (liked.length > top.length) v.foods.append(el('div', { class: 'hint', text: `и ещё ${count(liked.length - top.length, ['вид', 'вида', 'видов'])}` }));
  }

  // ---- здоровье ----

  private buildHealth(id: number): Health {
    const feelBox = el('div', { class: 'bars feel-bars' });
    const feelBars = {} as Health['feelBars'];
    for (const f of FEEL) {
      const fill = el('div', { class: `bar-fill ${f.cls}` });
      const value = el('span', { class: 'bar-value', text: '—' });
      const row = el(
        'div',
        { class: 'bar-row', hidden: !f.always },
        el('div', { class: 'bar-head' }, el('span', { class: 'bar-label', text: f.label }), el('span', { class: 'bar-hint', text: f.hint }), value),
        el('div', { class: 'bar-track bar-thin' }, fill),
      );
      feelBox.append(row);
      feelBars[f.key] = { row, fill, value };
    }
    const fever = el('span', { class: 'chip chip-fever', text: 'жар', hidden: true, title: 'Температура тела выше нормы из-за болезни' });
    const disease = el('select', { class: 'select', attrs: { 'aria-label': 'Болезнь' } });
    const error = el('div', { class: 'error-box', hidden: true });
    const infectBtn = button('Заразить', () => void this.healthCommand(id, 'infect'), 'btn btn-small');
    infectBtn.title = 'Заразить агента выбранной болезнью. Сначала появится предложение в консоли оператора.';
    const healBtn = button('Вылечить', () => void this.healthCommand(id, 'heal'), 'btn btn-small');
    const offNote = el('div', { class: 'warn-box', hidden: true });
    const tools = el(
      'div',
      { class: 'health-tools' },
      el('div', { class: 'health-tool-row' }, el('span', { class: 'tools-title', text: 'Заразить агента' }), el('span', { class: 'health-tool-ctl' }, disease, infectBtn)),
      el('div', { class: 'health-tool-row' }, el('span', { class: 'tools-title', text: 'Вылечить агента' }), el('span', { class: 'health-tool-ctl' }, healBtn)),
      el('div', { class: 'hint', text: 'Команда появится в консоли оператора; мир изменится после «Подтвердить». Вылеченный остаётся с иммунитетом, как после болезни.' }),
      offNote,
      error,
    );
    const learnedTitle = el('h4', { class: 'sub-title', text: 'Чему научился' });
    const learned = el('ul', { class: 'learned' });
    const box = el(
      'div',
      { class: 'health' },
      el('div', { class: 'health-head' }, el('span', { class: 'life' }), el('span', { class: 'chip' })),
      el('ul', { class: 'ills' }),
      el('div', { class: 'feel' }, el('div', { class: 'feel-head' }, el('span', { class: 'bar-label', text: 'Самочувствие' }), fever), feelBox),
      learnedTitle,
      learned,
      tools,
    );
    const [head, list, feel] = [box.children[0] as HTMLElement, box.children[1] as HTMLElement, box.children[2] as HTMLElement];
    return {
      box,
      life: head.children[0] as HTMLElement,
      chip: head.children[1] as HTMLElement,
      list,
      feel,
      feelBars,
      fever,
      learned,
      learnedTitle,
      tools,
      disease,
      infectBtn,
      healBtn,
      offNote,
      error,
      key: '',
      learnedKey: '',
      optionsKey: '',
    };
  }

  private renderHealth(v: View, d: AgentDetail): void {
    const h = v.health;
    const c = d.condition;
    setText(h.life, d.alive ? `Возраст ${d.age_text}` : `Возраст в день смерти ${d.age_text}`);
    const chip = !d.alive ? [stateWord(d.sex, 'dead'), 'chip-dead'] : !c ? ['—', ''] : healthChip(c, d.sex);
    setText(h.learnedTitle, bySex(d.sex, ['Чему научился', 'Чему научилась']));
    setText(h.chip, chip[0] ?? '');
    h.chip.className = `chip ${chip[1] ?? ''}`;
    h.chip.hidden = !d.alive || !c;
    h.feel.hidden = !c;
    if (c) {
      for (const f of FEEL) {
        const bar = h.feelBars[f.key];
        const value = c[f.key] ?? 0;
        bar.row.hidden = !f.always && value <= 0;
        bar.fill.style.width = `${Math.max(0, Math.min(100, value / 10))}%`;
        setText(bar.value, `${formatInt(Math.round(value / 10))}${NO_BREAK}%`);
      }
      h.fever.hidden = !c.fever;
    }
    // Список болезней перерисовываем, только когда он поменялся.
    const key = JSON.stringify(c ? [c.illnesses, c.injury, c.immunities, c.infectious] : null);
    if (key !== h.key) {
      h.key = key;
      clear(h.list);
      h.list.hidden = !c;
      if (c) this.renderIllnesses(h.list, c, d.sex);
    }
    this.renderLearned(v, d);
  }

  private renderIllnesses(list: HTMLElement, c: Condition, sex: string): void {
    for (const ill of c.illnesses) {
      const dot = el('span', { class: 'ill-dot' });
      dot.style.background = diseaseHex(ill.id);
      const meta: string[] = [];
      if (ill.stage === 'sick' && ill.severity !== null) meta.push(`тяжесть ${formatInt(Math.round(ill.severity / 10))}${NO_BREAK}%`);
      if (ill.infectious) meta.push('заразен');
      const row = el(
        'li',
        { class: `ill ill-${ill.stage}` },
        dot,
        el('span', { class: 'ill-line' }, el('span', { class: 'ill-name', text: ill.name }), el('span', { class: 'ill-stage', text: ill.text })),
      );
      if (ill.stage === 'sick' && ill.severity !== null) {
        const fill = el('span', { class: 'ill-fill' });
        fill.style.width = `${Math.max(3, Math.min(100, ill.severity / 10))}%`;
        fill.style.background = diseaseHex(ill.id);
        row.append(el('span', { class: 'ill-track' }, fill));
      }
      if (meta.length) row.append(el('span', { class: 'ill-meta', text: meta.join(' · ') }));
      list.append(row);
    }
    const inj = c.injury;
    if (inj) {
      const fill = el('span', { class: 'ill-fill' });
      // Текст сервера уже начинается с раны («рана, …», «в рану попала зараза, …»): до первой запятой — имя, дальше — срок.
      const cut = inj.text.indexOf(', ');
      const [name, stage] = cut < 0 ? [inj.text, ''] : [inj.text.slice(0, cut), inj.text.slice(cut + 2)];
      fill.style.width = `${Math.max(3, Math.min(100, inj.severity_now / 10))}%`;
      list.append(
        el(
          'li',
          { class: `ill ill-injury${inj.infected ? ' infected' : ''}` },
          el('span', { class: 'ill-dot ill-dot-injury' }),
          el('span', { class: 'ill-line' }, el('span', { class: 'ill-name', text: name }), el('span', { class: 'ill-stage', text: stage })),
          el('span', { class: 'ill-track' }, fill),
          el('span', { class: 'ill-meta', text: `тяжесть сейчас ${formatInt(Math.round(inj.severity_now / 10))}${NO_BREAK}%, была ${formatInt(Math.round(inj.severity / 10))}${NO_BREAK}%` }),
        ),
      );
    }
    if (c.illnesses.length === 0 && !inj) list.append(el('li', { class: 'ill-none muted', text: `Не болеет и не ${stateWord(sex, 'hurt')}.` }));
    for (const im of c.immunities) {
      list.append(
        el(
          'li',
          { class: 'ill ill-immune' },
          el('span', { class: 'ill-dot ill-dot-immune' }),
          el('span', { class: 'ill-line' }, el('span', { class: 'ill-name', text: im.name }), el('span', { class: 'ill-stage', text: im.text })),
        ),
      );
    }
  }

  /** Чему агент научился на плохом опыте: какую еду не ест, где не пьёт, кого сторонится. */
  private renderLearned(v: View, d: AgentDetail): void {
    const h = v.health;
    const m = d.memory;
    const key = m ? JSON.stringify([m.aversions, m.bad_water, m.avoiding]) : 'none';
    if (key === h.learnedKey) return;
    h.learnedKey = key;
    clear(h.learned);
    if (!m) {
      h.learned.append(el('li', { class: 'muted', text: 'нет данных' }));
      return;
    }
    for (const a of m.aversions ?? []) {
      const dot = el('span', { class: 'learn-dot' });
      dot.style.background = speciesHex(a.id);
      const times =
        a.meals <= 0
          ? ''
          : a.sick >= a.meals
            ? a.meals === 1
              ? 'плохо было после первого же раза'
              : `плохо было все ${count(a.meals, ['раз', 'раза', 'раз'])}, что ел`
            : `плохо было ${count(a.sick, ['раз', 'раза', 'раз'])} из ${formatInt(a.meals)}`;
      h.learned.append(el('li', { class: 'learn' }, dot, el('span', { class: 'learn-text', text: a.text }), times ? el('span', { class: 'learn-hint', text: times }) : null));
    }
    for (const w of m.bad_water ?? []) {
      const dot = el('span', { class: 'learn-dot learn-water' });
      const { x, y } = w;
      h.learned.append(el('li', { class: 'learn' }, dot, el('span', { class: 'learn-text' }, w.text, ' ', button('на карте', () => this.showCell(x, y), 'btn btn-link'))));
    }
    const avoiding = m.avoiding ?? [];
    if (avoiding.length > 0) {
      const names = el('span', { class: 'learn-text' }, 'сторонится больных на вид: ');
      avoiding.forEach((id, k) => {
        if (k > 0) names.append(', ');
        names.append(button(agentName(id), () => store.select(id, true), 'btn btn-link'));
      });
      h.learned.append(el('li', { class: 'learn' }, el('span', { class: 'learn-dot learn-avoid' }), names));
    }
    if (h.learned.childElementCount === 0) {
      h.learned.append(el('li', { class: 'muted', text: `Пока ничего: после еды или воды ${bySex(d.sex, ['ему', 'ей'])} ни разу не становилось плохо.` }));
    }
    h.learned.append(
      el('li', { class: 'hint', text: 'Что ядовито, агенту не сказано: тошноту он связывает с тем, что ел и пил незадолго до неё, и иногда избегает безвредной еды.' }),
    );
  }

  /** Кнопки «Заразить» и «Вылечить»: что сейчас можно, и почему нельзя. */
  private renderHealthTools(v: View, alive: boolean): void {
    const h = v.health;
    const c = this.detail?.condition ?? null;
    const sex = this.detail?.sex ?? '';
    h.tools.hidden = !alive;
    if (!alive) return;
    const off = store.off.get('infect_agent') ?? null;
    const offHeal = store.off.get('heal_agent') ?? null;
    const notes = [off, offHeal].filter((x): x is string => x !== null);
    h.offNote.hidden = notes.length === 0;
    if (notes.length) setText(h.offNote, notes.join(' '));
    // Болезни, которыми заразить нельзя, — с причиной.
    const why = (dz: Disease): string | null => {
      if (!c) return null;
      if (c.immunities.some((im) => im.disease === dz.index)) return 'иммунитет';
      const ill = c.illnesses.find((x) => x.disease === dz.index);
      if (ill) return ill.stage === 'incubating' ? `уже ${stateWord(sex, 'infected')}` : `уже ${stateWord(sex, 'sick')}`;
      if (dz.kind === 'wound_infection' && !c.injury) return 'нет раны';
      return null;
    };
    const opts = this.diseases.map((dz) => ({ dz, why: why(dz) }));
    const okey = JSON.stringify(opts.map((o) => o.why));
    if (okey !== h.optionsKey) {
      h.optionsKey = okey;
      const was = h.disease.value;
      clear(h.disease);
      for (const o of opts) {
        const opt = el('option', { text: o.why ? `${o.dz.name} — ${o.why}` : o.dz.name, attrs: { value: o.dz.id } });
        opt.disabled = o.why !== null;
        h.disease.append(opt);
      }
      const keep = opts.find((o) => o.dz.id === was && o.why === null) ?? opts.find((o) => o.why === null);
      if (keep) h.disease.value = keep.dz.id;
    }
    const canInfect = opts.some((o) => o.why === null);
    const on = store.controlsEnabled && !this.careBusy;
    h.disease.disabled = !on || off !== null || !canInfect;
    h.infectBtn.disabled = !on || off !== null || !canInfect;
    h.infectBtn.title = off ?? (canInfect ? 'Заразить агента выбранной болезнью. Сначала появится предложение в консоли оператора.' : 'Заразить нечем: к каждой болезни есть иммунитет, или она уже идёт, или для неё нет раны.');
    const nothing = c !== null && c.illnesses.length === 0 && c.injury === null;
    h.healBtn.disabled = !on || nothing || offHeal !== null;
    h.healBtn.title =
      offHeal ??
      (nothing ? 'Агент здоров: лечить нечего.' : 'Все болезни и заражения кончатся выздоровлением, рана заживёт. Сначала появится предложение в консоли оператора.');
  }

  private async healthCommand(id: number, what: 'infect' | 'heal'): Promise<void> {
    const v = this.view;
    if (!v || this.careBusy) return;
    const h = v.health;
    const command: Command = what === 'infect' ? { type: 'infect_agent', agent: id, disease: h.disease.value } : { type: 'heal_agent', agent: id };
    this.careBusy = true;
    h.error.hidden = true;
    this.renderBody();
    try {
      const error = await this.propose(command);
      // Отказ профиля показывает заметка под кнопками, второй раз не повторяем.
      if (this.view === v && error !== null && !store.off.has(command.type)) {
        h.error.hidden = false;
        setText(h.error, error);
      }
    } finally {
      this.careBusy = false;
      this.renderBody();
    }
  }

  // ---- жизненный цикл ----

  /** Беременность, молоко, ребёнок на руках: строки сервера, номера агентов — ссылки. */
  private renderLifeLines(v: View, d: AgentDetail): void {
    const texts = d.reproduction?.texts ?? [];
    const key = texts.join('\n');
    if (key === v.lifeKey) return;
    v.lifeKey = key;
    clear(v.lifeLines);
    v.lifeLines.hidden = texts.length === 0;
    for (const t of texts) v.lifeLines.append(el('li', null, linkify(t)));
  }

  /** «Семья»: поколение, родители, партнёры, дети, братья и сёстры, потомки, «Семейное древо». */
  private renderFamily(v: View, d: AgentDetail): void {
    const f = d.family;
    const key = JSON.stringify(f);
    if (key === v.familyKey) return;
    v.familyKey = key;
    clear(v.family);
    if (!f) {
      v.family.append(el('span', { class: 'muted', text: 'нет данных' }));
      return;
    }
    const gen = el('div', { class: 'family-gen' }, el('span', { text: capital(f.generation_text) }));
    if (f.descendants > 0) gen.append(el('span', { class: 'muted', text: descendantsText(f.descendants, f.living_descendants) }));
    v.family.append(gen);
    const parents = [f.mother, f.father].filter((r): r is Relative => r !== null);
    const groups: Array<{ title: string; rows: HTMLElement[] }> = [
      { title: 'Родители', rows: parents.map((r) => this.kinRow(r)) },
      { title: f.partners.length === 1 ? 'Пара' : 'Пары', rows: f.partners.map((p) => this.kinRow(p, partnerMeta(p))) },
      { title: 'Дети', rows: f.children.map((r) => this.kinRow(r, r.other_parent != null ? `${bySex(d.sex, ['мать', 'отец'])} — ${agentName(r.other_parent)}` : '')) },
      { title: 'Братья и сёстры', rows: f.siblings.map((r) => this.kinRow(r)) },
    ];
    let any = false;
    for (const g of groups) {
      if (g.rows.length === 0) continue;
      any = true;
      v.family.append(el('h4', { class: 'sub-title', text: g.title }), el('ul', { class: 'kin-list' }, ...g.rows));
    }
    if (!any) v.family.append(el('div', { class: 'muted kin-none', text: noKinText(f, d.sex) }));
    const id = d.id;
    const treeBtn = button('Семейное древо', () => this.openTree(id), 'btn btn-small');
    treeBtn.title = 'Предки до бабушек и дедушек, потомки до правнуков; нажатие на человека открывает его';
    v.family.append(el('div', { class: 'family-tools' }, treeBtn));
  }

  /** Строка родственника: значок пола, ссылка, кем приходится, пол и возраст или «умер(ла) …» серым. */
  private kinRow(r: Relative, meta = ''): HTMLElement {
    const dead = !r.alive;
    const life = dead ? (r.death_text ?? bySex(r.sex, ['умер', 'умерла'])) : r.life_text;
    const row = el(
      'li',
      { class: `kin${dead ? ' dead' : ''}` },
      sexMark(r.sex, 13, dead),
      el('span', { class: 'kin-line' }, agentLink(r.agent, dead), el('span', { class: 'kin-rel', text: `${r.relation},` }), el('span', { class: 'kin-life', text: life })),
    );
    if (meta) row.append(el('span', { class: 'kin-meta', text: meta }));
    return row;
  }

  /** The dossier and the «Why?» trail, at most every WHY_GAP_MS. */
  private async loadWhy(v: View): Promise<void> {
    if (v.whyBusy || v.whyAt + WHY_GAP_MS > performance.now()) return;
    v.whyBusy = true;
    v.whyAt = performance.now();
    try {
      const [d, t] = await Promise.all([api.dossier(v.id), api.decisions(v.id)]);
      if (this.view !== v) return;
      renderDossier(v.dossier, d);
      renderTrail(v.trail, t);
      const last = t.runs[t.runs.length - 1];
      v.whyNow = last && last.cause ? last.cause.rule_text : null;
      if (v.whyNow) setText(v.why, v.whyNow);
    } catch (e) {
      if (this.view !== v) return;
      const msg = e instanceof ApiError ? e.message : 'Could not load the dossier.';
      clear(v.trail);
      v.trail.append(el('div', { class: 'error-box', text: msg }));
    } finally {
      v.whyBusy = false;
    }
  }

  private async loadStory(v: View, key: string): Promise<void> {
    if (v.storyBusy) return;
    const wait = v.storyAt + STORY_GAP_MS - performance.now();
    if (wait > 0 && v.story_ !== null) return;
    v.storyBusy = true;
    v.storyAt = performance.now();
    try {
      const s = await api.story(v.id);
      if (this.view !== v) return;
      v.storyKey = key;
      v.story_ = s;
      this.renderStory(v);
    } catch (e) {
      if (this.view !== v) return;
      v.storyKey = key;
      clear(v.story);
      v.story.append(el('div', { class: 'error-box', text: e instanceof ApiError ? e.message : 'Не удалось загрузить историю жизни.' }));
    } finally {
      v.storyBusy = false;
    }
  }

  /** «История жизни»: вертикальная лента, старое сверху; свёрнутая — первая запись и последние. */
  private renderStory(v: View): void {
    const s = v.story_;
    clear(v.story);
    if (!s) return;
    const all = s.entries;
    if (all.length === 0) {
      v.story.append(el('div', { class: 'muted', text: 'Пока ничего.' }));
      return;
    }
    const short = !v.storyAll && all.length > STORY_SHORT + 2;
    const shown = short ? [all[0], ...all.slice(all.length - STORY_SHORT)] : all;
    const list = el('ol', { class: 'story' });
    shown.forEach((e, k) => {
      if (!e) return;
      if (short && k === 1) {
        const hidden = all.length - shown.length;
        list.append(el('li', { class: 'story-gap' }, button(`показать ещё ${count(hidden, ['запись', 'записи', 'записей'])}`, () => this.toggleStory(v, true), 'btn btn-link')));
      }
      const item = el(
        'li',
        { class: `story-item story-${e.kind}` },
        el('span', { class: 'story-dot' }),
        // У записи о рождении возраст («0 дней») лишний.
        el('div', { class: 'story-when' }, el('span', { class: 'story-date', text: e.date_text }), e.kind === 'born' ? '' : el('span', { class: 'story-age', text: e.age_text })),
        linkify(e.text, 'story-text'),
      );
      list.append(item);
    });
    v.story.append(list);
    if (s.omitted > 0) {
      v.story.append(el('div', { class: 'hint', text: `Ещё ${count(s.omitted, ['запись', 'записи', 'записей'])} из середины жизни не хранится: хранятся первая и последние ${formatInt(s.max_entries - 1)}.` }));
    }
    if (v.storyAll && all.length > STORY_SHORT + 2) {
      v.story.append(el('div', { class: 'story-tools' }, button('Свернуть', () => this.toggleStory(v, false), 'btn btn-link')));
    }
  }

  private toggleStory(v: View, all: boolean): void {
    v.storyAll = all;
    this.renderStory(v);
  }

  /** Память о других (сообщает мозг): кого выбрал бы в пару, кого считает родными, что делает для ребёнка. */
  private renderOthers(v: View, d: AgentDetail): void {
    const m: AgentMemory | null = d.memory;
    const key = m ? JSON.stringify([m.partners, m.kin, m.care, m.attached_to, d.sex]) : 'none';
    if (key === v.othersKey) return;
    v.othersKey = key;
    clear(v.others);
    if (!m) return;
    const rows: HTMLElement[] = [];
    const line = (title: string, ...items: HTMLElement[]): void => {
      rows.push(el('div', { class: 'other-row' }, el('span', { class: 'other-title', text: title }), el('span', { class: 'other-items' }, ...items)));
    };
    if (m.care) line('Сейчас', linkify(m.care.text));
    if (m.attached_to !== null) line(bySex(d.sex, ['Привязан к', 'Привязана к']), agentLink(m.attached_to));
    if ((m.partners ?? []).length > 0) line(bySex(d.sex, ['В пару выбрал бы', 'В пару выбрала бы']), ...m.partners.map((p) => linkify(p.text, 'other-item')));
    if ((m.kin ?? []).length > 0) line('Считает родными', ...m.kin.map((k) => linkify(k.text, 'other-item')));
    if (rows.length === 0) return;
    v.others.append(
      el('h4', { class: 'sub-title', text: 'О других' }),
      ...rows,
      el('div', {
        class: 'hint',
        text: bySex(d.sex, [
          'Это его собственная память: кто его родные, ему не сказано, он узнаёт их по тому, кто его кормил и носил и с кем он рос.',
          'Это её собственная память: кто её родные, ей не сказано, она узнаёт их по тому, кто её кормил и носил и с кем она росла.',
        ]),
      }),
    );
  }

  private renderDetail(v: View, d: AgentDetail): void {
    setText(v.who, d.alive ? d.life_text : `${d.life_text} (в день смерти)`);
    this.renderLifeLines(v, d);
    this.renderFamily(v, d);
    this.renderHealth(v, d);
    this.renderHeat(v, d);
    this.renderMemory(v, d);
    this.renderOthers(v, d);
    if (d.death) {
      v.death.hidden = false;
      setText(v.death, d.death.text);
    } else {
      v.death.hidden = true;
    }
    const evs = [...d.recent_events].sort((a, b) => b.id - a.id);
    const key = evs.map((e) => e.id).join(',');
    // «История жизни»: при открытии и когда у агента появились новые события.
    if (key !== v.storyKey) void this.loadStory(v, key);
    // The dead do nothing more: their dossier and trail are asked for once.
    if (d.alive || v.whyAt === 0) void this.loadWhy(v);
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

function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** «образовывали пару 12 раз · общих детей 2». */
function partnerMeta(p: Partner): string {
  const parts: string[] = [];
  if (p.mated > 0) parts.push(`образовывали пару ${count(p.mated, ['раз', 'раза', 'раз'])}`);
  parts.push(p.children > 0 ? `общих детей ${formatInt(p.children)}` : 'общих детей нет');
  return parts.join(' · ');
}

function noKinText(f: Family, sex: string): string {
  const his = bySex(sex, ['у него', 'у неё']);
  if (f.founder) return `Из первых агентов мира: родных в мире ${his} пока нет.`;
  if (!f.born_here) return `${bySex(sex, ['Добавлен', 'Добавлена'])} оператором: родных в мире ${his} пока нет.`;
  return 'Родных в записях мира нет.';
}
