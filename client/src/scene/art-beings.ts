// Агенты и мелкие знаки сцены в пикселях.
//
// У фигурки нет черт лица: голова — ровное пятно с волосами. Рубаха нарисована
// серым («C», «c», «k» — от света к тени): сцена красит её своим цветом каждого
// агента, поэтому один рисунок годится всем. Свет падает с северо-запада:
// левая сторона светлее.
//
// Жетон — отвлечённая фигура для игры (ни тела, ни лица); его показывает мир с
// профилем публикации `public` и настройка внешнего вида `token`.

import { art, type Art } from './pixels';

const SKIN: Record<string, string> = {
  S: 'skin1',
  s: 'skin0',
  L: 'skin2',
  H: 'hair1',
  G: 'hair0',
  C: 'cloth2',
  c: 'cloth1',
  k: 'cloth0',
  o: 'ink',
  i: 'ink2',
};

// ---- фигурка 12×18: части, из которых собраны кадры ----

/** Голова лицом к зрителю (юг): волосы сверху и по бокам, лицо без черт. */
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
/** Голова в профиль (восток): волосы слева, лицо вправо, без черт. */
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
/** Рука поднята к лицу: ест или пьёт. */
const TORSO_REACH = [
  '..oCcckko.L.',
  '.oSCcckkoLo.',
  '.oSCcckkSo..',
  '..oCcckkso..',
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

const MARK_SICK = ['.oooooo.', 'oLLPPPPo', 'oLLPPPPo', '.oooooo.'];
const MARK_HURT = ['.oooooo.', 'oLLiLLLo', 'oLiLLLLo', '.oooooo.'];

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
  ['.www.', 'w...w', '.www.'],
  ['..w..', '.w.w.', '..w..'],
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
  fig_reach: figure(HEAD_S, TORSO_REACH, LEGS_STAND),
  fig_sit: art(SITTING, SKIN),
  fig_lie: art(LYING, SKIN),
  tok_stand: art(TOKEN, SKIN),
  tok_lie: art(TOKEN_LIE, SKIN),
};

export const MARK_ART: Record<string, Art> = {
  mark_sick: art(MARK_SICK, { o: 'ink', L: 'linen', P: 'sick' }),
  mark_hurt: art(MARK_HURT, { o: 'ink', L: 'linen', i: 'ink2' }),
  ring: art(RING, { o: 'linen' }),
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
