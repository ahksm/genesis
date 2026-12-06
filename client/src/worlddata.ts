// Хранилище квадратов мира. Мир не имеет края и приходит квадратами 64 × 64 участка:
// неизменная часть (рельеф, растения), меняющаяся (еда, вода, снег, тропы),
// карта открытий (что группа уже видела) и грубая карта для вида издали и
// мини-карты. Страница держит только то, что рядом с окном: неизменных квадратов
// не больше 256 (около 10 МБ), меняющуюся часть просит раз в секунду по 16
// квадратов, начиная с тех, что ближе к середине экрана.
//
// Все размеры, раскладки и имена параметров — в `mapapi.ts`.

import { api, ApiError, type Frame, type WorldInfo } from './api';
import {
  BLOCK_N,
  CHUNK_N,
  COARSE_MAX_SIDE,
  LIVE_MAX_CHUNKS,
  chunkKey,
  chunkOf,
  parseMask,
  type CoarseChunk,
  type DiscoveredAnswer,
  type LiveChunk,
  type MapInfo,
  type StaticChunk,
} from './mapapi';
import { Emitter } from './state';

/** Что в квадрате открыто: такт первой встречи, кем, маска блоков 8 × 8. */
export interface SeenChunk {
  cx: number;
  cy: number;
  tick: number;
  by: number;
  mask: Uint8Array;
}

/** Прямоугольник квадратов, включительно. */
export interface ChunkRect {
  cx0: number;
  cy0: number;
  cx1: number;
  cy1: number;
}

/** Что известно об участке под мышью. */
export interface CellFacts {
  /** Участок открыт (или туман снят). */
  seen: boolean;
  /** Высота, дм. */
  elevation: number;
  /** Глубина котловины в самый влажный день, дм; 0 — суша. */
  basin: number;
  /** Самый большой резкий перепад внутри участка, дм. */
  rugged: number;
  species: number;
  /** null — еда и вода этого квадрата ещё не пришли. */
  food: number | null;
  depth: number | null;
  flags: number;
}

interface DataEvents {
  /** Пришла неизменная часть квадрата. */
  chunk: StaticChunk;
  /** Пришли еда и вода квадратов. */
  live: LiveChunk[];
  /** Номера квадратов (chunkKey), где открылось новое. */
  discovered: number[];
  /** Пришла грубая карта области 16 × 16 квадратов. */
  coarse: { rx: number; ry: number };
  /** «Показать всю местность» включили или выключили. */
  reveal: boolean;
  error: string;
}

/** Сколько неизменных квадратов держать: 256 × 41 КБ ≈ 10 МБ. */
const STATIC_KEEP = 256;
const STATIC_PARALLEL = 4;
/** Еда и вода: один запрос в секунду (на паузе — реже). */
const LIVE_EVERY_MS = 1000;
const LIVE_PAUSED_MS = 4000;
/** Квадраты окна, которых не видно, обновляются реже. */
const LIVE_HIDDEN_MS = 5000;
const DISCOVERED_GAP_MS = 400;
const COARSE_PARALLEL = 2;
/** Областей грубой карты в памяти: 96 × 256 квадратов × 257 байт ≈ 6 МБ. */
const COARSE_KEEP = 96;
const COARSE_STALE_MS = 20000;
const RETRY_MS = 3000;
const PUMP_MS = 250;

interface Region {
  busy: boolean;
  at: number;
  stale: boolean;
  loaded: boolean;
}

interface Want extends ChunkRect {
  /** Что видно на экране (часть нужного): это обновляется первым. */
  seen: ChunkRect;
  /** Середина экрана в квадратах. */
  mx: number;
  my: number;
}

function regionKey(rx: number, ry: number): string {
  return `${rx}:${ry}`;
}

export class WorldData extends Emitter<DataEvents> {
  readonly map: MapInfo;
  /** Туман снят («Показать всю местность»). */
  reveal = false;
  /** Карта открытий пришла целиком: границы открытой местности известны. */
  loaded = false;
  /** Версия карты открытий, что лежит здесь; −1 — ещё не загружена. */
  version = -1;
  private wantedVersion = -1;
  /** Открытые квадраты, включительно; null — пока не открыто ничего. */
  bounds: ChunkRect | null = null;
  private readonly seen = new Map<number, SeenChunk>();
  private readonly statics = new Map<number, StaticChunk>();
  private readonly lives = new Map<number, LiveChunk>();
  private readonly liveAt = new Map<number, number>();
  private readonly coarse = new Map<number, CoarseChunk>();
  private readonly regions = new Map<string, Region>();
  private readonly busyStatic = new Set<number>();
  private readonly failed = new Map<number, number>();
  private want: Want | null = null;
  private far: ChunkRect | null = null;
  private mini: ChunkRect | null = null;
  private liveBusy = false;
  private liveStarted = -Infinity;
  private liveNow = false;
  private discoveredBusy = false;
  private discoveredAt = -Infinity;
  private coarseBusy = 0;
  private paused = false;
  /** Поколение ответов: после переключения тумана прежние ответы не годятся. */
  private gen = 0;
  /** Замеры: сколько запросов ушло и самый большой ответ, байт. */
  readonly sent = { statics: 0, lives: 0, coarse: 0, discovered: 0 };

  constructor(world: WorldInfo) {
    super();
    this.map = world.map;
    window.setInterval(() => this.pump(), PUMP_MS);
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') this.pump();
    });
  }

  /** Можно ли этому посетителю снять туман. */
  get canReveal(): boolean {
    return this.map.reveal === true;
  }

  get start(): { x: number; y: number } {
    return this.map.start;
  }

  /** Первая загрузка: вся карта открытий (страницами, если она велика). */
  async load(): Promise<void> {
    let after: [number, number] | undefined;
    let version = 0;
    const changed: number[] = [];
    do {
      const a = await api.discovered(undefined, after);
      this.sent.discovered++;
      this.merge(a, changed);
      version = a.version;
      after = a.next;
    } while (after);
    this.version = version;
    if (this.wantedVersion < 0) this.wantedVersion = version;
    this.loaded = true;
    this.emit('discovered', changed);
    this.pump();
  }

  private merge(a: DiscoveredAnswer, changed: number[]): void {
    for (const [cx, cy, tick, by, hex] of a.chunks) {
      const key = chunkKey(cx, cy);
      const mask = parseMask(hex);
      const had = this.seen.get(key);
      if (had && had.mask.every((v, i) => v === mask[i])) continue;
      this.seen.set(key, { cx, cy, tick, by, mask });
      changed.push(key);
      const b = this.bounds;
      if (!b) this.bounds = { cx0: cx, cy0: cy, cx1: cx, cy1: cy };
      else {
        b.cx0 = Math.min(b.cx0, cx);
        b.cy0 = Math.min(b.cy0, cy);
        b.cx1 = Math.max(b.cx1, cx);
        b.cy1 = Math.max(b.cy1, cy);
      }
      const region = this.regions.get(regionKey(Math.floor(cx / COARSE_MAX_SIDE), Math.floor(cy / COARSE_MAX_SIDE)));
      if (region) region.stale = true;
    }
  }

  onFrame(f: Frame): void {
    this.paused = f.paused;
    const v = f.map?.version;
    if (typeof v === 'number' && v !== this.wantedVersion) {
      this.wantedVersion = v;
      this.pumpDiscovered(performance.now());
    }
  }

  /** Перезапросить еду и воду сейчас (шаг на паузе, команда оператора). */
  refreshLive(): void {
    this.liveNow = true;
    this.pump();
  }

  /** «Показать всю местность»: без права на это переключатель ничего не делает. */
  setReveal(on: boolean): void {
    const next = on && this.canReveal;
    if (next === this.reveal) return;
    this.reveal = next;
    this.gen++;
    this.coarse.clear();
    this.regions.clear();
    this.failed.clear();
    this.emit('reveal', next);
    this.pump();
  }

  /**
   * Какие квадраты нужны сцене: `rect` — всё, что стоит держать (окно участков и
   * видимое на обзоре), `seen` — что сейчас на экране, (mx, my) — середина
   * экрана в квадратах.
   */
  setWant(rect: ChunkRect, seen: ChunkRect, mx: number, my: number): void {
    const w = this.want;
    const same = w && w.cx0 === rect.cx0 && w.cy0 === rect.cy0 && w.cx1 === rect.cx1 && w.cy1 === rect.cy1;
    this.want = { ...rect, seen, mx, my };
    if (same) return;
    // Нужные квадраты — в конец очереди на выброс.
    for (let cy = rect.cy0; cy <= rect.cy1; cy++) {
      for (let cx = rect.cx0; cx <= rect.cx1; cx++) {
        const key = chunkKey(cx, cy);
        const c = this.statics.get(key);
        if (!c) continue;
        this.statics.delete(key);
        this.statics.set(key, c);
      }
    }
    this.pump();
  }

  /** Какие квадраты показывает вид издали (null — он не показан). */
  setFar(rect: ChunkRect | null): void {
    this.far = rect;
    if (rect) this.pumpCoarse(performance.now());
  }

  /** Какие квадраты показывает мини-карта. */
  setMini(rect: ChunkRect | null): void {
    this.mini = rect;
    if (rect) this.pumpCoarse(performance.now());
  }

  // ---- что известно ----

  static(cx: number, cy: number): StaticChunk | undefined {
    return this.statics.get(chunkKey(cx, cy));
  }

  live(cx: number, cy: number): LiveChunk | undefined {
    return this.lives.get(chunkKey(cx, cy));
  }

  coarseOf(cx: number, cy: number): CoarseChunk | undefined {
    return this.coarse.get(chunkKey(cx, cy));
  }

  /** Маска открытых блоков квадрата; null — в квадрате не открыто ничего. */
  mask(cx: number, cy: number): Uint8Array | null {
    return this.seen.get(chunkKey(cx, cy))?.mask ?? null;
  }

  /** То, что сцена показывает в квадрате: всё (туман снят), маска или ничего. */
  shown(cx: number, cy: number): Uint8Array | 'all' | null {
    return this.reveal ? 'all' : this.mask(cx, cy);
  }

  /** Участок открыт (или туман снят). */
  seenAt(x: number, y: number): boolean {
    if (this.reveal) return true;
    const cx = chunkOf(x);
    const cy = chunkOf(y);
    const mask = this.mask(cx, cy);
    if (!mask) return false;
    const bx = Math.floor((x - cx * CHUNK_N) / BLOCK_N);
    const by = Math.floor((y - cy * CHUNK_N) / BLOCK_N);
    return (((mask[by] ?? 0) >> bx) & 1) === 1;
  }

  /** Сколько квадратов открыто. */
  get discoveredChunks(): number {
    return this.seen.size;
  }

  eachSeen(fn: (c: SeenChunk) => void): void {
    for (const c of this.seen.values()) fn(c);
  }

  /** Что известно об участке; null — его квадрат ещё не загружен. */
  cell(x: number, y: number): CellFacts | null {
    const cx = chunkOf(x);
    const cy = chunkOf(y);
    const key = chunkKey(cx, cy);
    const c = this.statics.get(key);
    if (!c) return null;
    const i = (y - cy * CHUNK_N) * CHUNK_N + (x - cx * CHUNK_N);
    const l = this.lives.get(key);
    return {
      seen: this.seenAt(x, y),
      elevation: c.elevation[i] ?? 0,
      basin: c.basin[i] ?? 0,
      rugged: c.rugged[i] ?? 0,
      species: c.species[i] ?? 255,
      food: l ? (l.food[i] ?? 0) : null,
      depth: l ? (l.depth[i] ?? 0) : null,
      flags: l ? (l.flags[i] ?? 0) : 0,
    };
  }

  /** Сколько чего лежит в памяти: для замеров. */
  get held(): { statics: number; lives: number; coarse: number; seen: number } {
    return { statics: this.statics.size, lives: this.lives.size, coarse: this.coarse.size, seen: this.seen.size };
  }

  // ---- запросы ----

  private pump(): void {
    if (this.version < 0) return;
    const now = performance.now();
    this.pumpDiscovered(now);
    this.pumpStatics(now);
    this.pumpLive(now);
    this.pumpCoarse(now);
  }

  private pumpDiscovered(now: number): void {
    if (this.discoveredBusy || this.version < 0 || this.wantedVersion === this.version) return;
    if (now - this.discoveredAt < DISCOVERED_GAP_MS) return;
    this.discoveredBusy = true;
    this.discoveredAt = now;
    void (async () => {
      try {
        const changed: number[] = [];
        let after: [number, number] | undefined;
        let version = this.version;
        do {
          const a = await api.discovered(this.version, after);
          this.sent.discovered++;
          this.merge(a, changed);
          version = a.version;
          after = a.next;
        } while (after);
        this.version = version;
        // Кадр мог отстать от ответа: не спрашивать то же ещё раз.
        if (this.wantedVersion < version) this.wantedVersion = version;
        if (changed.length > 0) this.emit('discovered', changed);
      } catch (e) {
        this.emit('error', e instanceof Error ? e.message : String(e));
      } finally {
        this.discoveredBusy = false;
      }
      this.pump();
    })();
  }

  private distance(cx: number, cy: number): number {
    const w = this.want;
    return w ? Math.abs(cx + 0.5 - w.mx) + Math.abs(cy + 0.5 - w.my) : 0;
  }

  private pumpStatics(now: number): void {
    const w = this.want;
    if (!w || this.busyStatic.size >= STATIC_PARALLEL) return;
    const list: Array<{ cx: number; cy: number; d: number }> = [];
    for (let cy = w.cy0; cy <= w.cy1; cy++) {
      for (let cx = w.cx0; cx <= w.cx1; cx++) {
        const key = chunkKey(cx, cy);
        if (this.statics.has(key) || this.busyStatic.has(key)) continue;
        if (!this.reveal && !this.seen.has(key)) continue;
        if ((this.failed.get(key) ?? 0) > now) continue;
        list.push({ cx, cy, d: this.distance(cx, cy) });
      }
    }
    list.sort((a, b) => a.d - b.d);
    for (const c of list) {
      if (this.busyStatic.size >= STATIC_PARALLEL) break;
      void this.fetchStatic(c.cx, c.cy);
    }
  }

  private async fetchStatic(cx: number, cy: number): Promise<void> {
    const key = chunkKey(cx, cy);
    this.busyStatic.add(key);
    try {
      // reveal=1 — только там, где иначе сервер откажет: открытые квадраты просим как все.
      const c = await api.mapChunk(cx, cy, this.reveal && !this.seen.has(key));
      this.sent.statics++;
      this.statics.set(key, c);
      this.trimStatics();
      this.emit('chunk', c);
    } catch (e) {
      this.failed.set(key, performance.now() + RETRY_MS);
      // Не ошибки страницы: квадрат ещё не открыт (403 undiscovered); туман снимать нельзя по профилю
      // (403 disabled-by-publication-profile) или ключ перестал подходить (401: об этом скажет шапка).
      const quiet = e instanceof ApiError && (e.undiscovered || e.disabledByProfile || e.status === 401);
      if (!quiet) this.emit('error', e instanceof Error ? e.message : String(e));
    } finally {
      this.busyStatic.delete(key);
    }
    this.pumpStatics(performance.now());
  }

  private wanted(cx: number, cy: number): boolean {
    const w = this.want;
    return !!w && cx >= w.cx0 && cx <= w.cx1 && cy >= w.cy0 && cy <= w.cy1;
  }

  private trimStatics(): void {
    if (this.statics.size <= STATIC_KEEP) return;
    for (const [key, c] of this.statics) {
      if (this.statics.size <= STATIC_KEEP) break;
      if (this.wanted(c.cx, c.cy)) continue;
      this.statics.delete(key);
      this.lives.delete(key);
      this.liveAt.delete(key);
    }
  }

  private pumpLive(now: number): void {
    const w = this.want;
    if (!w || this.liveBusy || document.visibilityState === 'hidden') return;
    const gap = this.paused ? LIVE_PAUSED_MS : LIVE_EVERY_MS;
    if (!this.liveNow && now - this.liveStarted < gap) return;
    const list: Array<{ cx: number; cy: number; rank: number; age: number; d: number }> = [];
    for (let cy = w.cy0; cy <= w.cy1; cy++) {
      for (let cx = w.cx0; cx <= w.cx1; cx++) {
        const key = chunkKey(cx, cy);
        if (!this.statics.has(key)) continue;
        if (!this.reveal && !this.seen.has(key)) continue;
        const at = this.liveAt.get(key);
        const age = at === undefined ? Infinity : now - at;
        const visible = cx >= w.seen.cx0 && cx <= w.seen.cx1 && cy >= w.seen.cy0 && cy <= w.seen.cy1;
        if (!visible && age < LIVE_HIDDEN_MS) continue;
        list.push({ cx, cy, rank: visible ? 0 : 1, age, d: this.distance(cx, cy) });
      }
    }
    if (list.length === 0) return;
    // Сначала видимое; среди него — что дольше не обновлялось, при равенстве — ближе к середине экрана.
    list.sort((a, b) => a.rank - b.rank || (a.age === b.age ? 0 : a.age > b.age ? -1 : 1) || a.d - b.d);
    const ask = list.slice(0, LIVE_MAX_CHUNKS).map((c) => [c.cx, c.cy] as const);
    this.liveBusy = true;
    this.liveStarted = now;
    this.liveNow = false;
    const gen = this.gen;
    void (async () => {
      try {
        const a = await api.mapLive(ask, this.reveal);
        this.sent.lives++;
        if (gen === this.gen) {
          const at = performance.now();
          for (const [cx, cy] of ask) this.liveAt.set(chunkKey(cx, cy), at);
          for (const c of a.chunks) {
            const key = chunkKey(c.cx, c.cy);
            if (this.statics.has(key)) this.lives.set(key, c);
          }
          if (a.chunks.length > 0) this.emit('live', a.chunks);
        }
      } catch (e) {
        this.emit('error', e instanceof Error ? e.message : String(e));
      } finally {
        this.liveBusy = false;
      }
    })();
  }

  private pumpCoarse(now: number): void {
    if (this.version < 0 || this.coarseBusy >= COARSE_PARALLEL) return;
    for (const rect of [this.far, this.mini]) {
      if (!rect) continue;
      const rx0 = Math.floor(rect.cx0 / COARSE_MAX_SIDE);
      const ry0 = Math.floor(rect.cy0 / COARSE_MAX_SIDE);
      const rx1 = Math.floor(rect.cx1 / COARSE_MAX_SIDE);
      const ry1 = Math.floor(rect.cy1 / COARSE_MAX_SIDE);
      for (let ry = ry0; ry <= ry1; ry++) {
        for (let rx = rx0; rx <= rx1; rx++) {
          if (this.coarseBusy >= COARSE_PARALLEL) return;
          // Без права снять туман в неоткрытой области спрашивать нечего.
          if (!this.reveal && !this.regionSeen(rx, ry)) continue;
          const key = regionKey(rx, ry);
          const st = this.regions.get(key);
          if (st && (st.busy || (!st.stale && now - st.at < COARSE_STALE_MS))) continue;
          void this.fetchCoarse(rx, ry, st);
        }
      }
    }
  }

  private regionSeen(rx: number, ry: number): boolean {
    const b = this.bounds;
    if (!b) return false;
    const n = COARSE_MAX_SIDE;
    return rx * n <= b.cx1 && (rx + 1) * n > b.cx0 && ry * n <= b.cy1 && (ry + 1) * n > b.cy0;
  }

  private async fetchCoarse(rx: number, ry: number, had: Region | undefined): Promise<void> {
    const key = regionKey(rx, ry);
    const st: Region = { busy: true, at: performance.now(), stale: false, loaded: had?.loaded ?? false };
    this.regions.set(key, st);
    this.coarseBusy++;
    const gen = this.gen;
    try {
      const n = COARSE_MAX_SIDE;
      const a = await api.mapCoarse(rx * n, ry * n, n, n, this.reveal);
      this.sent.coarse++;
      if (gen === this.gen) {
        for (const c of a.chunks) this.coarse.set(chunkKey(c.cx, c.cy), c);
        st.loaded = true;
        this.trimCoarse();
        this.emit('coarse', { rx, ry });
      }
    } catch (e) {
      st.at = performance.now() - COARSE_STALE_MS + RETRY_MS;
      this.emit('error', e instanceof Error ? e.message : String(e));
    } finally {
      st.busy = false;
      this.coarseBusy--;
    }
    this.pumpCoarse(performance.now());
  }

  private trimCoarse(): void {
    if (this.regions.size <= COARSE_KEEP) return;
    const n = COARSE_MAX_SIDE;
    const inside = (r: ChunkRect | null, rx: number, ry: number): boolean =>
      !!r && rx >= Math.floor(r.cx0 / n) && rx <= Math.floor(r.cx1 / n) && ry >= Math.floor(r.cy0 / n) && ry <= Math.floor(r.cy1 / n);
    const old = [...this.regions.entries()].filter(([, st]) => !st.busy).sort((a, b) => a[1].at - b[1].at);
    for (const [key] of old) {
      if (this.regions.size <= COARSE_KEEP) break;
      const [rx, ry] = key.split(':').map(Number) as [number, number];
      if (inside(this.far, rx, ry) || inside(this.mini, rx, ry)) continue;
      this.regions.delete(key);
      for (let cy = ry * n; cy < (ry + 1) * n; cy++) for (let cx = rx * n; cx < (rx + 1) * n; cx++) this.coarse.delete(chunkKey(cx, cy));
    }
  }
}
