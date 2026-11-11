// Как выглядит агент на карте и каким цветом. Настройка одна и живёт здесь:
// владелец мира решает это отдельно от всего остального.
//
//   token       — отвлечённая фигура для игры: ни тела, ни лица. Так всегда
//                 показывает мир с профилем публикации `public`.
//   figure      — человечек БЕЗ черт лица (ровная голова, волосы). Обычный
//                 вид для своего мира (профиль `personal`).
//   figure_face — имя занято на будущее; лица сейчас не рисуются.

export type AgentLook = 'token' | 'figure' | 'figure_face';

/** Вид агентов по умолчанию. */
export const AGENT_LOOK: AgentLook = 'figure';

/** Что рисовать на самом деле: профиль `public` всегда получает жетоны. */
export function resolveLook(profileClass: string | undefined): 'token' | 'figure' {
  if (profileClass === 'public') return 'token';
  return AGENT_LOOK === 'token' ? 'token' : 'figure';
}

/**
 * Цвет рубахи (или жетона) агента: свой у каждого и всегда один и тот же.
 * Двенадцать цветов одной яркости — рядом они различимы, а на зелёной и
 * снежной земле не теряются.
 */
const TUNICS = [0xc7544e, 0xd98b3a, 0xcdb24a, 0x7cab4c, 0x3f9c7a, 0x4b8fd0, 0x6a6fc9, 0xa364c0, 0xc96a93, 0x9b6a4a, 0x8a94a4, 0xdcd6c2];

export function agentColour(id: number): number {
  let h = Math.imul(id + 1, 2654435761) >>> 0;
  h = (h ^ (h >>> 15)) >>> 0;
  return TUNICS[h % TUNICS.length] ?? 0xdcd6c2;
}

/** Тот же цвет строкой: пригодится спискам и легендам. */
export function agentColourCss(id: number): string {
  return `#${agentColour(id).toString(16).padStart(6, '0')}`;
}
