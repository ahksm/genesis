// Учебный сервер для разработки страницы: отдаёт все адреса docs/api-v1.md
// с выдуманными, но правдоподобными данными. Только встроенные модули Node.
//
//   npm run build && npm run mock
//   открыть http://127.0.0.1:7979/#token=devtoken
//
// Переменные: PORT (7979), GENESIS_TOKEN (devtoken), GENESIS_PROFILE
// (personal или public), GENESIS_OFF — возможности профиля через запятую,
// которые выключить (например console.spawn_agent), GENESIS_FORBID — запреты
// действий через запятую (control_clock, propose, confirm).
// GENESIS_CLIMATE — климат: warm_dry_summer (по умолчанию), temperate или
// harsh. GENESIS_MOODS=1 — только для снимков: первые десять агентов стоят
// в ряд, у каждого своё выражение лица (см. «показ настроений» ниже).
// GENESIS_START — дата такта 0, «ДД.ММ» (01.04). GENESIS_PAST_DAYS —
// сколько дней мир уже прожил до открытия страницы (100): за них есть
// сводка /v1/stats, вода успела высохнуть или замёрзнуть по сезону.
// Как и сервер genesis, /v1/track прижимает from и to к хранимому диапазону,
// а последний такт дорожки равен такту последнего кадра.
// Болезни, раны и старость — как в правилах v3, но чаще: заражения друг от
// друга, первые случаи и падения здесь в несколько раз вероятнее, чтобы за
// несколько минут показа были видны болезни, эпидемия и раны. В прошлом мира
// GENESIS_MARCH=40 — мир открывается после перехода группы на 40 км к востоку
// и обратно: длинная открытая полоса от старта (как после «genesis bench
// --march 40»). GENESIS_MARCH_STAY=1 — группа осталась в конце пути.
// GENESIS_ROAM — на сколько участков в день сдвигается стоянка группы (4).
// Свежий мир: GENESIS_PAST_DAYS=0 GENESIS_HISTORY_YEARS=0.
// У земли нет края: она создаётся квадратами 64 × 64 участка по мере надобности;
// неоткрытые квадраты отдаются только владельцу (ключ) в личном профиле.
// (GENESIS_PAST_DAYS) уже была эпидемия простуды, отравления ядовитыми
// ягодами, рана; агент A7 — пожилой; всё это видно в /v1/stats и
// /v1/chronicle.
// GENESIS_HISTORY_YEARS — сколько лет мир прожил до сводки (50, от 0 до 60):
// за эти годы у первых агентов A1–A12 рождаются дети, внуки и правнуки
// (пары, двойня, смерть при родах, смерти детей); сводки по этим дням нет,
// но события, летопись, «Семья», история жизни, древо и роды — есть. Одна
// беременность кончится родами через несколько дней наблюдения, другая
// (двойня) только началась.

import http from 'node:http';
import { createHash, randomBytes } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const PORT = Number(process.env.PORT || 7979);
const TOKEN = process.env.GENESIS_TOKEN || 'devtoken';
const DIST = join(dirname(fileURLToPath(import.meta.url)), '..', 'dist');
const OPENAPI = join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'docs', 'openapi-v1.json');

// ---------------------------------------------------------------- мир

// ---- договор карты (зеркало client/src/mapapi.ts: раскладки байтов, пределы, имена параметров)
const CELL_M = 75;
const CH = 64;
const CHN = CH * CH;
const BLK = 8;
const BLOCKS = CH / BLK;
const MAX_COORD = 1 << 24;
const CHUNK_HEADER = 16;
const CHUNK_BYTES = CHUNK_HEADER + 10 * CHN;
const LIVE_HEADER = 24;
const LIVE_ENTRY = 8 + 4 * CHN;
const LIVE_MAX_CHUNKS = 16;
const COARSE_HEADER = 20;
const COARSE_MAX_SIDE = 16;
const COARSE_WATER_FULL = 64;
const DISCOVERED_MAX_ENTRIES = 4096;
const TRAIL_VISITS_FULL = 24;
/** С какой неровности участка шаг вниз опасен, дм (physiology.fall_drop). */
const FALL_DROP_DM = 30;
const RUGGED_PERMILLE = 790;
const SOURCE = { kind: 'procedural', version: 1 };
const MAX_CELL_FOOD = 250;
const TPH = 60;
const TPD = 1440;
const TRACK = 1440;
const MAX_EVENTS = 5000;
const NEED_MAX = 1_000_000;
const CRITICAL = 800_000;
const MAX_STATS_DAYS = 730;

// Новый при каждом запуске, как у сервера genesis: так страница узнаёт о перезапуске.
const INSTANCE = randomBytes(8).toString('hex');
const MAX_AGENTS = 1000;
const MAX_STEP = 1440;

// ---------------------------------------------------------------- календарь

const MONTH_DAYS = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
const MONTH_NAMES = ['январь', 'февраль', 'март', 'апрель', 'май', 'июнь', 'июль', 'август', 'сентябрь', 'октябрь', 'ноябрь', 'декабрь'];
const MONTH_GEN = ['января', 'февраля', 'марта', 'апреля', 'мая', 'июня', 'июля', 'августа', 'сентября', 'октября', 'ноября', 'декабря'];
const MONTH_START = MONTH_DAYS.reduce((acc, d, i) => (acc.push(i === 0 ? 0 : acc[i - 1] + MONTH_DAYS[i - 1]), acc), []);
const SEASON_OF_MONTH = ['winter', 'winter', 'spring', 'spring', 'spring', 'summer', 'summer', 'summer', 'autumn', 'autumn', 'autumn', 'winter'];
const SEASONS = [
  { id: 'spring', name: 'весна', months: [3, 4, 5] },
  { id: 'summer', name: 'лето', months: [6, 7, 8] },
  { id: 'autumn', name: 'осень', months: [9, 10, 11] },
  { id: 'winter', name: 'зима', months: [1, 2, 12] },
];
const SEASON_NAME = Object.fromEntries(SEASONS.map((s) => [s.id, s.name]));

/** «ДД.ММ» → день года от 0. */
function parseStart(raw) {
  const m = /^(\d{1,2})\.(\d{1,2})$/.exec(raw || '');
  if (!m) return 90;
  const month = Math.min(12, Math.max(1, Number(m[2]))) - 1;
  const day = Math.min(MONTH_DAYS[month], Math.max(1, Number(m[1])));
  return MONTH_START[month] + day - 1;
}

/** Календарный день такта 0 (дней с 1 января 1-го года) и его час. */
const DAY0 = parseStart(process.env.GENESIS_START);
const START_HOUR = 6;
const PAST_DAYS = Math.min(1000, Math.max(0, Number.parseInt(process.env.GENESIS_PAST_DAYS ?? '100', 10) || 0));
// Годы мира до сводки: в них живут и сменяются поколения (без сводки по дням).
const HISTORY_YEARS = Math.min(60, Math.max(0, Number.parseInt(process.env.GENESIS_HISTORY_YEARS ?? '50', 10) || 0));
const HISTORY_DAYS = HISTORY_YEARS * 365;
/** Первый день сводки /v1/stats. */
const START_DAY = DAY0 + HISTORY_DAYS;

const monthOf = (doy0) => {
  let m = 11;
  while (MONTH_START[m] > doy0) m--;
  return m;
};
const dayOfTick = (t) => DAY0 + Math.floor((t + START_HOUR * TPH) / TPD);
const minuteOfTick = (t) => (t + START_HOUR * TPH) % TPD;

function dateOfDay(cd) {
  const doy0 = cd % 365;
  const m = monthOf(doy0);
  return { year: Math.floor(cd / 365) + 1, doy: doy0 + 1, month: m + 1, day: doy0 - MONTH_START[m] + 1, season: SEASON_OF_MONTH[m] };
}

const pad2 = (n) => String(n).padStart(2, '0');

/** «12 апреля, 1-й год». */
function dayText(cd) {
  const d = dateOfDay(cd);
  return `${d.day} ${MONTH_GEN[d.month - 1]}, ${d.year}-й год`;
}

/** «12 апреля, 1-й год, 06:00». */
function timeText(tick) {
  const m = minuteOfTick(tick);
  return `${dayText(dayOfTick(tick))}, ${pad2(Math.floor(m / TPH))}:${pad2(m % TPH)}`;
}

function timeOf(tick) {
  const d = dateOfDay(dayOfTick(tick));
  const m = minuteOfTick(tick);
  return { year: d.year, day: d.doy, hour: Math.floor(m / TPH), minute: m % TPH };
}

function dateOut(tick) {
  const cd = dayOfTick(tick);
  const d = dateOfDay(cd);
  const m = minuteOfTick(tick);
  return {
    year: d.year,
    month: d.month,
    day: d.day,
    hour: Math.floor(m / TPH),
    minute: m % TPH,
    day_of_year: d.doy,
    calendar_day: cd,
    season: d.season,
    season_text: SEASON_NAME[d.season],
    text: timeText(tick),
  };
}

function spanText(ticks) {
  const d = Math.floor(ticks / TPD);
  const h = Math.floor((ticks % TPD) / TPH);
  const m = ticks % TPH;
  if (d > 0) return `${d} дн ${h} ч`;
  if (h > 0) return `${h} ч ${m} мин`;
  return `${m} мин`;
}

function plural(n, one, few, many) {
  const d = n % 10;
  const h = n % 100;
  if (h >= 11 && h <= 14) return many;
  if (d === 1) return one;
  if (d >= 2 && d <= 4) return few;
  return many;
}

/** Десятые °C → «+12,5 °C», «−3,0 °C». */
function tempText(deci) {
  const a = Math.abs(Math.round(deci));
  return `${deci < 0 ? '−' : '+'}${Math.floor(a / 10)},${a % 10}\u00a0°C`;
}

// ---------------------------------------------------------------- климат (как packs/base/climates.json)

const CLIMATES = {
  warm_dry_summer: {
    name: 'тёплый, сухое лето',
    monthly_mean: [70, 80, 110, 140, 180, 230, 260, 260, 220, 170, 120, 80],
    diurnal_swing: 60,
    anomaly: 50,
    anomaly_days: 5,
    rain_chance: [350, 320, 280, 230, 150, 60, 20, 30, 100, 220, 320, 360],
    wet_spell: 150,
    rain_mm: [2, 14],
    storm_chance: 250,
    cloud_chance: 250,
    fog_chance: 120,
    heat_wave: { anomaly: 30, mean: 230 },
    freezes: false,
    evaporation: { base: 50, per_deci: 4 },
    water_table: { balance_days: 60, mm_per_dm: 8, max_drop: 42 },
  },
  temperate: {
    name: 'умеренный',
    monthly_mean: [-50, -30, 30, 90, 150, 190, 210, 200, 150, 90, 30, -30],
    diurnal_swing: 50,
    anomaly: 60,
    anomaly_days: 5,
    rain_chance: [300, 280, 280, 300, 320, 330, 320, 300, 280, 300, 320, 320],
    wet_spell: 150,
    rain_mm: [2, 12],
    storm_chance: 200,
    cloud_chance: 350,
    fog_chance: 150,
    heat_wave: { anomaly: 40, mean: 220 },
    freezes: true,
    evaporation: { base: 50, per_deci: 2 },
    water_table: { balance_days: 60, mm_per_dm: 8, max_drop: 15 },
  },
  harsh: {
    name: 'суровый',
    monthly_mean: [-150, -130, -60, 20, 90, 150, 180, 160, 90, 10, -70, -130],
    diurnal_swing: 70,
    anomaly: 70,
    anomaly_days: 6,
    rain_chance: [200, 180, 200, 220, 250, 300, 320, 300, 260, 240, 220, 210],
    wet_spell: 150,
    rain_mm: [1, 10],
    storm_chance: 150,
    cloud_chance: 350,
    fog_chance: 150,
    heat_wave: { anomaly: 40, mean: 200 },
    freezes: true,
    evaporation: { base: 50, per_deci: 2 },
    water_table: { balance_days: 60, mm_per_dm: 8, max_drop: 20 },
  },
};
const CLIMATE_ID = Object.hasOwn(CLIMATES, process.env.GENESIS_CLIMATE || '') ? process.env.GENESIS_CLIMATE : 'warm_dry_summer';
const CL = CLIMATES[CLIMATE_ID];

const WEATHER_KINDS = [
  { id: 'clear', name: 'ясно' },
  { id: 'cloudy', name: 'облачно' },
  { id: 'rain', name: 'дождь' },
  { id: 'storm', name: 'гроза' },
  { id: 'snow', name: 'снег' },
  { id: 'fog', name: 'туман' },
  { id: 'heat', name: 'жара' },
];
const WEATHER_WORD = Object.fromEntries(WEATHER_KINDS.map((k) => [k.id, k.name]));
// Доля суточного размаха, дневной свет и доля лунного света по погоде.
const SWING = { clear: 1, heat: 1, cloudy: 0.5, fog: 0.4, rain: 0.4, storm: 0.4, snow: 0.3 };
const DAY_LIGHT = { clear: 1000, heat: 1000, cloudy: 700, fog: 500, rain: 450, storm: 400, snow: 600 };
const NIGHT_LIGHT = { clear: 1000, heat: 1000, cloudy: 400, fog: 300, rain: 300, storm: 200, snow: 500 };
const TWILIGHT = 30;

const COMFORT_LOW = 150;
const COMFORT_HIGH = 280;
const SHADE_LIGHT = 600;
const SHADE_AIR = 200;
const LAPSE_PER_KM = 65;
const WADE_DEPTH = 3;
const FREEZE_DEPTH = 10;
const STAGNANT_DEPTH = 10;
const STAGNANT_TEMP = 150;

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const rand = mulberry32(42);
const randInt = (n) => Math.floor(rand() * n);
const lerp = (a, b, w) => a + (b - a) * w;
const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

/** Норма климата на день года (от 0, дробный): между серединами месяцев. */
function seasonal(doy) {
  const mid = (m) => MONTH_START[m] + MONTH_DAYS[m] / 2;
  let m = 11;
  while (m >= 0 && mid(m) > doy) m--;
  const a = (m + 12) % 12;
  const b = (a + 1) % 12;
  let span = mid(b) - mid(a);
  let at = doy - mid(a);
  if (span <= 0) span += 365;
  if (at < 0) at += 365;
  return lerp(CL.monthly_mean[a], CL.monthly_mean[b], at / span);
}

/** Плавное отклонение погоды от нормы: узлы раз в anomaly_days дней. */
function anomalyAt(cd) {
  const k = Math.floor(cd / CL.anomaly_days);
  const knot = (i) => (mulberry32(i * 7919 + 13)() * 2 - 1) * CL.anomaly;
  const f = (cd - k * CL.anomaly_days) / CL.anomaly_days;
  const s = f * f * (3 - 2 * f);
  return lerp(knot(k), knot(k + 1), s);
}

const CLIMATE_FIRST = Math.max(0, START_DAY - CL.water_table.balance_days - 10);
const climateDays = [];
const netWater = [];

function makeDay(cd) {
  const prev = climateDays[climateDays.length - 1];
  const prev2 = climateDays[climateDays.length - 2];
  const r = mulberry32(Math.imul(cd + 1, 0x9e3779b1) ^ 0x5bd1e995);
  const doy0 = cd % 365;
  const m = monthOf(doy0);
  const anomaly = anomalyAt(cd);
  const mean = Math.round(seasonal(doy0 + 0.5) + anomaly);
  const wet = r() * 1000 < CL.rain_chance[m] + (prev && prev.wet ? CL.wet_spell : 0);
  let kind;
  if (wet) kind = CL.freezes && mean < 0 ? 'snow' : r() * 1000 < CL.storm_chance ? 'storm' : 'rain';
  else if (mean >= CL.heat_wave.mean && anomaly >= CL.heat_wave.anomaly) kind = 'heat';
  else if (r() * 1000 < CL.cloud_chance) kind = 'cloudy';
  else if (r() * 1000 < CL.fog_chance) kind = 'fog';
  else kind = 'clear';
  const swing = Math.round(CL.diurnal_swing * SWING[kind]);
  const rainMm = wet ? CL.rain_mm[0] + Math.floor(r() * (CL.rain_mm[1] - CL.rain_mm[0] + 1)) : 0;
  const rainFrom = Math.floor(r() * 1200);
  const rainTo = Math.min(TPD, rainFrom + 120 + Math.floor(r() * 360));
  // Уровень воды: испарение и дожди за последние balance_days дней.
  const evap = Math.max(0, mean - CL.evaporation.base) * CL.evaporation.per_deci;
  netWater.push(evap - rainMm * 100);
  const wt = CL.water_table;
  const balance = netWater.slice(-wt.balance_days).reduce((s, v) => s + v, 0);
  const drop = clamp(Math.floor(balance / (wt.mm_per_dm * 100)), 0, wt.max_drop);
  const frost = CL.freezes && mean < -20 && !!prev && prev.mean < -20 && !!prev2 && prev2.mean < -20;
  const snowCover = CL.freezes && (kind === 'snow' || (!!prev && prev.snowCover && mean < 0));
  const dayLen = 720 + 210 * Math.sin((2 * Math.PI * (doy0 - 79)) / 365);
  const sunrise = Math.round(750 - dayLen / 2);
  return {
    cd,
    mean,
    min: mean - swing,
    max: mean + swing,
    swing,
    kind,
    wet,
    rainMm,
    rainFrom,
    rainTo,
    drop,
    frost,
    snowCover,
    sunrise,
    sunset: Math.round(sunrise + dayLen),
    moon: Math.round(500 + 500 * Math.cos((2 * Math.PI * cd) / 29.53)),
  };
}

function dayClimate(cd) {
  if (cd < CLIMATE_FIRST) cd = CLIMATE_FIRST;
  while (CLIMATE_FIRST + climateDays.length <= cd) climateDays.push(makeDay(CLIMATE_FIRST + climateDays.length));
  return climateDays[cd - CLIMATE_FIRST];
}

/** Суточный ход: −1 в 05:00, +1 в 15:00. */
function diurnal(m) {
  if (m >= 300 && m <= 900) return -Math.cos((Math.PI * (m - 300)) / 600);
  return Math.cos((Math.PI * (((m - 900 + TPD) % TPD))) / 840);
}

/** Воздух на высоте 0 в такт, десятые °C; около полуночи один день плавно сменяет другой. */
function airAt(tick) {
  const cd = dayOfTick(tick);
  const m = minuteOfTick(tick);
  const d = dayClimate(cd);
  let mean = d.mean;
  let swing = d.swing;
  if (m >= 1320) {
    const n = dayClimate(cd + 1);
    const w = (m - 1320) / 240;
    mean = lerp(d.mean, n.mean, w);
    swing = lerp(d.swing, n.swing, w);
  } else if (m < 120) {
    const p = dayClimate(cd - 1);
    const w = 0.5 + m / 240;
    mean = lerp(p.mean, d.mean, w);
    swing = lerp(p.swing, d.swing, w);
  }
  return Math.round(mean + swing * diurnal(m));
}

function nowAt(tick) {
  const d = dayClimate(dayOfTick(tick));
  const m = minuteOfTick(tick);
  const full = DAY_LIGHT[d.kind];
  const night = Math.round(((d.moon * 200) / 1000) * (NIGHT_LIGHT[d.kind] / 1000));
  const half = TWILIGHT / 2;
  let light;
  if (m < d.sunrise - half || m >= d.sunset + half) light = night;
  else if (m < d.sunrise + half) light = night + ((full - night) * (m - (d.sunrise - half))) / TWILIGHT;
  else if (m < d.sunset - half) light = full;
  else light = full - ((full - night) * (m - (d.sunset - half))) / TWILIGHT;
  const falling = d.wet && m >= d.rainFrom && m < d.rainTo;
  return {
    day: d,
    air: airAt(tick),
    light: Math.round(clamp(light, 0, 1000)),
    raining: falling && d.kind !== 'snow',
    snowing: falling && d.kind === 'snow',
    storm: falling && d.kind === 'storm',
  };
}

const lapse = (elev) => Math.floor((Math.max(0, elev) * LAPSE_PER_KM) / 10000);

// ---------------------------------------------------------------- растения (как packs/base/plants.json)

const doyOf = (mmdd) => {
  const [m, d] = mmdd.split('-').map(Number);
  return MONTH_START[m - 1] + d - 1;
};

const PLANTS = [
  { id: 'berry_bush', name: 'ягодный куст', kind: 'fruiting', cap: 55, start: '05-25', curve: [['06-01', 0], ['06-25', 400], ['07-25', 1000], ['08-31', 1000], ['09-25', 400], ['10-15', 0]], year: [500, 1500], hunger: 25000, thirst: 15000, shade: 0 },
  { id: 'fruit_tree', name: 'дикая яблоня или груша', kind: 'fruiting', cap: 110, start: '08-15', curve: [['09-01', 0], ['09-25', 800], ['10-15', 1000], ['11-15', 900], ['12-15', 300], ['12-31', 0]], year: [600, 1400], hunger: 30000, thirst: 20000, shade: 30 },
  { id: 'nut_tree', name: 'орешник', kind: 'fruiting', cap: 36, start: '08-01', curve: [['08-25', 0], ['09-20', 600], ['10-15', 1000], ['12-15', 950], ['02-01', 850], ['03-05', 500], ['03-31', 0]], year: [600, 1400], hunger: 50000, thirst: 0, shade: 30 },
  { id: 'roots', name: 'съедобные корни', kind: 'vegetative', cap: 11, curve: [['01-01', 1000]], growth: 74, temp: [30, 80, 250, 320], hunger: 30000, thirst: 0, shade: 0 },
  { id: 'greens', name: 'съедобная зелень', kind: 'vegetative', cap: 15, curve: [['02-20', 0], ['03-15', 700], ['04-15', 1000], ['06-05', 1000], ['07-01', 300], ['07-20', 0]], growth: 1100, temp: [50, 100, 200, 280], hunger: 8000, thirst: 5000, shade: 0 },
  { id: 'tree', name: 'деревья', kind: 'none', cap: 0, hunger: 0, thirst: 0, shade: 30 },
  { id: 'toxic_berries', name: 'ядовитые ягоды', kind: 'fruiting', cap: 55, start: '06-01', curve: [['06-20', 0], ['07-15', 600], ['08-10', 1000], ['09-30', 1000], ['10-25', 300], ['11-10', 0]], year: [500, 1500], hunger: 25000, thirst: 15000, shade: 0 },
  { id: 'mushroom', name: 'съедобные грибы', kind: 'vegetative', cap: 6, curve: [['08-20', 0], ['09-10', 1000], ['11-10', 1000], ['12-01', 0]], growth: 3000, temp: [50, 100, 220, 300], hunger: 15000, thirst: 2000, shade: 0 },
  { id: 'toadstool', name: 'ядовитые грибы', kind: 'vegetative', cap: 6, curve: [['08-20', 0], ['09-10', 1000], ['11-10', 1000], ['12-01', 0]], growth: 3000, temp: [50, 100, 220, 300], hunger: 15000, thirst: 2000, shade: 0 },
  { id: 'grass', name: 'трава со злаками', kind: 'vegetative', cap: 4, curve: [['07-01', 0], ['08-01', 600], ['09-01', 1000], ['10-15', 1000], ['11-30', 300], ['12-15', 0]], growth: 40, temp: [50, 120, 300, 380], hunger: 12000, thirst: 0, shade: 0 },
];
const [BERRY, FRUIT, NUT, ROOTS, GREENS, TREE, TOXIC, MUSHROOM, TOADSTOOL, GRASS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
const NO_PLANT = 255;
const OPERATOR_RELIEF = 25000;
const PLANTS_OUT = PLANTS.map((p, index) => ({ index, id: p.id, name: p.name, kind: p.kind, hunger_relief: p.hunger, thirst_relief: p.thirst, shade: p.shade }));

// ---------------------------------------------------------------- болезни и возраст (как packs/base/diseases.json)

const DISEASES = [
  { id: 'cold', name: 'простуда', kind: 'infection', via: ['contact', 'environment'], contact: 50, season: [3000, 3000, 2000, 1000, 600, 400, 400, 400, 700, 1500, 2500, 3000], intro: 8000, incubation: [24, 72], before: 12, sick: [4, 8], immunity: [60, 120], severity: [100, 300], frailty: 500, symptoms: { energy: 300, hunger: 1100, thirst: 1200, health_loss: 20, fever: 600 } },
  { id: 'fever', name: 'лихорадка', kind: 'infection', via: ['contact', 'environment'], contact: 50, season: [1500, 1500, 1200, 1000, 800, 800, 800, 800, 1000, 1200, 1500, 1500], intro: 800, incubation: [48, 120], before: 24, sick: [7, 14], immunity: [365, 1095], severity: [300, 600], frailty: 800, symptoms: { energy: 600, thirst: 1500, health_loss: 40, fever: 1800 } },
  { id: 'gut_infection', name: 'кишечная инфекция', kind: 'infection', via: ['contact', 'water'], contact: 5, water: 500, incubation: [12, 48], before: 6, sick: [3, 6], immunity: [20, 40], severity: [200, 500], frailty: 600, symptoms: { energy: 300, hunger: 900, thirst: 3000, health_loss: 60, fever: 300, nausea: 800 } },
  { id: 'poisoning', name: 'отравление', kind: 'poisoning', via: ['food'], food: [[6, 500], [8, 700]], incubation: [1, 3], before: 0, sick: [1, 2], immunity: [0, 0], severity: [150, 350], frailty: 600, dose: 40, symptoms: { energy: 500, hunger: 800, thirst: 2500, health_loss: 120, nausea: 1000 } },
  { id: 'wound_infection', name: 'воспаление раны', kind: 'wound_infection', via: ['wound'], wound: 400, incubation: [12, 48], before: 0, sick: [0, 0], immunity: [0, 0], severity: [200, 500], frailty: 700, symptoms: { energy: 300, thirst: 1300, health_loss: 75, fever: 1200 } },
];
const [COLD, FEVER, GUT, POISONING, WOUND] = [0, 1, 2, 3, 4];
const DISEASES_OUT = DISEASES.map((d, index) => ({
  index,
  id: d.id,
  name: d.name,
  kind: d.kind,
  contagious: d.kind === 'infection',
  via: d.via,
  food: (d.food ?? []).map(([s]) => s),
  sick_days: d.sick,
  immunity_days: d.immunity,
}));
const isContagious = (d) => DISEASES[d].kind === 'infection';
/** Во сколько раз учебный сервер чаще мира: заражения рядом, первые случаи, вода. */
const MOCK_CONTACT = 20;
const MOCK_INTRO = 6;
const MOCK_WATER = 20;
/** Шанс пораниться за шаг вниз с обрыва в темноте, ‰: в мире 10, но агенты учебного сервера бродят и ночью. */
const FALL_PERMILLE = 1;
const VISIBLE_SEVERITY = 250;
const FEVER_FELT = 500;
const HUNGRY = 600_000;
// Как мозг v0: что съедено за 12 ч до тошноты (или выпито за 48 ч, если
// подозрительной еды не было), того агент избегает 180 дней — если после
// четверти его трапез тошнило; знакомую еду, виноватую однажды, он ест.
const FOOD_BLAME = 12 * 60;
const WATER_BLAME = 48 * 60;
const MEAL_GAP = 60;
const AVERSE_RISK = 250;
const AVERSION_TICKS = 180 * 1440;
const HUNGER_DESPERATE = 900_000;
const VIA_WORD = {
  contact: 'от другого агента',
  water: 'от стоячей воды',
  wound: 'через рану',
  environment: 'не от другого агента — подхватил сам',
  operator: 'по команде оператора',
};

const TPY = 365 * 1440;
const ELDER_YEARS = 45;
const LIFE_STAGES = [
  { id: 'infant', name: 'младенец', from_years: 0 },
  { id: 'child', name: 'ребёнок', from_years: 3 },
  { id: 'adolescent', name: 'подросток', from_years: 12 },
  { id: 'adult', name: 'взрослый', from_years: 16 },
  { id: 'elder', name: 'пожилой', from_years: 45 },
];
/** Шанс умереть от старости за день, миллионные, с 45 лет по году (как lifecycle.rs). */
const OLD_AGE_HAZARD_PPM = [
  8, 9, 10, 11, 13, 14, 16, 18, 20, 23, 25, 29, 32, 36, 40, 45, 51, 57, 64, 72, 81, 91, 102, 114, 128, 144, 161, 181,
  203, 228, 256, 287, 323, 362, 406, 456, 512, 575, 645, 724, 813, 912, 1024, 1149, 1290, 1448, 1625, 1825, 2048,
  2299, 2580, 2896, 3251, 3649, 4096, 4598, 5161, 5793, 6502, 7298, 8192, 9195, 10321, 11585, 13004, 14596,
];
const stageOf = (age) => [...LIFE_STAGES].reverse().find((st) => age >= st.from_years * TPY);
/** «27 лет», «5 дней». */
function ageText(ticks) {
  const y = Math.floor(ticks / TPY);
  if (y > 0) return `${y} ${plural(y, 'год', 'года', 'лет')}`;
  const d = Math.floor(ticks / 1440);
  return `${d} ${plural(d, 'день', 'дня', 'дней')}`;
}
/** После «в возрасте»: «72 лет», «21 года». */
function ageOfText(ticks) {
  const y = Math.floor(ticks / TPY);
  const one = (n) => n % 10 === 1 && n % 100 !== 11;
  if (y > 0) return `${y} ${one(y) ? 'года' : 'лет'}`;
  const d = Math.floor(ticks / 1440);
  return `${d} ${one(d) ? 'дня' : 'дней'}`;
}
const daysWord = (n) => `${n} ${plural(n, 'день', 'дня', 'дней')}`;
const agentsWord = (n) => `${n} ${plural(n, 'агент', 'агента', 'агентов')}`;
const percentText = (permille) => `${Math.floor((permille + 5) / 10)}\u00a0%`;

// Кривые: урожай — по дням от начала сезона, остальное — по кругу года. ‰.
for (const p of PLANTS) {
  if (p.kind === 'fruiting') {
    p.startDoy = doyOf(p.start);
    p.points = p.curve.map(([md, v]) => [(doyOf(md) - p.startDoy + 365) % 365, v]);
  } else if (p.kind === 'vegetative') {
    p.points = p.curve.map(([md, v]) => [doyOf(md), v]).sort((a, b) => a[0] - b[0]);
  }
}

function curveAt(p, doy0) {
  const pts = p.points;
  if (p.kind === 'fruiting') {
    const t = (doy0 - p.startDoy + 365) % 365;
    if (t < pts[0][0]) return 0;
    for (let i = 1; i < pts.length; i++) {
      if (t <= pts[i][0]) return lerp(pts[i - 1][1], pts[i][1], (t - pts[i - 1][0]) / Math.max(1, pts[i][0] - pts[i - 1][0]));
    }
    return 0;
  }
  if (pts.length === 1) return pts[0][1];
  for (let i = 0; i < pts.length; i++) {
    const a = pts[i];
    const b = pts[(i + 1) % pts.length];
    const span = (b[0] - a[0] + 365) % 365 || 365;
    const at = (doy0 - a[0] + 365) % 365;
    if (at <= span) return lerp(a[1], b[1], at / span);
  }
  return pts[0][1];
}

/** Растёт ли вид при такой средней температуре дня: 0–1. */
function tempFactor(p, mean) {
  const [a, b, c, d] = p.temp;
  if (mean <= a || mean >= d) return 0;
  if (mean < b) return (mean - a) / (b - a);
  if (mean > c) return (d - mean) / (d - c);
  return 1;
}

/** Урожайность года для плодового вида: сезон, начавшийся в этот календарный день. */
function yearFactor(s, cd) {
  const p = PLANTS[s];
  const doy0 = cd % 365;
  const seasonYear = Math.floor(cd / 365) - (doy0 < p.startDoy ? 1 : 0);
  const r = mulberry32(seasonYear * 131 + s * 17 + 5)();
  return (p.year[0] + r * (p.year[1] - p.year[0])) / 1000;
}

// ---------------------------------------------------------------- земля без края: шум на решётке, квадраты 64 × 64

const SEED = 42;
/** Уровень воды, дм: участки не выше него — котловины (около 9 % земли). */
const WATER_LEVEL = 300;
const MAX_ELEV = 1000;
/** Значение шума на уровне воды. */
const NOISE_SHORE = 0.3;

function hash3(a, b, c) {
  let h = Math.imul(a ^ 0x9e3779b9, 0x85ebca6b) ^ Math.imul(b + 0x7f4a7c15, 0xc2b2ae35) ^ Math.imul(c + SEED * 7919 + 1, 0x27d4eb2f);
  h ^= h >>> 15;
  h = Math.imul(h, 0x2c1b3c6d);
  h ^= h >>> 12;
  h = Math.imul(h, 0x297a2d39);
  h ^= h >>> 15;
  return h >>> 0;
}
/** Значение узла решётки 0…1: зависит только от слоя и места, поэтому швов между квадратами нет. */
const lat = (layer, ix, iy) => hash3(ix, iy, layer) / 4294967296;

function vnoise(layer, period, x, y) {
  const fx = x / period;
  const fy = y / period;
  const ix = Math.floor(fx);
  const iy = Math.floor(fy);
  const tx = fx - ix;
  const ty = fy - iy;
  const sx = tx * tx * (3 - 2 * tx);
  const sy = ty * ty * (3 - 2 * ty);
  const a = lat(layer, ix, iy);
  const b = lat(layer, ix + 1, iy);
  const c = lat(layer, ix, iy + 1);
  const d = lat(layer, ix + 1, iy + 1);
  const top = a + (b - a) * sx;
  const bottom = c + (d - c) * sx;
  return top + (bottom - top) * sy;
}

/** Высота участка, дм: три слоя шума (32, 16 и 8 участков, веса 4 : 2 : 1). */
function elevAt(x, y) {
  const v = (4 * vnoise(0, 32, x, y) + 2 * vnoise(1, 16, x, y) + vnoise(2, 8, x, y)) / 7;
  if (v <= NOISE_SHORE) return Math.round(WATER_LEVEL - (NOISE_SHORE - v) * 900);
  const k = (v - NOISE_SHORE) / (1 - NOISE_SHORE);
  return WATER_LEVEL + 1 + Math.round(780 * Math.pow(k, 1.55));
}

function DIRS() {
  return [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]];
}

const inBounds = (x, y) => Math.abs(x) <= MAX_COORD && Math.abs(y) <= MAX_COORD;
// Участок одним числом (для памяти агентов и списков): координаты бывают отрицательными.
const SPAN = 0x4000000;
const HALF = 0x2000000;
const idx = (x, y) => (y + HALF) * SPAN + (x + HALF);
const xOf = (i) => (i % SPAN) - HALF;
const yOf = (i) => Math.floor(i / SPAN) - HALF;
const ckey = (cx, cy) => (cy + 1048576) * 2097152 + (cx + 1048576);

/** Запас вокруг квадрата при создании: расстояние до воды считается до 16 участков. */
const HALO = 17;
const GS = CH + 2 * HALO;
const gElev = new Int32Array(GS * GS);
const gDist = new Uint8Array(GS * GS);
const FAR = 255;
const PATCH_PERIOD = [6, 10, 8, 4, 5, 20, 6, 5, 5, 16].map((p) => p * 1.2);

/** Квадрат земли: неизменная часть (как отдаёт источник) и состояние учебного мира. */
function makeChunk(cx, cy) {
  const x0 = cx * CH - HALO;
  const y0 = cy * CH - HALO;
  for (let gy = 0; gy < GS; gy++) for (let gx = 0; gx < GS; gx++) gElev[gy * GS + gx] = elevAt(x0 + gx, y0 + gy);
  // Шаги (по 8 направлениям) до ближайшей котловины, точно до 16.
  gDist.fill(FAR);
  let front = [];
  for (let g = 0; g < GS * GS; g++) {
    if (gElev[g] > WATER_LEVEL) continue;
    gDist[g] = 0;
    front.push(g);
  }
  for (let d = 1; d <= 16 && front.length > 0; d++) {
    const next = [];
    for (const g of front) {
      const gx = g % GS;
      const gy = (g / GS) | 0;
      for (let dy = -1; dy <= 1; dy++) {
        for (let dx = -1; dx <= 1; dx++) {
          const nx = gx + dx;
          const ny = gy + dy;
          if (nx < 0 || ny < 0 || nx >= GS || ny >= GS) continue;
          const j = ny * GS + nx;
          if (gDist[j] !== FAR) continue;
          gDist[j] = d;
          next.push(j);
        }
      }
    }
    front = next;
  }
  const c = {
    cx,
    cy,
    key: ckey(cx, cy),
    elevation: new Int32Array(CHN),
    /** Глубина котловины в самый влажный день, дм; 0 — всегда суша. */
    basin: new Uint8Array(CHN),
    rugged: new Uint8Array(CHN),
    hillshade: new Uint8Array(CHN),
    species: new Uint8Array(CHN).fill(NO_PLANT),
    richness: new Uint8Array(CHN),
    foodCap: new Uint8Array(CHN),
    toBasin: new Uint8Array(CHN),
    // Состояние: вода этого дня, растения, еда оператора, тропы.
    depth: new Uint8Array(CHN),
    waterFlags: new Uint8Array(CHN),
    plant: new Uint8Array(CHN),
    opFood: new Uint8Array(CHN),
    eatenSeason: new Uint8Array(CHN),
    growAcc: new Float32Array(CHN),
    food: new Uint8Array(CHN),
    trail: new Uint16Array(CHN),
    waterKey: '',
    plantsAt: -1e9,
    touched: false,
    used: 0,
  };
  // Отмывка по Хорну: азимут 315°, высота солнца 45°, прежний вертикальный масштаб.
  const zen = ((90 - 45) * Math.PI) / 180;
  const az = ((360 - 315 + 90) * Math.PI) / 180;
  const patch = (s, x, y, thr) => {
    const v = vnoise(30 + s, PATCH_PERIOD[s], x, y);
    return v >= thr ? 55 + Math.round(((v - thr) / (1 - thr)) * 200) : 0;
  };
  for (let ly = 0; ly < CH; ly++) {
    for (let lx = 0; lx < CH; lx++) {
      const g = (ly + HALO) * GS + lx + HALO;
      const i = ly * CH + lx;
      const x = cx * CH + lx;
      const y = cy * CH + ly;
      const e = gElev[g];
      c.elevation[i] = e;
      c.basin[i] = e <= WATER_LEVEL ? Math.min(WATER_LEVEL - e + 1, 255) : 0;
      c.toBasin[i] = gDist[g];
      // Неровность: насколько участок ниже самого высокого из восьми соседей.
      let top = e;
      for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) top = Math.max(top, gElev[g + dy * GS + dx]);
      c.rugged[i] = Math.min(255, Math.floor(((top - e) * RUGGED_PERMILLE) / 1000));
      const z = (dx, dy) => gElev[g + dy * GS + dx] / 10;
      const dzdx = (z(1, -1) + 2 * z(1, 0) + z(1, 1) - (z(-1, -1) + 2 * z(-1, 0) + z(-1, 1))) / 8;
      const dzdy = (z(-1, 1) + 2 * z(0, 1) + z(1, 1) - (z(-1, -1) + 2 * z(0, -1) + z(1, -1))) / 8;
      const slope = Math.atan(0.6 * Math.hypot(dzdx, dzdy));
      const aspect = Math.atan2(dzdy, -dzdx);
      const hs = Math.cos(zen) * Math.cos(slope) + Math.sin(zen) * Math.sin(slope) * Math.cos(az - aspect);
      c.hillshade[i] = clamp(Math.round(255 * hs), 0, 255);
      if (c.basin[i] > 0) continue;
      // Растения по местам: лес, берега, склоны; остальное — трава.
      const forest = vnoise(21, 18, x, y) * 1000;
      const wd = gDist[g];
      const high = (e - WATER_LEVEL) / (MAX_ELEV - WATER_LEVEL);
      let s = GRASS;
      let rich = 0;
      if (forest >= 650) {
        s = TREE;
        rich = 1 + Math.round((forest - 650) / 2);
      } else if (wd >= 1 && wd <= 6 && (rich = patch(BERRY, x, y, 0.58))) s = BERRY;
      // Ядовитые ягоды растут там же, где ягодные кусты, но реже.
      else if (wd >= 1 && wd <= 6 && (rich = patch(TOXIC, x, y, 0.64))) s = TOXIC;
      else if (forest >= 400 && wd >= 2 && (rich = patch(FRUIT, x, y, 0.7))) s = FRUIT;
      else if (high >= 0.35 && (rich = patch(NUT, x, y, 0.6))) s = NUT;
      else if (forest >= 450 && wd >= 2 && wd <= 10 && (rich = patch(MUSHROOM, x, y, 0.64))) s = MUSHROOM;
      else if (forest >= 450 && wd >= 2 && wd <= 10 && (rich = patch(TOADSTOOL, x, y, 0.66))) s = TOADSTOOL;
      else if (wd >= 1 && wd <= 12 && (rich = patch(GREENS, x, y, 0.6))) s = GREENS;
      else if ((rich = patch(ROOTS, x, y, 0.64))) s = ROOTS;
      else rich = 20 + Math.round(vnoise(9, 20, x, y) * 120);
      c.species[i] = s;
      c.richness[i] = clamp(rich, 1, 255);
      c.foodCap[i] = Math.round((PLANTS[s].cap * c.richness[i]) / 255);
    }
  }
  return c;
}

/** Самое большое, что может дать участок: постоянная каталога, а не обход карты. */
const MAX_FOOD_CAP = PLANTS.reduce((m, p) => Math.max(m, p.cap), 0);

// Квадраты в памяти. Нетронутые и давно не нужные выбрасываются: их всегда можно создать заново.
const chunks = new Map();
const CHUNKS_KEPT = 1200;
let chunkClock = 0;
/** Мир запущен: у квадратов есть вода этого дня и растения (до того — только рельеф). */
let ready = false;
let waterKey = '';
let waterVersion = 0;

function getChunk(cx, cy) {
  const k = ckey(cx, cy);
  let c = chunks.get(k);
  if (!c) {
    c = makeChunk(cx, cy);
    chunks.set(k, c);
    if (chunks.size > CHUNKS_KEPT) dropChunks();
  }
  c.used = ++chunkClock;
  if (ready) {
    if (c.waterKey !== waterKey) waterChunk(c);
    // Спавший квадрат догоняет время: растения — как будто росли всё это время.
    if (tick - c.plantsAt > 90) settlePlants(c);
  }
  return c;
}

function dropChunks() {
  const old = [...chunks.values()].filter((c) => !c.touched && !disc.has(c.key)).sort((a, b) => a.used - b.used);
  for (const c of old.slice(0, 300)) chunks.delete(c.key);
  lastKey = -1;
}

// Участок по числу или по координатам: квадрат и место в нём (LI). Чтение идёт
// как `at(i).depth[LI]`: сначала вызов (он ставит LI), потом индекс.
let LI = 0;
let lastKey = -1;
let lastChunk = null;
function atXY(x, y) {
  const cx = x >> 6;
  const cy = y >> 6;
  LI = ((y & 63) << 6) | (x & 63);
  const k = ckey(cx, cy);
  if (k !== lastKey) {
    lastChunk = getChunk(cx, cy);
    lastKey = k;
  }
  return lastChunk;
}
const at = (i) => atXY(xOf(i), yOf(i));

// ---- слова о расстояниях: участок — 75 м (как mapapi.ts на странице)

const ruNum = (v, digits) => v.toFixed(digits).replace('.', ',');
/** «450 м», «3,2 км», «57 км»: расстояние в участках словами. */
function distText(cells) {
  const m = Math.abs(cells) * CELL_M;
  if (m < 1000) return `${Math.round(m / 5) * 5} м`;
  const km = m / 1000;
  return km < 100 ? `${ruNum(km, 1)} км` : `${Math.round(km)} км`;
}

/** «3,2 км к востоку, 1,1 км к северу от старта»; у самого старта — «у старта». */
/** Стоянка агента, как у genesis: место, ночи и то же словами (поле text). */
function campOut(a) {
  const nights = a.campNights ?? 0;
  const lean = a.leanNights ?? 0;
  const text = `стоянка: ${placeText(a.home.x, a.home.y)}; ночей там — ${nights}; голодных ночей из последних 30 — ${lean}`;
  return { x: a.home.x, y: a.home.y, nights, lean_nights: lean, text };
}

function placeText(x, y) {
  const dx = x - START.x;
  const dy = y - START.y;
  const parts = [];
  if (dx !== 0) parts.push(`${distText(dx)} к ${dx > 0 ? 'востоку' : 'западу'}`);
  if (dy !== 0) parts.push(`${distText(dy)} к ${dy > 0 ? 'югу' : 'северу'}`);
  return parts.length === 0 ? 'у старта' : `${parts.join(', ')} от старта`;
}

/** Старт: участок суши у воды ближе всего к началу координат. */
function findStart() {
  for (let r = 0; r < 400; r++) {
    for (let y = -r; y <= r; y++) {
      for (let x = -r; x <= r; x++) {
        if (Math.max(Math.abs(x), Math.abs(y)) !== r) continue;
        const c = atXY(x, y);
        const d = c.toBasin[LI];
        if (c.basin[LI] === 0 && d >= 3 && d <= 6 && c.species[LI] !== TREE) return { x, y };
      }
    }
  }
  return { x: 0, y: 0 };
}
const START = findStart();

// ---- карта открытий: квадраты и блоки 8 × 8 участков, которые видел хоть один агент

/** Ключ квадрата → { cx, cy, tick, by, mask (8 байт: ряд с севера, бит 0 — запад), changed }. */
const disc = new Map();
/** Версия карты открытий — число открытых блоков. */
let discVersion = 0;
let discBounds = null;
/** Квадраты, открытые за этот такт: о них выйдут события. */
let discNew = [];

function seeBlocks(agentId, x, y, r, t) {
  const bx1 = (x + r) >> 3;
  const by1 = (y + r) >> 3;
  for (let by = (y - r) >> 3; by <= by1; by++) {
    for (let bx = (x - r) >> 3; bx <= bx1; bx++) {
      const cx = bx >> 3;
      const cy = by >> 3;
      const k = ckey(cx, cy);
      let e = disc.get(k);
      if (!e) {
        e = { cx, cy, tick: t, by: agentId, mask: new Uint8Array(BLOCKS), changed: 0 };
        disc.set(k, e);
        discBounds = discBounds
          ? { cx0: Math.min(discBounds.cx0, cx), cy0: Math.min(discBounds.cy0, cy), cx1: Math.max(discBounds.cx1, cx), cy1: Math.max(discBounds.cy1, cy) }
          : { cx0: cx, cy0: cy, cx1: cx, cy1: cy };
        discNew.push(e);
      }
      const bit = 1 << (bx & 7);
      if (e.mask[by & 7] & bit) continue;
      e.mask[by & 7] |= bit;
      discVersion++;
      e.changed = discVersion;
    }
  }
}

/** Как далеко видит агент: днём — восемь участков, в темноте — три. */
const SIGHT_DAY = 8;
const SIGHT_DARK = 3;

// ---- окно переписи: 2 × 2 квадрата вокруг группы; по нему считается сводка по дням

let census = null;
let cellsOf = PLANTS.map(() => []);
/** Сколько участков окна с котловиной глубже k дм. */
let deeper = new Int32Array(256);
let foodPeak = 0;

function setCensus(mx, my) {
  const cx = Math.round(mx / CH) - 1;
  const cy = Math.round(my / CH) - 1;
  if (census && census.cx === cx && census.cy === cy) return;
  census = { cx, cy };
  cellsOf = PLANTS.map(() => []);
  deeper = new Int32Array(256);
  foodPeak = 0;
  for (const c of censusChunks()) {
    for (let li = 0; li < CHN; li++) {
      const s = c.species[li];
      if (s !== NO_PLANT) {
        cellsOf[s].push(idx(c.cx * CH + (li & 63), c.cy * CH + (li >> 6)));
        foodPeak += c.foodCap[li];
      }
      for (let k = 0; k < c.basin[li]; k++) deeper[k]++;
    }
  }
}

function censusChunks() {
  const out = [];
  for (let dy = 0; dy < 2; dy++) for (let dx = 0; dx < 2; dx++) out.push(getChunk(census.cx + dx, census.cy + dy));
  return out;
}
setCensus(START.x, START.y);

// ---------------------------------------------------------------- профиль и паспорт

const FEATURES = [
  'console.add_food',
  'console.clear_food',
  'console.set_regrowth',
  'console.spawn_agent',
  'console.tend_agent',
  'console.infect_agent',
  'console.heal_agent',
  'console.give_ideas',
  'preset.P1',
  'preset.P2',
  'preset.P3',
  'ui.agent_faces',
  'ui.reveal_terrain',
];
const PROFILE_ID = process.env.GENESIS_PROFILE === 'public' ? 'public' : 'personal';
const OFF = new Set((process.env.GENESIS_OFF || '').split(',').map((f) => f.trim()).filter(Boolean));
if (PROFILE_ID === 'public') for (const f of ['preset.P2', 'console.give_ideas', 'console.infect_agent', 'ui.agent_faces', 'ui.reveal_terrain']) OFF.add(f);
const PROFILE = {
  profile_id: PROFILE_ID,
  class: PROFILE_ID,
  version: 1,
  min_core_version: '0.1.0',
  key_id: null,
  features: Object.fromEntries(FEATURES.map((f) => [f, OFF.has(f) ? 'off' : 'on'])),
  presets_allowed: PROFILE_ID === 'public' ? ['P1', 'P3'] : ['P1', 'P2', 'P3'],
  innate_packages_allowed: [],
  lineage_requirements: [],
  forbids: (process.env.GENESIS_FORBID || '').split(',').map((f) => f.trim()).filter(Boolean),
  not_after: null,
};
// Учебный сервер считает хеши через SHA-256, а не BLAKE3 канонического JSON, как genesis.
const fakeHash = (v) => createHash('sha256').update(JSON.stringify(v)).digest('hex');
const BRAIN = { name: 'genesis.brain.v0.associative', version: 12 };
const MANIFEST = {
  format: 'genesis.manifest.v1',
  world: 'first',
  branch: 'main',
  parent: null,
  rng_salt: '0',
  lineage_class: 'research',
  mode: 'C',
  core: { version: '0.1.0', rules_version: 3, format_version: 4, det_profile: 'det-v1', target: 'mock' },
  systems: [{ id: 'genesis.commands', version: 2 }],
  scenario: { preset: null, config: { seed: '42', rng_salt: '0', agent_count: 12, climate: CLIMATE_ID } },
  innate_package: [],
  seed: '42',
  rng: 'chacha8/rand_chacha-0.10/derive-v1',
  plugins: [],
  data_packs: [{ id: 'genesis.base', version: 1, hash: fakeHash({ PLANTS, CLIMATES, DISEASES }) }],
  brain: BRAIN,
  publication_profile: { id: PROFILE.profile_id, class: PROFILE.class, version: 1, hash: fakeHash(PROFILE), features_used: [] },
};

const WORLD = {
  instance: INSTANCE,
  name: 'first',
  seed: 42,
  salt: 0,
  // reveal здесь — для посетителя без ключа; владельцу ответ собирается заново (см. /v1/world).
  map: { cell_m: CELL_M, chunk: CH, block: BLK, start: START, source: SOURCE, fall_drop_dm: FALL_DROP_DM, max_food_cap: MAX_FOOD_CAP, reveal: false },
  rules_version: 3,
  brain: BRAIN,
  created_by: 'genesis mock 0.1.0',
  ticks_per_hour: TPH,
  ticks_per_day: TPD,
  track_ticks: TRACK,
  profile: { id: PROFILE.profile_id, class: PROFILE.class, version: PROFILE.version },
  manifest_hash: fakeHash(MANIFEST),
  calendar: {
    start: { calendar_day: DAY0, hour: START_HOUR, text: timeText(0) },
    days_per_year: 365,
    months: MONTH_NAMES.map((name, m) => ({ name, genitive: MONTH_GEN[m], days: MONTH_DAYS[m], season: SEASON_OF_MONTH[m] })),
    seasons: SEASONS,
  },
  climate: { id: CLIMATE_ID, name: CL.name, freezes: CL.freezes, monthly_mean: CL.monthly_mean, diurnal_swing: CL.diurnal_swing },
  plants: PLANTS_OUT,
  diseases: DISEASES_OUT,
  life_stages: LIFE_STAGES,
  weather_kinds: WEATHER_KINDS,
  temperature: { lapse_per_km: LAPSE_PER_KM, comfort_low: COMFORT_LOW, comfort_high: COMFORT_HIGH, shade_light: SHADE_LIGHT, shade_air: SHADE_AIR },
  water: { wade_depth: WADE_DEPTH, freeze_depth: FREEZE_DEPTH, stagnant_depth: STAGNANT_DEPTH, stagnant_temp: STAGNANT_TEMP },
  stats_max_days: MAX_STATS_DAYS,
};

const NEED_KEY = 'нет ключа доступа: откройте ссылку из окна программы genesis';
const COMMAND_TITLE = {
  add_food: 'добавить еду',
  clear_food: 'убрать еду',
  set_regrowth: 'изменить рост растений',
  spawn_agent: 'новый агент',
  tend_agent: 'позаботиться об агенте',
  infect_agent: 'заразить агента',
  heal_agent: 'вылечить агента',
};
const ACTION_VERB = {
  control_clock: 'управлять ходом времени',
  propose: 'предлагать команды мира',
  confirm: 'подтверждать команды мира',
};

/** Как authorize() в genesis: null — можно, иначе текст отказа по профилю. */
function deniedByProfile(action, commandType) {
  const no = (what) => `профиль публикации «${PROFILE.profile_id}» не разрешает ${what}`;
  if (PROFILE.forbids.includes(action)) return no(ACTION_VERB[action]);
  if (commandType && PROFILE.features[`console.${commandType}`] === 'off') return no(`команду «${COMMAND_TITLE[commandType]}»`);
  return null;
}

// ---------------------------------------------------------------- состояние

/** С этого такта страница «наблюдает» мир: раньше — только сводка по дням. */
const WATCH_START = (HISTORY_DAYS + PAST_DAYS) * TPD;
/** Начало первого дня сводки: до него — годы без сводки. */
const HISTORY_END = HISTORY_DAYS * TPD - START_HOUR * TPH;
let tick = WATCH_START;
let now = nowAt(tick);
let paused = false;
/** Тактов шага, ещё не прожитых на паузе. */
let steps = 0;
let speed = { requested: 365, max: false };
let regrowth = 100;
let nextEventId = 1;
let nextCommandId = 1;
let nextProposalId = 1;

ready = true;

// Вода этого дня: глубина и отметки квадрата, как в /v1/map/live.
const frozenAt = (d, dep) => d.frost && dep > 0 && dep < FREEZE_DEPTH;
const passable = (i) => at(i).depth[LI] <= WADE_DEPTH && !(at(i).waterFlags[LI] & 1);
const drinkable = (i) => at(i).depth[LI] > 0 && !(at(i).waterFlags[LI] & 1);

function waterChunk(c) {
  const d = now.day;
  for (let i = 0; i < CHN; i++) {
    const dep = Math.max(0, c.basin[i] - d.drop);
    c.depth[i] = dep;
    const frozen = frozenAt(d, dep);
    const stagnant = dep > 0 && dep <= STAGNANT_DEPTH && d.mean > STAGNANT_TEMP && !frozen;
    c.waterFlags[i] = (frozen ? 1 : 0) | (stagnant ? 2 : 0) | (d.snowCover && dep === 0 ? 4 : 0);
  }
  c.waterKey = waterKey;
}

/** Вода нового дня: квадраты пересчитываются, когда к ним обращаются. */
function updateWater() {
  const d = now.day;
  const key = `${d.drop}|${d.frost}|${d.snowCover}|${d.mean > STAGNANT_TEMP}`;
  if (key === waterKey) return;
  waterKey = key;
  waterVersion++;
  lastKey = -1;
}

/** Ближайшая вода, которую можно пить, в 48 участках: агент идёт к ней по прямой. */
function waterGoal(a) {
  if (a.goal !== undefined && tick - a.goalAt < 30 && (a.goal === null || drinkable(a.goal))) return a.goal;
  a.goalAt = tick;
  a.goal = null;
  for (let r = 0; r <= 48 && a.goal === null; r++) {
    for (let y = a.y - r; y <= a.y + r && a.goal === null; y++) {
      const edge = Math.abs(y - a.y) === r;
      for (let x = a.x - r; x <= a.x + r; x += edge ? 1 : 2 * r || 1) {
        const c = atXY(x, y);
        if (c.depth[LI] > 0 && !(c.waterFlags[LI] & 1)) {
          a.goal = idx(x, y);
          break;
        }
      }
    }
  }
  return a.goal;
}

/** Шагов от участка до воды, к которой идёт агент; −1 — воды поблизости нет. */
function waterDist(a, x, y) {
  const g = waterGoal(a);
  return g === null ? -1 : Math.max(Math.abs(xOf(g) - x), Math.abs(yOf(g) - y));
}

// Еда: что даёт растение, еда оператора и сколько съедено с плодовых за сезон — по квадратам.
let regrowthKey = '';
let growF = [];
let growRate = [];

/** Растения квадрата за `hours` часов: урожай по сезону, злаки и зелень отрастают. */
function growChunk(c, cd, hours) {
  const key = `${cd}|${hours}|${regrowth}`;
  if (key !== regrowthKey) {
    regrowthKey = key;
    const doy0 = cd % 365;
    const mean = dayClimate(cd).mean;
    growF = PLANTS.map((p, s) => {
      if (p.kind === 'fruiting') return (curveAt(p, doy0) / 1000) * yearFactor(s, cd);
      if (p.kind === 'vegetative') return curveAt(p, doy0) / 1000;
      return 0;
    });
    growRate = PLANTS.map((p) => (p.kind === 'vegetative' ? ((p.growth / 1000) * tempFactor(p, mean) * (regrowth / 100) * hours) / 24 : 0));
  }
  const { species, foodCap, plant, eatenSeason, growAcc, opFood, food } = c;
  for (let i = 0; i < CHN; i++) {
    const s = species[i];
    if (s === NO_PLANT || foodCap[i] === 0) continue;
    const p = PLANTS[s];
    if (p.kind === 'fruiting') {
      plant[i] = clamp(Math.round(foodCap[i] * growF[s]) - eatenSeason[i], 0, MAX_CELL_FOOD);
    } else {
      const target = Math.round(foodCap[i] * growF[s]);
      if (plant[i] < target) {
        growAcc[i] += foodCap[i] * growRate[s];
        while (growAcc[i] >= 1 && plant[i] < target) {
          plant[i]++;
          growAcc[i] -= 1;
        }
        if (plant[i] >= target) growAcc[i] = 0;
      } else if (plant[i] > target) {
        // Не по сезону: увядает понемногу.
        plant[i] = Math.max(target, plant[i] - Math.max(1, Math.round((plant[i] - target) * 0.1 * hours)));
      }
    }
    food[i] = Math.min(MAX_CELL_FOOD, plant[i] + opFood[i]);
  }
  c.plantsAt = tick;
}

/** Спавший квадрат: растения как будто росли всё это время. */
function settlePlants(c) {
  growChunk(c, dayOfTick(tick), 720);
}

/** Квадраты, где сейчас идёт жизнь: окно переписи и всё, что рядом с живыми агентами. */
function activeChunks() {
  const out = new Map();
  for (const c of censusChunks()) out.set(c.key, c);
  for (const a of agents) {
    if (!a.alive) continue;
    for (const cy of [(a.y - 16) >> 6, (a.y + 16) >> 6]) {
      for (const cx of [(a.x - 16) >> 6, (a.x + 16) >> 6]) {
        const k = ckey(cx, cy);
        if (!out.has(k)) out.set(k, getChunk(cx, cy));
      }
    }
  }
  return [...out.values()];
}

function updatePlants(cd, hours) {
  for (const c of activeChunks()) growChunk(c, cd, hours);
  lastKey = -1;
}

/** Новый сезон плодового вида: съеденное с прошлого урожая забыто. */
function newSeason(cd) {
  const doy0 = cd % 365;
  PLANTS.forEach((p, s) => {
    if (p.kind !== 'fruiting' || p.startDoy !== doy0) return;
    for (const c of chunks.values()) {
      if (!c.touched) continue;
      for (let i = 0; i < CHN; i++) if (c.species[i] === s) c.eatenSeason[i] = 0;
    }
  });
}

// ---- группа кочует: стоянка понемногу сдвигается, и агенты держатся рядом с ней

/** На сколько участков в день сдвигается стоянка (GENESIS_ROAM; 0 — стоит на месте). */
const ROAM = Math.max(0, Number.parseFloat(process.env.GENESIS_ROAM ?? '4') || 0);
/** GENESIS_MARCH=40: мир открывается после перехода на столько километров (как «bench --march 40»). */
const MARCH_KM = Math.max(0, Number.parseFloat(process.env.GENESIS_MARCH ?? '0') || 0);
/** GENESIS_MARCH_STAY=1: после перехода группа осталась в его конце, а не вернулась к старту. */
const MARCH_STAY = process.env.GENESIS_MARCH_STAY === '1';
const camp = { x: START.x, y: START.y, dir: 0.35 };

/** Годится ли место для стоянки: суша, вода не дальше 14 участков. */
function campOk(x, y) {
  const c = atXY(x, y);
  return c.basin[LI] === 0 && c.toBasin[LI] <= 14;
}

function roamCamp(stepCells) {
  if (stepCells <= 0) return;
  for (let k = 0; k < 8; k++) {
    const turn = k === 0 ? (rand() - 0.5) * 0.5 : ((k + 1) >> 1) * (k % 2 ? 0.7 : -0.7);
    const dir = camp.dir + turn;
    const x = Math.round(camp.x + Math.cos(dir) * stepCells);
    const y = Math.round(camp.y + Math.sin(dir) * stepCells);
    if (!campOk(x, y)) continue;
    camp.x = x;
    camp.y = y;
    camp.dir = dir;
    return;
  }
}

/** Прошлое мира на карте открытий: где группа уже ходила до открытия страницы. */
function pastDiscovery() {
  const wander = (id, x0, y0, steps, reach) => {
    let x = x0;
    let y = y0;
    for (let k = 0; k < steps; k++) {
      const [dx, dy] = DIRS()[randInt(8)];
      const nx = x + dx * 2;
      const ny = y + dy * 2;
      if (Math.max(Math.abs(nx - x0), Math.abs(ny - y0)) > reach || atXY(nx, ny).basin[LI] > 12) continue;
      x = nx;
      y = ny;
      if (k % 3 === 0) seeBlocks(id, x, y, SIGHT_DAY, 0);
    }
  };
  seeBlocks(1, START.x, START.y, SIGHT_DAY + 4, 0);
  const pastSteps = Math.min(900, PAST_DAYS * 6 + HISTORY_YEARS * 8);
  if (pastSteps > 0) for (let id = 1; id <= 12; id++) wander(id, START.x, START.y, pastSteps, 70);
  // Переход: длинная полоса на восток от старта с вылазками в стороны. Как в
  // «genesis bench --march 40», группа доходит до конца и возвращается к старту;
  // GENESIS_MARCH_STAY=1 — остаётся в конце пути (тогда старт далеко от группы).
  const total = Math.round((MARCH_KM * 1000) / CELL_M);
  let mx = camp.x;
  let my = camp.y;
  for (let done = 0; done < total; ) {
    // Озеро на пути обходим стороной и понемногу возвращаемся на широту старта.
    const back = Math.abs(START.y - my) > 12 ? Math.sign(START.y - my) * 2 : 0;
    let dy = back;
    for (const d of [back, back + 3, back - 3, back + 6, back - 6, back + 9, back - 9]) {
      if (atXY(mx + 6, my + d).basin[LI] !== 0) continue;
      dy = d;
      break;
    }
    mx += 6;
    my += dy;
    done += 6;
    const id = 1 + ((done / 6) % 10);
    seeBlocks(id, mx, my, SIGHT_DAY + 2, 0);
    if (done % 48 === 0) wander(id, mx, my, 60, 30);
  }
  if (total > 0 && MARCH_STAY) {
    [camp.x, camp.y] = landCellNear(mx, my);
    camp.dir = 0;
    seeBlocks(1, camp.x, camp.y, SIGHT_DAY + 4, 0);
  }
  discNew = [];
}

const allEvents = new Map(); // id -> событие (все важности, последние 20 000)
const notable = []; // важность от 1, последние 5 000
const deaths = new Map(); // смерти и их причины — за всё время, как на сервере
let outbox = []; // для потока

const proposals = [];
const commandQueue = [];

// meta — что знает о событии сервер (болезнь, как заразился, причина смерти);
// в JSON событий не уходит, см. publicEvent.
function emit(agent, kind, importance, text, cause = null, extra = {}, meta = null) {
  const ev = { id: nextEventId++, tick, time_text: timeText(tick), agent: agent ? agent.id : null, kind, importance, text, cause, command_id: null, related: [], ...extra };
  if (meta) ev.meta = meta;
  chronEvent(ev);
  storyFrom(ev);
  allEvents.set(ev.id, ev);
  if (allEvents.size > 20000) allEvents.delete(allEvents.keys().next().value);
  if (kind === 'died') {
    for (let c = cause, n = 0; c !== null && n < 20; n++) {
      const e = allEvents.get(c) ?? deaths.get(c);
      if (!e) break;
      deaths.set(e.id, e);
      c = e.cause;
    }
    deaths.set(ev.id, ev);
  }
  if (agent) {
    agent.recent.push(ev);
    if (agent.recent.length > 12) agent.recent.shift();
  }
  if (importance >= 1) {
    notable.push(ev);
    if (notable.length > MAX_EVENTS) notable.shift();
    outbox.push(ev);
  }
  return ev;
}

function landCellNear(cx, cy) {
  for (let r = 0; r < 64; r++) {
    for (let k = 0; k < 40; k++) {
      const x = cx + randInt(2 * r + 1) - r;
      const y = cy + randInt(2 * r + 1) - r;
      if (atXY(x, y).basin[LI] === 0 && atXY(x, y).toBasin[LI] <= 12) return [x, y];
    }
  }
  return [cx, cy];
}

const NEEDS = ['hunger', 'thirst', 'energy', 'cold', 'heat'];

function makeAgent(id, x, y, body) {
  return {
    id,
    x,
    y,
    alive: true,
    asleep: false,
    action: 'idle',
    ...body,
    health: NEED_MAX,
    core: 37000,
    felt: 200,
    wet: 0,
    born: 0,
    generation: 0,
    waterMem: new Set(),
    waterDried: 0,
    foodMem: new Set(),
    foods: new Map(), // вид -> { relief, bites }
    home: null,
    lastDrank: null,
    lastAte: null,
    lastTended: {},
    critical: Object.fromEntries(NEEDS.map((n) => [n, null])),
    criticalSince: {},
    sleepSince: 0,
    recent: [],
    death: null,
    facts: [],
    lost: null,
    healthLoss: 1500,
    spawnEvent: null,
    // Возраст: первые агенты — взрослые 16–35 лет (если мир старый — 16–24).
    ageAtSpawn: (16 + randInt(HISTORY_YEARS > 0 ? 9 : 20)) * TPY + randInt(365) * TPD,
    // Семья: родители, дети, партнёры (id -> { first, last, times, children }).
    mother: null,
    father: null,
    children: [],
    partners: new Map(),
    twin: false,
    births: 0,
    lastBirth: null,
    pregnancy: null, // { conceived, due, father, twins, event, noticed }
    weanAt: null,
    weanedDone: false,
    adultDone: false,
    nursedAt: null,
    nursedBy: null,
    story: [],
    storyOmitted: 0,
    storyOpen: new Map(), // событие -> запись истории, которую дополнит выздоровление
    elder: false,
    ills: [], // { d, stage: incubating | sick | immune, … }
    injury: null,
    aversions: new Map(), // вид -> { since, until, sick, illness }
    badWater: [],
    avoiding: new Map(), // агент -> такт
    meals: new Map(), // вид -> сколько раз ел
    recentMeals: [],
    recentDrinks: [],
  };
}

const coldOf = (a) => clamp((37000 - a.core) * 400, 0, NEED_MAX);
const heatOf = (a) => clamp((a.core - 37000) * 320, 0, NEED_MAX);
const levelOf = (a, need) =>
  need === 'hunger' ? a.hunger : need === 'thirst' ? a.thirst : need === 'energy' ? NEED_MAX - a.energy : need === 'cold' ? coldOf(a) : heatOf(a);

function needOf(a) {
  let best = null;
  let v = 500000;
  for (const n of NEEDS) {
    const l = levelOf(a, n);
    if (l > v) {
      best = n;
      v = l;
    }
  }
  return best;
}

/** Как text::feels в genesis: тепло от жара не считается перегревом. */
function feelsOf(a) {
  const core = a.core - Math.min(feverOf(a), Math.max(0, a.core - 37000));
  if (core < 36500 || a.felt < COMFORT_LOW - 100) return ['freezing', 'мёрзнет'];
  if (core > 37500) return ['overheating', 'перегрев'];
  if (a.felt < COMFORT_LOW) return ['cool', 'прохладно'];
  if (a.felt > COMFORT_HIGH) return ['hot', 'жарко'];
  return ['comfortable', 'комфортно'];
}

const ACTION_TEXT = { move: 'идёт', eat: 'ест', drink: 'пьёт', sleep: 'спит', rest: 'отдыхает' };

/** Где уснул — там стоянка: счёт ночей на одном месте (до 450 м) и ночей впроголодь. */
const updateHome = (a) => {
  const same = a.home && Math.max(Math.abs(a.home.x - a.x), Math.abs(a.home.y - a.y)) <= 6;
  if (!same) [a.campNights, a.leanNights] = [0, 0];
  a.home = same ? a.home : { x: a.x, y: a.y };
  a.campNights = (a.campNights ?? 0) + 1;
  if (a.hunger > 500000) a.leanNights = (a.leanNights ?? 0) + 1;
};

// ---------------------------------------------------------------- болезни, раны, старость (как health.rs и lifecycle.rs)

const between = (lo, hi) => lo + Math.floor(rand() * (hi - lo + 1));
const ageAt = (a, t) => a.ageAtSpawn + Math.max(0, t - a.born);
const illOf = (a, d) => a.ills.find((x) => x.d === d);
const sickIlls = (a) => a.ills.filter((x) => x.stage === 'sick');
const worstSeverity = (a) => sickIlls(a).reduce((m, x) => Math.max(m, x.severity), 0);
const isSick = (a) => a.ills.some((x) => x.stage === 'sick');
const needsHealing = (a) => a.injury !== null || a.ills.some((x) => x.stage !== 'immune');
const looksIll = (a) => worstSeverity(a) >= VISIBLE_SEVERITY || a.injury !== null;
const infectiousWith = (x) => isContagious(x.d) && (x.stage === 'sick' || (x.stage === 'incubating' && tick >= x.infectiousAt));
const isInfectious = (a) => a.ills.some(infectiousWith);
const healTicks = (sev) => Math.max(TPH, Math.floor(((3 * 1000 + 25 * sev) * TPD) / 1000));
/** Наибольшее здоровье в этом возрасте: с 45 лет −0,8 % в год, не ниже половины. */
const maxHealth = (age) => NEED_MAX - Math.min(NEED_MAX / 2, Math.max(0, Math.floor(age / TPY) - ELDER_YEARS) * 8000);
/** Наибольшее здоровье тела: ещё и по его размеру (у новорождённого — пятая часть). */
const bodyMaxHealth = (age) => Math.floor((maxHealth(age) * sizeAt(age)) / 1000);

function injuryNow(inj, t = tick) {
  if (t >= inj.healsAt) return 0;
  const total = Math.max(1, inj.healsAt - inj.since);
  return Math.floor((inj.severity * Math.min(total, inj.healsAt - t)) / total);
}

/** Отметки для карты, как FrameAgent.marks у genesis. */
function marksOf(a) {
  if (!a.alive) return 0;
  return (isSick(a) ? 1 : 0) | (looksIll(a) ? 2 : 0) | (a.injury ? 4 : 0) | (isInfectious(a) ? 8 : 0) | (a.ills.some((x) => x.stage === 'incubating') ? 16 : 0);
}

const feverOf = (a) => sickIlls(a).reduce((m, x) => Math.max(m, Math.floor(((DISEASES[x.d].symptoms.fever ?? 0) * x.severity) / 1000)), 0);

/** Как Health::feeling: сильнейшая болезнь плюс половина остальных. */
function feelingOf(a) {
  const fold = (v) => {
    if (v.length === 0) return 0;
    const m = Math.max(...v);
    return Math.min(1000, m + Math.floor((v.reduce((s, k) => s + k, 0) - m) / 2));
  };
  const ills = sickIlls(a);
  const pain = a.injury ? Math.min(1000, injuryNow(a.injury) + (a.injury.infected ? 200 : 0)) : 0;
  return {
    malaise: fold(ills.map((x) => x.severity)),
    pain,
    nausea: fold(ills.map((x) => Math.floor(((DISEASES[x.d].symptoms.nausea ?? 0) * x.severity) / 1000))),
    fever: feverOf(a) >= FEVER_FELT,
  };
}

/** Слабость, ‰: возраст с 45 лет, голод, остывшее тело, другая болезнь, рана. */
function frailtyOf(a, except) {
  let f = Math.min(750, Math.max(0, Math.floor(ageAt(a, tick) / TPY) - ELDER_YEARS) * 25);
  if (a.hunger > HUNGRY) f += Math.floor(((a.hunger - HUNGRY) * 500) / (NEED_MAX - HUNGRY));
  if (a.core < 36500) f += 200;
  if (a.ills.some((x) => x.stage === 'sick' && x.d !== except)) f += 200;
  if (a.injury) f += 100;
  return Math.min(1000, f);
}

/** Как заразился — в роде агента: «съела», «подхватила сама». */
const viaText = (a, via, species) =>
  via === 'food' ? `${bySex(a, 'съел', 'съела')}: ${PLANTS[species].name}` : via === 'environment' ? `не от другого агента — ${bySex(a, 'подхватил сам', 'подхватила сама')}` : VIA_WORD[via];

function infectedText(a, d, via, species) {
  const how = viaText(a, via, species);
  if (DISEASES[d].kind === 'poisoning') return `агент A${a.id} ${bySex(a, 'отравился', 'отравилась')} (${how})`;
  if (DISEASES[d].kind === 'wound_infection') {
    return via === 'wound' ? `в рану агента A${a.id} попала зараза` : `в рану агента A${a.id} попала зараза (${how})`;
  }
  return `агент A${a.id} ${bySex(a, 'заразился', 'заразилась')}: ${DISEASES[d].name} (${how})`;
}

/** Заражение: скрытый период, потом болезнь. cause — событие, от которого оно. */
function infect(a, d, via, cause = null, species = null) {
  const dis = DISEASES[d];
  const onsetAt = tick + Math.max(1, between(dis.incubation[0] * TPH, dis.incubation[1] * TPH));
  const ev = emit(a, 'infected', 1, infectedText(a, d, via, species), cause, {}, { disease: d, via, species });
  a.ills = a.ills.filter((x) => x.d !== d);
  a.ills.push({ d, stage: 'incubating', infectiousAt: onsetAt - dis.before * TPH, onsetAt, since: null, until: null, severity: 0, dose: 0, infected: ev.id, fellIll: null });
  a.ills.sort((p, q) => p.d - q.d);
  if (today) today.infections[d]++;
  return ev;
}

function fallIll(a, x) {
  const dis = DISEASES[x.d];
  const base = between(dis.severity[0], dis.severity[1]);
  const frail = frailtyOf(a, x.d);
  x.severity = clamp(base + Math.floor((((1000 - base) * frail) / 1000) * (dis.frailty / 1000)) + x.dose, 1, 1000);
  x.stage = 'sick';
  x.since = tick;
  x.until = dis.kind === 'wound_infection' ? Infinity : tick + between(dis.sick[0] * TPD, dis.sick[1] * TPD);
  x.fellIll = emit(a, 'fell_ill', 2, `агент A${a.id} ${bySex(a, 'заболел', 'заболела')}: ${dis.name}, тяжесть ${percentText(x.severity)}`, x.infected, {}, { disease: x.d, severity: x.severity }).id;
  if (dis.symptoms.nausea) learnAversion(a, x);
}

/** Как мозг агента: тошнит — значит, виновато съеденное и выпитое незадолго до того. */
function learnAversion(a, x) {
  const blamed = new Set(a.recentMeals.filter((m) => tick - m.tick <= FOOD_BLAME).map((m) => m.species));
  for (const s of blamed) {
    const v = a.aversions.get(s) ?? { sick: 0 };
    a.aversions.set(s, { since: tick, sick: v.sick + 1, illness: x.d });
  }
  if (blamed.size > 0) return;
  for (const w of a.recentDrinks) {
    if (tick - w.tick > WATER_BLAME) continue;
    a.badWater = a.badWater.filter((b) => b.x !== w.x || b.y !== w.y);
    a.badWater.push({ x: w.x, y: w.y, since: tick, until: tick + AVERSION_TICKS, illness: x.d });
  }
}

/** До какого такта агент избегает вида; 0 — не избегает. */
function aversionUntil(a, s) {
  const v = a.aversions.get(s);
  if (!v || v.sick * 1000 < AVERSE_RISK * Math.max(1, a.meals.get(s) ?? 0)) return 0;
  const until = v.since + AVERSION_TICKS * 2 ** Math.min(4, v.sick - 1);
  return until > tick ? until : 0;
}

/** Выздоровление: иммунитет, если он у болезни есть (у слабого короче). */
function recover(a, x) {
  const dis = DISEASES[x.d];
  emit(a, 'recovered', 1, `агент A${a.id} ${bySex(a, 'выздоровел', 'выздоровела')}: ${dis.name}`, x.fellIll, {}, { disease: x.d });
  if (today) today.recoveries[x.d]++;
  if (dis.immunity[1] === 0) {
    a.ills = a.ills.filter((y) => y !== x);
    return;
  }
  const frail = frailtyOf(a, x.d);
  const days = between(dis.immunity[0], dis.immunity[1]);
  x.stage = 'immune';
  x.until = tick + Math.max(1, Math.floor((days * TPD * (1000 - frail / 2)) / 1000));
  x.since = null;
  x.severity = 0;
}

function injure(a, severity) {
  const ev = emit(a, 'injured', 2, `агент A${a.id} ${bySex(a, 'поранился', 'поранилась')}, тяжесть ${percentText(severity)}`, null, {}, { severity });
  if (a.injury) {
    // Новая рана поверх открытой складывается с ней.
    const sev = Math.min(1000, injuryNow(a.injury) + severity);
    a.injury = { ...a.injury, severity: sev, since: tick, healsAt: tick + healTicks(sev), event: ev.id };
  } else {
    a.injury = { severity, since: tick, healsAt: tick + healTicks(severity), infected: false, event: ev.id, walked: 0 };
  }
  if (today) today.injuries++;
}

function healWound(a) {
  const inj = a.injury;
  if (!inj) return;
  a.injury = null;
  emit(a, 'wound_healed', 1, `у агента A${a.id} зажила рана`, inj.event);
  // Воспаление раны кончается вместе с ней.
  const w = illOf(a, WOUND);
  if (w && w.stage === 'sick') recover(a, w);
  else if (w && w.stage === 'incubating') a.ills = a.ills.filter((y) => y !== w);
}

function becomeElder(a) {
  a.elder = true;
  emit(a, 'became_elder', 1, `агент A${a.id}: исполнилось 45 лет, начинается старость`, null, {}, {});
}

/** Ближайшее, что само случится со здоровьем агента: такт и что сделать. */
function nextHealth(a) {
  if (!a.alive) return null;
  let best = null;
  const take = (t, fn) => {
    if (best === null || t < best.t) best = { t, fn };
  };
  for (const x of a.ills) {
    if (x.stage === 'incubating') take(x.onsetAt, () => fallIll(a, x));
    else if (x.stage === 'sick' && Number.isFinite(x.until)) take(x.until, () => recover(a, x));
    else if (x.stage === 'immune') take(x.until, () => (a.ills = a.ills.filter((y) => y !== x)));
  }
  if (a.injury) take(a.injury.healsAt, () => healWound(a));
  if (!a.elder) take(a.born + Math.max(0, ELDER_YEARS * TPY - a.ageAtSpawn), () => becomeElder(a));
  return best;
}

/** Всё, что должно было случиться к такту t, по порядку времени у всех агентов. */
function settleAll(t, who = agents) {
  for (let n = 0; n < 10000; n++) {
    let best = null;
    for (const a of who) {
      const nx = nextHealth(a);
      if (nx && nx.t <= t && (best === null || nx.t < best.t)) best = nx;
    }
    if (!best) return;
    tick = Math.max(tick, best.t);
    best.fn();
  }
}

/** Признаки болезней и кровь из свежей тяжёлой раны: за такт. */
function suffer(a) {
  let loss = 0;
  for (const x of sickIlls(a)) {
    const sy = DISEASES[x.d].symptoms;
    const k = x.severity / 1000;
    a.hunger = Math.min(NEED_MAX, a.hunger + Math.round((260 * ((sy.hunger ?? 1000) - 1000) * k) / 1000));
    a.thirst = Math.min(NEED_MAX, a.thirst + Math.round((520 * ((sy.thirst ?? 1000) - 1000) * k) / 1000));
    if (!a.asleep) a.energy = Math.max(0, a.energy - Math.round((420 * (sy.energy ?? 0) * k) / 1000));
    loss += sy.health_loss * k;
  }
  if (a.injury) {
    const now = injuryNow(a.injury);
    if (now > 500) loss += (40 * (now - 500)) / 500;
    // Во сне и в отдыхе рана заживает вдвое быстрее, при голоде и воспалении — медленнее.
    if (a.asleep || a.action === 'rest') a.injury.healsAt -= 1;
    else if ((a.hunger > HUNGRY || a.injury.infected) && tick % 2 === 0) a.injury.healsAt += 1;
  }
  a.health = Math.max(0, a.health - Math.round(loss));
}

/** Заражение рядом: заразный в той же или соседней клетке. */
function spreadContact() {
  const living = agents.filter((a) => a.alive);
  const month = dateOfDay(dayOfTick(tick)).month - 1;
  for (const s of living) {
    for (const x of s.ills) {
      if (!infectiousWith(x)) continue;
      const dis = DISEASES[x.d];
      for (const b of living) {
        if (b === s || Math.max(Math.abs(b.x - s.x), Math.abs(b.y - s.y)) > 1 || illOf(b, x.d)) continue;
        const sleep = s.asleep && b.asleep ? 2 : b.asleep ? 0.5 : 1;
        const ppm = dis.contact * ((dis.season?.[month] ?? 1000) / 1000) * sleep * MOCK_CONTACT;
        if (rand() * 1e6 < ppm) infect(b, x.d, 'contact', x.infected);
      }
    }
  }
}

/** Первые случаи (агент подхватил сам): раз в день, в полдень. */
function introduce() {
  const month = dateOfDay(dayOfTick(tick)).month - 1;
  for (const d of [COLD, FEVER]) {
    const dis = DISEASES[d];
    if (rand() * 1e6 >= dis.intro * (dis.season[month] / 1000) * MOCK_INTRO) continue;
    const pool = agents.filter((a) => a.alive && !a.asleep && !illOf(a, d));
    if (pool.length) infect(pool[randInt(pool.length)], d, 'environment');
  }
}

/** Отравление: каждая съеденная единица ядовитого вида — со своим шансом. */
function poisonFrom(a, species) {
  DISEASES.forEach((dis, d) => {
    const src = dis.food?.find(([s]) => s === species);
    if (!src || rand() * 1000 >= src[1]) return;
    const x = illOf(a, d);
    if (!x) infect(a, d, 'food', null, species);
    else if (x.stage === 'incubating') x.dose += dis.dose ?? 0;
    else if (x.stage === 'sick') x.severity = Math.min(1000, x.severity + (dis.dose ?? 0));
  });
}

/** В 23:59: воспаление раны, на которой много ходили, и старость. */
function dayEndHealth() {
  for (const a of agents) {
    if (!a.alive) continue;
    if (a.injury) {
      const { walked, infected, event } = a.injury;
      a.injury.walked = 0;
      if (walked > 120 && !infected && !illOf(a, WOUND) && rand() * 1000 < DISEASES[WOUND].wound) {
        infect(a, WOUND, 'wound', event);
        a.injury.infected = true;
      }
    }
    const years = Math.floor(ageAt(a, tick) / TPY);
    if (years >= ELDER_YEARS && rand() * 1e6 < OLD_AGE_HAZARD_PPM[Math.min(OLD_AGE_HAZARD_PPM.length - 1, years - ELDER_YEARS)]) die(a, 'old_age');
  }
}

/** Отходит от того, кто выглядит больным (в двух клетках). */
function avoidIll(a) {
  if (looksIll(a)) return false;
  const ill = agents.find((b) => b !== a && b.alive && looksIll(b) && Math.max(Math.abs(b.x - a.x), Math.abs(b.y - a.y)) <= 2);
  if (!ill || rand() < 0.3) return false;
  a.avoiding.set(ill.id, tick);
  randomStep(a, (x, y) => Math.max(Math.abs(ill.x - x), Math.abs(ill.y - y)) + rand() * 0.3);
  return true;
}

const averse = (a, s) => a.hunger < HUNGER_DESPERATE && aversionUntil(a, s) > 0;
/** Можно ли агенту есть здесь: еду оператора — всегда, растение — если не помнит, что от него плохо. */
const canEat = (a, i) => at(i).food[LI] > 0 && (at(i).opFood[LI] > 0 || !averse(a, at(i).species[LI]));

function infectCheck(a, id) {
  const d = DISEASES.findIndex((x) => x.id === id);
  if (d < 0) return 'такой болезни нет';
  const x = illOf(a, d);
  if (x && x.stage === 'immune') return 'у агента иммунитет к этой болезни';
  if (x) return 'агент уже заражён этой болезнью или болен ею';
  if (DISEASES[d].kind === 'wound_infection' && !a.injury) return 'у агента нет раны, воспалиться нечему';
  return null;
}

/** Здоровье глазами наблюдателя, как condition в /v1/agents/{id}. */
function conditionOut(a) {
  const f = feelingOf(a);
  const illnesses = a.ills
    .filter((x) => x.stage !== 'immune')
    .map((x) => {
      const dis = DISEASES[x.d];
      const out = { disease: x.d, id: dis.id, name: dis.name, stage: x.stage, onset_tick: null, since_tick: null, until_tick: null, severity: null, day: null, days: null, infectious: infectiousWith(x), infected_event: x.infected, fell_ill_event: x.fellIll, text: '' };
      if (x.stage === 'incubating') {
        out.onset_tick = x.onsetAt;
        out.text = out.infectious ? 'скрытый период, уже заразен' : 'скрытый период';
      } else {
        const day = Math.floor((tick - x.since) / TPD) + 1;
        Object.assign(out, { since_tick: x.since, severity: x.severity, day });
        if (Number.isFinite(x.until)) {
          const days = Math.max(day, Math.ceil((x.until - x.since) / TPD));
          Object.assign(out, { until_tick: x.until, days, text: `болеет, ${day}-й день из ~${days}` });
        } else out.text = `болеет, ${day}-й день; пройдёт, когда заживёт рана`;
      }
      return out;
    });
  const immunities = a.ills
    .filter((x) => x.stage === 'immune')
    .map((x) => ({ disease: x.d, id: DISEASES[x.d].id, name: DISEASES[x.d].name, until_tick: x.until, text: `иммунитет до ${dayText(dayOfTick(x.until))}` }));
  let injury = null;
  if (a.injury) {
    const i = a.injury;
    const daysLeft = Math.floor((Math.max(0, i.healsAt - tick) + TPD / 2) / TPD);
    const when = daysLeft === 0 ? 'скоро заживёт' : `заживёт примерно через ${daysWord(daysLeft)}`;
    // Воспалилась — когда воспаление раны уже идёт; до того в рану только попала зараза.
    const festers = a.ills.some((x) => x.d === WOUND && x.stage === 'sick');
    const what = festers ? 'рана воспалилась' : i.infected ? 'в рану попала зараза' : 'рана';
    injury = { severity: i.severity, severity_now: injuryNow(i), since_tick: i.since, heals_tick: i.healsAt, days_left: daysLeft, infected: i.infected, event: i.event, text: `${what}, ${when}` };
  }
  const parts = [];
  const names = (stage) => illnesses.filter((x) => x.stage === stage).map((x) => x.name);
  if (names('sick').length) parts.push(`болен: ${names('sick').join(', ')}`);
  if (names('incubating').length) parts.push(`заражён: ${names('incubating').join(', ')}, признаков ещё нет`);
  if (a.injury) parts.push('ранен');
  const m = marksOf(a);
  return {
    malaise: f.malaise,
    pain: f.pain,
    nausea: f.nausea,
    fever: f.fever,
    sick: (m & 1) !== 0,
    looks_ill: (m & 2) !== 0,
    infectious: (m & 8) !== 0,
    illnesses,
    immunities,
    injury,
    text: parts.length ? parts.join('; ') : 'здоров',
  };
}

function afterSick(d, t) {
  const date = dayText(dayOfTick(t));
  if (d === null || d === undefined) return `после того как ему стало плохо ${date}`;
  return DISEASES[d].kind === 'poisoning' ? `после отравления ${date}` : `после болезни (${DISEASES[d].name}) ${date}`;
}

/** Факты «Почему?» о болезнях и ране умершего, как health_facts у genesis. */
function healthFacts(a) {
  const facts = [];
  for (const x of a.ills) {
    const dis = DISEASES[x.d];
    if (x.stage === 'sick') facts.push(`Болезнь: ${dis.name}, тяжесть ${percentText(x.severity)}; ${bySex(a, 'заболел', 'заболела')} ${timeText(x.since)}, за ${spanText(tick - x.since)} до смерти.`);
    else if (x.stage === 'incubating') facts.push(`${bySex(a, 'Заражён', 'Заражена')}: ${dis.name}, признаков ещё не было.`);
    else continue;
    const i = infections.get(x.infected);
    if (!i) continue;
    const at = timeText(i.tick);
    const caught = bySex(a, 'Заразился', 'Заразилась');
    if (i.via === 'contact') facts.push(i.from !== null ? `${caught} ${at}: от агента A${i.from}.` : `${caught} ${at}: от другого агента.`);
    else if (i.via === 'food') facts.push(`${bySex(a, 'Отравился', 'Отравилась')} ${at}: ${bySex(a, 'съел', 'съела')} ${PLANTS[i.species].name}.`);
    else if (i.via === 'wound') facts.push(`Зараза попала в рану ${at}.`);
    else facts.push(`${caught} ${at}: ${viaText(a, i.via, i.species)}.`);
  }
  if (a.injury) {
    const i = a.injury;
    facts.push(`Рана: тяжесть ${percentText(i.severity)} (перед смертью ${percentText(injuryNow(i))}); ${bySex(a, 'поранился', 'поранилась')} ${timeText(i.since)}, за ${spanText(tick - i.since)} до смерти.`);
  }
  return facts;
}

// ---------------------------------------------------------------- летопись и слой болезней (как history.rs у genesis)

const EPIDEMIC_SICK = 3;
const HEAT_DAYS = 3;
const FROST_DAYS = 3;
const DROUGHT_START = 500;
const DROUGHT_END = 600;
const FAMINE_START = 300;
const FAMINE_END = 100;
const CHRONICLE_KEPT = 5000;
const INFECTIONS_FOR = 60 * TPD;
/** Заражения за последние 60 дней: id события infected → кто, чем, как, от кого. */
const infections = new Map();
const chron = {
  entries: [],
  nextId: 1,
  seen: new Set(),
  caught: new Map(),
  open: new Map(),
  sick: new Map(),
  epidemics: new Map(),
  elderSeen: false,
  hungry: new Set(),
  hungryToday: new Set(),
  famine: null,
  heat: null,
  frost: null,
  drought: null,
  lastDay: null,
  life: { firstBirth: false, firstTwins: false, twinsEntry: null, firstGrandchild: false, worldBorn: false, peak: null, recordWritten: 0, halved: false, lastAlive: 0, foundersDead: 0 },
};
/** Последний такт календарного дня. */
const dayEndTick = (cd) => (cd - DAY0 + 1) * TPD - START_HOUR * TPH - 1;

function chronAdd(t, kind, text, agent = null, event = null, disease = null) {
  const day = dayOfTick(t);
  chron.entries.push({ id: chron.nextId++, tick: t, day, date_text: dayText(day), kind, text, agent, event, disease });
  if (chron.entries.length > CHRONICLE_KEPT) chron.entries.shift();
}

/** Больных болезнью d снова нет — эпидемия кончилась. */
function chronWell(a, d, t, event) {
  const sick = chron.sick.get(d);
  if (!sick) return;
  sick.delete(a);
  if (sick.size > 0) return;
  const ep = chron.epidemics.get(d);
  if (!ep) return;
  chron.epidemics.delete(d);
  const lasted = Math.max(1, Math.ceil((t - ep.start) / TPD));
  const n = ep.agents.size;
  const died = ep.deaths ? ` (из них ${plural(ep.deaths, 'умер', 'умерли', 'умерли')} ${ep.deaths})` : '';
  chronAdd(t, 'epidemic_end', `Эпидемия кончилась: ${DISEASES[d].name}. Она длилась ${daysWord(lasted)}, ${plural(n, 'переболел', 'переболели', 'переболели')} ${agentsWord(n)}${died}, больше всего больных сразу — ${ep.peak}.`, null, event, d);
}

/** Событие мира — в летопись и в слой болезней. */
function chronEvent(ev) {
  const a = ev.agent;
  const m = ev.meta ?? {};
  if (a === null) return;
  if (ev.kind === 'infected') {
    chron.caught.set(ev.id, { tick: ev.tick, via: m.via, species: m.species });
    for (const [id, c] of chron.caught) if (c.tick < ev.tick - INFECTIONS_FOR) chron.caught.delete(id);
    const from = m.via === 'contact' ? infections.get(ev.cause)?.agent ?? null : null;
    infections.set(ev.id, { event: ev.id, tick: ev.tick, agent: a, disease: m.disease, via: m.via, from, species: m.via === 'food' ? m.species : null });
    for (const [id, i] of infections) {
      if (i.tick >= ev.tick - INFECTIONS_FOR) break;
      infections.delete(id);
    }
  } else if (ev.kind === 'fell_ill') {
    const d = m.disease;
    const c = chron.caught.get(ev.cause);
    chron.caught.delete(ev.cause);
    if (!chron.seen.has(d)) {
      chron.seen.add(d);
      const how = c ? ` (${viaText(byId(a), c.via, c.species)})` : '';
      chronAdd(ev.tick, 'first_case', `Впервые в мире: ${DISEASES[d].name}. ${bySex(byId(a), 'Заболел', 'Заболела')} агент A${a}${how}.`, a, ev.id, d);
    }
    chron.open.set(ev.id, { a, d });
    const sick = chron.sick.get(d) ?? new Set();
    sick.add(a);
    chron.sick.set(d, sick);
    const ep = chron.epidemics.get(d);
    if (ep) {
      ep.agents.add(a);
      ep.peak = Math.max(ep.peak, sick.size);
    } else if (sick.size >= EPIDEMIC_SICK && isContagious(d)) {
      chron.epidemics.set(d, { start: ev.tick, agents: new Set(sick), peak: sick.size, deaths: 0 });
      const n = sick.size;
      chronAdd(ev.tick, 'epidemic_start', `Началась эпидемия: ${DISEASES[d].name} — ${plural(n, 'болен', 'больны', 'больны')} ${agentsWord(n)} сразу.`, null, ev.id, d);
    }
  } else if (ev.kind === 'recovered') {
    const o = chron.open.get(ev.cause);
    if (o) {
      chron.open.delete(ev.cause);
      chronWell(o.a, o.d, ev.tick, ev.id);
    }
  } else if (ev.kind === 'died') {
    const illness = m.cause === 'illness' ? chron.open.get(ev.cause)?.d ?? null : null;
    for (const [id, o] of [...chron.open]) {
      if (o.a !== a) continue;
      chron.open.delete(id);
      if (o.d === illness && chron.epidemics.has(o.d)) chron.epidemics.get(o.d).deaths++;
      chronWell(a, o.d, ev.tick, ev.id);
    }
    chron.hungry.delete(a);
    if (m.cause === 'starvation' && chron.famine) chron.famine.deaths++;
    const what = illness !== null ? ` (${DISEASES[illness].name})` : '';
    m.disease = illness;
    const who = byId(a);
    let text = `Агент A${a} ${bySex(who, 'умер', 'умерла')} ${DEATH_WORD[m.cause]}${what} в возрасте ${ageOfText(m.age)}`;
    const kids = m.children ?? [];
    if (m.cause === 'childbirth' && kids.length) text += kids.length === 1 ? `; ребёнок — A${kids[0]}` : `; дети — ${names(kids)}`;
    chronAdd(ev.tick, m.cause === 'childbirth' ? 'maternal_death' : 'death', `${text}.`, a, ev.id, illness);
    if (who && founderOf(who)) {
      chron.life.foundersDead++;
      if (chron.life.foundersDead === agents.filter(founderOf).length) {
        chronAdd(ev.tick, 'last_founder_died', `Из первых агентов мира не осталось никого: ${bySex(who, 'последним умер', 'последней умерла')} A${a}, в возрасте ${ageOfText(m.age)}.`, a, ev.id);
      }
    }
    chronPopulation(ev.tick);
  } else if (ev.kind === 'born') {
    chronBorn(ev);
  } else if (ev.kind === 'became_elder' && !chron.elderSeen) {
    chron.elderSeen = true;
    chronAdd(ev.tick, 'first_elder', `Впервые агент дожил до старости: агенту A${a} исполнилось 45 лет.`, a, ev.id);
  } else if (ev.kind === 'need_critical' && m.need === 'hunger') {
    chron.hungry.add(a);
    chron.hungryToday.add(a);
  } else if (ev.kind === 'need_relieved' && m.need === 'hunger') {
    chron.hungry.delete(a);
  }
}

/** «с 3 по 7 июля, 2-й год». */
function dayRange(first, last) {
  const a = dateOfDay(first);
  const b = dateOfDay(last);
  if (first === last) return dayText(first);
  if (a.year !== b.year) return `с ${dayText(first)}, по ${dayText(last)}`;
  if (a.month === b.month) return `с ${a.day} по ${b.day} ${MONTH_GEN[b.month - 1]}, ${b.year}-й год`;
  return `с ${a.day} ${MONTH_GEN[a.month - 1]} по ${b.day} ${MONTH_GEN[b.month - 1]}, ${b.year}-й год`;
}

/** Серия отмеченных дней; возвращает только что кончившуюся. */
function streak(key, marked, day, value, pick) {
  const s = chron[key];
  if (s && marked && day === s.last + 1) {
    s.last = day;
    s.extreme = pick(s.extreme, value);
    return null;
  }
  chron[key] = marked ? { first: day, last: day, extreme: value } : null;
  return s;
}

/** Запись прошедшего дня — после событий этого дня. */
function chronDay(rec) {
  if (chron.lastDay !== null && rec.day <= chron.lastDay) return;
  chron.lastDay = rec.day;
  const t = dayEndTick(rec.day);
  const died = Object.values(rec.deaths).reduce((s, n) => s + n, 0);
  const living = Math.max(1, rec.alive + died);
  const hungry = chron.hungryToday.size;
  const share = Math.floor((hungry * 1000) / living);
  if (!chron.famine && hungry >= 2 && share >= FAMINE_START) {
    chron.famine = { first: rec.day, deaths: 0 };
    chronAdd(t, 'famine_start', `Голод: за день критически ${plural(hungry, 'голодал', 'голодали', 'голодали')} ${agentsWord(hungry)} из ${living}.`);
  } else if (chron.famine && share < FAMINE_END) {
    const f = chron.famine;
    chron.famine = null;
    const deaths = f.deaths ? `от голода ${plural(f.deaths, 'умер', 'умерли', 'умерли')} ${agentsWord(f.deaths)}` : 'никто не умер от голода';
    chronAdd(t, 'famine_end', `Голод кончился. Он длился ${daysWord(rec.day - f.first)}, ${deaths}.`);
  }
  chron.hungryToday = new Set(chron.hungry);
  // Жара и морозы — в день, когда серия кончилась.
  const hot = streak('heat', rec.weather === 'heat', rec.day, rec.temp_max, Math.max);
  if (hot && hot.last - hot.first + 1 >= HEAT_DAYS) {
    chronAdd(t, 'heat_wave', `Жара: ${dayRange(hot.first, hot.last)}, ${daysWord(hot.last - hot.first + 1)} подряд, до ${tempText(hot.extreme)}.`);
  }
  const cold = streak('frost', rec.temp_min < 0, rec.day, rec.temp_min, Math.min);
  if (cold && cold.last - cold.first + 1 >= FROST_DAYS) {
    chronAdd(t, 'frost', `Морозы: ${dayRange(cold.first, cold.last)}, ${daysWord(cold.last - cold.first + 1)} подряд ниже нуля, до ${tempText(cold.extreme)}.`);
  }
  if (rec.basin_cells > 0) {
    const water = rec.water_share;
    if (!chron.drought && water < DROUGHT_START) {
      chron.drought = { first: rec.day, lowest: water };
      chronAdd(t, 'drought_start', `Засуха: воды вокруг группы осталось меньше половины — ${Math.floor(water / 10)}\u00a0%.`);
    } else if (chron.drought && water >= DROUGHT_END) {
      const dr = chron.drought;
      chron.drought = null;
      chronAdd(t, 'drought_end', `Засуха кончилась: воды снова ${Math.floor(water / 10)}\u00a0%. Она длилась ${daysWord(rec.day - dr.first)}; меньше всего воды было ${Math.floor(dr.lowest / 10)}\u00a0%.`);
    } else if (chron.drought) chron.drought.lowest = Math.min(chron.drought.lowest, water);
  }
}

/** /v1/chronicle: записи с id меньше before, новые первыми, по временам года. */
function chronicleOut(before, limit) {
  const all = chron.entries;
  let end = all.findIndex((e) => e.id >= before);
  if (end < 0) end = all.length;
  const start = Math.max(0, end - limit);
  const picked = all.slice(start, end).reverse();
  const seasons = [];
  for (const e of picked) {
    const d = dateOfDay(e.day);
    // Зима — год своего января.
    const year = d.month === 12 ? d.year + 1 : d.year;
    const key = `${year}-${d.season}`;
    if (seasons.length === 0 || seasons[seasons.length - 1].key !== key) {
      const name = SEASON_NAME[d.season];
      const head = name[0].toUpperCase() + name.slice(1);
      const title = d.season === 'winter' && year > 1 ? `${head}, ${year - 1}-й — ${year}-й год` : `${head}, ${year}-й год`;
      seasons.push({ key, year, season: d.season, title, entries: [] });
    }
    seasons[seasons.length - 1].entries.push(e);
  }
  return { seasons, next_before: start > 0 && picked.length ? picked[picked.length - 1].id : null, total: all.length };
}

/** /v1/layers/disease. */
function diseaseLayer(days) {
  const from = Math.max(0, tick - days * TPD);
  const list = [...infections.values()].filter((i) => i.tick >= from).slice(-1000);
  const ids = new Set(agents.filter((a) => a.alive && needsHealing(a)).map((a) => a.id));
  for (const i of list) {
    ids.add(i.agent);
    if (i.from !== null) ids.add(i.from);
  }
  const out = [...ids]
    .sort((p, q) => p - q)
    .map((id) => agents.find((a) => a.id === id))
    .filter(Boolean)
    .map((a) => ({
      id: a.id,
      alive: a.alive,
      x: a.x,
      y: a.y,
      marks: marksOf(a),
      illnesses: a.alive
        ? a.ills.filter((x) => x.stage !== 'immune').map((x) => ({ disease: x.d, stage: x.stage, severity: x.stage === 'sick' ? x.severity : null, infectious: infectiousWith(x) }))
        : [],
    }));
  return { tick, days, from_tick: from, agents: out, infections: list };
}

/** Здоровье живых в конце дня — для сводки. */
function healthRecord(t, counts) {
  const living = agents.filter((a) => a.born <= t && (a.alive || (a.death && a.death.tick > t)));
  const per = (stage) => DISEASES.map((_, d) => living.filter((a) => illOf(a, d)?.stage === stage).length);
  return {
    sick: per('sick'),
    incubating: per('incubating'),
    immune: per('immune'),
    infections: [...counts.infections],
    recoveries: [...counts.recoveries],
    sick_agents: living.filter(isSick).length,
    injured: living.filter((a) => a.injury).length,
    injuries: counts.injuries,
    age_days: spreadOf(living.map((a) => Math.floor(ageAt(a, t) / TPD))),
    elders: living.filter((a) => ageAt(a, t) >= ELDER_YEARS * TPY).length,
    ...lifeRecord(living, t, counts),
  };
}

// Жизненный цикл (часть 3): пол первых агентов — по чётности номера (как в
// мире: женщины и мужчины поровну), у родившихся в мире — какой выпал.
const STAGES = [
  { id: 'infant', name: 'младенец', from: 0 },
  { id: 'child', name: 'ребёнок', from: 3 },
  { id: 'adolescent', name: 'подросток', from: 12 },
  { id: 'adult', name: 'взрослый', from: 16 },
  { id: 'elder', name: 'пожилой', from: ELDER_YEARS },
];
const PYRAMID_BANDS = 21;
const DEATH_BANDS = 22;
const PYRAMID_LABELS = Array.from({ length: PYRAMID_BANDS }, (_, b) => (b === PYRAMID_BANDS - 1 ? `${b * 5}+` : `${b * 5}–${b * 5 + 4}`));
const DEATH_LABELS = Array.from({ length: DEATH_BANDS }, (_, b) =>
  b === 0 ? 'до 1' : b === 1 ? '1–4' : b === DEATH_BANDS - 1 ? `${(b - 1) * 5}+` : `${(b - 1) * 5}–${(b - 1) * 5 + 4}`,
);
const sexOf = (a) => a.sex ?? (a.id % 2 === 1 ? 'female' : 'male');
/** Слово по полу агента: «уснул» / «уснула». */
const bySex = (a, male, female) => (a && sexOf(a) === 'female' ? female : male);
const byId = (id) => (id != null && agents[id - 1]?.id === id ? agents[id - 1] : agents.find((a) => a.id === id));
const sexIndex = (a) => (sexOf(a) === 'female' ? 0 : 1);
const yearsOf = (a, t) => Math.floor(ageAt(a, t) / TPY);
const deathBand = (years) => (years === 0 ? 0 : years < 5 ? 1 : Math.min(DEATH_BANDS - 1, 1 + Math.floor(years / 5)));
/** Смерть в сводке дня: по причине и по полосе возраста. */
function noteDeath(cause, ageTicks) {
  today.deaths[cause]++;
  const band = deathBand(Math.floor(ageTicks / TPY));
  const row = today.death_ages.find((x) => x.cause === cause && x.band === band);
  if (row) row.count++;
  else today.death_ages.push({ cause, band, count: 1 });
}

/** Население в конце дня по стадиям и полосам возраста; роды за день — в counts. */
function lifeRecord(living, t, counts = {}) {
  const stages = STAGES.map(() => [0, 0]);
  const pyramid = Array.from({ length: PYRAMID_BANDS }, () => [0, 0]);
  for (const a of living) {
    const y = yearsOf(a, t);
    let s = 0;
    while (s + 1 < STAGES.length && y >= STAGES[s + 1].from) s++;
    stages[s][sexIndex(a)]++;
    pyramid[Math.min(PYRAMID_BANDS - 1, Math.floor(y / 5))][sexIndex(a)]++;
  }
  const nursing = new Set(living.filter((c) => c.mother !== null && c.born <= t && c.weanAt !== null && c.weanAt > t).map((c) => c.mother));
  return {
    births_by_sex: [...(counts.births_by_sex ?? [0, 0])],
    twin_births: counts.twin_births ?? 0,
    miscarriages: counts.miscarriages ?? 0,
    maternal_deaths: counts.maternal_deaths ?? 0,
    pregnant: living.filter((a) => a.pregnancy && a.pregnancy.conceived <= t).length,
    nursing_mothers: living.filter((a) => nursing.has(a.id)).length,
    stages,
    pyramid,
    max_generation: living.reduce((m, a) => Math.max(m, a.generation ?? 0), 0),
    death_ages: (counts.death_ages ?? []).map((x) => ({ ...x })),
    first_births: counts.first_births ?? 0,
    first_birth_age_days: counts.first_birth_age_days ?? 0,
    birth_intervals: counts.birth_intervals ?? 0,
    birth_interval_days: counts.birth_interval_days ?? 0,
  };
}

// ---------------------------------------------------------------- семьи

// Первые агенты мира — A1–A12; в макете они доживают до наблюдения (на них
// держатся болезни и смерти прошлого), а в годах до сводки у них рождаются
// дети, внуки и правнуки: пары, беременности, двойни, смерти при родах.
const FOUNDERS = 12;
/** Такты, которые макет проживает сразу после прошлого (последние сутки мира). */
const STARTUP_STEPS = 2200;
const STORY_KEPT = 150;
const TREE_MAX = 200;
const LINEAGE_MAX = 300;
const PARTNERS_SHOWN = 20;
const GESTATION_DAYS = 270;
const CARRY_YEARS = 3;
const PREGNANCY_FELT = 60;
const PREGNANCY_NOTICED = 90;
const PREGNANCY_VISIBLE = 120;
/** Размер тела по годам, ‰ взрослого (growth.size в life.json). */
const SIZE = [200, 300, 360, 400, 440, 480, 520, 560, 600, 640, 680, 720, 760, 810, 860, 910, 950, 975, 990, 1000, 1000];
const FERTILITY_F = [[15, 0], [16, 300], [18, 650], [20, 900], [22, 1000], [30, 1000], [35, 800], [40, 400], [44, 100], [45, 0]];
const FERTILITY_M = [[15, 0], [16, 500], [20, 1000], [50, 1000], [60, 700], [70, 400], [80, 200]];

const bornHere = (a) => a.mother !== null;
const founderOf = (a) => a.born === 0 && a.mother === null;

/** Размер тела, ‰ взрослого: внутри года — по прямой. */
function sizeAt(age) {
  const y = Math.floor(age / TPY);
  if (y + 1 >= SIZE.length) return SIZE[SIZE.length - 1];
  return Math.floor(SIZE[y] + ((SIZE[y + 1] - SIZE[y]) * (age % TPY)) / TPY);
}

function byYears(points, years) {
  if (years <= points[0][0]) return points[0][1];
  for (let k = 1; k < points.length; k++) {
    const [y1, v1] = points[k];
    const [y0, v0] = points[k - 1];
    if (years <= y1) return v0 + ((v1 - v0) * (years - y0)) / (y1 - y0);
  }
  return points[points.length - 1][1];
}

/** «женщина, 27 лет», «девочка, 4 года», «младенец, 3 месяца». */
function lifeText(a, age) {
  const f = sexOf(a) === 'female';
  const y = Math.floor(age / TPY);
  if (y === 0) {
    const d = Math.floor(age / TPD);
    const months = Math.floor((d * 12) / 365);
    if (months > 0) return `младенец, ${months} ${plural(months, 'месяц', 'месяца', 'месяцев')}`;
    if (d === 0) return f ? 'новорождённая девочка' : 'новорождённый мальчик';
    return `младенец, ${daysWord(d)}`;
  }
  const word = y < 12 ? (f ? 'девочка' : 'мальчик') : y < 16 ? (f ? 'девушка' : 'юноша') : y < ELDER_YEARS ? (f ? 'женщина' : 'мужчина') : f ? 'пожилая женщина' : 'пожилой мужчина';
  return `${word}, ${y} ${plural(y, 'год', 'года', 'лет')}`;
}

/** Возраст с месяцами в первый год: «4 года», «3 месяца», «5 дней». */
function ageLong(ticks) {
  const y = Math.floor(ticks / TPY);
  if (y > 0) return `${y} ${plural(y, 'год', 'года', 'лет')}`;
  const d = Math.floor(ticks / TPD);
  const m = Math.floor((d * 12) / 365);
  return m > 0 ? `${m} ${plural(m, 'месяц', 'месяца', 'месяцев')}` : daysWord(d);
}

/** «A14», «A14 и A15», «A14, A15 и A16». */
function names(ids) {
  const all = ids.map((id) => `A${id}`);
  return all.length <= 1 ? all.join('') : `${all.slice(0, -1).join(', ')} и ${all[all.length - 1]}`;
}

const ageAtDeathOrNow = (a) => ageAt(a, a.death ? a.death.tick : tick);

// ---- годы до сводки

/**
 * Годы мира до сводки, по дням, своим генератором случайных чисел: пары,
 * зачатия, роды, смерти. Дети становятся агентами (пока не родились — не
 * живые); план — события в свои такты, их проигрывает прошлое мира.
 */
function genealogy(end) {
  const r = mulberry32(2024);
  const ri = (n) => Math.floor(r() * n);
  const plan = [];
  const st = new Map(); // агент -> { died, mate, preg, lastBirth }
  for (const a of agents) st.set(a, { died: null, mate: null, preg: null, lastBirth: null });
  const parents = (p) => [p.mother, p.father].filter((x) => x !== null);
  const ancestors = (p) => {
    const s = new Set(parents(p));
    for (const x of parents(p)) for (const y of parents(byId(x))) s.add(y);
    return s;
  };
  const kin = (a, b) => {
    const [up, vp] = [ancestors(a), ancestors(b)];
    return up.has(b.id) || vp.has(a.id) || [...up].some((x) => vp.has(x));
  };
  const release = (s) => {
    if (s.mate !== null) st.get(byId(s.mate)).mate = null;
    s.mate = null;
  };
  let conceptions = 0;
  let forcedDeath = false;
  for (let day = 0; day * TPD < end; day++) {
    const t0 = day * TPD;
    const now = agents.filter((p) => p.born <= t0 && st.get(p).died === null);
    const room = Math.max(0, 1 - now.length / 55);
    for (const p of now) {
      const s = st.get(p);
      const age = ageAt(p, t0);
      const y = Math.floor(age / TPY);
      if (p.id > FOUNDERS) {
        const ppm = y < 1 ? 150 : y < 5 ? 50 : y < ELDER_YEARS ? 25 : 25 + OLD_AGE_HAZARD_PPM[Math.min(OLD_AGE_HAZARD_PPM.length - 1, y - ELDER_YEARS)];
        const t = t0 + ri(TPD);
        if (r() * 1e6 < ppm && t < end) {
          const causes = y < 5 ? ['illness', 'illness', 'hypothermia', 'starvation', 'dehydration'] : y < ELDER_YEARS ? ['illness', 'illness', 'injury', 'dehydration', 'hypothermia'] : ['old_age', 'old_age', 'old_age', 'illness'];
          const cause = causes[ri(causes.length)];
          s.died = t;
          s.preg = null;
          release(s);
          plan.push({ t, fn: () => diePast(p, cause, null) });
          continue;
        }
      }
      if (sexOf(p) !== 'female') continue;
      if (s.preg) {
        const g = s.preg;
        if (g.miscarryAt !== null && g.miscarryAt < t0 + TPD) {
          plan.push({ t: g.miscarryAt, fn: () => miscarry(p) });
          s.preg = null;
        } else if (g.due < t0 + TPD) {
          const kids = [];
          for (let k = 0; k < (g.twins ? 2 : 1); k++) {
            const c = makeAgent(agents.length + 1, 0, 0, { hunger: 150000, thirst: 150000, energy: 900000 });
            Object.assign(c, { alive: false, born: g.due, ageAtSpawn: 0, sex: r() < 0.5 ? 'female' : 'male', mother: p.id, father: g.father, twin: g.twins });
            c.generation = Math.max(p.generation, byId(g.father).generation) + 1;
            c.weanAt = g.due + (540 + ri(365)) * TPD;
            agents.push(c);
            st.set(c, { died: null, mate: null, preg: null, lastBirth: null });
            kids.push(c);
          }
          // Смерть при родах редка; первая же после 18-го года у матери, родившейся в мире, — одна из них.
          const risk = 8 * (y < 18 ? 2 : y > 40 ? 2.5 : 1) * (g.twins ? 2 : 1);
          const dies = p.id > FOUNDERS && ((!forcedDeath && g.due > 18 * TPY) || r() * 1000 < risk);
          forcedDeath ||= dies;
          plan.push({ t: g.due, fn: () => deliver(p, kids, dies) });
          s.preg = null;
          s.lastBirth = g.due;
          if (dies) {
            s.died = g.due;
            release(s);
          }
        }
        continue;
      }
      if (s.mate === null && y >= 16 && y < 45 && day % 30 === p.id % 30) {
        const men = now.filter((m) => sexOf(m) === 'male' && ageAt(m, t0) >= 16 * TPY && st.get(m).mate === null && !kin(p, m));
        men.sort((u, v) => Math.abs(ageAt(u, t0) - age) - Math.abs(ageAt(v, t0) - age) || u.id - v.id);
        if (men.length) {
          const m = men[0];
          s.mate = m.id;
          st.get(m).mate = p.id;
          const t = t0 + ri(TPD);
          if (!p.partners.has(m.id)) {
            p.partners.set(m.id, { first: t, last: t, times: 0, children: 0 });
            m.partners.set(p.id, { first: t, last: t, times: 0, children: 0 });
            plan.push({ t, fn: () => firstPair(p, m) });
          }
        }
      }
      if (s.mate === null) continue;
      const m = byId(s.mate);
      if ((day + p.id) % 45 === 0) {
        for (const [x, o] of [[p, m], [m, p]]) {
          const pr = x.partners.get(o.id);
          pr.times++;
          pr.last = t0;
        }
      }
      if (s.lastBirth !== null && t0 - s.lastBirth < 540 * TPD) continue;
      const chance = 0.004 * (byYears(FERTILITY_F, age / TPY) / 1000) * (byYears(FERTILITY_M, ageAt(m, t0) / TPY) / 1000) * room;
      if (r() >= chance) continue;
      const t = t0 + ri(TPD);
      const due = t + (GESTATION_DAYS - 10 + ri(21)) * TPD;
      if (due >= end) continue;
      conceptions++;
      const twins = conceptions === 3 || r() < 0.025;
      const miscarryAt = conceptions !== 3 && r() < 0.04 ? t + (20 + ri(70)) * TPD : null;
      s.preg = { due, father: m.id, twins, miscarryAt };
      s.busyUntil = miscarryAt ?? due;
      plan.push({ t, fn: () => conceive(p, m, due, twins) });
      if (miscarryAt === null) plan.push({ t: t + PREGNANCY_NOTICED * TPD, fn: () => p.pregnancy && noticePregnancy(p) });
    }
  }
  return { plan, st };
}

/** Две беременности на виду: одна кончится родами в первые минуты показа, другая — двойня, совсем ранняя. */
function showcasePregnancies(st) {
  const plan = [];
  const soon = WATCH_START + STARTUP_STEPS + 3 * TPH;
  const wants = [
    { t: soon - (GESTATION_DAYS - 2) * TPD, due: soon, twins: false },
    { t: WATCH_START - 40 * TPD - 7 * TPH, due: WATCH_START - 40 * TPD + (GESTATION_DAYS - 2) * TPD, twins: true },
  ];
  const used = new Set();
  for (const w of wants) {
    const t = w.t;
    if (t < 0) continue;
    const ok = (p) => {
      const s = st.get(p);
      const y = ageAt(p, WATCH_START) / TPY;
      const free = (s.busyUntil ?? -1) < t && (s.lastBirth === null || t - s.lastBirth > 540 * TPD);
      return sexOf(p) === 'female' && p.born <= t && s.died === null && !used.has(p.id) && y >= 20 && y <= 36 && free && !(p.id >= 11 && p.id <= 12);
    };
    const women = agents.filter(ok).sort((p, q) => q.generation - p.generation || q.id - p.id);
    const p = women[0];
    if (!p) continue;
    let m = st.get(p).mate !== null ? byId(st.get(p).mate) : null;
    if (!m) {
      m = agents.find((x) => sexOf(x) === 'male' && x.born <= t && st.get(x).died === null && st.get(x).mate === null && ageAt(x, t) >= 18 * TPY && (x.mother === null || x.mother !== p.mother)) ?? null;
      if (!m) continue;
      st.get(p).mate = m.id;
      st.get(m).mate = p.id;
      p.partners.set(m.id, { first: t, last: t, times: 1, children: 0 });
      m.partners.set(p.id, { first: t, last: t, times: 1, children: 0 });
      plan.push({ t: t - 1, fn: () => firstPair(p, m) });
    }
    used.add(p.id);
    plan.push({ t, fn: () => conceive(p, m, w.due, w.twins) });
    if (t + PREGNANCY_NOTICED * TPD < WATCH_START) plan.push({ t: t + PREGNANCY_NOTICED * TPD, fn: () => p.pregnancy && noticePregnancy(p) });
  }
  return plan;
}

/** Отлучение и взросление родившихся в мире — до такта limit. */
function milestones(limit) {
  const plan = [];
  for (const c of agents.filter(bornHere)) {
    if (c.weanAt !== null && c.weanAt < limit) plan.push({ t: c.weanAt, fn: () => wean(c) });
    const adult = c.born + 16 * TPY;
    if (adult < limit) plan.push({ t: adult, fn: () => growUp(c) });
  }
  return plan;
}

// ---- события жизни (и в прошлом, и при наблюдении)

const counting = () => today && today.cd === dayOfTick(tick);

function firstPair(a, b) {
  for (const [x, y] of [[a, b], [b, a]]) {
    emit(x, 'mated', 1, `агент A${x.id} и агент A${y.id} образовали пару`, null, { related: [y.id] }, { partner: y.id, first: true });
  }
}

function conceive(m, f, due, twins) {
  if (!m.alive || !f.alive) return;
  const mated = emit(m, 'mated', 1, `агент A${m.id} и агент A${f.id} образовали пару`, null, { related: [f.id] }, { partner: f.id, first: false });
  const ev = emit(m, 'conceived', 1, `у агента A${m.id} началась беременность (отец — агент A${f.id})`, mated.id, { related: [f.id] }, {});
  m.pregnancy = { conceived: tick, due, father: f.id, twins, event: ev.id, noticed: false };
}

function noticePregnancy(m) {
  m.pregnancy.noticed = true;
  emit(m, 'pregnancy_noticed', 1, `у агента A${m.id} заметна беременность`, m.pregnancy.event, {}, {});
}

function miscarry(m) {
  if (!m.pregnancy) return;
  emit(m, 'miscarried', 2, `у агента A${m.id} прервалась беременность`, m.pregnancy.event, {}, {});
  m.pregnancy = null;
  if (counting()) today.miscarriages++;
}

function wean(c) {
  if (!c.alive || c.weanedDone) return;
  c.weanedDone = true;
  emit(c, 'weaned', 1, `агент A${c.id} больше не кормится грудью`, null, {}, {});
}

function growUp(c) {
  if (!c.alive || c.adultDone) return;
  c.adultDone = true;
  emit(c, 'became_adult', 1, `агент A${c.id}: исполнилось 16 лет, теперь ${bySex(c, 'взрослый', 'взрослая')}`, null, {}, {});
}

/** Почему родился: родители, беременность, двойня, прошлые роды. */
function birthFacts(m, f, c, p, other, dies) {
  const facts = [
    `Мать — агент A${m.id}, ${ageText(ageAt(m, tick))}; отец — агент A${f.id}, ${ageText(ageAt(f, tick))}.`,
    `Беременность длилась ${daysWord(Math.floor((tick - p.conceived) / TPD))}: зачатие — ${timeText(p.conceived)}.`,
  ];
  if (other) facts.push(`Двойня: ${bySex(c, 'вместе с ним', 'вместе с ней')} ${bySex(other, 'родился брат', 'родилась сестра')} — агент A${other.id}.`);
  facts.push(m.births === 0 ? 'Это первые роды матери.' : `Это ${m.births + 1}-е роды матери; прошлые были ${dayText(dayOfTick(m.lastBirth))}, ${ageLong(tick - m.lastBirth)} назад.`);
  if (dies) facts.push('Мать умерла при родах.');
  facts.push(`Поколение: ${c.generation} (у первых агентов мира — 0).`);
  return facts;
}

/** Почему мать умерла при родах. */
function childbirthFacts(m, kids, twins) {
  const age = ageAt(m, tick);
  const y = Math.floor(age / TPY);
  const list = kids.map((c) => `${bySex(c, 'сын', 'дочь')} — агент A${c.id}`);
  const facts = [list.length === 1 ? `Роды: ${list[0]}.` : `Роды двойней: ${list.join(', ')}.`];
  facts.push('Смерть при родах: роды тяжелее у очень молодых и немолодых матерей, у больных, голодных и при двойне.');
  if (y < 18) facts.push(`Возраст матери — ${ageText(age)}: моложе 18 лет роды опаснее.`);
  if (y > 40) facts.push(`Возраст матери — ${ageText(age)}: после 40 лет роды опаснее.`);
  if (twins) facts.push('Двойня: роды двойней опаснее.');
  const permille = 8 * (y < 18 ? 2 : y > 40 ? 2.5 : 1) * (twins ? 2 : 1);
  facts.push(`Шанс умереть при таких родах — около ${String(permille / 10).replace('.', ',')} %.`);
  return facts;
}

/** Роды: дети (уже агенты) рождаются, у родителей — дети, у пары — общие дети. */
function deliver(m, kids, dies) {
  const p = m.pregnancy;
  if (!p) return;
  const f = byId(p.father);
  const count = counting();
  const born = [];
  for (const c of kids) {
    Object.assign(c, { alive: true, born: tick });
    const twin = kids.length > 1;
    const other = kids.find((k) => k !== c) ?? null;
    const what = `${bySex(c, 'родился сын', 'родилась дочь')} — агент A${c.id}${twin ? ` (${bySex(c, 'он', 'она')} из двойни)` : ''}`;
    const ev = emit(c, 'born', 3, `у агента A${m.id} ${what}; отец — агент A${f.id}`, p.event, { related: [m.id, f.id] }, { mother: m.id, father: f.id, twin, sex: sexOf(c) });
    ev.facts = birthFacts(m, f, c, p, other, dies);
    for (const parent of [m, f]) {
      parent.recent.push(ev);
      if (parent.recent.length > 12) parent.recent.shift();
      parent.children.push(c.id);
    }
    for (const [x, y] of [[m, f], [f, m]]) {
      const pr = x.partners.get(y.id) ?? { first: tick, last: tick, times: 0, children: 0 };
      pr.children++;
      x.partners.set(y.id, pr);
    }
    c.nursedBy = m.id;
    c.nursedAt = tick;
    born.push(ev);
    if (count) today.births_by_sex[sexIndex(c)]++;
  }
  if (count) {
    if (kids.length > 1) today.twin_births++;
    if (m.births === 0) {
      today.first_births++;
      today.first_birth_age_days += Math.floor(ageAt(m, tick) / TPD);
    } else {
      today.birth_intervals++;
      today.birth_interval_days += Math.floor((tick - m.lastBirth) / TPD);
    }
  }
  m.births++;
  m.lastBirth = tick;
  m.pregnancy = null;
  if (dies) {
    diePast(m, 'childbirth', born[0].id, childbirthFacts(m, kids, kids.length > 1), { children: kids.map((c) => c.id) });
    if (count) today.maternal_deaths++;
  }
}

/** Смерть без подробностей тела: в годах до сводки и при родах. */
function diePast(a, cause, why, facts = [], meta = {}) {
  if (!a.alive) return;
  const age = ageAt(a, tick);
  const text = `агент A${a.id} ${bySex(a, 'умер', 'умерла')} ${DEATH_WORD[cause]} в возрасте ${ageOfText(age)}`;
  Object.assign(a, { alive: false, asleep: false, health: 0, ills: [], injury: null, pregnancy: null, facts });
  if (tick < WATCH_START) a.noMemory = true;
  a.death = { tick, cause, text };
  const ev = emit(a, 'died', 3, text, why, {}, { cause, age, ...meta });
  ev.facts = facts;
  if (counting()) noteDeath(cause, age);
}

/** Во время наблюдения: беременность становится заметна, приходят роды. */
function pregnancyStep(m) {
  const p = m.pregnancy;
  if (!p.noticed && tick >= p.conceived + PREGNANCY_NOTICED * TPD) noticePregnancy(m);
  if (tick < p.due) return;
  const f = byId(p.father);
  const kids = [];
  for (let k = 0; k < (p.twins ? 2 : 1); k++) {
    const c = makeAgent(agents.length + 1, m.x, m.y, { hunger: 150000, thirst: 150000, energy: 900000 });
    Object.assign(c, { born: tick, ageAtSpawn: 0, sex: rand() < 0.5 ? 'female' : 'male', mother: m.id, father: f.id, twin: p.twins });
    c.generation = Math.max(m.generation, f.generation) + 1;
    c.weanAt = tick + (540 + randInt(365)) * TPD;
    agents.push(c);
    kids.push(c);
  }
  deliver(m, kids, false);
}

/** Раз в сутки: отлучение и взросление. */
function dayMilestones() {
  for (const c of agents) {
    if (!c.alive || !bornHere(c)) continue;
    if (c.weanAt !== null && tick >= c.weanAt) wean(c);
    if (ageAt(c, tick) >= 16 * TPY) growUp(c);
  }
}

/** Кто держит малыша: мать, без неё — отец. */
function carerOf(a) {
  if (!a.alive || a.mother === null || ageAt(a, tick) >= CARRY_YEARS * TPY) return null;
  const m = byId(a.mother);
  if (m && m.alive) return m;
  const f = byId(a.father);
  return f && f.alive ? f : null;
}

/** Малыш у взрослого: там же, где он, сыт его молоком и едой. */
function careFor(a) {
  const c = carerOf(a);
  if (!c) return false;
  settleAll(tick, [a]);
  a.x = c.x;
  a.y = c.y;
  a.asleep = c.asleep;
  a.action = a.asleep ? 'sleep' : 'idle';
  a.hunger = Math.min(250000, a.hunger + 200);
  a.thirst = Math.min(250000, a.thirst + 300);
  a.energy = a.asleep ? Math.min(NEED_MAX, a.energy + 1500) : Math.max(600000, a.energy - 300);
  if (c.id === a.mother && !a.weanedDone && minuteOfTick(tick) % 180 === 0) {
    a.nursedAt = tick;
    a.nursedBy = c.id;
  }
  return true;
}

/** Кого кто несёт: у каждого взрослого — самый младший из его малышей. */
function careNow() {
  const youngest = new Map();
  for (const a of agents) {
    const c = carerOf(a);
    if (!c) continue;
    const prev = youngest.get(c.id);
    if (!prev || a.born > prev.born || (a.born === prev.born && a.id < prev.id)) youngest.set(c.id, a);
  }
  const carrying = new Map();
  const carriedBy = new Map();
  for (const [cid, a] of youngest) {
    carrying.set(cid, a.id);
    carriedBy.set(a.id, cid);
  }
  return { carrying, carriedBy };
}

/** Кого мать кормит грудью сейчас. */
const nursingOf = (m) => m.children.map(byId).filter((c) => c && c.alive && c.mother === m.id && !c.weanedDone).map((c) => c.id);

// ---- история жизни

function tell(a, kind, text, ev, other = null) {
  if (!a) return null;
  const item = { tick: ev.tick, kind, text, event: ev.id, agent: other };
  a.story.push(item);
  // Запись «появился» (у не рождённых в мире) тоже в счёт; первыми уходят болезни и раны.
  const kept = bornHere(a) ? STORY_KEPT : STORY_KEPT - 1;
  while (a.story.length > kept) {
    let at = a.story.findIndex((i) => i.kind === 'fell_ill' || i.kind === 'injured');
    if (at < 0) at = a.story.findIndex((i) => i.kind !== 'born');
    a.story.splice(Math.max(0, at), 1);
    a.storyOmitted++;
  }
  return item;
}

/** Событие — в историю жизни агента (и его родных). */
function storyFrom(ev) {
  const a = byId(ev.agent);
  if (!a) return;
  const m = ev.meta ?? {};
  const v = (male, female) => bySex(a, male, female);
  switch (ev.kind) {
    case 'born': {
      const one = m.twin ? v(' (один из двойни)', ' (одна из двойни)') : '';
      tell(a, 'born', `${v('Родился', 'Родилась')}${one}; мать — A${m.mother}, отец — A${m.father}`, ev, m.mother);
      const what = `${v('Родился сын', 'Родилась дочь')} A${a.id}${m.twin ? ' (двойня)' : ''}`;
      for (const p of [m.mother, m.father]) tell(byId(p), 'child_born', what, ev, a.id);
      break;
    }
    case 'mated':
      if (m.first) tell(a, 'paired', `${v('Впервые образовал', 'Впервые образовала')} пару с A${m.partner}`, ev, m.partner);
      break;
    case 'miscarried':
      tell(a, 'miscarried', 'Беременность прервалась', ev);
      break;
    case 'weaned':
      tell(a, 'weaned', v('Перестал кормиться грудью', 'Перестала кормиться грудью'), ev);
      break;
    case 'became_adult':
      tell(a, 'became_adult', `Исполнилось 16 лет: ${v('стал взрослым', 'стала взрослой')}`, ev);
      break;
    case 'became_elder':
      tell(a, 'became_elder', 'Исполнилось 45 лет: началась старость', ev);
      break;
    case 'fell_ill':
      a.storyOpen.set(ev.id, tell(a, 'fell_ill', `${v('Заболел', 'Заболела')}: ${DISEASES[m.disease].name}, тяжесть ${percentText(m.severity ?? 0)}`, ev));
      break;
    case 'injured':
      a.storyOpen.set(ev.id, tell(a, 'injured', `${v('Поранился', 'Поранилась')}, тяжесть ${percentText(m.severity ?? 0)}`, ev));
      break;
    case 'recovered':
    case 'wound_healed': {
      const item = a.storyOpen.get(ev.cause);
      if (!item) break;
      a.storyOpen.delete(ev.cause);
      const days = daysWord(Math.max(1, Math.ceil((ev.tick - item.tick) / TPD)));
      item.text += ev.kind === 'recovered' ? `; ${v('выздоровел', 'выздоровела')} через ${days}` : `; рана зажила через ${days}`;
      break;
    }
    case 'died': {
      const of = DEATH_WORD[m.cause];
      const what = m.disease != null ? ` (${DISEASES[m.disease].name})` : '';
      tell(a, 'died', `${v('Умер', 'Умерла')} ${of}${what} в возрасте ${ageOfText(m.age)}`, ev);
      const f = sexOf(a) === 'female';
      const kin = [];
      for (const p of [a.mother, a.father]) if (p !== null) kin.push([p, f ? 'Умерла дочь' : 'Умер сын']);
      for (const c of a.children) kin.push([c, f ? 'Умерла мать' : 'Умер отец']);
      for (const [o, pr] of a.partners) if (pr.children > 0) kin.push([o, f ? 'Умерла партнёрша' : 'Умер партнёр']);
      for (const [o, words] of kin) {
        const b = byId(o);
        if (b && b.alive) tell(b, 'relative_died', `${words} — A${a.id} (${of})`, ev, a.id);
      }
      break;
    }
    default:
      break;
  }
}

// ---- летопись: рождения и население

function chronBorn(ev) {
  const L = chron.life;
  const c = ev.agent;
  const m = ev.meta;
  const born = m.sex === 'female' ? 'родилась дочь' : 'родился сын';
  if (!L.firstBirth) {
    L.firstBirth = true;
    chronAdd(ev.tick, 'first_birth', `Впервые в мире родился ребёнок: у A${m.mother} ${born} A${c}, отец — A${m.father}.`, c, ev.id);
  }
  if (m.twin) {
    const child = m.sex === 'female' ? 'дочь' : 'сын';
    if (!L.firstTwins) {
      L.firstTwins = true;
      L.twinsEntry = { entry: chron.nextId, mother: m.mother, tick: ev.tick };
      chronAdd(ev.tick, 'first_twins', `Впервые родилась двойня: у A${m.mother} — ${child} A${c}, отец — A${m.father}.`, m.mother, ev.id);
    } else if (L.twinsEntry && L.twinsEntry.mother === m.mother && L.twinsEntry.tick === ev.tick) {
      const en = chron.entries.find((e) => e.id === L.twinsEntry.entry);
      if (en) en.text = en.text.replace(', отец', ` и ${child} A${c}, отец`);
      L.twinsEntry = null;
    }
  }
  if ((byId(c)?.generation ?? 0) >= 2 && !L.firstGrandchild) {
    L.firstGrandchild = true;
    const text =
      m.sex === 'female'
        ? `Родилась первая внучка — A${c}, дочь A${m.mother} и A${m.father}: в мире третье поколение.`
        : `Родился первый внук — A${c}, сын A${m.mother} и A${m.father}: в мире третье поколение.`;
    chronAdd(ev.tick, 'first_grandchild', text, c, ev.id);
  }
  const here = (id) => byId(id)?.mother != null;
  if (here(m.mother) && here(m.father) && !L.worldBorn) {
    L.worldBorn = true;
    chronAdd(ev.tick, 'world_born_parents', `Впервые у ребёнка оба родителя родились в мире: у A${m.mother} и A${m.father} ${born} A${c}.`, c, ev.id);
  }
  chronPopulation(ev.tick);
}

/** Рекорд населения (на 20 % выше прошлого), вдвое меньше пика, никого. */
function chronPopulation(t) {
  const L = chron.life;
  const alive = agents.filter((a) => a.alive).length;
  const last = L.lastAlive;
  L.lastAlive = alive;
  if (L.peak === null) {
    L.peak = { n: alive, day: dayOfTick(t) };
    L.recordWritten = alive;
    return;
  }
  if (alive > L.peak.n) {
    L.peak = { n: alive, day: dayOfTick(t) };
    L.halved = false;
    const step = Math.max(1, Math.ceil((L.recordWritten * 200) / 1000));
    if (alive >= L.recordWritten + step) {
      L.recordWritten = alive;
      chronAdd(t, 'population_record', `Население мира — ${agentsWord(alive)}: больше, чем когда-либо раньше.`);
    }
  } else if (!L.halved && L.peak.n >= 4 && alive * 2 <= L.peak.n && alive > 0) {
    L.halved = true;
    chronAdd(t, 'population_halved', `Население сократилось вдвое: ${plural(alive, 'жив', 'живы', 'живы')} ${agentsWord(alive)}, а больше всего было ${L.peak.n} (${dayText(L.peak.day)}).`);
  }
  if (alive === 0 && last > 0) chronAdd(t, 'extinct', 'В мире не осталось ни одного живого агента.');
}

// ---- ответы

function relativeOut(o, kind, relation, parent = null) {
  const age = ageAtDeathOrNow(o);
  // У ребёнка — второй родитель, кроме самого агента.
  const other = parent === null ? null : o.mother === parent.id ? o.father : o.mother;
  const role = parent !== null && o.mother === parent.id ? 'отец' : 'мать';
  const life = lifeText(o, age);
  const deathText = o.death ? `${bySex(o, 'умер', 'умерла')} ${DEATH_WORD[o.death.cause]} в возрасте ${ageOfText(age)}` : null;
  return {
    agent: o.id,
    sex: sexOf(o),
    alive: o.alive,
    kind,
    relation,
    life_text: life,
    died_tick: o.death ? o.death.tick : null,
    death_cause: o.death ? o.death.cause : null,
    death_text: deathText,
    text: `${relation} — A${o.id}, ${deathText ?? life}${other != null ? `; ${role} — A${other}` : ''}`,
    other_parent: other ?? null,
  };
}

function descendantsOf(a) {
  const seen = new Set();
  const next = [...a.children];
  while (next.length) {
    const c = next.pop();
    if (seen.has(c)) continue;
    seen.add(c);
    next.push(...(byId(c)?.children ?? []));
  }
  return [...seen].map(byId).filter(Boolean);
}

function siblingsOf(a) {
  const of = (id) => new Set(id !== null ? byId(id)?.children ?? [] : []);
  const [bm, bf] = [of(a.mother), of(a.father)];
  const full = [];
  const half = [];
  for (const id of [...new Set([...bm, ...bf])].sort((p, q) => p - q)) {
    if (id === a.id) continue;
    const s = byId(id);
    if (bm.has(id) && bf.has(id)) full.push([s, s.born === a.born && bornHere(a) ? 'twin' : 'sibling']);
    else half.push([s, bm.has(id) ? 'half_sibling_maternal' : 'half_sibling_paternal']);
  }
  const word = {
    twin: ['брат-близнец', 'сестра-близнец'],
    sibling: ['брат', 'сестра'],
    half_sibling_maternal: ['единоутробный брат', 'единоутробная сестра'],
    half_sibling_paternal: ['единокровный брат', 'единокровная сестра'],
  };
  return [...full, ...half].map(([s, kind]) => relativeOut(s, kind, bySex(s, ...word[kind])));
}

function familyOut(a) {
  const rel = (id, kind, word) => {
    const o = id !== null ? byId(id) : null;
    return o ? relativeOut(o, kind, word) : null;
  };
  const partners = [...a.partners.entries()]
    .sort((p, q) => q[1].last - p[1].last)
    .slice(0, PARTNERS_SHOWN)
    .sort((p, q) => p[1].first - q[1].first || p[0] - q[0])
    .map(([id, pr]) => {
      const o = byId(id);
      const r = relativeOut(o, 'partner', bySex(o, 'партнёр', 'партнёрша'));
      const more = [];
      if (pr.times > 0) more.push(`образовывали пару ${pr.times} ${plural(pr.times, 'раз', 'раза', 'раз')}`);
      if (pr.children > 0) more.push(`общих детей: ${pr.children}`);
      if (more.length) r.text += `; ${more.join(', ')}`;
      return { ...r, mated: pr.times, first_tick: pr.first, last_tick: pr.last, children: pr.children };
    });
  const desc = descendantsOf(a);
  const founder = founderOf(a);
  return {
    generation: a.generation,
    founder,
    born_here: bornHere(a),
    generation_text:
      a.generation > 0 ? `поколение ${a.generation}` : founder ? 'поколение 0, из первых агентов мира' : `поколение 0, ${bySex(a, 'добавлен', 'добавлена')} оператором`,
    mother: rel(a.mother, 'mother', 'мать'),
    father: rel(a.father, 'father', 'отец'),
    partners,
    children: a.children.map(byId).map((c) => relativeOut(c, 'child', bySex(c, 'сын', 'дочь'), a)),
    siblings: siblingsOf(a),
    descendants: desc.length,
    living_descendants: desc.filter((d) => d.alive).length,
  };
}

function reproductionOut(a) {
  const texts = [];
  const p = a.pregnancy;
  let pregnancy = null;
  if (p) {
    const day = Math.floor((tick - p.conceived) / TPD);
    const felt = day >= PREGNANCY_FELT;
    const visible = day >= PREGNANCY_VISIBLE;
    const months = Math.floor((day + 15) / 30);
    let text = day === 0 ? 'беременна, срок меньше суток' : months === 0 ? `беременна, срок ${daysWord(day)}` : `беременна, срок примерно ${months} ${plural(months, 'месяц', 'месяца', 'месяцев')}`;
    if (p.twins) text += ', двойня';
    if (!felt) text += '; сама ещё не чувствует';
    else if (!visible) text += '; другим пока не видно';
    texts.push(text);
    pregnancy = { conceived_tick: p.conceived, day, due_tick: p.due, father: p.father, twins: p.twins, felt, visible, event: p.event, text };
  }
  const nursing = nursingOf(a);
  if (nursing.length) texts.push(`кормит грудью ${names(nursing)}`);
  const care = careNow();
  const carrying = care.carrying.get(a.id) ?? null;
  const carriedBy = care.carriedBy.get(a.id) ?? null;
  if (carrying !== null) texts.push(`несёт на руках A${carrying}`);
  if (carriedBy !== null) texts.push(`на руках у A${carriedBy}`);
  const weaned = !bornHere(a) || a.weanedDone;
  if (!weaned && a.nursedAt !== null && tick - a.nursedAt <= TPD) texts.push(`кормится грудью у A${a.nursedBy}`);
  return {
    pregnancy,
    lactating: nursing.length > 0,
    nursing,
    carrying,
    carried_by: carriedBy,
    nursed_by: a.nursedBy,
    nursed_tick: a.nursedAt,
    weaned,
    births: a.births,
    last_birth_tick: a.lastBirth,
    texts,
  };
}

function storyOut(a) {
  const entry = (i) => ({ tick: i.tick, date_text: dayText(dayOfTick(i.tick)), age_text: ageLong(ageAt(a, i.tick)), kind: i.kind, text: i.text, event: i.event, agent: i.agent });
  const entries = [];
  if (!bornHere(a)) {
    const how = founderOf(a) ? 'вместе с первыми агентами' : 'по команде оператора';
    const age = a.ageAtSpawn === 0 ? bySex(a, 'новорождённым', 'новорождённой') : `в возрасте ${ageOfText(a.ageAtSpawn)}`;
    entries.push(entry({ tick: a.born, kind: 'appeared', text: `${bySex(a, 'Появился в мире', 'Появилась в мире')} ${how}, ${age}`, event: null, agent: null }));
  }
  entries.push(...a.story.map(entry));
  return { agent: a.id, alive: a.alive, entries, omitted: a.storyOmitted, max_entries: STORY_KEPT };
}

// The mock world has no brain v0 and records no causes. So that the
// «Why?» trail can be seen without a world, it gives the current action a
// cause shaped like the real ones (docs/decision-log.md), read off the
// mock agent's needs; the text says it is the mock's.
const MOCK_RULES = {
  drink: ['drink_here', 'thirsty, it drinks the water within reach', 'thirst'],
  eat: ['eat_here', 'hungry, it eats the food under it', 'hunger'],
  sleep: ['keeps_sleeping', 'sleeps on: it is night or it is not rested yet', 'energy'],
  water: ['go_to_water', 'thirsty, it walks to water', 'thirst'],
  food: ['go_to_food', 'hungry, it walks to the food most worth the walk', 'hunger'],
  wander: ['idle_wander', 'nothing presses and no one in sight: it wanders', null],
  idle: ['idle_near_others', 'nothing presses: it potters about near the others', null],
};
const MOCK_ACTION_EN = { move: 'walks', eat: 'eats', drink: 'drinks', sleep: 'sleeps', rest: 'rests', idle: 'stands still' };

function mockCause(a) {
  const pick = a.action === 'move' ? (a.thirst >= 350000 ? 'water' : a.hunger >= 250000 ? 'food' : 'wander') : a.action === 'idle' || a.action === 'rest' ? 'idle' : a.action;
  const [rule, ruleText, need] = MOCK_RULES[pick] ?? MOCK_RULES.wander;
  const level = need ? Math.floor(a[need] / 10000) : null;
  return {
    rule, rule_text: ruleText,
    drive: need ? { kind: need, level, text: `${need} ${level}%` } : null,
    target: null, who: null, instead: null,
  };
}

function decisionsOut(a) {
  const to = Math.max(0, (a.death ? a.death.tick : tick) - 1);
  const action = a.action ?? 'idle';
  const cause = mockCause(a);
  const verb = MOCK_ACTION_EN[action] ?? action;
  const text = `${verb[0].toUpperCase()}${verb.slice(1)}: ${cause.rule_text}${cause.drive ? ` (${cause.drive.text})` : ''} [mock world]`;
  const from = Math.max(0, to - 59);
  const run = { from_tick: from, to_tick: to, ticks: to - from + 1, time_text: dayText(dayOfTick(from)), action, action_text: verb, cause, text };
  return { agent: a.id, from, to, runs: a.alive ? [run] : [] };
}

function dossierOut(a) {
  const kin = (o, relation) =>
    o ? { agent: o.id, sex: sexOf(o), alive: o.alive, age_years: Math.floor(ageAt(o, o.death ? o.death.tick : tick) / TPY), relation, text: `${relation} A${o.id}` } : null;
  const age = ageAt(a, a.death ? a.death.tick : tick);
  const story = storyOut(a);
  const fam = familyOut(a);
  const mem = agentOut(a).memory;
  return {
    id: a.id, name: null, label: `A${a.id}`, sex: sexOf(a), alive: a.alive,
    origin: bornHere(a) ? 'born' : founderOf(a) ? 'founder' : 'added', generation: a.generation,
    born_tick: a.born - a.ageAtSpawn, appeared_tick: a.born, born_date: null, born_text: `appeared at tick ${a.born}`,
    age_ticks: age, age_days: Math.floor(age / 1440), age_years: Math.floor(age / TPY), age_text: `${Math.floor(age / TPY)} years`,
    birthplace: null,
    death: a.death ? { tick: a.death.tick, date_text: dayText(dayOfTick(a.death.tick)), cause: a.death.cause } : null,
    mother: kin(a.mother !== null ? byId(a.mother) : null, 'mother'),
    father: kin(a.father !== null && a.father !== undefined ? byId(a.father) : null, 'father'),
    siblings: fam.siblings.map((s) => kin(byId(s.agent), s.kind)).filter(Boolean),
    children: fam.children.map((c) => kin(byId(c.agent), 'child')),
    partners: fam.partners.map((p) => ({ ...kin(byId(p.agent), 'partner'), mated: p.mated, children: p.children, first_tick: p.first_tick, last_tick: p.last_tick })),
    life_events: story.entries.map((e) => ({ tick: e.tick, date_text: e.date_text, age_text: e.age_text, kind: e.kind, agent: e.agent, text: e.text })),
    life_events_omitted: story.omitted, now: a.alive ? { text: 'mock world', x: a.x, y: a.y } : null,
    doing: a.alive ? decisionsOut(a).runs[0] : null,
    places: a.alive && mem ? { water_places: mem.water_places, food_places: mem.food_places, water_dried: mem.water_dried, home: mem.home ?? null, camp: null, camp_nights: null, text: `remembers ${mem.water_places} water and ${mem.food_places} food places` } : null,
    learned: a.alive && mem
      ? {
          foods: mem.foods.map((f) => ({ species: f.species, name: f.name, relief: Math.round(f.relief / 1000), bites: f.bites })),
          aversions: mem.aversions.map((v) => ({ species: v.species, name: v.name, since_tick: v.since_tick, until_tick: v.until_tick, meals: v.meals, sick: v.sick, text: `avoids ${v.name}: sick after ${v.sick} of ${v.meals} meals` })),
          bad_water: [], kin: [], partners: [], attached_to: null,
        }
      : null,
    summary: [`A${a.id} (mock world)`],
    untracked: [
      { field: 'name', text: 'agents have no names: nobody in the world gives them one' },
      { field: 'birthplace', text: 'the mock world keeps no place of birth' },
      { field: 'skills', text: 'the world has no skills yet' },
      { field: 'relations', text: 'no bonds but kin, partners and a child\'s attachment are tracked' },
    ],
  };
}

function personOut(o) {
  const from = dateOfDay(dayOfTick(o.born)).year;
  const to = o.death ? dateOfDay(dayOfTick(o.death.tick)).year : null;
  const yearsText =
    to === null ? `${from === 2 || (from >= 101 && from <= 199) ? 'со' : 'с'} ${from}-го года` : to === from ? `${to}-й год` : `годы ${from}–${to}`;
  return {
    id: o.id,
    sex: sexOf(o),
    alive: o.alive,
    generation: o.generation,
    mother: o.mother,
    father: o.father,
    founder: founderOf(o),
    born_here: bornHere(o),
    born_tick: o.born,
    died_tick: o.death ? o.death.tick : null,
    death_cause: o.death ? o.death.cause : null,
    from_year: from,
    to_year: to,
    years_text: yearsText,
    life_text: lifeText(o, ageAtDeathOrNow(o)),
    children: o.children.length,
  };
}

function treeOut(a) {
  const seen = new Set([a.id]);
  const people = [{ ...personOut(a), depth: 0, relation: null }];
  let truncated = false;
  const add = (id, depth, male, female) => {
    const o = id !== null ? byId(id) : null;
    if (!o || seen.has(id)) return false;
    seen.add(id);
    if (people.length >= TREE_MAX) {
      truncated = true;
      return false;
    }
    people.push({ ...personOut(o), depth, relation: bySex(o, male, female) });
    return true;
  };
  for (const parent of [a.mother, a.father]) {
    if (add(parent, -1, 'отец', 'мать')) {
      const pp = byId(parent);
      for (const gp of [pp.mother, pp.father]) add(gp, -2, 'дедушка', 'бабушка');
    }
  }
  for (const c of a.children) {
    const cp = byId(c);
    for (const other of [cp.mother, cp.father]) if (other !== a.id) add(other, 0, 'партнёр', 'партнёрша');
  }
  const words = [
    ['сын', 'дочь'],
    ['внук', 'внучка'],
    ['правнук', 'правнучка'],
  ];
  let level = [a.id];
  for (let depth = 1; depth <= 3; depth++) {
    const next = [];
    for (const id of level) for (const c of byId(id).children) if (add(c, depth, ...words[depth - 1])) next.push(c);
    level = next;
  }
  return { agent: a.id, people, truncated, max_people: TREE_MAX };
}

function lineagesOut() {
  const seen = agents.filter((a) => a.born <= tick);
  const founders = seen
    .filter((a) => !bornHere(a))
    .map((a) => {
      const desc = descendantsOf(a);
      const living = desc.filter((d) => d.alive).length;
      const generations = desc.reduce((g, d) => Math.max(g, d.generation), 0);
      const n = desc.length;
      const text =
        n === 0
          ? `A${a.id}: потомков нет`
          : `A${a.id}: ${n} ${plural(n, 'потомок', 'потомка', 'потомков')}, из них ${plural(living, 'жив', 'живы', 'живы')} ${living}, до ${generations}-го поколения`;
      return { agent: a.id, sex: sexOf(a), alive: a.alive, founder: founderOf(a), descendants: n, living_descendants: living, generations, text };
    });
  const complete = seen.length <= LINEAGE_MAX;
  return { founders, people: complete ? seen.map(personOut) : [], complete, total: seen.length, max_people: LINEAGE_MAX };
}

// ---------------------------------------------------------------- прошлое мира: сводка по дням

const stats = []; // записи по дням, как в /v1/stats, но по одной на день
const agents = [];

/** Сводка дня, которого страница не видела: из погоды, воды и растений. */
function pastDay(cd, alive, deaths) {
  const d = dayClimate(cd);
  const r = mulberry32(cd * 977 + 3);
  // Агенты кормятся: за день голод вырастает на 374 400, столько и съедают.
  const eaten = PLANTS.map(() => 0);
  const firstDay = cd === DAY0;
  const hunger = alive * 374_400 * (firstDay ? 0.75 : 1) * (0.85 + r() * 0.3);
  const avail = PLANTS.map((p, s) => cellsOf[s].reduce((sum, i) => sum + at(i).plant[LI], 0) * p.hunger);
  const total = avail.reduce((s, v) => s + v, 0);
  for (let s = 0; s < PLANTS.length && total > 0; s++) {
    let want = Math.round((hunger * avail[s]) / total / Math.max(1, PLANTS[s].hunger));
    const cells = cellsOf[s];
    for (let k = 0; k < want * 4 && want > 0; k++) {
      const i = cells[Math.floor(r() * cells.length)];
      if (at(i).plant[LI] === 0) continue;
      at(i).plant[LI]--;
      at(i).food[LI] = Math.min(MAX_CELL_FOOD, at(i).plant[LI] + at(i).opFood[LI]);
      if (PLANTS[s].kind === 'fruiting') at(i).eatenSeason[LI]++;
      eaten[s]++;
      want--;
    }
  }
  const relief = PLANTS.reduce((s, p, k) => s + cellsOf[k].reduce((t, i) => t + at(i).plant[LI], 0) * p.hunger, 0);
  const scarcity = clamp(1 - relief / (Math.max(1, alive) * 4_000_000), 0, 1);
  const dry = d.drop / CL.water_table.max_drop;
  const spread = (mean, width) => {
    const m = Math.round(clamp(mean + (r() - 0.5) * width * 0.4, 0, NEED_MAX));
    return { mean: m, min: Math.round(clamp(m - width * (0.4 + r() * 0.3), 0, NEED_MAX)), max: Math.round(clamp(m + width * (0.5 + r() * 0.4), 0, NEED_MAX)) };
  };
  const coldDrop = Math.max(0, Math.round((60 - d.min) / 40));
  const heatRise = Math.max(0, Math.round((d.max - 300) / 30));
  const coreMean = 370 - Math.round(coldDrop / 2) + Math.round(heatRise / 2);
  const critical = Math.min(alive, Math.round(alive * Math.max(0, scarcity - 0.55) + (dry > 0.8 ? r() * 2 : 0)));
  const none = alive === 0;
  return {
    day: cd,
    alive,
    births: 0,
    deaths,
    critical: none ? 0 : critical,
    hunger: none ? { mean: 0, min: 0, max: 0 } : spread(330000 + 350000 * scarcity, 200000),
    thirst: none ? { mean: 0, min: 0, max: 0 } : spread(420000 + 200000 * dry, 260000),
    energy: none ? { mean: 0, min: 0, max: 0 } : spread(firstDay ? 980000 : 860000, 160000),
    health: none ? { mean: 0, min: 0, max: 0 } : { mean: 1000000 - critical * 15000, min: 1000000 - critical * 60000, max: 1000000 },
    core_temp: none ? { mean: 0, min: 0, max: 0 } : { mean: coreMean, min: coreMean - coldDrop, max: Math.max(370, coreMean + heatRise) },
    food: PLANTS.map((_, s) => cellsOf[s].reduce((t, i) => t + at(i).plant[LI], 0)),
    food_operator: 0,
    eaten,
    eaten_operator: 0,
    water_cells: deeper[Math.min(255, d.drop)],
    frozen_cells: d.frost ? deeper[Math.min(255, d.drop)] - deeper[Math.min(255, d.drop + FREEZE_DEPTH - 1)] : 0,
    area: [census.cx, census.cy],
    food_peak: foodPeak,
    basin_cells: deeper[0],
    food_share: foodPeak > 0 ? Math.min(1000, Math.round((PLANTS.reduce((t, _, s) => t + cellsOf[s].reduce((u, i) => u + at(i).plant[LI], 0), 0) * 1000) / foodPeak)) : 0,
    water_share: deeper[0] > 0 ? Math.round((deeper[Math.min(255, d.drop)] * 1000) / deeper[0]) : 0,
    stored_chunks: 0,
    discovered_chunks: disc.size,
    records: 0,
    snow_cover: d.snowCover,
    temp_min: d.min,
    temp_mean: d.mean,
    temp_max: d.max,
    rain_mm: d.rainMm,
    weather: d.kind,
    ...healthRecord(-1, { infections: DISEASES.map(() => 0), recoveries: DISEASES.map(() => 0), injuries: 0 }),
  };
}

/** Агенты, умершие до запуска: самый жаркий и самый холодный день прошлого. */
function pastDeaths() {
  if (PAST_DAYS < 20) return [];
  const days = [];
  for (let cd = START_DAY + 5; cd < START_DAY + PAST_DAYS; cd++) days.push(dayClimate(cd));
  const hottest = days.reduce((a, b) => (b.max > a.max ? b : a));
  const coldest = days.filter((d) => Math.abs(d.cd - hottest.cd) > 2).reduce((a, b) => (b.min < a.min ? b : a));
  return [
    { id: 11, cd: hottest.cd, cause: hottest.max >= 300 ? 'heatstroke' : 'dehydration' },
    { id: 12, cd: coldest.cd, cause: coldest.min <= -80 ? 'hypothermia' : 'starvation' },
  ];
}

const DEATH_WORD = {
  starvation: 'от голода',
  dehydration: 'от жажды',
  exhaustion: 'от истощения',
  hypothermia: 'от переохлаждения',
  heatstroke: 'от теплового удара',
  illness: 'от болезни',
  old_age: 'от старости',
  injury: 'от раны',
  childbirth: 'при родах',
};
const DEATH_CAUSES = ['dehydration', 'exhaustion', 'heatstroke', 'hypothermia', 'illness', 'injury', 'old_age', 'starvation', 'childbirth'];
/** Какая потребность убивает при каждой причине смерти. */
const LETHAL_NEED = { dehydration: 'thirst', starvation: 'hunger', hypothermia: 'cold', heatstroke: 'heat', exhaustion: 'energy' };
const CRITICAL_WORD = { hunger: 'критический голод', thirst: 'критическая жажда', energy: 'критическая усталость', cold: 'переохлаждение', heat: 'перегрев' };

/** План семей: события годов до сводки в свои такты (их проигрывает прошлое мира). */
let familyPlan = [];
{
  pastDiscovery();
  setCensus(camp.x, camp.y);
  updateWater();
  const dead = pastDeaths();
  // Первые агенты мира: A1–A12 (A11 и A12 умрут в днях сводки).
  for (let id = 1; id <= FOUNDERS; id++) {
    const [x, y] = landCellNear(camp.x + randInt(25) - 12, camp.y + randInt(25) - 12);
    const body = { hunger: 100000 + randInt(300000), thirst: 100000 + randInt(300000), energy: 600000 + randInt(400000) };
    agents.push(makeAgent(id, x, y, body));
  }
  // A7 — старше всех; в молодом мире ему исполняется 45 лет за 35 дней до открытия страницы.
  agents[6].ageAtSpawn = HISTORY_YEARS > 0 ? 26 * TPY + 100 * TPD : ELDER_YEARS * TPY - Math.max(5, PAST_DAYS - 35) * TPD;
  const history = genealogy(HISTORY_END);
  familyPlan = [...history.plan, ...showcasePregnancies(history.st), ...milestones(WATCH_START)];
  const diedBy = (a, t) => history.st.get(a).died !== null && history.st.get(a).died <= t;

  // Растения проживают прошлое вместе с едоками: так сводка и слой еды согласованы.
  let alive = agents.filter((a) => a.born <= HISTORY_END && !diedBy(a, HISTORY_END)).length;
  for (let cd = START_DAY; cd < START_DAY + PAST_DAYS; cd++) {
    now = nowAt(Math.max(0, (cd - DAY0) * TPD));
    newSeason(cd);
    updatePlants(cd, 24);
    const today = dead.filter((x) => x.cd === cd);
    alive -= today.length;
    const deaths = Object.fromEntries(DEATH_CAUSES.map((c) => [c, today.filter((x) => x.cause === c).length]));
    stats.push(pastDay(cd, alive, deaths));
  }
  now = nowAt(tick);
  newSeason(dayOfTick(tick));
  updatePlants(dayOfTick(tick), 6);
  updateWater();

  // Родившиеся в мире живут неподалёку от матери (или отца); малыши — у неё на руках.
  for (const a of agents.filter(bornHere)) {
    const near = [byId(a.mother), byId(a.father)].find((p) => p && !diedBy(p, WATCH_START));
    a.hunger = 100000 + randInt(300000);
    a.thirst = 100000 + randInt(300000);
    a.energy = 600000 + randInt(400000);
    if (near && ageAt(a, WATCH_START) < CARRY_YEARS * TPY) {
      [a.x, a.y] = [near.x, near.y];
      if (a.mother === near.id && !(a.weanAt <= WATCH_START)) [a.nursedBy, a.nursedAt] = [near.id, WATCH_START - 60];
      continue;
    }
    const [cx, cy] = near ? [near.x + randInt(13) - 6, near.y + randInt(13) - 6] : [camp.x + randInt(25) - 12, camp.y + randInt(25) - 12];
    [a.x, a.y] = landCellNear(cx, cy);
  }
  const deadIds = new Set(dead.map((d) => d.id));
  for (const a of agents) {
    if (diedBy(a, WATCH_START) || deadIds.has(a.id) || ageAt(a, WATCH_START) < CARRY_YEARS * TPY) continue;
    const { x, y } = a;
    // Прожитое прошлое: где пил (часть мест уже высохла), что ел, где спал.
    if (PAST_DAYS > 0) {
      for (let k = 0; k < 60 && a.waterMem.size < 6; k++) {
        const cx = x + randInt(41) - 20;
        const cy = y + randInt(41) - 20;
        const i = idx(cx, cy);
        if (at(i).basin[LI] > 0 && at(i).basin[LI] <= 30) a.waterMem.add(i);
      }
      // Знает на вкус то, что в прошлом было съедобным.
      const known = PLANTS.map((_, s) => s).filter((s) => s !== TOXIC && s !== TOADSTOOL && stats.some((d) => d.eaten[s] > 0) && rand() < 0.8);
      for (const s of known) {
        const bites = 5 + randInt(400);
        a.foods.set(s, { relief: PLANTS[s].hunger * (0.92 + rand() * 0.06), bites });
        a.meals.set(s, Math.max(1, Math.round(bites / 3)));
      }
      a.home = { x: x + randInt(9) - 4, y: y + randInt(9) - 4 };
      [a.campNights, a.leanNights] = [3 + randInt(40), randInt(4)];
    }
  }
  // Умершие в днях сводки: до смерти живы (см. план прошлого).
  for (const d of dead) {
    const a = byId(d.id);
    a.noMemory = true;
    const at = (d.cd - DAY0) * TPD + 600 + randInt(300);
    a.death = { tick: at, cause: d.cause, text: `агент A${a.id} ${bySex(a, 'умер', 'умерла')} ${DEATH_WORD[d.cause]} в возрасте ${ageOfText(ageAt(a, at))}` };
  }
}

// Двое «неудачников», чтобы были смерти с цепочкой причин:
// A10 забыл, где вода, и уходит от неё; A9 не находит еду.
agents[9].lost = 'thirst';
agents[9].thirst = 600000;
agents[9].waterMem.clear();
agents[8].lost = 'hunger';
agents[8].hunger = 700000;
agents[8].healthLoss = 600;

// ---------------------------------------------------------------- сутки идут

/** Что происходит за день, пока он не кончился. */
let today = null;

function startDay(cd) {
  today = {
    cd,
    deaths: Object.fromEntries(DEATH_CAUSES.map((c) => [c, 0])),
    death_ages: [],
    eaten: PLANTS.map(() => 0),
    eatenOp: 0,
    infections: DISEASES.map(() => 0),
    recoveries: DISEASES.map(() => 0),
    injuries: 0,
    births_by_sex: [0, 0],
    twin_births: 0,
    miscarriages: 0,
    maternal_deaths: 0,
    first_births: 0,
    first_birth_age_days: 0,
    birth_intervals: 0,
    birth_interval_days: 0,
  };
}
// Прошлое мира по дням: события в свои такты (появление, болезни, раны,
// смерти), здоровье в сводке и летопись — как их восстановил бы сервер genesis.
{
  const watch = tick;
  const A = (id) => agents.find((a) => a.id === id);
  const plan = [];
  const add = (day, hour, minute, fn) => {
    const t = (HISTORY_DAYS + day) * TPD + (hour - START_HOUR) * TPH + minute;
    if (t >= 0 && t < watch) plan.push({ t, fn });
  };
  const from = (b, src, d) => () => {
    const x = illOf(A(src), d);
    if (x && x.stage !== 'immune' && !illOf(A(b), d)) infect(A(b), d, 'contact', x.infected);
  };
  const meal = (id, s) => () => {
    const a = A(id);
    a.meals.set(s, (a.meals.get(s) ?? 0) + 1);
    a.recentMeals.push({ tick, species: s });
    if (!a.foods.has(s)) a.foods.set(s, { relief: PLANTS[s].hunger * 0.95, bites: 1 });
    infect(a, POISONING, 'food', null, s);
  };
  const stagnantDrink = (id) => () => {
    const a = A(id);
    const i = [...a.waterMem][0] ?? idx(a.x, a.y);
    a.recentDrinks.push({ tick, x: xOf(i), y: yOf(i) });
    infect(a, GUT, 'water');
  };
  // Весной — эпидемия простуды: A4 подхватил сам, от него и дальше — ещё четверо.
  add(9, 12, 0, () => infect(A(4), COLD, 'environment'));
  add(11, 22, 40, from(2, 4, COLD));
  add(12, 2, 15, from(6, 4, COLD));
  add(13, 23, 5, from(10, 2, COLD));
  add(15, 21, 30, from(1, 6, COLD));
  // A3 сорвался с обрыва в темноте.
  add(27, 4, 10, () => injure(A(3), 420));
  // В жару — кишечная инфекция от стоячей воды; летом — ядовитые ягоды.
  add(70, 15, 20, stagnantDrink(6));
  add(86, 15, 30, meal(5, TOXIC));
  add(93, 11, 5, meal(8, TOXIC));
  // Совсем недавно: простуда у пожилого A7 и рана у A2 — видно сразу.
  add(PAST_DAYS - 2, 13, 0, () => infect(A(7), COLD, 'environment'));
  add(PAST_DAYS - 1, 23, 40, () => injure(A(2), 560));
  // Умершие до запуска: критическая потребность и смерть в свои такты.
  for (const a of agents.filter((b) => b.death)) {
    const need = LETHAL_NEED[a.death.cause];
    plan.push({ t: a.death.tick - (need === 'cold' || need === 'heat' ? 180 : 900), fn: () => (a.pastCritical = emit(a, 'need_critical', 2, `агент A${a.id}: ${CRITICAL_WORD[need]}`, null, {}, { need }).id) });
    plan.push({
      t: a.death.tick,
      fn: () => {
        Object.assign(a, { alive: false, asleep: false, health: 0, hunger: 0, thirst: 0, energy: 0, ills: [], injury: null });
        emit(a, 'died', 3, a.death.text, a.pastCritical, {}, { cause: a.death.cause, age: ageAt(a, a.death.tick) });
      },
    });
  }
  plan.push(...familyPlan);
  plan.sort((p, q) => p.t - q.t);

  tick = 0;
  // Первые агенты появились в такт 0, когда мир создали; остальные родятся по плану.
  for (const a of agents.filter(founderOf)) a.spawnEvent = emit(a, 'spawned', 2, `агент A${a.id} ${bySex(a, 'появился', 'появилась')}: ${placeText(a.x, a.y)}`).id;
  chronPopulation(0);
  const living = () => agents.filter((a) => a.alive);
  let k = 0;
  // Годы до сводки (если сводки нет — всё прошлое).
  while (k < plan.length && (stats.length === 0 || plan[k].t < HISTORY_END)) {
    settleAll(plan[k].t, living());
    tick = plan[k].t;
    plan[k].fn();
    k++;
  }
  for (const rec of stats) {
    startDay(rec.day);
    const end = dayEndTick(rec.day);
    while (k < plan.length && plan[k].t <= end) {
      settleAll(plan[k].t, living());
      tick = plan[k].t;
      plan[k].fn();
      k++;
    }
    settleAll(end, living());
    tick = end;
    Object.assign(rec, healthRecord(end, today));
    // Смерти прошлых дней по возрасту — по самим умершим в этот день.
    rec.death_ages = [];
    for (const a of agents) {
      if (!a.death || dayOfTick(a.death.tick) !== rec.day) continue;
      const band = deathBand(Math.floor(ageAt(a, a.death.tick) / TPY));
      const row = rec.death_ages.find((x) => x.cause === a.death.cause && x.band === band);
      if (row) row.count++;
      else rec.death_ages.push({ cause: a.death.cause, band, count: 1 });
    }
    chronDay(rec);
  }
  for (; k < plan.length && plan[k].t < watch; k++) {
    settleAll(plan[k].t, living());
    tick = plan[k].t;
    plan[k].fn();
  }
  settleAll(watch, living());
  tick = watch;
}
startDay(dayOfTick(tick));

function spreadOf(values) {
  if (values.length === 0) return { mean: 0, min: 0, max: 0 };
  return { mean: Math.round(values.reduce((s, v) => s + v, 0) / values.length), min: Math.min(...values), max: Math.max(...values) };
}

function finishDay() {
  const d = dayClimate(today.cd);
  const alive = agents.filter((a) => a.alive);
  stats.push({
    day: today.cd,
    alive: alive.length,
    births: today.births_by_sex[0] + today.births_by_sex[1],
    deaths: today.deaths,
    critical: alive.filter((a) => NEEDS.some((n) => levelOf(a, n) >= CRITICAL)).length,
    hunger: spreadOf(alive.map((a) => a.hunger)),
    thirst: spreadOf(alive.map((a) => a.thirst)),
    energy: spreadOf(alive.map((a) => a.energy)),
    health: spreadOf(alive.map((a) => a.health)),
    core_temp: spreadOf(alive.map((a) => Math.round(a.core / 100))),
    food: PLANTS.map((_, s) => cellsOf[s].reduce((t, i) => t + at(i).plant[LI], 0)),
    food_operator: censusChunks().reduce((t, c) => t + c.opFood.reduce((s, v) => s + v, 0), 0),
    eaten: today.eaten,
    eaten_operator: today.eatenOp,
    water_cells: censusChunks().reduce((t, c) => t + c.depth.reduce((s, v) => s + (v > 0 ? 1 : 0), 0), 0),
    frozen_cells: censusChunks().reduce((t, c) => t + c.waterFlags.reduce((s, v) => s + (v & 1), 0), 0),
    area: [census.cx, census.cy],
    food_peak: foodPeak,
    basin_cells: deeper[0],
    food_share: foodPeak > 0 ? Math.min(1000, Math.round((PLANTS.reduce((t, _, s) => t + cellsOf[s].reduce((u, i) => u + at(i).plant[LI], 0), 0) * 1000) / foodPeak)) : 0,
    water_share: deeper[0] > 0 ? Math.round((censusChunks().reduce((t, c) => t + c.depth.reduce((s, v) => s + (v > 0 ? 1 : 0), 0), 0) * 1000) / deeper[0]) : 0,
    stored_chunks: [...chunks.values()].filter((c) => c.touched).length,
    discovered_chunks: disc.size,
    records: [...chunks.values()].filter((c) => c.touched).reduce((t, c) => t + c.eatenSeason.reduce((n, v, i) => n + (v > 0 || c.opFood[i] > 0 ? 1 : 0), 0), 0),
    snow_cover: d.snowCover,
    temp_min: d.min,
    temp_mean: d.mean,
    temp_max: d.max,
    rain_mm: d.rainMm,
    weather: d.kind,
    ...healthRecord(tick - 1, today),
  });
  chronDay(stats[stats.length - 1]);
  // Группа ушла далеко от старта: запись в летописи на 10, 25, 50 и 100 км.
  if (alive.length > 0) {
    const mid = (v) => v.sort((p, q) => p - q)[v.length >> 1];
    const mx = mid(alive.map((a) => a.x));
    const my = mid(alive.map((a) => a.y));
    const km = (Math.hypot(mx - START.x, my - START.y) * CELL_M) / 1000;
    for (const mark of [10, 25, 50, 100]) {
      if (km >= mark && !goneMarks.has(mark)) {
        goneMarks.add(mark);
        chronAdd(tick, 'group_far', `Группа ушла на ${mark}\u00a0км от старта.`);
      }
    }
    setCensus(mx, my);
  }
  roamCamp(ROAM);
}
const goneMarks = new Set();

// Дорожка: по такту на запись, у каждой — тройки для всех агентов.
const track = []; // { tick, entries }

function recordTrack() {
  const carried = careNow().carriedBy;
  const entries = agents.map((a) => [
    a.x,
    a.y,
    (a.asleep ? 1 : 0) | (a.alive ? 0 : 2) | (a.alive && isSick(a) ? 4 : 0) | (a.alive && a.injury ? 8 : 0) | (carried.has(a.id) ? 16 : 0),
  ]);
  track.push({ tick, entries });
  for (const e of entries) if (!(e[2] & 2)) atXY(e[0], e[1]).trail[LI]++;
  while (track.length > TRACK) {
    const old = track.shift();
    for (const e of old.entries) if (!(e[2] & 2) && atXY(e[0], e[1]).trail[LI] > 0) atXY(e[0], e[1]).trail[LI]--;
  }
}

function moveTo(a, nx, ny) {
  if (!inBounds(nx, ny) || !passable(idx(nx, ny))) return false;
  const descent = at(idx(a.x, a.y)).elevation[LI] - at(idx(nx, ny)).elevation[LI];
  const drop = descent > 0 ? Math.max(at(idx(nx, ny)).rugged[LI], Math.floor(descent / 25)) : 0;
  a.x = nx;
  a.y = ny;
  a.action = 'move';
  if (a.injury) a.injury.walked++;
  // Шаг вниз с крутого перепада в темноте или без сил может поранить.
  if (drop >= FALL_DROP_DM && (now.light < 300 || a.energy < 150000) && rand() * 1000 < FALL_PERMILLE) injure(a, between(150, 900));
  return true;
}

function randomStep(a, prefer) {
  const dirs = DIRS();
  for (let k = dirs.length - 1; k > 0; k--) {
    const j = randInt(k + 1);
    [dirs[k], dirs[j]] = [dirs[j], dirs[k]];
  }
  if (prefer) dirs.sort((p, q) => prefer(a.x + q[0], a.y + q[1]) - prefer(a.x + p[0], a.y + p[1]));
  for (const [dx, dy] of dirs) if (moveTo(a, a.x + dx, a.y + dy)) return;
  a.action = 'idle';
}

const RELIEVED_WORD = { hunger: 'утолил голод', thirst: 'утолил жажду', energy: 'отдохнул', cold: 'согрелся', heat: 'остыл' };
const RELIEVED_WORD_F = { hunger: 'утолила голод', thirst: 'утолила жажду', energy: 'отдохнула', cold: 'согрелась', heat: 'остыла' };

function checkCritical(a, need) {
  const level = levelOf(a, need);
  if (level >= CRITICAL && a.critical[need] === null) {
    // У need_critical причины нет: это первое звено цепочки (как в ядре).
    a.critical[need] = emit(a, 'need_critical', 2, `агент A${a.id}: ${CRITICAL_WORD[need]}`, null, {}, { need }).id;
    a.criticalSince[need] = tick;
  } else if (level < 500000 && a.critical[need] !== null) {
    emit(a, 'need_relieved', 1, `агент A${a.id} ${bySex(a, RELIEVED_WORD, RELIEVED_WORD_F)[need]}`, a.critical[need], {}, { need });
    a.critical[need] = null;
    delete a.criticalSince[need];
  }
}

/** Ближайшая клетка в квадрате до max, где hit(i): шагов (Chebyshev) или null. */
function nearest(x, y, max, hit) {
  for (let r = 0; r <= max; r++) {
    for (let cy = y - r; cy <= y + r; cy++) {
      for (let cx = x - r; cx <= x + r; cx++) {
        if (Math.max(Math.abs(cx - x), Math.abs(cy - y)) !== r || !inBounds(cx, cy)) continue;
        if (hit(idx(cx, cy))) return r;
      }
    }
  }
  return null;
}

function die(a, cause) {
  a.alive = false;
  a.asleep = false;
  const i = idx(a.x, a.y);
  const age = ageAt(a, tick);
  const lethal = LETHAL_NEED[cause];
  const text = `агент A${a.id} ${bySex(a, 'умер', 'умерла')} ${DEATH_WORD[cause]} в возрасте ${ageOfText(age)}`;
  const facts = [];
  // Как у genesis: что было до запуска сервера, неизвестно.
  const since = a.born >= WATCH_START ? 'за всю жизнь' : `с начала наблюдения (${timeText(WATCH_START)})`;
  const last = (at, verb) => (at !== null ? `Последний раз ${verb}: ${timeText(at)}, за ${spanText(tick - at)} до смерти.` : `Не ${verb} ни разу ${since}.`);
  const tended = (need, what) => (a.lastTended[need] !== undefined ? [`Оператор ${what}: ${timeText(a.lastTended[need])}, за ${spanText(tick - a.lastTended[need])} до смерти.`] : []);
  const toWater = () => {
    const r = nearest(a.x, a.y, 64, drinkable);
    if (r === 0) return 'Вода была на том же участке.';
    if (r === null) return `В ${distText(64)} вокруг воды не было.`;
    return `До ближайшей воды было ${distText(r)}.`;
  };
  if (cause === 'dehydration') {
    facts.push(toWater());
    facts.push(`Агент помнил мест с водой: ${a.waterMem.size}.`);
    facts.push(last(a.lastDrank, 'пил'));
    facts.push(...tended('thirst', 'напоил агента'));
  } else if (cause === 'starvation') {
    const r = nearest(a.x, a.y, 40, (j) => at(j).food[LI] > 0);
    if (r === 0) facts.push('Еда была на том же участке.');
    else if (r === null) facts.push(`В ${distText(40)} вокруг еды не было.`);
    else facts.push(`Ближайшая еда была в ${distText(r)}.`);
    facts.push(`Агент помнил мест с едой: ${a.foodMem.size}.`);
    facts.push(last(a.lastAte, 'ел'));
    facts.push(...tended('hunger', 'накормил агента'));
  } else if (cause === 'exhaustion') {
    facts.push(...tended('energy', 'дал агенту отдохнуть'));
  } else if (cause === 'illness' || cause === 'injury') {
    facts.push(...healthFacts(a));
    if (cause === 'injury' && a.injury) facts.push('Свежая тяжёлая рана (тяжелее 50\u00a0%) кровоточит: здоровье уходит, пока она не подживёт; во сне и в отдыхе рана заживает вдвое быстрее.');
    if (a.hunger >= HUNGRY) facts.push(`Голод перед смертью: ${Math.floor(a.hunger / 10000)}\u00a0%; голодному болезнь тяжелее, а рана заживает медленнее.`);
    if (a.thirst >= CRITICAL) facts.push(`Жажда перед смертью: ${Math.floor(a.thirst / 10000)}\u00a0%.`);
    if (age >= ELDER_YEARS * TPY) facts.push('С 45 лет болезни тяжелее, а иммунитет после них короче.');
    facts.push(last(a.lastAte, 'ел'));
    facts.push(last(a.lastDrank, 'пил'));
  } else if (cause === 'old_age') {
    facts.push('Смерть от старости: с 45 лет шанс умереть растёт с каждым годом.');
    const years = Math.floor(age / TPY);
    const daily = OLD_AGE_HAZARD_PPM[clamp(years - ELDER_YEARS, 0, OLD_AGE_HAZARD_PPM.length - 1)] / 1e6;
    const yearly = (1 - (1 - daily) ** 365) * 100;
    const chance = yearly < 1 ? 'меньше 1\u00a0%' : yearly >= 99.5 ? 'больше 99\u00a0%' : `около ${Math.round(yearly)}\u00a0%`;
    facts.push(`В ${ageText(age)} шанс умереть от старости — ${chance} в год.`);
    facts.push(`Наибольшее здоровье в этом возрасте: ${Math.floor(maxHealth(age) / 10000)}\u00a0%.`);
    facts.push(...healthFacts(a));
  } else {
    const cold = cause === 'hypothermia';
    const here = lapse(at(i).elevation[LI]);
    const from = tick - minuteOfTick(tick);
    let low = now.air - here;
    let high = low;
    for (let t = Math.max(0, from); t < tick; t += 10) {
      const v = airAt(t) - here;
      low = Math.min(low, v);
      high = Math.max(high, v);
    }
    facts.push(`Воздух в момент смерти: ${tempText(now.air - here)}, погода: ${WEATHER_WORD[now.day.kind]}; с начала суток от ${tempText(low)} до ${tempText(high)}.`);
    facts.push(`Перед смертью: тело ${tempText(Math.round(a.core / 100))}, ощущалось ${tempText(a.felt)}.`);
    if (cold && a.hunger >= CRITICAL) facts.push(`Голод перед смертью: ${Math.floor(a.hunger / 10000)}\u00a0%; голодный дрожит слабее и мёрзнет быстрее.`);
    if (!cold && a.thirst >= CRITICAL) facts.push(`Жажда перед смертью: ${Math.floor(a.thirst / 10000)}\u00a0%; без воды пот почти не охлаждает.`);
    if (a.wet >= 500) facts.push('Тело было мокрым (от дождя или воды).');
    if (at(i).depth[LI] > 0) facts.push('Агент стоял в воде.');
    if (cold) {
      const n = agents.filter((b) => b.alive && Math.abs(b.x - a.x) <= 1 && Math.abs(b.y - a.y) <= 1).length;
      facts.push(`Других агентов рядом (до ${distText(1)}): ${n}.`);
    } else {
      facts.push(shadeAt(i) > 0 ? 'Агент был в тени деревьев.' : 'На участке, где умер агент, тени не было.');
      facts.push(toWater());
    }
    if (a.criticalSince[lethal] !== undefined) {
      const span = spanText(tick - a.criticalSince[lethal]);
      facts.push(cold ? `Переохлаждение длилось ${span}.` : `Перегрев длился ${span}.`);
    }
    facts.push(...tended(lethal, cold ? 'согрел агента' : 'охладил агента'));
  }
  facts.push(`Возраст: ${ageText(age)}.`);
  const worst = sickIlls(a).sort((p, q) => q.severity - p.severity)[0];
  const why = cause === 'illness' ? worst?.fellIll ?? null : cause === 'injury' ? a.injury?.event ?? null : cause === 'old_age' ? null : a.critical[lethal] ?? a.spawnEvent;
  const ev = emit(a, 'died', 3, text, why, {}, { cause, age });
  a.death = { tick, cause, text };
  // Тело и здоровье умершего не хранятся.
  a.ills = [];
  a.injury = null;
  a.facts = facts;
  ev.facts = facts; // не уходит в JSON событий, см. publicEvent
  noteDeath(cause, age);
}

const shadeAt = (i) => (at(i).species[LI] === NO_PLANT ? 0 : PLANTS[at(i).species[LI]].shade);

/** Ощущаемая температура: воздух клетки, мокрота, вода, ветер, тень, соседи, движение. */
function feltOf(a, i) {
  const air = now.air - lapse(at(i).elevation[LI]);
  let f = air - Math.round((a.wet * 60) / 1000);
  if (at(i).depth[LI] > 0) f -= 40;
  if (now.storm) f -= 30;
  if (shadeAt(i) > 0 && now.light >= SHADE_LIGHT && air >= SHADE_AIR) f -= shadeAt(i);
  // Деревья укрывают от ветра в холод.
  if (shadeAt(i) > 0 && air < 0) f += 30;
  const near = agents.filter((b) => b !== a && b.alive && Math.abs(b.x - a.x) <= 1 && Math.abs(b.y - a.y) <= 1).length;
  f += 20 * Math.min(3, near);
  if (a.action === 'move') f += 20;
  if (a.asleep) f -= 10;
  return Math.round(f);
}

function warmBody(a, i) {
  a.felt = feltOf(a, i);
  if (now.raining && shadeAt(i) === 0) a.wet += 4;
  else if (now.raining || now.snowing) a.wet += 2;
  if (at(i).depth[LI] > 0) a.wet += 40;
  a.wet -= now.air > 200 && now.light > 500 ? 4 : 1;
  a.wet = clamp(a.wet, 0, 1000);
  if (a.felt < COMFORT_LOW) {
    const shiver = a.hunger < CRITICAL ? 10 : 4;
    a.core += Math.min(0, shiver - (COMFORT_LOW - a.felt) * 0.03);
  } else if (a.felt > COMFORT_HIGH) {
    const sweat = a.thirst < CRITICAL ? 10 : 2;
    a.core += Math.max(0, (a.felt - COMFORT_HIGH) * 0.12 - sweat);
  }
  if (a.felt >= COMFORT_LOW - 50 && a.felt <= COMFORT_HIGH + 30) a.core += clamp(37000 + feverOf(a) - a.core, -15, 15);
  a.core = Math.round(clamp(a.core, 25000, 44000));
}

function seesDriedWater(a) {
  for (const i of a.waterMem) {
    const x = xOf(i);
    const y = yOf(i);
    if (Math.max(Math.abs(x - a.x), Math.abs(y - a.y)) <= 2 && at(i).depth[LI] === 0) {
      a.waterMem.delete(i);
      a.waterDried++;
    }
  }
}

function eat(a, i) {
  a.action = 'eat';
  at(i).touched = true;
  if (at(i).opFood[LI] > 0) {
    at(i).opFood[LI]--;
    a.hunger = Math.max(0, a.hunger - OPERATOR_RELIEF);
    today.eatenOp++;
  } else {
    const s = at(i).species[LI];
    const p = PLANTS[s];
    at(i).plant[LI]--;
    if (p.kind === 'fruiting') at(i).eatenSeason[LI]++;
    a.hunger = Math.max(0, a.hunger - p.hunger);
    a.thirst = Math.max(0, a.thirst - p.thirst);
    today.eaten[s]++;
    const k = a.foods.get(s) ?? { relief: p.hunger, bites: 0 };
    k.relief = k.relief * 0.8 + p.hunger * (0.9 + rand() * 0.1) * 0.2;
    k.bites++;
    a.foods.set(s, k);
    // Куски одного вида подряд — одна трапеза.
    const lastBite = a.recentMeals.findLast((m) => m.species === s);
    if (!lastBite || tick - lastBite.tick >= MEAL_GAP) a.meals.set(s, (a.meals.get(s) ?? 0) + 1);
    a.recentMeals.push({ tick, species: s });
    if (a.recentMeals.length > 30) a.recentMeals.shift();
    poisonFrom(a, s);
  }
  at(i).food[LI] = Math.min(MAX_CELL_FOOD, at(i).plant[LI] + at(i).opFood[LI]);
  a.lastAte = tick;
  emit(a, 'ate', 0, `агент A${a.id} ${bySex(a, 'поел', 'поела')}`);
  if (a.foodMem.size < 400) a.foodMem.add(i);
}

/** К ближайшей еде в 15 клетках; нет такой — бродит. */
function seekFood(a) {
  let target = null;
  for (let r = 1; r <= 15 && !target; r++) {
    for (let cy = a.y - r; cy <= a.y + r && !target; cy++) {
      for (let cx = a.x - r; cx <= a.x + r; cx++) {
        if (Math.max(Math.abs(cx - a.x), Math.abs(cy - a.y)) !== r || !inBounds(cx, cy)) continue;
        const j = idx(cx, cy);
        if (canEat(a, j) && passable(j)) {
          target = [cx, cy];
          break;
        }
      }
    }
  }
  if (!target) {
    // Рядом пусто: уходит в одну сторону, пока не найдёт.
    if (!a.heading || rand() < 0.01) a.heading = DIRS()[randInt(8)];
    const [hx, hy] = a.heading;
    randomStep(a, (x, y) => (x - a.x) * hx + (y - a.y) * hy + rand() * 0.5);
    if (a.action !== 'move') a.heading = null;
    return undefined;
  }
  const [tx, ty] = target;
  return randomStep(a, (x, y) => -Math.max(Math.abs(tx - x), Math.abs(ty - y)) + rand() * 0.2);
}

// ---------------------------------------------------------------- [персонажи] показ настроений
//
// ТОЛЬКО ДЛЯ УЧЕБНОГО СЕРВЕРА И ТОЛЬКО ДЛЯ СНИМКОВ: с GENESIS_MOODS=1 первые
// десять агентов стоят в ряд на лугу, и состояние каждого закреплено так,
// чтобы страница показала по одному выражению лица из таблицы «Что выражают
// лица» (scene/mood.ts), по порядку: A1 спит, A2 страдает, A3 больно, A4
// болен, A5 мёрзнет, A6 жарко, A7 тревожится, A8 устал, A9 доволен, A10
// спокоен. Страница об этом не знает: она видит обычные кадры и карточки.
// К настоящему миру и к серверу genesis это отношения не имеет.
const MOOD_SHOW = process.env.GENESIS_MOODS === '1';
let moodSpot = null;

/** Ровный ряд луга без деревьев и воды ближе всего к середине карты. */
function moodRow() {
  // Кроны деревьев закрывают клетки выше себя, поэтому деревьев не должно быть и на несколько рядов ниже.
  const tall = (s) => s === TREE || s === FRUIT || s === NUT;
  const open = (x, y) => inBounds(x, y) && at(idx(x, y)).basin[LI] === 0 && at(idx(x, y)).depth[LI] === 0 && !tall(at(idx(x, y)).species[LI]);
  // Ровное место: без уступов рельефа (ступень страницы — 70 единиц высоты) в самом ряду и рядом.
  const level = (x, y) => Math.floor(at(idx(x, y)).elevation[LI] / 70);
  const even = (x, y) => Math.abs(at(idx(x, y)).elevation[LI] - at(idx(x + 1, y)).elevation[LI]) < 12 && Math.abs(at(idx(x, y)).elevation[LI] - at(idx(x, y + 1)).elevation[LI]) < 12;
  for (const flat of [true, false]) {
    for (let r = 0; r < 56; r++) {
      for (const y of [START.y - r, START.y + r]) {
        for (let x = START.x - 58; x < START.x + 32; x++) {
          let ok = true;
          for (let k = 0; k < 24 && ok; k++) {
            for (let dy = -2; dy <= 5 && ok; dy++) ok = open(x + k, y + dy) && (!flat || dy > 3 || (level(x + k, y + dy) === level(x, y) && even(x + k, y + dy)));
            ok &&= at(idx(x + k, y)).species[LI] === GRASS;
          }
          if (ok) return [x + 2, y];
        }
      }
    }
  }
  return [START.x - 12, START.y];
}

function pinMood(a) {
  if (a.id > 10) return false;
  moodSpot ??= moodRow();
  a.x = moodSpot[0] + (a.id - 1) * 2;
  a.y = moodSpot[1];
  a.asleep = false;
  a.action = 'idle';
  a.lost = null;
  a.hunger = 400000;
  a.thirst = 400000;
  a.energy = 620000;
  a.health = maxHealth(ageAt(a, tick));
  a.core = 37000;
  a.felt = 210;
  a.wet = 0;
  if (a.id !== 3) a.injury = null;
  if (a.id !== 4) a.ills = a.ills.filter((x) => x.stage === 'immune');
  switch (a.id) {
    case 1: // спит
      a.asleep = true;
      a.action = 'sleep';
      a.energy = 420000;
      break;
    case 2: // страдает: критическая жажда
      a.thirst = 870000;
      break;
    case 3: // больно: открытая рана
      if (!a.injury) injure(a, 420);
      break;
    case 4: { // болен: простуда с признаками
      const x = illOf(a, COLD);
      if (!x || x.stage === 'immune') infect(a, COLD, 'environment');
      const y = illOf(a, COLD);
      if (y && y.stage !== 'sick') fallIll(a, y);
      break;
    }
    case 5: // мёрзнет: тело остыло
      a.core = 35500;
      a.felt = 20;
      break;
    case 6: // жарко: тело перегрелось
      a.core = 39000;
      a.felt = 360;
      break;
    case 7: // тревожится: голоден, но ещё не критически
      a.hunger = 660000;
      break;
    case 8: // устал
      a.energy = 310000;
      break;
    case 9: // доволен: сыт, напоен и полон сил
      a.hunger = 120000;
      a.thirst = 150000;
      a.energy = 900000;
      break;
    default: // спокоен
      break;
  }
  return true;
}

function stepAgent(a) {
  if (!a.alive) return;
  if (MOOD_SHOW && pinMood(a)) return; // [персонажи] только для снимков
  if (careFor(a)) return;
  settleAll(tick, [a]);
  suffer(a);
  a.hunger = Math.min(NEED_MAX, a.hunger + 260);
  a.thirst = Math.min(NEED_MAX, a.thirst + (now.air > 250 ? 700 : 520));
  if (a.asleep) a.energy = Math.min(NEED_MAX, a.energy + 1500);
  else if (a.action === 'rest') a.energy = Math.min(NEED_MAX, a.energy + 200);
  else a.energy = Math.max(0, a.energy - 420);
  const i = idx(a.x, a.y);
  const cold = coldOf(a) > 300000 || a.felt < COMFORT_LOW - 100;
  const hot = a.felt > COMFORT_HIGH && now.light >= SHADE_LIGHT;

  if (a.asleep) {
    a.action = 'sleep';
    if (a.energy >= 950000 || (a.thirst > 900000 && a.lost !== 'thirst') || (now.light >= 300 && a.energy >= 750000)) {
      a.asleep = false;
      a.action = 'idle';
      emit(a, 'woke_up', 1, `агент A${a.id} ${bySex(a, 'проснулся, спал', 'проснулась, спала')} ${spanText(tick - a.sleepSince)}`);
    }
  } else if (a.energy <= 0) {
    a.asleep = true;
    a.sleepSince = tick;
    a.action = 'sleep';
    emit(a, 'collapsed', 2, `агент A${a.id} ${bySex(a, 'обессилел и уснул', 'обессилела и уснула')} на месте`, a.critical.energy);
  } else if ((a.energy < 160000 || (now.light < 100 && a.energy < 600000)) && a.thirst < 850000 && a.hunger < 850000) {
    a.asleep = true;
    a.sleepSince = tick;
    a.action = 'sleep';
    updateHome(a);
    emit(a, 'fell_asleep', 1, `агент A${a.id} ${bySex(a, 'уснул', 'уснула')}`);
  } else if (a.lost === 'thirst') {
    randomStep(a, (x, y) => waterDist(a, x, y) + rand() * 3);
  } else if (a.thirst > 600000) {
    if (waterDist(a, a.x, a.y) >= 0 && waterDist(a, a.x, a.y) <= 1) {
      a.thirst = Math.max(0, a.thirst - 220000);
      a.action = 'drink';
      a.lastDrank = tick;
      emit(a, 'drank', 0, `агент A${a.id} ${bySex(a, 'попил', 'попила')}`);
      let w = drinkable(i) ? i : -1;
      for (const [dx, dy] of DIRS()) {
        if (w >= 0) break;
        const j = idx(a.x + dx, a.y + dy);
        if (drinkable(j)) w = j;
      }
      if (w >= 0) {
        a.waterMem.add(w);
        a.recentDrinks.push({ tick, x: xOf(w), y: yOf(w) });
        if (a.recentDrinks.length > 10) a.recentDrinks.shift();
        // Стоячая тёплая вода изредка даёт кишечную инфекцию.
        if (at(w).waterFlags[LI] & 2 && !illOf(a, GUT) && rand() * 1e6 < DISEASES[GUT].water * MOCK_WATER) infect(a, GUT, 'water');
      }
    } else {
      randomStep(a, (x, y) => (waterDist(a, x, y) >= 0 ? -waterDist(a, x, y) + rand() * 0.5 : -999));
    }
  } else if (a.hunger > 600000 && a.lost !== 'hunger') {
    if (canEat(a, i)) eat(a, i);
    else seekFood(a);
  } else if ((feelingOf(a).malaise >= 250 || feelingOf(a).pain >= 150) && rand() < 0.9) {
    // Плохо или больно: лежит, бережёт рану.
    a.action = 'rest';
  } else if (avoidIll(a)) {
    // Отошёл от больного на вид.
  } else if (cold) {
    // Холодно: к другим агентам, рядом с ними — лечь.
    const others = agents.filter((b) => b !== a && b.alive);
    const close = others.some((b) => Math.abs(b.x - a.x) <= 1 && Math.abs(b.y - a.y) <= 1);
    if (close || others.length === 0) a.action = 'rest';
    else {
      const t = others.reduce((p, b) => (Math.hypot(b.x - a.x, b.y - a.y) < Math.hypot(p.x - a.x, p.y - a.y) ? b : p));
      randomStep(a, (x, y) => -Math.hypot(t.x - x, t.y - y) + rand() * 0.3);
    }
  } else if (hot) {
    // Жарко: в тень, там переждать.
    if (shadeAt(i) > 0) a.action = 'rest';
    else randomStep(a, (x, y) => (inBounds(x, y) ? shadeAt(idx(x, y)) + rand() * 6 : -999));
  } else if (a.hunger > 300000 && canEat(a, i) && rand() < 0.4) {
    eat(a, i);
  } else if (rand() < 0.55) {
    randomStep(a, a.lost === 'hunger' ? (x, y) => (inBounds(x, y) ? -at(idx(x, y)).food[LI] + rand() * 10 : -999) : campPull(a));
  } else {
    a.action = 'idle';
  }

  const j = idx(a.x, a.y);
  // Что видит бодрствующий агент, то открыто на карте.
  if (!a.asleep) seeBlocks(a.id, a.x, a.y, now.light >= 300 ? SIGHT_DAY : SIGHT_DARK, tick);
  warmBody(a, j);
  seesDriedWater(a);
  for (const n of NEEDS) checkCritical(a, n);

  const lethal = a.thirst >= NEED_MAX || a.hunger >= NEED_MAX || coldOf(a) >= NEED_MAX || heatOf(a) >= NEED_MAX;
  a.health = Math.min(a.health, bodyMaxHealth(ageAt(a, tick)));
  if (lethal) a.health = Math.max(0, a.health - a.healthLoss);
  // Пока болен или кровоточит рана, здоровье само не восстанавливается; с 45 лет его предел ниже.
  else if (a.hunger < 500000 && a.thirst < 500000 && !isSick(a) && !(a.injury && injuryNow(a.injury) > 500)) a.health = Math.min(bodyMaxHealth(ageAt(a, tick)), a.health + 300);
  if (a.health <= 0) {
    const cause =
      a.thirst >= NEED_MAX ? 'dehydration'
      : a.hunger >= NEED_MAX ? 'starvation'
      : coldOf(a) >= NEED_MAX ? 'hypothermia'
      : heatOf(a) >= NEED_MAX ? 'heatstroke'
      : isSick(a) ? 'illness'
      : a.injury ? 'injury'
      : 'exhaustion';
    die(a, cause);
  }
}

/** Дальше 14 участков от стоянки агент без дела идёт обратно к ней. */
function campPull(a) {
  if (Math.max(Math.abs(camp.x - a.x), Math.abs(camp.y - a.y)) <= 14) return null;
  return (x, y) => -Math.max(Math.abs(camp.x - x), Math.abs(camp.y - y)) + rand() * 3;
}

/** Участки суши этого дня в квадрате: только на них кладут и убирают еду. */
function landCells(x, y, r) {
  const out = [];
  for (let cy = y - r; cy <= y + r; cy++) for (let cx = x - r; cx <= x + r; cx++) if (inBounds(cx, cy) && at(idx(cx, cy)).depth[LI] === 0) out.push(idx(cx, cy));
  return out;
}

function applyCommand(cmd) {
  const extra = { command_id: cmd.id };
  const done = (ev) => {
    const p = proposals.find((x) => x.command_id === cmd.id);
    if (p) p.result = { applied: ev.kind === 'command_applied', text: ev.text, event: ev.id };
  };
  const reject = (why) => done(emit(null, 'command_rejected', 2, `команда №${cmd.id} отклонена: ${why}`, null, extra));
  const c = cmd.command;
  if (c.type === 'add_food') {
    if (!inBounds(c.x, c.y)) return reject('место слишком далеко от старта');
    const cells = landCells(c.x, c.y, c.radius);
    if (cells.length === 0) return reject('на этом месте вода');
    for (const i of cells) {
      at(i).touched = true;
      at(i).opFood[LI] = Math.min(MAX_CELL_FOOD - at(i).plant[LI], at(i).opFood[LI] + c.units);
      at(i).food[LI] = Math.min(MAX_CELL_FOOD, at(i).plant[LI] + at(i).opFood[LI]);
    }
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена, участков: ${cells.length}`, null, extra));
  } else if (c.type === 'clear_food') {
    if (!inBounds(c.x, c.y)) return reject('место слишком далеко от старта');
    const cells = landCells(c.x, c.y, c.radius);
    if (cells.length === 0) return reject('на этом месте вода');
    for (const i of cells) {
      at(i).touched = true;
      // Урожай пропадает до следующего сезона, злаки и зелень отрастут с нуля.
      if (at(i).species[LI] !== NO_PLANT && PLANTS[at(i).species[LI]].kind === 'fruiting') at(i).eatenSeason[LI] = Math.min(255, at(i).eatenSeason[LI] + at(i).plant[LI]);
      at(i).plant[LI] = 0;
      at(i).opFood[LI] = 0;
      at(i).food[LI] = 0;
    }
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена, участков: ${cells.length}`, null, extra));
  } else if (c.type === 'spawn_agent') {
    if (!inBounds(c.x, c.y)) return reject('место слишком далеко от старта');
    if (at(idx(c.x, c.y)).depth[LI] > 0) return reject('на этом месте вода');
    if (agents.filter((a) => a.alive).length >= MAX_AGENTS) return reject(`агентов уже слишком много (не больше ${MAX_AGENTS})`);
    const a = makeAgent(agents.length + 1, c.x, c.y, { hunger: 200000, thirst: 200000, energy: 900000 });
    a.born = tick;
    if (c.sex != null) a.sex = c.sex;
    if (c.age_years != null) a.ageAtSpawn = c.age_years * TPY;
    a.elder = a.ageAtSpawn >= ELDER_YEARS * TPY;
    agents.push(a);
    a.spawnEvent = emit(a, 'spawned', 2, `агент A${a.id} ${bySex(a, 'появился', 'появилась')}: ${placeText(a.x, a.y)}`).id;
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена`, null, extra));
  } else if (c.type === 'tend_agent') {
    const a = agents.find((x) => x.id === c.agent && x.alive);
    if (!a) return reject('такого живого агента нет');
    if (c.need === 'hunger') a.hunger = 0;
    else if (c.need === 'thirst') a.thirst = 0;
    else if (c.need === 'energy') a.energy = NEED_MAX;
    else a.core = 37000;
    a.lastTended[c.need] = tick;
    if (a.critical[c.need] !== null) {
      emit(a, 'need_relieved', 1, `агент A${a.id} ${bySex(a, RELIEVED_WORD, RELIEVED_WORD_F)[c.need]}`, a.critical[c.need], {}, { need: c.need });
      a.critical[c.need] = null;
      delete a.criticalSince[c.need];
    }
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена`, null, extra));
  } else if (c.type === 'infect_agent') {
    const a = agents.find((x) => x.id === c.agent && x.alive);
    if (!a) return reject('такого живого агента нет');
    const why = infectCheck(a, c.disease);
    if (why) return reject(why);
    const d = DISEASES.findIndex((x) => x.id === c.disease);
    infect(a, d, 'operator', d === WOUND ? a.injury.event : null);
    if (d === WOUND) a.injury.infected = true;
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена`, null, extra));
  } else if (c.type === 'heal_agent') {
    const a = agents.find((x) => x.id === c.agent && x.alive);
    if (!a) return reject('такого живого агента нет');
    if (!needsHealing(a)) return reject('агент здоров: лечить нечего');
    for (const x of a.ills.filter((y) => y.stage !== 'immune')) recover(a, x);
    healWound(a);
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена`, null, extra));
  } else {
    regrowth = c.percent;
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена`, null, extra));
  }
  return undefined;
}

function step() {
  const before = dayOfTick(tick);
  tick++;
  now = nowAt(tick);
  const cd = dayOfTick(tick);
  if (cd !== before) {
    finishDay();
    startDay(cd);
    newSeason(cd);
    updateWater();
    dayMilestones();
  }
  while (commandQueue.length) applyCommand(commandQueue.shift());
  for (const a of agents) if (a.alive && a.pregnancy) pregnancyStep(a);
  if (minuteOfTick(tick) === 12 * TPH) introduce();
  for (const a of agents) stepAgent(a);
  spreadContact();
  if (minuteOfTick(tick) === TPD - 1) dayEndHealth();
  if (tick % TPH === 0) updatePlants(cd, 1);
  recordTrack();
  for (const e of discNew.splice(0)) {
    const who = agents.find((a) => a.id === e.by);
    emit(who ?? null, 'chunk_discovered', 0, `агент A${e.by} ${who ? bySex(who, 'первым увидел', 'первой увидела') : 'первым увидел'} новые места: ${placeText(e.cx * CH + CH / 2, e.cy * CH + CH / 2)}`, null, { cx: e.cx, cy: e.cy });
  }
}

recordTrack();
// Последние сутки мира: чтобы сразу были дорожка для перемотки и смерть с причинами.
for (let k = 0; k < STARTUP_STEPS; k++) step();
outbox = [];

// ---------------------------------------------------------------- кадры

const tickTimes = []; // [время, тик] за последние секунды

function actualSpeed() {
  const t = Date.now();
  while (tickTimes.length > 2 && t - tickTimes[0][0] > 3000) tickTimes.shift();
  if (paused || tickTimes.length < 2) return 0;
  const [t0, k0] = tickTimes[0];
  const dt = (t - t0) / 1000;
  if (dt <= 0) return 0;
  return Math.round(((tick - k0) / dt) * 60 * 10) / 10;
}

function frame() {
  const alive = agents.filter((a) => a.alive);
  const care = careNow();
  const d = now.day;
  return {
    instance: INSTANCE,
    tick,
    time: timeOf(tick),
    time_text: timeText(tick),
    date: dateOut(tick),
    weather: { kind: d.kind, text: WEATHER_WORD[d.kind], air: now.air, light: now.light, raining: now.raining, snowing: now.snowing, storm: now.storm },
    water: { drop: d.drop, frost: d.frost, snow_cover: d.snowCover, stagnant: d.mean > STAGNANT_TEMP, version: waterVersion },
    paused,
    speed: { requested: speed.requested, max: speed.max, actual: actualSpeed() },
    alive: alive.length,
    dead: agents.length - alive.length,
    agents: alive.map((a) => {
      const age = ageAt(a, tick);
      return {
        id: a.id,
        x: a.x,
        y: a.y,
        asleep: a.asleep,
        action: a.action,
        hunger: a.hunger,
        thirst: a.thirst,
        energy: a.energy,
        health: Math.min(a.health, bodyMaxHealth(age)),
        health_max: bodyMaxHealth(age),
        need: needOf(a),
        marks: marksOf(a),
        sex: sexOf(a),
        stage: stageOf(age).id,
        size: sizeAt(age),
        carried_by: care.carriedBy.get(a.id) ?? null,
        carrying: care.carrying.get(a.id) ?? null,
        pregnant: a.pregnancy !== null,
        mother: age < 12 * TPY ? a.mother : null,
        pregnancy_visible: a.pregnancy !== null && tick - a.pregnancy.conceived >= PREGNANCY_VISIBLE * TPD,
        age_days: Math.floor(age / TPD),
      };
    }),
    map: { version: discVersion, chunks: disc.size },
    last_link: tick >= TPH ? { segment: Math.floor(tick / TPH), hash: hashHex(Math.floor(tick / TPH)) } : null,
  };
}

function hashHex(n) {
  const r = mulberry32(n * 7919 + 1);
  let s = '';
  for (let i = 0; i < 64; i++) s += Math.floor(r() * 16).toString(16);
  return s;
}

function publicEvent(ev) {
  const { facts, meta, ...rest } = ev;
  void facts;
  void meta;
  return rest;
}

// ---------------------------------------------------------------- поток

const clients = new Set();
let lastSentTick = -1;
let lastSentAt = 0;
let forceFrame = false;

function sse(res, event, data) {
  res.write(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`);
}

function broadcast() {
  const t = Date.now();
  if (t - lastSentAt < 100) return;
  if (outbox.length) {
    const evs = outbox.map(publicEvent);
    outbox = [];
    for (const c of clients) sse(c, 'events', evs);
  }
  if (tick !== lastSentTick || forceFrame) {
    const f = frame();
    for (const c of clients) sse(c, 'frame', f);
    lastSentTick = tick;
    lastSentAt = t;
    forceFrame = false;
  }
}

let acc = 0;
let lastLoop = Date.now();
setInterval(() => {
  const t = Date.now();
  const dt = t - lastLoop;
  lastLoop = t;
  if (paused && steps > 0) {
    // Шаг на паузе: такты подряд, мир остаётся на паузе.
    const until = t + 12;
    while (steps > 0 && Date.now() < until) {
      step();
      steps--;
    }
    if (steps === 0) forceFrame = true;
  } else if (!paused) {
    if (speed.max) {
      const until = t + 12;
      let n = 0;
      while (Date.now() < until && n < 400) {
        step();
        n++;
      }
    } else {
      acc += (dt / 60000) * speed.requested;
      let n = 0;
      while (acc >= 1 && n < 2000) {
        step();
        acc -= 1;
        n++;
      }
      if (n >= 2000) acc = 0;
    }
    tickTimes.push([t, tick]);
  } else {
    acc = 0;
  }
  broadcast();
}, 20);

setInterval(() => {
  for (const c of clients) c.write(': ping\n\n');
}, 15000);

// ---------------------------------------------------------------- HTTP

const STATIC = {
  '/': ['index.html', 'text/html; charset=utf-8'],
  '/index.html': ['index.html', 'text/html; charset=utf-8'],
  '/app.js': ['app.js', 'text/javascript; charset=utf-8'],
  '/app.css': ['app.css', 'text/css; charset=utf-8'],
};

function send(res, status, body, type = 'application/json; charset=utf-8', headers = {}) {
  const data = typeof body === 'string' || Buffer.isBuffer(body) ? body : JSON.stringify(body);
  res.writeHead(status, { 'Content-Type': type, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', ...headers });
  res.end(data);
}

const fail = (res, status, error) => send(res, status, { error });
const NOT_ALLOWED = 'Этот адрес не принимает такой запрос.';
const GET_PATHS = new Set([
  '/v1/health',
  '/v1/world',
  '/v1/manifest',
  '/v1/openapi.json',
  '/v1/map/discovered',
  '/v1/map/live',
  '/v1/map/coarse',
  '/v1/layers/disease',
  '/v1/chronicle',
  '/v1/state',
  '/v1/stream',
  '/v1/events',
  '/v1/track',
  '/v1/stats',
  '/v1/lineages',
]);

const MAX_BODY = 2 * 1024 * 1024;

function readBody(req) {
  return new Promise((resolve, reject) => {
    let size = 0;
    const chunks = [];
    req.on('data', (c) => {
      size += c.length;
      if (size > MAX_BODY) {
        reject(Object.assign(new Error('too big'), { tooBig: true }));
        req.pause();
      } else chunks.push(c);
    });
    req.on('end', () => resolve(Buffer.concat(chunks).toString('utf8')));
    req.on('error', reject);
  });
}

function intParam(q, name, def, min, max) {
  const raw = q.get(name);
  if (raw === null || raw === '') return def;
  if (!/^-?\d+$/.test(raw)) return NaN;
  const n = Number(raw);
  return n < min || n > max ? NaN : n;
}

// ---------------------------------------------------------------- карта: четыре адреса и правило тумана

const BIN = 'application/octet-stream';
const CONFIG_DIGEST = fakeHash({ seed: SEED, source: SOURCE }).slice(0, 12);
const MAX_CHUNK = MAX_COORD / CH;
const inRange = (c) => Number.isInteger(c) && c >= -MAX_CHUNK - 1 && c <= MAX_CHUNK;
const chunkInWorld = (cx, cy) => inRange(cx) && inRange(cy);
const maskHex = (mask) => Buffer.from(mask).toString('hex');

/** Может ли посетитель смотреть неоткрытую местность: ключ владельца и возможность профиля. */
function mayReveal(req) {
  return req.headers['x-genesis-token'] === TOKEN && PROFILE.features['ui.reveal_terrain'] === 'on';
}

/** GET /v1/map/discovered[?since=<версия>][&after=cx:cy] */
function discoveredOut(q) {
  const sinceRaw = q.get('since');
  const afterRaw = q.get('after');
  if (sinceRaw !== null && !/^\d+$/.test(sinceRaw)) return 'неверный параметр since';
  let after = null;
  if (afterRaw !== null) {
    const m = /^(-?\d+):(-?\d+)$/.exec(afterRaw);
    if (!m) return 'неверный параметр after';
    after = [Number(m[1]), Number(m[2])];
  }
  const since = sinceRaw === null ? null : Number(sinceRaw);
  // Версия из будущего (страница пережила перезапуск) — отдаём всё.
  const full = since === null || since > discVersion;
  let list = [...disc.values()].sort((a, b) => a.cy - b.cy || a.cx - b.cx);
  if (!full) list = list.filter((e) => e.changed > since);
  if (after) list = list.filter((e) => e.cy > after[1] || (e.cy === after[1] && e.cx > after[0]));
  const out = { version: discVersion, tick, full, bounds: discBounds, chunks: list.slice(0, DISCOVERED_MAX_ENTRIES).map((e) => [e.cx, e.cy, e.tick, e.by, maskHex(e.mask)]) };
  if (list.length > DISCOVERED_MAX_ENTRIES) {
    const last = list[DISCOVERED_MAX_ENTRIES - 1];
    out.next = [last.cx, last.cy];
  }
  return out;
}

/** GET /v1/map/chunk/{cx}/{cy}: "GNCK", u16 версия 1, u16 N, i32 cx, i32 cy и слои по строкам. */
function chunkBinary(c) {
  const buf = Buffer.alloc(CHUNK_BYTES);
  buf.write('GNCK', 0, 'ascii');
  buf.writeUInt16LE(1, 4);
  buf.writeUInt16LE(CH, 6);
  buf.writeInt32LE(c.cx, 8);
  buf.writeInt32LE(c.cy, 12);
  for (let i = 0; i < CHN; i++) buf.writeInt32LE(c.elevation[i], CHUNK_HEADER + 4 * i);
  let at0 = CHUNK_HEADER + 4 * CHN;
  for (const plane of [c.basin, c.rugged, c.hillshade, c.species, c.richness, c.foodCap]) {
    Buffer.from(plane.buffer, plane.byteOffset, CHN).copy(buf, at0);
    at0 += CHN;
  }
  return buf;
}

/** Тропы: 255 × √(min(посещений, 24) / 24), не меньше 1 там, где ходили. */
const trailByte = (v) => (v === 0 ? 0 : Math.max(1, Math.round(255 * Math.sqrt(Math.min(v, TRAIL_VISITS_FULL) / TRAIL_VISITS_FULL))));

/** GET /v1/map/live?chunks=cx:cy,…: заголовок 24 байта и по квадрату — cx, cy и четыре слоя. */
function liveBinary(list) {
  const buf = Buffer.alloc(LIVE_HEADER + list.length * LIVE_ENTRY);
  buf.write('GNLV', 0, 'ascii');
  buf.writeUInt16LE(1, 4);
  buf.writeUInt16LE(CH, 6);
  buf.writeBigUInt64LE(BigInt(Math.max(0, tick)), 8);
  buf.writeUInt32LE(waterVersion, 16);
  buf.writeUInt16LE(list.length, 20);
  buf.writeUInt16LE(0, 22);
  list.forEach((c, k) => {
    const o = LIVE_HEADER + k * LIVE_ENTRY;
    buf.writeInt32LE(c.cx, o);
    buf.writeInt32LE(c.cy, o + 4);
    for (let i = 0; i < CHN; i++) {
      buf[o + 8 + i] = Math.min(255, c.food[i]);
      buf[o + 8 + CHN + i] = c.depth[i];
      buf[o + 8 + 2 * CHN + i] = c.waterFlags[i];
      buf[o + 8 + 3 * CHN + i] = trailByte(c.trail[i]);
    }
  });
  return buf;
}

// Грубая карта: блок 8 × 8 участков — средняя высота (i16, метры), вода (0–64), преобладающий вид.
const coarseFull = new Map();
const coarseSketch = new Map();

function coarseOf(cx, cy) {
  const k = ckey(cx, cy);
  let out = coarseFull.get(k);
  if (out) return out;
  const c = getChunk(cx, cy);
  out = Buffer.alloc(BLOCKS * BLOCKS * 4);
  const count = new Uint16Array(256);
  for (let b = 0; b < BLOCKS * BLOCKS; b++) {
    const bx = (b % BLOCKS) * BLK;
    const by = Math.floor(b / BLOCKS) * BLK;
    let sum = 0;
    let water = 0;
    count.fill(0);
    for (let y = by; y < by + BLK; y++) {
      for (let x = bx; x < bx + BLK; x++) {
        const i = y * CH + x;
        sum += c.elevation[i];
        if (c.basin[i] > 0) water++;
        else count[c.species[i]]++;
      }
    }
    let best = NO_PLANT;
    let bestN = 0;
    for (let s = 0; s < NO_PLANT; s++) {
      if (count[s] > bestN) {
        bestN = count[s];
        best = s;
      }
    }
    out.writeInt16LE(Math.round(sum / (BLK * BLK) / 10), b * 4);
    out[b * 4 + 2] = Math.min(COARSE_WATER_FULL, water);
    out[b * 4 + 3] = best;
  }
  if (coarseFull.size > 20000) coarseFull.clear();
  coarseFull.set(k, out);
  return out;
}

/** Набросок неоткрытого квадрата: только рельеф, без создания самого квадрата. Блок — целиком вода или суша. */
function sketchOf(cx, cy) {
  const k = ckey(cx, cy);
  let out = coarseSketch.get(k);
  if (out) return out;
  out = Buffer.alloc(BLOCKS * BLOCKS * 4);
  for (let b = 0; b < BLOCKS * BLOCKS; b++) {
    const x = cx * CH + (b % BLOCKS) * BLK;
    const y = cy * CH + Math.floor(b / BLOCKS) * BLK;
    const e = (elevAt(x + 2, y + 2) + elevAt(x + 5, y + 2) + elevAt(x + 2, y + 5) + elevAt(x + 5, y + 5)) / 4;
    out.writeInt16LE(Math.round(e / 10), b * 4);
    out[b * 4 + 2] = e <= WATER_LEVEL ? COARSE_WATER_FULL : 0;
    out[b * 4 + 3] = NO_PLANT;
  }
  if (coarseSketch.size > 20000) coarseSketch.clear();
  coarseSketch.set(k, out);
  return out;
}

function coarseBinary(cx0, cy0, w, h, reveal) {
  const parts = [Buffer.alloc(COARSE_HEADER)];
  const head = parts[0];
  head.write('GNCO', 0, 'ascii');
  head.writeUInt16LE(1, 4);
  head.writeUInt16LE(CH, 6);
  head.writeInt32LE(cx0, 8);
  head.writeInt32LE(cy0, 12);
  head.writeUInt16LE(w, 16);
  head.writeUInt16LE(h, 18);
  for (let cy = cy0; cy < cy0 + h; cy++) {
    for (let cx = cx0; cx < cx0 + w; cx++) {
      if (disc.has(ckey(cx, cy))) parts.push(Buffer.from([1]), coarseOf(cx, cy));
      else if (reveal) parts.push(Buffer.from([2]), sketchOf(cx, cy));
      else parts.push(Buffer.from([0]));
    }
  }
  return Buffer.concat(parts);
}

/** Адреса карты. true — ответ отправлен. */
function mapRoute(req, res, path, q) {
  const asked = q.get('reveal') === '1';
  const reveal = asked && mayReveal(req);
  if (path === '/v1/map/discovered') {
    const out = discoveredOut(q);
    if (typeof out === 'string') fail(res, 400, out);
    else send(res, 200, out);
    return true;
  }
  const m = /^\/v1\/map\/chunk\/([^/]*)\/([^/]*)$/.exec(path);
  if (m) {
    // Как у genesis: номер не целое число — 400, а не «нет такого адреса».
    if (!/^-?\d+$/.test(m[1]) || !/^-?\d+$/.test(m[2])) return fail(res, 400, 'номер квадрата должен быть целым числом'), true;
    const cx = Number(m[1]);
    const cy = Number(m[2]);
    if (!chunkInWorld(cx, cy)) return fail(res, 400, 'квадрат слишком далеко от старта'), true;
    if (!disc.has(ckey(cx, cy)) && !reveal) {
      // Как authorize() в genesis: без ключа — 401; ключ есть, но профиль запрещает — 403 с type.
      if (asked && req.headers['x-genesis-token'] !== TOKEN) fail(res, 401, NEED_KEY);
      else if (asked) send(res, 403, { error: `профиль публикации «${PROFILE.profile_id}» не разрешает смотреть неоткрытую местность`, type: 'disabled-by-publication-profile' });
      else send(res, 403, { error: 'эту местность ещё никто не видел', type: 'undiscovered' });
      return true;
    }
    const etag = `"${CONFIG_DIGEST}-${cx}-${cy}"`;
    if (req.headers['if-none-match'] === etag) {
      res.writeHead(304, { ETag: etag, 'Cache-Control': 'no-cache' });
      res.end();
      return true;
    }
    send(res, 200, chunkBinary(getChunk(cx, cy)), BIN, { ETag: etag, 'Cache-Control': 'no-cache' });
    return true;
  }
  if (path === '/v1/map/live') {
    const raw = q.get('chunks') ?? '';
    const items = raw.split(',');
    if (raw === '' || items.length > LIVE_MAX_CHUNKS || items.some((s) => !/^-?\d+:-?\d+$/.test(s))) {
      return fail(res, 400, `chunks — от 1 до ${LIVE_MAX_CHUNKS} квадратов вида cx:cy через запятую`), true;
    }
    const list = [];
    for (const s of items) {
      const [cx, cy] = s.split(':').map(Number);
      if (!chunkInWorld(cx, cy)) return fail(res, 400, 'квадрат слишком далеко от старта'), true;
      if (disc.has(ckey(cx, cy)) || reveal) list.push(getChunk(cx, cy));
    }
    send(res, 200, liveBinary(list), BIN);
    return true;
  }
  if (path === '/v1/map/coarse') {
    const num = (name) => (/^-?\d+$/.test(q.get(name) ?? '') ? Number(q.get(name)) : NaN);
    const [cx0, cy0, w, h] = [num('cx0'), num('cy0'), num('w'), num('h')];
    if ([cx0, cy0, w, h].some(Number.isNaN) || w < 1 || h < 1 || w > COARSE_MAX_SIDE || h > COARSE_MAX_SIDE) {
      return fail(res, 400, `нужны cx0, cy0 и w, h от 1 до ${COARSE_MAX_SIDE}`), true;
    }
    if (!chunkInWorld(cx0, cy0) || !chunkInWorld(cx0 + w - 1, cy0 + h - 1)) return fail(res, 400, 'квадрат слишком далеко от старта'), true;
    send(res, 200, coarseBinary(cx0, cy0, w, h, reveal), BIN);
    return true;
  }
  return false;
}

/** Как /v1/stats у genesis: столбцы по дням, не больше MAX_STATS_DAYS. */
function statsOut(q) {
  const raw = (name) => {
    const v = q.get(name);
    if (v === null) return undefined;
    return /^\d+$/.test(v) ? Number(v) : NaN;
  };
  const from0 = raw('from_day');
  const to0 = raw('to_day');
  if (Number.isNaN(from0)) return 'неверный параметр from_day';
  if (Number.isNaN(to0)) return 'неверный параметр to_day';
  const first = stats.length ? stats[0].day : null;
  const last = stats.length ? stats[stats.length - 1].day : null;
  const cap = MAX_STATS_DAYS - 1;
  let from;
  let to;
  if (from0 === undefined && to0 === undefined) [from, to] = [Math.max(first ?? 0, (last ?? 0) - cap), last ?? 0];
  else if (from0 === undefined) [from, to] = [Math.max(0, to0 - cap), to0];
  else if (to0 === undefined) [from, to] = [from0, from0 + cap];
  else [from, to] = [from0, Math.min(to0, from0 + cap)];
  if (from > to) return 'from_day не может быть больше to_day';
  const days = stats.filter((d) => d.day >= from && d.day <= to);
  const col = (f) => days.map(f);
  const spread = (k) => ({ mean: col((d) => d[k].mean), min: col((d) => d[k].min), max: col((d) => d[k].max) });
  return {
    first_day: first,
    last_day: last,
    from_day: days.length ? days[0].day : null,
    to_day: days.length ? days[days.length - 1].day : null,
    max_days: MAX_STATS_DAYS,
    species: PLANTS_OUT,
    weather_kinds: WEATHER_KINDS,
    day: col((d) => d.day),
    date_text: col((d) => dayText(d.day)),
    year: col((d) => dateOfDay(d.day).year),
    month: col((d) => dateOfDay(d.day).month),
    day_of_month: col((d) => dateOfDay(d.day).day),
    alive: col((d) => d.alive),
    births: col((d) => d.births),
    deaths: Object.fromEntries(DEATH_CAUSES.map((c) => [c, col((d) => d.deaths[c])])),
    critical: col((d) => d.critical),
    hunger: spread('hunger'),
    thirst: spread('thirst'),
    energy: spread('energy'),
    health: spread('health'),
    core_temp: spread('core_temp'),
    food: PLANTS.map((_, s) => col((d) => d.food[s])),
    food_operator: col((d) => d.food_operator),
    eaten: PLANTS.map((_, s) => col((d) => d.eaten[s])),
    eaten_operator: col((d) => d.eaten_operator),
    water_cells: col((d) => d.water_cells),
    frozen_cells: col((d) => d.frozen_cells),
    area: col((d) => d.area),
    food_peak: col((d) => d.food_peak),
    basin_cells: col((d) => d.basin_cells),
    food_share: col((d) => d.food_share),
    water_share: col((d) => d.water_share),
    stored_chunks: col((d) => d.stored_chunks),
    discovered_chunks: col((d) => d.discovered_chunks),
    records: col((d) => d.records),
    snow_cover: col((d) => d.snow_cover),
    temp_min: col((d) => d.temp_min),
    temp_mean: col((d) => d.temp_mean),
    temp_max: col((d) => d.temp_max),
    rain_mm: col((d) => d.rain_mm),
    weather: col((d) => d.weather),
    diseases: DISEASES_OUT,
    sick: DISEASES.map((_, k) => col((d) => d.sick[k])),
    incubating: DISEASES.map((_, k) => col((d) => d.incubating[k])),
    immune: DISEASES.map((_, k) => col((d) => d.immune[k])),
    infections: DISEASES.map((_, k) => col((d) => d.infections[k])),
    recoveries: DISEASES.map((_, k) => col((d) => d.recoveries[k])),
    sick_agents: col((d) => d.sick_agents),
    injured: col((d) => d.injured),
    injuries: col((d) => d.injuries),
    age_days: spread('age_days'),
    elders: col((d) => d.elders),
    births_female: col((d) => d.births_by_sex[0]),
    births_male: col((d) => d.births_by_sex[1]),
    twin_births: col((d) => d.twin_births),
    miscarriages: col((d) => d.miscarriages),
    maternal_deaths: col((d) => d.maternal_deaths),
    pregnant: col((d) => d.pregnant),
    nursing_mothers: col((d) => d.nursing_mothers),
    stages: STAGES.map(({ id, name }) => ({ id, name })),
    stage_female: STAGES.map((_, i) => col((d) => d.stages[i][0])),
    stage_male: STAGES.map((_, i) => col((d) => d.stages[i][1])),
    pyramid_bands: PYRAMID_LABELS,
    pyramid_female: PYRAMID_LABELS.map((_, i) => col((d) => d.pyramid[i][0])),
    pyramid_male: PYRAMID_LABELS.map((_, i) => col((d) => d.pyramid[i][1])),
    max_generation: col((d) => d.max_generation),
    death_bands: DEATH_LABELS,
    deaths_by_age: DEATH_LABELS.map((_, b) => col((d) => (d.death_ages ?? []).filter((x) => x.band === b).reduce((n, x) => n + x.count, 0))),
    death_ages: col((d) => d.death_ages ?? []),
    first_births: col((d) => d.first_births),
    first_birth_age_days: col((d) => d.first_birth_age_days),
    birth_intervals: col((d) => d.birth_intervals),
    birth_interval_days: col((d) => d.birth_interval_days),
  };
}

// Поля каждой команды; все — целые числа. need — отдельно.
const COMMAND_FIELDS = {
  add_food: ['x', 'y', 'radius', 'units'],
  set_regrowth: ['percent'],
  clear_food: ['x', 'y', 'radius'],
  spawn_agent: ['x', 'y'],
  tend_agent: ['agent'],
  infect_agent: ['agent'],
  heal_agent: ['agent'],
};
const NOT_CONTRACT = 'запрос не по договору: проверьте поля и их типы по docs/api-v1.md';

// Форма команды, как её читает сервер genesis до проверки доступа:
// известный type, все поля, целые числа, need из списка. null — форма верна.
function commandShapeError(c) {
  if (!c || typeof c !== 'object' || !Object.hasOwn(COMMAND_FIELDS, c.type)) return NOT_CONTRACT;
  if (!COMMAND_FIELDS[c.type].every((f) => Number.isInteger(c[f]))) return NOT_CONTRACT;
  if (c.type === 'spawn_agent') {
    if (c.sex != null && c.sex !== 'female' && c.sex !== 'male') return NOT_CONTRACT;
    if (c.age_years != null && !Number.isInteger(c.age_years)) return NOT_CONTRACT;
  }
  if (c.type === 'tend_agent' && !NEEDS.includes(c.need)) return NOT_CONTRACT;
  if (c.type === 'infect_agent' && typeof c.disease !== 'string') return NOT_CONTRACT;
  return null;
}

// Пределы значений, после проверки доступа, по воде этого дня. Форма уже
// проверена. Строка — ошибка, объект — команда.
function validateCommand(c) {
  const cell = () => (!inBounds(c.x, c.y) ? 'место слишком далеко от старта' : null);
  const square = () => {
    if (c.radius < 0 || c.radius > 16) return 'радиус должен быть от 0 до 16 участков (до 1,2 км)';
    if (landCells(c.x, c.y, c.radius).length === 0) return 'в этом месте нет суши: еда бывает только на суше';
    return null;
  };
  if (c.type === 'add_food') {
    const bad = cell() ?? square();
    if (bad) return bad;
    if (c.units < 1 || c.units > 250) return 'количество еды должно быть от 1 до 250 единиц';
    return { type: 'add_food', x: c.x, y: c.y, radius: c.radius, units: c.units };
  }
  if (c.type === 'set_regrowth') {
    if (c.percent < 0 || c.percent > 1000) return 'рост растений должен быть от 0 до 1000 %';
    return { type: 'set_regrowth', percent: c.percent };
  }
  if (c.type === 'clear_food') {
    const bad = cell() ?? square();
    if (bad) return bad;
    return { type: 'clear_food', x: c.x, y: c.y, radius: c.radius };
  }
  if (c.type === 'spawn_agent') {
    const bad = cell();
    if (bad) return bad;
    if (at(idx(c.x, c.y)).depth[LI] > 0) return 'на этом месте вода';
    if (agents.filter((a) => a.alive).length >= MAX_AGENTS) return `агентов уже слишком много (не больше ${MAX_AGENTS})`;
    if (c.age_years != null && (c.age_years < 0 || c.age_years > 100)) return 'возраст — от 0 до 100 лет';
    const out = { type: 'spawn_agent', x: c.x, y: c.y };
    if (c.sex != null) out.sex = c.sex;
    if (c.age_years != null) out.age_years = c.age_years;
    return out;
  }
  const a = agents.find((x) => x.id === c.agent && x.alive);
  if (!a) return 'такого живого агента нет';
  if (c.type === 'infect_agent') return infectCheck(a, c.disease) ?? { type: 'infect_agent', agent: c.agent, disease: c.disease };
  if (c.type === 'heal_agent') return needsHealing(a) ? { type: 'heal_agent', agent: c.agent } : 'агент здоров: лечить нечего';
  return { type: 'tend_agent', agent: c.agent, need: c.need };
}

/** Как сервер genesis: «: женщина, 27 лет», «: мальчик, 4 года», «: новорождённая девочка». */
function spawnWho(sex, years) {
  if (sex == null && years == null) return '';
  if (years === 0) return sex === 'female' ? ': новорождённая девочка' : sex === 'male' ? ': новорождённый мальчик' : ': новорождённый';
  if (years == null) return sex === 'female' ? ': женщина' : ': мужчина';
  const age = `${years} ${plural(years, 'год', 'года', 'лет')}`;
  if (sex == null) return `: возраст ${age}`;
  const word =
    years < 12 ? (sex === 'female' ? 'девочка' : 'мальчик') : years < 16 ? (sex === 'female' ? 'девушка' : 'юноша') : sex === 'female' ? 'женщина' : 'мужчина';
  return `: ${word}, ${age}`;
}

const TEND_SUMMARY = {
  hunger: (id) => `Накормить агента A${id}`,
  thirst: (id) => `Напоить агента A${id}`,
  energy: (id) => `Дать отдохнуть агенту A${id}`,
  cold: (id) => `Согреть агента A${id}`,
  heat: (id) => `Охладить агента A${id}`,
};

function summaryOf(c) {
  if (c.type === 'add_food') {
    if (c.radius === 0) return `Добавить ${c.units} ед. еды на участок: ${placeText(c.x, c.y)}`;
    const n = landCells(c.x, c.y, c.radius).length;
    return `Добавить по ${c.units} ед. еды на ${n} ${plural(n, 'участок', 'участка', 'участков')} суши вокруг места: ${placeText(c.x, c.y)}`;
  }
  if (c.type === 'clear_food') {
    if (c.radius === 0) return `Убрать еду с участка: ${placeText(c.x, c.y)}`;
    const n = landCells(c.x, c.y, c.radius).length;
    return `Убрать еду с ${n} ${plural(n, 'участка', 'участков', 'участков')} суши вокруг места: ${placeText(c.x, c.y)}`;
  }
  if (c.type === 'spawn_agent') return `Новый агент: ${placeText(c.x, c.y)}${spawnWho(c.sex, c.age_years)}`;
  if (c.type === 'tend_agent') return TEND_SUMMARY[c.need](c.agent);
  if (c.type === 'infect_agent') return `Заразить агента A${c.agent}: ${DISEASES.find((d) => d.id === c.disease).name}`;
  if (c.type === 'heal_agent') {
    const a = agents.find((x) => x.id === c.agent);
    const what = a.ills.filter((x) => x.stage !== 'immune').map((x) => DISEASES[x.d].name);
    if (a.injury) what.push('рана');
    return `Вылечить агента A${c.agent}: ${what.join(', ')}`;
  }
  const drought = c.percent === 0 ? ' (засуха: съеденные растения не отрастают)' : '';
  return `Рост растений: ${c.percent}\u00a0% от обычного, сейчас ${regrowth}\u00a0%${drought}`;
}

// Кого агент предпочёл бы в пару: в макете — до трёх ближайших живых
// взрослых другого пола, все «мало знакомы».
function partnersOut(a) {
  if (!a.alive || ageAt(a, tick) < 16 * TPY) return [];
  return agents
    .filter((o) => o.alive && o.id !== a.id && sexOf(o) !== sexOf(a) && ageAt(o, tick) >= 16 * TPY)
    .map((o) => [Math.max(Math.abs(o.x - a.x), Math.abs(o.y - a.y)), o])
    .sort((p, q) => p[0] - q[0] || p[1].id - q[1].id)
    .slice(0, 3)
    .map(([, o]) => ({
      agent: o.id,
      appeal: 100,
      familiar_hours: 0,
      mated: 0,
      looked_ill: false,
      reared_together: false,
      text: `A${o.id} — мало знакомы`,
    }));
}

function agentOut(a) {
  const body = a.alive;
  const age = ageAt(a, a.death ? a.death.tick : tick);
  const stage = stageOf(age);
  const [feels, feelsText] = body ? feelsOf(a) : [null, null];
  const foods = [...a.foods.entries()]
    .map(([s, k]) => ({ species: s, id: PLANTS[s].id, name: PLANTS[s].name, relief: Math.round(k.relief), bites: k.bites }))
    .sort((p, q) => q.relief - p.relief);
  return {
    id: a.id,
    alive: a.alive,
    x: a.x,
    y: a.y,
    asleep: a.asleep,
    // Тело умершего не хранится.
    hunger: body ? a.hunger : null,
    thirst: body ? a.thirst : null,
    energy: body ? a.energy : null,
    health: body ? Math.min(a.health, bodyMaxHealth(age)) : 0,
    health_max: bodyMaxHealth(age),
    action: body ? a.action : null,
    action_text: body ? ACTION_TEXT[a.action] ?? 'стоит на месте' : null,
    core_temp: body ? Math.round(a.core / 100) : null,
    felt_temp: body ? a.felt : null,
    wet: body ? a.wet : null,
    feels,
    feels_text: feelsText,
    born_tick: a.born,
    age_text: ageText(age),
    age_days: Math.floor(age / TPD),
    age_years: Math.floor(age / TPY),
    life_stage: stage.id,
    life_stage_text: stage.name,
    life_text: lifeText(a, age),
    sex: sexOf(a),
    generation: a.generation,
    family: familyOut(a),
    reproduction: a.alive ? reproductionOut(a) : null,
    condition: a.alive ? conditionOut(a) : null,
    memory: a.noMemory
      ? null
      : {
          water_places: a.waterMem.size,
          food_places: a.foodMem.size,
          water_dried: a.waterDried,
          home: a.home,
          foods,
          aversions: [...a.aversions.entries()]
            .filter(([s]) => aversionUntil(a, s) > 0)
            .map(([s, v]) => ({
              species: s,
              id: PLANTS[s].id,
              name: PLANTS[s].name,
              since_tick: v.since,
              until_tick: aversionUntil(a, s),
              meals: Math.max(v.sick, a.meals.get(s) ?? 0),
              sick: v.sick,
              illness: DISEASES[v.illness].id,
              text: `не ест: ${PLANTS[s].name} — ${afterSick(v.illness, v.since)}`,
            })),
          bad_water: a.badWater
            .filter((w) => w.until > tick)
            .map((w) => ({ x: w.x, y: w.y, since_tick: w.since, until_tick: w.until, text: `не пьёт воду у (${w.x}, ${w.y}) — ${afterSick(w.illness, w.since)}` })),
          avoiding: [...a.avoiding.entries()].filter(([, t]) => tick - t <= TPH).map(([id]) => id).sort((p, q) => p - q),
          partners: partnersOut(a),
          kin: [],
          care: null,
          attached_to: null,
        },
    recent_events: a.recent.slice(-10).map(publicEvent),
    death: a.death,
    camp: a.alive && a.home ? campOut(a) : null,
  };
}

async function handle(req, res) {
  const host = req.headers.host || '';
  if (host !== `127.0.0.1:${PORT}` && host !== `localhost:${PORT}`) {
    return fail(res, 403, 'Запрос с чужим адресом отклонён.');
  }
  const url = new URL(req.url || '/', `http://${host}`);
  const path = url.pathname;
  const q = url.searchParams;

  // Как у сервера genesis: известный адрес с чужим методом — 405, неизвестный — 404.
  const postOnly = path === '/v1/control' || /^\/v1\/proposals\/\d+\/(confirm|reject)$/.test(path);
  const getOnly = path in STATIC || GET_PATHS.has(path) || /^\/v1\/(events\/\d+\/why|agents\/\d+(\/story|\/tree|\/dossier|\/decisions)?|map\/chunk\/[^/]*\/[^/]*)$/.test(path);
  const known = postOnly || getOnly || path === '/v1/proposals';
  if (req.method !== 'GET' && req.method !== 'HEAD') {
    if (req.method !== 'POST' || getOnly) return fail(res, known ? 405 : 404, known ? NOT_ALLOWED : 'Нет такого адреса.');
    const owner = req.headers['x-genesis-token'] === TOKEN;
    // Как authorize() в genesis: без ключа — 401, запрет профиля — 403 с type.
    // true — отказ уже отправлен.
    const deny = (action, commandType) => {
      if (!owner) {
        fail(res, 401, NEED_KEY);
        return true;
      }
      const why = deniedByProfile(action, commandType);
      if (!why) return false;
      send(res, 403, { error: why, type: 'disabled-by-publication-profile' });
      return true;
    };
    if (!known) return fail(res, 404, 'Нет такого адреса.');
    // …/confirm и …/reject тело не читают, как у сервера genesis.
    const m = /^\/v1\/proposals\/(\d+)\/(confirm|reject)$/.exec(path);
    if (m) {
      if (m[2] === 'reject' && !owner) return fail(res, 401, NEED_KEY);
      const p = proposals.find((x) => x.id === Number(m[1]));
      if (!p) return fail(res, 404, 'Такого предложения нет.');
      if (m[2] === 'confirm' && deny('confirm', p.command.type)) return undefined;
      if (p.status !== 'pending') {
        return fail(res, 409, p.status === 'queued' ? 'Предложение уже подтверждено.' : 'Предложение уже отменено.');
      }
      if (m[2] === 'confirm') {
        p.status = 'queued';
        p.command_id = nextCommandId++;
        commandQueue.push({ id: p.command_id, command: p.command });
      } else {
        p.status = 'rejected';
      }
      return send(res, 200, p);
    }
    let raw;
    try {
      raw = await readBody(req);
    } catch (e) {
      if (e && e.tooBig) return fail(res, 413, 'Тело запроса больше 2 МБ.');
      return fail(res, 400, 'Тело запроса — не JSON.');
    }
    // У /v1/control доступ проверяется до разбора тела, но после его размера.
    if (path === '/v1/control' && deny('control_clock')) return undefined;
    let body;
    try {
      body = JSON.parse(raw);
    } catch {
      return fail(res, 400, 'Тело запроса — не JSON.');
    }
    if (!body || typeof body !== 'object') return fail(res, 422, NOT_CONTRACT);
    if (path === '/v1/control') {
      if (body.action === 'pause' || body.action === 'resume') {
        paused = body.action === 'pause';
        steps = 0;
      } else if (body.action === 'step') {
        const ticks = body.ticks === undefined ? 1 : body.ticks;
        if (!Number.isInteger(ticks) || ticks < 1 || ticks > MAX_STEP) return fail(res, 422, 'ticks должно быть целым числом от 1 до 1440');
        if (!paused) return fail(res, 409, 'шаг возможен только на паузе');
        steps += ticks;
      } else if (body.action === 'speed') {
        if (body.speed === 'max') speed = { requested: speed.requested, max: true };
        else if (typeof body.speed === 'number' && body.speed >= 0.1 && body.speed <= 1_000_000) speed = { requested: body.speed, max: false };
        else return fail(res, 422, 'Скорость — число от 0,1 до 1 000 000 или "max".');
      } else return fail(res, 422, 'action должен быть pause, resume, speed или step');
      tickTimes.length = 0;
      forceFrame = true;
      return send(res, 200, { paused, speed: { requested: speed.requested, max: speed.max } });
    }
    // POST /v1/proposals: сначала форма всей команды (422 и без ключа), потом доступ, потом пределы.
    const shape = commandShapeError(body.command);
    if (shape) return fail(res, 422, shape);
    if (deny('propose', body.command.type)) return undefined;
    const cmd = validateCommand(body.command);
    if (typeof cmd === 'string') return fail(res, 422, cmd);
    const p = { id: nextProposalId++, command: cmd, summary: summaryOf(cmd), status: 'pending', command_id: null, result: null };
    proposals.push(p);
    if (proposals.length > 50) proposals.shift();
    return send(res, 201, p);
  }

  if (postOnly) return fail(res, 405, NOT_ALLOWED);

  if (STATIC[path]) {
    const [file, type] = STATIC[path];
    try {
      return send(res, 200, await readFile(join(DIST, file)), type);
    } catch {
      return send(res, 404, `Нет файла dist/${file}. Сначала соберите страницу: npm run build`, 'text/plain; charset=utf-8');
    }
  }

  if (path.startsWith('/v1/map/') && mapRoute(req, res, path, q)) return undefined;
  switch (path) {
    case '/v1/health':
      return send(res, 200, { ok: true });
    case '/v1/world':
      return send(res, 200, { ...WORLD, map: { ...WORLD.map, reveal: mayReveal(req) } });
    case '/v1/manifest':
      return send(res, 200, MANIFEST);
    case '/v1/openapi.json':
      try {
        return send(res, 200, await readFile(OPENAPI), 'application/json');
      } catch {
        return fail(res, 404, 'Нет файла docs/openapi-v1.json.');
      }
    case '/v1/state':
      return send(res, 200, frame());
    case '/v1/stream': {
      res.writeHead(200, { 'Content-Type': 'text/event-stream; charset=utf-8', 'Cache-Control': 'no-store', Connection: 'keep-alive' });
      res.write('retry: 1000\n\n');
      sse(res, 'frame', frame());
      clients.add(res);
      req.on('close', () => clients.delete(res));
      return undefined;
    }
    case '/v1/events': {
      const after = intParam(q, 'after', 0, 0, Number.MAX_SAFE_INTEGER);
      const minImp = intParam(q, 'min_importance', 1, 0, 3);
      const limit = intParam(q, 'limit', 200, 1, 1000);
      if ([after, minImp, limit].some(Number.isNaN)) return fail(res, 400, 'Неверные параметры запроса.');
      const source = minImp >= 1 ? notable : [...allEvents.values()];
      // Смерти старше хранимых событий — тоже, раньше остальных.
      const front = source.length ? source[0].id : Infinity;
      const old = [...deaths.values()].filter((e) => e.kind === 'died' && e.id < front).sort((a, b) => a.id - b.id);
      const list = [...old, ...source].filter((e) => e.id > after && e.importance >= minImp);
      return send(res, 200, { events: list.slice(-limit).map(publicEvent) });
    }
    case '/v1/track': {
      const first = track[0].tick;
      const last = track[track.length - 1].tick;
      const to0 = intParam(q, 'to', last, -1e12, 1e12);
      let from = intParam(q, 'from', Math.max(first, to0 - TRACK + 1), -1e12, 1e12);
      if (Number.isNaN(from) || Number.isNaN(to0)) return fail(res, 400, 'Неверные параметры запроса.');
      from = Math.min(Math.max(from, first), last);
      const to = Math.min(Math.max(to0, from), last, from + TRACK - 1);
      const frames = [];
      // Кого ещё не было в старом кадре — «нет» (родился или появился позже).
      const pad = (e) => (e.length < agents.length ? [...e, ...agents.slice(e.length).map((a) => [a.x, a.y, 2])] : e);
      for (let t = from; t <= to; t++) frames.push(pad(track[t - first].entries));
      return send(res, 200, { from, to: frames.length ? to : from - 1, agents: agents.map((a) => a.id), frames });
    }
    case '/v1/stats': {
      const out = statsOut(q);
      if (typeof out === 'string') return fail(res, 400, out);
      return send(res, 200, out);
    }
    case '/v1/proposals':
      return send(res, 200, { proposals });
    case '/v1/lineages':
      return send(res, 200, lineagesOut());
    case '/v1/layers/disease': {
      const raw = q.get('days');
      if (raw !== null && !/^\d+$/.test(raw)) return fail(res, 400, 'неверный параметр days');
      const days = raw === null ? 7 : Number(raw);
      if (days < 1 || days > 30) return fail(res, 400, 'days должно быть от 1 до 30');
      return send(res, 200, diseaseLayer(days));
    }
    case '/v1/chronicle': {
      const before = q.get('before');
      const limit = q.get('limit');
      if (before !== null && !/^\d+$/.test(before)) return fail(res, 400, 'неверный параметр before');
      if (limit !== null && !/^\d+$/.test(limit)) return fail(res, 400, 'неверный параметр limit');
      const n = limit === null ? 50 : Number(limit);
      if (n < 1 || n > 200) return fail(res, 400, 'limit должно быть от 1 до 200');
      return send(res, 200, chronicleOut(before === null ? Number.MAX_SAFE_INTEGER : Number(before), n));
    }
    default:
      break;
  }

  let m = /^\/v1\/events\/(\d+)\/why$/.exec(path);
  if (m) {
    const find = (id) => allEvents.get(id) ?? deaths.get(id);
    const ev = find(Number(m[1]));
    if (!ev) return fail(res, 404, 'Этого события уже нет в памяти программы.');
    const chain = [];
    let cur = ev.cause !== null ? find(ev.cause) : undefined;
    while (cur && chain.length < 20) {
      chain.push(publicEvent(cur));
      cur = cur.cause !== null ? find(cur.cause) : undefined;
    }
    return send(res, 200, { event: publicEvent(ev), chain, facts: ev.facts || [] });
  }
  m = /^\/v1\/agents\/(\d+)(\/story|\/tree|\/dossier|\/decisions)?$/.exec(path);
  if (m) {
    const a = agents.find((x) => x.id === Number(m[1]) && x.born <= tick);
    if (!a) return fail(res, 404, 'Такого агента не было.');
    if (m[2] === '/story') return send(res, 200, storyOut(a));
    if (m[2] === '/tree') return send(res, 200, treeOut(a));
    if (m[2] === '/dossier') return send(res, 200, dossierOut(a));
    if (m[2] === '/decisions') return send(res, 200, decisionsOut(a));
    return send(res, 200, agentOut(a));
  }
  return fail(res, 404, 'Нет такого адреса.');
}

const server = http.createServer((req, res) => {
  handle(req, res).catch((e) => {
    console.error(e);
    if (!res.headersSent) fail(res, 500, 'Внутренняя ошибка учебного сервера.');
  });
});

server.listen(PORT, '127.0.0.1', () => {
  console.log(`Учебный сервер Genesis: http://127.0.0.1:${PORT}/#token=${TOKEN}`);
  console.log(`Сейчас ${timeText(tick)}, такт ${tick}; климат «${CL.name}», ${tempText(now.air)}, ${WEATHER_WORD[now.day.kind]}. Остановить: Ctrl+C.`);
});
