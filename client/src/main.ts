// Точка входа: связывает API, карту, панели и перемотку.

import {
  api,
  ApiError,
  hasToken,
  initToken,
  MARK_INCUBATING,
  MARK_INFECTIOUS,
  MARK_INJURED,
  MARK_SICK,
  NO_PLANT,
  onUnauthorized,
  retire,
  Stream,
  WATER_FROZEN,
  WATER_SNOW,
  WATER_STAGNANT,
  type Frame,
  type FrameAgent,
  type WorldInfo,
} from './api';
import { WorldCalendar } from './calendar';
import { button, byId, clear, el, setText } from './dom';
import { agentName, formatDecimal, formatInt, formatPercent, formatTemp, healthShare } from './format';
import { Layers } from './layers';
import { fromStartText } from './mapapi';
import { placeText, setGeo } from './geo';
import { Minimap } from './scene/minimap';
// [персонажи] настроения агентов: одно на карту, список, карточку и подсказку
import { moodOf, moods } from './scene/mood';
import { looks } from './scene/kinlook';
import { SceneView, type MapAgent } from './scene/view';
import { AgentPanel } from './panels/agent';
import { ChroniclePanel } from './panels/chronicle';
import { faunaText, SpeciesPanel } from './panels/species';
import { ConsolePanel, type PickControl } from './panels/console';
import { EventLogView } from './research/eventlog';
import { PopulationView } from './research/population';
import { DataMap } from './research/datamap';
import { StatsPanel } from './panels/stats';
import { TopBar } from './panels/topbar';
import { stateWord } from './kin';
import { FamilyTree } from './panels/tree';
import { store, type TabName } from './state';
import { cellAir } from './terrain';
import { Timeline, type ReplayAgent } from './timeline';
import { WorldData } from './worlddata';

const NO_TOKEN_TEXT = 'Open the link from the genesis program window: it carries the access key.';
const OFFLINE_TEXT = 'No connection to the genesis program: it may have stopped. Start it again.';

/** Программа перезапущена, а вкладка осталась от прошлого запуска. */
let staleTab = false;

function setupAuth(): void {
  initToken();
  store.setAuth(hasToken() ? 'ok' : 'missing');
  onUnauthorized(() => store.setAuth(hasToken() ? 'rejected' : 'missing'));
  // Новую ссылку могут вставить в эту же вкладку: тогда меняется только #token=….
  window.addEventListener('hashchange', () => {
    if (!location.hash.includes('token=')) return;
    initToken();
    if (staleTab) location.reload();
    else store.setAuth(hasToken() ? 'ok' : 'missing');
  });
  const banner = byId('banner');
  const render = (): void => {
    if (store.offline) {
      banner.hidden = false;
      banner.textContent = OFFLINE_TEXT;
    } else {
      banner.hidden = store.auth === 'ok';
      banner.textContent = store.auth === 'rejected' ? `The access key was not accepted. ${NO_TOKEN_TEXT}` : NO_TOKEN_TEXT;
    }
    document.body.classList.toggle('no-auth', store.auth !== 'ok');
  };
  store.on('auth', render);
  store.on('offline', render);
  render();
}

function setupTabs(): void {
  const buttons = document.querySelectorAll<HTMLButtonElement>('[data-tab]');
  const show = (tab: TabName): void => {
    for (const b of buttons) {
      const on = b.dataset['tab'] === tab;
      b.classList.toggle('active', on);
      b.setAttribute('aria-selected', String(on));
      const body = document.getElementById(`tab-${b.dataset['tab'] ?? ''}`);
      if (body) body.hidden = !on;
    }
    // The map measures its box only while it is shown.
    if (tab === 'map') window.dispatchEvent(new Event('resize'));
  };
  for (const b of buttons) {
    b.addEventListener('click', () => store.setTab((b.dataset['tab'] ?? 'map') as TabName));
  }
  store.on('tab', show);
  show(store.tab);
  // The agent record: open beside every view, hidden on request.
  const toggle = byId('btn-inspector');
  const renderInspector = (open: boolean): void => {
    document.body.classList.toggle('no-inspector', !open);
    toggle.classList.toggle('on', open);
    window.dispatchEvent(new Event('resize'));
  };
  toggle.addEventListener('click', () => store.inspect(!store.inspector));
  byId('insp-close').addEventListener('click', () => store.inspect(false));
  store.on('inspector', renderInspector);
  renderInspector(store.inspector);
}

function showFatal(title: string, detail: string, withReload = true): void {
  const box = byId('fatal');
  clear(box);
  const card = el('div', { class: 'fatal-card' }, el('h2', { text: title }), el('p', { text: detail }));
  if (withReload) card.append(button('Reload the page', () => location.reload(), 'btn btn-primary'));
  box.append(card);
  box.hidden = false;
}

function showMapMessage(text: string, withReload: boolean): void {
  const box = byId('map-error');
  clear(box);
  box.append(el('p', { text }));
  if (withReload) box.append(button('Reload', () => location.reload(), 'btn btn-primary'));
  box.hidden = false;
}

function hideMapMessage(): void {
  byId('map-error').hidden = true;
}

async function loadWorld(): Promise<WorldInfo | null> {
  try {
    return await api.world();
  } catch (e) {
    const detail =
      e instanceof ApiError && e.status !== 0
        ? e.message
        : 'Check that the genesis program is running (genesis view …) and open the link from its window.';
    showFatal('No connection to the genesis program', detail);
    return null;
  }
}

/** Пол и размер тела, какими их видел последний кадр: для повтора, где их нет. */
const lastLook = new Map<number, { male: boolean; size: number; mother: number | null }>();

function frameAgents(f: Frame): MapAgent[] {
  return f.agents.map((a) => {
    const male = a.sex === 'male';
    const size = a.size ?? 1000;
    const mother = a.mother ?? null;
    lastLook.set(a.id, { male, size, mother });
    return {
      id: a.id,
      x: a.x,
      y: a.y,
      asleep: a.asleep,
      need: a.need,
      lowHealth: healthShare(a.health, a.health_max) < 300000,
      marks: a.marks ?? 0,
      action: a.action,
      mood: moods.of(a.id)?.mood ?? null,
      male,
      size,
      carriedBy: a.carried_by ?? null,
      // Отметка — только когда беременность видна со стороны.
      pregnant: a.pregnancy_visible === true,
      mother,
    };
  });
}

/** Кто он по полу и возрасту жизни — для подсказки над жетоном. */
function stageWord(a: FrameAgent): string {
  const f = a.sex === 'female';
  switch (a.stage) {
    case 'infant':
      return 'infant';
    case 'child':
      return f ? 'girl' : 'boy';
    case 'adolescent':
      return f ? 'adolescent girl' : 'adolescent boy';
    case 'elder':
      return f ? 'elderly woman' : 'elderly man';
    default:
      return f ? 'woman' : 'man';
  }
}

/** Дети на руках, беременность: « · на руках у A3». */
function lifeWords(a: FrameAgent): string {
  const parts: string[] = [];
  if (a.carried_by !== null && a.carried_by !== undefined) parts.push(`carried by ${agentName(a.carried_by)}`);
  if (a.carrying !== null && a.carrying !== undefined) parts.push(`carries ${agentName(a.carrying)}`);
  if (a.pregnant) parts.push('pregnant');
  return parts.map((p) => ` · ${p}`).join('');
}

/** Болезнь и рана для подсказки над агентом: « · болен, заразен · ранен». */
function healthWords(marks: number, sex: string): string {
  const parts: string[] = [];
  const w = (key: Parameters<typeof stateWord>[1]): string => stateWord(sex, key);
  if (marks & MARK_SICK) parts.push(marks & MARK_INFECTIOUS ? `${w('sick')}, ${w('infectious')}` : w('sick'));
  else if (marks & MARK_INCUBATING) parts.push(marks & MARK_INFECTIOUS ? `${w('infected')}, already ${w('infectious')}` : w('infected'));
  if (marks & MARK_INJURED) parts.push(w('hurt'));
  return parts.map((p) => ` · ${p}`).join('');
}

async function main(): Promise<void> {
  setupAuth();
  setupTabs();
  const topbar = new TopBar();

  const world = await loadWorld();
  if (!world) return;
  store.world = world;
  // [персонажи] Настроения считаются первыми на каждом кадре: остальные их только читают.
  // [персонажи] Облик (книга обликов) — раньше настроений и карты: им нужен готовый облик.
  store.on('frame', (f) => {
    looks.update(f.agents);
    moods.update(f.agents);
  });
  const calendar = new WorldCalendar(world.calendar);
  topbar.setWorld(world, calendar);
  const data = new WorldData(world);
  setGeo(world.map.geo);

  // ---- карта ----
  let pickHandlers: { onPick: (x: number, y: number) => void; onCancel: () => void } | null = null;
  let hovered: { x: number; y: number } | null = null;
  const cellInfo = byId('cell-info');
  const shadeOf = new Int16Array(256);
  for (const p of world.plants) if (p.index >= 0 && p.index < 255) shadeOf[p.index] = p.shade;
  /** Подпись участка под мышью: где он от старта, высота, что растёт, сколько еды, вода, воздух. */
  const renderCellInfo = (): void => {
    if (!hovered) {
      cellInfo.hidden = true;
      return;
    }
    const { x, y } = hovered;
    const where = placeText(x, y);
    const parts = where ? [where] : [fromStartText(x, y, world.map.start)];
    const c = data.cell(x, y);
    if (!data.seenAt(x, y)) parts.push('this ground is not explored yet');
    else if (!c) parts.push('loading…');
    else {
      parts.push(`elevation ${formatInt(Math.round(c.elevation / 10))} m`);
      if (c.rugged > 0) parts.push(c.rugged >= 255 ? 'ruggedness 25.5 m or more' : `ruggedness ${formatDecimal(c.rugged / 10, 1)} m`);
      // Пока вода этого дня не пришла, водой считается котловина.
      const depth = c.depth ?? c.basin;
      const plant = world.plants.find((p) => p.index === c.species);
      if (depth > 0) {
        if (c.flags & WATER_FROZEN) parts.push(`ice, water ${formatInt(depth)} dm`);
        else {
          let w = `water ${formatInt(depth)} dm`;
          if (depth <= world.water.wade_depth) w += ', fordable';
          if (c.flags & WATER_STAGNANT) w += ', stagnant';
          parts.push(w);
        }
      } else {
        if (c.basin > 0) parts.push('dried-up pond');
        if (plant) {
          const eats = plant.kind !== 'none' && plant.hunger_relief > 0;
          parts.push(!eats || c.food === null ? plant.name : c.food > 0 ? `${plant.name}: food ${formatInt(c.food)} units` : `${plant.name}: no food`);
        } else if ((c.food ?? 0) > 0) {
          parts.push(`operator's food: ${formatInt(c.food ?? 0)} units`);
        }
        if (c.flags & WATER_SNOW) parts.push('snow');
        const f = store.frame;
        if (f) {
          const tr = world.temperature;
          const air = cellAir(c.elevation, c.species === NO_PLANT ? 255 : c.species, shadeOf, {
            air: f.weather.air,
            light: f.weather.light,
            lapsePerKm: tr.lapse_per_km,
            comfortLow: tr.comfort_low,
            comfortHigh: tr.comfort_high,
            shadeLight: tr.shade_light,
            shadeAir: tr.shade_air,
          });
          parts.push(air < f.weather.air - Math.floor((Math.max(0, c.elevation) * tr.lapse_per_km) / 10000) ? `${formatTemp(air)} in shade` : formatTemp(air));
        }
      }
    }
    if (data.seenAt(x, y)) {
      const animals = faunaText(x, y, () => {
        if (hovered && hovered.x === x && hovered.y === y) renderCellInfo();
      });
      if (animals) parts.push(animals);
    }
    setText(cellInfo, parts.join(' · '));
    cellInfo.hidden = false;
  };
  let replayAgents = new Map<number, ReplayAgent>();
  const map = new SceneView(byId('map-host'), byId('tooltip'), data, {
    select: (id) => {
      store.select(id);
      store.inspect();
    },
    pick: (x, y) => pickHandlers?.onPick(x, y),
    cancelPick: () => pickHandlers?.onCancel(),
    hoverCell: (c) => {
      hovered = c;
      renderCellInfo();
    },
    tooltip: (id) => {
      if (store.replay.active) {
        const r = replayAgents.get(id);
        const sex = lastLook.get(id)?.male === false ? 'female' : 'male';
        const was = [r?.carried ? 'carried' : '', r?.asleep ? 'asleep' : '', r?.sick ? stateWord(sex, 'sick') : '', r?.injured ? stateWord(sex, 'hurt') : ''].filter((x) => x);
        return [`${agentName(id)} · replay`, ...was].join(' · ');
      }
      const a = store.agent(id);
      if (!a) return agentName(id);
      const sleep = a.asleep ? ' · asleep' : '';
      // [персонажи] Вторая строка — настроение и его причина (то же, что на лице).
      const mood = moods.of(id);
      const head = `${agentName(id)} · ${stageWord(a)}${lifeWords(a)}${mood ? `\n${mood.reason}` : ''}`;
      return `${head}\nhunger ${formatPercent(a.hunger)} · thirst ${formatPercent(a.thirst)} · energy ${formatPercent(a.energy)} · health ${formatPercent(healthShare(a.health, a.health_max))}${mood ? '' : sleep}${healthWords(a.marks ?? 0, a.sex)}`;
    },
    contextLost: () => showMapMessage('The graphics card dropped the map image. Reloading the page usually helps.', true),
    contextRestored: () => hideMapMessage(),
  });
  try {
    await map.init();
  } catch (e) {
    console.warn('WebGL did not start', e);
    showMapMessage('Could not start WebGL: the map cannot be drawn. Update the browser or turn on hardware acceleration in its settings.', true);
  }
  map.setWorld(world, calendar.daysPerYear);
  byId('btn-fit').addEventListener('click', () => map.fit());
  byId('btn-group').addEventListener('click', () => map.toGroup());
  // Линейка масштаба: круглое расстояние, которое на этом приближении не длиннее 180 пикселей.
  const scaleBar = byId('scale-bar');
  const scaleLine = byId('scale-line');
  const scaleText = byId('scale-text');
  const SCALE_M = [50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 50000, 100000, 200000];
  const renderScale = (): void => {
    const pxPerM = map.cellPx / world.map.cell_m;
    let m = SCALE_M[0] ?? 50;
    for (const v of SCALE_M) if (v * pxPerM <= 180) m = v;
    const w = m * pxPerM;
    scaleLine.style.width = `${w.toFixed(2)}px`;
    setText(scaleText, m >= 1000 ? `${formatInt(m / 1000)} km` : `${formatInt(m)} m`);
    scaleBar.dataset['m'] = String(m);
    scaleBar.dataset['px'] = w.toFixed(2);
  };
  map.onCameraChange(renderScale);
  renderScale();
  // Мини-карта в углу: открытая местность, рамка видимого, «Следить» и приближение.
  const minimap = new Minimap(byId('minimap'), map, data);
  map.avoidCorner(() => minimap.overviewBox());

  // ---- map style: a plain data map (default) or the illustrated scene ----
  const dataMap = new DataMap(byId<HTMLCanvasElement>('data-map'), map, data, world);
  const dataLegend = el('div', {
    class: 'legend data-legend',
    text: 'Data map — tint: elevation; shading: relief; blue: water by depth (pale: ice); green: vegetation by richness; dark: not yet explored. Agents: circle female, square male; white awake, amber with a pressing need, grey asleep; red outline ill or injured; small marks are children. Labels that would overlap are left out. Grid in km from the start point (+).',
  });
  byId('map-legend').after(dataLegend);
  const styleBox = byId('map-style');
  const STYLE_KEY = 'genesis.mapStyle';
  const styles: Array<{ key: 'data' | 'scene'; label: string; title: string }> = [
    { key: 'data', label: 'Data', title: 'A plain map of measured values: elevation, relief, water, vegetation, agents by number' },
    { key: 'scene', label: 'Illustrated', title: 'The illustrated scene with figures, plants, weather and the map layers' },
  ];
  const setStyle = (key: 'data' | 'scene'): void => {
    localStorage.setItem(STYLE_KEY, key);
    for (const b of styleBox.children) (b as HTMLElement).classList.toggle('active', (b as HTMLElement).dataset['key'] === key);
    dataMap.setOn(key === 'data');
    document.body.classList.toggle('map-data', key === 'data');
    dataLegend.hidden = key !== 'data';
  };
  for (const st of styles) {
    const b = button(st.label, () => setStyle(st.key), 'seg-btn');
    b.dataset['key'] = st.key;
    b.title = st.title;
    styleBox.append(b);
  }
  setStyle(localStorage.getItem(STYLE_KEY) === 'scene' ? 'scene' : 'data');

  const layers = new Layers(map, world, data, byId('layer-toggles'), byId('layer-legends'), byId('map-legend'));
  // Карта «по размеру окна» не прячется под переключателями слоёв, кнопкой и легендами.
  // Легенды — в два столбца (если карта достаточно широка) или в один, на половину
  // высоты карты или на всю: fit() выбирает, при каком способе карта крупнее.
  const legendsEl = byId('layer-legends');
  const mapTop = legendsEl.parentElement ?? legendsEl;
  const legendLayout = (oneColumn: boolean, tall: boolean) => (): void => {
    legendsEl.classList.toggle('one-column', oneColumn);
    mapTop.classList.toggle('legends-tall', tall);
  };
  map.avoid(byId('layer-toggles'), byId('btn-fit').parentElement ?? byId('btn-fit'), legendsEl, [
    legendLayout(false, false),
    legendLayout(true, false),
    legendLayout(false, true),
    legendLayout(true, true),
  ]);

  // ---- мир сцены: квадраты мира приходят по мере того, как их видно ----
  map.setDay((store.frame?.date?.day_of_year ?? calendar.date(world.calendar.start.calendar_day).doy + 1) - 1);
  data.on('chunk', () => {
    if (hovered) renderCellInfo();
  });
  data.on('live', () => {
    if (hovered) renderCellInfo();
  });
  data.on('discovered', () => {
    if (hovered) renderCellInfo();
  });
  data.on('reveal', () => {
    if (hovered) renderCellInfo();
  });
  void data.load().catch((e: unknown) => {
    const why = e instanceof Error ? e.message : String(e);
    showMapMessage(`The map of explored ground came with an error: ${why}.`, true);
  });

  // ---- выбор места для команд консоли ----
  const pickHint = byId('pick-hint');
  let pickFrom: TabName | null = null;
  const onEsc = (e: KeyboardEvent): void => {
    if (e.key === 'Escape') pickHandlers?.onCancel();
  };
  const pick: PickControl = {
    start({ radius, hint, landOnly }, onPick, onCancel) {
      pickHandlers = { onPick, onCancel };
      // Picking a place needs the map: show it, and come back after.
      pickFrom = store.tab;
      if (store.tab !== 'map') store.setTab('map');
      map.setPickMode(radius, landOnly);
      pickHint.textContent = `${hint} Esc cancels.`;
      pickHint.hidden = false;
      document.addEventListener('keydown', onEsc);
    },
    stop() {
      pickHandlers = null;
      if (pickFrom !== null && pickFrom !== 'map') store.setTab(pickFrom);
      pickFrom = null;
      map.setPickMode(null);
      pickHint.hidden = true;
      document.removeEventListener('keydown', onEsc);
    },
  };

  // ---- панели ----
  const centerOn = (id: number): void => {
    const cell = map.agentCell(id) ?? store.agent(id);
    if (cell) {
      map.centerOn(cell.x, cell.y);
      return;
    }
    void api
      .agent(id)
      .then((d) => map.centerOn(d.x, d.y))
      .catch(() => undefined);
  };
  new PopulationView(byId('tab-agents'), calendar);
  new EventLogView(byId('tab-events'));
  new StatsPanel(byId('tab-stats'), world, calendar);
  new ChroniclePanel(byId('tab-chronicle'));
  new SpeciesPanel(byId('tab-species'));
  const consolePanel = new ConsolePanel(byId('tab-console'), pick);
  const tree = new FamilyTree(byId('tree-panel'));
  new AgentPanel(
    byId('tab-agent'),
    centerOn,
    (command) => consolePanel.proposeAndShow(command),
    (x, y) => map.centerOn(x, y),
    (id) => tree.open(id),
  );

  store.on('select', ({ id, center }) => {
    map.setSelected(id);
    minimap.setSelected(id);
    if (center && id !== null) centerOn(id);
  });

  const timeline = new Timeline(world, {
    show: (agents) => {
      if (!agents) return;
      replayAgents = new Map(agents.map((a) => [a.id, a]));
      // Кого несли на руках, дорожка не говорит: того, кто стоял на той же клетке
      // (сначала — кто несёт его сейчас).
      const onCell = new Map<string, number[]>();
      for (const a of agents) {
        if (a.hidden || a.carried) continue;
        const k = `${a.x},${a.y}`;
        const list = onCell.get(k) ?? [];
        list.push(a.id);
        onCell.set(k, list);
      }
      const carrierOf = (a: ReplayAgent): number | null => {
        if (!a.carried) return null;
        const here = onCell.get(`${a.x},${a.y}`) ?? [];
        const now = store.agent(a.id)?.carried_by ?? null;
        const mother = lastLook.get(a.id)?.mother ?? null;
        return here.find((id) => id === now) ?? here.find((id) => id === mother) ?? here[0] ?? null;
      };
      map.updateAgents(
        agents.map((a) => {
          const look = lastLook.get(a.id);
          return {
            id: a.id,
            x: a.x,
            y: a.y,
            asleep: a.asleep,
            need: null,
            lowHealth: false,
            marks: (a.sick ? MARK_SICK : 0) | (a.injured ? MARK_INJURED : 0),
            hidden: a.hidden,
            action: null,
            // [персонажи] В повторе известны только сон, болезнь и рана: лицо — по ним.
            mood: moodOf({ asleep: a.asleep, marks: (a.sick ? MARK_SICK : 0) | (a.injured ? MARK_INJURED : 0) }).mood,
            male: look?.male ?? false,
            size: look?.size ?? 1000,
            carriedBy: carrierOf(a),
            pregnant: false,
            mother: look?.mother ?? null,
          };
        }),
        true,
      );
      map.refreshTooltip();
    },
    live: () => {
      replayAgents = new Map();
      if (store.frame) map.updateAgents(frameAgents(store.frame), true);
    },
  });

  let pausedTick = -1;
  store.on('frame', (f) => {
    data.onFrame(f);
    // Сначала день года: от него зависят краски, а по ним рисуется легенда.
    map.setDay((f.date?.day_of_year ?? 1) - 1);
    layers.onFrame(f);
    if (f.weather) {
      map.setSky(f.weather.light, {
        kind: f.weather.kind,
        raining: f.weather.raining,
        snowing: f.weather.snowing,
        storm: f.weather.storm,
        hour: f.date?.hour ?? f.time?.hour ?? 12,
      });
    }
    map.setSnowCover(f.water?.snow_cover === true);
    // Шаг на паузе: еда и вода поменялись сразу.
    if (f.paused && f.tick !== pausedTick) data.refreshLive();
    pausedTick = f.paused ? f.tick : -1;
    if (hovered) renderCellInfo();
    if (timeline.active) return;
    map.updateAgents(frameAgents(f), f.paused);
    map.refreshTooltip();
  });

  // ---- данные ----
  /**
   * Кадр от того же запуска программы? Иначе программу перезапустили (может
   * быть, с другим миром): вкладка устарела и больше ничего не показывает.
   */
  const sameLaunch = (f: Frame): boolean => {
    if (staleTab) return false;
    if (f.instance === world.instance) return true;
    staleTab = true;
    stream.stop();
    retire();
    store.setConnected(false);
    // «Обновить» не предлагаем: ключ доступа остался бы старым.
    showFatal('The program was restarted', 'This tab is out of date: close it and open the new link from the program window.', false);
    return false;
  };

  const catchUp = async (): Promise<void> => {
    if (staleTab) return;
    const after = store.lastEventId;
    // Пока вкладка была в фоне, событий могло набраться больше 1 000, а сервер
    // отдаёт последние: важные и смерти просим отдельно, как при загрузке.
    await Promise.all(
      [1, 2, 3].map(async (min_importance) => {
        try {
          const { events } = await api.events({ after, min_importance, limit: 1000 });
          if (!staleTab) store.addEvents(events);
        } catch {
          // попробуем при следующем случае
        }
      }),
    );
  };

  const stream = new Stream({
    frame: (f) => {
      if (sameLaunch(f)) store.setFrame(f);
    },
    events: (evs) => {
      if (!staleTab) store.addEvents(evs);
    },
    status: (c) => {
      store.setConnected(c);
      if (c) store.setOffline(false);
    },
    reconnected: () => void catchUp(),
    poll: () => {
      void api
        .state()
        .then((f) => {
          store.setOffline(false);
          // Поток мог ожить, пока шёл ответ: тогда кадры идут из потока, а этот уже устарел.
          if (sameLaunch(f) && !stream.connected) store.setFrame(f, 'poll');
        })
        .catch(() => store.setOffline(true));
      void catchUp();
    },
  });
  stream.start();

  void api
    .state()
    .then((f) => {
      if (sameLaunch(f) && !store.frame) store.setFrame(f, 'poll');
    })
    .catch(() => undefined);
  // Сервер хранит 5 000 событий, а за раз отдаёт не больше 1 000: важные и
  // смерти просим отдельно, чтобы фильтры «Важные» и «Смерти» видели и давние.
  for (const min_importance of [1, 2, 3]) {
    void api
      .events({ min_importance, limit: 1000 })
      .then(({ events }) => {
        if (!staleTab) store.addEvents(events);
      })
      .catch(() => undefined);
  }
}

void main().catch((e: unknown) => {
  console.error(e);
  showFatal('The page did not start', e instanceof Error ? e.message : String(e));
});
