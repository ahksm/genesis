// Нижняя полоса: перемотка по хранимой дорожке (/v1/track) и режим «Повтор».

import { api, ApiError, TRACK_ABSENT, TRACK_ASLEEP, TRACK_CARRIED, TRACK_INJURED, TRACK_SICK, type Frame, type TrackEntry, type WorldInfo } from './api';
import { WorldCalendar } from './calendar';
import { byId, setText } from './dom';
import { pad2 } from './format';
import { store } from './state';

const CHUNK = 1440;

interface TrackTick {
  agents: number[];
  entries: TrackEntry[];
}

export interface ReplayAgent {
  id: number;
  x: number;
  y: number;
  asleep: boolean;
  hidden: boolean;
  sick: boolean;
  injured: boolean;
  /** Его несут на руках. */
  carried: boolean;
}

export interface TimelineCallbacks {
  /** Показать агентов на прошлом такте (null — данных пока нет). */
  show(agents: ReplayAgent[] | null, tick: number): void;
  /** Вернуться к живой картинке. */
  live(): void;
}

/** Время прошлого такта, отсчитанное от последнего кадра: «22 июля, 10-й год, 04:35». */
function timeTextAt(tick: number, frame: Frame, world: WorldInfo, cal: WorldCalendar): string {
  const tph = world.ticks_per_hour;
  const tpd = world.ticks_per_day;
  if (frame.date) {
    const ref = frame.date.hour * tph + Math.round((frame.date.minute * tph) / 60);
    const target = ref - (frame.tick - tick);
    const shift = Math.floor(target / tpd);
    const ofDay = target - shift * tpd;
    return cal.dateTimeText(frame.date.calendar_day + shift, Math.floor((ofDay * 60) / tph));
  }
  // Кадр без даты (старый сервер): год и день года.
  const refOfDay = frame.time.hour * tph + Math.round((frame.time.minute * tph) / 60);
  const target = refOfDay - (frame.tick - tick);
  const dayShift = Math.floor(target / tpd);
  const ofDay = target - dayShift * tpd;
  let day = frame.time.day + dayShift;
  let year = frame.time.year;
  while (day < 1 && year > 1) {
    year -= 1;
    day += 365;
  }
  if (day < 1) day = 1;
  const hour = Math.floor(ofDay / tph);
  const minute = Math.floor(((ofDay % tph) * 60) / tph);
  return `год ${year}, день ${day}, ${pad2(hour)}:${pad2(minute)}`;
}

function agoText(ticks: number, world: WorldInfo): string {
  if (ticks <= 0) return 'сейчас';
  const minutes = Math.round((ticks * 60) / world.ticks_per_hour);
  const d = Math.floor(minutes / 1440);
  const h = Math.floor((minutes % 1440) / 60);
  const m = minutes % 60;
  const parts: string[] = [];
  if (d) parts.push(`${d} дн`);
  if (h) parts.push(`${h} ч`);
  if (m || parts.length === 0) parts.push(`${m} мин`);
  return `${parts.join(' ')} назад`;
}

function spanText(ticks: number, world: WorldInfo): string {
  if (ticks === world.ticks_per_day) return 'за последние сутки';
  const ago = agoText(ticks, world).replace(/ назад$/, '');
  return `за последние ${ago}`;
}

/** Где кончаются данные сервера: на кадре `at` у него не было тактов новее `tick`. */
interface TrackEdge {
  tick: number;
  at: number;
}

export class Timeline {
  private readonly world: WorldInfo;
  private readonly cal: WorldCalendar;
  private readonly cb: TimelineCallbacks;
  private readonly slider = byId<HTMLInputElement>('tl-slider');
  private readonly label = byId('tl-label');
  private readonly playBtn = byId<HTMLButtonElement>('tl-play');
  private readonly liveBtn = byId<HTMLButtonElement>('tl-live');
  private readonly mode = byId('tl-mode');
  private readonly badge = byId('replay-badge');
  private readonly cache = new Map<number, TrackTick>();
  private replay = false;
  private tick = 0;
  private playing = false;
  private raf = 0;
  private error: string | null = null;
  /** Короткая заметка в живом режиме (например, «дорожка пока пуста»). */
  private liveNote: string | null = null;
  /** Один запрос дорожки за раз. */
  private inflight = false;
  /** После ошибки не спрашиваем сервер до этого момента (performance.now()). */
  private retryAt = 0;
  /** Самый ранний такт, который сервер ещё хранит (узнаём, когда он обрезает «from»). */
  private storedFirst: number | null = null;
  /** Последний такт, который был у сервера (узнаём, когда он обрезает «to»). */
  private edge: TrackEdge | null = null;
  private lastFrameTick = -1;
  /** Растёт при перезапуске мира: ответ на старый запрос дорожки тогда выбрасываем. */
  private generation = 0;

  constructor(world: WorldInfo, cb: TimelineCallbacks) {
    this.world = world;
    this.cal = new WorldCalendar(world.calendar);
    this.cb = cb;
    this.slider.addEventListener('input', () => this.seek(Number(this.slider.value)));
    this.playBtn.addEventListener('click', () => this.togglePlay());
    this.liveBtn.addEventListener('click', () => this.goLive());
    store.on('frame', (f) => this.onFrame(f));
    this.render();
  }

  get active(): boolean {
    return this.replay;
  }

  /**
   * Ползунок: справа — живой кадр, слева — самый ранний хранимый такт.
   * Сервер может писать дорожку с отставанием (последний такт дорожки
   * меньше такта кадра), поэтому правый край — это «сейчас», а не такт дорожки.
   */
  private range(): { min: number; max: number } {
    const f = store.frame;
    const max = f ? f.tick : 0;
    let min = Math.max(0, max - Math.max(1, this.world.track_ticks) + 1);
    if (this.storedFirst !== null) min = Math.max(min, Math.min(this.storedFirst, max));
    return { min, max };
  }

  private frameTick(): number {
    return store.frame?.tick ?? 0;
  }

  /** Такта нет на сервере и до нового кадра не появится. */
  private unavailable(t: number): boolean {
    if (this.storedFirst !== null && t < this.storedFirst) return true;
    return this.edge !== null && t > this.edge.tick && this.frameTick() <= this.edge.at;
  }

  private onFrame(f: Frame): void {
    if (f.tick < this.lastFrameTick) this.reset();
    this.lastFrameTick = f.tick;
    if (this.liveNote !== null && this.edge !== null && f.tick > this.edge.at) this.liveNote = null;
    const { min } = this.range();
    for (const t of this.cache.keys()) if (t < min) this.cache.delete(t);
    if (this.replay && this.tick < min) {
      this.tick = min;
      this.showTick();
    }
    if (!this.replay) this.tick = f.tick;
    this.render();
  }

  /** Мир начался заново (программу перезапустили): старая дорожка не годится. */
  private reset(): void {
    this.generation++;
    this.cache.clear();
    this.storedFirst = null;
    this.edge = null;
    this.error = null;
    this.liveNote = null;
    this.goLive();
  }

  private seek(tick: number): void {
    const { min, max } = this.range();
    const t = Math.max(min, Math.min(max, Math.round(tick)));
    // Правый край ползунка — живая картинка.
    if (t >= max) {
      this.goLive();
      return;
    }
    if (!this.replay) {
      this.replay = true;
      this.liveNote = null;
    }
    this.tick = t;
    this.showTick();
    this.render();
  }

  private agentsAt(data: TrackTick): ReplayAgent[] {
    const agents: ReplayAgent[] = [];
    data.agents.forEach((id, i) => {
      const e = data.entries[i];
      if (!e) return;
      agents.push({
        id,
        x: e[0],
        y: e[1],
        asleep: (e[2] & TRACK_ASLEEP) !== 0,
        hidden: (e[2] & TRACK_ABSENT) !== 0,
        sick: (e[2] & TRACK_SICK) !== 0,
        injured: (e[2] & TRACK_INJURED) !== 0,
        carried: (e[2] & TRACK_CARRIED) !== 0,
      });
    });
    return agents;
  }

  private showTick(): void {
    store.setReplay(true, this.tick);
    const data = this.cache.get(this.tick);
    if (data) {
      this.cb.show(this.agentsAt(data), this.tick);
      return;
    }
    this.cb.show(null, this.tick);
    if (this.unavailable(this.tick)) this.snapToStored();
    else void this.load(this.tick);
  }

  /** Нужного такта у сервера нет: показываем ближайший хранимый. */
  private snapToStored(): void {
    let t: number;
    if (this.storedFirst !== null && this.tick < this.storedFirst) {
      t = this.storedFirst;
    } else if (this.edge !== null && this.tick > this.edge.tick) {
      if (this.playing || this.edge.tick < this.range().min) {
        // Повтор дошёл до последнего записанного такта — дальше только живая картинка.
        this.goLive();
        return;
      }
      t = this.edge.tick;
    } else {
      return;
    }
    this.tick = t;
    store.setReplay(true, t);
    const data = this.cache.get(t);
    if (data) this.cb.show(this.agentsAt(data), t);
    else if (!this.unavailable(t)) void this.load(t);
    this.render();
  }

  /** Запрашивает кусок дорожки вокруг такта (не больше 1 440 тактов за раз, один запрос за раз). */
  private async load(tick: number): Promise<void> {
    if (this.inflight || performance.now() < this.retryAt || this.unavailable(tick)) return;
    const { min, max } = this.range();
    const span = Math.min(CHUNK, Math.max(1, this.world.track_ticks));
    let from = Math.max(min, tick - Math.floor(span / 2));
    let to = Math.min(max, from + span - 1);
    from = Math.max(min, to - span + 1);
    // Не запрашиваем то, что уже есть.
    while (from <= to && this.cache.has(from)) from++;
    while (to >= from && this.cache.has(to)) to--;
    if (from > to) return;
    const at = this.frameTick();
    const gen = this.generation;
    this.inflight = true;
    let failed = false;
    try {
      const tr = await api.track(from, to);
      if (gen !== this.generation) return;
      const frames = Array.isArray(tr.frames) ? tr.frames : [];
      frames.forEach((entries, i) => this.cache.set(tr.from + i, { agents: tr.agents, entries }));
      this.error = null;
      if (frames.length === 0) {
        // Ничего не пришло: у сервера нет тактов, начиная с from.
        this.edge = { tick: from - 1, at };
        if (this.cache.size === 0) {
          this.liveNote = 'Перемотка появится, когда мир проживёт хотя бы несколько минут.';
          this.goLive();
        }
      } else {
        const last = tr.from + frames.length - 1;
        if (tr.from > from) this.storedFirst = Math.max(this.storedFirst ?? 0, tr.from);
        // Сервер вернул меньше, чем просили: дальше у него пока ничего нет.
        if (last < to) this.edge = { tick: last, at };
        else if (this.edge !== null && last > this.edge.tick) this.edge = null;
      }
    } catch (e) {
      failed = true;
      this.error = e instanceof ApiError ? e.message : 'Не удалось загрузить дорожку.';
      this.retryAt = performance.now() + 2000;
      this.stopPlaying();
    } finally {
      this.inflight = false;
    }
    if (this.replay && !failed) this.showTick();
    this.render();
  }

  private togglePlay(): void {
    if (this.playing) {
      this.stopPlaying();
      this.render();
      return;
    }
    if (!this.replay) {
      // С живой картинки «▶» начинает повтор с начала дорожки.
      this.seek(this.range().min);
      if (!this.replay) return;
    }
    this.playing = true;
    this.retryAt = 0;
    this.step();
    this.render();
  }

  private stopPlaying(): void {
    this.playing = false;
    cancelAnimationFrame(this.raf);
  }

  /** Один такт за кадр экрана — около 60 тактов в секунду. */
  private step = (): void => {
    if (!this.playing || !this.replay) return;
    const next = this.tick + 1;
    if (next >= this.range().max) {
      this.goLive();
      return;
    }
    if (this.cache.has(next)) {
      this.tick = next;
      this.showTick();
      this.render();
    } else if (this.unavailable(next)) {
      // Сервер ещё не записал следующий такт: догнали живой мир.
      this.goLive();
      return;
    } else {
      // load() сам не шлёт второй запрос, пока идёт первый.
      void this.load(next);
    }
    this.raf = requestAnimationFrame(this.step);
  };

  goLive(): void {
    this.stopPlaying();
    if (this.replay) {
      this.replay = false;
      store.setReplay(false, this.tick);
      this.cb.live();
    }
    this.tick = this.frameTick();
    this.render();
  }

  private render(): void {
    const { min, max } = this.range();
    this.slider.min = String(min);
    this.slider.max = String(max);
    this.slider.value = String(this.replay ? this.tick : max);
    this.slider.disabled = !store.frame;
    const f = store.frame;
    const pct = max > min ? ((this.slider.valueAsNumber - min) / (max - min)) * 100 : 100;
    this.slider.style.setProperty('--fill', `${pct}%`);
    this.liveBtn.disabled = !this.replay;
    setText(this.playBtn, this.playing ? '❚❚' : '▶');
    this.playBtn.title = this.playing ? 'Остановить повтор' : 'Смотреть повтор';
    this.badge.hidden = !this.replay;
    if (!f) {
      setText(this.label, '—');
      return;
    }
    if (this.replay) {
      const when = timeTextAt(this.tick, f, this.world, this.cal);
      const loadingNote = this.cache.has(this.tick) || this.error !== null ? '' : ' · загружаю…';
      // Дата прошлого момента — в подписи слева; значок «Повтор» справа её не повторяет.
      setText(this.label, `${when} · ${agoText(f.tick - this.tick, this.world)}${loadingNote}`);
      this.setMode(this.error ?? 'Мир при этом живёт дальше', this.error !== null);
    } else {
      setText(this.label, `${f.time_text} · сейчас`);
      const hint = `Потяните ползунок, чтобы посмотреть, что было ${spanText(this.world.track_ticks, this.world)}`;
      this.setMode(this.liveNote ?? this.error ?? hint, this.liveNote === null && this.error !== null);
    }
  }

  /** Пояснение под ползунком; в узкой полосе оно обрезается, а целиком видно в подсказке. */
  private setMode(text: string, error: boolean): void {
    setText(this.mode, text);
    if (this.mode.title !== text) this.mode.title = text;
    this.mode.classList.toggle('error', error);
  }
}
