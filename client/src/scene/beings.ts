// Агенты на сцене: человечек без черт лица или жетон, в своём цвете. По виду
// понятно, что агент делает: идёт (два кадра шага и четыре стороны), стоит,
// ест или пьёт, отдыхает, спит (лёжа, с «z»), болен, ранен, здоровье на
// исходе; над головой — пузырёк с тем, чего ему не хватает. Кого заслонила
// крона, того видно контуром.

import { MARK_INJURED, MARK_SICK, type AgentAction, type Need } from '../api';
import { Container, Sprite, Texture } from 'pixi.js';
import type { ViewRect } from './camera';
import { CELL } from './cells';
import { agentColour } from './look';
import { GROUND_Y } from './talls';

export interface MapAgent {
  id: number;
  x: number;
  y: number;
  asleep: boolean;
  need: Need | null;
  lowHealth: boolean;
  /** Отметки здоровья: биты MARK_* (в повторе — только болен и ранен). */
  marks: number;
  hidden?: boolean;
  /** Что делает сейчас; в повторе неизвестно. */
  action?: AgentAction | string | null;
}

/** Сколько миллисекунд длится один кадр шага. */
const STEP_MS = 150;
const MAX_LERP_MS = 300;

type Facing = 's' | 'n' | 'e' | 'w';

interface Being {
  id: number;
  data: MapAgent;
  box: Container;
  shadow: Sprite;
  ring: Sprite;
  base: Sprite;
  cloth: Sprite;
  sick: Sprite | null;
  hurt: Sprite | null;
  bubble: Sprite | null;
  ghost: Sprite;
  label: Container | null;
  colour: number;
  facing: Facing;
  fromX: number;
  fromY: number;
  toX: number;
  toY: number;
  curX: number;
  curY: number;
  start: number;
  dur: number;
  seen: number;
}

export class Beings {
  private readonly layer: Container;
  private readonly ghostLayer: Container;
  private readonly labelLayer: Container;
  private textures: Record<string, Texture> = {};
  private readonly map = new Map<number, Being>();
  private look: 'token' | 'figure' = 'figure';
  private selected: number | null = null;
  private tint = 0xffffff;
  private gen = 0;
  private lastFrameAt = 0;
  /** Проверка, заслонена ли клетка кроной (ставит сцена). */
  hidesAt: (x: number, y: number) => boolean = () => false;

  constructor(layer: Container, ghostLayer: Container, labelLayer: Container) {
    this.layer = layer;
    this.ghostLayer = ghostLayer;
    this.labelLayer = labelLayer;
  }

  setTextures(textures: Record<string, Texture>): void {
    this.textures = textures;
    for (const b of this.map.values()) this.applyLook(b, performance.now());
  }

  setLook(look: 'token' | 'figure'): void {
    this.look = look;
  }

  setTint(tint: number): void {
    this.tint = tint;
    for (const b of this.map.values()) b.base.tint = tint;
  }

  setSelected(id: number | null): void {
    this.selected = id;
  }

  get count(): number {
    return this.map.size;
  }

  /** Новый кадр: двигаем к новым клеткам плавно. */
  update(agents: MapAgent[], snap: boolean): void {
    const now = performance.now();
    const interval = this.lastFrameAt ? Math.min(MAX_LERP_MS, now - this.lastFrameAt) : 0;
    this.lastFrameAt = now;
    const gen = ++this.gen;
    for (const a of agents) {
      let b = this.map.get(a.id);
      if (!b) b = this.create(a);
      b.seen = gen;
      b.data = a;
      const jump = Math.hypot(a.x - b.toX, a.y - b.toY);
      if (snap || jump > 2 || interval <= 0) {
        b.fromX = b.toX = b.curX = a.x;
        b.fromY = b.toY = b.curY = a.y;
        b.dur = 0;
      } else if (a.x !== b.toX || a.y !== b.toY) {
        const dx = a.x - b.toX;
        const dy = a.y - b.toY;
        b.facing = Math.abs(dx) >= Math.abs(dy) ? (dx >= 0 ? 'e' : 'w') : dy >= 0 ? 's' : 'n';
        b.fromX = b.curX;
        b.fromY = b.curY;
        b.toX = a.x;
        b.toY = a.y;
        b.start = now;
        b.dur = interval;
      }
    }
    for (const [id, b] of this.map) {
      if (b.seen === gen) continue;
      b.box.destroy({ children: true });
      b.ghost.destroy();
      b.label?.destroy({ children: true });
      this.map.delete(id);
    }
  }

  private create(a: MapAgent): Being {
    const box = new Container();
    const shadow = new Sprite();
    const ring = new Sprite();
    const base = new Sprite();
    const cloth = new Sprite();
    for (const s of [shadow, ring, base, cloth]) s.anchor.set(0, 0);
    box.addChild(shadow, ring, base, cloth);
    this.layer.addChild(box);
    const ghost = new Sprite();
    ghost.anchor.set(0, 0);
    ghost.alpha = 0.6;
    ghost.visible = false;
    this.ghostLayer.addChild(ghost);
    const b: Being = {
      id: a.id,
      data: a,
      box,
      shadow,
      ring,
      base,
      cloth,
      sick: null,
      hurt: null,
      bubble: null,
      ghost,
      label: null,
      colour: agentColour(a.id),
      facing: 's',
      fromX: a.x,
      fromY: a.y,
      toX: a.x,
      toY: a.y,
      curX: a.x,
      curY: a.y,
      start: 0,
      dur: 0,
      seen: 0,
    };
    cloth.tint = b.colour;
    this.map.set(a.id, b);
    return b;
  }

  /** Кадр рисунка по тому, что агент делает. */
  private frameOf(b: Being, now: number): string {
    const a = b.data;
    if (this.look === 'token') return a.asleep ? 'tok_lie' : 'tok_stand';
    if (a.asleep) return 'fig_lie';
    const moving = b.dur > 0;
    if (!moving) {
      if (a.action === 'rest') return 'fig_sit';
      if (a.action === 'eat' || a.action === 'drink') return 'fig_reach';
    }
    const side = b.facing === 'w' ? 'e' : b.facing;
    if (!moving) return `fig_${side}_stand`;
    const phase = Math.floor(now / STEP_MS) % 2 === 0 ? 1 : 2;
    return `fig_${side}_walk${phase}`;
  }

  private applyLook(b: Being, now: number): void {
    const name = this.frameOf(b, now);
    const base = this.textures[`b_${name}`];
    const cloth = this.textures[`t_${name}`];
    if (base) b.base.texture = base;
    if (cloth) b.cloth.texture = cloth;
    const ghost = this.textures[`s_${name}`] ?? this.textures[`s_${this.look === 'token' ? 'tok_stand' : 'fig_s_stand'}`];
    if (ghost) b.ghost.texture = ghost;
  }

  /**
   * Двигает, оживляет и расставляет агентов; true — что-то движется.
   * detail = false — вид издали: считаем только где кто, рисунки не нужны.
   */
  tick(now: number, rect: ViewRect, detail = true): boolean {
    let animating = false;
    const pulse = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(now / 180));
    for (const b of this.map.values()) {
      if (b.dur > 0) {
        const k = Math.min(1, (now - b.start) / b.dur);
        const e = k * (2 - k);
        b.curX = b.fromX + (b.toX - b.fromX) * e;
        b.curY = b.fromY + (b.toY - b.fromY) * e;
        if (k >= 1) b.dur = 0;
        else animating = true;
      } else {
        b.curX = b.toX;
        b.curY = b.toY;
      }
      const inView =
        detail && !b.data.hidden && b.curX >= rect.x - 2 && b.curY >= rect.y - 3 && b.curX <= rect.x + rect.w + 2 && b.curY <= rect.y + rect.h + 2;
      b.box.visible = inView;
      b.ghost.visible = false;
      if (b.label) b.label.visible = false;
      if (!inView) continue;
      this.applyLook(b, now);
      this.place(b, now, pulse);
      if (b.dur > 0 || b.data.lowHealth) animating = true;
    }
    return animating;
  }

  private place(b: Being, now: number, pulse: number): void {
    const px = Math.round(b.curX * CELL + CELL / 2);
    const py = Math.round(b.curY * CELL + GROUND_Y);
    const tex = b.base.texture;
    const w = tex.width;
    const h = tex.height;
    const mirror = this.look === 'figure' && b.facing === 'w' && !b.data.asleep;
    const left = px - (w >> 1);
    const top = py - h;
    b.box.position.set(0, 0);
    b.box.zIndex = py + 1;
    for (const s of [b.base, b.cloth]) {
      s.scale.x = mirror ? -1 : 1;
      s.position.set(mirror ? left + w : left, top);
    }
    b.base.tint = this.tint;
    b.cloth.tint = mulTint(b.colour, this.tint);

    // Тень под ногами: агент стоит на земле, а не висит над ней.
    const shadowTex = this.textures['m_shadow'];
    if (shadowTex && !b.data.asleep) {
      b.shadow.texture = shadowTex;
      b.shadow.visible = true;
      b.shadow.position.set(px - (shadowTex.width >> 1), py - 2);
    } else {
      b.shadow.visible = false;
    }

    // Кольцо под ногами: выбранный — светлое, у кого здоровье на исходе — красное.
    const ringTex = this.textures['m_ring'];
    const chosen = this.selected === b.id;
    if (ringTex && (chosen || b.data.lowHealth)) {
      b.ring.texture = ringTex;
      b.ring.visible = true;
      b.ring.position.set(px - (ringTex.width >> 1), py - 3);
      b.ring.tint = chosen ? 0xffffff : 0xff3b3b;
      b.ring.alpha = chosen ? 1 : pulse;
    } else {
      b.ring.visible = false;
    }

    // Отметки «болен» и «ранен».
    const marks = b.data.marks ?? 0;
    this.mark(b, 'sick', (marks & MARK_SICK) !== 0, 'm_mark_sick', left - 9, top + 1);
    this.mark(b, 'hurt', (marks & MARK_INJURED) !== 0, 'm_mark_hurt', left + w + 1, top + 1);

    // Пузырёк с нуждой; спящему — «z».
    const need = b.data.asleep ? 'energy' : b.data.need;
    const bubbleTex = need ? this.textures[`u_${need}`] : undefined;
    if (bubbleTex) {
      if (!b.bubble) {
        b.bubble = new Sprite();
        b.bubble.anchor.set(0, 0);
        b.box.addChild(b.bubble);
      }
      b.bubble.texture = bubbleTex;
      b.bubble.visible = true;
      const bob = Math.sin(now / 420 + b.id) > 0 ? 0 : 1;
      b.bubble.position.set(px + 3, top - bubbleTex.height + 2 - bob);
    } else if (b.bubble) {
      b.bubble.visible = false;
    }

    // Контур сквозь крону: агента не теряем.
    if (this.hidesAt(Math.round(b.curX), Math.round(b.curY))) {
      b.ghost.visible = true;
      b.ghost.scale.x = mirror ? -1 : 1;
      b.ghost.position.set(mirror ? left + w : left, top);
      b.ghost.tint = b.colour;
    }

    // Подпись у выбранного.
    if (chosen) {
      if (!b.label) b.label = this.makeLabel(b.id);
      b.label.visible = true;
      b.label.position.set(px - Math.round(b.label.width / 2), top - 20);
    } else if (b.label) {
      b.label.visible = false;
    }
  }

  private mark(b: Being, slot: 'sick' | 'hurt', on: boolean, frame: string, x: number, y: number): void {
    let s = b[slot];
    const tex = this.textures[frame];
    if (!on || !tex) {
      if (s) s.visible = false;
      return;
    }
    if (!s) {
      s = new Sprite();
      s.anchor.set(0, 0);
      b.box.addChild(s);
      b[slot] = s;
    }
    s.texture = tex;
    s.visible = true;
    s.position.set(x, y);
  }

  /** Подпись «A12» из пиксельных цифр на тёмной подложке. */
  private makeLabel(id: number): Container {
    const box = new Container();
    const text = `A${id}`;
    const plate = new Sprite(Texture.WHITE);
    plate.tint = 0x241c2b;
    plate.alpha = 0.78;
    plate.width = text.length * 4 + 3;
    plate.height = 9;
    box.addChild(plate);
    let x = 2;
    for (const ch of text) {
      const tex = this.textures[`g_${ch}`];
      if (!tex) continue;
      const s = new Sprite(tex);
      s.position.set(x, 2);
      box.addChild(s);
      x += 4;
    }
    this.labelLayer.addChild(box);
    return box;
  }

  /** Где агент показан сейчас (с учётом плавного движения). */
  cellOf(id: number): { x: number; y: number } | null {
    const b = this.map.get(id);
    return b ? { x: b.toX, y: b.toY } : null;
  }

  /** Точка агента в пикселях рисунка (для линий слоя «Болезни»). */
  pointOf(id: number): { x: number; y: number } | null {
    const b = this.map.get(id);
    if (!b || b.data.hidden) return null;
    return { x: b.curX + 0.5, y: b.curY + 0.5 };
  }

  /** Клетки всех живых агентов: для первого приближения и обзорной картинки. */
  each(fn: (id: number, x: number, y: number, colour: number, hidden: boolean) => void): void {
    for (const b of this.map.values()) fn(b.id, b.curX, b.curY, b.colour, b.data.hidden === true);
  }

  /** Кто под точкой мира (в клетках, дробных); null — никого. */
  hitTest(cellX: number, cellY: number, radius: number): number | null {
    let best: number | null = null;
    let bestD = Infinity;
    for (const b of this.map.values()) {
      if (b.data.hidden) continue;
      // Фигурка стоит в клетке, а голова выше её середины: ловим и по ней.
      const dx = cellX - (b.curX + 0.5);
      const dy = cellY - (b.curY + 0.2);
      const d = Math.hypot(dx, dy);
      if (d <= radius && d < bestD) {
        bestD = d;
        best = b.id;
      }
    }
    return best;
  }

  clear(): void {
    for (const b of this.map.values()) {
      b.box.destroy({ children: true });
      b.ghost.destroy();
      b.label?.destroy({ children: true });
    }
    this.map.clear();
  }
}

/** Цвет агента под цветом освещения (ночью бледнее, но различим). */
function mulTint(colour: number, tint: number): number {
  const r = (((colour >> 16) & 255) * ((tint >> 16) & 255)) / 255;
  const g = (((colour >> 8) & 255) * ((tint >> 8) & 255)) / 255;
  const b = ((colour & 255) * (tint & 255)) / 255;
  return (Math.round(r) << 16) | (Math.round(g) << 8) | Math.round(b);
}
