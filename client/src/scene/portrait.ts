// Портрет агента: сборка из слоёв на сетке 32×32 и вывод на страницу.
//
// Облик приходит из `lookOf`, настроение — из `moodOf`: портрет показывает
// ровно то же, что фигурка на карте, только крупно. Портрет рисуется на
// обычном холсте страницы целым числом пикселей (без сглаживания) и хранится
// в небольшом кеше по сочетанию «облик + настроение + состояние».

import { MOOD_COLOURS, MOOD_ICONS } from './art-faces';
import { BUST_BANDAGE, BUST_BODY, BUST_BODY_Y, BUST_FACES, BUST_HAIR, BUST_HEAD, BUST_HEAD_Y, BUST_HOOD, BUST_OVER, BUST_STILL, BUST_SWADDLE, BUST_TUFT, PORTRAIT, type FacePart } from './art-portrait';
import { garmentOf } from './art-garments';
import { composeFigure, isSmall, lookKey, type CharacterLook, type FigureExtras, type FigureFrame } from './character';
import type { Mood } from './mood';
import { accentRamp, FACE, FIBRE_RAMPS, HAIR_GREY, HAIR_RAMPS, PAL, sickSkin, SKIN_RAMPS, type Ramp4, type RGB } from './palette';
import { blit, emptyRaster, type Raster } from './pixels';

export { PORTRAIT };

export interface PortraitState {
  /** Ранен: повязка на голове. */
  bandage?: boolean;
  /** Болен: кожа бледная, с зеленцой. */
  sick?: boolean;
  /** Умер: глаза закрыты (настроения у умершего нет). */
  still?: boolean;
}

const INK = PAL['ink'] as RGB;

function put(dst: Raster, x: number, y: number, c: RGB, alpha = 1): void {
  if (x < 0 || y < 0 || x >= dst.w || y >= dst.h) return;
  const o = (y * dst.w + x) * 4;
  if (alpha >= 1 || (dst.rgba[o + 3] ?? 0) === 0) {
    dst.rgba[o] = c[0];
    dst.rgba[o + 1] = c[1];
    dst.rgba[o + 2] = c[2];
    dst.rgba[o + 3] = alpha >= 1 ? 255 : Math.round(alpha * 255);
    return;
  }
  // Полупрозрачный знак поверх кожи: тот же тон темнее или румянее.
  dst.rgba[o] = Math.round(c[0] * alpha + (dst.rgba[o] ?? 0) * (1 - alpha));
  dst.rgba[o + 1] = Math.round(c[1] * alpha + (dst.rgba[o + 1] ?? 0) * (1 - alpha));
  dst.rgba[o + 2] = Math.round(c[2] * alpha + (dst.rgba[o + 2] ?? 0) * (1 - alpha));
}

type ClothKind = 'fibre' | 'accent' | 'skin';

/**
 * Чем закрашен пиксель ткани на портрете — те же три вида одежды, что на
 * фигурке: у рубахи вырез и пояс, у накидки голое плечо и кайма по косому
 * краю, у длинной рубахи ворот своего цвета. Незнакомый вид рисуется рубахой.
 */
function clothAt(garment: string, x: number, y: number): ClothKind {
  const r = y - 23;
  // Пелёнка: край своего цвета под подбородком.
  if (garment === 'swaddle') return y <= 22 ? 'accent' : 'fibre';
  if (garment === 'wrap') {
    // Край накидки идёт от левого плеча к правой подмышке.
    const edge = 12 + r * 3;
    if (x > edge) return 'skin';
    if (x > edge - 3) return 'accent';
    return 'fibre';
  }
  const dx = Math.abs(x - 15.5);
  if (garment === 'robe') {
    if ((r === 0 && dx < 4) || (r === 1 && dx < 5) || (r === 2 && dx < 4) || (r === 3 && dx < 2)) return 'accent';
    return 'fibre';
  }
  // Рубаха: вырез углом и пояс у нижнего края портрета.
  if ((r === 0 && dx < 3) || (r === 1 && dx < 2) || (r === 2 && dx < 1)) return 'skin';
  if (y >= 30) return 'accent';
  return 'fibre';
}

function paintBody(dst: Raster, look: CharacterLook, skin: Ramp4): void {
  const g = garmentOf(look.garment);
  const fibre = FIBRE_RAMPS[g.fibre] as Ramp4;
  const accent = accentRamp(look.garmentColour);
  // Младенец — в пелёнке; дети худенькие, сложение видно с подростков.
  const baby = look.body === 'baby';
  const grid = baby ? BUST_SWADDLE : BUST_BODY[look.body === 'adult' || look.body === 'youth' ? look.build : 'slim'];
  const id = baby ? 'swaddle' : g.id;
  for (let gy = 0; gy < grid.length; gy++) {
    const row = grid[gy] ?? '';
    const y = BUST_BODY_Y + gy;
    let first = -1;
    let last = -1;
    for (let x = 0; x < row.length; x++) {
      if (row[x] !== 'C') continue;
      if (first < 0) first = x;
      last = x;
    }
    const n = last - first + 1;
    for (let x = 0; x < row.length; x++) {
      const ch = row[x];
      if (ch === 'o') put(dst, x, y, INK);
      else if (ch === 'S') put(dst, x, y, skin[2]);
      else if (ch === 's') put(dst, x, y, skin[1]);
      else if (ch === 'C') {
        const i = x - first;
        // Слева свет, справа тень; под подбородком ткань темнее.
        let shade = i < Math.round(n * 0.22) ? 3 : i >= n - Math.round(n * 0.3) ? 1 : 2;
        const kind = clothAt(id, x, y);
        if (kind === 'skin') {
          put(dst, x, y, skin[shade === 1 || y === 23 ? 1 : 2]);
          continue;
        }
        if (y === 23 && shade > 1) shade -= 1;
        // Тонкая тень у края выреза рубахи: вырез читается и на светлой коже.
        if (kind === 'fibre' && id !== 'wrap' && id !== 'robe' && id !== 'swaddle' && clothAt(id, x - 1, y) === 'skin') shade = 1;
        put(dst, x, y, (kind === 'accent' ? accent : fibre)[shade as 1 | 2 | 3]);
      }
    }
  }
}

/** soft — у маленьких тень на щеке только у самого края: лицо мягче. */
function paintHead(dst: Raster, skin: Ramp4, soft = false): void {
  for (let gy = 0; gy < BUST_HEAD.length; gy++) {
    const row = BUST_HEAD[gy] ?? '';
    for (let x = 0; x < row.length; x++) {
      const ch = row[x];
      if (ch === 'o') put(dst, x, BUST_HEAD_Y + gy, INK);
      else if (ch === 'S') put(dst, x, BUST_HEAD_Y + gy, skin[2]);
      else if (ch === 's') put(dst, x, BUST_HEAD_Y + gy, skin[soft && row[x + 1] === 's' ? 2 : 1]);
      else if (ch === 'L') put(dst, x, BUST_HEAD_Y + gy, skin[3]);
    }
  }
}

/** Капюшон пелёнки младенца: та же ткань, свет слева, тень справа. */
function paintHood(dst: Raster, look: CharacterLook): void {
  const fibre = FIBRE_RAMPS[garmentOf(look.garment).fibre] as Ramp4;
  for (let y = 0; y < BUST_HOOD.length; y++) {
    const row = BUST_HOOD[y] ?? '';
    for (let x = 0; x < row.length; x++) {
      const ch = row[x];
      if (ch === 'o') put(dst, x, y, INK);
      else if (ch === 'C') put(dst, x, y, fibre[x < 11 ? 3 : x > 20 ? 1 : 2]);
    }
  }
}

function paintHair(dst: Raster, look: CharacterLook, hair: Ramp4): void {
  if (look.body === 'baby') {
    paintHood(dst, look);
    return;
  }
  // У малыша волосы ещё короткие.
  const grid = isSmall(look.body) ? BUST_TUFT : BUST_HAIR[look.hairStyle];
  for (let y = 0; y < grid.length; y++) {
    const row = grid[y] ?? '';
    for (let x = 0; x < row.length; x++) {
      const ch = row[x];
      if (ch === 'o') put(dst, x, y, INK);
      else if (ch === 'H') put(dst, x, y, hair[3]);
      else if (ch === 'h') put(dst, x, y, hair[2]);
      else if (ch === 'G') put(dst, x, y, hair[1]);
    }
  }
}

const ENERGY = PAL['energy'] as RGB;
const LINEN = PAL['linen'] as RGB;
const LINEN_SHADE: RGB = [196, 190, 200];

function paintPart(dst: Raster, p: FacePart, skin: Ramp4, hair: Ramp4): void {
  for (let gy = 0; gy < p.rows.length; gy++) {
    const row = p.rows[gy] ?? '';
    for (let gx = 0; gx < row.length; gx++) {
      const x = p.x + gx;
      const y = p.y + gy;
      switch (row[gx]) {
        case 'e':
          put(dst, x, y, FACE['eye'] as RGB);
          break;
        case 'W':
          put(dst, x, y, FACE['tooth'] as RGB);
          break;
        case 'l':
          put(dst, x, y, skin[0]);
          break;
        case 'd':
          put(dst, x, y, FACE['eye'] as RGB, 0.75);
          break;
        case 'b':
          put(dst, x, y, hair[1]);
          break;
        case 'n':
          put(dst, x, y, skin[1]);
          break;
        case 'm':
          put(dst, x, y, skin[0]);
          break;
        case 'M':
          put(dst, x, y, FACE['mouth'] as RGB);
          break;
        case 't':
          put(dst, x, y, FACE['tooth'] as RGB);
          break;
        case 'c':
          put(dst, x, y, FACE['chill'] as RGB);
          break;
        case 'r':
          put(dst, x, y, FACE['blush'] as RGB, 0.45);
          break;
        case 'f':
          put(dst, x, y, FACE['flush'] as RGB, 0.45);
          break;
        case 'g':
          put(dst, x, y, skin[1]);
          break;
        case 'a':
          put(dst, x, y, FACE['sweat'] as RGB);
          break;
        case 'A':
          put(dst, x, y, FACE['sweatLight'] as RGB);
          break;
        case 'v':
          put(dst, x, y, FACE['chill'] as RGB);
          break;
        case 'z':
          put(dst, x, y, ENERGY);
          break;
        case 'B':
          put(dst, x, y, LINEN);
          break;
        case 'k':
          put(dst, x, y, LINEN_SHADE);
          break;
        default:
          break;
      }
    }
  }
}

/**
 * Портрет 32×32. `mood = null` — без черт лица (вид агентов `figure`).
 */
export function composePortrait(look: CharacterLook, mood: Mood | null, state: PortraitState = {}): Raster {
  const out = emptyRaster(PORTRAIT, PORTRAIT);
  const base = SKIN_RAMPS[((look.skin % SKIN_RAMPS.length) + SKIN_RAMPS.length) % SKIN_RAMPS.length] as Ramp4;
  const skin = state.sick ? sickSkin(base) : base;
  const hair = HAIR_RAMPS[look.ageStage === 'elder' ? HAIR_GREY : ((look.hairColour % HAIR_GREY) + HAIR_GREY) % HAIR_GREY] as Ramp4;
  paintBody(out, look, skin);
  const small = isSmall(look.body);
  paintHead(out, skin, small);
  // Брови у маленьких — едва заметные, в тон кожи.
  const brows = small ? skin : hair;
  if (state.still) for (const p of BUST_STILL) paintPart(out, p, skin, brows);
  else if (mood) for (const p of BUST_FACES[mood]) paintPart(out, p, skin, brows);
  paintHair(out, look, hair);
  if (state.bandage) paintPart(out, BUST_BANDAGE, skin, hair);
  if (mood && !state.still) for (const p of BUST_OVER[mood] ?? []) paintPart(out, p, skin, hair);
  return out;
}

// ---- вывод на страницу ----

/** Сколько портретов держать в памяти: при 1000 агентов хватает на всех с запасом. */
const CACHE_MAX = 1500;
const cache = new Map<string, ImageData>();

function portraitKey(look: CharacterLook, mood: Mood | null, state: PortraitState): string {
  return `${lookKey(look)}|${mood ?? '-'}|${state.bandage ? 1 : 0}${state.sick ? 1 : 0}${state.still ? 1 : 0}`;
}

function imageOf(look: CharacterLook, mood: Mood | null, state: PortraitState): ImageData {
  const key = portraitKey(look, mood, state);
  let img = cache.get(key);
  if (!img) {
    const r = composePortrait(look, mood, state);
    img = new ImageData(r.w, r.h);
    img.data.set(r.rgba);
    if (cache.size >= CACHE_MAX) cache.clear();
    cache.set(key, img);
  }
  return img;
}

/** Холст под портрет: 32×32 пикселя рисунка, на странице — в `scale` раз крупнее. */
export function portraitCanvas(scale: number, cls = 'portrait'): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = PORTRAIT;
  c.height = PORTRAIT;
  c.className = cls;
  c.style.width = `${PORTRAIT * scale}px`;
  c.style.height = `${PORTRAIT * scale}px`;
  return c;
}

/**
 * Рисует портрет на холсте. Возвращает false, если на холсте уже был он же
 * (тогда ничего не делалось): список агентов зовёт это на каждом обновлении.
 */
export function drawPortrait(canvas: HTMLCanvasElement, look: CharacterLook, mood: Mood | null, state: PortraitState = {}): boolean {
  const key = portraitKey(look, mood, state);
  if (canvas.dataset['portrait'] === key) return false;
  canvas.dataset['portrait'] = key;
  const ctx = canvas.getContext('2d');
  if (!ctx) return false;
  ctx.putImageData(imageOf(look, mood, state), 0, 0);
  return true;
}

/** Растр → холст страницы, увеличенный в `scale` раз целыми пикселями. */
function rasterCanvas(r: Raster, scale: number, cls: string): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = r.w;
  c.height = r.h;
  c.className = cls;
  c.style.width = `${r.w * scale}px`;
  c.style.height = `${r.h * scale}px`;
  const img = new ImageData(r.w, r.h);
  img.data.set(r.rgba);
  c.getContext('2d')?.putImageData(img, 0, 0);
  return c;
}

/** Фигурка с карты (с лицом и повязкой) картинкой для легенды. */
export function figureCanvas(look: CharacterLook, frame: FigureFrame, scale: number, extras: FigureExtras = {}): HTMLCanvasElement {
  return rasterCanvas(composeFigure(look, frame, extras), scale, 'legend-pix');
}

/**
 * Взрослый с ребёнком на руках (для легенды): та же сборка, что на карте —
 * свёрток у груди, малыш на бедре.
 */
export function heldCanvas(adult: CharacterLook, child: CharacterLook, scale: number, faces: boolean): HTMLCanvasElement {
  const big = composeFigure(adult, 'fig_s_stand', { mood: faces ? 'care' : null });
  const small = composeFigure(child, 'fig_held_s', { mood: faces ? 'calm' : null });
  const baby = child.body === 'baby';
  const left = baby ? (big.w >> 1) - (small.w >> 1) : (big.w >> 1) - 2;
  const top = baby ? 10 : 8;
  const out = emptyRaster(Math.max(big.w, left + small.w), Math.max(big.h, top + small.h));
  blit(out, big, 0, 0);
  blit(out, small, left, top);
  return rasterCanvas(out, scale, 'legend-pix');
}

/** Значок настроения 7×7 (для жетонов, у которых лиц нет): отвлечённый знак в цвете настроения. */
export function moodIconCanvas(mood: Mood, scale = 2): HTMLCanvasElement {
  const rows = MOOD_ICONS[mood];
  const hex = MOOD_COLOURS[mood];
  const n = Number.parseInt(hex.slice(1), 16);
  const c: RGB = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  const r = emptyRaster(7, 7);
  rows.forEach((row, y) => {
    for (let x = 0; x < row.length; x++) {
      if (row[x] === 'T') put(r, x, y, c);
      else if (row[x] === 't') put(r, x, y, [255, 255, 255]);
    }
  });
  return rasterCanvas(r, scale, 'mood-icon');
}
