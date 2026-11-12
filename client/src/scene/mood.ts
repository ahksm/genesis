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
// Сюда же позже подключатся страх (часть 4) и забота (часть 3): места в
// таблице для них есть, рисунков пока нет, и `moodOf` их не возвращает.

import { MARK_INJURED, MARK_SICK } from '../api';
import { formatPercent, NO_BREAK } from '../format';

export type Mood = 'sleep' | 'suffer' | 'pain' | 'sick' | 'cold' | 'hot' | 'worry' | 'tired' | 'content' | 'calm' | 'fear' | 'care';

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
  need?: string | null;
  marks?: number;
}

/** Что запомнено с прошлого раза (нужно только для запаса у порогов). */
export interface MoodMemory {
  mood: Mood;
  /** Последняя еда или питьё: что это было и какой после этого стала нужда. */
  meal: { kind: 'eat' | 'drink'; level: number } | null;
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
  /** Нарисовано ли уже (страх и забота — места на будущее). */
  drawn: boolean;
}

/** Неразрывный пробел перед знаком процента: число и «%» не разъезжаются по строкам. */
const units = (text: string): string => text.replace(/(\d) %/g, `$1${NO_BREAK}%`);

const ROWS: readonly MoodRow[] = [
  { mood: 'sleep', label: 'спит', cause: 'агент спит', face: 'глаза закрыты, лежит', drawn: true },
  {
    mood: 'suffer',
    label: 'страдает',
    cause: 'голод или жажда от 80 %, силы не выше 20 % или здоровье ниже 30 %',
    face: 'глаза зажмурены, брови домиком, слеза, рот открыт',
    drawn: true,
  },
  { mood: 'pain', label: 'больно', cause: 'открытая рана', face: 'один глаз зажмурен, зубы сжаты; на голове повязка', drawn: true },
  { mood: 'sick', label: 'болен', cause: 'есть признаки болезни', face: 'под глазами тени, рот кривится; кожа бледная, с зеленцой', drawn: true },
  { mood: 'cold', label: 'мёрзнет', cause: 'тело остыло: самая острая нужда — холод', face: 'брови домиком, губы синие; фигурка дрожит', drawn: true },
  { mood: 'hot', label: 'жарко', cause: 'тело перегрелось: самая острая нужда — жара', face: 'веки опущены, рот открыт, щёки красные; капля пота', drawn: true },
  { mood: 'worry', label: 'тревожится', cause: 'голод или жажда выше 50 %, но ещё не 80 %', face: 'брови домиком, рот уголками вниз', drawn: true },
  { mood: 'tired', label: 'устал', cause: 'сил меньше 50 %', face: 'веки опущены, рот прямой; голова опущена', drawn: true },
  {
    mood: 'content',
    label: 'доволен',
    cause: 'только что поел или попил, либо голод и жажда ниже 30 %, а сил больше 70 %',
    face: 'улыбка, румянец',
    drawn: true,
  },
  { mood: 'calm', label: 'спокоен', cause: 'ничего срочного', face: 'глаза открыты, рот прямой', drawn: true },
  // Места на будущее: рисунков нет, `moodOf` их не возвращает.
  { mood: 'fear', label: 'боится', cause: 'опасность рядом (появится в части 4)', face: '', drawn: false },
  { mood: 'care', label: 'заботится', cause: 'ухаживает за ребёнком (появится в части 3)', face: '', drawn: false },
];

export const MOODS: readonly MoodRow[] = ROWS.map((r) => ({ ...r, cause: units(r.cause) }));

const ROW = new Map<Mood, MoodRow>(MOODS.map((r) => [r.mood, r]));

export function moodLabel(mood: Mood): string {
  return ROW.get(mood)?.label ?? mood;
}

/** Настроения, у которых есть своё лицо (в порядке выбора). */
export const DRAWN_MOODS: readonly Mood[] = MOODS.filter((r) => r.drawn).map((r) => r.mood);

function result(mood: Mood, why: string, meal: MoodMemory['meal'], reason?: string): MoodResult {
  const label = moodLabel(mood);
  return { mood, label, why, reason: reason ?? (why ? `${label}: ${why}` : label), meal };
}

/**
 * Настроение агента сейчас. `prev` — прошлый ответ для того же агента (или
 * ничего): от него зависит только то, с какой стороны порога мы стоим.
 */
export function moodOf(a: MoodInput, prev?: MoodMemory | null): MoodResult {
  const was = prev?.mood ?? null;
  const hunger = a.hunger ?? null;
  const thirst = a.thirst ?? null;
  const energy = a.energy ?? null;
  const health = a.health ?? null;
  const marks = a.marks ?? 0;
  const pct = formatPercent;
  /** Порог «не меньше»: вошли на пороге, держимся до порог − HOLD. */
  const over = (v: number | null, limit: number, held: boolean): boolean => v !== null && v >= (held ? limit - HOLD : limit);
  /** Порог «меньше»: вошли ниже порога, держимся до порог + HOLD. */
  const under = (v: number | null, limit: number, held: boolean): boolean => v !== null && v < (held ? limit + HOLD : limit);

  // Память о еде и питье: «доволен» держится, пока нужда не подросла на HOLD.
  let meal = prev?.meal ?? null;
  if (a.action === 'eat' && hunger !== null) meal = { kind: 'eat', level: hunger };
  else if (a.action === 'drink' && thirst !== null) meal = { kind: 'drink', level: thirst };
  else if (meal) {
    const now = meal.kind === 'eat' ? hunger : thirst;
    if (now === null || now >= meal.level + HOLD) meal = null;
  }

  // 1. Спит.
  if (a.asleep) return result('sleep', energy === null ? '' : `силы ${pct(energy)}`, meal);

  // 2. Страдает: критическая нужда или здоровье на исходе.
  const s = was === 'suffer';
  if (under(health, LOW_HEALTH, s)) return result('suffer', `здоровье на исходе, ${pct(health ?? 0)}`, meal);
  if (over(thirst, CRITICAL, s)) return result('suffer', `критическая жажда, ${pct(thirst ?? 0)}`, meal);
  if (over(hunger, CRITICAL, s)) return result('suffer', `критический голод, ${pct(hunger ?? 0)}`, meal);
  if (energy !== null && energy <= (s ? FULL - CRITICAL + HOLD : FULL - CRITICAL)) return result('suffer', `сил почти нет, ${pct(energy)}`, meal);

  // 3. Больно: открытая рана. 4. Болен: есть признаки болезни.
  if ((marks & MARK_INJURED) !== 0) return result('pain', 'болит рана', meal, 'болит рана');
  if ((marks & MARK_SICK) !== 0) return result('sick', 'есть признаки болезни', meal, 'болен');

  // 5. Мёрзнет. 6. Жарко. Уровня холода и жары в кадре нет — только сама нужда.
  if (a.need === 'cold') return result('cold', 'тело остыло', meal, 'мёрзнет');
  if (a.need === 'heat') return result('hot', 'тело перегрелось', meal, 'жарко: перегрелся');

  // 7. Тревожится: голод или жажда заметны, но ещё не критические.
  const w = was === 'worry';
  const thirsty = thirst !== null && thirst > (w ? PRESSING - HOLD : PRESSING);
  const hungry = hunger !== null && hunger > (w ? PRESSING - HOLD : PRESSING);
  if (thirsty && (!hungry || (thirst ?? 0) >= (hunger ?? 0))) return result('worry', `хочет пить, жажда ${pct(thirst ?? 0)}`, meal);
  if (hungry) return result('worry', `хочет есть, голод ${pct(hunger ?? 0)}`, meal);

  // 8. Устал.
  if (under(energy, FULL - PRESSING, was === 'tired')) return result('tired', `силы ${pct(energy ?? 0)}`, meal);

  // 9. Доволен: только что поел или попил, либо все нужды низкие.
  if (meal) {
    return meal.kind === 'eat' ? result('content', `поел, голод ${pct(hunger ?? 0)}`, meal) : result('content', `попил, жажда ${pct(thirst ?? 0)}`, meal);
  }
  const c = was === 'content';
  if (under(hunger, EASY, c) && under(thirst, EASY, c) && energy !== null && energy > (c ? FULL - EASY - HOLD : FULL - EASY)) {
    return result('content', `сыт и полон сил (голод ${pct(hunger ?? 0)}, жажда ${pct(thirst ?? 0)}, силы ${pct(energy)})`, meal);
  }

  // 10. Спокоен.
  return result('calm', 'ничего срочного', meal);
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
