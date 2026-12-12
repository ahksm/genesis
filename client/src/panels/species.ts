// Tab «Species»: the living things of the world for people (/v1/species):
// the plants with what is known about them and where the numbers come from;
// on the real lower Omo, the animals expected on its ground (docs/design/
// animals-v1.md, step 1: per 1.2 km cell from the capacity of the land,
// habitat and the density laws), each with a map of where it lives; and the
// full list of mammals whose ranges cover the region (PHYLACINE 1.2.1).
// Agents are told none of it (mode C). The animals do not yet live in the
// world: these are the numbers their populations will start from.

import { api, type FaunaCell, type FaunaInfo, type FaunaSpecies, type SpeciesInfo } from '../api';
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

/** A density as people read it: «0.13 per km²», «2.3 per 100 km²». */
function perKm2(d: number | null): string {
  if (d === null) return '—';
  const t = densityText(d);
  return d >= 0.1 ? `${t} per km²` : t;
}

const IUCN: Record<string, string> = {
  LC: 'least concern', NT: 'near threatened', VU: 'vulnerable', EN: 'endangered', CR: 'critically endangered', DD: 'data deficient',
};

let cached: SpeciesInfo | null = null;

const GUILD: Record<string, string> = {
  grazer: 'grazes', browser: 'browses', mixed: 'grazes and browses', frugivore: 'fruit',
  omnivore: 'plants and animals', carnivore: 'meat', insectivore: 'insects',
};
const WATER: Record<string, string> = {
  dependent: 'drinks daily', moderate: 'drinks often', independent: 'needs little water', riverine: 'lives by water', aquatic: 'in water',
};
const ACTIVE: Record<string, string> = { day: 'by day', night: 'by night', dusk: 'at dawn and dusk', any: 'day and night' };
const RULE: Record<FaunaSpecies['rule'], string> = {
  large_herbivore: 'Damuth 1981 by body mass, all large plant eaters together held to the capacity of the land (Fritz & Duncan 1994), times how well the cell suits it',
  large_carnivore: '90 kg per 10 000 kg of its prey (Carbone & Gittleman 2002); all large carnivores together held to Hatton et al. 2015',
  water: 'per km² of water (Lake Turkana count, 1968)',
  small_herbivore: 'Damuth 1981 world average for its mass, times how well the cell suits it',
  unknown: 'no density law in our sources: only where it can live',
};

/** Expected animals in a 1.2 km cell, cached by cell, for the line under the mouse. */
const cellCache = new Map<number, FaunaCell | 'loading' | 'none'>();

/**
 * What the cell line under the mouse says about animals at patch (x, y):
 * the most numerous expected kinds, or null while unknown. `redraw` is
 * called when an answer arrives.
 */
export function faunaText(x: number, y: number, redraw: () => void): string | null {
  const f = cached?.fauna;
  if (!f) return null;
  const cx = Math.floor((x - f.first) / f.cell_patches);
  const cy = Math.floor((y - f.first) / f.cell_patches);
  if (cx < 0 || cy < 0 || cx >= f.n || cy >= f.n) return null;
  const key = cy * f.n + cx;
  const got = cellCache.get(key);
  if (got === undefined) {
    cellCache.set(key, 'loading');
    api
      .faunaAt(x, y)
      .then((c) => {
        cellCache.set(key, c);
        redraw();
      })
      .catch(() => cellCache.set(key, 'none'));
    return null;
  }
  if (got === 'loading' || got === 'none') return null;
  const counted = got.species.filter((s) => s.km2 !== null && s.km2 >= 0.01);
  if (got.species.length === 0) return 'no animals expected';
  const top = counted
    .slice(0, 3)
    .map((s) => `${s.name} ${densityText(s.km2)}`)
    .join(', ');
  return `animals expected: ${got.species.length} kinds${top ? `; most per km²: ${top}` : ''}`;
}

/** Colour ramp of the density maps: dark to warm. */
function ramp(t: number): [number, number, number] {
  const stops: Array<[number, number, number]> = [
    [34, 44, 40],
    [60, 96, 70],
    [150, 150, 70],
    [220, 140, 60],
    [250, 225, 160],
  ];
  const v = Math.max(0, Math.min(1, t)) * (stops.length - 1);
  const i = Math.min(stops.length - 2, Math.floor(v));
  const a = stops[i] ?? [0, 0, 0];
  const b = stops[i + 1] ?? a;
  const k = v - i;
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}

export class SpeciesPanel {
  private readonly body: HTMLElement;
  private readonly filter: HTMLInputElement;
  private loaded = false;
  private picked: string | null = null;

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
    if (info.fauna) this.renderFauna(info.fauna, hit);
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
      el('h3', { text: `All mammals whose ranges cover the region (${list.length} of ${a.species.length})` }),
      el('p', { class: 'muted', text: `${a.source}. ${a.density_note} Includes small mammals and bats, which the world does not hold as animals yet.` }),
      at,
    );
  }

  private renderFauna(f: FaunaInfo, hit: (...parts: (string | null | undefined)[]) => boolean): void {
    const list = f.species.filter((s) => hit(s.name, s.binomial, s.family, s.guild, s.id));
    const t = el('table', { class: 'species-table fauna-table' });
    t.append(
      el(
        'tr',
        null,
        el('th', { text: 'Animal' }),
        el('th', { text: 'Mass' }),
        el('th', { text: 'Way of life' }),
        el('th', { text: 'Group' }),
        el('th', { text: 'Near the start', title: `Expected animals in the ${formatInt(Math.round(f.window_km2))} km² around the start, and per km²` }),
        el('th', { text: 'Surveys, per km²', title: 'Counts elsewhere to compare with; not used to set the numbers' }),
        el('th', { text: 'Whole region' }),
      ),
    );
    for (const s of list) {
      const name = el('td', null);
      if (s.name) name.append(el('b', { text: s.name }), ' ');
      name.append(el('i', { text: s.binomial }));
      const life = [GUILD[s.guild] ?? s.guild, WATER[s.water] ?? s.water, ACTIVE[s.activity] ?? s.activity].join(', ');
      const group = s.group[0] === s.group[1] ? (s.group[0] === 1 ? 'alone' : `${s.group[0]}`) : `${s.group[0]}, up to ${s.group[1]}`;
      const near =
        s.window === null
          ? 'where it can live'
          : `${formatInt(Math.round(s.window))} (${perKm2(s.window_km2)})`;
      const surveys = s.surveys.map((v) => `${formatDecimal(v.km2, v.km2 < 1 ? 2 : 1)} ${v.source.includes('Omo') ? 'Omo' : 'Africa'}`).join('; ');
      const row = el(
        'tr',
        { class: s.id === this.picked ? 'fauna-row picked' : 'fauna-row', title: `Number: ${RULE[s.rule]}. Click for its map.` },
        name,
        el('td', { text: massText(s.mass_kg * 1000) }),
        el('td', { text: life }),
        el('td', { text: group }),
        el('td', { text: near }),
        el('td', { text: surveys || '—', title: s.surveys.map((v) => v.source).join('\n') }),
        el('td', { text: s.region === null ? '—' : formatInt(Math.round(s.region)) }),
      );
      row.addEventListener('click', () => {
        this.picked = this.picked === s.id ? null : s.id;
        this.render();
      });
      t.append(row);
      if (s.id === this.picked) t.append(this.detail(s, f));
    }
    this.body.append(
      el('h3', { text: `Animals of the world (${list.length} of ${f.species.length})` }),
      el('p', {
        class: 'muted',
        text:
          `Expected on the ground of each 1.2 km cell: the land carries ${formatInt(Math.round(f.capacity_kg_km2))} kg of large plant eaters per km² ` +
          `(${f.capacity_law}), less where it is bare; each species where its range, habitat, water and height suit it. ` +
          'They do not yet live in the world: these are the numbers their populations will start from. Click a row for its map and sources.',
      }),
      t,
    );
  }

  private detail(s: FaunaSpecies, f: FaunaInfo): HTMLElement {
    const box = el('div', { class: 'fauna-detail' });
    const canvas = el('canvas', { class: 'fauna-map' });
    const side = Math.min(f.n, 256);
    canvas.width = side;
    canvas.height = side;
    const legend = el('div', { class: 'muted', text: 'loading the map…' });
    const facts = el('ul', { class: 'fauna-facts' });
    facts.append(el('li', { text: `Number: ${RULE[s.rule]}.` }));
    if (s.gone_today > 0) facts.append(el('li', { text: `Without people it lives in ${s.gone_today} more of the region's range cells than today: the world holds it as it was before people (present-natural range).` }));
    if (s.repro) {
      const r = s.repro;
      const parts = [
        r['gestation_d'] ? `pregnancy ${formatInt(r['gestation_d'])} days` : '',
        r['young'] ? `${formatDecimal(r['young'], 1)} young` : '',
        r['interbirth_d'] ? `every ${formatInt(r['interbirth_d'])} days` : '',
        r['maturity_d'] ? `adult at ${formatDecimal(r['maturity_d'] / 365, 1)} years` : '',
        r['longevity_y'] ? `lives up to ${formatDecimal(r['longevity_y'], 0)} years` : '',
      ].filter(Boolean);
      facts.append(el('li', { text: `Breeding: ${parts.join(', ')}.` }));
    }
    for (const [what, src] of Object.entries(s.sources)) facts.append(el('li', { class: 'muted', text: `${what}: ${src}` }));
    box.append(el('div', { class: 'fauna-map-box' }, canvas, legend), facts);
    void api
      .faunaMap(s.id)
      .then((m) => {
        const ctx = canvas.getContext('2d');
        if (!ctx) return;
        const img = ctx.createImageData(m.n, m.n);
        canvas.width = m.n;
        canvas.height = m.n;
        let hidden = 0;
        for (let i = 0; i < m.values.length; i++) {
          const v = m.values[i] ?? -1;
          let c: [number, number, number];
          if (v < 0) {
            c = [18, 20, 22];
            hidden++;
          } else if (v === 0) c = [28, 32, 34];
          else c = ramp(m.max > 0 ? Math.sqrt(v / m.max) : 0);
          img.data.set([c[0], c[1], c[2], 255], i * 4);
        }
        ctx.putImageData(img, 0, 0);
        // The start: patch (0, 0) is the Omo I site on Earth packs.
        const sx = Math.floor(-m.first / m.cell_patches);
        ctx.strokeStyle = '#fff';
        ctx.strokeRect(sx - 2.5, sx - 2.5, 5, 5);
        const km = (m.n * m.cell_patches * 75) / 1000;
        const scale = m.kind === 'density' ? `up to ${perKm2(m.max)}` : 'how well each cell suits it (no density law)';
        legend.textContent =
          `${formatInt(Math.round(km))} × ${formatInt(Math.round(km))} km, north up, the square is the start; brighter: ${scale}.` +
          (hidden > 0 ? ' Unexplored ground stays dark.' : '');
      })
      .catch((e: unknown) => {
        legend.textContent = `Could not load the map: ${String(e)}`;
      });
    const row = el('tr', { class: 'fauna-detail-row' }, el('td', { attrs: { colspan: '7' } }, box));
    return row;
  }
}
