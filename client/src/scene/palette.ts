// Палитра сцены: один ограниченный набор цветов на всё — землю, растения,
// воду, агентов, погоду. Цвета собраны в «лестницы» по 3–4 ступени: тень
// уходит в синеву и фиолетовый, свет — в жёлтый (так пиксельная картинка
// держится вместе). Чистого чёрного нет. Свет в мире падает с северо-запада.
//
// Времена года меняют не сами цвета, а то, какая лестница достаётся земле и
// листве: лестницы сезонов заданы ключевыми точками и плавно переходят друг в
// друга (сцена пересобирает тайлы и атлас, когда шаг заметен).

export type RGB = readonly [number, number, number];
/** Лестница: от тени к свету. */
export type Ramp = readonly [RGB, RGB, RGB, RGB];

function rgb(hex: string): RGB {
  const n = Number.parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/**
 * Постоянные цвета палитры (те, что не зависят от времени года).
 * Названия — слоты: ими подписаны пиксели в рисунках (`art.ts`).
 */
export const PAL: Record<string, RGB> = {
  // Контур и тени. Самый тёмный — не чёрный, а тёмно-фиолетовый.
  ink: rgb('#241c2b'),
  ink2: rgb('#3a2e42'),
  shade: rgb('#4a3d55'),

  // Камень на высоте: тёплый серый, четыре близкие ступени (тень не темнее
  // двух третей основного тона — иначе склон похож на асфальт) и светлая грань.
  rock0: rgb('#7a7268'),
  rock1: rgb('#938a7d'),
  rock2: rgb('#a99f90'),
  rock3: rgb('#bfb5a3'),
  rock4: rgb('#d5ccba'),
  // Отвесная скала обрыва: темнее и холоднее камня под ногами, она в тени.
  cliff0: rgb('#3f3a41'),
  cliff1: rgb('#5a5356'),
  cliff2: rgb('#746b69'),
  cliff3: rgb('#91877f'),
  cliff4: rgb('#aba194'),

  // Земля и песок.
  soil0: rgb('#3d3028'),
  soil1: rgb('#543f31'),
  soil2: rgb('#6d5540'),
  soil3: rgb('#886c51'),
  sand0: rgb('#7a6a46'),
  sand1: rgb('#9c8a5e'),
  sand2: rgb('#bda87a'),
  sand3: rgb('#d8c79a'),

  // Снег и лёд.
  snow0: rgb('#9aa8c6'),
  snow1: rgb('#b9c6de'),
  snow2: rgb('#d3dced'),
  snow3: rgb('#edf3fb'),
  ice0: rgb('#6b93b0'),
  ice1: rgb('#8fb6cf'),
  ice2: rgb('#b6d6e6'),
  ice3: rgb('#dcf0f7'),

  // Вода: от глубины к мели, блик и пена у берега.
  water0: rgb('#15304d'),
  water1: rgb('#1d4c71'),
  water2: rgb('#2d7193'),
  water3: rgb('#68b3c6'),
  foam: rgb('#bfe3e4'),
  // Стоячая вода: зелёная муть.
  murk0: rgb('#2b4230'),
  murk1: rgb('#3b5a3b'),
  murk2: rgb('#527348'),
  murk3: rgb('#6b8c4e'),

  // Стволы и ветки.
  bark0: rgb('#33231c'),
  bark1: rgb('#4b3326'),
  bark2: rgb('#63452f'),
  bark3: rgb('#7f5c3e'),

  // Плоды, ягоды, цветы, грибы.
  berry0: rgb('#7d1b3c'),
  berry1: rgb('#b32f54'),
  toxic0: rgb('#231c3e'),
  toxic1: rgb('#3b3160'),
  bloom0: rgb('#e9c3d6'),
  bloom1: rgb('#fdeef5'),
  fruit0: rgb('#a62b26'),
  fruit1: rgb('#d44a33'),
  nut0: rgb('#654425'),
  nut1: rgb('#8d6230'),
  nut2: rgb('#b99a62'),
  cap0: rgb('#7f5430'),
  cap1: rgb('#a06c3e'),
  cap2: rgb('#9c2a24'),
  cap3: rgb('#c54530'),
  stem: rgb('#d8cfb4'),
  seed: rgb('#d9b86a'),
  flowerW: rgb('#f2ecd9'),
  flowerY: rgb('#efc94f'),
  flowerP: rgb('#e3819a'),
  flowerV: rgb('#8b82c9'),
  reed0: rgb('#5c6b36'),
  reed1: rgb('#7f8f49'),
  reed2: rgb('#a98a4e'),

  // Агенты: голова, волосы, одежда (её цвет свой у каждого —
  // ткань нарисована серым и красится оттенком агента).
  skin0: rgb('#a6774f'),
  skin1: rgb('#c99a73'),
  skin2: rgb('#e0b991'),
  // Волосы нарисованы серым (свет и тень) и красятся своим цветом агента.
  hairL: rgb('#ffffff'),
  hairD: rgb('#b4b4b4'),
  cloth0: rgb('#8f8f9c'),
  cloth1: rgb('#c9c9d2'),
  cloth2: rgb('#ffffff'),

  // Отметки и пузырьки нужды.
  sick: rgb('#ff5cb8'),
  linen: rgb('#f4f1e8'),
  // Контур агента, скрытого кроной: кремовый, на зелёном его видно.
  ghost: rgb('#f4ecd8'),
  danger: rgb('#ff3b3b'),
  paper: rgb('#f6f3e7'),
  thirst: rgb('#3b8cff'),
  hunger: rgb('#ff8a1f'),
  energy: rgb('#a66bff'),
  cold: rgb('#9fe8ff'),
  heat: rgb('#ffe14d'),
  pick: rgb('#ffffff'),
};

/** Цвет значка «болен» на карте и в легендах (его же знают графики). */
export const SICK_COLOUR = 0xff5cb8;

/** Виды земли, которые сцена различает цветом. */
export type GroundKind = 'meadow' | 'forest' | 'soil' | 'sand' | 'rock' | 'snow' | 'mud' | 'scree' | 'screeDark';

/** Лестницы земли и листвы в середине зимы, весны, лета и осени. */
interface SeasonSet {
  meadow: Ramp;
  forest: Ramp;
  leaf: Ramp;
  bush: Ramp;
}

const WINTER: SeasonSet = {
  meadow: [rgb('#4b4e4a'), rgb('#63675d'), rgb('#7c8073'), rgb('#969a8a')],
  forest: [rgb('#3f443f'), rgb('#525a4f'), rgb('#687060'), rgb('#7f8774')],
  leaf: [rgb('#43382f'), rgb('#59493a'), rgb('#705c49'), rgb('#8a7158')],
  bush: [rgb('#44403a'), rgb('#5a544a'), rgb('#71695c'), rgb('#8a8070')],
};
const SPRING: SeasonSet = {
  meadow: [rgb('#2f5d3a'), rgb('#417c46'), rgb('#59954f'), rgb('#7cb263')],
  forest: [rgb('#27502f'), rgb('#346b3a'), rgb('#468447'), rgb('#5f9d57')],
  leaf: [rgb('#2a5730'), rgb('#38733a'), rgb('#4c8f45'), rgb('#6cab57')],
  bush: [rgb('#2c5733'), rgb('#3d7440'), rgb('#52904c'), rgb('#6fa95f')],
};
/** Влажное лето: зелень держится. */
const SUMMER_WET: SeasonSet = {
  meadow: [rgb('#2d5736'), rgb('#3d7340'), rgb('#558c4a'), rgb('#74a95b')],
  forest: [rgb('#26492c'), rgb('#346036'), rgb('#457544'), rgb('#5c8d52')],
  leaf: [rgb('#1f4528'), rgb('#2c5f33'), rgb('#3c7a3f'), rgb('#53954c')],
  bush: [rgb('#27502e'), rgb('#366c39'), rgb('#4a8744'), rgb('#63a055')],
};
/** Сухое лето: выгоревшая солома. */
const SUMMER_DRY: SeasonSet = {
  meadow: [rgb('#5b5733'), rgb('#787040'), rgb('#948a51'), rgb('#afa269')],
  forest: [rgb('#4c4b2e'), rgb('#65613a'), rgb('#7d774a'), rgb('#948c5b')],
  leaf: [rgb('#3c4a27'), rgb('#526432'), rgb('#6a7c3e'), rgb('#86954e')],
  bush: [rgb('#4e5230'), rgb('#6a6a3a'), rgb('#868349'), rgb('#a39c5c')],
};
const AUTUMN: SeasonSet = {
  meadow: [rgb('#5c5230'), rgb('#7b6a35'), rgb('#9a8440'), rgb('#b89f52')],
  forest: [rgb('#4f4029'), rgb('#6a5530'), rgb('#856c3b'), rgb('#a0854a')],
  leaf: [rgb('#7a3f1d'), rgb('#9d5f24'), rgb('#c0832f'), rgb('#dba544')],
  bush: [rgb('#6b3b22'), rgb('#8b552a'), rgb('#aa7034'), rgb('#c68e45')],
};

/** Середины времён года (день года от 0): 15 января, 15 апреля, 15 июля, 15 октября. */
const ANCHORS = [14, 104, 195, 287] as const;

function mixRgb(a: RGB, b: RGB, k: number): RGB {
  return [Math.round(a[0] + (b[0] - a[0]) * k), Math.round(a[1] + (b[1] - a[1]) * k), Math.round(a[2] + (b[2] - a[2]) * k)];
}

function mixRamp(a: Ramp, b: Ramp, k: number): Ramp {
  return [mixRgb(a[0], b[0], k), mixRgb(a[1], b[1], k), mixRgb(a[2], b[2], k), mixRgb(a[3], b[3], k)];
}

function mixSet(a: SeasonSet, b: SeasonSet, k: number): SeasonSet {
  return { meadow: mixRamp(a.meadow, b.meadow, k), forest: mixRamp(a.forest, b.forest, k), leaf: mixRamp(a.leaf, b.leaf, k), bush: mixRamp(a.bush, b.bush, k) };
}

/**
 * Насколько сухо лето в этом климате: 0 — зелёное, 1 — выгоревшее. Считаем по
 * средней температуре лета из /v1/world (в сухом тёплом климате лето жарче).
 */
export function drynessOf(monthlyMean: readonly number[] | undefined): number {
  if (!monthlyMean || monthlyMean.length < 12) return 0.5;
  const summer = ((monthlyMean[5] ?? 0) + (monthlyMean[6] ?? 0) + (monthlyMean[7] ?? 0)) / 3;
  return Math.max(0, Math.min(1, (summer - 195) / 60));
}

/** Все лестницы земли и листвы на этот день года. */
export interface Skin {
  /** Шаг времени года: по нему видно, пора ли пересобирать тайлы и атлас. */
  step: number;
  ground: Record<GroundKind, Ramp>;
  leaf: Ramp;
  bush: Ramp;
  /** Зима: деревья без листьев, на земле бывает снег. */
  bare: boolean;
  /** Весна: на лугу попадаются цветы. */
  flowers: boolean;
  /** Цветение плодовых деревьев. */
  blossom: boolean;
}

/** Шагов времени года в году: на каждом шаге цвета пересчитываются заново. */
const STEPS_PER_YEAR = 48;

export function seasonStep(doy: number, daysPerYear: number): number {
  const d = ((doy % daysPerYear) + daysPerYear) % daysPerYear;
  return Math.floor((d / daysPerYear) * STEPS_PER_YEAR);
}

/** Лестницы на день года doy (шаг времени года, а не каждый день). */
export function skinOf(doy: number, daysPerYear: number, dryness: number): Skin {
  const step = seasonStep(doy, daysPerYear);
  const d = ((step + 0.5) / STEPS_PER_YEAR) * daysPerYear;
  const summer = mixSet(SUMMER_WET, SUMMER_DRY, dryness);
  const [a0, a1, a2, a3] = ANCHORS;
  let set: SeasonSet;
  if (d >= a0 && d < a1) set = mixSet(WINTER, SPRING, (d - a0) / (a1 - a0));
  else if (d >= a1 && d < a2) set = mixSet(SPRING, summer, (d - a1) / (a2 - a1));
  else if (d >= a2 && d < a3) set = mixSet(summer, AUTUMN, (d - a2) / (a3 - a2));
  else {
    const span = a0 + daysPerYear - a3;
    const into = d >= a3 ? d - a3 : d + daysPerYear - a3;
    set = mixSet(AUTUMN, WINTER, into / span);
  }
  const ramp = (name: string): Ramp => [PAL[`${name}0`] as RGB, PAL[`${name}1`] as RGB, PAL[`${name}2`] as RGB, PAL[`${name}3`] as RGB];
  return {
    step,
    ground: {
      meadow: set.meadow,
      forest: set.forest,
      soil: ramp('soil'),
      sand: ramp('sand'),
      rock: ramp('rock'),
      snow: ramp('snow'),
      mud: [mixRgb(PAL['soil1'] as RGB, PAL['sand0'] as RGB, 0.4), mixRgb(PAL['soil2'] as RGB, PAL['sand1'] as RGB, 0.4), mixRgb(PAL['soil3'] as RGB, PAL['sand2'] as RGB, 0.4), PAL['sand2'] as RGB],
      // Крутой склон: освещённый — светлее камня под ногами, теневой — тоном скалы.
      scree: [PAL['rock0'] as RGB, PAL['rock2'] as RGB, PAL['rock3'] as RGB, PAL['rock4'] as RGB],
      screeDark: [PAL['cliff1'] as RGB, PAL['cliff2'] as RGB, PAL['cliff3'] as RGB, PAL['rock1'] as RGB],
    },
    leaf: set.leaf,
    bush: set.bush,
    bare: d < 58 || d >= 330,
    flowers: d >= 80 && d < 175,
    blossom: d >= 95 && d < 135,
  };
}

/** Лестница воды (глубина → цвет) и льда — постоянные. */
export const WATER_RAMP: Ramp = [PAL['water0'] as RGB, PAL['water1'] as RGB, PAL['water2'] as RGB, PAL['water3'] as RGB];
export const MURK_RAMP: Ramp = [PAL['murk0'] as RGB, PAL['murk1'] as RGB, PAL['murk2'] as RGB, PAL['murk3'] as RGB];
export const ICE_RAMP: Ramp = [PAL['ice0'] as RGB, PAL['ice1'] as RGB, PAL['ice2'] as RGB, PAL['ice3'] as RGB];

/** Лестница отвесной скалы (обрывы и крутые склоны). */
export const CLIFF_RAMP: Ramp = [PAL['cliff0'] as RGB, PAL['cliff1'] as RGB, PAL['cliff2'] as RGB, PAL['cliff3'] as RGB];

/** Множители освещённости для сдвига −2…+1 ступени (для цветов вне лестниц). */
export const SHADE_MUL = [0.74, 0.87, 1, 1.1] as const;

export function rgbCss(c: RGB, alpha = 1): string {
  return alpha >= 1 ? `rgb(${c[0]}, ${c[1]}, ${c[2]})` : `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${alpha})`;
}

export function rgbNum(c: RGB): number {
  return (c[0] << 16) | (c[1] << 8) | c[2];
}

/** Подробности неба для цвета сцены. */
export interface TintLook {
  kind: string;
  storm?: boolean;
  /** Час суток (0–23): на заре и закате свет теплеет. */
  hour?: number;
}

/**
 * Цвет, на который умножается сцена: ночью темнее и синее (но цвета земли
 * остаются разными), на заре и закате теплее, в грозу мрачнее, в жару чуть
 * желтее. light — 0..1000 из кадра. Агентам достаётся более светлый вариант
 * того же цвета (agents = true): ночью их видно.
 */
export function lightTint(light: number, look: TintLook, agents = false): number {
  const l = Math.max(0, Math.min(1000, light));
  const t = smooth(Math.min(1, l / 520));
  const overcast = l >= 400 ? 0.9 + 0.1 * Math.min(1, (l - 400) / 600) : 0.9;
  const hot = look.kind === 'heat';
  // Ночь: холодный лунный свет, но не чернота и не серая пелена.
  // Синевы в меру: светлый камень под густо-синим светом выглядел бы озером.
  const night: RGB = agents ? [160, 172, 222] : [104, 122, 178];
  let day: RGB = [255 * overcast, (hot ? 248 : 255) * overcast, (hot ? 230 : 255) * overcast];
  // Заря и закат: солнце низко, свет жёлто-розовый.
  const h = look.hour ?? 12;
  const twilightHour = (h >= 4 && h <= 8) || (h >= 16 && h <= 22);
  const dull = look.kind === 'rain' || look.kind === 'storm' || look.kind === 'fog' || look.kind === 'snow';
  if (twilightHour && !dull) {
    const warm = Math.max(0, 1 - Math.abs(l - 450) / 190);
    day = mixRgbF(day, [255, 214, 168], warm * 0.75);
  }
  if (look.storm) day = mixRgbF(day, [150, 156, 178], 0.45);
  const r = night[0] + (day[0] - night[0]) * t;
  const g = night[1] + (day[1] - night[1]) * t;
  const b = night[2] + (day[2] - night[2]) * t;
  return (Math.round(r) << 16) | (Math.round(g) << 8) | Math.round(b);
}

function mixRgbF(a: RGB, b: RGB, k: number): RGB {
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}

function smooth(x: number): number {
  const c = Math.max(0, Math.min(1, x));
  return c * c * (3 - 2 * c);
}

/** Цвета для полосы легенды под картой (те же, что на сцене). */
export function legendColours(skin: Skin): Record<string, RGB> {
  return {
    meadow: skin.ground.meadow[1] as RGB,
    forest: skin.ground.forest[1] as RGB,
    soil: skin.ground.soil[1] as RGB,
    sand: skin.ground.sand[2] as RGB,
    rock: skin.ground.rock[1] as RGB,
    snow: skin.ground.snow[2] as RGB,
    shallow: PAL['water2'] as RGB,
    deep: PAL['water0'] as RGB,
    murk: PAL['murk2'] as RGB,
    ice: PAL['ice2'] as RGB,
    mud: skin.ground.mud[1] as RGB,
  };
}
