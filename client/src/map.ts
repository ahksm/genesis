// Карта на PixiJS (WebGL): рельеф, слои, агенты, камера и мышь. Жетон агента:
// у женщин круг, у мужчин скруглённый квадрат (пол — формой, не цветом); дети
// мельче по размеру тела, ребёнок на руках нарисован у края жетона того, кто
// его несёт; у беременной (видит только наблюдатель) — маленькая отметка.

import { BufferImageSource, CanvasSource, Container, Graphics, GraphicsContext, Sprite, Texture, WebGLRenderer } from 'pixi.js';
import { MARK_INJURED, MARK_SICK, type Need } from './api';
import { GLYPH_PX, type GlyphTile, type PlantGlyphs } from './glyphs';
import { lightTint, WeatherFx, type WeatherLook } from './weather';

export interface MapAgent {
  id: number;
  x: number;
  y: number;
  asleep: boolean;
  need: Need | null;
  lowHealth: boolean;
  /** Отметки здоровья: биты MARK_* (в повторе — только болен и ранен). */
  marks: number;
  hidden?: boolean;
  /** Пол: форма жетона. */
  male: boolean;
  /** Размер тела, ‰ взрослого. */
  size: number;
  /** Кто несёт его на руках. */
  carriedBy: number | null;
  /** Беременна (только наблюдатель). */
  pregnant: boolean;
  /** Мать ребёнка младше 12 лет (для слоя «Семьи»). */
  mother: number | null;
}

/** Слой «Болезни»: кто заразен, кто в скрытом периоде, кто кого заразил. */
export interface DiseaseDraw {
  infectious: Set<number>;
  incubating: Set<number>;
  /** Линия от from к to; x, y — где агент, если жетона нет (умер). */
  links: Array<{ from: number; to: number; colour: number; fromAt: { x: number; y: number }; toAt: { x: number; y: number } }>;
}

/** Цвет болезни на карте: значок «болен» и слой «Болезни». */
export const SICK_COLOUR = 0xff5cb8;
/** Линии слоя «Семьи». */
export const FAMILY_COLOUR = 0xf4f1e8;
const MARK_INK = 0x0b0f14;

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

const NEED_COLOURS: Record<Need | 'none', number> = {
  thirst: 0x3b8cff,
  hunger: 0xff8a1f,
  energy: 0xa66bff,
  cold: 0x9fe8ff,
  heat: 0xffe14d,
  none: 0x3a4250,
};

/** Радиус рисования жетона в его собственных единицах; на экран — через scale. */
const R = 10;
/** Полусторона и скругление квадратного жетона: площадь как у круга радиуса R. */
const SQ = 8.9;
const SQ_R = 3.2;
/** Точка в отметке «беременна». */
export const PREGNANT_COLOUR = 0x4f8a9e;
/** Жетон новорождённого (размер 200 ‰) — 0,6 взрослого. */
function sizeScale(size: number): number {
  return 0.5 + 0.5 * Math.max(0, Math.min(1000, size)) / 1000;
}
/** Ребёнок на руках: сдвиг от центра того, кто несёт, в его единицах (влево и чуть вниз). */
const CARRY_DX = -1.05 * R;
const CARRY_DY = 0.4 * R;
const MAX_LERP_MS = 300;
const MIN_TOKEN_PX = 7.5;
/** С какого приближения (пикселей на клетку) видны значки растений, и где они уже в полную силу. */
const GLYPHS_FROM = 9;
const GLYPHS_FULL = 15;
/** Пауза между перерисовками кусков значков, мс. */
const GLYPH_GAP_MS = 120;
/** Отступ карты от краёв окна карты «по размеру окна», пикселей. */
const FIT_PAD = 12;
/**
 * Рядом с легендами или под ними карта должна выйти хотя бы такой долей того
 * размера, какой у неё под одной строкой переключателей; иначе легенды лягут
 * поверх карты.
 */
const USABLE_SHARE = 0.4;

/** Прямоугольник в координатах окна карты. */
interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Масштаб и положение левого верхнего угла карты. */
interface Placement {
  s: number;
  x: number;
  y: number;
}

/**
 * Один из способов разложить легенды слоёв (например, в два столбца или в один,
 * на половину высоты карты или на всю): применяет его к странице.
 */
export type LegendLayout = () => void;

function circleStroke(radius: number, width: number, color: number, alpha = 1): GraphicsContext {
  return new GraphicsContext().circle(0, 0, radius).stroke({ width, color, alpha });
}

/** Значок «болен»: капсула наискосок слева сверху от жетона. */
function pillShape(): GraphicsContext {
  const g = new GraphicsContext();
  const L = 6.2;
  const W = 3.1;
  const rot = (x: number, y: number): [number, number] => {
    const c = Math.SQRT1_2;
    return [-10 + (x - y) * c, -9 + (x + y) * c];
  };
  // Контур, потом две половинки: светлая и цветная.
  const capsule = (w: number, l: number): GraphicsContext => {
    const pts: number[] = [];
    for (let k = 0; k <= 12; k++) {
      const a = Math.PI / 2 + (k / 12) * Math.PI;
      pts.push(...rot(-l + Math.cos(a) * w, Math.sin(a) * w));
    }
    for (let k = 0; k <= 12; k++) {
      const a = -Math.PI / 2 + (k / 12) * Math.PI;
      pts.push(...rot(l + Math.cos(a) * w, Math.sin(a) * w));
    }
    return g.poly(pts);
  };
  capsule(W + 1.5, L).fill({ color: MARK_INK, alpha: 0.9 });
  const half = (sign: number, color: number): void => {
    const pts: number[] = [];
    for (let k = 0; k <= 12; k++) {
      const a = (sign > 0 ? -Math.PI / 2 : Math.PI / 2) + (k / 12) * Math.PI;
      pts.push(...rot(sign * L + Math.cos(a) * W, Math.sin(a) * W));
    }
    pts.push(...rot(0, sign > 0 ? W : -W), ...rot(0, sign > 0 ? -W : W));
    g.poly(pts).fill({ color });
  };
  half(-1, 0xf4f1e8);
  half(1, SICK_COLOUR);
  return g;
}

/** Значок «ранен»: повязка наискосок через правый нижний край жетона. */
function bandageShape(): GraphicsContext {
  const g = new GraphicsContext();
  const c = Math.SQRT1_2;
  const at = (x: number, y: number): [number, number] => [7 + (x + y) * c, 7 + (y - x) * c];
  const rect = (hw: number, hh: number): number[] => [...at(-hw, -hh), ...at(hw, -hh), ...at(hw, hh), ...at(-hw, hh)];
  g.poly(rect(7.6, 3.9)).fill({ color: MARK_INK, alpha: 0.9 });
  g.poly(rect(6.4, 2.7)).fill({ color: 0xf4f1e8 });
  g.poly(rect(2.2, 2.7)).fill({ color: 0xd8cfbd });
  for (const dx of [-4.2, 4.2]) {
    const [x, y] = at(dx, 0);
    g.circle(x, y, 0.75).fill({ color: 0x8a8070 });
  }
  return g;
}

const shapes = {
  pill: pillShape(),
  bandage: bandageShape(),
  halo: new GraphicsContext()
    .circle(0, 0, R + 5.5)
    .stroke({ width: 5.5, color: 0x000000, alpha: 0.45 })
    .circle(0, 0, R + 5.5)
    .stroke({ width: 3, color: 0xffffff }),
  danger: circleStroke(R + 3, 3, 0xff2d2d),
  fill: new GraphicsContext()
    .circle(0, 0, R)
    .fill({ color: 0xf4f1e8 })
    .circle(0, 0, R + 0.6)
    .stroke({ width: 1.2, color: 0x101418, alpha: 0.8 }),
  ring: circleStroke(R - 2, 4, 0xffffff),
  // Мужской жетон: скруглённый квадрат той же площади, что круг.
  fillSq: new GraphicsContext()
    .roundRect(-SQ, -SQ, 2 * SQ, 2 * SQ, SQ_R)
    .fill({ color: 0xf4f1e8 })
    .roundRect(-SQ - 0.6, -SQ - 0.6, 2 * SQ + 1.2, 2 * SQ + 1.2, SQ_R + 0.6)
    .stroke({ width: 1.2, color: 0x101418, alpha: 0.8 }),
  ringSq: new GraphicsContext().roundRect(-SQ + 2, -SQ + 2, 2 * SQ - 4, 2 * SQ - 4, SQ_R - 1.5).stroke({ width: 4, color: 0xffffff }),
  haloSq: new GraphicsContext()
    .roundRect(-SQ - 5.5, -SQ - 5.5, 2 * SQ + 11, 2 * SQ + 11, SQ_R + 5)
    .stroke({ width: 5.5, color: 0x000000, alpha: 0.45 })
    .roundRect(-SQ - 5.5, -SQ - 5.5, 2 * SQ + 11, 2 * SQ + 11, SQ_R + 5)
    .stroke({ width: 3, color: 0xffffff }),
  dangerSq: new GraphicsContext().roundRect(-SQ - 3, -SQ - 3, 2 * SQ + 6, 2 * SQ + 6, SQ_R + 3).stroke({ width: 3, color: 0xff2d2d }),
  // Беременна: маленький круг с точкой снизу, под жетоном (видит только
  // наблюдатель); место слева снизу занято ребёнком на руках.
  pregnant: new GraphicsContext()
    .circle(-1, 12.5, 5.2)
    .fill({ color: MARK_INK, alpha: 0.9 })
    .circle(-1, 12.5, 4)
    .fill({ color: 0xf4f1e8 })
    .circle(-1, 12.5, 1.9)
    .fill({ color: PREGNANT_COLOUR }),
  z: new GraphicsContext()
    .moveTo(8, -19)
    .lineTo(15, -19)
    .lineTo(8, -11)
    .lineTo(15, -11)
    .stroke({ width: 4.4, color: 0x0b0f14, alpha: 0.85, cap: 'round', join: 'round' })
    .moveTo(8, -19)
    .lineTo(15, -19)
    .lineTo(8, -11)
    .lineTo(15, -11)
    .stroke({ width: 2.2, color: 0xe4eeff, cap: 'round', join: 'round' }),
};

interface Token {
  id: number;
  root: Container;
  halo: Graphics;
  danger: Graphics;
  body: Container;
  ring: Graphics;
  z: Graphics;
  sick: Graphics;
  hurt: Graphics;
  pregnant: Graphics;
  male: boolean;
  /** Где жетон на экране сейчас (с учётом рук). */
  sx: number;
  sy: number;
  /** Радиус на экране. */
  sr: number;
  data: MapAgent;
  fromX: number;
  fromY: number;
  toX: number;
  toY: number;
  curX: number;
  curY: number;
  start: number;
  dur: number;
  seen: number;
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

export class MapView {
  private renderer: WebGLRenderer | null = null;
  private readonly host: HTMLElement;
  private readonly cb: MapCallbacks;
  private readonly stage = new Container();
  private readonly world = new Container();
  /** Земля и значки растений: ночью темнеет. Слои поверх неё — нет. */
  private readonly ground = new Container();
  private readonly glyphLayer = new Container();
  private readonly overlayLayer = new Container();
  private readonly tokenLayer = new Container();
  private readonly preview = new Graphics();
  /** Слой «Болезни» в координатах экрана: под жетонами, над землёй и погодой. */
  private readonly diseaseG = new Graphics();
  private disease: DiseaseDraw | null = null;
  /** Слой «Семьи»: тонкие линии от детей младше 12 лет к матери. */
  private readonly familyG = new Graphics();
  private families = false;
  private readonly fx = new WeatherFx();
  private terrain: Sprite | null = null;
  private terrainSource: BufferImageSource | null = null;
  private glyphs: PlantGlyphs | null = null;
  private readonly glyphSprites: Array<{ sprite: Sprite; source: CanvasSource }> = [];
  private layers = new Map<OverlayKind, Layer>();
  private tokens = new Map<number, Token>();
  private seenGen = 0;
  private selected: number | null = null;

  private W = 1;
  private H = 1;
  private viewW = 1;
  private viewH = 1;
  private cam = { s: 1, x: 0, y: 0 };
  private autoFit = true;
  /** Что лежит поверх карты сверху: fit() кладёт карту так, чтобы оно её не закрывало. */
  private overlays: HTMLElement[] = [];
  /** Способы разложить легенды; первый — обычный. */
  private legendLayouts: LegendLayout[] = [];

  private lastFrameAt = 0;
  private dirty = true;
  private raf = 0;
  private lost = false;

  private drag: { id: number; x: number; y: number; camX: number; camY: number; moved: boolean } | null = null;
  private mouse: { x: number; y: number } | null = null;
  private pickRadius: number | null = null;
  /** Выбор только клетки суши (например, для нового агента). */
  private pickLandOnly = false;
  /** Где вода в этот день: больше 0 — вода (и подо льдом). */
  private water: Uint8Array | null = null;
  private tooltipEl: HTMLElement;
  private lastLoopAt = 0;
  private glyphPaintAt = 0;
  private hoveredCell: { x: number; y: number } | null = null;

  constructor(host: HTMLElement, tooltipEl: HTMLElement, cb: MapCallbacks) {
    this.host = host;
    this.cb = cb;
    this.tooltipEl = tooltipEl;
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
      antialias: true,
      background: 0x0e1216,
      powerPreference: 'high-performance',
      skipExtensionImports: true,
    });
    this.renderer = renderer;
    const canvas = renderer.canvas;
    canvas.classList.add('map-canvas');
    this.host.appendChild(canvas);

    this.ground.addChild(this.glyphLayer);
    this.world.addChild(this.ground, this.overlayLayer, this.preview);
    this.preview.visible = false;
    this.stage.addChild(this.world, this.fx.root, this.familyG, this.diseaseG, this.tokenLayer);
    // Ребёнок на руках — поверх того, кто его несёт.
    this.tokenLayer.sortableChildren = true;

    canvas.addEventListener('webglcontextlost', () => {
      this.lost = true;
      this.cb.contextLost();
    });
    canvas.addEventListener('webglcontextrestored', () => {
      this.lost = false;
      this.dirty = true;
      this.cb.contextRestored();
    });

    this.bindInput(canvas);
    new ResizeObserver(() => this.resize()).observe(this.host);
    this.watchDpr();
    this.loop();
  }

  // ---- мир и слои ----

  setWorldSize(width: number, height: number): void {
    this.W = Math.max(1, width);
    this.H = Math.max(1, height);
    if (this.autoFit) this.fit();
  }

  /** Земля: непрозрачная RGBA W×H. Тот же массив можно передавать снова после перерисовки. */
  setGround(rgba: Uint8Array, width: number, height: number): void {
    const sizeChanged = width !== this.W || height !== this.H;
    this.setWorldSize(width, height);
    if (this.terrain && this.terrainSource && !sizeChanged && this.terrainSource.width === width) {
      this.terrainSource.resource = rgba;
      this.terrainSource.update();
    } else {
      const source = makeSource(rgba, width, height, false);
      const tex = new Texture({ source });
      if (this.terrain) {
        this.terrain.texture.destroy(true);
        this.terrain.texture = tex;
      } else {
        this.terrain = new Sprite(tex);
        this.ground.addChildAt(this.terrain, 0);
      }
      this.terrainSource = source;
    }
    this.dirty = true;
  }

  /** Значки растений: куски текстур, которые рисует PlantGlyphs. */
  setGlyphs(glyphs: PlantGlyphs): void {
    for (const g of this.glyphSprites) g.sprite.destroy({ texture: true, textureSource: true });
    this.glyphSprites.length = 0;
    this.glyphs = glyphs;
    for (const t of glyphs.tiles) {
      // Без mipmap: куски обновляются часто, а значки видны только вблизи (уменьшение не больше чем вдвое).
      const source = new CanvasSource({ resource: t.canvas, scaleMode: 'linear' });
      const sprite = new Sprite(new Texture({ source }));
      sprite.position.set(t.x0, t.y0);
      sprite.scale.set(1 / GLYPH_PX);
      this.glyphLayer.addChild(sprite);
      this.glyphSprites.push({ sprite, source });
    }
    this.updateGlyphAlpha();
    this.dirty = true;
  }

  /** Значки видны только при приближении: издали растения — оттенок клеток. */
  private updateGlyphAlpha(): void {
    const k = Math.max(0, Math.min(1, (this.cam.s - GLYPHS_FROM) / (GLYPHS_FULL - GLYPHS_FROM)));
    this.glyphLayer.alpha = k;
    this.glyphLayer.visible = k > 0 && this.glyphSprites.length > 0;
    if (!this.glyphs) return;
    // Куски за краем экрана не рисуются вовсе.
    this.glyphs.tiles.forEach((t, i) => {
      const g = this.glyphSprites[i];
      if (g) g.sprite.visible = this.tileOnScreen(t);
    });
  }

  /** Кусок значков хотя бы краем на экране. */
  private readonly tileOnScreen = (t: GlyphTile): boolean => {
    const { x, y, s } = this.cam;
    const left = x + (t.x0 - 1) * s;
    const top = y + (t.y0 - 1) * s;
    const right = x + (t.x0 + t.w + 1) * s;
    const bottom = y + (t.y0 + t.h + 1) * s;
    return right > 0 && bottom > 0 && left < this.viewW && top < this.viewH;
  };

  get glyphsVisible(): boolean {
    return this.glyphLayer.visible;
  }

  /** Свет кадра (0..1000) и погода: земля темнеет ночью, частицы дождя и снега. */
  setSky(light: number, look: WeatherLook): void {
    const tint = lightTint(light, look.kind);
    if (this.ground.tint !== tint) {
      this.ground.tint = tint;
      this.dirty = true;
    }
    this.fx.set(look);
  }

  /** rgba — RGBA с умноженной альфой, W×H. Тот же массив можно передавать снова. */
  setOverlay(kind: OverlayKind, rgba: Uint8Array): void {
    let layer = this.layers.get(kind);
    if (!layer || layer.source.width !== this.W || layer.source.height !== this.H) {
      if (layer) {
        layer.sprite.destroy({ texture: true, textureSource: true });
      }
      const source = makeSource(rgba, this.W, this.H, true);
      const sprite = new Sprite(new Texture({ source }));
      layer = { sprite, source };
      this.layers.set(kind, layer);
      const rank = OVERLAY_ORDER.indexOf(kind);
      let at = 0;
      for (const k of OVERLAY_ORDER.slice(0, rank)) {
        const l = this.layers.get(k);
        if (l) at = Math.max(at, this.overlayLayer.getChildIndex(l.sprite) + 1);
      }
      this.overlayLayer.addChildAt(sprite, at);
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

  /** Слой «Семьи»: линии от детей к матери. */
  setFamilies(on: boolean): void {
    this.families = on;
    if (!on) this.familyG.clear();
    this.dirty = true;
  }

  private drawFamilies(): void {
    const g = this.familyG;
    g.clear();
    for (const t of this.tokens.values()) {
      const m = t.data.mother;
      if (m === null || !t.root.visible) continue;
      const mt = this.tokens.get(m);
      if (!mt || !mt.root.visible) continue;
      const dx = mt.sx - t.sx;
      const dy = mt.sy - t.sy;
      const len = Math.hypot(dx, dy);
      const gap0 = t.sr + 2;
      const gap1 = mt.sr + 2;
      if (len < gap0 + gap1 + 3) continue;
      const ux = dx / len;
      const uy = dy / len;
      const x0 = t.sx + ux * gap0;
      const y0 = t.sy + uy * gap0;
      const x1 = mt.sx - ux * gap1;
      const y1 = mt.sy - uy * gap1;
      g.moveTo(x0, y0).lineTo(x1, y1).stroke({ width: 3, color: MARK_INK, alpha: 0.3, cap: 'round' });
      g.moveTo(x0, y0).lineTo(x1, y1).stroke({ width: 1.3, color: FAMILY_COLOUR, alpha: 0.7, cap: 'round' });
      g.circle(x1, y1, 1.8).fill({ color: FAMILY_COLOUR, alpha: 0.85 });
    }
  }

  /** Слой «Болезни»; null — выключен. */
  setDisease(d: DiseaseDraw | null): void {
    this.disease = d;
    if (!d) this.diseaseG.clear();
    this.dirty = true;
  }

  private drawDisease(): void {
    const g = this.diseaseG;
    g.clear();
    const d = this.disease;
    if (!d) return;
    const s = this.cam.s;
    const rTok = this.tokenRadiusPx();
    const pos = (id: number, fallback: { x: number; y: number }): { x: number; y: number; token: boolean } => {
      const t = this.tokens.get(id);
      if (t && t.root.visible) return { x: t.sx, y: t.sy, token: true };
      return { x: this.cam.x + (fallback.x + 0.5) * s, y: this.cam.y + (fallback.y + 0.5) * s, token: false };
    };
    // Кто кого заразил: тонкая линия цвета болезни со стрелкой у заразившегося.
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
      g.moveTo(x0, y0).lineTo(x1, y1).stroke({ width: 3.5, color: MARK_INK, alpha: 0.35, cap: 'round' });
      g.moveTo(x0, y0).lineTo(x1, y1).stroke({ width: 1.6, color: l.colour, alpha: 0.85, cap: 'round' });
      const ah = 7;
      g.poly([x1, y1, x1 - ux * ah - uy * ah * 0.55, y1 - uy * ah + ux * ah * 0.55, x1 - ux * ah + uy * ah * 0.55, y1 - uy * ah - ux * ah * 0.55]).fill({
        color: l.colour,
        alpha: 0.95,
      });
      if (!b.token) g.circle(b.x, b.y, 3).fill({ color: 0x8a939e, alpha: 0.9 });
    }
    for (const t of this.tokens.values()) {
      if (!t.root.visible) continue;
      const x = t.sx;
      const y = t.sy;
      const ring = t.sr + 4.5;
      if (d.infectious.has(t.id)) {
        // Кому он может передать болезнь: соседние клетки.
        // Обрезаем по краю карты: за краем соседей нет.
        const half = Math.max(1.5 * s, ring + 3);
        const zx0 = Math.max(x - half, this.cam.x);
        const zy0 = Math.max(y - half, this.cam.y);
        const zx1 = Math.min(x + half, this.cam.x + this.W * s);
        const zy1 = Math.min(y + half, this.cam.y + this.H * s);
        if (zx1 > zx0 && zy1 > zy0) {
          g.rect(zx0, zy0, zx1 - zx0, zy1 - zy0)
            .fill({ color: SICK_COLOUR, alpha: 0.14 })
            .stroke({ width: 1.5, color: SICK_COLOUR, alpha: 0.7, alignment: 1 });
        }
        g.circle(x, y, ring).stroke({ width: 4.5, color: MARK_INK, alpha: 0.55 });
        g.circle(x, y, ring).stroke({ width: 2.5, color: SICK_COLOUR, alpha: 1 });
      } else if (d.incubating.has(t.id)) {
        // Скрытый период: пунктирное кольцо.
        const n = 8;
        for (let k = 0; k < n; k++) {
          const a0 = (k / n) * Math.PI * 2;
          const a1 = a0 + (Math.PI * 2) / n / 1.8;
          g.moveTo(x + Math.cos(a0) * ring, y + Math.sin(a0) * ring)
            .arc(x, y, ring, a0, a1)
            .stroke({ width: 4, color: MARK_INK, alpha: 0.5, cap: 'round' });
          g.moveTo(x + Math.cos(a0) * ring, y + Math.sin(a0) * ring)
            .arc(x, y, ring, a0, a1)
            .stroke({ width: 2, color: SICK_COLOUR, alpha: 1, cap: 'round' });
        }
      }
    }
  }

  // ---- агенты ----

  /** Живые кадры: плавно двигаем от прошлого положения к новому. */
  updateAgents(agents: MapAgent[], snap: boolean): void {
    const now = performance.now();
    const interval = this.lastFrameAt ? Math.min(MAX_LERP_MS, now - this.lastFrameAt) : 0;
    this.lastFrameAt = now;
    const gen = ++this.seenGen;
    for (const a of agents) {
      let t = this.tokens.get(a.id);
      if (t && t.male !== a.male) {
        // Пол пришёл другим (в повторе до первого кадра): жетон заново.
        t.root.destroy({ children: true });
        this.tokens.delete(a.id);
        t = undefined;
      }
      if (!t) {
        t = this.createToken(a);
      }
      t.seen = gen;
      const jump = Math.hypot(a.x - t.toX, a.y - t.toY);
      if (snap || jump > 2 || interval <= 0) {
        t.fromX = t.toX = t.curX = a.x;
        t.fromY = t.toY = t.curY = a.y;
        t.dur = 0;
      } else if (a.x !== t.toX || a.y !== t.toY) {
        t.fromX = t.curX;
        t.fromY = t.curY;
        t.toX = a.x;
        t.toY = a.y;
        t.start = now;
        t.dur = interval;
      }
      this.applyLook(t, a);
    }
    for (const [id, t] of this.tokens) {
      if (t.seen !== gen) {
        t.root.destroy({ children: true });
        this.tokens.delete(id);
      }
    }
    this.dirty = true;
  }

  private createToken(a: MapAgent): Token {
    const root = new Container();
    const male = a.male;
    const halo = new Graphics(male ? shapes.haloSq : shapes.halo);
    const danger = new Graphics(male ? shapes.dangerSq : shapes.danger);
    const body = new Container();
    const fill = new Graphics(male ? shapes.fillSq : shapes.fill);
    const ring = new Graphics(male ? shapes.ringSq : shapes.ring);
    const z = new Graphics(shapes.z);
    const sick = new Graphics(shapes.pill);
    const hurt = new Graphics(shapes.bandage);
    const pregnant = new Graphics(shapes.pregnant);
    body.addChild(fill, ring);
    root.addChild(halo, danger, body, hurt, sick, pregnant, z);
    this.tokenLayer.addChild(root);
    const t: Token = {
      id: a.id,
      root,
      halo,
      danger,
      body,
      ring,
      z,
      sick,
      hurt,
      pregnant,
      male,
      sx: 0,
      sy: 0,
      sr: 0,
      data: a,
      fromX: a.x,
      fromY: a.y,
      toX: a.x,
      toY: a.y,
      curX: a.x,
      curY: a.y,
      start: 0,
      dur: 0,
      seen: 0,
    };
    this.tokens.set(a.id, t);
    return t;
  }

  private applyLook(t: Token, a: MapAgent): void {
    t.data = a;
    t.ring.tint = NEED_COLOURS[a.need ?? 'none'];
    t.body.alpha = a.asleep ? 0.7 : 1;
    t.z.visible = a.asleep;
    t.sick.visible = (a.marks & MARK_SICK) !== 0;
    t.hurt.visible = (a.marks & MARK_INJURED) !== 0;
    t.danger.visible = a.lowHealth;
    t.halo.visible = this.selected === a.id;
    t.pregnant.visible = a.pregnant;
    t.root.visible = !a.hidden;
    t.root.zIndex = a.carriedBy !== null ? 1 : 0;
  }

  setSelected(id: number | null): void {
    this.selected = id;
    for (const t of this.tokens.values()) t.halo.visible = t.id === id;
    this.dirty = true;
  }

  /** Клетка, где агент показан сейчас (с учётом плавного движения). */
  agentCell(id: number): { x: number; y: number } | null {
    const t = this.tokens.get(id);
    return t ? { x: t.toX, y: t.toY } : null;
  }

  // ---- камера ----

  /**
   * fit() не прячет карту под тем, что лежит поверх неё сверху: слева
   * переключатели слоёв, справа кнопка, под ними легенды слоёв. Меняют
   * размер (или легенды появились, пропали) — подгоняем снова. Легенды можно
   * разложить по-разному (layouts): fit() пробует каждый способ и оставляет
   * тот, при котором карта крупнее (узкие легенды — карта рядом, короткие —
   * под ними).
   */
  avoid(row: HTMLElement, button: HTMLElement, legends: HTMLElement, layouts: LegendLayout[] = []): void {
    this.overlays = [row, button, legends];
    this.legendLayouts = layouts;
    const ro = new ResizeObserver(() => {
      if (this.autoFit) this.fit();
      else this.markLegends();
    });
    for (const e of this.overlays) ro.observe(e);
  }

  /**
   * Вся карта на виду и как можно крупнее. Рядом с панелями сверху или под
   * ними — где карта выйдет крупнее. Если и так она выходит мелкой (низкое
   * окно, много легенд), карта кладётся под строку переключателей, а легенды
   * лежат поверх неё: точкой карта не становится никогда.
   */
  fit(): void {
    // Trying legend layouts resets the panel's scroll; the reader keeps their place.
    const legendEl = this.overlays[2];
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
    if (!(p.s > 0)) {
      // Окно меньше отступов: хоть что-то видно.
      const s = Math.max(0.05, full);
      p = { s, x: (viewW - W * s) / 2, y: (viewH - H * s) / 2 };
    }
    this.cam.s = p.s;
    this.cam.x = p.x;
    this.cam.y = p.y;
    this.autoFit = true;
    this.applyCamera();
  }

  /**
   * Легенды ловят мышь, только когда их нужно прокручивать; иначе мышь достаётся
   * карте. Слои зовут это и сами, когда меняют строки легенд.
   */
  markLegends(): void {
    const el = this.overlays[2];
    if (el) el.classList.toggle('scrollable', !el.hidden && el.scrollHeight > el.clientHeight + 1);
  }

  /**
   * Лучшее место для карты при каждом способе разложить легенды; оставляет
   * способ, при котором карта крупнее, а при равной карте — тот, где легенды
   * видны целиком (или первый из равных).
   */
  private placeBesideLegends(line: Box[], legends: Box): Placement {
    const el = this.overlays[2];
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

  /**
   * Самое крупное место для карты, где её не закрывает ни одна из панелей.
   * Панели прижаты к верху, поэтому свободное место — это полосы от линии
   * (верх окна или низ какой-то панели) до низа окна между панелями, которые
   * опускаются ниже этой линии. В выбранной полосе карта ближе всего к центру.
   */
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

  /** Края панелей поверх карты в координатах карты, в порядке avoid(); null — панели не видно. */
  private overlayRects(): Array<Box | null> {
    return this.overlays.map((e) => this.rectOf(e));
  }

  private rectOf(e: HTMLElement): Box | null {
    const host = this.host.getBoundingClientRect();
    const r = e.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) return null;
    return { left: r.left - host.left, top: r.top - host.top, right: r.right - host.left, bottom: r.bottom - host.top };
  }

  private get fitScale(): number {
    return Math.min(this.viewW / this.W, this.viewH / this.H);
  }

  /** Ставит клетку в центр; если карта очень мелкая, немного приближает. */
  centerOn(x: number, y: number): void {
    const s = Math.max(this.cam.s, Math.min(this.fitScale * 2.5, 24));
    this.cam.s = s;
    this.cam.x = this.viewW / 2 - (x + 0.5) * s;
    this.cam.y = this.viewH / 2 - (y + 0.5) * s;
    this.autoFit = false;
    this.applyCamera();
  }

  private zoomAt(px: number, py: number, factor: number): void {
    const min = this.fitScale * 0.5;
    const max = 96;
    const s = Math.min(max, Math.max(min, this.cam.s * factor));
    const k = s / this.cam.s;
    this.cam.x = px - (px - this.cam.x) * k;
    this.cam.y = py - (py - this.cam.y) * k;
    this.cam.s = s;
    this.autoFit = false;
    this.applyCamera();
  }

  private applyCamera(): void {
    this.world.scale.set(this.cam.s);
    this.world.position.set(this.cam.x, this.cam.y);
    this.updateGlyphAlpha();
    this.updateFxBounds();
    this.dirty = true;
    this.updatePreview();
  }

  /** Частицы погоды — над видимой частью карты. */
  private updateFxBounds(): void {
    const x0 = Math.max(0, this.cam.x);
    const y0 = Math.max(0, this.cam.y);
    const x1 = Math.min(this.viewW, this.cam.x + this.W * this.cam.s);
    const y1 = Math.min(this.viewH, this.cam.y + this.H * this.cam.s);
    this.fx.setBounds(x0, y0, Math.max(1, x1 - x0), Math.max(1, y1 - y0));
  }

  private resize(): void {
    if (!this.renderer) return;
    const rect = this.host.getBoundingClientRect();
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));
    if (w === this.viewW && h === this.viewH) return;
    // Держим ту же точку мира в центре.
    const cx = (this.viewW / 2 - this.cam.x) / this.cam.s;
    const cy = (this.viewH / 2 - this.cam.y) / this.cam.s;
    this.viewW = w;
    this.viewH = h;
    this.renderer.resize(w, h);
    if (this.autoFit) {
      this.fit();
    } else {
      this.cam.x = w / 2 - cx * this.cam.s;
      this.cam.y = h / 2 - cy * this.cam.s;
      this.applyCamera();
    }
    this.renderNow();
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

  /** Где вода в этот день (глубина, дм; больше 0 — вода): для выбора клетки суши. */
  setWater(depth: Uint8Array): void {
    this.water = depth;
    this.updatePreview();
  }

  private isWater(x: number, y: number): boolean {
    return this.water !== null && (this.water[y * this.W + x] ?? 0) > 0;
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

  private screenToCell(px: number, py: number): { x: number; y: number } {
    return {
      x: Math.floor((px - this.cam.x) / this.cam.s),
      y: Math.floor((py - this.cam.y) / this.cam.s),
    };
  }

  private updatePreview(): void {
    const g = this.preview;
    g.clear();
    if (this.pickRadius === null || !this.mouse) {
      g.visible = false;
      this.dirty = true;
      return;
    }
    const c = this.screenToCell(this.mouse.x, this.mouse.y);
    const inside = c.x >= 0 && c.y >= 0 && c.x < this.W && c.y < this.H;
    const wet = inside && this.pickLandOnly && this.isWater(c.x, c.y);
    const ok = inside && !wet;
    const r = this.pickRadius;
    const line = 2 / this.cam.s;
    g.rect(c.x - r, c.y - r, 2 * r + 1, 2 * r + 1)
      .fill({ color: ok ? 0xffffff : 0xff4040, alpha: 0.18 })
      .stroke({ width: line, color: ok ? 0xffffff : 0xff4040, alpha: 0.95, alignment: 1 });
    g.rect(c.x, c.y, 1, 1).stroke({ width: line, color: 0x000000, alpha: 0.7, alignment: 0 });
    g.visible = true;
    this.dirty = true;
    const text = !inside ? 'за краем карты' : wet ? `(${c.x}, ${c.y}) — вода, нужна суша` : `(${c.x}, ${c.y})`;
    this.showTooltipText(text, this.mouse.x, this.mouse.y);
  }

  // ---- мышь ----

  private bindInput(canvas: HTMLCanvasElement): void {
    canvas.addEventListener(
      'wheel',
      (e) => {
        e.preventDefault();
        const p = this.local(e);
        const delta = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
        this.zoomAt(p.x, p.y, Math.exp(-delta * 0.0015));
      },
      { passive: false },
    );
    canvas.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      const p = this.local(e);
      this.drag = { id: e.pointerId, x: p.x, y: p.y, camX: this.cam.x, camY: this.cam.y, moved: false };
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
          this.cam.x = d.camX + dx;
          this.cam.y = d.camY + dy;
          this.autoFit = false;
          this.applyCamera();
          return;
        }
      }
      if (this.pickRadius !== null) {
        this.updatePreview();
      } else {
        this.hover(p.x, p.y);
      }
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
        const c = this.screenToCell(p.x, p.y);
        const inside = c.x >= 0 && c.y >= 0 && c.x < this.W && c.y < this.H;
        // На воду не ставим: подсказка у курсора уже говорит почему.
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
  }

  private local(e: MouseEvent): { x: number; y: number } {
    const r = this.host.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  private tokenRadiusPx(): number {
    return Math.max(MIN_TOKEN_PX, 0.4 * this.cam.s);
  }

  private hitTest(px: number, py: number): number | null {
    let best: number | null = null;
    let bestD = Infinity;
    for (const t of this.tokens.values()) {
      if (!t.root.visible) continue;
      // Маленький жетон ловит мышь не хуже взрослого: радиус — не меньше обычного.
      const r = Math.max(t.sr, this.tokenRadiusPx() * 0.75) + 4;
      const d = Math.hypot(px - t.sx, py - t.sy);
      // Ребёнок на руках лежит поверх: при равной близости — он.
      const score = d - (t.data.carriedBy !== null ? 2 : 0);
      if (d <= r && score < bestD) {
        bestD = score;
        best = t.id;
      }
    }
    return best;
  }

  private hover(px: number, py: number): void {
    const id = this.hitTest(px, py);
    this.host.classList.toggle('over-agent', id !== null);
    const c = this.screenToCell(px, py);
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

  /** Клетка под мышью (данные о ней поменялись — обновить подпись). */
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

  /** Обновить подсказку под мышью (данные агента поменялись). */
  refreshTooltip(): void {
    if (!this.mouse || this.drag?.moved || this.pickRadius !== null) return;
    this.hover(this.mouse.x, this.mouse.y);
  }

  // ---- рисование ----

  private loop = (): void => {
    this.raf = requestAnimationFrame(this.loop);
    if (!this.renderer || this.lost) return;
    const now = performance.now();
    const dt = this.lastLoopAt ? now - this.lastLoopAt : 16;
    this.lastLoopAt = now;
    let animating = this.fx.update(dt);
    // Значки растений: не чаще одного видимого куска за GLYPH_GAP_MS — загрузка куска
    // в видеокарту заметна, а значки меняются медленно.
    if (this.glyphs && this.glyphLayer.visible && now - this.glyphPaintAt >= GLYPH_GAP_MS) {
      const t = this.glyphs.paintOne(this.tileOnScreen);
      if (t) {
        this.glyphSprites[this.glyphs.tiles.indexOf(t)]?.source.update();
        this.glyphPaintAt = now;
        this.dirty = true;
      }
    }
    const s = this.cam.s;
    const scale = this.tokenRadiusPx() / R;
    const pulse = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(now / 180));
    for (const t of this.tokens.values()) {
      if (t.dur > 0) {
        const k = Math.min(1, (now - t.start) / t.dur);
        const e = k * (2 - k);
        t.curX = t.fromX + (t.toX - t.fromX) * e;
        t.curY = t.fromY + (t.toY - t.fromY) * e;
        if (k >= 1) t.dur = 0;
        else animating = true;
      } else {
        t.curX = t.toX;
        t.curY = t.toY;
      }
      const k = scale * sizeScale(t.data.size);
      t.sx = this.cam.x + (t.curX + 0.5) * s;
      t.sy = this.cam.y + (t.curY + 0.5) * s;
      t.sr = R * k;
      t.root.scale.set(k);
      if (t.danger.visible && t.root.visible) {
        t.danger.alpha = pulse;
        animating = true;
      }
    }
    // Ребёнок на руках — у края жетона того, кто несёт (после того, как тот встал на место).
    for (const t of this.tokens.values()) {
      const by = t.data.carriedBy;
      const c = by !== null ? this.tokens.get(by) : undefined;
      if (c && c.root.visible) {
        const kc = c.sr / R;
        t.sx = c.sx + CARRY_DX * kc;
        t.sy = c.sy + CARRY_DY * kc;
      }
      t.root.position.set(t.sx, t.sy);
    }
    if (!this.dirty && !animating) return;
    this.dirty = false;
    if (this.families) this.drawFamilies();
    if (this.disease) this.drawDisease();
    this.renderer.render(this.stage);
  };

  private renderNow(): void {
    if (!this.renderer || this.lost) return;
    this.dirty = true;
  }

  destroy(): void {
    cancelAnimationFrame(this.raf);
    this.renderer?.destroy();
  }
}
