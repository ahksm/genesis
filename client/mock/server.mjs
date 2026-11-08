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
// harsh. GENESIS_START — дата такта 0, «ДД.ММ» (01.04). GENESIS_PAST_DAYS —
// сколько дней мир уже прожил до открытия страницы (100): за них есть
// сводка /v1/stats, вода успела высохнуть или замёрзнуть по сезону.
// Как и сервер genesis, /v1/track прижимает from и to к хранимому диапазону,
// а последний такт дорожки равен такту последнего кадра.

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

const W = 128;
const H = 128;
const N = W * H;
const SEA = 231;
const MAX_ELEV = 1000;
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
const START_DAY = parseStart(process.env.GENESIS_START);
const START_HOUR = 6;
const PAST_DAYS = Math.min(1000, Math.max(0, Number.parseInt(process.env.GENESIS_PAST_DAYS ?? '100', 10) || 0));

const monthOf = (doy0) => {
  let m = 11;
  while (MONTH_START[m] > doy0) m--;
  return m;
};
const dayOfTick = (t) => START_DAY + Math.floor((t + START_HOUR * TPH) / TPD);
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
  return `${deci < 0 ? '−' : '+'}${Math.floor(a / 10)},${a % 10} °C`;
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
  { id: 'grass', name: 'трава со злаками', kind: 'vegetative', cap: 4, curve: [['07-01', 0], ['08-01', 600], ['09-01', 1000], ['10-15', 1000], ['11-30', 300], ['12-15', 0]], growth: 40, temp: [50, 120, 300, 380], hunger: 12000, thirst: 0, shade: 0 },
];
const [BERRY, FRUIT, NUT, ROOTS, GREENS, TREE, GRASS] = [0, 1, 2, 3, 4, 5, 6];
const NO_PLANT = 255;
const OPERATOR_RELIEF = 25000;
const PLANTS_OUT = PLANTS.map((p, index) => ({ index, id: p.id, name: p.name, kind: p.kind, hunger_relief: p.hunger, thirst_relief: p.thirst, shade: p.shade }));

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

// ---------------------------------------------------------------- рельеф, котловины, растения

function makeNoise(seed, period) {
  const r = mulberry32(seed);
  const gw = Math.ceil(W / period) + 2;
  const gh = Math.ceil(H / period) + 2;
  const grid = new Float64Array(gw * gh).map(() => r());
  const smooth = (t) => t * t * (3 - 2 * t);
  return (x, y) => {
    const fx = x / period;
    const fy = y / period;
    const ix = Math.floor(fx);
    const iy = Math.floor(fy);
    const tx = smooth(fx - ix);
    const ty = smooth(fy - iy);
    const g = (i, j) => grid[j * gw + i];
    const a = g(ix, iy) + (g(ix + 1, iy) - g(ix, iy)) * tx;
    const b = g(ix, iy + 1) + (g(ix + 1, iy + 1) - g(ix, iy + 1)) * tx;
    return a + (b - a) * ty;
  };
}

const octaves = [makeNoise(1, 48), makeNoise(2, 24), makeNoise(3, 12), makeNoise(4, 6)];
const forestNoise = makeNoise(21, 18);
const moistNoise = makeNoise(9, 20);
const patchNoise = PLANTS.map((_, s) => makeNoise(30 + s, [6, 10, 8, 4, 5, 20, 16][s] * 1.2));

const elevation = new Int16Array(N);
/** Глубина котловины в самый влажный день, дм; 0 — всегда суша. */
const basin = new Uint8Array(N);
const hillshade = new Uint8Array(N);
const foodCap = new Uint8Array(N);
const species = new Uint8Array(N).fill(NO_PLANT);
const richness = new Uint8Array(N);

function DIRS() {
  return [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]];
}

const inBounds = (x, y) => x >= 0 && y >= 0 && x < W && y < H;
const idx = (x, y) => y * W + x;

/** Шаги (по 8 направлениям) до ближайшей клетки, где from(i) истинно; -1 — нет. */
function distanceTo(from) {
  const dist = new Int32Array(N).fill(-1);
  const q = [];
  for (let i = 0; i < N; i++) if (from(i)) {
    dist[i] = 0;
    q.push(i);
  }
  for (let qi = 0; qi < q.length; qi++) {
    const i = q[qi];
    const x = i % W;
    const y = (i / W) | 0;
    for (const [dx, dy] of DIRS()) {
      const nx = x + dx;
      const ny = y + dy;
      if (!inBounds(nx, ny)) continue;
      const j = idx(nx, ny);
      if (dist[j] !== -1) continue;
      dist[j] = dist[i] + 1;
      q.push(j);
    }
  }
  return dist;
}

{
  const raw = new Float64Array(N);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      let v = 0;
      let amp = 1;
      let sum = 0;
      for (const o of octaves) {
        v += o(x, y) * amp;
        sum += amp;
        amp *= 0.5;
      }
      // Лёгкий наклон: на юго-западе ниже, там озёра.
      v = v / sum + 0.18 * ((x / W) - (H - y) / H) * 0.5;
      raw[idx(x, y)] = v;
    }
  }
  const sorted = Float64Array.from(raw).sort();
  const lo = sorted[0];
  const hi = sorted[N - 1];
  const shore = sorted[Math.floor(N * 0.12)];
  for (let i = 0; i < N; i++) {
    const v = raw[i];
    if (v < shore) {
      const k = (shore - v) / (shore - lo);
      basin[i] = 1 + Math.round(Math.pow(k, 0.8) * 70);
      elevation[i] = Math.round(SEA - k * 180) - 1;
    } else {
      const k = (v - shore) / (hi - shore);
      elevation[i] = Math.round(SEA + Math.pow(k, 1.25) * (MAX_ELEV * 0.92 - SEA));
    }
  }
  // Отмывка по Хорну: азимут 315°, высота солнца 45°, клетка 1 м, высоты в метрах.
  const zen = ((90 - 45) * Math.PI) / 180;
  const az = ((360 - 315 + 90) * Math.PI) / 180;
  const z = (x, y) => elevation[clamp(y, 0, H - 1) * W + clamp(x, 0, W - 1)] / 10;
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const a = z(x - 1, y - 1), b = z(x, y - 1), c = z(x + 1, y - 1);
      const d = z(x - 1, y), f = z(x + 1, y);
      const g = z(x - 1, y + 1), h = z(x, y + 1), i = z(x + 1, y + 1);
      const dzdx = (c + 2 * f + i - (a + 2 * d + g)) / 8;
      const dzdy = (g + 2 * h + i - (a + 2 * b + c)) / 8;
      const slope = Math.atan(0.6 * Math.hypot(dzdx, dzdy));
      const aspect = Math.atan2(dzdy, -dzdx);
      const hs = Math.cos(zen) * Math.cos(slope) + Math.sin(zen) * Math.sin(slope) * Math.cos(az - aspect);
      hillshade[idx(x, y)] = clamp(Math.round(255 * hs), 0, 255);
    }
  }
  // Растения по местам: лес, берега, склоны; остальное — трава.
  const toBasin = distanceTo((i) => basin[i] > 0);
  const patch = (s, x, y, thr) => {
    const v = patchNoise[s](x, y);
    return v >= thr ? 55 + Math.round(((v - thr) / (1 - thr)) * 200) : 0;
  };
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = idx(x, y);
      if (basin[i] > 0) continue;
      const forest = forestNoise(x, y) * 1000;
      const wd = toBasin[i];
      const high = (elevation[i] - SEA) / (MAX_ELEV - SEA);
      let s = GRASS;
      let rich = 0;
      if (forest >= 650) {
        s = TREE;
        rich = 1 + Math.round((forest - 650) / 2);
      } else if (wd >= 1 && wd <= 6 && (rich = patch(BERRY, x, y, 0.58))) s = BERRY;
      else if (forest >= 400 && wd >= 2 && (rich = patch(FRUIT, x, y, 0.7))) s = FRUIT;
      else if (high >= 0.35 && (rich = patch(NUT, x, y, 0.6))) s = NUT;
      else if (wd >= 1 && wd <= 12 && (rich = patch(GREENS, x, y, 0.6))) s = GREENS;
      else if ((rich = patch(ROOTS, x, y, 0.64))) s = ROOTS;
      else rich = 20 + Math.round(moistNoise(x, y) * 120);
      species[i] = s;
      richness[i] = clamp(rich, 1, 255);
      foodCap[i] = Math.round((PLANTS[s].cap * richness[i]) / 255);
    }
  }
}

const MAX_FOOD_CAP = foodCap.reduce((m, v) => Math.max(m, v), 0);
const cellsOf = PLANTS.map(() => []);
for (let i = 0; i < N; i++) if (species[i] !== NO_PLANT) cellsOf[species[i]].push(i);
/** Сколько клеток с котловиной глубже k дм. */
const deeper = new Int32Array(256);
for (let i = 0; i < N; i++) for (let k = 0; k < basin[i]; k++) deeper[k]++;

// ---------------------------------------------------------------- профиль и паспорт

const FEATURES = [
  'console.add_food',
  'console.clear_food',
  'console.set_regrowth',
  'console.spawn_agent',
  'console.tend_agent',
  'console.give_ideas',
  'preset.P1',
  'preset.P2',
  'preset.P3',
  'ui.agent_faces',
];
const PROFILE_ID = process.env.GENESIS_PROFILE === 'public' ? 'public' : 'personal';
const OFF = new Set((process.env.GENESIS_OFF || '').split(',').map((f) => f.trim()).filter(Boolean));
if (PROFILE_ID === 'public') for (const f of ['preset.P2', 'console.give_ideas', 'ui.agent_faces']) OFF.add(f);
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
const BRAIN = { name: 'genesis.brain.v0.associative', version: 7 };
const MANIFEST = {
  format: 'genesis.manifest.v1',
  world: 'first',
  branch: 'main',
  parent: null,
  rng_salt: '0',
  lineage_class: 'research',
  mode: 'C',
  core: { version: '0.1.0', rules_version: 2, format_version: 3, det_profile: 'det-v1', target: 'mock' },
  systems: [{ id: 'genesis.commands', version: 1 }],
  scenario: { preset: null, config: { seed: '42', rng_salt: '0', width: W, height: H, agent_count: 12, climate: CLIMATE_ID } },
  innate_package: [],
  seed: '42',
  rng: 'chacha8/rand_chacha-0.10/derive-v1',
  plugins: [],
  data_packs: [{ id: 'genesis.base', version: 1, hash: fakeHash({ PLANTS, CLIMATES }) }],
  brain: BRAIN,
  publication_profile: { id: PROFILE.profile_id, class: PROFILE.class, version: 1, hash: fakeHash(PROFILE), features_used: [] },
};

const WORLD = {
  instance: INSTANCE,
  name: 'first',
  seed: 42,
  salt: 0,
  width: W,
  height: H,
  sea_level: SEA,
  max_elevation: MAX_ELEV,
  max_food_cap: MAX_FOOD_CAP,
  rules_version: 2,
  brain: BRAIN,
  created_by: 'genesis mock 0.1.0',
  ticks_per_hour: TPH,
  ticks_per_day: TPD,
  track_ticks: TRACK,
  profile: { id: PROFILE.profile_id, class: PROFILE.class, version: PROFILE.version },
  manifest_hash: fakeHash(MANIFEST),
  calendar: {
    start: { calendar_day: START_DAY, hour: START_HOUR, text: timeText(0) },
    days_per_year: 365,
    months: MONTH_NAMES.map((name, m) => ({ name, genitive: MONTH_GEN[m], days: MONTH_DAYS[m], season: SEASON_OF_MONTH[m] })),
    seasons: SEASONS,
  },
  climate: { id: CLIMATE_ID, name: CL.name, freezes: CL.freezes, monthly_mean: CL.monthly_mean, diurnal_swing: CL.diurnal_swing },
  plants: PLANTS_OUT,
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
const WATCH_START = PAST_DAYS * TPD;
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

// Вода этого дня: глубина и отметки, как /v1/layers/water.
const depth = new Uint8Array(N);
const waterFlags = new Uint8Array(N);
let waterKey = '';
let waterVersion = 0;
let distWater = new Int32Array(N);

const frozenAt = (d, dep) => d.frost && dep > 0 && dep < FREEZE_DEPTH;
const passable = (i) => depth[i] <= WADE_DEPTH && !(waterFlags[i] & 1);
const drinkable = (i) => depth[i] > 0 && !(waterFlags[i] & 1);

function updateWater() {
  const d = now.day;
  const key = `${d.drop}|${d.frost}|${d.snowCover}|${d.mean > STAGNANT_TEMP}`;
  if (key === waterKey) return;
  waterKey = key;
  waterVersion++;
  for (let i = 0; i < N; i++) {
    const dep = Math.max(0, basin[i] - d.drop);
    depth[i] = dep;
    const frozen = frozenAt(d, dep);
    const stagnant = dep > 0 && dep <= STAGNANT_DEPTH && d.mean > STAGNANT_TEMP && !frozen;
    waterFlags[i] = (frozen ? 1 : 0) | (stagnant ? 2 : 0) | (d.snowCover && dep === 0 ? 4 : 0);
  }
  distWater = distanceTo(drinkable);
}

// Еда: что даёт растение, еда оператора и сколько съедено с плодовых за сезон.
const plant = new Uint8Array(N);
const opFood = new Uint8Array(N);
const eatenSeason = new Uint8Array(N);
const growAcc = new Float32Array(N);
const food = new Uint8Array(N);

/** Растения за `hours` часов: урожай по сезону, злаки и зелень отрастают. */
function updatePlants(cd, hours) {
  const doy0 = cd % 365;
  const mean = dayClimate(cd).mean;
  const f = PLANTS.map((p, s) => {
    if (p.kind === 'fruiting') return (curveAt(p, doy0) / 1000) * yearFactor(s, cd);
    if (p.kind === 'vegetative') return curveAt(p, doy0) / 1000;
    return 0;
  });
  const rate = PLANTS.map((p) => (p.kind === 'vegetative' ? ((p.growth / 1000) * tempFactor(p, mean) * (regrowth / 100) * hours) / 24 : 0));
  for (let i = 0; i < N; i++) {
    const s = species[i];
    if (s === NO_PLANT || foodCap[i] === 0) continue;
    const p = PLANTS[s];
    if (p.kind === 'fruiting') {
      plant[i] = clamp(Math.round(foodCap[i] * f[s]) - eatenSeason[i], 0, MAX_CELL_FOOD);
    } else {
      const target = Math.round(foodCap[i] * f[s]);
      if (plant[i] < target) {
        growAcc[i] += foodCap[i] * rate[s];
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
}

/** Новый сезон плодового вида: съеденное с прошлого урожая забыто. */
function newSeason(cd) {
  const doy0 = cd % 365;
  PLANTS.forEach((p, s) => {
    if (p.kind === 'fruiting' && p.startDoy === doy0) for (const i of cellsOf[s]) eatenSeason[i] = 0;
  });
}

const allEvents = new Map(); // id -> событие (все важности, последние 20 000)
const notable = []; // важность от 1, последние 5 000
const deaths = new Map(); // смерти и их причины — за всё время, как на сервере
let outbox = []; // для потока

const proposals = [];
const commandQueue = [];

function emit(agent, kind, importance, text, cause = null, extra = {}) {
  const ev = { id: nextEventId++, tick, time_text: timeText(tick), agent: agent ? agent.id : null, kind, importance, text, cause, command_id: null, ...extra };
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
      if (inBounds(x, y) && basin[idx(x, y)] === 0 && distWater[idx(x, y)] >= 0 && distWater[idx(x, y)] <= 12) return [x, y];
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
    lastAteEvent: null,
    lastDrankEvent: null,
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

/** Как text::feels в genesis. */
function feelsOf(a) {
  if (a.core < 36500 || a.felt < COMFORT_LOW - 100) return ['freezing', 'мёрзнет'];
  if (a.core > 37500) return ['overheating', 'перегрев'];
  if (a.felt < COMFORT_LOW) return ['cool', 'прохладно'];
  if (a.felt > COMFORT_HIGH) return ['hot', 'жарко'];
  return ['comfortable', 'комфортно'];
}

const ACTION_TEXT = { move: 'идёт', eat: 'ест', drink: 'пьёт', sleep: 'спит', rest: 'отдыхает' };

const updateHome = (a) => {
  a.home = { x: a.x, y: a.y };
};

// ---------------------------------------------------------------- прошлое мира: сводка по дням

const stats = []; // записи по дням, как в /v1/stats, но по одной на день
const agents = [];

/** Сводка дня, которого страница не видела: из погоды, воды и растений. */
function pastDay(cd, alive, deaths) {
  const d = dayClimate(cd);
  const r = mulberry32(cd * 977 + 3);
  // Агенты кормятся: за день голод вырастает на 374 400, столько и съедают.
  const eaten = PLANTS.map(() => 0);
  const firstDay = cd === START_DAY;
  const hunger = alive * 374_400 * (firstDay ? 0.75 : 1) * (0.85 + r() * 0.3);
  const avail = PLANTS.map((p, s) => cellsOf[s].reduce((sum, i) => sum + plant[i], 0) * p.hunger);
  const total = avail.reduce((s, v) => s + v, 0);
  for (let s = 0; s < PLANTS.length && total > 0; s++) {
    let want = Math.round((hunger * avail[s]) / total / Math.max(1, PLANTS[s].hunger));
    const cells = cellsOf[s];
    for (let k = 0; k < want * 4 && want > 0; k++) {
      const i = cells[Math.floor(r() * cells.length)];
      if (plant[i] === 0) continue;
      plant[i]--;
      food[i] = Math.min(MAX_CELL_FOOD, plant[i] + opFood[i]);
      if (PLANTS[s].kind === 'fruiting') eatenSeason[i]++;
      eaten[s]++;
      want--;
    }
  }
  const relief = PLANTS.reduce((s, p, k) => s + cellsOf[k].reduce((t, i) => t + plant[i], 0) * p.hunger, 0);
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
    food: PLANTS.map((_, s) => cellsOf[s].reduce((t, i) => t + plant[i], 0)),
    food_operator: 0,
    eaten,
    eaten_operator: 0,
    water_cells: deeper[Math.min(255, d.drop)],
    frozen_cells: d.frost ? deeper[Math.min(255, d.drop)] - deeper[Math.min(255, d.drop + FREEZE_DEPTH - 1)] : 0,
    snow_cover: d.snowCover,
    temp_min: d.min,
    temp_mean: d.mean,
    temp_max: d.max,
    rain_mm: d.rainMm,
    weather: d.kind,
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
};
const DEATH_CAUSES = ['dehydration', 'exhaustion', 'heatstroke', 'hypothermia', 'starvation'];
/** Какая потребность убивает при каждой причине смерти. */
const LETHAL_NEED = { dehydration: 'thirst', starvation: 'hunger', hypothermia: 'cold', heatstroke: 'heat', exhaustion: 'energy' };
const CRITICAL_WORD = { hunger: 'критический голод', thirst: 'критическая жажда', energy: 'критическая усталость', cold: 'переохлаждение', heat: 'перегрев' };

{
  updateWater();
  // Растения проживают прошлое вместе с едоками: так сводка и слой еды согласованы.
  const dead = pastDeaths();
  let alive = 12;
  for (let cd = START_DAY; cd < START_DAY + PAST_DAYS; cd++) {
    now = nowAt(Math.max(0, (cd - START_DAY) * TPD));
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

  for (let id = 1; id <= 10; id++) {
    const [x, y] = landCellNear(16 + randInt(W - 32), 16 + randInt(H - 32));
    const body = { hunger: 100000 + randInt(300000), thirst: 100000 + randInt(300000), energy: 600000 + randInt(400000) };
    const a = makeAgent(id, x, y, body);
    // Прожитое прошлое: где пил (часть мест уже высохла), что ел, где спал.
    if (PAST_DAYS > 0) {
      for (let k = 0; k < 60 && a.waterMem.size < 6; k++) {
        const cx = clamp(x + randInt(41) - 20, 0, W - 1);
        const cy = clamp(y + randInt(41) - 20, 0, H - 1);
        const i = idx(cx, cy);
        if (basin[i] > 0 && basin[i] <= 30) a.waterMem.add(i);
      }
      // Знает на вкус то, что в прошлом было съедобным.
      const known = PLANTS.map((_, s) => s).filter((s) => stats.some((d) => d.eaten[s] > 0) && rand() < 0.8);
      for (const s of known) a.foods.set(s, { relief: PLANTS[s].hunger * (0.92 + rand() * 0.06), bites: 5 + randInt(400) });
      a.home = { x: clamp(x + randInt(9) - 4, 0, W - 1), y: clamp(y + randInt(9) - 4, 0, H - 1) };
    }
    agents.push(a);
  }
  for (const d of dead) {
    const [x, y] = landCellNear(16 + randInt(W - 32), 16 + randInt(H - 32));
    const a = makeAgent(d.id, x, y, { hunger: 0, thirst: 0, energy: 0 });
    a.alive = false;
    a.health = 0;
    a.generation = null;
    a.noMemory = true;
    const at = (d.cd - START_DAY) * TPD + 600 + randInt(300);
    a.death = { tick: at, cause: d.cause, text: `агент A${a.id} умер ${DEATH_WORD[d.cause]} в возрасте ${spanText(at)}` };
    agents.push(a);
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
{
  // Появились они в такт 0, когда мир создали.
  const at = tick;
  tick = 0;
  for (const a of agents) if (a.alive) a.spawnEvent = emit(a, 'spawned', 2, `агент A${a.id} появился в клетке (${a.x}, ${a.y})`).id;
  // Умершие до запуска: критическая потребность и смерть в свои такты, как в журнале мира.
  for (const a of agents.filter((b) => !b.alive).sort((p, q) => p.death.tick - q.death.tick)) {
    const need = LETHAL_NEED[a.death.cause];
    tick = a.death.tick - (need === 'cold' || need === 'heat' ? 180 : 900);
    const critical = emit(a, 'need_critical', 2, `агент A${a.id}: ${CRITICAL_WORD[need]}`).id;
    tick = a.death.tick;
    emit(a, 'died', 3, a.death.text, critical);
  }
  tick = at;
}

// ---------------------------------------------------------------- сутки идут

/** Что происходит за день, пока он не кончился. */
let today = null;

function startDay(cd) {
  today = { cd, deaths: Object.fromEntries(DEATH_CAUSES.map((c) => [c, 0])), eaten: PLANTS.map(() => 0), eatenOp: 0 };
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
    births: 0,
    deaths: today.deaths,
    critical: alive.filter((a) => NEEDS.some((n) => levelOf(a, n) >= CRITICAL)).length,
    hunger: spreadOf(alive.map((a) => a.hunger)),
    thirst: spreadOf(alive.map((a) => a.thirst)),
    energy: spreadOf(alive.map((a) => a.energy)),
    health: spreadOf(alive.map((a) => a.health)),
    core_temp: spreadOf(alive.map((a) => Math.round(a.core / 100))),
    food: PLANTS.map((_, s) => cellsOf[s].reduce((t, i) => t + plant[i], 0)),
    food_operator: opFood.reduce((s, v) => s + v, 0),
    eaten: today.eaten,
    eaten_operator: today.eatenOp,
    water_cells: depth.reduce((s, v) => s + (v > 0 ? 1 : 0), 0),
    frozen_cells: waterFlags.reduce((s, v) => s + (v & 1), 0),
    snow_cover: d.snowCover,
    temp_min: d.min,
    temp_mean: d.mean,
    temp_max: d.max,
    rain_mm: d.rainMm,
    weather: d.kind,
  });
}

// Дорожка: по такту на запись, у каждой — тройки для всех агентов.
const track = []; // { tick, entries }
const trailCount = new Uint32Array(N);

function recordTrack() {
  const entries = agents.map((a) => [a.x, a.y, (a.asleep ? 1 : 0) | (a.alive ? 0 : 2)]);
  track.push({ tick, entries });
  for (const e of entries) if (!(e[2] & 2)) trailCount[idx(e[0], e[1])]++;
  while (track.length > TRACK) {
    const old = track.shift();
    for (const e of old.entries) if (!(e[2] & 2)) trailCount[idx(e[0], e[1])]--;
  }
}

function moveTo(a, nx, ny) {
  if (!inBounds(nx, ny) || !passable(idx(nx, ny))) return false;
  a.x = nx;
  a.y = ny;
  a.action = 'move';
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

function checkCritical(a, need) {
  const level = levelOf(a, need);
  if (level >= CRITICAL && a.critical[need] === null) {
    const cause = need === 'thirst' ? a.lastDrankEvent ?? a.spawnEvent : need === 'hunger' ? a.lastAteEvent ?? a.spawnEvent : a.spawnEvent;
    a.critical[need] = emit(a, 'need_critical', 2, `агент A${a.id}: ${CRITICAL_WORD[need]}`, cause).id;
    a.criticalSince[need] = tick;
  } else if (level < 500000 && a.critical[need] !== null) {
    emit(a, 'need_relieved', 1, `агент A${a.id} ${RELIEVED_WORD[need]}`, a.critical[need]);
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
  const age = tick - a.born;
  const lethal = LETHAL_NEED[cause];
  const text = `агент A${a.id} умер ${DEATH_WORD[cause]} в возрасте ${spanText(age)}`;
  const facts = [];
  // Как у genesis: что было до запуска сервера, неизвестно.
  const since = a.born >= WATCH_START ? 'за всю жизнь' : `с начала наблюдения (${timeText(WATCH_START)})`;
  const last = (at, verb) => (at !== null ? `Последний раз ${verb}: ${timeText(at)}, за ${spanText(tick - at)} до смерти.` : `Не ${verb} ни разу ${since}.`);
  const tended = (need, what) => (a.lastTended[need] !== undefined ? [`Оператор ${what}: ${timeText(a.lastTended[need])}, за ${spanText(tick - a.lastTended[need])} до смерти.`] : []);
  const toWater = () => {
    const r = nearest(a.x, a.y, 64, drinkable);
    if (r === 0) return 'Вода была на той же клетке.';
    if (r === null) return 'В 64 клетках вокруг воды не было.';
    return `До ближайшей воды было ${r} ${plural(r, 'шаг', 'шага', 'шагов')}.`;
  };
  if (cause === 'dehydration') {
    facts.push(toWater());
    facts.push(`Агент помнил мест с водой: ${a.waterMem.size}.`);
    facts.push(last(a.lastDrank, 'пил'));
    facts.push(...tended('thirst', 'напоил агента'));
  } else if (cause === 'starvation') {
    const r = nearest(a.x, a.y, 40, (j) => food[j] > 0);
    if (r === 0) facts.push('Еда была на той же клетке.');
    else if (r === null) facts.push('В 40 клетках вокруг еды не было.');
    else facts.push(`Ближайшая еда была в ${r} ${plural(r, 'клетке', 'клетках', 'клетках')}.`);
    facts.push(`Агент помнил мест с едой: ${a.foodMem.size}.`);
    facts.push(last(a.lastAte, 'ел'));
    facts.push(...tended('hunger', 'накормил агента'));
  } else if (cause === 'exhaustion') {
    facts.push(...tended('energy', 'дал агенту отдохнуть'));
  } else {
    const cold = cause === 'hypothermia';
    const here = lapse(elevation[i]);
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
    if (cold && a.hunger >= CRITICAL) facts.push(`Голод перед смертью: ${Math.floor(a.hunger / 10000)} %; голодный дрожит слабее и мёрзнет быстрее.`);
    if (!cold && a.thirst >= CRITICAL) facts.push(`Жажда перед смертью: ${Math.floor(a.thirst / 10000)} %; без воды пот почти не охлаждает.`);
    if (a.wet >= 500) facts.push('Тело было мокрым (от дождя или воды).');
    if (depth[i] > 0) facts.push('Агент стоял в воде.');
    if (cold) {
      const n = agents.filter((b) => b.alive && Math.abs(b.x - a.x) <= 1 && Math.abs(b.y - a.y) <= 1).length;
      facts.push(`Других агентов в соседних клетках: ${n}.`);
    } else {
      facts.push(shadeAt(i) > 0 ? 'Агент был в тени деревьев.' : 'На клетке, где умер агент, тени не было.');
      facts.push(toWater());
    }
    if (a.criticalSince[lethal] !== undefined) {
      const span = spanText(tick - a.criticalSince[lethal]);
      facts.push(cold ? `Переохлаждение длилось ${span}.` : `Перегрев длился ${span}.`);
    }
    facts.push(...tended(lethal, cold ? 'согрел агента' : 'охладил агента'));
  }
  facts.push(`Возраст: ${spanText(age)}.`);
  const ev = emit(a, 'died', 3, text, a.critical[lethal] ?? a.spawnEvent);
  a.death = { tick, cause, text };
  a.facts = facts;
  ev.facts = facts; // не уходит в JSON событий, см. publicEvent
  today.deaths[cause]++;
}

const shadeAt = (i) => (species[i] === NO_PLANT ? 0 : PLANTS[species[i]].shade);

/** Ощущаемая температура: воздух клетки, мокрота, вода, ветер, тень, соседи, движение. */
function feltOf(a, i) {
  const air = now.air - lapse(elevation[i]);
  let f = air - Math.round((a.wet * 60) / 1000);
  if (depth[i] > 0) f -= 40;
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
  if (depth[i] > 0) a.wet += 40;
  a.wet -= now.air > 200 && now.light > 500 ? 4 : 1;
  a.wet = clamp(a.wet, 0, 1000);
  if (a.felt < COMFORT_LOW) {
    const shiver = a.hunger < CRITICAL ? 10 : 4;
    a.core += Math.min(0, shiver - (COMFORT_LOW - a.felt) * 0.03);
  } else if (a.felt > COMFORT_HIGH) {
    const sweat = a.thirst < CRITICAL ? 10 : 2;
    a.core += Math.max(0, (a.felt - COMFORT_HIGH) * 0.12 - sweat);
  }
  if (a.felt >= COMFORT_LOW - 50 && a.felt <= COMFORT_HIGH + 30) a.core += clamp(37000 - a.core, -15, 15);
  a.core = Math.round(clamp(a.core, 25000, 44000));
}

function seesDriedWater(a) {
  for (const i of a.waterMem) {
    const x = i % W;
    const y = (i / W) | 0;
    if (Math.max(Math.abs(x - a.x), Math.abs(y - a.y)) <= 2 && depth[i] === 0) {
      a.waterMem.delete(i);
      a.waterDried++;
    }
  }
}

function eat(a, i) {
  a.action = 'eat';
  if (opFood[i] > 0) {
    opFood[i]--;
    a.hunger = Math.max(0, a.hunger - OPERATOR_RELIEF);
    today.eatenOp++;
  } else {
    const s = species[i];
    const p = PLANTS[s];
    plant[i]--;
    if (p.kind === 'fruiting') eatenSeason[i]++;
    a.hunger = Math.max(0, a.hunger - p.hunger);
    a.thirst = Math.max(0, a.thirst - p.thirst);
    today.eaten[s]++;
    const k = a.foods.get(s) ?? { relief: p.hunger, bites: 0 };
    k.relief = k.relief * 0.8 + p.hunger * (0.9 + rand() * 0.1) * 0.2;
    k.bites++;
    a.foods.set(s, k);
  }
  food[i] = Math.min(MAX_CELL_FOOD, plant[i] + opFood[i]);
  a.lastAte = tick;
  a.lastAteEvent = emit(a, 'ate', 0, `агент A${a.id} поел`).id;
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
        if (food[j] > 0 && passable(j)) {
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

function stepAgent(a) {
  if (!a.alive) return;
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
      emit(a, 'woke_up', 1, `агент A${a.id} проснулся, спал ${spanText(tick - a.sleepSince)}`);
    }
  } else if (a.energy <= 0) {
    a.asleep = true;
    a.sleepSince = tick;
    a.action = 'sleep';
    emit(a, 'collapsed', 2, `агент A${a.id} обессилел и уснул на месте`, a.critical.energy);
  } else if ((a.energy < 160000 || (now.light < 100 && a.energy < 600000)) && a.thirst < 850000 && a.hunger < 850000) {
    a.asleep = true;
    a.sleepSince = tick;
    a.action = 'sleep';
    updateHome(a);
    emit(a, 'fell_asleep', 1, `агент A${a.id} уснул`);
  } else if (a.lost === 'thirst') {
    randomStep(a, (x, y) => (inBounds(x, y) ? distWater[idx(x, y)] + rand() * 3 : -1));
  } else if (a.thirst > 600000) {
    if (distWater[i] >= 0 && distWater[i] <= 1) {
      a.thirst = Math.max(0, a.thirst - 220000);
      a.action = 'drink';
      a.lastDrank = tick;
      a.lastDrankEvent = emit(a, 'drank', 0, `агент A${a.id} попил`).id;
      if (!drinkable(i)) {
        for (const [dx, dy] of DIRS()) {
          const j = idx(clamp(a.x + dx, 0, W - 1), clamp(a.y + dy, 0, H - 1));
          if (drinkable(j)) {
            a.waterMem.add(j);
            break;
          }
        }
      } else a.waterMem.add(i);
    } else {
      randomStep(a, (x, y) => (inBounds(x, y) && distWater[idx(x, y)] >= 0 ? -distWater[idx(x, y)] + rand() * 0.5 : -999));
    }
  } else if (a.hunger > 600000 && a.lost !== 'hunger') {
    if (food[i] > 0) eat(a, i);
    else seekFood(a);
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
  } else if (a.hunger > 300000 && food[i] > 0 && rand() < 0.4) {
    eat(a, i);
  } else if (rand() < 0.55) {
    randomStep(a, a.lost === 'hunger' ? (x, y) => (inBounds(x, y) ? -food[idx(x, y)] + rand() * 10 : -999) : null);
  } else {
    a.action = 'idle';
  }

  const j = idx(a.x, a.y);
  warmBody(a, j);
  seesDriedWater(a);
  for (const n of NEEDS) checkCritical(a, n);

  const lethal = a.thirst >= NEED_MAX || a.hunger >= NEED_MAX || coldOf(a) >= NEED_MAX || heatOf(a) >= NEED_MAX;
  if (lethal) a.health = Math.max(0, a.health - a.healthLoss);
  else if (a.hunger < 500000 && a.thirst < 500000) a.health = Math.min(NEED_MAX, a.health + 300);
  if (a.health <= 0) {
    const cause =
      a.thirst >= NEED_MAX ? 'dehydration' : a.hunger >= NEED_MAX ? 'starvation' : coldOf(a) >= NEED_MAX ? 'hypothermia' : heatOf(a) >= NEED_MAX ? 'heatstroke' : 'exhaustion';
    die(a, cause);
  }
}

/** Клетки суши этого дня в квадрате: только на них кладут и убирают еду. */
function landCells(x, y, r) {
  const out = [];
  for (let cy = y - r; cy <= y + r; cy++) for (let cx = x - r; cx <= x + r; cx++) if (inBounds(cx, cy) && depth[idx(cx, cy)] === 0) out.push(idx(cx, cy));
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
    if (!inBounds(c.x, c.y)) return reject('место вне карты');
    const cells = landCells(c.x, c.y, c.radius);
    if (cells.length === 0) return reject('на этом месте вода');
    for (const i of cells) {
      opFood[i] = Math.min(MAX_CELL_FOOD - plant[i], opFood[i] + c.units);
      food[i] = Math.min(MAX_CELL_FOOD, plant[i] + opFood[i]);
    }
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена, клеток: ${cells.length}`, null, extra));
  } else if (c.type === 'clear_food') {
    if (!inBounds(c.x, c.y)) return reject('место вне карты');
    const cells = landCells(c.x, c.y, c.radius);
    if (cells.length === 0) return reject('на этом месте вода');
    for (const i of cells) {
      // Урожай пропадает до следующего сезона, злаки и зелень отрастут с нуля.
      if (species[i] !== NO_PLANT && PLANTS[species[i]].kind === 'fruiting') eatenSeason[i] = Math.min(255, eatenSeason[i] + plant[i]);
      plant[i] = 0;
      opFood[i] = 0;
      food[i] = 0;
    }
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена, клеток: ${cells.length}`, null, extra));
  } else if (c.type === 'spawn_agent') {
    if (!inBounds(c.x, c.y)) return reject('место вне карты');
    if (depth[idx(c.x, c.y)] > 0) return reject('на этом месте вода');
    if (agents.filter((a) => a.alive).length >= MAX_AGENTS) return reject(`агентов уже слишком много (не больше ${MAX_AGENTS})`);
    const a = makeAgent(agents.length + 1, c.x, c.y, { hunger: 200000, thirst: 200000, energy: 900000 });
    a.born = tick;
    agents.push(a);
    a.spawnEvent = emit(a, 'spawned', 2, `агент A${a.id} появился в клетке (${a.x}, ${a.y})`).id;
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
      emit(a, 'need_relieved', 1, `агент A${a.id} ${RELIEVED_WORD[c.need]}`, a.critical[c.need]);
      a.critical[c.need] = null;
      delete a.criticalSince[c.need];
    }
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
  }
  while (commandQueue.length) applyCommand(commandQueue.shift());
  for (const a of agents) stepAgent(a);
  if (tick % TPH === 0) updatePlants(cd, 1);
  recordTrack();
}

recordTrack();
// Последние сутки мира: чтобы сразу были дорожка для перемотки и смерть с причинами.
for (let k = 0; k < 2200; k++) step();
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
    agents: alive.map((a) => ({
      id: a.id,
      x: a.x,
      y: a.y,
      asleep: a.asleep,
      action: a.action,
      hunger: a.hunger,
      thirst: a.thirst,
      energy: a.energy,
      health: a.health,
      need: needOf(a),
    })),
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
  const { facts, ...rest } = ev;
  void facts;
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
  '/v1/terrain',
  '/v1/layers/food',
  '/v1/layers/water',
  '/v1/layers/plants',
  '/v1/layers/trail',
  '/v1/state',
  '/v1/stream',
  '/v1/events',
  '/v1/track',
  '/v1/stats',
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

function terrainBinary() {
  const buf = Buffer.alloc(10 + 5 * N);
  buf.write('GNTR', 0, 'ascii');
  buf.writeUInt16LE(1, 4);
  buf.writeUInt16LE(W, 6);
  buf.writeUInt16LE(H, 8);
  for (let i = 0; i < N; i++) buf.writeInt16LE(elevation[i], 10 + 2 * i);
  for (let i = 0; i < N; i++) buf[10 + 2 * N + i] = basin[i] > 0 ? 1 : 0;
  Buffer.from(hillshade).copy(buf, 10 + 3 * N);
  Buffer.from(foodCap).copy(buf, 10 + 4 * N);
  return buf;
}
const TERRAIN = terrainBinary();
const PLANTS_LAYER = Buffer.concat([Buffer.from(species), Buffer.from(richness)]);

function trailBinary() {
  let max = 0;
  for (let i = 0; i < N; i++) if (trailCount[i] > max) max = trailCount[i];
  const out = Buffer.alloc(N);
  if (max > 0) for (let i = 0; i < N; i++) out[i] = trailCount[i] ? Math.max(1, Math.round((255 * trailCount[i]) / max)) : 0;
  return out;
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
    snow_cover: col((d) => d.snow_cover),
    temp_min: col((d) => d.temp_min),
    temp_mean: col((d) => d.temp_mean),
    temp_max: col((d) => d.temp_max),
    rain_mm: col((d) => d.rain_mm),
    weather: col((d) => d.weather),
  };
}

// Поля каждой команды; все — целые числа. need — отдельно.
const COMMAND_FIELDS = {
  add_food: ['x', 'y', 'radius', 'units'],
  set_regrowth: ['percent'],
  clear_food: ['x', 'y', 'radius'],
  spawn_agent: ['x', 'y'],
  tend_agent: ['agent'],
};
const NOT_CONTRACT = 'запрос не по договору: проверьте поля и их типы по docs/api-v1.md';

// Форма команды, как её читает сервер genesis до проверки доступа:
// известный type, все поля, целые числа, need из списка. null — форма верна.
function commandShapeError(c) {
  if (!c || typeof c !== 'object' || !Object.hasOwn(COMMAND_FIELDS, c.type)) return NOT_CONTRACT;
  if (!COMMAND_FIELDS[c.type].every((f) => Number.isInteger(c[f]))) return NOT_CONTRACT;
  if (c.type === 'tend_agent' && !NEEDS.includes(c.need)) return NOT_CONTRACT;
  return null;
}

// Пределы значений, после проверки доступа, по воде этого дня. Форма уже
// проверена. Строка — ошибка, объект — команда.
function validateCommand(c) {
  const cell = () => (!inBounds(c.x, c.y) ? `место (${c.x}, ${c.y}) вне карты ${W}×${H}` : null);
  const square = () => {
    if (c.radius < 0 || c.radius > 16) return 'радиус должен быть от 0 до 16 клеток';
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
    if (depth[idx(c.x, c.y)] > 0) return 'на этом месте вода';
    if (agents.filter((a) => a.alive).length >= MAX_AGENTS) return `агентов уже слишком много (не больше ${MAX_AGENTS})`;
    return { type: 'spawn_agent', x: c.x, y: c.y };
  }
  if (!agents.some((a) => a.id === c.agent && a.alive)) return 'такого живого агента нет';
  return { type: 'tend_agent', agent: c.agent, need: c.need };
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
    if (c.radius === 0) return `Добавить ${c.units} ед. еды на клетку (${c.x}, ${c.y})`;
    const n = landCells(c.x, c.y, c.radius).length;
    return `Добавить по ${c.units} ед. еды на ${n} ${plural(n, 'клетку', 'клетки', 'клеток')} суши вокруг (${c.x}, ${c.y})`;
  }
  if (c.type === 'clear_food') {
    if (c.radius === 0) return `Убрать еду с клетки (${c.x}, ${c.y})`;
    const n = landCells(c.x, c.y, c.radius).length;
    return `Убрать еду с ${n} ${plural(n, 'клетки', 'клеток', 'клеток')} суши вокруг (${c.x}, ${c.y})`;
  }
  if (c.type === 'spawn_agent') return `Новый агент в клетке (${c.x}, ${c.y})`;
  if (c.type === 'tend_agent') return TEND_SUMMARY[c.need](c.agent);
  const drought = c.percent === 0 ? ' (засуха: съеденные растения не отрастают)' : '';
  return `Рост растений: ${c.percent} % от обычного, сейчас ${regrowth} %${drought}`;
}

function agentOut(a) {
  const body = a.alive;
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
    health: body ? a.health : 0,
    action: body ? a.action : null,
    action_text: body ? ACTION_TEXT[a.action] ?? 'стоит на месте' : null,
    core_temp: body ? Math.round(a.core / 100) : null,
    felt_temp: body ? a.felt : null,
    wet: body ? a.wet : null,
    feels,
    feels_text: feelsText,
    born_tick: a.born,
    age_text: spanText((a.death ? a.death.tick : tick) - a.born),
    generation: a.generation,
    memory: a.noMemory
      ? null
      : { water_places: a.waterMem.size, food_places: a.foodMem.size, water_dried: a.waterDried, home: a.home, foods },
    recent_events: a.recent.slice(-10).map(publicEvent),
    death: a.death,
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
  const getOnly = path in STATIC || GET_PATHS.has(path) || /^\/v1\/(events\/\d+\/why|agents\/\d+)$/.test(path);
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

  const BIN = 'application/octet-stream';
  switch (path) {
    case '/v1/health':
      return send(res, 200, { ok: true });
    case '/v1/world':
      return send(res, 200, WORLD);
    case '/v1/manifest':
      return send(res, 200, MANIFEST);
    case '/v1/openapi.json':
      try {
        return send(res, 200, await readFile(OPENAPI), 'application/json');
      } catch {
        return fail(res, 404, 'Нет файла docs/openapi-v1.json.');
      }
    case '/v1/terrain':
      return send(res, 200, TERRAIN, BIN);
    case '/v1/layers/food':
      return send(res, 200, Buffer.from(food), BIN, { 'X-Genesis-Tick': String(tick) });
    case '/v1/layers/water':
      return send(res, 200, Buffer.concat([Buffer.from(depth), Buffer.from(waterFlags)]), BIN, { 'X-Genesis-Water-Version': String(waterVersion) });
    case '/v1/layers/plants':
      return send(res, 200, PLANTS_LAYER, BIN);
    case '/v1/layers/trail':
      return send(res, 200, trailBinary(), BIN);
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
      for (let t = from; t <= to; t++) frames.push(track[t - first].entries);
      return send(res, 200, { from, to: frames.length ? to : from - 1, agents: agents.map((a) => a.id), frames });
    }
    case '/v1/stats': {
      const out = statsOut(q);
      if (typeof out === 'string') return fail(res, 400, out);
      return send(res, 200, out);
    }
    case '/v1/proposals':
      return send(res, 200, { proposals });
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
  m = /^\/v1\/agents\/(\d+)$/.exec(path);
  if (m) {
    const a = agents.find((x) => x.id === Number(m[1]));
    if (!a) return fail(res, 404, 'Такого агента не было.');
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
