// Погода на карте: дождь, гроза, снег и туман лёгкими частицами поверх земли
// (под жетонами агентов). При «уменьшить движение» частицы стоят на месте.

import { CanvasSource, Container, Sprite, Texture } from 'pixi.js';

export interface WeatherLook {
  kind: string;
  raining: boolean;
  snowing: boolean;
  storm: boolean;
}

interface Drop {
  sprite: Sprite;
  x: number;
  y: number;
  v: number;
  phase: number;
}

function canvasTexture(w: number, h: number, draw: (ctx: CanvasRenderingContext2D) => void): Texture {
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext('2d');
  if (ctx) draw(ctx);
  return new Texture({ source: new CanvasSource({ resource: canvas, scaleMode: 'linear' }) });
}

const RAIN_MAX = 320;
const SNOW_MAX = 240;
const FOG_BLOBS = 7;
/** Площадь экрана, на которую рассчитаны RAIN_MAX и SNOW_MAX. */
const BASE_AREA = 900 * 700;

export class WeatherFx {
  readonly root = new Container();
  private readonly rain: Drop[] = [];
  private readonly snow: Drop[] = [];
  private readonly fog: Drop[] = [];
  /** Дымка тумана: белый прямоугольник по видимой части карты. */
  private readonly veil = new Sprite(Texture.WHITE);
  private bounds = { x: 0, y: 0, w: 1, h: 1 };
  private target = { rain: 0, storm: 0, snow: 0, fog: 0 };
  private level = { rain: 0, storm: 0, snow: 0, fog: 0 };
  private readonly reduced: MediaQueryList;
  private staticDirty = true;
  private time = 0;

  constructor() {
    this.reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    this.reduced.addEventListener('change', () => (this.staticDirty = true));
    const streak = canvasTexture(4, 30, (ctx) => {
      const g = ctx.createLinearGradient(0, 0, 0, 30);
      g.addColorStop(0, 'rgba(200, 220, 255, 0)');
      g.addColorStop(1, 'rgba(214, 230, 255, 0.95)');
      ctx.fillStyle = g;
      ctx.fillRect(1, 0, 2, 30);
    });
    const flake = canvasTexture(12, 12, (ctx) => {
      const g = ctx.createRadialGradient(6, 6, 0, 6, 6, 6);
      g.addColorStop(0, 'rgba(255, 255, 255, 1)');
      g.addColorStop(0.5, 'rgba(255, 255, 255, 0.8)');
      g.addColorStop(1, 'rgba(255, 255, 255, 0)');
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, 12, 12);
    });
    const blob = canvasTexture(256, 256, (ctx) => {
      const g = ctx.createRadialGradient(128, 128, 0, 128, 128, 128);
      g.addColorStop(0, 'rgba(226, 232, 238, 0.9)');
      g.addColorStop(0.6, 'rgba(226, 232, 238, 0.35)');
      g.addColorStop(1, 'rgba(226, 232, 238, 0)');
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, 256, 256);
    });
    this.veil.tint = 0xdfe5ea;
    this.veil.visible = false;
    this.root.addChild(this.veil);
    for (let i = 0; i < FOG_BLOBS; i++) this.fog.push(this.make(blob, 0.5));
    for (let i = 0; i < RAIN_MAX; i++) this.rain.push(this.make(streak, 0));
    for (let i = 0; i < SNOW_MAX; i++) this.snow.push(this.make(flake, 0.5));
  }

  private make(tex: Texture, anchor: number): Drop {
    const sprite = new Sprite(tex);
    sprite.anchor.set(0.5, anchor);
    sprite.visible = false;
    this.root.addChild(sprite);
    return { sprite, x: Math.random(), y: Math.random(), v: 0.6 + Math.random() * 0.4, phase: Math.random() * Math.PI * 2 };
  }

  /** Видимая часть карты на экране: частицы только над ней. */
  setBounds(x: number, y: number, w: number, h: number): void {
    const b = { x, y, w: Math.max(1, w), h: Math.max(1, h) };
    if (b.x === this.bounds.x && b.y === this.bounds.y && b.w === this.bounds.w && b.h === this.bounds.h) return;
    this.bounds = b;
    this.staticDirty = true;
  }

  set(look: WeatherLook): void {
    const raining = look.raining || (look.storm && look.kind === 'storm');
    this.target = {
      rain: raining ? 1 : 0,
      storm: look.storm ? 1 : 0,
      snow: look.snowing ? 1 : 0,
      fog: look.kind === 'fog' ? 1 : 0,
    };
    this.staticDirty = true;
  }

  get active(): boolean {
    const l = this.level;
    return l.rain > 0.001 || l.snow > 0.001 || l.fog > 0.001 || this.target.rain + this.target.snow + this.target.fog > 0;
  }

  /** Шаг анимации; true — нужно перерисовать. */
  update(dtMs: number): boolean {
    const reduced = this.reduced.matches;
    const dt = Math.min(0.1, dtMs / 1000);
    let changed = false;
    // Плавно: погода не мигает на большой скорости мира.
    for (const k of ['rain', 'storm', 'snow', 'fog'] as const) {
      const t = this.target[k];
      const cur = this.level[k];
      if (cur === t) continue;
      const next = reduced ? t : cur + Math.sign(t - cur) * Math.min(Math.abs(t - cur), dt / 1.2);
      this.level[k] = next;
      changed = true;
    }
    if (!this.active && !changed) return false;
    if (reduced) {
      if (!changed && !this.staticDirty) return false;
      this.layout(0, true);
      this.staticDirty = false;
      return true;
    }
    this.time += dt;
    this.layout(dt, false);
    this.staticDirty = false;
    return true;
  }

  private layout(dt: number, still: boolean): void {
    const b = this.bounds;
    const areaK = Math.min(2.2, Math.max(0.25, (b.w * b.h) / BASE_AREA));
    const { rain, storm, snow, fog } = this.level;
    const stillK = still ? 0.45 : 1;
    // Дождь: косые штрихи; в грозу гуще, быстрее и косее.
    const rainCount = Math.round(RAIN_MAX * areaK * 0.7 * rain * (0.55 + 0.45 * storm) * stillK);
    const slant = 0.12 + 0.3 * storm;
    const rainSpeed = 1.6 + 0.8 * storm;
    this.rain.forEach((d, i) => {
      const on = i < Math.min(RAIN_MAX, rainCount);
      d.sprite.visible = on;
      if (!on) return;
      d.y += (dt * rainSpeed * d.v * 700) / b.h;
      d.x += (dt * rainSpeed * d.v * 700 * slant) / b.w;
      if (d.y > 1) {
        d.y -= 1;
        d.x = Math.random();
      }
      if (d.x > 1) d.x -= 1;
      // Штрих целиком внутри карты: частицы не вылезают на фон вокруг неё.
      const len = 30 * (0.7 + 0.5 * d.v);
      d.sprite.position.set(b.x + 4 + d.x * Math.max(1, b.w - 8 - len * slant), b.y + d.y * Math.max(1, b.h - len));
      d.sprite.rotation = -Math.atan(slant);
      d.sprite.alpha = (0.28 + 0.25 * d.v) * Math.min(1, rain * 1.5);
      d.sprite.scale.set(1, 0.7 + 0.5 * d.v);
    });
    const snowCount = Math.round(SNOW_MAX * areaK * 0.75 * snow * stillK);
    this.snow.forEach((d, i) => {
      const on = i < Math.min(SNOW_MAX, snowCount);
      d.sprite.visible = on;
      if (!on) return;
      d.y += (dt * d.v * 45) / b.h;
      d.x += (dt * Math.sin(this.time * 0.9 + d.phase) * 14) / b.w;
      if (d.y > 1) {
        d.y -= 1;
        d.x = Math.random();
      }
      if (d.x < 0) d.x += 1;
      if (d.x > 1) d.x -= 1;
      d.sprite.position.set(b.x + 6 + d.x * Math.max(1, b.w - 12), b.y + 6 + d.y * Math.max(1, b.h - 12));
      d.sprite.scale.set(0.45 + 0.45 * d.v);
      d.sprite.alpha = (0.55 + 0.4 * d.v) * Math.min(1, snow * 1.5);
    });
    this.veil.visible = fog > 0.001;
    if (this.veil.visible) {
      this.veil.position.set(b.x, b.y);
      this.veil.width = b.w;
      this.veil.height = b.h;
      this.veil.alpha = 0.16 * fog;
    }
    // Клочья тумана плывут внутри карты и тают у её краёв.
    this.fog.forEach((d, i) => {
      d.sprite.visible = fog > 0.001;
      if (!d.sprite.visible) return;
      d.x += (dt * (5 + 4 * d.v)) / b.w;
      if (d.x > 1) d.x -= 1;
      const fw = Math.min(b.w, Math.max(b.w, b.h) * (0.45 + 0.25 * d.v));
      const fh = Math.min(b.h / 2, fw * 0.55);
      d.sprite.width = fw;
      d.sprite.height = fh;
      const cx = b.x + fw / 2 + d.x * Math.max(0, b.w - fw);
      const cy = b.y + fh / 2 + ((i + 0.5) / FOG_BLOBS) * Math.max(0, b.h - fh);
      d.sprite.position.set(cx, cy);
      const edge = Math.min(1, Math.min(d.x, 1 - d.x) * 6);
      d.sprite.alpha = 0.22 * fog * edge * edge * (3 - 2 * edge);
    });
  }
}

/**
 * Цвет, на который умножается земля: ночью темнее и синее, в пасмурный день
 * чуть серее, в жару чуть теплее. light — 0..1000 из кадра.
 */
export function lightTint(light: number, kind: string): number {
  const l = Math.max(0, Math.min(1000, light));
  const t = l >= 520 ? 1 : smooth(l / 520);
  const overcast = l >= 400 ? 0.87 + 0.13 * Math.min(1, (l - 400) / 600) : 0.87;
  const warm = kind === 'heat';
  const r = 70 + (255 * overcast - 70) * t;
  const g = 84 + ((warm ? 246 : 255) * overcast - 84) * t;
  const b = 128 + ((warm ? 226 : 255) * overcast - 128) * t;
  return (Math.round(r) << 16) | (Math.round(g) << 8) | Math.round(b);
}

function smooth(x: number): number {
  const c = Math.max(0, Math.min(1, x));
  return c * c * (3 - 2 * c);
}
