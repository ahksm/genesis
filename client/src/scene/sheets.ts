// Кеш собранных фигурок для сцены. Кадр фигурки собирается из слоёв один раз
// на сочетание «облик + состояние тела + кадр» и кладётся в общую картинку
// (страницу 512×512); у всех агентов с одинаковым обликом текстуры общие.
// Собираются только те кадры, которые понадобились: агент, которого не видно,
// ничего не стоит.
//
// Число текстур ограничено: страниц не больше `MAX_PAGES`. Если место
// кончилось (сотни разных обликов побывали на экране), кеш начинается заново —
// но не посреди кадра, а в начале следующего (`beginFrame`): иначе фигурки,
// уже расставленные в этом кадре, на миг показали бы чужие рисунки. Тот, кому
// рисунка не хватило, один кадр остаётся с прежним.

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
  /** Место кончилось: новых рисунков нет, пока кеш не начнётся заново. */
  private full = false;

  /** Ждёт ли кеш начала заново (тогда сцене нужен ещё один кадр). */
  get pending(): boolean {
    return this.full;
  }

  /**
   * Начало кадра сцены. Если в прошлом кадре место кончилось, кеш начинается
   * заново здесь — до того, как сцена взяла хоть один рисунок.
   */
  beginFrame(): void {
    if (this.full) this.reset();
  }

  /** Сколько собранных рисунков в кеше и сколько страниц занято (для проверки границ). */
  get stats(): { textures: number; pages: number } {
    return { textures: this.map.size, pages: this.used };
  }

  /**
   * Текстура кадра фигурки; `key` — облик и состояние одной строкой.
   * null — места нет до следующего кадра (см. `beginFrame`).
   */
  frame(key: string, look: CharacterLook, state: BodyState, frame: FigureFrame): Texture | null {
    const id = `${key}|${frame}`;
    const hit = this.map.get(id);
    if (hit) return hit;
    if (this.full) return null;
    return this.add(id, composeFrame(look, frame, state));
  }

  /** Контур и заливка того же кадра: ими агента видно сквозь крону. null — места нет до следующего кадра. */
  ghost(key: string, look: CharacterLook, state: BodyState, frame: FigureFrame): { line: Texture; fill: Texture } | null {
    const lineId = `${key}|${frame}|line`;
    const fillId = `${key}|${frame}|fill`;
    let line = this.map.get(lineId) ?? null;
    let fill = this.map.get(fillId) ?? null;
    if (line && fill) return { line, fill };
    if (this.full) return null;
    const g = ghostOf(composeFrame(look, frame, state), PAL['ghost'] as RGB, PAL['ink'] as RGB);
    line ??= this.add(lineId, g.line);
    fill ??= this.add(fillId, g.fill);
    return line && fill ? { line, fill } : null;
  }

  private add(id: string, r: Raster): Texture | null {
    const slot = this.place(r.w, r.h);
    if (!slot) {
      this.full = true;
      return null;
    }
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
    // Старые текстуры не разрушаем: их ещё держат фигурки; в этом же кадре
    // сцена раздаст им новые (у каждой — своя память, она сверяет `generation`).
    this.full = false;
    this.map.clear();
    for (const page of this.pages) {
      page.rgba.fill(0);
      page.x = PAD;
      page.y = PAD;
      page.shelf = 0;
      // В видеопамять страница уйдёт, когда на ней появится новый рисунок:
      // до тех пор на неё никто не ссылается.
      page.dirty = false;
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
