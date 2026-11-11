// Небо над сценой: дождь, снег, туман и тени облаков — всё теми же пикселями,
// что и мир (ни размытия, ни полупрозрачных пятен с градиентом). Частицы
// летят над видимой частью карты; при «уменьшить движение» они стоят.

import { BufferImageSource, Container, Sprite, Texture, TilingSprite } from 'pixi.js';
import { PAL, type RGB } from './palette';
import { bayer, emptyRaster, hash2 } from './pixels';

export interface WeatherLook {
  kind: string;
  raining: boolean;
  snowing: boolean;
  storm: boolean;
}

const RAIN_MAX = 300;
const SNOW_MAX = 220;
/** Площадь экрана, на которую рассчитаны RAIN_MAX и SNOW_MAX. */
const BASE_AREA = 900 * 700;

interface Drop {
  sprite: Sprite;
  x: number;
  y: number;
  v: number;
  phase: number;
}

export class Sky {
  readonly root = new Container();
  private readonly rain: Drop[] = [];
  private readonly snow: Drop[] = [];
  private readonly moon: Sprite;
  private night = 0;
  private readonly fog: TilingSprite;
  private readonly clouds: TilingSprite;
  private textures: Record<string, Texture> = {};
  private bounds = { x: 0, y: 0, w: 1, h: 1 };
  private px = 1;
  private target = { rain: 0, storm: 0, snow: 0, fog: 0, cloud: 0 };
  private level = { rain: 0, storm: 0, snow: 0, fog: 0, cloud: 0 };
  private readonly reduced: MediaQueryList;
  private time = 0;
  private dirty = true;

  constructor() {
    this.reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    this.reduced.addEventListener('change', () => (this.dirty = true));
    // Лунный свет: ночью мир не просто темнеет, а холодеет — синее
    // подмешивается поверх, иначе от одного затемнения всё становится серым.
    this.moon = new Sprite(Texture.WHITE);
    this.moon.tint = 0x141f42;
    this.moon.visible = false;
    this.moon.blendMode = 'add';
    this.fog = new TilingSprite({ texture: fogTexture(), width: 1, height: 1 });
    this.fog.tint = 0xdfe6ee;
    this.fog.visible = false;
    this.clouds = new TilingSprite({ texture: cloudTexture(), width: 1, height: 1 });
    this.clouds.tint = 0x2a3550;
    this.clouds.visible = false;
    this.root.addChild(this.moon, this.clouds, this.fog);
  }

  setTextures(textures: Record<string, Texture>): void {
    this.textures = textures;
    for (const d of this.rain) d.sprite.texture = textures['f_rain'] ?? Texture.WHITE;
    for (const d of this.snow) d.sprite.texture = textures['f_flake'] ?? Texture.WHITE;
  }

  /** Во сколько раз увеличен пиксель: капли и снежинки того же размера, что мир. */
  setPixelScale(px: number): void {
    const k = Math.max(1, Math.round(px));
    if (k === this.px) return;
    this.px = k;
    this.dirty = true;
  }

  setBounds(x: number, y: number, w: number, h: number): void {
    const b = { x, y, w: Math.max(1, w), h: Math.max(1, h) };
    if (b.x === this.bounds.x && b.y === this.bounds.y && b.w === this.bounds.w && b.h === this.bounds.h) return;
    this.bounds = b;
    this.dirty = true;
  }

  set(look: WeatherLook): void {
    const raining = look.raining || (look.storm && look.kind === 'storm');
    this.target = {
      rain: raining ? 1 : 0,
      storm: look.storm ? 1 : 0,
      snow: look.snowing ? 1 : 0,
      fog: look.kind === 'fog' ? 1 : 0,
      cloud: look.kind === 'cloudy' || look.kind === 'rain' || look.kind === 'storm' ? 1 : 0,
    };
    this.dirty = true;
  }

  /** Насколько сейчас ночь: 0 — день, 1 — глухая ночь. */
  setNight(v: number): void {
    const n = Math.max(0, Math.min(1, v));
    if (Math.abs(n - this.night) < 0.004) return;
    this.night = n;
    this.dirty = true;
  }

  get active(): boolean {
    const l = this.level;
    return l.rain > 0.001 || l.snow > 0.001 || l.fog > 0.001 || l.cloud > 0.001;
  }

  /** Шаг погоды; true — нужно перерисовать. */
  update(dtMs: number): boolean {
    const reduced = this.reduced.matches;
    const dt = Math.min(0.1, dtMs / 1000);
    let changed = false;
    for (const k of ['rain', 'storm', 'snow', 'fog', 'cloud'] as const) {
      const t = this.target[k];
      const cur = this.level[k];
      if (cur === t) continue;
      this.level[k] = reduced ? t : cur + Math.sign(t - cur) * Math.min(Math.abs(t - cur), dt / 1.2);
      changed = true;
    }
    if (!this.active && !changed && !this.dirty) return false;
    if (reduced) {
      if (!changed && !this.dirty) return false;
      this.layout(0, true);
      this.dirty = false;
      return true;
    }
    this.time += dt;
    this.layout(dt, false);
    this.dirty = false;
    return true;
  }

  private make(pool: Drop[], texture: Texture | undefined): Drop {
    const sprite = new Sprite(texture ?? Texture.WHITE);
    sprite.anchor.set(0, 0);
    sprite.visible = false;
    this.root.addChild(sprite);
    const d: Drop = { sprite, x: Math.random(), y: Math.random(), v: 0.6 + Math.random() * 0.4, phase: Math.random() * Math.PI * 2 };
    pool.push(d);
    return d;
  }

  private layout(dt: number, still: boolean): void {
    const b = this.bounds;
    const areaK = Math.min(2.2, Math.max(0.25, (b.w * b.h) / BASE_AREA));
    const { rain, storm, snow, fog, cloud } = this.level;
    const stillK = still ? 0.5 : 1;
    const px = this.px;

    const rainCount = Math.round(RAIN_MAX * areaK * 0.7 * rain * (0.55 + 0.45 * storm) * stillK);
    const slant = 0.14 + 0.28 * storm;
    const speed = (1.5 + 0.8 * storm) * 700;
    for (let i = 0; i < Math.max(rainCount, this.rain.length); i++) {
      const d = this.rain[i] ?? this.make(this.rain, this.textures['f_rain']);
      const on = i < rainCount;
      d.sprite.visible = on;
      if (!on) continue;
      d.y += (dt * speed * d.v) / b.h;
      d.x += (dt * speed * d.v * slant) / b.w;
      if (d.y > 1) {
        d.y -= 1;
        d.x = Math.random();
      }
      if (d.x > 1) d.x -= 1;
      // Штрих из целых пикселей: длина 3–5 «пикселей мира».
      const len = (3 + ((i * 7) % 3)) * px;
      d.sprite.scale.set(px, (len / 4) * (4 / 4));
      d.sprite.height = len;
      d.sprite.width = px;
      d.sprite.position.set(Math.round(b.x + d.x * (b.w - px)), Math.round(b.y + d.y * (b.h - len)));
      d.sprite.alpha = 0.45 + 0.35 * d.v;
    }

    const snowCount = Math.round(SNOW_MAX * areaK * 0.75 * snow * stillK);
    for (let i = 0; i < Math.max(snowCount, this.snow.length); i++) {
      const d = this.snow[i] ?? this.make(this.snow, this.textures['f_flake']);
      const on = i < snowCount;
      d.sprite.visible = on;
      if (!on) continue;
      d.y += (dt * d.v * 42) / b.h;
      d.x += (dt * Math.sin(this.time * 0.9 + d.phase) * 14) / b.w;
      if (d.y > 1) {
        d.y -= 1;
        d.x = Math.random();
      }
      if (d.x < 0) d.x += 1;
      if (d.x > 1) d.x -= 1;
      const k = i % 3 === 0 ? px : px * 2;
      d.sprite.scale.set(k / 2);
      d.sprite.position.set(Math.round(b.x + d.x * (b.w - 4)), Math.round(b.y + d.y * (b.h - 4)));
      d.sprite.alpha = 0.6 + 0.4 * d.v;
    }

    this.moon.visible = this.night > 0.004;
    if (this.moon.visible) {
      this.moon.position.set(b.x, b.y);
      this.moon.width = b.w;
      this.moon.height = b.h;
      this.moon.alpha = this.night * 0.4;
    }
    this.fog.visible = fog > 0.002;
    if (this.fog.visible) {
      this.fog.position.set(b.x, b.y);
      this.fog.width = b.w;
      this.fog.height = b.h;
      this.fog.tileScale.set(px);
      const fogSpan = this.fog.texture.width * px;
      this.fog.tilePosition.set(Math.round(this.time * 9) % fogSpan, Math.round(this.time * 3) % fogSpan);
      this.fog.alpha = 0.42 * fog;
    }
    // Тени облаков плывут над землёй: небо не плоское даже в ясный день.
    this.clouds.visible = cloud > 0.002;
    if (this.clouds.visible) {
      this.clouds.position.set(b.x, b.y);
      this.clouds.width = b.w;
      this.clouds.height = b.h;
      this.clouds.tileScale.set(px);
      const span = this.clouds.texture.width * px;
      this.clouds.tilePosition.set(Math.round(this.time * 7) % span, Math.round(this.time * 2) % span);
      this.clouds.alpha = 0.16 * cloud;
    }
  }
}

function texFrom(w: number, h: number, fill: (x: number, y: number) => [RGB, number] | null): Texture {
  const r = emptyRaster(w, h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const got = fill(x, y);
      if (!got) continue;
      const [c, a] = got;
      const o = (y * w + x) * 4;
      r.rgba[o] = c[0];
      r.rgba[o + 1] = c[1];
      r.rgba[o + 2] = c[2];
      r.rgba[o + 3] = a;
    }
  }
  const source = new BufferImageSource({
    resource: r.rgba,
    width: w,
    height: h,
    format: 'rgba8unorm',
    alphaMode: 'no-premultiply-alpha',
    scaleMode: 'nearest',
    autoGenerateMipmaps: false,
    antialias: false,
  });
  return new Texture({ source });
}

/** Клетчатая сетка 8×8: из неё сделан туман (полупрозрачность — пикселями). */
/**
 * Туман: не ровная сетка точек по всему полю, а полосы, которые плывут. Края
 * полос разложены размыванием, середина сплошная.
 */
function fogTexture(): Texture {
  const white = [255, 255, 255] as RGB;
  const period = 40;
  return blotches(period, (v, x, y) => {
    const t = (v - 0.34) / 0.3;
    if (t <= 0) return null;
    if (t >= 1) return [white, 255];
    return bayer(x, y) < t * 16 ? [white, 255] : null;
  });
}

/**
 * Мягкие пятна размером в несколько клеток: значение шума в точке, дальше
 * вызывающий решает, какой пиксель поставить. Сторона картинки вчетверо
 * больше шага решётки, иначе плитки не сойдутся краями.
 */
function blotches(period: number, fill: (v: number, x: number, y: number) => [RGB, number] | null): Texture {
  const g = (i: number, j: number): number => (hash2(((i % 4) + 4) % 4, ((j % 4) + 4) % 4, 31) % 1000) / 1000;
  const smooth = (t: number): number => t * t * (3 - 2 * t);
  const value = (x: number, y: number): number => {
    const fx = x / period;
    const fy = y / period;
    const ix = Math.floor(fx);
    const iy = Math.floor(fy);
    const tx = smooth(fx - ix);
    const ty = smooth(fy - iy);
    const a = g(ix, iy) + (g(ix + 1, iy) - g(ix, iy)) * tx;
    const b = g(ix, iy + 1) + (g(ix + 1, iy + 1) - g(ix, iy + 1)) * tx;
    return a + (b - a) * ty;
  };
  return texFrom(period * 4, period * 4, (x, y) => fill(value(x, y), x, y));
}

/** Пятна облаков 64×64, тоже пикселями: ими бегут тени по земле. */
function cloudTexture(): Texture {
  // Тень облака — большое пятно в несколько клеток: мелкие пятна сливаются в
  // рябь по всему полю.
  const ink = PAL['ink'] as RGB;
  return blotches(48, (v, x, y) => {
    // Середина пятна сплошная, край разложен размыванием.
    const t = (v - 0.5) / 0.3;
    if (t <= 0) return null;
    if (t >= 1) return [ink, 255];
    return bayer(x, y) < t * 16 ? [ink, 255] : null;
  });
}
