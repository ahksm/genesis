// Типы и запросы по договору docs/api-v1.md. Поля и адреса — ровно как там.

/** cold — тело остыло, heat — перегрелось. */
export type Need = 'hunger' | 'thirst' | 'energy' | 'cold' | 'heat';
/** rest — лежит, не засыпая; mate — выбирает пару, nurse — кормит грудью, feed — даёт ребёнку еду, carry и put_down — берёт ребёнка на руки и опускает; pick и drop — берёт в руку кусок камня или дерева и бросает. */
export type AgentAction = 'idle' | 'move' | 'eat' | 'drink' | 'sleep' | 'rest' | 'mate' | 'nurse' | 'feed' | 'carry' | 'put_down' | 'pick' | 'drop' | 'strike' | 'cut' | 'break' | 'place';
export type SeasonId = 'spring' | 'summer' | 'autumn' | 'winter';
export type WeatherKind = 'clear' | 'cloudy' | 'rain' | 'storm' | 'snow' | 'fog' | 'heat';
/** fruiting — урожай за сезон, vegetative — отрастает, none — еды не даёт. */
export type PlantKind = 'fruiting' | 'vegetative' | 'none';
export type Feels = 'freezing' | 'cool' | 'comfortable' | 'hot' | 'overheating';
export type DeathCause =
  | 'starvation'
  | 'dehydration'
  | 'exhaustion'
  | 'hypothermia'
  | 'heatstroke'
  | 'illness'
  | 'old_age'
  | 'injury'
  | 'childbirth';
/** infection — заразная болезнь, poisoning — отравление едой, wound_infection — воспаление раны. */
export type DiseaseKind = 'infection' | 'poisoning' | 'wound_infection';
/** Как заражаются: от больного рядом, от стоячей воды, едой, через рану, сам (не от другого агента), по команде оператора. */
export type Transmission = 'contact' | 'water' | 'food' | 'wound' | 'environment' | 'operator';
export type LifeStageId = 'infant' | 'child' | 'adolescent' | 'adult' | 'elder';
export type Sex = 'female' | 'male';

/** Машинное имя и слово по-русски: погода, время года. */
export interface Kind {
  id: string;
  name: string;
}

export interface Month {
  /** «апрель» */
  name: string;
  /** «апреля» — как в дате. */
  genitive: string;
  days: number;
  season: SeasonId;
}

export interface Season {
  id: SeasonId;
  name: string;
  /** Месяцы 1–12. */
  months: number[];
}

export interface Calendar {
  /** Дата и час такта 0; calendar_day — дней с 1 января 1-го года. */
  start: { calendar_day: number; hour: number; text: string };
  days_per_year: number;
  /** 12 месяцев с января. */
  months: Month[];
  seasons: Season[];
}

export interface Climate {
  id: string;
  name: string;
  /** Бывает ли мороз: лёд на мелкой воде, снег на земле. */
  freezes: boolean;
  /** Средняя температура в середине каждого месяца с января, десятые °C. */
  monthly_mean: number[];
  /** Размах суточного хода в ясный день, ±десятые °C. */
  diurnal_swing: number;
}

export interface Plant {
  /** Номер вида в квадратах карты и в массивах еды /v1/stats. */
  index: number;
  id: string;
  name: string;
  kind: PlantKind | string;
  /** Сколько голода и жажды снимает единица еды (шкала 1 000 000). */
  hunger_relief: number;
  thirst_relief: number;
  /** Насколько прохладнее в тени на ярком солнце, десятые °C. */
  shade: number;
}

/** Болезнь каталога; index — номер в массивах болезней /v1/stats. */
export interface Disease {
  index: number;
  id: string;
  name: string;
  kind: DiseaseKind | string;
  /** Передаётся от агента к агенту. */
  contagious: boolean;
  via: Array<Transmission | string>;
  /** Номера видов растений, от которых бывает эта болезнь. */
  food: number[];
  /** Сколько дней длится, от и до; [0, 0] — пока не заживёт рана. */
  sick_days: [number, number];
  /** Дней иммунитета после выздоровления, от и до; [0, 0] — нет. */
  immunity_days: [number, number];
}

/** Возраст жизни: с какого полного года начинается. */
export interface LifeStage {
  id: LifeStageId | string;
  name: string;
  from_years: number;
}

/** Как считать воздух в клетке: weather.air − max(высота, 0) × lapse_per_km / 10 000 (целая часть). */
export interface TemperatureRules {
  lapse_per_km: number;
  comfort_low: number;
  comfort_high: number;
  shade_light: number;
  shade_air: number;
}

/** Пороги воды, дм. */
export interface WaterRules {
  wade_depth: number;
  freeze_depth: number;
  stagnant_depth: number;
  stagnant_temp: number;
}

import { ERR_UNDISCOVERED, chunkUrl, coarseUrl, discoveredUrl, liveUrl, parseChunk, parseCoarse, parseLive, type DiscoveredAnswer, type FrameMap, type MapInfo } from './mapapi';

export interface WorldInfo {
  /** Случайный номер этого запуска программы (не ключ доступа). */
  instance: string;
  name: string;
  seed: number;
  salt: number;
  /** Земля без края: размеры участка и квадрата, старт, право смотреть неоткрытое (см. mapapi.ts). */
  map: MapInfo;
  rules_version: number;
  brain: { name: string; version: number };
  created_by: string;
  ticks_per_hour: number;
  ticks_per_day: number;
  track_ticks: number;
  /** Профиль публикации мира: что в этом мире разрешено. */
  profile: { id: string; class: 'personal' | 'research' | 'public' | string; version: number };
  /** Хеш паспорта мира (/v1/manifest), 64 шестнадцатеричных знака. */
  manifest_hash: string;
  calendar: Calendar;
  climate: Climate;
  /** Виды растений по порядку номеров. */
  plants: Plant[];
  /** Болезни по порядку номеров. */
  diseases: Disease[];
  /** Возрасты жизни, младшие первыми. */
  life_stages: LifeStage[];
  weather_kinds: Kind[];
  temperature: TemperatureRules;
  water: WaterRules;
  /** Сколько дней самое большее в одном ответе /v1/stats. */
  stats_max_days: number;
}

export interface WorldTime {
  year: number;
  day: number;
  hour: number;
  minute: number;
}

/** Дата кадра по календарю. */
export interface FrameDate {
  year: number;
  /** 1–12 */
  month: number;
  day: number;
  hour: number;
  minute: number;
  /** От 1. */
  day_of_year: number;
  /** Дней с 1 января 1-го года, как day в /v1/stats. */
  calendar_day: number;
  season: SeasonId;
  season_text: string;
  /** «12 апреля, 1-й год, 06:00» */
  text: string;
}

/** Погода сейчас. */
export interface Weather {
  kind: WeatherKind | string;
  text: string;
  /** Воздух на высоте 0, десятые °C. */
  air: number;
  /** 0 (тёмная ночь) – 1000 (полный день). */
  light: number;
  raining: boolean;
  snowing: boolean;
  storm: boolean;
}

/** Вода этого дня; version растёт, когда меняется вода в /v1/map/live. */
export interface WaterNow {
  /** На сколько дм уровень ниже самого влажного; 0 — котловины полны. */
  drop: number;
  frost: boolean;
  snow_cover: boolean;
  stagnant: boolean;
  version: number;
}

export interface Speed {
  requested: number;
  max: boolean;
  actual: number;
}

export interface FrameAgent {
  id: number;
  x: number;
  y: number;
  asleep: boolean;
  action: AgentAction | string;
  hunger: number;
  thirst: number;
  energy: number;
  health: number;
  /** Наибольшее здоровье тела сейчас: у ребёнка меньше по размеру тела, в старости ниже. */
  health_max: number;
  need: Need | null;
  /** Отметки здоровья: биты MARK_*; 0 — здоров. */
  marks: number;
  sex: Sex | string;
  stage: LifeStageId | string;
  /** Размер тела, ‰ взрослого: 200 у новорождённого … 1000. */
  size: number;
  /** Кто несёт его сейчас; кого несёт он. */
  carried_by: number | null;
  carrying: number | null;
  /** Беременна (наблюдатель знает с зачатия). */
  pregnant: boolean;
  /** У ребёнка младше 12 лет — мать (жива или нет), иначе null. */
  mother: number | null;
  /** Беременность видна со стороны (с дня `visible_day` набора данных): только тогда на карте отметка. */
  pregnancy_visible?: boolean;
  /** Возраст в полных днях. */
  age_days?: number;
  /** The rule of its brain that chose this tick's action (docs/decision-log.md), and that rule in English. */
  why?: string | null;
  why_text?: string | null;
}

/** Биты FrameAgent.marks. */
/** Болен: есть признаки болезни. */
export const MARK_SICK = 1;
/** Выглядит больным (тяжесть от 25 % или рана): это видят и другие агенты. */
export const MARK_LOOKS_ILL = 2;
/** Открытая рана. */
export const MARK_INJURED = 4;
/** Может заразить других сейчас (видит только наблюдатель). */
export const MARK_INFECTIOUS = 8;
/** Заражён, признаков ещё нет. */
export const MARK_INCUBATING = 16;

export interface Frame {
  /** Тот же номер запуска, что в WorldInfo: другой — программа перезапущена. */
  instance: string;
  tick: number;
  time: WorldTime;
  time_text: string;
  date: FrameDate;
  weather: Weather;
  water: WaterNow;
  paused: boolean;
  speed: Speed;
  alive: number;
  dead: number;
  agents: FrameAgent[];
  /** Карта открытий: version растёт с каждым новым блоком. */
  map: FrameMap;
  last_link: { segment: number; hash: string } | null;
}

export type EventKind =
  | 'spawned'
  | 'fell_asleep'
  | 'woke_up'
  | 'collapsed'
  | 'ate'
  | 'drank'
  | 'need_critical'
  | 'need_relieved'
  | 'died'
  | 'command_applied'
  | 'command_rejected'
  | 'infected'
  | 'fell_ill'
  | 'recovered'
  | 'injured'
  | 'wound_healed'
  | 'became_elder'
  | 'mated'
  | 'conceived'
  | 'pregnancy_noticed'
  | 'born'
  | 'miscarried'
  | 'weaned'
  | 'became_adult'
  /** Открыт новый квадрат местности (поля cx, cy; важность 0): в общем списке событий не показывается. */
  | 'chunk_discovered'
  | 'picked'
  | 'dropped'
  /** A piece was struck with another (importance 1 when a flake came off). */
  | 'struck'
  /** A piece was cut through; a stick was broken over the knee (importance 1). */
  | 'cut_through'
  | 'broke'
  /** A piece was placed on the site of a patch; a placed piece fell (importance 0). */
  | 'placed'
  | 'fell';

export interface WorldEvent {
  id: number;
  tick: number;
  time_text: string;
  agent: number | null;
  kind: EventKind | string;
  importance: number;
  text: string;
  cause: number | null;
  /** Номер команды у command_applied и command_rejected, иначе null. */
  command_id: number | null;
  /** Другие агенты события: партнёр у mated, отец у conceived, мать и отец у born. */
  related: number[];
  /** Только у chunk_discovered: квадрат, который агент увидел первым. */
  cx?: number;
  cy?: number;
}

export interface WhyResponse {
  event: WorldEvent;
  chain: WorldEvent[];
  facts: string[];
}

export interface AgentDetail {
  id: number;
  alive: boolean;
  x: number;
  y: number;
  asleep: boolean;
  /** null у умершего: тело после смерти не хранится. */
  hunger: number | null;
  thirst: number | null;
  energy: number | null;
  health: number;
  /** Как в кадре; у умершего — каким его видели последним. */
  health_max: number;
  /** Ниже — null у умершего. */
  action: AgentAction | string | null;
  action_text: string | null;
  /** Температура ядра, десятые °C (норма 370). */
  core_temp: number | null;
  /** Ощущаемая температура, десятые °C. */
  felt_temp: number | null;
  /** Насколько мокрый, 0–1000. */
  wet: number | null;
  feels: Feels | string | null;
  /** «мёрзнет», «прохладно», «комфортно», «жарко», «перегрев» */
  feels_text: string | null;
  born_tick: number;
  age_text: string;
  /** Возраст в днях и полных годах (у умершего — в день смерти). */
  age_days: number;
  age_years: number;
  life_stage: LifeStageId | string;
  /** «взрослый» */
  life_stage_text: string;
  /** По полу и возрасту: «женщина, 27 лет», «девочка, 4 года», «младенец, 3 месяца». */
  life_text: string;
  sex: Sex | string;
  generation: number | null;
  /** «Семья» по записям мира. */
  family: Family | null;
  /** Беременность, молоко, на руках; null у умершего. */
  reproduction: Reproduction | null;
  /** Здоровье глазами наблюдателя; null у умершего. */
  condition: Condition | null;
  memory: AgentMemory | null;
  recent_events: WorldEvent[];
  death: { tick: number; cause: DeathCause | string; text: string } | null;
  /** Стоянка: где она, сколько ночей он там провёл и сколько из них — впроголодь; null — стоянки нет. */
  camp?: AgentCamp | null;
}

/** Стоянка агента (место, куда он возвращается на ночь). */
export interface AgentCamp {
  x: number;
  y: number;
  nights: number;
  lean_nights: number;
  /** То же словами: место в километрах от старта, ночи и (если стоянка оставлена) почему агент ищет новую. */
  text?: string;
}

export type RelativeKind =
  | 'mother'
  | 'father'
  | 'partner'
  | 'child'
  | 'sibling'
  | 'twin'
  | 'half_sibling_maternal'
  | 'half_sibling_paternal';

/** Родственник в «Семье». */
export interface Relative {
  agent: number;
  sex: Sex | string;
  alive: boolean;
  kind: RelativeKind | string;
  /** «мать», «сын», «единокровная сестра», «брат-близнец», «партнёрша» */
  relation: string;
  /** Сейчас или в день смерти: «женщина, 45 лет». */
  life_text: string;
  died_tick: number | null;
  death_cause: DeathCause | string | null;
  /** «умерла в возрасте 52 лет (от болезни)» */
  death_text: string | null;
  /** «мать — A3, женщина, 45 лет»; у ребёнка в конце второй родитель: «…; отец — A6». */
  text: string;
  /** У ребёнка — второй родитель (не сам агент), если известен; у остальных null. */
  other_parent: number | null;
}

/** С кем агент образовывал пару или растил общих детей. */
export interface Partner extends Relative {
  mated: number;
  first_tick: number;
  last_tick: number;
  children: number;
}

export interface Family {
  generation: number;
  /** Из первых агентов мира. */
  founder: boolean;
  /** Родился в мире (есть родители). */
  born_here: boolean;
  /** «поколение 2», «поколение 0, из первых агентов мира» */
  generation_text: string;
  mother: Relative | null;
  father: Relative | null;
  /** Ранние первыми. */
  partners: Partner[];
  /** Старшие первыми. */
  children: Relative[];
  /** Родные, потом единоутробные и единокровные; старшие первыми. */
  siblings: Relative[];
  descendants: number;
  living_descendants: number;
}

export interface Pregnancy {
  conceived_tick: number;
  /** Полных дней с зачатия. */
  day: number;
  due_tick: number;
  father: number;
  twins: boolean;
  /** Чувствует ли сама; видно ли другим. */
  felt: boolean;
  visible: boolean;
  /** Событие conceived. */
  event: number;
  /** «беременна, срок примерно 5 месяцев» */
  text: string;
}

export interface Reproduction {
  pregnancy: Pregnancy | null;
  lactating: boolean;
  /** Кого кормит грудью сейчас. */
  nursing: number[];
  carrying: number | null;
  carried_by: number | null;
  /** У ребёнка: кто и когда кормил грудью последним. */
  nursed_by: number | null;
  nursed_tick: number | null;
  weaned: boolean;
  births: number;
  last_birth_tick: number | null;
  /** «беременна, срок примерно 5 месяцев», «кормит грудью A14», «на руках у A3» */
  texts: string[];
}

export type StoryKind =
  | 'born'
  | 'appeared'
  | 'paired'
  | 'child_born'
  | 'miscarried'
  | 'weaned'
  | 'became_adult'
  | 'became_elder'
  | 'fell_ill'
  | 'injured'
  | 'relative_died'
  | 'died';

export interface StoryEntry {
  tick: number;
  /** «3 мая, 2-й год» */
  date_text: string;
  /** Возраст тогда: «4 года», «3 месяца». */
  age_text: string;
  kind: StoryKind | string;
  text: string;
  /** Событие для «Почему?». */
  event: number | null;
  /** Другой агент записи: партнёр, ребёнок, родитель. */
  agent: number | null;
}

/** /v1/agents/{id}/story: главное в жизни агента, старое первым. */
export interface Story {
  agent: number;
  alive: boolean;
  entries: StoryEntry[];
  /** Сколько старых записей уже не хранится (первая, рождение или появление, хранится всегда). */
  omitted: number;
  max_entries: number;
}

/** The cause a brain recorded for a decision (docs/decision-log.md). */
export interface DecisionCause {
  rule: string;
  rule_text: string;
  drive: { kind: string; level: number; text: string } | null;
  target: { x: number; y: number; from: string; from_text: string } | null;
  who: number | null;
  instead: { rule: string; text: string } | null;
}

/** Ticks in a row with the same action and the same cause. */
export interface DecisionRun {
  from_tick: number;
  to_tick: number;
  ticks: number;
  time_text: string;
  action: string;
  action_text: string;
  cause: DecisionCause | null;
  /** The whole line in plain English. */
  text: string;
}

/** /v1/agents/{id}/decisions: what the agent did and why, oldest first. */
export interface Decisions {
  agent: number;
  from: number;
  to: number;
  runs: DecisionRun[];
}

export interface KinRef {
  agent: number;
  sex: Sex | string;
  alive: boolean;
  age_years: number;
  relation: string;
  text: string;
}

/** /v1/agents/{id}/dossier (English texts). */
export interface Dossier {
  id: number;
  name: string | null;
  label: string;
  sex: Sex | string;
  alive: boolean;
  origin: 'born' | 'founder' | 'added' | string;
  generation: number;
  born_tick: number;
  appeared_tick: number;
  /** World calendar date of birth; null if born before the world began. */
  born_date: { year: number; month: number; day: number } | null;
  born_text: string;
  age_ticks: number;
  age_days: number;
  age_years: number;
  age_text: string;
  birthplace: { x: number; y: number } | null;
  death: { tick: number; date_text: string; cause: string } | null;
  mother: KinRef | null;
  father: KinRef | null;
  siblings: KinRef[];
  children: KinRef[];
  partners: (KinRef & { mated: number; children: number; first_tick: number; last_tick: number })[];
  life_events: { tick: number; date_text: string; age_text: string; kind: string; agent: number | null; text: string }[];
  life_events_omitted: number;
  now: { text: string; x: number; y: number } | null;
  doing: DecisionRun | null;
  places: { text: string; water_places: number; food_places: number } | null;
  learned: {
    foods: { species: number; name: string; relief: number; bites: number }[];
    aversions: { species: number; name: string; text: string }[];
    bad_water: { x: number; y: number }[];
    kin: { agent: number; cues: string[] }[];
    partners: number[];
    attached_to: number | null;
  } | null;
  summary: string[];
  /** Fields the world does not track (yet): null or empty above, never guessed. */
  untracked: { field: string; text: string }[];
}

export interface TreePerson {
  id: number;
  sex: Sex | string;
  alive: boolean;
  generation: number;
  mother: number | null;
  father: number | null;
  founder: boolean;
  born_here: boolean;
  born_tick: number;
  died_tick: number | null;
  death_cause: DeathCause | string | null;
  from_year: number;
  to_year: number | null;
  /** «с 3-го года», «годы 3–34», «3-й год» */
  years_text: string;
  life_text: string;
  /** Всех детей, не только показанных. */
  children: number;
}

export interface TreeNode extends TreePerson {
  /** Поколений от агента: −2 бабушки и дедушки … 3 правнуки; партнёры — 0. */
  depth: number;
  /** «мать», «бабушка», «внук», «партнёр»; null у самого агента. */
  relation: string | null;
}

/** /v1/agents/{id}/tree: предки до 2 поколений вверх, потомки до 3 вниз. */
export interface Tree {
  agent: number;
  people: TreeNode[];
  truncated: boolean;
  max_people: number;
}

export interface Lineage {
  agent: number;
  sex: Sex | string;
  alive: boolean;
  founder: boolean;
  descendants: number;
  living_descendants: number;
  generations: number;
  /** «A1: 23 потомка, из них живы 8, до 3-го поколения» */
  text: string;
}

/** /v1/lineages: родоначальники и, если людей немного, все, кто жил. */
export interface Lineages {
  founders: Lineage[];
  people: TreePerson[];
  complete: boolean;
  total: number;
  max_people: number;
}

export interface Illness {
  disease: number;
  id: string;
  name: string;
  /** incubating — скрытый период, sick — болеет. */
  stage: 'incubating' | 'sick' | string;
  /** Скрытый период: когда начнутся признаки. */
  onset_tick: number | null;
  /** Болеет: с какого такта и до какого (null у воспаления раны). */
  since_tick: number | null;
  until_tick: number | null;
  /** Тяжесть, ‰. */
  severity: number | null;
  /** Какой день болезни (от 1) и сколько дней она должна длиться. */
  day: number | null;
  days: number | null;
  infectious: boolean;
  /** Событие infected (для «Почему?») и fell_ill. */
  infected_event: number;
  fell_ill_event: number | null;
  /** «скрытый период», «болеет, 3-й день из ~6» */
  text: string;
}

export interface Immunity {
  disease: number;
  id: string;
  name: string;
  until_tick: number;
  /** «иммунитет до 12 марта, 2-й год» */
  text: string;
}

export interface Injury {
  /** Тяжесть, когда поранился, и сейчас, ‰. */
  severity: number;
  severity_now: number;
  since_tick: number;
  /** Когда заживёт, если заживать так же, и полных дней до этого. */
  heals_tick: number;
  days_left: number;
  /** В рану попала зараза (воспаление раны в скрытом периоде или уже идёт). */
  infected: boolean;
  /** Событие injured. */
  event: number;
  /** «рана, заживёт примерно через 5 дней» */
  text: string;
}

export interface Condition {
  /** Насколько плохо, боль, тошнота — 0–1000; жар. */
  malaise: number;
  pain: number;
  nausea: number;
  fever: boolean;
  sick: boolean;
  /** Выглядит больным для других. */
  looks_ill: boolean;
  /** Может заразить других сейчас (видит только наблюдатель). */
  infectious: boolean;
  illnesses: Illness[];
  immunities: Immunity[];
  injury: Injury | null;
  /** «здоров», «болен: простуда; ранен» */
  text: string;
}

/** Еда, которую агент не ест: после неё ему было плохо. */
export interface FoodAversion {
  species: number;
  id: string;
  name: string;
  since_tick: number;
  until_tick: number;
  meals: number;
  sick: number;
  /** id болезни, от которой было плохо, или null. */
  illness: string | null;
  /** «не ест: ядовитые ягоды — после отравления 21 июня, 1-й год» */
  text: string;
}

/** Место с водой, где агент не пьёт. */
export interface BadWater {
  x: number;
  y: number;
  since_tick: number;
  until_tick: number;
  text: string;
}

/** Что агент знает о еде на вкус. */
export interface FoodKnown {
  species: number;
  id: string;
  name: string;
  /** Сколько голода уходит за кусок (шкала 1 000 000). */
  relief: number;
  /** По скольким кускам он это узнал. */
  bites: number;
}

export interface AgentMemory {
  water_places: number;
  food_places: number;
  /** Сколько запомненных мест с водой он потом увидел сухими. */
  water_dried: number;
  /** Где последний раз заснул. */
  home: { x: number; y: number } | null;
  /** Самые сытные первыми. */
  foods: FoodKnown[];
  aversions: FoodAversion[];
  bad_water: BadWater[];
  /** Больные на вид агенты, от которых он отходил за последний час. */
  avoiding: number[];
  /** Кого он предпочёл бы в пару (выучено): до трёх, самые предпочитаемые первыми. */
  partners: PartnerPreference[];
  /** Кого он выучил считать родными. */
  kin: KinMemory[];
  /** Что он сейчас делает для ребёнка. */
  care: CareNow | null;
  /** У ребёнка: к кому привязан. */
  attached_to: number | null;
}

/** Возможный партнёр и почему. */
export interface PartnerPreference {
  agent: number;
  /** Незнакомый — 100; ниже 50 пару не выбирает. */
  appeal: number;
  familiar_hours: number;
  mated: number;
  looked_ill: boolean;
  reared_together: boolean;
  text: string;
}

export type KinCue = 'nursed_me' | 'carried_me' | 'nursed' | 'carried' | 'carer_infant' | 'mate_infant' | 'reared_together';

/** Агент, которого он считает родным, и по чему. */
export interface KinMemory {
  agent: number;
  cues: KinCue[];
  since_tick: number;
  with: number | null;
  text: string;
}

export type CareKind = 'carrying' | 'nursing' | 'feeding' | 'going_to' | 'waiting' | 'picking_up' | 'putting_down' | 'following';

/** Что агент сейчас делает для ребёнка. */
export interface CareNow {
  kind: CareKind;
  agent: number;
  text: string;
}

/** Среднее, наименьшее и наибольшее по дням. */
export interface Spread {
  mean: number[];
  min: number[];
  max: number[];
}

/** Сводка по дням (/v1/stats): все массивы — по значению на день, в порядке day. */
export interface Stats {
  /** Первый и последний день всей сводки мира; null, пока не кончился первый день. */
  first_day: number | null;
  last_day: number | null;
  /** Первый и последний день этого ответа; null, если дней нет. */
  from_day: number | null;
  to_day: number | null;
  max_days: number;
  species: Plant[];
  weather_kinds: Kind[];
  day: number[];
  date_text: string[];
  year: number[];
  month: number[];
  day_of_month: number[];
  alive: number[];
  births: number[];
  /** По всем причинам, нули тоже. */
  deaths: Record<DeathCause, number[]>;
  critical: number[];
  hunger: Spread;
  thirst: Spread;
  energy: Spread;
  health: Spread;
  /** Десятые °C. */
  core_temp: Spread;
  /** food[i] — единиц вида с index = i в окне переписи этого дня (вокруг группы) в конце дня. */
  food: number[][];
  food_operator: number[];
  /** eaten[i] — единиц вида i, съеденных за день. */
  eaten: number[][];
  eaten_operator: number[];
  /** Участков с водой и со льдом в окне переписи этого дня. */
  water_cells: number[];
  frozen_cells: number[];
  /** Окно переписи дня: левый верхний квадрат [cx, cy] окна 2 × 2 квадрата вокруг группы. */
  area: Array<[number, number]>;
  /** Сколько еды дало бы окно в разгар сезона, единиц. */
  food_peak: number[];
  /** Участков-котловин в окне. */
  basin_cells: number[];
  /** Еда окна от food_peak и вода от basin_cells, ‰: не скачут, когда окно сдвигается. */
  food_share: number[];
  water_share: number[];
  /** Квадратов с сохранёнными изменениями, открытых квадратов и записей о растениях. */
  stored_chunks: number[];
  discovered_chunks: number[];
  records: number[];
  snow_cover: boolean[];
  /** Десятые °C, на высоте 0. */
  temp_min: number[];
  temp_mean: number[];
  temp_max: number[];
  rain_mm: number[];
  weather: Array<WeatherKind | string>;
  /** Болезни: sick[i] и другие массивы болезней — про болезнь с index = i. */
  diseases: Disease[];
  /** sick[болезнь][день]: болеют в конце дня (с признаками). */
  sick: number[][];
  /** Заражены, признаков ещё нет. */
  incubating: number[][];
  /** С иммунитетом. */
  immune: number[][];
  /** Новых заражений и выздоровлений за день. */
  infections: number[][];
  recoveries: number[][];
  /** Больных хоть чем-то в конце дня. */
  sick_agents: number[];
  /** С открытой раной в конце дня; новых ран за день. */
  injured: number[];
  injuries: number[];
  /** Возраст живых, дни. */
  age_days: Spread;
  /** Живых от 45 лет. */
  elders: number[];
  /** Жизненный цикл: родилось за день девочек и мальчиков, родов двойней, выкидышей, матерей, умерших при родах. */
  births_female: number[];
  births_male: number[];
  twin_births: number[];
  miscarriages: number[];
  maternal_deaths: number[];
  /** Беременных и кормящих грудью в конце дня. */
  pregnant: number[];
  nursing_mothers: number[];
  /** Стадии жизни по порядку; stage_female[стадия][день]. */
  stages: Array<{ id: LifeStageId; name: string }>;
  stage_female: number[][];
  stage_male: number[][];
  /** Пирамида: подписи полос по 5 лет, pyramid_female[полоса][день]. */
  pyramid_bands: string[];
  pyramid_female: number[][];
  pyramid_male: number[][];
  /** Старшее поколение среди живых (основатели — 0). */
  max_generation: number[];
  /** Смерти по возрасту: подписи полос, deaths_by_age[полоса][день], по дням — по причине и полосе. */
  death_bands: string[];
  deaths_by_age: number[][];
  death_ages: Array<Array<{ cause: DeathCause; band: number; count: number }>>;
  /** Первые роды за день и сумма возрастов матерей (дни); повторные роды и сумма промежутков (дни). */
  first_births: number[];
  first_birth_age_days: number[];
  birth_intervals: number[];
  birth_interval_days: number[];
}

/** /v1/layers/disease: кто болен сейчас и кто от кого заразился. */
export interface DiseaseLayer {
  tick: number;
  days: number;
  from_tick: number;
  agents: Array<{
    id: number;
    alive: boolean;
    x: number;
    y: number;
    marks: number;
    illnesses: Array<{ disease: number; stage: 'incubating' | 'sick' | string; severity: number | null; infectious: boolean }>;
  }>;
  /** Старые первыми. Линия «кто кого заразил» — от from к agent. */
  infections: Array<{
    event: number;
    tick: number;
    agent: number;
    disease: number;
    via: Transmission | string;
    from: number | null;
    species: number | null;
  }>;
}

export type ChronicleKind =
  | 'first_case'
  | 'epidemic_start'
  | 'epidemic_end'
  | 'death'
  | 'first_elder'
  | 'famine_start'
  | 'famine_end'
  | 'heat_wave'
  | 'frost'
  | 'drought_start'
  | 'drought_end'
  | 'maternal_death'
  | 'last_founder_died'
  | 'first_birth'
  | 'first_twins'
  | 'first_grandchild'
  | 'world_born_parents'
  | 'population_record'
  | 'population_halved'
  | 'extinct'
  /** «Группа ушла на N км от старта» (10, 25, 50, 100 км). */
  | 'group_far';

export interface ChronicleEntry {
  /** Растёт со временем; по нему листают (before). */
  id: number;
  tick: number;
  day: number;
  date_text: string;
  kind: ChronicleKind | string;
  text: string;
  agent: number | null;
  /** Событие для «Почему?». */
  event: number | null;
  disease: number | null;
}

/** /v1/species: plants and animals of the world, for people. */
export interface SpeciesInfo {
  content: string;
  plants: {
    index: number;
    id: string;
    name: string;
    kind: 'none' | 'fruiting' | 'vegetative';
    cap: number;
    ripe_days: [number, number] | null;
    gather_permille: number;
    hunger_relief: number;
    thirst_relief: number;
    shade: number;
    note: string | null;
  }[];
  animals: {
    source: string;
    density_note: string;
    cells: { row: number; col: number; lat: number; lon: number; west: number; east: number; south: number; north: number }[];
    species: AnimalSpecies[];
  } | null;
  /** Animals expected on the ground of an Earth pack (null elsewhere). */
  fauna: FaunaInfo | null;
}

export interface FaunaInfo {
  capacity_kg_km2: number;
  capacity_law: string;
  first: number;
  n: number;
  cell_patches: number;
  cell_km2: number;
  window_km2: number;
  species: FaunaSpecies[];
}

export interface FaunaSpecies {
  index: number;
  id: string;
  name: string | null;
  binomial: string;
  family: string;
  mass_kg: number;
  guild: string;
  water: string;
  activity: string;
  group: [number, number];
  rule: 'large_herbivore' | 'large_carnivore' | 'water' | 'small_herbivore' | 'unknown';
  region: number | null;
  window: number | null;
  window_km2: number | null;
  gone_today: number;
  surveys: { km2: number; source: string }[];
  repro: Record<string, number | null> | null;
  sources: Record<string, string>;
}

/** /v1/fauna/at: the animals expected in the 1.2 km cell of a patch. */
export interface FaunaCell {
  cell: number;
  land_share: number;
  plant_cover: number;
  water_km: number;
  elevation_m: number;
  herbivores_kg_km2: number;
  species: { index: number; name: string; km2: number | null; fit: number }[];
}

/** /v1/fauna/map: one species over every cell; −1 where the ground is unseen. */
export interface FaunaMap {
  first: number;
  n: number;
  cell_patches: number;
  kind: 'density' | 'fit';
  max: number;
  values: number[];
}

export interface AnimalSpecies {
  binomial: string;
  name: string | null;
  order: string;
  family: string;
  mass_g: number | null;
  diet: string;
  diet_plant: number | null;
  diet_vertebrate: number | null;
  diet_invertebrate: number | null;
  terrestrial: boolean;
  freshwater: boolean;
  aerial: boolean;
  iucn: string;
  cells_present_natural: number[];
  cells_current: number[];
  density_km2: number | null;
  density_rule: string;
}

/** /v1/chronicle: летопись, новые первыми, по временам года. */
export interface Chronicle {
  seasons: Array<{
    /** «2-spring»; зима — год своего января. */
    key: string;
    year: number;
    season: SeasonId;
    /** «Весна, 2-й год», «Зима, 1-й — 2-й год» */
    title: string;
    entries: ChronicleEntry[];
  }>;
  /** before для следующей, более старой, страницы; null — старше нет. */
  next_before: number | null;
  total: number;
}


/** Отметки второй половины слоя воды. */
export const WATER_FROZEN = 1;
export const WATER_STAGNANT = 2;
export const WATER_SNOW = 4;
/** Номер вида в квадрате карты, когда растения нет. */
export const NO_PLANT = 255;

/** x, y, флаги: биты TRACK_*. */
export type TrackEntry = [number, number, number];

/** Биты флагов дорожки. */
export const TRACK_ASLEEP = 1;
/** Уже умер или ещё не родился. */
export const TRACK_ABSENT = 2;
export const TRACK_SICK = 4;
export const TRACK_INJURED = 8;
/** Его несут на руках. */
export const TRACK_CARRIED = 16;

export interface Track {
  from: number;
  to: number;
  agents: number[];
  frames: TrackEntry[][];
}

export type Command =
  | { type: 'add_food'; x: number; y: number; radius: number; units: number }
  | { type: 'set_regrowth'; percent: number }
  | { type: 'clear_food'; x: number; y: number; radius: number }
  | { type: 'spawn_agent'; x: number; y: number; sex?: 'female' | 'male'; age_years?: number }
  | { type: 'tend_agent'; agent: number; need: Need }
  /** disease — id болезни из WorldInfo.diseases. В профиле public выключено. */
  | { type: 'infect_agent'; agent: number; disease: string }
  | { type: 'heal_agent'; agent: number };

export type ProposalStatus = 'pending' | 'queued' | 'rejected';

export interface Proposal {
  id: number;
  command: Command;
  summary: string;
  status: ProposalStatus | string;
  command_id: number | null;
  /** Что мир сделал с подтверждённой командой; null, пока неизвестно. */
  result: { applied: boolean; text: string; event: number } | null;
}

export type ControlBody =
  | { action: 'pause' }
  | { action: 'resume' }
  | { action: 'speed'; speed: number | 'max' }
  /** Только на паузе: прожить ticks тактов (1–1440) и остаться на паузе. */
  | { action: 'step'; ticks: number };

export interface ControlResponse {
  paused: boolean;
  speed: { requested: number; max: boolean };
}

/** `type` у отказа по профилю публикации мира (403). */
export const DISABLED_BY_PROFILE = 'disabled-by-publication-profile';

export class ApiError extends Error {
  readonly status: number;
  /** Поле `type` ответа, если есть: DISABLED_BY_PROFILE или ERR_UNDISCOVERED (mapapi.ts). */
  readonly type: string | null;
  constructor(status: number, message: string, type: string | null = null) {
    super(message);
    this.status = status;
    this.type = type;
    this.name = 'ApiError';
  }

  /** Отказ /v1/map/chunk: этот квадрат местности ещё никто не видел (403, type: undiscovered). */
  get undiscovered(): boolean {
    return this.type === ERR_UNDISCOVERED;
  }

  get disabledByProfile(): boolean {
    return this.type === DISABLED_BY_PROFILE;
  }
}

/**
 * Текст ошибки для человека. Отказ по профилю — не сбой: объясняем, что так
 * настроен мир.
 */
export function errorText(e: unknown, fallback: string): string {
  if (!(e instanceof ApiError)) return fallback;
  if (e.disabledByProfile) {
    const text = e.message.charAt(0).toUpperCase() + e.message.slice(1);
    return `${text}. The profile is chosen when the world is created and never changes.`;
  }
  return e.message;
}

// ---- ключ доступа ----

const TOKEN_KEY = 'genesis.token';
let token: string | null = null;
const unauthorizedListeners: Array<() => void> = [];

/** Берёт ключ из адреса (#token=...), запоминает в sessionStorage и убирает из адреса. */
export function initToken(): string | null {
  const hash = location.hash.startsWith('#') ? location.hash.slice(1) : '';
  const fromHash = hash ? new URLSearchParams(hash).get('token') : null;
  if (fromHash) {
    token = fromHash;
    try {
      sessionStorage.setItem(TOKEN_KEY, fromHash);
    } catch {
      // sessionStorage может быть запрещён — ключ останется только в памяти.
    }
    history.replaceState(null, '', location.pathname + location.search);
  } else {
    try {
      token = sessionStorage.getItem(TOKEN_KEY);
    } catch {
      token = null;
    }
  }
  return token;
}

export function hasToken(): boolean {
  return token !== null && token !== '';
}

export function onUnauthorized(fn: () => void): void {
  unauthorizedListeners.push(fn);
}

// ---- запросы ----

const NETWORK_ERROR = 'No connection to the genesis program.';

function defaultErrorText(status: number): string {
  switch (status) {
    case 400:
      return 'The server did not understand the request.';
    case 401:
      return 'No access: the key was not accepted.';
    case 403:
      return 'The server refused access.';
    case 404:
      return 'Not found.';
    case 409:
      return 'Already done before.';
    case 422:
      return 'Invalid values.';
    default:
      return `Server error (${status}).`;
  }
}

async function errorFrom(res: Response): Promise<ApiError> {
  let text = defaultErrorText(res.status);
  let type: string | null = null;
  try {
    const body: unknown = await res.json();
    if (body && typeof body === 'object') {
      const { error, type: t } = body as { error?: unknown; type?: unknown };
      if (typeof error === 'string' && error.trim() !== '') text = error;
      if (typeof t === 'string') type = t;
    }
  } catch {
    // тело не JSON — оставляем общий текст
  }
  if (res.status === 401) for (const fn of unauthorizedListeners) fn();
  return new ApiError(res.status, text, type);
}

/** Вкладка устарела (программа перезапущена): больше никаких запросов. */
let retired = false;

export function retire(): void {
  retired = true;
}

async function send(path: string, init: RequestInit): Promise<Response> {
  if (retired) throw new ApiError(0, 'This tab is out of date.');
  let res: Response;
  try {
    res = await fetch(path, { cache: 'no-store', ...init });
  } catch (e) {
    if (e instanceof DOMException && e.name === 'AbortError') throw e;
    throw new ApiError(0, NETWORK_ERROR);
  }
  if (!res.ok) throw await errorFrom(res);
  return res;
}

/**
 * Ключ владельца идёт и с запросами на чтение: по нему сервер решает, можно ли
 * этому посетителю смотреть ещё не открытую местность (`map.reveal`).
 */
function readHeaders(accept: string): Record<string, string> {
  return token ? { Accept: accept, 'X-Genesis-Token': token } : { Accept: accept };
}

export async function getJson<T>(path: string, signal?: AbortSignal): Promise<T> {
  const res = await send(path, { headers: readHeaders('application/json'), ...(signal ? { signal } : {}) });
  return (await res.json()) as T;
}

/** `revalidate` — ответ можно хранить в браузере, сверяя по ETag (неизменные квадраты). */
export async function getBinary(path: string, signal?: AbortSignal, revalidate = false): Promise<ArrayBuffer> {
  const res = await send(path, { headers: readHeaders('application/octet-stream'), ...(revalidate ? { cache: 'no-cache' as RequestCache } : {}), ...(signal ? { signal } : {}) });
  return await res.arrayBuffer();
}

export async function postJson<T>(path: string, body?: unknown): Promise<T> {
  if (!hasToken()) {
    for (const fn of unauthorizedListeners) fn();
    throw new ApiError(401, 'No access key.');
  }
  const res = await send(path, {
    method: 'POST',
    headers: {
      Accept: 'application/json',
      'Content-Type': 'application/json',
      'X-Genesis-Token': token ?? '',
    },
    body: body === undefined ? '{}' : JSON.stringify(body),
  });
  return (await res.json()) as T;
}

// ---- адреса API ----

export const api = {
  world: () => getJson<WorldInfo>('/v1/world'),
  manifest: () => getJson<Record<string, unknown>>('/v1/manifest'),
  /** Карта открытий: вся или только изменившееся после версии since. */
  discovered: (since?: number, after?: [number, number], signal?: AbortSignal) => getJson<DiscoveredAnswer>(discoveredUrl(since, after), signal),
  /**
   * Неизменная часть квадрата. Неоткрытый квадрат без reveal=1 — отказ 403 (type: undiscovered);
   * с reveal=1 без ключа — 401, с ключом, но в мире, где профиль этого не разрешает, — 403
   * (type: disabled-by-publication-profile). Номер дальше края мира или не целый — 400.
   */
  mapChunk: async (cx: number, cy: number, reveal: boolean, signal?: AbortSignal) => parseChunk(await getBinary(chunkUrl(cx, cy, reveal), signal, true)),
  /** Еда, вода и тропы квадратов (не больше LIVE_MAX_CHUNKS) на один такт. */
  mapLive: async (list: ReadonlyArray<readonly [number, number]>, reveal: boolean, signal?: AbortSignal) => parseLive(await getBinary(liveUrl(list, reveal), signal)),
  /** Грубая карта прямоугольника квадратов (не больше COARSE_MAX_SIDE по стороне). */
  mapCoarse: async (cx0: number, cy0: number, w: number, h: number, reveal: boolean, signal?: AbortSignal) => parseCoarse(await getBinary(coarseUrl(cx0, cy0, w, h, reveal), signal)),
  state: () => getJson<Frame>('/v1/state'),
  events: (q: { after?: number; min_importance?: number; limit?: number }) => {
    const p = new URLSearchParams();
    if (q.after !== undefined) p.set('after', String(q.after));
    if (q.min_importance !== undefined) p.set('min_importance', String(q.min_importance));
    if (q.limit !== undefined) p.set('limit', String(q.limit));
    return getJson<{ events: WorldEvent[] }>(`/v1/events?${p.toString()}`);
  },
  why: (eventId: number) => getJson<WhyResponse>(`/v1/events/${eventId}/why`),
  agent: (id: number, signal?: AbortSignal) => getJson<AgentDetail>(`/v1/agents/${id}`, signal),
  story: (id: number, signal?: AbortSignal) => getJson<Story>(`/v1/agents/${id}/story`, signal),
  tree: (id: number, signal?: AbortSignal) => getJson<Tree>(`/v1/agents/${id}/tree`, signal),
  dossier: (id: number, signal?: AbortSignal) => getJson<Dossier>(`/v1/agents/${id}/dossier`, signal),
  decisions: (id: number, q: { from?: number; to?: number } = {}, signal?: AbortSignal) => {
    const p = new URLSearchParams();
    if (q.from !== undefined) p.set('from', String(q.from));
    if (q.to !== undefined) p.set('to', String(q.to));
    const qs = p.toString();
    return getJson<Decisions>(`/v1/agents/${id}/decisions${qs ? `?${qs}` : ''}`, signal);
  },
  lineages: (signal?: AbortSignal) => getJson<Lineages>('/v1/lineages', signal),
  track: (from: number, to: number) => getJson<Track>(`/v1/track?from=${from}&to=${to}`),
  /** Календарные дни, включительно; без них — последние stats_max_days дней. */
  stats: (q: { from_day?: number; to_day?: number } = {}, signal?: AbortSignal) => {
    const p = new URLSearchParams();
    if (q.from_day !== undefined) p.set('from_day', String(q.from_day));
    if (q.to_day !== undefined) p.set('to_day', String(q.to_day));
    const qs = p.toString();
    return getJson<Stats>(qs ? `/v1/stats?${qs}` : '/v1/stats', signal);
  },
  /** Заражения за последние days дней (1–30, по умолчанию 7). */
  diseaseLayer: (days?: number, signal?: AbortSignal) =>
    getJson<DiseaseLayer>(days === undefined ? '/v1/layers/disease' : `/v1/layers/disease?days=${days}`, signal),
  /** Записи с id меньше before (по умолчанию — самые новые), не больше limit (1–200). */
  chronicle: (q: { before?: number; limit?: number } = {}, signal?: AbortSignal) => {
    const p = new URLSearchParams();
    if (q.before !== undefined) p.set('before', String(q.before));
    if (q.limit !== undefined) p.set('limit', String(q.limit));
    const qs = p.toString();
    return getJson<Chronicle>(qs ? `/v1/chronicle?${qs}` : '/v1/chronicle', signal);
  },
  species: (signal?: AbortSignal) => getJson<SpeciesInfo>('/v1/species', signal),
  faunaAt: (x: number, y: number, signal?: AbortSignal) => getJson<FaunaCell>(`/v1/fauna/at?x=${x}&y=${y}`, signal),
  faunaMap: (species: string, signal?: AbortSignal) =>
    getJson<FaunaMap>(`/v1/fauna/map?species=${encodeURIComponent(species)}`, signal),
  control: (body: ControlBody) => postJson<ControlResponse>('/v1/control', body),
  propose: (command: Command) => postJson<Proposal>('/v1/proposals', { command }),
  proposals: () => getJson<{ proposals: Proposal[] }>('/v1/proposals'),
  confirm: (id: number) => postJson<Proposal>(`/v1/proposals/${id}/confirm`),
  reject: (id: number) => postJson<Proposal>(`/v1/proposals/${id}/reject`),
};

// ---- поток событий ----

export interface StreamHandlers {
  frame(frame: Frame): void;
  events(events: WorldEvent[]): void;
  /** true — поток работает; false — переподключаемся. */
  status(connected: boolean): void;
  /** Поток снова открылся после обрыва: дозапросить пропущенное. */
  reconnected(): void;
  /** Поток молчит больше 5 с: опрашивать /v1/state раз в 2 с. */
  poll(): void;
}

const FALLBACK_AFTER_MS = 5000;
const POLL_EVERY_MS = 2000;

export class Stream {
  private es: EventSource | null = null;
  private broken = false;
  private stopped = false;
  /** Поток закрывали, пока вкладка была скрыта: после открытия дозапросить пропущенное. */
  private resumed = false;
  private downSince: number | null = null;
  private watchdog: number | null = null;
  private lastPoll = 0;
  private reopenTimer: number | null = null;
  private readonly handlers: StreamHandlers;

  constructor(handlers: StreamHandlers) {
    this.handlers = handlers;
  }

  start(): void {
    document.addEventListener('visibilitychange', this.onVisibility);
    if (document.visibilityState !== 'hidden') this.open();
    this.watchdog = window.setInterval(() => this.tick(), 500);
  }

  get connected(): boolean {
    return this.es?.readyState === EventSource.OPEN && !this.broken;
  }

  /**
   * Скрытая вкладка не держит поток: браузер даёт на один адрес всего 6
   * соединений на все вкладки, и забытые вкладки не дали бы открыться новой.
   */
  private readonly onVisibility = (): void => {
    if (this.stopped) return;
    if (document.visibilityState === 'hidden') {
      this.close();
      this.handlers.status(false);
    } else if (this.es === null && this.reopenTimer === null) {
      this.resumed = true;
      this.open();
    }
  };

  private close(): void {
    this.es?.close();
    this.es = null;
    if (this.reopenTimer !== null) clearTimeout(this.reopenTimer);
    this.reopenTimer = null;
    this.broken = false;
    this.downSince = null;
  }

  private open(): void {
    this.reopenTimer = null;
    const es = new EventSource('/v1/stream');
    this.es = es;
    es.addEventListener('open', () => {
      if (this.es !== es) return;
      const again = this.broken || this.resumed;
      this.broken = false;
      this.resumed = false;
      this.downSince = null;
      this.handlers.status(true);
      if (again) this.handlers.reconnected();
    });
    es.addEventListener('frame', (ev) => {
      if (this.es !== es) return;
      const data = parseJson<Frame>((ev as MessageEvent<string>).data);
      if (data && typeof data.tick === 'number') this.handlers.frame(data);
    });
    es.addEventListener('events', (ev) => {
      if (this.es !== es) return;
      const data = parseJson<WorldEvent[]>((ev as MessageEvent<string>).data);
      if (Array.isArray(data) && data.length > 0) this.handlers.events(data);
    });
    es.addEventListener('error', () => {
      if (this.es !== es) return;
      if (!this.broken) {
        this.broken = true;
        this.downSince = performance.now();
        this.handlers.status(false);
      }
      // CLOSED — браузер сам больше не переподключится (например, ответ был не 200).
      if (es.readyState === EventSource.CLOSED && this.reopenTimer === null) {
        es.close();
        this.reopenTimer = window.setTimeout(() => this.open(), 3000);
      }
    });
  }

  private tick(): void {
    if (!this.broken || this.downSince === null) return;
    const now = performance.now();
    if (now - this.downSince < FALLBACK_AFTER_MS) return;
    if (now - this.lastPoll < POLL_EVERY_MS) return;
    this.lastPoll = now;
    this.handlers.poll();
  }

  /** Насовсем: например, вкладка устарела после перезапуска программы. */
  stop(): void {
    this.stopped = true;
    this.close();
    document.removeEventListener('visibilitychange', this.onVisibility);
    if (this.watchdog !== null) clearInterval(this.watchdog);
    this.watchdog = null;
  }
}

function parseJson<T>(text: string): T | null {
  try {
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}

/** Номер команды из события command_applied / command_rejected. */
export function commandIdOf(ev: WorldEvent): number | null {
  return typeof ev.command_id === 'number' ? ev.command_id : null;
}
