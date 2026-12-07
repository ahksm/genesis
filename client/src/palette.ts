// Цвета, которые означают одно и то же на карте и на графиках: виды растений,
// причины смерти. Значения — из проверенной категориальной палитры (тёмная тема);
// порядок видов в стопке графика проверен на различимость соседних цветов
// (в том числе при дальтонизме). На карте любые два вида могут оказаться рядом,
// а все семь цветов попарно так не различить: в легенде слоёв «Растения» и «Еда»
// вид можно оставить на карте один, а подпись под мышью называет вид клетки.

import type { DeathCause, Plant } from './api';

export type RGB = readonly [number, number, number];

export function hexToRgb(hex: string): RGB {
  const n = Number.parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function rgbCss(c: RGB, alpha = 1): string {
  return alpha >= 1 ? `rgb(${c[0]}, ${c[1]}, ${c[2]})` : `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${alpha})`;
}

/**
 * Цвет вида по его id. Восемь цветов палитры — на семь основных видов и еду
 * оператора; виды сверх них (грибы, ядовитые ягоды, новые виды модов) —
 * серые: на графиках еды они сложены в одну полосу «другие», на карте их
 * различают выбор вида в легенде слоя, подпись клетки и значки вблизи.
 */
const SPECIES_HEX: Record<string, string> = {
  berry_bush: '#d55181',
  fruit_tree: '#e66767',
  nut_tree: '#d95926',
  roots: '#9085e9',
  greens: '#199e70',
  grass: '#c98500',
  tree: '#008300',
};
export const OPERATOR_FOOD_HEX = '#3987e5';
export const OTHER_HEX = '#8a939e';

export function speciesHex(id: string): string {
  return SPECIES_HEX[id] ?? OTHER_HEX;
}

/**
 * Порядок видов в стопке «Еда на карте» снизу вверх (и в легенде — сверху вниз
 * наоборот). Соседние пары этого порядка прошли проверку палитры; еда оператора
 * всегда сверху.
 */
export const FOOD_STACK_ORDER = ['fruit_tree', 'roots', 'nut_tree', 'greens', 'grass', 'berry_bush'];

/** Вид со своим цветом в стопке (остальные — в полосе «другое»). */
export function hasOwnColour(p: Plant): boolean {
  return FOOD_STACK_ORDER.includes(p.id);
}

/** Виды, которые дают еду, в порядке стопки; незнакомые — в конце. */
export function foodSpecies(plants: Plant[]): Plant[] {
  const food = plants.filter((p) => p.kind !== 'none' && p.hunger_relief > 0);
  const rank = (p: Plant): number => {
    const i = FOOD_STACK_ORDER.indexOf(p.id);
    return i < 0 ? FOOD_STACK_ORDER.length + p.index : i;
  };
  return food.sort((a, b) => rank(a) - rank(b));
}

/**
 * Причины смерти: оттенок потребности на жетоне агента (жажда — синий, голод —
 * оранжевый, усталость — фиолетовый, жара — жёлтый) и своя форма значка. Кроме
 * переохлаждения: голубое кольцо холода на жетоне слишком светлое для значка,
 * а голубой в полосе значков трудно отличить от синей жажды, поэтому здесь —
 * бирюзовый цвет палитры (проверено с соседями по стопке значков). Старость,
 * болезнь и рана — оставшиеся три цвета палитры; болезнь стоит между
 * старостью и раной, чтобы два похожих розово-красных не были соседями
 * (порядок проверен на различимость соседей, в том числе при дальтонизме).
 * Восемь цветов попарно все не различить (особенно рану и старость при
 * дальтонизме), поэтому у каждой причины своя форма, подсказка называет
 * причину словами, а сводка «Смерти по причинам» подписывает каждую строку.
 */
export const DEATH_CAUSES: ReadonlyArray<{ id: DeathCause; name: string; from: string; hex: string; shape: MarkShape }> = [
  { id: 'dehydration', name: 'thirst', from: 'of thirst', hex: '#3987e5', shape: 'circle' },
  { id: 'starvation', name: 'hunger', from: 'of hunger', hex: '#d95926', shape: 'square' },
  { id: 'exhaustion', name: 'exhaustion', from: 'of exhaustion', hex: '#9085e9', shape: 'diamond' },
  { id: 'hypothermia', name: 'hypothermia', from: 'of hypothermia', hex: '#199e70', shape: 'down' },
  { id: 'heatstroke', name: 'heat stroke', from: 'of heat stroke', hex: '#c98500', shape: 'up' },
  { id: 'old_age', name: 'old age', from: 'of old age', hex: '#d55181', shape: 'ring' },
  { id: 'illness', name: 'disease', from: 'of disease', hex: '#008300', shape: 'pill' },
  { id: 'injury', name: 'wound', from: 'of a wound', hex: '#e66767', shape: 'cross' },
  { id: 'childbirth', name: 'childbirth', from: 'in childbirth', hex: '#a3824f', shape: 'hex' },
];

export type MarkShape = 'circle' | 'square' | 'diamond' | 'down' | 'up' | 'pill' | 'ring' | 'cross' | 'hex';

/**
 * Болезни по id: заразные — синий, оранжевый, бирюзовый; отравление —
 * фиолетовый, воспаление раны — красный. Порядок каталога (простуда,
 * лихорадка, кишечная инфекция, отравление, воспаление раны) — порядок
 * стопки «Болезни». Соседние по порядку пары различимы, в том числе при
 * дальтонизме, но болезнь, которой сейчас никто не болеет, из стопки
 * пропадает, и встречаются любые пары: лихорадка и воспаление раны похожи
 * для всех, простуда и отравление — при протанопии. Поэтому незаразные
 * (отравление, воспаление раны) на графиках ещё и заштрихованы
 * (diseaseHatched). Болезнь из мода — серая.
 */
const DISEASE_HEX: Record<string, string> = {
  cold: '#3987e5',
  fever: '#d95926',
  gut_infection: '#199e70',
  poisoning: '#9085e9',
  wound_infection: '#e66767',
};

export function diseaseHex(id: string): string {
  return DISEASE_HEX[id] ?? OTHER_HEX;
}

/** Болезни со штриховкой на графиках: второй признак, кроме цвета. */
const HATCHED = new Set(['poisoning', 'wound_infection']);

export function diseaseHatched(id: string): boolean {
  return HATCHED.has(id);
}

/** Значок обведён, а не залит (кольцо, крестик): рисовать линией. */
export function markStroked(shape: MarkShape): boolean {
  return shape === 'ring' || shape === 'cross';
}

/** Путь SVG значка с центром (x, y) и «радиусом» r. Кольцо и крестик — линией (markStroked). */
export function markPath(shape: MarkShape, x: number, y: number, r: number): string {
  switch (shape) {
    case 'circle':
      return `M${x - r},${y}a${r},${r} 0 1,0 ${2 * r},0a${r},${r} 0 1,0 ${-2 * r},0Z`;
    case 'square': {
      const s = r * 0.9;
      return `M${x - s},${y - s}h${2 * s}v${2 * s}h${-2 * s}Z`;
    }
    case 'diamond':
      return `M${x},${y - r * 1.2}L${x + r * 1.2},${y}L${x},${y + r * 1.2}L${x - r * 1.2},${y}Z`;
    case 'down':
      return `M${x - r * 1.15},${y - r * 0.8}h${2.3 * r}L${x},${y + r * 1.2}Z`;
    case 'up':
      return `M${x - r * 1.15},${y + r * 0.8}h${2.3 * r}L${x},${y - r * 1.2}Z`;
    case 'pill': {
      // Капсула лёжа: полукруги по краям.
      const h = r * 0.62;
      const w = r * 1.25 - h;
      return `M${x - w},${y - h}h${2 * w}a${h},${h} 0 0,1 0,${2 * h}h${-2 * w}a${h},${h} 0 0,1 0,${-2 * h}Z`;
    }
    case 'ring': {
      const q = r * 0.8;
      return `M${x - q},${y}a${q},${q} 0 1,0 ${2 * q},0a${q},${q} 0 1,0 ${-2 * q},0Z`;
    }
    case 'cross': {
      const q = r * 0.8;
      return `M${x - q},${y - q}L${x + q},${y + q}M${x + q},${y - q}L${x - q},${y + q}`;
    }
    case 'hex': {
      // Шестиугольник: вершины слева и справа.
      const q = r * 1.1;
      const h = q * 0.87;
      return `M${x - q},${y}L${x - q / 2},${y - h}H${x + q / 2}L${x + q},${y}L${x + q / 2},${y + h}H${x - q / 2}Z`;
    }
  }
}

/** Атрибуты SVG для значка цвета colour: залитый или обведённый. */
export function markAttrs(shape: MarkShape, colour: string, width = 2): Record<string, string | number> {
  return markStroked(shape)
    ? { fill: 'none', stroke: colour, 'stroke-width': width, 'stroke-linecap': 'round' }
    : { fill: colour };
}

/** Вода, лёд, критическая доля — для графиков. */
export const VIZ = {
  water: '#3987e5',
  ice: '#199e70',
  critical: '#ec835a',
  comfort: '#0ca30c',
  ink: '#e7ebf0',
  ink2: '#c3c2b7',
  muted: '#8f9aa7',
  grid: '#26303a',
  axis: '#3a4652',
  surface: '#161c22',
};
