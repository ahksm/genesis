// Дети на сцене. Ребёнок растёт, и его рисунок растёт вместе с ним — по
// размеру тела из кадра (`size`, ‰ взрослого):
//
//   младенец (меньше 300 ‰, до года) — свёрток: лежит на земле или на руках;
//   малыш (300–439 ‰, примерно 1–4 года) — маленькая фигурка с маленькой
//     головой, ростом вдвое ниже взрослого;
//   ребёнок (440–719 ‰) и подросток (720–949 ‰) — голова как у взрослого,
//     туловище и ноги короче (их собирает `character.ts` из взрослых сеток,
//     убирая ряды).
//
// Здесь — сетки младенца и малыша. Знаки те же, что в `art-figure.ts`:
// o контур, S s L кожа, C ткань, A a плечо, T t бедро, g j просвет между
// бёдрами, q край подола, i ступня. Свои знаки: U — край пелёнки своего
// цвета агента, H h G — волосы. Лицо малыша и младенца маленькое, и оно
// входит в сам рисунок (`YOUNG_FACES`): у взрослого лицо лежит отдельным слоем.

import type { HeadView } from './art-hair';
import type { Mood } from './mood';

type Grid = readonly string[];

/** Ширина кадров малыша (как у взрослого: ось — столбец 6). */
export const TODDLER_W = 13;
/** Запас над головой малыша (вихор). */
export const TODDLER_HEADROOM = 1;
/** Рядов в голове малыша. */
export const TODDLER_HEAD_H = 5;

/** Голова малыша: спереди и сзади форма одна. Лицо — ряды 2–3. */
export const TODDLER_SKULL: Record<HeadView, Grid> = {
  s: ['....ooooo....', '...oSSSSSo...', '...oSSSSSo...', '...oSSSSso...', '....oSsso....'],
  n: ['....ooooo....', '...oSSSSSo...', '...oSSSSSo...', '...oSSSSso...', '....oSsso....'],
  e: ['....ooooo....', '...oSSSSSo...', '...oSSSSSo...', '...osSSSSo...', '....osSso....'],
};

/** Короткие волосы малыша и младенца (вихор), с ряда над макушкой. */
export const TODDLER_HAIR: Record<HeadView, Grid> = {
  s: ['.....oo......', '....oHHGo....', '...oHhhhGo...', '...oH...Go...'],
  n: ['.....oo......', '....oHHGo....', '...oHhhhGo...', '...oHhhhGo...', '...oGhhGGo...'],
  e: ['.....oo......', '....oHHGo....', '...oHhhh.o...', '...oHh.......'],
};

/** Туловище малыша (3 ряда): лицом к зрителю, со спины, в профиль. */
export const TODDLER_TORSO: Record<HeadView, Grid> = {
  s: ['....oCCCo....', '...oACCCao...', '...oLCCCso...'],
  n: ['....oCCCo....', '...oACCCao...', '...oLCCCso...'],
  e: ['....oCCCo....', '....oCACo....', '....oCLCo....'],
};

/** Ноги малыша (2 ряда): стоит и два кадра шага; в профиль. */
export const TODDLER_LEGS: Record<'s' | 'e', Record<'stand' | 'walk1' | 'walk2', Grid>> = {
  s: {
    stand: ['....qTjtq....', '....ii.ii....'],
    walk1: ['....qTjtq....', '....ii..i....'],
    walk2: ['....qTjtq....', '....i..ii....'],
  },
  e: {
    stand: ['....qTtq.....', '.....iii.....'],
    walk1: ['...qTj.tq....', '...ii..ii....'],
    walk2: ['....qTtq.....', '....iii.....'],
  },
};

/** Малыш сидит (на земле или на руках у взрослого): ноги вперёд. */
export const TODDLER_SIT: Grid = ['....oCCCo....', '...oACCCao...', '...oTToTto...', '...oiioiio...', '....oo.oo....'];
/** Сколько рядов туловища у сидящего малыша. */
export const TODDLER_SIT_TORSO = 2;

/**
 * Младенец лежит (на земле или поперёк груди того, кто его держит): голова
 * слева, свёрток справа, лицом к зрителю. Голова — столбцы 1–5, ряды 1–5; лицо 3×3 — с (2, 3).
 */
export const BABY_LIE: Grid = [
  '..ooo.......',
  '.oHHHoooooo.',
  'oSSSSSCCCCCo',
  'oSSSSSUCCCCo',
  'oSSSSSCCCCCo',
  '.oSSSoCCCCCo',
  '..ooo.ooooo.',
];
/** Где лицо лежащего младенца: левый верхний угол сетки лица 5×3 (ряды глаз, рта, подбородка). */
export const BABY_LIE_FACE = { x: 2, y: 3 } as const;

/**
 * Младенец на плече у того, кто идёт от зрителя: видна голова лицом к
 * зрителю и край свёртка.
 */
export const BABY_SHOULDER: Grid = ['..ooo..', '.oHHHo.', 'oSSSSSo', 'oSSSSSo', 'oSSSSSo', 'oCCUCCo', '.ooooo.'];
export const BABY_SHOULDER_FACE = { x: 2, y: 2 } as const;

/**
 * Лица малыша и младенца, 5×3: ряд глаз, ряд рта, ряд подбородка.
 * Знаки как у взрослых лиц: e глаз, d мягкая тень (закрытый глаз, рот),
 * m открытый рот, w слеза, b румянец, c синие губы, f жар.
 */
export const YOUNG_FACES: Record<Mood, Grid> = {
  calm: ['e.e', '.d.', '...'],
  content: ['e.e', 'bdb', '...'],
  care: ['e.e', '.d.', '...'],
  worry: ['e.e', '.d.', '...'],
  tired: ['d.d', '.d.', '...'],
  sleep: ['d.d', '...', '...'],
  cry: ['d.d', 'wmw', '.m.'],
  suffer: ['d.d', 'wm.', '...'],
  pain: ['e.d', '.m.', '...'],
  sick: ['e.e', 'd.d', '.d.'],
  cold: ['e.e', '.c.', '...'],
  hot: ['d.d', 'fmf', '...'],
  fear: ['e.e', '.d.', '...'],
};

/** Лицо малыша в профиль (смотрит на восток): один глаз и рот у края. */
export const YOUNG_SIDE_FACES: Partial<Record<Mood, Grid>> = {
  calm: ['..e', '...', '...'],
  sleep: ['.d.', '...', '...'],
  cry: ['.d.', '.wm', '...'],
  suffer: ['.d.', '.wm', '...'],
  tired: ['.d.', '...', '...'],
  hot: ['.d.', '..m', '...'],
};
