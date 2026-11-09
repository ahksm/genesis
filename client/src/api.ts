// Типы и запросы по договору docs/api-v1.md. Поля и адреса — ровно как там.

/** cold — тело остыло, heat — перегрелось. */
export type Need = 'hunger' | 'thirst' | 'energy' | 'cold' | 'heat';
/** rest — лежит, не засыпая. */
export type AgentAction = 'idle' | 'move' | 'eat' | 'drink' | 'sleep' | 'rest';
export type SeasonId = 'spring' | 'summer' | 'autumn' | 'winter';
export type WeatherKind = 'clear' | 'cloudy' | 'rain' | 'storm' | 'snow' | 'fog' | 'heat';
/** fruiting — урожай за сезон, vegetative — отрастает, none — еды не даёт. */
export type PlantKind = 'fruiting' | 'vegetative' | 'none';
export type Feels = 'freezing' | 'cool' | 'comfortable' | 'hot' | 'overheating';
export type DeathCause = 'starvation' | 'dehydration' | 'exhaustion' | 'hypothermia' | 'heatstroke';

/** Машинное имя и слово по-русски: погода, время года. */
export interface Kind {
  id: string;
  name: string;
}

export interface Month {
  /** «апрель» */
  name: string;
  /** «апреля» — как в дате. */
  genitive: string;
  days: number;
  season: SeasonId;
}

export interface Season {
  id: SeasonId;
  name: string;
  /** Месяцы 1–12. */
  months: number[];
}

export interface Calendar {
  /** Дата и час такта 0; calendar_day — дней с 1 января 1-го года. */
  start: { calendar_day: number; hour: number; text: string };
  days_per_year: number;
  /** 12 месяцев с января. */
  months: Month[];
  seasons: Season[];
}

export interface Climate {
  id: string;
  name: string;
  /** Бывает ли мороз: лёд на мелкой воде, снег на земле. */
  freezes: boolean;
  /** Средняя температура в середине каждого месяца с января, десятые °C. */
  monthly_mean: number[];
  /** Размах суточного хода в ясный день, ±десятые °C. */
  diurnal_swing: number;
}

export interface Plant {
  /** Номер вида в /v1/layers/plants и в массивах еды /v1/stats. */
  index: number;
  id: string;
  name: string;
  kind: PlantKind | string;
  /** Сколько голода и жажды снимает единица еды (шкала 1 000 000). */
  hunger_relief: number;
  thirst_relief: number;
  /** Насколько прохладнее в тени на ярком солнце, десятые °C. */
  shade: number;
}

/** Как считать воздух в клетке: weather.air − max(высота, 0) × lapse_per_km / 10 000 (целая часть). */
export interface TemperatureRules {
  lapse_per_km: number;
  comfort_low: number;
  comfort_high: number;
  shade_light: number;
  shade_air: number;
}

/** Пороги воды, дм. */
export interface WaterRules {
  wade_depth: number;
  freeze_depth: number;
  stagnant_depth: number;
  stagnant_temp: number;
}

export interface WorldInfo {
  /** Случайный номер этого запуска программы (не ключ доступа). */
  instance: string;
  name: string;
  seed: number;
  salt: number;
  width: number;
  height: number;
  sea_level: number;
  max_elevation: number;
  max_food_cap: number;
  rules_version: number;
  brain: { name: string; version: number };
  created_by: string;
  ticks_per_hour: number;
  ticks_per_day: number;
  track_ticks: number;
  /** Профиль публикации мира: что в этом мире разрешено. */
  profile: { id: string; class: 'personal' | 'research' | 'public' | string; version: number };
  /** Хеш паспорта мира (/v1/manifest), 64 шестнадцатеричных знака. */
  manifest_hash: string;
  calendar: Calendar;
  climate: Climate;
  /** Виды растений по порядку номеров. */
  plants: Plant[];
  weather_kinds: Kind[];
  temperature: TemperatureRules;
  water: WaterRules;
  /** Сколько дней самое большее в одном ответе /v1/stats. */
  stats_max_days: number;
}

export interface WorldTime {
  year: number;
  day: number;
  hour: number;
  minute: number;
}

/** Дата кадра по календарю. */
export interface FrameDate {
  year: number;
  /** 1–12 */
  month: number;
  day: number;
  hour: number;
  minute: number;
  /** От 1. */
  day_of_year: number;
  /** Дней с 1 января 1-го года, как day в /v1/stats. */
  calendar_day: number;
  season: SeasonId;
  season_text: string;
  /** «12 апреля, 1-й год, 06:00» */
  text: string;
}

/** Погода сейчас. */
export interface Weather {
  kind: WeatherKind | string;
  text: string;
  /** Воздух на высоте 0, десятые °C. */
  air: number;
  /** 0 (тёмная ночь) – 1000 (полный день). */
  light: number;
  raining: boolean;
  snowing: boolean;
  storm: boolean;
}

/** Вода этого дня; version растёт, когда меняется слой /v1/layers/water. */
export interface WaterNow {
  /** На сколько дм уровень ниже самого влажного; 0 — котловины полны. */
  drop: number;
  frost: boolean;
  snow_cover: boolean;
  stagnant: boolean;
  version: number;
}

export interface Speed {
  requested: number;
  max: boolean;
  actual: number;
}

export interface FrameAgent {
  id: number;
  x: number;
  y: number;
  asleep: boolean;
  action: AgentAction | string;
  hunger: number;
  thirst: number;
  energy: number;
  health: number;
  need: Need | null;
}

export interface Frame {
  /** Тот же номер запуска, что в WorldInfo: другой — программа перезапущена. */
  instance: string;
  tick: number;
  time: WorldTime;
  time_text: string;
  date: FrameDate;
  weather: Weather;
  water: WaterNow;
  paused: boolean;
  speed: Speed;
  alive: number;
  dead: number;
  agents: FrameAgent[];
  last_link: { segment: number; hash: string } | null;
}

export type EventKind =
  | 'spawned'
  | 'fell_asleep'
  | 'woke_up'
  | 'collapsed'
  | 'ate'
  | 'drank'
  | 'need_critical'
  | 'need_relieved'
  | 'died'
  | 'command_applied'
  | 'command_rejected';

export interface WorldEvent {
  id: number;
  tick: number;
  time_text: string;
  agent: number | null;
  kind: EventKind | string;
  importance: number;
  text: string;
  cause: number | null;
  /** Номер команды у command_applied и command_rejected, иначе null. */
  command_id: number | null;
}

export interface WhyResponse {
  event: WorldEvent;
  chain: WorldEvent[];
  facts: string[];
}

export interface AgentDetail {
  id: number;
  alive: boolean;
  x: number;
  y: number;
  asleep: boolean;
  /** null у умершего: тело после смерти не хранится. */
  hunger: number | null;
  thirst: number | null;
  energy: number | null;
  health: number;
  /** Ниже — null у умершего. */
  action: AgentAction | string | null;
  action_text: string | null;
  /** Температура ядра, десятые °C (норма 370). */
  core_temp: number | null;
  /** Ощущаемая температура, десятые °C. */
  felt_temp: number | null;
  /** Насколько мокрый, 0–1000. */
  wet: number | null;
  feels: Feels | string | null;
  /** «мёрзнет», «прохладно», «комфортно», «жарко», «перегрев» */
  feels_text: string | null;
  born_tick: number;
  age_text: string;
  /** null у агента, умершего до этого запуска программы. */
  generation: number | null;
  memory: AgentMemory | null;
  recent_events: WorldEvent[];
  death: { tick: number; cause: DeathCause | string; text: string } | null;
}

/** Что агент знает о еде на вкус. */
export interface FoodKnown {
  species: number;
  id: string;
  name: string;
  /** Сколько голода уходит за кусок (шкала 1 000 000). */
  relief: number;
  /** По скольким кускам он это узнал. */
  bites: number;
}

export interface AgentMemory {
  water_places: number;
  food_places: number;
  /** Сколько запомненных мест с водой он потом увидел сухими. */
  water_dried: number;
  /** Где последний раз заснул. */
  home: { x: number; y: number } | null;
  /** Самые сытные первыми. */
  foods: FoodKnown[];
}

/** Среднее, наименьшее и наибольшее по дням. */
export interface Spread {
  mean: number[];
  min: number[];
  max: number[];
}

/** Сводка по дням (/v1/stats): все массивы — по значению на день, в порядке day. */
export interface Stats {
  /** Первый и последний день всей сводки мира; null, пока не кончился первый день. */
  first_day: number | null;
  last_day: number | null;
  /** Первый и последний день этого ответа; null, если дней нет. */
  from_day: number | null;
  to_day: number | null;
  max_days: number;
  species: Plant[];
  weather_kinds: Kind[];
  day: number[];
  date_text: string[];
  year: number[];
  month: number[];
  day_of_month: number[];
  alive: number[];
  births: number[];
  /** По всем причинам, нули тоже. */
  deaths: Record<DeathCause, number[]>;
  critical: number[];
  hunger: Spread;
  thirst: Spread;
  energy: Spread;
  health: Spread;
  /** Десятые °C. */
  core_temp: Spread;
  /** food[i] — единиц вида с index = i на всей карте в конце дня. */
  food: number[][];
  food_operator: number[];
  /** eaten[i] — единиц вида i, съеденных за день. */
  eaten: number[][];
  eaten_operator: number[];
  water_cells: number[];
  frozen_cells: number[];
  snow_cover: boolean[];
  /** Десятые °C, на высоте 0. */
  temp_min: number[];
  temp_mean: number[];
  temp_max: number[];
  rain_mm: number[];
  weather: Array<WeatherKind | string>;
}

/** Слой воды: 2·W·H байт (глубина в дм, потом отметки) и его версия. */
export interface WaterLayer {
  data: ArrayBuffer;
  /** Из заголовка X-Genesis-Water-Version; null, если заголовка нет. */
  version: number | null;
}

/** Отметки второй половины слоя воды. */
export const WATER_FROZEN = 1;
export const WATER_STAGNANT = 2;
export const WATER_SNOW = 4;
/** Номер вида в /v1/layers/plants, когда растения нет. */
export const NO_PLANT = 255;

/** x, y, флаги (бит 0 — спит, бит 1 — уже умер или ещё не родился). */
export type TrackEntry = [number, number, number];

export interface Track {
  from: number;
  to: number;
  agents: number[];
  frames: TrackEntry[][];
}

export type Command =
  | { type: 'add_food'; x: number; y: number; radius: number; units: number }
  | { type: 'set_regrowth'; percent: number }
  | { type: 'clear_food'; x: number; y: number; radius: number }
  | { type: 'spawn_agent'; x: number; y: number }
  | { type: 'tend_agent'; agent: number; need: Need };

export type ProposalStatus = 'pending' | 'queued' | 'rejected';

export interface Proposal {
  id: number;
  command: Command;
  summary: string;
  status: ProposalStatus | string;
  command_id: number | null;
  /** Что мир сделал с подтверждённой командой; null, пока неизвестно. */
  result: { applied: boolean; text: string; event: number } | null;
}

export type ControlBody =
  | { action: 'pause' }
  | { action: 'resume' }
  | { action: 'speed'; speed: number | 'max' }
  /** Только на паузе: прожить ticks тактов (1–1440) и остаться на паузе. */
  | { action: 'step'; ticks: number };

export interface ControlResponse {
  paused: boolean;
  speed: { requested: number; max: boolean };
}

/** `type` у отказа по профилю публикации мира (403). */
export const DISABLED_BY_PROFILE = 'disabled-by-publication-profile';

export class ApiError extends Error {
  readonly status: number;
  /** Поле `type` ответа, если есть: например DISABLED_BY_PROFILE. */
  readonly type: string | null;
  constructor(status: number, message: string, type: string | null = null) {
    super(message);
    this.status = status;
    this.type = type;
    this.name = 'ApiError';
  }

  get disabledByProfile(): boolean {
    return this.type === DISABLED_BY_PROFILE;
  }
}

/**
 * Текст ошибки для человека. Отказ по профилю — не сбой: объясняем, что так
 * настроен мир.
 */
export function errorText(e: unknown, fallback: string): string {
  if (!(e instanceof ApiError)) return fallback;
  if (e.disabledByProfile) {
    const text = e.message.charAt(0).toUpperCase() + e.message.slice(1);
    return `${text}. Профиль выбирают при создании мира, и потом он не меняется.`;
  }
  return e.message;
}

// ---- ключ доступа ----

const TOKEN_KEY = 'genesis.token';
let token: string | null = null;
const unauthorizedListeners: Array<() => void> = [];

/** Берёт ключ из адреса (#token=...), запоминает в sessionStorage и убирает из адреса. */
export function initToken(): string | null {
  const hash = location.hash.startsWith('#') ? location.hash.slice(1) : '';
  const fromHash = hash ? new URLSearchParams(hash).get('token') : null;
  if (fromHash) {
    token = fromHash;
    try {
      sessionStorage.setItem(TOKEN_KEY, fromHash);
    } catch {
      // sessionStorage может быть запрещён — ключ останется только в памяти.
    }
    history.replaceState(null, '', location.pathname + location.search);
  } else {
    try {
      token = sessionStorage.getItem(TOKEN_KEY);
    } catch {
      token = null;
    }
  }
  return token;
}

export function hasToken(): boolean {
  return token !== null && token !== '';
}

export function onUnauthorized(fn: () => void): void {
  unauthorizedListeners.push(fn);
}

// ---- запросы ----

const NETWORK_ERROR = 'Нет связи с программой genesis.';

function defaultErrorText(status: number): string {
  switch (status) {
    case 400:
      return 'Сервер не понял запрос.';
    case 401:
      return 'Нет доступа: ключ не подошёл.';
    case 403:
      return 'Сервер отказал в доступе.';
    case 404:
      return 'Не найдено.';
    case 409:
      return 'Уже сделано раньше.';
    case 422:
      return 'Неверные значения.';
    default:
      return `Ошибка сервера (${status}).`;
  }
}

async function errorFrom(res: Response): Promise<ApiError> {
  let text = defaultErrorText(res.status);
  let type: string | null = null;
  try {
    const body: unknown = await res.json();
    if (body && typeof body === 'object') {
      const { error, type: t } = body as { error?: unknown; type?: unknown };
      if (typeof error === 'string' && error.trim() !== '') text = error;
      if (typeof t === 'string') type = t;
    }
  } catch {
    // тело не JSON — оставляем общий текст
  }
  if (res.status === 401) for (const fn of unauthorizedListeners) fn();
  return new ApiError(res.status, text, type);
}

/** Вкладка устарела (программа перезапущена): больше никаких запросов. */
let retired = false;

export function retire(): void {
  retired = true;
}

async function send(path: string, init: RequestInit): Promise<Response> {
  if (retired) throw new ApiError(0, 'Эта вкладка устарела.');
  let res: Response;
  try {
    res = await fetch(path, { cache: 'no-store', ...init });
  } catch (e) {
    if (e instanceof DOMException && e.name === 'AbortError') throw e;
    throw new ApiError(0, NETWORK_ERROR);
  }
  if (!res.ok) throw await errorFrom(res);
  return res;
}

export async function getJson<T>(path: string, signal?: AbortSignal): Promise<T> {
  const res = await send(path, { headers: { Accept: 'application/json' }, ...(signal ? { signal } : {}) });
  return (await res.json()) as T;
}

export async function getBinary(path: string, signal?: AbortSignal): Promise<ArrayBuffer> {
  const res = await send(path, { headers: { Accept: 'application/octet-stream' }, ...(signal ? { signal } : {}) });
  return await res.arrayBuffer();
}

/** Как getBinary, но ещё и числовой заголовок ответа (null, если его нет). */
export async function getBinaryTagged(path: string, header: string, signal?: AbortSignal): Promise<{ data: ArrayBuffer; tag: number | null }> {
  const res = await send(path, { headers: { Accept: 'application/octet-stream' }, ...(signal ? { signal } : {}) });
  const raw = res.headers.get(header);
  const tag = raw !== null && /^\d+$/.test(raw) ? Number(raw) : null;
  return { data: await res.arrayBuffer(), tag };
}

export async function postJson<T>(path: string, body?: unknown): Promise<T> {
  if (!hasToken()) {
    for (const fn of unauthorizedListeners) fn();
    throw new ApiError(401, 'Нет ключа доступа.');
  }
  const res = await send(path, {
    method: 'POST',
    headers: {
      Accept: 'application/json',
      'Content-Type': 'application/json',
      'X-Genesis-Token': token ?? '',
    },
    body: body === undefined ? '{}' : JSON.stringify(body),
  });
  return (await res.json()) as T;
}

// ---- адреса API ----

export const api = {
  world: () => getJson<WorldInfo>('/v1/world'),
  manifest: () => getJson<Record<string, unknown>>('/v1/manifest'),
  terrain: () => getBinary('/v1/terrain'),
  foodLayer: (signal?: AbortSignal) => getBinary('/v1/layers/food', signal),
  /** Слой еды и такт, после которого он снят (X-Genesis-Tick). */
  foodLayerAt: async (signal?: AbortSignal) => {
    const { data, tag } = await getBinaryTagged('/v1/layers/food', 'X-Genesis-Tick', signal);
    return { data, tick: tag };
  },
  waterLayer: async (signal?: AbortSignal): Promise<WaterLayer> => {
    const { data, tag } = await getBinaryTagged('/v1/layers/water', 'X-Genesis-Water-Version', signal);
    return { data, version: tag };
  },
  /** Не меняется за жизнь мира: номер вида и богатство клетки. */
  plantsLayer: (signal?: AbortSignal) => getBinary('/v1/layers/plants', signal),
  trailLayer: (signal?: AbortSignal) => getBinary('/v1/layers/trail', signal),
  state: () => getJson<Frame>('/v1/state'),
  events: (q: { after?: number; min_importance?: number; limit?: number }) => {
    const p = new URLSearchParams();
    if (q.after !== undefined) p.set('after', String(q.after));
    if (q.min_importance !== undefined) p.set('min_importance', String(q.min_importance));
    if (q.limit !== undefined) p.set('limit', String(q.limit));
    return getJson<{ events: WorldEvent[] }>(`/v1/events?${p.toString()}`);
  },
  why: (eventId: number) => getJson<WhyResponse>(`/v1/events/${eventId}/why`),
  agent: (id: number, signal?: AbortSignal) => getJson<AgentDetail>(`/v1/agents/${id}`, signal),
  track: (from: number, to: number) => getJson<Track>(`/v1/track?from=${from}&to=${to}`),
  /** Календарные дни, включительно; без них — последние stats_max_days дней. */
  stats: (q: { from_day?: number; to_day?: number } = {}, signal?: AbortSignal) => {
    const p = new URLSearchParams();
    if (q.from_day !== undefined) p.set('from_day', String(q.from_day));
    if (q.to_day !== undefined) p.set('to_day', String(q.to_day));
    const qs = p.toString();
    return getJson<Stats>(qs ? `/v1/stats?${qs}` : '/v1/stats', signal);
  },
  control: (body: ControlBody) => postJson<ControlResponse>('/v1/control', body),
  propose: (command: Command) => postJson<Proposal>('/v1/proposals', { command }),
  proposals: () => getJson<{ proposals: Proposal[] }>('/v1/proposals'),
  confirm: (id: number) => postJson<Proposal>(`/v1/proposals/${id}/confirm`),
  reject: (id: number) => postJson<Proposal>(`/v1/proposals/${id}/reject`),
};

// ---- поток событий ----

export interface StreamHandlers {
  frame(frame: Frame): void;
  events(events: WorldEvent[]): void;
  /** true — поток работает; false — переподключаемся. */
  status(connected: boolean): void;
  /** Поток снова открылся после обрыва: дозапросить пропущенное. */
  reconnected(): void;
  /** Поток молчит больше 5 с: опрашивать /v1/state раз в 2 с. */
  poll(): void;
}

const FALLBACK_AFTER_MS = 5000;
const POLL_EVERY_MS = 2000;

export class Stream {
  private es: EventSource | null = null;
  private broken = false;
  private stopped = false;
  /** Поток закрывали, пока вкладка была скрыта: после открытия дозапросить пропущенное. */
  private resumed = false;
  private downSince: number | null = null;
  private watchdog: number | null = null;
  private lastPoll = 0;
  private reopenTimer: number | null = null;
  private readonly handlers: StreamHandlers;

  constructor(handlers: StreamHandlers) {
    this.handlers = handlers;
  }

  start(): void {
    document.addEventListener('visibilitychange', this.onVisibility);
    if (document.visibilityState !== 'hidden') this.open();
    this.watchdog = window.setInterval(() => this.tick(), 500);
  }

  get connected(): boolean {
    return this.es?.readyState === EventSource.OPEN && !this.broken;
  }

  /**
   * Скрытая вкладка не держит поток: браузер даёт на один адрес всего 6
   * соединений на все вкладки, и забытые вкладки не дали бы открыться новой.
   */
  private readonly onVisibility = (): void => {
    if (this.stopped) return;
    if (document.visibilityState === 'hidden') {
      this.close();
      this.handlers.status(false);
    } else if (this.es === null && this.reopenTimer === null) {
      this.resumed = true;
      this.open();
    }
  };

  private close(): void {
    this.es?.close();
    this.es = null;
    if (this.reopenTimer !== null) clearTimeout(this.reopenTimer);
    this.reopenTimer = null;
    this.broken = false;
    this.downSince = null;
  }

  private open(): void {
    this.reopenTimer = null;
    const es = new EventSource('/v1/stream');
    this.es = es;
    es.addEventListener('open', () => {
      if (this.es !== es) return;
      const again = this.broken || this.resumed;
      this.broken = false;
      this.resumed = false;
      this.downSince = null;
      this.handlers.status(true);
      if (again) this.handlers.reconnected();
    });
    es.addEventListener('frame', (ev) => {
      if (this.es !== es) return;
      const data = parseJson<Frame>((ev as MessageEvent<string>).data);
      if (data && typeof data.tick === 'number') this.handlers.frame(data);
    });
    es.addEventListener('events', (ev) => {
      if (this.es !== es) return;
      const data = parseJson<WorldEvent[]>((ev as MessageEvent<string>).data);
      if (Array.isArray(data) && data.length > 0) this.handlers.events(data);
    });
    es.addEventListener('error', () => {
      if (this.es !== es) return;
      if (!this.broken) {
        this.broken = true;
        this.downSince = performance.now();
        this.handlers.status(false);
      }
      // CLOSED — браузер сам больше не переподключится (например, ответ был не 200).
      if (es.readyState === EventSource.CLOSED && this.reopenTimer === null) {
        es.close();
        this.reopenTimer = window.setTimeout(() => this.open(), 3000);
      }
    });
  }

  private tick(): void {
    if (!this.broken || this.downSince === null) return;
    const now = performance.now();
    if (now - this.downSince < FALLBACK_AFTER_MS) return;
    if (now - this.lastPoll < POLL_EVERY_MS) return;
    this.lastPoll = now;
    this.handlers.poll();
  }

  /** Насовсем: например, вкладка устарела после перезапуска программы. */
  stop(): void {
    this.stopped = true;
    this.close();
    document.removeEventListener('visibilitychange', this.onVisibility);
    if (this.watchdog !== null) clearInterval(this.watchdog);
    this.watchdog = null;
  }
}

function parseJson<T>(text: string): T | null {
  try {
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}

/** Номер команды из события command_applied / command_rejected. */
export function commandIdOf(ev: WorldEvent): number | null {
  return typeof ev.command_id === 'number' ? ev.command_id : null;
}
