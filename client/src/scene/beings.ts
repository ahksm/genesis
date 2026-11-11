// Агенты на сцене: человечек (с простым лицом или без него) или жетон, в
// своём цвете. По виду
// понятно, что агент делает: идёт (два кадра шага и четыре стороны), стоит,
// ест (рука у рта), пьёт (присел к воде), отдыхает сидя, спит (лёжа, с «z»),
// болен (розовый шарик над головой), ранен (повязка), здоровье на исходе;
// над головой — пузырёк с тем, чего ему не хватает. Кого заслонила крона,
// того видно светлым контуром с заливкой его цвета.

import { MARK_INJURED, MARK_SICK, type AgentAction, type Need } from '../api';
import { Container, Sprite, Texture } from 'pixi.js';
import type { ViewRect } from './camera';
import { CELL } from './cells';
import { agentColour, hairColour } from './look';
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
  /** Тело: тень, кольцо, фигурка, волосы, рубаха, повязка. Сортируется по глубине вместе с деревьями. */
  box: Container;
  shadow: Sprite;
  ring: Sprite;
  base: Sprite;
  hair: Sprite;
  cloth: Sprite;
  /** Глаза (вид `figure_face`); у кадра со спины и у жетона их нет. */
  face: Sprite | null;
  bandage: Sprite | null;
  pip: Sprite | null;
  /** Отметки над головой: «болен» и пузырёк нужды. Лежат поверх погоды и ночи. */
  top: Container;
  sick: Sprite | null;
  bubble: Sprite | null;
  ghostFill: Sprite;
  ghostLine: Sprite;
  label: Container | null;
  colour: number;
  hairColour: number;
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

/** Цвет точки у жетона по тому, что он делает. */
const PIP_TINT: Record<string, number> = { eat: 0xff8a1f, drink: 0x3b8cff, rest: 0xa66bff };

export class Beings {
  private readonly layer: Container;
  private readonly ghostLayer: Container;
  private readonly markLayer: Container;
  private readonly labelLayer: Container;
  /** Куда сейчас кладутся тела: обычный слой или слой поверх накладок. */
  private home: Container;
  private textures: Record<string, Texture> = {};
  private readonly map = new Map<number, Being>();
  private look: 'token' | 'figure' = 'figure';
  /** Рисовать ли фигуркам простое лицо. */
  private faces = false;
  private selected: number | null = null;
  private tint = 0xffffff;
  private gen = 0;
  private lastFrameAt = 0;
  private far = false;
  /** Проверка, заслонена ли клетка кроной (ставит сцена). */
  hidesAt: (x: number, y: number) => boolean = () => false;

  constructor(layer: Container, ghostLayer: Container, markLayer: Container, labelLayer: Container) {
    this.layer = layer;
    this.home = layer;
    this.ghostLayer = ghostLayer;
    this.markLayer = markLayer;
    this.labelLayer = labelLayer;
  }

  setTextures(textures: Record<string, Texture>): void {
    this.textures = textures;
    for (const b of this.map.values()) this.applyLook(b, performance.now());
  }

  setLook(look: 'token' | 'figure' | 'figure_face'): void {
    this.look = look === 'token' ? 'token' : 'figure';
    this.faces = look === 'figure_face';
  }

  setTint(tint: number): void {
    this.tint = tint;
  }

  setSelected(id: number | null): void {
    this.selected = id;
  }

  /**
   * Поднять агентов поверх слоёв-накладок (когда включён хоть один слой):
   * иначе цветные клетки слоя закрашивают фигурки. Деревья остаются внизу.
   */
  setRaised(layer: Container | null): void {
    const home = layer ?? this.layer;
    if (home === this.home) return;
    this.home = home;
    for (const b of this.map.values()) home.addChild(b.box);
  }

  /** Самое мелкое приближение: фигурки малы, под каждой — цветное кольцо. */
  setFar(far: boolean): void {
    this.far = far;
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
      this.drop(b);
      this.map.delete(id);
    }
  }

  private drop(b: Being): void {
    b.box.destroy({ children: true });
    b.top.destroy({ children: true });
    b.ghostFill.destroy();
    b.ghostLine.destroy();
    b.label?.destroy({ children: true });
  }

  private create(a: MapAgent): Being {
    const box = new Container();
    const shadow = new Sprite();
    const ring = new Sprite();
    const base = new Sprite();
    const hair = new Sprite();
    const cloth = new Sprite();
    for (const s of [shadow, ring, base, hair, cloth]) s.anchor.set(0, 0);
    box.addChild(shadow, ring, base, hair, cloth);
    this.home.addChild(box);
    const top = new Container();
    this.markLayer.addChild(top);
    const ghostFill = new Sprite();
    const ghostLine = new Sprite();
    for (const g of [ghostFill, ghostLine]) {
      g.anchor.set(0, 0);
      g.visible = false;
      this.ghostLayer.addChild(g);
    }
    ghostFill.alpha = 0.35;
    ghostLine.alpha = 0.9;
    // Здесь же найдётся место размеру и варианту рисунка (ребёнок, пол):
    // кадр выбирает `frameOf`, а всё остальное от кадра не зависит.
    const b: Being = {
      id: a.id,
      data: a,
      box,
      shadow,
      ring,
      base,
      hair,
      cloth,
      face: null,
      bandage: null,
      pip: null,
      top,
      sick: null,
      bubble: null,
      ghostFill,
      ghostLine,
      label: null,
      colour: agentColour(a.id),
      hairColour: hairColour(a.id),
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
      if (a.action === 'eat') return 'fig_eat';
      if (a.action === 'drink') return 'fig_drink';
    }
    const side = b.facing === 'w' ? 'e' : b.facing;
    if (!moving) return `fig_${side}_stand`;
    const phase = Math.floor(now / STEP_MS) % 2 === 0 ? 1 : 2;
    return `fig_${side}_walk${phase}`;
  }

  private applyLook(b: Being, now: number): string {
    const name = this.frameOf(b, now);
    const base = this.textures[`b_${name}`];
    const cloth = this.textures[`t_${name}`];
    const hair = this.textures[`h_${name}`];
    if (base) b.base.texture = base;
    if (cloth) b.cloth.texture = cloth;
    if (hair) b.hair.texture = hair;
    const fallback = this.look === 'token' ? 'tok_stand' : 'fig_s_stand';
    const line = this.textures[`s_${name}`] ?? this.textures[`s_${fallback}`];
    const fill = this.textures[`sf_${name}`] ?? this.textures[`sf_${fallback}`];
    if (line) b.ghostLine.texture = line;
    if (fill) b.ghostFill.texture = fill;
    return name;
  }

  /**
   * Двигает, оживляет и расставляет агентов; true — что-то движется.
   * detail = false — вид издали: считаем только где кто, рисунки не нужны.
   */
  tick(now: number, rect: ViewRect, detail = true): boolean {
    let animating = false;
    const pulse = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(now / 180));
    const raised = this.home !== this.layer;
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
      b.top.visible = inView;
      b.ghostFill.visible = false;
      b.ghostLine.visible = false;
      if (b.label) b.label.visible = false;
      if (!inView) continue;
      const frame = this.applyLook(b, now);
      this.place(b, now, pulse, frame, raised);
      if (b.dur > 0 || b.data.lowHealth) animating = true;
    }
    return animating;
  }

  private place(b: Being, now: number, pulse: number, frame: string, raised: boolean): void {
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
    for (const s of [b.base, b.cloth, b.hair]) {
      s.scale.x = mirror ? -1 : 1;
      s.position.set(mirror ? left + w : left, top);
    }
    b.base.tint = this.tint;
    b.cloth.tint = mulTint(b.colour, this.tint);
    b.hair.tint = mulTint(b.hairColour, this.tint);

    // Тень под ногами: агент стоит на земле, а не висит над ней.
    const shadowTex = this.textures['m_shadow'];
    if (shadowTex && !b.data.asleep) {
      b.shadow.texture = shadowTex;
      b.shadow.visible = true;
      b.shadow.position.set(px - (shadowTex.width >> 1), py - 2);
    } else {
      b.shadow.visible = false;
    }

    // Кольцо под ногами: выбранный — светлое, у кого здоровье на исходе —
    // красное. На самом мелком приближении кольцо своего цвета есть у всех:
    // фигурка в дюжину пикселей иначе теряется среди кустов.
    const ringTex = this.textures['m_ring'];
    const chosen = this.selected === b.id;
    if (ringTex && (chosen || b.data.lowHealth || this.far)) {
      b.ring.texture = ringTex;
      b.ring.visible = true;
      b.ring.position.set(px - (ringTex.width >> 1), py - 3);
      b.ring.tint = chosen ? 0xffffff : b.data.lowHealth ? 0xff3b3b : brighten(b.colour);
      b.ring.alpha = chosen || !b.data.lowHealth ? 1 : pulse;
    } else {
      b.ring.visible = false;
    }

    // Простое лицо: глаза поверх головы (под повязкой).
    const faceTex = this.faces ? this.textures[`e_${frame}`] : undefined;
    if (faceTex) {
      if (!b.face) {
        b.face = new Sprite();
        b.face.anchor.set(0, 0);
        b.box.addChild(b.face);
      }
      b.face.texture = faceTex;
      b.face.visible = true;
      b.face.scale.x = mirror ? -1 : 1;
      b.face.position.set(mirror ? left + w : left, top);
      b.face.tint = this.tint;
    } else if (b.face) {
      b.face.visible = false;
    }

    // Повязка раненого — на самой фигурке.
    const marks = b.data.marks ?? 0;
    const bandTex = (marks & MARK_INJURED) !== 0 ? this.textures[`x_${frame}`] : undefined;
    if (bandTex) {
      if (!b.bandage) {
        b.bandage = new Sprite();
        b.bandage.anchor.set(0, 0);
        b.box.addChild(b.bandage);
      }
      b.bandage.texture = bandTex;
      b.bandage.visible = true;
      b.bandage.scale.x = mirror ? -1 : 1;
      b.bandage.position.set(mirror ? left + w : left, top);
    } else if (b.bandage) {
      b.bandage.visible = false;
    }

    // Жетон не меняет позы: чем он занят, говорит цветная точка сбоку.
    const pipTint = this.look === 'token' && !b.data.asleep && b.dur <= 0 ? PIP_TINT[String(b.data.action ?? '')] : undefined;
    const pipTex = pipTint !== undefined ? this.textures['m_pip'] : undefined;
    if (pipTex && pipTint !== undefined) {
      if (!b.pip) {
        b.pip = new Sprite();
        b.pip.anchor.set(0, 0);
        b.box.addChild(b.pip);
      }
      b.pip.texture = pipTex;
      b.pip.tint = pipTint;
      b.pip.visible = true;
      b.pip.position.set(left + w - 1, py - pipTex.height);
    } else if (b.pip) {
      b.pip.visible = false;
    }

    // «Болен» — розовый шарик над головой, слева от пузырька.
    const sickTex = (marks & MARK_SICK) !== 0 ? this.textures['m_mark_sick'] : undefined;
    if (sickTex) {
      if (!b.sick) {
        b.sick = new Sprite();
        b.sick.anchor.set(0, 0);
        b.top.addChild(b.sick);
      }
      b.sick.texture = sickTex;
      b.sick.visible = true;
      b.sick.position.set(px - sickTex.width - 1, top - sickTex.height + 1);
    } else if (b.sick) {
      b.sick.visible = false;
    }

    // Пузырёк с нуждой; спящему — «z».
    const need = b.data.asleep ? 'energy' : b.data.need;
    const bubbleTex = need ? this.textures[`u_${need}`] : undefined;
    if (bubbleTex) {
      if (!b.bubble) {
        b.bubble = new Sprite();
        b.bubble.anchor.set(0, 0);
        b.top.addChild(b.bubble);
      }
      b.bubble.texture = bubbleTex;
      b.bubble.visible = true;
      const bob = Math.sin(now / 420 + b.id) > 0 ? 0 : 1;
      b.bubble.position.set(px + 1, top - bubbleTex.height + 2 - bob);
    } else if (b.bubble) {
      b.bubble.visible = false;
    }

    // Контур сквозь крону: агента не теряем. Поверх накладок он и так на виду.
    if (!raised && this.hidesAt(Math.round(b.curX), Math.round(b.curY))) {
      for (const g of [b.ghostFill, b.ghostLine]) {
        g.visible = true;
        g.scale.x = mirror ? -1 : 1;
        g.position.set(mirror ? left + w + 1 : left - 1, top - 1);
      }
      b.ghostFill.tint = b.colour;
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

  /** Середина фигурки агента в клетках (для колец и линий слоя «Болезни»). */
  pointOf(id: number): { x: number; y: number } | null {
    const b = this.map.get(id);
    if (!b || b.data.hidden) return null;
    const tall = this.look === 'token' ? 13 : b.data.asleep ? 8 : 18;
    return { x: b.curX + 0.5, y: b.curY + (GROUND_Y - tall / 2) / CELL };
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
    for (const b of this.map.values()) this.drop(b);
    this.map.clear();
  }
}

/** Цвет кольца на мелком приближении: цвет агента, но ярче — его должно быть видно на любой земле. */
function brighten(colour: number): number {
  const r = (colour >> 16) & 255;
  const g = (colour >> 8) & 255;
  const b = colour & 255;
  const up = (v: number): number => Math.round(v + (255 - v) * 0.45);
  return (up(r) << 16) | (up(g) << 8) | up(b);
}

/** Цвет агента под цветом освещения (ночью бледнее, но различим). */
function mulTint(colour: number, tint: number): number {
  const r = (((colour >> 16) & 255) * ((tint >> 16) & 255)) / 255;
  const g = (((colour >> 8) & 255) * ((tint >> 8) & 255)) / 255;
  const b = ((colour & 255) * (tint & 255)) / 255;
  return (Math.round(r) << 16) | (Math.round(g) << 8) | Math.round(b);
}
