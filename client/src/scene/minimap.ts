// Мини-карта в углу карты: открытая местность грубой картой (пиксель на блок
// 8 × 8 участков), под туманом — то, чего группа ещё не видела; рамка того,
// что сейчас видно, точки агентов и отметка старта. Нажатие или протяжка по
// ней двигает вид. В её же полоске — «Следить» (камера держится на выбранном
// агенте) и кнопки приближения. Сворачивается; когда вся открытая местность и
// так на виду, картинка прячется сама.
//
// Что она показывает: квадрат вокруг открытых кусков, от 3 × 3 до 16 × 16
// кусков (77 км). Если открыто больше, это квадрат 16 × 16 кусков вокруг
// середины вида, а отметка старта прижата к его краю с той стороны, где старт.

import { el } from '../dom';
import { BLOCKS, CHUNK_N } from '../mapapi';
import type { WorldData } from '../worlddata';
import { paintCoarse } from './overview';
import type { SceneView } from './view';

/** Не чаще этого перерисовываются точки агентов, мс. */
const REDRAW_MS = 250;
const STORE_KEY = 'genesis.minimap';
/** Сторона показанного квадрата в кусках: самое меньшее и самое большее. */
const MIN_SIDE = 3;
const MAX_SIDE = 16;
/** Цвет тумана на мини-карте. */
const FOG_CSS = '#1b222a';

interface Extent {
  cx0: number;
  cy0: number;
  n: number;
}

export class Minimap {
  private readonly root: HTMLElement;
  private readonly map: SceneView;
  private readonly data: WorldData;
  private readonly canvas: HTMLCanvasElement;
  private readonly followBtn: HTMLButtonElement;
  private readonly inBtn: HTMLButtonElement;
  private readonly outBtn: HTMLButtonElement;
  private readonly toggleBtn: HTMLButtonElement;
  private readonly picture = document.createElement('canvas');
  private pictureDirty = true;
  private extent: Extent = { cx0: 0, cy0: 0, n: 0 };
  private collapsed = false;
  private selected: number | null = null;
  private queued = false;
  private side = 160;
  private dragging = false;

  constructor(root: HTMLElement, map: SceneView, data: WorldData) {
    this.root = root;
    this.map = map;
    this.data = data;
    try {
      this.collapsed = localStorage.getItem(STORE_KEY) === '0';
    } catch {
      // без памяти браузера мини-карта просто открыта
    }
    this.followBtn = el('button', {
      class: 'btn btn-small mm-follow',
      text: 'Следить',
      attrs: { type: 'button', 'aria-pressed': 'false' },
    });
    this.outBtn = el('button', { class: 'btn btn-small mm-zoom', text: '−', attrs: { type: 'button', title: 'Отдалить', 'aria-label': 'Отдалить' } });
    this.inBtn = el('button', { class: 'btn btn-small mm-zoom', text: '+', attrs: { type: 'button', title: 'Приблизить', 'aria-label': 'Приблизить' } });
    this.toggleBtn = el('button', { class: 'btn btn-small mm-toggle', attrs: { type: 'button', 'aria-controls': 'mm-canvas' } });
    this.canvas = el('canvas', {
      class: 'mm-canvas',
      attrs: { id: 'mm-canvas', role: 'img', 'aria-label': 'Мини-карта: открытая местность, рамка — то, что видно на карте, ромб — старт' },
    });
    root.append(el('div', { class: 'mm-bar' }, this.followBtn, this.outBtn, this.inBtn, this.toggleBtn), this.canvas);

    this.followBtn.addEventListener('click', () => map.setFollow(!map.follow));
    this.outBtn.addEventListener('click', () => map.zoomOut());
    this.inBtn.addEventListener('click', () => map.zoomIn());
    this.toggleBtn.addEventListener('click', () => {
      this.collapsed = !this.collapsed;
      try {
        localStorage.setItem(STORE_KEY, this.collapsed ? '0' : '1');
      } catch {
        // не запомнится — не беда
      }
      this.sync();
      this.queue();
    });
    map.onFollowChange(() => this.sync());
    map.onCameraChange(() => {
      this.sync();
      this.queue();
    });
    // Краски времени года, новая грубая карта, новые открытия, туман: картинку рисуем заново.
    const repaint = (): void => {
      this.pictureDirty = true;
      this.sync();
      this.queue();
    };
    map.onSkinChange(repaint);
    data.on('coarse', repaint);
    data.on('discovered', repaint);
    data.on('reveal', repaint);
    this.bindPointer();
    const watch = new ResizeObserver(() => this.resize());
    watch.observe(root.parentElement ?? root);
    watch.observe(root);
    window.setInterval(() => this.queue(), REDRAW_MS);
    this.resize();
    this.sync();
  }

  /**
   * Где будет полоска кнопок, когда вся открытая местность на виду (мини-карта
   * свёрнута, кнопки «Мини-карта» нет), — в точках страницы. По ней сцена
   * кладёт открытую местность так, чтобы полоска не закрывала её угол.
   */
  overviewBox(): { left: number; top: number; right: number; bottom: number } | null {
    const r = this.root.getBoundingClientRect();
    const bar = this.followBtn.parentElement?.getBoundingClientRect();
    const a = this.followBtn.getBoundingClientRect();
    const b = this.inBtn.getBoundingClientRect();
    if (!bar || r.width <= 0 || a.width <= 0 || b.width <= 0) return null;
    const inset = Math.max(0, r.right - bar.right);
    return { left: r.right - inset * 2 - (b.right - a.left), top: r.bottom - bar.height - inset * 2, right: r.right, bottom: r.bottom };
  }

  /** Кто выбран: без выбранного агента следить не за кем. */
  setSelected(id: number | null): void {
    this.selected = id;
    this.sync();
    this.queue();
  }

  private get shown(): boolean {
    return !this.collapsed && !this.map.seesAll;
  }

  private sync(): void {
    const follow = this.map.follow;
    this.followBtn.disabled = this.selected === null;
    this.followBtn.setAttribute('aria-pressed', String(follow));
    this.followBtn.classList.toggle('on', follow);
    this.followBtn.title =
      this.selected === null ? 'Сначала выберите агента на карте или в списке' : follow ? 'Камера держится на выбранном агенте. Нажмите, чтобы отпустить' : 'Держать камеру на выбранном агенте';
    this.inBtn.disabled = !this.map.canZoomIn;
    this.outBtn.disabled = !this.map.canZoomOut;
    const all = this.map.seesAll;
    this.toggleBtn.textContent = this.collapsed ? 'Мини-карта ▴' : 'Мини-карта ▾';
    this.toggleBtn.disabled = all;
    // Когда вся открытая местность на виду, мини-карта не нужна, и кнопки её
    // нет: полоска короче и не заходит на угол картинки (см. `overviewBox`).
    this.toggleBtn.hidden = all;
    this.toggleBtn.title = all ? 'Вся открытая местность и так на виду' : this.collapsed ? 'Показать мини-карту' : 'Свернуть мини-карту';
    this.toggleBtn.setAttribute('aria-expanded', String(!this.collapsed && !all));
    this.canvas.hidden = !this.shown;
    this.root.classList.toggle('collapsed', !this.shown);
  }

  /** Размер картинки — по размеру карты: на маленькой карте мини-карта меньше. */
  private resize(): void {
    const host = this.root.parentElement;
    if (!host) return;
    const r = host.getBoundingClientRect();
    // Ширина мини-карты — для легенд слоёв и строки участка: они кончаются до неё (app.css).
    const own = this.root.offsetWidth;
    if (own > 0) host.style.setProperty('--mm-w', `${own}px`);
    const side = Math.round(Math.max(96, Math.min(200, r.height * 0.3, r.width * 0.24)));
    if (side === this.side && this.canvas.width > 0 && this.canvas.style.width !== '') return;
    this.side = side;
    const dpr = window.devicePixelRatio || 1;
    this.canvas.style.width = `${side}px`;
    this.canvas.style.height = `${side}px`;
    this.canvas.width = Math.round(side * dpr);
    this.canvas.height = Math.round(side * dpr);
    this.queue();
  }

  /** Какой квадрат кусков показать. */
  private pickExtent(): Extent {
    const data = this.data;
    const start = data.start;
    const sx = Math.floor(start.x / CHUNK_N);
    const sy = Math.floor(start.y / CHUNK_N);
    const b = data.bounds ?? { cx0: sx, cy0: sy, cx1: sx, cy1: sy };
    const w = b.cx1 - b.cx0 + 1;
    const h = b.cy1 - b.cy0 + 1;
    const n = Math.max(MIN_SIDE, w, h);
    const v = this.map.viewCells();
    const mx = (v.x + v.w / 2) / CHUNK_N;
    const my = (v.y + v.h / 2) / CHUNK_N;
    if (n <= MAX_SIDE) {
      const cx0 = b.cx0 - Math.floor((n - w) / 2);
      const cy0 = b.cy0 - Math.floor((n - h) / 2);
      // Туман снят, и вид ушёл за открытую местность: тогда квадрат идёт за видом.
      if (mx >= cx0 && mx <= cx0 + n && my >= cy0 && my <= cy0 + n) return { cx0, cy0, n };
    }
    return { cx0: Math.round(mx - MAX_SIDE / 2), cy0: Math.round(my - MAX_SIDE / 2), n: MAX_SIDE };
  }

  private rebuildPicture(): void {
    const { cx0, cy0, n } = this.extent;
    const side = n * BLOCKS;
    const pic = this.picture;
    if (pic.width !== side || pic.height !== side) {
      pic.width = side;
      pic.height = side;
    }
    const ctx = pic.getContext('2d');
    const pal = this.map.coarseColours();
    if (!ctx || !pal) return;
    const img = ctx.createImageData(side, side);
    for (let j = 0; j < n; j++) {
      for (let i = 0; i < n; i++) paintCoarse(img.data, side, i * BLOCKS, j * BLOCKS, this.data.coarseOf(cx0 + i, cy0 + j), this.data.shown(cx0 + i, cy0 + j), pal);
    }
    ctx.putImageData(img, 0, 0);
    this.pictureDirty = false;
  }

  private queue(): void {
    if (this.queued || !this.shown) return;
    this.queued = true;
    requestAnimationFrame(() => {
      this.queued = false;
      this.draw();
    });
  }

  private draw(): void {
    const ctx = this.canvas.getContext('2d');
    if (!ctx || !this.shown) return;
    const ext = this.pickExtent();
    const was = this.extent;
    if (ext.cx0 !== was.cx0 || ext.cy0 !== was.cy0 || ext.n !== was.n) {
      this.extent = ext;
      this.pictureDirty = true;
      this.data.setMini({ cx0: ext.cx0, cy0: ext.cy0, cx1: ext.cx0 + ext.n - 1, cy1: ext.cy0 + ext.n - 1 });
    }
    if (this.pictureDirty) this.rebuildPicture();
    const cw = this.canvas.width;
    const ch = this.canvas.height;
    const cells = ext.n * CHUNK_N;
    const x0 = ext.cx0 * CHUNK_N;
    const y0 = ext.cy0 * CHUNK_N;
    const k = cw / cells;
    // Для проверок: какой квадрат показан.
    this.root.dataset['extent'] = `${ext.cx0},${ext.cy0},${ext.n}`;
    ctx.imageSmoothingEnabled = false;
    ctx.globalCompositeOperation = 'source-over';
    ctx.fillStyle = FOG_CSS;
    ctx.fillRect(0, 0, cw, ch);
    if (this.picture.width > 0) ctx.drawImage(this.picture, 0, 0, cw, ch);
    // Ночью мини-карта темнеет вместе с миром (но не до черноты).
    const tint = this.map.lightTint;
    if (tint !== 0xffffff) {
      ctx.globalCompositeOperation = 'multiply';
      ctx.fillStyle = `#${tint.toString(16).padStart(6, '0')}`;
      ctx.fillRect(0, 0, cw, ch);
      ctx.globalCompositeOperation = 'source-over';
    }
    // Отметка старта: ромб; если старт за краем квадрата — прижат к краю.
    const start = this.data.start;
    const m = Math.max(5, Math.round(cw / 30));
    const sx = Math.min(cw - m - 1, Math.max(m + 1, (start.x + 0.5 - x0) * k));
    const sy = Math.min(ch - m - 1, Math.max(m + 1, (start.y + 0.5 - y0) * k));
    const diamond = (r: number): void => {
      ctx.beginPath();
      ctx.moveTo(sx, sy - r);
      ctx.lineTo(sx + r, sy);
      ctx.lineTo(sx, sy + r);
      ctx.lineTo(sx - r, sy);
      ctx.closePath();
      ctx.fill();
    };
    ctx.fillStyle = '#241c2b';
    diamond(m);
    ctx.fillStyle = '#f4f1e8';
    diamond(m - 2);
    this.root.dataset['start'] = `${Math.round(sx)},${Math.round(sy)}`;
    // Агенты: точки своего цвета в тёмной рамке; выбранный — крупнее и белый.
    const dot = Math.max(3, Math.round(cw / 52));
    this.map.eachAgent((id, x, y, colour, hidden) => {
      if (hidden) return;
      const ax = (x + 0.5 - x0) * k;
      const ay = (y + 0.5 - y0) * k;
      if (ax < 0 || ay < 0 || ax > cw || ay > ch) return;
      const chosen = id === this.selected;
      const size = chosen ? dot + 2 : dot;
      const px = Math.round(ax - size / 2);
      const py = Math.round(ay - size / 2);
      ctx.fillStyle = '#241c2b';
      ctx.fillRect(px - 1, py - 1, size + 2, size + 2);
      ctx.fillStyle = chosen ? '#ffffff' : `#${colour.toString(16).padStart(6, '0')}`;
      ctx.fillRect(px, py, size, size);
    });
    // Рамка видимого.
    const v = this.map.viewCells();
    const fx0 = Math.max(0, (v.x - x0) * k);
    const fy0 = Math.max(0, (v.y - y0) * k);
    const fx1 = Math.min(cw, (v.x + v.w - x0) * k);
    const fy1 = Math.min(ch, (v.y + v.h - y0) * k);
    if (fx1 <= fx0 || fy1 <= fy0) return;
    const line = Math.max(1, Math.round(window.devicePixelRatio || 1));
    const rx = Math.round(fx0) + line / 2;
    const ry = Math.round(fy0) + line / 2;
    const rw = Math.max(4, Math.round(fx1 - fx0) - line);
    const rh = Math.max(4, Math.round(fy1 - fy0) - line);
    ctx.lineWidth = line * 3;
    ctx.strokeStyle = 'rgba(36, 28, 43, 0.7)';
    ctx.strokeRect(rx, ry, rw, rh);
    ctx.lineWidth = line;
    ctx.strokeStyle = '#ffffff';
    ctx.strokeRect(rx, ry, rw, rh);
  }

  /** Нажатие и протяжка по мини-карте ставят середину вида в эту точку мира. */
  private bindPointer(): void {
    const go = (e: PointerEvent): void => {
      const r = this.canvas.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) return;
      const { cx0, cy0, n } = this.extent;
      if (n === 0) return;
      const cells = n * CHUNK_N;
      const x = cx0 * CHUNK_N + ((e.clientX - r.left) / r.width) * cells - 0.5;
      const y = cy0 * CHUNK_N + ((e.clientY - r.top) / r.height) * cells - 0.5;
      this.map.panTo(x, y);
    };
    this.canvas.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      this.dragging = true;
      this.canvas.setPointerCapture(e.pointerId);
      go(e);
    });
    this.canvas.addEventListener('pointermove', (e) => {
      if (this.dragging) go(e);
    });
    const end = (e: PointerEvent): void => {
      this.dragging = false;
      if (this.canvas.hasPointerCapture(e.pointerId)) this.canvas.releasePointerCapture(e.pointerId);
    };
    this.canvas.addEventListener('pointerup', end);
    this.canvas.addEventListener('pointercancel', end);
  }
}
