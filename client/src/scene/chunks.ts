// Выпечка земли кусками: каждый кусок 16×16 клеток (256×256 пикселей рисунка)
// — одна текстура. В неё попадает всё, что не движется: земля с переходами,
// вода и берег, обрывы и ступени склона, валуны, тени под деревьями.
// Перепекается только тот кусок, где что-то изменилось.
//
// Границы между видами земли, берега и глубины не идут по краям клеток:
// каждый пиксель смотрит на четыре ближайшие клетки и берёт то, чего вокруг
// больше. Так лестница из квадратов превращается в скруглённую линию.

import { WATER_FROZEN, WATER_SNOW, WATER_STAGNANT } from '../api';
import { BufferImageSource, Container, Sprite, Texture } from 'pixi.js';
import { BOULDERS, OUTCROP, TILE_SETS, type GroundTile, type TileSetName } from './art-ground';
import {
  Cells,
  CELL,
  DROP_E,
  DROP_N,
  DROP_S,
  DROP_W,
  FALL_DROP_DM,
  Kind,
  STEEP_FACE,
  LEVEL_DM,
  clump,
  spotOf,
  type KindId,
} from './cells';
import { CLIFF_RAMP, ICE_RAMP, MURK_RAMP, PAL, WATER_RAMP, type GroundKind, type Ramp, type RGB } from './palette';
import { bayer, emptyRaster, fogRaster, hash2, type Raster } from './pixels';
import { flowerFor, tileColours, tilePixel, type TileColours } from './tiles';

/** Клеток в куске по стороне. */
export const CHUNK = 16;
const CHUNK_PX = CHUNK * CELL;
/** Сетка клеток куска с запасом в одну клетку вокруг. */
const G = CHUNK + 2;
/** Насколько широка размытая полоса между ступенями света (доля ступени). */
const BLEND = 0.09;
/** Глубина, с которой вода уже «глубокая» по цвету, дм. */
const DEEP_DM = 40;
/** Толщина слоёв породы по строкам: номер слоя и «верхняя строка слоя». */
const STRATA_ROWS = [2, 3, 4, 3, 2, 4, 3, 3];
const STRATA_BAND: number[] = [];
const STRATA_TOP: boolean[] = [];
STRATA_ROWS.forEach((rows, band) => {
  for (let r = 0; r < rows; r++) {
    STRATA_BAND.push(band);
    STRATA_TOP.push(r === 0);
  }
});
const STRATA_SPAN = STRATA_BAND.length;
/** Ключ клетки-котловины в сетке видов земли. */
const BASIN = 255;
/** Запас вокруг куска для ступеней склона, пикселей: тень ступени заходит за край. */
const LEDGE_M = 3;
const LEDGE_SIDE = CHUNK_PX + 2 * LEDGE_M;
/** «Здесь ступеней нет»: вода, дно, скала, обрыв. */
const NO_LEVEL = -32768;
/** Уступы каменистого склона идут чаще ступеней луга; их номера — со сдвигом, чтобы не путались. */
const SLOPE_LEVEL_DM = 45;
const SLOPE_BASE = 8192;
/** `ledgeOk` клетки узкого уступа: кромки уступов кусками, земля своя. */
const LEDGE_NARROW = 3;
/** Грань уступа: освещённая, теневая, тёмная черта у подножия. */
const FACE_LIT = 1;
const FACE_SHADE = 2;
const FACE_FOOT = 3;

const KIND_NAME: Record<KindId, GroundKind> = {
  0: 'meadow',
  1: 'forest',
  2: 'soil',
  3: 'sand',
  4: 'rock',
  5: 'snow',
  6: 'mud',
  7: 'scree',
  8: 'screeDark',
};
const KIND_SET: Record<KindId, TileSetName> = { 0: 'grass', 1: 'grass', 2: 'soil', 3: 'sand', 4: 'rock', 5: 'snow', 6: 'mud', 7: 'scree', 8: 'screeR' };

interface Chunk {
  cx: number;
  cy: number;
  sprite: Sprite;
  source: BufferImageSource;
  raster: Raster;
  dirty: boolean;
  /** Картинка хоть раз испечена: пока нет, кусок пуст и печётся в первую очередь. */
  baked: boolean;
  /** Испечён заново, но в видеопамять ещё не отдан (ждёт общей смены, см. `flushHeld`). */
  held: boolean;
  /**
   * Картинка старше той, что сейчас на экране (кусок был за краем окна, пока
   * земля менялась). Такой кусок, въехав в окно, печётся сразу и сразу
   * показывается: ждать общей смены ему незачем, он и так не совпадает с соседями.
   */
  behind: boolean;
  /** В последней выпечке есть прозрачные точки (неоткрытые блоки или тающий край тумана). */
  fog: boolean;
  /** То же — у картинки, которая сейчас в видеопамяти (у придержанного куска она старая). */
  fogShown: boolean;
}

/** Выпечка одного куска по шагам: между шагами можно отдать кадр браузеру. */
interface Job {
  c: Chunk;
  steps: Generator<undefined, void, undefined>;
}

/** Сколько кусков земли держать в памяти: 128 × 262 КБ ≈ 34 МБ. */
export const TILE_CAP = 128;
/** Ширина тающего края тумана, пикселей рисунка. */
const FOG_EDGE = 24;

/** Мировой номер куска выпечки одним числом. */
function tileKey(cx: number, cy: number): number {
  return (cy + 4194304) * 8388608 + (cx + 4194304);
}

/** Какой кусок печь: расстояние от середины окна (меньше — раньше); отрицательное — не печь. */
export type ChunkRank = (cx: number, cy: number) => number;

function mix(a: RGB, b: RGB, k: number): RGB {
  return [Math.round(a[0] + (b[0] - a[0]) * k), Math.round(a[1] + (b[1] - a[1]) * k), Math.round(a[2] + (b[2] - a[2]) * k)];
}

/** Берег и границы земли слегка гуляют: волна в долях клетки. */
function waveX(wx: number, wy: number): number {
  return Math.sin(wy * 0.37 + Math.sin(wx * 0.13) * 2.1) * 0.085;
}

function waveY(wx: number, wy: number): number {
  return Math.sin(wx * 0.31 + Math.sin(wy * 0.17) * 1.7) * 0.085;
}

/**
 * Край каменистого склона гуляет сильнее обычной границы земли: осыпь
 * заходит на соседнюю землю языками в несколько пикселей, и клеток по её
 * контуру не видно. Волна в долях клетки, прибавляется к обычной; больше
 * 0,4 клетки нельзя — соседняя клетка считает границу сама и должна сойтись.
 */
function slopeWaveX(wx: number, wy: number): number {
  return Math.sin(wy * 0.17 + Math.sin(wx * 0.07) * 2.3) * 0.29 + Math.sin(wy * 0.53 + wx * 0.11) * 0.1;
}

function slopeWaveY(wx: number, wy: number): number {
  return Math.sin(wx * 0.15 + Math.sin(wy * 0.09) * 1.9) * 0.29 + Math.sin(wx * 0.47 - wy * 0.13) * 0.1;
}

export class Chunks {
  readonly root = new Container();
  /**
   * Туман под землёй: по картинке на каждый кусок окна, сквозь который он виден
   * (куска нет, он ещё не испечён или в нём есть неоткрытое). Под целиком
   * открытым куском тумана нет: ту же точку окна не закрашивают дважды. Слой
   * лежит под `root` и, в отличие от него, не красится светом дня.
   */
  readonly fogRoot = new Container();
  private readonly fogSprites: Sprite[] = [];
  private fogTexture: Texture | null = null;
  /** Сколько картинок тумана сейчас показано (для проверок). */
  fogShown = 0;
  private readonly cells: Cells;
  /** Куски, у которых есть картинка, и они же по мировому номеру куска. */
  private list: Chunk[] = [];
  private readonly byKey = new Map<number, Chunk>();
  /** Картинки выброшенных кусков: их текстуры берёт следующий новый кусок. */
  private readonly spare: Chunk[] = [];
  /** Сколько кусков держать самое большее (видимых может оказаться больше — тогда столько, сколько видно). */
  cap = TILE_CAP;

  // Сетки одного куска (с запасом в клетку): считаются перед выпечкой.
  private readonly key = new Uint8Array(G * G);
  private readonly floor = new Uint8Array(G * G);
  private readonly wet = new Uint8Array(G * G);
  private readonly basin = new Uint8Array(G * G);
  private readonly depth = new Float32Array(G * G);
  private readonly stag = new Uint8Array(G * G);
  private readonly ice = new Uint8Array(G * G);
  private readonly snowy = new Uint8Array(G * G);
  private readonly corner = new Float32Array((G + 1) * (G + 1));
  /** Можно ли рисовать на клетке ступени склона (не вода, не скала, не обрыв). */
  private readonly ledgeOk = new Uint8Array(G * G);
  /** Номер ступени высоты в каждом пикселе куска (с запасом) и что на нём нарисовать. */
  private readonly level = new Int16Array(LEDGE_SIDE * LEDGE_SIDE);
  private readonly lip = new Uint8Array(LEDGE_SIDE * LEDGE_SIDE);
  private readonly dim = new Uint8Array(LEDGE_SIDE * LEDGE_SIDE);
  private readonly face = new Uint8Array(LEDGE_SIDE * LEDGE_SIDE);
  /** Пиксель лежит на узком уступе (там кромки рисуются камнем и кусками). */
  private readonly narrowPx = new Uint8Array(LEDGE_SIDE * LEDGE_SIDE);
  private gx0 = 0;
  private gy0 = 0;
  // Четыре клетки вокруг пикселя: номер левой верхней в сетке и доли.
  private a = 0;
  private u = 0;
  private v = 0;
  /** Цвета плитки по ключу «вид земли, свет, высота камня, цветок» (ключ меньше 2048). */
  private readonly colourCache: Array<TileColours | undefined> = new Array<TileColours | undefined>(2048).fill(undefined);
  private cacheSkin: unknown = null;
  /** Плитка клетки по её месту в мире: её спрашивает каждый пиксель у границ (кэш чистится, когда разрастается). */
  private readonly tileCache = new Map<number, GroundTile>();
  /** Для какого куска заполнены сетки. */
  private gridsOf: Chunk | null = null;
  /** Кусок, который сейчас перепекается по шагам (`bakeSome`). */
  private job: Job | null = null;
  /** Кусок за краем окна, который печётся по шагам заранее (`bakeAhead`). */
  private ahead: Job | null = null;

  constructor(cells: Cells) {
    this.cells = cells;
  }

  /** Выбрасывает все куски (сменился мир). */
  clear(): void {
    for (const c of [...this.list, ...this.spare]) c.sprite.destroy({ texture: true, textureSource: true });
    this.list = [];
    this.spare.length = 0;
    this.byKey.clear();
    this.root.removeChildren();
    this.job = null;
    this.ahead = null;
  }

  /** Кусок с мировым номером (cx, cy): заводится, когда впервые понадобился. */
  private make(cx: number, cy: number): Chunk {
    let c = this.spare.pop();
    if (c) {
      c.cx = cx;
      c.cy = cy;
      c.dirty = true;
      c.baked = false;
      c.held = false;
      c.behind = false;
      c.fog = true;
      c.fogShown = true;
    } else {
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
      this.root.addChild(sprite);
      c = { cx, cy, sprite, source, raster, dirty: true, baked: false, held: false, behind: false, fog: true, fogShown: true };
    }
    c.sprite.position.set(cx * CHUNK_PX, cy * CHUNK_PX);
    // Пока не испечён, кусок не показывается: под ним туман, а не чужая картинка.
    c.sprite.visible = false;
    this.list.push(c);
    this.byKey.set(tileKey(cx, cy), c);
    return c;
  }

  private drop(c: Chunk): void {
    const at = this.list.indexOf(c);
    if (at >= 0) this.list.splice(at, 1);
    this.byKey.delete(tileKey(c.cx, c.cy));
    c.sprite.visible = false;
    if (this.job?.c === c) this.job = null;
    if (this.ahead?.c === c) this.ahead = null;
    this.spare.push(c);
  }

  /** Сколько кусков с картинкой сейчас в памяти и сколько байт занимают их картинки (без копий в видеопамяти). */
  get memory(): { tiles: number; bytes: number } {
    const n = this.list.length + this.spare.length;
    return { tiles: n, bytes: n * CHUNK_PX * CHUNK_PX * 4 };
  }

  markAll(): void {
    for (const c of this.list) c.dirty = true;
    this.job = null;
    this.ahead = null;
  }

  /** Клетка изменилась: её кусок и соседние (обрыв и тень заходят за край). */
  markCell(i: number): void {
    const lx = i % this.cells.width;
    this.markAt(this.cells.ox + lx, this.cells.oy + (i - lx) / this.cells.width);
  }

  /** То же по месту в мире. */
  markAt(x: number, y: number): void {
    for (const dy of [-1, 0, 1]) {
      for (const dx of [-1, 0, 1]) {
        const c = this.byKey.get(tileKey(Math.floor((x + dx) / CHUNK), Math.floor((y + dy) / CHUNK)));
        if (!c) continue;
        c.dirty = true;
        // Начатая выпечка этого куска шла по прежним данным.
        if (this.job?.c === c) this.job = null;
        if (this.ahead?.c === c) this.ahead = null;
      }
    }
  }

  /** Прямоугольник участков мира изменился: его куски и те, куда заходят обрывы, тени и край тумана. */
  markRect(x0: number, y0: number, x1: number, y1: number): void {
    const cx0 = Math.floor((x0 - 2) / CHUNK);
    const cy0 = Math.floor((y0 - 2) / CHUNK);
    const cx1 = Math.floor((x1 + 1) / CHUNK);
    const cy1 = Math.floor((y1 + 3) / CHUNK);
    for (const c of this.list) {
      if (c.cx < cx0 || c.cx > cx1 || c.cy < cy0 || c.cy > cy1) continue;
      c.dirty = true;
      if (this.job?.c === c) this.job = null;
      if (this.ahead?.c === c) this.ahead = null;
    }
  }

  /** Кусок выпечки целиком (по его мировому номеру). */
  markTile(cx: number, cy: number): void {
    this.markAt(cx * CHUNK + 1, cy * CHUNK + 1);
  }

  /**
   * Новая картинка земли целиком на экране: куски, что ещё ждут выпечки (они
   * за краем окна), теперь старше экрана.
   */
  markBehind(): void {
    for (const c of this.list) c.behind = c.dirty && c.baked;
  }

  get dirtyCount(): number {
    return this.list.reduce((n, c) => n + (c.dirty ? 1 : 0), 0);
  }

  /**
   * Показывает куски, попавшие в прямоугольник участков мира: заводит те,
   * которых ещё нет (если их участки загружены и хоть что-то в них открыто),
   * и выбрасывает лишние — те, что ушли из окна данных, и самые дальние сверх
   * предела `cap`.
   */
  cull(x0: number, y0: number, x1: number, y1: number): void {
    const cells = this.cells;
    const cx0 = Math.floor(x0 / CHUNK);
    const cy0 = Math.floor(y0 / CHUNK);
    const cx1 = Math.floor(x1 / CHUNK);
    const cy1 = Math.floor(y1 / CHUNK);
    for (let cy = cy0; cy <= cy1; cy++) {
      for (let cx = cx0; cx <= cx1; cx++) {
        if (this.byKey.has(tileKey(cx, cy))) continue;
        if (cells.knownAt(cx * CHUNK, cy * CHUNK) && cells.tileSeen(cx * CHUNK, cy * CHUNK, CHUNK)) this.make(cx, cy);
      }
    }
    const midX = (cx0 + cx1) / 2;
    const midY = (cy0 + cy1) / 2;
    let over = this.list.length - Math.max(this.cap, (cx1 - cx0 + 3) * (cy1 - cy0 + 3));
    let far: Chunk[] | null = null;
    for (let k = this.list.length - 1; k >= 0; k--) {
      const c = this.list[k] as Chunk;
      const shown = c.cx >= cx0 && c.cx <= cx1 && c.cy >= cy0 && c.cy <= cy1;
      c.sprite.visible = shown && c.baked;
      // Данные куска ушли из окна (или его закрыл туман): картинку не из чего перепечь.
      if (!cells.knownAt(c.cx * CHUNK, c.cy * CHUNK) || !cells.tileSeen(c.cx * CHUNK, c.cy * CHUNK, CHUNK)) this.drop(c);
      else if (over > 0 && !shown) (far ??= []).push(c);
    }
    if (far && over > 0) {
      far.sort((a, b) => Math.abs(b.cx - midX) + Math.abs(b.cy - midY) - (Math.abs(a.cx - midX) + Math.abs(a.cy - midY)));
      for (const c of far) {
        if (over-- <= 0) break;
        this.drop(c);
      }
    }
  }

  /**
   * Сколько кусков ждут выпечки среди тех, что выбирает `rank`: `fresh` — ещё
   * пустые, `stale` — с картинкой, которая сейчас на экране, `behind` — с
   * картинкой старше экрана.
   */
  waiting(rank: ChunkRank): { fresh: number; stale: number; behind: number } {
    let fresh = 0;
    let stale = 0;
    let behind = 0;
    for (const c of this.list) {
      if (!c.dirty || rank(c.cx, c.cy) < 0) continue;
      if (!c.baked) fresh++;
      else if (c.behind) behind++;
      else stale++;
    }
    return { fresh, stale, behind };
  }

  /**
   * Печёт один кусок — ближайший к середине окна; true — что-то испекли.
   * `fresh` — брать только пустые куски (или только уже показанные).
   * `hold` — готовую картинку пока не отдавать в видеопамять: так вся видимая
   * земля меняется разом (`flushHeld`), а не шахматкой из старых и новых кусков.
   */
  bakeOne(rank: ChunkRank, fresh: boolean, hold = false): boolean {
    let pick: Chunk | null = null;
    let best = Infinity;
    for (const c of this.list) {
      if (!c.dirty || c.baked === fresh) continue;
      const r = rank(c.cx, c.cy);
      if (r < 0 || r >= best) continue;
      best = r;
      pick = c;
    }
    if (!pick) return false;
    this.bake(pick, hold);
    return true;
  }

  /**
   * Печёт один кусок, который нельзя заставлять ждать: пустой или с картинкой
   * старше экрана (см. `behind`). Показывается сразу. true — что-то испекли.
   */
  bakeUrgent(rank: ChunkRank): boolean {
    let pick: Chunk | null = null;
    let best = Infinity;
    for (const c of this.list) {
      if (!c.dirty || (c.baked && !c.behind)) continue;
      const r = rank(c.cx, c.cy);
      if (r < 0 || r >= best) continue;
      best = r;
      pick = c;
    }
    if (!pick) return false;
    this.bake(pick);
    return true;
  }

  /**
   * Перепекает показанные куски «в запас» по шагам, пока не наступит `until`
   * (performance.now()): кадр не ждёт целой выпечки куска. Начатый кусок
   * доделывается в следующих кадрах. Возвращает, сколько кусков допечено.
   */
  bakeSome(rank: ChunkRank, until: number): number {
    let done = 0;
    if (this.job && rank(this.job.c.cx, this.job.c.cy) < 0) this.job = null;
    while (performance.now() < until) {
      if (!this.job) {
        let pick: Chunk | null = null;
        let best = Infinity;
        for (const c of this.list) {
          if (!c.dirty || !c.baked) continue;
          const r = rank(c.cx, c.cy);
          if (r < 0 || r >= best) continue;
          best = r;
          pick = c;
        }
        if (!pick) break;
        this.job = { c: pick, steps: this.steps(pick) };
      }
      const job = this.job;
      if (!job.steps.next().done) continue;
      this.job = null;
      this.finish(job.c, true);
      done++;
    }
    return done;
  }

  /**
   * Печёт по шагам пустые куски, которых на экране ещё нет (кайма вокруг
   * вида), пока не наступит `until`: когда камера до них доедет, картинка уже
   * готова, и кадр не ждёт целой выпечки. `rank` — как у остальных: меньше —
   * раньше, отрицательное — не печь. Возвращает, сколько кусков допечено.
   */
  bakeAhead(rank: ChunkRank, until: number): number {
    let done = 0;
    if (this.ahead && (rank(this.ahead.c.cx, this.ahead.c.cy) < 0 || this.ahead.c.baked)) this.ahead = null;
    while (performance.now() < until) {
      if (!this.ahead) {
        let pick: Chunk | null = null;
        let best = Infinity;
        for (const c of this.list) {
          if (!c.dirty || c.baked) continue;
          const r = rank(c.cx, c.cy);
          if (r < 0 || r >= best) continue;
          best = r;
          pick = c;
        }
        if (!pick) break;
        this.ahead = { c: pick, steps: this.steps(pick) };
      }
      const job = this.ahead;
      if (!job.steps.next().done) continue;
      this.ahead = null;
      this.finish(job.c, false);
      // За краем окна картинка готова, но показывать её рано: это решает `cull`.
      done++;
    }
    return done;
  }

  /** Отдаёт в видеопамять всё, что было испечено «в запас»; возвращает число кусков. */
  flushHeld(): number {
    let n = 0;
    for (const c of this.list) {
      if (!c.held) continue;
      c.held = false;
      c.source.update();
      c.fogShown = c.fog;
      n++;
    }
    return n;
  }

  /**
   * Раскладывает туман под окном (прямоугольник участков мира): картинка тумана
   * кладётся только туда, где её видно, — где куска земли нет, он ещё не
   * показан или в его картинке (новой либо той, что пока на экране) есть
   * прозрачные точки. Рисунок тумана привязан к миру и сходится без швов.
   */
  layoutFog(rect: { x: number; y: number; w: number; h: number }): void {
    // Запас в участок: холст бывает на пиксель-другой шире окна.
    const cx0 = Math.floor((rect.x - 1) / CHUNK);
    const cy0 = Math.floor((rect.y - 1) / CHUNK);
    const cx1 = Math.floor((rect.x + rect.w + 1) / CHUNK);
    const cy1 = Math.floor((rect.y + rect.h + 1) / CHUNK);
    let n = 0;
    for (let cy = cy0; cy <= cy1; cy++) {
      for (let cx = cx0; cx <= cx1; cx++) {
        const c = this.byKey.get(tileKey(cx, cy));
        if (c && c.sprite.visible && !c.fog && !c.fogShown) continue;
        let s = this.fogSprites[n];
        if (!s) {
          this.fogTexture ??= new Texture({
            source: new BufferImageSource({
              resource: fogRaster(CHUNK_PX).rgba,
              width: CHUNK_PX,
              height: CHUNK_PX,
              format: 'rgba8unorm',
              alphaMode: 'no-premultiply-alpha',
              scaleMode: 'nearest',
              autoGenerateMipmaps: false,
              antialias: false,
            }),
          });
          s = new Sprite(this.fogTexture);
          this.fogSprites.push(s);
          this.fogRoot.addChild(s);
        }
        s.position.set(cx * CHUNK_PX, cy * CHUNK_PX);
        s.visible = true;
        n++;
      }
    }
    for (let i = n; i < this.fogSprites.length; i++) (this.fogSprites[i] as Sprite).visible = false;
    this.fogShown = n;
  }

  /** Есть ли куски, испечённые «в запас». */
  get holding(): boolean {
    return this.list.some((c) => c.held);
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

  private bake(c: Chunk, hold = false): void {
    // Целиком, без пауз. Если этот кусок пёкся по шагам — та выпечка больше не нужна.
    if (this.job?.c === c) this.job = null;
    if (this.ahead?.c === c) this.ahead = null;
    const steps = this.steps(c);
    while (!steps.next().done);
    this.finish(c, hold);
  }

  /** Кусок испечён: отдать картинку в видеопамять или придержать до общей смены. */
  private finish(c: Chunk, hold: boolean): void {
    c.dirty = false;
    c.behind = false;
    // Пустой кусок показываем сразу: ждать общей смены ему незачем.
    if (hold && c.baked) c.held = true;
    else {
      c.held = false;
      c.source.update();
      c.fogShown = c.fog;
      c.sprite.visible = true;
    }
    c.baked = true;
  }

  /**
   * Готовит сетки куска. Между шагами выпечки по частям мог испечься другой
   * кусок (сетки общие) — тогда их надо заполнить заново.
   */
  private prepare(c: Chunk): void {
    const cells = this.cells;
    if (this.cacheSkin !== cells.skin) {
      this.cacheSkin = cells.skin;
      this.colourCache.fill(undefined);
    }
    if (this.tileCache.size > 4096) this.tileCache.clear();
    this.fillGrids(c.cx * CHUNK, c.cy * CHUNK);
    this.gridsOf = c;
  }

  /** Выпечка куска по шагам (строка клеток, ступени склона, обрывы, валуны и тени). */
  private *steps(c: Chunk): Generator<undefined, void, undefined> {
    const cells = this.cells;
    const x0 = c.cx * CHUNK;
    const y0 = c.cy * CHUNK;
    if (!cells.skin || !cells.knownAt(x0, y0)) return;
    const dst = c.raster;
    this.prepare(c);
    // 1. Земля, вода и берег.
    for (let y = y0; y < y0 + CHUNK; y++) {
      if (this.gridsOf !== c) this.prepare(c);
      for (let x = x0; x < x0 + CHUNK; x++) {
        const gx = x - x0 + 1;
        const gy = y - y0 + 1;
        const ox = (x - x0) * CELL;
        const oy = (y - y0) * CELL;
        if (this.nearBasin(gx, gy)) this.paintShoreCell(dst, ox, oy, gx, gy, x, y);
        else this.paintLandCell(dst, ox, oy, gx, gy, x, y);
      }
      yield;
    }
    // 2. Ступени склона, потом обрывы (рисуются и на соседние клетки, поэтому
    // с запасом; стена может спускаться на две клетки к югу).
    if (this.gridsOf !== c) this.prepare(c);
    this.paintLedges(dst, x0, y0);
    yield;
    if (this.gridsOf !== c) this.prepare(c);
    for (let y = y0 - 3; y <= y0 + CHUNK; y++) {
      for (let x = x0 - 1; x <= x0 + CHUNK; x++) {
        if (!cells.knownAt(x, y)) continue;
        this.paintCliffs(dst, (x - x0) * CELL, (y - y0) * CELL, cells.idx(x, y), x, y);
      }
    }
    yield;
    if (this.gridsOf !== c) this.prepare(c);
    // 3. Валуны и тени под высокими вещами.
    for (let y = y0 - 2; y <= y0 + CHUNK; y++) {
      for (let x = x0 - 1; x <= x0 + CHUNK; x++) {
        if (!cells.knownAt(x, y)) continue;
        const i = cells.idx(x, y);
        this.paintBoulder(dst, (x - x0) * CELL, (y - y0) * CELL, i, x, y);
        this.paintShadow(dst, (x - x0) * CELL, (y - y0) * CELL, i, x, y);
      }
    }
    yield;
    if (this.gridsOf !== c) this.prepare(c);
    // 4. Туман над неоткрытым: там картинка прозрачна, сквозь неё виден туман под землёй (`layoutFog`).
    c.fog = this.paintFog(dst, x0, y0);
  }

  /**
   * Туман: участки неоткрытых блоков прозрачны, а край открытого тает в тумане
   * пиксельным размыванием на полтора участка вглубь открытого.
   */
  private paintFog(dst: Raster, x0: number, y0: number): boolean {
    const cells = this.cells;
    const rgba = dst.rgba;
    /** Хоть одна точка стала прозрачной. */
    let clear = false;
    for (let y = y0; y < y0 + CHUNK; y++) {
      for (let x = x0; x < x0 + CHUNK; x++) {
        const ox = (x - x0) * CELL;
        const oy = (y - y0) * CELL;
        if (!cells.seenAt(x, y)) {
          for (let py = 0; py < CELL; py++) rgba.fill(0, ((oy + py) * dst.w + ox) * 4, ((oy + py) * dst.w + ox + CELL) * 4);
          clear = true;
          continue;
        }
        // Какие из ближних участков (до двух в каждую сторону) закрыты.
        let any = false;
        for (let dy = -2; dy <= 2 && !any; dy++) for (let dx = -2; dx <= 2; dx++) if (!cells.seenAt(x + dx, y + dy)) any = true;
        if (!any) continue;
        const fog: Array<[number, number]> = [];
        for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) if ((dx !== 0 || dy !== 0) && !cells.seenAt(x + dx, y + dy)) fog.push([dx, dy]);
        for (let py = 0; py < CELL; py++) {
          for (let px = 0; px < CELL; px++) {
            // Расстояние от пикселя до ближайшего закрытого участка, в пикселях.
            let best = FOG_EDGE;
            for (const [dx, dy] of fog) {
              const ex = dx > 0 ? dx * CELL - px : dx < 0 ? px - (dx + 1) * CELL + 1 : 0;
              const ey = dy > 0 ? dy * CELL - py : dy < 0 ? py - (dy + 1) * CELL + 1 : 0;
              const d = Math.hypot(ex, ey);
              if (d < best) best = d;
            }
            if (best >= FOG_EDGE) continue;
            const t = 1 - best / FOG_EDGE;
            if (bayer(x * CELL + px, y * CELL + py) >= t * t * 17) continue;
            const o = ((oy + py) * dst.w + ox + px) * 4;
            rgba[o] = rgba[o + 1] = rgba[o + 2] = rgba[o + 3] = 0;
            clear = true;
          }
        }
      }
    }
    return clear;
  }

  // ---- сетки куска ----

  private fillGrids(x0: number, y0: number): void {
    const cells = this.cells;
    this.gx0 = x0 - 1;
    this.gy0 = y0 - 1;
    const W = cells.width;
    // Сетки — по месту в мире; за краем окна данных берётся его крайний участок.
    const X0 = cells.ox;
    const X1 = cells.ox + cells.width - 1;
    const Y0 = cells.oy;
    const Y1 = cells.oy + cells.height - 1;
    for (let gy = 0; gy < G; gy++) {
      const y = Math.min(Y1, Math.max(Y0, this.gy0 + gy));
      for (let gx = 0; gx < G; gx++) {
        const x = Math.min(X1, Math.max(X0, this.gx0 + gx));
        const i = cells.idx(x, y);
        const g = gy * G + gx;
        const d = cells.depthAt(i);
        const flags = cells.flagsAt(i);
        const basin = cells.basin[i] === 1 || d > 0;
        const kind = cells.kindAt(i);
        this.floor[g] = kind;
        this.basin[g] = basin ? 1 : 0;
        this.key[g] = basin ? BASIN : kind | ((kind === Kind.Rock ? cells.liftAt(i) : 0) << 4);
        this.wet[g] = d > 0 ? 1 : 0;
        this.depth[g] = d;
        this.stag[g] = d > 0 && (flags & WATER_STAGNANT) !== 0 ? 1 : 0;
        this.ice[g] = d > 0 && (flags & WATER_FROZEN) !== 0 ? 1 : 0;
        this.snowy[g] = (flags & WATER_SNOW) !== 0 ? 1 : 0;
        // Ступени склона — на обычной земле и на каменистом склоне (там это
        // уступы осыпи): не в воде и не на дне, не на стене и не у обрыва
        // (там рельеф показан стеной или гранью).
        const slope = cells.slopeAt(i);
        // На узком уступе — и наискосок от стены, и на две клетки вниз (стена
        // свисает ниже своей клетки): кромки у её подножия висели бы обломками.
        const wallAbove = (dx: number, dy: number): boolean => x + dx >= X0 && x + dx <= X1 && y - dy >= Y0 && (cells.edgesAt(i - dy * W + dx) & DROP_S) !== 0;
        const nearWall = (): boolean => {
          for (let dy = 1; dy <= 2; dy++) for (let dx = -1; dx <= 1; dx++) if (wallAbove(dx, dy)) return true;
          return false;
        };
        const underCliff = wallAbove(0, 1) || (slope && cells.narrowAt(i) && nearWall());
        const plain = slope ? (cells.edgesAt(i) & DROP_S) === 0 : cells.steepAt(i) === 0 && cells.edgesAt(i) === 0;
        this.ledgeOk[g] = !basin && plain && !underCliff ? (slope ? (cells.narrowAt(i) ? LEDGE_NARROW : 2) : 1) : 0;
      }
    }
    // Свет в углах клеток: среднее четырёх клеток, которые в углу сходятся.
    for (let gy = 0; gy <= G; gy++) {
      for (let gx = 0; gx <= G; gx++) {
        const x = this.gx0 + gx;
        const y = this.gy0 + gy;
        this.corner[gy * (G + 1) + gx] = (cells.shadeSoftAt(x - 1, y - 1) + cells.shadeSoftAt(x, y - 1) + cells.shadeSoftAt(x - 1, y) + cells.shadeSoftAt(x, y)) / 4;
      }
    }
  }

  /** Клетка у котловины (или сама котловина): её берег рисуется по пикселям. */
  private nearBasin(gx: number, gy: number): boolean {
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        if (this.basin[(gy + dy) * G + gx + dx]) return true;
      }
    }
    return false;
  }

  /** Клетка каменистого склона или рядом с ним: там граница земли гуляет сильнее. */
  private nearSlope(gx: number, gy: number): boolean {
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const kind = (this.key[(gy + dy) * G + gx + dx] ?? 0) & 15;
        if (kind === Kind.Scree || kind === Kind.ScreeDark) return true;
      }
    }
    return false;
  }

  /** Вокруг клетки есть другая земля: границу рисуем по пикселям. */
  private mixed(gx: number, gy: number): boolean {
    const own = this.key[gy * G + gx];
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        if (this.key[(gy + dy) * G + gx + dx] !== own) return true;
      }
    }
    return false;
  }

  /** Четыре клетки вокруг точки (fx, fy — место в клетке, 0…1). */
  private around(gx: number, gy: number, fx: number, fy: number): void {
    let u = fx - 0.5;
    let v = fy - 0.5;
    let ax = gx;
    let ay = gy;
    if (u < 0) {
      ax -= 1;
      u += 1;
    }
    if (v < 0) {
      ay -= 1;
      v += 1;
    }
    this.a = ay * G + ax;
    this.u = u;
    this.v = v;
  }

  /** Значение поля в точке, найденной `around`. */
  private field(g: Uint8Array | Float32Array): number {
    const { a, u, v } = this;
    return ((g[a] ?? 0) * (1 - u) + (g[a + 1] ?? 0) * u) * (1 - v) + ((g[a + G] ?? 0) * (1 - u) + (g[a + G + 1] ?? 0) * u) * v;
  }

  /** Доля котловины в точке (без запоминания `around`). */
  private basinF(gx: number, gy: number, fx: number, fy: number): number {
    const { a, u, v } = this;
    this.around(gx, gy, fx, fy);
    const f = this.field(this.basin);
    this.a = a;
    this.u = u;
    this.v = v;
    return f;
  }

  // ---- земля ----

  private tileOf(kind: KindId, x: number, y: number): GroundTile {
    const id = (kind << 24) | ((y & 4095) << 12) | (x & 4095);
    const had = this.tileCache.get(id);
    if (had) return had;
    const set = TILE_SETS[KIND_SET[kind]];
    let tile: GroundTile;
    if (kind === Kind.Mud) {
      // Глина трескается пятнами, а не сплошь: между ними дно гладкое.
      const cracked = clump(x, y, 67, 5) > 0.56;
      tile = set[(cracked ? 0 : 1) + 2 * (hash2(x, y, 1) & 1)] ?? (set[0] as GroundTile);
    } else tile = set[hash2(x, y, 1) % set.length] ?? (set[0] as GroundTile);
    this.tileCache.set(id, tile);
    return tile;
  }

  /** Цвета плитки: вид земли, ступень света, высота камня, цветок. */
  private colours(kind: KindId, shift: number, lift: number, flower: number): TileColours {
    const k = shift < -2 ? 0 : shift > 1 ? 3 : shift + 2;
    const id = kind | (k << 4) | (lift << 6) | (flower << 8);
    const had = this.colourCache[id];
    if (had) return had;
    const skin = this.cells.skin;
    if (!skin) throw new Error('no colours for the season');
    let ramp = skin.ground[KIND_NAME[kind]];
    if (lift > 0) {
      // Чем выше камень, тем он светлее: вершина заметна издали.
      const top = PAL['rock4'] as RGB;
      const m = lift * 0.13;
      ramp = [mix(ramp[0], top, m), mix(ramp[1], top, m), mix(ramp[2], top, m), mix(ramp[3], top, m * 0.6)];
    }
    const c = tileColours(ramp, k - 2, flower < 4 ? flowerFor(flower, skin) : null);
    this.colourCache[id] = c;
    return c;
  }

  private flowerOf(kind: number, x: number, y: number): number {
    return kind === Kind.Meadow && this.cells.skin?.flowers ? hash2(x, y, 2) & 3 : 4;
  }

  /** Свет склона в пикселе клетки: ступень со сдвигом у самой границы ступеней. */
  private shiftAt(gx: number, gy: number, px: number, py: number, wx: number, wy: number): number {
    const row = G + 1;
    const c00 = this.corner[gy * row + gx] ?? 0;
    const c10 = this.corner[gy * row + gx + 1] ?? 0;
    const c01 = this.corner[(gy + 1) * row + gx] ?? 0;
    const c11 = this.corner[(gy + 1) * row + gx + 1] ?? 0;
    const u = (px + 0.5) / CELL;
    const v = (py + 0.5) / CELL;
    const s = (c00 * (1 - u) + c10 * u) * (1 - v) + (c01 * (1 - u) + c11 * u) * v;
    // Ступень света держится ровным цветом, и только у самой границы ступени
    // перемешивается с соседней: так склон читается рельефом, а не рябью.
    const base = Math.floor(s);
    const frac = s - base;
    const q = frac < 0.5 - BLEND ? 0 : frac > 0.5 + BLEND ? 1 : (frac - 0.5 + BLEND) / (2 * BLEND);
    return base + ((bayer(wx, wy) + 0.5) / 16 < q ? 1 : 0);
  }

  /**
   * Цвет суши в пикселе: вид земли берётся по четырём клеткам вокруг (чего
   * больше — то и рисуем, у самой границы — вперемешку), свет — по склону.
   * Перед вызовом должен отработать `around`. null — суши вокруг нет.
   */
  private landPixel(gx: number, gy: number, px: number, py: number, wx: number, wy: number): RGB | null {
    const { a, u, v } = this;
    let k1 = -1;
    let w1 = 0;
    let c1 = 0;
    let cw1 = 0;
    let k2 = -1;
    let w2 = 0;
    let c2 = 0;
    let cw2 = 0;
    let k3 = -1;
    let w3 = 0;
    let c3 = 0;
    for (let n = 0; n < 4; n++) {
      const g = n === 0 ? a : n === 1 ? a + 1 : n === 2 ? a + G : a + G + 1;
      const key = this.key[g] ?? BASIN;
      if (key === BASIN) continue;
      const w = (n & 1 ? u : 1 - u) * (n & 2 ? v : 1 - v);
      if (key === k1 || k1 < 0) {
        k1 = key;
        w1 += w;
        if (w >= cw1) {
          cw1 = w;
          c1 = g;
        }
      } else if (key === k2 || k2 < 0) {
        k2 = key;
        w2 += w;
        if (w >= cw2) {
          cw2 = w;
          c2 = g;
        }
      } else {
        k3 = key;
        w3 += w;
        c3 = g;
      }
    }
    if (k1 < 0) return null;
    // Третий вид (редкость) побеждает, только если его больше всех.
    if (k3 >= 0 && w3 > w1 && w3 > w2) {
      k1 = k3;
      w1 = w3;
      c1 = c3;
      k2 = -1;
    }
    if (k2 >= 0) {
      if (w2 > w1) {
        [k1, k2] = [k2, k1];
        [w1, w2] = [w2, w1];
        [c1, c2] = [c2, c1];
      }
      // У самой границы — вперемешку, полосой в пару пикселей.
      const margin = w1 - w2;
      // У осыпи полоса шире: камни рассыпаны по траве, а не обрезаны по линии.
      const loose = (k1 & 15) >= Kind.Scree || (k2 & 15) >= Kind.Scree;
      const band = loose ? 0.34 : 0.16;
      if (margin < band && bayer(wx, wy) < ((band - margin) / (2 * band)) * 16) {
        k1 = k2;
        c1 = c2;
      }
    }
    const kind = (k1 & 15) as KindId;
    const sx = this.gx0 + (c1 % G);
    const sy = this.gy0 + Math.floor(c1 / G);
    const shift = kind === Kind.Scree || kind === Kind.ScreeDark ? 0 : this.shiftAt(gx, gy, px, py, wx, wy);
    return tilePixel(this.tileOf(kind, sx, sy), wx, wy, this.colours(kind, shift, k1 >> 4, this.flowerOf(kind, sx, sy)));
  }

  /** Клетка суши вдали от воды. */
  private paintLandCell(dst: Raster, ox: number, oy: number, gx: number, gy: number, x: number, y: number): void {
    const g = gy * G + gx;
    const mixed = this.mixed(gx, gy);
    const key = this.key[g] ?? 0;
    const kind = (key & 15) as KindId;
    const tile = this.tileOf(kind, x, y);
    const flower = this.flowerOf(kind, x, y);
    const flat = kind === Kind.Scree || kind === Kind.ScreeDark;
    const loose = mixed && this.nearSlope(gx, gy);
    for (let py = 0; py < CELL; py++) {
      for (let px = 0; px < CELL; px++) {
        const wx = x * CELL + px;
        const wy = y * CELL + py;
        let c: RGB | null = null;
        if (mixed) {
          let fx = (px + 0.5) / CELL + waveX(wx, wy);
          let fy = (py + 0.5) / CELL + waveY(wx, wy);
          if (loose) {
            fx += slopeWaveX(wx, wy);
            fy += slopeWaveY(wx, wy);
          }
          this.around(gx, gy, fx, fy);
          c = this.landPixel(gx, gy, px, py, wx, wy);
        }
        if (!c) c = tilePixel(tile, wx, wy, this.colours(kind, flat ? 0 : this.shiftAt(gx, gy, px, py, wx, wy), key >> 4, flower));
        put(dst, ox + px, oy + py, c);
      }
    }
  }

  // ---- вода и берег ----

  /** Дно котловины в пикселе: растрескавшаяся глина или снег. */
  private bedPixel(gx: number, gy: number, px: number, py: number, wx: number, wy: number): RGB {
    const { a, u, v } = this;
    // Ближайшая сухая клетка котловины.
    let best = -1;
    let bestW = -1;
    for (let n = 0; n < 4; n++) {
      const g = n === 0 ? a : n === 1 ? a + 1 : n === 2 ? a + G : a + G + 1;
      if (!this.basin[g] || this.wet[g]) continue;
      const w = (n & 1 ? u : 1 - u) * (n & 2 ? v : 1 - v);
      if (w > bestW) {
        bestW = w;
        best = g;
      }
    }
    const g = best >= 0 ? best : gy * G + gx;
    const kind = best >= 0 && this.floor[g] === Kind.Snow ? Kind.Snow : Kind.Mud;
    const sx = this.gx0 + (g % G);
    const sy = this.gy0 + Math.floor(g / G);
    return tilePixel(this.tileOf(kind, sx, sy), wx, wy, this.colours(kind, this.shiftAt(gx, gy, px, py, wx, wy), 0, 4));
  }

  /** Цвет воды в пикселе; `fw` — доля воды вокруг (0,5 — самая кромка). */
  private waterPixel(gx: number, gy: number, fx: number, fy: number, wx: number, wy: number, fw: number): RGB {
    const { a, u, v } = this;
    // Что это за вода: стоячая, лёд — по мокрым клеткам вокруг.
    let stag = 0;
    let ice = 0;
    let snow = 0;
    for (let n = 0; n < 4; n++) {
      const g = n === 0 ? a : n === 1 ? a + 1 : n === 2 ? a + G : a + G + 1;
      if (!this.wet[g]) continue;
      const w = (n & 1 ? u : 1 - u) * (n & 2 ? v : 1 - v);
      stag += w * (this.stag[g] ?? 0);
      ice += w * (this.ice[g] ?? 0);
      snow += w * (this.snowy[g] ?? 0);
    }
    stag /= fw;
    ice /= fw;
    snow /= fw;
    const frozen = ice > 0.5;
    // Между проточной и стоячей водой — полоса вперемешку в несколько пикселей.
    const murky = stag > 0.72 || (stag > 0.28 && (bayer(wx, wy) + 0.5) / 16 < (stag - 0.28) / 0.44);
    const ramp: Ramp = frozen ? ICE_RAMP : murky ? MURK_RAMP : WATER_RAMP;
    const d = this.field(this.depth);
    let idx: number;
    if (frozen) {
      idx = 2;
      if ((hash2(Math.floor(wx / 3), wy, 4) & 31) === 0) idx = 3;
    } else {
      // Глубина — тремя ровными полосами; между полосами узкая кромка вперемешку.
      const band = (depth: number): number => 2 - 2 * Math.sqrt(Math.min(1, depth / DEEP_DM));
      const val = band(d);
      this.around(gx, gy, fx + 1 / CELL, fy + 1 / CELL);
      const next = band(this.field(this.depth));
      this.a = a;
      this.u = u;
      this.v = v;
      const blend = Math.min(0.12, Math.max(0.004, Math.abs(next - val) * 1.4));
      const base = Math.floor(val);
      const frac = val - base;
      const q = frac < 0.5 - blend ? 0 : frac > 0.5 + blend ? 1 : (frac - 0.5 + blend) / (2 * blend);
      idx = base + ((bayer(wx, wy) + 0.5) / 16 < q ? 1 : 0);
      // Рябь: редкие светлые и тёмные чёрточки, чтобы вода не была плоской.
      const h = hash2(Math.floor(wx / 3), wy, 4) & 63;
      if (h === 0) idx += 1;
      else if (h === 1) idx -= 1;
    }
    idx = Math.max(0, Math.min(3, idx));
    let c = ramp[idx as 0 | 1 | 2 | 3];
    const snowRamp = this.cells.skin?.ground.snow;
    if (frozen && snow > 0.5 && snowRamp && bayer(wx + 2, wy) < 9) c = snowRamp[2] as RGB;
    // Кромка: у берега светлая линия, за ней — полоса посветлее вперемешку.
    const edge = (fw - 0.5) * CELL;
    if (edge < 1.3) {
      c = frozen ? ICE_RAMP[3] : murky ? MURK_RAMP[3] : (PAL['foam'] as RGB);
    } else if (edge < 2.8 && bayer(wx, wy) < 7) {
      const foam = frozen ? ICE_RAMP[3] : murky ? MURK_RAMP[3] : (PAL['foam'] as RGB);
      c = mix(foam, ramp[0], 0.55);
    }
    return c;
  }

  /** Клетка у котловины: берег, вода, дно — всё по пикселям. */
  private paintShoreCell(dst: Raster, ox: number, oy: number, gx: number, gy: number, x: number, y: number): void {
    const g = gy * G + gx;
    for (let py = 0; py < CELL; py++) {
      for (let px = 0; px < CELL; px++) {
        const wx = x * CELL + px;
        const wy = y * CELL + py;
        const fx = (px + 0.5) / CELL + waveX(wx, wy);
        const fy = (py + 0.5) / CELL + waveY(wx, wy);
        this.around(gx, gy, fx, fy);
        const fb = this.field(this.basin);
        let c: RGB;
        if (fb <= 0.5) {
          c = this.landPixel(gx, gy, px, py, wx, wy) ?? this.bedPixel(gx, gy, px, py, wx, wy);
          // Берег: вода и дно лежат ниже земли. С севера от воды виден откос
          // (тёмная стенка под светлой бровкой), с юга — только тёмная кромка.
          const dist = (0.5 - fb) * CELL;
          if (dist < 4) {
            const slope = this.basinF(gx, gy, fx, fy + 2 / CELL) - this.basinF(gx, gy, fx, fy - 2 / CELL);
            const wide = slope > 0.08 ? 4 : slope < -0.08 ? 1 : 2;
            if (dist < 1) c = mix(c, PAL['ink'] as RGB, wide === 1 ? 0.3 : 0.5);
            else if (dist < wide - 1) c = mix(c, PAL['soil0'] as RGB, 0.58);
            else if (dist < wide && wide > 1) c = mix(c, PAL['sand3'] as RGB, 0.4);
          }
        } else {
          const fw = this.field(this.wet);
          if (fw > 0.5) {
            c = this.waterPixel(gx, gy, fx, fy, wx, wy, fw);
          } else {
            c = this.bedPixel(gx, gy, px, py, wx, wy);
            // У кромки воды дно мокрое и тёмное.
            const toWater = (0.5 - fw) * CELL;
            if (fw > 0.02 && toWater < 3 && bayer(wx, wy) < (toWater < 1.5 ? 16 : 8)) c = mix(c, PAL['soil0'] as RGB, 0.35);
            // Под откосом на дне — тень берега.
            const inside = (fb - 0.5) * CELL;
            if (inside < 3) {
              const slope = this.basinF(gx, gy, fx, fy + 2 / CELL) - this.basinF(gx, gy, fx, fy - 2 / CELL);
              const reach = slope > 0.08 ? 3 : 1.4;
              if (inside < reach && bayer(wx, wy) < (inside < reach / 2 ? 13 : 6)) c = mix(c, PAL['shade'] as RGB, 0.32);
            }
          }
        }
        put(dst, ox + px, oy + py, c);
      }
    }
    // Трещины во льду — только там, где лёд со всех сторон.
    if (this.ice[g] && this.wet[g - 1] && this.wet[g + 1] && this.wet[g - G] && this.wet[g + G]) {
      const h = hash2(x, y, 6);
      if (h % 3 !== 0) return;
      const cx = 2 + ((h >>> 2) % 8);
      for (let t = 0; t < 9; t++) {
        const px = Math.min(15, cx + t);
        const py = Math.min(15, 3 + ((h >>> 6) % 9) + ((t * 7) % 3));
        put(dst, ox + px, oy + py, ICE_RAMP[0]);
      }
    }
  }

  // ---- ступени склона ----

  /**
   * Невысокие ступени склона. Высота берётся плавной (между серединами клеток
   * — по соседям), поэтому ступень идёт дугой, как горизонталь на карте, а не
   * по краям клеток. Там, где высота переходит через ступень, — светлая бровка
   * на верхней стороне и лёгкая тень под ней, красками самой земли. В воде, на
   * дне котловин, на скале и у обрывов ступеней нет.
   */
  private paintLedges(dst: Raster, x0: number, y0: number): void {
    const cells = this.cells;
    const W = cells.width;
    const H = cells.height;
    const side = LEDGE_SIDE;
    const lv = this.level;
    const lip = this.lip;
    const dim = this.dim;
    const face = this.face;
    const narrowPx = this.narrowPx;
    lip.fill(0);
    dim.fill(0);
    face.fill(0);
    const wx0 = x0 * CELL - LEDGE_M;
    const wy0 = y0 * CELL - LEDGE_M;
    // Участок мира → столбец и строка окна данных (за краем — крайние).
    const clampX = (v: number): number => (v < cells.ox ? 0 : v >= cells.ox + W ? W - 1 : v - cells.ox);
    const clampY = (v: number): number => (v < cells.oy ? 0 : v >= cells.oy + H ? H - 1 : v - cells.oy);
    let any = false;
    let first = NO_LEVEL;
    for (let py = 0; py < side; py++) {
      const wy = wy0 + py;
      const cy = Math.floor(wy / CELL);
      const fy = (wy + 0.5) / CELL - 0.5;
      const iy = Math.floor(fy);
      const ty = fy - iy;
      const ra = clampY(iy) * W;
      const rb = clampY(iy + 1) * W;
      for (let px = 0; px < side; px++) {
        const wx = wx0 + px;
        const cx = Math.floor(wx / CELL);
        let level = NO_LEVEL;
        const ok = cells.inside(cx, cy) ? (this.ledgeOk[(cy - this.gy0) * G + (cx - this.gx0)] ?? 0) : 0;
        if (ok) {
          const fx = (wx + 0.5) / CELL - 0.5;
          const ix = Math.floor(fx);
          const tx = fx - ix;
          const xa = clampX(ix);
          const xb = clampX(ix + 1);
          const top = cells.elevationAt(ra + xa) * (1 - tx) + cells.elevationAt(ra + xb) * tx;
          const bottom = cells.elevationAt(rb + xa) * (1 - tx) + cells.elevationAt(rb + xb) * tx;
          const e = top * (1 - ty) + bottom * ty;
          // На каменистом склоне уступы чаще и идут неровно: высота «дышит».
          if (ok >= 2) level = SLOPE_BASE + Math.floor((e + Math.sin(wx * 0.11 + wy * 0.05) * 6 + Math.sin(wy * 0.17 - wx * 0.04) * 5) / SLOPE_LEVEL_DM);
          else level = Math.floor(e / LEVEL_DM);
          if (first === NO_LEVEL) first = level;
          else if (level !== first) any = true;
        }
        lv[py * side + px] = level;
        narrowPx[py * side + px] = ok === LEDGE_NARROW ? 1 : 0;
      }
    }
    // Весь кусок на одной ступени: рисовать нечего.
    if (!any) return;
    const mark = (buf: Uint8Array, px: number, py: number, v: number): void => {
      if (px < 0 || py < 0 || px >= side || py >= side) return;
      const o = py * side + px;
      if ((buf[o] ?? 0) < v) buf[o] = v;
    };
    for (let py = 1; py < side - 1; py++) {
      for (let px = 1; px < side - 1; px++) {
        const o = py * side + px;
        const l = lv[o] ?? NO_LEVEL;
        if (l === NO_LEVEL) continue;
        const low = l - 1;
        const rock = l >= SLOPE_BASE && narrowPx[o] ? outcrop(wx0 + px, wy0 + py) : 2;
        if (rock === 0) {
          // Узкий уступ: камень торчит кусками, а между ними уступ идёт
          // складкой земли — светлая бровка и тень под ней, без камня.
          if (lv[o + side] === low) {
            mark(lip, px, py, 1);
            mark(dim, px, py + 1, 2);
          } else if (lv[o + 1] === low) {
            mark(lip, px, py, 1);
            mark(dim, px + 1, py, 2);
            mark(dim, px + 2, py, 1);
          } else if (lv[o - 1] === low) {
            mark(lip, px, py, 2);
            mark(dim, px - 1, py, 2);
          }
        } else if (l >= SLOPE_BASE) {
          // Уступ осыпи: светлая бровка по верху, узкая каменная грань с тёмной
          // чертой у подножия и тень на земле под ней.
          if (lv[o + side] === low) {
            mark(lip, px, py, 2);
            mark(lip, px, py - 1, 1);
            mark(face, px, py + 1, FACE_SHADE);
            mark(face, px, py + 2, FACE_SHADE);
            mark(face, px, py + 3, FACE_FOOT);
            mark(dim, px, py + 4, 2);
            mark(dim, px, py + 5, 1);
          } else if (lv[o + 1] === low) {
            mark(lip, px, py, 1);
            mark(face, px + 1, py, FACE_SHADE);
            mark(face, px + 2, py, FACE_SHADE);
            mark(face, px + 3, py, FACE_FOOT);
            mark(dim, px + 4, py, 2);
            mark(dim, px + 5, py, 1);
            // Узкий уступ: тень у подножия длиннее — видно, что там ниже.
            if (narrowPx[o]) mark(dim, px + 6, py, 1);
          } else if (lv[o - 1] === low) {
            // На узком уступе грань к западу шире: на траве она должна читаться камнем.
            const n = narrowPx[o] ?? 0;
            mark(lip, px, py, 2);
            mark(lip, px + 1, py, 1);
            mark(face, px - 1, py, FACE_LIT);
            mark(face, px - 2, py, FACE_LIT);
            if (n && rock === 2) mark(face, px - 3, py, FACE_LIT);
            mark(face, px - 3 - n, py, FACE_FOOT);
            mark(dim, px - 4 - n, py, 1 + n);
            if (n) mark(dim, px - 6, py, 1);
          } else if (lv[o - side] === low) {
            mark(lip, px, py, 1);
            mark(dim, px, py - 1, 1);
          }
        } else if (lv[o + side] === low) {
          // Ступень к югу: бровка в два пикселя, под ней тень.
          mark(lip, px, py, 2);
          mark(lip, px, py - 1, 1);
          mark(dim, px, py + 1, 2);
          mark(dim, px, py + 2, 1);
        } else if (lv[o + 1] === low) {
          // К востоку — в тени: бровка едва светлее, тень гуще.
          mark(lip, px, py, 1);
          mark(dim, px + 1, py, 2);
          mark(dim, px + 2, py, 1);
        } else if (lv[o - 1] === low) {
          // К западу — освещена: бровка в два пикселя, тени нет.
          mark(lip, px, py, 2);
          mark(lip, px + 1, py, 1);
        } else if (lv[o - side] === low) {
          // К северу: только тонкий светлый гребень.
          mark(lip, px, py, 1);
        }
      }
    }
    for (let py = LEDGE_M; py < side - LEDGE_M; py++) {
      const wy = wy0 + py;
      const gRow = (Math.floor(wy / CELL) - this.gy0) * G - this.gx0;
      for (let px = LEDGE_M; px < side - LEDGE_M; px++) {
        const o = py * side + px;
        const up = lip[o] ?? 0;
        const down = dim[o] ?? 0;
        const side2 = face[o] ?? 0;
        if (up === 0 && down === 0 && side2 === 0) continue;
        // Тень не ложится туда, где ступеней нет (вода, скала).
        if (lv[o] === NO_LEVEL) continue;
        const wx = wx0 + px;
        const b = bayer(wx, wy);
        // На камне ступень резче: там это уступ скалы, а не складка луга.
        const floor = this.floor[gRow + Math.floor(wx / CELL)];
        const stone = floor === Kind.Rock || floor === Kind.Scree || floor === Kind.ScreeDark;
        const x = px - LEDGE_M;
        const y = py - LEDGE_M;
        if (narrowPx[o]) {
          // Узкий уступ на траве или в лесу: камень только в самой грани.
          if (side2 === FACE_FOOT) darken(dst, x, y, 0.56);
          else if (side2 !== 0) put(dst, x, y, this.ledgeRock(wx, wy, side2 === FACE_LIT, floor === Kind.Snow));
          else if (up === 2) lighten(dst, x, y, 1.18);
          else if (up === 1) {
            if (b < 9) lighten(dst, x, y, 1.1);
          } else if (down === 2) {
            if (b < 12) darken(dst, x, y, 0.74);
          } else if (b < 7) darken(dst, x, y, 0.84);
          continue;
        }
        if (side2 === FACE_FOOT) darken(dst, x, y, 0.58);
        else if (up === 2) lighten(dst, x, y, stone ? 1.24 : 1.2);
        else if (up === 1) {
          if (stone || b < 9) lighten(dst, x, y, 1.12);
        } else if (side2 !== 0) darken(dst, x, y, side2 === FACE_SHADE ? 0.72 : 0.9);
        else if (down === 2) {
          if (stone || b < 12) darken(dst, x, y, stone ? 0.7 : 0.76);
        } else if (stone ? b < 10 : b < 5) darken(dst, x, y, 0.8);
      }
    }
  }

  /**
   * Камень в грани узкого уступа. На свету — светлый, в тени — темнее; под
   * снегом — холодный серо-голубой, а не тёплый: тёплая полоса на белом
   * читается бревном или доской.
   */
  private ledgeRock(wx: number, wy: number, lit: boolean, snow: boolean): RGB {
    const c = this.cliffColour(wx, wy, lit ? 0 : -1, lit ? 1 : -1);
    return snow ? mix(c, PAL['snow0'] as RGB, 0.45) : c;
  }

  // ---- обрывы ----

  /** Высота стены под клеткой, пикселей: 0 — обрыва нет, CELL — стена идёт дальше вниз. */
  private faceHeight(x: number, y: number): number {
    const cells = this.cells;
    if (!cells.inside(x, y) || !cells.inside(x, y + 1)) return 0;
    const i = cells.idx(x, y);
    if ((cells.edgesAt(i) & DROP_S) === 0) return 0;
    if (cells.steepAt(i + cells.width) === STEEP_FACE) return CELL;
    return Math.max(10, Math.min(28, Math.round(10 + (cells.dropAt(i) - FALL_DROP_DM) * 0.6)));
  }

  /**
   * Тон скалы в точке мира: слои породы длинными волнистыми полосами разной
   * толщины, редкие трещины, светлая грань по верху слоя. Не кладка: стыки
   * не идут в шахматном порядке.
   */
  private cliffTone(wx: number, wy: number): number {
    const row = wy + Math.round(Math.sin(wx * 0.09 + Math.sin(wx * 0.023) * 2) * 1.6);
    const r = ((row % STRATA_SPAN) + STRATA_SPAN) % STRATA_SPAN;
    const band = Math.floor(row / STRATA_SPAN) * 8 + (STRATA_BAND[r] ?? 0);
    const hb = hash2(band, (wx + band * 11) >> 6, 62);
    let tone = [1, 2, 1, 1, 2, 0, 1, 2][hb % 8] ?? 1;
    if (hash2(wx, band, 63) % 29 === 0) tone = 0;
    else if (STRATA_TOP[r] && hash2(wx >> 2, band, 64) % 4 !== 0) tone = Math.min(3, tone + 1);
    return tone;
  }

  /**
   * Цвет скалы. side: 0 — стена к югу, 1 — освещённый бок (к западу),
   * −1 — теневой бок (к востоку). Свет падает с северо-запада.
   */
  private cliffColour(wx: number, wy: number, shift = 0, side = 0): RGB {
    // Бок склона виден сбоку: слои породы на нём идут сверху вниз, а не поперёк.
    const tone = side === 0 ? this.cliffTone(wx, wy) : this.cliffTone(wy, wx);
    const t = Math.max(0, Math.min(3, tone + shift));
    const c = CLIFF_RAMP[t as 0 | 1 | 2 | 3];
    if (side > 0) return mix(c, PAL['rock3'] as RGB, 0.3);
    if (side < 0) return mix(c, PAL['ink'] as RGB, 0.14);
    return c;
  }

  /**
   * Ширина каменной грани на клетке ниже бокового обрыва, пикселей (0 — грани
   * нет). Одиночный обрыв и подножие склона — грань тем шире, чем больше
   * перепад. Где ниже каменистый склон идёт дальше вниз, грани нет (там уступы
   * осыпи и её неровный край), у стены — тоже (она закрывает клетку сама).
   */
  private sideWidth(i: number, x: number, bit: number, dx: number): number {
    const cells = this.cells;
    if ((cells.edgesAt(i) & bit) === 0) return 0;
    const lx = x + dx;
    if (lx < cells.ox || lx >= cells.ox + cells.width) return 0;
    const j = i + dx;
    if (cells.steepAt(j) === STEEP_FACE) return 0;
    if (cells.slopeAt(j) && (cells.edgesAt(j) & bit) !== 0) return 0;
    const drop = cells.elevationAt(i) - cells.elevationAt(j);
    return Math.max(4, Math.min(9, Math.round(4 + (drop - FALL_DROP_DM) * 0.25)));
  }

  /**
   * Подножие узкого уступа сбоку (на нижней клетке): узкая каменная грань
   * кусками, бровка над ней и тень у подножия; край гуляет на несколько
   * пикселей, чтобы не было прямой линии по краю клетки.
   */
  private paintNarrowFoot(dst: Raster, ox: number, oy: number, y: number, dx: number, bx: number, up: number, dn: number, snow: boolean): void {
    const lit = dx < 0;
    for (let yy = 0; yy < CELL; yy++) {
      const wy = y * CELL + yy;
      // Концы сходят на нет.
      if ((up === 0 && yy < 3) || (dn === 0 && yy >= CELL - 3)) continue;
      const wave = Math.sin(wy * 0.13 + bx * 1.3) + Math.sin(wy * 0.31 + bx * 0.7) * 0.5;
      const eat = Math.max(0, Math.min(4, Math.round(wave * 1.6 + 2)));
      // Первый пиксель за верхним краем грани (на нижней клетке) и шаг вниз по склону.
      const at = dx > 0 ? ox + CELL - eat : ox - 1 + eat;
      const step = dx;
      const b = bayer(at, oy + yy);
      const rock = outcrop(bx * CELL, wy);
      if (rock === 0) {
        // Между кусками камня — мягкая тень складки.
        if (b < (lit ? 6 : 10)) darken(dst, at, oy + yy, 0.82);
        continue;
      }
      const wide = (rock === 2 ? 3 : 2) + (hash2(bx, wy >> 2, 77) % 3 === 0 ? 1 : 0);
      lighten(dst, at - step, oy + yy, 1.18);
      for (let t = 0; t < wide; t++) {
        const px = at + step * t;
        if (t === wide - 1) darken(dst, px, oy + yy, 0.56);
        else put(dst, px, oy + yy, this.ledgeRock(bx * CELL + step * t, wy, lit, snow));
      }
      for (let t = 0; t < 3; t++) {
        const px = at + step * (wide + t);
        if (bayer(px, oy + yy) < (lit ? 11 : 14) - t * 3) darken(dst, px, oy + yy, lit ? 0.8 : 0.72);
      }
    }
  }

  /** Есть ли гребень над северным обрывом (нет — на стене и там, где склон идёт дальше вниз). */
  private ridgeAt(i: number, y: number): boolean {
    const cells = this.cells;
    if (y <= cells.oy || (cells.edgesAt(i) & DROP_N) === 0 || cells.steepAt(i) === STEEP_FACE) return false;
    const j = i - cells.width;
    // Склон идёт дальше вниз: тёмная черта будет у его подножия.
    return !(cells.slopeAt(j) && (cells.edgesAt(j) & DROP_N) !== 0);
  }

  /**
   * Обрывы вокруг клетки. К югу — стена на нижней клетке, тем выше, чем
   * больше перепад (несколько обрывов подряд сливаются в одну стену); вбок —
   * узкая каменная грань на нижней клетке со светлой бровкой по верху и тенью
   * у подножия, её край идёт волной, а не по линейке; к северу — гребень.
   */
  private paintCliffs(dst: Raster, ox: number, oy: number, i: number, x: number, y: number): void {
    const cells = this.cells;
    const skin = cells.skin;
    if (!skin) return;
    const bits = cells.edgesAt(i);
    const steep = cells.steepAt(i);
    if (bits === 0 && steep === 0) return;
    const W = cells.width;
    const H = cells.height;
    // Столбец и строка участка в окне данных (x, y — место в мире).
    const lx0 = x - cells.ox;
    const ly0 = y - cells.oy;
    const base = mix(CLIFF_RAMP[0], PAL['ink'] as RGB, 0.4);
    const own = skin.ground[KIND_NAME[cells.kindAt(i)]];
    const shade = Math.max(-1, cells.shadeAt(i));
    const lipLight = own[Math.max(0, Math.min(3, 3 + shade))] as RGB;
    const lipMid = own[Math.max(0, Math.min(3, 2 + shade))] as RGB;
    const wet = cells.depthAt(i) > 0;

    // Клетка целиком — скала: она посреди спуска к югу, стена идёт через неё.
    const rock = steep === STEEP_FACE;
    if (rock) {
      for (let py = 0; py < CELL; py++) {
        for (let px = 0; px < CELL; px++) put(dst, ox + px, oy + py, this.cliffColour(x * CELL + px, y * CELL + py));
      }
    }

    if ((bits & DROP_S) !== 0) {
      const h0 = this.faceHeight(x, y);
      if (h0 < CELL || cells.steepAt(i + W) !== STEEP_FACE) {
        // Низ стены: ровный посередине, к соседним столбцам подтягивается, а
        // там, где стена кончается, угол скруглён.
        const hl = this.faceHeight(x - 1, y);
        const hr = this.faceHeight(x + 1, y);
        for (let px = 0; px < CELL; px++) {
          const side = px < 8 ? hl : hr;
          const d = px < 8 ? px : CELL - 1 - px;
          let h = h0;
          if (side === 0) {
            const r = Math.min(6, h0 * 0.5);
            if (d < r) h = h0 - (r - Math.sqrt(r * r - (r - d - 0.5) * (r - d - 0.5)));
          } else if (side < CELL || side > CELL) {
            h = h0 + ((side - h0) / 2) * (1 - d / 8);
          }
          const hh = Math.round(h);
          for (let yy = 0; yy < hh; yy++) {
            let c: RGB;
            if (yy >= hh - 1) c = base;
            else if (yy === 0) c = CLIFF_RAMP[3];
            else c = this.cliffColour(x * CELL + px, (y + 1) * CELL + yy, yy >= hh - 4 ? -1 : 0);
            put(dst, ox + px, oy + CELL + yy, c);
          }
          // Тень от стены на землю под ней.
          for (let t = 0; t < 5; t++) {
            const px2 = ox + px;
            const py2 = oy + CELL + hh + t;
            if (bayer(px2, py2) < 14 - t * 3) darken(dst, px2, py2, 0.7);
          }
        }
      }
      if (!rock && !wet) {
        // Бровка: трава (или снег) свисает над обрывом.
        for (let px = 0; px < CELL; px++) {
          const h = hash2(x * CELL + px, y, 9);
          put(dst, ox + px, oy + CELL - 1, lipLight);
          put(dst, ox + px, oy + CELL - 2, h % 4 === 0 ? lipLight : lipMid);
          if (h % 3 === 0) put(dst, ox + px, oy + CELL, lipMid);
          if (h % 11 === 0) put(dst, ox + px, oy + CELL + 1, lipMid);
        }
      }
    }

    for (const [bit, dx] of [
      [DROP_E, 1],
      [DROP_W, -1],
    ] as const) {
      if ((bits & bit) === 0) continue;
      const lx = x + dx;
      if (lx < cells.ox || lx >= cells.ox + W) continue;
      const lit = dx < 0;
      const wide0 = this.sideWidth(i, x, bit, dx);
      // Граница клеток, по которой идёт обрыв: по ней считается волна края.
      const bx = dx > 0 ? x + 1 : x;
      const up = ly0 > 0 ? this.sideWidth(i - W, x, bit, dx) : 0;
      const dn = ly0 + 1 < H ? this.sideWidth(i + W, x, bit, dx) : 0;
      // Под южной стеной (на клетку ниже её подножия) бока и бровки нет:
      // стену видно и так, а обломок грани у её подножия висел бы в воздухе.
      if (this.faceHeight(x, y - 1) > 0 || this.faceHeight(lx, y - 1) > 0 || this.faceHeight(x, y - 2) > 0 || this.faceHeight(lx, y - 2) > 0) continue;
      if (cells.narrowAt(i)) {
        // Подножие узкого уступа: не сплошной каменный бортик, а та же
        // кромка, что у уступов выше, — кусками и не по краю клетки.
        if (wide0 > 0 && !wet) this.paintNarrowFoot(dst, ox, oy, y, dx, bx, up, dn, cells.kindAt(i) === Kind.Snow);
        continue;
      }
      // Под снегом бок — не сплошной брус: камень торчит кусками, холодный
      // серо-голубой, со снежной шапкой поверху.
      const snow = cells.kindAt(i) === Kind.Snow;
      if (wide0 > 0) {
        // Грань уходит вниз вместе со стеной под этой клеткой.
        let down = 0;
        const below = this.faceHeight(x, y);
        if (below > 0 && ly0 + 1 < H && cells.elevationAt(i) - cells.elevationAt(i + W + dx) >= FALL_DROP_DM) down = Math.min(CELL, below);
        for (let yy = 0; yy < CELL + down; yy++) {
          const wy = y * CELL + yy;
          // Подножие неровное; к соседней грани другой ширины подтягивается,
          // а там, где грань кончается, сходит на нет.
          let wide = wide0 + (hash2(bx, wy >> 2, 77) % 3 === 0 ? 1 : 0);
          if (yy < 6) {
            if (up === 0) wide = Math.round(wide * Math.sqrt((yy + 1) / 7));
            else if (up !== wide0) wide = Math.round(wide + ((up - wide0) * (6 - yy)) / 12);
          } else if (down === 0 && yy >= CELL - 6) {
            if (dn === 0) wide = Math.round(wide * Math.sqrt((CELL - yy) / 7));
            else if (dn !== wide0) wide = Math.round(wide + ((dn - wide0) * (yy - CELL + 7)) / 12);
          }
          const eat = wet ? 0 : sideEat(bx, wy);
          if (snow) {
            const r = outcrop(bx * CELL, wy);
            if (r === 0) {
              // Камень под снегом: только лёгкая тень складки.
              const px = dx > 0 ? ox + CELL - eat : ox - 1 + eat;
              if (bayer(px, oy + yy) < 9) darken(dst, px, oy + yy, 0.86);
              continue;
            }
            if (r === 1) wide = Math.min(wide, 3);
          }
          if (wide < 2) continue;
          for (let t = 0; t < wide; t++) {
            const px = dx > 0 ? CELL - eat + t : -1 + eat - t;
            let c: RGB;
            if (t === wide - 1) c = base;
            else if (t === 0) c = snow ? (PAL['snow3'] as RGB) : lit ? (PAL['cliff4'] as RGB) : CLIFF_RAMP[1];
            else {
              c = this.cliffColour(lx * CELL + (dx > 0 ? t : CELL - 1 - t), wy, 0, lit ? 1 : -1);
              if (snow) c = mix(c, PAL['snow0'] as RGB, 0.45);
            }
            if (yy === CELL + down - 1 && down > 0) c = base;
            put(dst, ox + px, oy + yy, c);
          }
          // Тень от грани на землю: к востоку длинная, к западу — только у подножия.
          const far = wide - eat;
          for (let t = 0; t < (lit ? 2 : 5); t++) {
            const px = dx > 0 ? ox + CELL + far + t : ox - 1 - far - t;
            if (bayer(px, oy + yy) < (lit ? 9 : 14) - t * 3) darken(dst, px, oy + yy, lit ? 0.82 : 0.7);
          }
        }
      }
      if (!rock && !wet && (wide0 > 0 || cells.steepAt(i + dx) === STEEP_FACE)) {
        // Бровка по краю верхней клетки: идёт вдоль грани той же волной.
        for (let yy = 0; yy < CELL; yy++) {
          const wy = y * CELL + yy;
          const h = hash2(bx, wy, 10);
          // У концов бровка редеет, а не обрывается углом.
          if (wide0 > 0 && h % 2 === 0 && ((up === 0 && yy < 3) || (dn === 0 && yy >= CELL - 3))) continue;
          const eat = wide0 > 0 ? sideEat(bx, wy) : 0;
          const px = dx > 0 ? CELL - 1 - eat : eat;
          put(dst, ox + px, oy + yy, lit ? lipLight : lipMid);
          if (h % 3 === 0) put(dst, ox + px + (dx > 0 ? -1 : 1), oy + yy, lit ? lipLight : lipMid);
        }
      }
    }

    if (this.ridgeAt(i, y)) {
      // Северный сосед ниже: гребень ловит свет, за ним — тёмная черта. Концы
      // гребня сходят на нет, сам он чуть волнится: отдельной планкой не лежит.
      const dark = mix(own[0] as RGB, PAL['ink'] as RGB, 0.4);
      const kind = cells.kindAt(i);
      const stone = kind === Kind.Rock || kind === Kind.Scree || kind === Kind.ScreeDark;
      const freeL = !(lx0 > 0 && this.ridgeAt(i - 1, y));
      const freeR = !(lx0 + 1 < W && this.ridgeAt(i + 1, y));
      for (let px = 0; px < CELL; px++) {
        const wx = x * CELL + px;
        const end = Math.min(freeL ? px : CELL, freeR ? CELL - 1 - px : CELL);
        if (end < 2 || (end < 5 && bayer(ox + px, oy) >= end * 4 - 4)) continue;
        const lift = Math.sin(wx * 0.23 + y * 1.9) > 0.35 ? 1 : 0;
        const b = bayer(ox + px, oy);
        if (!stone) {
          // На лугу и в лесу это складка земли, а не камень: светлая кромка и
          // мягкая тень за ней вперемешку, без сплошной черты.
          if (!wet && b < 11) lighten(dst, ox + px, oy + lift, 1.16);
          if (b < 13) darken(dst, ox + px, oy - 1 + lift, 0.78);
          if (b < 5) darken(dst, ox + px, oy - 2 + lift, 0.82);
          continue;
        }
        if (!wet && hash2(wx, y, 12) % 7 !== 0) put(dst, ox + px, oy + lift, lipLight);
        put(dst, ox + px, oy - 1 + lift, dark);
        if (bayer(ox + px, oy - 2 + lift) < 7) darken(dst, ox + px, oy - 2 + lift, 0.72);
      }
    }
  }

  // ---- валуны и тени ----

  /** Валун на камне и у подножия обрыва, скальный выступ на вершине. */
  private paintBoulder(dst: Raster, ox: number, oy: number, i: number, x: number, y: number): void {
    const cells = this.cells;
    if (cells.basinAt(x, y) === 1 || cells.steepAt(i) === STEEP_FACE) return;
    const kind = cells.kindAt(i);
    const h = hash2(x, y, 71);
    let art: GroundTile | null = null;
    let atY = 4 + ((h >>> 8) % 6);
    if (kind === Kind.Rock || (kind === Kind.Snow && cells.liftAt(i) > 0)) {
      if (this.isPeak(x, y)) {
        art = OUTCROP;
        atY = 3;
      } else if (h % 8 === 0) art = BOULDERS[(h >>> 4) % BOULDERS.length] ?? null;
    } else if (kind === Kind.Scree || kind === Kind.ScreeDark) {
      if (h % 6 === 0) art = BOULDERS[(h >>> 4) % BOULDERS.length] ?? null;
    } else if (cells.narrowAt(i)) {
      // На узком уступе — редкие камни помельче.
      if (h % 5 === 0) art = BOULDERS[1 + ((h >>> 4) % 2)] ?? null;
    }
    // Осыпь у подножия стены.
    const foot = this.faceHeight(x, y - 1);
    if (!art && foot > 0 && foot < CELL && h % 3 === 0) {
      art = BOULDERS[1 + ((h >>> 4) % 2)] ?? null;
      atY = Math.min(CELL - 2, foot + 1);
    } else if (foot > 0) {
      return;
    }
    if (!art) return;
    const w = (art[0] ?? '').length;
    const atX = 1 + ((h >>> 12) % Math.max(1, CELL - w - 1));
    const snow = kind === Kind.Snow;
    const tones: Record<string, RGB> = {
      l: snow ? (PAL['snow3'] as RGB) : (PAL['cliff4'] as RGB),
      m: CLIFF_RAMP[3],
      d: CLIFF_RAMP[2],
      o: CLIFF_RAMP[0],
    };
    for (let r = 0; r < art.length; r++) {
      const row = art[r] ?? '';
      for (let cx = 0; cx < row.length; cx++) {
        const c = tones[row[cx] ?? '.'];
        if (c) put(dst, ox + atX + cx, oy + atY + r, c);
      }
    }
    // Тень под валуном, справа снизу.
    for (let cx = 1; cx <= w; cx++) {
      const px = ox + atX + cx;
      const py = oy + atY + art.length;
      if (bayer(px, py) < 10) darken(dst, px, py, 0.72);
    }
  }

  /** Вершина: каменная клетка не ниже всех соседей и выше хотя бы одного. */
  private isPeak(x: number, y: number): boolean {
    const cells = this.cells;
    const i = cells.idx(x, y);
    if (cells.liftAt(i) < 2) return false;
    const e = cells.elevationAt(i);
    let higher = false;
    for (let dy = -2; dy <= 2; dy++) {
      for (let dx = -2; dx <= 2; dx++) {
        if (dx === 0 && dy === 0) continue;
        const nx = x + dx;
        const ny = y + dy;
        if (!cells.knownAt(nx, ny)) continue;
        const n = cells.elevationAt(cells.idx(nx, ny));
        // При равной высоте вершиной считается одна клетка — первая по порядку.
        if (n > e || (n === e && (dy < 0 || (dy === 0 && dx < 0)))) return false;
        if (n < e) higher = true;
      }
    }
    return higher;
  }

  private paintShadow(dst: Raster, ox: number, oy: number, i: number, x: number, y: number): void {
    const id = this.cells.tall[i] ?? 0;
    if (id === 0) return;
    const kind = this.cells.tallKinds[id - 1];
    if (!kind || kind.shadow <= 0) return;
    // На снегу тень светлее: на белом поле она иначе выглядит грязным пятном.
    const k = this.cells.kindAt(i) === Kind.Snow ? 0.88 : 0.74;
    const rx = kind.shadow / 2 + 1;
    const ry = Math.max(2, kind.shadow / 4);
    const spot = spotOf(x, y, kind);
    const cx = ox + 8 + spot.dx;
    const cy = oy + 13 + spot.dy;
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

/** Порог `outcropNoise`: выше — камень. */
const OUTCROP_T = -0.45;

function outcropNoise(wx: number, wy: number): number {
  return Math.sin(wx * 0.23 + wy * 0.19) + Math.sin(wy * 0.29 - wx * 0.11 + 1.7) * 0.8 + Math.sin((wx + wy) * 0.071) * 0.6;
}

/**
 * Кромка узкого уступа (и бок склона под снегом) идёт кусками в десяток-другой
 * пикселей: камень, потом трава или снег, потом снова камень. 0 — здесь
 * камня нет, 1 — конец куска (грань уже), 2 — камень. Кусок короче пяти
 * пикселей не рисуется: такие обломки висят в воздухе.
 */
function outcrop(wx: number, wy: number): number {
  const v = outcropNoise(wx, wy);
  if (v <= OUTCROP_T || outcropNoise(wx - 2, wy - 2) <= OUTCROP_T || outcropNoise(wx + 2, wy + 2) <= OUTCROP_T) return 0;
  return v < OUTCROP_T + 0.3 ? 1 : 2;
}

/**
 * На сколько пикселей каменная грань заходит на верхнюю клетку: край обрыва
 * идёт пологой волной вдоль границы клеток `bx`, а не по линейке.
 */
function sideEat(bx: number, wy: number): number {
  const v = Math.sin(wy * 0.19 + bx * 1.7) + Math.sin(wy * 0.071 + bx * 0.9);
  const e = Math.round(v * 0.8 + 0.9);
  return e < 0 ? 0 : e > 2 ? 2 : e;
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

/** Высветляет пиксель (бровка ступени): тот же цвет земли, только ярче и теплее. */
function lighten(dst: Raster, x: number, y: number, k: number): void {
  if (x < 0 || y < 0 || x >= dst.w || y >= dst.h) return;
  const o = (y * dst.w + x) * 4;
  dst.rgba[o] = Math.min(255, Math.round((dst.rgba[o] ?? 0) * k + 6));
  dst.rgba[o + 1] = Math.min(255, Math.round((dst.rgba[o + 1] ?? 0) * k + 4));
  dst.rgba[o + 2] = Math.min(255, Math.round((dst.rgba[o + 2] ?? 0) * k));
  dst.rgba[o + 3] = 255;
}
