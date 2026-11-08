// Верхняя полоса: мир, профиль, время, счётчики, связь, скорость, шаг на паузе.

import { api, errorText, type ControlBody, type Frame, type WorldInfo } from '../api';
import { byId, setText } from '../dom';
import { formatInt, formatSpeed } from '../format';
import { store } from '../state';

const SPEEDS: Array<{ label: string; value: number | 'max' }> = [
  { label: '1×', value: 1 },
  { label: '60×', value: 60 },
  { label: '365×', value: 365 },
  { label: '3650×', value: 3650 },
  { label: 'Макс', value: 'max' },
];

export class TopBar {
  private readonly nameEl = byId('world-name');
  private readonly timeEl = byId('sim-time');
  private readonly countsEl = byId('counts');
  private readonly dotEl = byId('conn-dot');
  private readonly connText = byId('conn-text');
  private readonly profileEl = byId('world-profile');
  private readonly pauseBtn = byId<HTMLButtonElement>('btn-pause');
  private readonly stepBtn = byId<HTMLButtonElement>('btn-step');
  private readonly hourBtn = byId<HTMLButtonElement>('btn-hour');
  private readonly speedBox = byId('speed-buttons');
  private readonly infoEl = byId('speed-info');
  private readonly errEl = byId('speed-error');
  private readonly speedBtns: Array<{ btn: HTMLButtonElement; value: number | 'max' }> = [];
  private busy = false;
  private errTimer: number | null = null;

  constructor() {
    for (const s of SPEEDS) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'seg-btn';
      btn.textContent = s.label;
      btn.title = s.value === 'max' ? 'Максимальная скорость, какую тянет компьютер' : `${s.label}: минут мира за минуту`;
      btn.addEventListener('click', () => void this.send({ action: 'speed', speed: s.value }));
      this.speedBox.append(btn);
      this.speedBtns.push({ btn, value: s.value });
    }
    this.pauseBtn.addEventListener('click', () => {
      const paused = store.frame?.paused ?? false;
      void this.send({ action: paused ? 'resume' : 'pause' });
    });
    // Шаг: мир проживает такты и остаётся на паузе.
    this.stepBtn.addEventListener('click', () => void this.send({ action: 'step', ticks: 1 }));
    this.hourBtn.addEventListener('click', () => void this.send({ action: 'step', ticks: 60 }));
    store.on('frame', (f) => {
      this.renderFrame(f);
      this.renderEnabled();
    });
    store.on('connection', (c) => this.renderConnection(c));
    store.on('auth', () => this.renderEnabled());
    store.on('offline', () => {
      this.renderEnabled();
      if (store.frame) this.renderFrame(store.frame);
    });
    this.renderConnection(false);
    this.renderEnabled();
  }

  setWorld(world: WorldInfo): void {
    setText(this.nameEl, world.name);
    document.title = `Genesis — ${world.name}`;
    const p = world.profile;
    setText(this.profileEl, `профиль: ${p.id}`);
    this.profileEl.classList.toggle('public', p.class === 'public');
    this.profileEl.title =
      `Профиль публикации «${p.id}» (класс ${p.class}, версия ${p.version}): что разрешено в этом мире. ` +
      `Выбирается при создании мира. Хеш паспорта мира: ${world.manifest_hash}`;
    this.profileEl.hidden = false;
  }

  private renderEnabled(): void {
    const on = store.controlsEnabled;
    this.pauseBtn.disabled = !on || this.busy;
    for (const { btn } of this.speedBtns) btn.disabled = !on || this.busy;
    const paused = store.frame?.paused ?? false;
    for (const [btn, what] of [
      [this.stepBtn, 'одну минуту мира (1 такт)'],
      [this.hourBtn, 'час мира (60 тактов)'],
    ] as const) {
      btn.disabled = !on || this.busy || !paused;
      btn.title = paused ? `Прожить ${what} и остаться на паузе` : 'Шаг возможен только на паузе';
    }
  }

  private renderConnection(connected: boolean): void {
    this.dotEl.classList.toggle('on', connected);
    const text = connected ? 'на связи' : 'переподключение…';
    this.dotEl.title = connected ? 'Связь с программой есть' : 'Связи нет, переподключаемся';
    setText(this.connText, text);
  }

  private renderFrame(f: Frame): void {
    setText(this.timeEl, f.time_text);
    setText(this.countsEl, `живых: ${formatInt(f.alive)} · умерших: ${formatInt(f.dead)}`);
    setText(this.pauseBtn, f.paused ? 'Продолжить' : 'Пауза');
    this.pauseBtn.classList.toggle('active', f.paused);
    for (const { btn, value } of this.speedBtns) {
      const current = value === 'max' ? f.speed.max : !f.speed.max && Math.abs(f.speed.requested - value) < 1e-6;
      btn.classList.toggle('active', current);
    }
    let info: string;
    if (store.offline) info = 'нет связи с программой';
    else if (f.paused) info = `на паузе · запрошено ${f.speed.max ? 'максимум' : formatSpeed(f.speed.requested)}`;
    else {
      const asked = f.speed.max ? 'скорость: максимальная' : `скорость: запрошено ${formatSpeed(f.speed.requested)}`;
      // Сразу после запуска или смены скорости замера ещё нет: actual = 0.
      info = f.speed.actual > 0 ? `${asked}, на деле ${formatSpeed(f.speed.actual)}` : asked;
    }
    setText(this.infoEl, info);
  }

  private async send(body: ControlBody): Promise<void> {
    if (!store.controlsEnabled || this.busy) return;
    this.busy = true;
    this.renderEnabled();
    try {
      const res = await api.control(body);
      const f = store.frame;
      if (f) {
        // Сразу показываем ответ; следующий кадр подтвердит. На паузе кадры могут не приходить.
        f.paused = res.paused;
        f.speed = { ...f.speed, requested: res.speed.requested, max: res.speed.max };
        this.renderFrame(f);
      }
      this.showError(null);
    } catch (e) {
      const fallback = body.action === 'step' ? 'Не получилось сделать шаг.' : 'Не получилось изменить ход времени.';
      this.showError(errorText(e, fallback));
    } finally {
      this.busy = false;
      this.renderEnabled();
    }
  }

  private showError(text: string | null): void {
    if (this.errTimer !== null) clearTimeout(this.errTimer);
    this.errEl.hidden = text === null;
    setText(this.errEl, text ?? '');
    if (text !== null) this.errTimer = window.setTimeout(() => (this.errEl.hidden = true), 6000);
  }
}
