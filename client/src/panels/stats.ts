// Вкладка «Статистика»: сводка по дням из /v1/stats — живые и смерти (и сводка
// смертей по причинам), население по поколениям (по /v1/lineages), рождения и
// смерти по месяцам, пирамида населения, возраст при смерти, болезни и раны,
// возраст, еда на карте по видам и съеденное, температура с дождём, доля
// агентов в беде, вода.
// Сводка дополняется, когда в кадре наступает новый день; после фона или обрыва
// связи дозапрашиваются пропущенные дни.

import { api, ApiError, MARK_INJURED, MARK_SICK, type DeathCause, type Disease, type Frame, type Plant, type Stats, type TreePerson, type WorldInfo } from '../api';
import type { WorldCalendar } from '../calendar';
import {
  bandPath,
  drawMarks,
  drawStack,
  hatchFill,
  HoverBus,
  linePath,
  niceMax,
  SINGLE_DAY_PX,
  stepEdge,
  stepPath,
  tickCount,
  svg,
  TimeChart,
  type ChartSpec,
  type Days,
  type TipRow,
} from '../charts';
import { button, clear, el, setText } from '../dom';
import { count, formatCompact, formatDecimal, formatInt, formatTemp, plural } from '../format';
import { DEATH_CAUSES, diseaseHatched, diseaseHex, foodSpecies, hasOwnColour, markAttrs, markPath, OPERATOR_FOOD_HEX, OTHER_HEX, speciesHex, VIZ } from '../palette';
import { distanceBetween, fromStartText } from '../mapapi';
import { store } from '../state';
import { DeathAgeFigure, generationCounts, LIFE, PyramidFigure } from './lifestats';

/** С какого возраста агент пожилой (life_stages в /v1/world). */
let ELDER_YEARS = 45;

/** Стандартная единица еды: столько голода снимает одна. */
const STD_RELIEF = 25000;
/** Не чаще: на «Макс» дни мира кончаются много раз в секунду. */
const FETCH_GAP_MS = 1000;
/** Роды (/v1/lineages) для поколений — не чаще, мс. */
const LINEAGE_GAP_MS = 8000;
/** Поколения на графике: 0…5, шестое и дальше — вместе с пятым. */
const GEN_SHOWN = LIFE.generations.length - 1;

type RangeKey = '30' | '90' | '365' | '730' | 'all';
const RANGES: Array<{ key: RangeKey; label: string; days: number | null }> = [
  { key: '30', label: '30 дней', days: 30 },
  { key: '90', label: '90 дней', days: 90 },
  { key: '365', label: 'Год', days: 365 },
  { key: '730', label: '2 года', days: 730 },
  { key: 'all', label: 'Всё время', days: null },
];

/** Полоса стопки; parts — виды, сложенные в одну полосу «другие». */
interface StackSeries {
  name: string;
  short: string;
  colour: string;
  value: (i: number) => number;
  parts?: Array<{ name: string; value: (i: number) => number }>;
}

/** Сводка в памяти страницы: столбцы по дням, без пропусков, по возрастанию дня. */
class Columns {
  day: number[] = [];
  dateText: string[] = [];
  alive: number[] = [];
  deaths: Record<DeathCause, number[]> = {
    starvation: [],
    dehydration: [],
    exhaustion: [],
    hypothermia: [],
    heatstroke: [],
    illness: [],
    old_age: [],
    injury: [],
    childbirth: [],
  };
  critical: number[] = [];
  /** food[s][i] — единиц вида с номером s. */
  food: number[][] = [];
  foodOperator: number[] = [];
  eaten: number[][] = [];
  eatenOperator: number[] = [];
  water: number[] = [];
  frozen: number[] = [];
  /** Вода и еда вокруг группы в долях от наибольшего, ‰: не скачут, когда окно учёта сдвигается. */
  waterShare: number[] = [];
  foodShare: number[] = [];
  /** Сколько участков окна учёта бывает под водой в самый влажный день. */
  basinCells: number[] = [];
  /** Где стоит окно учёта (его левый верхний квадрат) и сколько квадратов местности открыто. */
  area: Array<[number, number]> = [];
  discovered: number[] = [];
  snowCover: boolean[] = [];
  tMin: number[] = [];
  tMean: number[] = [];
  tMax: number[] = [];
  rain: number[] = [];
  weather: string[] = [];
  /** sick[d][i] — болеют болезнью с номером d; так же incubating, infections, recoveries. */
  sick: number[][] = [];
  incubating: number[][] = [];
  infections: number[][] = [];
  recoveries: number[][] = [];
  sickAgents: number[] = [];
  injured: number[] = [];
  injuries: number[] = [];
  /** Возраст живых, дни. */
  ageMean: number[] = [];
  ageMin: number[] = [];
  ageMax: number[] = [];
  elders: number[] = [];
  // ---- жизненный цикл ----
  births: number[] = [];
  birthsF: number[] = [];
  birthsM: number[] = [];
  twins: number[] = [];
  miscarriages: number[] = [];
  maternalDeaths: number[] = [];
  pregnant: number[] = [];
  nursing: number[] = [];
  /** pyrF[полоса][i] — женщин в пятилетней полосе возраста. */
  pyrF: number[][] = [];
  pyrM: number[][] = [];
  maxGen: number[] = [];
  /** Смерти дня по причине и полосе возраста. */
  deathAges: Array<Array<{ cause: DeathCause; band: number; count: number }>> = [];
  /** Подписи полос пирамиды и возраста смерти (с сервера). */
  pyramidBands: string[] = [];
  deathBands: string[] = [];

  get length(): number {
    return this.day.length;
  }

  get first(): number | null {
    return this.day[0] ?? null;
  }

  get last(): number | null {
    return this.day[this.day.length - 1] ?? null;
  }

  /** Добавляет дни ответа: новые в конец, старые в начало; повторы пропускает. */
  merge(s: Stats, speciesCount: number, diseaseCount: number): void {
    const days = Array.isArray(s.day) ? s.day : [];
    if (days.length === 0) return;
    const pick = (k: number): boolean => {
      const d = days[k] ?? -1;
      const last = this.last;
      const first = this.first;
      return last === null || first === null || d > last || d < first;
    };
    const idx: number[] = [];
    for (let k = 0; k < days.length; k++) if (pick(k)) idx.push(k);
    if (idx.length === 0) return;
    const prepend = this.first !== null && (days[idx[0] ?? 0] ?? 0) < this.first;
    const add = <T>(arr: T[], src: T[] | undefined, fallback: T): void => {
      const vals = idx.map((k) => src?.[k] ?? fallback);
      if (prepend) arr.unshift(...vals);
      else arr.push(...vals);
    };
    add(this.day, days, 0);
    add(this.dateText, s.date_text, '');
    add(this.alive, s.alive, 0);
    for (const c of DEATH_CAUSES) add(this.deaths[c.id], s.deaths?.[c.id], 0);
    add(this.critical, s.critical, 0);
    for (let sp = 0; sp < speciesCount; sp++) {
      const food = (this.food[sp] ??= []);
      const eaten = (this.eaten[sp] ??= []);
      add(food, s.food?.[sp], 0);
      add(eaten, s.eaten?.[sp], 0);
    }
    add(this.foodOperator, s.food_operator, 0);
    add(this.eatenOperator, s.eaten_operator, 0);
    add(this.water, s.water_cells, 0);
    add(this.frozen, s.frozen_cells, 0);
    add(this.waterShare, s.water_share, 0);
    add(this.foodShare, s.food_share, 0);
    add(this.basinCells, s.basin_cells, 0);
    add<[number, number]>(this.area, s.area, [0, 0]);
    add(this.discovered, s.discovered_chunks, 0);
    add(this.snowCover, s.snow_cover, false);
    add(this.tMin, s.temp_min, 0);
    add(this.tMean, s.temp_mean, 0);
    add(this.tMax, s.temp_max, 0);
    add(this.rain, s.rain_mm, 0);
    add(this.weather, s.weather as string[] | undefined, '');
    for (let d = 0; d < diseaseCount; d++) {
      add((this.sick[d] ??= []), s.sick?.[d], 0);
      add((this.incubating[d] ??= []), s.incubating?.[d], 0);
      add((this.infections[d] ??= []), s.infections?.[d], 0);
      add((this.recoveries[d] ??= []), s.recoveries?.[d], 0);
    }
    add(this.sickAgents, s.sick_agents, 0);
    add(this.injured, s.injured, 0);
    add(this.injuries, s.injuries, 0);
    add(this.ageMean, s.age_days?.mean, 0);
    add(this.ageMin, s.age_days?.min, 0);
    add(this.ageMax, s.age_days?.max, 0);
    add(this.elders, s.elders, 0);
    add(this.births, s.births, 0);
    add(this.birthsF, s.births_female, 0);
    add(this.birthsM, s.births_male, 0);
    add(this.twins, s.twin_births, 0);
    add(this.miscarriages, s.miscarriages, 0);
    add(this.maternalDeaths, s.maternal_deaths, 0);
    add(this.pregnant, s.pregnant, 0);
    add(this.nursing, s.nursing_mothers, 0);
    if (Array.isArray(s.pyramid_bands) && s.pyramid_bands.length > 0) this.pyramidBands = s.pyramid_bands;
    if (Array.isArray(s.death_bands) && s.death_bands.length > 0) this.deathBands = s.death_bands;
    for (let b = 0; b < this.pyramidBands.length; b++) {
      add((this.pyrF[b] ??= []), s.pyramid_female?.[b], 0);
      add((this.pyrM[b] ??= []), s.pyramid_male?.[b], 0);
    }
    add(this.maxGen, s.max_generation, 0);
    add(this.deathAges, s.death_ages, []);
  }
}

export class StatsPanel {
  private readonly root: HTMLElement;
  private readonly world: WorldInfo;
  private readonly cal: WorldCalendar;
  private readonly bus = new HoverBus();
  private readonly cols = new Columns();
  private readonly species: Plant[];
  private readonly food: Plant[];
  private readonly speciesCount: number;
  private readonly diseases: Disease[];
  private readonly diseaseCount: number;
  private readonly deaths: DeathsByCause;
  private readonly status: HTMLElement;
  private readonly tiles: HTMLElement;
  private readonly chartsBox: HTMLElement;
  private readonly empty: HTMLElement;
  private readonly rangeBtns = new Map<RangeKey, HTMLButtonElement>();
  private readonly charts: TimeChart[] = [];
  private readonly pyramid: PyramidFigure;
  private readonly deathAge: DeathAgeFigure;
  /** Все, кто жил (если их не больше 300), для поколений; null — не загружено или мир больше. */
  private people: TreePerson[] | null = null;
  private peopleTotal = 0;
  private peopleComplete = true;
  private peopleKey = '';
  private peopleAt = -Infinity;
  private peopleBusy = false;
  /** gens[поколение][i] — живых этого поколения в конце дня i; пересчёт по gensKey. */
  private gens: number[][] = [];
  private gensKey = '';
  private range: RangeKey = '365';
  /** Первый и последний день всей сводки мира (с сервера). */
  private worldFirst: number | null = null;
  private worldLast: number | null = null;
  private busy = false;
  private fetchAt = 0;
  private timer: number | null = null;
  private loadedOnce = false;
  private error: string | null = null;
  /** Сводку нужно перерисовать, когда вкладку покажут. */
  private stale = true;

  constructor(root: HTMLElement, world: WorldInfo, cal: WorldCalendar) {
    this.root = root;
    this.world = world;
    this.cal = cal;
    this.species = [...(world.plants ?? [])].sort((a, b) => a.index - b.index);
    this.speciesCount = this.species.reduce((m, p) => Math.max(m, p.index + 1), 0);
    this.food = foodSpecies(this.species);
    this.diseases = [...(world.diseases ?? [])].sort((a, b) => a.index - b.index);
    ELDER_YEARS = world.life_stages?.find((st) => st.id === 'elder')?.from_years ?? ELDER_YEARS;
    this.diseaseCount = this.diseases.reduce((m, d) => Math.max(m, d.index + 1), 0);
    this.deaths = new DeathsByCause(this.cols);
    this.pyramid = new PyramidFigure(this.bus);
    this.deathAge = new DeathAgeFigure();
    const filters = el('div', { class: 'seg stats-range', attrs: { role: 'group', 'aria-label': 'Период' } });
    for (const r of RANGES) {
      const b = button(r.label, () => this.setRange(r.key), 'seg-btn');
      this.rangeBtns.set(r.key, b);
      filters.append(b);
    }
    this.status = el('div', { class: 'stats-status' });
    this.tiles = el('div', { class: 'tiles' });
    this.chartsBox = el('div', { class: 'charts' });
    this.empty = el('div', { class: 'empty-hint', text: 'Загружаю сводку…' });
    root.append(el('div', { class: 'stats-bar' }, el('span', { class: 'tools-title', text: 'Период:' }), filters), this.status, this.tiles, this.empty, this.chartsBox);
    this.buildCharts();
    this.setRange(this.range);
    store.on('frame', (f) => this.onFrame(f));
    store.on('tab', (t) => {
      if (t === 'stats') this.onShow();
    });
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible' && store.tab === 'stats') this.onShow();
    });
  }

  private get visible(): boolean {
    return store.tab === 'stats' && document.visibilityState === 'visible';
  }

  private onShow(): void {
    if (!this.loadedOnce) void this.fetch();
    else this.maybeFetchNew();
    if (this.stale) this.renderAll();
  }

  private onFrame(f: Frame): void {
    if (this.visible) this.renderTiles(f);
    this.maybeFetchNew();
  }

  /** Вчерашний день уже в сводке сервера: дозапросить новые дни. */
  private maybeFetchNew(): void {
    const f = store.frame;
    if (!f?.date || !this.loadedOnce) return;
    const finished = f.date.calendar_day - 1;
    // Пока нет ни одного дня, «последним» считаем канун первого: до конца первого дня спрашивать нечего.
    const last = this.cols.last ?? this.worldLast ?? this.world.calendar.start.calendar_day - 1;
    if (finished <= last) return;
    if (!this.visible) {
      this.stale = true;
      return;
    }
    const wait = this.fetchAt + FETCH_GAP_MS - performance.now();
    if (wait > 0) {
      if (this.timer === null) {
        this.timer = window.setTimeout(() => {
          this.timer = null;
          this.maybeFetchNew();
        }, wait);
      }
      return;
    }
    void this.fetch();
  }

  /** Новые дни после последнего загруженного (или последние 730 при первой загрузке). */
  private async fetch(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.fetchAt = performance.now();
    this.root.classList.add('loading');
    try {
      // Пока сервер отдаёт полные страницы, просим дальше: вкладка могла долго быть в фоне.
      for (let page = 0; page < 20; page++) {
        const last = this.cols.last;
        const s = await api.stats(last === null ? {} : { from_day: last + 1 });
        this.worldFirst = s.first_day;
        this.worldLast = s.last_day;
        this.cols.merge(s, this.speciesCount, this.diseaseCount);
        this.loadedOnce = true;
        if (s.to_day === null || s.last_day === null || s.to_day >= s.last_day) break;
      }
      if (this.range === 'all') await this.fetchOlder();
      void this.fetchPeople();
      this.error = null;
    } catch (e) {
      if (!(e instanceof DOMException)) this.error = e instanceof ApiError ? e.message : 'Не удалось загрузить сводку.';
    } finally {
      this.busy = false;
      this.root.classList.remove('loading');
    }
    if (this.visible) this.renderAll();
    else this.stale = true;
  }

  /** Для «Всё время»: дни раньше загруженных, страницами по 730. */
  private async fetchOlder(): Promise<void> {
    for (let page = 0; page < 50; page++) {
      const first = this.cols.first;
      if (first === null || this.worldFirst === null || first <= this.worldFirst) return;
      const s = await api.stats({ to_day: first - 1 });
      this.cols.merge(s, this.speciesCount, this.diseaseCount);
      if (s.from_day === null) return;
    }
  }

  private setRange(key: RangeKey): void {
    this.range = key;
    for (const [k, b] of this.rangeBtns) {
      b.classList.toggle('active', k === key);
      b.setAttribute('aria-pressed', String(k === key));
    }
    const first = this.cols.first;
    if (key === 'all' && first !== null && this.worldFirst !== null && first > this.worldFirst && !this.busy) {
      this.busy = true;
      this.root.classList.add('loading');
      void this.fetchOlder()
        .catch(() => undefined)
        .finally(() => {
          this.busy = false;
          this.root.classList.remove('loading');
          this.renderAll();
        });
    }
    this.renderAll();
  }

  /** Индексы дней выбранного периода. */
  private window(): [number, number] {
    const n = this.cols.length;
    if (n === 0) return [0, -1];
    const r = RANGES.find((x) => x.key === this.range);
    const days = r?.days ?? null;
    if (days === null) return [0, n - 1];
    const lastDay = this.cols.last ?? 0;
    let i0 = n - 1;
    while (i0 > 0 && (this.cols.day[i0 - 1] ?? 0) > lastDay - days) i0--;
    return [i0, n - 1];
  }

  private renderAll(): void {
    if (!this.visible) {
      this.stale = true;
      return;
    }
    this.stale = false;
    const n = this.cols.length;
    if (store.frame) this.renderTiles(store.frame);
    if (n === 0) {
      this.chartsBox.hidden = true;
      this.empty.hidden = false;
      setText(
        this.empty,
        this.error ?? (this.loadedOnce ? 'Сводка появится, когда кончится первый день мира (в 23:59 по времени мира).' : 'Загружаю сводку…'),
      );
      setText(this.status, '');
      return;
    }
    this.empty.hidden = true;
    this.chartsBox.hidden = false;
    const [i0, i1] = this.window();
    const shown = i1 - i0 + 1;
    const from = this.cols.dateText[i0] ?? '';
    const to = this.cols.dateText[i1] ?? '';
    const err = this.error ? ` Не удалось обновить: ${this.error}` : '';
    setText(this.status, `${count(shown, ['день', 'дня', 'дней'])}: с ${from} по ${to}. Сводка за день появляется в его конце.${err}`);
    const days: Days = { day: this.cols.day, dateText: this.cols.dateText };
    if (this.bus.index !== null && (this.bus.index < i0 || this.bus.index > i1)) this.bus.set(null, null);
    this.updateGens();
    for (const c of this.charts) c.setData(days, i0, i1);
    this.deaths.render(i0, i1);
    this.pyramid.setData(this.cols, i0, i1);
    this.deathAge.setData(this.cols, i0, i1);
  }

  /** Все, кто жил: по ним — сколько живых в каждом поколении. Не чаще LINEAGE_GAP_MS и только если кто-то родился или умер. */
  private async fetchPeople(): Promise<void> {
    const f = store.frame;
    const key = f ? `${f.alive}|${f.dead}` : '';
    if (this.peopleBusy || (key === this.peopleKey && this.people !== null) || performance.now() - this.peopleAt < LINEAGE_GAP_MS) return;
    this.peopleBusy = true;
    this.peopleAt = performance.now();
    try {
      const l = await api.lineages();
      this.peopleKey = key;
      this.peopleTotal = l.total;
      this.peopleComplete = l.complete;
      this.people = l.complete ? l.people : null;
      this.gensKey = '';
      if (this.visible) this.renderAll();
      else this.stale = true;
    } catch {
      // попробуем при следующей сводке
    } finally {
      this.peopleBusy = false;
    }
  }

  private updateGens(): void {
    const c = this.cols;
    const key = `${c.length}|${c.first ?? ''}|${this.peopleAt}|${this.people?.length ?? -1}`;
    if (key === this.gensKey) return;
    this.gensKey = key;
    const people = this.people;
    if (!people) {
      this.gens = [];
      return;
    }
    const cal = this.world.calendar;
    const tpd = this.world.ticks_per_day || 1440;
    const tph = this.world.ticks_per_hour || 60;
    const offset = cal.start.calendar_day * tpd + cal.start.hour * tph;
    this.gens = generationCounts(people, c.day, (d) => (d + 1) * tpd - 1 - offset, GEN_SHOWN);
  }

  // ---- плитки ----

  private renderTiles(f: Frame): void {
    const c = this.cols;
    const last = c.length - 1;
    // Значения — за выбранный период: те же дни, что на графиках.
    const [i0, i1] = this.window();
    clear(this.tiles);
    const sum = (arr: number[]): number => {
      let n = 0;
      for (let i = i0; i <= i1; i++) n += arr[i] ?? 0;
      return n;
    };
    const causes = DEATH_CAUSES.map((d) => ({ d, n: sum(c.deaths[d.id]) }))
      .filter((x) => x.n > 0)
      .sort((a, b) => b.n - a.n);
    const died = causes.reduce((a, x) => a + x.n, 0);
    const top = causes[0];
    // «Умерли» и «Родились» — одинаково: крупно за выбранный период, мелко — за всё время.
    const deathNote =
      f.dead === 0
        ? 'смертей не было'
        : last < 0
          ? 'причины — в «Событиях»'
          : [top ? `за период чаще всего ${top.d.from}` : '', `за всё время ${formatInt(f.dead)}`].filter((x) => x).join('; ');
    this.tiles.append(tile('Живы', formatInt(f.alive), last >= 0 ? `на ${this.cal.shortText(c.day[i0] ?? 0)}: ${formatInt(c.alive[i0] ?? 0)}` : ''));
    this.tiles.append(tile(last >= 0 ? 'Умерли за период' : 'Умерли', formatInt(last >= 0 ? died : f.dead), deathNote));
    // Болеют и ранены — сейчас, по кадру; заражения — за период.
    let sickNow = 0;
    let hurtNow = 0;
    for (const a of f.agents) {
      if ((a.marks ?? 0) & MARK_SICK) sickNow++;
      if ((a.marks ?? 0) & MARK_INJURED) hurtNow++;
    }
    let caught = 0;
    for (const d of this.diseases) caught += sum(c.infections[d.index] ?? []);
    const sickNote = [hurtNow > 0 ? `ранены ${formatInt(hurtNow)}` : 'ран нет', last >= 0 ? `заражений за период ${formatInt(caught)}` : ''].filter((x) => x).join(', ');
    this.tiles.append(tile('Болеют', formatInt(sickNow), sickNote));
    // Рождения — за период; беременные — сейчас, по кадру (видит только наблюдатель).
    if (last >= 0) {
      const born = sum(c.births);
      const girls = sum(c.birthsF);
      const boys = sum(c.birthsM);
      const twins = sum(c.twins);
      // За всё время — по списку людей мира, если он загружен целиком.
      const ever = this.people ? this.people.filter((p) => p.mother !== null || p.father !== null).length : null;
      const bornNote = [
        born > 0 ? `девочек ${formatInt(girls)}, мальчиков ${formatInt(boys)}${twins > 0 ? `, ${count(twins, ['двойня', 'двойни', 'двоен'])}` : ''}` : '',
        ever !== null ? `за всё время ${formatInt(ever)}` : '',
      ]
        .filter((x) => x)
        .join('; ');
      this.tiles.append(tile('Родились за период', formatInt(born), bornNote));
    }
    const pregnantNow = f.agents.filter((a) => a.pregnant).length;
    const nursingNote = last >= 0 ? `кормят грудью ${formatInt(c.nursing[last] ?? 0)}` : '';
    this.tiles.append(tile('Беременны', formatInt(pregnantNow), [nursingNote, `младшее поколение ${formatInt(last >= 0 ? (c.maxGen[last] ?? 0) : 0)}`].filter((x) => x).join(', ')));
    if (last >= 0) {
      const total = this.food.reduce((a, p) => a + this.std(p, c.food[p.index]?.[last] ?? 0), 0) + (c.foodOperator[last] ?? 0);
      this.tiles.append(
        tile('Еда вокруг группы', formatCompact(Math.round(total)), `ед. в конце дня ${this.cal.shortText(c.day[last] ?? 0)}; ${formatInt(Math.round((c.foodShare[last] ?? 0) / 10))} % от самого богатого дня`),
      );
      const water = c.water[last] ?? 0;
      const frozen = c.frozen[last] ?? 0;
      const cells = plural(water, ['участок', 'участка', 'участков']);
      const full = `${formatInt(Math.round((c.waterShare[last] ?? 0) / 10))} % от полной воды вокруг группы`;
      this.tiles.append(tile('Вода', formatInt(water), frozen > 0 ? `${cells}, подо льдом ${formatInt(frozen)}; ${full}` : `${cells} с водой; ${full}`));
      // Учёт еды и воды идёт в окне 2 × 2 квадрата вокруг группы; оно переезжает вместе с ней.
      const [ax, ay] = c.area[last] ?? [0, 0];
      const start = this.world.map.start;
      const side = this.world.map.chunk;
      const km = (side * this.world.map.cell_m) / 1000;
      const open = c.discovered[last] ?? 0;
      this.tiles.append(
        tile(
          'Окно учёта',
          distanceBetween((ax + 1) * side, (ay + 1) * side, start.x, start.y),
          `от старта: ${fromStartText((ax + 1) * side, (ay + 1) * side, start)}. Группа побывала в ${count(open, ['квадрате', 'квадратах', 'квадратах'])} местности по ${formatDecimal(km, 1)} × ${formatDecimal(km, 1)} км`,
        ),
      );
    }
  }

  private std(p: Plant, units: number): number {
    return (units * p.hunger_relief) / STD_RELIEF;
  }

  // ---- графики ----

  private buildCharts(): void {
    const c = this.cols;
    // Виды без своего цвета (грибы, ядовитые ягоды, виды модов) — одна серая полоса «другие»;
    // подсказка и таблица называют каждый вид отдельно.
    const own = this.food.filter(hasOwnColour);
    const rest = this.food.filter((p) => !hasOwnColour(p));
    const restName = rest.length === 1 ? (rest[0]?.name ?? '') : `другие: ${rest.map((p) => p.name).join(', ')}`;
    const bySpecies = (pick: (p: Plant) => number[] | undefined, operator: number[]): StackSeries[] => {
      const out: StackSeries[] = own.map((p) => ({ name: p.name, short: p.name, colour: speciesHex(p.id), value: (i: number) => this.std(p, pick(p)?.[i] ?? 0) }));
      if (rest.length > 0) {
        const parts = rest.map((p) => ({ name: p.name, value: (i: number) => this.std(p, pick(p)?.[i] ?? 0) }));
        out.push({
          name: restName,
          short: rest.length === 1 ? restName : 'другие виды',
          colour: OTHER_HEX,
          value: (i: number) => parts.reduce((a, q) => a + q.value(i), 0),
          parts,
        });
      }
      out.push({ name: 'еда оператора', short: 'еда оператора', colour: OPERATOR_FOOD_HEX, value: (i: number) => operator[i] ?? 0 });
      return out;
    };
    const foodSeries = bySpecies((p) => c.food[p.index], c.foodOperator);
    const eatenSeries = bySpecies((p) => c.eaten[p.index], c.eatenOperator);
    // Легенда — сверху вниз, как полосы в стопке.
    const stackLegend = [...foodSeries].reverse().map((s) => ({ name: s.name, colour: s.colour, kind: 'area' as const }));
    const stackMax = (series: StackSeries[], i0: number, i1: number): number => {
      let m = 0;
      for (let i = i0; i <= i1; i++) m = Math.max(m, series.reduce((a, s) => a + s.value(i), 0));
      return m;
    };
    const stackTip = (series: StackSeries[], i: number): TipRow[] => {
      const rows: TipRow[] = [];
      const total = series.reduce((a, s) => a + s.value(i), 0);
      rows.push({ value: formatInt(Math.round(total)), label: 'всего, ед.' });
      for (const s of [...series].reverse()) {
        const v = s.value(i);
        if (v <= 0) continue;
        rows.push({ colour: s.colour, kind: 'area', value: formatInt(Math.round(v)), label: s.short });
        for (const q of s.parts ?? []) {
          const pv = q.value(i);
          if (pv > 0) rows.push({ value: formatInt(Math.round(pv)), label: `— ${q.name}` });
        }
      }
      return rows;
    };
    /** Колонки таблицы: сложенные виды — каждый своей колонкой. */
    const stackColumns = (series: StackSeries[]): Array<{ name: string; value: (i: number) => number }> =>
      [...series].reverse().flatMap((s) => (s.parts && s.parts.length > 1 ? s.parts : [{ name: s.short, value: s.value }]));

    const alive: ChartSpec = {
      title: 'Живые агенты',
      subtitle: 'в конце каждого дня; значки внизу — смерти по причинам',
      height: 120,
      strip: 34,
      stripLabel: 'смерти',
      legend: DEATH_CAUSES.map((d) => ({ name: d.name, colour: d.hex, kind: 'mark', shape: d.shape })),
      domain: (i0, i1) => {
        let m = 0;
        for (let i = i0; i <= i1; i++) m = Math.max(m, c.alive[i] ?? 0);
        return [0, niceMax(m, 5, tickCount(120))];
      },
      yFormat: (v) => formatInt(v),
      draw: (ctx) => {
        const v = (i: number): number => c.alive[i] ?? 0;
        const x0 = ctx.x(ctx.i0) - (ctx.i0 === ctx.i1 ? SINGLE_DAY_PX : 0);
        const wash = `${stepPath(ctx, v)}V${ctx.y(0).toFixed(1)}H${x0.toFixed(1)}Z`;
        ctx.plot.append(svg('path', { d: wash, fill: VIZ.ink, 'fill-opacity': 0.06, stroke: 'none' }));
        ctx.plot.append(svg('path', { d: stepPath(ctx, v), fill: 'none', stroke: VIZ.ink, 'stroke-width': 2, 'stroke-linejoin': 'round' }));
        const marks: Array<{ i: number; colour: string; shape: (typeof DEATH_CAUSES)[number]['shape']; stack: number }> = [];
        for (let i = ctx.i0; i <= ctx.i1; i++) {
          let stack = 0;
          for (const d of DEATH_CAUSES) {
            const n = c.deaths[d.id][i] ?? 0;
            for (let k = 0; k < n && stack < 3; k++) marks.push({ i, colour: d.hex, shape: d.shape, stack: stack++ });
          }
        }
        drawMarks(ctx, marks);
      },
      tooltip: (i) => {
        const alive = c.alive[i] ?? 0;
        const rows: TipRow[] = [{ colour: VIZ.ink, kind: 'line', value: formatInt(alive), label: plural(alive, ['живой', 'живых', 'живых']) }];
        for (const d of DEATH_CAUSES) {
          const n = c.deaths[d.id][i] ?? 0;
          if (n > 0) rows.push({ colour: d.hex, kind: 'mark', shape: d.shape, value: formatInt(n), label: `${plural(n, ['умер', 'умерли', 'умерли'])} ${d.from}` });
        }
        return rows;
      },
      table: {
        columns: ['Живых', 'Умерли'],
        row: (i) => {
          const died = DEATH_CAUSES.filter((d) => (c.deaths[d.id][i] ?? 0) > 0).map((d) => `${d.from}: ${formatInt(c.deaths[d.id][i] ?? 0)}`);
          return [formatInt(c.alive[i] ?? 0), died.length ? died.join(', ') : '—'];
        },
      },
    };

    // ---- население по поколениям ----
    const genAt = (g: number, i: number): number => this.gens[g]?.[i] ?? 0;
    const genName = (g: number): string => (g === 0 ? 'поколение 0 (без родителей в мире)' : g >= GEN_SHOWN ? `поколение ${GEN_SHOWN} и младше` : `поколение ${g}`);
    const genShort = (g: number): string => (g === 0 ? 'поколение 0' : g >= GEN_SHOWN ? `поколение ${GEN_SHOWN}+` : `поколение ${g}`);
    const gensShown = (): number[] => {
      const out: number[] = [];
      for (let g = 0; g < this.gens.length; g++) if ((this.gens[g] ?? []).some((v) => v > 0)) out.push(g);
      return out;
    };
    const generations: ChartSpec = {
      title: 'Население по поколениям',
      subtitle: 'сколько живых в конце дня, по поколениям: 0 — первые агенты мира и добавленные оператором, у ребёнка — на 1 больше, чем у старшего из родителей',
      height: 120,
      legend: LIFE.generations.map((colour, g) => ({ name: genName(g), colour, kind: 'area' as const })).reverse(),
      domain: (i0, i1) => {
        let m = 0;
        for (let i = i0; i <= i1; i++) m = Math.max(m, c.alive[i] ?? 0);
        return [0, niceMax(m, 5, tickCount(120))];
      },
      yFormat: (v) => formatInt(v),
      draw: (ctx) => {
        if (this.gens.length > 0) {
          drawStack(
            ctx,
            LIFE.generations.map((colour, g) => ({ colour, value: (i: number) => genAt(g, i) })),
            true,
            true,
          );
          return;
        }
        // Мир больше 300 человек (или роды ещё не загружены): только всего живых.
        ctx.plot.append(svg('path', { d: stepPath(ctx, (i) => c.alive[i] ?? 0), fill: 'none', stroke: LIFE.population, 'stroke-width': 2 }));
      },
      tooltip: (i) => {
        const alive = c.alive[i] ?? 0;
        const rows: TipRow[] = [{ value: formatInt(alive), label: plural(alive, ['живой', 'живых', 'живых']) }];
        if (this.gens.length === 0) {
          rows.push({ value: '', label: this.peopleComplete ? 'поколения загружаются…' : `в мире жило ${formatInt(this.peopleTotal)}: поколения не показаны` });
          rows.push({ value: formatInt(c.maxGen[i] ?? 0), label: 'младшее поколение среди живых' });
          return rows;
        }
        for (const g of gensShown().reverse()) {
          const v = genAt(g, i);
          if (v > 0) rows.push({ colour: LIFE.generations[g] ?? LIFE.population, kind: 'area', value: formatInt(v), label: genShort(g) });
        }
        return rows;
      },
      table: {
        columns: ['Живых', ...LIFE.generations.map((_, g) => genShort(g))],
        row: (i) => [formatInt(c.alive[i] ?? 0), ...LIFE.generations.map((_, g) => (this.gens.length > 0 ? formatInt(genAt(g, i)) : '—'))],
      },
    };

    // ---- рождения и смерти по месяцам ----
    const deathsOn = (i: number): number => DEATH_CAUSES.reduce((a, d) => a + (c.deaths[d.id][i] ?? 0), 0);
    /** Месяцы периода: индексы первого и последнего дня и суммы. */
    const months = (i0: number, i1: number): Array<{ a: number; b: number; births: number; deaths: number }> => {
      const out: Array<{ a: number; b: number; births: number; deaths: number }> = [];
      let cur: { a: number; b: number; births: number; deaths: number; key: number } | null = null;
      for (let i = i0; i <= i1; i++) {
        const d = this.cal.date(c.day[i] ?? 0);
        const key = d.year * 12 + d.month;
        if (!cur || cur.key !== key) {
          if (cur) out.push(cur);
          cur = { a: i, b: i, births: 0, deaths: 0, key };
        }
        cur.b = i;
        cur.births += c.births[i] ?? 0;
        cur.deaths += deathsOn(i);
      }
      if (cur) out.push(cur);
      return out;
    };
    const monthOf = (i: number): { a: number; b: number } => {
      const d = this.cal.date(c.day[i] ?? 0);
      let a = i;
      let b = i;
      while (a > 0 && sameMonth(this.cal.date(c.day[a - 1] ?? 0), d)) a--;
      while (b < c.length - 1 && sameMonth(this.cal.date(c.day[b + 1] ?? 0), d)) b++;
      return { a, b };
    };
    const sumOf = (arr: number[], a: number, b: number): number => {
      let n = 0;
      for (let i = a; i <= b; i++) n += arr[i] ?? 0;
      return n;
    };
    const monthName = (i: number): string => {
      const d = this.cal.date(c.day[i] ?? 0);
      const name = this.world.calendar.months[d.month - 1]?.name ?? '';
      return `${name.charAt(0).toUpperCase()}${name.slice(1)}, ${d.year}-й год`;
    };
    const perMonth: ChartSpec = {
      title: 'Рождения и смерти по месяцам',
      subtitle: 'вверх — родились за месяц, вниз — умерли; у первого и последнего месяца периода — только его дни',
      height: 110,
      legend: [
        { name: 'родились', colour: LIFE.births, kind: 'area' },
        { name: 'умерли', colour: LIFE.deaths, kind: 'area' },
      ],
      domain: (i0, i1) => {
        let b = 0;
        let d = 0;
        for (const m of months(i0, i1)) {
          b = Math.max(b, m.births);
          d = Math.max(d, m.deaths);
        }
        // Верх — сам шаг делений (1, 2, 5 × 10^k): тогда подписаны и верх, и низ.
        const top = niceMax(Math.max(b, d), 2, 1);
        return [-top, top];
      },
      yFormat: (v) => formatInt(Math.abs(v)),
      draw: (ctx) => {
        const span = ctx.i1 > ctx.i0 ? (ctx.x(ctx.i1) - ctx.x(ctx.i0)) / Math.max(1, (c.day[ctx.i1] ?? 0) - (c.day[ctx.i0] ?? 0)) : SINGLE_DAY_PX * 2;
        const y0 = ctx.y(0);
        for (const m of months(ctx.i0, ctx.i1)) {
          const xa = ctx.x(m.a) - span / 2;
          const xb = ctx.x(m.b) + span / 2;
          const w = Math.max(2, Math.min(28, (xb - xa) * 0.72));
          const x = (xa + xb) / 2 - w / 2;
          if (m.births > 0) ctx.plot.append(svg('path', { d: columnPath(x, w, y0 - 1, ctx.y(m.births), true), fill: LIFE.births }));
          if (m.deaths > 0) ctx.plot.append(svg('path', { d: columnPath(x, w, y0 + 1, ctx.y(-m.deaths), false), fill: LIFE.deaths }));
        }
      },
      tipTitle: (i) => monthName(i),
      tooltip: (i) => {
        const { a, b } = monthOf(i);
        const births = sumOf(c.births, a, b);
        const girls = sumOf(c.birthsF, a, b);
        const boys = sumOf(c.birthsM, a, b);
        const twins = sumOf(c.twins, a, b);
        let deaths = 0;
        for (let k = a; k <= b; k++) deaths += deathsOn(k);
        const rows: TipRow[] = [
          births > 0
            ? { colour: LIFE.births, kind: 'area', value: formatInt(births), label: `${plural(births, ['родился', 'родились', 'родились'])}: девочек ${formatInt(girls)}, мальчиков ${formatInt(boys)}` }
            : { colour: LIFE.births, kind: 'area', value: '', label: 'рождений не было' },
        ];
        if (twins > 0) rows.push({ value: formatInt(twins), label: plural(twins, ['двойня', 'двойни', 'двоен']) });
        rows.push({ colour: LIFE.deaths, kind: 'area', value: deaths > 0 ? formatInt(deaths) : '', label: deaths > 0 ? plural(deaths, ['умер', 'умерли', 'умерли']) : 'смертей не было' });
        const maternal = sumOf(c.maternalDeaths, a, b);
        if (maternal > 0) rows.push({ value: formatInt(maternal), label: plural(maternal, ['мать умерла при родах', 'матери умерли при родах', 'матерей умерли при родах']) });
        const lost = sumOf(c.miscarriages, a, b);
        if (lost > 0) rows.push({ value: formatInt(lost), label: plural(lost, ['беременность прервалась', 'беременности прервались', 'беременностей прервались']) });
        return rows;
      },
      table: {
        labelTitle: 'Месяц',
        columns: ['Родились', 'Девочек', 'Мальчиков', 'Двоен', 'Умерли', 'Умерли при родах', 'Выкидышей'],
        rows: (i0, i1) => months(i0, i1).map((m) => m.b),
        label: (i) => monthName(i),
        row: (i) => {
          const { a, b } = monthOf(i);
          let deaths = 0;
          for (let k = a; k <= b; k++) deaths += deathsOn(k);
          return [sumOf(c.births, a, b), sumOf(c.birthsF, a, b), sumOf(c.birthsM, a, b), sumOf(c.twins, a, b), deaths, sumOf(c.maternalDeaths, a, b), sumOf(c.miscarriages, a, b)].map(formatInt);
        },
      },
    };

    // ---- болезни и раны ----
    const dz = this.diseases;
    const sickSeries = dz.map((d) => ({ colour: diseaseHex(d.id), hatch: diseaseHatched(d.id), value: (i: number) => c.sick[d.index]?.[i] ?? 0 }));
    const sickTotal = (i: number): number => dz.reduce((a, d) => a + (c.sick[d.index]?.[i] ?? 0), 0);
    const caughtOn = (i: number): number => dz.reduce((a, d) => a + (c.infections[d.index]?.[i] ?? 0), 0);
    const health: ChartSpec = {
      title: 'Болезни',
      subtitle: 'сколько агентов болеют в конце дня, по болезням; пунктир — с открытой раной; столбики внизу — новые заражения за день',
      height: 110,
      strip: 26,
      stripLabel: 'новые',
      legend: [
        ...[...dz].reverse().map((d) => ({ name: d.name, colour: diseaseHex(d.id), kind: 'area' as const, hatch: diseaseHatched(d.id) })),
        { name: 'с открытой раной', colour: VIZ.ink, kind: 'line', dash: true },
      ],
      domain: (i0, i1) => {
        let m = 0;
        for (let i = i0; i <= i1; i++) m = Math.max(m, sickTotal(i), c.injured[i] ?? 0);
        return [0, niceMax(m, 3, tickCount(110))];
      },
      yFormat: (v) => formatInt(v),
      draw: (ctx) => {
        drawStack(ctx, sickSeries, true);
        // Пунктир только там, где раны были, а не вдоль нуля всё время.
        const hurt = (i: number): number => c.injured[i] ?? 0;
        const wounds = stepEdge(ctx, hurt, hurt);
        if (wounds) ctx.plot.append(svg('path', { d: wounds, fill: 'none', stroke: VIZ.ink, 'stroke-width': 1.5, 'stroke-dasharray': '4 3' }));
        // Новые заражения: столбик на день, по болезням снизу вверх.
        const strip = ctx.strip;
        if (!strip) return;
        let most = 1;
        for (let i = ctx.i0; i <= ctx.i1; i++) most = Math.max(most, caughtOn(i));
        const n = ctx.i1 - ctx.i0 + 1;
        const w = Math.max(1, Math.min(6, (ctx.width / Math.max(1, n)) * 0.7));
        const room = ctx.stripHeight - 4;
        let gaps: string | null = null;
        for (let i = ctx.i0; i <= ctx.i1; i++) {
          const total = caughtOn(i);
          if (total <= 0) continue;
          const full = Math.max(2, (total / most) * room);
          let y = ctx.stripTop + ctx.stripHeight;
          for (const d of dz) {
            const k = c.infections[d.index]?.[i] ?? 0;
            if (k <= 0) continue;
            const h = (k / total) * full;
            y -= h;
            const bar = { x: ctx.x(i) - w / 2, y, width: w, height: h };
            strip.append(svg('rect', { ...bar, fill: diseaseHex(d.id) }));
            if (diseaseHatched(d.id)) strip.append(svg('rect', { ...bar, fill: (gaps ??= hatchFill(ctx, '', true)) }));
          }
        }
      },
      tooltip: (i) => {
        const ill = c.sickAgents[i] ?? 0;
        const rows: TipRow[] = [
          { value: formatInt(ill), label: ill === 0 ? 'никто не болеет' : plural(ill, ['агент болеет', 'агента болеют', 'агентов болеют']) },
        ];
        let incubating = 0;
        for (const d of [...dz].reverse()) {
          const sick = c.sick[d.index]?.[i] ?? 0;
          const caught = c.infections[d.index]?.[i] ?? 0;
          const cured = c.recoveries[d.index]?.[i] ?? 0;
          incubating += c.incubating[d.index]?.[i] ?? 0;
          if (sick === 0 && caught === 0 && cured === 0) continue;
          const more = [caught > 0 ? `новых ${formatInt(caught)}` : '', cured > 0 ? `выздоровели ${formatInt(cured)}` : ''].filter((x) => x);
          rows.push({ colour: diseaseHex(d.id), kind: 'area', value: formatInt(sick), label: more.length ? `${d.name}, ${more.join(', ')}` : d.name });
        }
        if (incubating > 0) rows.push({ value: formatInt(incubating), label: 'заражены, признаков ещё нет' });
        const hurt = c.injured[i] ?? 0;
        const fresh = c.injuries[i] ?? 0;
        if (hurt > 0 || fresh > 0) {
          rows.push({ colour: VIZ.ink, kind: 'line', dash: true, value: formatInt(hurt), label: fresh > 0 ? `с открытой раной, новых ран ${formatInt(fresh)}` : 'с открытой раной' });
        }
        return rows;
      },
      table: {
        columns: ['Болеют', ...dz.map((d) => d.name), 'Заразились', 'Выздоровели', 'С раной', 'Новых ран'],
        row: (i) => [
          formatInt(c.sickAgents[i] ?? 0),
          ...dz.map((d) => formatInt(c.sick[d.index]?.[i] ?? 0)),
          formatInt(caughtOn(i)),
          formatInt(dz.reduce((a, d) => a + (c.recoveries[d.index]?.[i] ?? 0), 0)),
          formatInt(c.injured[i] ?? 0),
          formatInt(c.injuries[i] ?? 0),
        ],
      },
    };

    // ---- возраст ----
    const dpy = this.cal.daysPerYear;
    const years = (days: number): number => days / dpy;
    const living = (i: number): boolean => (c.alive[i] ?? 0) > 0;
    const yearsText = (v: number): string => count(Math.floor(v), ['год', 'года', 'лет']);
    const age: ChartSpec = {
      title: 'Возраст',
      subtitle: `возраст живых в конце дня: полоса — от младшего до старшего, линия — средний; пунктир — ${ELDER_YEARS} лет, с них агент пожилой; внизу — сколько пожилых`,
      height: 100,
      strip: 22,
      stripLabel: 'пожил.',
      legend: [
        { name: 'от младшего до старшего', colour: VIZ.ink2, kind: 'band' },
        { name: 'средний', colour: VIZ.ink, kind: 'line' },
        { name: `пожилые (${ELDER_YEARS} лет и старше)`, colour: VIZ.ink2, kind: 'area' },
      ],
      domain: (i0, i1) => {
        let lo = Infinity;
        let hi = 0;
        for (let i = i0; i <= i1; i++) {
          if (!living(i)) continue;
          lo = Math.min(lo, years(c.ageMin[i] ?? 0));
          hi = Math.max(hi, years(c.ageMax[i] ?? 0));
        }
        if (!Number.isFinite(lo)) lo = 0;
        return [Math.max(0, Math.floor(lo / 10) * 10), Math.max(ELDER_YEARS + 5, Math.ceil(hi / 10) * 10)];
      },
      yFormat: (v) => formatInt(v),
      draw: (ctx) => {
        const y45 = Math.round(ctx.y(ELDER_YEARS)) + 0.5;
        ctx.plot.append(svg('line', { x1: ctx.left, x2: ctx.left + ctx.width, y1: y45, y2: y45, stroke: VIZ.muted, 'stroke-width': 1, 'stroke-dasharray': '3 3' }));
        // Дни без живых — разрыв.
        for (let a = ctx.i0; a <= ctx.i1; a++) {
          if (!living(a)) continue;
          let b = a;
          while (b + 1 <= ctx.i1 && living(b + 1)) b++;
          const run = { ...ctx, i0: a, i1: b };
          ctx.plot.append(
            svg('path', {
              d: bandPath(
                run,
                (i) => years(c.ageMin[i] ?? 0),
                (i) => years(c.ageMax[i] ?? 0),
              ),
              fill: VIZ.ink2,
              'fill-opacity': 0.2,
              stroke: 'none',
            }),
          );
          a = b;
        }
        ctx.plot.append(
          svg('path', { d: linePath(ctx, (i) => (living(i) ? years(c.ageMean[i] ?? 0) : null)), fill: 'none', stroke: VIZ.ink, 'stroke-width': 2, 'stroke-linejoin': 'round' }),
        );
        const strip = ctx.strip;
        if (!strip) return;
        let most = 0;
        for (let i = ctx.i0; i <= ctx.i1; i++) most = Math.max(most, c.elders[i] ?? 0);
        if (most === 0) return;
        const top = ctx.stripTop + 2;
        const h = ctx.stripHeight - 2;
        const sy = (v: number): number => top + h - (v / most) * h;
        const sub = { ...ctx, y: sy };
        const x0 = ctx.x(ctx.i0) - (ctx.i0 === ctx.i1 ? SINGLE_DAY_PX : 0);
        const x1 = ctx.x(ctx.i1) + (ctx.i0 === ctx.i1 ? SINGLE_DAY_PX : 0);
        const line = stepPath(sub, (i) => c.elders[i] ?? 0);
        strip.append(svg('path', { d: `${line}H${x1.toFixed(1)}V${(top + h).toFixed(1)}H${x0.toFixed(1)}Z`, fill: VIZ.ink2, 'fill-opacity': 0.25, stroke: 'none' }));
        strip.append(svg('path', { d: line, fill: 'none', stroke: VIZ.ink2, 'stroke-width': 1.5 }));
      },
      tooltip: (i) => {
        if (!living(i)) return [{ value: '—', label: 'живых нет' }];
        const elders = c.elders[i] ?? 0;
        return [
          { colour: VIZ.ink, kind: 'line', value: yearsText(years(c.ageMean[i] ?? 0)), label: 'в среднем' },
          { colour: VIZ.ink2, kind: 'area', value: `${formatInt(Math.floor(years(c.ageMin[i] ?? 0)))}–${yearsText(years(c.ageMax[i] ?? 0))}`, label: 'от младшего до старшего' },
          { value: formatInt(elders), label: plural(elders, ['пожилой', 'пожилых', 'пожилых']) },
        ];
      },
      table: {
        columns: ['Средний', 'Младший', 'Старший', 'Пожилых'],
        row: (i) =>
          living(i)
            ? [
                yearsText(years(c.ageMean[i] ?? 0)),
                yearsText(years(c.ageMin[i] ?? 0)),
                yearsText(years(c.ageMax[i] ?? 0)),
                formatInt(c.elders[i] ?? 0),
              ]
            : ['—', '—', '—', '—'],
      },
    };

    const food: ChartSpec = {
      title: 'Еда вокруг группы',
      subtitle: 'что можно съесть сейчас, по видам; одна единица снимает 2,5 % голода',
      height: 150,
      legend: stackLegend,
      domain: (i0, i1) => [0, niceMax(stackMax(foodSeries, i0, i1), 10, tickCount(150))],
      yFormat: (v) => formatCompact(v),
      draw: (ctx) => drawStack(ctx, foodSeries),
      tooltip: (i) => stackTip(foodSeries, i),
      table: {
        columns: stackColumns(foodSeries).map((s) => s.name),
        row: (i) => stackColumns(foodSeries).map((s) => formatInt(Math.round(s.value(i)))),
      },
    };

    const eaten: ChartSpec = {
      title: 'Съедено за день',
      subtitle: 'в тех же единицах и цветах, что «Еда вокруг группы»',
      height: 90,
      legend: stackLegend,
      domain: (i0, i1) => [0, niceMax(stackMax(eatenSeries, i0, i1), 5, tickCount(90))],
      yFormat: (v) => formatCompact(v),
      draw: (ctx) => drawStack(ctx, eatenSeries),
      tooltip: (i) => stackTip(eatenSeries, i),
      table: {
        columns: stackColumns(eatenSeries).map((s) => s.name),
        row: (i) => stackColumns(eatenSeries).map((s) => formatInt(Math.round(s.value(i)))),
      },
    };

    const tr = this.world.temperature;
    const comfortLow = tr?.comfort_low ?? 150;
    const comfortHigh = tr?.comfort_high ?? 280;
    const temp: ChartSpec = {
      title: 'Температура воздуха',
      subtitle: 'полоса — от самой низкой до самой высокой за день, линия — средняя; внизу — дождь и снег',
      height: 140,
      strip: 26,
      stripLabel: 'осадки',
      legend: [
        { name: 'от и до за день', colour: VIZ.ink2, kind: 'band' },
        { name: 'средняя', colour: VIZ.ink, kind: 'line' },
        { name: `удобно взрослому (${formatTemp(comfortLow)}…${formatTemp(comfortHigh)})`, colour: VIZ.comfort, kind: 'band' },
        { name: 'дождь', colour: VIZ.water, kind: 'area' },
        { name: 'снег', colour: '#dfe8f5', kind: 'area' },
      ],
      domain: (i0, i1) => {
        let lo = Infinity;
        let hi = -Infinity;
        for (let i = i0; i <= i1; i++) {
          lo = Math.min(lo, c.tMin[i] ?? 0);
          hi = Math.max(hi, c.tMax[i] ?? 0);
        }
        lo = Math.min(lo, comfortLow);
        hi = Math.max(hi, comfortHigh);
        return [Math.floor(lo / 50) * 50, Math.ceil(hi / 50) * 50];
      },
      yFormat: (v) => formatTemp(v).replace(' °C', '°'),
      draw: (ctx) => {
        const yl = ctx.y(comfortHigh);
        const yh = ctx.y(comfortLow);
        ctx.plot.append(svg('rect', { x: ctx.left, y: yl, width: ctx.width, height: Math.max(0, yh - yl), fill: VIZ.comfort, 'fill-opacity': 0.08 }));
        ctx.plot.append(
          svg('path', {
            d: bandPath(
              ctx,
              (i) => c.tMin[i] ?? 0,
              (i) => c.tMax[i] ?? 0,
            ),
            fill: VIZ.ink2,
            'fill-opacity': 0.2,
            stroke: 'none',
          }),
        );
        ctx.plot.append(svg('path', { d: linePath(ctx, (i) => c.tMean[i] ?? null), fill: 'none', stroke: VIZ.ink, 'stroke-width': 2, 'stroke-linejoin': 'round' }));
        // Осадки: столбики дождя, снежные дни — светлые.
        const strip = ctx.strip;
        if (!strip) return;
        let maxRain = 1;
        for (let i = ctx.i0; i <= ctx.i1; i++) maxRain = Math.max(maxRain, c.rain[i] ?? 0);
        const n = ctx.i1 - ctx.i0 + 1;
        const w = Math.max(1, Math.min(6, (ctx.width / Math.max(1, n)) * 0.7));
        for (let i = ctx.i0; i <= ctx.i1; i++) {
          const mm = c.rain[i] ?? 0;
          if (mm <= 0) continue;
          const snow = c.weather[i] === 'snow';
          const h = Math.max(2, (mm / maxRain) * (ctx.stripHeight - 4));
          strip.append(
            svg('rect', {
              x: ctx.x(i) - w / 2,
              y: ctx.stripTop + ctx.stripHeight - h,
              width: w,
              height: h,
              rx: Math.min(2, w / 2),
              fill: snow ? '#dfe8f5' : VIZ.water,
            }),
          );
        }
      },
      tooltip: (i) => {
        const rows: TipRow[] = [
          { colour: VIZ.ink, kind: 'line', value: formatTemp(c.tMean[i] ?? 0, 1), label: 'средняя' },
          { colour: VIZ.ink2, kind: 'area', value: `${formatTemp(c.tMin[i] ?? 0, 1)} … ${formatTemp(c.tMax[i] ?? 0, 1)}`, label: 'от и до' },
        ];
        const mm = c.rain[i] ?? 0;
        const w = this.weatherName(c.weather[i] ?? '');
        rows.push({ value: mm > 0 ? `${formatDecimal(mm, 1)} мм` : 'без осадков', label: w ? `погода: ${w}` : '' });
        if (c.snowCover[i]) rows.push({ value: 'снег', label: 'лежит на земле' });
        return rows;
      },
      table: {
        columns: ['Мин.', 'Средняя', 'Макс.', 'Осадки', 'Погода'],
        row: (i) => [
          formatTemp(c.tMin[i] ?? 0, 1),
          formatTemp(c.tMean[i] ?? 0, 1),
          formatTemp(c.tMax[i] ?? 0, 1),
          (c.rain[i] ?? 0) > 0 ? `${formatDecimal(c.rain[i] ?? 0, 1)} мм` : '—',
          this.weatherName(c.weather[i] ?? ''),
        ],
      },
    };

    const share = (i: number): number | null => {
      const a = c.alive[i] ?? 0;
      return a > 0 ? ((c.critical[i] ?? 0) / a) * 100 : null;
    };
    const critical: ChartSpec = {
      title: 'Агенты в беде',
      subtitle: 'доля живых, у кого в конце дня критическая потребность: голод, жажда, усталость, холод или жара',
      height: 90,
      domain: (i0, i1) => {
        let m = 0;
        for (let i = i0; i <= i1; i++) m = Math.max(m, share(i) ?? 0);
        return [0, Math.min(100, niceMax(m, 10, tickCount(90)))];
      },
      yFormat: (v) => `${formatInt(v)} %`,
      draw: (ctx) => {
        ctx.plot.append(svg('path', { d: bandPath(ctx, () => 0, (i) => share(i) ?? 0), fill: VIZ.critical, 'fill-opacity': 0.1, stroke: 'none' }));
        ctx.plot.append(svg('path', { d: linePath(ctx, share), fill: 'none', stroke: VIZ.critical, 'stroke-width': 2, 'stroke-linejoin': 'round' }));
      },
      tooltip: (i) => {
        const s = share(i);
        return [
          {
            colour: VIZ.critical,
            kind: 'line',
            value: s === null ? '—' : `${formatDecimal(s, s < 10 ? 1 : 0)} %`,
            label: `${formatInt(c.critical[i] ?? 0)} из ${formatInt(c.alive[i] ?? 0)}`,
          },
        ];
      },
      table: {
        columns: ['Доля', 'Агентов'],
        row: (i) => {
          const s = share(i);
          return [s === null ? '—' : `${formatDecimal(s, 1)} %`, `${formatInt(c.critical[i] ?? 0)} из ${formatInt(c.alive[i] ?? 0)}`];
        },
      },
    };

    // Вода — долей от самой полной (‰ с сервера): число участков скачет, когда окно учёта переезжает.
    const waterPct = (i: number): number => (c.waterShare[i] ?? 0) / 10;
    const frozenPct = (i: number): number => ((c.frozen[i] ?? 0) * 100) / Math.max(1, c.basinCells[i] ?? 0);
    const water: ChartSpec = {
      title: 'Вода вокруг группы',
      subtitle: 'сколько воды осталось от самой полной, %: летом пруды мелеют и пересыхают, в мороз мелкая вода замерзает',
      height: 90,
      legend: this.world.climate?.freezes
        ? [
            { name: 'вода', colour: VIZ.water, kind: 'line' },
            { name: 'подо льдом', colour: VIZ.ice, kind: 'line' },
          ]
        : undefined,
      domain: (i0, i1) => {
        let m = 0;
        for (let i = i0; i <= i1; i++) m = Math.max(m, waterPct(i));
        return [0, niceMax(Math.max(m, 100), 10, tickCount(90))];
      },
      yFormat: (v) => `${formatInt(v)} %`,
      draw: (ctx) => {
        ctx.plot.append(svg('path', { d: bandPath(ctx, () => 0, (i) => waterPct(i)), fill: VIZ.water, 'fill-opacity': 0.1, stroke: 'none' }));
        ctx.plot.append(svg('path', { d: linePath(ctx, (i) => waterPct(i)), fill: 'none', stroke: VIZ.water, 'stroke-width': 2, 'stroke-linejoin': 'round' }));
        let anyIce = false;
        for (let i = ctx.i0; i <= ctx.i1; i++) if ((frozenPct(i)) > 0) anyIce = true;
        if (anyIce) {
          ctx.plot.append(svg('path', { d: linePath(ctx, (i) => frozenPct(i)), fill: 'none', stroke: VIZ.ice, 'stroke-width': 2, 'stroke-linejoin': 'round' }));
        }
      },
      tooltip: (i) => {
        const n = waterPct(i);
        const cells = c.water[i] ?? 0;
        const rows: TipRow[] = [{ colour: VIZ.water, kind: 'line', value: `${formatInt(Math.round(n))} %`, label: `от полной воды (${formatInt(cells)} ${plural(cells, ['участок', 'участка', 'участков'])})` }];
        if ((frozenPct(i)) > 0) rows.push({ colour: VIZ.ice, kind: 'line', value: `${formatInt(Math.round(frozenPct(i)))} %`, label: 'подо льдом' });
        return rows;
      },
      table: {
        columns: ['Воды от полной, %', 'Подо льдом, %'],
        row: (i) => [formatInt(Math.round(waterPct(i))), formatInt(Math.round(frozenPct(i)))],
      },
    };

    for (const spec of [alive, generations, perMonth, health, age, food, eaten, temp, critical, water]) {
      const chart = new TimeChart(spec, this.cal, this.bus);
      this.charts.push(chart);
      this.chartsBox.append(chart.root);
      // Сводка смертей — сразу под живыми; пирамида и возраст при смерти — под рождениями и смертями.
      if (spec === alive) this.chartsBox.append(this.deaths.root);
      if (spec === perMonth) this.chartsBox.append(this.pyramid.root, this.deathAge.root);
    }
  }

  private weatherName(id: string): string {
    return this.world.weather_kinds?.find((k) => k.id === id)?.name ?? '';
  }
}

/** Сводка «Смерти по причинам» за выбранный период: полоска и число на каждую причину. */
class DeathsByCause {
  readonly root: HTMLElement;
  private readonly cols: Columns;
  private readonly sub: HTMLElement;
  private readonly body: HTMLElement;

  constructor(cols: Columns) {
    this.cols = cols;
    this.sub = el('p', { class: 'chart-sub' });
    this.body = el('div', { class: 'cause-rows' });
    this.root = el(
      'figure',
      { class: 'chart deaths-chart' },
      el('div', { class: 'chart-head' }, el('div', { class: 'chart-titles' }, el('h3', { class: 'chart-title', text: 'Смерти по причинам' }), this.sub)),
      this.body,
    );
  }

  render(i0: number, i1: number): void {
    const rows = DEATH_CAUSES.map((d) => {
      let n = 0;
      for (let i = i0; i <= i1; i++) n += this.cols.deaths[d.id][i] ?? 0;
      return { d, n };
    })
      .filter((r) => r.n > 0)
      .sort((a, b) => b.n - a.n);
    const total = rows.reduce((a, r) => a + r.n, 0);
    clear(this.body);
    if (total === 0) {
      setText(this.sub, 'за выбранный период никто не умер');
      return;
    }
    setText(this.sub, `за выбранный период: ${count(total, ['смерть', 'смерти', 'смертей'])}`);
    const most = rows[0]?.n ?? 1;
    for (const { d, n } of rows) {
      const mark = svg('svg', { width: 12, height: 12, viewBox: '0 0 12 12', class: 'cause-mark' });
      mark.append(svg('path', { d: markPath(d.shape, 6, 6, 4), ...markAttrs(d.shape, d.hex) }));
      const fill = el('span', { class: 'cause-fill' });
      fill.style.width = `${Math.max(2, (n / most) * 100)}%`;
      fill.style.background = d.hex;
      this.body.append(
        el(
          'div',
          { class: 'cause-row', title: `${d.from}: ${count(n, ['смерть', 'смерти', 'смертей'])}` },
          mark,
          el('span', { class: 'cause-name', text: d.from }),
          el('span', { class: 'cause-track' }, fill),
          el('span', { class: 'cause-count', text: formatInt(n) }),
        ),
      );
    }
  }
}

function tile(label: string, value: string, note: string): HTMLElement {
  return el('div', { class: 'tile' }, el('div', { class: 'tile-label', text: label }), el('div', { class: 'tile-value', text: value }), el('div', { class: 'tile-note', text: note }));
}

function sameMonth(a: { year: number; month: number }, b: { year: number; month: number }): boolean {
  return a.year === b.year && a.month === b.month;
}

/** Столбик от базовой линии y0 до y1 со скруглённым концом 4 px (вверх или вниз). */
function columnPath(x: number, w: number, y0: number, y1: number, up: boolean): string {
  const h = Math.abs(y0 - y1);
  const r = Math.min(4, w / 2, h);
  if (up) return `M${x},${y0}V${y1 + r}Q${x},${y1} ${x + r},${y1}H${x + w - r}Q${x + w},${y1} ${x + w},${y1 + r}V${y0}Z`;
  return `M${x},${y0}V${y1 - r}Q${x},${y1} ${x + r},${y1}H${x + w - r}Q${x + w},${y1} ${x + w},${y1 - r}V${y0}Z`;
}
