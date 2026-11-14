// Слои поверх карты («Еда», «Растения», «Температура», «Где ходили», «Болезни»,
// «Семьи»):
// переключатели, раскраска и легенды. Легенды слоёв показываются прямо на карте
// под переключателями (своей панелью: она занимает всю ширину карты и
// прокручивается, если не помещается), а полоса под картой (вода, земля,
// агенты) от слоёв не зависит: иначе включение слоя меняло бы высоту карты.

import { api, MARK_INCUBATING, MARK_INFECTIOUS, MARK_SICK, type DiseaseLayer, type Frame, type Plant, type WorldInfo } from './api';
import { button, clear, el } from './dom';
import { count, formatInt, formatTemp, plural } from './format';
import { isFigureFrame, lookOf, type LookSource } from './scene/character'; // [персонажи]
import { agentColour, hairColour } from './scene/look';
import { figureCanvas, heldCanvas } from './scene/portrait'; // [персонажи]
import type { DiseaseDraw, OverlayKind, SceneView } from './scene/view';
import { diseaseHex, foodSpecies, hexToRgb, OPERATOR_FOOD_HEX, OTHER_HEX, rgbCss, speciesHex, type RGB } from './palette';
import { store } from './state';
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
/** Пункт «другие»: все виды без своего цвета (серые) разом. */
const OTHER_PICK = 254;
type PickLayer = 'food' | 'plants';
const TRAIL_EVERY_MS = 5000;
const TEMP_MIN_GAP_MS = 400;
/** Слой «Болезни»: как часто спрашивать, кто кого заразил, и за сколько дней. */
const DISEASE_EVERY_MS = 2000;
const DISEASE_DAYS: ReadonlyArray<{ days: number; label: string }> = [
  { days: 1, label: 'сутки' },
  { days: 7, label: '7 дней' },
  { days: 30, label: '30 дней' },
];

export class Layers {
  private readonly map: SceneView;
  private readonly world: WorldInfo;
  private readonly data: WorldData;
  private readonly legendEl: HTMLElement;
  private readonly legendBody: HTMLElement;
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
  private diseaseOn = false;
  private diseaseDays = 7;
  private diseaseTimer: number | null = null;
  private diseaseBusy = false;
  private diseaseData: DiseaseLayer | null = null;
  private diseaseError: string | null = null;
  private diseaseKey = '';
  private familiesOn = false;
  private familyKey = '';
  /**
   * Вид, который показан один (нажатием в легенде слоя). Семь цветов видов на
   * карте рядом не различить наверняка, особенно при дальтонизме: так любой
   * вид можно посмотреть отдельно.
   */
  private readonly pick: Record<PickLayer, number | null> = { food: null, plants: null };
  private readonly greyIndex = new Set<number>();

  constructor(map: SceneView, world: WorldInfo, data: WorldData, togglesEl: HTMLElement, layerLegendEl: HTMLElement, legendEl: HTMLElement) {
    this.map = map;
    this.world = world;
    this.data = data;
    this.legendEl = legendEl;
    this.legendBody = this.buildLegendShell();
    // Краски времени года сменились — рисунки и цвета в легенде уже другие.
    map.onSkinChange(() => this.renderLegend());
    this.state = {
      food: this.blank('food'),
      plants: this.blank('plants'),
      temp: this.blank('temp'),
      trail: this.blank('trail'),
    };
    for (const p of world.plants ?? []) {
      if (p.index >= 0 && p.index < OTHER_PICK) {
        this.colours[p.index] = hexToRgb(speciesHex(p.id));
        this.shadeOf[p.index] = p.shade;
        if (isGrey(p)) this.greyIndex.add(p.index);
      }
    }
    clear(togglesEl);
    const row = el('div', { class: 'layers-row' }, el('span', { class: 'tools-title', text: 'Слои:' }));
    for (const kind of ORDER) {
      const box = el('input', { attrs: { type: 'checkbox' } });
      box.addEventListener('change', () => this.setEnabled(kind, box.checked));
      row.append(el('label', { class: 'check' }, box, TITLES[kind]));
    }
    const sick = el('input', { attrs: { type: 'checkbox' } });
    sick.addEventListener('change', () => this.setDisease(sick.checked));
    row.append(el('label', { class: 'check' }, sick, 'Болезни'));
    const families = el('input', { attrs: { type: 'checkbox' } });
    families.addEventListener('change', () => {
      this.familiesOn = families.checked;
      this.map.setFamilies(families.checked);
      this.renderLayerLegends();
    });
    row.append(el('label', { class: 'check' }, families, 'Семьи'));
    togglesEl.append(row);
    this.layerLegendEl = layerLegendEl;
    clear(layerLegendEl);
    layerLegendEl.hidden = true;
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState !== 'visible') return;
      if (this.state.trail.enabled) void this.fetchTrail();
      if (this.diseaseOn) void this.fetchDisease();
    });
    // В повторе агенты стоят в прошлом, а слой болезней — про сейчас: прячем,
    // и легенда говорит об этом (перерисовываем её, только когда повтор начался или кончился).
    let wasReplay = store.replay.active;
    store.on('replay', () => {
      this.applyDisease();
      if (store.replay.active === wasReplay) return;
      wasReplay = store.replay.active;
      this.renderLayerLegends();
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
    if (this.diseaseOn) this.applyDisease();
    if (this.familiesOn) {
      const ids = new Set(f.agents.map((a) => a.id));
      let kids = 0;
      let withMother = 0;
      for (const a of f.agents) {
        if (a.mother === null || a.mother === undefined) continue;
        kids++;
        if (ids.has(a.mother)) withMother++;
      }
      const key = `${kids}|${withMother}`;
      if (key !== this.familyKey) {
        this.familyKey = key;
        this.renderLayerLegends();
      }
    }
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

  // ---- «Болезни» ----

  private setDisease(on: boolean): void {
    this.diseaseOn = on;
    this.diseaseError = null;
    if (this.diseaseTimer !== null) clearInterval(this.diseaseTimer);
    this.diseaseTimer = null;
    if (on) {
      void this.fetchDisease();
      this.diseaseTimer = window.setInterval(() => {
        if (document.visibilityState === 'visible') void this.fetchDisease();
      }, DISEASE_EVERY_MS);
    } else {
      this.diseaseData = null;
    }
    this.applyDisease();
    this.renderLayerLegends();
  }

  private setDiseaseDays(days: number): void {
    if (days === this.diseaseDays) return;
    this.diseaseDays = days;
    this.diseaseData = null;
    this.applyDisease();
    this.renderLayerLegends();
    void this.fetchDisease();
  }

  private async fetchDisease(): Promise<void> {
    if (this.diseaseBusy || !this.diseaseOn) return;
    this.diseaseBusy = true;
    const days = this.diseaseDays;
    try {
      const d = await api.diseaseLayer(days);
      if (!this.diseaseOn || days !== this.diseaseDays) return;
      this.diseaseData = d;
      this.diseaseError = null;
      this.applyDisease();
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      if (this.diseaseError !== msg) {
        this.diseaseError = msg;
        this.renderLayerLegends();
      }
    } finally {
      this.diseaseBusy = false;
    }
  }

  /** Кто заразен сейчас — по кадру (он свежее), кто кого заразил — по слою. */
  private applyDisease(): void {
    if (!this.diseaseOn || store.replay.active) {
      this.map.setDisease(null);
      return;
    }
    const f = this.frame;
    const infectious = new Set<number>();
    const incubating = new Set<number>();
    for (const a of f?.agents ?? []) {
      const m = a.marks ?? 0;
      if (m & MARK_INFECTIOUS) infectious.add(a.id);
      else if (m & MARK_INCUBATING) incubating.add(a.id);
    }
    const draw: DiseaseDraw = { infectious, incubating, links: [] };
    const d = this.diseaseData;
    if (d) {
      const at = new Map(d.agents.map((a) => [a.id, { x: a.x, y: a.y }]));
      for (const l of d.infections) {
        if (l.from === null || l.from === l.agent) continue;
        const fromAt = at.get(l.from);
        const toAt = at.get(l.agent);
        if (!fromAt || !toAt) continue;
        draw.links.push({ from: l.from, to: l.agent, colour: hexToNum(diseaseHex(this.diseaseId(l.disease))), fromAt, toAt });
      }
    }
    this.map.setDisease(draw);
    const key = this.diseaseNote();
    if (key !== this.diseaseKey) {
      this.diseaseKey = key;
      this.renderLayerLegends();
    }
  }

  private diseaseId(index: number): string {
    return this.world.diseases?.find((x) => x.index === index)?.id ?? '';
  }

  /** Подпись слоя: сколько больных и заразных сейчас, сколько заражений за эти дни. */
  private diseaseNote(): string {
    let sick = 0;
    let infectious = 0;
    let hidden = 0;
    for (const a of this.frame?.agents ?? []) {
      const m = a.marks ?? 0;
      if (m & MARK_SICK) sick++;
      if (m & MARK_INFECTIOUS) infectious++;
      if (m & MARK_INFECTIOUS && !(m & MARK_SICK)) hidden++;
    }
    const quiet = hidden > 0 ? `, из них без признаков болезни ${formatInt(hidden)}` : '';
    const now =
      sick === 0 && infectious === 0
        ? 'Сейчас никто не болен.'
        : `Сейчас ${plural(sick, ['болеет', 'болеют', 'болеют'])} ${formatInt(sick)}, ${plural(infectious, ['заразен', 'заразны', 'заразны'])} ${formatInt(infectious)}${quiet}.`;
    const d = this.diseaseData;
    if (!d) return `${now} Загружаю заражения…`;
    const span = this.diseaseDays === 1 ? 'за сутки' : `за ${count(this.diseaseDays, ['день', 'дня', 'дней'])}`;
    const total = d.infections.length;
    const contact = d.infections.filter((l) => l.from !== null).length;
    const caught = `${capital(span)} — ${count(total, ['заражение', 'заражения', 'заражений'])}`;
    if (total === 0) return `${now} ${capital(span)} заражений не было.`;
    if (contact === 0) return `${now} ${caught}, ни одного от другого агента — линий нет.`;
    if (contact === total) return `${now} ${caught}, все от других агентов (линии).`;
    return `${now} ${caught}, из них от других агентов (линии) — ${formatInt(contact)}.`;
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
    const colours = only === null ? this.colours : this.colours.map((c, i) => (this.picked(only, i) ? c : null));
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
      const colours = only === null ? this.colours : this.colours.map((c, i) => (this.picked(only, i) ? c : null));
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

  private picked(only: number, index: number): boolean {
    return only === OTHER_PICK ? this.greyIndex.has(index) : index === only;
  }

  /** Пункты легенды для видов: свои цвета по одному, серые — одним пунктом «другие». */
  private speciesItems(layer: PickLayer, plants: Plant[]): HTMLElement[] {
    const own = plants.filter((p) => !isGrey(p));
    const grey = plants.filter(isGrey);
    const items = (grey.length > 1 ? own : plants).map((p) => this.pickItem(layer, p.index, hexToRgb(speciesHex(p.id)), p.name));
    if (grey.length > 1) items.push(this.pickItem(layer, OTHER_PICK, hexToRgb(OTHER_HEX), `другие: ${grey.map((p) => p.name).join(', ')}`));
    return items;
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

  /**
   * Полоса под картой: из чего сделана картинка мира — земля этого времени
   * года, вода, обрыв, растения и агенты. От включённых слоёв не зависит.
   * На узкой карте полоса свёрнута в одну строку с кнопкой «Легенда».
   */
  private buildLegendShell(): HTMLElement {
    const box = this.legendEl;
    clear(box);
    const body = el('div', { class: 'legend-rows', attrs: { id: 'map-legend-body' } });
    const toggle = el('button', {
      class: 'btn btn-small legend-toggle',
      text: 'Легенда',
      attrs: { type: 'button', 'aria-expanded': 'false', 'aria-controls': 'map-legend-body' },
    });
    const open = (on: boolean): void => {
      box.classList.toggle('open', on);
      toggle.setAttribute('aria-expanded', String(on));
    };
    toggle.addEventListener('click', () => open(!box.classList.contains('open')));
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && box.classList.contains('open')) open(false);
    });
    document.addEventListener('pointerdown', (e) => {
      if (box.classList.contains('open') && e.target instanceof Node && !box.contains(e.target)) open(false);
    });
    box.append(toggle, el('span', { class: 'legend-brief', text: 'что означают краски земли и воды, рисунки растений и значки над агентами' }), body);
    return body;
  }

  private renderLegend(): void {
    const box = this.legendBody;
    clear(box);
    const f = this.frame;
    const season = f?.date?.season_text ?? '';
    const c = this.map.legendColours();
    const land = el(
      'div',
      { class: 'legend-row' },
      el('span', { class: 'legend-name', text: season ? `Земля, ${season}` : 'Земля' }),
      el(
        'span',
        { class: 'legend-items' },
        swatch(c['meadow'] ?? [0, 0, 0], 'луг'),
        swatch(c['forest'] ?? [0, 0, 0], 'лес'),
        swatch(c['soil'] ?? [0, 0, 0], 'голая земля'),
        swatch(c['sand'] ?? [0, 0, 0], 'песок у воды'),
        swatch(c['rock'] ?? [0, 0, 0], 'камень на высоте и на крутом склоне'),
        ...(this.world.climate?.freezes || f?.water?.snow_cover ? [swatch(c['snow'] ?? [0, 0, 0], 'снег')] : []),
        this.icon(this.map.reliefIcon(2), 'обрыв: с такой высоты падают и разбиваются'),
        this.icon(this.map.reliefIcon(2, true), 'ступень склона'),
      ),
    );
    const water = el(
      'div',
      { class: 'legend-row' },
      el('span', { class: 'legend-name', text: 'Вода' }),
      el(
        'span',
        { class: 'legend-items' },
        el('span', { class: 'legend-item' }, gradient(`linear-gradient(90deg, ${rgbCss(c['shallow'] ?? [0, 0, 0])}, ${rgbCss(c['deep'] ?? [0, 0, 0])})`), 'мелко → глубоко'),
        swatch(c['murk'] ?? [0, 0, 0], 'стоячая: от неё болеют'),
        this.icon(this.map.iconCanvas('p_reed_a', 1), 'камыш у стоячей воды'),
        ...(this.world.climate?.freezes ? [swatch(c['ice'] ?? [0, 0, 0], 'лёд')] : []),
        swatch(c['mud'] ?? [0, 0, 0], 'пересохло'),
      ),
    );
    const small = el('span', { class: 'legend-item' });
    for (const frame of ['p_cereal_b', 'p_roots', 'p_greens']) {
      const canvas = this.map.iconCanvas(frame, 1);
      if (canvas) {
        canvas.className = 'legend-pix';
        small.append(canvas);
      }
    }
    small.append('злаки, корни, зелень');
    const plants = el(
      'div',
      { class: 'legend-row' },
      el('span', { class: 'legend-name', text: 'Растения' }),
      el(
        'span',
        { class: 'legend-items' },
        this.icon(this.map.iconCanvas('p_tree_a', 1), 'деревья'),
        this.icon(this.map.iconCanvas('p_bush_a_crop', 2), 'куст с ягодами'),
        this.icon(this.map.iconCanvas('p_bush_a_toxic_crop', 2), 'тёмные ягоды — ядовитые'),
        this.icon(this.map.iconCanvas('p_mushroom', 2), 'грибы'),
        this.icon(this.map.iconCanvas('p_toadstool', 2), 'ядовитые грибы'),
        small,
        this.icon(this.map.iconCanvas('p_pile', 2), 'еда оператора'),
      ),
    );
    box.append(land, water, plants, this.agentLegend());
  }

  /** Агент из атласа для легенды: тело, рубаха и волосы своим цветом, по желанию повязка. */
  private agentIcon(frame: string, bandage = false, source: LookSource = { id: 3, sex: 'female' }): HTMLCanvasElement | null {
    // [персонажи] Человечек в легенде — собранная фигурка агента №3, как на карте.
    if (isFigureFrame(frame)) {
      const mood = this.map.agentLook === 'figure_face' ? (bandage ? 'pain' : 'calm') : null;
      return figureCanvas(lookOf(source), frame, 2, { mood, bandage });
    }
    const overs = [
      { frame: `t_${frame}`, tint: agentColour(3) },
      { frame: `h_${frame}`, tint: hairColour(3) },
    ];
    if (this.map.agentLook === 'figure_face') overs.push({ frame: `e_${frame}`, tint: 0xffffff });
    if (bandage) overs.push({ frame: `x_${frame}`, tint: 0xffffff });
    return this.map.iconCanvas(`b_${frame}`, 2, overs);
  }

  /** Полоса «Агенты»: что означают позы, пузырьки, отметки и кольца. */
  private agentLegend(): HTMLElement {
    const token = this.map.agentLook === 'token';
    const look = token ? 'tok_stand' : 'fig_s_stand';
    return el(
      'div',
      { class: 'legend-row legend-agents' },
      el('span', { class: 'legend-name', text: 'Агенты' }),
      el(
        'span',
        { class: 'legend-items' },
        this.agentItem(look, token),
        this.icon(this.agentIcon(token ? 'tok_lie' : 'fig_lie'), 'лежит — спит'),
        token
          ? this.icon(this.map.iconCanvas('m_pip', 2), 'точка сбоку — ест, пьёт или отдыхает')
          : this.icon(this.agentIcon('fig_sit'), 'сидит — отдыхает'),
        this.icon(this.map.iconCanvas('u_thirst', 2), 'хочет пить'),
        this.icon(this.map.iconCanvas('u_hunger', 2), 'голоден'),
        this.icon(this.map.iconCanvas('u_energy', 2), 'устал или спит'),
        this.icon(this.map.iconCanvas('u_cold', 2), 'мёрзнет'),
        this.icon(this.map.iconCanvas('u_heat', 2), 'перегрелся'),
        this.icon(this.map.iconCanvas('m_mark_sick', 2), 'болен'),
        this.icon(this.agentIcon(look, true), 'ранен: с повязкой'),
        ...this.lifeItems(token),
        ring('ring-chosen', 'выбран'),
        ring('ring-danger', 'здоровье < 30 %'),
        ring('ring-ghost', 'за кроной — виден контуром'),
      ),
    );
  }

  /** Первый значок полосы «Агенты»; таблица выражений лица — в подсказке, чтобы полоса не росла. */
  private agentItem(look: string, token: boolean): HTMLElement {
    if (token) return this.icon(this.agentIcon(look), 'агент; у каждого свой цвет');
    if (this.map.agentLook !== 'figure_face') return this.icon(this.agentIcon(look), 'агент: у каждого свой облик');
    const e = this.icon(this.agentIcon(look), 'агент: у каждого свой облик, на лице — его состояние');
    e.title = 'Таблица выражений лица — в карточке агента';
    return e;
  }

  /** Часть 3 в легенде: пол, дети, ребёнок на руках, заметная беременность. Подробности — в подсказках. */
  private lifeItems(token: boolean): HTMLElement[] {
    const item = (canvas: HTMLCanvasElement | null, label: string, title: string): HTMLElement => {
      const e = this.icon(canvas, label);
      e.title = title;
      return e;
    };
    const preg = item(
      this.map.iconCanvas('m_pregnant', 2),
      'беременность заметна',
      'Круг с точкой у пояса: беременность уже заметна (со 120-го дня). Сами агенты замечают её так же.',
    );
    if (token) {
      return [
        item(this.agentIcon('tok_stand'), 'женщина', 'Круглая головка — женщина'),
        item(this.agentIcon('tok_m_stand'), 'мужчина', 'Квадратная головка — мужчина'),
        item(this.agentIcon('tok_c_stand'), 'ребёнок', 'Жетон ребёнка меньше'),
        item(this.agentIcon('tok_b_stand'), 'малыш', 'Самый маленький жетон; ребёнок на руках — у края жетона взрослого'),
        preg,
      ];
    }
    const faces = this.map.agentLook === 'figure_face';
    // Младенец и малыш на руках — одним значком из двух картинок.
    const held = item(
      heldCanvas(lookOf({ id: 3, sex: 'female' }), lookOf({ id: 12, body: 'baby' }), 2, faces),
      'на руках',
      'На руках: младенец лежит поперёк груди, малыш сидит на бедре того, кто его несёт',
    );
    const toddler = heldCanvas(lookOf({ id: 5, sex: 'female' }), lookOf({ id: 14, sex: 'male', body: 'toddler' }), 2, faces);
    toddler.className = 'legend-pix';
    held.insertBefore(toddler, held.lastChild);
    return [
      item(this.agentIcon('fig_s_stand', false, { id: 3, sex: 'female' }), 'женщина', 'Женщина: одежда до колен'),
      item(this.agentIcon('fig_s_stand', false, { id: 4, sex: 'male' }), 'мужчина', 'Мужчина: рубаха выше колен'),
      item(this.agentIcon('fig_s_stand', false, { id: 9, sex: 'female', body: 'child' }), 'ребёнок', 'Дети меньше взрослых и растут с годами'),
      held,
      item(this.agentIcon('fig_lie', false, { id: 12, body: 'baby' }), 'младенец', 'Положенный младенец лежит рядом со взрослым'),
      preg,
    ];
  }

  /** Картинка из сцены в легенде (увеличенные пиксели, без сглаживания). */
  private icon(canvas: HTMLCanvasElement | null, label: string): HTMLElement {
    const item = el('span', { class: 'legend-item' });
    if (canvas) {
      canvas.className = 'legend-pix';
      item.append(canvas);
    }
    item.append(label);
    return item;
  }

  /** Легенды включённых слоёв — на карте, своей панелью под переключателями. */
  private renderLayerLegends(): void {
    const box = this.layerLegendEl;
    const top = box.scrollTop;
    clear(box);
    if (this.state.food.enabled) {
      const items = this.speciesItems('food', foodSpecies(this.world.plants ?? []).reverse());
      items.unshift(this.pickItem('food', OPERATOR_PICK, this.operator, 'еда оператора'));
      const note = `единиц на клетке: бледнее — меньше, ярче — ${formatInt(this.world.max_food_cap)} и больше. ${PICK_HINT}`;
      box.append(layerLegend('Еда', note, items));
    }
    if (this.state.plants.enabled) {
      const items = this.speciesItems('plants', [...(this.world.plants ?? [])].sort((a, b) => a.index - b.index));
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
    if (this.diseaseOn && store.replay.active) {
      box.append(layerLegend('Болезни', 'В повторе слой не показан: он о том, что сейчас.', []));
    } else if (this.diseaseOn) {
      const items: HTMLElement[] = [
        el('span', { class: 'legend-item' }, el('span', { class: 'legend-zone' }), 'заразен: может заразить соседей'),
        el('span', { class: 'legend-item' }, el('span', { class: 'legend-dashed' }), 'заражён, признаков ещё нет'),
      ];
      const shown = new Set(this.diseaseData?.infections.filter((l) => l.from !== null).map((l) => l.disease) ?? []);
      for (const dz of [...(this.world.diseases ?? [])].sort((a, b) => a.index - b.index)) {
        if (!shown.has(dz.index)) continue;
        const line = el('span', { class: 'legend-link' });
        line.style.setProperty('--key', diseaseHex(dz.id));
        items.push(el('span', { class: 'legend-item' }, line, dz.name));
      }
      const days = el('span', { class: 'seg seg-tiny', attrs: { role: 'group', 'aria-label': 'Заражения за' } });
      for (const o of DISEASE_DAYS) {
        const b = button(o.label, () => this.setDiseaseDays(o.days), `seg-btn${o.days === this.diseaseDays ? ' active' : ''}`);
        b.setAttribute('aria-pressed', String(o.days === this.diseaseDays));
        days.append(b);
      }
      items.push(el('span', { class: 'legend-item legend-days' }, 'линии за', days));
      box.append(layerLegend('Болезни', this.diseaseNote(), items));
      if (this.diseaseError) box.append(el('div', { class: 'legend-error', text: `Болезни: не удалось загрузить (${this.diseaseError})` }));
    }
    if (this.familiesOn) {
      const children = (this.frame?.agents ?? []).filter((a) => a.mother !== null && a.mother !== undefined);
      const withMother = children.filter((a) => this.frame?.agents.some((m) => m.id === a.mother)).length;
      const note =
        children.length === 0
          ? 'Детей младше 12 лет сейчас нет.'
          : `${capital(count(children.length, ['ребёнок', 'ребёнка', 'детей']))} младше 12 лет, у ${formatInt(withMother)} мать жива.`;
      box.append(layerLegend('Семьи', note, [el('span', { class: 'legend-item' }, el('span', { class: 'legend-family' }), 'от ребёнка младше 12 лет к матери')]));
    }
    for (const kind of ORDER) {
      const st = this.state[kind];
      if (st.error && st.enabled) {
        box.append(el('div', { class: 'legend-error', text: `${st.title}: не удалось загрузить (${st.error})` }));
      }
    }
    box.hidden = box.childElementCount === 0;
    box.scrollTop = top;
    // Прокрутка могла появиться или пропасть и без смены размера панели.
    this.map.markLegends();
  }
}

/** Вид без своего цвета палитры: на слоях серый. */
function isGrey(p: Plant): boolean {
  return speciesHex(p.id) === OTHER_HEX;
}

function hexToNum(hex: string): number {
  return Number.parseInt(hex.slice(1), 16);
}

function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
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
    el('div', { class: 'legend-body' }, items.length > 0 && el('span', { class: 'layer-items' }, ...items), el('span', { class: 'legend-hint', text: note })),
  );
}

function ring(cls: string, label: string): HTMLElement {
  return el('span', { class: 'legend-item' }, el('span', { class: `legend-ring ${cls}` }), label);
}
