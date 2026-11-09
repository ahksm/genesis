// Слои поверх карты («Еда», «Растения», «Температура», «Где ходили»):
// переключатели, раскраска и легенды. Легенды слоёв показываются прямо на карте
// под переключателями (своей панелью: она занимает всю ширину карты и
// прокручивается, если не помещается), а полоса под картой (вода, земля,
// агенты) от слоёв не зависит: иначе включение слоя меняло бы высоту карты.

import { api, type Frame, type WorldInfo } from './api';
import { clear, el } from './dom';
import { formatInt, formatTemp } from './format';
import { LEGEND_COLOURS, seasonSwatch, WATER_DEEP, WATER_SHALLOW } from './ground';
import type { MapView, OverlayKind } from './map';
import { foodSpecies, hexToRgb, OPERATOR_FOOD_HEX, rgbCss, speciesHex, type RGB } from './palette';
import { colourFood, colourPlants, colourTemp, colourTrail, TEMP_LEGEND_CSS, TRAIL_LEGEND_CSS, type TempRules } from './terrain';
import type { WorldData } from './worlddata';

interface LayerState {
  kind: OverlayKind;
  title: string;
  enabled: boolean;
  rgba: Uint8Array | null;
  error: string | null;
}

const TITLES: Record<OverlayKind, string> = {
  food: 'Еда',
  plants: 'Растения',
  temp: 'Температура',
  trail: 'Где ходили',
};
const ORDER: OverlayKind[] = ['food', 'plants', 'temp', 'trail'];
/** Выбор «только еда оператора» в легенде «Еды». */
const OPERATOR_PICK = 255;
type PickLayer = 'food' | 'plants';
const TRAIL_EVERY_MS = 5000;
const TEMP_MIN_GAP_MS = 400;

export class Layers {
  private readonly map: MapView;
  private readonly world: WorldInfo;
  private readonly data: WorldData;
  private readonly legendEl: HTMLElement;
  private readonly layerLegendEl: HTMLElement;
  private readonly state: Record<OverlayKind, LayerState>;
  private readonly colours: Array<RGB | null> = [];
  private readonly operator = hexToRgb(OPERATOR_FOOD_HEX);
  private readonly shadeOf = new Int16Array(256);
  private trailTimer: number | null = null;
  private trailBusy = false;
  private frame: Frame | null = null;
  private tempKey = '';
  private tempAt = 0;
  private tempTimer: number | null = null;
  private legendKey = '';
  private plantsPainted = false;
  /**
   * Вид, который показан один (нажатием в легенде слоя). Семь цветов видов на
   * карте рядом не различить наверняка, особенно при дальтонизме: так любой
   * вид можно посмотреть отдельно.
   */
  private readonly pick: Record<PickLayer, number | null> = { food: null, plants: null };

  constructor(map: MapView, world: WorldInfo, data: WorldData, togglesEl: HTMLElement, layerLegendEl: HTMLElement, legendEl: HTMLElement) {
    this.map = map;
    this.world = world;
    this.data = data;
    this.legendEl = legendEl;
    this.state = {
      food: this.blank('food'),
      plants: this.blank('plants'),
      temp: this.blank('temp'),
      trail: this.blank('trail'),
    };
    for (const p of world.plants ?? []) {
      if (p.index >= 0 && p.index < 255) {
        this.colours[p.index] = hexToRgb(speciesHex(p.id));
        this.shadeOf[p.index] = p.shade;
      }
    }
    clear(togglesEl);
    const row = el('div', { class: 'layers-row' }, el('span', { class: 'tools-title', text: 'Слои:' }));
    for (const kind of ORDER) {
      const box = el('input', { attrs: { type: 'checkbox' } });
      box.addEventListener('change', () => this.setEnabled(kind, box.checked));
      row.append(el('label', { class: 'check' }, box, TITLES[kind]));
    }
    togglesEl.append(row);
    this.layerLegendEl = layerLegendEl;
    clear(layerLegendEl);
    layerLegendEl.hidden = true;
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible' && this.state.trail.enabled) void this.fetchTrail();
    });
    data.on('food', () => this.paintFood());
    data.on('plants', () => {
      this.paintPlants();
      this.paintFood();
      this.paintTemp(true);
    });
    data.on('water', () => this.paintTemp(true));
    data.on('terrain', () => this.paintTemp(true));
    this.renderLegend();
    this.renderLayerLegends();
  }

  private blank(kind: OverlayKind): LayerState {
    return { kind, title: TITLES[kind], enabled: false, rgba: null, error: null };
  }

  onFrame(f: Frame): void {
    this.frame = f;
    if (this.state.temp.enabled) this.paintTemp(false);
    const doy = f.date?.day_of_year ?? 1;
    const key = `${Math.floor((doy - 1) / 7)}|${f.water?.snow_cover ? 1 : 0}|${f.date?.season ?? ''}`;
    if (key !== this.legendKey) {
      this.legendKey = key;
      this.renderLegend();
    }
  }

  private setEnabled(kind: OverlayKind, on: boolean): void {
    const st = this.state[kind];
    st.enabled = on;
    st.error = null;
    this.map.setOverlayVisible(kind, on);
    if (kind === 'food') {
      this.data.needFood('layer', on);
      if (on) this.paintFood();
    } else if (kind === 'plants') {
      if (on) this.paintPlants();
    } else if (kind === 'temp') {
      if (on) this.paintTemp(true);
    } else {
      if (this.trailTimer !== null) clearInterval(this.trailTimer);
      this.trailTimer = null;
      if (on) {
        void this.fetchTrail();
        this.trailTimer = window.setInterval(() => {
          if (document.visibilityState === 'visible') void this.fetchTrail();
        }, TRAIL_EVERY_MS);
      }
    }
    this.renderLayerLegends();
  }

  private buffer(st: LayerState): Uint8Array {
    const n = this.world.width * this.world.height * 4;
    if (!st.rgba || st.rgba.length !== n) st.rgba = new Uint8Array(n);
    return st.rgba;
  }

  private show(st: LayerState): void {
    if (!st.enabled || !st.rgba) return;
    this.map.setOverlay(st.kind, st.rgba);
    this.map.setOverlayVisible(st.kind, true);
  }

  private paintFood(): void {
    const st = this.state.food;
    const food = this.data.food;
    const plants = this.data.plants;
    if (!st.enabled || !food || !plants) return;
    const only = this.pick.food;
    const colours = only === null ? this.colours : this.colours.map((c, i) => (i === only ? c : null));
    const operator = only === null || only === OPERATOR_PICK ? this.operator : null;
    colourFood(food, plants.species, colours, operator, this.world.max_food_cap, this.buffer(st));
    this.show(st);
  }

  private paintPlants(): void {
    const st = this.state.plants;
    const plants = this.data.plants;
    if (!st.enabled || !plants) return;
    // Растения за жизнь мира не меняются: раскрашиваем один раз.
    if (!this.plantsPainted) {
      const only = this.pick.plants;
      const colours = only === null ? this.colours : this.colours.map((c, i) => (i === only ? c : null));
      colourPlants(plants.species, plants.richness, colours, this.buffer(st));
      this.plantsPainted = true;
    }
    this.show(st);
  }

  private setPick(layer: PickLayer, index: number | null): void {
    this.pick[layer] = index;
    if (layer === 'plants') {
      this.plantsPainted = false;
      this.paintPlants();
    } else {
      this.paintFood();
    }
    this.renderLayerLegends();
  }

  /** Пункт легенды, который по нажатию оставляет на слое только этот вид (повторное — все). */
  private pickItem(layer: PickLayer, index: number, colour: RGB, name: string): HTMLElement {
    const on = this.pick[layer] === index;
    const dim = this.pick[layer] !== null && !on;
    const s = el('span', { class: 'legend-swatch' });
    s.style.background = rgbCss(colour);
    const b = el(
      'button',
      {
        class: `legend-item legend-pick${dim ? ' dim' : ''}`,
        title: on ? 'Показать все' : `Показать только: ${name}`,
        attrs: { type: 'button', 'aria-pressed': String(on) },
      },
      s,
      name,
    );
    b.addEventListener('click', () => this.setPick(layer, on ? null : index));
    return b;
  }

  /** Температура зависит от воздуха и света кадра: пересчёт, когда они поменялись. */
  private paintTemp(force: boolean): void {
    const st = this.state.temp;
    const f = this.frame;
    const t = this.data.terrain;
    if (!st.enabled || !f || !t) return;
    const r = this.tempRules(f);
    const key = `${r.air}|${r.light >= r.shadeLight ? 1 : 0}`;
    if (!force && key === this.tempKey) return;
    const wait = this.tempAt + TEMP_MIN_GAP_MS - performance.now();
    if (!force && wait > 0) {
      if (this.tempTimer === null) {
        this.tempTimer = window.setTimeout(() => {
          this.tempTimer = null;
          this.paintTemp(false);
        }, wait);
      }
      return;
    }
    this.tempKey = key;
    this.tempAt = performance.now();
    colourTemp(t, this.data.water?.depth ?? null, this.data.plants?.species ?? null, this.shadeOf, r, this.buffer(st));
    this.show(st);
    this.renderLayerLegends();
  }

  private tempRules(f: Frame): TempRules {
    const tr = this.world.temperature;
    return {
      air: f.weather?.air ?? 0,
      light: f.weather?.light ?? 0,
      lapsePerKm: tr?.lapse_per_km ?? 65,
      comfortLow: tr?.comfort_low ?? 150,
      comfortHigh: tr?.comfort_high ?? 280,
      shadeLight: tr?.shade_light ?? 600,
      shadeAir: tr?.shade_air ?? 200,
    };
  }

  private async fetchTrail(): Promise<void> {
    const st = this.state.trail;
    if (this.trailBusy) return;
    this.trailBusy = true;
    try {
      const buf = await api.trailLayer();
      const cells = this.world.width * this.world.height;
      if (buf.byteLength !== cells) throw new Error(`слой пришёл размером ${buf.byteLength} байт, ожидалось ${cells}`);
      colourTrail(new Uint8Array(buf), this.buffer(st));
      this.show(st);
      if (st.error) {
        st.error = null;
        this.renderLayerLegends();
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      if (st.error !== msg) {
        st.error = msg;
        this.renderLayerLegends();
      }
    } finally {
      this.trailBusy = false;
    }
  }

  /** Полоса под картой: вода, земля в это время года, агенты. От слоёв не зависит. */
  private renderLegend(): void {
    const box = this.legendEl;
    clear(box);
    const f = this.frame;
    const dpy = this.world.calendar?.days_per_year ?? 365;
    const doy = (f?.date?.day_of_year ?? 1) - 1;
    const season = f?.date?.season_text ?? '';
    const water = el(
      'div',
      { class: 'legend-row' },
      el('span', { class: 'legend-name', text: 'Вода' }),
      gradient(`linear-gradient(90deg, ${rgbCss(WATER_SHALLOW)}, ${rgbCss(WATER_DEEP)})`),
      el('span', { class: 'legend-hint', text: 'мелко → глубоко' }),
      swatch(LEGEND_COLOURS.dry, 'пересохло'),
    );
    if (this.world.climate?.freezes) water.append(swatch(LEGEND_COLOURS.ice, 'лёд'));
    const land = el(
      'div',
      { class: 'legend-row' },
      el('span', { class: 'legend-name', text: season ? `Земля, ${season}` : 'Земля' }),
      swatch(seasonSwatch('meadow', doy, dpy), 'луг'),
      swatch(seasonSwatch('forest', doy, dpy), 'лес'),
    );
    if (this.world.climate?.freezes || f?.water?.snow_cover) land.append(swatch(LEGEND_COLOURS.snow, 'снег'));
    box.append(water, land, agentLegend());
  }

  /** Легенды включённых слоёв — на карте, под переключателями. */
  private renderLayerLegends(): void {
    const box = this.layerLegendEl;
    clear(box);
    if (this.state.food.enabled) {
      const items = foodSpecies(this.world.plants ?? [])
        .reverse()
        .map((p) => this.pickItem('food', p.index, hexToRgb(speciesHex(p.id)), p.name));
      items.unshift(this.pickItem('food', OPERATOR_PICK, this.operator, 'еда оператора'));
      const note = `единиц на клетке: бледнее — меньше, ярче — ${formatInt(this.world.max_food_cap)} и больше. ${PICK_HINT}`;
      box.append(layerLegend('Еда', note, items));
    }
    if (this.state.plants.enabled) {
      const items = [...(this.world.plants ?? [])]
        .sort((a, b) => a.index - b.index)
        .map((p) => this.pickItem('plants', p.index, hexToRgb(speciesHex(p.id)), p.name));
      box.append(layerLegend('Растения', `чем ярче, тем богаче клетка. ${PICK_HINT}`, items));
    }
    if (this.state.temp.enabled) {
      const tr = this.world.temperature;
      const low = formatTemp(tr?.comfort_low ?? 150);
      const high = formatTemp(tr?.comfort_high ?? 280);
      const f = this.frame;
      const now = f ? `Сейчас ${formatTemp(f.weather.air)} у воды. ` : '';
      const scale = el('span', { class: 'layer-scale' }, el('span', { text: 'холодно' }), gradient(TEMP_LEGEND_CSS), el('span', { text: 'жарко' }));
      box.append(
        layerLegend('Температура', `${now}Середина шкалы — удобно, от ${low} до ${high}. Выше по склону и в тени деревьев на солнце прохладнее.`, [scale]),
      );
    }
    if (this.state.trail.enabled) {
      const scale = el('span', { class: 'layer-scale' }, el('span', { text: 'редко' }), gradient(TRAIL_LEGEND_CSS), el('span', { text: 'часто' }));
      box.append(layerLegend('Где ходили', 'за последние сутки мира', [scale]));
    }
    for (const kind of ORDER) {
      const st = this.state[kind];
      if (st.error && st.enabled) {
        box.append(el('div', { class: 'legend-error', text: `${st.title}: не удалось загрузить (${st.error})` }));
      }
    }
    box.hidden = box.childElementCount === 0;
  }
}

function gradient(css: string): HTMLElement {
  const bar = el('span', { class: 'legend-bar' });
  bar.style.background = css;
  return bar;
}

function swatch(c: RGB, label: string): HTMLElement {
  const s = el('span', { class: 'legend-swatch' });
  s.style.background = rgbCss(c);
  return el('span', { class: 'legend-item' }, s, label);
}

const PICK_HINT = 'Нажмите на вид, чтобы оставить на карте только его.';

/** Легенда слоя: название слева, справа значки и пояснение под ними. */
function layerLegend(name: string, note: string, items: HTMLElement[]): HTMLElement {
  return el(
    'div',
    { class: 'layer-legend' },
    el('span', { class: 'legend-name', text: name }),
    el('div', { class: 'legend-body' }, el('span', { class: 'layer-items' }, ...items), el('span', { class: 'legend-hint', text: note })),
  );
}

function ring(cls: string, label: string): HTMLElement {
  return el('span', { class: 'legend-item' }, el('span', { class: `legend-ring ${cls}` }), label);
}

function agentLegend(): HTMLElement {
  return el(
    'div',
    { class: 'legend-row legend-agents' },
    el('span', { class: 'legend-name', text: 'Агенты' }),
    el(
      'span',
      { class: 'legend-items' },
      ring('ring-thirst', 'жажда'),
      ring('ring-hunger', 'голод'),
      ring('ring-energy', 'усталость'),
      ring('ring-cold', 'холод'),
      ring('ring-heat', 'жара'),
      ring('ring-none', 'в норме'),
      ring('ring-danger', 'здоровье < 30 %'),
      ring('ring-asleep', 'спит (z)'),
    ),
  );
}
