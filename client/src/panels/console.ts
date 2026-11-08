// «Консоль оператора»: предложения команд мира, подтверждение и итог.

import { api, ApiError, commandIdOf, type Command, type Proposal, type WorldEvent } from '../api';
import { button, el, setText } from '../dom';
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
const QUEUED_PAUSED = 'подтверждено, будет применено, когда мир продолжит';

export interface PickControl {
  start(radius: number, onPick: (x: number, y: number) => void, onCancel: () => void): void;
  stop(): void;
}

function intIn(input: HTMLInputElement, min: number, max: number): number | null {
  const raw = input.value.trim();
  if (!/^\d+$/.test(raw)) return null;
  const n = Number(raw);
  return n >= min && n <= max ? n : null;
}

export class ConsolePanel {
  private readonly cards = new Map<number, Card>();
  private readonly results = new Map<number, CommandResult>();
  /** Предложения, подтверждённые на этой странице: для них ждём итог в потоке. */
  private readonly confirmedHere = new Set<number>();
  private readonly list: HTMLElement;
  private readonly listEmpty: HTMLElement;
  private readonly listError: HTMLElement;
  private readonly toolError: HTMLElement;
  private readonly radius: HTMLInputElement;
  private readonly units: HTMLInputElement;
  private readonly pickBtn: HTMLButtonElement;
  private readonly regrowth: HTMLInputElement;
  private readonly regrowthLabel: HTMLElement;
  private readonly proposeBtn: HTMLButtonElement;
  private readonly noTokenNote: HTMLElement;
  private readonly pick: PickControl;
  private picking = false;
  private paused = false;

  constructor(root: HTMLElement, pick: PickControl) {
    this.pick = pick;
    this.radius = el('input', { class: 'num', attrs: { type: 'number', min: '0', max: '16', step: '1', value: '3' } });
    this.units = el('input', { class: 'num', attrs: { type: 'number', min: '1', max: '250', step: '1', value: '20' } });
    this.pickBtn = button('Выбрать место на карте', () => this.togglePick(), 'btn btn-primary');
    this.regrowth = el('input', { class: 'range', attrs: { type: 'range', min: '0', max: '300', step: '5', value: '100' } });
    this.regrowthLabel = el('span', { class: 'range-value' });
    this.regrowth.addEventListener('input', () => this.renderRegrowth());
    for (const input of [this.radius, this.units, this.regrowth]) input.addEventListener('input', () => this.showToolError(null));
    this.proposeBtn = button('Предложить', () => void this.propose({ type: 'set_regrowth', percent: Number(this.regrowth.value) }), 'btn btn-primary');
    this.toolError = el('div', { class: 'error-box', hidden: true });
    this.noTokenNote = el('div', { class: 'warn-box', text: 'Без ключа доступа команды выключены.', hidden: true });
    this.list = el('div', { class: 'cards' });
    this.listEmpty = el('div', { class: 'muted', text: 'Предложений пока нет.' });
    this.listError = el('div', { class: 'error-box', hidden: true });

    root.append(
      el('p', { class: 'lead', text: 'Команды попадают в журнал мира и применяются только после подтверждения.' }),
      this.noTokenNote,
      el(
        'section',
        { class: 'tool' },
        el('h3', { text: 'Добавить еду' }),
        el(
          'div',
          { class: 'form-row' },
          el('label', { class: 'field' }, el('span', { text: 'Радиус (0–16)' }), this.radius),
          el('label', { class: 'field' }, el('span', { text: 'Еды на клетку (1–250)' }), this.units),
        ),
        el('div', { class: 'form-row' }, this.pickBtn),
        el('div', { class: 'hint', text: 'Еда появится на суше в квадрате вокруг выбранной клетки. Esc — отмена выбора.' }),
      ),
      el(
        'section',
        { class: 'tool' },
        el('h3', { text: 'Рост растений' }),
        el('div', { class: 'form-row range-row' }, this.regrowth, this.regrowthLabel),
        el('div', { class: 'form-row' }, this.proposeBtn),
      ),
      this.toolError,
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
      if (f.paused === this.paused) return;
      this.paused = f.paused;
      for (const c of this.cards.values()) this.renderCard(c);
    });
    store.on('tab', (t) => {
      if (t === 'console') void this.loadList();
      else this.stopPick();
    });
  }

  private renderRegrowth(): void {
    const p = Number(this.regrowth.value);
    const note = p === 0 ? 'засуха' : p === 100 ? 'обычный рост' : p < 100 ? 'медленнее обычного' : 'быстрее обычного';
    setText(this.regrowthLabel, `${p} % · ${note}`);
  }

  private renderEnabled(): void {
    const on = store.controlsEnabled;
    for (const c of [this.radius, this.units, this.pickBtn, this.regrowth, this.proposeBtn]) c.disabled = !on;
    // Без связи команды тоже выключены, но о том говорит полоса сверху, а не ключ.
    this.noTokenNote.hidden = store.auth === 'ok';
    for (const card of this.cards.values()) this.renderCard(card);
    if (!on) this.stopPick();
  }

  // ---- выбор места ----

  private togglePick(): void {
    if (this.picking) {
      this.stopPick();
      return;
    }
    const r = intIn(this.radius, 0, 16);
    const u = intIn(this.units, 1, 250);
    if (r === null) return this.showToolError('Радиус — целое число от 0 до 16.');
    if (u === null) return this.showToolError('Еды на клетку — целое число от 1 до 250.');
    this.showToolError(null);
    this.picking = true;
    setText(this.pickBtn, 'Отменить выбор (Esc)');
    this.pickBtn.classList.add('active');
    this.pick.start(
      r,
      (x, y) => {
        this.stopPick();
        void this.propose({ type: 'add_food', x, y, radius: r, units: u });
      },
      () => this.stopPick(),
    );
  }

  private stopPick(): void {
    if (!this.picking) return;
    this.picking = false;
    setText(this.pickBtn, 'Выбрать место на карте');
    this.pickBtn.classList.remove('active');
    this.pick.stop();
  }

  private showToolError(text: string | null): void {
    this.toolError.hidden = text === null;
    setText(this.toolError, text ?? '');
  }

  // ---- предложения ----

  private async propose(command: Command): Promise<void> {
    this.showToolError(null);
    try {
      const p = await api.propose(command);
      this.upsert(p, true);
    } catch (e) {
      this.showToolError(e instanceof ApiError ? e.message : 'Не удалось создать предложение.');
    }
  }

  private async loadList(): Promise<void> {
    try {
      const { proposals } = await api.proposals();
      this.listError.hidden = true;
      // Новые в конце ответа — показываем новые сверху.
      for (const p of proposals) this.upsert(p, false);
    } catch (e) {
      this.listError.hidden = false;
      setText(this.listError, e instanceof ApiError ? e.message : 'Не удалось получить список предложений.');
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
        setText(c.result, res.ok ? `выполнено (команда №${p.command_id})` : `отклонено: ${res.text}`);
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
      setText(c.error, e instanceof ApiError ? e.message : 'Не получилось.');
      if (e instanceof ApiError && e.status === 409) void this.loadList();
    } finally {
      c.busy = false;
      this.renderCard(c);
    }
  }
}
