// Tab «Species»: the living things of the world for people (/v1/species):
// the plants with what is known about them and where the numbers come from,
// and, on the real lower Omo, the mammals whose ranges cover the region
// (PHYLACINE 1.2.1) with mass, diet and expected density. Agents are told none
// of it (mode C). The mammals are a reference table here: they do not yet live
// in the world as animals.

import { api, type SpeciesInfo, type AnimalSpecies } from '../api';
import { clear, el } from '../dom';
import { formatDecimal, formatInt } from '../format';

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const CUM = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];

function dayText(doy: number): string {
  let m = 11;
  while (m > 0 && (CUM[m] ?? 0) > doy) m--;
  return `${doy - (CUM[m] ?? 0) + 1} ${MONTHS[m] ?? ''}`;
}

function massText(g: number | null): string {
  if (g === null) return '—';
  if (g >= 1000) return `${formatDecimal(g / 1000, g >= 100_000 ? 0 : 1)} kg`;
  return `${formatDecimal(g, 0)} g`;
}

function densityText(d: number | null): string {
  if (d === null) return '—';
  if (d >= 10) return formatInt(Math.round(d));
  if (d >= 0.1) return formatDecimal(d, 2);
  return `${formatDecimal(d * 100, 1)} per 100 km²`;
}

const IUCN: Record<string, string> = {
  LC: 'least concern', NT: 'near threatened', VU: 'vulnerable', EN: 'endangered', CR: 'critically endangered', DD: 'data deficient',
};

let cached: SpeciesInfo | null = null;

/** Mammal species whose range covers a point, for the cell line under the mouse. */
export function animalsAt(lat: number, lon: number): AnimalSpecies[] | null {
  const a = cached?.animals;
  if (!a) return null;
  const cell = a.cells.findIndex((c) => lat >= c.south && lat < c.north && lon >= c.west && lon < c.east);
  if (cell < 0) return [];
  return a.species.filter((s) => s.cells_present_natural.includes(cell));
}

export class SpeciesPanel {
  private readonly body: HTMLElement;
  private readonly filter: HTMLInputElement;
  private loaded = false;

  constructor(root: HTMLElement) {
    this.filter = el('input', { class: 'species-filter', attrs: { type: 'search', placeholder: 'Filter by name, family, diet…' } });
    this.body = el('div', { class: 'species' });
    this.filter.addEventListener('input', () => this.render());
    root.append(
      el('p', { class: 'lead', text: 'The living things of this world and where their numbers come from. For people only: agents are told nothing of what is edible, ripe or dangerous.' }),
      this.filter,
      this.body,
    );
    void this.load();
  }

  private async load(): Promise<void> {
    try {
      cached = await api.species();
      this.loaded = true;
      this.render();
    } catch (e) {
      clear(this.body);
      this.body.append(el('div', { class: 'error-box', text: `Could not load the species: ${String(e)}` }));
    }
  }

  private render(): void {
    if (!this.loaded || !cached) return;
    const q = this.filter.value.trim().toLowerCase();
    const hit = (...parts: (string | null | undefined)[]): boolean => !q || parts.some((p) => p?.toLowerCase().includes(q));
    clear(this.body);
    const info = cached;
    // Plants.
    const plants = info.plants.filter((p) => hit(p.name, p.id, p.kind, p.note));
    const pt = el('table', { class: 'species-table' });
    pt.append(el('tr', null, el('th', { text: 'Plant' }), el('th', { text: 'Food' }), el('th', { text: 'Gathering' })));
    for (const p of plants) {
      const food =
        p.kind === 'none'
          ? 'no food'
          : p.kind === 'fruiting'
            ? `fruit; full stand ${p.cap} units${p.ripe_days ? `; ripe ${dayText(p.ripe_days[0])} – ${dayText(p.ripe_days[1])}` : ''}`
            : `leaves, roots or seeds; stock ${p.cap} units`;
      const gather = p.kind === 'none' ? '—' : `≈ ${formatInt(Math.round((p.gather_permille * 165 * 60) / 1000))} kcal/h`;
      const row = el('tr', null, el('td', null, el('b', { text: p.name })), el('td', { text: food }), el('td', { text: gather }));
      pt.append(row);
      if (p.note) pt.append(el('tr', { class: 'species-note' }, el('td', { text: p.note, attrs: { colspan: '3' } })));
    }
    this.body.append(el('h3', { text: `Plants (${plants.length} of ${info.plants.length})` }), pt);
    // Animals.
    const a = info.animals;
    if (!a) {
      this.body.append(el('h3', { text: 'Animals' }), el('p', { class: 'muted', text: 'This world is not on the real Earth: it has no animal table.' }));
      return;
    }
    const list = a.species.filter((s) => hit(s.name, s.binomial, s.order, s.family, s.diet));
    const at = el('table', { class: 'species-table' });
    at.append(
      el(
        'tr',
        null,
        el('th', { text: 'Mammal' }),
        el('th', { text: 'Mass' }),
        el('th', { text: 'Diet' }),
        el('th', { text: 'Per km²', title: 'Expected individuals per km² where the range covers the place' }),
        el('th', { text: 'Status' }),
      ),
    );
    for (const s of list) {
      const name = el('td', null);
      if (s.name) name.append(el('b', { text: s.name }), ' ');
      name.append(el('i', { text: s.binomial }), el('span', { class: 'muted', text: ` · ${s.family}` }));
      const flags = [s.aerial ? 'flies' : '', s.freshwater ? 'water' : ''].filter(Boolean).join(', ');
      at.append(
        el(
          'tr',
          { title: s.density_rule },
          name,
          el('td', { text: massText(s.mass_g) }),
          el('td', { text: flags ? `${s.diet} (${flags})` : s.diet }),
          el('td', { text: densityText(s.density_km2) }),
          el('td', { text: IUCN[s.iucn] ?? s.iucn, title: s.cells_current.length < s.cells_present_natural.length ? 'Today its range here is smaller than without people' : '' }),
        ),
      );
    }
    this.body.append(
      el('h3', { text: `Mammals of the region (${list.length} of ${a.species.length})` }),
      el('p', { class: 'muted', text: `${a.source}. ${a.density_note} Not yet living animals in the world: this is the table they will be made from.` }),
      at,
    );
  }
}
