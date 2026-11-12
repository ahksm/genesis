// Мини-карта в углу карты: весь мир одной картинкой (той же, что вид
// издали), рамка того, что сейчас видно, и точки агентов. Нажатие или
// протяжка по ней двигает вид. В её же полоске — «Следить» (камера держится
// на выбранном агенте) и кнопки приближения. Сворачивается; когда весь мир и
// так на виду, картинка прячется сама.

import { el } from '../dom';
import type { SceneView } from './view';

/** Не чаще этого перерисовываются точки агентов, мс. */
const REDRAW_MS = 250;
const STORE_KEY = 'genesis.minimap';

export class Minimap {
  private readonly root: HTMLElement;
  private readonly map: SceneView;
  private readonly canvas: HTMLCanvasElement;
  private readonly followBtn: HTMLButtonElement;
  private readonly inBtn: HTMLButtonElement;
  private readonly outBtn: HTMLButtonElement;
  private readonly toggleBtn: HTMLButtonElement;
  private picture: HTMLCanvasElement | null = null;
  private collapsed = false;
  private selected: number | null = null;
  private queued = false;
  private side = 160;
  private dragging = false;

  constructor(root: HTMLElement, map: SceneView) {
    this.root = root;
    this.map = map;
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
    this.canvas = el('canvas', { class: 'mm-canvas', attrs: { id: 'mm-canvas', role: 'img', 'aria-label': 'Мини-карта: весь мир, рамка — то, что видно на карте' } });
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
    });
    map.onFollowChange(() => this.sync());
    map.onCameraChange(() => {
      this.sync();
      this.queue();
    });
    map.onPictureChange(() => {
      this.rebuildPicture();
      this.queue();
    });
    this.bindPointer();
    const watch = new ResizeObserver(() => this.resize());
    watch.observe(root.parentElement ?? root);
    watch.observe(root);
    window.setInterval(() => this.queue(), REDRAW_MS);
    this.resize();
    this.sync();
  }

  /**
   * Где будет полоска кнопок, когда весь мир на виду (мини-карта свёрнута,
   * кнопки «Мини-карта» нет), — в точках страницы. По ней fit() кладёт
   * обзорную картинку так, чтобы полоска не закрывала её угол.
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
    return !this.collapsed && !this.map.seesAll && this.picture !== null;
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
    // Когда весь мир на виду, мини-карта не нужна, и кнопки её нет: полоска
    // короче и не заходит на угол обзорной картинки (см. `overviewBox`).
    this.toggleBtn.hidden = all;
    this.toggleBtn.title = all ? 'Весь мир и так на виду' : this.collapsed ? 'Показать мини-карту' : 'Свернуть мини-карту';
    this.toggleBtn.setAttribute('aria-expanded', String(!this.collapsed && !all));
    this.canvas.hidden = !this.shown;
    this.root.classList.toggle('collapsed', !this.shown);
  }

  /** Размер картинки — по размеру карты: на маленькой карте мини-карта меньше. */
  private resize(): void {
    const host = this.root.parentElement;
    if (!host) return;
    const r = host.getBoundingClientRect();
    // Ширина мини-карты — для легенд слоёв и строки клетки: они кончаются до неё (app.css).
    const own = this.root.offsetWidth;
    if (own > 0) host.style.setProperty('--mm-w', `${own}px`);
    const side = Math.round(Math.max(96, Math.min(200, r.height * 0.3, r.width * 0.24)));
    if (side === this.side && this.canvas.width > 0 && this.canvas.style.width !== '') return;
    this.side = side;
    this.layoutCanvas();
    this.queue();
  }

  private layoutCanvas(): void {
    const { width, height } = this.map.worldSize;
    const k = this.side / Math.max(width, height);
    const w = Math.max(24, Math.round(width * k));
    const h = Math.max(24, Math.round(height * k));
    const dpr = window.devicePixelRatio || 1;
    this.canvas.style.width = `${w}px`;
    this.canvas.style.height = `${h}px`;
    this.canvas.width = Math.round(w * dpr);
    this.canvas.height = Math.round(h * dpr);
  }

  private rebuildPicture(): void {
    const r = this.map.worldPicture();
    if (!r) return;
    let pic = this.picture;
    if (!pic || pic.width !== r.w || pic.height !== r.h) {
      pic = document.createElement('canvas');
      pic.width = r.w;
      pic.height = r.h;
      this.picture = pic;
      this.layoutCanvas();
      this.sync();
    }
    const ctx = pic.getContext('2d');
    if (!ctx) return;
    ctx.putImageData(new ImageData(new Uint8ClampedArray(r.rgba), r.w, r.h), 0, 0);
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
    const pic = this.picture;
    const ctx = this.canvas.getContext('2d');
    if (!pic || !ctx || !this.shown) return;
    const cw = this.canvas.width;
    const ch = this.canvas.height;
    const { width, height } = this.map.worldSize;
    const kx = cw / width;
    const ky = ch / height;
    ctx.imageSmoothingEnabled = false;
    ctx.globalCompositeOperation = 'source-over';
    ctx.drawImage(pic, 0, 0, cw, ch);
    // Ночью мини-карта темнеет вместе с миром (но не до черноты).
    const tint = this.map.lightTint;
    if (tint !== 0xffffff) {
      ctx.globalCompositeOperation = 'multiply';
      ctx.fillStyle = `#${tint.toString(16).padStart(6, '0')}`;
      ctx.fillRect(0, 0, cw, ch);
      ctx.globalCompositeOperation = 'source-over';
    }
    // Агенты: точки своего цвета в тёмной рамке; выбранный — крупнее и белый.
    const dot = Math.max(3, Math.round(cw / 52));
    this.map.eachAgent((id, x, y, colour, hidden) => {
      if (hidden) return;
      const chosen = id === this.selected;
      const size = chosen ? dot + 2 : dot;
      const px = Math.round((x + 0.5) * kx - size / 2);
      const py = Math.round((y + 0.5) * ky - size / 2);
      ctx.fillStyle = '#241c2b';
      ctx.fillRect(px - 1, py - 1, size + 2, size + 2);
      ctx.fillStyle = chosen ? '#ffffff' : `#${colour.toString(16).padStart(6, '0')}`;
      ctx.fillRect(px, py, size, size);
    });
    // Рамка видимого.
    const v = this.map.viewCells();
    const x0 = Math.max(0, v.x) * kx;
    const y0 = Math.max(0, v.y) * ky;
    const x1 = Math.min(width, v.x + v.w) * kx;
    const y1 = Math.min(height, v.y + v.h) * ky;
    const line = Math.max(1, Math.round(window.devicePixelRatio || 1));
    const rx = Math.round(x0) + line / 2;
    const ry = Math.round(y0) + line / 2;
    const rw = Math.max(4, Math.round(x1 - x0) - line);
    const rh = Math.max(4, Math.round(y1 - y0) - line);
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
      const { width, height } = this.map.worldSize;
      const x = ((e.clientX - r.left) / r.width) * width - 0.5;
      const y = ((e.clientY - r.top) / r.height) * height - 0.5;
      this.map.panTo(Math.max(0, Math.min(width - 1, x)), Math.max(0, Math.min(height - 1, y)));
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
