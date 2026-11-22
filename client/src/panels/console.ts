// «Консоль оператора»: предложения команд мира, подтверждение и итог.

import { api, ApiError, commandIdOf, errorText, MARK_INCUBATING, MARK_INJURED, MARK_SICK, type Command, type Proposal, type WorldEvent } from '../api';
import { button, el, setText } from '../dom';
import { agentName } from '../format';
import { stateWord } from '../kin';
import { store } from '../state';

interface Card {
  proposal: Proposal;
  root: HTMLElement;
  status: HTMLElement;
  result: HTMLElement;
  error: HTMLElement;
  actions: HTMLElement;
  confirmBtn: HTMLButtonElement;
  rejectBtn: HTMLButtonElement;
  busy: boolean;
}

interface CommandResult {
  ok: boolean;
  text: string;
}

const STATUS_TEXT: Record<string, string> = {
  pending: 'ждёт подтверждения',
  queued: 'подтверждено, будет применено на следующем такте',
  rejected: 'отменено',
};
/** Самый большой возраст нового агента, лет (как на сервере). */
const MAX_SPAWN_AGE = 100;
const QUEUED_PAUSED = 'подтверждено, будет применено, когда мир продолжит или сделает шаг';

export interface PickOptions {
  /** Радиус квадрата вокруг клетки, 0 — одна клетка. */
  radius: number;
  /** Подсказка над картой. */
  hint: string;
  /** Только клетка суши. */
  landOnly: boolean;
}

export interface PickControl {
  start(opts: PickOptions, onPick: (x: number, y: number) => void, onCancel: () => void): void;
  stop(): void;
}

/** Инструмент консоли, который просит выбрать место на карте. */
interface PickTool {
  btn: HTMLButtonElement;
  idleText: string;
  error: HTMLElement;
  /**
   * Что выбирать и какую команду собрать из выбранной клетки (значения полей
   * берутся в начале выбора), или текст ошибки, если поля заполнены неверно.
   */
  begin(): { pick: PickOptions; command: (x: number, y: number) => Command } | string;
}

function intIn(input: HTMLInputElement, min: number, max: number): number | null {
  const raw = input.value.trim();
  if (!/^\d+$/.test(raw)) return null;
  const n = Number(raw);
  return n >= min && n <= max ? n : null;
}

function numberInput(min: number, max: number, value: number): HTMLInputElement {
  const attrs = { type: 'number', min: String(min), max: String(max), step: '1', value: String(value) };
  return el('input', { class: 'num', attrs });
}

export class ConsolePanel {
  private readonly cards = new Map<number, Card>();
  private readonly results = new Map<number, CommandResult>();
  /** Предложения, подтверждённые на этой странице: для них ждём итог в потоке. */
  private readonly confirmedHere = new Set<number>();
  private readonly list: HTMLElement;
  private readonly listEmpty: HTMLElement;
  private readonly listError: HTMLElement;
  private readonly regrowth: HTMLInputElement;
  private readonly regrowthLabel: HTMLElement;
  private readonly regrowthError: HTMLElement;
  private readonly proposeBtn: HTMLButtonElement;
  private readonly noTokenNote: HTMLElement;
  /** «Заразить агента» и «Вылечить агента». */
  private readonly infectAgent: HTMLInputElement;
  private readonly infectDisease: HTMLSelectElement;
  private readonly infectBtn: HTMLButtonElement;
  private readonly infectError: HTMLElement;
  private readonly infectOff: HTMLElement;
  private readonly infectNow: HTMLElement;
  private readonly healAgent: HTMLInputElement;
  private readonly healBtn: HTMLButtonElement;
  private readonly healError: HTMLElement;
  private readonly healOff: HTMLElement;
  private readonly healNow: HTMLElement;
  private readonly spawnSex: HTMLSelectElement;
  private readonly inputs: HTMLInputElement[] = [];
  private readonly tools: PickTool[] = [];
  private readonly pick: PickControl;
  private picking: PickTool | null = null;
  private paused = false;

  constructor(root: HTMLElement, pick: PickControl) {
    this.pick = pick;
    const errorBox = (): HTMLElement => el('div', { class: 'error-box', hidden: true });

    // Добавить еду.
    const addRadius = numberInput(0, 16, 3);
    const addUnits = numberInput(1, 250, 20);
    const add: PickTool = {
      btn: button('Выбрать место на карте', () => this.togglePick(add), 'btn btn-primary'),
      idleText: 'Выбрать место на карте',
      error: errorBox(),
      begin: () => {
        const radius = intIn(addRadius, 0, 16);
        const units = intIn(addUnits, 1, 250);
        if (radius === null) return 'Радиус — целое число от 0 до 16.';
        if (units === null) return 'Еды на участок — целое число от 1 до 250.';
        return {
          pick: { radius, hint: 'Нажмите на место, куда добавить еду.', landOnly: false },
          command: (x, y) => ({ type: 'add_food', x, y, radius, units }),
        };
      },
    };

    // Убрать еду.
    const clearRadius = numberInput(0, 16, 3);
    const clearFood: PickTool = {
      btn: button('Выбрать место на карте', () => this.togglePick(clearFood), 'btn btn-primary'),
      idleText: 'Выбрать место на карте',
      error: errorBox(),
      begin: () => {
        const radius = intIn(clearRadius, 0, 16);
        if (radius === null) return 'Радиус — целое число от 0 до 16.';
        return {
          pick: { radius, hint: 'Нажмите на место, откуда убрать еду.', landOnly: false },
          command: (x, y) => ({ type: 'clear_food', x, y, radius }),
        };
      },
    };

    // Добавить агента: пол и возраст — по желанию.
    const spawnSex = el('select', { class: 'select', attrs: { 'aria-label': 'Пол' } });
    for (const [value, text] of [
      ['', 'случайный'],
      ['female', 'женский'],
      ['male', 'мужской'],
    ] as Array<[string, string]>) {
      spawnSex.append(el('option', { text, attrs: { value } }));
    }
    const spawnAge = numberInput(0, MAX_SPAWN_AGE, 25);
    spawnAge.value = '';
    spawnAge.placeholder = 'взрослый';
    this.spawnSex = spawnSex;
    const spawn: PickTool = {
      btn: button('Выбрать место на карте', () => this.togglePick(spawn), 'btn btn-primary'),
      idleText: 'Выбрать место на карте',
      error: errorBox(),
      begin: () => {
        const sex = spawnSex.value === 'female' || spawnSex.value === 'male' ? spawnSex.value : undefined;
        const raw = spawnAge.value.trim();
        const age = raw === '' ? undefined : intIn(spawnAge, 0, MAX_SPAWN_AGE);
        if (age === null) return `Возраст — целое число лет от 0 до ${MAX_SPAWN_AGE}; пустое поле — взрослый случайного возраста.`;
        return {
          pick: { radius: 0, hint: 'Нажмите на сушу там, где появится новый агент.', landOnly: true },
          command: (x, y) => {
            const c: Command = { type: 'spawn_agent', x, y };
            if (sex !== undefined) c.sex = sex;
            if (age !== undefined) c.age_years = age;
            return c;
          },
        };
      },
    };
    this.tools.push(add, clearFood, spawn);
    this.inputs.push(addRadius, addUnits, clearRadius, spawnAge);

    this.regrowth = el('input', { class: 'range', attrs: { type: 'range', min: '0', max: '300', step: '5', value: '100' } });
    this.regrowthLabel = el('span', { class: 'range-value' });
    this.regrowthError = errorBox();
    this.regrowth.addEventListener('input', () => this.renderRegrowth());
    this.inputs.push(this.regrowth);
    for (const input of this.inputs) input.addEventListener('input', () => this.clearToolErrors());
    this.proposeBtn = button(
      'Предложить',
      () => void this.propose({ type: 'set_regrowth', percent: Number(this.regrowth.value) }, this.regrowthError),
      'btn btn-primary',
    );
    this.noTokenNote = el('div', { class: 'warn-box', text: 'Без ключа доступа команды выключены.', hidden: true });

    // Заразить и вылечить: номер агента подставляется, когда его выбирают на карте.
    const maxAgent = 1000000;
    this.infectAgent = numberInput(1, maxAgent, store.selected ?? 1);
    this.infectAgent.value = store.selected === null ? '' : String(store.selected);
    this.infectAgent.placeholder = 'номер';
    this.infectDisease = el('select', { class: 'select', attrs: { 'aria-label': 'Болезнь' } });
    for (const d of [...(store.world?.diseases ?? [])].sort((a, b) => a.index - b.index)) {
      this.infectDisease.append(el('option', { text: d.name, attrs: { value: d.id } }));
    }
    this.infectError = errorBox();
    this.infectOff = el('div', { class: 'warn-box', hidden: true });
    this.infectNow = el('div', { class: 'hint' });
    this.infectBtn = button(
      'Предложить',
      () => {
        const agent = intIn(this.infectAgent, 1, maxAgent);
        if (agent === null) return this.showError(this.infectError, 'Номер агента — целое число, как на карте: у A5 это 5.');
        void this.propose({ type: 'infect_agent', agent, disease: this.infectDisease.value }, this.infectError);
      },
      'btn btn-primary',
    );
    this.healAgent = numberInput(1, maxAgent, store.selected ?? 1);
    this.healAgent.value = store.selected === null ? '' : String(store.selected);
    this.healAgent.placeholder = 'номер';
    this.healError = errorBox();
    this.healOff = el('div', { class: 'warn-box', hidden: true });
    this.healNow = el('div', { class: 'hint' });
    this.healBtn = button(
      'Предложить',
      () => {
        const agent = intIn(this.healAgent, 1, maxAgent);
        if (agent === null) return this.showError(this.healError, 'Номер агента — целое число, как на карте: у A5 это 5.');
        void this.propose({ type: 'heal_agent', agent }, this.healError);
      },
      'btn btn-primary',
    );
    this.inputs.push(this.infectAgent, this.healAgent);
    for (const input of [this.infectAgent, this.healAgent]) input.addEventListener('input', () => this.renderAgentNotes());
    store.on('select', ({ id }) => {
      if (id === null) return;
      this.infectAgent.value = String(id);
      this.healAgent.value = String(id);
      this.renderAgentNotes();
    });
    store.on('off', () => this.renderEnabled());
    this.list = el('div', { class: 'cards' });
    this.listEmpty = el('div', { class: 'muted', text: 'Предложений пока нет.' });
    this.listError = el('div', { class: 'error-box', hidden: true });

    const field = (label: string, input: HTMLInputElement): HTMLElement =>
      el('label', { class: 'field' }, el('span', { text: label }), input);
    const selectField = (label: string, input: HTMLSelectElement): HTMLElement =>
      el('label', { class: 'field field-wide' }, el('span', { text: label }), input);
    root.append(
      el('p', { class: 'lead', text: 'Команды попадают в журнал мира и применяются только после подтверждения.' }),
      this.noTokenNote,
      el(
        'section',
        { class: 'tool' },
        el('h3', { text: 'Добавить еду' }),
        el('div', { class: 'form-row' }, field('Радиус (0–16 участков, до 1,2 км)', addRadius), field('Еды на участок (1–250)', addUnits)),
        el('div', { class: 'form-row' }, add.btn),
        el('div', { class: 'hint', text: 'Еда появится на суше вокруг выбранного места, не дальше радиуса. Esc — отмена выбора.' }),
        add.error,
      ),
      el(
        'section',
        { class: 'tool' },
        el('h3', { text: 'Убрать еду' }),
        el('div', { class: 'form-row' }, field('Радиус (0–16 участков, до 1,2 км)', clearRadius)),
        el('div', { class: 'form-row' }, clearFood.btn),
        el('div', { class: 'hint', text: 'Вся еда с суши вокруг выбранного места (не дальше радиуса) пропадёт; растения потом отрастут заново.' }),
        clearFood.error,
      ),
      el(
        'section',
        { class: 'tool' },
        el('h3', { text: 'Добавить агента' }),
        el('div', { class: 'form-row' }, selectField('Пол', spawnSex), field(`Возраст, лет (0–${MAX_SPAWN_AGE})`, spawnAge)),
        el('div', { class: 'form-row' }, spawn.btn),
        el('div', {
          class: 'hint',
          text: `Агент появится на выбранном участке суши сытым и бодрым, без родителей в мире (поколение 0). Если пол не выбран, он случайный; если возраст не указан — взрослый случайного возраста, как у первых агентов. У добавленного агента нет матери: младенец без материнского молока, скорее всего, не выживет. Живых агентов может быть не больше 1000.`,
        }),
        spawn.error,
      ),
      el(
        'section',
        { class: 'tool' },
        el('h3', { text: 'Заразить агента' }),
        el('div', { class: 'form-row' }, field('Агент (номер)', this.infectAgent), selectField('Болезнь', this.infectDisease)),
        el('div', { class: 'form-row' }, this.infectBtn),
        this.infectNow,
        el('div', { class: 'hint', text: 'Начнётся скрытый период, как при обычном заражении, дальше болезнь пойдёт сама; если она заразная, от агента смогут заразиться другие. Нельзя заразить тем, к чему у агента иммунитет или чем он уже заражён или болен; воспаление — только если есть рана.' }),
        this.infectOff,
        this.infectError,
      ),
      el(
        'section',
        { class: 'tool' },
        el('h3', { text: 'Вылечить агента' }),
        el('div', { class: 'form-row' }, field('Агент (номер)', this.healAgent)),
        el('div', { class: 'form-row' }, this.healBtn),
        this.healNow,
        el('div', { class: 'hint', text: 'Все болезни и заражения агента кончатся выздоровлением (с иммунитетом, как после болезни), рана заживёт. Здоровье команда не прибавляет.' }),
        this.healOff,
        this.healError,
      ),
      el(
        'section',
        { class: 'tool' },
        el('h3', { text: 'Рост растений' }),
        el('div', { class: 'form-row range-row' }, this.regrowth, this.regrowthLabel),
        el('div', { class: 'form-row' }, this.proposeBtn),
        this.regrowthError,
      ),
      el('h3', { class: 'section-title', text: 'Предложения' }),
      this.listError,
      this.listEmpty,
      this.list,
    );
    this.renderRegrowth();
    this.renderEnabled();
    store.on('auth', () => this.renderEnabled());
    store.on('offline', () => this.renderEnabled());
    store.on('events', (evs) => this.onEvents(evs));
    store.on('frame', (f) => {
      if (store.tab === 'console') this.renderAgentNotes();
      if (f.paused === this.paused) return;
      this.paused = f.paused;
      for (const c of this.cards.values()) this.renderCard(c);
    });
    store.on('tab', (t) => {
      if (t === 'console') {
        void this.loadList();
        this.renderAgentNotes();
      }
      else this.stopPick();
    });
  }

  private renderRegrowth(): void {
    const p = Number(this.regrowth.value);
    const note = p === 0 ? 'засуха' : p === 100 ? 'обычный рост' : p < 100 ? 'медленнее обычного' : 'быстрее обычного';
    setText(this.regrowthLabel, `${p} % · ${note}`);
  }

  /** Что сейчас с выбранным агентом — по кадру: болен, ранен, заражён или здоров. */
  private renderAgentNotes(): void {
    const say = (input: HTMLInputElement, out: HTMLElement): void => {
      const id = intIn(input, 1, 1000000);
      const a = id === null ? undefined : store.agent(id);
      if (id === null) return setText(out, '');
      if (!a) return setText(out, `${agentName(id)}: такого живого агента сейчас нет.`);
      const m = a.marks ?? 0;
      const w = (key: Parameters<typeof stateWord>[1]): string => stateWord(a.sex, key);
      const parts = [m & MARK_SICK ? w('sick') : '', !(m & MARK_SICK) && m & MARK_INCUBATING ? `${w('infected')}, признаков ещё нет` : '', m & MARK_INJURED ? w('hurt') : ''].filter((x) => x);
      setText(out, `${agentName(id)} сейчас: ${parts.length ? parts.join(', ') : w('healthy')}.`);
    };
    say(this.infectAgent, this.infectNow);
    say(this.healAgent, this.healNow);
  }

  private renderEnabled(): void {
    const on = store.controlsEnabled;
    for (const c of [...this.inputs, ...this.tools.map((t) => t.btn), this.proposeBtn, this.infectBtn, this.healBtn, this.infectDisease, this.spawnSex]) c.disabled = !on;
    // Профиль публикации выключил команду: так и говорим, кнопку выключаем.
    const offInfect = store.off.get('infect_agent') ?? null;
    const offHeal = store.off.get('heal_agent') ?? null;
    this.infectOff.hidden = offInfect === null;
    setText(this.infectOff, offInfect ?? '');
    this.healOff.hidden = offHeal === null;
    setText(this.healOff, offHeal ?? '');
    if (offInfect !== null) for (const c of [this.infectBtn, this.infectDisease, this.infectAgent]) c.disabled = true;
    if (offHeal !== null) for (const c of [this.healBtn, this.healAgent]) c.disabled = true;
    // Без связи команды тоже выключены, но о том говорит полоса сверху, а не ключ.
    this.noTokenNote.hidden = store.auth === 'ok';
    for (const card of this.cards.values()) this.renderCard(card);
    if (!on) this.stopPick();
  }

  // ---- выбор места ----

  private togglePick(tool: PickTool): void {
    const was = this.picking;
    this.stopPick();
    if (was === tool) return;
    this.clearToolErrors();
    const plan = tool.begin();
    if (typeof plan === 'string') return this.showError(tool.error, plan);
    this.picking = tool;
    setText(tool.btn, 'Отменить выбор (Esc)');
    tool.btn.classList.add('active');
    this.pick.start(
      plan.pick,
      (x, y) => {
        this.stopPick();
        void this.propose(plan.command(x, y), tool.error);
      },
      () => this.stopPick(),
    );
  }

  private stopPick(): void {
    const tool = this.picking;
    if (!tool) return;
    this.picking = null;
    setText(tool.btn, tool.idleText);
    tool.btn.classList.remove('active');
    this.pick.stop();
  }

  private showError(box: HTMLElement, text: string | null): void {
    box.hidden = text === null;
    setText(box, text ?? '');
  }

  private clearToolErrors(): void {
    for (const t of this.tools) this.showError(t.error, null);
    this.showError(this.regrowthError, null);
    this.showError(this.infectError, null);
    this.showError(this.healError, null);
  }

  // ---- предложения ----

  private async propose(command: Command, errorBox: HTMLElement): Promise<void> {
    this.clearToolErrors();
    try {
      const p = await api.propose(command);
      this.upsert(p, true);
    } catch (e) {
      const text = this.failText(command, e);
      // Отказ профиля для заражения и лечения уже стоит в заметке под инструментом.
      const noted = (command.type === 'infect_agent' || command.type === 'heal_agent') && store.off.has(command.type);
      if (!noted) this.showError(errorBox, text);
    }
  }

  /** Текст отказа; отказ профиля запоминается, чтобы выключить эту команду на странице. */
  private failText(command: Command, e: unknown): string {
    const text = errorText(e, 'Не удалось создать предложение.');
    if (e instanceof ApiError && e.disabledByProfile) store.setOff(command.type, text);
    return text;
  }

  /**
   * Предложение из другой вкладки (например, «Накормить» во вкладке «Агент»):
   * при успехе открывает консоль с карточкой. Возвращает текст ошибки или null.
   */
  async proposeAndShow(command: Command): Promise<string | null> {
    let p: Proposal;
    try {
      p = await api.propose(command);
    } catch (e) {
      return this.failText(command, e);
    }
    this.upsert(p, false);
    store.setTab('console');
    const card = this.cards.get(p.id);
    if (card) {
      card.root.scrollIntoView({ block: 'nearest' });
      card.root.classList.remove('flash');
      void card.root.offsetWidth; // заново запускает подсветку
      card.root.classList.add('flash');
    }
    return null;
  }

  private async loadList(): Promise<void> {
    try {
      const { proposals } = await api.proposals();
      this.listError.hidden = true;
      // Новые в конце ответа — показываем новые сверху.
      for (const p of proposals) this.upsert(p, false);
    } catch (e) {
      this.listError.hidden = false;
      setText(this.listError, errorText(e, 'Не удалось получить список предложений.'));
    }
  }

  private upsert(p: Proposal, scrollTo: boolean): void {
    let card = this.cards.get(p.id);
    if (!card) {
      card = this.createCard(p);
      this.cards.set(p.id, card);
      // Держим порядок «новые сверху» по id.
      const after = [...this.cards.values()].filter((c) => c.proposal.id > p.id).sort((a, b) => a.proposal.id - b.proposal.id)[0];
      if (after) after.root.after(card.root);
      else this.list.prepend(card.root);
      while (this.cards.size > 50) {
        const oldest = [...this.cards.keys()].sort((a, b) => a - b)[0];
        if (oldest === undefined) break;
        this.cards.get(oldest)?.root.remove();
        this.cards.delete(oldest);
      }
    } else {
      card.proposal = p;
    }
    this.listEmpty.hidden = this.cards.size > 0;
    this.renderCard(card);
    if (scrollTo) card.root.scrollIntoView({ block: 'nearest' });
  }

  private createCard(p: Proposal): Card {
    const status = el('div', { class: 'card-status' });
    const result = el('div', { class: 'card-result', hidden: true });
    const error = el('div', { class: 'error-box', hidden: true });
    const confirmBtn = button('Подтвердить', () => void this.act(p.id, 'confirm'), 'btn btn-primary btn-small');
    const rejectBtn = button('Отменить', () => void this.act(p.id, 'reject'), 'btn btn-small');
    const actions = el('div', { class: 'card-actions' }, confirmBtn, rejectBtn);
    const root = el(
      'div',
      { class: 'card' },
      el('div', { class: 'card-head' }, el('span', { class: 'card-id', text: `Предложение №${p.id}` }), el('span', { class: 'card-summary', text: p.summary })),
      status,
      result,
      error,
      actions,
    );
    return { proposal: p, root, status, result, error, actions, confirmBtn, rejectBtn, busy: false };
  }

  private renderCard(c: Card): void {
    const p = c.proposal;
    const res = this.resultFor(p);
    // «Будет применено…» и «ждём…» — только для подтверждённых здесь и сейчас.
    const waiting = p.status === 'queued' && p.command_id !== null && !res && this.confirmedHere.has(p.id);
    const queued = this.paused ? QUEUED_PAUSED : STATUS_TEXT['queued'];
    const statusText = p.status !== 'queued' ? (STATUS_TEXT[p.status] ?? p.status) : waiting ? queued : 'подтверждено';
    setText(c.status, `Статус: ${statusText}`);
    c.root.dataset['status'] = p.status;
    const pending = p.status === 'pending';
    c.actions.hidden = !pending;
    c.confirmBtn.disabled = !store.controlsEnabled || c.busy;
    c.rejectBtn.disabled = !store.controlsEnabled || c.busy;
    if (p.status === 'queued' && p.command_id !== null && (res || waiting)) {
      c.result.hidden = false;
      if (res) {
        // Текст события уже говорит «команда №N отклонена: …».
        setText(c.result, res.ok ? `выполнено (команда №${p.command_id})` : res.text);
        c.result.className = `card-result ${res.ok ? 'ok' : 'bad'}`;
      } else {
        setText(c.result, `ждём, когда мир применит команду №${p.command_id}…`);
        c.result.className = 'card-result wait';
      }
    } else {
      c.result.hidden = true;
    }
  }

  private resultFor(p: Proposal): CommandResult | undefined {
    if (p.result) return { ok: p.result.applied, text: p.result.text };
    if (p.command_id === null) return undefined;
    return this.results.get(p.command_id) ?? this.findResult(p.command_id);
  }

  private findResult(commandId: number): CommandResult | undefined {
    for (let i = store.events.length - 1; i >= 0; i--) {
      const e = store.events[i];
      if (!e || (e.kind !== 'command_applied' && e.kind !== 'command_rejected')) continue;
      if (commandIdOf(e) === commandId) {
        const r = { ok: e.kind === 'command_applied', text: e.text };
        this.results.set(commandId, r);
        return r;
      }
    }
    return undefined;
  }

  /** Запоминает итоги команд из событий; true — нашлось хоть одно. */
  private collectResults(evs: WorldEvent[]): boolean {
    let found = false;
    for (const e of evs) {
      if (e.kind !== 'command_applied' && e.kind !== 'command_rejected') continue;
      const cid = commandIdOf(e);
      if (cid === null) continue;
      this.results.set(cid, { ok: e.kind === 'command_applied', text: e.text });
      found = true;
    }
    return found;
  }

  private onEvents(evs: WorldEvent[]): void {
    if (!this.collectResults(evs)) return;
    for (const c of this.cards.values()) if (c.proposal.command_id !== null) this.renderCard(c);
    // Команду могли подтвердить в другой вкладке: обновим список.
    void this.loadList();
  }

  private async act(id: number, what: 'confirm' | 'reject'): Promise<void> {
    const c = this.cards.get(id);
    if (!c || c.busy) return;
    c.busy = true;
    c.error.hidden = true;
    this.renderCard(c);
    try {
      const p = what === 'confirm' ? await api.confirm(id) : await api.reject(id);
      if (what === 'confirm') this.confirmedHere.add(id);
      c.proposal = p;
    } catch (e) {
      c.error.hidden = false;
      setText(c.error, errorText(e, 'Не получилось.'));
      if (e instanceof ApiError && e.status === 409) void this.loadList();
    } finally {
      c.busy = false;
      this.renderCard(c);
    }
  }
}
