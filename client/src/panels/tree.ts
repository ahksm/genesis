// «Семейное древо»: панель поверх карты. Вкладка «Древо» — предки агента до
// бабушек и дедушек, его пары с общими детьми и потомки до правнуков
// (/v1/agents/{id}/tree) рамками с линиями к родителям; нажатие на рамку
// выбирает этого агента, и древо строится от него. Вкладка «Роды» — первые
// агенты мира и их потомки (/v1/lineages).

import { api, ApiError, type Lineage, type Lineages, type Tree, type TreeNode, type TreePerson } from '../api';
import { button, clear, el, setText } from '../dom';
import { agentName, count, formatInt, plural } from '../format';
import { bySex, descendantsText, sexMark } from '../kin';
import { store } from '../state';

/** Рамка человека, пикселей. */
const BOX_W = 180;
const BOX_H = 58;
/** Промежуток между рамками в ряду и высота ряда. */
const GAP_X = 14;
const ROW_H = BOX_H + 56;
const PAD = 16;
const SLOT = BOX_W + GAP_X;
const POLL_MS = 5000;

type Mode = 'tree' | 'lineages';

interface Placed {
  p: TreeNode;
  /** Центр рамки по x и её верх. */
  x: number;
  y: number;
}

export class FamilyTree {
  private readonly root: HTMLElement;
  private readonly title: HTMLElement;
  private readonly note: HTMLElement;
  private readonly scroll: HTMLElement;
  private readonly modeBtns = new Map<Mode, HTMLButtonElement>();
  /** Пояснения, нужные только древу (не родам). */
  private readonly treeKeys: HTMLElement[] = [];
  private mode: Mode = 'tree';
  private agent: number | null = null;
  private tree: Tree | null = null;
  private lineages: Lineages | null = null;
  private key = '';
  private abort: AbortController | null = null;
  private timer: number | null = null;
  /** Древо нарисовано для этого агента: при обновлении прокрутка остаётся, где была. */
  private drawnFor: number | null = null;

  constructor(root: HTMLElement) {
    this.root = root;
    root.setAttribute('role', 'dialog');
    root.setAttribute('aria-label', 'Семейное древо');
    this.title = el('h2', { class: 'tree-title', text: 'Семейное древо' });
    const modes = el('span', { class: 'seg', attrs: { role: 'group', 'aria-label': 'Что показать' } });
    for (const [m, label] of [
      ['tree', 'Древо агента'],
      ['lineages', 'Роды первых агентов'],
    ] as Array<[Mode, string]>) {
      const b = button(label, () => this.setMode(m), 'seg-btn');
      this.modeBtns.set(m, b);
      modes.append(b);
    }
    const close = button('Закрыть', () => this.close(), 'btn btn-small');
    close.title = 'Закрыть древо (Esc)';
    this.note = el('div', { class: 'tree-note' });
    this.scroll = el('div', { class: 'tree-scroll', attrs: { tabindex: '0' } });
    const legend = el(
      'div',
      { class: 'tree-legend' },
      el('span', { class: 'legend-item' }, sexMark('female', 12), 'женщина'),
      el('span', { class: 'legend-item' }, sexMark('male', 12), 'мужчина'),
      el('span', { class: 'legend-item' }, el('span', { class: 'tree-key-dead' }), 'умершие — серым'),
    );
    this.treeKeys.push(
      el('span', { class: 'legend-item' }, el('span', { class: 'tree-key-root' }), 'чьё это древо'),
      el('span', { class: 'legend-item' }, el('span', { class: 'tree-key-line' }), 'линии — от родителей к детям; дети агента — от второго родителя'),
    );
    legend.append(...this.treeKeys);
    root.append(el('div', { class: 'tree-head' }, this.title, modes, close), this.note, this.scroll, legend);
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !this.root.hidden) this.close();
    });
    // Выбрали другого агента (на карте, ссылкой в карточке): древо — от него.
    store.on('select', ({ id }) => {
      if (!this.root.hidden && id !== null && id !== this.agent) this.open(id);
    });
    document.addEventListener('visibilitychange', () => this.syncPolling());
  }

  get isOpen(): boolean {
    return !this.root.hidden;
  }

  open(id: number): void {
    const again = this.agent === id && !this.root.hidden;
    this.agent = id;
    this.root.hidden = false;
    if (!again) {
      this.tree = null;
      this.key = '';
    }
    this.setMode(this.mode);
    this.syncPolling();
  }

  close(): void {
    this.root.hidden = true;
    this.abort?.abort();
    this.abort = null;
    this.syncPolling();
  }

  private setMode(m: Mode): void {
    this.mode = m;
    for (const [k, b] of this.modeBtns) {
      b.classList.toggle('active', k === m);
      b.setAttribute('aria-pressed', String(k === m));
    }
    for (const k of this.treeKeys) k.hidden = m !== 'tree';
    this.key = '';
    this.drawnFor = null;
    this.render();
    void this.load();
  }

  /** Пока древо открыто, оно обновляется: рождаются и умирают. */
  private syncPolling(): void {
    const want = !this.root.hidden && document.visibilityState === 'visible';
    if (want && this.timer === null) this.timer = window.setInterval(() => void this.load(), POLL_MS);
    else if (!want && this.timer !== null) {
      clearInterval(this.timer);
      this.timer = null;
    }
  }

  private async load(): Promise<void> {
    if (this.root.hidden || this.abort) return;
    const ctrl = new AbortController();
    this.abort = ctrl;
    const mode = this.mode;
    const id = this.agent;
    try {
      if (mode === 'tree') {
        if (id === null) return;
        const t = await api.tree(id, ctrl.signal);
        if (this.mode !== mode || this.agent !== id) return;
        this.tree = t;
      } else {
        this.lineages = await api.lineages(ctrl.signal);
        if (this.mode !== mode) return;
      }
      this.render();
    } catch (e) {
      if (ctrl.signal.aborted) return;
      clear(this.scroll);
      this.key = '';
      const text = e instanceof ApiError && e.status === 404 ? `Агента ${agentName(id ?? 0)} нет в этом мире.` : e instanceof ApiError ? e.message : 'Не удалось загрузить древо.';
      this.scroll.append(el('div', { class: 'error-box', text }));
    } finally {
      if (this.abort === ctrl) this.abort = null;
    }
  }

  private render(): void {
    if (this.mode === 'tree') this.renderTree();
    else this.renderLineages();
  }

  // ---- древо агента ----

  private renderTree(): void {
    const id = this.agent;
    setText(this.title, id === null ? 'Семейное древо' : `Семейное древо ${agentName(id)}`);
    const t = this.tree;
    if (!t || t.agent !== id) {
      if (this.key !== 'loading') {
        this.key = 'loading';
        clear(this.scroll);
        setText(this.note, '');
        this.scroll.append(el('div', { class: 'muted tree-wait', text: 'Загружаю древо…' }));
      }
      return;
    }
    const key = JSON.stringify(t);
    if (key === this.key) return;
    this.key = key;
    const n = t.people.length;
    const anc = t.people.filter((p) => p.depth < 0).length;
    const desc = t.people.filter((p) => p.depth > 0).length;
    const parts = [
      `${capital(count(n, ['человек', 'человека', 'человек']))} в древе`,
      anc > 0 ? `предков ${formatInt(anc)}` : 'предков в мире нет',
      desc > 0 ? `потомков ${formatInt(desc)}` : 'потомков нет',
    ];
    let text = `${parts.join(', ')}. Нажмите на человека, чтобы открыть его карточку и его древо.`;
    if (t.truncated) text += ` Показаны не все потомки: в древе не больше ${formatInt(t.max_people)} человек.`;
    setText(this.note, text);
    const keep = this.drawnFor === t.agent ? { left: this.scroll.scrollLeft, top: this.scroll.scrollTop } : null;
    clear(this.scroll);
    const placed = layout(t);
    const canvas = drawTree(placed, t.agent, (pid) => this.pick(pid));
    this.scroll.append(canvas);
    if (keep) {
      this.scroll.scrollLeft = keep.left;
      this.scroll.scrollTop = keep.top;
    } else {
      // Сам агент — посередине окна.
      const me = placed.find((q) => q.p.id === t.agent);
      if (me) {
        this.scroll.scrollLeft = Math.max(0, me.x - this.scroll.clientWidth / 2);
        this.scroll.scrollTop = Math.max(0, me.y + BOX_H / 2 - this.scroll.clientHeight / 2);
      }
    }
    this.drawnFor = t.agent;
  }

  private pick(id: number): void {
    store.select(id, true);
    store.setTab('agent');
    this.open(id);
  }

  // ---- роды первых агентов ----

  private renderLineages(): void {
    setText(this.title, 'Роды первых агентов');
    const l = this.lineages;
    if (!l) {
      if (this.key !== 'loading') {
        this.key = 'loading';
        clear(this.scroll);
        setText(this.note, '');
        this.scroll.append(el('div', { class: 'muted tree-wait', text: 'Загружаю роды…' }));
      }
      return;
    }
    const key = JSON.stringify([l.founders, l.total, l.complete, l.people.length]);
    if (key === this.key) return;
    this.key = key;
    setText(
      this.note,
      `Агенты без родителей в мире — первые и добавленные оператором — и их потомки. Всего в мире ${plural(l.total, ['жил', 'жили', 'жили'])} ${count(l.total, ['агент', 'агента', 'агентов'])}. Нажмите на агента, чтобы открыть его древо.`,
    );
    clear(this.scroll);
    const box = el('div', { class: 'lineages' });
    if (l.complete && l.people.length > 0) box.append(generations(l.people));
    const most = Math.max(1, ...l.founders.map((f) => f.descendants));
    const list = el('ol', { class: 'lineage-list' });
    for (const f of l.founders) {
      const dead = !f.alive;
      const open = button('', () => {
        this.mode = 'tree';
        this.pick(f.agent);
      }, `lineage-who${dead ? ' dead' : ''}`);
      open.append(sexMark(f.sex, 12, dead), el('span', { text: agentName(f.agent) }));
      open.title = `Открыть древо ${agentName(f.agent)}`;
      const rest = lineageText(f);
      const bar = el('span', { class: 'lineage-bar', title: `потомков ${formatInt(f.descendants)}, живы ${formatInt(f.living_descendants)}` });
      const all = el('span', { class: 'lineage-all' });
      all.style.width = `${(f.descendants / most) * 100}%`;
      const alive = el('span', { class: 'lineage-alive' });
      alive.style.width = `${f.descendants > 0 ? (f.living_descendants / f.descendants) * 100 : 0}%`;
      all.append(alive);
      bar.append(all);
      list.append(
        el(
          'li',
          { class: 'lineage' },
          open,
          el('span', { class: 'lineage-text' }, el('span', { text: rest }), el('span', { class: 'muted', text: f.founder ? '' : ` · ${bySex(f.sex, ['добавлен', 'добавлена'])} оператором` })),
          bar,
        ),
      );
    }
    box.append(
      el(
        'div',
        { class: 'lineage-legend' },
        el('span', { class: 'legend-item' }, el('span', { class: 'lineage-key-alive' }), 'потомки, которые живы'),
        el('span', { class: 'legend-item' }, el('span', { class: 'lineage-key-all' }), 'умершие потомки'),
      ),
      list,
    );
    if (!l.complete) box.append(el('div', { class: 'hint', text: `В мире жило больше ${formatInt(l.max_people)} агентов: сводка по поколениям не показана.` }));
    this.scroll.append(box);
  }
}

/** «5 потомков, из них живы 4, до 2-го поколения»; «потомков нет». */
function lineageText(f: Lineage): string {
  const depth = f.descendants > 0 && f.generations > 0 ? `, до ${formatInt(f.generations)}-го поколения` : '';
  return `${descendantsText(f.descendants, f.living_descendants)}${depth}`;
}

/** Сколько было и сколько живы в каждом поколении. */
function generations(people: TreePerson[]): HTMLElement {
  const by = new Map<number, { all: number; alive: number }>();
  for (const p of people) {
    const g = by.get(p.generation) ?? { all: 0, alive: 0 };
    g.all++;
    if (p.alive) g.alive++;
    by.set(p.generation, g);
  }
  const rows = [...by.entries()].sort((a, b) => a[0] - b[0]);
  const table = el('table', { class: 'data-table gen-table' });
  table.append(el('thead', null, el('tr', null, el('th', { text: 'Поколение' }), el('th', { text: 'Жили' }), el('th', { text: 'Живы сейчас' }))));
  const body = el('tbody');
  for (const [g, c] of rows) {
    body.append(el('tr', null, el('td', { text: g === 0 ? '0 (без родителей в мире)' : formatInt(g) }), el('td', { text: formatInt(c.all) }), el('td', { text: formatInt(c.alive) })));
  }
  table.append(body);
  return el('div', { class: 'gen-box' }, table);
}

// ---- раскладка ----

/**
 * Ряды по depth: −2 бабушки и дедушки, −1 родители, 0 агент и его пары,
 * 1–3 потомки. Предки — над агентом, мать слева, отец справа; пары — справа
 * от агента; потомки — деревом вниз, дети каждого под ним.
 */
function layout(t: Tree): Placed[] {
  const byId = new Map(t.people.map((p) => [p.id, p]));
  const me = byId.get(t.agent);
  if (!me) return [];
  const minDepth = Math.min(0, ...t.people.map((p) => p.depth));
  const top = (depth: number): number => PAD + (depth - minDepth) * ROW_H;
  const out: Placed[] = [];
  const put = (p: TreeNode, x: number): void => {
    out.push({ p, x, y: top(p.depth) });
  };
  const X0 = 0;
  put(me, X0);
  // Предки.
  const mother = me.mother !== null ? byId.get(me.mother) : undefined;
  const father = me.father !== null ? byId.get(me.father) : undefined;
  const both = mother && father;
  const parentsOf = (p: TreeNode | undefined, x: number, side: number): void => {
    if (!p) return;
    put(p, x);
    const gm = p.mother !== null ? byId.get(p.mother) : undefined;
    const gf = p.father !== null ? byId.get(p.father) : undefined;
    // У обоих родителей свои пары бабушек и дедушек: раздвигаем их наружу.
    const c = both ? x + side * (SLOT / 2 + GAP_X) : x;
    if (gm && gf) {
      put(gm, c - SLOT / 2);
      put(gf, c + SLOT / 2);
    } else if (gm || gf) {
      put((gm ?? gf) as TreeNode, c);
    }
  };
  if (both) {
    parentsOf(mother, X0 - SLOT / 2, -1);
    parentsOf(father, X0 + SLOT / 2, 1);
  } else {
    parentsOf(mother ?? father, X0, 0);
  }
  // Пары агента — справа от него.
  const partners = t.people.filter((p) => p.depth === 0 && p.id !== me.id);
  partners.forEach((p, k) => put(p, X0 + (k + 1) * SLOT));
  // Потомки: у каждого — свои дети (по матери или отцу, кто есть в древе).
  const placedIds = new Set(out.map((q) => q.p.id));
  const kids = new Map<number, TreeNode[]>();
  const desc = t.people.filter((p) => p.depth > 0).sort((a, b) => a.born_tick - b.born_tick || a.id - b.id);
  const descIds = new Set(desc.map((p) => p.id));
  for (const c of desc) {
    // Родитель-потомок (или сам агент), а не пара агента.
    const parent = [c.mother, c.father].find((x) => x !== null && (x === me.id || descIds.has(x)));
    if (parent === undefined || parent === null) continue;
    const list = kids.get(parent) ?? [];
    list.push(c);
    kids.set(parent, list);
  }
  // Дети агента — по парам в порядке пар, потом остальные.
  const order = new Map(partners.map((p, k) => [p.id, k]));
  const other = (c: TreeNode): number | null => (c.mother === me.id ? c.father : c.mother);
  const mine = (kids.get(me.id) ?? []).sort((a, b) => {
    const ka = order.get(other(a) ?? -1) ?? partners.length;
    const kb = order.get(other(b) ?? -1) ?? partners.length;
    return ka - kb || a.born_tick - b.born_tick || a.id - b.id;
  });
  kids.set(me.id, mine);
  const widths = new Map<number, number>();
  const width = (id: number): number => {
    const known = widths.get(id);
    if (known !== undefined) return known;
    const ch = kids.get(id) ?? [];
    const w = Math.max(BOX_W, ch.reduce((a, c) => a + width(c.id), 0) + GAP_X * Math.max(0, ch.length - 1));
    widths.set(id, w);
    return w;
  };
  const placeKids = (id: number, cx: number): void => {
    const ch = kids.get(id) ?? [];
    if (ch.length === 0) return;
    const total = ch.reduce((a, c) => a + width(c.id), 0) + GAP_X * (ch.length - 1);
    let x = cx - total / 2;
    for (const c of ch) {
      const w = width(c.id);
      if (!placedIds.has(c.id)) {
        placedIds.add(c.id);
        put(c, x + w / 2);
        placeKids(c.id, x + w / 2);
      }
      x += w + GAP_X;
    }
  };
  // Дети — под агентом и его парами.
  placeKids(me.id, X0 + (partners.length * SLOT) / 2);
  // Сдвиг: самая левая рамка — у края.
  const minX = Math.min(...out.map((q) => q.x - BOX_W / 2));
  for (const q of out) q.x += PAD - minX;
  return out;
}

function drawTree(placed: Placed[], rootId: number, pick: (id: number) => void): HTMLElement {
  const NS = 'http://www.w3.org/2000/svg';
  const maxX = Math.max(...placed.map((q) => q.x + BOX_W / 2)) + PAD;
  const maxY = Math.max(...placed.map((q) => q.y + BOX_H)) + PAD;
  const canvas = el('div', { class: 'tree-canvas' });
  canvas.style.width = `${Math.ceil(maxX)}px`;
  canvas.style.height = `${Math.ceil(maxY)}px`;
  const s = document.createElementNS(NS, 'svg');
  s.setAttribute('width', String(Math.ceil(maxX)));
  s.setAttribute('height', String(Math.ceil(maxY)));
  s.setAttribute('class', 'tree-lines');
  s.setAttribute('aria-hidden', 'true');
  const at = new Map(placed.map((q) => [q.p.id, q]));
  let d = '';
  const couples = new Map<string, { x: number; y: number }>();
  const coupleCount = new Map<number, number>();
  /** Откуда идёт линия к ребёнку: от пары (полоска под обоими) или от одного родителя. */
  const anchor = (c: TreeNode): { x: number; y: number } | null => {
    const m = c.mother !== null ? at.get(c.mother) : undefined;
    const f = c.father !== null ? at.get(c.father) : undefined;
    // Ребёнок агента и одной из его пар (они стоят в ряд справа от него) —
    // от этой пары: линия от середины пары легла бы под чужую рамку.
    const partner = m && f && m.y === f.y ? (m.p.id === rootId ? f : f.p.id === rootId ? m : undefined) : undefined;
    if (partner) return { x: partner.x, y: partner.y + BOX_H };
    if (m && f && m.y === f.y) {
      const key = `${m.p.id}:${f.p.id}`;
      let a = couples.get(key);
      if (!a) {
        // Пары одного ряда — на разной высоте, чтобы полоски не сливались.
        const k = coupleCount.get(m.y) ?? 0;
        coupleCount.set(m.y, k + 1);
        const y = m.y + BOX_H + 7 + k * 5;
        d += `M${m.x},${m.y + BOX_H}V${y}H${f.x}V${f.y + BOX_H}`;
        a = { x: (m.x + f.x) / 2, y };
        couples.set(key, a);
      }
      return a;
    }
    const p = m ?? f;
    return p ? { x: p.x, y: p.y + BOX_H } : null;
  };
  // Дети разных пар одного ряда — от шин на разной высоте: видно, чьи они.
  const busOf = new Map<string, number>();
  const busCount = new Map<number, number>();
  for (const q of placed) {
    const a = anchor(q.p);
    if (!a) continue;
    const key = `${q.y}|${a.x}|${a.y}`;
    let k = busOf.get(key);
    if (k === undefined) {
      k = busCount.get(q.y) ?? 0;
      busCount.set(q.y, k + 1);
      busOf.set(key, k);
    }
    const bus = q.y - 12 - (k % 4) * 5;
    d += `M${a.x},${a.y}V${bus}H${q.x}V${q.y}`;
  }
  const path = document.createElementNS(NS, 'path');
  path.setAttribute('d', d);
  path.setAttribute('class', 'tree-path');
  s.append(path);
  canvas.append(s);
  const root = at.get(rootId)?.p;
  for (const q of placed) {
    const p = q.p;
    const dead = !p.alive;
    // У ребёнка агента — и второй родитель: «дочь, мать — A15».
    const other = root && p.depth === 1 ? (p.mother === root.id ? p.father : p.father === root.id ? p.mother : null) : null;
    const rel = p.relation && other !== null ? `${p.relation}, ${p.mother === other ? 'мать' : 'отец'} — ${agentName(other)}` : p.relation ?? '';
    const status = dead ? bySex(p.sex, ['умер', 'умерла']) : '';
    const b = el(
      'button',
      {
        class: `tree-box${dead ? ' dead' : ''}${p.id === rootId ? ' root' : ''}`,
        attrs: { type: 'button' },
        title: [agentName(p.id), rel || 'чьё это древо', p.life_text, p.years_text, status, p.children > 0 ? `детей ${formatInt(p.children)}` : ''].filter((x) => x).join(' · '),
      },
      el('span', { class: 'tree-line1' }, sexMark(p.sex, 12, dead), el('span', { class: 'tree-name', text: agentName(p.id) }), el('span', { class: 'tree-rel', text: rel })),
      el('span', { class: 'tree-line2', text: dead ? `${p.years_text}, ${status}` : p.years_text }),
      el('span', { class: 'tree-line3', text: p.life_text }),
    );
    b.style.left = `${q.x - BOX_W / 2}px`;
    b.style.top = `${q.y}px`;
    b.style.width = `${BOX_W}px`;
    b.style.height = `${BOX_H}px`;
    b.addEventListener('click', () => pick(p.id));
    canvas.append(b);
  }
  return canvas;
}

function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
