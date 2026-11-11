// Выпечка земли кусками: каждый кусок 16×16 клеток (256×256 пикселей рисунка)
// — одна текстура. В неё попадает всё, что не движется: земля с переходами,
// вода и берег, обрывы и ступени склона, тени под деревьями. Перепекается
// только тот кусок, где что-то изменилось, и не больше одного за кадр.

import { WATER_FROZEN, WATER_SNOW, WATER_STAGNANT } from '../api';
import { BufferImageSource, Container, Sprite, Texture } from 'pixi.js';
import { TILE_SETS, type GroundTile, type TileSetName } from './art-ground';
import { Cells, CELL, DROP_E, DROP_N, DROP_S, DROP_W, Kind, KIND_RANK, STEP_E, STEP_S, STEP_W, type KindId } from './cells';
import { ICE_RAMP, MURK_RAMP, PAL, WATER_RAMP, type GroundKind, type Ramp, type RGB } from './palette';
import { bayer, emptyRaster, hash2, type Raster } from './pixels';
import { flowerFor, paintTile, step, tileColours, tilePixel, type TileColours } from './tiles';

/** Клеток в куске по стороне. */
export const CHUNK = 16;
const CHUNK_PX = CHUNK * CELL;
/** Насколько широка размытая полоса между ступенями света (доля ступени). */
const BLEND = 0.09;
/** Глубина, с которой вода уже «глубокая» по цвету, дм. */
const DEEP_DM = 40;

const KIND_NAME: Record<KindId, GroundKind> = {
  0: 'meadow',
  1: 'forest',
  2: 'soil',
  3: 'sand',
  4: 'rock',
  5: 'snow',
  6: 'mud',
};
const KIND_SET: Record<KindId, TileSetName> = { 0: 'grass', 1: 'grass', 2: 'soil', 3: 'sand', 4: 'rock', 5: 'snow', 6: 'mud' };

interface Chunk {
  cx: number;
  cy: number;
  sprite: Sprite;
  source: BufferImageSource;
  raster: Raster;
  dirty: boolean;
}

function mix(a: RGB, b: RGB, k: number): RGB {
  return [Math.round(a[0] + (b[0] - a[0]) * k), Math.round(a[1] + (b[1] - a[1]) * k), Math.round(a[2] + (b[2] - a[2]) * k)];
}

export class Chunks {
  readonly root = new Container();
  private readonly cells: Cells;
  private list: Chunk[] = [];
  private cols = 0;
  private rows = 0;

  constructor(cells: Cells) {
    this.cells = cells;
  }

  /** Создаёт куски под размер мира (или пересоздаёт, если он сменился). */
  rebuild(): void {
    for (const c of this.list) c.sprite.destroy({ texture: true, textureSource: true });
    this.list = [];
    this.root.removeChildren();
    this.cols = Math.ceil(this.cells.width / CHUNK);
    this.rows = Math.ceil(this.cells.height / CHUNK);
    for (let cy = 0; cy < this.rows; cy++) {
      for (let cx = 0; cx < this.cols; cx++) {
        const raster = emptyRaster(CHUNK_PX, CHUNK_PX);
        const source = new BufferImageSource({
          resource: raster.rgba,
          width: CHUNK_PX,
          height: CHUNK_PX,
          format: 'rgba8unorm',
          alphaMode: 'no-premultiply-alpha',
          scaleMode: 'nearest',
          autoGenerateMipmaps: false,
          antialias: false,
        });
        const sprite = new Sprite(new Texture({ source }));
        sprite.position.set(cx * CHUNK_PX, cy * CHUNK_PX);
        this.root.addChild(sprite);
        this.list.push({ cx, cy, sprite, source, raster, dirty: true });
      }
    }
  }

  markAll(): void {
    for (const c of this.list) c.dirty = true;
  }

  /** Клетка изменилась: её кусок и соседние (обрыв и тень заходят за край). */
  markCell(i: number): void {
    const x = i % this.cells.width;
    const y = Math.floor(i / this.cells.width);
    for (const dy of [-1, 0, 1]) {
      for (const dx of [-1, 0, 1]) {
        const cx = Math.floor((x + dx) / CHUNK);
        const cy = Math.floor((y + dy) / CHUNK);
        if (cx < 0 || cy < 0 || cx >= this.cols || cy >= this.rows) continue;
        const c = this.list[cy * this.cols + cx];
        if (c) c.dirty = true;
      }
    }
  }

  get dirtyCount(): number {
    return this.list.reduce((n, c) => n + (c.dirty ? 1 : 0), 0);
  }

  /** Показывает только куски, попавшие в окно. */
  cull(x0: number, y0: number, x1: number, y1: number): void {
    for (const c of this.list) {
      c.sprite.visible = c.cx * CHUNK <= x1 && (c.cx + 1) * CHUNK >= x0 && c.cy * CHUNK <= y1 && (c.cy + 1) * CHUNK >= y0;
    }
  }

  /** Печёт один кусок, который виден; true — что-то испекли. */
  bakeOne(visible: (cx: number, cy: number) => boolean): boolean {
    let pick: Chunk | null = null;
    for (const c of this.list) {
      if (!c.dirty) continue;
      if (!visible(c.cx, c.cy)) continue;
      pick = c;
      break;
    }
    if (!pick) return false;
    this.bake(pick);
    return true;
  }

  /** Печёт все куски сразу (при первой загрузке мир должен появиться целиком). */
  bakeAll(limit = Infinity): number {
    let n = 0;
    for (const c of this.list) {
      if (!c.dirty || n >= limit) continue;
      this.bake(c);
      n++;
    }
    return n;
  }

  private bake(c: Chunk): void {
    const cells = this.cells;
    if (!cells.skin || !cells.terrain) return;
    const x0 = c.cx * CHUNK;
    const y0 = c.cy * CHUNK;
    const dst = c.raster;
    // 1. Земля и вода.
    for (let y = y0; y < y0 + CHUNK; y++) {
      if (y >= cells.height) break;
      for (let x = x0; x < x0 + CHUNK; x++) {
        if (x >= cells.width) break;
        const i = y * cells.width + x;
        const ox = (x - x0) * CELL;
        const oy = (y - y0) * CELL;
        if (cells.depthAt(i) > 0) this.paintWater(dst, ox, oy, i, x, y);
        else this.paintLand(dst, ox, oy, i, x, y);
      }
    }
    // 2. Обрывы и ступени (рисуются и на соседние клетки, поэтому с запасом).
    for (let y = y0 - 1; y <= y0 + CHUNK; y++) {
      for (let x = x0 - 1; x <= x0 + CHUNK; x++) {
        if (x < 0 || y < 0 || x >= cells.width || y >= cells.height) continue;
        this.paintEdges(dst, (x - x0) * CELL, (y - y0) * CELL, y * cells.width + x, x, y);
      }
    }
    // 3. Тени под высокими вещами.
    for (let y = y0 - 1; y <= y0 + CHUNK; y++) {
      for (let x = x0 - 1; x <= x0 + CHUNK; x++) {
        if (x < 0 || y < 0 || x >= cells.width || y >= cells.height) continue;
        this.paintShadow(dst, (x - x0) * CELL, (y - y0) * CELL, y * cells.width + x);
      }
    }
    c.source.update();
    c.dirty = false;
  }

  // ---- земля ----

  private tileOf(kind: KindId, x: number, y: number): GroundTile {
    const set = TILE_SETS[KIND_SET[kind]];
    return set[hash2(x, y, 1) % set.length] ?? (set[0] as GroundTile);
  }

  private coloursAt(kind: KindId, shift: number, x: number, y: number): TileColours {
    const skin = this.cells.skin;
    if (!skin) throw new Error('нет красок времени года');
    const ramp = skin.ground[KIND_NAME[kind]];
    const flower = kind === Kind.Meadow ? flowerFor(hash2(x, y, 2), skin) : null;
    return tileColours(ramp, shift, flower);
  }

  private coloursOf(kind: KindId, i: number, x: number, y: number): TileColours {
    return this.coloursAt(kind, this.cells.shadeAt(i), x, y);
  }

  /** Свет в углу клетки: среднее четырёх клеток, которые в нём сходятся. */
  private corner(x: number, y: number): number {
    const c = this.cells;
    return (c.shadeSoftAt(x - 1, y - 1) + c.shadeSoftAt(x, y - 1) + c.shadeSoftAt(x - 1, y) + c.shadeSoftAt(x, y)) / 4;
  }

  private paintLand(dst: Raster, ox: number, oy: number, i: number, x: number, y: number): void {
    const cells = this.cells;
    const kind = cells.kindAt(i);
    const tile = this.tileOf(kind, x, y);
    // Свет по склону: в углах клетки своё значение, внутри — переход,
    // разложенный упорядоченным размыванием. Иначе каждая клетка была бы
    // ровным прямоугольником своего света и склон выглядел бы клетчатым.
    const c00 = this.corner(x, y);
    const c10 = this.corner(x + 1, y);
    const c01 = this.corner(x, y + 1);
    const c11 = this.corner(x + 1, y + 1);
    const cache: Array<TileColours | null> = [null, null, null, null];
    const colourFor = (shift: number): TileColours => {
      const k = shift < -2 ? 0 : shift > 1 ? 3 : shift + 2;
      let c = cache[k];
      if (!c) {
        c = this.coloursAt(kind, k - 2, x, y);
        cache[k] = c;
      }
      return c;
    };
    const lo = Math.min(c00, c10, c01, c11);
    const hi = Math.max(c00, c10, c01, c11);
    if (hi - lo < 0.06) {
      paintTile(dst, ox, oy, tile, colourFor(Math.round(c00)));
    } else {
      for (let py = 0; py < CELL; py++) {
        const v = (py + 0.5) / CELL;
        for (let px = 0; px < CELL; px++) {
          const u = (px + 0.5) / CELL;
          const s = (c00 * (1 - u) + c10 * u) * (1 - v) + (c01 * (1 - u) + c11 * u) * v;
          // Ступень света держится ровным цветом, и только у самой границы
          // ступени перемешивается с соседней: так склон читается рельефом,
          // а не рябью по всему полю.
          const base = Math.floor(s);
          const frac = s - base;
          const q = frac < 0.5 - BLEND ? 0 : frac > 0.5 + BLEND ? 1 : (frac - 0.5 + BLEND) / (2 * BLEND);
          const shift = base + ((bayer(px + ox, py + oy) + 0.5) / 16 < q ? 1 : 0);
          put(dst, ox + px, oy + py, tilePixel(tile, x * CELL + px, y * CELL + py, colourFor(shift)));
        }
      }
    }
    // Мягкий стык с соседней землёй: размывание на четыре пикселя.
    const rank = KIND_RANK[kind];
    const own = colourFor(Math.round((c00 + c11) / 2)).base;
    const sides: Array<{ d: 0 | 1 | 2 | 3; tile: GroundTile; col: TileColours }> = [];
    const dirs: Array<[0 | 1 | 2 | 3, number, number]> = [
      [0, 0, -1],
      [1, 1, 0],
      [2, 0, 1],
      [3, -1, 0],
    ];
    for (const [d, dx, dy] of dirs) {
      const nx = x + dx;
      const ny = y + dy;
      if (nx < 0 || ny < 0 || nx >= cells.width || ny >= cells.height) continue;
      const j = ny * cells.width + nx;
      if (cells.depthAt(j) > 0) continue;
      const nk = cells.kindAt(j);
      if (nk === kind || KIND_RANK[nk] <= rank) continue;
      const col = this.coloursOf(nk, j, nx, ny);
      // Если земли почти одного цвета, стык не нужен: от него остаётся только
      // пунктир по границе клеток, будто поле расчерчено.
      const diff = Math.abs(col.base[0] - own[0]) + Math.abs(col.base[1] - own[1]) + Math.abs(col.base[2] - own[2]);
      if (diff < 24) continue;
      sides.push({ d, tile: this.tileOf(nk, nx, ny), col });
    }
    if (sides.length === 0) return;
    for (let py = 0; py < CELL; py++) {
      for (let px = 0; px < CELL; px++) {
        if (px > 3 && px < 12 && py > 3 && py < 12) continue;
        // Край гуляет на пару пикселей, иначе стык виден пунктирной линейкой.
        const wobble = (hash2(x * CELL + px, y * CELL + py, 7) % 5) - 2;
        let best = 0;
        let from: { tile: GroundTile; col: TileColours } | null = null;
        for (const s of sides) {
          const dist = (s.d === 0 ? py : s.d === 1 ? CELL - 1 - px : s.d === 2 ? CELL - 1 - py : px) + wobble;
          if (dist > 3) continue;
          const w = 17 - Math.max(0, dist) * 6;
          if (w > best) {
            best = w;
            from = s;
          }
        }
        if (!from || bayer(px + ox, py + oy) >= best) continue;
        const c = tilePixel(from.tile, x * CELL + px, y * CELL + py, from.col);
        put(dst, ox + px, oy + py, c);
      }
    }
  }

  // ---- вода ----

  private paintWater(dst: Raster, ox: number, oy: number, i: number, x: number, y: number): void {
    const cells = this.cells;
    const d = cells.depthAt(i);
    const flags = cells.flagsAt(i);
    const frozen = (flags & WATER_FROZEN) !== 0;
    const stagnant = (flags & WATER_STAGNANT) !== 0;
    const ramp: Ramp = frozen ? ICE_RAMP : stagnant ? MURK_RAMP : WATER_RAMP;
    // Глубина в ступени лестницы: мель светлее, глубина темнее, между ними — размывание.
    const k = Math.min(1, d / DEEP_DM);
    const v = frozen ? 2.4 : 2 - 2 * Math.sqrt(k);
    const whole = Math.floor(v);
    const frac = v - whole;
    const snow = (flags & WATER_SNOW) !== 0;
    const snowRamp = cells.skin?.ground.snow;
    for (let py = 0; py < CELL; py++) {
      for (let px = 0; px < CELL; px++) {
        const b = bayer(ox + px, oy + py);
        let idx = whole + (b < frac * 16 ? 1 : 0);
        idx = Math.max(0, Math.min(3, idx));
        let c = ramp[idx as 0 | 1 | 2 | 3];
        // Рябь: редкие светлые и тёмные чёрточки, чтобы вода не была плоской.
        const h = hash2(x * CELL + px, y * CELL + py, 4);
        if (!frozen && (h & 127) === 0) c = ramp[Math.min(3, idx + 1) as 0 | 1 | 2 | 3];
        else if (!frozen && (h & 127) === 1) c = ramp[Math.max(0, idx - 1) as 0 | 1 | 2 | 3];
        if (frozen && snow && snowRamp && bayer(ox + px + 2, oy + py) < 9) c = snowRamp[2] as RGB;
        put(dst, ox + px, oy + py, c);
      }
    }
    if (frozen) {
      // Трещины во льду.
      const h = hash2(x, y, 6);
      const cx = 2 + (h % 10);
      for (let t = 0; t < 10; t++) {
        const px = Math.min(15, cx + t);
        const py = Math.min(15, 3 + ((h >>> 4) % 9) + ((t * 7) % 3));
        put(dst, ox + px, oy + py, ICE_RAMP[0]);
      }
    }
    // Берег: у суши светлая кромка, а дальше в воду — тень берега.
    for (const [dx, dy, side] of [
      [0, -1, 0],
      [1, 0, 1],
      [0, 1, 2],
      [-1, 0, 3],
    ] as const) {
      const nx = x + dx;
      const ny = y + dy;
      if (nx < 0 || ny < 0 || nx >= cells.width || ny >= cells.height) continue;
      if (cells.depthAt(ny * cells.width + nx) > 0) continue;
      const foam = frozen ? ICE_RAMP[3] : stagnant ? MURK_RAMP[3] : (PAL['foam'] as RGB);
      const dark = ramp[0];
      for (let t = 0; t < CELL; t++) {
        const [px0, py0] = side === 0 ? [t, 0] : side === 1 ? [CELL - 1, t] : side === 2 ? [t, CELL - 1] : [0, t];
        const [px1, py1] = side === 0 ? [t, 1] : side === 1 ? [CELL - 2, t] : side === 2 ? [t, CELL - 2] : [1, t];
        put(dst, ox + px0, oy + py0, foam);
        if (bayer(ox + px1, oy + py1) < 7) put(dst, ox + px1, oy + py1, mix(foam, dark, 0.55));
      }
    }
  }

  // ---- обрывы, ступени, тени ----

  private paintEdges(dst: Raster, ox: number, oy: number, i: number, x: number, y: number): void {
    const cells = this.cells;
    const skin = cells.skin;
    if (!skin) return;
    const bits = cells.edgesAt(i);
    if (bits === 0) return;
    const rock = skin.ground.rock;
    const own = skin.ground[KIND_NAME[cells.kindAt(i)]];
    const lip = step(own, 3, cells.shadeAt(i));
    const darkRim = mix(step(own, 0, cells.shadeAt(i)), PAL['ink'] as RGB, 0.35);

    if ((bits & DROP_S) !== 0) {
      // Скала смотрит на юг: лицо рисуется на нижней (южной) клетке.
      const drop = cells.dropAt(i);
      const hh = Math.max(5, Math.min(13, 5 + Math.round((drop - 30) / 14)));
      for (let px = 0; px < CELL; px++) {
        const s = hash2(x * CELL + px, 0, 7);
        for (let yy = 0; yy < hh; yy++) {
          let c: RGB;
          if (yy === 0) c = rock[3] as RGB;
          else if (yy >= hh - 1) c = mix(rock[0] as RGB, PAL['ink'] as RGB, 0.45);
          else {
            const tone = (s >>> (yy & 7)) & 3;
            c = rock[(tone === 0 ? 0 : tone === 3 ? 2 : 1) as 0 | 1 | 2] as RGB;
          }
          put(dst, ox + px, oy + CELL + yy, c);
        }
        // Тень от скалы на землю под ней.
        for (let yy = hh; yy < hh + 2; yy++) {
          const px2 = ox + px;
          const py2 = oy + CELL + yy;
          if (bayer(px2, py2) < (yy === hh ? 11 : 5)) darken(dst, px2, py2, 0.72);
        }
        // Светлая кромка травы на верхней клетке.
        put(dst, ox + px, oy + CELL - 1, lip);
      }
    } else if ((bits & STEP_S) !== 0) {
      // Невысокая ступень: светлая кромка сверху и лёгкая тень под ней.
      for (let px = 0; px < CELL; px++) {
        if (bayer(ox + px, oy + CELL - 1) < 12) put(dst, ox + px, oy + CELL - 1, lip);
        if (bayer(ox + px, oy + CELL) < 6) put(dst, ox + px, oy + CELL, darkRim);
      }
    }

    for (const [bit, stepBit, dx] of [
      [DROP_E, STEP_E, 1],
      [DROP_W, STEP_W, -1],
    ] as const) {
      if ((bits & bit) !== 0) {
        // Каменный край на нижней клетке сбоку.
        for (let yy = 0; yy < CELL; yy++) {
          for (let t = 0; t < 3; t++) {
            const px = dx > 0 ? CELL + t : -1 - t;
            const s = hash2(y * CELL + yy, t, 8);
            const c = t === 0 ? mix(rock[0] as RGB, PAL['ink'] as RGB, 0.3) : rock[((s & 3) === 0 ? 2 : 1) as 1 | 2];
            put(dst, ox + px, oy + yy, c as RGB);
          }
        }
      } else if ((bits & stepBit) !== 0) {
        for (let yy = 0; yy < CELL; yy++) {
          const px = dx > 0 ? CELL - 1 : 0;
          if (bayer(ox + px, oy + yy) < 12) put(dst, ox + px, oy + yy, lip);
        }
      }
    }

    if ((bits & DROP_N) !== 0) {
      // Северный сосед ниже: у его южного края ложится тень уступа.
      for (let px = 0; px < CELL; px++) {
        for (let t = 1; t <= 2; t++) {
          const py = oy - t;
          if (bayer(ox + px, py) < (t === 1 ? 12 : 6)) darken(dst, ox + px, py, 0.7);
        }
      }
    }
  }

  private paintShadow(dst: Raster, ox: number, oy: number, i: number): void {
    const id = this.cells.tall[i] ?? 0;
    if (id === 0) return;
    const kind = this.cells.tallKinds[id - 1];
    if (!kind || kind.shadow <= 0) return;
    // На снегу тень светлее: на белом поле она иначе выглядит грязным пятном.
    const k = this.cells.kindAt(i) === Kind.Snow ? 0.88 : 0.74;
    const rx = kind.shadow / 2 + 1;
    const ry = Math.max(2, kind.shadow / 4);
    const cx = ox + 8;
    const cy = oy + 13;
    for (let yy = -Math.ceil(ry); yy <= Math.ceil(ry); yy++) {
      for (let xx = -Math.ceil(rx); xx <= Math.ceil(rx); xx++) {
        const t = 1 - ((xx / rx) * (xx / rx) + (yy / ry) * (yy / ry));
        if (t <= 0) continue;
        const px = cx + xx + 1;
        const py = cy + yy + 1;
        if (bayer(px, py) < t * 19) darken(dst, px, py, k);
      }
    }
  }
}

function put(dst: Raster, x: number, y: number, c: RGB): void {
  if (x < 0 || y < 0 || x >= dst.w || y >= dst.h) return;
  const o = (y * dst.w + x) * 4;
  dst.rgba[o] = c[0];
  dst.rgba[o + 1] = c[1];
  dst.rgba[o + 2] = c[2];
  dst.rgba[o + 3] = 255;
}

/** Затемняет пиксель (тень под кроной или скалой): темнее и чуть синее. */
function darken(dst: Raster, x: number, y: number, k: number): void {
  if (x < 0 || y < 0 || x >= dst.w || y >= dst.h) return;
  const o = (y * dst.w + x) * 4;
  const shade = PAL['shade'] as RGB;
  dst.rgba[o] = Math.round((dst.rgba[o] ?? 0) * k * 0.92 + shade[0] * 0.08);
  dst.rgba[o + 1] = Math.round((dst.rgba[o + 1] ?? 0) * k * 0.92 + shade[1] * 0.08);
  dst.rgba[o + 2] = Math.round((dst.rgba[o + 2] ?? 0) * k * 0.92 + shade[2] * 0.08);
  dst.rgba[o + 3] = 255;
}
