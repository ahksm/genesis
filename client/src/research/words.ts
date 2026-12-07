// English words shared by the research views: actions, life stages, ages,
// and a CSV download.

import type { FrameAgent } from '../api';
import { agentName } from '../format';

export const ACTION_WORDS: Record<string, string> = {
  idle: 'stands still',
  move: 'walks',
  eat: 'eats',
  drink: 'drinks',
  sleep: 'sleeps',
  rest: 'rests',
  mate: 'mates',
  nurse: 'breastfeeds',
  feed: 'feeds a child',
  carry: 'picks up a child',
  put_down: 'puts a child down',
};

const STAGE_WORDS: Record<string, string> = {
  infant: 'infant',
  child: 'child',
  adolescent: 'adolescent',
  adult: 'adult',
  elder: 'elder',
};

/** A newborn this small cannot sit or stand: it lies. */
const SMALL_BABY = 300;

/** What it is doing this minute, in a few words. */
export function actionWord(a: Pick<FrameAgent, 'action' | 'asleep'> & { carried_by?: number | null; size?: number }): string {
  const still = a.asleep || a.action === 'idle' || a.action === 'rest' || a.action === 'sleep';
  if (still && a.carried_by !== undefined && a.carried_by !== null) return `${a.asleep ? 'sleeps, ' : ''}carried by ${agentName(a.carried_by)}`;
  if (still && !a.asleep && a.action === 'idle' && a.size !== undefined && a.size < SMALL_BABY) return 'lies';
  const key = a.asleep ? 'sleep' : a.action;
  return ACTION_WORDS[key] ?? String(key).replace(/_/g, ' ');
}

export function stageWord(stage: string): string {
  return STAGE_WORDS[stage] ?? stage;
}

/** Age from whole days: «34 y 2 m», «5 m 12 d», «3 d». */
export function ageText(days: number | undefined): string {
  if (days === undefined) return '—';
  const y = Math.floor(days / 365);
  const rest = days - y * 365;
  const m = Math.floor(rest / 30.4375);
  if (y >= 2) return `${y} y ${m} m`;
  if (y >= 1) return `${y} y ${m} m`;
  if (m >= 1) return `${m} m ${Math.floor(rest - m * 30.4375)} d`;
  return `${days} d`;
}

/** Number with an English noun: plural(1, 'agent') → «1 agent», plural(3, 'agent') → «3 agents». */
export function plural(n: number, one: string, many = `${one}s`): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** Download rows as a CSV file (RFC 4180 quoting). */
export function csvDownload(name: string, rows: Array<Array<string | number>>): void {
  const q = (v: string | number): string => {
    const s = String(v);
    return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
  };
  const text = rows.map((r) => r.map(q).join(',')).join('\r\n');
  const url = URL.createObjectURL(new Blob([text], { type: 'text/csv;charset=utf-8' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
