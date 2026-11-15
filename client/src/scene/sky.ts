// Небо над сценой: дождь, снег, туман и тени облаков — всё теми же пикселями,
// что и мир (ни размытия, ни полупрозрачных пятен с градиентом). Туман и тени
// облаков лежат на земле и едут вместе с ней; капли и снег летят над видимой
// частью карты. При «уменьшить движение» всё стоит и гроза не вспыхивает.

import { BufferImageSource, Container, Sprite, Texture, TilingSprite } from 'pixi.js';
import { PAL, type RGB } from './palette';
import { bayer, emptyRaster, hash2 } from './pixels';

export interface WeatherLook {
  kind: string;
  raining: boolean;
  snowing: boolean;
  storm: boolean;
  /** Час суток (0–23): на заре и закате свет теплеет. */
  hour?: number;
}

/** Сколько раз в секунду шагают капли и снег и сколько — туман и тени облаков. */
const FALL_HZ = 24;
const DRIFT_HZ = 8;
/**
 * Туман: непрозрачность гряд и ровной дымки между ними. Она записана в сам
 * рисунок (в прозрачность его точек), а не в прозрачность спрайта: та
 * умножает цвет дважды, и белый туман выходил серой тенью.
 */
const FOG_BANK = 0.42;
const FOG_HAZE = 0.13;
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
  /**
   * Туман — на земле, под агентами: он бледнит землю, а не людей (иначе
   * фигурки в тумане выходят белёсыми призраками, а пузыри над ними — чёткими).
   */
  readonly ground = new Container();
  /** Под отметками и подписями: лунный свет, тени облаков. */
  readonly low = new Container();
  /** Поверх всего: дождь, снег, вспышка грозы. */
  readonly high = new Container();
  private readonly rain: Drop[] = [];
  private readonly snow: Drop[] = [];
  private readonly moon: Sprite;
  private readonly flash: Sprite;
  private night = 0;
  private readonly fog: TilingSprite;
  private readonly clouds: TilingSprite;
  private textures: Record<string, Texture> = {};
  private bounds = { x: 0, y: 0, w: 1, h: 1 };
  /** Пиксель рисунка в пикселях страницы и где на странице начало мира. */
  private px = 1;
  private origin = { x: 0, y: 0 };
  private target = { rain: 0, storm: 0, snow: 0, fog: 0, cloud: 0 };
  private level = { rain: 0, storm: 0, snow: 0, fog: 0, cloud: 0 };
  private readonly reduced: MediaQueryList;
  private time = 0;
  private dirty = true;
  /** Гроза: когда следующая вспышка и сколько она ещё длится, секунды. */
  private flashIn = 5;
  private flashLeft = 0;
  /** Номер прошлого шага погоды, яркость вспышки на нём и время, набежавшее с тех пор, секунды. */
  private step = -1;
  private flashShown = 0;
  private pending = 0;

  constructor() {
    this.reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    this.reduced.addEventListener('change', () => (this.dirty = true));
    // Лунный свет: ночью мир не просто темнеет, а холодеет — немного синего
    // подмешивается поверх. Совсем немного: иначе цвета земли сливаются.
    this.moon = new Sprite(Texture.WHITE);
    this.moon.tint = 0x141f42;
    this.moon.visible = false;
    this.moon.blendMode = 'add';
    this.flash = new Sprite(Texture.WHITE);
    this.flash.tint = 0xdfe8ff;
    this.flash.visible = false;
    this.flash.blendMode = 'add';
    this.fog = new TilingSprite({ texture: fogTexture(), width: 1, height: 1 });
    this.fog.tint = 0xe8eef2;
    this.fog.visible = false;
    this.clouds = new TilingSprite({ texture: cloudTexture(), width: 1, height: 1 });
    this.clouds.tint = 0x2a3550;
    this.clouds.visible = false;
    this.ground.addChild(this.fog);
    this.low.addChild(this.moon, this.clouds);
    this.high.addChild(this.flash);
  }

  setTextures(textures: Record<string, Texture>): void {
    this.textures = textures;
    for (const d of this.rain) d.sprite.texture = textures['f_rain'] ?? Texture.WHITE;
    for (const d of this.snow) d.sprite.texture = textures['f_flake'] ?? Texture.WHITE;
  }

  /**
   * Камера: во сколько раз увеличен пиксель рисунка (в пикселях страницы) и
   * где на странице левый верхний угол мира. Туман и тени облаков лежат на
   * земле — при сдвиге карты они едут вместе с ней, пиксель в пиксель.
   */
  setView(px: number, originX: number, originY: number): void {
    const k = Math.max(0.25, px);
    if (k === this.px && originX === this.origin.x && originY === this.origin.y) return;
    this.px = k;
    this.origin = { x: originX, y: originY };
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
      this.flashLeft = 0;
      this.layout(0, true);
      this.dirty = false;
      return true;
    }
    this.time += dt;
    this.pending += dt;
    // Вспышка молнии: редкая и неяркая (раз в несколько секунд, не чаще).
    if (this.level.storm > 0.6) {
      this.flashIn -= dt;
      if (this.flashLeft > 0) this.flashLeft -= dt;
      if (this.flashIn <= 0) {
        this.flashIn = 6 + Math.random() * 9;
        this.flashLeft = 0.16;
      }
    } else {
      this.flashLeft = 0;
    }
    // Погода идёт шагами, а не каждым кадром браузера: капли и снег —
    // FALL_HZ раз в секунду, туман и тени облаков — DRIFT_HZ (они и так
    // сдвигаются на пиксель рисунка несколько раз в секунду). Между шагами
    // картинка не меняется, и сцена кадр не рисует.
    const falling = this.level.rain > 0.001 || this.level.snow > 0.001;
    const step = Math.floor(this.time * (falling ? FALL_HZ : DRIFT_HZ));
    const flash = this.flashLeft > 0.09 ? 2 : this.flashLeft > 0 ? 1 : 0;
    if (step === this.step && flash === this.flashShown && !this.dirty) return false;
    this.step = step;
    this.flashShown = flash;
    this.layout(Math.min(0.1, this.pending), false);
    this.pending = 0;
    this.dirty = false;
    return true;
  }

  private make(pool: Drop[], texture: Texture | undefined): Drop {
    const sprite = new Sprite(texture ?? Texture.WHITE);
    sprite.anchor.set(0, 0);
    sprite.visible = false;
    this.high.addChild(sprite);
    const d: Drop = { sprite, x: Math.random(), y: Math.random(), v: 0.6 + Math.random() * 0.4, phase: Math.random() * Math.PI * 2 };
    pool.push(d);
    return d;
  }

  /** Точка страницы на сетке пикселей рисунка (чтобы капли не дрожали между пикселями). */
  private snapX(v: number): number {
    return this.origin.x + Math.round((v - this.origin.x) / this.px) * this.px;
  }

  private snapY(v: number): number {
    return this.origin.y + Math.round((v - this.origin.y) / this.px) * this.px;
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
      // Штрих из целых пикселей: длина 3–5 «пикселей мира» (в грозу длиннее).
      const len = (3 + ((i * 7) % 3) + Math.round(2 * storm)) * px;
      d.sprite.height = len;
      d.sprite.width = px;
      d.sprite.position.set(this.snapX(b.x + d.x * (b.w - px)), this.snapY(b.y + d.y * (b.h - len)));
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
      d.sprite.position.set(this.snapX(b.x + d.x * (b.w - 4)), this.snapY(b.y + d.y * (b.h - 4)));
      d.sprite.alpha = 0.6 + 0.4 * d.v;
    }

    this.moon.visible = this.night > 0.004;
    if (this.moon.visible) {
      this.moon.position.set(b.x, b.y);
      this.moon.width = b.w;
      this.moon.height = b.h;
      this.moon.alpha = this.night * 0.15;
    }
    this.flash.visible = this.flashLeft > 0;
    if (this.flash.visible) {
      this.flash.position.set(b.x, b.y);
      this.flash.width = b.w;
      this.flash.height = b.h;
      this.flash.alpha = this.flashLeft > 0.09 ? 0.2 : 0.1;
    }
    this.placeTile(this.fog, fog > 0.002, fog, 5, 1.5);
    // Тени облаков плывут над землёй: небо не плоское даже в пасмурный день.
    this.placeTile(this.clouds, cloud > 0.002, 0.16 * cloud, 4, 1);
  }

  /**
   * Плитка на весь видимый кусок мира, привязанная к земле: её начало лежит в
   * начале мира и уплывает на целое число пикселей рисунка.
   */
  private placeTile(tile: TilingSprite, on: boolean, alpha: number, driftX: number, driftY: number): void {
    tile.visible = on;
    if (!on) return;
    const b = this.bounds;
    const px = this.px;
    tile.position.set(b.x, b.y);
    tile.width = b.w;
    tile.height = b.h;
    tile.tileScale.set(px);
    const span = tile.texture.width;
    const dx = Math.round(this.time * driftX) % span;
    const dy = Math.round(this.time * driftY) % span;
    tile.tilePosition.set(this.origin.x - b.x + dx * px, this.origin.y - b.y + dy * px);
    tile.alpha = alpha;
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

/**
 * Туман: не ровная сетка точек по всему полю, а длинные светлые гряды,
 * которые плывут, и лёгкая ровная дымка между ними. Гряды — волны с целым
 * числом периодов на сторону рисунка (иначе плитки не сойдутся краями),
 * вытянутые вдоль ветра и изломанные второй волной; край гряды — вперемешку.
 */
function fogTexture(): Texture {
  const veil = (k: number): [RGB, number] => [[255, 255, 255], Math.round(255 * k)];
  const side = 256;
  const t = (Math.PI * 2) / side;
  const bank = veil(FOG_BANK);
  // Между грядами — ровная лёгкая дымка: земля под туманом бледнее и серее.
  const haze = veil(FOG_HAZE);
  return texFrom(side, side, (x, y) => {
    const long = Math.sin(t * (x + 2 * y) + 2.4 * Math.sin(t * x + 0.6) + 1.1 * Math.sin(t * 2 * y + 2));
    const cross = Math.sin(t * (3 * x - y) + 1.7 * Math.sin(t * 2 * y + 1.1));
    const fine = Math.sin(t * (7 * x + 5 * y) + 0.4) * 0.6 + Math.sin(t * (11 * x - 9 * y) + 2.2) * 0.4;
    const v = 0.5 + 0.24 * long + 0.2 * cross + 0.07 * fine;
    if (v < 0.5) return haze;
    if (v >= 0.66) return bank;
    // Край гряды — вперемешку, к середине гуще.
    const dense = v >= 0.6 ? 12 : v >= 0.55 ? 8 : 4;
    return bayer(x, y) < dense ? bank : haze;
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
