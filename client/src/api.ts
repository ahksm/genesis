// Типы и запросы по договору docs/api-v1.md. Поля и адреса — ровно как там.

export type Need = 'hunger' | 'thirst' | 'energy';
export type AgentAction = 'idle' | 'move' | 'eat' | 'drink' | 'sleep';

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
}

export interface WorldTime {
  year: number;
  day: number;
  hour: number;
  minute: number;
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
  born_tick: number;
  age_text: string;
  /** null у агента, умершего до этого запуска программы. */
  generation: number | null;
  memory: { water_places: number; food_places: number } | null;
  recent_events: WorldEvent[];
  death: { tick: number; cause: string; text: string } | null;
}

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
