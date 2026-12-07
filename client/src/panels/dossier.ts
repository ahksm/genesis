// The dossier of an agent and its «Why?» trail: what it did lately and the
// cause its brain recorded for each action (docs/decision-log.md). Texts
// come from the server, in English.

import { type Decisions, type Dossier, type KinRef } from '../api';
import { clear, el } from '../dom';
import { linkify } from '../kin';

/** Newest runs shown in the trail. */
const TRAIL_SHOWN = 12;

function row(term: string, value: string | Node): HTMLElement[] {
  return [el('dt', { text: term }), el('dd', null, typeof value === 'string' ? linkify(value) : value)];
}

function kinLine(list: KinRef[]): string {
  return list.map((k) => k.text).join('; ');
}

/** The dossier: who it is, kin, life events, condition, places, learning. */
export function renderDossier(box: HTMLElement, d: Dossier): void {
  clear(box);
  const facts = el('dl', { class: 'facts dossier-facts' });
  facts.append(...row('Agent', `${d.label}, ${d.sex}${d.name ? `, ${d.name}` : ''}`));
  facts.append(...row('Born', d.born_text));
  facts.append(...row('Age', d.death ? `${d.age_text} (at death)` : d.age_text));
  if (d.birthplace) facts.append(...row('Placed at', `(${d.birthplace.x}, ${d.birthplace.y})`));
  if (d.death) facts.append(...row('Died', `${d.death.date_text}: ${d.death.cause.replace(/_/g, ' ')}`));
  const parents = [d.mother, d.father].filter((k): k is KinRef => k !== null);
  if (parents.length) facts.append(...row('Parents', kinLine(parents)));
  if (d.siblings.length) facts.append(...row('Siblings', kinLine(d.siblings)));
  if (d.children.length) facts.append(...row('Children', kinLine(d.children)));
  if (d.partners.length) {
    facts.append(...row('Partners', d.partners.map((p) => `${p.text} (mated ${p.mated}×, ${p.children} children)`).join('; ')));
  }
  if (d.now) facts.append(...row('Now', d.now.text));
  if (d.places) facts.append(...row('Places', d.places.text));
  const learned = d.learned;
  if (learned) {
    if (learned.foods.length) facts.append(...row('Eats', learned.foods.map((f) => `${f.name} (${f.bites} bites)`).join(', ')));
    if (learned.aversions.length) facts.append(...row('Avoids', learned.aversions.map((a) => a.text).join('; ')));
    if (learned.bad_water.length) facts.append(...row('Bad water', learned.bad_water.map((w) => `(${w.x}, ${w.y})`).join(', ')));
    if (learned.kin.length) facts.append(...row('Knows as kin', learned.kin.map((k) => `A${k.agent} (${k.cues.join(', ').replace(/_/g, ' ')})`).join('; ')));
  }
  box.append(facts);
  if (d.untracked.length) {
    const list = d.untracked.map((u) => `${u.field.replace(/_/g, ' ')} (${u.text})`).join('; ');
    box.append(el('div', { class: 'hint', text: `Not tracked: ${list}.` }));
  }
  if (d.life_events.length) {
    const list = el('ol', { class: 'story dossier-events' });
    for (const e of d.life_events) {
      list.append(
        el(
          'li',
          { class: `story-item story-${e.kind}` },
          el('span', { class: 'story-dot' }),
          el('div', { class: 'story-when' }, el('span', { class: 'story-date', text: e.date_text }), el('span', { class: 'story-age', text: e.age_text })),
          linkify(e.text, 'story-text'),
        ),
      );
    }
    box.append(list);
    if (d.life_events_omitted > 0) box.append(el('div', { class: 'hint', text: `${d.life_events_omitted} older events are no longer kept.` }));
  }
}

/** The «Why?» trail: the newest runs first, each in one line of English. */
export function renderTrail(box: HTMLElement, t: Decisions): void {
  clear(box);
  const runs = [...t.runs].reverse().slice(0, TRAIL_SHOWN);
  if (runs.length === 0) {
    box.append(el('div', { class: 'muted', text: 'No decisions recorded yet.' }));
    return;
  }
  const list = el('ol', { class: 'recent why-trail' });
  for (const r of runs) {
    const title = r.cause ? `rule: ${r.cause.rule}` : 'no cause recorded';
    list.append(el('li', { title }, el('span', { class: 'ev-time', text: r.time_text }), linkify(r.text, 'ev-text')));
  }
  box.append(list);
  box.append(el('div', { class: 'hint', text: 'Each line is the rule of the agent’s brain that chose the action, as recorded in the world log next to it.' }));
}
