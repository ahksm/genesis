// Разбор плиток земли: знак плитки → цвет. Ступень лестницы сдвигается по
// склону (отмывка рельефа), поэтому земля остаётся ровным цветом, а рельеф
// читается ступенями, а не размывкой.

import type { GroundTile } from './art-ground';
import { PAL, SHADE_MUL, type Ramp, type RGB, type Skin } from './palette';
import type { Raster } from './pixels';

export interface TileColours {
  base: RGB;
  dark: RGB;
  light: RGB;
  hi: RGB;
  flower: RGB;
  pebble: RGB;
  crack: RGB;
}

function mul(c: RGB, k: number): RGB {
  return [Math.min(255, Math.round(c[0] * k)), Math.min(255, Math.round(c[1] * k)), Math.min(255, Math.round(c[2] * k))];
}

function mix(a: RGB, b: RGB, k: number): RGB {
  return [Math.round(a[0] + (b[0] - a[0]) * k), Math.round(a[1] + (b[1] - a[1]) * k), Math.round(a[2] + (b[2] - a[2]) * k)];
}

/** Ступень лестницы со сдвигом по свету (−2…+1). */
export function step(ramp: Ramp, index: number, shift: number): RGB {
  const i = Math.max(0, Math.min(3, index + shift));
  return ramp[i] as RGB;
}

/** Цвет на каждый знак плитки для этой клетки. */
export function tileColours(ramp: Ramp, shift: number, flower: RGB | null): TileColours {
  const k = SHADE_MUL[Math.max(0, Math.min(3, shift + 2))] ?? 1;
  const dark = step(ramp, 0, shift);
  return {
    base: step(ramp, 1, shift),
    dark,
    light: step(ramp, 2, shift),
    hi: step(ramp, 3, shift),
    flower: flower ? mul(flower, k) : step(ramp, 2, shift),
    // Камешек серый, но берёт немного цвета своей земли: на буром поле он не
    // должен казаться синим.
    pebble: mul(mix(PAL['rock2'] as RGB, ramp[2] as RGB, 0.45), k),
    crack: mix(dark, PAL['ink'] as RGB, 0.22),
  };
}

/** Цвет цветка для клетки (весной и в начале лета); null — не цветёт. */
export function flowerFor(h: number, skin: Skin): RGB | null {
  if (!skin.flowers) return null;
  const pick = ['flowerW', 'flowerY', 'flowerP', 'flowerV'][h & 3] ?? 'flowerW';
  return PAL[pick] ?? null;
}

/** Плитка 16×16 в приёмник; пиксели непрозрачные. */
export function paintTile(dst: Raster, px: number, py: number, tile: GroundTile, c: TileColours): void {
  for (let y = 0; y < 16; y++) {
    const dy = py + y;
    if (dy < 0 || dy >= dst.h) continue;
    const row = tile[y] ?? '';
    for (let x = 0; x < 16; x++) {
      const dx = px + x;
      if (dx < 0 || dx >= dst.w) continue;
      const col = colourOf(row[x] ?? '.', c);
      const o = (dy * dst.w + dx) * 4;
      dst.rgba[o] = col[0];
      dst.rgba[o + 1] = col[1];
      dst.rgba[o + 2] = col[2];
      dst.rgba[o + 3] = 255;
    }
  }
}

function colourOf(ch: string, c: TileColours): RGB {
  switch (ch) {
    case 'd':
      return c.dark;
    case 'l':
      return c.light;
    case 'h':
      return c.hi;
    case 'f':
      return c.flower;
    case 'p':
      return c.pebble;
    case 'k':
      return c.crack;
    default:
      return c.base;
  }
}

/** Цвет одного пикселя плитки (нужен переходам между видами земли). */
export function tilePixel(tile: GroundTile, x: number, y: number, c: TileColours): RGB {
  return colourOf((tile[y & 15] ?? '')[x & 15] ?? '.', c);
}
