// Тело человечка по частям: голова, туловище трёх сложений, ноги в шаге,
// сидя и у воды. Сетки здесь — только форма и «зоны»; цвета кожи, одежды и
// волос подставляет сборщик (`character.ts`), поэтому один рисунок годится
// всем обликам. Свет падает с северо-запада: слева светлее, справа тень.
//
// Знаки сеток:
//   o      контур (тёмно-фиолетовый, не чёрный)        i  ступня
//   S s L  кожа: основной тон, тень, свет
//   C      ткань одежды (свет и тень ставит сборщик по месту в ряду)
//   A a    плечо левой и правой руки (у рубахи — короткий рукав)
//   B b    предплечье (рукав только у длинной одежды)
//   T t    бедро, верхний ряд;  U u — нижний ряд бедра (подол длинной одежды)
//   g j    просвет между бёдрами (у длинной одежды — ткань и подол)
//   q      край подола длинной одежды (иначе пусто)
//   F      еда в руке                                   w  вода
//
// Все стоячие кадры — 13 пикселей в ширину: средний столбец (6) — ось
// фигурки, поэтому зеркальный кадр (идёт на запад) не сдвигается.

export type Build = 'slim' | 'medium' | 'sturdy';
export const BUILDS: readonly Build[] = ['slim', 'medium', 'sturdy'];

/** Ширина стоячих кадров. */
export const FIG_W = 13;
/** Запас над головой: пучок и пышные волосы выше макушки. */
export const HEADROOM = 2;
/** Рядов в голове. */
export const HEAD_H = 7;

type Grid = readonly string[];

/** Голова без волос: лицом к зрителю и со спины (форма одна). */
export const SKULL_S: Grid = [
  '....ooooo....',
  '...oSSSSSo...',
  '..oSSSSSSSo..',
  '..oSSSSSSSo..',
  '..oSSSSSSso..',
  '..oSSSSSSso..',
  '...oSSSsso...',
];

/** Голова в профиль (смотрит на восток): куда она смотрит, видно по глазу и волосам. */
export const SKULL_E: Grid = [
  '....ooooo....',
  '...oSSSSSo...',
  '..oSSSSSSSo..',
  '..oSSSSSSSo..',
  '..oSSSSSSSo..',
  '..osSSSSSSo..',
  '...osSSSso...',
];

/** Туловище: лицом к зрителю и со спины (форма одна). */
export const TORSO_S: Record<Build, Grid> = {
  slim: ['...oCCCCCo...', '...oACCCao...', '...oBCCCbo...', '...oLCCCso...', '...oCCCCCo...', '...oCCCCCo...', '...oCCCCCo...'],
  medium: ['...oCCCCCo...', '..oACCCCCao..', '..oBCCCCCbo..', '..oLCCCCCso..', '...oCCCCCo...', '...oCCCCCo...', '...oCCCCCo...'],
  sturdy: ['..oCCCCCCCo..', '.oACCCCCCCao.', '.oBCCCCCCCbo.', '.oLCCCCCCCso.', '..oCCCCCCCo..', '..oCCCCCCCo..', '..oCCCCCCCo..'],
};

/** Туловище в профиль: рука висит спереди. */
export const TORSO_E: Record<Build, Grid> = {
  slim: ['....oCCCo....', '....oCACo....', '....oCBCo....', '....oCLCo....', '....oCCCo....', '....oCCCo....', '....oCCCo....'],
  medium: ['....oCCCCo...', '....oCCACo...', '....oCCBCo...', '....oCCLCo...', '....oCCCCo...', '....oCCCCo...', '....oCCCCo...'],
  sturdy: ['...oCCCCCo...', '...oCCCACo...', '...oCCCBCo...', '...oCCCLCo...', '...oCCCCCo...', '...oCCCCCo...', '...oCCCCCo...'],
};

/** Ест: правая рука согнута и поднята ко рту. */
export const TORSO_EAT: Record<Build, Grid> = {
  slim: ['...oCCCCCSo..', '...oACCCao...', '...oBCCCo....', '...oLCCCo....', '...oCCCCCo...', '...oCCCCCo...', '...oCCCCCo...'],
  medium: ['...oCCCCCSo..', '..oACCCCCao..', '..oBCCCCCo...', '..oLCCCCCo...', '...oCCCCCo...', '...oCCCCCo...', '...oCCCCCo...'],
  sturdy: ['..oCCCCCCSSo.', '.oACCCCCCCao.', '.oBCCCCCCCo..', '.oLCCCCCCCo..', '..oCCCCCCCo..', '..oCCCCCCCo..', '..oCCCCCCCo..'],
};

/** Кисть с едой у рта: кладётся поверх двух нижних рядов головы. */
export const EAT_HAND: Grid = ['......FF.....', '.......LSo...'];

export type LegPose = 'stand' | 'walk1' | 'walk2' | 'short';

/** Ноги: лицом к зрителю и со спины. `short` — поджатые (у лежащего). */
export const LEGS_S: Record<Build, Record<LegPose, Grid>> = {
  slim: {
    stand: ['...qTTgTtq...', '...qUUjUuq...', '....SS.Ss....', '....SS.Ss....', '...iii.iii...'],
    walk1: ['...qTTgTtq...', '...qUUjUuq...', '....SS.Ss....', '....SS.iii...', '...iii.......'],
    walk2: ['...qTTgTtq...', '...qUUjUuq...', '....SS.Ss....', '...iii.Ss....', '.......iii...'],
    short: ['...qUUjUuq...', '...iii.iii...'],
  },
  medium: {
    stand: ['...qTTgTtq...', '...qUUjUuq...', '....SS.Ss....', '...iii.iii...'],
    walk1: ['...qTTgTtq...', '...qUUjUuq...', '....SS.iii...', '...iii.......'],
    walk2: ['...qTTgTtq...', '...qUUjUuq...', '...iii.Ss....', '.......iii...'],
    short: ['...qUUjUuq...', '...iii.iii...'],
  },
  sturdy: {
    stand: ['..qTTTgTTtq..', '..qUUUjUUuq..', '...SSS.SSs...', '..iiii.iiii..'],
    walk1: ['..qTTTgTTtq..', '..qUUUjUUuq..', '...SSS.iiii..', '..iiii.......'],
    walk2: ['..qTTTgTTtq..', '..qUUUjUUuq..', '..iiii.SSs...', '.......iiii..'],
    short: ['..qUUUjUUuq..', '..iiii.iiii..'],
  },
};

/** Ноги в профиль: стоит, шаг (ноги врозь), ноги вместе. */
export const LEGS_E: Record<Build, Record<Exclude<LegPose, 'short'>, Grid>> = {
  slim: {
    stand: ['....qTTtq....', '....qUUuq....', '.....SSs.....', '.....SSs.....', '.....iiii....'],
    walk1: ['....qTTtq....', '...qUUjUuq...', '...SS...Ss...', '...SS...Ss...', '...iii..iii..'],
    walk2: ['....qTTtq....', '....qUUuq....', '.....SSs.....', '.....SSs.....', '....iiii.....'],
  },
  medium: {
    stand: ['....qTTtq....', '....qUUuq....', '.....SSs.....', '.....iiii....'],
    walk1: ['....qTTtq....', '...qUUjUuq...', '...SS...Ss...', '...iii..iii..'],
    walk2: ['....qTTtq....', '....qUUuq....', '.....SSs.....', '....iiii.....'],
  },
  sturdy: {
    stand: ['....qTTTtq...', '....qUUUuq...', '.....SSSs....', '.....iiiii...'],
    walk1: ['....qTTTtq...', '...qUUjjUuq..', '...SS...SSs..', '...iii..iiii.'],
    walk2: ['....qTTTtq...', '....qUUUuq...', '.....SSSs....', '....iiiii....'],
  },
};

/** Сидит (отдыхает): туловище короче, ноги вытянуты к зрителю, видны обе ступни. */
export const SIT: Record<Build, Grid> = {
  slim: ['...oCCCCCo...', '...oACCCao...', '...oBCCCbo...', '...oLCCCso...', '...oTToTto...', '...oUUoUuo...', '...oiioiio...', '....oo.oo....'],
  medium: ['...oCCCCCo...', '..oACCCCCao..', '..oBCCCCCbo..', '..oLCCCCCso..', '..oTTToTTto..', '..oUUUoUUuo..', '..oiiioiiio..', '...ooo.ooo...'],
  sturdy: ['..oCCCCCCCo..', '.oACCCCCCCao.', '.oBCCCCCCCbo.', '.oLCCCCCCCso.', '.oTTTToTTTto.', '.oUUUUoUUUuo.', '.oiiiioiiiio.', '..oooo.oooo..'],
};
/** Сколько рядов туловища у сидящего (остальные ряды — ноги). */
export const SIT_TORSO_ROWS = 4;

/** Ширина кадра «пьёт» и где в нём голова (в профиль, выдвинута вперёд). */
export const DRINK_W = 15;
export const DRINK_HEAD = { x: 2, y: 2 } as const;
/** Сколько рядов туловища у пьющего. */
export const DRINK_TORSO_ROWS = 3;

/**
 * Пьёт: присел у воды в профиль, наклонил голову, рука тянется к воде.
 * Сетка — то, что под головой: туловище, поджатые ноги, рука и вода.
 */
export const DRINK: Record<Build, Grid> = {
  slim: ['.....oCCCoAo...', '....oCCCCo.Lo..', '...oCCCCCo..w..', '...oiiUUSo.www.', '....oooooo.....'],
  medium: ['....oCCCCoAo...', '...oCCCCCo.Lo..', '..oCCCCCCo..w..', '..oiiUUUSo.www.', '...ooooooo.....'],
  sturdy: ['...oCCCCCoAo...', '..oCCCCCCo.Lo..', '.oCCCCCCCo..w..', '.oiiiUUUSo.www.', '..oooooooo.....'],
};
