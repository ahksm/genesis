// Портрет агента по грудь на сетке 32×32: тот же облик и то же настроение,
// что у фигурки на карте, только крупно — здесь чувства видны ясно. Портрет
// собирается из тех же слоёв: плечи в одежде, голова в тоне кожи, лицо по
// настроению, волосы, отметки состояния.
//
// Знаки головы и плеч: o — контур, S s L — кожа (тон, тень, свет), C — ткань
// (чем её закрасить, решает правило одежды в `portrait.ts`).
// Знаки волос: H h G — свет, тон, тень.
// Знаки лица:
//   e — зрачок        W — блик в глазу       l — веко          d — закрытый глаз
//   b — бровь         n — тень носа          m — линия рта     M — открытый рот
//   t — зубы          c — синие губы         r — румянец       f — жар на щеках
//   g — тень под глазом   a — слеза, пот     A — блик на капле
//   v — дрожь (штрихи у головы)              z — «z» спящего   B — повязка, k — её тень
//
// Свет падает слева сверху, как на сцене.

import type { Build } from './art-figure';
import type { HairStyle } from './art-hair';
import type { Mood } from './mood';

type Grid = readonly string[];

/** Сторона портрета в пикселях. */
export const PORTRAIT = 32;

/** Голова без волос: ряды 3–22 портрета (с шеей). */
export const BUST_HEAD_Y = 3;
export const BUST_HEAD: Grid = [
  '...........oooooooooo...........',
  '.........ooSSSSSSSSSSoo.........',
  '........oSSSSSSSSSSSSSSo........',
  '.......oSSSSSSSSSSSSSSSSo.......',
  '.......oLSSSSSSSSSSSSSSso.......',
  '.......oLSSSSSSSSSSSSSSso.......',
  '.......oLSSSSSSSSSSSSSSso.......',
  '.......oLSSSSSSSSSSSSSSso.......',
  '......ooLSSSSSSSSSSSSSSsoo......',
  '.....oSSLSSSSSSSSSSSSSSssso.....',
  '.....oSSLSSSSSSSSSSSSSSssso.....',
  '......ooLSSSSSSSSSSSSSSsoo......',
  '.......oLSSSSSSSSSSSSSSso.......',
  '.......oSSSSSSSSSSSSSssso.......',
  '........oSSSSSSSSSSSssso........',
  '........oSSSSSSSSSSsssso........',
  '.........oSSSSSSSSsssso.........',
  '..........ooSSSSssssoo..........',
];

/** Плечи с шеей по сложению: ряды 21–31 портрета. */
export const BUST_BODY_Y = 21;
export const BUST_BODY: Record<Build, Grid> = {
  slim: [
    '............osssssso............',
    '............osSSSsso............',
    '.........oooCCCCCCCCooo.........',
    '.......ooCCCCCCCCCCCCCCoo.......',
    '......oCCCCCCCCCCCCCCCCCCo......',
    '.....oCCCCCCCCCCCCCCCCCCCCo.....',
    '.....oCCCCCCCCCCCCCCCCCCCCo.....',
    '.....oCCCCCCCCCCCCCCCCCCCCo.....',
    '.....oCCCCCCCCCCCCCCCCCCCCo.....',
    '.....oCCCCCCCCCCCCCCCCCCCCo.....',
    '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  ],
  medium: [
    '............osssssso............',
    '............osSSSsso............',
    '........ooooCCCCCCCCoooo........',
    '......ooCCCCCCCCCCCCCCCCoo......',
    '.....oCCCCCCCCCCCCCCCCCCCCo.....',
    '....oCCCCCCCCCCCCCCCCCCCCCCo....',
    '....oCCCCCCCCCCCCCCCCCCCCCCo....',
    '...oCCCCCCCCCCCCCCCCCCCCCCCCo...',
    '...oCCCCCCCCCCCCCCCCCCCCCCCCo...',
    '...oCCCCCCCCCCCCCCCCCCCCCCCCo...',
    '...oCCCCCCCCCCCCCCCCCCCCCCCCo...',
  ],
  sturdy: [
    '...........osssssssso...........',
    '........ooooSSSSSSssoooo........',
    '.....oooCCCCCCCCCCCCCCCCooo.....',
    '...ooCCCCCCCCCCCCCCCCCCCCCCoo...',
    '..oCCCCCCCCCCCCCCCCCCCCCCCCCCo..',
    '.oCCCCCCCCCCCCCCCCCCCCCCCCCCCCo.',
    '.oCCCCCCCCCCCCCCCCCCCCCCCCCCCCo.',
    '.oCCCCCCCCCCCCCCCCCCCCCCCCCCCCo.',
    '.oCCCCCCCCCCCCCCCCCCCCCCCCCCCCo.',
    '.oCCCCCCCCCCCCCCCCCCCCCCCCCCCCo.',
    '.oCCCCCCCCCCCCCCCCCCCCCCCCCCCCo.',
  ],
};

/** Младенец в пелёнке: ткань до подбородка, шеи не видно (ряды 21–31). */
export const BUST_SWADDLE: Grid = [
  '.........ooCCCCCCCCCCoo.........',
  '.......ooCCCCCCCCCCCCCCoo.......',
  '......oCCCCCCCCCCCCCCCCCCo......',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
];

/**
 * Капюшон пелёнки младенца (ряды 0–20): закрывает макушку и уши, лицо
 * открыто. Волос под ним не видно.
 */
export const BUST_HOOD: Grid = [
  '................................',
  '..........oooooooooooo..........',
  '........ooCCCCCCCCCCCCoo........',
  '.......oCCCCCCCCCCCCCCCCo.......',
  '......oCCCCCCCCCCCCCCCCCCo......',
  '.....oCCCCCCCCCCCCCCCCCCCCo.....',
  '.....oCCooooooooooooooooCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '.....oCCo..............oCCo.....',
  '......oCCo............oCCo......',
  '.......oCCo..........oCCo.......',
  '........oCCoo......ooCCo........',
];

/** Короткие детские волосы (младенец и малыш): только макушка и чёлка. */
export const BUST_TUFT: Grid = [
  '................................',
  '................................',
  '...........oooooooooo...........',
  '.........ooHHHHHHhhhhoo.........',
  '.......ooHHHHHHHHhhhhhhoo.......',
  '......oHHHhhhhhhhhhhhhhGGo......',
  '......oHh...hh....hh...hGo......',
];

/** Волосы спереди: сетка начинается с ряда 0 портрета. */
export const BUST_HAIR: Record<HairStyle, Grid> = {
  crop: [
    '................................',
    '................................',
    '...........oooooooooo...........',
    '.........ooHHHHHHhhhhoo.........',
    '.......ooHHHHHHHHhhhhhhoo.......',
    '......oHHHHHHHHHhhhhhhhhGo......',
    '......oHHHHHHHhhhhhhhhhGGo......',
    '......oHHHhhhhhhhhhhhhhGGo......',
    '......oHhhh..........hhGGo......',
    '......oHh..............hGo......',
    '......oH................Go......',
  ],
  bob: [
    '................................',
    '................................',
    '...........oooooooooo...........',
    '.........ooHHHHHHhhhhoo.........',
    '.......ooHHHHHHHHhhhhhhoo.......',
    '......oHHHHHHHHHhhhhhhhhGo......',
    '.....oHHHHHHHHhhhhhhhhhhGGo.....',
    '.....oHHHHHhhhhhhhhhhhhhGGo.....',
    '.....oHHHhhhGhhhGhhhGhhhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHhhh............hGGGo.....',
    '.....oHhhh............hGGGo.....',
    '.....oGhhh............hGGGo.....',
    '......oooo............oooo......',
  ],
  long: [
    '................................',
    '................................',
    '...........oooooooooo...........',
    '.........ooHHHHHHhhhhoo.........',
    '.......ooHHHHHHHGhhhhhhoo.......',
    '......oHHHHHHHHHGhhhhhhhGo......',
    '.....oHHHHHHHHHhGhhhhhhhGGo.....',
    '.....oHHHHHHhh....hhhhhhGGo.....',
    '.....oHHHHh..........hhhGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHh..............hGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oHHhh............hhGGo.....',
    '.....oGhhh............hGGGo.....',
    '......oooo............oooo......',
  ],
  topknot: [
    '.............oooooo.............',
    '............oHHHhhGo............',
    '............oHHhhGGo............',
    '.........ooooGhhGGGoooo.........',
    '.......ooHHHHHHHHhhhhhhoo.......',
    '......oHHHHHHHHHhhhhhhhhGo......',
    '......oHHHHHhhhhhhhhhhhhGo......',
    '......oHHh............hhGo......',
    '......oHh..............hGo......',
    '......oH................Go......',
  ],
  curly: [
    '.........ooo..oooo..ooo.........',
    '.......ooHHHooHHhhooHhhoo.......',
    '.....ooHHHHHHHHHHhHhhhhhhoo.....',
    '....oHHHhHHHHhHHHhhhhhGhhhGo....',
    '...oHHHHHHhHHHHhhhhGhhhhhhGGo...',
    '...oHHhHHHHHHhhhhhhhhhGhhhGGo...',
    '...oHHHHHhHHhhhhGhhhhhhhhGGGo...',
    '...oHHHHhhhhh......hhhhGhhGGo...',
    '...oHhHHh............hhhhGGGo...',
    '...oHHHh..............hhGhGGo...',
    '....oHHh..............hhGGGo....',
    '....oGhh..............hhGGo.....',
    '.....ooo..............oooo......',
  ],
};

/** Часть лица: сетка и место её левого верхнего угла на портрете. */
export interface FacePart {
  x: number;
  y: number;
  rows: Grid;
}

const part = (x: number, y: number, rows: Grid): FacePart => ({ x, y, rows });

/** Глаза: окно 12×3, столбцы 10–21, ряды 11–13. */
const EYES = {
  open: part(10, 11, ['.We......We.', '.ee......ee.', '.ee......ee.']),
  half: part(10, 11, ['............', '.ll......ll.', '.ee......ee.']),
  closed: part(10, 11, ['............', '............', 'dddd....dddd']),
  squeezed: part(10, 11, ['e..........e', '.ee......ee.', 'e..........e']),
  /** Прикрыты дугой: тёплый, мягкий взгляд. */
  gentle: part(10, 11, ['............', '.dd......dd.', 'd..d....d..d']),
  wince: part(10, 11, ['.We........e', '.ee......ee.', '.ee........e']),
} as const;

/** Брови: окно 12×3, столбцы 10–21, ряды 8–10. */
const BROWS = {
  flat: part(10, 8, ['............', 'bbbb....bbbb', '............']),
  low: part(10, 8, ['............', '............', 'bbbb....bbbb']),
  distress: part(10, 8, ['............', '..bb....bb..', 'bb........bb']),
  pinch: part(10, 8, ['............', 'bb........bb', '..bb....bb..']),
} as const;

/** Рот: окно 8×3, столбцы 12–19, ряды 16–18. */
const MOUTHS = {
  flat: part(12, 16, ['........', '..mmmm..', '........']),
  small: part(12, 16, ['........', '...mm...', '........']),
  smile: part(12, 16, ['........', '.m....m.', '..mmmm..']),
  frown: part(12, 16, ['........', '..mmmm..', '.m....m.']),
  open: part(12, 16, ['..mmmm..', '..MMMM..', '...MM...']),
  grit: part(12, 16, ['..mmmm..', '..tttt..', '..mmmm..']),
  wavy: part(12, 16, ['........', '.m..mm..', '..mm..m.']),
  chatter: part(12, 16, ['........', '.c.c.c..', '..c.c.c.']),
  pant: part(12, 16, ['........', '...MM...', '...MM...']),
  wail: part(12, 16, ['.mmmmmm.', '.MMMMMM.', '..MMMM..']),
  soft: part(12, 16, ['........', '..m..m..', '...mm...']),
} as const;

const NOSE = part(15, 15, ['nn']);

const BLUSH = part(8, 14, ['.rr..........rr.', '.rr..........rr.']);
const FLUSH = part(8, 14, ['ffff........ffff', '.fff........fff.']);
const BAGS = part(10, 14, ['.gg......gg.']);
const RED_NOSE = part(15, 14, ['rr', 'rr']);
const TEAR = part(10, 14, ['a', 'a', 'A']);
const TEARS = part(10, 14, ['a..........a', 'a..........a', 'A..........A']);
/** Капля пота у виска: на самой голове, за её контур не выходит. */
const SWEAT = part(21, 10, ['.a', 'aA', 'aa']);
const SHIVER = part(2, 9, ['.v........................v.', 'v..........................v', '.v........................v.', 'v..........................v', '.v........................v.']);
/** «z z» спящего: маленькая и большая буквы в правом верхнем углу. */
const ZZZ = part(22, 0, ['.....zzzzz', '........z.', 'zzzz...z..', '..z...z...', '.z...zzzzz', 'zzzz......']);

/** Повязка раненого: поверх волос, ряды 6–8. */
export const BUST_BANDAGE = part(5, 6, ['.BBBBBBBBBBBBBBBBBBBBk', '.BBBBBBBBBBBBBBBBBBkkk', '...................kk.']);

/** Лицо умершего на карточке: глаза закрыты, без «z». */
export const BUST_STILL: readonly FacePart[] = [NOSE, EYES.closed, BROWS.flat, MOUTHS.small];

/** Лицо настроения: из каких частей оно собрано (по порядку наложения). */
export const BUST_FACES: Record<Mood, readonly FacePart[]> = {
  sleep: [NOSE, EYES.closed, BROWS.flat, MOUTHS.small],
  suffer: [NOSE, EYES.squeezed, BROWS.distress, MOUTHS.open, TEAR],
  pain: [NOSE, EYES.wince, BROWS.pinch, MOUTHS.grit],
  sick: [NOSE, EYES.half, BROWS.distress, MOUTHS.wavy, BAGS],
  cold: [RED_NOSE, NOSE, EYES.open, BROWS.distress, MOUTHS.chatter],
  hot: [FLUSH, NOSE, EYES.half, BROWS.flat, MOUTHS.pant],
  worry: [NOSE, EYES.open, BROWS.distress, MOUTHS.frown],
  tired: [NOSE, EYES.half, BROWS.low, MOUTHS.small, BAGS],
  content: [BLUSH, NOSE, EYES.open, BROWS.flat, MOUTHS.smile],
  calm: [NOSE, EYES.open, BROWS.flat, MOUTHS.flat],
  care: [BLUSH, NOSE, EYES.gentle, BROWS.flat, MOUTHS.soft],
  cry: [NOSE, EYES.squeezed, BROWS.distress, MOUTHS.wail, TEARS],
  // Место на будущее: пока спокойное лицо.
  fear: [NOSE, EYES.open, BROWS.flat, MOUTHS.flat],
};

/** То, что рисуется поверх волос: «z z» спящего, дрожь от холода, капля пота. */
export const BUST_OVER: Partial<Record<Mood, readonly FacePart[]>> = {
  sleep: [ZZZ],
  cold: [SHIVER],
  hot: [SWEAT],
};
