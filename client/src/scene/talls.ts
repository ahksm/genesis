// Высокие вещи: деревья, кусты, злаки, грибы, камыш, горки еды. Они выше
// клетки и заходят на соседние, поэтому рисуются отдельными картинками и
// расставляются по глубине вместе с агентами (кто южнее — тот впереди).
// Показываются только те, что попали в окно.

import { WATER_SNOW } from '../api';
import type { Container, Sprite, Texture } from 'pixi.js';
import { Sprite as PixiSprite } from 'pixi.js';
import type { ViewRect } from './camera';
import { CELL, type Cells } from './cells';
import { hash2 } from './pixels';

/** Где у клетки «земля»: по этой линии вещи стоят и сортируются по глубине. */
export const GROUND_Y = CELL - 2;

/**
 * Лёгкая разница в оттенке у соседних деревьев: лес не должен быть одним
 * ровным пятном. Это множители цвета, а не новые краски.
 */
const SHADES = [0xffffff, 0xf2f6ee, 0xeaf0e4, 0xf6efdf, 0xe4ece2, 0xfbf4e8];

function mulTint(a: number, b: number): number {
  const r = (((a >> 16) & 255) * ((b >> 16) & 255)) / 255;
  const g = (((a >> 8) & 255) * ((b >> 8) & 255)) / 255;
  const bl = ((a & 255) * (b & 255)) / 255;
  return (Math.round(r) << 16) | (Math.round(g) << 8) | Math.round(bl);
}

export class Talls {
  private readonly cells: Cells;
  private readonly layer: Container;
  private readonly pool: Sprite[] = [];
  private used = 0;
  private textures: Record<string, Texture> = {};
  private tint = 0xffffff;
  private rect: ViewRect | null = null;

  constructor(cells: Cells, layer: Container) {
    this.cells = cells;
    this.layer = layer;
  }

  setTextures(textures: Record<string, Texture>): void {
    this.textures = textures;
  }

  setTint(tint: number): void {
    if (tint === this.tint) return;
    this.tint = tint;
    // Оттенок каждой кроны свой, поэтому проще расставить заново.
    if (this.rect) this.update(this.rect);
  }

  /** Расставляет картинки по видимым клеткам. */
  update(rect: ViewRect): void {
    const cells = this.cells;
    this.rect = rect;
    let n = 0;
    // Запас: крона дерева высотой до двух клеток заходит сверху, а снизу
    // вещь южнее экрана может выглядывать верхушкой.
    const x0 = Math.max(0, Math.floor(rect.x) - 2);
    const x1 = Math.min(cells.width - 1, Math.ceil(rect.x + rect.w) + 2);
    const y0 = Math.max(0, Math.floor(rect.y) - 1);
    const y1 = Math.min(cells.height - 1, Math.ceil(rect.y + rect.h) + 3);
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const i = y * cells.width + x;
        const id = cells.tall[i] ?? 0;
        if (id === 0) continue;
        const kind = cells.tallKinds[id - 1];
        if (!kind) continue;
        const snow = (cells.flagsAt(i) & WATER_SNOW) !== 0;
        const tex = this.textures[snow ? kind.snowFrame : kind.frame] ?? this.textures[kind.frame];
        if (!tex) continue;
        const sprite = this.take(n++);
        sprite.texture = tex;
        const w = tex.width;
        const h = tex.height;
        const jitter = hash2(x, y, 13);
        // Сдвиг: лес не должен стоять по линейке. Высокие вещи гуляют сильнее,
        // мелкие (грибы, злаки) — чуть, иначе уедут с своей клетки.
        const wide = kind.tall;
        const jx = (jitter % (wide ? 9 : 5)) - (wide ? 4 : 2);
        const jy = ((jitter >>> 3) % (wide ? 5 : 3)) - (wide ? 2 : 1);
        const left = x * CELL + 8 - (w >> 1) + jx;
        const top = y * CELL + GROUND_Y - h + jy;
        const mirror = kind.mirror && ((jitter >>> 6) & 1) === 1;
        sprite.scale.x = mirror ? -1 : 1;
        sprite.position.set(mirror ? left + w : left, top);
        sprite.zIndex = y * CELL + GROUND_Y;
        sprite.tint = mulTint(this.tint, SHADES[(jitter >>> 9) % SHADES.length] ?? 0xffffff);
        sprite.visible = true;
      }
    }
    for (let i = n; i < this.used; i++) {
      const s = this.pool[i];
      if (s) s.visible = false;
    }
    this.used = n;
  }

  private take(i: number): Sprite {
    let s = this.pool[i];
    if (!s) {
      s = new PixiSprite();
      s.anchor.set(0, 0);
      this.layer.addChild(s);
      this.pool[i] = s;
    }
    return s;
  }

  /** Прячет всё (например, на обзорной картинке). */
  hideAll(): void {
    for (let i = 0; i < this.used; i++) {
      const s = this.pool[i];
      if (s) s.visible = false;
    }
    this.used = 0;
  }

  /**
   * Высокая вещь (дерево) заслоняет эту клетку: агента на ней надо показать
   * контуром. Крона накрывает клетку и одну-две к северу от своей.
   */
  hides(x: number, y: number): boolean {
    const cells = this.cells;
    for (let dy = 0; dy <= 2; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const nx = x + dx;
        const ny = y + dy;
        if (nx < 0 || ny < 0 || nx >= cells.width || ny >= cells.height) continue;
        const id = cells.tall[ny * cells.width + nx] ?? 0;
        if (id === 0) continue;
        if (!cells.tallKinds[id - 1]?.tall) continue;
        // Своя клетка: агент стоит перед стволом, его видно.
        if (dy === 0 && dx === 0) continue;
        return true;
      }
    }
    return false;
  }
}
