// [персонажи] Облик агентов с родством: книга обликов страницы. Карта, список,
// карточка и подсказка берут облик отсюда (`looks.of(id)`), поэтому агент
// везде выглядит одинаково.
//
// Облик родившегося в мире складывается из облика родителей (`lookOf` в
// `character.ts`): кожа — между матерью и отцом, цвет волос — от одного из
// них. Родителей страница узнаёт из `/v1/lineages` (все, кто жил, пока их не
// больше 300) или, в большом мире, из `/v1/agents/{id}/tree` (родители и
// их родители) — по шагу вверх, пока не дойдёт до первых агентов мира. Пока
// родители не пришли, облик — по своему номеру; когда пришли, облик один раз
// меняется и дальше постоянен. Пол, рост и седина — из кадра.

import { api, type FrameAgent, type TreePerson } from '../api';
import { bodyOf, lookOf, type AgeStage, type BodyClass, type CharacterLook, type LookSex } from './character';

interface Kin {
  mother: number | null;
  father: number | null;
  sex: LookSex | null;
}

/** Что о живом агенте говорит кадр: пол, рост, седина. Меняется редко. */
interface Live {
  sex: LookSex | null;
  body: BodyClass;
  ageStage: AgeStage;
  key: string;
}

type Traits = Pick<CharacterLook, 'skin' | 'hairColour'>;

/** Не чаще раза в столько миллисекунд спрашивать /v1/lineages заново. */
const LINEAGE_GAP_MS = 2500;
/** Сколько запросов древа одновременно (в большом мире). */
const TREE_PARALLEL = 3;

const sexOf = (s: string | null | undefined): LookSex | null => (s === 'female' ? 'female' : s === 'male' ? 'male' : null);

export class LookBook {
  private readonly kin = new Map<number, Kin>();
  private readonly live = new Map<number, Live>();
  private readonly traits = new Map<number, Traits>();
  private readonly memo = new Map<number, { look: CharacterLook; version: number; live: Live | undefined }>();
  /** Растёт, когда узнали новых родителей: облики пересчитываются. */
  private version = 0;
  /** /v1/lineages отдаёт всех (мир невелик); иначе родителей ищем по древу. */
  private complete = true;
  private lineageBusy = false;
  private lineageAt = -Infinity;
  private lineageAgain = false;
  private readonly asked = new Set<number>();
  private readonly queue: number[] = [];
  private inflight = 0;
  private readonly handlers = new Set<() => void>();
  private timer = 0;

  /** Узнали новых родителей: облики изменились. */
  onChange(fn: () => void): () => void {
    this.handlers.add(fn);
    return () => this.handlers.delete(fn);
  }

  get generation(): number {
    return this.version;
  }

  /** Новый кадр: пол, рост и седина живых; незнакомых — спросить у сервера. */
  update(agents: readonly FrameAgent[]): void {
    let unknown = false;
    for (const a of agents) {
      const sex = sexOf(a.sex);
      const body = bodyOf(a.size);
      const ageStage: AgeStage = a.stage === 'elder' ? 'elder' : body === 'adult' ? 'adult' : 'child';
      const prev = this.live.get(a.id);
      if (!prev || prev.sex !== sex || prev.body !== body || prev.ageStage !== ageStage) {
        this.live.set(a.id, { sex, body, ageStage, key: `${sex ?? '-'}|${body}|${ageStage}` });
      }
      if (!this.kin.has(a.id)) {
        unknown = true;
        if (!this.complete) this.ask(a.id);
      }
    }
    if (unknown && this.complete) this.askLineages();
  }

  /** Облик агента (живого или умершего). */
  of(id: number): CharacterLook {
    const live = this.live.get(id);
    const hit = this.memo.get(id);
    if (hit && hit.version === this.version && hit.live === live) return hit.look;
    const k = this.kin.get(id);
    const look = lookOf({
      id,
      sex: live?.sex ?? k?.sex ?? null,
      body: live?.body ?? 'adult',
      ageStage: live?.ageStage ?? 'adult',
      mother: k && k.mother !== null ? this.traitsOf(k.mother, 0) : null,
      father: k && k.father !== null ? this.traitsOf(k.father, 0) : null,
    });
    this.memo.set(id, { look, version: this.version, live });
    return look;
  }

  /** Родители агента, если известны (для слов «кожа — между матерью и отцом»). */
  parents(id: number): { mother: number | null; father: number | null } | null {
    const k = this.kin.get(id);
    return k ? { mother: k.mother, father: k.father } : null;
  }

  /** Люди из древа или списка родов: их родители и пол. */
  addPeople(people: readonly Pick<TreePerson, 'id' | 'sex' | 'mother' | 'father'>[]): void {
    let changed = false;
    for (const p of people) {
      const was = this.kin.get(p.id);
      if (was && was.mother === p.mother && was.father === p.father) continue;
      this.kin.set(p.id, { mother: p.mother, father: p.father, sex: sexOf(p.sex) });
      changed = true;
    }
    if (!changed) return;
    this.version++;
    this.traits.clear();
    if (!this.complete) {
      // Большой мир: у кого родители ещё не известны — спросить их древо.
      for (const p of people) {
        for (const parent of [p.mother, p.father]) if (parent !== null && !this.kin.has(parent)) this.ask(parent);
      }
    }
    for (const fn of this.handlers) fn();
  }

  /** Кожа и цвет волос по родителям, вверх до первых агентов мира. */
  private traitsOf(id: number, depth: number): Traits {
    const hit = this.traits.get(id);
    if (hit) return hit;
    const k = this.kin.get(id);
    let t: Traits;
    if (!k || depth > 200 || (k.mother === null && k.father === null)) {
      const own = lookOf({ id });
      t = { skin: own.skin, hairColour: own.hairColour };
    } else {
      const l = lookOf({
        id,
        mother: k.mother !== null ? this.traitsOf(k.mother, depth + 1) : null,
        father: k.father !== null ? this.traitsOf(k.father, depth + 1) : null,
      });
      t = { skin: l.skin, hairColour: l.hairColour };
    }
    this.traits.set(id, t);
    return t;
  }

  private askLineages(): void {
    if (this.lineageBusy) {
      this.lineageAgain = true;
      return;
    }
    const wait = this.lineageAt + LINEAGE_GAP_MS - performance.now();
    if (wait > 0) {
      if (!this.timer) this.timer = window.setTimeout(() => {
        this.timer = 0;
        this.askLineages();
      }, wait);
      return;
    }
    this.lineageBusy = true;
    this.lineageAt = performance.now();
    api
      .lineages()
      .then((l) => {
        if (l.complete) this.addPeople(l.people);
        else {
          // Мир вырос: дальше родителей узнаём по древу каждого.
          this.complete = false;
          for (const f of l.founders) this.addPeople([{ id: f.agent, sex: f.sex, mother: null, father: null }]);
          for (const id of this.live.keys()) if (!this.kin.has(id)) this.ask(id);
        }
      })
      .catch(() => undefined)
      .finally(() => {
        this.lineageBusy = false;
        if (this.lineageAgain) {
          this.lineageAgain = false;
          this.askLineages();
        }
      });
  }

  private ask(id: number): void {
    if (this.asked.has(id)) return;
    this.asked.add(id);
    this.queue.push(id);
    this.pump();
  }

  private pump(): void {
    while (this.inflight < TREE_PARALLEL && this.queue.length > 0) {
      const id = this.queue.shift() as number;
      if (this.kin.has(id)) continue;
      this.inflight++;
      api
        .tree(id)
        .then((t) => this.addPeople(t.people))
        .catch(() => undefined)
        .finally(() => {
          this.inflight--;
          this.pump();
        });
    }
  }
}

/** Общая книга обликов страницы. */
export const looks = new LookBook();
