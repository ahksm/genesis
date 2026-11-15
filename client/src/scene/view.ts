// Сцена мира: земля кусками, высокие рисунки и агенты с сортировкой по
// глубине, вода, погода, слои поверх и обзорная картинка издали. Снаружи у
// сцены тот же договор, что был у прежней карты (выбор агента, подсказки,
// выбор клетки для команд, повтор, слои, потеря контекста), плюс камера со
// ступенями приближения, слежение за агентом и картинка для мини-карты.

import type { Plant, WorldInfo } from '../api';
import { BufferImageSource, Container, Graphics, Rectangle, Sprite, Texture, TilingSprite, WebGLRenderer } from 'pixi.js';
import type { PlantsMap, WaterDay } from '../worlddata';
import type { Terrain } from '../terrain';
import { buildAtlas, type Atlas } from './atlas';
import { Beings, type MapAgent } from './beings';
import { looks } from './kinlook';
import { Camera, OVERVIEW_PX, type ViewRect } from './camera';
import { Cells, CELL } from './cells';
import { CHUNK, Chunks, type ChunkRank } from './chunks';
import { resolveLook, type AgentLook } from './look';
// [персонажи] портрет в подсказке и кеш собранных фигурок
import { drawPortrait, portraitCanvas } from './portrait';
import { CharacterSheets } from './sheets';
import { CLIFF_RAMP, drynessOf, legendColours, lightTint, PAL, skinOf, type RGB, type Skin } from './palette';
import { bayer, emptyRaster, type Raster } from './pixels';
import { Overview } from './overview';
import { Sky, type WeatherLook } from './sky';
import { Talls } from './talls';
import { WaterFx } from './water';

export type { MapAgent } from './beings';
export type { WeatherLook } from './sky';
export { SICK_COLOUR } from './palette';
/** Линии слоя «Семьи». */
export const FAMILY_COLOUR = 0xf4f1e8;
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
/** Поля вплотную: на них fit() идёт, если так влезает следующая, более крупная ступень. */
const FIT_PAD_TIGHT = 2;
/**
 * Рядом с легендами или под ними карта должна выйти хотя бы такой долей того
 * размера, какой у неё под одной строкой переключателей; иначе легенды лягут
 * поверх карты.
 */
const USABLE_SHARE = 0.4;
/** Не чаще этого пересобирается обзорная картинка, мс. */
const OVERVIEW_GAP_MS = 500;
/**
 * Сколько миллисекунд за кадр отдаём выпечке кусков, которых ждут на экране:
 * ещё пустых и тех, чья картинка старше экрана (въехали в окно).
 */
const BAKE_MS = 6;
/**
 * Сколько миллисекунд за кадр отдаём новой картинке земли (вода, снег,
 * краски времени года), пока старая ещё на экране. Кусок печётся по шагам,
 * поэтому кадр не ждёт целой выпечки, и карта не дёргается на большой
 * скорости мира. Новая картинка выходит на экран целиком, когда испечены все
 * видимые куски, — позже, но без шахматки.
 */
const SLICE_MS = 4;
/** Краски времени года меняются на экране не чаще, чем раз в столько миллисекунд. */
const SEASON_GAP_MS = 1500;
/**
 * Сколько текстур сразу берёт один пакет спрайтов. У PixiJS по умолчанию 16,
 * и шейдер пакета выбирает нужную цепочкой из 16 условий; программная
 * отрисовка (без видеокарты) считает все 16 выборок на каждую точку экрана —
 * слой земли во всё окно стоил десятки миллисекунд. Сцене хватает двух:
 * атлас и ещё одна (кусок земли или страница фигурок).
 */
const BATCH_TEXTURES = 2;
/** Ширина дымки по краю мира, пикселей рисунка. */
const MIST_PX = 28;
/** Цвет фона карты (за краем мира). */
const BACKDROP = 0x0d1114;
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
  /** Земля: куски, обзорная картинка, блики воды. Над ней — туман (`sky.ground`). */
  private readonly ground = new Container();
  /** Вещи, агенты и слои-накладки: над туманом. */
  private readonly world = new Container();
  /** Отметки над головами, подписи и рамка выбора клетки: поверх ночи, тумана и теней облаков. */
  private readonly worldTop = new Container();
  private readonly overlayRoot = new Container();
  private readonly actors = new Container();
  /** Сюда агенты переезжают, пока включён хоть один слой: накладка их не закрашивает. */
  private readonly actorsTop = new Container();
  private readonly ghosts = new Container();
  private readonly marks = new Container();
  private readonly mist = new Container();
  private readonly labels = new Container();
  private readonly preview = new Graphics();
  private readonly diseaseG = new Graphics();
  /** Слой «Семьи»: тонкие линии от детей младше 12 лет к матери (в точках экрана, под «Болезнями»). */
  private readonly familyG = new Graphics();

  readonly camera = new Camera();
  private readonly cells: Cells;
  private readonly chunks: Chunks;
  private readonly talls: Talls;
  private readonly beings: Beings;
  /** [персонажи] Собранные фигурки агентов: по рисунку на сочетание облика и состояния. */
  private readonly sheets = new CharacterSheets();
  /** [персонажи] Портрет и текст в подсказке над агентом. */
  private tipFace: HTMLCanvasElement | null = null;
  private figureCount = -1;
  private tipText: HTMLElement | null = null;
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
  /** Слой «Семьи» включён. */
  private families = false;

  private W = 1;
  private H = 1;
  private viewW = 1;
  private viewH = 1;
  private autoFit = true;
  private overlaysEl: HTMLElement[] = [];
  /** Полоска кнопок мини-карты в правом нижнем углу на обзоре (точки страницы); fit() её обходит. */
  private corner: (() => Box | null) | null = null;
  private legendLayouts: LegendLayout[] = [];

  private dirty = true;
  /** Что растёт на клетках, пересчитано: картинки надо расставить заново. */
  private tallsDirty = true;
  private selected: number | null = null;
  private following = false;
  private followHandlers = new Set<(on: boolean) => void>();
  private skinHandlers = new Set<() => void>();
  private pictureHandlers = new Set<() => void>();
  private raf = 0;
  private lost = false;
  private lastLoopAt = 0;
  private overviewAt = 0;
  private bakeAt = 0;
  private overviewDirty = true;
  /**
   * Смена картинки земли: с `startPass` сцена рисует новое состояние мира, но
   * видимые куски пекутся «в запас», а на экране остаётся старая картинка;
   * `commitPass` выводит всё разом. `skin` — в эту смену входят и краски
   * времени года, `water` — новая вода.
   */
  private pass: { since: number; skin: boolean; water: boolean } | null = null;
  /** Пришло с сервера, пока шла смена: войдёт в следующую. */
  private pendingWater: WaterDay | null = null;
  private pendingFood: Uint8Array | null = null;
  private pendingSkin: Skin | null = null;
  private fitPad = FIT_PAD;
  /** Когда краски времени года менялись на экране в последний раз. */
  private seasonAt = -Infinity;
  /** Во сколько раз холст меньше окна (1 — точка в точку; см. `syncResolution`). */
  private res = 0;
  /** На сколько пикселей страницы холст сдвинут вверх и влево, к целой точке экрана. */
  private nudge = { x: 0, y: 0 };
  /** Для сверки картинок: рисовать точка в точку на любой ступени (`__scene.fullResolution = true; __scene.fit()`). */
  fullResolution = false;
  /** Счётчики для замеров (`__scene.perf` в консоли разработчика). */
  readonly perf = { loops: 0, renders: 0, renderMs: 0, bakes: 0, bakeMs: 0, held: 0, seasons: 0, atlases: 0, overviews: 0, tallLayouts: 0, passes: 0, passMs: 0, passMax: 0 };
  private focused = false;
  private tint = 0xffffff;
  private agentTint = 0xffffff;
  private look: AgentLook = 'figure_face';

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
    this.beings = new Beings(this.actors, this.ghosts, this.marks, this.labels);
    this.beings.setSheets(this.sheets);
    this.beings.hidesAt = (x, y) => this.talls.hides(x, y);
    // [персонажи] Родители пришли позже кадра (или мир на паузе): облик обновить сразу.
    looks.onChange(() => {
      if (this.beings.refreshLooks()) this.dirty = true;
    });
    this.waterFx = new WaterFx(this.cells);
    this.overview = new Overview(this.cells);
  }

  async init(): Promise<void> {
    const renderer = new WebGLRenderer();
    const dpr = window.devicePixelRatio || 1;
    this.camera.setDpr(dpr);
    const size = this.hostSize(dpr);
    this.viewW = size.w;
    this.viewH = size.h;
    await renderer.init({
      width: this.viewW,
      height: this.viewH,
      resolution: dpr,
      autoDensity: true,
      antialias: false,
      background: BACKDROP,
      powerPreference: 'high-performance',
      skipExtensionImports: true,
    });
    // Число текстур в пакете закрепляем до первого кадра (и после потери
    // контекста PixiJS не вернёт его к шестнадцати).
    const limits = (renderer as unknown as { limits?: object }).limits;
    if (limits) Object.defineProperty(limits, 'maxBatchableTextures', { configurable: true, get: () => BATCH_TEXTURES, set: () => undefined });
    this.renderer = renderer;
    const canvas = renderer.canvas;
    canvas.classList.add('map-canvas');
    canvas.tabIndex = 0;
    this.host.appendChild(canvas);

    this.actors.sortableChildren = true;
    this.actorsTop.sortableChildren = true;
    this.ground.addChild(this.chunks.root, this.overview.root, this.waterFx.root);
    this.world.addChild(this.actors, this.ghosts, this.overlayRoot, this.actorsTop, this.mist);
    this.worldTop.addChild(this.marks, this.labels, this.preview);
    this.stage.addChild(this.ground, this.sky.ground, this.world, this.sky.low, this.worldTop, this.familyG, this.diseaseG, this.sky.high);
    this.preview.visible = false;
    this.measureNudge(dpr);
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
    // Для замеров: с пометкой `genesis.debug` в памяти браузера сцена видна из
    // консоли разработчика как `__scene` (счётчики — в `__scene.perf`).
    try {
      if (localStorage.getItem('genesis.debug') === '1') (window as unknown as { __scene?: SceneView }).__scene = this;
    } catch {
      // Память браузера закрыта: обойдёмся без замеров.
    }
    this.loop();
  }

  // ---- мир ----

  setWorldSize(width: number, height: number): void {
    this.W = Math.max(1, width);
    this.H = Math.max(1, height);
    this.camera.setWorld(this.W, this.H);
    this.buildMist();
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
    this.cullChunks();
    this.cells.recomputeTalls();
    this.tallsDirty = true;
    this.overviewDirty = true;
    this.dirty = true;
  }

  setPlants(plants: PlantsMap, catalog: Plant[]): void {
    this.cells.setPlants(plants, catalog);
    this.cells.recomputeTalls();
    this.tallsDirty = true;
    this.chunks.markAll();
    this.overviewDirty = true;
    this.dirty = true;
  }

  /** Вода этого дня. На картинку попадает со следующей сменой земли (`startPass`). */
  setWaterDay(w: WaterDay): void {
    this.pendingWater = w;
  }

  /** Перепекаются только те куски, где вода изменилась. */
  private applyWater(w: WaterDay): void {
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
  }

  /** Еда на клетках (урожай на ветках): тоже со следующей сменой земли. */
  setFood(food: Uint8Array): void {
    this.pendingFood = food;
  }

  /** День года: меняет краски времени года (с шагом, а не каждый день). */
  setDay(doy: number): void {
    if (doy === this.doy) return;
    this.doy = doy;
    this.refreshSkin(false);
  }

  /**
   * Краски времени года. Земля перекрашивается не сразу: шаг времени года
   * входит в ближайшую смену картинки (`startPass`), но не чаще, чем раз в
   * `SEASON_GAP_MS`: на большой скорости мира шаги приходят чаще раза в
   * секунду, и каждый перекрашивал бы весь экран.
   */
  private refreshSkin(force: boolean): void {
    const skin = skinOf(this.doy, this.daysPerYear, this.dryness);
    if (force || !this.skin || !this.cells.terrain) {
      this.skin = skin;
      this.pendingSkin = null;
      this.cells.setSkin(skin);
      this.chunks.markAll();
      // Испечённое раньше уже не годится: печём сразу, без общей смены.
      this.chunks.markBehind();
      this.seasonAt = performance.now();
      this.showSkin();
      this.cells.recomputeTalls();
      this.tallsDirty = true;
      this.overviewDirty = true;
      this.dirty = true;
      return;
    }
    this.pendingSkin = skin.step === this.skin.step ? null : skin;
  }

  /** Новые краски — в атлас (деревья, вода, агенты) и в легенду. */
  private showSkin(): void {
    this.perf.seasons++;
    this.buildAtlasTextures();
    for (const fn of this.skinHandlers) fn();
  }

  /** Есть ли что начать менять на картинке земли. */
  private passDue(now: number, seen: ChunkRank): boolean {
    if (this.pendingWater || this.pendingFood) return true;
    if (this.pendingSkin && now - this.seasonAt >= SEASON_GAP_MS) return true;
    // Кусок с картинкой, которая была на экране, стал неверным (растения пришли с сервера).
    return this.chunks.waiting(seen).stale > 0;
  }

  /**
   * Начало смены картинки земли: всё, что пришло с сервера, — в данные сцены;
   * куски, где что-то изменилось, помечены к выпечке. Пока смена идёт, новое
   * с сервера ждёт следующей: так смена всегда кончается, даже когда мир
   * меняется быстрее, чем печётся экран.
   */
  private startPass(now: number): void {
    let skin = false;
    if (this.pendingSkin && now - this.seasonAt >= SEASON_GAP_MS) {
      this.skin = this.pendingSkin;
      this.pendingSkin = null;
      this.cells.setSkin(this.skin);
      this.chunks.markAll();
      skin = true;
    }
    const water = this.pendingWater !== null;
    if (this.pendingWater) {
      this.applyWater(this.pendingWater);
      this.pendingWater = null;
    }
    if (this.pendingFood) {
      this.cells.setFood(this.pendingFood);
      this.pendingFood = null;
    }
    for (const i of this.cells.recomputeTalls()) this.chunks.markCell(i);
    this.pass = { since: now, skin, water };
  }

  /** Все видимые куски испечены: новая картинка земли, деревья и обзор — на экран одним кадром. */
  private commitPass(now: number): void {
    const pass = this.pass;
    if (!pass) return;
    this.pass = null;
    this.perf.passes++;
    this.perf.passMs += now - pass.since;
    this.perf.passMax = Math.max(this.perf.passMax, now - pass.since);
    this.perf.held += this.chunks.flushHeld();
    this.chunks.markBehind();
    if (pass.skin) {
      this.seasonAt = now;
      this.showSkin();
    }
    this.tallsDirty = true;
    // Обзорная картинка — это земля и вода, еды на ней нет.
    if (pass.skin || pass.water) this.overviewDirty = true;
    this.dirty = true;
  }

  /** Краски времени года сменились: легенде под картой пора перерисоваться. */
  onSkinChange(fn: () => void): () => void {
    this.skinHandlers.add(fn);
    return () => this.skinHandlers.delete(fn);
  }

  /** Атлас: при смене сезона меняются только цвета, раскладка та же. */
  private buildAtlasTextures(): void {
    const skin = this.skin ?? skinOf(this.doy, this.daysPerYear, this.dryness);
    this.skin = skin;
    this.cells.setSkin(skin);
    this.perf.atlases++;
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
    const tint = lightTint(light, look);
    const agentTint = lightTint(light, look, true);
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
      this.raiseAgents();
    } else {
      layer.source.resource = rgba;
      layer.source.update();
    }
    this.dirty = true;
  }

  setOverlayVisible(kind: OverlayKind, visible: boolean): void {
    const layer = this.layers.get(kind);
    if (layer) layer.sprite.visible = visible;
    this.raiseAgents();
    this.dirty = true;
  }

  /** Пока включён хоть один слой, агенты рисуются поверх него: слой их не закрашивает. */
  private raiseAgents(): void {
    let any = false;
    for (const l of this.layers.values()) if (l.sprite.visible) any = true;
    this.beings.setRaised(any ? this.actorsTop : null);
  }

  private applyOverlayScale(): void {
    const k = this.camera.overview ? OVERVIEW_PX : CELL;
    for (const l of this.layers.values()) l.sprite.scale.set(k);
  }

  /** Слой «Семьи»: линии от детей к матери. */
  setFamilies(on: boolean): void {
    this.families = on;
    if (!on) this.familyG.clear();
    this.dirty = true;
  }

  private drawFamilies(): void {
    const g = this.familyG;
    g.clear();
    const cam = this.camera;
    const s = cam.s;
    // Зазор у фигурки: линия начинается у ребёнка и кончается точкой у матери, не заходя на них.
    const gap = Math.max(4, 0.32 * s);
    this.beings.eachFamily((child, mother) => {
      const x0c = cam.x + child.x * s;
      const y0c = cam.y + child.y * s;
      const x1c = cam.x + mother.x * s;
      const y1c = cam.y + mother.y * s;
      const dx = x1c - x0c;
      const dy = y1c - y0c;
      const len = Math.hypot(dx, dy);
      if (len < gap * 2 + 3) return;
      const ux = dx / len;
      const uy = dy / len;
      const x0 = x0c + ux * gap;
      const y0 = y0c + uy * gap;
      const x1 = x1c - ux * gap;
      const y1 = y1c - uy * gap;
      g.moveTo(x0, y0).lineTo(x1, y1).stroke({ width: 3.5, color: 0x0b0f14, alpha: 0.35, cap: 'round' });
      g.moveTo(x0, y0).lineTo(x1, y1).stroke({ width: 1.6, color: FAMILY_COLOUR, alpha: 0.8, cap: 'round' });
      g.circle(x1, y1, 2.2).fill({ color: FAMILY_COLOUR, alpha: 0.9 });
    });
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
    this.selected = id;
    this.beings.setSelected(id);
    if (id === null) this.setFollow(false);
    this.dirty = true;
  }

  // ---- «Следить» ----

  /** Камера держится на выбранном агенте, пока карту не потянут рукой. */
  setFollow(on: boolean): void {
    const next = on && this.selected !== null;
    if (next === this.following) return;
    this.following = next;
    if (next) {
      this.autoFit = false;
      // С обзора слежение начинается с приближения к агенту: издали следить не за чем.
      const p = this.selected !== null ? this.beings.cellOf(this.selected) : null;
      if (p && this.camera.overview) this.camera.centreOn(p.x, p.y, this.camera.detail(3));
    }
    for (const fn of this.followHandlers) fn(next);
    this.dirty = true;
  }

  get follow(): boolean {
    return this.following;
  }

  onFollowChange(fn: (on: boolean) => void): () => void {
    this.followHandlers.add(fn);
    return () => this.followHandlers.delete(fn);
  }

  /** Шаг слежения: камера едет за агентом (на обзоре весь мир и так на виду). */
  private followStep(): void {
    if (!this.following || this.selected === null || this.drag) return;
    const p = this.beings.pointOf(this.selected);
    if (!p) return;
    const cam = this.camera;
    if (cam.seesAll) return;
    cam.place(cam.s, this.viewW / 2 - p.x * cam.s, this.viewH / 2 - p.y * cam.s);
  }

  /** Клетка, где агент показан сейчас. */
  agentCell(id: number): { x: number; y: number } | null {
    return this.beings.cellOf(id);
  }

  /** Все агенты на карте: мини-карте и списку это тоже пригодится. */
  eachAgent(fn: (id: number, x: number, y: number, colour: number, hidden: boolean) => void): void {
    this.beings.each(fn);
  }

  /**
   * Страница открывается приближенной к живым агентам, а не ко всему миру:
   * втрое, если так видно большинство, иначе вдвое — на самую тесную группу.
   */
  private focusAgents(agents: MapAgent[]): void {
    const live = agents.filter((a) => !a.hidden);
    if (live.length === 0) return;
    const cam = this.camera;
    let pick: { s: number; x: number; y: number } | null = null;
    for (const times of [3, 2]) {
      const s = cam.detail(times);
      const halfW = Math.max(1, this.viewW / s / 2 - 2);
      const halfH = Math.max(1, this.viewH / s / 2 - 2);
      let best = 0;
      let bx = 0;
      let by = 0;
      for (const c of live) {
        let n = 0;
        let sx = 0;
        let sy = 0;
        for (const a of live) {
          if (Math.abs(a.x - c.x) > halfW || Math.abs(a.y - c.y) > halfH) continue;
          n++;
          sx += a.x;
          sy += a.y;
        }
        if (n > best) {
          best = n;
          bx = sx / n;
          by = sy / n;
        }
      }
      pick = { s, x: bx, y: by };
      if (best >= live.length * 0.6) break;
    }
    if (!pick) return;
    this.autoFit = false;
    cam.centreOn(pick.x, pick.y, pick.s);
  }

  // ---- камера ----

  /** Ставит клетку в середину окна на том же приближении (с обзора — втрое). */
  centerOn(x: number, y: number): void {
    this.autoFit = false;
    const s = this.camera.overview ? this.camera.detail(3) : this.camera.s;
    this.camera.centreOn(x, y, s);
  }

  /** То же, но рукой пользователя (мини-карта): слежение за агентом снимается. */
  panTo(x: number, y: number): void {
    this.setFollow(false);
    this.autoFit = false;
    this.camera.centreOn(x, y);
  }

  zoomIn(): void {
    this.autoFit = false;
    this.camera.zoomBy(1);
  }

  zoomOut(): void {
    this.autoFit = false;
    this.camera.zoomBy(-1);
  }

  get canZoomIn(): boolean {
    return this.camera.canZoomIn;
  }

  get canZoomOut(): boolean {
    return this.camera.canZoomOut;
  }

  /** Весь мир на виду: мини-карта ничего не добавила бы. */
  get seesAll(): boolean {
    return this.camera.seesAll;
  }

  /** Картинка мира по два пикселя на клетку (её рисует мини-карта); null — ещё не готова. */
  worldPicture(): Raster | null {
    return this.overview.picture;
  }

  /** Картинка мира пересобрана (время года, вода, снег). */
  onPictureChange(fn: () => void): () => void {
    this.pictureHandlers.add(fn);
    return () => this.pictureHandlers.delete(fn);
  }

  /** Свет дня и ночи цветом: мини-карта темнеет вместе с миром. */
  get lightTint(): number {
    return this.tint;
  }

  /** Какой вид агентов показан сейчас: легенде нужен тот же рисунок. */
  get agentLook(): AgentLook {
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
      // Под переключателями слоёв мир можно увести вниз: иначе верхние клетки не достать.
      const top = this.rectOf(row);
      this.camera.marginTop = top ? Math.round(top.bottom + 6) : 0;
      if (this.autoFit) this.fit();
      else this.markLegends();
    });
    for (const e of this.overlaysEl) ro.observe(e);
    legends.addEventListener('scroll', () => this.markLegends(), { passive: true });
  }

  /** Что лежит в правом нижнем углу карты на обзоре: fit() не кладёт туда картинку мира. */
  avoidCorner(box: () => Box | null): void {
    this.corner = box;
    if (this.autoFit) this.fit();
  }

  /** Весь мир на виду и как можно крупнее: это обзорная картинка. */
  fit(): void {
    const legendEl = this.overlaysEl[2];
    const keepTop = legendEl ? legendEl.scrollTop : 0;
    const { W, H } = this;
    // Поля вокруг карты — для красоты, а не в ущерб размеру: если без них
    // влезает следующая ступень, берём её (768 точек в окне высотой 781).
    this.fitPad = FIT_PAD;
    let p = this.placeFit();
    const roomy = this.camera.snap(Math.max(0.5, p.s));
    this.fitPad = FIT_PAD_TIGHT;
    const tight = this.placeFit();
    if (this.camera.snap(Math.max(0.5, tight.s)) > roomy) p = tight;
    else {
      this.fitPad = FIT_PAD;
      p = this.placeFit();
    }
    if (legendEl) legendEl.scrollTop = keepTop;
    this.markLegends();
    // Ступень приближения — целая: пиксели не должны «плыть».
    this.setFollow(false);
    const s = this.camera.snap(Math.max(0.5, p.s));
    const x = p.x + (W * p.s - W * s) / 2;
    const y = p.y + (H * p.s - H * s) / 2;
    this.autoFit = true;
    this.camera.place(s, x, y);
  }

  /** Место для всего мира при полях `fitPad` (раскладка легенд слоёв выбирается тут же). */
  private placeFit(): Placement {
    const pad = this.fitPad;
    const { W, H, viewW, viewH } = this;
    const full = Math.min((viewW - pad * 2) / W, (viewH - pad * 2) / H);
    let p: Placement = { s: full, x: (viewW - W * full) / 2, y: (viewH - H * full) / 2 };
    const [row, button, legends] = this.overlayRects();
    if (row || button || this.cornerRect()) {
      const line = [row, button].filter((r): r is Box => !!r);
      p = legends ? this.placeBesideLegends(line, legends) : this.placeAround(line);
      if (legends) {
        const under = this.placeAround(line);
        if (p.s < under.s * USABLE_SHARE) {
          this.legendLayouts[0]?.();
          p = under;
        }
      }
    }
    return p;
  }

  /**
   * Легенды ловят мышь, только когда их нужно прокручивать; иначе мышь
   * достаётся карте.
   */
  markLegends(): void {
    const el = this.overlaysEl[2];
    if (!el) return;
    const more = !el.hidden && el.scrollHeight > el.clientHeight + 1;
    el.classList.toggle('scrollable', more);
    // Пока ниже есть ещё легенды, внизу окошка висит пометка «ниже ещё» (см. app.css).
    el.classList.toggle('at-end', !more || el.scrollTop + el.clientHeight >= el.scrollHeight - 2);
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

  /** Полоска мини-карты на обзоре — в точках карты. */
  private cornerRect(): Box | null {
    const b = this.corner?.();
    if (!b) return null;
    const host = this.host.getBoundingClientRect();
    return { left: b.left - host.left, top: b.top - host.top, right: b.right - host.left, bottom: b.bottom - host.top };
  }

  /**
   * Самое крупное место для карты, где её не закрывает ни одна из панелей:
   * они висят сверху (`boxes`), а в правом нижнем углу — полоска мини-карты.
   */
  private placeAround(boxes: Box[]): Placement {
    const pad = this.fitPad;
    const gap = 8;
    const { W, H, viewW, viewH } = this;
    const bottom = viewH - pad;
    const corner = this.cornerRect();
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
      for (const [l, r0] of spans) {
        // Полоска в углу: картинка либо левее неё, либо выше.
        const rects: Array<[number, number]> = [[r0, bottom]];
        if (corner && corner.left - gap < r0 && corner.top - gap < bottom) rects.splice(0, 1, [Math.min(r0, corner.left - gap), bottom], [r0, Math.min(bottom, corner.top - gap)]);
        for (const [r, b] of rects) {
          if (r <= l || b <= top) continue;
          const s = Math.min((r - l) / W, (b - top) / H);
          if (s > best.s + 1e-9) {
            const w = W * s;
            const h = H * s;
            best = {
              s,
              x: Math.min(Math.max((viewW - w) / 2, l), r - w),
              y: Math.min(Math.max((viewH - h) / 2, top), b - h),
            };
          }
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

  /**
   * Размер холста. Когда пиксель рисунка — целое число точек экрана, мир
   * рисуется в размере рисунка: холст во столько раз меньше окна, а браузер
   * растягивает его целыми пикселями (`image-rendering: pixelated`). Картинка
   * та же, точка в точку (мир стоит на сетке пикселей рисунка, см. камеру), а
   * закрашивать приходится в k² раз меньше точек — это и есть цена кадра.
   * На дробной обзорной ступени холст остаётся точка в точку.
   */
  private syncResolution(force = false): void {
    const renderer = this.renderer;
    if (!renderer) return;
    const dpr = this.camera.dpr;
    const art = this.fullResolution ? 0 : this.camera.artDevice;
    const res = art > 0 ? dpr / art : dpr;
    // Холст — из целого числа своих точек; он может выйти на пиксель-другой шире окна (край срезан).
    const w = Math.ceil((this.viewW + this.nudge.x) * res - 1e-6) / res;
    const h = Math.ceil((this.viewH + this.nudge.y) * res - 1e-6) / res;
    if (!force && res === this.res && w === renderer.screen.width && h === renderer.screen.height) return;
    this.res = res;
    renderer.resize(w, h, res);
    const style = renderer.canvas.style;
    style.marginLeft = this.nudge.x > 0 ? `${-this.nudge.x}px` : '';
    style.marginTop = this.nudge.y > 0 ? `${-this.nudge.y}px` : '';
    this.host.dataset['canvas'] = `${renderer.canvas.width}x${renderer.canvas.height}`;
    this.dirty = true;
  }

  /**
   * При масштабе экрана 125 % или 150 % окно карты может начинаться не с целой
   * точки экрана (скажем, с 73,75). Растянутый холст браузер тогда поджимает
   * на точку, и один ряд пикселей рисунка выходит тоньше остальных. Поэтому
   * холст сдвигается к ближайшей целой точке вверх и влево (меньше чем на
   * точку) и берётся на эту долю больше.
   */
  private measureNudge(dpr: number): void {
    const rect = this.host.getBoundingClientRect();
    const part = (v: number): number => {
      const f = v * dpr - Math.floor(v * dpr + 1e-4);
      return f > 1e-3 ? f / dpr : 0;
    };
    this.nudge = { x: part(rect.left), y: part(rect.top) };
  }

  /** Показывает только куски земли, попавшие в окно. */
  private cullChunks(): void {
    const rect = this.camera.rect();
    this.chunks.cull(rect.x - 1, rect.y - 1, rect.x + rect.w + 1, rect.y + rect.h + 1);
  }

  private applyCamera(): void {
    const cam = this.camera;
    const k = cam.pixelScale;
    this.syncResolution();
    // Ступень приближения видна в разметке: по ней подстраиваются подписи и
    // мини-карта, да и проверять картинку так проще.
    this.host.dataset['zoom'] = String(cam.nominal);
    // И клетка в середине окна — тоже для проверок (мини-карта, «Следить»).
    this.host.dataset['centre'] = `${((this.viewW / 2 - cam.x) / cam.s).toFixed(2)},${((this.viewH / 2 - cam.y) / cam.s).toFixed(2)}`;
    for (const w of [this.ground, this.world, this.worldTop]) {
      w.scale.set(k);
      w.position.set(cam.x, cam.y);
    }
    const over = cam.overview;
    this.chunks.root.visible = !over;
    this.waterFx.root.visible = !over;
    this.actors.visible = !over;
    this.actorsTop.visible = !over;
    this.ghosts.visible = !over;
    this.marks.visible = !over;
    this.labels.visible = !over;
    this.mist.visible = !over;
    this.overview.root.visible = over;
    this.beings.setFar(cam.farDetail);
    this.applyOverlayScale();
    this.sky.setView(k, cam.x, cam.y);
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
    this.cullChunks();
    this.perf.tallLayouts++;
    this.talls.update(rect);
    this.tallsDirty = false;
    this.host.dataset['talls'] = String(this.talls.shown);
    this.waterFx.setRect(rect);
  }

  /**
   * Дымка по краю мира: мир не обрывается в черноту ровной линией, а тонет в
   * тёмной дымке шириной в пару клеток. Тем же пиксельным размыванием.
   */
  private buildMist(): void {
    for (const c of this.mist.removeChildren()) c.destroy();
    const back = [(BACKDROP >> 16) & 255, (BACKDROP >> 8) & 255, BACKDROP & 255] as const;
    const strip = (vertical: boolean): Texture => {
      const w = vertical ? MIST_PX : CELL;
      const h = vertical ? CELL : MIST_PX;
      const r = emptyRaster(w, h);
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const d = vertical ? x : y;
          // У самого края — сплошная, дальше редеет до нуля.
          const t = 1 - d / MIST_PX;
          if (bayer(x, y) >= t * t * 17) continue;
          const o = (y * w + x) * 4;
          r.rgba[o] = back[0];
          r.rgba[o + 1] = back[1];
          r.rgba[o + 2] = back[2];
          r.rgba[o + 3] = 255;
        }
      }
      return new Texture({ source: makeSource(r.rgba, w, h, false) });
    };
    const wPx = this.W * CELL;
    const hPx = this.H * CELL;
    const horizontal = strip(false);
    const vertical = strip(true);
    const top = new TilingSprite({ texture: horizontal, width: wPx, height: MIST_PX });
    const bottom = new TilingSprite({ texture: horizontal, width: wPx, height: MIST_PX });
    bottom.scale.y = -1;
    bottom.position.set(0, hPx);
    const left = new TilingSprite({ texture: vertical, width: MIST_PX, height: hPx });
    const right = new TilingSprite({ texture: vertical, width: MIST_PX, height: hPx });
    right.scale.x = -1;
    right.position.set(wPx, 0);
    this.mist.addChild(top, bottom, left, right);
  }

  private updateSkyBounds(): void {
    const cam = this.camera;
    const x0 = Math.max(0, cam.x);
    const y0 = Math.max(0, cam.y);
    // Край неба — край холста (он бывает на пиксель рисунка шире окна), а не окна:
    // иначе крайний столбец пикселей остался бы без ночи и теней облаков.
    const x1 = Math.min(this.renderer?.screen.width ?? this.viewW, cam.x + this.W * cam.s);
    const y1 = Math.min(this.renderer?.screen.height ?? this.viewH, cam.y + this.H * cam.s);
    this.sky.setBounds(x0, y0, Math.max(1, x1 - x0), Math.max(1, y1 - y0));
  }

  /**
   * Размер холста в пикселях страницы — такой, чтобы в точках экрана вышло
   * целое число: тогда браузер не растягивает картинку и пиксели не мылятся.
   */
  private hostSize(dpr: number): { w: number; h: number } {
    const rect = this.host.getBoundingClientRect();
    return { w: Math.max(1, Math.floor(rect.width * dpr)) / dpr, h: Math.max(1, Math.floor(rect.height * dpr)) / dpr };
  }

  private resize(force = false): void {
    if (!this.renderer) return;
    const dpr = window.devicePixelRatio || 1;
    const { w, h } = this.hostSize(dpr);
    if (!force && w === this.viewW && h === this.viewH) return;
    const cam = this.camera;
    const cx = (this.viewW / 2 - cam.x) / cam.s;
    const cy = (this.viewH / 2 - cam.y) / cam.s;
    this.viewW = w;
    this.viewH = h;
    this.measureNudge(dpr);
    cam.setDpr(dpr);
    cam.setViewport(w, h);
    if (this.autoFit) this.fit();
    else cam.place(cam.s, w / 2 - cx * cam.s, h / 2 - cy * cam.s, cam.y > 0);
    this.syncResolution(true);
    this.dirty = true;
  }

  private watchDpr(): void {
    const dpr = window.devicePixelRatio || 1;
    const mq = window.matchMedia(`(resolution: ${dpr}dppx)`);
    mq.addEventListener(
      'change',
      () => {
        // Масштаб экрана сменился (другой монитор, масштаб страницы):
        // ступени приближения считаются в точках экрана заново.
        this.resize(true);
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
          // Карту потянули рукой: слежение за агентом снимается.
          this.autoFit = false;
          this.setFollow(false);
          this.camera.place(this.camera.s, d.camX + dx, d.camY + dy, true);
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
        this.setFollow(false);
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
    this.showTooltipText(this.cb.tooltip(id), px, py, id);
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

  private showTooltipText(text: string, px: number, py: number, agent: number | null = null): void {
    const tip = this.tooltipEl;
    // [персонажи] В подсказке над агентом — его портрет с тем же лицом, что на карте
    // (у жетонов портретов нет: там только текст).
    if (!this.tipText || !this.tipFace) {
      tip.textContent = '';
      this.tipFace = portraitCanvas(2, 'portrait tip-face');
      this.tipText = document.createElement('span');
      this.tipText.className = 'tip-text';
      tip.append(this.tipFace, this.tipText);
    }
    const face = agent !== null && this.look !== 'token' ? this.beings.faceOf(agent) : null;
    this.tipFace.hidden = face === null;
    if (face) drawPortrait(this.tipFace, face.look, this.look === 'figure_face' ? face.mood : null, face);
    if (this.tipText.textContent !== text) this.tipText.textContent = text;
    tip.hidden = false;
    const w = tip.offsetWidth;
    const h = tip.offsetHeight;
    let x = px + 14;
    let y = py + 16;
    if (x + w > this.viewW - 4) x = px - w - 10;
    if (y + h > this.viewH - 4) y = py - h - 10;
    if (agent !== null) {
      // В группе подсказка встаёт с той стороны, где закроет меньше соседей
      // (при равенстве — как обычно, справа снизу). Ещё два места — сразу под
      // ногами наведённого: так она не ложится на ряд соседей рядом с ним.
      const cam = this.camera;
      const spots: [number, number][] = [
        [px + 14, py + 16],
        [px - w - 10, py + 16],
        [px + 14, py - h - 10],
        [px - w - 10, py - h - 10],
      ];
      const at = this.beings.spotOf(agent);
      if (at) {
        const feet = Math.round(cam.y + (at.y + 0.95) * cam.s) + 4;
        spots.push([px + 14, feet], [px - w - 10, feet]);
      }
      let least = Infinity;
      for (const [cx, cy] of spots) {
        if (cx < 4 || cy < 4 || cx + w > this.viewW - 4 || cy + h > this.viewH - 4) continue;
        const n = this.beings.countIn((cx - cam.x) / cam.s, (cy - cam.y) / cam.s, (cx + w - cam.x) / cam.s, (cy + h - cam.y) / cam.s, agent);
        if (n < least) {
          least = n;
          x = cx;
          y = cy;
        }
      }
    }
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
    this.beings.each((id) => {
      // Кольцо — вокруг самой фигурки, а не вокруг ног.
      const p = this.beings.pointOf(id);
      if (!p) return;
      const sx = cam.x + p.x * s;
      const sy = cam.y + p.y * s;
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
    this.perf.loops++;

    if (this.cells.terrain) this.bakeStep(now);
    if (this.overviewDirty && now - this.overviewAt > OVERVIEW_GAP_MS) {
      this.overviewAt = now;
      this.overviewDirty = false;
      this.perf.overviews++;
      this.overview.rebuild();
      this.dirty = true;
      for (const fn of this.pictureHandlers) fn();
    }
    // Растения пересчитаны (пришли с сервера, сменился урожай или время
    // года), а камера стоит: расставляем картинки заново.
    if (this.tallsDirty && !this.camera.overview) {
      this.tallsDirty = false;
      this.perf.tallLayouts++;
      this.talls.update(this.camera.rect());
      this.host.dataset['talls'] = String(this.talls.shown);
      this.dirty = true;
    }

    // Всё, что движется само, идёт своими шагами (погода, блики, отметки над
    // головами), а не каждым кадром браузера: кадр рисуется, только когда на
    // экране что-то изменилось.
    let animating = this.sky.update(dt);
    const detail = !this.camera.overview;
    if (detail && this.waterFx.update(now)) animating = true;
    if (this.beings.tick(now, this.camera.rect(), detail)) animating = true;
    // [персонажи] Сколько собранных рисунков фигурок и страниц под них занято — для проверок (число ограничено).
    const figures = this.sheets.stats;
    if (figures.textures !== this.figureCount) {
      this.figureCount = figures.textures;
      this.host.dataset['figures'] = `${figures.textures},${figures.pages},${this.sheets.generation}`;
    }
    this.followStep();
    if (!detail) this.overview.setAgents((fn) => this.beings.each(fn));
    if (!this.dirty && !animating) return;
    this.dirty = false;
    if (this.families) this.drawFamilies();
    if (this.disease) this.drawDisease();
    const t0 = performance.now();
    this.renderer.render(this.stage);
    this.perf.renders++;
    this.perf.renderMs += performance.now() - t0;
  };

  /**
   * Выпечка земли, шаг кадра. Пустые куски в окне и куски с картинкой старше
   * экрана (въехали в окно) пекутся сразу, сколько успеем за `BAKE_MS`,
   * ближние к середине окна — первыми. Смена картинки (`startPass`) печёт
   * видимые куски «в запас» по `SLICE_MS` за кадр, а когда испечено всё
   * видимое, выводит их разом (`commitPass`). Срока у смены нет: недопечённую
   * картинку экран не показывает никогда. На обзоре земля не видна — там
   * смена кончается сразу, а куски пекутся впрок, не спеша.
   */
  private bakeStep(now: number): void {
    const cam = this.camera;
    const rect = cam.rect();
    const midX = (rect.x + rect.w / 2) / CHUNK - 0.5;
    const midY = (rect.y + rect.h / 2) / CHUNK - 0.5;
    const near: ChunkRank = (cx, cy) => Math.abs(cx - midX) + Math.abs(cy - midY);
    const seen: ChunkRank = (cx, cy) =>
      cx * CHUNK <= rect.x + rect.w + 1 && (cx + 1) * CHUNK >= rect.x - 1 && cy * CHUNK <= rect.y + rect.h + 1 && (cy + 1) * CHUNK >= rect.y - 1 ? near(cx, cy) : -1;
    const t0 = performance.now();
    let baked = 0;
    let shown = false;
    if (cam.overview) {
      if (!this.pass && this.passDue(now, seen)) this.startPass(now);
      this.commitPass(now);
      if (now - this.bakeAt > AHEAD_GAP_MS) {
        this.bakeAt = now;
        if (this.chunks.bakeOne(near, true) || this.chunks.bakeOne(near, false)) baked++;
      }
    } else {
      const until = now + BAKE_MS;
      while (performance.now() < until && this.chunks.bakeUrgent(seen)) {
        baked++;
        shown = true;
      }
      if (!this.pass && this.passDue(now, seen)) this.startPass(now);
      if (this.pass) {
        const left = this.chunks.waiting(seen);
        if (left.fresh === 0 && left.behind === 0 && left.stale > 0) baked += this.chunks.bakeSome(seen, performance.now() + SLICE_MS);
        const still = this.chunks.waiting(seen);
        if (still.fresh === 0 && still.behind === 0 && still.stale === 0) this.commitPass(now);
      }
    }
    if (baked > 0) this.perf.bakes += baked;
    this.perf.bakeMs += performance.now() - t0;
    if (shown) this.dirty = true;
  }

  /**
   * Картинка из атласа для легенды: рисунок сцены, увеличенный в k раз.
   * `overs` кладёт сверху кадры того же размера, покрашенные в цвет (так
   * одежда и волосы агента в легенде не серые).
   */
  iconCanvas(frame: string, k = 2, overs: Array<{ frame: string; tint: number }> = []): HTMLCanvasElement | null {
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
    for (const over of overs) {
      const o = atlas.frames[over.frame];
      if (!o || o.w !== f.w || o.h !== f.h) continue;
      const tr = (over.tint >> 16) & 255;
      const tg = (over.tint >> 8) & 255;
      const tb = over.tint & 255;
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
   * рисуется прямо в куске земли, в атласе его нет). `ledge` — невысокая
   * ступень склона вместо обрыва.
   */
  reliefIcon(k = 2, ledge = false): HTMLCanvasElement | null {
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
    const paint = (x: number, y: number, c: RGB): void => {
      ctx.fillStyle = `rgb(${c[0]}, ${c[1]}, ${c[2]})`;
      ctx.fillRect(x * k, y * k, k, k);
    };
    const mixed = (a: RGB, b: RGB, t: number): RGB => [Math.round(a[0] + (b[0] - a[0]) * t), Math.round(a[1] + (b[1] - a[1]) * t), Math.round(a[2] + (b[2] - a[2]) * t)];
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        if (ledge) {
          // Ступень: светлая бровка и лёгкая тень под ней.
          if (y === 6) paint(x, y, grass[3] as RGB);
          else if (y === 7) paint(x, y, (x & 1) === 0 ? mixed(grass[0] as RGB, PAL['ink'] as RGB, 0.2) : (grass[0] as RGB));
          else paint(x, y, grass[1] as RGB);
        } else if (y < 3) paint(x, y, (y === 2 ? grass[3] : grass[1]) as RGB);
        else if (y < 11) {
          const tone = (x * 7 + y * 3) % 5 === 0 ? 0 : Math.floor(y / 3) % 2 === 0 ? 2 : 1;
          paint(x, y, y === 3 ? CLIFF_RAMP[3] : y === 10 ? mixed(CLIFF_RAMP[0], PAL['ink'] as RGB, 0.4) : CLIFF_RAMP[tone as 0 | 1 | 2]);
        } else paint(x, y, y === 11 && (x & 1) === 0 ? mixed(grass[0] as RGB, PAL['ink'] as RGB, 0.25) : (grass[1] as RGB));
      }
    }
    return canvas;
  }

  /** Сколько высоких рисунков (деревьев, кустов) сейчас показано: для проверок. */
  get shownTalls(): number {
    return this.talls.shown;
  }

  destroy(): void {
    cancelAnimationFrame(this.raf);
    this.beings.clear();
    this.renderer?.destroy();
  }
}
