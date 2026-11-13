// Самопроверка персонажей: облик (`lookOf`) и настроение (`moodOf`) — чистые
// функции, и здесь доказано то, что обещает раздел 4 плана:
//   1) один и тот же вход всегда даёт один и тот же ответ (ничего случайного);
//   2) настроения выбираются по твёрдому порядку;
//   3) у порогов есть запас: лицо не мигает, когда число качается у порога;
//   4) любые двое из первых 50 агентов различаются хотя бы двумя чертами;
//   5) число текстур с фигурками ограничено, сколько бы обликов ни прошло;
//   6) таблица «Что выражают лица» в README совпадает с таблицей в коде;
//   7) часть 3: облик детей от родителей, пол по силуэту, рост по размеру
//      тела, «плачет» и «заботится» с порогами и запасом.
// Запуск: npm run check:characters (без тестовой библиотеки, только node).
import { build } from 'esbuild';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const dir = await mkdtemp(join(tmpdir(), 'genesis-check-'));
const bundle = join(dir, 'check.mjs');
let failed = 0;
let passed = 0;
const ok = (cond, text) => {
  if (cond) passed++;
  else {
    failed++;
    console.error(`НЕ ПРОШЛО: ${text}`);
  }
};
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

try {
  await build({
    absWorkingDir: root,
    stdin: {
      contents: "export * from './src/scene/mood'; export * from './src/scene/character'; export { composePortrait } from './src/scene/portrait';",
      resolveDir: root,
      loader: 'ts',
    },
    outfile: bundle,
    bundle: true,
    format: 'esm',
    platform: 'node',
    target: 'node20',
    logLevel: 'warning',
  });
  const m = await import(pathToFileURL(bundle).href);
  const { moodOf, lookOf, lookFeatures, lookKey, composeFrame, composeFigure, composePortrait, FIGURE_FRAMES, DRAWN_MOODS, MOODS, MoodBook, bodyOf, inheritOf, FEMALE_STYLES, MALE_STYLES } = m;
  const P = 10000; // один процент
  const calm = { asleep: false, action: 'idle', hunger: 40 * P, thirst: 40 * P, energy: 60 * P, health: 100 * P, need: null, marks: 0 };

  // ---- 1. Ничего случайного ----
  for (let id = 1; id <= 1000; id++) ok(same(lookOf({ id }), lookOf({ id })), `облик агента ${id} не меняется от вызова к вызову`);
  for (const id of [1, 7, 23, 50]) {
    const look = lookOf({ id });
    for (const frame of FIGURE_FRAMES) {
      const a = composeFrame(look, frame);
      const b = composeFrame(look, frame);
      ok(a.w === b.w && a.h === b.h && Buffer.compare(Buffer.from(a.rgba), Buffer.from(b.rgba)) === 0, `кадр ${frame} агента ${id} собирается одинаково`);
    }
    for (const mood of DRAWN_MOODS) {
      const a = composePortrait(look, mood);
      const b = composePortrait(look, mood);
      ok(Buffer.compare(Buffer.from(a.rgba), Buffer.from(b.rgba)) === 0, `портрет агента ${id} (${mood}) собирается одинаково`);
    }
  }
  ok(same(moodOf(calm), moodOf(calm)), 'настроение не меняется от вызова к вызову');
  ok(lookOf({ id: 5, skin: 2, garment: 'robe' }).skin === 2 && lookOf({ id: 5, garment: 'robe' }).garment === 'robe', 'переданные черты (гены, одежда) берутся как есть');

  // ---- 2. Твёрдый порядок ----
  // Агент, у которого верно сразу всё; снимаем условия по одному сверху вниз.
  const all = { asleep: true, action: 'eat', hunger: 90 * P, thirst: 90 * P, energy: 10 * P, health: 20 * P, need: 'cold', marks: 1 | 4 };
  const steps = [
    ['sleep', {}],
    ['suffer', { asleep: false }],
    ['pain', { hunger: 60 * P, thirst: 60 * P, energy: 40 * P, health: 90 * P }],
    ['sick', { marks: 1 }],
    ['cold', { marks: 0 }],
    ['hot', { need: 'heat' }],
    ['worry', { need: 'thirst' }],
    ['care', { hunger: 20 * P, thirst: 20 * P, action: 'idle', carrying: 9 }],
    ['tired', { carrying: null }],
    ['content', { energy: 60 * P, action: 'eat' }],
    ['content', { energy: 90 * P, action: 'idle' }],
    ['calm', { hunger: 40 * P }],
  ];
  let state = { ...all };
  for (const [want, change] of steps) {
    state = { ...state, ...change };
    // Еда засчитывается, когда голод с прошлого кадра убавился.
    const prev = state.action === 'eat' ? { mood: 'calm', meal: null, levels: { hunger: state.hunger + P, thirst: state.thirst } } : null;
    const got = moodOf(state, prev).mood;
    ok(got === want, `порядок: ожидалось «${want}», получено «${got}» при ${JSON.stringify(state)}`);
  }
  ok(same(DRAWN_MOODS, ['sleep', 'cry', 'suffer', 'pain', 'sick', 'cold', 'hot', 'worry', 'care', 'tired', 'content', 'calm']), 'порядок таблицы настроений');
  ok(MOODS.filter((r) => !r.drawn).map((r) => r.mood).join() === 'fear', 'место для страха есть, но он не рисуется');
  for (let i = 0; i < 2000; i++) {
    // Перебор состояний по сетке: страх не возвращается никогда.
    const a = {
      asleep: i % 7 === 0,
      action: ['idle', 'move', 'eat', 'drink', 'rest', 'nurse', 'feed'][i % 7],
      hunger: ((i * 37) % 101) * P,
      thirst: ((i * 53) % 101) * P,
      energy: ((i * 71) % 101) * P,
      health: ((i * 89) % 101) * P,
      need: [null, 'hunger', 'thirst', 'energy', 'cold', 'heat'][i % 6],
      marks: i % 8,
      stage: ['infant', 'child', 'adult', 'elder'][i % 4],
      carrying: i % 11 === 0 ? 5 : null,
    };
    const r = moodOf(a);
    ok(DRAWN_MOODS.includes(r.mood) && r.reason.length > 0, `настроение из таблицы и с причиной (${r.mood})`);
  }

  // ---- пороги те же, что у страницы и мира ----
  const at = (patch, prev) => moodOf({ ...calm, ...patch }, prev).mood;
  ok(at({ hunger: 80 * P }) === 'suffer' && at({ hunger: 80 * P - 1 }) === 'worry', 'критический голод — от 80 %');
  ok(at({ thirst: 80 * P }) === 'suffer' && at({ thirst: 80 * P - 1 }) === 'worry', 'критическая жажда — от 80 %');
  ok(at({ energy: 20 * P }) === 'suffer' && at({ energy: 20 * P + 1 }) === 'tired', 'силы на исходе — не выше 20 %');
  ok(at({ health: 30 * P - 1 }) === 'suffer' && at({ health: 30 * P }) === 'calm', 'здоровье на исходе — ниже 30 %');
  ok(at({ hunger: 50 * P + 1 }) === 'worry' && at({ hunger: 50 * P }) === 'calm', 'тревога — голод выше 50 %');
  ok(at({ energy: 50 * P - 1 }) === 'tired' && at({ energy: 50 * P }) === 'calm', 'усталость — сил меньше 50 %');
  ok(at({ hunger: 29 * P, thirst: 29 * P, energy: 71 * P }) === 'content', 'доволен — все нужды низкие');

  // ---- причины с числом ----
  ok(moodOf({ ...calm, energy: 14 * P + 1 }).reason === 'страдает: сил почти нет, 14 %', 'причина страдания с числом');
  ok(moodOf({ ...calm, energy: 34 * P }).reason === 'устал: силы 34 %', 'причина «устал: силы 34 %»');
  ok(moodOf({ ...calm, marks: 4 }).reason === 'болит рана', 'причина «болит рана»');
  ok(moodOf({ ...calm, need: 'cold' }).reason === 'мёрзнет', 'причина «мёрзнет»');
  ok(moodOf({ ...calm, thirst: 62 * P }).reason === 'тревожится: хочет пить, жажда 62 %', 'причина тревоги с числом');
  ok(moodOf({ asleep: true }).mood === 'sleep' && moodOf({ asleep: false, marks: 1 }).mood === 'sick' && moodOf({ asleep: false }).mood === 'calm', 'в повторе чисел нет: сон, болезнь, рана, иначе спокоен');

  // ---- 3. Запас у порогов: лицо не мигает ----
  /** Прогон значений: сколько раз сменилось настроение и где. */
  const run = (key, values, base = calm) => {
    let prev = null;
    const changes = [];
    for (const v of values) {
      const r = moodOf({ ...base, [key]: v }, prev);
      if (prev && r.mood !== prev.mood) changes.push([v, prev.mood, r.mood]);
      prev = r;
    }
    return changes;
  };
  const sweep = (from, to, step) => {
    const out = [];
    for (let v = from; step > 0 ? v <= to : v >= to; v += step) out.push(v);
    return out;
  };
  const jitter = (centre, amp, n) => Array.from({ length: n }, (_, i) => centre + (i % 2 === 0 ? amp : -amp));
  // Вверх и вниз: входим на пороге, выходим на 3 пункта дальше.
  let ch = run('hunger', [...sweep(45 * P, 55 * P, P / 4), ...sweep(55 * P, 45 * P, -P / 4)]);
  ok(ch.length === 2 && ch[0][0] === 50 * P + P / 4 && ch[1][0] === 47 * P, `голод вверх-вниз: вход выше 50 %, выход на 47 % (${JSON.stringify(ch)})`);
  ch = run('energy', [...sweep(55 * P, 45 * P, -P / 4), ...sweep(45 * P, 55 * P, P / 4)]);
  ok(ch.length === 2 && ch[0][0] === 50 * P - P / 4 && ch[1][0] === 53 * P, `силы вниз-вверх: вход ниже 50 %, выход на 53 % (${JSON.stringify(ch)})`);
  ch = run('thirst', [...sweep(75 * P, 85 * P, P / 4), ...sweep(85 * P, 75 * P, -P / 4)], { ...calm, need: 'thirst' });
  ok(ch.length === 2 && ch[0][0] === 80 * P && ch[1][0] === 77 * P - P / 4, `критическая жажда: вход на 80 %, выход ниже 77 % (${JSON.stringify(ch)})`);
  ch = run('health', [...sweep(35 * P, 25 * P, -P / 4), ...sweep(25 * P, 35 * P, P / 4)]);
  ok(ch.length === 2 && ch[0][0] === 30 * P - P / 4 && ch[1][0] === 33 * P, `здоровье: вход ниже 30 %, выход на 33 % (${JSON.stringify(ch)})`);
  // Дрожание ±1 пункт у каждого порога: не больше одной смены.
  for (const [key, centre, base] of [
    ['hunger', 50 * P, calm],
    ['thirst', 50 * P, calm],
    ['energy', 50 * P, calm],
    ['hunger', 80 * P, calm],
    ['thirst', 80 * P, calm],
    ['energy', 20 * P, calm],
    ['health', 30 * P, calm],
    ['hunger', 30 * P, { ...calm, thirst: 10 * P, energy: 90 * P }],
    ['energy', 70 * P, { ...calm, thirst: 10 * P, hunger: 10 * P }],
  ]) {
    const n = run(key, jitter(centre, P, 400), base).length;
    ok(n <= 1, `дрожание ${key} у ${centre / P} %: смен настроения ${n}, должно быть не больше одной`);
  }
  // «Доволен после еды» держится, пока голод не подрос на 3 пункта, и не мигает от самого действия.
  {
    let prev = null;
    const seen = [];
    let hunger = 45 * P;
    for (let t = 0; t < 300; t++) {
      const action = t === 10 ? 'eat' : t % 2 === 0 ? 'move' : 'idle';
      if (t === 10) hunger -= 5 * P;
      else hunger += 260;
      prev = moodOf({ ...calm, hunger, action }, prev);
      if (seen[seen.length - 1]?.[1] !== prev.mood) seen.push([t, prev.mood]);
    }
    ok(same(seen.map((s) => s[1]), ['calm', 'content', 'calm']), `после еды: спокоен → доволен → спокоен (${JSON.stringify(seen)})`);
    const held = (seen[2]?.[0] ?? 0) - 10;
    ok(held >= 110 && held <= 120, `«доволен» держался ${held} тактов: пока голод не подрос на 3 пункта`);
  }
  // Еда засчитывается, только если голод убавился: попытка есть без еды (голод растёт) — не «доволен».
  {
    let prev = null;
    let hunger = 45 * P;
    const moods = new Set();
    for (let t = 0; t < 300; t++) {
      hunger += 260;
      prev = moodOf({ ...calm, hunger, action: 'eat' }, prev);
      moods.add(prev.mood);
    }
    ok(!moods.has('content'), `ест, а голод растёт: не «доволен» (${JSON.stringify([...moods])})`);
  }
  // Долгая еда: запись о еде не обновляется в кадры, когда голод не убавился, и «доволен» уходит в срок.
  {
    let prev = null;
    let hunger = 45 * P;
    const seen = [];
    for (let t = 0; t < 300; t++) {
      // Сначала голод убавляется (ест), потом агент «ест» дальше, а голод растёт.
      hunger += t < 5 ? -P : 260;
      prev = moodOf({ ...calm, hunger, action: t < 200 ? 'eat' : 'idle' }, prev);
      if (seen[seen.length - 1]?.[1] !== prev.mood) seen.push([t, prev.mood]);
    }
    const end = seen.find((s) => s[0] > 5 && s[1] !== 'content');
    ok(seen[1]?.[1] === 'content' && end !== undefined && end[0] <= 125, `после еды «доволен» держится по прошлому уровню, а не до конца действия (${JSON.stringify(seen)})`);
  }
  // Спокойный агент на скорости 365×: две минуты ≈ 730 тактов, нужды растут ровно.
  {
    const book = new MoodBook();
    let hunger = 31 * P;
    let thirst = 35 * P;
    let energy = 69 * P;
    let last = null;
    let changes = 0;
    const crossings = [];
    for (let t = 0; t < 730; t++) {
      hunger += 260;
      thirst += 520;
      energy -= 420;
      book.update([{ id: 1, ...calm, hunger, thirst, energy, action: t % 3 === 0 ? 'move' : 'idle' }]);
      const mood = book.of(1).mood;
      if (last !== null && mood !== last) {
        changes++;
        crossings.push([t, last, mood]);
      }
      last = mood;
    }
    // За это время порог проходит только жажда (50 %, тревога), и смена ровно одна — в этот самый такт.
    const expected = Math.floor((50 * P - 35 * P) / 520);
    ok(changes === 1 && crossings[0][2] === 'worry' && crossings[0][0] === expected, `спокойный агент за две минуты: смен ${changes} — только на пороге (${JSON.stringify(crossings)}, ждали такт ${expected})`);
  }

  // ---- 7. Часть 3: «плачет» и «заботится» ----
  {
    const baby = { ...calm, stage: 'infant', hunger: 20 * P, thirst: 20 * P, energy: 80 * P };
    ok(moodOf({ ...baby, hunger: 50 * P + 1 }).mood === 'cry' && moodOf({ ...baby, hunger: 50 * P }).mood !== 'cry', 'младенец плачет с голода выше 50 % (как его плач в мире)');
    ok(moodOf({ ...baby, thirst: 62 * P }).reason === 'плачет: хочет пить, жажда 62\u00a0%', 'причина плача с числом');
    ok(moodOf({ ...baby, need: 'cold' }).mood === 'cry', 'младенцу холодно — плачет');
    ok(moodOf({ ...baby, stage: 'child', hunger: 62 * P }).mood === 'worry', 'ребёнок старше 3 лет не плачет, а тревожится');
    ok(moodOf({ ...baby, asleep: true, hunger: 90 * P }).mood === 'sleep', 'спящий младенец — спит');
    ok(moodOf({ ...baby, hunger: 90 * P }).mood === 'cry', 'голодный до 80 % младенец плачет, а не «страдает»');
    let ch = run('hunger', [...sweep(45 * P, 55 * P, P / 4), ...sweep(55 * P, 45 * P, -P / 4)], baby);
    ok(ch.length === 2 && ch[0][2] === 'cry' && ch[0][0] === 50 * P + P / 4 && ch[1][0] === 47 * P, `плач: вход выше 50 %, выход на 47 % (${JSON.stringify(ch)})`);
    ok(run('hunger', jitter(50 * P, P, 400), baby).length <= 1, 'плач не мигает у порога');
    // Забота: несёт ребёнка — сразу; после кормления держится, пока свой голод не подрос на 3 пункта.
    ok(moodOf({ ...calm, carrying: 7 }).reason === 'заботится: несёт на руках A7', 'причина «заботится: несёт на руках A7»');
    ok(moodOf({ ...calm, carrying: 7, hunger: 62 * P }).mood === 'worry', 'голодный, хоть и с ребёнком на руках, — тревожится');
    ok(moodOf({ ...calm, carrying: 7, energy: 40 * P }).mood === 'care', 'с ребёнком на руках усталый — заботится');
    let prev = null;
    const seen = [];
    let hunger = 40 * P;
    for (let t = 0; t < 300; t++) {
      const action = t === 10 ? 'nurse' : 'idle';
      hunger += 260;
      prev = moodOf({ ...calm, hunger, action }, prev);
      if (seen[seen.length - 1]?.[1] !== prev.mood) seen.push([t, prev.mood]);
    }
    ok(same(seen.map((x) => x[1]), ['calm', 'care', 'calm']), `после кормления: спокоен → заботится → спокоен (${JSON.stringify(seen)})`);
    const held = (seen[2]?.[0] ?? 0) - 10;
    ok(held >= 110 && held <= 120, `«заботится» после кормления держался ${held} тактов: пока голод не подрос на 3 пункта`);
    // Здоровье — доля от наибольшего для тела: здоровый младенец не «страдает».
    ok(moodOf({ ...calm, health: 200000, health_max: 200000 }).mood === 'calm', 'здоровый младенец (здоровье 200 000 из 200 000) спокоен');
    ok(moodOf({ ...calm, health: 50000, health_max: 200000 }).mood === 'suffer', 'здоровье 25 % от наибольшего для тела — страдает');
  }

  // ---- 7. Часть 3: облик от родителей, пол, рост ----
  {
    ok(bodyOf(200) === 'baby' && bodyOf(299) === 'baby' && bodyOf(300) === 'toddler' && bodyOf(440) === 'child' && bodyOf(720) === 'youth' && bodyOf(950) === 'adult' && bodyOf(undefined) === 'adult', 'рост по размеру тела: свёрток, малыш, ребёнок, подросток, взрослый');
    let between = 0;
    let fromParent = 0;
    let mothers = 0;
    for (let i = 0; i < 400; i++) {
      const mother = lookOf({ id: 1 + (i % 37), sex: 'female' });
      const father = lookOf({ id: 40 + ((i * 7) % 53), sex: 'male' });
      const id = 100 + i;
      const kid = lookOf({ id, mother, father, sex: i % 2 ? 'female' : 'male' });
      const lo = Math.min(mother.skin, father.skin);
      const hi = Math.max(mother.skin, father.skin);
      if (kid.skin >= lo && kid.skin <= hi && Math.abs(2 * kid.skin - (mother.skin + father.skin)) <= 1) between++;
      if (kid.hairColour === mother.hairColour || kid.hairColour === father.hairColour) fromParent++;
      if (kid.hairColour === mother.hairColour && mother.hairColour !== father.hairColour) mothers++;
      ok(same(kid, lookOf({ id, mother, father, sex: i % 2 ? 'female' : 'male' })), `облик ребёнка ${id} не меняется от вызова к вызову`);
    }
    ok(between === 400, `кожа ребёнка — между кожей матери и отца (${between} из 400)`);
    ok(fromParent === 400, `цвет волос ребёнка — от матери или отца (${fromParent} из 400)`);
    ok(mothers > 100 && mothers < 300, `цвет волос бывает и от матери, и от отца (от матери ${mothers} из 400)`);
    ok(same(inheritOf(5, null, null), null), 'у первых агентов мира облик — по своему номеру');
    const solo = lookOf({ id: 77, sex: 'female' });
    ok(lookOf({ id: 300, mother: solo }).skin === solo.skin, 'известна одна мать — кожа от неё');
    // Братья и сёстры похожи кожей и волосами, но различаются причёской, одеждой и её цветом.
    const m0 = lookOf({ id: 3, sex: 'female' });
    const f0 = lookOf({ id: 8, sex: 'male' });
    const dist = (a, b) => a.reduce((n, v, i) => n + (v === b[i] ? 0 : 1), 0);
    let minSib = 99;
    for (let a = 200; a < 230; a++) {
      for (let b = a + 1; b < 230; b++) {
        const sa = lookOf({ id: a, mother: m0, father: f0, sex: a % 3 ? 'female' : 'male' });
        const sb = lookOf({ id: b, mother: m0, father: f0, sex: b % 3 ? 'female' : 'male' });
        minSib = Math.min(minSib, dist(lookFeatures(sa), lookFeatures(sb)));
      }
    }
    ok(minSib >= 1, `любые двое из 30 детей одной пары различаются хотя бы одной чертой (самые похожие — ${minSib})`);
    console.log(`  дети одной пары: самые похожие различаются ${minSib} ${minSib === 1 ? "чертой" : "чертами"}`);
    // Пол: причёска из своего набора, одежда у женщин до колен, у мужчин выше; картинки различаются.
    for (let id = 1; id <= 200; id++) {
      ok(FEMALE_STYLES.includes(lookOf({ id, sex: 'female' }).hairStyle), `причёска женщины A${id} — из женского набора`);
      ok(MALE_STYLES.includes(lookOf({ id, sex: 'male' }).hairStyle), `причёска мужчины A${id} — из мужского набора`);
    }
    const used = (sex, set) => new Set(Array.from({ length: 60 }, (_, i) => lookOf({ id: i + 1, sex }).hairStyle)).size === set.length;
    ok(used('female', FEMALE_STYLES) && used('male', MALE_STYLES), 'у женщин и у мужчин встречаются все причёски своего набора');
    for (const garment of ['tunic', 'wrap', 'robe']) {
      const f = composeFrame(lookOf({ id: 5, sex: 'female', garment, hairStyle: 'crop' }), 'fig_s_stand');
      const mm = composeFrame(lookOf({ id: 5, sex: 'male', garment, hairStyle: 'crop' }), 'fig_s_stand');
      ok(Buffer.compare(Buffer.from(f.rgba), Buffer.from(mm.rgba)) !== 0, `одежда «${garment}»: у женщины и мужчины крой разный`);
    }
    // Рост: каждый следующий выше; у маленьких все кадры собираются, лицо — в самом рисунке.
    const tall = (body) => composeFrame(lookOf({ id: 6, sex: 'female', body }), 'fig_s_stand').h;
    ok(tall('toddler') < tall('child') && tall('child') < tall('youth') && tall('youth') <= tall('adult'), `рост растёт: ${['toddler', 'child', 'youth', 'adult'].map(tall).join(' < ')}`);
    ok(tall('toddler') * 2 <= tall('adult') + 2, 'малыш примерно вдвое ниже взрослого');
    const baby = lookOf({ id: 6, body: 'baby' });
    ok(composeFrame(baby, 'fig_lie').w < composeFrame(lookOf({ id: 6 }), 'fig_lie').w, 'младенец короче лежащего взрослого');
    for (const body of ['baby', 'toddler', 'child', 'youth']) {
      const look = lookOf({ id: 11, sex: 'male', body });
      for (const frame of FIGURE_FRAMES) {
        const r = composeFrame(look, frame, { mood: 'cry', bandage: true });
        ok(r.w > 0 && r.h > 0 && r.w <= 20 && r.h <= 24, `кадр ${frame} (${body}) собран и не больше взрослого: ${r.w}×${r.h}`);
      }
    }
    const cry = composeFigure(lookOf({ id: 6, body: 'toddler' }), 'fig_s_stand', { mood: 'cry' });
    const calmT = composeFigure(lookOf({ id: 6, body: 'toddler' }), 'fig_s_stand', { mood: 'calm' });
    ok(Buffer.compare(Buffer.from(cry.rgba), Buffer.from(calmT.rgba)) !== 0, 'у малыша плачущее лицо отличается от спокойного');
    for (const body of ['baby', 'toddler', 'child']) {
      const r = composePortrait(lookOf({ id: 6, body }), 'cry');
      ok(r.w === 32 && r.h === 32, `портрет (${body}) собирается`);
    }
    // У младенца на портрете — капюшон пелёнки: макушка одного цвета с пелёнкой, а не с волосами.
    const at = (r, x, y) => Array.from(r.rgba.slice((y * r.w + x) * 4, (y * r.w + x) * 4 + 3)).join(',');
    const babyP = composePortrait(lookOf({ id: 6, body: 'baby' }), 'calm');
    const toddlerP = composePortrait(lookOf({ id: 6, body: 'toddler' }), 'calm');
    ok(at(babyP, 15, 3) === at(babyP, 15, 27) && at(toddlerP, 15, 3) !== at(babyP, 15, 3), 'у младенца на портрете капюшон пелёнки, у малыша — волосы');
  }

  // ---- 4. Облики различаются ----
  const dist = (a, b) => a.reduce((n, v, i) => n + (v === b[i] ? 0 : 1), 0);
  for (const upto of [50, 150]) {
    let min = 99;
    let pair = null;
    for (let i = 1; i <= upto; i++) {
      for (let j = i + 1; j <= upto; j++) {
        const d = dist(lookFeatures(lookOf({ id: i })), lookFeatures(lookOf({ id: j })));
        if (d < min) {
          min = d;
          pair = [i, j];
        }
      }
    }
    ok(min >= 2, `первые ${upto} агентов: самые похожие A${pair?.[0]} и A${pair?.[1]} различаются ${min} чертами (нужно не меньше двух)`);
    console.log(`  первые ${upto}: самые похожие двое различаются ${min} чертами (A${pair?.[0]} и A${pair?.[1]})`);
  }
  // Разные облики дают разные картинки (а не только разные числа).
  {
    const seen = new Map();
    for (let id = 1; id <= 50; id++) {
      const r = composeFigure(lookOf({ id }), 'fig_s_stand', { mood: 'calm' });
      const key = Buffer.from(r.rgba).toString('base64');
      ok(!seen.has(key), `фигурки A${seen.get(key)} и A${id} нарисованы одинаково`);
      seen.set(key, id);
    }
    ok(new Set(Array.from({ length: 50 }, (_, i) => lookKey(lookOf({ id: i + 1 })))).size === 50, 'у первых 50 агентов 50 разных обликов');
  }

  // ---- 5. Число текстур ограничено ----
  // Кеш собранных фигурок (scene/sheets.ts) проверяется без браузера: вместо
  // PixiJS — три пустых класса с теми же именами.
  {
    const stub = join(dir, 'pixi-stub.mjs');
    await writeFile(
      stub,
      `export class BufferImageSource { constructor(o) { Object.assign(this, o); this.updates = 0; } update() { this.updates++; } }
export class Rectangle { constructor(x, y, width, height) { this.x = x; this.y = y; this.width = width; this.height = height; } }
export class Texture { constructor(o) { this.source = o.source; this.frame = o.frame; } }
Texture.EMPTY = new Texture({ source: null, frame: new Rectangle(0, 0, 0, 0) });
`,
    );
    const sheetsBundle = join(dir, 'sheets.mjs');
    await build({
      absWorkingDir: root,
      entryPoints: ['src/scene/sheets.ts'],
      outfile: sheetsBundle,
      bundle: true,
      format: 'esm',
      platform: 'node',
      target: 'node20',
      logLevel: 'warning',
      alias: { 'pixi.js': stub },
    });
    const { CharacterSheets } = await import(pathToFileURL(sheetsBundle).href);
    const sheets = new CharacterSheets();
    let pages = 0;
    let textures = 0;
    let empty = 0;
    let overlap = 0;
    /** Занятые прямоугольники страниц в текущем поколении кеша. */
    let taken = new Map();
    let generation = 0;
    // 4000 агентов, у каждого свой цвет одежды: все облики разные, кадры — все тринадцать.
    let early = 0;
    let stuck = 0;
    for (let id = 1; id <= 4000; id++) {
      const look = lookOf({ id, garmentColour: (id * 7919) & 0xffffff });
      for (const frame of FIGURE_FRAMES) {
        let t = sheets.frame(lookKey(look), look, {}, frame);
        if (!t) {
          // Места нет: кеш не начинается заново посреди кадра, а ждёт начала следующего.
          if (sheets.generation !== generation || !sheets.pending) early++;
          if (sheets.frame(lookKey(look), look, {}, frame)) stuck++;
          sheets.beginFrame();
          t = sheets.frame(lookKey(look), look, {}, frame);
        }
        if (sheets.generation !== generation) {
          generation = sheets.generation;
          taken = new Map();
        }
        if (!t || !t.source || t.frame.width <= 0) {
          empty++;
          continue;
        }
        const list = taken.get(t.source) ?? [];
        if (id <= 300) {
          for (const r of list) if (t.frame.x < r.x + r.width && r.x < t.frame.x + t.frame.width && t.frame.y < r.y + r.height && r.y < t.frame.y + t.frame.height) overlap++;
          list.push(t.frame);
          taken.set(t.source, list);
        }
        ok(t.frame.x >= 0 && t.frame.y >= 0 && t.frame.x + t.frame.width <= 512 && t.frame.y + t.frame.height <= 512, `кадр ${frame} агента ${id} лежит внутри страницы`);
      }
      pages = Math.max(pages, sheets.stats.pages);
      textures = Math.max(textures, sheets.stats.textures);
    }
    ok(empty === 0, `с начала нового кадра кеш фигурок всегда отдаёт рисунок (пустых ответов ${empty})`);
    ok(early === 0, `когда место кончилось, кеш ждёт начала следующего кадра, а не стирает страницы посреди этого (${early})`);
    ok(stuck === 0, `пока кеш ждёт, новых рисунков он не отдаёт (${stuck})`);
    ok(overlap === 0, `рисунки на странице не накладываются друг на друга (наложений ${overlap})`);
    ok(pages <= 8, `страниц с фигурками не больше восьми (было ${pages})`);
    ok(sheets.generation > 0, 'когда место кончается, кеш начинается заново');
    ok(textures < 4000 * FIGURE_FRAMES.length, `рисунков в кеше не больше, чем помещается на страницах (было ${textures})`);
    const again = lookOf({ id: 1 });
    ok(sheets.frame(lookKey(again), again, {}, 'fig_s_stand') === sheets.frame(lookKey(again), again, {}, 'fig_s_stand'), 'один и тот же кадр берётся из кеша, а не собирается заново');
    console.log(`  кеш фигурок: самое большее ${textures} рисунков на ${pages} страницах 512×512, сбросов ${sheets.generation}`);
  }

  // ---- 6. Таблица в README та же, что в коде ----
  // Слова о лицах должны совпадать со страницей: строка README на каждое
  // нарисованное настроение, в том же порядке, с теми же «когда» и «как видно».
  {
    const plain = (t) => t.replace(/\u00a0/g, ' ').trim();
    const readme = await readFile(join(root, '..', 'README.md'), 'utf8');
    const at = readme.indexOf('### Что выражают лица');
    ok(at >= 0, 'в README есть раздел «Что выражают лица»');
    const section = readme.slice(Math.max(0, at) + 4);
    const end = section.search(/\n#{1,6} /);
    const rows = (end < 0 ? section : section.slice(0, end))
      .split('\n')
      .filter((line) => line.startsWith('| ') && !line.startsWith('| ---') && !line.startsWith('| Выражение'))
      .map((line) => line.split('|').slice(1, 4).map(plain));
    const drawn = MOODS.filter((r) => r.drawn);
    ok(rows.length === drawn.length, `в таблице README столько же строк, сколько нарисованных настроений (${rows.length} и ${drawn.length})`);
    drawn.forEach((r, i) => {
      const row = rows[i] ?? [];
      ok(row[0] === r.label, `строка ${i + 1} README — «${r.label}» (там «${row[0]}»)`);
      ok(row[1] === plain(r.cause), `README, «${r.label}»: когда — «${plain(r.cause)}» (там «${row[1]}»)`);
      ok(row[2] === plain(r.face), `README, «${r.label}»: как видно — «${plain(r.face)}» (там «${row[2]}»)`);
    });
    for (const r of MOODS) ok(!/\d %/.test(r.cause), `перед знаком процента неразрывный пробел: «${r.label}»`);
  }
} finally {
  await rm(dir, { recursive: true, force: true });
}

console.log(failed === 0 ? `Персонажи: все проверки прошли (${passed}).` : `Персонажи: не прошло ${failed} из ${passed + failed}.`);
process.exit(failed === 0 ? 0 : 1);
