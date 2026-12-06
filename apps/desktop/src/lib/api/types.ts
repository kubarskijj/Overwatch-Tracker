// DTOs of the IPC boundary. Source of truth: docs/api.md — change both together.

export type Role = 'tank' | 'damage' | 'support';
export type Input = 'pc' | 'console';
export type Region = 'europe' | 'americas' | 'asia';
export type RankTier =
  | 'all'
  | 'bronze'
  | 'silver'
  | 'gold'
  | 'platinum'
  | 'emerald'
  | 'diamond'
  | 'master'
  | 'grandmaster';
/** Role-queue map modes only; other modes (deathmatch, workshop, …) are not in the catalog. */
export type MapMode = 'control' | 'escort' | 'hybrid' | 'push' | 'flashpoint' | 'clash';

export interface AppInfo {
  name: string;
  version: string;
}

export interface Catalog {
  /** Sorted by name. */
  heroes: Hero[];
  /** Sorted by mode, then name. */
  maps: GameMap[];
  /** Newest first; patches[0] is the current patch. */
  patches: Patch[];
}

export interface Hero {
  id: string;
  name: string;
  role: Role;
  /** Usable directly as <img src>: the app's `portrait` scheme
   *  (`http://portrait.localhost/<id>?v=<hash>` on Windows; `hash` changes with the source image).
   *  The backend downloads the image on first display and serves a cached 64×64 WebP.
   *  The browser mock keeps the remote CDN URLs. */
  portraitUrl: string;
}

export interface GameMap {
  id: string;
  name: string;
  mode: MapMode;
}

export interface Patch {
  /** e.g. "2026.11.18" */
  version: string;
  /** "YYYY-MM-DD" */
  releasedAt: string;
  /** One-line summary, may be "". */
  notes: string;
}

/** Filters the source supports. One snapshot exists per (patch, map, filters). */
export interface StatsFilters {
  rankTier: RankTier;
  input: Input;
  region: Region;
}

export interface MetaQuery extends StatsFilters {
  patch: string;
  mapId: string;
}

export interface MapMeta {
  /** All heroes with data for this map, every role, sorted by metaScore descending. */
  entries: HeroMeta[];
  /** When the snapshot was fetched; null = no data for this query yet (entries is empty). */
  fetchedAt: string | null;
  /** True when fetchedAt is older than the TTL (6 h) and patch is the current patch.
   *  A snapshot of a past patch is never stale, because it cannot be refreshed. */
  isStale: boolean;
}

export interface HeroMeta {
  heroId: string;
  role: Role;
  winRate: number;
  pickRate: number;
  /** Higher is better. Formula and scale: doc comment of `domain::meta_score` (task 1.3). */
  metaScore: number;
  /** Difference with the previous patch's snapshot for the same map and filters,
   *  in percentage points; null = no previous snapshot or the hero is absent there. */
  winRateDelta: number | null;
  pickRateDelta: number | null;
  /** pickRate < MIN_SAMPLE_PICK_RATE; the source has no game counts (ADR 0001). */
  lowSample: boolean;
}

/** Always fetches for the current patch: Blizzard publishes only current stats. */
export interface RefreshRequest extends StatsFilters {
  mapId: string;
}

export interface RefreshResult {
  /** Patch the snapshot was tagged with. */
  patch: string;
  fetchedAt: string;
  entriesSaved: number;
}

export type ApiErrorKind =
  | 'invalid-input'
  | 'network'
  | 'rate-limited'
  | 'source-unavailable'
  | 'source-format'
  | 'storage'
  | 'internal';

export interface ApiError {
  kind: ApiErrorKind;
  /** English, for logs and the details tooltip. The UI picks the user-facing text by `kind`. */
  message: string;
}

/** Every command: its invoke arguments and its result. */
export interface Commands {
  get_app_info: { args: undefined; result: AppInfo };
  get_catalog: { args: undefined; result: Catalog };
  get_map_meta: { args: { query: MetaQuery }; result: MapMeta };
  refresh_stats: { args: { request: RefreshRequest }; result: RefreshResult };
}

export type CommandName = keyof Commands;
export type CommandArgs<C extends CommandName> = Commands[C]['args'];
export type CommandResult<C extends CommandName> = Commands[C]['result'];
