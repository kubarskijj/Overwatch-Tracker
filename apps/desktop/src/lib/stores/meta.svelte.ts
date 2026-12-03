import {
  toApiError,
  type ApiError,
  type MapMeta,
  type MetaQuery,
  type RefreshRequest,
} from '$lib/api';
import { needsInitialRefresh } from '$lib/domain/screen';

/** The two commands the store needs; passed in so tests can fake them. */
export interface MetaApi {
  getMapMeta: (query: MetaQuery) => Promise<MapMeta>;
  refreshStats: (request: RefreshRequest) => Promise<unknown>;
}

/** What to load: the current selection and whether its patch is the current one. */
export interface MetaTarget {
  query: MetaQuery;
  isCurrentPatch: boolean;
}

/** Meta of the selected map, with loading, refreshing and error state. */
export class MetaStore {
  meta = $state<MapMeta | null>(null);
  error = $state<ApiError | null>(null);
  refreshing = $state(false);
  /** When `meta` was last read (epoch ms); the reference time for "updated N ago". */
  loadedAt = $state(Date.now());

  readonly #target: () => MetaTarget | null;
  readonly #api: MetaApi;
  /** Only the latest getMapMeta call may write `meta`: an older answer is for another map. */
  #latestLoad = 0;

  /** `target` is read on every call, so a reload after a refresh uses the selection of that moment. */
  constructor(target: () => MetaTarget | null, api: MetaApi) {
    this.#target = target;
    this.#api = api;
  }

  /** Reads the meta from the local DB; fetches it first if this map was never fetched. */
  async load(): Promise<void> {
    const target = this.#target();
    if (!target) return;
    const load = ++this.#latestLoad;
    try {
      const loaded = await this.#api.getMapMeta({ ...target.query });
      if (load !== this.#latestLoad) return;
      this.meta = loaded;
      this.loadedAt = Date.now();
      this.error = null;
      if (needsInitialRefresh(loaded, target.isCurrentPatch)) await this.refresh();
    } catch (caught) {
      if (load === this.#latestLoad) this.error = toApiError(caught);
    }
  }

  /** Fetches fresh stats, then reloads. Ignored while a refresh is running. */
  async refresh(): Promise<void> {
    const target = this.#target();
    if (!target || this.refreshing) return;
    this.refreshing = true;
    try {
      await this.#api.refreshStats({ ...target.query });
      await this.load();
    } catch (caught) {
      this.error = toApiError(caught);
    } finally {
      this.refreshing = false;
    }
  }
}
