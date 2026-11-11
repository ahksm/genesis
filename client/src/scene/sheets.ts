// Кеш собранных фигурок для сцены. Кадр фигурки собирается из слоёв один раз
// на сочетание «облик + состояние тела + кадр» и кладётся в общую картинку
// (страницу 512×512); у всех агентов с одинаковым обликом текстуры общие.
// Собираются только те кадры, которые понадобились: агент, которого не видно,
// ничего не стоит.
//
// Число текстур ограничено: страниц не больше `MAX_PAGES`. Если место
// кончилось (тысячи разных обликов побывали на экране), кеш начинается
// заново — сцена на следующем же кадре соберёт нужное ещё раз.

import { BufferImageSource, Rectangle, Texture } from 'pixi.js';
import { composeFrame, type BodyState, type CharacterLook, type FigureFrame } from './character';
import { PAL, type RGB } from './palette';
import { ghostOf, type Raster } from './pixels';

const PAGE = 512;
const PAD = 1;
/** Самое большее 8 страниц: 8 МиБ в памяти и столько же в видеопамяти. */
const MAX_PAGES = 8;

interface Page {
  rgba: Uint8Array;
  source: BufferImageSource;
  x: number;
  y: number;
  shelf: number;
  dirty: boolean;
}

export class CharacterSheets {
  private readonly pages: Page[] = [];
  /** Сколько страниц занято сейчас. */
  private used = 0;
  private readonly map = new Map<string, Texture>();
  /** Растёт при каждом сбросе кеша: по нему сцена понимает, что её текстуры устарели. */
  generation = 0;

  /** Сколько собранных рисунков в кеше и сколько страниц занято (для проверки границ). */
  get stats(): { textures: number; pages: number } {
    return { textures: this.map.size, pages: this.used };
  }

  /** Текстура кадра фигурки; `key` — облик и состояние одной строкой. */
  frame(key: string, look: CharacterLook, state: BodyState, frame: FigureFrame): Texture {
    const id = `${key}|${frame}`;
    return this.map.get(id) ?? this.add(id, composeFrame(look, frame, state));
  }

  /** Контур и заливка того же кадра: ими агента видно сквозь крону. */
  ghost(key: string, look: CharacterLook, state: BodyState, frame: FigureFrame): { line: Texture; fill: Texture } {
    const lineId = `${key}|${frame}|line`;
    const fillId = `${key}|${frame}|fill`;
    // Вторая попытка нужна, если на первой место кончилось и кеш начался заново.
    for (let attempt = 0; attempt < 2; attempt++) {
      const line = this.map.get(lineId);
      const fill = this.map.get(fillId);
      if (line && fill) return { line, fill };
      const g = ghostOf(composeFrame(look, frame, state), PAL['ghost'] as RGB, PAL['ink'] as RGB);
      if (!line) this.add(lineId, g.line);
      if (!this.map.has(fillId)) this.add(fillId, g.fill);
    }
    return { line: this.map.get(lineId) ?? Texture.EMPTY, fill: this.map.get(fillId) ?? Texture.EMPTY };
  }

  private add(id: string, r: Raster): Texture {
    let slot = this.place(r.w, r.h);
    if (!slot) {
      this.reset();
      slot = this.place(r.w, r.h);
    }
    if (!slot) return Texture.EMPTY;
    const { page, x, y } = slot;
    for (let row = 0; row < r.h; row++) {
      page.rgba.set(r.rgba.subarray(row * r.w * 4, (row + 1) * r.w * 4), ((y + row) * PAGE + x) * 4);
    }
    page.dirty = true;
    const tex = new Texture({ source: page.source, frame: new Rectangle(x, y, r.w, r.h) });
    this.map.set(id, tex);
    return tex;
  }

  /** Место под рисунок: полками слева направо, сверху вниз. */
  private place(w: number, h: number): { page: Page; x: number; y: number } | null {
    for (;;) {
      const page = this.pages[this.used - 1] ?? this.openPage();
      if (!page) return null;
      if (page.x + w + PAD > PAGE) {
        page.x = PAD;
        page.y += page.shelf + PAD;
        page.shelf = 0;
      }
      if (page.y + h + PAD <= PAGE) {
        const at = { page, x: page.x, y: page.y };
        page.x += w + PAD;
        page.shelf = Math.max(page.shelf, h);
        return at;
      }
      if (!this.openPage()) return null;
    }
  }

  private openPage(): Page | null {
    if (this.used >= MAX_PAGES) return null;
    let page = this.pages[this.used];
    if (!page) {
      const rgba = new Uint8Array(PAGE * PAGE * 4);
      const source = new BufferImageSource({
        resource: rgba,
        width: PAGE,
        height: PAGE,
        format: 'rgba8unorm',
        alphaMode: 'no-premultiply-alpha',
        scaleMode: 'nearest',
        autoGenerateMipmaps: false,
        antialias: false,
      });
      page = { rgba, source, x: PAD, y: PAD, shelf: 0, dirty: false };
      this.pages.push(page);
    }
    this.used++;
    return page;
  }

  /** Место кончилось: начинаем заново на тех же страницах. */
  private reset(): void {
    // Старые текстуры не разрушаем: фигурки, уже расставленные в этом кадре,
    // ещё держат их; на следующем кадре сцена возьмёт новые.
    this.map.clear();
    for (const page of this.pages) {
      page.rgba.fill(0);
      page.x = PAD;
      page.y = PAD;
      page.shelf = 0;
      page.dirty = true;
    }
    this.used = 0;
    this.generation++;
  }

  /** Отправить в видеопамять страницы, на которых появилось новое. Раз за кадр. */
  flush(): void {
    for (const page of this.pages) {
      if (!page.dirty) continue;
      page.dirty = false;
      page.source.update();
    }
  }

  clear(): void {
    this.reset();
  }
}
