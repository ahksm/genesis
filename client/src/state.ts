// Общее состояние страницы и простая рассылка изменений между модулями.

import type { Frame, FrameAgent, WorldEvent, WorldInfo } from './api';

type Handler<T> = (value: T) => void;

export class Emitter<M extends object> {
  private handlers = new Map<keyof M, Set<Handler<never>>>();

  on<K extends keyof M>(key: K, fn: Handler<M[K]>): () => void {
    let set = this.handlers.get(key);
    if (!set) {
      set = new Set();
      this.handlers.set(key, set);
    }
    set.add(fn as Handler<never>);
    return () => set.delete(fn as Handler<never>);
  }

  emit<K extends keyof M>(key: K, value: M[K]): void {
    const set = this.handlers.get(key);
    if (!set) return;
    for (const fn of set) (fn as Handler<M[K]>)(value);
  }
}

export type AuthState = 'ok' | 'missing' | 'rejected';
/** The view of the workspace; the agent record (inspector) is beside every view. */
export type TabName = 'map' | 'agents' | 'events' | 'stats' | 'chronicle' | 'species' | 'console';

interface StoreEvents {
  frame: Frame;
  select: { id: number | null; center: boolean };
  auth: AuthState;
  connection: boolean;
  offline: boolean;
  events: WorldEvent[];
  tab: TabName;
  inspector: boolean;
  replay: { active: boolean; tick: number };
  /** Команда консоли выключена профилем публикации: тип команды и текст отказа. */
  off: { type: string; text: string };
}

const MAX_EVENTS = 5000;
/** Насколько тактов кадр может уйти назад, прежде чем мы сочтём это перезапуском программы. */
const RESTART_BACK = 5;

export class Store extends Emitter<StoreEvents> {
  world: WorldInfo | null = null;
  frame: Frame | null = null;
  selected: number | null = null;
  auth: AuthState = 'missing';
  connected = false;
  /** Ни поток, ни опрос не отвечают: программа, видимо, остановлена. */
  offline = false;
  /** The workspace opens on the map. */
  tab: TabName = 'map';
  /** The agent record beside the workspace is shown. */
  inspector = true;
  replay = { active: false, tick: 0 };
  /** Команды, которые профиль публикации мира выключил (узнаём по отказу 403): тип → текст отказа. */
  readonly off = new Map<string, string>();

  /** События от важности 1, по возрастанию id. */
  readonly events: WorldEvent[] = [];
  private eventIds = new Set<number>();
  lastEventId = 0;

  private agentIndex = new Map<number, FrameAgent>();
  /** Такт последнего отброшенного ответа опроса, который был «в прошлом». */
  private pollBehind: number | null = null;

  get controlsEnabled(): boolean {
    return this.auth === 'ok' && !this.offline;
  }

  /**
   * Новый кадр. Кадр старше текущего отбрасывается: это запоздавший ответ.
   * Исключение — перезапуск программы (такт сильно ушёл назад): кадру из
   * потока верим сразу, а ответу опроса /v1/state — только если и следующий
   * ответ опроса тоже «в прошлом», иначе одиночный запоздалый ответ на миг
   * откатил бы часы и жетоны назад.
   */
  setFrame(frame: Frame, source: 'stream' | 'poll' = 'stream'): void {
    const cur = this.frame;
    if (cur && frame.tick < cur.tick) {
      if (cur.tick - frame.tick <= RESTART_BACK) return;
      if (source === 'poll' && (this.pollBehind === null || frame.tick < this.pollBehind)) {
        this.pollBehind = frame.tick;
        return;
      }
    }
    this.pollBehind = null;
    this.frame = frame;
    this.agentIndex.clear();
    for (const a of frame.agents) this.agentIndex.set(a.id, a);
    this.emit('frame', frame);
  }

  agent(id: number): FrameAgent | undefined {
    return this.agentIndex.get(id);
  }

  select(id: number | null, center = false): void {
    this.selected = id;
    this.emit('select', { id, center });
  }

  setAuth(auth: AuthState): void {
    if (this.auth === auth) return;
    this.auth = auth;
    this.emit('auth', auth);
  }

  setConnected(connected: boolean): void {
    if (this.connected === connected) return;
    this.connected = connected;
    this.emit('connection', connected);
  }

  setOffline(offline: boolean): void {
    if (this.offline === offline) return;
    this.offline = offline;
    this.emit('offline', offline);
  }

  setTab(tab: TabName): void {
    this.tab = tab;
    this.emit('tab', tab);
  }

  /** Show the agent record (it stays beside whatever view is open). */
  inspect(open = true): void {
    if (this.inspector === open) return;
    this.inspector = open;
    this.emit('inspector', open);
  }

  /** Профиль мира не разрешает команду этого типа (профиль не меняется за жизнь мира). */
  setOff(type: string, text: string): void {
    if (this.off.get(type) === text) return;
    this.off.set(type, text);
    this.emit('off', { type, text });
  }

  setReplay(active: boolean, tick: number): void {
    this.replay = { active, tick };
    this.emit('replay', this.replay);
  }

  /** Добавляет события без повторов; рассылает только новые, по возрастанию id. */
  addEvents(incoming: WorldEvent[]): void {
    const fresh = incoming.filter((e) => typeof e.id === 'number' && !this.eventIds.has(e.id));
    if (fresh.length === 0) return;
    fresh.sort((a, b) => a.id - b.id);
    for (const e of fresh) this.eventIds.add(e.id);
    const first = fresh[0];
    const inOrder = first !== undefined && first.id > this.lastEventId;
    this.events.push(...fresh);
    if (!inOrder) this.events.sort((a, b) => a.id - b.id);
    // Смерти не вытесняются: их немного, а список «Смерти» должен быть полным.
    let over = this.events.length - MAX_EVENTS;
    if (over > 0) {
      const kept = this.events.filter((e) => {
        if (over > 0 && e.kind !== 'died') {
          over--;
          this.eventIds.delete(e.id);
          return false;
        }
        return true;
      });
      this.events.length = 0;
      for (const e of kept) this.events.push(e);
    }
    const last = this.events[this.events.length - 1];
    if (last) this.lastEventId = Math.max(this.lastEventId, last.id);
    this.emit('events', fresh);
  }
}

export const store = new Store();
