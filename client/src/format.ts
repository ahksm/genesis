// Числа и проценты для интерфейса. Тексты о времени присылает сервер.

const NBSP = ' ';

/** Целое с пробелами между тысячами: 1 234 567. Четырёхзначные — без пробела. */
export function formatInt(value: number): string {
  if (!Number.isFinite(value)) return '—';
  const n = Math.round(value);
  const digits = Math.abs(n).toString();
  const grouped = digits.length > 4 ? digits.replace(/\B(?=(\d{3})+(?!\d))/g, NBSP) : digits;
  return n < 0 ? `−${grouped}` : grouped;
}

/** Дробное с запятой: 0,5. Лишний ноль убирается. */
export function formatDecimal(value: number, digits = 1): string {
  if (!Number.isFinite(value)) return '—';
  let fixed = value.toFixed(digits);
  if (fixed.includes('.')) fixed = fixed.replace(/0+$/, '').replace(/\.$/, '');
  return fixed.replace('.', ',').replace('-', '−');
}

/** Скорость: «365×», «0,5×», «12 000×». */
export function formatSpeed(value: number): string {
  if (!Number.isFinite(value)) return '—';
  const abs = Math.abs(value);
  const text = abs >= 10 ? formatInt(value) : formatDecimal(value, 1);
  return `${text}×`;
}

/** Потребности и тело приходят как 0..1 000 000; проценты — value / 10 000. */
export function toPercent(value: number): number {
  return Math.max(0, Math.min(100, Math.round(value / 10000)));
}

/** Здоровье как доля наибольшего для этого тела (у ребёнка оно меньше), в той же шкале 0..1 000 000. */
export function healthShare(health: number, max: number | null | undefined): number {
  const m = max && max > 0 ? max : 1000000;
  return Math.min(1000000, Math.round((health * 1000000) / m));
}

export function formatPercent(value: number): string {
  return `${toPercent(value)}${NBSP}%`;
}

/** Короткий процент без пробела для подсказки над агентом: «23%». */
export function shortPercent(value: number): string {
  return `${toPercent(value)}%`;
}

export function agentName(id: number): string {
  return `A${id}`;
}

export function pad2(n: number): string {
  return n < 10 ? `0${n}` : String(n);
}

/**
 * Число с согласованным словом: plural(2, ['агент', 'агента', 'агентов']) — «агента».
 * Как text::plural на сервере.
 */
export function plural(n: number, forms: readonly [string, string, string]): string {
  const a = Math.abs(Math.trunc(n));
  const d10 = a % 10;
  const d100 = a % 100;
  if (d10 === 1 && d100 !== 11) return forms[0];
  if (d10 >= 2 && d10 <= 4 && (d100 < 10 || d100 >= 20)) return forms[1];
  return forms[2];
}

/** «3 агента», «11 клеток»: число и согласованное слово. */
export function count(n: number, forms: readonly [string, string, string]): string {
  return `${formatInt(n)}${NBSP}${plural(n, forms)}`;
}

/** Температура из десятых °C: «+14 °C», «−3 °C», «0 °C»; digits — знаков после запятой. */
export function formatTemp(deci: number, digits = 0): string {
  if (!Number.isFinite(deci)) return '—';
  const c = deci / 10;
  const text = formatDecimal(Math.abs(c), digits);
  const zero = text === '0';
  const sign = zero ? '' : c > 0 ? '+' : '−';
  return `${sign}${text}${NBSP}°C`;
}

/** Компактно для осей: 950, 9 500, 12 тыс., 1,2 млн. */
export function formatCompact(value: number): string {
  const a = Math.abs(value);
  if (a >= 1_000_000) return `${formatDecimal(value / 1_000_000, a >= 10_000_000 ? 0 : 1)}${NBSP}млн`;
  if (a >= 10_000) return `${formatDecimal(value / 1000, a >= 100_000 ? 0 : 1)}${NBSP}тыс.`;
  return formatInt(value);
}

export const NO_BREAK = NBSP;
