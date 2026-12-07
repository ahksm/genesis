// Вкладка «Агенты»: все живые в одном списке — пол и возраст, кто чем занят,
// потребности полосками, отметки «болен» и «ранен»; сортировка по любому
// столбцу, быстрые фильтры (в том числе «Дети») и свёрнутый список умерших.
//
// Список всегда показывает живых сейчас, даже когда на карте идёт повтор:
// в кадре есть голод, жажда, силы и здоровье, а в дорожке повтора их нет.
// Про это говорит строка над списком.

import { distanceBetween, fromStartText } from '../mapapi';
import { MARK_INCUBATING, MARK_INFECTIOUS, MARK_INJURED, MARK_SICK, type FrameAgent, type WorldEvent } from '../api';
import { svg } from '../charts';
import { button, clear, el, setText } from '../dom';
import { agentName, count, formatInt, formatPercent, healthShare, NO_BREAK, toPercent } from '../format';
import { DEATH_CAUSES, markAttrs, markPath } from '../palette';
import { store } from '../state';
import { moods } from '../scene/mood'; // [персонажи]
import { lookKey } from '../scene/character'; // [персонажи]
import { smallChildDoing } from '../kin';
import { looks } from '../scene/kinlook'; // [персонажи]
import { portraitCanvas } from '../scene/portrait'; // [персонажи]
import { drawAgentFace, pageLook } from './faces'; // [персонажи]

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
  pick: 'берёт камень или ветку',
  drop: 'бросает то, что держит',
};

/** Кто по полу и возрасту жизни — подсказка у буквы «ж» или «м». */
function whoWord(a: FrameAgent): string {
  const f = a.sex === 'female';
  switch (a.stage) {
    case 'infant':
      return f ? 'девочка, младенец' : 'мальчик, младенец';
    case 'child':
      return f ? 'девочка' : 'мальчик';
    case 'adolescent':
      return f ? 'девушка' : 'юноша';
    case 'elder':
      return f ? 'пожилая женщина' : 'пожилой мужчина';
    default:
      return f ? 'женщина' : 'мужчина';
  }
}

/** Возраст коротко: в годах, до двух лет — в месяцах, до месяца — в днях. */
function ageShort(days: number | undefined): string {
  if (days === undefined) return '—';
  if (days < 1) return `1-й${NO_BREAK}день`;
  if (days < 30) return `${formatInt(days)}${NO_BREAK}дн.`;
  if (days < 730) return `${formatInt(Math.floor(days / 30.4375))}${NO_BREAK}мес.`;
  return count(Math.floor(days / 365), ['год', 'года', 'лет']);
}

/** Возраст полностью — для подсказки и чтения с экрана. */
function ageLong(days: number | undefined): string {
  if (days === undefined) return 'возраст неизвестен';
  if (days < 1) return 'первый день жизни';
  if (days < 30) return count(days, ['день', 'дня', 'дней']);
  if (days < 730) return count(Math.floor(days / 30.4375), ['месяц', 'месяца', 'месяцев']);
  return count(Math.floor(days / 365), ['год', 'года', 'лет']);
}

/** Дети — младше 16 лет: младенцы, дети и подростки. */
function isYoung(a: FrameAgent): boolean {
  return a.stage === 'infant' || a.stage === 'child' || a.stage === 'adolescent';
}

const NEED_WORDS: Record<string, string> = { hunger: 'голод', thirst: 'жажда', energy: 'усталость', cold: 'холод', heat: 'жара' };

/** Нужда считается критической от 80 % (как critical_level в ядре мира). */
const CRITICAL = 800000;
/** Здоровье ниже этого — красная полоска, как красное кольцо на карте. */
const LOW_HEALTH = 300000;
/** Сколько умерших показывать самое большее. */
const DEAD_ROWS = 200;
/** Не чаще трёх обновлений в секунду: на «Макс» кадры идут десять раз в секунду. */
const UPDATE_MS = 300;

type Filter = 'all' | 'critical' | 'ill' | 'asleep' | 'young';

const FILTERS: Array<{ key: Filter; label: string; title: string }> = [
  { key: 'all', label: 'Все', title: 'Все живые агенты' },
  { key: 'critical', label: 'Критическая нужда', title: 'Голод или жажда от 80 %, силы ниже 20 %, а также холод и жара' },
  { key: 'ill', label: 'Болеют или ранены', title: 'Есть признаки болезни, скрытая зараза или рана' },
  { key: 'asleep', label: 'Спят', title: 'Спящие агенты' },
  { key: 'young', label: 'Дети', title: 'Младше 16 лет: младенцы, дети и подростки' },
];

type BodyKey = 'hunger' | 'thirst' | 'energy' | 'health';

/** Полоски тела в строке; «хуже» — больше у голода и жажды, меньше у сил и здоровья. */
const BARS: Array<{ key: BodyKey; label: string; cls: string; worseHigh: boolean }> = [
  { key: 'hunger', label: 'голод', cls: 'bar-hunger', worseHigh: true },
  { key: 'thirst', label: 'жажда', cls: 'bar-thirst', worseHigh: true },
  { key: 'energy', label: 'силы', cls: 'bar-energy', worseHigh: false },
  { key: 'health', label: 'здоровье', cls: 'bar-health', worseHigh: false },
];

type SortKey = 'id' | 'sex' | 'age' | 'action' | 'need' | BodyKey;

/** Сначала самое важное: по убыванию у нужды, голода и жажды; по возрастанию у номера, пола, возраста, занятия, сил и здоровья. */
const SORT_DESC_FIRST: Record<SortKey, boolean> = { id: false, sex: false, age: false, action: false, need: true, hunger: true, thirst: true, energy: false, health: false };

function actionText(a: FrameAgent): string {
  const small = smallChildDoing(a);
  if (small) return small;
  const key = a.asleep ? 'sleep' : a.action;
  return ACTIONS[key] ?? String(key);
}

/**
 * Насколько остра самая острая нужда. Холод и жара приходят в кадре без
 * уровня (только как самая острая нужда), поэтому считаем их очень острыми:
 * тело уже вышло из своих границ.
 */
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

function isCritical(a: FrameAgent): boolean {
  return a.hunger >= CRITICAL || a.thirst >= CRITICAL || a.energy <= 1000000 - CRITICAL || a.need === 'cold' || a.need === 'heat';
}

function isIll(a: FrameAgent): boolean {
  return ((a.marks ?? 0) & (MARK_SICK | MARK_INJURED | MARK_INCUBATING)) !== 0;
}

function passes(a: FrameAgent, f: Filter): boolean {
  switch (f) {
    case 'all':
      return true;
    case 'critical':
      return isCritical(a);
    case 'ill':
      return isIll(a);
    case 'asleep':
      return a.asleep;
    case 'young':
      return isYoung(a);
  }
}

/** Отметки здоровья словами: «болен, заразен», «заражён», «ранен». */
function healthChips(marks: number): Array<{ text: string; cls: string; title: string }> {
  const chips: Array<{ text: string; cls: string; title: string }> = [];
  if (marks & MARK_SICK) {
    const spread = (marks & MARK_INFECTIOUS) !== 0;
    chips.push({ text: 'болен', cls: 'chip-sick', title: spread ? 'есть признаки болезни; может заразить других' : 'есть признаки болезни' });
  } else if (marks & MARK_INCUBATING) {
    const spread = (marks & MARK_INFECTIOUS) !== 0;
    chips.push({ text: 'заражён', cls: 'chip-incubating', title: spread ? 'признаков ещё нет, но может заразить других' : 'заразился, признаков ещё нет' });
  }
  if (marks & MARK_INJURED) chips.push({ text: 'ранен', cls: 'chip-hurt', title: 'открытая рана' });
  return chips;
}

/** Строка живого агента: узлы, которые обновляются на месте. */
interface Row {
  root: HTMLElement;
  marker: HTMLElement;
  /** [персонажи] Маленький портрет вместо кружка (у жетонов его нет). */
  face: HTMLCanvasElement | null;
  sex: HTMLElement;
  age: HTMLElement;
  action: HTMLElement;
  /** Как далеко агент от старта. */
  where: HTMLElement;
  chips: HTMLElement;
  need: HTMLElement;
  bars: Record<BodyKey, { box: HTMLElement; fill: HTMLElement }>;
  /** Что уже нарисовано: если не изменилось, строку не трогаем. */
  key: string;
  /** Место агента, для которого написано расстояние. */
  at: string;
}

export class AgentsPanel {
  private readonly counts: HTMLElement;
  private readonly note: HTMLElement;
  private readonly status: HTMLElement;
  private readonly head: HTMLElement;
  private readonly list: HTMLElement;
  private readonly emptyEl: HTMLElement;
  private readonly deadBox: HTMLDetailsElement;
  private readonly deadSummary: HTMLElement;
  private readonly deadList: HTMLElement;
  private readonly filterBtns = new Map<Filter, HTMLButtonElement>();
  private readonly sortBtns = new Map<SortKey, HTMLButtonElement>();
  private filter: Filter = 'all';
  private sort: { key: SortKey; desc: boolean } = { key: 'id', desc: false };
  private readonly rows = new Map<number, Row>();
  /** Номера агентов в том порядке, в каком строки лежат в списке. */
  private order: number[] = [];
  private timer: number | null = null;
  private deadTimer: number | null = null;
  private deadKey = '';
  private dirty = true;

  constructor(root: HTMLElement) {
    this.counts = el('span', { class: 'ag-counts', text: '—' });
    this.note = el('div', { class: 'ag-note', hidden: true });
    this.status = el('div', { class: 'ag-status', hidden: true });
    const filters = el('div', { class: 'seg filters ag-filters' });
    for (const f of FILTERS) {
      const b = button(f.label, () => this.setFilter(f.key), 'seg-btn');
      b.title = f.title;
      this.filterBtns.set(f.key, b);
      filters.append(b);
    }
    this.head = this.buildHead();
    this.list = el('div', { class: 'ag-list' });
    this.emptyEl = el('div', { class: 'empty-hint', text: 'Пока ни одного живого агента.' });
    this.deadSummary = el('summary', { class: 'ag-dead-head', text: 'Умершие' });
    this.deadList = el('div', { class: 'ag-dead-list' });
    this.deadBox = el('details', { class: 'ag-dead' });
    this.deadBox.append(this.deadSummary, this.deadList);
    this.deadBox.addEventListener('toggle', () => this.renderDead());
    root.append(
      el('div', { class: 'ag-top' }, this.counts, filters),
      this.note,
      this.status,
      this.head,
      this.list,
      this.emptyEl,
      this.deadBox,
    );
    this.setFilter('all');
    this.applySortUi();
    store.on('frame', () => this.schedule());
    looks.onChange(() => this.schedule()); // [персонажи] родители пришли: портреты по ним
    store.on('events', () => this.scheduleDead());
    store.on('replay', () => this.renderNote());
    store.on('select', () => this.renderSelection());
    store.on('tab', () => this.onVisible());
    document.addEventListener('visibilitychange', () => this.onVisible());
    this.update();
    this.renderDead();
  }

  /** Заголовок списка: кнопки сортировки над теми же столбцами, что и в строках. */
  private buildHead(): HTMLElement {
    const line = el('div', { class: 'ag-line ag-head-line' });
    for (const [key, label, title] of [
      ['id', '№', 'По номеру агента'],
      ['sex', 'пол', 'Сначала женщины, потом мужчины'],
      ['age', 'возраст', 'По возрасту: сначала младшие'],
      ['action', 'занятие', 'По тому, что агент делает сейчас'],
      ['need', 'нужда', 'Сначала самые острые нужды; холод и жара считаются острыми'],
    ] as Array<[SortKey, string, string]>) {
      line.append(this.sortBtn(key, label, title));
    }
    const bars = el('div', { class: 'ag-bars' });
    for (const b of BARS) bars.append(this.sortBtn(b.key, b.label, `По столбцу «${b.label}»: сначала те, кому хуже`));
    // [персонажи] С портретами первый столбец шире.
    return el('div', { class: pageLook() === 'token' ? 'ag-head' : 'ag-head ag-faces' }, el('span', { class: 'ag-marker-space' }), el('div', { class: 'ag-head-cols' }, line, bars));
  }

  private sortBtn(key: SortKey, label: string, title: string): HTMLButtonElement {
    const b = button(label, () => this.setSort(key), 'ag-sort');
    b.title = `${title}. Нажмите ещё раз — обратный порядок.`;
    b.dataset['label'] = label;
    this.sortBtns.set(key, b);
    return b;
  }

  private setSort(key: SortKey): void {
    this.sort = this.sort.key === key ? { key, desc: !this.sort.desc } : { key, desc: SORT_DESC_FIRST[key] };
    this.applySortUi();
    this.dirty = true;
    this.update();
  }

  /** Подписи кнопок сортировки: у выбранного столбца — стрелка порядка. */
  private applySortUi(): void {
    for (const [k, b] of this.sortBtns) {
      const on = k === this.sort.key;
      b.classList.toggle('active', on);
      b.setAttribute('aria-pressed', String(on));
      const base = b.dataset['label'] ?? '';
      setText(b, on ? `${base} ${this.sort.desc ? '↓' : '↑'}` : base);
    }
  }

  private setFilter(f: Filter): void {
    this.filter = f;
    for (const [k, b] of this.filterBtns) b.classList.toggle('active', k === f);
    this.dirty = true;
    this.update();
  }

  /** Вкладку видно: обновлять список стоит только тогда. */
  private visible(): boolean {
    return store.tab === 'agents' && document.visibilityState === 'visible';
  }

  private onVisible(): void {
    if (this.visible() && this.dirty) this.update();
  }

  private schedule(): void {
    this.dirty = true;
    if (!this.visible() || this.timer !== null) return;
    this.timer = window.setTimeout(() => {
      this.timer = null;
      this.update();
    }, UPDATE_MS);
  }

  private scheduleDead(): void {
    if (this.deadTimer !== null) return;
    this.deadTimer = window.setTimeout(() => {
      this.deadTimer = null;
      this.renderDead();
    }, 1000);
  }

  private renderNote(): void {
    const on = store.replay.active;
    this.note.hidden = !on;
    if (on) setText(this.note, 'На карте идёт повтор, а список показывает живых сейчас: прошлые голод, жажда и силы мир не хранит.');
  }

  private update(): void {
    const f = store.frame;
    this.dirty = false;
    this.renderNote();
    setText(this.counts, f ? `Живых ${formatInt(f.alive)}, умерших ${formatInt(f.dead)}` : 'Нет данных о мире');
    this.renderDeadHead();
    const all = f ? f.agents : [];
    const shown = all.filter((a) => passes(a, this.filter));
    this.sortAgents(shown);
    // Строки живут между обновлениями: новые создаём, ненужные убираем, остальные правим на месте.
    const keep = new Set<number>();
    for (const a of shown) {
      keep.add(a.id);
      let row = this.rows.get(a.id);
      if (!row) {
        row = this.buildRow(a.id);
        this.rows.set(a.id, row);
      }
      this.fillRow(row, a);
    }
    for (const [id, row] of this.rows) {
      if (keep.has(id)) continue;
      row.root.remove();
      this.rows.delete(id);
    }
    this.reorder(shown.map((a) => a.id));
    this.emptyEl.hidden = shown.length > 0;
    if (shown.length === 0) {
      const empty = f === null ? 'Жду первые данные мира…' : 'Пока ни одного живого агента.';
      setText(this.emptyEl, all.length === 0 ? empty : 'Под этот фильтр сейчас не подходит ни один агент.');
    }
    this.head.hidden = shown.length === 0;
    const hide = all.length - shown.length;
    this.status.hidden = hide <= 0;
    if (hide > 0) setText(this.status, `Показано ${formatInt(shown.length)} из ${formatInt(all.length)}; остальных скрыл фильтр.`);
  }

  private sortAgents(list: FrameAgent[]): void {
    const { key, desc } = this.sort;
    const sign = desc ? -1 : 1;
    if (key === 'action') {
      // Порядок — по тому слову, которое видно в строке.
      list.sort((a, b) => sign * actionText(a).localeCompare(actionText(b), 'ru') || a.id - b.id);
      return;
    }
    const value = (a: FrameAgent): number => {
      switch (key) {
        case 'id':
          return a.id;
        case 'sex':
          return a.sex === 'female' ? 0 : 1;
        case 'age':
          return a.age_days ?? 0;
        case 'health':
          return healthShare(a.health, a.health_max);
        case 'need':
          return needRank(a);
        default:
          return a[key];
      }
    };
    // Порядок устойчив, пока значения тикают: при равных значениях — по номеру.
    list.sort((a, b) => sign * (value(a) - value(b)) || a.id - b.id);
  }

  /** Переставляет только те строки, которые стоят не на своём месте. */
  private reorder(ids: number[]): void {
    const same = ids.length === this.order.length && ids.every((id, i) => this.order[i] === id);
    if (!same) {
      let node = this.list.firstElementChild;
      for (const id of ids) {
        const row = this.rows.get(id);
        if (!row) continue;
        if (node === row.root) {
          node = node.nextElementSibling;
          continue;
        }
        this.list.insertBefore(row.root, node);
      }
      this.order = ids;
    }
  }

  private buildRow(id: number): Row {
    const marker = el('span', { class: 'ag-marker' });
    // [персонажи] Портрет 32×32 с тем же лицом, что на карте.
    const face = pageLook() === 'token' ? null : portraitCanvas(1, 'portrait ag-face');
    const sex = el('span', { class: 'ag-sex', text: '—' });
    const age = el('span', { class: 'ag-age', text: '—' });
    const action = el('span', { class: 'ag-action', text: '—' });
    const where = el('span', { class: 'ag-where', text: '' });
    const chips = el('span', { class: 'ag-chips' });
    const need = el('span', { class: 'ag-need', hidden: true });
    const card = button('Карточка', (ev) => {
      ev.stopPropagation();
      store.select(id);
      store.setTab('agent');
    }, 'btn btn-small ag-card');
    card.title = `Открыть карточку агента ${agentName(id)}`;
    const line = el(
      'div',
      { class: 'ag-line' },
      el('span', { class: 'ag-name', text: agentName(id) }),
      sex,
      age,
      action,
      where,
      chips,
      need,
      card,
    );
    const bars = {} as Record<BodyKey, { box: HTMLElement; fill: HTMLElement }>;
    const barsBox = el('div', { class: 'ag-bars' });
    for (const b of BARS) {
      const fill = el('div', { class: `ag-fill ${b.cls}` });
      const box = el('div', { class: 'ag-bar', attrs: { role: 'img', 'aria-label': `${b.label} —` } }, fill);
      barsBox.append(box);
      bars[b.key] = { box, fill };
    }
    const root = el('div', { class: face ? 'ag-row ag-faces' : 'ag-row', attrs: { tabindex: '0' } }, face ?? marker, el('div', { class: 'ag-cols' }, line, barsBox));
    root.title = `Выбрать агента ${agentName(id)} и показать его на карте`;
    const open = (): void => store.select(id, true);
    root.addEventListener('click', open);
    root.addEventListener('keydown', (ev) => {
      if (ev.key !== 'Enter' && ev.key !== ' ') return;
      ev.preventDefault();
      open();
    });
    return { root, marker, face, sex, age, action, where, chips, need, bars, key: '', at: '' };
  }

  private fillRow(row: Row, a: FrameAgent): void {
    const at = `${a.x},${a.y}`;
    if (row.at !== at) {
      row.at = at;
      const start = store.world?.map.start ?? { x: 0, y: 0 };
      setText(row.where, distanceBetween(a.x, a.y, start.x, start.y, true));
      // Подсказка — на всей строке: в тесной строке само расстояние не помещается и скрыто.
      const line = row.where.parentElement;
      if (line) line.title = fromStartText(a.x, a.y, start);
    }
    const marks = a.marks ?? 0;
    const mood = moods.of(a.id); // [персонажи]
    // Здоровье — доля от наибольшего для этого тела (у ребёнка оно меньше).
    const health = healthShare(a.health, a.health_max);
    const look = looks.of(a.id);
    const key = [
      a.action,
      a.asleep ? 1 : 0,
      a.carried_by ?? '',
      marks,
      a.need ?? '',
      toPercent(a.hunger),
      toPercent(a.thirst),
      toPercent(a.energy),
      toPercent(health),
      mood?.mood ?? '',
      a.sex,
      a.stage,
      ageShort(a.age_days),
      lookKey(look),
    ].join('|');
    if (row.key === key) return;
    row.key = key;
    if (row.face) {
      drawAgentFace(row.face, a, pageLook());
      const words = mood ? mood.reason : 'нет данных';
      row.face.title = words;
      row.face.setAttribute('aria-label', `портрет: ${words}`);
      row.face.classList.toggle('danger', health < LOW_HEALTH);
    }
    const who = whoWord(a);
    setText(row.sex, a.sex === 'female' ? 'ж' : 'м');
    row.sex.title = who;
    row.sex.setAttribute('aria-label', who);
    setText(row.age, ageShort(a.age_days));
    row.age.title = ageLong(a.age_days);
    row.age.setAttribute('aria-label', `возраст ${ageLong(a.age_days)}`);
    const doing = actionText(a);
    setText(row.action, doing);
    row.action.title = doing;
    row.marker.className = `ag-marker need-${a.need ?? 'none'}${a.asleep ? ' asleep' : ''}${health < LOW_HEALTH ? ' danger' : ''}`;
    row.marker.title = `${mood ? `${mood.reason}; ` : ''}${a.need ? `самая острая потребность: ${NEED_WORDS[a.need] ?? a.need}` : 'острых потребностей нет'}`;
    const chips = healthChips(marks);
    clear(row.chips);
    for (const c of chips) row.chips.append(el('span', { class: `chip ag-chip ${c.cls}`, text: c.text, title: c.title }));
    if (a.need === null) {
      row.need.hidden = true;
    } else {
      row.need.hidden = false;
      const crit = isCritical(a);
      setText(row.need, NEED_WORDS[a.need] ?? a.need);
      row.need.className = `ag-need need-${a.need}${crit ? ' crit' : ''}`;
      row.need.title = crit ? `самая острая нужда: ${NEED_WORDS[a.need] ?? a.need}, уже критическая` : `самая острая нужда: ${NEED_WORDS[a.need] ?? a.need}`;
    }
    for (const b of BARS) {
      const bar = row.bars[b.key];
      const v = b.key === 'health' ? health : a[b.key];
      const text = `${b.label} ${formatPercent(v)}`;
      bar.fill.style.width = `${toPercent(v)}%`;
      bar.box.title = text;
      bar.box.setAttribute('aria-label', text);
      if (b.key === 'health') bar.fill.classList.toggle('low', health < LOW_HEALTH);
    }
    row.root.classList.toggle('selected', store.selected === a.id);
  }

  private renderSelection(): void {
    for (const [id, row] of this.rows) row.root.classList.toggle('selected', store.selected === id);
    for (const row of this.deadList.children) row.classList.toggle('selected', Number(row.getAttribute('data-agent')) === store.selected);
  }

  private renderDeadHead(): void {
    const total = store.frame?.dead ?? 0;
    setText(this.deadSummary, total > 0 ? `Умершие — ${formatInt(total)}` : 'Умершие');
  }

  /** Умершие: из событий «died», которые сервер хранит за всё время мира. */
  private renderDead(): void {
    this.renderDeadHead();
    if (!this.deadBox.open) return;
    const deaths: WorldEvent[] = [];
    for (let i = store.events.length - 1; i >= 0 && deaths.length < DEAD_ROWS; i--) {
      const e = store.events[i];
      if (e && e.kind === 'died') deaths.push(e);
    }
    const total = store.frame?.dead ?? 0;
    const key = `${deaths.length}|${deaths[0]?.id ?? 0}|${total}`;
    if (key === this.deadKey) return;
    this.deadKey = key;
    clear(this.deadList);
    if (deaths.length === 0) {
      this.deadList.append(el('div', { class: 'muted ag-dead-empty', text: total > 0 ? 'Записей о смертях пока нет: они есть в «Летописи».' : 'Пока никто не умер.' }));
      return;
    }
    for (const e of deaths) this.deadList.append(this.deadRow(e));
    if (deaths.length < total) {
      this.deadList.append(
        el('div', {
          class: 'hint ag-dead-hint',
          text: `Показаны последние ${formatInt(deaths.length)} из ${formatInt(total)}: о более давних смертях есть записи в «Летописи».`,
        }),
      );
    } else if (deaths.length >= DEAD_ROWS) {
      this.deadList.append(el('div', { class: 'hint ag-dead-hint', text: `Показаны последние ${formatInt(DEAD_ROWS)}; остальные — в «Летописи».` }));
    }
  }

  private deadRow(e: WorldEvent): HTMLElement {
    const id = e.agent;
    const cause = DEATH_CAUSES.find((c) => e.text.includes(c.from));
    const mark = svg('svg', { width: 12, height: 12, viewBox: '0 0 12 12', class: 'ag-dead-mark' });
    mark.append(svg('path', { d: markPath(cause?.shape ?? 'circle', 6, 6, 4), ...markAttrs(cause?.shape ?? 'circle', cause?.hex ?? '#8a939e') }));
    // Текст события уже называет причину и возраст: «агент A5 умер от жажды в возрасте 27 лет».
    const prefix = id === null ? '' : `агент ${agentName(id)} `;
    const what = prefix && e.text.startsWith(prefix) ? e.text.slice(prefix.length) : e.text;
    const row = el(
      'div',
      { class: 'ag-dead-row' },
      mark,
      el(
        'div',
        { class: 'ag-dead-cols' },
        el('div', { class: 'ag-dead-line' }, el('span', { class: 'ag-name', text: id === null ? '—' : agentName(id) }), el('span', { class: 'ag-dead-what', text: what })),
        el('div', { class: 'ag-dead-date', text: e.time_text }),
      ),
    );
    if (id !== null) {
      row.setAttribute('data-agent', String(id));
      row.classList.add('clickable');
      row.setAttribute('tabindex', '0');
      row.title = `Открыть карточку агента ${agentName(id)}`;
      const open = (): void => {
        store.select(id);
        store.setTab('agent');
      };
      row.addEventListener('click', open);
      row.addEventListener('keydown', (ev) => {
        if (ev.key !== 'Enter' && ev.key !== ' ') return;
        ev.preventDefault();
        open();
      });
      if (store.selected === id) row.classList.add('selected');
    }
    return row;
  }
}
