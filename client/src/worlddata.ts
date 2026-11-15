// Карты мира с сервера: рельеф и растения (не меняются), вода этого дня
// (перезапрашивается, когда растёт water.version кадра) и еда (опрос, пока она
// кому-то нужна: слою «Еда», значкам растений, подписи клетки).

import { api, NO_PLANT, type Frame, type WorldInfo } from './api';
import { Emitter } from './state';
import { parseTerrain, TerrainError, type Terrain } from './terrain';

/** Вода этого дня: глубина (дм) и отметки, как в /v1/layers/water. */
export interface WaterDay {
  depth: Uint8Array;
  flags: Uint8Array;
}

/** Растения: номер вида и богатство, как в /v1/layers/plants. */
export interface PlantsMap {
  species: Uint8Array;
  richness: Uint8Array;
}

interface DataEvents {
  terrain: Terrain;
  plants: PlantsMap;
  water: WaterDay;
  food: Uint8Array;
  error: string;
}

const FOOD_EVERY_MS = 2000;
/** Не чаще: на «Макс» вода меняется каждый день мира, то есть много раз в секунду. */
const WATER_MIN_GAP_MS = 500;

export class WorldData extends Emitter<DataEvents> {
  private readonly world: WorldInfo;
  terrain: Terrain | null = null;
  plants: PlantsMap | null = null;
  water: WaterDay | null = null;
  /** Какую версию воды показывает water; null — ещё не загружена. */
  private waterVersion: number | null = null;
  /** Последняя версия из кадров. */
  private wantedWater = -1;
  private waterBusy = false;
  private waterAt = 0;
  private waterTimer: number | null = null;
  food: Uint8Array | null = null;
  private foodBusy = false;
  private foodTimer: number | null = null;
  private readonly foodUsers = new Set<string>();

  constructor(world: WorldInfo) {
    super();
    this.world = world;
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') {
        if (this.foodUsers.size > 0) void this.fetchFood();
        this.maybeFetchWater();
      }
    });
  }

  get cells(): number {
    return this.world.width * this.world.height;
  }

  async load(): Promise<void> {
    const buf = await api.terrain();
    const t = parseTerrain(buf);
    if (t.width !== this.world.width || t.height !== this.world.height) {
      throw new TerrainError(`размер ${t.width}×${t.height}, а мир ${this.world.width}×${this.world.height}`);
    }
    this.terrain = t;
    this.emit('terrain', t);
    void this.loadPlants();
    this.maybeFetchWater();
  }

  private async loadPlants(): Promise<void> {
    try {
      const buf = await api.plantsLayer();
      const n = this.cells;
      if (buf.byteLength !== 2 * n) throw new Error(`слой растений: ${buf.byteLength} байт, ожидалось ${2 * n}`);
      const bytes = new Uint8Array(buf);
      this.plants = { species: bytes.slice(0, n), richness: bytes.slice(n, 2 * n) };
      this.emit('plants', this.plants);
    } catch (e) {
      // Без слоя растений карта рисуется без видов: все клетки — луг.
      this.plants = { species: new Uint8Array(this.cells).fill(NO_PLANT), richness: new Uint8Array(this.cells) };
      this.emit('plants', this.plants);
      this.emit('error', e instanceof Error ? e.message : String(e));
    }
  }

  onFrame(f: Frame): void {
    const v = f.water?.version;
    if (typeof v === 'number' && v !== this.wantedWater) {
      this.wantedWater = v;
      this.maybeFetchWater();
    }
  }

  private maybeFetchWater(): void {
    if (!this.terrain || this.waterBusy || this.waterTimer !== null) return;
    if (this.waterVersion !== null && this.waterVersion === this.wantedWater) return;
    if (document.visibilityState === 'hidden') return;
    const wait = this.waterAt + WATER_MIN_GAP_MS - performance.now();
    if (wait > 0) {
      this.waterTimer = window.setTimeout(() => {
        this.waterTimer = null;
        this.maybeFetchWater();
      }, wait);
      return;
    }
    void this.fetchWater();
  }

  private async fetchWater(): Promise<void> {
    this.waterBusy = true;
    this.waterAt = performance.now();
    try {
      const { data, version } = await api.waterLayer();
      const n = this.cells;
      if (data.byteLength !== 2 * n) throw new Error(`слой воды: ${data.byteLength} байт, ожидалось ${2 * n}`);
      const bytes = new Uint8Array(data);
      this.water = { depth: bytes.slice(0, n), flags: bytes.slice(n, 2 * n) };
      this.waterVersion = version ?? this.wantedWater;
      if (this.wantedWater < 0) this.wantedWater = this.waterVersion;
      this.emit('water', this.water);
    } catch (e) {
      // Попробуем снова со следующим кадром.
      this.waterVersion = null;
      this.emit('error', e instanceof Error ? e.message : String(e));
    } finally {
      this.waterBusy = false;
    }
    if (this.waterVersion !== this.wantedWater) this.maybeFetchWater();
  }

  /** Еда нужна этому потребителю (слой, значки, подпись клетки) или больше не нужна. */
  needFood(user: string, on: boolean): void {
    const had = this.foodUsers.size > 0;
    if (on) this.foodUsers.add(user);
    else this.foodUsers.delete(user);
    const has = this.foodUsers.size > 0;
    if (has && !had) {
      void this.fetchFood();
      this.foodTimer = window.setInterval(() => {
        if (document.visibilityState === 'visible') void this.fetchFood();
      }, FOOD_EVERY_MS);
    } else if (!has && had && this.foodTimer !== null) {
      clearInterval(this.foodTimer);
      this.foodTimer = null;
    }
  }

  /** Перезапросить еду сейчас (например, после шага на паузе). */
  refreshFood(): void {
    if (this.foodUsers.size > 0) void this.fetchFood();
  }

  private async fetchFood(): Promise<void> {
    if (this.foodBusy) return;
    this.foodBusy = true;
    try {
      const { data } = await api.foodLayerAt();
      if (data.byteLength !== this.cells) throw new Error(`слой еды: ${data.byteLength} байт, ожидалось ${this.cells}`);
      this.food = new Uint8Array(data);
      this.emit('food', this.food);
    } catch (e) {
      this.emit('error', e instanceof Error ? e.message : String(e));
    } finally {
      this.foodBusy = false;
    }
  }
}
