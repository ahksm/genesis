// Вкладка «Летопись»: заметные события истории мира из /v1/chronicle — новые
// сверху, по временам года. Старые записи подгружаются при прокрутке вниз
// (before=), новые — пока вкладка открыта. Запись об агенте открывает его
// карточку, у записи с событием есть «Почему?».

import { api, ApiError, type Chronicle, type ChronicleEntry } from '../api';
import { button, clear, el, setText } from '../dom';
import { agentName, count, formatInt } from '../format';
import { linkify } from '../kin';
import { store } from '../state';
import { WhyBox } from './events';

const PAGE = 50;
const POLL_MS = 3000;

/** Ярлык и класс записи: слово рядом с датой, цвет — в CSS. */
const KINDS: Record<string, { label: string; cls: string }> = {
  first_case: { label: 'впервые', cls: 'health' },
  epidemic_start: { label: 'эпидемия', cls: 'health' },
  epidemic_end: { label: 'эпидемия', cls: 'health-end' },
  death: { label: 'смерть', cls: 'death' },
  first_elder: { label: 'старость', cls: 'elder' },
  famine_start: { label: 'голод', cls: 'famine' },
  famine_end: { label: 'голод', cls: 'famine-end' },
  heat_wave: { label: 'жара', cls: 'heat' },
  frost: { label: 'морозы', cls: 'frost' },
  drought_start: { label: 'засуха', cls: 'drought' },
  drought_end: { label: 'засуха', cls: 'drought-end' },
  // Жизненный цикл.
  maternal_death: { label: 'смерть при родах', cls: 'death' },
  last_founder_died: { label: 'первые агенты', cls: 'elder' },
  first_birth: { label: 'рождение', cls: 'birth' },
  first_twins: { label: 'двойня', cls: 'birth' },
  first_grandchild: { label: 'третье поколение', cls: 'birth' },
  world_born_parents: { label: 'рождение', cls: 'birth' },
  population_record: { label: 'население', cls: 'people' },
  population_halved: { label: 'население', cls: 'people-down' },
  extinct: { label: 'население', cls: 'people-down' },
  // Мир без края.
  group_far: { label: 'переход', cls: 'people' },
};

interface SeasonBlock {
  key: string;
  root: HTMLElement;
  list: HTMLElement;
}

export class ChroniclePanel {
  private readonly root: HTMLElement;
  private readonly status: HTMLElement;
  private readonly box: HTMLElement;
  private readonly empty: HTMLElement;
  private readonly more: HTMLElement;
  private readonly error: HTMLElement;
  private readonly why = new WhyBox();
  /** «Почему?» открывается прямо под своей записью: место в длинном списке не теряется. */
  private readonly whySlot = el('li', { class: 'chron-why' }, this.why.root);
  private readonly blocks: SeasonBlock[] = [];
  private readonly seen = new Set<number>();
  /** before для следующей, более старой, страницы; null — старше нет. */
  private nextBefore: number | null = null;
  private newest = 0;
  private total = 0;
  private loaded = false;
  private loadingOlder = false;
  private polling = false;
  private timer: number | null = null;
  private readonly observer: IntersectionObserver;

  constructor(root: HTMLElement) {
    this.root = root;
    this.status = el('div', { class: 'chron-status' });
    this.box = el('div', { class: 'chron' });
    this.empty = el('div', { class: 'empty-hint chron-empty', hidden: true });
    this.more = el('div', { class: 'chron-more muted', hidden: true });
    this.error = el('div', { class: 'error-box', hidden: true });
    root.append(
      el('p', { class: 'lead', text: 'Заметные события истории мира: рождения и новые поколения, смерти, болезни и эпидемии, старость, рост и убыль населения, голод, жара, морозы и засухи. Новые сверху.' }),
      this.status,
      this.error,
      this.empty,
      this.box,
      this.more,
    );
    // Дошли до конца списка — просим записи старше.
    this.observer = new IntersectionObserver((items) => {
      if (items.some((i) => i.isIntersecting)) void this.loadOlder();
    }, { root, rootMargin: '0px 0px 300px 0px' });
    this.observer.observe(this.more);
    store.on('tab', () => this.sync());
    document.addEventListener('visibilitychange', () => this.sync());
    this.sync();
  }

  private get visible(): boolean {
    return store.tab === 'chronicle' && document.visibilityState === 'visible';
  }

  private sync(): void {
    if (this.visible && this.timer === null) {
      void this.poll();
      this.timer = window.setInterval(() => void this.poll(), POLL_MS);
    } else if (!this.visible && this.timer !== null) {
      clearInterval(this.timer);
      this.timer = null;
    }
  }

  /** Самые новые записи: при первом показе — первая страница, потом — только новее уже показанных. */
  private async poll(): Promise<void> {
    if (this.polling) return;
    this.polling = true;
    try {
      const page = await api.chronicle({ limit: PAGE });
      this.error.hidden = true;
      this.total = page.total;
      if (!this.loaded) {
        this.loaded = true;
        this.append(page);
        this.nextBefore = page.next_before;
      } else {
        this.prependNew(page);
      }
    } catch (e) {
      this.error.hidden = false;
      setText(this.error, e instanceof ApiError ? e.message : 'Не удалось загрузить летопись.');
    } finally {
      this.polling = false;
      this.renderStatus();
    }
  }

  private async loadOlder(): Promise<void> {
    if (!this.loaded || this.loadingOlder || this.nextBefore === null) return;
    this.loadingOlder = true;
    setText(this.more, 'Загружаю записи старше…');
    try {
      const page = await api.chronicle({ before: this.nextBefore, limit: PAGE });
      this.total = page.total;
      this.append(page);
      this.nextBefore = page.next_before;
    } catch (e) {
      setText(this.more, e instanceof ApiError ? e.message : 'Не удалось загрузить записи старше.');
      this.loadingOlder = false;
      return;
    }
    this.loadingOlder = false;
    this.renderStatus();
    // Список всё ещё короче окна: просим дальше.
    const r = this.more.getBoundingClientRect();
    const host = this.root.getBoundingClientRect();
    if (this.nextBefore !== null && r.top < host.bottom + 300) void this.loadOlder();
  }

  /** Страница старше показанного: в конец, вклеивая в последнее время года. */
  private append(page: Chronicle): void {
    for (const s of page.seasons) {
      let block = this.blocks[this.blocks.length - 1];
      if (!block || block.key !== s.key) {
        block = this.block(s.key, s.title);
        this.blocks.push(block);
        this.box.append(block.root);
      }
      for (const e of s.entries) {
        if (this.seen.has(e.id)) continue;
        this.seen.add(e.id);
        this.newest = Math.max(this.newest, e.id);
        block.list.append(this.entry(e));
      }
    }
  }

  /** Записи новее показанных: наверх, в первое время года или в новое над ним. */
  private prependNew(page: Chronicle): void {
    const all = page.seasons.flatMap((s) => s.entries);
    const fresh = all.filter((e) => e.id > this.newest && !this.seen.has(e.id));
    if (fresh.length === 0) return;
    // Новых больше страницы: между ними и показанными был бы пропуск — начинаем заново.
    if (fresh.length === all.length && page.next_before !== null && this.seen.size > 0) {
      this.reset();
      return;
    }
    // Сверху вниз новые первыми; вставляем с самых старых из новых, каждую — в начало.
    for (let k = page.seasons.length - 1; k >= 0; k--) {
      const s = page.seasons[k];
      if (!s) continue;
      const entries = s.entries.filter((e) => e.id > this.newest && !this.seen.has(e.id));
      if (entries.length === 0) continue;
      let block = this.blocks[0];
      if (!block || block.key !== s.key) {
        block = this.block(s.key, s.title);
        this.blocks.unshift(block);
        this.box.prepend(block.root);
      }
      for (let i = entries.length - 1; i >= 0; i--) {
        const e = entries[i];
        if (!e) continue;
        this.seen.add(e.id);
        const row = this.entry(e);
        row.classList.add('fresh');
        block.list.prepend(row);
      }
    }
    for (const e of fresh) this.newest = Math.max(this.newest, e.id);
  }

  private reset(): void {
    this.why.close();
    clear(this.box);
    this.blocks.length = 0;
    this.seen.clear();
    this.newest = 0;
    this.nextBefore = null;
    this.loaded = false;
    void this.poll();
  }

  private block(key: string, title: string): SeasonBlock {
    const list = el('ol', { class: 'chron-list' });
    const root = el('section', { class: 'chron-season', attrs: { 'data-key': key } }, el('h3', { class: 'chron-title', text: title }), list);
    return { key, root, list };
  }

  private entry(e: ChronicleEntry): HTMLElement {
    const kind = KINDS[e.kind] ?? { label: '', cls: 'other' };
    const head = el('div', { class: 'chron-head' }, el('span', { class: 'chron-date', text: e.date_text }));
    if (kind.label) head.prepend(el('span', { class: `chron-tag tag-${kind.cls}`, text: kind.label }));
    const row = el('li', { class: `chron-entry kind-${kind.cls}` }, head, linkify(e.text, 'chron-text'));
    const actions = el('div', { class: 'chron-actions' });
    if (e.agent !== null) {
      const agent = e.agent;
      row.classList.add('clickable');
      row.title = `Открыть агента ${agentName(agent)}`;
      row.addEventListener('click', () => {
        store.select(agent, true);
        store.setTab('agent');
      });
      // Если агент назван в тексте, его номер там уже ссылка.
      if (!new RegExp(`\\bA${agent}\\b`).test(e.text)) {
        actions.append(
          button(
            `Агент ${agentName(agent)}`,
            (ev) => {
              ev.stopPropagation();
              store.select(agent, true);
              store.setTab('agent');
            },
            'btn btn-link',
          ),
        );
      }
    }
    if (e.event !== null) {
      const id = e.event;
      actions.append(
        button(
          'Почему?',
          (ev) => {
            ev.stopPropagation();
            row.after(this.whySlot);
            void this.why.open(id);
          },
          'btn btn-small btn-why',
        ),
      );
    }
    if (actions.childElementCount > 0) row.append(actions);
    return row;
  }

  private renderStatus(): void {
    const shown = this.seen.size;
    this.empty.hidden = !this.loaded || shown > 0;
    if (this.loaded && shown === 0) {
      setText(
        this.empty,
        'Летопись пока пуста: мир ещё молод. Сюда попадут первое рождение и новые поколения, смерти, первые болезни и эпидемии, первый агент, доживший до старости, рекорды и убыль населения, голод, жара, морозы и засухи.',
      );
    }
    const all = `В летописи ${count(this.total, ['запись', 'записи', 'записей'])}`;
    setText(this.status, !this.loaded ? 'Загружаю летопись…' : shown === 0 ? '' : shown < this.total ? `${all}, показано ${formatInt(shown)}.` : `${all}.`);
    this.more.hidden = !this.loaded || this.nextBefore === null;
    if (!this.loadingOlder && this.nextBefore !== null) setText(this.more, 'Прокрутите ниже — покажу записи старше.');
  }
}
