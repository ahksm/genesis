// Агенты на сцене: человечек (с простым лицом или без него) или жетон, в
// своём цвете. По виду
// понятно, что агент делает: идёт (два кадра шага и четыре стороны), стоит,
// ест (рука у рта), пьёт (присел к воде), отдыхает сидя, спит (лёжа, с «z»),
// болен (розовый шарик над головой), ранен (повязка), здоровье на исходе;
// над головой — пузырёк с тем, чего ему не хватает. Кого заслонила крона,
// того видно светлым контуром с заливкой его цвета.
//
// Часть 3: рост по размеру тела (младенец — свёрток, малыш, ребёнок,
// подросток, взрослый), пол по силуэту, ребёнок на руках — у груди того, кто
// его несёт (или на плече, если тот идёт от зрителя), и движется вместе с
// ним; младенец, которого положили, лежит рядом со взрослым, а не под ним;
// у женщины, чья беременность уже заметна, — маленький круг с точкой у пояса.

import { MARK_INJURED, MARK_SICK, type AgentAction, type Need } from '../api';
import { Container, Sprite, Texture } from 'pixi.js';
import type { ViewRect } from './camera';
import { CELL } from './cells';
// [персонажи] Облик и настроение приходят из `lookOf` и `moodOf`; фигурка
// собирается из слоёв в кеше `CharacterSheets`.
import { frameMeta, isFigureFrame, isSmall, lookKey, type CharacterLook, type FigureFrame } from './character';
import { looks } from './kinlook';
import { hairColour } from './look';
import type { Mood } from './mood';
import type { CharacterSheets } from './sheets';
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
  /** [персонажи] Настроение из `moodOf`: лицо, опущенная голова, дрожь, пот. */
  mood?: Mood | null;
  /** Пол. */
  male?: boolean;
  /** Размер тела, ‰ взрослого. */
  size?: number;
  /** Кто несёт его на руках. */
  carriedBy?: number | null;
  /** Беременность уже видна со стороны (`pregnancy_visible`). */
  pregnant?: boolean;
  /** Мать ребёнка младше 12 лет (для слоя «Семьи»). */
  mother?: number | null;
}

/** Где фигурка стоит на экране в пикселях рисунка (после `place`). */
interface Placed {
  px: number;
  py: number;
  left: number;
  top: number;
  w: number;
  h: number;
  mirror: boolean;
  /** Кадр рисунка. */
  frame: string;
  /** Глубина (zIndex) тела. */
  z: number;
  /** Номер такта сцены, в который поставлена. */
  gen: number;
}

/** [персонажи] Шаг дрожи замёрзшего и шаг капли пота, мс. */
const SHIVER_MS = 130;
const SWEAT_MS = 520;
/** Высота подписи выбранного, пикселей рисунка. */
const LABEL_H = 9;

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
  /** Ближняя дуга кольца выбранного — поверх высоких вещей. */
  ringTop: Sprite | null;
  ghostFill: Sprite;
  ghostLine: Sprite;
  label: Container | null;
  colour: number;
  hairColour: number;
  /** [персонажи] Облик, его ключ и собранные кадры (пока не сменилось состояние тела). */
  look: CharacterLook;
  lookId: string;
  frames: Map<string, Texture>;
  /** Для какого состояния тела и какого поколения кеша собраны `frames`. */
  framesBody: string;
  framesGen: number;
  /** Где поставлен в последний раз (ребёнку на руках нужно место того, кто несёт). */
  at: Placed | null;
  /** Отметка «беременность заметна». */
  preg: Sprite | null;
  sweat: Sprite | null;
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
  /** Что на прошлом шаге было у отметок, которые движутся сами (пузырёк, капля, дрожь, кольцо): кадр нужен, только когда это сменилось. */
  beat: number;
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
  /** Номер прохода `tick`: по нему видно, что место того, кто несёт, уже посчитано в этом кадре. */
  private pass = 0;
  /** [персонажи] Кеш собранных фигурок (ставит сцена). */
  private sheets: CharacterSheets | null = null;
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

  /** [персонажи] Кеш собранных фигурок: без него человечки не рисуются. */
  setSheets(sheets: CharacterSheets): void {
    this.sheets = sheets;
  }

  /** [персонажи] Что показать на портрете агента: облик, настроение, болен ли, ранен ли. */
  faceOf(id: number): { look: CharacterLook; mood: Mood | null; sick: boolean; bandage: boolean } | null {
    const b = this.map.get(id);
    if (!b) return null;
    const marks = b.data.marks ?? 0;
    return { look: b.look, mood: b.data.mood ?? null, sick: (marks & MARK_SICK) !== 0, bandage: (marks & MARK_INJURED) !== 0 };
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
      this.refreshLook(b);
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

  /** [персонажи] Облик из книги обликов: меняется, когда узнали родителей или агент подрос. */
  private refreshLook(b: Being): boolean {
    const look = looks.of(b.id);
    if (look === b.look) return false;
    b.look = look;
    b.lookId = lookKey(look);
    b.colour = look.garmentColour;
    b.frames.clear();
    b.framesBody = '';
    return true;
  }

  /** Книга обликов узнала новых родителей: перерисовать изменившихся (и на паузе). */
  refreshLooks(): boolean {
    let changed = false;
    for (const b of this.map.values()) if (this.refreshLook(b)) changed = true;
    return changed;
  }

  private drop(b: Being): void {
    b.box.destroy({ children: true });
    b.top.destroy({ children: true });
    b.ghostFill.destroy();
    b.ghostLine.destroy();
    b.label?.destroy({ children: true });
    b.preg?.destroy();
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
    // [персонажи] Облик — из книги обликов (`kinlook.ts`): номер, родители, пол и рост.
    const look = looks.of(a.id);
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
      ringTop: null,
      ghostFill,
      ghostLine,
      label: null,
      colour: look.garmentColour,
      hairColour: hairColour(a.id),
      look,
      lookId: lookKey(look),
      frames: new Map(),
      framesBody: '',
      framesGen: -1,
      at: null,
      preg: null,
      sweat: null,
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
      beat: -1,
    };
    this.map.set(a.id, b);
    return b;
  }

  /** Кто несёт этого агента на руках (если тот на карте). */
  private carrierOf(b: Being): Being | null {
    const by = b.data.carriedBy;
    if (by === null || by === undefined) return null;
    const c = this.map.get(by);
    return c && !c.data.hidden ? c : null;
  }

  /** Кадр рисунка по тому, что агент делает. */
  private frameOf(b: Being, now: number): string {
    const a = b.data;
    const body = b.look.body;
    if (this.look === 'token') {
      // Пол — формой головки, дети — жетоном меньше.
      const male = b.look.sex === 'male';
      if (isSmall(body)) return male ? 'tok_bm_stand' : 'tok_b_stand';
      if (body === 'child') return male ? 'tok_cm_stand' : 'tok_c_stand';
      if (a.asleep) return male ? 'tok_m_lie' : 'tok_lie';
      return male ? 'tok_m_stand' : 'tok_stand';
    }
    // На руках: у груди, а если тот, кто несёт, идёт от зрителя, — на плече.
    const carrier = isSmall(body) ? this.carrierOf(b) : null;
    if (carrier) {
      const cf = carrier.at?.frame ?? 'fig_s_stand';
      if (cf === 'fig_lie') return 'fig_lie';
      if (cf.startsWith('fig_n_')) return 'fig_held_n';
      if (cf.startsWith('fig_e_') || cf === 'fig_drink') return 'fig_held_e';
      return 'fig_held_s';
    }
    if (a.asleep || body === 'baby') return 'fig_lie';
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

  /**
   * [персонажи] Собранный кадр человечка из кеша (у агента — своя короткая
   * память на кадры). От состояния тела зависит сам рисунок: у больного кожа
   * бледная, усталый опускает голову. null — в кеше нет места до следующего
   * кадра: фигурка пока остаётся с прежним рисунком.
   */
  private figureTexture(b: Being, sheets: CharacterSheets, frame: FigureFrame, ghost: '' | 'line' | 'fill' = ''): Texture | null {
    const marks = b.data.marks ?? 0;
    const sick = (marks & MARK_SICK) !== 0;
    const slump = b.data.mood === 'tired';
    // Лицо и повязка маленьких — в самом рисунке: от них зависит и ключ.
    const small = isSmall(b.look.body);
    const mood = small && this.faces ? (b.data.mood ?? 'calm') : null;
    const bandage = small && (marks & MARK_INJURED) !== 0;
    const bodyKey = `${sick ? 1 : 0}${slump ? 1 : 0}${mood ?? '-'}${bandage ? 1 : 0}`;
    if (b.framesBody !== bodyKey || b.framesGen !== sheets.generation) {
      b.framesBody = bodyKey;
      b.framesGen = sheets.generation;
      b.frames.clear();
    }
    const id = ghost ? `${frame}|${ghost}` : frame;
    const hit = b.frames.get(id);
    if (hit) return hit;
    // Сюда доходим только за новым рисунком: строка-ключ на каждом кадре не собирается.
    const key = `${b.lookId}|${bodyKey}`;
    const body = small ? { sick, slump, mood, bandage } : { sick, slump };
    if (ghost) {
      const g = sheets.ghost(key, b.look, body, frame);
      if (!g) return null;
      b.frames.set(`${frame}|line`, g.line);
      b.frames.set(`${frame}|fill`, g.fill);
      return ghost === 'line' ? g.line : g.fill;
    }
    const tex = sheets.frame(key, b.look, body, frame);
    if (tex) b.frames.set(id, tex);
    return tex;
  }

  private applyLook(b: Being, now: number): string {
    const name = this.frameOf(b, now);
    // [персонажи] Человечек — один собранный рисунок; жетон — как прежде, из слоёв атласа.
    const sheets = this.sheets;
    const figure = this.look !== 'token' && sheets !== null && isFigureFrame(name);
    b.cloth.visible = !figure;
    b.hair.visible = !figure;
    if (figure) {
      const tex = this.figureTexture(b, sheets, name);
      if (tex) b.base.texture = tex;
      return name;
    }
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
    const raised = this.home !== this.layer;
    // [персонажи] Дрожь, капля пота, пузырёк и кольцо двигаются шагами: кадр
    // нужен только на смене шага и только если у кого-то на экране что-то
    // сменилось. Стоящие агенты поэтому не заставляют рисовать каждый кадр.
    const beat = Math.floor(now / SHIVER_MS) * SHIVER_MS;
    const pulse = 0.35 + 0.65 * (0.5 + 0.5 * Math.sin(beat / 180));
    const generation = this.sheets?.generation ?? 0;
    // [персонажи] Если в прошлом кадре в кеше фигурок кончилось место, он начинается заново здесь, до расстановки.
    this.sheets?.beginFrame();
    this.pass++;
    // Ребёнка на руках ставим после того, кто его несёт: ему нужно его место.
    const held: Being[] = [];
    for (const b of this.map.values()) {
      if (this.carrierOf(b)) {
        held.push(b);
        continue;
      }
      if (this.step(b, now, rect, detail, beat, pulse, raised)) animating = true;
    }
    for (const b of held) if (this.step(b, now, rect, detail, beat, pulse, raised)) animating = true;
    // [персонажи] Новые рисунки — в видеопамять; если кеш начался заново или ждёт этого, нужен ещё кадр.
    if (this.sheets) {
      if (this.sheets.generation !== generation || this.sheets.pending) animating = true;
      this.sheets.flush();
    }
    return animating;
  }

  /** Один агент за кадр: шаг, рисунок, место. true — он ещё движется или его отметки сменились. */
  private step(b: Being, now: number, rect: ViewRect, detail: boolean, beat: number, pulse: number, raised: boolean): boolean {
    let animating = false;
    const carrier = this.carrierOf(b);
    if (carrier) {
      // На руках — там же, где тот, кто несёт, и смотрит туда же.
      b.fromX = b.toX = b.curX = carrier.curX;
      b.fromY = b.toY = b.curY = carrier.curY;
      b.dur = 0;
      b.facing = carrier.facing;
    }
    {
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
      if (b.preg) b.preg.visible = false;
      if (!inView) return animating;
      const frame = this.applyLook(b, now);
      const was = b.beat;
      this.place(b, beat, pulse, frame, raised);
      if (b.dur > 0 || b.beat !== was) animating = true;
    }
    return animating;
  }

  /**
   * Где нарисовать ребёнка на руках: у груди того, кто несёт (поперёк, лицом
   * к зрителю), сбоку у груди в профиль, на плече со спины; малыш — на бедре;
   * рядом с тем, кто лёг спать. Жетон — у нижнего края жетона взрослого.
   */
  private heldSpot(b: Being, c: Placed, w: number, h: number, frame: string): { left: number; top: number; mirror: boolean } {
    if (this.look === 'token') return { left: c.left - (w >> 1) + 1, top: c.top + c.h - h - 1, mirror: false };
    const baby = b.look.body === 'baby';
    // Взрослый лежит: ребёнок лежит перед ним, головой к его груди.
    if (frame === 'fig_lie') return { left: c.left + 4, top: c.top + c.h - h + 4, mirror: false };
    const sitting = c.frame === 'fig_sit' || c.frame === 'fig_eat';
    const chest = c.top + (sitting ? 11 : 10);
    if (frame === 'fig_held_n') return baby ? { left: c.px + 2, top: c.top + 6, mirror: false } : { left: c.px - 1, top: c.top + 8, mirror: false };
    if (frame === 'fig_held_e') {
      const from = baby ? c.px - 4 : c.px - 3;
      const top = baby ? chest : c.top + 8;
      // Тот, кто несёт, смотрит на запад: ребёнок у его груди с другой стороны.
      return c.mirror ? { left: 2 * c.px - from - w, top, mirror: true } : { left: from, top, mirror: false };
    }
    return baby ? { left: c.px - (w >> 1), top: chest, mirror: false } : { left: c.px - 2, top: c.top + 8, mirror: false };
  }

  /** Стоит ли в той же клетке кто-то крупнее (тогда маленького рисуем рядом, а не под ним). */
  private besideBigger(b: Being): boolean {
    const x = Math.round(b.curX);
    const y = Math.round(b.curY);
    for (const o of this.map.values()) {
      if (o === b || o.data.hidden || isSmall(o.look.body) || this.carrierOf(o)) continue;
      if (Math.round(o.curX) === x && Math.round(o.curY) === y) return true;
    }
    return false;
  }

  /** `now` — время шага отметок (дрожь, капля, пузырёк, кольцо), а не время кадра. */
  private place(b: Being, now: number, pulse: number, frame: string, raised: boolean): void {
    const px = Math.round(b.curX * CELL + CELL / 2);
    const py = Math.round(b.curY * CELL + GROUND_Y);
    const tex = b.base.texture;
    const w = tex.width;
    const h = tex.height;
    let mirror = this.look === 'figure' && b.facing === 'w' && !b.data.asleep && b.look.body !== 'baby';
    const carrier = this.carrierOf(b);
    const c = carrier?.at && carrier.at.gen === this.pass && carrier.box.visible ? carrier.at : null;
    const small = isSmall(b.look.body);
    // [персонажи] Замёрзший дрожит: фигурка шагами сдвигается на пиксель туда-сюда.
    const figure = this.look === 'figure' && isFigureFrame(frame);
    const mood = figure ? (b.data.mood ?? null) : null;
    const shiver = mood === 'cold' && !b.data.asleep ? Math.floor(now / SHIVER_MS) & 1 : 0;
    /** Что сейчас у самодвижущихся отметок: по смене этого числа сцена понимает, что нужен кадр. */
    let beat = shiver;
    let left = px - (w >> 1) + shiver;
    let top = py - h;
    let z = py + 1;
    if (c) {
      const spot = this.heldSpot(b, c, w, h, frame);
      left = spot.left + shiver;
      top = spot.top;
      mirror = spot.mirror;
      z = c.z + 0.5;
    } else if (small && this.besideBigger(b)) {
      // Положенный младенец или малыш — рядом со взрослым, чуть впереди.
      left += b.look.body === 'baby' ? 8 : 7;
      z = py + 1.5;
    }
    b.box.position.set(0, 0);
    b.box.zIndex = z;
    b.at = { px, py, left, top, w, h, mirror, frame, z, gen: this.pass };
    for (const s of [b.base, b.cloth, b.hair]) {
      s.scale.x = mirror ? -1 : 1;
      s.position.set(mirror ? left + w : left, top);
    }
    b.base.tint = this.tint;
    b.cloth.tint = mulTint(b.colour, this.tint);
    b.hair.tint = mulTint(b.hairColour, this.tint);

    // Тень под ногами: агент стоит на земле, а не висит над ней.
    const shadowTex = this.textures['m_shadow'];
    if (shadowTex && !b.data.asleep && !c) {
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
    if (ringTex && !c && (chosen || b.data.lowHealth || this.far)) {
      b.ring.texture = ringTex;
      b.ring.visible = true;
      b.ring.position.set(px - (ringTex.width >> 1), py - 3);
      b.ring.tint = chosen ? 0xffffff : b.data.lowHealth ? 0xff3b3b : brighten(b.colour);
      b.ring.alpha = chosen || !b.data.lowHealth ? 1 : pulse;
      if (!chosen && b.data.lowHealth) beat |= (Math.floor(now / SHIVER_MS) & 1023) << 8;
    } else {
      b.ring.visible = false;
    }
    // Кольцо выбранного видно и за кустом: ближняя дуга рисуется ещё раз поверх
    // высоких вещей (дальняя остаётся за ногами, где ей и место).
    const frontTex = chosen && !c ? this.textures['m_ring_front'] : undefined;
    if (frontTex) {
      if (!b.ringTop) {
        b.ringTop = new Sprite();
        b.ringTop.anchor.set(0, 0);
        b.top.addChildAt(b.ringTop, 0);
      }
      b.ringTop.texture = frontTex;
      b.ringTop.visible = true;
      b.ringTop.position.set(px - (frontTex.width >> 1), py - 3);
    } else if (b.ringTop) {
      b.ringTop.visible = false;
    }

    // [персонажи] Лицо по настроению — слой поверх головы (под повязкой). Со
    // спины лица нет; у вида `figure` и у жетона его нет совсем.
    const meta = figure ? frameMeta(frame as FigureFrame) : null;
    const slump = meta && meta.slumps && mood === 'tired' ? 1 : 0;
    const lying = meta?.view === 'lie';
    /** Где слой головы стоит в кадре (у лежащего слой — во весь кадр). */
    const headX = meta && !lying ? meta.headX : 0;
    const headY = meta && !lying ? meta.headY + slump : 0;
    const layer = (s: Sprite): void => {
      s.visible = true;
      s.scale.x = mirror ? -1 : 1;
      s.position.set(mirror ? left + w - headX : left + headX, top + headY);
    };
    let faceTex: Texture | undefined;
    if (this.faces && meta && mood && !small) {
      if (lying) faceTex = this.textures['fc_lie'];
      else if (meta.view !== 'n') faceTex = this.textures[meta.eat ? `fc_${mood}_eat` : `fc_${mood}_${meta.view}`] ?? this.textures[`fc_calm_${meta.view}`];
    }
    if (faceTex) {
      if (!b.face) {
        b.face = new Sprite();
        b.face.anchor.set(0, 0);
        b.box.addChild(b.face);
      }
      b.face.texture = faceTex;
      layer(b.face);
      b.face.tint = this.tint;
    } else if (b.face) {
      b.face.visible = false;
    }

    // Повязка раненого — на самой фигурке (у человечка — вокруг головы).
    const marks = b.data.marks ?? 0;
    const injured = (marks & MARK_INJURED) !== 0;
    const bandTex = !injured || (small && meta) ? undefined : meta ? this.textures[lying ? 'bd_lie' : `bd_${meta.view}`] : this.textures[`x_${frame}`];
    if (bandTex) {
      if (!b.bandage) {
        b.bandage = new Sprite();
        b.bandage.anchor.set(0, 0);
        b.box.addChild(b.bandage);
      }
      b.bandage.texture = bandTex;
      if (meta) layer(b.bandage);
      else {
        b.bandage.visible = true;
        b.bandage.scale.x = mirror ? -1 : 1;
        b.bandage.position.set(mirror ? left + w : left, top);
      }
      b.bandage.tint = this.tint;
    } else if (b.bandage) {
      b.bandage.visible = false;
    }

    // [персонажи] Жарко: капля пота у виска, шагами сползает вниз.
    const sweatTex = mood === 'hot' && meta && !lying && !small ? this.textures['m_sweat'] : undefined;
    if (sweatTex && meta) {
      if (!b.sweat) {
        b.sweat = new Sprite();
        b.sweat.anchor.set(0, 0);
        b.box.addChild(b.sweat);
      }
      b.sweat.texture = sweatTex;
      b.sweat.visible = true;
      const drop = Math.floor(now / SWEAT_MS + b.id) % 3;
      beat |= (drop + 1) << 1;
      // У виска со стороны затылка: слева от головы, а у отражённого кадра — справа.
      // Середина капли — на контуре головы: снаружи не больше пикселя (там обычно волосы).
      const sx = mirror ? left + w - meta.headX - 4 : left + meta.headX + 1;
      b.sweat.position.set(sx, top + headY + 2 + drop);
      b.sweat.tint = this.tint;
    } else if (b.sweat) {
      b.sweat.visible = false;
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

    // Беременность заметна: маленький круг с точкой у пояса (у жетона — у основания).
    const pregTex = b.data.pregnant ? this.textures['m_pregnant'] : undefined;
    if (pregTex) {
      if (!b.preg) {
        b.preg = new Sprite();
        b.preg.anchor.set(0, 0);
        b.top.addChild(b.preg);
      }
      b.preg.texture = pregTex;
      b.preg.visible = true;
      if (this.look === 'token') b.preg.position.set(px + 2, py - pregTex.height);
      else if (lying) b.preg.position.set(left + w - 5, top - 3);
      else b.preg.position.set(px + 4, top + (frame === 'fig_sit' ? 9 : 11));
    } else if (b.preg) {
      b.preg.visible = false;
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
      beat |= (bob + 1) << 3;
      b.bubble.position.set(px + 1, top - bubbleTex.height + 2 - bob);
    } else if (b.bubble) {
      b.bubble.visible = false;
    }

    // Контур сквозь крону: агента не теряем. Поверх накладок он и так на виду.
    if (!raised && this.hidesAt(Math.round(b.curX), Math.round(b.curY))) {
      // [персонажи] У человечка контур свой — по его же собранному кадру.
      if (figure && this.sheets) {
        const line = this.figureTexture(b, this.sheets, frame as FigureFrame, 'line');
        const fill = this.figureTexture(b, this.sheets, frame as FigureFrame, 'fill');
        if (line) b.ghostLine.texture = line;
        if (fill) b.ghostFill.texture = fill;
      }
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
      // Подпись — вплотную к фигурке и никогда не на чужом теле, чтобы её не
      // приняли за имя соседа: над головой; если там сосед с севера или
      // значки (пузырёк, «болен») — под ногами; если снизу сосед, а сверху
      // только значки — над значками; если соседи и сверху, и снизу — сбоку
      // от головы, где свободно (а если заняты и бока — над значками северного соседа).
      let above = top - LABEL_H - 2;
      let marked = false;
      for (const s of [b.bubble, b.sick]) {
        if (!s || !s.visible) continue;
        marked = true;
        above = Math.min(above, Math.round(s.position.y) - LABEL_H - 1);
      }
      const north = this.neighbour(b, -1);
      const south = this.neighbour(b, 1);
      const lw = Math.round(b.label.width);
      let lx = px - Math.round(lw / 2);
      let ly = above;
      if ((north || marked) && !south) ly = py + 3;
      else if (north && south) {
        ly = top + 1;
        if (!this.neighbour(b, 0, 1)) lx = left + w + 1;
        else if (!this.neighbour(b, 0, -1)) lx = left - lw - 1;
        else {
          // Над головой северного соседа и над его значками.
          ly = top - CELL - LABEL_H - 2;
          const n = this.neighbourOf(b, -1, 0);
          for (const s of [n?.bubble, n?.sick]) if (s && s.visible) ly = Math.min(ly, Math.round(s.position.y) - LABEL_H - 1);
        }
      }
      b.label.position.set(lx, ly);
    } else if (b.label) {
      b.label.visible = false;
    }
    b.beat = beat;
  }

  /** Стоит ли кто-то в соседней клетке: к северу (dy = −1), к югу (dy = 1), к западу (dx = −1), к востоку (dx = 1). */
  private neighbour(b: Being, dy: number, dx = 0): boolean {
    return this.neighbourOf(b, dy, dx) !== null;
  }

  private neighbourOf(b: Being, dy: number, dx: number): Being | null {
    const x = Math.round(b.curX) + dx;
    const y = Math.round(b.curY) + dy;
    for (const o of this.map.values()) {
      if (o !== b && !o.data.hidden && Math.round(o.curX) === x && Math.round(o.curY) === y) return o;
    }
    return null;
  }

  /**
   * Сколько агентов (кроме `except`) задевает прямоугольник клеток: фигурка —
   * от пузырька над головой до ног. Подсказка под мышью встаёт с той стороны,
   * где закроет меньше соседей.
   */
  countIn(x0: number, y0: number, x1: number, y1: number, except: number): number {
    let n = 0;
    for (const b of this.map.values()) {
      if (b.id === except || b.data.hidden) continue;
      if (b.curX + 0.9 > x0 && b.curX + 0.1 < x1 && b.curY + 0.95 > y0 && b.curY - 0.9 < y1) n++;
    }
    return n;
  }

  /** Клетка, где агент виден сейчас (с учётом шага), или null. */
  spotOf(id: number): { x: number; y: number } | null {
    const b = this.map.get(id);
    return b && !b.data.hidden ? { x: b.curX, y: b.curY } : null;
  }

  /** Подпись «A12» из пиксельных цифр на тёмной подложке. */
  private makeLabel(id: number): Container {
    const box = new Container();
    const text = `A${id}`;
    const plate = new Sprite(Texture.WHITE);
    plate.tint = 0x241c2b;
    plate.alpha = 0.78;
    plate.width = text.length * 4 + 3;
    plate.height = LABEL_H;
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
    // Поставлен — середина его рисунка (у ребёнка на руках — у груди взрослого).
    const at = b.at;
    if (at && at.gen === this.pass) return { x: (at.left + at.w / 2) / CELL, y: (at.top + at.h / 2) / CELL };
    const tall = this.look === 'token' ? 13 : b.data.asleep ? 12 : 18;
    return { x: b.curX + 0.5, y: b.curY + (GROUND_Y - tall / 2) / CELL };
  }

  /** Для слоя «Семьи»: середины фигурок ребёнка младше 12 лет и его матери (оба на карте). */
  eachFamily(fn: (child: { x: number; y: number }, mother: { x: number; y: number }) => void): void {
    for (const b of this.map.values()) {
      const m = b.data.mother;
      if (m === null || m === undefined || b.data.hidden) continue;
      const mb = this.map.get(m);
      if (!mb || mb.data.hidden) continue;
      const c = this.pointOf(b.id);
      const p = this.pointOf(m);
      if (c && p) fn(c, p);
    }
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
      // Маленький (на руках или рядом со взрослым) — по середине его рисунка,
      // и при равной близости выигрывает он: он нарисован поверх.
      const at = b.at;
      const placed = at && at.gen === this.pass && isSmall(b.look.body);
      const cx = placed ? (at.left + at.w / 2) / CELL : b.curX + 0.5;
      const cy = placed ? (at.top + at.h / 2) / CELL : b.curY + 0.2;
      const d = Math.hypot(cellX - cx, cellY - cy) - (placed ? 0.12 : 0);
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
