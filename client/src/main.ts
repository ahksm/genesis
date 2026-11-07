// Точка входа: связывает API, карту, панели и перемотку.

import { api, ApiError, hasToken, initToken, onUnauthorized, Stream, type Frame, type WorldInfo } from './api';
import { button, byId, clear, el } from './dom';
import { agentName, shortPercent } from './format';
import { Layers } from './layers';
import { MapView, type MapAgent } from './map';
import { AgentPanel } from './panels/agent';
import { ConsolePanel, type PickControl } from './panels/console';
import { EventsPanel } from './panels/events';
import { TopBar } from './panels/topbar';
import { store, type TabName } from './state';
import { colourTerrain, parseTerrain, TerrainError } from './terrain';
import { Timeline, type ReplayAgent } from './timeline';

const NO_TOKEN_TEXT = 'Откройте ссылку из окна программы genesis: в ней есть ключ доступа.';

function setupAuth(): void {
  initToken();
  store.setAuth(hasToken() ? 'ok' : 'missing');
  onUnauthorized(() => store.setAuth(hasToken() ? 'rejected' : 'missing'));
  const banner = byId('banner');
  const render = (): void => {
    banner.hidden = store.auth === 'ok';
    banner.textContent = store.auth === 'rejected' ? `Ключ доступа не подошёл. ${NO_TOKEN_TEXT}` : NO_TOKEN_TEXT;
    document.body.classList.toggle('no-auth', store.auth !== 'ok');
  };
  store.on('auth', render);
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
  };
  for (const b of buttons) {
    b.addEventListener('click', () => store.setTab((b.dataset['tab'] ?? 'agent') as TabName));
  }
  store.on('tab', show);
  show(store.tab);
}

function showFatal(title: string, detail: string): void {
  const box = byId('fatal');
  clear(box);
  box.append(
    el(
      'div',
      { class: 'fatal-card' },
      el('h2', { text: title }),
      el('p', { text: detail }),
      button('Обновить страницу', () => location.reload(), 'btn btn-primary'),
    ),
  );
  box.hidden = false;
}

function showMapMessage(text: string, withReload: boolean): void {
  const box = byId('map-error');
  clear(box);
  box.append(el('p', { text }));
  if (withReload) box.append(button('Перезагрузить', () => location.reload(), 'btn btn-primary'));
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
        : 'Проверьте, что программа genesis запущена с --view, и откройте ссылку из её окна.';
    showFatal('Нет связи с программой genesis', detail);
    return null;
  }
}

function frameAgents(f: Frame): MapAgent[] {
  return f.agents.map((a) => ({
    id: a.id,
    x: a.x,
    y: a.y,
    asleep: a.asleep,
    need: a.need,
    lowHealth: a.health < 300000,
  }));
}

async function main(): Promise<void> {
  setupAuth();
  setupTabs();
  const topbar = new TopBar();

  const world = await loadWorld();
  if (!world) return;
  store.world = world;
  topbar.setWorldName(world.name);

  // ---- карта ----
  let pickHandlers: { onPick: (x: number, y: number) => void; onCancel: () => void } | null = null;
  let replayAgents = new Map<number, ReplayAgent>();
  const map = new MapView(byId('map-host'), byId('tooltip'), {
    select: (id) => {
      store.select(id);
      store.setTab('agent');
    },
    pick: (x, y) => pickHandlers?.onPick(x, y),
    cancelPick: () => pickHandlers?.onCancel(),
    tooltip: (id) => {
      if (store.replay.active) {
        const r = replayAgents.get(id);
        return `${agentName(id)} · повтор${r?.asleep ? ' · спит' : ''}`;
      }
      const a = store.agent(id);
      if (!a) return agentName(id);
      const sleep = a.asleep ? ' · спит' : '';
      return `${agentName(id)} · голод ${shortPercent(a.hunger)} · жажда ${shortPercent(a.thirst)} · силы ${shortPercent(a.energy)} · здоровье ${shortPercent(a.health)}${sleep}`;
    },
    contextLost: () => showMapMessage('Видеокарта сбросила изображение карты. Обычно помогает перезагрузка страницы.', true),
    contextRestored: () => hideMapMessage(),
  });
  try {
    await map.init();
  } catch (e) {
    console.warn('WebGL не запустился', e);
    showMapMessage('Не удалось включить WebGL: карта не может быть нарисована. Обновите браузер или включите аппаратное ускорение в его настройках.', true);
  }
  map.setWorldSize(world.width, world.height);
  byId('btn-fit').addEventListener('click', () => map.fit());

  const layers = new Layers(map, world, byId('layer-toggles'), byId('map-legend'));

  void api
    .terrain()
    .then((buf) => {
      const t = parseTerrain(buf);
      if (t.width !== world.width || t.height !== world.height) {
        throw new TerrainError(`размер ${t.width}×${t.height}, а мир ${world.width}×${world.height}`);
      }
      const coloured = colourTerrain(t, world.sea_level, world.max_elevation);
      map.setTerrain(coloured.rgba, t.width, t.height);
      layers.setTerrainInfo(coloured);
    })
    .catch((e: unknown) => {
      const why = e instanceof Error ? e.message : String(e);
      showMapMessage(`Карта рельефа пришла с ошибкой: ${why}.`, true);
    });

  // ---- выбор места для «Добавить еду» ----
  const pickHint = byId('pick-hint');
  const onEsc = (e: KeyboardEvent): void => {
    if (e.key === 'Escape') pickHandlers?.onCancel();
  };
  const pick: PickControl = {
    start(radius, onPick, onCancel) {
      pickHandlers = { onPick, onCancel };
      map.setPickMode(radius);
      pickHint.hidden = false;
      document.addEventListener('keydown', onEsc);
    },
    stop() {
      pickHandlers = null;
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
  new AgentPanel(byId('tab-agent'), centerOn);
  new EventsPanel(byId('tab-events'), (id) => store.select(id, true));
  new ConsolePanel(byId('tab-console'), pick);

  store.on('select', ({ id, center }) => {
    map.setSelected(id);
    if (center && id !== null) centerOn(id);
  });

  const timeline = new Timeline(world, {
    show: (agents) => {
      if (!agents) return;
      replayAgents = new Map(agents.map((a) => [a.id, a]));
      map.updateAgents(
        agents.map((a) => ({ id: a.id, x: a.x, y: a.y, asleep: a.asleep, need: null, lowHealth: false, hidden: a.hidden })),
        true,
      );
      map.refreshTooltip();
    },
    live: () => {
      replayAgents = new Map();
      if (store.frame) map.updateAgents(frameAgents(store.frame), true);
    },
  });

  store.on('frame', (f) => {
    if (timeline.active) return;
    map.updateAgents(frameAgents(f), f.paused);
    map.refreshTooltip();
  });

  // ---- данные ----
  const catchUp = async (): Promise<void> => {
    try {
      const { events } = await api.events({ after: store.lastEventId, min_importance: 1, limit: 1000 });
      store.addEvents(events);
    } catch {
      // попробуем при следующем случае
    }
  };

  const stream = new Stream({
    frame: (f) => store.setFrame(f),
    events: (evs) => store.addEvents(evs),
    status: (c) => store.setConnected(c),
    reconnected: () => void catchUp(),
    poll: () => {
      void api
        .state()
        .then((f) => {
          // Поток мог ожить, пока шёл ответ: тогда кадры идут из потока, а этот уже устарел.
          if (!stream.connected) store.setFrame(f, 'poll');
        })
        .catch(() => undefined);
      void catchUp();
    },
  });
  stream.start();

  void api
    .state()
    .then((f) => {
      if (!store.frame) store.setFrame(f, 'poll');
    })
    .catch(() => undefined);
  void api
    .events({ min_importance: 1, limit: 200 })
    .then(({ events }) => store.addEvents(events))
    .catch(() => undefined);
}

void main().catch((e: unknown) => {
  console.error(e);
  showFatal('Страница не запустилась', e instanceof Error ? e.message : String(e));
});
