// Свой облик у каждого агента и сборка фигурки из слоёв.
//
// 1. `lookOf(агент)` → облик: тон кожи, причёска, цвет волос, сложение, вид
//    одежды, цвет полосы на одежде, пол, рост, возраст. Это ЕДИНСТВЕННОЕ
//    место, которое решает, как агент выглядит. У первых агентов мира облик
//    выводится из номера (не случайно: один и тот же номер всегда даёт один и
//    тот же облик, и любые двое из первых пятидесяти различаются хотя бы
//    двумя чертами). У родившихся в мире (часть 3) облик складывается из
//    облика родителей: кожа — между матерью и отцом, цвет волос — от одного
//    из них (от кого — решает номер ребёнка), а причёска, вид одежды и её
//    цвет — по своему номеру. Пол виден по силуэту: у женщин и девочек
//    одежда до колен и волосы длиннее, у мужчин и мальчиков рубаха выше
//    колен. Рост — по размеру тела из кадра (`bodyOf`). Гена сложения страница
//    не знает (его нет в API), поэтому сложение — по номеру. Часть 5 подаст
//    то, что агент на самом деле носит. У `LookSource` все поля
//    необязательные: что передано, то и берётся.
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
import {
  BABY_LIE,
  BABY_LIE_FACE,
  BABY_SHOULDER,
  BABY_SHOULDER_FACE,
  TODDLER_HAIR,
  TODDLER_HEAD_H,
  TODDLER_HEADROOM,
  TODDLER_LEGS,
  TODDLER_SIT,
  TODDLER_SIT_TORSO,
  TODDLER_SKULL,
  TODDLER_TORSO,
  TODDLER_W,
  YOUNG_FACES,
  YOUNG_SIDE_FACES,
} from './art-young';
import { agentColour } from './look';
import { DRAWN_MOODS, type Mood } from './mood';
import { accentRamp, FACE, FIBRE_RAMPS, HAIR_GREY, HAIR_RAMPS, PAL, sickSkin, SKIN_RAMPS, type Ramp4, type RGB } from './palette';
import { art, blit, emptyRaster, rasterise, type Raster } from './pixels';

export type { Build, HairStyle };
export type AgeStage = 'child' | 'adult' | 'elder';
export type LookSex = 'female' | 'male';
/** Рост по размеру тела: свёрток, малыш, ребёнок, подросток, взрослый. */
export type BodyClass = 'baby' | 'toddler' | 'child' | 'youth' | 'adult';

/** Рост по размеру тела из кадра (‰ взрослого): границы — в `art-young.ts`. */
export function bodyOf(size: number | null | undefined): BodyClass {
  if (size === null || size === undefined) return 'adult';
  if (size < 300) return 'baby';
  if (size < 440) return 'toddler';
  if (size < 720) return 'child';
  if (size < 950) return 'youth';
  return 'adult';
}

/** Маленькие (свёрток и малыш): лицо и повязка входят в сам рисунок. */
export function isSmall(body: BodyClass): boolean {
  return body === 'baby' || body === 'toddler';
}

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
  /** Ребёнок, взрослый, старик: у стариков волосы седые. */
  ageStage: AgeStage;
  /** Пол (null — неизвестен): по нему крой одежды и причёски. */
  sex: LookSex | null;
  /** Рост по размеру тела. */
  body: BodyClass;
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
  sex?: LookSex | null;
  body?: BodyClass;
  /** Облик матери и отца, если они известны: от них кожа и цвет волос. */
  mother?: Pick<CharacterLook, 'skin' | 'hairColour'> | null;
  father?: Pick<CharacterLook, 'skin' | 'hairColour'> | null;
}

/** Причёски по полу: у женщин и девочек длиннее, у мужчин и мальчиков короче. */
export const FEMALE_STYLES: readonly HairStyle[] = ['long', 'bob', 'topknot', 'curly'];
export const MALE_STYLES: readonly HairStyle[] = ['crop', 'curly', 'topknot'];

/** Два бита из номера ребёнка: какой из двух соседних тонов кожи взять и от кого цвет волос. */
function bits(id: number): { half: number; fromMother: boolean } {
  const h = Math.imul(id | 0, 2654435761) >>> 0;
  return { half: (h >>> 31) & 1, fromMother: ((h >>> 30) & 1) === 1 };
}

/**
 * Наследуемое: кожа между родителями (при соседних тонах — один из двух по
 * номеру ребёнка), цвет волос — от матери или отца по номеру. Известен один
 * родитель — от него. null — родители неизвестны (первые агенты мира).
 */
export function inheritOf(id: number, mother: LookSource['mother'], father: LookSource['father']): { skin: number; hairColour: number } | null {
  const m = mother ?? null;
  const f = father ?? null;
  if (!m && !f) return null;
  if (!m || !f) {
    const p = (m ?? f) as Pick<CharacterLook, 'skin' | 'hairColour'>;
    return { skin: p.skin, hairColour: p.hairColour };
  }
  const b = bits(id);
  return { skin: Math.floor((m.skin + f.skin + b.half) / 2), hairColour: b.fromMother ? m.hairColour : f.hairColour };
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
  const sex = a.sex ?? null;
  const kin = inheritOf(id, a.mother, a.father);
  // Причёска по полу: свой набор и свой шаг (у трёх и четырёх видов шаг 2 дал бы не все).
  const styles = sex === 'female' ? FEMALE_STYLES : sex === 'male' ? MALE_STYLES : null;
  const style = styles ? styles[mod(id + Math.floor(id / 7), styles.length)] : HAIR_STYLES[mod(2 * id + 2 * Math.floor(id / 11), HAIR_STYLES.length)];
  return {
    skin: a.skin ?? kin?.skin ?? mod(id + Math.floor(id / 5), SKIN_TONES),
    hairStyle: a.hairStyle ?? (style as HairStyle),
    hairColour: a.hairColour ?? kin?.hairColour ?? mod(5 * id + Math.floor(id / 13), HAIR_COLOURS),
    build: a.build ?? (BUILDS[mod(id + Math.floor(id / 13), BUILDS.length)] as Build),
    garment: a.garment ?? (GARMENTS[mod(2 * id + 2 * Math.floor(id / 11), GARMENTS.length)] as GarmentKind).id,
    garmentColour: a.garmentColour ?? agentColour(id),
    ageStage: a.ageStage ?? 'adult',
    sex,
    body: a.body ?? 'adult',
  };
}

/** Облик одной строкой: ключ кеша текстур (одинаковые облики делят рисунки). */
export function lookKey(l: CharacterLook): string {
  return `${l.skin}.${l.hairStyle}.${l.hairColour}.${l.build}.${l.garment}.${l.garmentColour.toString(16)}.${l.ageStage}.${l.sex ?? '-'}.${l.body}`;
}

/** Видимые черты облика по порядку (для проверки «различаются хотя бы двумя»). */
export function lookFeatures(l: CharacterLook): ReadonlyArray<string | number> {
  return [l.skin, l.hairStyle, hairRampIndex(l), l.build, l.garment, l.garmentColour];
}

const SKIN_NAMES = ['очень светлая', 'светлая', 'смуглая', 'оливковая', 'тёмная', 'очень тёмная'];
const BUILD_NAMES: Record<Build, string> = { slim: 'худощавое', medium: 'среднее', sturdy: 'крепкое' };

/** Облик словами — для карточки агента. */
export function describeLook(l: CharacterLook): Array<{ name: string; value: string }> {
  const g = cutFor(garmentOf(l.garment), l.sex);
  const colour = HAIR_COLOUR_NAMES[hairRampIndex(l)] ?? '';
  if (l.body === 'baby') {
    return [
      { name: 'Кожа', value: SKIN_NAMES[mod(l.skin, SKIN_TONES)] ?? '' },
      { name: 'Волосы', value: `${colour}, ещё короткие` },
      { name: 'Одежда', value: `пелёнка (${g.fibreName}), край своего цвета` },
    ];
  }
  const out = [
    { name: 'Кожа', value: SKIN_NAMES[mod(l.skin, SKIN_TONES)] ?? '' },
    { name: 'Волосы', value: l.body === 'toddler' ? `${colour}, ещё короткие` : `${colour}, ${HAIR_STYLE_NAMES[l.hairStyle]}` },
  ];
  // У детей сложение ещё не видно: они все худенькие.
  if (l.body === 'adult' || l.body === 'youth') out.push({ name: 'Сложение', value: BUILD_NAMES[l.build] });
  out.push({ name: 'Одежда', value: `${garmentName(g, l.sex)} (${g.fibreName}), ${g.accentName} своего цвета` });
  return out;
}

/** Крой по полу: у женщин и девочек одежда до колен, у мужчин и мальчиков выше колен. */
export function cutFor(g: GarmentKind, sex: LookSex | null): GarmentKind {
  if (sex === null || g.long === (sex === 'female')) return g;
  return { ...g, long: sex === 'female' };
}

function garmentName(g: GarmentKind, sex: LookSex | null): string {
  if (sex === 'female' && g.id === 'tunic') return 'рубаха до колен';
  if (sex === 'female' && g.id === 'wrap') return 'накидка через плечо до колен';
  if (sex === 'male' && g.id === 'robe') return 'рубаха с длинным рукавом';
  return g.name;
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
  // На руках у взрослого (так рисуются только младенцы и малыши).
  'fig_held_s',
  'fig_held_e',
  'fig_held_n',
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
  if (frame.startsWith('fig_held_')) return { view: frame === 'fig_held_n' ? 'n' : frame === 'fig_held_e' ? 'e' : 's', headX: 0, headY: HEADROOM, eat: false, slumps: false };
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
  /** Лицо маленьких (младенец, малыш) — в самом рисунке; null — без лица. */
  mood?: Mood | null;
  /** Повязка у маленьких — тоже в самом рисунке. */
  bandage?: boolean;
}

interface Paints {
  skin: Ramp4;
  hair: Ramp4;
  fibre: Ramp4;
  accent: Ramp4;
  garment: GarmentKind;
}

function paintsOf(look: CharacterLook, state: BodyState): Paints {
  const garment = cutFor(garmentOf(look.garment), look.sex);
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

/** Какие ряды взрослой сетки туловища остаются у ребёнка и подростка (у взрослого — все). */
const TORSO_PICK: Record<'child' | 'youth', readonly number[]> = { child: [0, 1, 2, 3, 6], youth: [0, 1, 2, 3, 5, 6] };
/** То же для сидящего (у ребёнка туловище — 3 ряда из 4). */
const SIT_PICK: Record<'child' | 'youth', readonly number[]> = { child: [0, 1, 3, 4, 5, 6, 7], youth: [0, 1, 2, 3, 4, 5, 6, 7] };

const pick = (grid: readonly string[], rows: readonly number[]): string[] => rows.map((r) => grid[r] ?? '');

/** Сетка туловища по росту. */
function torsoFor(grid: readonly string[], body: BodyClass): readonly string[] {
  return body === 'child' || body === 'youth' ? pick(grid, TORSO_PICK[body]) : grid;
}

/** Ноги по росту: у ребёнка без верха бедра, у подростка худощавого сложения — без одного ряда голени. */
function legsFor(grid: readonly string[], body: BodyClass): readonly string[] {
  if (grid.length <= 2) return grid;
  if (body === 'child') return [grid[1] ?? '', ...grid.slice(-2)];
  if (body === 'youth' && grid.length === 5) return pick(grid, [0, 1, 3, 4]);
  return grid;
}

/** Кадр фигурки без лица и повязки (их кладут отдельными слоями; у маленьких они в самом рисунке). */
export function composeFrame(look: CharacterLook, frame: FigureFrame, state: BodyState = {}): Raster {
  if (look.body === 'baby') return composeBaby(look, frame, state);
  if (look.body === 'toddler') return composeToddler(look, frame, state);
  const p = paintsOf(look, state);
  // Дети худенькие; сложение видно с подростков.
  const b: Build = look.body === 'child' ? 'slim' : look.build;
  const body = look.body;
  const meta = frameMeta(frame);
  const dy = state.slump && meta.slumps ? 1 : 0;
  // Ребёнок постарше на руки не берётся; если всё же так, он стоит лицом к зрителю.
  const held = frame.startsWith('fig_held_');

  if (frame === 'fig_lie') {
    const torso = torsoFor(TORSO_S[b], body);
    const up = emptyRaster(FIG_W, HEADROOM + HEAD_H + torso.length + 2);
    paintBody(up, torso, 0, HEADROOM + HEAD_H, p, 's', torso.length);
    paintBody(up, LEGS_S[b].short, 0, HEADROOM + HEAD_H + torso.length, p, 's', 0);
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
    const grid = body === 'child' || body === 'youth' ? pick(SIT[b], SIT_PICK[body]) : SIT[b];
    const rows = body === 'child' ? SIT_TORSO_ROWS - 1 : SIT_TORSO_ROWS;
    const out = emptyRaster(FIG_W, HEADROOM + HEAD_H + grid.length);
    paintBody(out, grid, 0, HEADROOM + HEAD_H, p, 's', rows);
    paintHead(out, look, p, 's', 0, HEADROOM + dy);
    return out;
  }

  const pose = (frame.endsWith('walk1') ? 'walk1' : frame.endsWith('walk2') ? 'walk2' : 'stand') as Exclude<LegPose, 'short'>;
  const view: HeadView = held ? 's' : meta.view === 'lie' ? 's' : meta.view;
  // Ноги у сложений разной длины: худощавый на пиксель выше.
  const legs = legsFor(view === 'e' ? LEGS_E[b][pose] : LEGS_S[b][pose], body);
  const torsoY = HEADROOM + HEAD_H;
  const torsoGrid = torsoFor(frame === 'fig_eat' ? TORSO_EAT[b] : view === 'e' ? TORSO_E[b] : TORSO_S[b], body);
  const legsY = torsoY + torsoGrid.length;
  const out = emptyRaster(FIG_W, legsY + legs.length);
  if (frame === 'fig_eat') {
    paintBody(out, torsoGrid, 0, torsoY, p, 's', torsoGrid.length);
    paintBody(out, legs, 0, legsY, p, 's', 0);
    paintHead(out, look, p, 's', 0, HEADROOM + dy);
    paintBody(out, EAT_HAND, 0, HEADROOM + dy + 5, p, 's', 0);
    return out;
  }
  paintBody(out, torsoGrid, 0, torsoY, p, view, torsoGrid.length);
  paintBody(out, legs, 0, legsY, p, view, 0);
  paintHead(out, look, p, view, 0, HEADROOM + dy);
  return out;
}

// ---- малыш и младенец ----

const faceOfYoung = (mood: Mood, side: boolean): readonly string[] => (side ? (YOUNG_SIDE_FACES[mood] ?? YOUNG_SIDE_FACES.calm) : YOUNG_FACES[mood]) ?? YOUNG_FACES.calm;

/** Маленькое лицо 3×3 (у младенца и малыша): знаки как у взрослых лиц. */
function paintYoungFace(dst: Raster, grid: readonly string[], atX: number, atY: number): void {
  const face = rasterise(art(grid, FACE_LEGEND), faceResolve);
  blit(dst, face, atX, atY);
}

/** Голова малыша с вихром; `x, y` — левый верхний угол сетки головы. */
function paintToddlerHead(dst: Raster, p: Paints, view: HeadView, x: number, y: number): void {
  paintBody(dst, TODDLER_SKULL[view], x, y, p, view, 0);
  paintHair(dst, TODDLER_HAIR[view], x, y - TODDLER_HEADROOM, p.hair);
}

/** Повязка на маленькой голове: полоса ткани над глазами. */
function paintSmallBandage(dst: Raster, atX: number, y: number, w: number): void {
  for (let x = 0; x < w; x++) put(dst, atX + x, y, x === w - 1 ? LINEN_SHADE : LINEN);
}

function composeToddler(look: CharacterLook, frame: FigureFrame, state: BodyState): Raster {
  const p = paintsOf(look, state);
  const headY = TODDLER_HEADROOM;
  const torsoY = headY + TODDLER_HEAD_H;
  const mood = state.mood ?? null;
  const sitting = frame === 'fig_sit' || frame === 'fig_eat' || frame === 'fig_drink' || frame.startsWith('fig_held_');
  if (frame === 'fig_lie') {
    const up = emptyRaster(TODDLER_W, torsoY + TODDLER_TORSO.s.length + 1);
    paintBody(up, TODDLER_TORSO.s, 0, torsoY, p, 's', TODDLER_TORSO.s.length);
    paintBody(up, [TODDLER_LEGS.s.stand[1] ?? ''], 0, torsoY + TODDLER_TORSO.s.length, p, 's', 0);
    paintToddlerHead(up, p, 's', 0, headY);
    if (mood) paintYoungFace(up, ['d.d', '...', '...'], 5, headY + 2);
    if (state.bandage) paintSmallBandage(up, 4, headY + 1, 5);
    return transpose(up);
  }
  // На руках со спины (взрослый идёт от зрителя) малыш смотрит назад, на зрителя.
  const view: HeadView = frame === 'fig_held_n' ? 's' : sitting ? 's' : frame.startsWith('fig_n_') ? 'n' : frame.startsWith('fig_e_') ? 'e' : 's';
  if (sitting) {
    const out = emptyRaster(TODDLER_W, torsoY + TODDLER_SIT.length);
    paintBody(out, TODDLER_SIT, 0, torsoY, p, 's', TODDLER_SIT_TORSO);
    paintToddlerHead(out, p, 's', 0, headY);
    if (mood) paintYoungFace(out, faceOfYoung(mood, false), 5, headY + 2);
    if (state.bandage) paintSmallBandage(out, 4, headY + 1, 5);
    return out;
  }
  const pose = frame.endsWith('walk1') ? 'walk1' : frame.endsWith('walk2') ? 'walk2' : 'stand';
  const legs = TODDLER_LEGS[view === 'e' ? 'e' : 's'][pose];
  const torso = TODDLER_TORSO[view];
  const out = emptyRaster(TODDLER_W, torsoY + torso.length + legs.length);
  paintBody(out, torso, 0, torsoY, p, view, torso.length);
  paintBody(out, legs, 0, torsoY + torso.length, p, view, 0);
  paintToddlerHead(out, p, view, 0, headY);
  if (mood && view !== 'n') paintYoungFace(out, faceOfYoung(mood, view === 'e'), view === 'e' ? 6 : 5, headY + 2);
  if (state.bandage) paintSmallBandage(out, 4, headY + 1, 5);
  return out;
}

/** Свёрток: ткань — волокно одежды, край — свой цвет агента. */
function paintBundle(dst: Raster, grid: readonly string[], p: Paints): void {
  for (let y = 0; y < grid.length; y++) {
    const row = grid[y] ?? '';
    for (let x = 0; x < row.length; x++) {
      const ch = row[x];
      if (ch === 'o') put(dst, x, y, INK);
      else if (ch === 'S') put(dst, x, y, p.skin[2]);
      else if (ch === 's') put(dst, x, y, p.skin[1]);
      else if (ch === 'C') put(dst, x, y, p.fibre[y <= 2 ? 3 : y >= grid.length - 2 ? 1 : 2]);
      else if (ch === 'U') put(dst, x, y, p.accent[2]);
      else if (ch === 'H') put(dst, x, y, p.hair[2]);
    }
  }
}

function composeBaby(look: CharacterLook, frame: FigureFrame, state: BodyState): Raster {
  const p = paintsOf(look, state);
  const shoulder = frame === 'fig_held_n';
  const grid = shoulder ? BABY_SHOULDER : BABY_LIE;
  const at = shoulder ? BABY_SHOULDER_FACE : BABY_LIE_FACE;
  const out = emptyRaster(grid[0]?.length ?? 1, grid.length);
  paintBundle(out, grid, p);
  const mood = state.mood ?? null;
  if (mood) paintYoungFace(out, faceOfYoung(mood, false), at.x, at.y);
  if (state.bandage) paintSmallBandage(out, at.x - 1, at.y - 1, 5);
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
  const up = emptyRaster(FIG_W, HEADROOM + HEAD_H + TORSO_ROWS + 2);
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
  if (isSmall(look.body)) return composeFrame(look, frame, { ...extras, mood: extras.mood ?? null, bandage: extras.bandage === true });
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
