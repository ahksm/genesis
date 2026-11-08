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
const MAX_FOOD_CAP = 60;
const MAX_CELL_FOOD = 250;
const TPH = 60;
const TPD = 1440;
const TRACK = 1440;
const MAX_EVENTS = 5000;
const NEED_MAX = 1_000_000;

// Новый при каждом запуске, как у сервера genesis: так страница узнаёт о перезапуске.
const INSTANCE = randomBytes(8).toString('hex');
const MAX_AGENTS = 1000;
const MAX_STEP = 1440;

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
const MANIFEST = {
  format: 'genesis.manifest.v1',
  world: 'first',
  branch: 'main',
  parent: null,
  rng_salt: '0',
  lineage_class: 'research',
  mode: 'C',
  core: { version: '0.1.0', rules_version: 1, format_version: 2, det_profile: 'det-v1', target: 'mock' },
  scenario: { preset: null, config: { seed: '42', rng_salt: '0', width: 128, height: 128, agent_count: 10 } },
  innate_package: [],
  seed: '42',
  rng: 'chacha8/rand_chacha-0.10/derive-v1',
  plugins: [],
  data_packs: [],
  brain: { name: 'genesis.brain.v0.associative', version: 1 },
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
  rules_version: 1,
  brain: { name: 'genesis.brain.v0.associative', version: 1 },
  created_by: 'genesis mock 0.1.0',
  ticks_per_hour: TPH,
  ticks_per_day: TPD,
  track_ticks: TRACK,
  profile: { id: PROFILE.profile_id, class: PROFILE.class, version: PROFILE.version },
  manifest_hash: fakeHash(MANIFEST),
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
const moistNoise = makeNoise(9, 20);

const elevation = new Int16Array(N);
const water = new Uint8Array(N);
const hillshade = new Uint8Array(N);
const foodCap = new Uint8Array(N);
const food = new Uint8Array(N);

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
      raw[y * W + x] = v;
    }
  }
  const sorted = Float64Array.from(raw).sort();
  const lo = sorted[0];
  const hi = sorted[N - 1];
  const p10 = sorted[Math.floor(N * 0.1)];
  for (let i = 0; i < N; i++) {
    const v = raw[i];
    if (v < p10) {
      water[i] = 1;
      elevation[i] = Math.round(SEA - ((p10 - v) / (p10 - lo)) * 180) - 1;
    } else {
      const k = (v - p10) / (hi - p10);
      elevation[i] = Math.round(SEA + Math.pow(k, 1.25) * (MAX_ELEV * 0.92 - SEA));
    }
  }
  // Отмывка по Хорну: азимут 315°, высота солнца 45°, клетка 1 м, высоты в метрах.
  const zen = ((90 - 45) * Math.PI) / 180;
  const az = ((360 - 315 + 90) * Math.PI) / 180;
  const z = (x, y) => elevation[Math.min(H - 1, Math.max(0, y)) * W + Math.min(W - 1, Math.max(0, x))] / 10;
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
      hillshade[y * W + x] = Math.max(0, Math.min(255, Math.round(255 * hs)));
    }
  }
  for (let i = 0; i < N; i++) {
    if (water[i]) continue;
    const x = i % W;
    const y = (i / W) | 0;
    const h = (elevation[i] - SEA) / (MAX_ELEV - SEA);
    const m = moistNoise(x, y);
    const cap = Math.round(MAX_FOOD_CAP * Math.max(0, Math.min(1, (m * 1.5 - 0.35) * (1 - h * 0.8))));
    foodCap[i] = cap;
    food[i] = cap;
  }
}

// Расстояние до ближайшей воды (шаги по 8 направлениям).
const distWater = new Int32Array(N).fill(-1);
{
  const q = [];
  for (let i = 0; i < N; i++) if (water[i]) {
    distWater[i] = 0;
    q.push(i);
  }
  for (let qi = 0; qi < q.length; qi++) {
    const i = q[qi];
    const x = i % W;
    const y = (i / W) | 0;
    for (const [dx, dy] of DIRS()) {
      const nx = x + dx;
      const ny = y + dy;
      if (nx < 0 || ny < 0 || nx >= W || ny >= H) continue;
      const j = ny * W + nx;
      if (distWater[j] !== -1) continue;
      distWater[j] = distWater[i] + 1;
      q.push(j);
    }
  }
}

function DIRS() {
  return [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]];
}

const inBounds = (x, y) => x >= 0 && y >= 0 && x < W && y < H;
const idx = (x, y) => y * W + x;

// ---------------------------------------------------------------- время и тексты

function timeOf(tick) {
  const dayIndex = Math.floor(tick / TPD);
  return {
    year: Math.floor(dayIndex / 365) + 1,
    day: (dayIndex % 365) + 1,
    hour: Math.floor((tick % TPD) / TPH),
    minute: tick % TPH,
  };
}

const pad2 = (n) => String(n).padStart(2, '0');

function timeText(tick) {
  const t = timeOf(tick);
  return `год ${t.year}, день ${t.day}, ${pad2(t.hour)}:${pad2(t.minute)}`;
}

function spanText(ticks) {
  const d = Math.floor(ticks / TPD);
  const h = Math.floor((ticks % TPD) / TPH);
  const m = ticks % TPH;
  if (d > 0) return `${d} дн ${h} ч`;
  if (h > 0) return `${h} ч ${m} мин`;
  return `${m} мин`;
}

const NEED_WORD = { hunger: 'голод', thirst: 'жажда', energy: 'усталость' };
const DEATH = {
  starvation: 'от голода',
  dehydration: 'от жажды',
  exhaustion: 'от истощения',
};

// ---------------------------------------------------------------- состояние

let tick = 0;
let paused = false;
/** Тактов шага, ещё не прожитых на паузе. */
let steps = 0;
let speed = { requested: 365, max: false };
let regrowth = 100;
let nextEventId = 1;
let nextCommandId = 1;
let nextProposalId = 1;

const allEvents = new Map(); // id -> событие (все важности, последние 20 000)
const notable = []; // важность от 1, последние 5 000
let outbox = []; // для потока

const proposals = [];
const commandQueue = [];

function emit(agent, kind, importance, text, cause = null, extra = {}) {
  const ev = { id: nextEventId++, tick, time_text: timeText(tick), agent: agent ? agent.id : null, kind, importance, text, cause, command_id: null, ...extra };
  allEvents.set(ev.id, ev);
  if (allEvents.size > 20000) allEvents.delete(allEvents.keys().next().value);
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
      if (inBounds(x, y) && !water[idx(x, y)] && distWater[idx(x, y)] <= 12) return [x, y];
    }
  }
  return [cx, cy];
}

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
    born: tick,
    generation: 0,
    waterMem: new Set(),
    foodMem: new Set(),
    lastDrank: null,
    lastAte: null,
    lastAteEvent: null,
    lastDrankEvent: null,
    critical: { hunger: null, thirst: null, energy: null },
    sleepSince: 0,
    recent: [],
    death: null,
    facts: [],
    lost: null,
    healthLoss: 1500,
    spawnEvent: null,
  };
}

const agents = [];
for (let id = 1; id <= 10; id++) {
  const [x, y] = landCellNear(16 + randInt(W - 32), 16 + randInt(H - 32));
  const body = { hunger: 100000 + randInt(300000), thirst: 100000 + randInt(300000), energy: 600000 + randInt(400000) };
  agents.push(makeAgent(id, x, y, body));
}
// Двое «неудачников», чтобы были смерти с цепочкой причин:
// A10 забыл, где вода, и уходит от неё; A9 не находит еду.
agents[9].lost = 'thirst';
agents[9].thirst = 600000;
agents[9].waterMem.clear();
agents[8].lost = 'hunger';
agents[8].hunger = 700000;
agents[8].healthLoss = 600;
for (const a of agents) a.spawnEvent = emit(a, 'spawned', 2, `агент A${a.id} появился в (${a.x}, ${a.y})`).id;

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

function needOf(a) {
  const tired = NEED_MAX - a.energy;
  let best = null;
  let v = 500000;
  if (a.hunger > v) { best = 'hunger'; v = a.hunger; }
  if (a.thirst > v) { best = 'thirst'; v = a.thirst; }
  if (tired > v) { best = 'energy'; v = tired; }
  return best;
}

function moveTo(a, nx, ny) {
  if (!inBounds(nx, ny) || water[idx(nx, ny)]) return false;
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

function checkCritical(a, need, value, high) {
  if (high && a.critical[need] === null) {
    const cause = need === 'thirst' ? a.lastDrankEvent ?? a.spawnEvent : need === 'hunger' ? a.lastAteEvent ?? a.spawnEvent : a.spawnEvent;
    const word = { hunger: 'голод стал опасным', thirst: 'жажда стала опасной', energy: 'силы почти кончились' }[need];
    a.critical[need] = emit(a, 'need_critical', 2, `агент A${a.id}: ${word}`, cause).id;
  } else if (!high && a.critical[need] !== null && value) {
    const word = { hunger: 'утолил голод', thirst: 'утолил жажду', energy: 'восстановил силы' }[need];
    emit(a, 'need_relieved', 1, `агент A${a.id} ${word}`, a.critical[need]);
    a.critical[need] = null;
  }
}

function die(a, cause) {
  a.alive = false;
  a.asleep = false;
  a.action = 'idle';
  const age = tick - a.born;
  const lethal = cause === 'dehydration' ? 'thirst' : cause === 'starvation' ? 'hunger' : 'energy';
  const text = `агент A${a.id} умер ${DEATH[cause]} в возрасте ${spanText(age)}`;
  const facts = [];
  if (cause === 'dehydration') {
    facts.push(`До ближайшей воды было ${distWater[idx(a.x, a.y)]} шагов.`);
    facts.push(`Агент помнил мест с водой: ${a.waterMem.size}.`);
    if (a.lastDrank !== null) facts.push(`Последний раз пил: ${timeText(a.lastDrank)}, за ${spanText(tick - a.lastDrank)} до смерти.`);
    else facts.push('С появления в мире ни разу не пил.');
  } else if (cause === 'starvation') {
    facts.push(`Агент помнил мест с едой: ${a.foodMem.size}.`);
    if (a.lastAte !== null) facts.push(`Последний раз ел: ${timeText(a.lastAte)}, за ${spanText(tick - a.lastAte)} до смерти.`);
    else facts.push('С появления в мире ни разу не ел.');
    facts.push(`Еды на клетке, где он умер: ${food[idx(a.x, a.y)]} ед.`);
  }
  const ev = emit(a, 'died', 3, text, a.critical[lethal] ?? a.spawnEvent);
  a.death = { tick, cause, text };
  a.facts = facts;
  ev.facts = facts; // не уходит в JSON событий, см. publicEvent
}

function stepAgent(a) {
  if (!a.alive) return;
  a.hunger = Math.min(NEED_MAX, a.hunger + 260);
  a.thirst = Math.min(NEED_MAX, a.thirst + 520);
  if (a.asleep) a.energy = Math.min(NEED_MAX, a.energy + 1500);
  else a.energy = Math.max(0, a.energy - 420);

  if (a.asleep) {
    a.action = 'sleep';
    if (a.energy >= 950000 || (a.thirst > 900000 && a.lost !== 'thirst')) {
      a.asleep = false;
      a.action = 'idle';
      emit(a, 'woke_up', 1, `агент A${a.id} проснулся, спал ${spanText(tick - a.sleepSince)}`);
    }
  } else if (a.energy <= 0) {
    a.asleep = true;
    a.sleepSince = tick;
    a.action = 'sleep';
    emit(a, 'collapsed', 2, `агент A${a.id} упал от усталости и уснул`, a.critical.energy);
  } else if (a.energy < 160000 && a.thirst < 850000 && a.hunger < 850000) {
    a.asleep = true;
    a.sleepSince = tick;
    a.action = 'sleep';
    emit(a, 'fell_asleep', 1, `агент A${a.id} уснул`);
  } else {
    const i = idx(a.x, a.y);
    if (a.lost === 'thirst') {
      randomStep(a, (x, y) => (inBounds(x, y) ? distWater[idx(x, y)] + rand() * 3 : -1));
    } else if (a.thirst > 600000) {
      if (distWater[i] <= 1) {
        a.thirst = Math.max(0, a.thirst - 220000);
        a.action = 'drink';
        a.lastDrank = tick;
        a.lastDrankEvent = emit(a, 'drank', 0, `агент A${a.id} попил`).id;
        a.waterMem.add(i);
      } else {
        randomStep(a, (x, y) => (inBounds(x, y) && !water[idx(x, y)] ? -distWater[idx(x, y)] + rand() * 0.5 : -999));
      }
    } else if (a.hunger > 600000 && a.lost !== 'hunger') {
      if (food[i] > 0) {
        const units = Math.min(food[i], 8);
        food[i] -= units;
        a.hunger = Math.max(0, a.hunger - units * 16000);
        a.action = 'eat';
        a.lastAte = tick;
        a.lastAteEvent = emit(a, 'ate', 0, `агент A${a.id} поел (${units} ед.)`).id;
        a.foodMem.add(i);
      } else {
        randomStep(a, (x, y) => (inBounds(x, y) && !water[idx(x, y)] ? food[idx(x, y)] + rand() * 4 : -999));
      }
    } else if (rand() < 0.55) {
      randomStep(a, a.lost === 'hunger' ? (x, y) => (inBounds(x, y) ? -food[idx(x, y)] + rand() * 10 : -999) : null);
    } else {
      a.action = 'idle';
    }
  }

  checkCritical(a, 'thirst', a.thirst < 500000, a.thirst >= 800000);
  checkCritical(a, 'hunger', a.hunger < 500000, a.hunger >= 800000);
  checkCritical(a, 'energy', a.energy > 500000, a.energy <= 100000);

  if (a.thirst >= NEED_MAX || a.hunger >= NEED_MAX) a.health = Math.max(0, a.health - a.healthLoss);
  else if (a.hunger < 500000 && a.thirst < 500000) a.health = Math.min(NEED_MAX, a.health + 300);
  if (a.health <= 0) die(a, a.thirst >= NEED_MAX ? 'dehydration' : a.hunger >= NEED_MAX ? 'starvation' : 'exhaustion');
}

function applyCommand(cmd) {
  const extra = { command_id: cmd.id };
  const done = (ev) => {
    const p = proposals.find((x) => x.command_id === cmd.id);
    if (p) p.result = { applied: ev.kind === 'command_applied', text: ev.text, event: ev.id };
  };
  const c = cmd.command;
  if (c.type === 'add_food') {
    if (!inBounds(c.x, c.y)) {
      done(emit(null, 'command_rejected', 2, `команда №${cmd.id} отклонена: место вне карты`, null, extra));
      return;
    }
    let cells = 0;
    for (let y = c.y - c.radius; y <= c.y + c.radius; y++) {
      for (let x = c.x - c.radius; x <= c.x + c.radius; x++) {
        if (!inBounds(x, y) || water[idx(x, y)]) continue;
        food[idx(x, y)] = Math.min(MAX_CELL_FOOD, food[idx(x, y)] + c.units);
        cells++;
      }
    }
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена, клеток: ${cells}`, null, extra));
  } else if (c.type === 'clear_food') {
    let cells = 0;
    for (let y = c.y - c.radius; y <= c.y + c.radius; y++) {
      for (let x = c.x - c.radius; x <= c.x + c.radius; x++) {
        if (!inBounds(x, y) || water[idx(x, y)]) continue;
        food[idx(x, y)] = 0;
        cells++;
      }
    }
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена, клеток: ${cells}`, null, extra));
  } else if (c.type === 'spawn_agent') {
    if (water[idx(c.x, c.y)]) {
      done(emit(null, 'command_rejected', 2, `команда №${cmd.id} отклонена: на этом месте вода`, null, extra));
      return;
    }
    if (agents.filter((a) => a.alive).length >= MAX_AGENTS) {
      done(emit(null, 'command_rejected', 2, `команда №${cmd.id} отклонена: агентов уже слишком много (не больше ${MAX_AGENTS})`, null, extra));
      return;
    }
    const a = makeAgent(agents.length + 1, c.x, c.y, { hunger: 200000, thirst: 200000, energy: 900000 });
    agents.push(a);
    a.spawnEvent = emit(a, 'spawned', 2, `агент A${a.id} появился в клетке (${a.x}, ${a.y})`).id;
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена`, null, extra));
  } else if (c.type === 'tend_agent') {
    const a = agents.find((x) => x.id === c.agent && x.alive);
    if (!a) {
      done(emit(null, 'command_rejected', 2, `команда №${cmd.id} отклонена: такого живого агента нет`, null, extra));
      return;
    }
    if (c.need === 'hunger') a.hunger = 0;
    else if (c.need === 'thirst') a.thirst = 0;
    else a.energy = NEED_MAX;
    if (a.critical[c.need] !== null) {
      const word = { hunger: 'утолил голод', thirst: 'утолил жажду', energy: 'отдохнул' }[c.need];
      emit(a, 'need_relieved', 1, `агент A${a.id} ${word}`);
      a.critical[c.need] = null;
    }
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена`, null, extra));
  } else {
    regrowth = c.percent;
    done(emit(null, 'command_applied', 2, `команда №${cmd.id} выполнена`, null, extra));
  }
}

let regrowCursor = 0;
function regrow() {
  const p = (regrowth / 100) * 0.04;
  for (let k = 0; k < N / 16; k++) {
    const i = regrowCursor;
    regrowCursor = (regrowCursor + 1) % N;
    if (water[i] || food[i] >= foodCap[i]) continue;
    if (rand() < p * 16) food[i] = Math.min(foodCap[i], food[i] + 1);
  }
}

function step() {
  tick++;
  while (commandQueue.length) applyCommand(commandQueue.shift());
  for (const a of agents) stepAgent(a);
  regrow();
  recordTrack();
}

recordTrack();
// Прошлое мира: чтобы сразу были дорожка для перемотки и смерть с причинами.
for (let k = 0; k < 2200; k++) step();
outbox = [];

// ---------------------------------------------------------------- кадры

const tickTimes = []; // [время, тик] за последние секунды

function actualSpeed() {
  const now = Date.now();
  while (tickTimes.length > 2 && now - tickTimes[0][0] > 3000) tickTimes.shift();
  if (paused || tickTimes.length < 2) return 0;
  const [t0, k0] = tickTimes[0];
  const dt = (now - t0) / 1000;
  if (dt <= 0) return 0;
  return Math.round(((tick - k0) / dt) * 60 * 10) / 10;
}

function frame() {
  const alive = agents.filter((a) => a.alive);
  return {
    instance: INSTANCE,
    tick,
    time: timeOf(tick),
    time_text: timeText(tick),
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
  const now = Date.now();
  if (now - lastSentAt < 100) return;
  if (outbox.length) {
    const evs = outbox.map(publicEvent);
    outbox = [];
    for (const c of clients) sse(c, 'events', evs);
  }
  if (tick !== lastSentTick || forceFrame) {
    const f = frame();
    for (const c of clients) sse(c, 'frame', f);
    lastSentTick = tick;
    lastSentAt = now;
    forceFrame = false;
  }
}

let acc = 0;
let lastLoop = Date.now();
setInterval(() => {
  const now = Date.now();
  const dt = now - lastLoop;
  lastLoop = now;
  if (paused && steps > 0) {
    // Шаг на паузе: такты подряд, мир остаётся на паузе.
    const until = now + 12;
    while (steps > 0 && Date.now() < until) {
      step();
      steps--;
    }
    if (steps === 0) forceFrame = true;
  } else if (!paused) {
    if (speed.max) {
      const until = now + 12;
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
    tickTimes.push([now, tick]);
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

function send(res, status, body, type = 'application/json; charset=utf-8') {
  const data = typeof body === 'string' || Buffer.isBuffer(body) ? body : JSON.stringify(body);
  res.writeHead(status, { 'Content-Type': type, 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff' });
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
  '/v1/layers/trail',
  '/v1/state',
  '/v1/stream',
  '/v1/events',
  '/v1/track',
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
  Buffer.from(water).copy(buf, 10 + 2 * N);
  Buffer.from(hillshade).copy(buf, 10 + 3 * N);
  Buffer.from(foodCap).copy(buf, 10 + 4 * N);
  return buf;
}
const TERRAIN = terrainBinary();

function trailBinary() {
  let max = 0;
  for (let i = 0; i < N; i++) if (trailCount[i] > max) max = trailCount[i];
  const out = Buffer.alloc(N);
  if (max > 0) for (let i = 0; i < N; i++) out[i] = trailCount[i] ? Math.max(1, Math.round((255 * trailCount[i]) / max)) : 0;
  return out;
}

function landCellsAround(x, y, r) {
  let n = 0;
  for (let cy = y - r; cy <= y + r; cy++) for (let cx = x - r; cx <= x + r; cx++) if (inBounds(cx, cy) && !water[idx(cx, cy)]) n++;
  return n;
}

// Поля каждой команды; все — целые числа. need — отдельно.
const COMMAND_FIELDS = {
  add_food: ['x', 'y', 'radius', 'units'],
  set_regrowth: ['percent'],
  clear_food: ['x', 'y', 'radius'],
  spawn_agent: ['x', 'y'],
  tend_agent: ['agent'],
};
const NEEDS = ['hunger', 'thirst', 'energy'];
const NOT_CONTRACT = 'запрос не по договору: проверьте поля и их типы по docs/api-v1.md';

// Форма команды, как её читает сервер genesis до проверки доступа:
// известный type, все поля, целые числа, need из списка. null — форма верна.
function commandShapeError(c) {
  if (!c || typeof c !== 'object' || !Object.hasOwn(COMMAND_FIELDS, c.type)) return NOT_CONTRACT;
  if (!COMMAND_FIELDS[c.type].every((f) => Number.isInteger(c[f]))) return NOT_CONTRACT;
  if (c.type === 'tend_agent' && !NEEDS.includes(c.need)) return NOT_CONTRACT;
  return null;
}

// Пределы значений, после проверки доступа. Форма уже проверена.
// Строка — ошибка, объект — команда.
function validateCommand(c) {
  const cell = () => (!inBounds(c.x, c.y) ? `место (${c.x}, ${c.y}) вне карты ${W}×${H}` : null);
  const square = () => {
    if (c.radius < 0 || c.radius > 16) return 'радиус должен быть от 0 до 16 клеток';
    if (landCellsAround(c.x, c.y, c.radius) === 0) return 'в этом месте нет суши: еда бывает только на суше';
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
    if (water[idx(c.x, c.y)]) return 'на этом месте вода';
    if (agents.filter((a) => a.alive).length >= MAX_AGENTS) return `агентов уже слишком много (не больше ${MAX_AGENTS})`;
    return { type: 'spawn_agent', x: c.x, y: c.y };
  }
  if (!agents.some((a) => a.id === c.agent && a.alive)) return 'такого живого агента нет';
  return { type: 'tend_agent', agent: c.agent, need: c.need };
}

function plural(n, one, few, many) {
  const d = n % 10;
  const h = n % 100;
  if (h >= 11 && h <= 14) return many;
  if (d === 1) return one;
  if (d >= 2 && d <= 4) return few;
  return many;
}

function summaryOf(c) {
  if (c.type === 'add_food') {
    if (c.radius === 0) return `Добавить ${c.units} ед. еды на клетку (${c.x}, ${c.y})`;
    const n = landCellsAround(c.x, c.y, c.radius);
    return `Добавить по ${c.units} ед. еды на ${n} ${plural(n, 'клетку', 'клетки', 'клеток')} суши вокруг (${c.x}, ${c.y})`;
  }
  if (c.type === 'clear_food') {
    if (c.radius === 0) return `Убрать еду с клетки (${c.x}, ${c.y})`;
    const n = landCellsAround(c.x, c.y, c.radius);
    return `Убрать еду с ${n} ${plural(n, 'клетки', 'клеток', 'клеток')} суши вокруг (${c.x}, ${c.y})`;
  }
  if (c.type === 'spawn_agent') return `Новый агент в клетке (${c.x}, ${c.y})`;
  if (c.type === 'tend_agent') {
    return { hunger: `Накормить агента A${c.agent}`, thirst: `Напоить агента A${c.agent}`, energy: `Дать отдохнуть агенту A${c.agent}` }[c.need];
  }
  const drought = c.percent === 0 ? ' (засуха: растения не растут)' : '';
  return `Рост растений: ${c.percent} % от обычного, сейчас ${regrowth} %${drought}`;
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
      return send(res, 200, TERRAIN, 'application/octet-stream');
    case '/v1/layers/food':
      return send(res, 200, Buffer.from(food), 'application/octet-stream');
    case '/v1/layers/trail':
      return send(res, 200, trailBinary(), 'application/octet-stream');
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
      const list = source.filter((e) => e.id > after && e.importance >= minImp);
      return send(res, 200, { events: list.slice(-limit).map(publicEvent) });
    }
    case '/v1/track': {
      const first = track[0].tick;
      const last = track[track.length - 1].tick;
      let to = intParam(q, 'to', last, -1e12, 1e12);
      let from = intParam(q, 'from', Math.max(first, to - TRACK + 1), -1e12, 1e12);
      if (Number.isNaN(from) || Number.isNaN(to)) return fail(res, 400, 'Неверные параметры запроса.');
      from = Math.min(Math.max(from, first), last);
      to = Math.min(Math.max(to, from), last, from + TRACK - 1);
      const frames = [];
      for (let t = from; t <= to; t++) frames.push(track[t - first].entries);
      return send(res, 200, { from, to: frames.length ? to : from - 1, agents: agents.map((a) => a.id), frames });
    }
    case '/v1/proposals':
      return send(res, 200, { proposals });
    default:
      break;
  }

  let m = /^\/v1\/events\/(\d+)\/why$/.exec(path);
  if (m) {
    const ev = allEvents.get(Number(m[1]));
    if (!ev) return fail(res, 404, 'Этого события уже нет в памяти программы.');
    const chain = [];
    let cur = ev.cause !== null ? allEvents.get(ev.cause) : undefined;
    while (cur && chain.length < 20) {
      chain.push(publicEvent(cur));
      cur = cur.cause !== null ? allEvents.get(cur.cause) : undefined;
    }
    return send(res, 200, { event: publicEvent(ev), chain, facts: ev.facts || [] });
  }
  m = /^\/v1\/agents\/(\d+)$/.exec(path);
  if (m) {
    const a = agents.find((x) => x.id === Number(m[1]));
    if (!a) return fail(res, 404, 'Такого агента не было.');
    return send(res, 200, {
      id: a.id,
      alive: a.alive,
      x: a.x,
      y: a.y,
      asleep: a.asleep,
      // Тело умершего не хранится.
      hunger: a.alive ? a.hunger : null,
      thirst: a.alive ? a.thirst : null,
      energy: a.alive ? a.energy : null,
      health: a.alive ? a.health : 0,
      born_tick: a.born,
      age_text: spanText((a.death ? a.death.tick : tick) - a.born),
      generation: a.generation,
      memory: { water_places: a.waterMem.size, food_places: a.foodMem.size },
      recent_events: a.recent.slice(-10).map(publicEvent),
      death: a.death,
    });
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
  console.log(`Сейчас ${timeText(tick)}, такт ${tick}. Остановить: Ctrl+C.`);
});
