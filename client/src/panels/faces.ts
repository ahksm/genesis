// [персонажи] Портреты и настроение в панелях: шапка карточки агента (портрет,
// строка «Выражение: … — причина», облик словами, справка «Что выражают
// лица») и маленький портрет в строке списка агентов.
//
// Лицо всюду одно и то же: его считает `moodOf` (scene/mood.ts) по состоянию
// агента из кадра, а облик — книга обликов `looks` (scene/kinlook.ts: номер,
// родители, пол и рост; сборка — `lookOf` в scene/character.ts). У жетонов (вид
// `token`, всегда при профиле публикации `public`) лиц и портретов нет:
// настроение показано словом и значком.

import { MARK_INJURED, MARK_SICK, type FrameAgent } from '../api';
import { clear, el } from '../dom';
import { NO_BREAK } from '../format';
import { describeLook } from '../scene/character';
import { looks } from '../scene/kinlook';
import { resolveLook, type AgentLook } from '../scene/look';
import { MOODS, moods, type Mood, type MoodResult } from '../scene/mood';
import { drawPortrait, moodIconCanvas, portraitCanvas } from '../scene/portrait';
import { store } from '../state';

/** Вид агентов на этой странице (как на карте). */
export function pageLook(): AgentLook {
  return resolveLook(store.world?.profile?.class);
}

/** Рисует портрет живого агента из кадра; возвращает его настроение. */
export function drawAgentFace(canvas: HTMLCanvasElement, a: FrameAgent, look: AgentLook): MoodResult | null {
  const mood = moods.of(a.id);
  const marks = a.marks ?? 0;
  drawPortrait(canvas, looks.of(a.id), look === 'figure_face' ? (mood?.mood ?? null) : null, {
    bandage: (marks & MARK_INJURED) !== 0,
    sick: (marks & MARK_SICK) !== 0,
  });
  return mood;
}

/** Шапка карточки: то, что обновляется на месте. */
export interface CardFace {
  /** Портрет 32×32, увеличенный втрое. У жетонов спрятан. */
  face: HTMLCanvasElement;
  /** Строка «Выражение: устал — силы 14 %». */
  line: HTMLElement;
  /** Облик словами и справка о лицах. */
  more: HTMLElement;
  key: string;
  /** Облик словами (меняется, когда узнали родителей или агент подрос). */
  lookLine: HTMLElement;
  lookKey: string;
}

export function buildCardFace(id: number): CardFace {
  const look = pageLook();
  const face = portraitCanvas(3, 'portrait agent-face');
  face.hidden = look === 'token';
  const line = el('div', { class: 'agent-mood', text: '—' });
  const more = el('div', { class: 'agent-looks' });
  const lookLine = el('div', { class: 'agent-look-line' });
  if (look !== 'token') more.append(lookLine);
  more.append(moodHelp(id, look));
  return { face, line, more, key: '', lookLine, lookKey: '' };
}

/** Облик словами и от кого он: «кожа — между матерью A3 и отцом A6». */
function renderLookLine(c: CardFace, id: number): void {
  const l = looks.of(id);
  const p = looks.parents(id);
  const key = `${looks.generation}|${l.body}|${l.ageStage}|${l.sex ?? '-'}`;
  if (c.lookKey === key) return;
  c.lookKey = key;
  clear(c.lookLine);
  const words = describeLook(l)
    .map((f) => `${f.name.toLowerCase()}: ${f.value}`)
    .join('; ');
  c.lookLine.append(el('span', { class: 'muted', text: 'Illustration look (not simulated): ' }), words);
  const kin: string[] = [];
  if (p && p.mother !== null && p.father !== null) kin.push(`skin between mother A${p.mother} and father A${p.father}, hair colour from one of them`);
  else if (p && (p.mother !== null || p.father !== null)) kin.push(`skin and hair colour from ${p.mother !== null ? `mother A${p.mother}` : `father A${p.father}`}`);
  if (kin.length) c.lookLine.append(el('div', { class: 'hint', text: `${kin.join('; ')}; hairstyle and clothing are drawn, not simulated.` }));
}

/** Обновляет портрет и строку настроения. `live` — агент из кадра (жив), иначе он умер или кадра ещё нет. */
export function renderCardFace(c: CardFace, id: number, alive: boolean, live: FrameAgent | undefined): void {
  const look = pageLook();
  const faces = look === 'figure_face';
  c.face.classList.toggle('dead', !alive);
  if (look !== 'token') renderLookLine(c, id);
  if (!alive) {
    if (look !== 'token') drawPortrait(c.face, looks.of(id), null, { still: faces });
    c.face.title = 'died';
    setLine(c, 'dead', () => []);
    c.line.hidden = true;
    return;
  }
  c.line.hidden = false;
  const mood = live ? (look === 'token' ? moods.of(id) : drawAgentFace(c.face, live, look)) : null;
  if (!mood) {
    setLine(c, 'none', () => [el('span', { class: 'muted', text: faces ? 'Drawn expression: ' : 'Body state: ' }), '—']);
    return;
  }
  c.face.title = mood.reason;
  setLine(c, `${look}|${mood.mood}|${mood.why}`, () => [
    el('span', { class: 'muted', text: faces ? 'Drawn expression: ' : 'Body state: ' }),
    faces ? null : moodIconCanvas(mood.mood, 2),
    el('strong', { text: mood.label }),
    mood.why && mood.why !== mood.label ? ` — ${mood.why}` : '',
  ]);
}

function setLine(c: CardFace, key: string, build: () => Array<Node | string | null>): void {
  if (c.key === key) return;
  c.key = key;
  clear(c.line);
  for (const part of build()) if (part !== null && part !== '') c.line.append(part);
}

/**
 * Справка «Что выражают лица»: этот же агент во всех настроениях по порядку
 * выбора, от чего каждое бывает и как выглядит. Рисуется, когда её открыли.
 */
function moodHelp(id: number, look: AgentLook): HTMLDetailsElement {
  const faces = look === 'figure_face';
  const box = el('details', { class: 'mood-help' });
  box.append(el('summary', { text: faces ? 'How the drawn faces are chosen' : 'What the state icons mean' }));
  let built = false;
  box.addEventListener('toggle', () => {
    if (!box.open || built) return;
    built = true;
    const table = el('div', { class: 'mood-table' });
    const self = looks.of(id);
    for (const row of MOODS) {
      if (!row.drawn) continue;
      let pic: HTMLCanvasElement;
      if (faces) {
        pic = portraitCanvas(2, 'portrait mood-face');
        drawPortrait(pic, self, row.mood, stateFor(row.mood));
      } else {
        pic = moodIconCanvas(row.mood, 2);
      }
      table.append(
        el(
          'div',
          { class: 'mood-row' },
          pic,
          el(
            'div',
            { class: 'mood-text' },
            el('div', { class: 'mood-name', text: row.label }),
            el('div', { class: 'mood-cause', text: `When: ${row.cause}.` }),
            faces && row.face ? el('div', { class: 'mood-how', text: `Drawn as: ${row.face}.` }) : null,
          ),
        ),
      );
    }
    const later = MOODS.filter((r) => !r.drawn).map((r) => `«${r.label}»`);
    box.append(
      el('div', {
        class: 'hint',
        text: faces
          ? `The page picks the face from the agent’s body values this minute: the first row from the top that fits. It is a drawing of the body state, not an emotion simulated in the agent’s mind (emotions come with mind v1). Nothing in it is random; thresholds have a 3${NO_BREAK}% margin so the face does not flicker.`
          : 'The page picks the state from the agent’s body values this minute: the first row from the top that fits. It is not a simulated emotion. Nothing in it is random.',
      }),
      table,
    );
    if (later.length) box.append(el('div', { class: 'hint', text: `Later also: ${later.join(' and ')}.` }));
  });
  return box;
}

/** С каким телом показать настроение в справке: раненый — с повязкой, больной — бледный. */
function stateFor(mood: Mood): { bandage?: boolean; sick?: boolean } {
  if (mood === 'pain') return { bandage: true };
  if (mood === 'sick') return { sick: true };
  return {};
}
