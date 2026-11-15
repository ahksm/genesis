// Одежда человечка — ТАБЛИЦА видов. Тело всегда одето. Сегодня видов три, и
// все из некрашеного волокна с полосой своего цвета агента (по ней агентов
// легко различать):
//
//   tunic — рубаха изо льна: короткий рукав, вырез у шеи, пояс своего цвета;
//   wrap  — шерстяная накидка через плечо: одно плечо голое, кайма по косому
//           краю и по подолу своего цвета;
//   robe  — длинная рубаха из луба до колен: длинный рукав, ворот и подол
//           своего цвета.
//
// Часть 5 «Живого мира» (изобретения) добавит сюда новые строки: вид одежды —
// это то, что агент на самом деле носит, поэтому придуманная вещь станет
// видна на карте и будет видно, как её перенимают другие. Рисунку тела для
// этого меняться не нужно: вид одежды — это правило «какой пиксель ткани чем
// закрасить», а не отдельные картинки.

import type { HeadView } from './art-hair';

/** Чем закрашен пиксель одежды. */
export type ClothPaint = 'fibre' | 'accent' | 'skin';

/** Где пиксель ткани стоит в туловище. */
export interface ClothAt {
  view: HeadView;
  /** Ряд туловища сверху (0 — плечи). */
  row: number;
  /** Сколько рядов в туловище (у сидящего оно короче). */
  rows: number;
  /** Номер пикселя ткани в ряду слева и справа (с нуля). */
  left: number;
  right: number;
}

export interface GarmentKind {
  id: string;
  /** Как вид одежды называется в карточке агента. */
  name: string;
  /** Волокно: ключ лестницы `FIBRE_RAMPS` и его название. */
  fibre: 'flax' | 'wool' | 'bast';
  fibreName: string;
  /** Где у одежды полоса своего цвета — словами для карточки. */
  accentName: string;
  /** Рукава: нет, короткие (плечо), длинные (до кисти). */
  sleeves: 'none' | 'short' | 'long';
  /** Закрывает бёдра (длинная). */
  long: boolean;
  /** Чем закрашен пиксель ткани туловища. */
  paint(at: ClothAt): ClothPaint;
}

const tunic: GarmentKind = {
  id: 'tunic',
  name: 'рубаха',
  fibre: 'flax',
  fibreName: 'лён',
  accentName: 'пояс',
  sleeves: 'short',
  long: false,
  paint: ({ view, row, rows, left, right }) => {
    // Пояс — на пятом ряду; у сидящего и пьющего туловище короче, пояс выше.
    if (row === Math.min(4, rows - 2)) return 'accent';
    // Вырез у шеи — спереди, посередине.
    if (view === 's' && row === 0 && left === right) return 'skin';
    return 'fibre';
  },
};

const wrap: GarmentKind = {
  id: 'wrap',
  name: 'накидка через плечо',
  fibre: 'wool',
  fibreName: 'шерсть',
  accentName: 'кайма',
  sleeves: 'none',
  long: false,
  paint: ({ view, row, rows, left, right }) => {
    if (row === rows - 1) return 'accent';
    if (view === 'e') {
      if (row === 0 && right === 0) return 'skin';
      if ((row === 0 && right === 1) || (row === 1 && right === 0)) return 'accent';
      return 'fibre';
    }
    // Голое плечо — одно и то же: спереди оно справа от зрителя, со спины — слева.
    const k = view === 'n' ? left : right;
    if ((row === 0 && k <= 1) || (row === 1 && k === 0)) return 'skin';
    if ((row === 0 && k === 2) || (row === 1 && k === 1) || (row === 2 && k === 0)) return 'accent';
    return 'fibre';
  },
};

const robe: GarmentKind = {
  id: 'robe',
  name: 'длинная рубаха',
  fibre: 'bast',
  fibreName: 'луб',
  accentName: 'ворот и подол',
  sleeves: 'long',
  long: true,
  paint: ({ row }) => (row === 0 ? 'accent' : 'fibre'),
};

/** Все виды одежды: порядок — это номера, которые даёт `lookOf` по номеру агента. */
export const GARMENTS: readonly GarmentKind[] = [tunic, wrap, robe];

const BY_ID = new Map<string, GarmentKind>(GARMENTS.map((g) => [g.id, g]));

/** Вид одежды по имени; незнакомая вещь (из будущих частей) рисуется рубахой. */
export function garmentOf(id: string): GarmentKind {
  return BY_ID.get(id) ?? tunic;
}
