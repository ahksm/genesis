// Сцена мира: земля кусками, высокие рисунки и агенты с сортировкой по
// глубине, вода, погода, слои поверх и обзорная картинка издали. Снаружи у
// сцены тот же договор, что был у прежней карты (выбор агента, подсказки,
// выбор клетки для команд, повтор, слои, потеря контекста), плюс камера с
// ступенями приближения — её возьмёт мини-карта.

import type { Plant, WorldInfo } from '../api';
import { BufferImageSource, Container, Graphics, Rectangle, Sprite, Texture, WebGLRenderer } from 'pixi.js';
import type { PlantsMap, WaterDay } from '../worlddata';
import type { Terrain } from '../terrain';
import { buildAtlas, type Atlas } from './atlas';
import { Beings, type MapAgent } from './beings';
import { Camera, DETAIL_STEPS, OVERVIEW_PX, type ViewRect } from './camera';
import { Cells, CELL } from './cells';
import { CHUNK, Chunks } from './chunks';
import { resolveLook } from './look';
import { drynessOf, legendColours, lightTint, skinOf, type RGB, type Skin } from './palette';
import { Overview } from './overview';
import { Sky, type WeatherLook } from './sky';
import { Talls } from './talls';
import { WaterFx } from './water';

export type { MapAgent } from './beings';
export type { WeatherLook } from './sky';
export { SICK_COLOUR } from './palette';
import { SICK_COLOUR } from './palette';

/** Слой «Болезни»: кто заразен, кто в скрытом периоде, кто кого заразил. */
export interface DiseaseDraw {
  infectious: Set<number>;
  incubating: Set<number>;
  /** Линия от from к to; x, y — где агент, если его на карте нет (умер). */
  links: Array<{ from: number; to: number; colour: number; fromAt: { x: number; y: number }; toAt: { x: number; y: number } }>;
}

export type OverlayKind = 'plants' | 'temp' | 'food' | 'trail';
/** Порядок слоёв снизу вверх. */
const OVERLAY_ORDER: OverlayKind[] = ['plants', 'temp', 'food', 'trail'];

export interface MapCallbacks {
  select(id: number): void;
  pick(x: number, y: number): void;
  cancelPick(): void;
  tooltip(id: number): string;
  /** Мышь над клеткой (не над агентом); null — ушла с карты. */
  hoverCell(cell: { x: number; y: number } | null): void;
  contextLost(): void;
  contextRestored(): void;
}

/** Один из способов разложить легенды слоёв: применяет его к странице. */
export type LegendLayout = () => void;

/** Отступ карты от краёв окна «по размеру окна», пикселей. */
const FIT_PAD = 10;
/**
 * Рядом с легендами или под ними карта должна выйти хотя бы такой долей того
 * размера, какой у неё под одной строкой переключателей; иначе легенды лягут
 * поверх карты.
 */
const USABLE_SHARE = 0.4;
/** Не чаще этого пересобирается обзорная картинка, мс. */
const OVERVIEW_GAP_MS = 500;
/** Сколько миллисекунд за кадр отдаём выпечке кусков земли. */
const BAKE_MS = 6;
/** На обзоре земля печётся впрок: не чаще, чем раз в столько миллисекунд. */
const AHEAD_GAP_MS = 250;

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

interface Placement {
  s: number;
  x: number;
  y: number;
}

interface Layer {
  sprite: Sprite;
  source: BufferImageSource;
}

function makeSource(rgba: Uint8Array, width: number, height: number, premultiplied: boolean): BufferImageSource {
  return new BufferImageSource({
    resource: rgba,
    width,
    height,
    format: 'rgba8unorm',
    alphaMode: premultiplied ? 'premultiplied-alpha' : 'no-premultiply-alpha',
    scaleMode: 'nearest',
    autoGenerateMipmaps: false,
    antialias: false,
  });
}

export class SceneView {
  private renderer: WebGLRenderer | null = null;
  private readonly host: HTMLElement;
  private readonly cb: MapCallbacks;
  private readonly tooltipEl: HTMLElement;

  private readonly stage = new Container();
  private readonly world = new Container();
  private readonly overlayRoot = new Container();
  private readonly actors = new Container();
  private readonly ghosts = new Container();
  private readonly labels = new Container();
  private readonly preview = new Graphics();
  private readonly diseaseG = new Graphics();

  readonly camera = new Camera();
  private readonly cells: Cells;
  private readonly chunks: Chunks;
  private readonly talls: Talls;
  private readonly beings: Beings;
  private readonly waterFx: WaterFx;
  private readonly overview: Overview;
  private readonly sky = new Sky();

  private atlas: Atlas | null = null;
  private atlasSource: BufferImageSource | null = null;
  private skin: Skin | null = null;
  private doy = 100;
  private daysPerYear = 365;
  private dryness = 0.6;

  private layers = new Map<OverlayKind, Layer>();
  private disease: DiseaseDraw | null = null;

  private W = 1;
  private H = 1;
  private viewW = 1;
  private viewH = 1;
  private autoFit = true;
  private overlaysEl: HTMLElement[] = [];
  private legendLayouts: LegendLayout[] = [];

  private dirty = true;
  private raf = 0;
  private lost = false;
  private lastLoopAt = 0;
  private overviewAt = 0;
  private bakeAt = 0;
  private overviewDirty = true;
  private focused = false;
  private tint = 0xffffff;
  private agentTint = 0xffffff;
  private look: 'token' | 'figure' = 'figure';

  private drag: { id: number; x: number; y: number; camX: number; camY: number; moved: boolean } | null = null;
  private mouse: { x: number; y: number } | null = null;
  private wheelAcc = 0;
  private pickRadius: number | null = null;
  private pickLandOnly = false;
  private hoveredCell: { x: number; y: number } | null = null;
  private prevWater: { depth: Uint8Array; flags: Uint8Array } | null = null;

  constructor(host: HTMLElement, tooltipEl: HTMLElement, cb: MapCallbacks) {
    this.host = host;
    this.cb = cb;
    this.tooltipEl = tooltipEl;
    this.cells = new Cells(1, 1);
    this.chunks = new Chunks(this.cells);
    this.talls = new Talls(this.cells, this.actors);
    this.beings = new Beings(this.actors, this.ghosts, this.labels);
    this.beings.hidesAt = (x, y) => this.talls.hides(x, y);
    this.waterFx = new WaterFx(this.cells);
    this.overview = new Overview(this.cells);
  }

  async init(): Promise<void> {
    const renderer = new WebGLRenderer();
    const rect = this.host.getBoundingClientRect();
    this.viewW = Math.max(1, Math.floor(rect.width));
    this.viewH = Math.max(1, Math.floor(rect.height));
    await renderer.init({
      width: this.viewW,
      height: this.viewH,
      resolution: window.devicePixelRatio || 1,
      autoDensity: true,
      antialias: false,
      background: 0x0d1114,
      powerPreference: 'high-performance',
      skipExtensionImports: true,
    });
    this.renderer = renderer;
    const canvas = renderer.canvas;
    canvas.classList.add('map-canvas');
    canvas.tabIndex = 0;
    this.host.appendChild(canvas);

    this.actors.sortableChildren = true;
    this.world.addChild(this.chunks.root, this.overview.root, this.waterFx.root, this.actors, this.overlayRoot, this.ghosts, this.labels, this.preview);
    this.stage.addChild(this.world, this.diseaseG, this.sky.root);
    this.preview.visible = false;
    this.camera.setViewport(this.viewW, this.viewH);
    this.camera.onChange(() => this.applyCamera());
    this.buildAtlasTextures();

    canvas.addEventListener('webglcontextlost', () => {
      this.lost = true;
      this.cb.contextLost();
    });
    canvas.addEventListener('webglcontextrestored', () => {
      this.lost = false;
      this.dirty = true;
      this.chunks.markAll();
      this.cb.contextRestored();
    });

    this.bindInput(canvas);
    new ResizeObserver(() => this.resize()).observe(this.host);
    this.watchDpr();
    this.loop();
  }

  // ---- мир ----

  setWorldSize(width: number, height: number): void {
    this.W = Math.max(1, width);
    this.H = Math.max(1, height);
    this.camera.setWorld(this.W, this.H);
    if (this.autoFit) this.fit();
  }

  /** Что за мир: уровень моря, высоты, климат и профиль публикации. */
  setWorld(world: WorldInfo, daysPerYear: number): void {
    this.daysPerYear = daysPerYear;
    this.dryness = drynessOf(world.climate?.monthly_mean);
    this.cells.seaLevel = world.sea_level;
    this.cells.maxElevation = world.max_elevation;
    this.cells.wadeDepth = world.water?.wade_depth ?? 3;
    this.look = resolveLook(world.profile?.class);
    this.beings.setLook(this.look);
    this.setWorldSize(world.width, world.height);
    this.refreshSkin(true);
  }

  setTerrain(t: Terrain): void {
    this.cells.resize(t.width, t.height);
    this.cells.setTerrain(t);
    this.chunks.rebuild();
    this.chunks.markAll();
    this.cells.recomputeTalls();
    this.overviewDirty = true;
    this.dirty = true;
  }

  setPlants(plants: PlantsMap, catalog: Plant[]): void {
    this.cells.setPlants(plants, catalog);
    this.cells.recomputeTalls();
    this.chunks.markAll();
    this.overviewDirty = true;
    this.dirty = true;
  }

  /** Вода этого дня: перепекаются только те куски, где она изменилась. */
  setWaterDay(w: WaterDay): void {
    const prev = this.prevWater;
    this.cells.setWater(w);
    if (!prev || prev.depth.length !== w.depth.length) {
      this.chunks.markAll();
    } else {
      const cols = Math.ceil(this.cells.width / CHUNK);
      const rows = Math.ceil(this.cells.height / CHUNK);
      for (let cy = 0; cy < rows; cy++) {
        for (let cx = 0; cx < cols; cx++) {
          let changed = false;
          for (let y = cy * CHUNK; y < Math.min((cy + 1) * CHUNK, this.cells.height) && !changed; y++) {
            for (let x = cx * CHUNK; x < Math.min((cx + 1) * CHUNK, this.cells.width); x++) {
              const i = y * this.cells.width + x;
              if (prev.depth[i] !== w.depth[i] || prev.flags[i] !== w.flags[i]) {
                changed = true;
                break;
              }
            }
          }
          if (changed) this.chunks.markCell(cy * CHUNK * this.cells.width + cx * CHUNK);
        }
      }
    }
    this.prevWater = { depth: Uint8Array.from(w.depth), flags: Uint8Array.from(w.flags) };
    for (const i of this.cells.recomputeTalls()) this.chunks.markCell(i);
    this.overviewDirty = true;
    this.dirty = true;
  }

  setFood(food: Uint8Array): void {
    this.cells.setFood(food);
    for (const i of this.cells.recomputeTalls()) this.chunks.markCell(i);
    this.dirty = true;
  }

  /** День года: меняет краски времени года (с шагом, а не каждый день). */
  setDay(doy: number): void {
    if (doy === this.doy) return;
    this.doy = doy;
    this.refreshSkin(false);
  }

  private refreshSkin(force: boolean): void {
    const skin = skinOf(this.doy, this.daysPerYear, this.dryness);
    if (!force && this.skin && skin.step === this.skin.step) return;
    this.skin = skin;
    this.cells.setSkin(skin);
    this.buildAtlasTextures();
    this.chunks.markAll();
    this.cells.recomputeTalls();
    this.overviewDirty = true;
    this.dirty = true;
  }

  /** Атлас: при смене сезона меняются только цвета, раскладка та же. */
  private buildAtlasTextures(): void {
    const skin = this.skin ?? skinOf(this.doy, this.daysPerYear, this.dryness);
    this.skin = skin;
    this.cells.setSkin(skin);
    const atlas = buildAtlas(skin);
    if (this.atlasSource && this.atlas && this.atlas.width === atlas.width && this.atlas.height === atlas.height) {
      this.atlas.rgba.set(atlas.rgba);
      this.atlasSource.update();
      return;
    }
    this.atlas = atlas;
    this.atlasSource = makeSource(atlas.rgba, atlas.width, atlas.height, false);
    const source = this.atlasSource;
    const textures: Record<string, Texture> = {};
    for (const [name, f] of Object.entries(atlas.frames)) {
      textures[name] = new Texture({ source, frame: new Rectangle(f.x, f.y, f.w, f.h) });
    }
    this.talls.setTextures(textures);
    this.beings.setTextures(textures);
    this.waterFx.setTextures(textures);
    this.sky.setTextures(textures);
  }

  /** Свет кадра (0..1000) и погода. */
  setSky(light: number, look: WeatherLook): void {
    const tint = lightTint(light, look.kind);
    const agentTint = lightTint(light, look.kind, true);
    if (tint !== this.tint) {
      this.tint = tint;
      this.chunks.root.tint = tint;
      this.waterFx.setTint(tint);
      this.talls.setTint(tint);
      this.overview.setTint(tint);
      this.dirty = true;
    }
    if (agentTint !== this.agentTint) {
      this.agentTint = agentTint;
      this.beings.setTint(agentTint);
      this.dirty = true;
    }
    this.waterFx.setRaining(look.raining || look.storm);
    this.sky.setNight(Math.max(0, Math.min(1, (430 - light) / 430)));
    this.sky.set(look);
  }

  // ---- слои поверх ----

  /** rgba — RGBA с умноженной альфой, по пикселю на клетку. */
  setOverlay(kind: OverlayKind, rgba: Uint8Array): void {
    let layer = this.layers.get(kind);
    if (!layer || layer.source.width !== this.W || layer.source.height !== this.H) {
      if (layer) layer.sprite.destroy({ texture: true, textureSource: true });
      const source = makeSource(rgba, this.W, this.H, true);
      const sprite = new Sprite(new Texture({ source }));
      layer = { sprite, source };
      this.layers.set(kind, layer);
      const rank = OVERLAY_ORDER.indexOf(kind);
      let at = 0;
      for (const k of OVERLAY_ORDER.slice(0, rank)) {
        const l = this.layers.get(k);
        if (l) at = Math.max(at, this.overlayRoot.getChildIndex(l.sprite) + 1);
      }
      this.overlayRoot.addChildAt(sprite, at);
      this.applyOverlayScale();
    } else {
      layer.source.resource = rgba;
      layer.source.update();
    }
    this.dirty = true;
  }

  setOverlayVisible(kind: OverlayKind, visible: boolean): void {
    const layer = this.layers.get(kind);
    if (layer) layer.sprite.visible = visible;
    this.dirty = true;
  }

  private applyOverlayScale(): void {
    const k = this.camera.overview ? OVERVIEW_PX : CELL;
    for (const l of this.layers.values()) l.sprite.scale.set(k);
  }

  setDisease(d: DiseaseDraw | null): void {
    this.disease = d;
    if (!d) this.diseaseG.clear();
    this.dirty = true;
  }

  // ---- агенты ----

  updateAgents(agents: MapAgent[], snap: boolean): void {
    this.beings.update(agents, snap);
    if (!this.focused && agents.length > 0) {
      this.focused = true;
      this.focusAgents(agents);
    }
    this.dirty = true;
  }

  setSelected(id: number | null): void {
    this.beings.setSelected(id);
    this.dirty = true;
  }

  /** Клетка, где агент показан сейчас. */
  agentCell(id: number): { x: number; y: number } | null {
    return this.beings.cellOf(id);
  }

  /** Все агенты на карте: мини-карте и списку это тоже пригодится. */
  eachAgent(fn: (id: number, x: number, y: number, colour: number, hidden: boolean) => void): void {
    this.beings.each(fn);
  }

  /** Страница открывается приближенной к живым агентам, а не ко всему миру. */
  private focusAgents(agents: MapAgent[]): void {
    const live = agents.filter((a) => !a.hidden);
    if (live.length === 0) return;
    let x0 = Infinity;
    let y0 = Infinity;
    let x1 = -Infinity;
    let y1 = -Infinity;
    for (const a of live) {
      x0 = Math.min(x0, a.x);
      y0 = Math.min(y0, a.y);
      x1 = Math.max(x1, a.x);
      y1 = Math.max(y1, a.y);
    }
    const w = x1 - x0 + 3;
    const h = y1 - y0 + 3;
    const want = Math.min(DETAIL_STEPS[2] ?? 48, this.camera.stepFor(w, h, FIT_PAD));
    const s = Math.max(DETAIL_STEPS[0] ?? 16, want);
    this.autoFit = false;
    this.camera.centreOn((x0 + x1) / 2, (y0 + y1) / 2, s);
  }

  // ---- камера ----

  /** Ставит клетку в середину окна (издали заодно приближает). */
  centerOn(x: number, y: number): void {
    this.autoFit = false;
    const s = this.camera.overview ? (DETAIL_STEPS[1] ?? 32) : this.camera.s;
    this.camera.centreOn(x, y, s);
  }

  zoomIn(): void {
    this.autoFit = false;
    this.camera.zoomBy(1);
  }

  zoomOut(): void {
    this.autoFit = false;
    this.camera.zoomBy(-1);
  }

  /** Какой вид агентов показан сейчас: легенде нужен тот же рисунок. */
  get agentLook(): 'token' | 'figure' {
    return this.look;
  }

  /** Видно ли растения вблизи: сцене нужна еда, чтобы рисовать урожай. */
  get showsPlants(): boolean {
    return !this.camera.overview;
  }

  /** Цвета земли и воды этого дня: полоса легенды под картой берёт их отсюда. */
  legendColours(): Record<string, RGB> {
    return legendColours(this.skin ?? skinOf(this.doy, this.daysPerYear, this.dryness));
  }

  /** Что сейчас видно, в клетках (мини-карте — рамка окна). */
  viewCells(): ViewRect {
    return this.camera.rect();
  }

  onCameraChange(fn: () => void): () => void {
    return this.camera.onChange(fn);
  }

  get worldSize(): { width: number; height: number } {
    return { width: this.W, height: this.H };
  }

  /**
   * fit() не прячет карту под тем, что лежит поверх неё сверху: слева
   * переключатели слоёв, справа кнопка, под ними легенды слоёв.
   */
  avoid(row: HTMLElement, button: HTMLElement, legends: HTMLElement, layouts: LegendLayout[] = []): void {
    this.overlaysEl = [row, button, legends];
    this.legendLayouts = layouts;
    const ro = new ResizeObserver(() => {
      if (this.autoFit) this.fit();
      else this.markLegends();
    });
    for (const e of this.overlaysEl) ro.observe(e);
  }

  /** Весь мир на виду и как можно крупнее: это обзорная картинка. */
  fit(): void {
    const legendEl = this.overlaysEl[2];
    const keepTop = legendEl ? legendEl.scrollTop : 0;
    const pad = FIT_PAD;
    const { W, H, viewW, viewH } = this;
    const full = Math.min((viewW - pad * 2) / W, (viewH - pad * 2) / H);
    let p: Placement = { s: full, x: (viewW - W * full) / 2, y: (viewH - H * full) / 2 };
    const [row, button, legends] = this.overlayRects();
    if (row || button) {
      const line = [row, button].filter((r): r is Box => r !== null);
      p = legends ? this.placeBesideLegends(line, legends) : this.placeAround(line);
      if (legends) {
        const under = this.placeAround(line);
        if (p.s < under.s * USABLE_SHARE) {
          this.legendLayouts[0]?.();
          p = under;
        }
      }
    }
    if (legendEl) legendEl.scrollTop = keepTop;
    this.markLegends();
    // Ступень приближения — целая: пиксели не должны «плыть».
    const s = Camera.snap(Math.max(0.5, p.s));
    const x = p.x + (W * p.s - W * s) / 2;
    const y = p.y + (H * p.s - H * s) / 2;
    this.autoFit = true;
    this.camera.place(s, x, y);
  }

  /**
   * Легенды ловят мышь, только когда их нужно прокручивать; иначе мышь
   * достаётся карте.
   */
  markLegends(): void {
    const el = this.overlaysEl[2];
    if (el) el.classList.toggle('scrollable', !el.hidden && el.scrollHeight > el.clientHeight + 1);
  }

  private placeBesideLegends(line: Box[], legends: Box): Placement {
    const el = this.overlaysEl[2];
    if (!el || this.legendLayouts.length < 2) return this.placeAround([...line, legends]);
    let best: { p: Placement; apply: LegendLayout; hidden: number } | null = null;
    for (const apply of this.legendLayouts) {
      apply();
      const box = this.rectOf(el);
      if (!box) continue;
      const p = this.placeAround([...line, box]);
      const hidden = el.scrollHeight - el.clientHeight;
      if (best === null || p.s > best.p.s * 1.005 || (p.s > best.p.s * 0.995 && hidden < best.hidden - 1)) best = { p, apply, hidden };
    }
    if (best === null) return this.placeAround([...line, legends]);
    best.apply();
    return best.p;
  }

  /** Самое крупное место для карты, где её не закрывает ни одна из панелей. */
  private placeAround(boxes: Box[]): Placement {
    const pad = FIT_PAD;
    const gap = 8;
    const { W, H, viewW, viewH } = this;
    const bottom = viewH - pad;
    let best: Placement = { s: 0, x: 0, y: 0 };
    for (const top of [pad, ...boxes.map((b) => b.bottom + gap)]) {
      if (top >= bottom) continue;
      const blocks = boxes
        .filter((b) => b.bottom + gap > top)
        .map((b) => [b.left - gap, b.right + gap] as const)
        .sort((a, b) => a[0] - b[0]);
      let from = pad;
      const spans: Array<[number, number]> = [];
      for (const [l, r] of blocks) {
        if (l > from) spans.push([from, l]);
        from = Math.max(from, r);
      }
      if (viewW - pad > from) spans.push([from, viewW - pad]);
      for (const [l, r] of spans) {
        const s = Math.min((r - l) / W, (bottom - top) / H);
        if (s > best.s + 1e-9) {
          const w = W * s;
          const h = H * s;
          best = {
            s,
            x: Math.min(Math.max((viewW - w) / 2, l), r - w),
            y: Math.min(Math.max((viewH - h) / 2, top), bottom - h),
          };
        }
      }
    }
    return best;
  }

  private overlayRects(): Array<Box | null> {
    return this.overlaysEl.map((e) => this.rectOf(e));
  }

  private rectOf(e: HTMLElement): Box | null {
    const host = this.host.getBoundingClientRect();
    const r = e.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return null;
    return { left: r.left - host.left, top: r.top - host.top, right: r.right - host.left, bottom: r.bottom - host.top };
  }

  private applyCamera(): void {
    const cam = this.camera;
    const k = cam.pixelScale;
    // Ступень приближения видна в разметке: по ней подстраиваются подписи и
    // мини-карта, да и проверять картинку так проще.
    this.host.dataset['zoom'] = String(cam.s);
    this.world.scale.set(k);
    this.world.position.set(cam.x, cam.y);
    const over = cam.overview;
    this.chunks.root.visible = !over;
    this.waterFx.root.visible = !over;
    this.actors.visible = !over;
    this.ghosts.visible = !over;
    this.labels.visible = !over;
    this.overview.root.visible = over;
    this.applyOverlayScale();
    this.sky.setPixelScale(k);
    this.updateSkyBounds();
    this.layoutWorld();
    this.updatePreview();
    this.dirty = true;
  }

  /** Расставляет всё, что зависит от видимого куска мира. */
  private layoutWorld(): void {
    const rect = this.camera.rect();
    if (this.camera.overview) {
      this.talls.hideAll();
      this.waterFx.hideAll();
      this.overview.setAgents((fn) => this.beings.each(fn));
      return;
    }
    this.overview.hideAgents();
    this.chunks.cull(rect.x - 1, rect.y - 1, rect.x + rect.w + 1, rect.y + rect.h + 1);
    this.talls.update(rect);
    this.waterFx.setRect(rect);
  }

  private updateSkyBounds(): void {
    const cam = this.camera;
    const x0 = Math.max(0, cam.x);
    const y0 = Math.max(0, cam.y);
    const x1 = Math.min(this.viewW, cam.x + this.W * cam.s);
    const y1 = Math.min(this.viewH, cam.y + this.H * cam.s);
    this.sky.setBounds(x0, y0, Math.max(1, x1 - x0), Math.max(1, y1 - y0));
  }

  private resize(): void {
    if (!this.renderer) return;
    const rect = this.host.getBoundingClientRect();
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));
    if (w === this.viewW && h === this.viewH) return;
    const cam = this.camera;
    const cx = (this.viewW / 2 - cam.x) / cam.s;
    const cy = (this.viewH / 2 - cam.y) / cam.s;
    this.viewW = w;
    this.viewH = h;
    this.renderer.resize(w, h);
    cam.setViewport(w, h);
    if (this.autoFit) this.fit();
    else cam.place(cam.s, w / 2 - cx * cam.s, h / 2 - cy * cam.s);
    this.dirty = true;
  }

  private watchDpr(): void {
    const dpr = window.devicePixelRatio || 1;
    const mq = window.matchMedia(`(resolution: ${dpr}dppx)`);
    mq.addEventListener(
      'change',
      () => {
        if (this.renderer) {
          this.renderer.resize(this.viewW, this.viewH, window.devicePixelRatio || 1);
          this.dirty = true;
        }
        this.watchDpr();
      },
      { once: true },
    );
  }

  // ---- выбор места для команды ----

  private isWater(x: number, y: number): boolean {
    return this.cells.depthAt(y * this.cells.width + x) > 0;
  }

  setPickMode(radius: number | null, landOnly = false): void {
    this.pickRadius = radius;
    this.pickLandOnly = radius !== null && landOnly;
    this.host.classList.toggle('picking', radius !== null);
    this.hideTooltip();
    if (radius !== null) this.setHoverCell(null);
    this.updatePreview();
  }

  get picking(): boolean {
    return this.pickRadius !== null;
  }

  private updatePreview(): void {
    const g = this.preview;
    g.clear();
    if (this.pickRadius === null || !this.mouse) {
      g.visible = false;
      this.dirty = true;
      return;
    }
    const cam = this.camera;
    const c = cam.cellAt(this.mouse.x, this.mouse.y);
    const inside = c.x >= 0 && c.y >= 0 && c.x < this.W && c.y < this.H;
    const wet = inside && this.pickLandOnly && this.isWater(c.x, c.y);
    const ok = inside && !wet;
    const r = this.pickRadius;
    const unit = cam.overview ? OVERVIEW_PX : CELL;
    const line = Math.max(1, Math.round(2 / cam.pixelScale));
    g.rect((c.x - r) * unit, (c.y - r) * unit, (2 * r + 1) * unit, (2 * r + 1) * unit)
      .fill({ color: ok ? 0xffffff : 0xff4040, alpha: 0.18 })
      .stroke({ width: line, color: ok ? 0xffffff : 0xff4040, alpha: 0.95, alignment: 1 });
    g.rect(c.x * unit, c.y * unit, unit, unit).stroke({ width: line, color: 0x241c2b, alpha: 0.7, alignment: 0 });
    g.visible = true;
    this.dirty = true;
    const text = !inside ? 'за краем карты' : wet ? `(${c.x}, ${c.y}) — вода, нужна суша` : `(${c.x}, ${c.y})`;
    this.showTooltipText(text, this.mouse.x, this.mouse.y);
  }

  // ---- мышь и клавиши ----

  private bindInput(canvas: HTMLCanvasElement): void {
    canvas.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        const p = this.local(e);
        const delta = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
        // Шаг приближения — целый, поэтому мелкие движения колеса копятся.
        if (this.wheelAcc * delta < 0) this.wheelAcc = 0;
        this.wheelAcc += delta;
        const stepAt = 110;
        while (this.wheelAcc >= stepAt) {
          this.wheelAcc -= stepAt;
          this.autoFit = false;
          this.camera.zoomBy(-1, p.x, p.y);
        }
        while (this.wheelAcc <= -stepAt) {
          this.wheelAcc += stepAt;
          this.autoFit = false;
          this.camera.zoomBy(1, p.x, p.y);
        }
      },
      { passive: false },
    );
    canvas.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      canvas.focus({ preventScroll: true });
      const p = this.local(e);
      this.drag = { id: e.pointerId, x: p.x, y: p.y, camX: this.camera.x, camY: this.camera.y, moved: false };
      canvas.setPointerCapture(e.pointerId);
    });
    canvas.addEventListener('pointermove', (e) => {
      const p = this.local(e);
      this.mouse = p;
      const d = this.drag;
      if (d && d.id === e.pointerId) {
        const dx = p.x - d.x;
        const dy = p.y - d.y;
        if (!d.moved && Math.hypot(dx, dy) > 4) {
          d.moved = true;
          this.host.classList.add('dragging');
          this.hideTooltip();
          this.setHoverCell(null);
        }
        if (d.moved) {
          this.autoFit = false;
          this.camera.place(this.camera.s, d.camX + dx, d.camY + dy);
          return;
        }
      }
      if (this.pickRadius !== null) this.updatePreview();
      else this.hover(p.x, p.y);
    });
    const end = (e: PointerEvent): void => {
      const d = this.drag;
      if (!d || d.id !== e.pointerId) return;
      this.drag = null;
      this.host.classList.remove('dragging');
      if (canvas.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId);
      if (d.moved || e.type === 'pointercancel') return;
      const p = this.local(e);
      if (this.pickRadius !== null) {
        const c = this.camera.cellAt(p.x, p.y);
        const inside = c.x >= 0 && c.y >= 0 && c.x < this.W && c.y < this.H;
        if (inside && !(this.pickLandOnly && this.isWater(c.x, c.y))) this.cb.pick(c.x, c.y);
        return;
      }
      const hit = this.hitTest(p.x, p.y);
      if (hit !== null) this.cb.select(hit);
    };
    canvas.addEventListener('pointerup', end);
    canvas.addEventListener('pointercancel', end);
    canvas.addEventListener('pointerleave', () => {
      this.mouse = null;
      this.hideTooltip();
      this.setHoverCell(null);
      this.updatePreview();
    });
    canvas.addEventListener('contextmenu', (e) => {
      if (this.pickRadius !== null) {
        e.preventDefault();
        this.cb.cancelPick();
      }
    });
    // Стрелки двигают карту, + и − меняют приближение (когда карта в руках).
    canvas.addEventListener('keydown', (e) => {
      const stepPx = e.shiftKey ? 240 : 80;
      const moves: Record<string, [number, number]> = {
        ArrowLeft: [stepPx, 0],
        ArrowRight: [-stepPx, 0],
        ArrowUp: [0, stepPx],
        ArrowDown: [0, -stepPx],
      };
      const m = moves[e.key];
      if (m) {
        e.preventDefault();
        this.autoFit = false;
        this.camera.moveBy(m[0], m[1]);
        return;
      }
      if (e.key === '+' || e.key === '=') {
        e.preventDefault();
        this.zoomIn();
      } else if (e.key === '-' || e.key === '_') {
        e.preventDefault();
        this.zoomOut();
      }
    });
  }

  private local(e: MouseEvent): { x: number; y: number } {
    const r = this.host.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  private hitTest(px: number, py: number): number | null {
    const cam = this.camera;
    const c = { x: (px - cam.x) / cam.s, y: (py - cam.y) / cam.s };
    // Радиус в клетках: вблизи ловим по фигурке, издали — по точке.
    const radius = cam.overview ? Math.max(1.5, 6 / cam.s) : 0.7;
    return this.beings.hitTest(c.x, c.y, radius);
  }

  private hover(px: number, py: number): void {
    const id = this.hitTest(px, py);
    this.host.classList.toggle('over-agent', id !== null);
    const c = this.camera.cellAt(px, py);
    const inside = c.x >= 0 && c.y >= 0 && c.x < this.W && c.y < this.H;
    this.setHoverCell(inside ? c : null);
    if (id === null) {
      this.tooltipEl.hidden = true;
      return;
    }
    this.showTooltipText(this.cb.tooltip(id), px, py);
  }

  private setHoverCell(c: { x: number; y: number } | null): void {
    const prev = this.hoveredCell;
    if (prev === c || (prev && c && prev.x === c.x && prev.y === c.y)) return;
    this.hoveredCell = c;
    this.cb.hoverCell(c);
  }

  get hovered(): { x: number; y: number } | null {
    return this.hoveredCell;
  }

  private showTooltipText(text: string, px: number, py: number): void {
    const tip = this.tooltipEl;
    if (tip.textContent !== text) tip.textContent = text;
    tip.hidden = false;
    const w = tip.offsetWidth;
    const h = tip.offsetHeight;
    let x = px + 14;
    let y = py + 16;
    if (x + w > this.viewW - 4) x = px - w - 10;
    if (y + h > this.viewH - 4) y = py - h - 10;
    tip.style.transform = `translate(${Math.max(4, x)}px, ${Math.max(4, y)}px)`;
  }

  private hideTooltip(): void {
    this.tooltipEl.hidden = true;
    this.host.classList.remove('over-agent');
  }

  refreshTooltip(): void {
    if (!this.mouse || this.drag?.moved || this.pickRadius !== null) return;
    this.hover(this.mouse.x, this.mouse.y);
  }

  // ---- слой «Болезни» ----

  private drawDisease(): void {
    const g = this.diseaseG;
    g.clear();
    const d = this.disease;
    if (!d) return;
    const cam = this.camera;
    const s = cam.s;
    const rTok = Math.max(6, 0.45 * s);
    const pos = (id: number, fallback: { x: number; y: number }): { x: number; y: number; token: boolean } => {
      const p = this.beings.pointOf(id);
      if (p) return { x: cam.x + p.x * s, y: cam.y + p.y * s, token: true };
      return { x: cam.x + (fallback.x + 0.5) * s, y: cam.y + (fallback.y + 0.5) * s, token: false };
    };
    for (const l of d.links) {
      const a = pos(l.from, l.fromAt);
      const b = pos(l.to, l.toAt);
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const len = Math.hypot(dx, dy);
      const gap = rTok + 3;
      if (len < gap * 2 + 4) continue;
      const ux = dx / len;
      const uy = dy / len;
      const x0 = a.x + ux * (a.token ? gap : 2);
      const y0 = a.y + uy * (a.token ? gap : 2);
      const x1 = b.x - ux * (b.token ? gap : 2);
      const y1 = b.y - uy * (b.token ? gap : 2);
      g.moveTo(x0, y0).lineTo(x1, y1).stroke({ width: 3.5, color: 0x0b0f14, alpha: 0.35, cap: 'round' });
      g.moveTo(x0, y0).lineTo(x1, y1).stroke({ width: 1.6, color: l.colour, alpha: 0.85, cap: 'round' });
      const ah = 7;
      g.poly([x1, y1, x1 - ux * ah - uy * ah * 0.55, y1 - uy * ah + ux * ah * 0.55, x1 - ux * ah + uy * ah * 0.55, y1 - uy * ah - ux * ah * 0.55]).fill({
        color: l.colour,
        alpha: 0.95,
      });
      if (!b.token) g.circle(b.x, b.y, 3).fill({ color: 0x8a939e, alpha: 0.9 });
    }
    this.beings.each((id, x, y) => {
      const sx = cam.x + (x + 0.5) * s;
      const sy = cam.y + (y + 0.5) * s;
      const ring = rTok + 4.5;
      if (d.infectious.has(id)) {
        const half = Math.max(1.5 * s, ring + 3);
        const zx0 = Math.max(sx - half, cam.x);
        const zy0 = Math.max(sy - half, cam.y);
        const zx1 = Math.min(sx + half, cam.x + this.W * s);
        const zy1 = Math.min(sy + half, cam.y + this.H * s);
        if (zx1 > zx0 && zy1 > zy0) {
          g.rect(zx0, zy0, zx1 - zx0, zy1 - zy0)
            .fill({ color: SICK_COLOUR, alpha: 0.14 })
            .stroke({ width: 1.5, color: SICK_COLOUR, alpha: 0.7, alignment: 1 });
        }
        g.circle(sx, sy, ring).stroke({ width: 4.5, color: 0x0b0f14, alpha: 0.55 });
        g.circle(sx, sy, ring).stroke({ width: 2.5, color: SICK_COLOUR, alpha: 1 });
      } else if (d.incubating.has(id)) {
        const n = 8;
        for (let k = 0; k < n; k++) {
          const a0 = (k / n) * Math.PI * 2;
          const a1 = a0 + (Math.PI * 2) / n / 1.8;
          g.moveTo(sx + Math.cos(a0) * ring, sy + Math.sin(a0) * ring)
            .arc(sx, sy, ring, a0, a1)
            .stroke({ width: 4, color: 0x0b0f14, alpha: 0.5, cap: 'round' });
          g.moveTo(sx + Math.cos(a0) * ring, sy + Math.sin(a0) * ring)
            .arc(sx, sy, ring, a0, a1)
            .stroke({ width: 2, color: SICK_COLOUR, alpha: 1, cap: 'round' });
        }
      }
    });
  }

  // ---- рисование ----

  private loop = (): void => {
    this.raf = requestAnimationFrame(this.loop);
    if (!this.renderer || this.lost) return;
    const now = performance.now();
    const dt = this.lastLoopAt ? now - this.lastLoopAt : 16;
    this.lastLoopAt = now;

    // Земля печётся понемногу: не больше нескольких миллисекунд за кадр. На
    // обзоре земля не видна — там куски печём впрок, по одному и не спеша,
    // чтобы при возврате к подробному виду они уже были готовы.
    if (this.cells.terrain) {
      const over = this.camera.overview;
      const until = now + BAKE_MS;
      const rect = this.camera.rect();
      const visible = (cx: number, cy: number): boolean =>
        cx * CHUNK <= rect.x + rect.w + 1 && (cx + 1) * CHUNK >= rect.x - 1 && cy * CHUNK <= rect.y + rect.h + 1 && (cy + 1) * CHUNK >= rect.y - 1;
      let baked = false;
      if (over) {
        if (now - this.bakeAt > AHEAD_GAP_MS) {
          this.bakeAt = now;
          baked = this.chunks.bakeOne(() => true);
        }
      } else {
        while (performance.now() < until && this.chunks.bakeOne(visible)) baked = true;
      }
      if (baked) this.dirty = !over;
    }
    if (this.overviewDirty && now - this.overviewAt > OVERVIEW_GAP_MS) {
      this.overviewAt = now;
      this.overviewDirty = false;
      this.overview.rebuild();
      this.dirty = true;
    }

    let animating = this.sky.update(dt);
    const detail = !this.camera.overview;
    if (detail && this.waterFx.update(now)) animating = true;
    if (this.beings.tick(now, this.camera.rect(), detail)) animating = true;
    if (!detail) this.overview.setAgents((fn) => this.beings.each(fn));
    if (!this.dirty && !animating) return;
    this.dirty = false;
    if (this.disease) this.drawDisease();
    this.renderer.render(this.stage);
  };

  /**
   * Картинка из атласа для легенды: рисунок сцены, увеличенный в k раз.
   * `over` кладёт сверху второй кадр того же размера, покрашенный в цвет
   * (так одежда агента в легенде не серая).
   */
  iconCanvas(frame: string, k = 2, over?: { frame: string; tint: number }): HTMLCanvasElement | null {
    const atlas = this.atlas;
    const f = atlas?.frames[frame];
    if (!atlas || !f) return null;
    const canvas = document.createElement('canvas');
    canvas.width = f.w * k;
    canvas.height = f.h * k;
    const ctx = canvas.getContext('2d');
    if (!ctx) return null;
    const img = ctx.createImageData(f.w, f.h);
    for (let y = 0; y < f.h; y++) {
      for (let x = 0; x < f.w; x++) {
        const from = ((f.y + y) * atlas.width + f.x + x) * 4;
        const to = (y * f.w + x) * 4;
        img.data[to] = atlas.rgba[from] ?? 0;
        img.data[to + 1] = atlas.rgba[from + 1] ?? 0;
        img.data[to + 2] = atlas.rgba[from + 2] ?? 0;
        img.data[to + 3] = atlas.rgba[from + 3] ?? 0;
      }
    }
    const o = over ? atlas.frames[over.frame] : undefined;
    if (o && o.w === f.w && o.h === f.h) {
      const tr = (over?.tint ?? 0xffffff) >> 16 & 255;
      const tg = ((over?.tint ?? 0xffffff) >> 8) & 255;
      const tb = (over?.tint ?? 0xffffff) & 255;
      for (let y = 0; y < o.h; y++) {
        for (let x = 0; x < o.w; x++) {
          const from = ((o.y + y) * atlas.width + o.x + x) * 4;
          if ((atlas.rgba[from + 3] ?? 0) === 0) continue;
          const to = (y * f.w + x) * 4;
          img.data[to] = Math.round(((atlas.rgba[from] ?? 0) * tr) / 255);
          img.data[to + 1] = Math.round(((atlas.rgba[from + 1] ?? 0) * tg) / 255);
          img.data[to + 2] = Math.round(((atlas.rgba[from + 2] ?? 0) * tb) / 255);
          img.data[to + 3] = atlas.rgba[from + 3] ?? 0;
        }
      }
    }
    const small = document.createElement('canvas');
    small.width = f.w;
    small.height = f.h;
    small.getContext('2d')?.putImageData(img, 0, 0);
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(small, 0, 0, canvas.width, canvas.height);
    return canvas;
  }

  /**
   * Картинка обрыва для легенды: те же краски, что на сцене (сам обрыв
   * рисуется прямо в куске земли, в атласе его нет).
   */
  reliefIcon(k = 2): HTMLCanvasElement | null {
    const skin = this.skin;
    if (!skin) return null;
    const w = 14;
    const h = 14;
    const canvas = document.createElement('canvas');
    canvas.width = w * k;
    canvas.height = h * k;
    const ctx = canvas.getContext('2d');
    if (!ctx) return null;
    const grass = skin.ground.meadow;
    const rock = skin.ground.rock;
    const paint = (x: number, y: number, c: RGB): void => {
      ctx.fillStyle = `rgb(${c[0]}, ${c[1]}, ${c[2]})`;
      ctx.fillRect(x * k, y * k, k, k);
    };
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        if (y < 4) paint(x, y, (y === 3 ? grass[3] : grass[1]) as RGB);
        else if (y < 11) {
          const tone = (x * 7 + y * 3) % 5 === 0 ? 0 : (x * 5) % 4 === 0 ? 2 : 1;
          paint(x, y, (y === 4 ? rock[3] : rock[tone]) as RGB);
        } else if (y === 11) paint(x, y, rock[0] as RGB);
        else paint(x, y, (y === 12 && (x & 1) === 0 ? grass[0] : grass[1]) as RGB);
      }
    }
    return canvas;
  }

  destroy(): void {
    cancelAnimationFrame(this.raf);
    this.beings.clear();
    this.renderer?.destroy();
  }
}
