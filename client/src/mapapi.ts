// Договор карты без края (docs/plan-planet-stage1.md, раздел 7.1): ВСЕ числа,
// раскладки байтов, пределы и имена параметров четырёх адресов карты лежат
// здесь и только здесь. Учебный сервер (mock/server.mjs, раздел «договор
// карты») повторяет этот файл; настоящий сервер (genesis-view) строит те же
// ответы. Двоичные ответы — little-endian.
//
//   GET /v1/map/discovered[?since=<version>][&after=cx:cy]
//   GET /v1/map/chunk/{cx}/{cy}[?reveal=1]
//   GET /v1/map/live?chunks=cx:cy,…[&reveal=1]
//   GET /v1/map/coarse?cx0=&cy0=&w=&h=[&reveal=1]

/** Сторона участка, метров (WorldInfo.map.cell_m). */
export const CELL_M = 75;
/** Сторона квадрата мира, участков (WorldInfo.map.chunk). */
export const CHUNK_N = 64;
export const CHUNK_CELLS = CHUNK_N * CHUNK_N;
/** Сторона блока карты открытий, участков (WorldInfo.map.block): 600 м. */
export const BLOCK_N = 8;
/** Блоков на сторону квадрата: маска открытий квадрата — 8 байт по 8 бит. */
export const BLOCKS = CHUNK_N / BLOCK_N;
/** Дальше этого от нуля координат мира нет (участков): |x|, |y| ≤ MAX_COORD, команды принимают и сам предел. */
export const MAX_COORD = 1 << 24;
/** Самый дальний квадрат: −MAX_CHUNK − 1 ≤ cx, cy ≤ MAX_CHUNK (262 144); на западе и севере агент на пределе видит ещё один квадрат. */
export const MAX_CHUNK = MAX_COORD / CHUNK_N;

// ---- /v1/map/chunk/{cx}/{cy} ----

export const CHUNK_MAGIC = 'GNCK';
export const CHUNK_VERSION = 1;
/** "GNCK", u16 версия, u16 N, i32 cx, i32 cy. */
export const CHUNK_HEADER = 16;
/** Байт на участок: высота i32 и шесть слоёв u8. */
export const CHUNK_CELL_BYTES = 10;
export const CHUNK_BYTES = CHUNK_HEADER + CHUNK_CELL_BYTES * CHUNK_CELLS; // 40 976
/** Вида нет (слой species). */
export const NO_SPECIES = 255;

// ---- /v1/map/live ----

export const LIVE_MAGIC = 'GNLV';
export const LIVE_VERSION = 1;
/** "GNLV", u16 версия, u16 N, u64 такт, u32 версия воды, u16 число квадратов, u16 0. */
export const LIVE_HEADER = 24;
/** i32 cx, i32 cy и четыре слоя по 4 096 u8: еда, глубина воды, отметки, тропы. */
export const LIVE_ENTRY = 8 + 4 * CHUNK_CELLS;
/** Сколько квадратов самое большее в одном запросе; больше — 400. */
export const LIVE_MAX_CHUNKS = 16;
/** Отметки воды. */
export const FLAG_ICE = 1;
export const FLAG_STAGNANT = 2;
export const FLAG_SNOW = 4;
/** Тропы: 255 × √(min(посещений, 24) / 24), не меньше 1 там, где ходили. */
export const TRAIL_VISITS_FULL = 24;

// ---- /v1/map/coarse ----

export const COARSE_MAGIC = 'GNCO';
export const COARSE_VERSION = 1;
/** "GNCO", u16 версия, u16 N, i32 cx0, i32 cy0, u16 w, u16 h. */
export const COARSE_HEADER = 20;
/** Самая большая сторона прямоугольника в квадратах. */
export const COARSE_MAX_SIDE = 16;
/** Байт на блок: средняя высота i16 (метры), вода u8, преобладающий вид u8. */
export const COARSE_BLOCK_BYTES = 4;
export const COARSE_CHUNK_BYTES = BLOCKS * BLOCKS * COARSE_BLOCK_BYTES; // 256
/** Вода блока — число участков-котловин, от 0 до 64 (CoarseBlock.water). */
export const COARSE_WATER_FULL = 64;
/** Байт присутствия квадрата. */
export const COARSE_ABSENT = 0;
export const COARSE_FULL = 1;
/** Только рельеф (неоткрытый квадрат для того, кому можно видеть всю местность). */
export const COARSE_RELIEF = 2;

// ---- /v1/map/discovered ----

/** Сколько записей самое большее в одном ответе; дальше — next и after. */
export const DISCOVERED_MAX_ENTRIES = 4096;

// Отказы адресов карты (как отвечает genesis-view):
//   400 — номер квадрата не целое число; квадрат вне −MAX_CHUNK − 1…MAX_CHUNK; в chunks не от 1 до
//         LIVE_MAX_CHUNKS пар cx:cy; w или h не от 1 до COARSE_MAX_SIDE; последний квадрат
//         прямоугольника (cx0 + w − 1, cy0 + h − 1) вне этих пределов;
//   401 — reveal=1 у /v1/map/chunk без ключа владельца;
//   403 — type ERR_UNDISCOVERED: квадрат ещё никто не видел, а reveal=1 не просили;
//         type ERR_PROFILE: ключ есть, но профиль публикации не разрешает смотреть неоткрытое.
// /v1/map/live неоткрытый квадрат молча пропускает, /v1/map/coarse отмечает COARSE_ABSENT.
/** Виды отказов (поле type ответа об ошибке). */
export const ERR_UNDISCOVERED = 'undiscovered';
export const ERR_PROFILE = 'disabled-by-publication-profile';

/** WorldInfo.map. */
export interface MapInfo {
  cell_m: number;
  chunk: number;
  block: number;
  /** Участок, вокруг которого появились первые агенты: «старт» страницы. */
  start: { x: number; y: number };
  source: { kind: string; version: number };
  /** С какой «неровности» участка шаг вниз опасен, дм: там сцена рисует обрыв. */
  fall_drop_dm: number;
  max_food_cap: number;
  /** Этому посетителю можно смотреть ещё не открытую местность (reveal=1). */
  reveal: boolean;
  /** Where on the Earth the patches lie; null off the Earth (see geo.ts). */
  geo: GeoInfo | null;
}

/** WorldInfo.map.geo. */
export interface GeoInfo {
  projection: string;
  radius_m: number;
  origin_lat: number;
  origin_lon: number;
  patch_m: number;
  region: string;
  places: { name: string; kind: string; lat: number; lon: number }[];
}

/** Frame.map: страница перезапрашивает карту открытий, когда version растёт. */
export interface FrameMap {
  version: number;
  chunks: number;
}

/** Запись карты открытий: cx, cy, такт первой встречи, кем, маска блоков (16 шестнадцатеричных знаков). */
export type DiscoveredEntry = [number, number, number, number, string];

export interface DiscoveredAnswer {
  /** Число открытых блоков в мире (переживает перезапуск). */
  version: number;
  tick: number;
  full: boolean;
  /** Включительно; null, пока не открыто ничего. */
  bounds: { cx0: number; cy0: number; cx1: number; cy1: number } | null;
  chunks: DiscoveredEntry[];
  /** Осталось ещё: продолжать с after=cx:cy. */
  next?: [number, number];
}

/** Неизменная часть квадрата. */
export interface StaticChunk {
  cx: number;
  cy: number;
  /** Высота участка, дм над уровнем моря. */
  elevation: Int32Array;
  /** Глубина воды в самый влажный день, дм; 0 — суша. */
  basin: Uint8Array;
  /** Самый большой резкий перепад внутри участка, дм (255 — 25,5 м и больше). */
  rugged: Uint8Array;
  hillshade: Uint8Array;
  /** Номер вида растения или NO_SPECIES. */
  species: Uint8Array;
  richness: Uint8Array;
  foodCap: Uint8Array;
}

/** Меняющаяся часть квадрата на один такт. */
export interface LiveChunk {
  cx: number;
  cy: number;
  /** Единиц еды (255 — столько или больше). */
  food: Uint8Array;
  /** Глубина воды сейчас, дм. */
  depth: Uint8Array;
  /** Отметки FLAG_*. */
  flags: Uint8Array;
  trail: Uint8Array;
}

export interface LiveAnswer {
  tick: number;
  waterVersion: number;
  chunks: LiveChunk[];
}

/** Грубая карта квадрата: по блоку 8 × 8 участков. */
export interface CoarseChunk {
  cx: number;
  cy: number;
  /** COARSE_ABSENT, COARSE_FULL или COARSE_RELIEF. */
  presence: number;
  /** 64 блока по четыре байта (COARSE_BLOCK_BYTES); null у отсутствующего. */
  blocks: Uint8Array | null;
}

export interface CoarseAnswer {
  cx0: number;
  cy0: number;
  w: number;
  h: number;
  chunks: CoarseChunk[];
}

export class MapFormatError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'MapFormatError';
  }
}

// ---- адреса ----

const rv = (reveal: boolean): string => (reveal ? 'reveal=1' : '');
const join = (path: string, parts: string[]): string => {
  const q = parts.filter((p) => p !== '').join('&');
  return q ? `${path}?${q}` : path;
};

export function discoveredUrl(since?: number, after?: [number, number]): string {
  return join('/v1/map/discovered', [since === undefined ? '' : `since=${since}`, after ? `after=${after[0]}:${after[1]}` : '']);
}

export function chunkUrl(cx: number, cy: number, reveal: boolean): string {
  return join(`/v1/map/chunk/${cx}/${cy}`, [rv(reveal)]);
}

/** list — от 1 до LIVE_MAX_CHUNKS квадратов. */
export function liveUrl(list: ReadonlyArray<readonly [number, number]>, reveal: boolean): string {
  return join('/v1/map/live', [`chunks=${list.map(([cx, cy]) => `${cx}:${cy}`).join(',')}`, rv(reveal)]);
}

/** w, h — не больше COARSE_MAX_SIDE. */
export function coarseUrl(cx0: number, cy0: number, w: number, h: number, reveal: boolean): string {
  return join('/v1/map/coarse', [`cx0=${cx0}`, `cy0=${cy0}`, `w=${w}`, `h=${h}`, rv(reveal)]);
}

// ---- разбор ----

function magicOf(dv: DataView): string {
  return String.fromCharCode(dv.getUint8(0), dv.getUint8(1), dv.getUint8(2), dv.getUint8(3));
}

function head(buf: ArrayBuffer, magic: string, version: number, header: number): DataView {
  if (buf.byteLength < header) throw new MapFormatError(`ответ слишком короткий (${buf.byteLength} байт)`);
  const dv = new DataView(buf);
  if (magicOf(dv) !== magic) throw new MapFormatError(`нет метки ${magic} в начале`);
  const v = dv.getUint16(4, true);
  if (v !== version) throw new MapFormatError(`неизвестная версия ${v}, ожидалась ${version}`);
  const n = dv.getUint16(6, true);
  if (n !== CHUNK_N) throw new MapFormatError(`сторона квадрата ${n}, ожидалась ${CHUNK_N}`);
  return dv;
}

/** Ответ /v1/map/chunk: 16 + 10 × 4 096 байт. */
export function parseChunk(buf: ArrayBuffer): StaticChunk {
  const dv = head(buf, CHUNK_MAGIC, CHUNK_VERSION, CHUNK_HEADER);
  if (buf.byteLength !== CHUNK_BYTES) throw new MapFormatError(`размер ${buf.byteLength} байт, ожидалось ${CHUNK_BYTES}`);
  const n = CHUNK_CELLS;
  const elevation = new Int32Array(n);
  for (let i = 0; i < n; i++) elevation[i] = dv.getInt32(CHUNK_HEADER + 4 * i, true);
  const plane = (k: number): Uint8Array => new Uint8Array(buf.slice(CHUNK_HEADER + 4 * n + k * n, CHUNK_HEADER + 4 * n + (k + 1) * n));
  return {
    cx: dv.getInt32(8, true),
    cy: dv.getInt32(12, true),
    elevation,
    basin: plane(0),
    rugged: plane(1),
    hillshade: plane(2),
    species: plane(3),
    richness: plane(4),
    foodCap: plane(5),
  };
}

/** Ответ /v1/map/live: 24 байта и по 8 + 4 × 4 096 на каждый отданный квадрат. */
export function parseLive(buf: ArrayBuffer): LiveAnswer {
  const dv = head(buf, LIVE_MAGIC, LIVE_VERSION, LIVE_HEADER);
  const tick = Number(dv.getBigUint64(8, true));
  const waterVersion = dv.getUint32(16, true);
  const count = dv.getUint16(20, true);
  if (buf.byteLength !== LIVE_HEADER + count * LIVE_ENTRY) {
    throw new MapFormatError(`размер ${buf.byteLength} байт, а для ${count} квадратов нужно ${LIVE_HEADER + count * LIVE_ENTRY}`);
  }
  const n = CHUNK_CELLS;
  const chunks: LiveChunk[] = [];
  for (let k = 0; k < count; k++) {
    const at = LIVE_HEADER + k * LIVE_ENTRY;
    const plane = (p: number): Uint8Array => new Uint8Array(buf.slice(at + 8 + p * n, at + 8 + (p + 1) * n));
    chunks.push({ cx: dv.getInt32(at, true), cy: dv.getInt32(at + 4, true), food: plane(0), depth: plane(1), flags: plane(2), trail: plane(3) });
  }
  return { tick, waterVersion, chunks };
}

/** Ответ /v1/map/coarse: 20 байт, затем по квадрату байт присутствия и (если он есть) 64 блока × 4 байта. */
export function parseCoarse(buf: ArrayBuffer): CoarseAnswer {
  const dv = head(buf, COARSE_MAGIC, COARSE_VERSION, COARSE_HEADER);
  const cx0 = dv.getInt32(8, true);
  const cy0 = dv.getInt32(12, true);
  const w = dv.getUint16(16, true);
  const h = dv.getUint16(18, true);
  if (w < 1 || h < 1 || w > COARSE_MAX_SIDE || h > COARSE_MAX_SIDE) throw new MapFormatError(`прямоугольник ${w}×${h} квадратов`);
  const chunks: CoarseChunk[] = [];
  let at = COARSE_HEADER;
  for (let j = 0; j < h; j++) {
    for (let i = 0; i < w; i++) {
      if (at >= buf.byteLength) throw new MapFormatError('ответ оборван');
      const presence = dv.getUint8(at);
      at += 1;
      let blocks: Uint8Array | null = null;
      if (presence !== COARSE_ABSENT) {
        if (at + COARSE_CHUNK_BYTES > buf.byteLength) throw new MapFormatError('ответ оборван');
        blocks = new Uint8Array(buf.slice(at, at + COARSE_CHUNK_BYTES));
        at += COARSE_CHUNK_BYTES;
      }
      chunks.push({ cx: cx0 + i, cy: cy0 + j, presence, blocks });
    }
  }
  if (at !== buf.byteLength) throw new MapFormatError(`лишние ${buf.byteLength - at} байт в конце`);
  return { cx0, cy0, w, h, chunks };
}

/** Средняя высота блока грубой карты, метры. */
export function coarseElevation(blocks: Uint8Array, b: number): number {
  const v = (blocks[b * 4] ?? 0) | ((blocks[b * 4 + 1] ?? 0) << 8);
  return v >= 32768 ? v - 65536 : v;
}

/** Маска блоков квадрата из 16 шестнадцатеричных знаков: байт — ряд с севера, бит 0 — запад. */
export function parseMask(hex: string): Uint8Array {
  const out = new Uint8Array(BLOCKS);
  for (let r = 0; r < BLOCKS; r++) out[r] = parseInt(hex.slice(r * 2, r * 2 + 2), 16) || 0;
  return out;
}

// ---- координаты ----

/** Квадрат участка (деление с округлением вниз: годится и для отрицательных). */
export function chunkOf(v: number): number {
  return Math.floor(v / CHUNK_N);
}

/** Ключ квадрата одним числом (квадраты дальше ±2²⁰ не встречаются: это 5 млн км). */
export function chunkKey(cx: number, cy: number): number {
  return (cy + 1048576) * 2097152 + (cx + 1048576);
}

export function keyChunk(key: number): [number, number] {
  const cx = (key % 2097152) - 1048576;
  return [cx, Math.floor(key / 2097152) - 1048576];
}

// ---- метры и километры ----

function ru(v: number, digits: number): string {
  return v.toFixed(digits).replace('.', ',');
}

/**
 * «450 м», «3,2 км», «157 км»: расстояние в участках словами. `compact` — для
 * тесных мест (список агентов): от 10 км без десятых, «57 км».
 */
export function distanceText(cells: number, compact = false): string {
  const m = Math.abs(cells) * CELL_M;
  if (m < 1000) return `${Math.round(m / 5) * 5} м`;
  const km = m / 1000;
  return km < (compact ? 10 : 100) ? `${ru(km, 1)} км` : `${Math.round(km)} км`;
}

/** Расстояние между участками по прямой, словами. */
export function distanceBetween(ax: number, ay: number, bx: number, by: number, compact = false): string {
  return distanceText(Math.hypot(ax - bx, ay - by), compact);
}

/**
 * Где участок относительно старта: «3,2 км к востоку, 1,1 км к северу от
 * старта»; у самого старта — «у старта». Ось y растёт к югу.
 */
export function fromStartText(x: number, y: number, start: { x: number; y: number }): string {
  const dx = x - start.x;
  const dy = y - start.y;
  const parts: string[] = [];
  if (dx !== 0) parts.push(`${distanceText(dx)} к ${dx > 0 ? 'востоку' : 'западу'}`);
  if (dy !== 0) parts.push(`${distanceText(dy)} к ${dy > 0 ? 'югу' : 'северу'}`);
  return parts.length === 0 ? 'у старта' : `${parts.join(', ')} от старта`;
}
