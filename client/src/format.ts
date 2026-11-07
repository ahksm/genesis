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
