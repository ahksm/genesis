// Причёски человечка: пять видов, каждая с трёх сторон. Сетки кладутся поверх
// головы без волос; начало сетки — на два ряда выше макушки (там место для
// пучка и пышных волос). Длинные волосы и каре спускаются ниже головы и
// закрывают плечи.
//
// Знаки: H — свет, h — основной тон, G — тень, o — контур, точка — пусто
// (видно голову). Цвет подставляет сборщик из лестницы волос агента.

export type HairStyle = 'crop' | 'bob' | 'long' | 'topknot' | 'curly';
export const HAIR_STYLES: readonly HairStyle[] = ['crop', 'bob', 'long', 'topknot', 'curly'];

/** Как причёска называется в карточке агента. */
export const HAIR_STYLE_NAMES: Record<HairStyle, string> = {
  crop: 'короткие',
  bob: 'до подбородка',
  long: 'длинные',
  topknot: 'собраны в пучок',
  curly: 'пышные',
};

/** Как цвет волос называется в карточке (номер — лестница в палитре). */
export const HAIR_COLOUR_NAMES: readonly string[] = ['чёрные', 'тёмно-каштановые', 'каштановые', 'рыжие', 'русые', 'светлые', 'седые'];

type Grid = readonly string[];
export type HeadView = 's' | 'n' | 'e';

export const HAIR: Record<HairStyle, Record<HeadView, Grid>> = {
  crop: {
    s: ['.............', '.............', '....ooooo....', '...oHHhhho...', '..oHHhhhhGo..', '..oHh...hGo..'],
    n: ['.............', '.............', '....ooooo....', '...oHHhhho...', '..oHHhhhhGo..', '..oHhhhhhGo..', '..oHhhhhGGo..', '..oGhhhGGGo..'],
    e: ['.............', '.............', '....ooooo....', '...oHHhhho...', '..oHHhhhhho..', '..oHhhhh..o..', '..oHhhh......', '..oGhh.......'],
  },
  bob: {
    s: [
      '.............',
      '.............',
      '....ooooo....',
      '...oHHHhho...',
      '..oHHHhhhGo..',
      '.oHHh...hhGo.',
      '.oH.......Go.',
      '.oH.......Go.',
      '.oGh.....GGo.',
      '..oo.....oo..',
    ],
    n: [
      '.............',
      '.............',
      '....ooooo....',
      '...oHHHhho...',
      '..oHHHhhhGo..',
      '.oHHHhhhhGGo.',
      '.oHHhhhhhGGo.',
      '.oHHhhhhhGGo.',
      '.oGhhhhhGGGo.',
      '..ooooooooo..',
    ],
    e: [
      '.............',
      '.............',
      '....ooooo....',
      '...oHHHhho...',
      '..oHHHhhhho..',
      '.oHHhhhh..o..',
      '.oHHhhh......',
      '.oHhhhh......',
      '.oGhhh.......',
      '..oooo.......',
    ],
  },
  long: {
    s: [
      '.............',
      '.............',
      '....ooooo....',
      '...oHHHhho...',
      '..oHHHhhhGo..',
      '.oHHh...hhGo.',
      '.oH.......Go.',
      '.oH.......Go.',
      '.oHh.....hGo.',
      '.oHh.....hGo.',
      '.oHh.....hGo.',
      '.oGh.....GGo.',
    ],
    n: [
      '.............',
      '.............',
      '....ooooo....',
      '...oHHHhho...',
      '..oHHHhhhGo..',
      '.oHHHhhhhGGo.',
      '.oHHhhhhhGGo.',
      '.oHHhhhhhGGo.',
      '.oHHhhhhhGGo.',
      '.oHHhhhhhGGo.',
      '.oHhhhhhhGGo.',
      '.oGhhhhhGGGo.',
      '....ooooo....',
    ],
    e: [
      '.............',
      '.............',
      '....ooooo....',
      '...oHHHhho...',
      '..oHHHhhhho..',
      '.oHHhhhh..o..',
      '.oHHhhh......',
      '.oHhhhh......',
      '.oHhhh.......',
      '.oHhhh.......',
      '.oHhho.......',
      '.oGhho.......',
      '..ooo........',
    ],
  },
  topknot: {
    s: ['.....ooo.....', '....oHhGo....', '....oGhGo....', '...oHHhhho...', '..oHHhhhhGo..', '..oH.....Go..'],
    n: ['.....ooo.....', '....oHhGo....', '....oGhGo....', '...oHHhhho...', '..oHHhhhhGo..', '..oHhhhhhGo..', '..oHhhhhGGo..', '..oGhhhGGGo..'],
    e: ['....ooo......', '...oHhGo.....', '...oGhGoo....', '...oHHhhho...', '..oHHhhhhho..', '..oHhhh...o..', '..oHhh.......', '..oGh........'],
  },
  curly: {
    s: ['....oo.ooo...', '..ooHHoHhhoo.', '.oHHhHHhHhGo.', 'oHHhHHhhHGhGo', 'oHhHHhhhGhGGo', '.oHHh...hGGo.', '.oG.......Go.'],
    n: ['....oo.ooo...', '..ooHHoHhhoo.', '.oHHhHHhHhGo.', 'oHHhHHhhHGhGo', 'oHhHHhhhGhGGo', '.oHHhHhhhGGo.', '.oGhhHhhGGGo.', '..oGhhhGGGo..'],
    e: ['....oo.ooo...', '..ooHHoHhhoo.', '.oHHhHHhHhho.', 'oHHhHHhhHhhho', 'oHhHHhhhhhho.', '.oHHhHhh..o..', '.oGhhh.......', '..oGh........'],
  },
};
