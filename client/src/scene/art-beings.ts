// Агенты и мелкие знаки сцены в пикселях.
//
// [персонажи] Человечков сцена теперь собирает из слоёв в `character.ts`
// (сложение, кожа, волосы, одежда — свои у каждого агента; лицо — по
// настроению из `mood.ts`). Рисунки человечка в этом файле — запасной вид на
// случай, если собранной текстуры нет; жетоны и знаки берутся отсюда, как раньше.
//
// Лицо у фигурки простое и лежит отдельным слоем (`faceOf`): два тёмных
// пикселя-глаза, когда она смотрит на зрителя, один — в профиль, ничего — со
// спины, короткая черта — когда спит. Без этого слоя голова — ровное пятно с
// волосами (вид `figure`). Рубаха нарисована
// серым («C», «c», «k» — от света к тени): сцена красит её своим цветом каждого
// агента, поэтому один рисунок годится всем. Так же и волосы («H», «G»): они
// серые и красятся в один из нескольких цветов. Свет падает с северо-запада:
// левая сторона светлее.
//
// Жетон — отвлечённая фигура для игры (ни тела, ни лица); его показывает мир с
// профилем публикации `public` и настройка внешнего вида `token`. Пол у жетона
// виден формой головки, не цветом: у женщин круглая, у мужчин квадратная.
// Дети — жетоны меньше: ребёнок (до 12 лет) и малыш (до 4 лет).

import { art, type Art } from './pixels';

const SKIN: Record<string, string> = {
  S: 'skin1',
  s: 'skin0',
  L: 'skin2',
  H: 'hairL',
  G: 'hairD',
  F: 'fruit1',
  w: 'water3',
  C: 'cloth2',
  c: 'cloth1',
  k: 'cloth0',
  o: 'ink',
  i: 'ink2',
};

// ---- фигурка 12×18: части, из которых собраны кадры ----

/** Голова лицом к зрителю (юг): волосы сверху и по бокам; глаза — отдельным слоем. */
const HEAD_S = [
  '....oooo....',
  '...oHHHHo...',
  '..oHHHHHHo..',
  '..oHSSSSGo..',
  '..oSSSSSso..',
  '..oSSSSSso..',
  '...oSSsso...',
];
/** Голова со спины (север): только волосы. */
const HEAD_N = [
  '....oooo....',
  '...oHHHHo...',
  '..oHHHHHHo..',
  '..oHHHHHGo..',
  '..oHHHHHGo..',
  '..oGGGGGGo..',
  '...oSSsso...',
];
/** Голова в профиль (восток): волосы слева, лицо вправо; глаз — отдельным слоем. */
const HEAD_E = [
  '....oooo....',
  '...oHHHHo...',
  '..oHHHSSo...',
  '..oHHSSSo...',
  '..oHSSSSo...',
  '..oGSSSso...',
  '...oSSso....',
];

const TORSO_S = [
  '..oCcckko...',
  '.oSCcckkSo..',
  '.oSCcckkSo..',
  '.oLCcckkso..',
  '..oCcckko...',
  '..oCcckko...',
  '..oCcckko...',
];
const TORSO_N = [
  '..oCcckko...',
  '.oSCcckkSo..',
  '.oSCcckkSo..',
  '.oLCcckkso..',
  '..oCcckko...',
  '..oCcckko...',
  '..oCcckko...',
];
/** Профиль: рука впереди, рубаха уже. */
const TORSO_E = [
  '...oCckko...',
  '..oCcckkSo..',
  '..oCcckkLo..',
  '..oCcckkso..',
  '...oCckko...',
  '...oCckko...',
  '...oCckko...',
];
/** Ест: рука у рта, в руке кусок («F»). */
const HEAD_EAT = [
  '....oooo....',
  '...oHHHHo...',
  '..oHHHHHHo..',
  '..oHSSSSGo..',
  '..oSSSSSso..',
  '..oSSSSSsFFo',
  '...oSSssoLo.',
];
const TORSO_EAT = [
  '..oCcckkoLo.',
  '.oSCcckkLo..',
  '.oSCcckko...',
  '.oLCcckko...',
  '..oCcckko...',
  '..oCcckko...',
  '..oCcckko...',
];

const LEGS_STAND = ['...SS.Ss....', '...SS.Ss....', '...SS.Ss....', '..iii.iii...'];
const LEGS_STEP_A = ['...SS.Ss....', '..SS...Ss...', '..SS....Ss..', '.iii...iii..'];
const LEGS_STEP_B = ['...SS.Ss....', '...SS.Ss....', '..SS...Ss...', '..iii..iii..'];
/** Профиль: шаг вперёд и шаг назад. */
const LEGS_E_A = ['...SS.Ss....', '..SS..Ss....', '.SS...Ss....', 'iii...iii...'];
const LEGS_E_B = ['...SS.Ss....', '...SSSs.....', '...SSSs.....', '..iiii......'];

function figure(head: readonly string[], torso: readonly string[], legs: readonly string[]): Art {
  return art([...head, ...torso, ...legs], SKIN);
}

/** Лёжа (спит): 15×8, голова слева. */
const LYING = [
  '...oooo........',
  '..oHHHHoCcckko.',
  '.oHSSSSoCcckko.',
  '.oHSSSSoCcckkoS',
  '..oSSSsoCcckkos',
  '...oooooCcckko.',
  '........oooooo.',
  '...............',
];

/** Сидит (отдыхает): 12×15. */
const SITTING = [
  '....oooo....',
  '...oHHHHo...',
  '..oHHHHHHo..',
  '..oHSSSSGo..',
  '..oSSSSSso..',
  '...oSSsso...',
  '..oCcckko...',
  '.oSCcckkSo..',
  '.oSCcckkSo..',
  '..oCcckkso..',
  '..oCcckko...',
  '..oSSSSso...',
  '.oSSSSSsso..',
  '.oiiiiiiio..',
  '..ooooooo...',
];

/** Пьёт: присел к воде, наклонился, рука у воды («w»). 14×13, лицом на восток. */
const DRINKING = [
  '..............',
  '..............',
  '.......oooo...',
  '......oHHHHo..',
  '...oooHHHSSo..',
  '..oCCcoHSSSo..',
  '.oCCcckoSSso..',
  '.oCcckkkooL...',
  '.oCckkkoo.L...',
  '..okkoSo..w...',
  '..oSSSSo.www..',
  '.oiiSSSo......',
  '..oooooo......',
];

/** Жетон: отвлечённая фигура, 10×13. */
const TOKEN = [
  '...CCcc...',
  '..CCccckk.',
  '.oCCccckko',
  '.oCCccckko',
  '..oCcckko.',
  '...oCcko..',
  '...oCcko..',
  '..oCccko..',
  '.oCCcckko.',
  'oCCCcckkko',
  'oCCccckkko',
  '.iiiiiiii.',
  '..oooooo..',
];
/** Жетон мужчины: квадратная головка той же высоты. */
const TOKEN_M = [
  '.oooooooo.',
  '.oCCccckko',
  '.oCCccckko',
  '.oCCccckko',
  '.oooCckooo',
  '...oCcko..',
  '...oCcko..',
  '..oCccko..',
  '.oCCcckko.',
  'oCCCcckkko',
  'oCCccckkko',
  '.iiiiiiii.',
  '..oooooo..',
];
/** Жетоны детей: девочка и мальчик (8×9), малыши (5×6). */
const TOKEN_C = ['..CCcc..', '.oCccko.', '.oCccko.', '..oCko..', '..oCko..', '.oCccko.', 'oCCcckko', '.iiiiii.', '..oooo..'];
const TOKEN_CM = ['.oooooo.', '.oCccko.', '.oCccko.', '.ooCkoo.', '..oCko..', '.oCccko.', 'oCCcckko', '.iiiiii.', '..oooo..'];
const TOKEN_B = ['.Ccc.', 'oCcko', '.oko.', 'oCcko', '.iii.', '.ooo.'];
const TOKEN_BM = ['ooooo', 'oCcko', '.oko.', 'oCcko', '.iii.', '.ooo.'];
/** Жетон мужчины лёжа. */
const TOKEN_M_LIE = [
  '..............',
  '....oooooo....',
  '..oCCCcckkkoo.',
  '.oCCCccckkkkoo',
  'oCCCcccckkkkko',
  '.oiiiiiiiiiio.',
  '..oooooooooo..',
  '..............',
];
/** Жетон лёжа: спит. */
const TOKEN_LIE = [
  '..............',
  '....oooooo....',
  '..oCCCcckkko..',
  '.oCCCccckkkko.',
  'oCCCcccckkkkko',
  '.oiiiiiiiiiio.',
  '..oooooooooo..',
  '..............',
];

// ---- отметки, пузырьки, кольца ----

/** «Болен»: розовый шарик над головой, 7×7. */
const MARK_SICK = ['..ooo..', '.oPPPo.', 'oPLPPPo', 'oPPPPPo', 'oPPPPPo', '.oPPPo.', '..ooo..'];
/** «Ранен» для легенды: кусок повязки. На карте повязка надета на голову агента. */
const MARK_HURT = ['.oooooo.', 'oLLiLLLo', 'oLiLLLLo', '.oooooo.'];
/** Точка у жетона: что он делает (ест, пьёт, отдыхает). Белая, красится по делу. */
const PIP = ['.ooo.', 'oPPPo', 'oPPPo', 'oPPPo', '.ooo.'];
/** Беременность заметна: маленький светлый круг с точкой у пояса. */
const PREGNANT = ['..ooo..', '.oLLLo.', 'oLLLLLo', 'oLLPLLo', 'oLLLLLo', '.oLLLo.', '..ooo..'];

/**
 * Повязка раненого: какие пиксели кадра закрывает белая ткань. У фигурки она
 * на голове, у жетона — на перехвате.
 */
export function bandageOf(frame: string): ReadonlyArray<readonly [number, number]> {
  const row = (y: number, from: number, to: number): Array<[number, number]> => {
    const out: Array<[number, number]> = [];
    for (let x = from; x <= to; x++) out.push([x, y]);
    return out;
  };
  if (frame === 'tok_stand' || frame === 'tok_m_stand') return [...row(5, 4, 6), [5, 6]];
  if (frame === 'tok_c_stand' || frame === 'tok_cm_stand') return row(3, 3, 4);
  if (frame === 'tok_b_stand' || frame === 'tok_bm_stand') return row(2, 1, 3);
  if (frame === 'tok_m_lie') return [
    [6, 2],
    [6, 3],
    [6, 4],
  ];
  if (frame === 'tok_lie') return [
    [6, 2],
    [6, 3],
    [6, 4],
  ];
  if (frame === 'fig_lie') return [
    [4, 1],
    [4, 2],
    [4, 3],
    [4, 4],
  ];
  if (frame === 'fig_drink') return [...row(3, 7, 10), [7, 4]];
  if (frame.startsWith('fig_e_')) return [...row(2, 3, 7), [3, 3]];
  return [...row(2, 3, 8), [3, 3]];
}

/**
 * Простое лицо: какие пиксели кадра — глаза. Два, когда фигурка смотрит на
 * зрителя, один в профиль, ни одного со спины; у спящего — короткая черта
 * (закрытые глаза). У жетона лица нет.
 */
export function faceOf(frame: string): ReadonlyArray<readonly [number, number]> {
  if (frame.startsWith('fig_s_') || frame === 'fig_eat' || frame === 'fig_sit') return [
    [4, 4],
    [7, 4],
  ];
  if (frame.startsWith('fig_e_')) return [[6, 3]];
  if (frame === 'fig_drink') return [[9, 5]];
  if (frame === 'fig_lie') return [
    [4, 3],
    [5, 3],
  ];
  return [];
}

const BUBBLE = [
  '..ooooooo..',
  '.oPPPPPPPo.',
  'oPPPPPPPPPo',
  'oPPPPPPPPPo',
  'oPPPPPPPPPo',
  'oPPPPPPPPPo',
  'oPPPPPPPPPo',
  'oPPPPPPPPPo',
  '.oPPPPPPPo.',
  '..oPPPPPo..',
  '...oPPo....',
  '....oo.....',
];

const ICON_DROP = ['...T...', '..TTT..', '..TTT..', '.TtTTT.', '.TtTTT.', '..TTT..', '.......'];
const ICON_FOOD = ['..TT...', '.TTTTT.', 'TtTTTTT', 'TtTTTTT', '.TTTTT.', '..TTT..', '.......'];
const ICON_Z = ['.TTTT..', '....T..', '...T...', '..T....', '.TTTT..', '.......', '.......'];
const ICON_SNOW = ['...T...', '.T.T.T.', '..TTT..', 'TTTTTTT', '..TTT..', '.T.T.T.', '...T...'];
const ICON_SUN = ['...T...', '..TTT..', '.TTTTT.', 'TTTTTTT', '.TTTTT.', '..TTT..', '...T...'];

/** Кольцо под выбранным агентом. */
/** Тень под ногами: пятно из точек, сквозь него видна земля. */
const SHADOW = ['..oooooo..', '.oooooooo.', '..oooooo..'];

const RING = ['.....oooooo.....', '...oo......oo...', '..o..........o..', '...oo......oo...', '.....oooooo.....'];
/** То же кольцо без дальней дуги: у выбранного оно рисуется ещё и поверх кустов, а дальняя дуга остаётся за ногами. */
const RING_FRONT = ['................', '...oo......oo...', '..o..........o..', '...oo......oo...', '.....oooooo.....'];

/** Блики на воде: четыре кадра, 16×16 (перебор кадров и даёт движение). */
const GLINTS = [
  [
    '................',
    '...ww...........',
    '................',
    '..........ww....',
    '................',
    '................',
    '.ww.............',
    '................',
    '.........WW.....',
    '................',
    '......ww........',
    '................',
    '............ww..',
    '................',
    '..ww............',
    '................',
  ],
  [
    '................',
    '................',
    '....ww..........',
    '................',
    '..........WW....',
    '................',
    '................',
    '..ww............',
    '................',
    '........ww......',
    '................',
    '.............ww.',
    '................',
    '....ww..........',
    '................',
    '................',
  ],
  [
    '................',
    '.........ww.....',
    '................',
    '..ww............',
    '................',
    '.......WW.......',
    '................',
    '............ww..',
    '................',
    '...ww...........',
    '................',
    '.........ww.....',
    '................',
    '................',
    '......ww........',
    '................',
  ],
  [
    '................',
    '................',
    '.......ww.......',
    '................',
    '...WW...........',
    '................',
    '..........ww....',
    '................',
    '....ww..........',
    '................',
    '............WW..',
    '................',
    '..ww............',
    '................',
    '................',
    '........ww......',
  ],
];

/** Круги от капель на воде: два кадра. */
const RIPPLES = [
  ['..www..', '.w...w.', 'w.....w', '.w...w.', '..www..'],
  ['.www.', 'w...w', '.www.'],
];

/** Капля дождя (штрих) и снежинка. */
const RAIN = ['W', 'W', 'w', 'w'];
const FLAKE = ['Ww', 'ww'];

/** Шрифт 3×5: буква A и цифры (подпись выбранного агента). */
export const FONT: Record<string, readonly string[]> = {
  A: ['LLL', 'L.L', 'LLL', 'L.L', 'L.L'],
  '0': ['LLL', 'L.L', 'L.L', 'L.L', 'LLL'],
  '1': ['.L.', 'LL.', '.L.', '.L.', 'LLL'],
  '2': ['LLL', '..L', 'LLL', 'L..', 'LLL'],
  '3': ['LLL', '..L', 'LLL', '..L', 'LLL'],
  '4': ['L.L', 'L.L', 'LLL', '..L', '..L'],
  '5': ['LLL', 'L..', 'LLL', '..L', 'LLL'],
  '6': ['LLL', 'L..', 'LLL', 'L.L', 'LLL'],
  '7': ['LLL', '..L', '..L', '..L', '..L'],
  '8': ['LLL', 'L.L', 'LLL', 'L.L', 'LLL'],
  '9': ['LLL', 'L.L', 'LLL', '..L', '..L'],
};

/** Рисунки агентов: ключ — внешний вид, сторона и кадр. */
export const BEING_ART: Record<string, Art> = {
  fig_s_stand: figure(HEAD_S, TORSO_S, LEGS_STAND),
  fig_s_walk1: figure(HEAD_S, TORSO_S, LEGS_STEP_A),
  fig_s_walk2: figure(HEAD_S, TORSO_S, LEGS_STEP_B),
  fig_n_stand: figure(HEAD_N, TORSO_N, LEGS_STAND),
  fig_n_walk1: figure(HEAD_N, TORSO_N, LEGS_STEP_A),
  fig_n_walk2: figure(HEAD_N, TORSO_N, LEGS_STEP_B),
  fig_e_stand: figure(HEAD_E, TORSO_E, LEGS_STAND),
  fig_e_walk1: figure(HEAD_E, TORSO_E, LEGS_E_A),
  fig_e_walk2: figure(HEAD_E, TORSO_E, LEGS_E_B),
  fig_eat: figure(HEAD_EAT, TORSO_EAT, LEGS_STAND),
  fig_drink: art(DRINKING, SKIN),
  fig_sit: art(SITTING, SKIN),
  fig_lie: art(LYING, SKIN),
  tok_stand: art(TOKEN, SKIN),
  tok_lie: art(TOKEN_LIE, SKIN),
  tok_m_stand: art(TOKEN_M, SKIN),
  tok_m_lie: art(TOKEN_M_LIE, SKIN),
  tok_c_stand: art(TOKEN_C, SKIN),
  tok_cm_stand: art(TOKEN_CM, SKIN),
  tok_b_stand: art(TOKEN_B, SKIN),
  tok_bm_stand: art(TOKEN_BM, SKIN),
};

export const MARK_ART: Record<string, Art> = {
  mark_sick: art(MARK_SICK, { o: 'ink', L: 'linen', P: 'sick' }),
  mark_hurt: art(MARK_HURT, { o: 'ink', L: 'linen', i: 'ink2' }),
  pip: art(PIP, { o: 'ink', P: 'cloth2' }),
  pregnant: art(PREGNANT, { o: 'ink', L: 'linen', P: 'pregnant' }),
  ring: art(RING, { o: 'linen' }),
  ring_front: art(RING_FRONT, { o: 'linen' }),
  shadow: art(SHADOW, { o: 'shade:70' }),
  bubble: art(BUBBLE, { o: 'ink', P: 'paper' }),
};

/** Значки нужды внутри пузырька: цвет подставляется при сборке атласа. */
export const ICON_ART: Record<string, readonly string[]> = {
  thirst: ICON_DROP,
  hunger: ICON_FOOD,
  energy: ICON_Z,
  cold: ICON_SNOW,
  heat: ICON_SUN,
};

export const FX_ART: Record<string, Art> = {
  glint0: art(GLINTS[0] ?? [], { w: 'water3', W: 'foam' }),
  glint1: art(GLINTS[1] ?? [], { w: 'water3', W: 'foam' }),
  glint2: art(GLINTS[2] ?? [], { w: 'water3', W: 'foam' }),
  glint3: art(GLINTS[3] ?? [], { w: 'water3', W: 'foam' }),
  ripple0: art(RIPPLES[0] ?? [], { w: 'foam' }),
  ripple1: art(RIPPLES[1] ?? [], { w: 'foam' }),
  rain: art(RAIN, { w: 'ice1', W: 'ice3' }),
  flake: art(FLAKE, { w: 'ice2', W: 'snow3' }),
};
