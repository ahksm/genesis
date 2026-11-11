// Живая вода: блики бегут по поверхности (четыре кадра), а в дождь по ней
// расходятся круги. Сама вода испечена в куске земли — здесь только то, что
// движется, и только на видимых клетках.

import { WATER_FROZEN } from '../api';
import { Container, Sprite, type Texture } from 'pixi.js';
import type { ViewRect } from './camera';
import { CELL, type Cells } from './cells';
import { hash2 } from './pixels';

/** Как часто сменяется кадр бликов, мс. */
const FRAME_MS = 230;
const MAX_GLINTS = 420;
const MAX_RIPPLES = 60;

export class WaterFx {
  readonly root = new Container();
  private readonly cells: Cells;
  private readonly glints: Sprite[] = [];
  private readonly ripples: Sprite[] = [];
  private textures: Record<string, Texture> = {};
  private frame = 0;
  private at = 0;
  private raining = false;
  private rect: ViewRect = { x: 0, y: 0, w: 0, h: 0 };
  private tint = 0xffffff;

  constructor(cells: Cells) {
    this.cells = cells;
  }

  setTextures(textures: Record<string, Texture>): void {
    this.textures = textures;
  }

  setTint(tint: number): void {
    this.tint = tint;
    this.root.tint = tint;
  }

  setRaining(on: boolean): void {
    this.raining = on;
  }

  setRect(rect: ViewRect): void {
    this.rect = rect;
    this.layout();
  }

  /** Шаг кадра; true — картинку надо перерисовать. */
  update(now: number): boolean {
    if (now - this.at < FRAME_MS) return false;
    this.at = now;
    this.frame = (this.frame + 1) & 3;
    this.layout();
    return true;
  }

  hideAll(): void {
    for (const s of this.glints) s.visible = false;
    for (const s of this.ripples) s.visible = false;
  }

  private layout(): void {
    const cells = this.cells;
    const glint = this.textures[`f_glint${this.frame}`];
    if (!glint) return;
    const x0 = Math.max(0, Math.floor(this.rect.x));
    const x1 = Math.min(cells.width - 1, Math.ceil(this.rect.x + this.rect.w));
    const y0 = Math.max(0, Math.floor(this.rect.y));
    const y1 = Math.min(cells.height - 1, Math.ceil(this.rect.y + this.rect.h));
    let n = 0;
    let r = 0;
    const ripple = this.textures[`f_ripple${this.frame & 1}`];
    for (let y = y0; y <= y1 && n < MAX_GLINTS; y++) {
      for (let x = x0; x <= x1 && n < MAX_GLINTS; x++) {
        const i = y * cells.width + x;
        if (cells.depthAt(i) === 0) continue;
        if ((cells.flagsAt(i) & WATER_FROZEN) !== 0) continue;
        // Своя задержка у клетки: блики не мигают всем полем разом.
        if ((hash2(x, y, 17) + this.frame) % 3 !== 0) continue;
        const s = this.take(this.glints, n++, this.root);
        s.texture = glint;
        s.position.set(x * CELL, y * CELL);
        s.visible = true;
        if (this.raining && ripple && r < MAX_RIPPLES && (hash2(x, y, 19) + this.frame) % 7 === 0) {
          const rip = this.take(this.ripples, r++, this.root);
          rip.texture = ripple;
          rip.position.set(x * CELL + (hash2(x, y, 21) % 10), y * CELL + (hash2(x, y, 23) % 10));
          rip.visible = true;
        }
      }
    }
    for (let i = n; i < this.glints.length; i++) {
      const s = this.glints[i];
      if (s) s.visible = false;
    }
    for (let i = r; i < this.ripples.length; i++) {
      const s = this.ripples[i];
      if (s) s.visible = false;
    }
  }

  private take(pool: Sprite[], i: number, layer: Container): Sprite {
    let s = pool[i];
    if (!s) {
      s = new Sprite();
      s.anchor.set(0, 0);
      s.tint = this.tint;
      layer.addChild(s);
      pool[i] = s;
    }
    return s;
  }
}
