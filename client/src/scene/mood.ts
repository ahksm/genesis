// Настроение агента: что написано у него на лице и почему.
//
// Ничего случайного: `moodOf` смотрит только на настоящее состояние агента из
// кадра (голод, жажда, силы, здоровье, самая острая нужда, отметки «болен» и
// «ранен», сон, действие) и выбирает ОДНО настроение по твёрдому порядку —
// сверху вниз по таблице `MOODS`. Пороги те же, что у страницы и у мира:
// критическая нужда — от 80 %, здоровье на исходе — ниже 30 %, нужда
// «заметна» — выше 50 % (с этого порога сервер присылает её в поле `need`).
//
// Чтобы лицо не мигало, когда число качается у порога, у каждого порога есть
// запас: войти в настроение можно на пороге, а выйти — только отойдя от него
// на `HOLD` (3 процентных пункта). Для этого `moodOf` получает прошлый ответ.
// Таймеров и случайных чисел нет: лицо меняется только тогда, когда состояние
// переходит порог.
//
// Часть 3 добавила «заботится» (несёт ребёнка на руках или кормит его) и
// «плачет» (младенец до 3 лет, которому голодно, хочется пить или холодно —
// так же, как его плач слышат в мире). Страх (часть 4) — место в таблице без
// рисунка: `moodOf` его не возвращает.

import { MARK_INJURED, MARK_SICK } from '../api';
import { formatPercent, NO_BREAK } from '../format';

export type Mood = 'sleep' | 'suffer' | 'pain' | 'sick' | 'cold' | 'hot' | 'worry' | 'tired' | 'content' | 'calm' | 'fear' | 'care' | 'cry';

/** Критическая нужда: от 80 % (как `critical_level` в ядре мира и фильтр списка). */
export const CRITICAL = 800000;
/** Здоровье на исходе: ниже 30 % (как красное кольцо на карте). */
export const LOW_HEALTH = 300000;
/** Нужда заметна: выше 50 % (с этого порога она приходит в поле `need` кадра). */
export const PRESSING = 500000;
/** «Все нужды низкие»: голод и жажда ниже 30 %, сил больше 70 %. */
export const EASY = 300000;
/** Запас у порога, чтобы лицо не мигало: 3 процентных пункта. */
export const HOLD = 30000;
const FULL = 1000000;

/** Что `moodOf` знает об агенте. Числа — 0..1 000 000; в повторе их нет (null). */
export interface MoodInput {
  asleep: boolean;
  action?: string | null;
  hunger?: number | null;
  thirst?: number | null;
  energy?: number | null;
  health?: number | null;
  /** Наибольшее здоровье тела (у ребёнка меньше): здоровье считается долей от него. */
  health_max?: number | null;
  need?: string | null;
  marks?: number;
  /** Возраст жизни (`infant` — до 3 лет: такой ребёнок плачет). */
  stage?: string | null;
  /** Кого агент несёт на руках. */
  carrying?: number | null;
}

/** Что запомнено с прошлого раза (нужно только для запаса у порогов). */
export interface MoodMemory {
  mood: Mood;
  /** Последняя еда или питьё: что это было и какой после этого стала нужда. */
  meal: { kind: 'eat' | 'drink'; level: number } | null;
  /** Последнее кормление ребёнка: каким был свой голод (забота держится, пока он не подрос на HOLD). */
  nursed?: number | null;
  /** Голод и жажда в прошлый раз: еда и питьё засчитываются, только если нужда с тех пор убавилась. */
  levels?: { hunger: number | null; thirst: number | null };
}

export interface MoodResult extends MoodMemory {
  /** Слово настроения: «устал». */
  label: string;
  /** Пояснение с числом: «силы 14 %». */
  why: string;
  /** Одной фразой: «устал: силы 14 %», «болит рана», «мёрзнет». */
  reason: string;
}

/** Строка таблицы настроений: порядок строк — это порядок выбора. */
export interface MoodRow {
  mood: Mood;
  label: string;
  /** От чего бывает — для таблицы «Что выражают лица». */
  cause: string;
  /** Как это видно на лице и фигурке. */
  face: string;
  /** Нарисовано ли уже (страх — место на будущее). */
  drawn: boolean;
}

/** Неразрывный пробел перед знаком процента: число и «%» не разъезжаются по строкам. */
const units = (text: string): string => text.replace(/(\d) %/g, `$1${NO_BREAK}%`);

const ROWS: readonly MoodRow[] = [
  { mood: 'sleep', label: 'asleep', cause: 'the agent is asleep', face: 'eyes closed, lying down', drawn: true },
  {
    mood: 'cry',
    label: 'crying',
    cause: 'a child under 3 with hunger or thirst above 50 % or cold (adults nearby hear the crying)',
    face: 'eyes squeezed shut, mouth wide open, tears on both sides',
    drawn: true,
  },
  {
    mood: 'suffer',
    label: 'distressed',
    cause: 'hunger or thirst ≥ 80 %, energy ≤ 20 % or health below 30 %',
    face: 'eyes shut, brows raised, a tear, mouth open',
    drawn: true,
  },
  { mood: 'pain', label: 'in pain', cause: 'an open wound', face: 'one eye shut, teeth clenched; a bandage on the head', drawn: true },
  { mood: 'sick', label: 'ill', cause: 'symptoms of a disease', face: 'shadows under the eyes, mouth twisted; pale, greenish skin', drawn: true },
  { mood: 'cold', label: 'cold', cause: 'the body has cooled: cold is the most pressing need', face: 'brows raised, blue lips; the figure shivers', drawn: true },
  { mood: 'hot', label: 'hot', cause: 'the body has overheated: heat is the most pressing need', face: 'eyelids low, mouth open, red cheeks; a drop of sweat', drawn: true },
  { mood: 'worry', label: 'uneasy', cause: 'hunger or thirst above 50 % but below 80 %', face: 'brows raised, corners of the mouth down', drawn: true },
  {
    mood: 'care',
    label: 'caring',
    cause: 'carries a child or has just fed one (until its own hunger has grown by 3 %)',
    face: 'eyes half closed, soft smile, blush',
    drawn: true,
  },
  { mood: 'tired', label: 'tired', cause: 'energy below 50 %', face: 'eyelids low, mouth straight; head down', drawn: true },
  {
    mood: 'content',
    label: 'content',
    cause: 'has just eaten or drunk, or hunger and thirst below 30 % with energy above 70 %',
    face: 'smile, blush',
    drawn: true,
  },
  { mood: 'calm', label: 'calm', cause: 'nothing pressing', face: 'eyes open, mouth straight', drawn: true },
  // Место на будущее: рисунка нет, `moodOf` его не возвращает.
  { mood: 'fear', label: 'afraid', cause: 'danger nearby (not modelled yet)', face: '', drawn: false },
];

export const MOODS: readonly MoodRow[] = ROWS.map((r) => ({ ...r, cause: units(r.cause) }));

const ROW = new Map<Mood, MoodRow>(MOODS.map((r) => [r.mood, r]));

export function moodLabel(mood: Mood): string {
  return ROW.get(mood)?.label ?? mood;
}

/** Настроения, у которых есть своё лицо (в порядке выбора). */
export const DRAWN_MOODS: readonly Mood[] = MOODS.filter((r) => r.drawn).map((r) => r.mood);

function result(mood: Mood, why: string, meal: MoodMemory['meal'], reason?: string, nursed: number | null = null): MoodResult {
  const label = moodLabel(mood);
  return { mood, label, why, reason: reason ?? (why ? `${label}: ${why}` : label), meal, nursed };
}

/** Здоровье долей от наибольшего для этого тела (у ребёнка оно меньше), 0..1 000 000. */
function healthShare(health: number | null, max: number | null | undefined): number | null {
  if (health === null) return null;
  const m = max && max > 0 ? max : FULL;
  return Math.min(FULL, Math.round((health * FULL) / m));
}

/**
 * Настроение агента сейчас. `prev` — прошлый ответ для того же агента (или
 * ничего): от него зависит только то, с какой стороны порога мы стоим.
 */
export function moodOf(a: MoodInput, prev?: MoodMemory | null): MoodResult {
  const r = pickMood(a, prev);
  r.levels = { hunger: a.hunger ?? null, thirst: a.thirst ?? null };
  return r;
}

function pickMood(a: MoodInput, prev?: MoodMemory | null): MoodResult {
  const was = prev?.mood ?? null;
  const hunger = a.hunger ?? null;
  const thirst = a.thirst ?? null;
  const energy = a.energy ?? null;
  const health = healthShare(a.health ?? null, a.health_max);
  const marks = a.marks ?? 0;
  const pct = formatPercent;
  /** Порог «не меньше»: вошли на пороге, держимся до порог − HOLD. */
  const over = (v: number | null, limit: number, held: boolean): boolean => v !== null && v >= (held ? limit - HOLD : limit);
  /** Порог «меньше»: вошли ниже порога, держимся до порог + HOLD. */
  const under = (v: number | null, limit: number, held: boolean): boolean => v !== null && v < (held ? limit + HOLD : limit);

  // Память о еде и питье: еда или питьё засчитываются, только если нужда с
  // прошлого раза убавилась (попытка без еды — не еда); «доволен» держится,
  // пока нужда не подросла на HOLD.
  const fell = (now: number | null, before: number | null | undefined): now is number =>
    now !== null && before !== null && before !== undefined && now < before;
  let meal = prev?.meal ?? null;
  if (a.action === 'eat' && fell(hunger, prev?.levels?.hunger)) meal = { kind: 'eat', level: hunger };
  else if (a.action === 'drink' && fell(thirst, prev?.levels?.thirst)) meal = { kind: 'drink', level: thirst };
  else if (meal) {
    const now = meal.kind === 'eat' ? hunger : thirst;
    if (now === null || now >= meal.level + HOLD) meal = null;
  }

  // Память о кормлении ребёнка: «заботится» держится, пока свой голод не подрос на HOLD.
  let nursed = prev?.nursed ?? null;
  if ((a.action === 'nurse' || a.action === 'feed') && hunger !== null) nursed = hunger;
  else if (nursed !== null && (hunger === null || hunger >= nursed + HOLD)) nursed = null;

  // 1. Спит.
  if (a.asleep) return result('sleep', energy === null ? '' : `energy ${pct(energy)}`, meal, undefined, nursed);

  // 2. Плачет: ребёнок до 3 лет, которому голодно, хочется пить или холодно
  // (тот же порог, что у плача в мире: выше 50 %).
  if (a.stage === 'infant') {
    const c = was === 'cry';
    const limit = c ? PRESSING - HOLD : PRESSING;
    if (thirst !== null && thirst > limit && thirst >= (hunger ?? 0)) return result('cry', `thirsty, thirst ${pct(thirst)}`, meal, undefined, nursed);
    if (hunger !== null && hunger > limit) return result('cry', `hungry, hunger ${pct(hunger)}`, meal, undefined, nursed);
    if (a.need === 'cold') return result('cry', 'cold', meal, undefined, nursed);
  }

  // 3. Страдает: критическая нужда или здоровье на исходе.
  const s = was === 'suffer';
  if (under(health, LOW_HEALTH, s)) return result('suffer', `health running out, ${pct(health ?? 0)}`, meal, undefined, nursed);
  if (over(thirst, CRITICAL, s)) return result('suffer', `critical thirst, ${pct(thirst ?? 0)}`, meal, undefined, nursed);
  if (over(hunger, CRITICAL, s)) return result('suffer', `critical hunger, ${pct(hunger ?? 0)}`, meal, undefined, nursed);
  if (energy !== null && energy <= (s ? FULL - CRITICAL + HOLD : FULL - CRITICAL)) return result('suffer', `almost no energy, ${pct(energy)}`, meal, undefined, nursed);

  // 4. Больно: открытая рана. 5. Болен: есть признаки болезни.
  if ((marks & MARK_INJURED) !== 0) return result('pain', 'wound hurts', meal, 'wound hurts', nursed);
  if ((marks & MARK_SICK) !== 0) return result('sick', 'symptoms of a disease', meal, 'ill', nursed);

  // 6. Мёрзнет. 7. Жарко. Уровня холода и жары в кадре нет — только сама нужда.
  if (a.need === 'cold') return result('cold', 'body has cooled', meal, 'cold', nursed);
  if (a.need === 'heat') return result('hot', 'body has overheated', meal, 'hot: overheated', nursed);

  // 8. Тревожится: голод или жажда заметны, но ещё не критические.
  const w = was === 'worry';
  const thirsty = thirst !== null && thirst > (w ? PRESSING - HOLD : PRESSING);
  const hungry = hunger !== null && hunger > (w ? PRESSING - HOLD : PRESSING);
  if (thirsty && (!hungry || (thirst ?? 0) >= (hunger ?? 0))) return result('worry', `thirsty, thirst ${pct(thirst ?? 0)}`, meal, undefined, nursed);
  if (hungry) return result('worry', `hungry, hunger ${pct(hunger ?? 0)}`, meal, undefined, nursed);

  // 9. Заботится: несёт ребёнка на руках или только что кормил его.
  if (a.carrying !== null && a.carrying !== undefined) return result('care', `carries A${a.carrying}`, meal, undefined, nursed);
  if (nursed !== null) {
    const why = a.action === 'nurse' ? 'breastfeeds a child' : a.action === 'feed' ? 'feeds a child' : 'after feeding a child';
    return result('care', why, meal, undefined, nursed);
  }

  // 10. Устал.
  if (under(energy, FULL - PRESSING, was === 'tired')) return result('tired', `energy ${pct(energy ?? 0)}`, meal, undefined, nursed);

  // 11. Доволен: только что поел или попил, либо все нужды низкие.
  if (meal) {
    return meal.kind === 'eat' ? result('content', `ate, hunger ${pct(hunger ?? 0)}`, meal, undefined, nursed) : result('content', `drank, thirst ${pct(thirst ?? 0)}`, meal, undefined, nursed);
  }
  const c = was === 'content';
  if (under(hunger, EASY, c) && under(thirst, EASY, c) && energy !== null && energy > (c ? FULL - EASY - HOLD : FULL - EASY)) {
    return result('content', `fed and rested (hunger ${pct(hunger ?? 0)}, thirst ${pct(thirst ?? 0)}, energy ${pct(energy)})`, meal, undefined, nursed);
  }

  // 12. Спокоен.
  return result('calm', 'nothing pressing', meal, undefined, nursed);
}

/**
 * Настроения всех агентов кадра. Хранит прошлые ответы (для запаса у порогов),
 * чтобы карта, список, карточка и подсказка показывали одно и то же лицо.
 */
export class MoodBook {
  private readonly map = new Map<number, MoodResult>();

  /** Новый кадр: пересчитать всех, забыть тех, кого больше нет. */
  update(agents: ReadonlyArray<MoodInput & { id: number }>): void {
    const seen = new Set<number>();
    for (const a of agents) {
      seen.add(a.id);
      this.map.set(a.id, moodOf(a, this.map.get(a.id)));
    }
    if (seen.size !== this.map.size) {
      for (const id of this.map.keys()) if (!seen.has(id)) this.map.delete(id);
    }
  }

  of(id: number): MoodResult | null {
    return this.map.get(id) ?? null;
  }

  clear(): void {
    this.map.clear();
  }
}

/** Общая книга настроений страницы. */
export const moods = new MoodBook();
