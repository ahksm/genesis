// Как выглядит агент на карте и каким цветом. Настройка одна и живёт здесь:
// владелец мира решает это отдельно от всего остального.
//
//   figure_face — человечек с лицом: спереди видно всё лицо, в профиль —
//                 глаз и рот, со спины — ничего. [персонажи] Лицо показывает
//                 настроение агента (`mood.ts`), облик у каждого свой
//                 (`character.ts`). Обычный вид для своего мира (любой
//                 профиль публикации, кроме `public`).
//   figure      — тот же человечек БЕЗ черт лица (ровная голова, волосы).
//   token       — отвлечённая фигура для игры: ни тела, ни лица. Так всегда
//                 показывает мир с профилем публикации `public`, что бы ни
//                 стояло в настройке.

export type AgentLook = 'token' | 'figure' | 'figure_face';

/** Вид агентов по умолчанию. */
export const AGENT_LOOK: AgentLook = 'figure_face';

/** Ключ настройки в памяти браузера: можно сменить вид, не пересобирая страницу. */
export const LOOK_KEY = 'genesis.agentLook';

function isLook(v: unknown): v is AgentLook {
  return v === 'token' || v === 'figure' || v === 'figure_face';
}

/** Что рисовать на самом деле: профиль `public` всегда получает жетоны. */
export function resolveLook(profileClass: string | undefined): AgentLook {
  if (profileClass === 'public') return 'token';
  try {
    const saved = localStorage.getItem(LOOK_KEY);
    if (isLook(saved)) return saved;
  } catch {
    // без памяти браузера — вид по умолчанию
  }
  return AGENT_LOOK;
}

/**
 * Цвет рубахи (или жетона) агента: свой у каждого и всегда один и тот же.
 * Двенадцать цветов одной яркости — рядом они различимы, а на зелёной и
 * снежной земле не теряются.
 */
const TUNICS = [0xc7544e, 0xd98b3a, 0xcdb24a, 0x7cab4c, 0x3f9c7a, 0x4b8fd0, 0x6a6fc9, 0xa364c0, 0xc96a93, 0x9b6a4a, 0x8a94a4, 0xdcd6c2];

export function agentColour(id: number): number {
  // Шаг 5 взаимно прост с 12: у любых двенадцати агентов подряд цвета разные.
  const n = TUNICS.length;
  return TUNICS[(((id * 5) % n) + n) % n] ?? 0xdcd6c2;
}

/** Цвет волос: четыре естественных цвета, тоже по номеру агента. */
const HAIR = [0x4c3526, 0x2e2630, 0x8a6a3c, 0xa3a5ae];

export function hairColour(id: number): number {
  const n = HAIR.length;
  return HAIR[(((id * 7) % n) + n) % n] ?? 0x4c3526;
}

/** Тот же цвет строкой: пригодится спискам и легендам. */
export function agentColourCss(id: number): string {
  return `#${agentColour(id).toString(16).padStart(6, '0')}`;
}
