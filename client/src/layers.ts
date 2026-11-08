// Слои «Еда» и «Где ходили»: переключатели, опрос сервера и легенда карты.
// Легенды слоёв показываются прямо на карте под переключателями, а полоса под
// картой (вода, рельеф, агенты) не меняется: иначе включение слоя меняло бы
// высоту карты и она прыгала бы.

import { api, type WorldInfo } from './api';
import { el, clear } from './dom';
import { formatDecimal } from './format';
import type { MapView, OverlayKind } from './map';
import {
  FOOD_LEGEND_CSS,
  TRAIL_LEGEND_CSS,
  colourFood,
  colourTrail,
  landGradientCss,
  waterGradientCss,
  type TerrainColouring,
} from './terrain';

interface LayerState {
  kind: OverlayKind;
  title: string;
  every: number;
  enabled: boolean;
  timer: number | null;
  busy: boolean;
  rgba: Uint8Array | null;
  error: string | null;
}

export class Layers {
  private readonly map: MapView;
  private readonly world: WorldInfo;
  private readonly legendEl: HTMLElement;
  private readonly layerLegendEl: HTMLElement;
  private terrainInfo: TerrainColouring | null = null;
  private readonly state: Record<OverlayKind, LayerState> = {
    food: { kind: 'food', title: 'Еда', every: 2000, enabled: false, timer: null, busy: false, rgba: null, error: null },
    trail: { kind: 'trail', title: 'Где ходили', every: 5000, enabled: false, timer: null, busy: false, rgba: null, error: null },
  };

  constructor(map: MapView, world: WorldInfo, togglesEl: HTMLElement, legendEl: HTMLElement) {
    this.map = map;
    this.world = world;
    this.legendEl = legendEl;
    clear(togglesEl);
    togglesEl.classList.add('layers-box');
    const row = el('div', { class: 'layers-row' }, el('span', { class: 'tools-title', text: 'Слои:' }));
    for (const kind of ['food', 'trail'] as const) {
      const st = this.state[kind];
      const box = el('input', { attrs: { type: 'checkbox' } });
      box.addEventListener('change', () => this.setEnabled(kind, box.checked));
      row.append(el('label', { class: 'check' }, box, st.title));
    }
    this.layerLegendEl = el('div', { class: 'layer-legends', hidden: true });
    togglesEl.append(row, this.layerLegendEl);
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') {
        for (const kind of ['food', 'trail'] as const) if (this.state[kind].enabled) void this.fetchLayer(kind);
      }
    });
    this.renderLegend();
    this.renderLayerLegends();
  }

  setTerrainInfo(info: TerrainColouring | null): void {
    this.terrainInfo = info;
    this.renderLegend();
  }

  private setEnabled(kind: OverlayKind, on: boolean): void {
    const st = this.state[kind];
    st.enabled = on;
    this.map.setOverlayVisible(kind, on);
    if (st.timer !== null) {
      clearInterval(st.timer);
      st.timer = null;
    }
    if (on) {
      void this.fetchLayer(kind);
      st.timer = window.setInterval(() => {
        if (document.visibilityState === 'visible') void this.fetchLayer(kind);
      }, st.every);
    }
    this.renderLayerLegends();
  }

  private async fetchLayer(kind: OverlayKind): Promise<void> {
    const st = this.state[kind];
    if (st.busy) return;
    st.busy = true;
    try {
      const buf = await (kind === 'food' ? api.foodLayer() : api.trailLayer());
      const cells = this.world.width * this.world.height;
      if (buf.byteLength !== cells) {
        throw new Error(`слой пришёл размером ${buf.byteLength} байт, ожидалось ${cells}`);
      }
      const values = new Uint8Array(buf);
      if (!st.rgba || st.rgba.length !== cells * 4) st.rgba = new Uint8Array(cells * 4);
      if (kind === 'food') colourFood(values, this.world.max_food_cap, st.rgba);
      else colourTrail(values, st.rgba);
      if (!st.enabled) return;
      this.map.setOverlay(kind, st.rgba);
      this.map.setOverlayVisible(kind, true);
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
      st.busy = false;
    }
  }

  /** Полоса под картой: вода, рельеф, агенты. От слоёв не зависит. */
  private renderLegend(): void {
    const box = this.legendEl;
    clear(box);
    const t = this.terrainInfo;
    const landLabel = t ? `суша: ${formatDecimal(t.landMin, 0)}–${formatDecimal(t.landMax, 0)} м` : 'суша';
    box.append(
      legendRow('Вода', waterGradientCss(), 'мелко → глубоко'),
      legendRow('Рельеф', landGradientCss(), `низко → высоко (${landLabel})`),
    );
    box.append(agentLegend());
  }

  /** Легенды включённых слоёв — на карте, под переключателями. */
  private renderLayerLegends(): void {
    const box = this.layerLegendEl;
    clear(box);
    if (this.state.food.enabled) {
      box.append(layerLegend('Еда', FOOD_LEGEND_CSS, 'мало', 'полно', `${this.world.max_food_cap} ед. на клетке; ярче — сверх нормы`));
    }
    if (this.state.trail.enabled) {
      box.append(layerLegend('Где ходили', TRAIL_LEGEND_CSS, 'редко', 'часто', 'за последние сутки мира'));
    }
    for (const kind of ['food', 'trail'] as const) {
      const err = this.state[kind].error;
      if (err && this.state[kind].enabled) {
        box.append(el('div', { class: 'legend-error', text: `${this.state[kind].title}: не удалось загрузить (${err})` }));
      }
    }
    box.hidden = box.childElementCount === 0;
  }
}

function layerLegend(name: string, gradient: string, low: string, high: string, note: string): HTMLElement {
  const swatch = el('span', { class: 'legend-bar' });
  swatch.style.background = gradient;
  return el(
    'div',
    { class: 'layer-legend' },
    el('span', { class: 'legend-name', text: name }),
    el('span', { class: 'layer-scale' }, el('span', { text: low }), swatch, el('span', { text: high })),
    el('span', { class: 'legend-hint', text: note }),
  );
}

function legendRow(name: string, gradient: string, hint: string): HTMLElement {
  const swatch = el('span', { class: 'legend-bar' });
  swatch.style.background = gradient;
  return el('div', { class: 'legend-row' }, el('span', { class: 'legend-name', text: name }), swatch, el('span', { class: 'legend-hint', text: hint }));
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
      ring('ring-none', 'всё в норме'),
      ring('ring-danger', 'здоровье < 30 %'),
      ring('ring-asleep', 'спит (z)'),
    ),
  );
}
