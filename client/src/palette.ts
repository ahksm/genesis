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

/** Цвет вида по его id. Неизвестный вид (новый в каталоге) — серый. */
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
const OTHER_HEX = '#8a939e';

export function speciesHex(id: string): string {
  return SPECIES_HEX[id] ?? OTHER_HEX;
}

/**
 * Порядок видов в стопке «Еда на карте» снизу вверх (и в легенде — сверху вниз
 * наоборот). Соседние пары этого порядка прошли проверку палитры; еда оператора
 * всегда сверху.
 */
export const FOOD_STACK_ORDER = ['fruit_tree', 'roots', 'nut_tree', 'greens', 'grass', 'berry_bush'];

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
 * бирюзовый цвет палитры (проверено с соседями по стопке значков).
 */
export const DEATH_CAUSES: ReadonlyArray<{ id: DeathCause; name: string; from: string; hex: string; shape: MarkShape }> = [
  { id: 'dehydration', name: 'жажда', from: 'от жажды', hex: '#3987e5', shape: 'circle' },
  { id: 'starvation', name: 'голод', from: 'от голода', hex: '#d95926', shape: 'square' },
  { id: 'exhaustion', name: 'истощение', from: 'от истощения', hex: '#9085e9', shape: 'diamond' },
  { id: 'hypothermia', name: 'переохлаждение', from: 'от переохлаждения', hex: '#199e70', shape: 'down' },
  { id: 'heatstroke', name: 'тепловой удар', from: 'от теплового удара', hex: '#c98500', shape: 'up' },
];

export type MarkShape = 'circle' | 'square' | 'diamond' | 'down' | 'up';

/** Путь SVG значка с центром (x, y) и «радиусом» r. */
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
  }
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
