// Пол и родство на странице: значок пола (та же форма, что у жетона на карте),
// ссылки на агентов в текстах сервера, слова по полу.

import type { Sex } from './api';
import { el } from './dom';
import { agentName, count, formatInt, plural } from './format';
import { store } from './state';

/**
 * Форма жетона по полу: у женщин — круг, у мужчин — скруглённый квадрат.
 * Цвет у обоих один: пол не кодируется цветом.
 */
export function isMale(sex: Sex | string | null | undefined): boolean {
  return sex === 'male';
}

export function sexWord(sex: Sex | string | null | undefined): string {
  return sex === 'male' ? 'мужчина' : sex === 'female' ? 'женщина' : '';
}

/** Слово по полу: ['умер', 'умерла']. */
export function bySex(sex: Sex | string | null | undefined, forms: readonly [string, string]): string {
  return sex === 'female' ? forms[1] : forms[0];
}

const NS = 'http://www.w3.org/2000/svg';

/**
 * Значок пола размером size px: светлая фигура с тёмной обводкой, как жетон
 * на карте. dead — серый.
 */
export function sexMark(sex: Sex | string | null | undefined, size = 12, dead = false): SVGSVGElement {
  const s = document.createElementNS(NS, 'svg');
  s.setAttribute('width', String(size));
  s.setAttribute('height', String(size));
  s.setAttribute('viewBox', '0 0 12 12');
  s.setAttribute('class', `sex-mark${dead ? ' dead' : ''}`);
  s.setAttribute('aria-hidden', 'true');
  const shape = isMale(sex) ? document.createElementNS(NS, 'rect') : document.createElementNS(NS, 'circle');
  if (isMale(sex)) {
    for (const [k, v] of Object.entries({ x: '1.5', y: '1.5', width: '9', height: '9', rx: '2.6' })) shape.setAttribute(k, v);
  } else {
    for (const [k, v] of Object.entries({ cx: '6', cy: '6', r: '4.8' })) shape.setAttribute(k, v);
  }
  shape.setAttribute('class', 'sex-shape');
  s.append(shape);
  const t = document.createElementNS(NS, 'title');
  t.textContent = sexWord(sex);
  s.append(t);
  return s;
}

/** Ссылка на агента: открывает его карточку и показывает на карте. */
export function agentLink(id: number, dead = false): HTMLButtonElement {
  const b = el('button', { class: `btn btn-link agent-link${dead ? ' dead' : ''}`, text: agentName(id), attrs: { type: 'button' } });
  b.addEventListener('click', (ev) => {
    ev.stopPropagation();
    store.select(id, true);
    store.setTab('agent');
  });
  return b;
}

const AGENT_RE = /\bA(\d+)\b/g;

/**
 * Текст сервера, где номера агентов («кормит грудью A14») стали ссылками.
 * Текст вставляется только как текст.
 */
export function linkify(text: string, cls = ''): HTMLElement {
  const out = el('span', cls ? { class: cls } : null);
  let at = 0;
  for (const m of text.matchAll(AGENT_RE)) {
    const i = m.index ?? 0;
    if (i > at) out.append(text.slice(at, i));
    out.append(agentLink(Number(m[1])));
    at = i + m[0].length;
  }
  if (at < text.length) out.append(text.slice(at));
  return out;
}

/** «5 потомков, из них живы 4»; «1 потомок, жив»; «3 потомка, живых нет». */
export function descendantsText(all: number, alive: number): string {
  if (all === 0) return 'потомков нет';
  const living = alive === all ? (all === 1 ? 'жив' : 'все живы') : alive === 0 ? 'живых нет' : `из них ${plural(alive, ['жив', 'живы', 'живы'])} ${formatInt(alive)}`;
  return `${count(all, ['потомок', 'потомка', 'потомков'])}, ${living}`;
}

/** Слова о состоянии по полу: «болен» / «больна». */
const STATE_WORDS = {
  sick: ['болен', 'больна'],
  hurt: ['ранен', 'ранена'],
  infected: ['заражён', 'заражена'],
  infectious: ['заразен', 'заразна'],
  healthy: ['здоров', 'здорова'],
  dead: ['умер', 'умерла'],
} as const;

export function stateWord(sex: Sex | string | null | undefined, key: keyof typeof STATE_WORDS): string {
  return bySex(sex, STATE_WORDS[key]);
}

/** Маленький — меньше 300 ‰ роста взрослого (младенец, ещё не ходит). */
const SMALL_BABY = 300;

/**
 * Что делает маленький, если сервер говорит «стоит на месте» или «спит»: того,
 * кого несут, — «на руках у A…», младенца на земле — «лежит». null — слово
 * сервера верно.
 */
export function smallChildDoing(a: { action: string; asleep: boolean; carried_by?: number | null; size?: number }): string | null {
  const still = a.asleep || a.action === 'idle' || a.action === 'rest' || a.action === 'sleep';
  if (!still) return null;
  if (a.carried_by !== undefined && a.carried_by !== null) return `${a.asleep ? 'спит ' : ''}на руках у ${agentName(a.carried_by)}`;
  if (!a.asleep && a.action === 'idle' && a.size !== undefined && a.size < SMALL_BABY) return 'лежит';
  return null;
}
