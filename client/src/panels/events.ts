// «Why?» box: the chain of causes of an event and the facts the world
// recorded about it (used by the chronicle).

import { api, ApiError } from '../api';
import { button, clear, el } from '../dom';

/** The chain of causes of an event and the facts from the world records. */
export class WhyBox {
  readonly root = el('div', { class: 'why', hidden: true });
  private whyFor: number | null = null;

  async open(eventId: number): Promise<void> {
    this.whyFor = eventId;
    const box = this.root;
    clear(box);
    box.hidden = false;
    box.append(this.header(), el('div', { class: 'muted', text: 'Loading…' }));
    box.scrollIntoView({ block: 'nearest' });
    try {
      const why = await api.why(eventId);
      if (this.whyFor !== eventId) return;
      clear(box);
      box.append(
        this.header(),
        el('div', { class: 'why-event' }, el('span', { class: 'ev-time', text: why.event.time_text }), el('span', { class: 'ev-text', text: why.event.text })),
      );
      box.append(el('h4', { text: 'Causes (nearest first)' }));
      if (why.chain.length === 0) {
        box.append(el('div', { class: 'muted', text: 'The world recorded no earlier cause.' }));
      } else {
        const ol = el('ol', { class: 'why-chain' });
        for (const c of why.chain) {
          ol.append(el('li', null, el('span', { class: 'ev-time', text: c.time_text }), el('span', { class: 'ev-text', text: c.text })));
        }
        box.append(ol);
      }
      if (why.facts.length > 0) {
        box.append(el('h4', { text: 'Recorded facts' }));
        const ul = el('ul', { class: 'why-facts' });
        for (const f of why.facts) ul.append(el('li', { text: f }));
        box.append(ul);
      }
    } catch (err) {
      if (this.whyFor !== eventId) return;
      clear(box);
      const text = err instanceof ApiError ? err.message : 'Could not load the causes.';
      box.append(this.header(), el('div', { class: 'error-box', text }));
    }
  }

  close(): void {
    this.whyFor = null;
    this.root.hidden = true;
    clear(this.root);
  }

  private header(): HTMLElement {
    return el('div', { class: 'why-head' }, el('h3', { text: 'Why?' }), button('Close', () => this.close(), 'btn btn-small'));
  }
}
