// Вид издали: когда на клетку остаётся меньше восьми пикселей, рисунки уже не
// разглядеть, и сцена показывает обзорную картинку — те же цвета, рельеф,
// вода и пятна леса, по два пикселя на клетку, а агенты — яркими точками.

import { WATER_FROZEN, WATER_STAGNANT } from '../api';
import { BufferImageSource, Container, Sprite, Texture } from 'pixi.js';
import { OVERVIEW_PX } from './camera';
import { DROP_S, Kind, STEEP_E, STEEP_FACE, STEEP_W, type Cells, type KindId } from './cells';
import { CLIFF_RAMP, ICE_RAMP, MURK_RAMP, PAL, WATER_RAMP, type GroundKind, type RGB } from './palette';
import { emptyRaster, type Raster } from './pixels';
import { step } from './tiles';

const KIND_NAME: Record<KindId, GroundKind> = { 0: 'meadow', 1: 'forest', 2: 'soil', 3: 'sand', 4: 'rock', 5: 'snow', 6: 'mud', 7: 'scree', 8: 'screeDark' };

function mix(a: RGB, b: RGB, k: number): RGB {
  return [Math.round(a[0] + (b[0] - a[0]) * k), Math.round(a[1] + (b[1] - a[1]) * k), Math.round(a[2] + (b[2] - a[2]) * k)];
}

export class Overview {
  readonly root = new Container();
  private readonly cells: Cells;
  private raster: Raster | null = null;
  private source: BufferImageSource | null = null;
  private sprite: Sprite | null = null;
  private readonly markerLayer = new Container();
  private readonly markers: Sprite[] = [];
  private markerTex: Texture | null = null;

  constructor(cells: Cells) {
    this.cells = cells;
    this.root.addChild(this.markerLayer);
  }

  private tint = 0xffffff;

  /** Свет дня и ночи; запоминается: картинку могут пересобрать позже. */
  setTint(tint: number): void {
    this.tint = tint;
    if (this.sprite) this.sprite.tint = tint;
  }

  /** Картинка мира (по два пикселя на клетку): её же показывает мини-карта. */
  get picture(): Raster | null {
    return this.raster;
  }

  /** Пересобирает картинку мира (время года, вода, снег). */
  rebuild(): void {
    const cells = this.cells;
    if (!cells.skin || !cells.terrain) return;
    const w = cells.width * OVERVIEW_PX;
    const h = cells.height * OVERVIEW_PX;
    if (!this.raster || this.raster.w !== w || this.raster.h !== h) {
      this.raster = emptyRaster(w, h);
      this.source?.destroy();
      this.sprite?.destroy();
      this.source = new BufferImageSource({
        resource: this.raster.rgba,
        width: w,
        height: h,
        format: 'rgba8unorm',
        alphaMode: 'no-premultiply-alpha',
        scaleMode: 'nearest',
        autoGenerateMipmaps: false,
        antialias: false,
      });
      this.sprite = new Sprite(new Texture({ source: this.source }));
      this.sprite.tint = this.tint;
      this.root.addChildAt(this.sprite, 0);
    }
    const dst = this.raster;
    const skin = cells.skin;
    for (let y = 0; y < cells.height; y++) {
      for (let x = 0; x < cells.width; x++) {
        const i = y * cells.width + x;
        const depth = cells.depthAt(i);
        const flags = cells.flagsAt(i);
        let c: RGB;
        let dark: RGB;
        // Скала посреди спуска: сплошной камень, без черты по краю.
        let rock = false;
        if (depth > 0) {
          const ramp = (flags & WATER_FROZEN) !== 0 ? ICE_RAMP : (flags & WATER_STAGNANT) !== 0 ? MURK_RAMP : WATER_RAMP;
          const k = Math.min(1, depth / 40);
          c = ramp[(k > 0.6 ? 0 : k > 0.25 ? 1 : 2) as 0 | 1 | 2];
          dark = ramp[0];
        } else {
          const kind = cells.kindAt(i);
          const ramp = skin.ground[KIND_NAME[kind]];
          const shade = kind === Kind.Scree || kind === Kind.ScreeDark ? 0 : cells.shadeAt(i);
          c = step(ramp, 1, shade);
          // Камень чем выше, тем светлее: вершину видно и издали.
          if (kind === Kind.Rock) c = mix(c, PAL['rock4'] as RGB, cells.liftAt(i) * 0.13);
          // Лес заметен крапинкой: один пиксель из четырёх темнее.
          dark = kind === Kind.Forest ? step(ramp, 0, shade) : c;
          const steep = cells.steepAt(i);
          rock = steep === STEEP_FACE || steep === STEEP_E || steep === STEEP_W;
          if (steep === STEEP_FACE) {
            c = CLIFF_RAMP[2];
            dark = CLIFF_RAMP[1];
          } else if (steep === STEEP_E) {
            c = CLIFF_RAMP[1];
            dark = CLIFF_RAMP[0];
          } else if (steep === STEEP_W) {
            c = CLIFF_RAMP[3];
            dark = CLIFF_RAMP[2];
          } else if ((cells.edgesAt(i) & DROP_S) !== 0) dark = PAL['ink2'] as RGB;
        }
        for (let py = 0; py < OVERVIEW_PX; py++) {
          for (let px = 0; px < OVERVIEW_PX; px++) {
            const spot = px === 1 && py === 1;
            const col = spot ? dark : c;
            const o = ((y * OVERVIEW_PX + py) * dst.w + x * OVERVIEW_PX + px) * 4;
            dst.rgba[o] = col[0];
            dst.rgba[o + 1] = col[1];
            dst.rgba[o + 2] = col[2];
            dst.rgba[o + 3] = 255;
          }
        }
        // Обрыв виден тёмной чертой по южному краю клетки (у стены — только по её верху).
        if (depth === 0 && !rock && (cells.edgesAt(i) & DROP_S) !== 0) {
          const ink = PAL['ink2'] as RGB;
          for (let px = 0; px < OVERVIEW_PX; px++) {
            const o = ((y * OVERVIEW_PX + OVERVIEW_PX - 1) * dst.w + x * OVERVIEW_PX + px) * 4;
            dst.rgba[o] = ink[0];
            dst.rgba[o + 1] = ink[1];
            dst.rgba[o + 2] = ink[2];
          }
        }
      }
    }
    this.source?.update();
  }

  /** Точки агентов поверх картинки. */
  setAgents(each: (fn: (id: number, x: number, y: number, colour: number, hidden: boolean) => void) => void): void {
    if (!this.markerTex) this.markerTex = makeMarker();
    let n = 0;
    each((_id, x, y, colour, hidden) => {
      if (hidden) return;
      let s = this.markers[n];
      if (!s) {
        s = new Sprite(this.markerTex ?? Texture.WHITE);
        s.anchor.set(0.5, 0.5);
        this.markerLayer.addChild(s);
        this.markers[n] = s;
      }
      s.visible = true;
      s.tint = colour;
      s.position.set(Math.round((x + 0.5) * OVERVIEW_PX), Math.round((y + 0.5) * OVERVIEW_PX));
      n++;
    });
    for (let i = n; i < this.markers.length; i++) {
      const s = this.markers[i];
      if (s) s.visible = false;
    }
  }

  hideAgents(): void {
    for (const s of this.markers) s.visible = false;
  }
}

/** Точка агента: светлая середина в тёмной рамке, 4×4. */
function makeMarker(): Texture {
  const r = emptyRaster(4, 4);
  const ink = PAL['ink'] as RGB;
  for (let y = 0; y < 4; y++) {
    for (let x = 0; x < 4; x++) {
      const inner = x >= 1 && x <= 2 && y >= 1 && y <= 2;
      const c = inner ? ([255, 255, 255] as RGB) : ink;
      const o = (y * 4 + x) * 4;
      r.rgba[o] = c[0];
      r.rgba[o + 1] = c[1];
      r.rgba[o + 2] = c[2];
      r.rgba[o + 3] = inner ? 255 : 210;
    }
  }
  const source = new BufferImageSource({
    resource: r.rgba,
    width: 4,
    height: 4,
    format: 'rgba8unorm',
    alphaMode: 'no-premultiply-alpha',
    scaleMode: 'nearest',
    autoGenerateMipmaps: false,
    antialias: false,
  });
  return new Texture({ source });
}
