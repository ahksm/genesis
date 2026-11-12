// Свой облик у каждого агента и сборка фигурки из слоёв.
//
// 1. `lookOf(агент)` → облик: тон кожи, причёска, цвет волос, сложение, вид
//    одежды, цвет полосы на одежде, возраст. Это ЕДИНСТВЕННОЕ место, которое
//    решает, как агент выглядит. Сегодня страница знает об агенте одно
//    постоянное — его номер, поэтому облик выводится из номера (временно, но
//    не случайно: один и тот же номер всегда даёт один и тот же облик, и любые
//    двое из первых пятидесяти различаются хотя бы двумя чертами). Часть 3
//    «Живого мира» подаст сюда наследуемые гены (кожа, волосы, сложение), пол
//    и возраст; часть 5 — то, что агент на самом деле носит. Для этого у
//    `LookSource` есть необязательные поля: что передано, то и берётся.
//
// 2. `composeFrame(облик, кадр)` собирает кадр фигурки из слоёв: туловище и
//    ноги по сложению, одежда по таблице видов, голова в тоне кожи, волосы.
//    Лицо (`art-faces.ts`) и повязка — отдельные слои: сцена кладёт их поверх
//    готового кадра, а для легенды и списков их вклеивает `composeFigure`.
//
// Сборка не знает ни про страницу, ни про видеокарту: только растры в памяти.

import { BANDAGE, eatFaceGrid, FACE_LEGEND, faceGrid, LIE_FACE, SWEAT } from './art-faces';
import {
  DRINK,
  DRINK_HEAD,
  DRINK_TORSO_ROWS,
  DRINK_W,
  EAT_HAND,
  FIG_W,
  HEAD_H,
  HEADROOM,
  LEGS_E,
  LEGS_S,
  SIT,
  SIT_TORSO_ROWS,
  SKULL_E,
  SKULL_S,
  TORSO_E,
  TORSO_EAT,
  TORSO_S,
  BUILDS,
  type Build,
  type LegPose,
} from './art-figure';
import { GARMENTS, garmentOf, type GarmentKind } from './art-garments';
import { HAIR, HAIR_COLOUR_NAMES, HAIR_STYLE_NAMES, HAIR_STYLES, type HairStyle, type HeadView } from './art-hair';
import { agentColour } from './look';
import { DRAWN_MOODS, type Mood } from './mood';
import { accentRamp, FACE, FIBRE_RAMPS, HAIR_GREY, HAIR_RAMPS, PAL, sickSkin, SKIN_RAMPS, type Ramp4, type RGB } from './palette';
import { art, blit, emptyRaster, rasterise, type Raster } from './pixels';

export type { Build, HairStyle };
export type AgeStage = 'child' | 'adult' | 'elder';

/** Облик агента: всё, что видно на фигурке и портрете. */
export interface CharacterLook {
  /** Тон кожи: 0 (светлый) … 5 (тёмный). */
  skin: number;
  hairStyle: HairStyle;
  /** Цвет волос: 0…5 (лестницы палитры); у стариков волосы рисуются седыми. */
  hairColour: number;
  build: Build;
  /** Вид одежды: имя строки таблицы `GARMENTS`. */
  garment: string;
  /** Свой цвет агента (0xRRGGBB): полоса на одежде, кольцо, метка в списке. */
  garmentColour: number;
  /** Ребёнок, взрослый, старик. Сегодня все взрослые; ребёнок пока рисуется как взрослый. */
  ageStage: AgeStage;
}

/**
 * Что известно об агенте для облика. Сегодня — только номер. Остальные поля
 * заполнят следующие части: гены (кожа, волосы, сложение), возраст, надетое.
 */
export interface LookSource {
  id: number;
  skin?: number;
  hairStyle?: HairStyle;
  hairColour?: number;
  build?: Build;
  garment?: string;
  garmentColour?: number;
  ageStage?: AgeStage;
}

export const SKIN_TONES = SKIN_RAMPS.length;
export const HAIR_COLOURS = HAIR_GREY;

const mod = (v: number, n: number): number => ((Math.trunc(v) % n) + n) % n;

/**
 * Облик агента. Пока гены и одежда не приходят с сервера, черты выводятся из
 * номера: у каждой черты свой шаг, поэтому соседние номера не похожи ни одной
 * чертой, а любые двое из первых 150 различаются хотя бы двумя (проверяет
 * `npm run check:characters`).
 */
export function lookOf(a: LookSource): CharacterLook {
  const id = a.id;
  return {
    skin: a.skin ?? mod(id + Math.floor(id / 5), SKIN_TONES),
    hairStyle: a.hairStyle ?? (HAIR_STYLES[mod(2 * id + 2 * Math.floor(id / 11), HAIR_STYLES.length)] as HairStyle),
    hairColour: a.hairColour ?? mod(5 * id + Math.floor(id / 13), HAIR_COLOURS),
    build: a.build ?? (BUILDS[mod(id + Math.floor(id / 13), BUILDS.length)] as Build),
    garment: a.garment ?? (GARMENTS[mod(2 * id + 2 * Math.floor(id / 11), GARMENTS.length)] as GarmentKind).id,
    garmentColour: a.garmentColour ?? agentColour(id),
    ageStage: a.ageStage ?? 'adult',
  };
}

/** Облик одной строкой: ключ кеша текстур (одинаковые облики делят рисунки). */
export function lookKey(l: CharacterLook): string {
  return `${l.skin}.${l.hairStyle}.${l.hairColour}.${l.build}.${l.garment}.${l.garmentColour.toString(16)}.${l.ageStage}`;
}

/** Видимые черты облика по порядку (для проверки «различаются хотя бы двумя»). */
export function lookFeatures(l: CharacterLook): ReadonlyArray<string | number> {
  return [l.skin, l.hairStyle, hairRampIndex(l), l.build, l.garment, l.garmentColour];
}

const SKIN_NAMES = ['очень светлая', 'светлая', 'смуглая', 'оливковая', 'тёмная', 'очень тёмная'];
const BUILD_NAMES: Record<Build, string> = { slim: 'худощавое', medium: 'среднее', sturdy: 'крепкое' };

/** Облик словами — для карточки агента. */
export function describeLook(l: CharacterLook): Array<{ name: string; value: string }> {
  const g = garmentOf(l.garment);
  return [
    { name: 'Кожа', value: SKIN_NAMES[mod(l.skin, SKIN_TONES)] ?? '' },
    { name: 'Волосы', value: `${HAIR_COLOUR_NAMES[hairRampIndex(l)] ?? ''}, ${HAIR_STYLE_NAMES[l.hairStyle]}` },
    { name: 'Сложение', value: BUILD_NAMES[l.build] },
    { name: 'Одежда', value: `${g.name} (${g.fibreName}), ${g.accentName} своего цвета` },
  ];
}

function hairRampIndex(l: CharacterLook): number {
  return l.ageStage === 'elder' ? HAIR_GREY : mod(l.hairColour, HAIR_COLOURS);
}

// ---- кадры ----

export const FIGURE_FRAMES = [
  'fig_s_stand',
  'fig_s_walk1',
  'fig_s_walk2',
  'fig_n_stand',
  'fig_n_walk1',
  'fig_n_walk2',
  'fig_e_stand',
  'fig_e_walk1',
  'fig_e_walk2',
  'fig_eat',
  'fig_drink',
  'fig_sit',
  'fig_lie',
] as const;
export type FigureFrame = (typeof FIGURE_FRAMES)[number];

export function isFigureFrame(name: string): name is FigureFrame {
  return (FIGURE_FRAMES as readonly string[]).includes(name);
}

/** С какой стороны видна голова в кадре и где она (левый верхний угол сетки головы). */
export interface FrameMeta {
  view: HeadView | 'lie';
  headX: number;
  headY: number;
  /** Лицо без рта: рот закрыт рукой с едой. */
  eat: boolean;
  /** Может ли голова опускаться (усталость). */
  slumps: boolean;
}

function metaOf(frame: FigureFrame): FrameMeta {
  if (frame === 'fig_lie') return { view: 'lie', headX: 0, headY: 0, eat: false, slumps: false };
  if (frame === 'fig_drink') return { view: 'e', headX: DRINK_HEAD.x, headY: DRINK_HEAD.y, eat: false, slumps: false };
  const view: HeadView = frame.startsWith('fig_n_') ? 'n' : frame.startsWith('fig_e_') ? 'e' : 's';
  return { view, headX: 0, headY: HEADROOM, eat: frame === 'fig_eat', slumps: true };
}

/** Сведения о кадрах посчитаны один раз: сцена спрашивает их на каждом кадре у каждого агента. */
const FRAME_META = new Map<FigureFrame, Readonly<FrameMeta>>(FIGURE_FRAMES.map((f) => [f, metaOf(f)]));

export function frameMeta(frame: FigureFrame): Readonly<FrameMeta> {
  return FRAME_META.get(frame) ?? metaOf(frame);
}

/** Состояние, от которого зависит сам рисунок тела (а не слои поверх). */
export interface BodyState {
  /** Болен: кожа бледная, с зеленцой. */
  sick?: boolean;
  /** Устал: голова опущена на пиксель. */
  slump?: boolean;
}

interface Paints {
  skin: Ramp4;
  hair: Ramp4;
  fibre: Ramp4;
  accent: Ramp4;
  garment: GarmentKind;
}

function paintsOf(look: CharacterLook, state: BodyState): Paints {
  const garment = garmentOf(look.garment);
  const skin = SKIN_RAMPS[mod(look.skin, SKIN_TONES)] as Ramp4;
  return {
    skin: state.sick ? sickSkin(skin) : skin,
    hair: HAIR_RAMPS[hairRampIndex(look)] as Ramp4,
    fibre: FIBRE_RAMPS[garment.fibre] as Ramp4,
    accent: accentRamp(look.garmentColour),
    garment,
  };
}

const INK = PAL['ink'] as RGB;
const INK2 = PAL['ink2'] as RGB;
const FOOD = PAL['fruit1'] as RGB;
const WATER = PAL['water3'] as RGB;

function put(dst: Raster, x: number, y: number, c: RGB): void {
  if (x < 0 || y < 0 || x >= dst.w || y >= dst.h) return;
  const o = (y * dst.w + x) * 4;
  dst.rgba[o] = c[0];
  dst.rgba[o + 1] = c[1];
  dst.rgba[o + 2] = c[2];
  dst.rgba[o + 3] = 255;
}

/** Ступень света по месту в ряду: слева свет (3), справа тень (1). */
function shadeAt(i: number, n: number): 1 | 2 | 3 {
  if (n <= 1) return 2;
  const light = Math.max(1, Math.round(n * 0.25));
  const dark = Math.max(1, Math.round(n * 0.35));
  if (i < light) return 3;
  if (i >= n - dark) return 1;
  return 2;
}

type Cloth = 'fibre' | 'accent' | 'skin' | null;

/** Чем закрашен знак ткани у этой одежды (null — знак не про ткань). */
function clothKind(ch: string, g: GarmentKind): Cloth {
  switch (ch) {
    case 'C':
      return 'fibre';
    case 'T':
    case 't':
    case 'g':
      return g.long ? 'fibre' : null;
    case 'U':
    case 'u':
    case 'j':
      return g.long ? 'accent' : null;
    default:
      return null;
  }
}

/**
 * Кладёт сетку тела в растр. `torsoRows` — сколько верхних рядов сетки
 * считать туловищем (для правил одежды); 0 — правил нет (поза «пьёт», ноги).
 */
function paintBody(dst: Raster, grid: readonly string[], atX: number, atY: number, p: Paints, view: HeadView, torsoRows: number): void {
  const g = p.garment;
  for (let y = 0; y < grid.length; y++) {
    const row = grid[y] ?? '';
    // Пиксели ткани этого ряда слева направо: по ним ставятся свет и тень.
    const xs: number[] = [];
    for (let x = 0; x < row.length; x++) if (clothKind(row[x] ?? '.', g) !== null) xs.push(x);
    const n = xs.length;
    for (let x = 0; x < row.length; x++) {
      const ch = row[x] ?? '.';
      if (ch === '.' || ch === ' ') continue;
      const px = atX + x;
      const py = atY + y;
      let kind = clothKind(ch, g);
      if (kind !== null) {
        const i = xs.indexOf(x);
        if (ch === 'C' && y < torsoRows) kind = g.paint({ view, row: y, rows: torsoRows, left: i, right: n - 1 - i });
        const s = shadeAt(i, n);
        if (kind === 'skin') put(dst, px, py, p.skin[s === 1 ? 1 : 2]);
        else put(dst, px, py, (kind === 'accent' ? p.accent : p.fibre)[s]);
        continue;
      }
      switch (ch) {
        case 'o':
          put(dst, px, py, INK);
          break;
        case 'i':
          put(dst, px, py, INK2);
          break;
        case 'S':
        case 'T':
        case 'U':
          put(dst, px, py, p.skin[2]);
          break;
        case 's':
        case 't':
        case 'u':
          put(dst, px, py, p.skin[1]);
          break;
        case 'L':
          put(dst, px, py, p.skin[3]);
          break;
        case 'A':
          put(dst, px, py, g.sleeves === 'none' ? p.skin[2] : p.fibre[3]);
          break;
        case 'a':
          put(dst, px, py, g.sleeves === 'none' ? p.skin[1] : p.fibre[1]);
          break;
        case 'B':
          put(dst, px, py, g.sleeves === 'long' ? p.fibre[3] : p.skin[2]);
          break;
        case 'b':
          put(dst, px, py, g.sleeves === 'long' ? p.fibre[1] : p.skin[1]);
          break;
        case 'q':
          if (g.long) put(dst, px, py, INK);
          break;
        case 'F':
          put(dst, px, py, FOOD);
          break;
        case 'w':
          put(dst, px, py, WATER);
          break;
        default:
          break;
      }
    }
  }
}

function paintHair(dst: Raster, grid: readonly string[], atX: number, atY: number, hair: Ramp4): void {
  for (let y = 0; y < grid.length; y++) {
    const row = grid[y] ?? '';
    for (let x = 0; x < row.length; x++) {
      const ch = row[x];
      if (ch === 'o') put(dst, atX + x, atY + y, INK);
      else if (ch === 'H') put(dst, atX + x, atY + y, hair[3]);
      else if (ch === 'h') put(dst, atX + x, atY + y, hair[2]);
      else if (ch === 'G') put(dst, atX + x, atY + y, hair[1]);
    }
  }
}

/** Голова с волосами: левый верхний угол сетки головы — в (x, y). */
function paintHead(dst: Raster, look: CharacterLook, p: Paints, view: HeadView, x: number, y: number): void {
  paintBody(dst, view === 'e' ? SKULL_E : SKULL_S, x, y, p, view, 0);
  paintHair(dst, HAIR[look.hairStyle][view], x, y - HEADROOM, p.hair);
}

/** Транспонирование: стоячая фигурка ложится головой влево, светом вверх. */
function transpose(r: Raster): Raster {
  const out = emptyRaster(r.h, r.w);
  for (let y = 0; y < r.h; y++) {
    for (let x = 0; x < r.w; x++) {
      const from = (y * r.w + x) * 4;
      const to = (x * out.w + y) * 4;
      out.rgba[to] = r.rgba[from] ?? 0;
      out.rgba[to + 1] = r.rgba[from + 1] ?? 0;
      out.rgba[to + 2] = r.rgba[from + 2] ?? 0;
      out.rgba[to + 3] = r.rgba[from + 3] ?? 0;
    }
  }
  return out;
}

const TORSO_ROWS = 7;
/** Высота «короткой» стоячей фигурки, из которой получается лежащая. */
const LIE_H = HEADROOM + HEAD_H + TORSO_ROWS + 2;

/** Кадр фигурки без лица и повязки (их кладут отдельными слоями). */
export function composeFrame(look: CharacterLook, frame: FigureFrame, state: BodyState = {}): Raster {
  const p = paintsOf(look, state);
  const b = look.build;
  const meta = frameMeta(frame);
  const dy = state.slump && meta.slumps ? 1 : 0;

  if (frame === 'fig_lie') {
    const up = emptyRaster(FIG_W, LIE_H);
    paintBody(up, TORSO_S[b], 0, HEADROOM + HEAD_H, p, 's', TORSO_ROWS);
    paintBody(up, LEGS_S[b].short, 0, HEADROOM + HEAD_H + TORSO_ROWS, p, 's', 0);
    paintHead(up, look, p, 's', 0, HEADROOM);
    return transpose(up);
  }

  if (frame === 'fig_drink') {
    const grid = DRINK[b];
    const out = emptyRaster(DRINK_W, HEADROOM + HEAD_H + grid.length);
    paintBody(out, grid, 0, HEADROOM + HEAD_H, p, 'e', DRINK_TORSO_ROWS);
    paintHead(out, look, p, 'e', DRINK_HEAD.x, DRINK_HEAD.y);
    return out;
  }

  if (frame === 'fig_sit') {
    const grid = SIT[b];
    const out = emptyRaster(FIG_W, HEADROOM + HEAD_H + grid.length);
    paintBody(out, grid, 0, HEADROOM + HEAD_H, p, 's', SIT_TORSO_ROWS);
    paintHead(out, look, p, 's', 0, HEADROOM + dy);
    return out;
  }

  const pose = (frame.endsWith('walk1') ? 'walk1' : frame.endsWith('walk2') ? 'walk2' : 'stand') as Exclude<LegPose, 'short'>;
  // Ноги у сложений разной длины: худощавый на пиксель выше.
  const legs = meta.view === 'e' ? LEGS_E[b][pose] : LEGS_S[b][pose];
  const torsoY = HEADROOM + HEAD_H;
  const legsY = torsoY + TORSO_ROWS;
  const out = emptyRaster(FIG_W, legsY + legs.length);
  if (frame === 'fig_eat') {
    paintBody(out, TORSO_EAT[b], 0, torsoY, p, 's', TORSO_ROWS);
    paintBody(out, legs, 0, legsY, p, 's', 0);
    paintHead(out, look, p, 's', 0, HEADROOM + dy);
    paintBody(out, EAT_HAND, 0, HEADROOM + dy + 5, p, 's', 0);
    return out;
  }
  if (meta.view === 'e') {
    paintBody(out, TORSO_E[b], 0, torsoY, p, 'e', TORSO_ROWS);
    paintBody(out, legs, 0, legsY, p, 'e', 0);
    paintHead(out, look, p, 'e', 0, HEADROOM + dy);
    return out;
  }
  const view = meta.view === 'n' ? 'n' : 's';
  paintBody(out, TORSO_S[b], 0, torsoY, p, view, TORSO_ROWS);
  paintBody(out, legs, 0, legsY, p, view, 0);
  paintHead(out, look, p, view, 0, HEADROOM + dy);
  return out;
}

// ---- слои поверх кадра: лицо и повязка ----

const faceResolve = (slot: string): RGB | null => FACE[slot] ?? null;

/** Лицо настроения сеткой 13×7 → растр (пусто со спины). */
export function faceRaster(mood: Mood, view: HeadView, eat = false): Raster | null {
  const grid = eat ? eatFaceGrid(mood) : faceGrid(mood, view);
  if (!grid) return null;
  return rasterise(art(grid, FACE_LEGEND), faceResolve);
}

/** Закрытые глаза спящего (для лежачего кадра), 13×7. */
function lieFace(): Raster {
  return rasterise(art(LIE_FACE, FACE_LEGEND), faceResolve);
}

const LINEN = PAL['linen'] as RGB;
const LINEN_SHADE: RGB = [196, 190, 200];

/** Повязка раненого для этой стороны головы, 13×7. */
export function bandageRaster(view: HeadView): Raster {
  return rasterise(art(BANDAGE[view], { L: 'linen', l: 'linenShade' }), (slot) => (slot === 'linen' ? LINEN : slot === 'linenShade' ? LINEN_SHADE : null));
}

/** Слой во весь лежащий кадр: то, что было бы на голове стоячей фигурки, повёрнутое вместе с ней. */
export function lieLayer(head: Raster): Raster {
  const up = emptyRaster(FIG_W, LIE_H);
  blit(up, head, 0, HEADROOM);
  return transpose(up);
}

export interface FigureExtras extends BodyState {
  /** Настроение для лица; без него лица нет (вид `figure`). */
  mood?: Mood | null;
  /** Ранен: повязка на голове. */
  bandage?: boolean;
}

/** Кадр целиком, с лицом и повязкой: для легенды, списков и листов с рисунками. */
export function composeFigure(look: CharacterLook, frame: FigureFrame, extras: FigureExtras = {}): Raster {
  const out = composeFrame(look, frame, extras);
  const meta = frameMeta(frame);
  if (meta.view === 'lie') {
    if (extras.mood) blit(out, lieLayer(lieFace()), 0, 0);
    if (extras.bandage) blit(out, lieLayer(bandageRaster('s')), 0, 0);
    return out;
  }
  const dy = extras.slump && meta.slumps ? 1 : 0;
  if (extras.mood) {
    const face = faceRaster(extras.mood, meta.view, meta.eat);
    if (face) blit(out, face, meta.headX, meta.headY + dy);
  }
  if (extras.bandage) blit(out, bandageRaster(meta.view), meta.headX, meta.headY + dy);
  return out;
}

/** Каким кадр фигурки бывает по состоянию: усталый опускает голову, у больного бледная кожа. */
export function bodyStateOf(mood: Mood | null, sick: boolean): BodyState {
  return { sick, slump: mood === 'tired' };
}

/**
 * Слои поверх фигурки для атласа сцены: лица всех настроений (спереди, в
 * профиль, для кадра «ест» и для лежащего), повязки и капля пота. Они общие
 * для всех агентов: от облика не зависят.
 */
export function overlayRasters(): Map<string, Raster> {
  const out = new Map<string, Raster>();
  for (const mood of DRAWN_MOODS) {
    const front = faceRaster(mood, 's');
    const side = faceRaster(mood, 'e');
    const eat = faceRaster(mood, 's', true);
    if (front) out.set(`fc_${mood}_s`, front);
    if (side) out.set(`fc_${mood}_e`, side);
    if (eat) out.set(`fc_${mood}_eat`, eat);
  }
  out.set('fc_lie', lieLayer(lieFace()));
  out.set('bd_s', bandageRaster('s'));
  out.set('bd_n', bandageRaster('n'));
  out.set('bd_e', bandageRaster('e'));
  out.set('bd_lie', lieLayer(bandageRaster('s')));
  out.set('m_sweat', rasterise(art(SWEAT, { w: 'sweat', W: 'sweatLight' }), faceResolve));
  return out;
}
