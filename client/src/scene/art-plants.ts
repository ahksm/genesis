// Растения: рисунки в пикселях. Деревья выше клетки (ствол и крона кучками),
// кусты, злаки, зелень, корни, грибы, камыш, еда оператора. У каждого вида
// 2–3 формы, они ещё и отражаются, поэтому лес не выглядит повторяющимся.
//
// Знаки: «1»–«4» — ступени лестницы листвы (по сезону), «a»–«d» — ступени
// лестницы куста, «j»«k»«m»«n» — ствол от тёмного к светлому, «o» — контур,
// «*» — место плода (у разных вариантов это ягода, яблоко, цвет или орех),
// остальное — постоянные цвета палитры.

import { art, type Art } from './pixels';

/** Общая часть описания знаков для листвы и ствола. */
const LEAF: Record<string, string> = {
  '1': 'leaf0',
  '2': 'leaf1',
  '3': 'leaf2',
  '4': 'leaf3',
  j: 'bark0',
  k: 'bark1',
  m: 'bark2',
  n: 'bark3',
  o: 'ink',
  i: 'ink2',
};

const BUSH: Record<string, string> = {
  a: 'bush0',
  b: 'bush1',
  c: 'bush2',
  d: 'bush3',
  j: 'bark0',
  k: 'bark1',
  m: 'bark2',
  o: 'ink',
};

/** Широколиственное дерево, форма 1: 19×28. */
const TREE_A_ROWS = [
  '.......33332.......',
  '.....344444332.....',
  '...34444444433321..',
  '..3444444444333321.',
  '.34444444443333321.',
  '.34444444433333221.',
  '3444444443333322111',
  '3444444433333222111',
  '3444444333332221111',
  '.344443333322211111',
  '.344433333222211111',
  '.33333332222211111.',
  '..3333222222111111.',
  '..2222222221111111.',
  '...2222222211111o..',
  '....22222111111o...',
  '.....2211111oo.....',
  '........mkj........',
  '........mkj........',
  '........mkj........',
  '........mkj........',
  '........mkj........',
  '........mkj........',
  '........mkj........',
  '........mkj........',
  '.......mmkjj.......',
  '......ommkjjo......',
  '.....ommmkjjjo.....',
];

/** Форма 2: выше и уже, 15×30. */
const TREE_B_ROWS = [
  '......3332.....',
  '....34444332...',
  '...3444444332..',
  '..34444444332..',
  '.3444444443321.',
  '.3444444443321.',
  '34444444333221.',
  '34444443332211.',
  '.3444433332211.',
  '.3333333222111.',
  '..333322221111.',
  '..222222211111.',
  '...2222221111o.',
  '....222211111o.',
  '.....2211111o..',
  '......mkj......',
  '......mkj......',
  '......mkj......',
  '......mkj......',
  '......mkj......',
  '....3mmkjj3....',
  '...34.mkj.33...',
  '......mkj......',
  '......mkj......',
  '......mkj......',
  '......mkj......',
  '......mkj......',
  '.....mmkjj.....',
  '....ommkjjo....',
  '...ommmkjjjo...',
];

/** Форма 3: раскидистая и низкая, 21×24. */
const TREE_C_ROWS = [
  '........3332.........',
  '.....344444433.......',
  '...344444444433321...',
  '..34444444444333321..',
  '.3444444444443333321.',
  '34444444444333332211.',
  '344444444433333222111',
  '344444443333322221111',
  '.3444443333322221111.',
  '.3344433333222211111.',
  '..333332222222111111.',
  '..3332222222211111o..',
  '...222222222111111o..',
  '....2222222211111o...',
  '.....22222111111o....',
  '.......221111o.......',
  '.........mkj.........',
  '.........mkj.........',
  '.........mkj.........',
  '.........mkj.........',
  '.........mkj.........',
  '........mmkjj........',
  '.......ommkjjo.......',
  '......ommmkjjjo......',
];

/** Молодое деревце: 11×16. Ими лес редеет к опушке. */
const TREE_S_ROWS = [
  '....3332...',
  '..3444332..',
  '.344444321.',
  '.3444433221',
  '34444332211',
  '34443332211',
  '.3433322111',
  '.332222111.',
  '..2222111o.',
  '...22111o..',
  '....mkj....',
  '....mkj....',
  '....mkj....',
  '....mkj....',
  '...mmkjj...',
  '..ommkjjo..',
];

/** Плодовое дерево: круглая крона, места плодов — «*». 17×26. */
const FRUIT_ROWS = [
  '.....33332.......',
  '...344444332.....',
  '..3444*444433321.',
  '.34444444433*332.',
  '.3444*4443333321.',
  '34444444333332211',
  '344*4443333222111',
  '3444444333*221111',
  '.34444333332211*.',
  '.3*33333222211111',
  '..33322*22211111.',
  '..2222222221111o.',
  '...22*22221111o..',
  '....2222211*1o...',
  '.....221111oo....',
  '........mkj......',
  '........mkj......',
  '........mkj......',
  '........mkj......',
  '........mkj......',
  '........mkj......',
  '........mkj......',
  '........mkj......',
  '.......mmkjj.....',
  '......ommkjjo....',
  '.....ommmkjjjo...',
];

/** Орешник: низкий и густой, орехи — «*». 17×22. */
const NUT_ROWS = [
  '....3333.........',
  '..344444332......',
  '.34444*44333321..',
  '.3444444433*3321.',
  '344444443333*211.',
  '34444*4433332211.',
  '.344444333322111.',
  '.3344433*2221111.',
  '..33333222221111.',
  '..333*2222211*1..',
  '...22222222111o..',
  '...2222*221111o..',
  '....22221111o....',
  '.....2211*1o.....',
  '......mkj........',
  '......mkj........',
  '......mkj........',
  '.....mkj.........',
  '.....mkj.........',
  '....mmkjj........',
  '...ommkjjo.......',
  '..ommmkjjjo......',
];

/** Голое дерево зимой (ветки): 17×28. */
const BARE_ROWS = [
  '...n.........n...',
  '....n.n...n.n....',
  '..n..nn...nn..n..',
  '...nn.nn.nn.nn...',
  '....n..mmn..n....',
  '.n..nn.mmn.nn..n.',
  '..nn..nmmnn..nn..',
  '...n.nnmmn.nn....',
  '....nn.mmn.n.....',
  '.....n.mmnnn.....',
  '..n..nnmmn.......',
  '...nnn.mmn.nn....',
  '....n..mmn..n....',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '.......mkj.......',
  '......mmkjj......',
  '.....ommkjjo.....',
  '....ommmkjjjo....',
];

/**
 * Деревья растут разного возраста: у молодого ствол короче. Так зимний лес не
 * выглядит частоколом одинаковых жердей.
 */
function shorterTrunk(src: readonly string[], cut: number, row = '.......mkj.......'): string[] {
  const out = [...src];
  const i = out.indexOf(row);
  if (i >= 0) out.splice(i, cut);
  return out;
}

const BARE_B_ROWS = shorterTrunk(BARE_ROWS, 5);
const BARE_C_ROWS = shorterTrunk(BARE_ROWS, 9);

/** Плодовое дерево пониже: тот же рисунок, ствол короче. */
const FRUIT_B_ROWS = shorterTrunk(FRUIT_ROWS, 4, '........mkj......');

/** Орешник в два ствола: 15×17. */
const NUT_B_ROWS = [
  '...3333........',
  '.344444332.....',
  '34444*4433321..',
  '3444444433*321.',
  '344*44443333211',
  '.3444443332221.',
  '.334443*222111.',
  '..3333222221*1.',
  '..3*22222211111',
  '...22222*1111o.',
  '....22221111o..',
  '.....2211111o..',
  '......mkj.mk...',
  '.....mkj..mkj..',
  '.....mkj...mkj.',
  '....mmkj..mmkj.',
  '...ommkjoommkjo',
];

/** Куст: 13×14, ягоды — «*». */
const BUSH_A_ROWS = [
  '....dddc.....',
  '..ddd*dcc....',
  '.dddddcccb...',
  '.dd*dcccbbb..',
  'dddcccc*bbba.',
  'ddccccbbbbaa.',
  'dcc*cbbbbaaa.',
  'cccbbbb*aaaaa',
  'ccbbbbaaaaaaa',
  '.cbbb*aaaaaa.',
  '.bbbaaaaaaoa.',
  '..baaaaaoo...',
  '...mkjmkj....',
  '...okjokj....',
];

/** Куст, форма 2: 11×12. */
const BUSH_B_ROWS = [
  '...ddcc....',
  '.dd*dccb...',
  'dddddccbb..',
  'ddcc*cbbba.',
  'dcccbbb*aa.',
  'cccbbbaaaaa',
  'ccbb*baaaaa',
  '.cbbbaaaa*.',
  '.bbaaaaaao.',
  '..baaaaoo..',
  '...mkj.....',
  '...okj.....',
];

/** Маленький куст: 9×9. */
const BUSH_S_ROWS = [
  '...dcc...',
  '.dd*dcb..',
  'dddccbba.',
  'dc*cbb*aa',
  'ccbbbaaaa',
  '.cbbaaao.',
  '..baaoo..',
  '...mkj...',
  '...okj...',
];

/** Злаки: 11×13, колоски — «S». */
const GRASS_TUFT_ROWS = [
  '........S..',
  '..S.....3..',
  '..3..S..3..',
  '.43..3..3.S',
  '.43.43..3.3',
  '.43.43.43.3',
  '.23.23.43.3',
  '.23.23.23.2',
  '.2..23.23.2',
  '.2..2..23.2',
  '.1..2..2..1',
  '.1..1..1...',
  '..o.o..o...',
];

/** Злаки, форма 2: пониже и пореже, 9×10. */
const GRASS_TUFT_B_ROWS = [
  '....S....',
  '..S.3....',
  '..3.3..S.',
  '.43.3..3.',
  '.43.43.3.',
  '.23.43.2.',
  '.2..23.2.',
  '.2..2..2.',
  '.1..1..1.',
  '..o.o.o..',
];

/** Съедобная зелень: низкий лист 11×8. */
const GREENS_ROWS = [
  '...44.44...',
  '..4433344..',
  '.4433333344',
  '.4333333334',
  '.3332332333',
  '..2222222..',
  '...1o1o1...',
  '....ooo....',
];

/** Корни: листья и бугорок земли, 11×9. */
const ROOTS_ROWS = [
  '...4...4...',
  '..443.344..',
  '.43333334..',
  '.3322233...',
  '..2.n.2....',
  '....n......',
  '...on......',
];

/** Грибы кучкой: 11×9. Шляпки — «p»/«P», у ядовитых — «q»/«Q» с крапинками «Z». */
const MUSH_ROWS = [
  '...ppp.....',
  '..pppPp....',
  '.pppPPPp...',
  '.oPPPPPo.pp',
  '...sss..pPP',
  '...sss.oPPo',
  '..ossso.ss.',
  '........ss.',
  '.......oss.',
];

const MUSH_TOXIC_ROWS = [
  '...qqq.....',
  '..qZqqq....',
  '.qqqZqQq...',
  '.oQQQQQo.qq',
  '...sss..qZQ',
  '...sss.oQQo',
  '..ossso.ss.',
  '........ss.',
  '.......oss.',
];

/** Мелочь рядом с главным рисунком: росток зелени, ботва, одинокий гриб. */
const GREENS_S_ROWS = ['..4.4..', '.43334.', '.33233.', '..222..', '...o...'];
const ROOTS_S_ROWS = ['.4...4.', '.43.34.', '..333..', '...n...', '..on...'];
const MUSH_S_ROWS = ['.ppp.', 'ppPPp', 'oPPPo', '..s..', '..s..', '.oso.'];
const MUSH_TOXIC_S_ROWS = ['.qqq.', 'qZqQq', 'oQQQo', '..s..', '..s..', '.oso.'];

/** Камыш у стоячей воды: 7×16. */
const REED_A_ROWS = [
  '...h...',
  '..hh..h',
  '..g...h',
  '.gg..gg',
  '.g...g.',
  'gg..gg.',
  'g...g..',
  'g.g.g.g',
  'G.G.G.G',
  'G.G.G.G',
  'G.G.GG.',
  'GG.GG..',
  '.G.G...',
  '.G.G...',
  '.GG....',
  '..o....',
];

const REED_B_ROWS = [
  '....h..',
  '...hh..',
  'h..g...',
  'h.gg.hh',
  'g.g..g.',
  'gg...g.',
  'g...gg.',
  'g.g.g..',
  'G.G.G.G',
  'G.G.G.G',
  '.G.G.G.',
  '.GG.GG.',
  '..G.G..',
  '..G.G..',
  '..GG...',
  '...o...',
];

/** Еда оператора: горка, 13×8. */
const PILE_ROWS = [
  '....ZZZ......',
  '..ZZSSZZ.....',
  '.ZSSSSSZZ.S..',
  'ZSSSSSSSZZSZ.',
  'ZSSSSSSSSSSZ.',
  'oZSSSSSSSSZo.',
  '.ooZZZZZZoo..',
  '...oooooo....',
];

function rows(src: readonly string[]): readonly string[] {
  return src;
}

/** Все рисунки растений с их знаками. */
const BARE_BUSH = { ...BUSH, a: 'bark1', b: 'bark1', c: 'bark2', d: 'bark3', '*': 'bark2' };

export const PLANT_ART: Record<string, Art> = {
  tree_a: art(rows(TREE_A_ROWS), LEAF),
  tree_b: art(rows(TREE_B_ROWS), LEAF),
  tree_c: art(rows(TREE_C_ROWS), LEAF),
  tree_s: art(rows(TREE_S_ROWS), LEAF),
  bare_a: art(rows(BARE_ROWS), LEAF),
  bare_b: art(rows(BARE_B_ROWS), LEAF),
  bare_c: art(rows(BARE_C_ROWS), LEAF),
  fruit_plain: art(rows(FRUIT_ROWS), { ...LEAF, '*': 'leaf1' }),
  fruit_bloom: art(rows(FRUIT_ROWS), { ...LEAF, '*': 'bloom1' }),
  fruit_crop: art(rows(FRUIT_ROWS), { ...LEAF, '*': 'fruit1' }),
  fruit_b_plain: art(rows(FRUIT_B_ROWS), { ...LEAF, '*': 'leaf1' }),
  fruit_b_bloom: art(rows(FRUIT_B_ROWS), { ...LEAF, '*': 'bloom1' }),
  fruit_b_crop: art(rows(FRUIT_B_ROWS), { ...LEAF, '*': 'fruit1' }),
  nut_plain: art(rows(NUT_ROWS), { ...LEAF, '*': 'leaf1' }),
  nut_crop: art(rows(NUT_ROWS), { ...LEAF, '*': 'nut2' }),
  nut_b_plain: art(rows(NUT_B_ROWS), { ...LEAF, '*': 'leaf1' }),
  nut_b_crop: art(rows(NUT_B_ROWS), { ...LEAF, '*': 'nut2' }),
  bush_a: art(rows(BUSH_A_ROWS), { ...BUSH, '*': 'bush1' }),
  bush_a_crop: art(rows(BUSH_A_ROWS), { ...BUSH, '*': 'berry1' }),
  bush_a_toxic: art(rows(BUSH_A_ROWS), { ...BUSH, '*': 'bush0' }),
  bush_a_toxic_crop: art(rows(BUSH_A_ROWS), { ...BUSH, '*': 'toxic1' }),
  bush_b: art(rows(BUSH_B_ROWS), { ...BUSH, '*': 'bush1' }),
  bush_b_crop: art(rows(BUSH_B_ROWS), { ...BUSH, '*': 'berry1' }),
  bush_b_toxic: art(rows(BUSH_B_ROWS), { ...BUSH, '*': 'bush0' }),
  bush_b_toxic_crop: art(rows(BUSH_B_ROWS), { ...BUSH, '*': 'toxic1' }),
  bush_s: art(rows(BUSH_S_ROWS), { ...BUSH, '*': 'bush1' }),
  bush_s_crop: art(rows(BUSH_S_ROWS), { ...BUSH, '*': 'berry1' }),
  bush_s_toxic: art(rows(BUSH_S_ROWS), { ...BUSH, '*': 'bush0' }),
  bush_s_toxic_crop: art(rows(BUSH_S_ROWS), { ...BUSH, '*': 'toxic1' }),
  bush_bare: art(rows(BUSH_B_ROWS), BARE_BUSH),
  bush_s_bare: art(rows(BUSH_S_ROWS), BARE_BUSH),
  cereal: art(rows(GRASS_TUFT_ROWS), { ...LEAF, S: 'seed' }),
  cereal_b: art(rows(GRASS_TUFT_B_ROWS), { ...LEAF, S: 'seed' }),
  greens: art(rows(GREENS_ROWS), LEAF),
  greens_s: art(rows(GREENS_S_ROWS), LEAF),
  roots: art(rows(ROOTS_ROWS), LEAF),
  roots_s: art(rows(ROOTS_S_ROWS), LEAF),
  mushroom: art(rows(MUSH_ROWS), { p: 'cap1', P: 'cap0', s: 'stem', o: 'ink' }),
  mushroom_s: art(rows(MUSH_S_ROWS), { p: 'cap1', P: 'cap0', s: 'stem', o: 'ink' }),
  toadstool: art(rows(MUSH_TOXIC_ROWS), { q: 'cap3', Q: 'cap2', Z: 'stem', s: 'stem', o: 'ink' }),
  toadstool_s: art(rows(MUSH_TOXIC_S_ROWS), { q: 'cap3', Q: 'cap2', Z: 'stem', s: 'stem', o: 'ink' }),
  reed_a: art(rows(REED_A_ROWS), { g: 'reed1', G: 'reed0', h: 'reed2', o: 'ink' }),
  reed_b: art(rows(REED_B_ROWS), { g: 'reed1', G: 'reed0', h: 'reed2', o: 'ink' }),
  pile: art(rows(PILE_ROWS), { S: 'seed', Z: 'nut1', o: 'ink' }),
};
