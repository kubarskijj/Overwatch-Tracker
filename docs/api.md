# API contract: Tauri commands and DTOs

> This is the single source of truth for the IPC boundary between `apps/desktop/src/lib/api` and
> `apps/desktop/src-tauri/src/commands`. Change it only through a PR that **both** collaborators
> approve. Update the Rust structs, the TS types and the `lib/api` mock in the same PR.

Data source and its limits: [ADR 0001](adr/0001-stats-source.md).

## Conventions

- **Naming:** commands are `snake_case` in Rust and `camelCase` wrappers in TS
  (`get_map_meta` ↔ `getMapMeta`). DTO fields are `camelCase` over IPC: every Rust DTO has
  `#[serde(rename_all = "camelCase")]`, and string enums use `#[serde(rename_all = "kebab-case")]`.
- **IDs:** hero and map ids are the source's keys (`"ana"`, `"kings-row"`). They are stable and
  lower-kebab-case, and we never translate them.
- **Rates:** percentages `0–100` as `number`, as delivered by the source (`54.1`, not `0.541`).
  The UI does the rounding and formatting.
- **Time:** timestamps are ISO 8601 UTC strings (`"2026-12-02T21:05:15Z"`). Dates without a time
  are `"YYYY-MM-DD"`.
- **Nullability:** a field is `T | null` only when "absent" has a meaning, and that meaning is
  documented on the field. No `undefined` comes over IPC, and there are no optional fields in
  responses.
- **Network:** only `refreshStats` touches the network. Every other command reads the local DB.

## Commands

```ts
getAppInfo(): Promise<AppInfo>                          // already implemented
getCatalog(): Promise<Catalog>                          // DB; seeded from data/static on first launch
getMapMeta(query: MetaQuery): Promise<MapMeta>          // DB only, never network; < 100 ms
refreshStats(request: RefreshRequest): Promise<RefreshResult> // network → snapshot → DB
```

| Command | Rust | Reads | Writes | Network |
|---|---|---|---|---|
| `getAppInfo` | `get_app_info` | package info | — | no |
| `getCatalog` | `get_catalog` | DB | DB (first launch seed) | no |
| `getMapMeta` | `get_map_meta` | DB | — | no |
| `refreshStats` | `refresh_stats` | source | DB | **yes** |

Invoke arguments are passed under one key that matches the Rust parameter name:
`invoke('get_map_meta', { query })` and `invoke('refresh_stats', { request })`.

## Types

```ts
// ── Shared enums ─────────────────────────────────────────────────────────────
type Role = 'tank' | 'damage' | 'support';
type Input = 'pc' | 'console';
type Region = 'europe' | 'americas' | 'asia';
type RankTier =
  | 'all'
  | 'bronze' | 'silver' | 'gold' | 'platinum'
  | 'emerald' | 'diamond' | 'master' | 'grandmaster';
/** Role-queue map modes only; other modes (deathmatch, workshop, …) are not in the catalog. */
type MapMode = 'control' | 'escort' | 'hybrid' | 'push' | 'flashpoint' | 'clash';

// ── App ──────────────────────────────────────────────────────────────────────
interface AppInfo {
  name: string;
  version: string;
}

// ── Catalog ──────────────────────────────────────────────────────────────────
interface Catalog {
  heroes: Hero[];     // sorted by name
  maps: GameMap[];    // sorted by mode, then name
  patches: Patch[];   // newest first; patches[0] is the current patch
}

interface Hero {
  id: string;
  name: string;
  role: Role;
  /** Usable directly as <img src>: the app's `portrait` scheme
   *  (`http://portrait.localhost/<id>?v=<hash>` on Windows; `hash` changes with the source image).
   *  The backend downloads the image on first display and serves a cached 64×64 WebP. */
  portraitUrl: string;
}

interface GameMap {
  id: string;
  name: string;
  mode: MapMode;
}

interface Patch {
  version: string;     // e.g. "2026.11.18"
  releasedAt: string;  // "YYYY-MM-DD"
  notes: string;       // one-line summary, may be ""
}

// ── Meta ─────────────────────────────────────────────────────────────────────
/** Filters the source supports. One snapshot exists per (patch, map, filters). */
interface StatsFilters {
  rankTier: RankTier;
  input: Input;
  region: Region;
}

interface MetaQuery extends StatsFilters {
  patch: string;
  mapId: string;
}

interface MapMeta {
  /** All heroes with data for this map, every role, sorted by metaScore descending. */
  entries: HeroMeta[];
  /** When the snapshot was fetched; null = no data for this query yet (entries is empty). */
  fetchedAt: string | null;
  /** True when fetchedAt is older than the TTL (6 h) and patch is the current patch.
   *  A snapshot of a past patch is never stale, because it cannot be refreshed. */
  isStale: boolean;
}

interface HeroMeta {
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

// ── Refresh ──────────────────────────────────────────────────────────────────
/** Always fetches for the current patch: Blizzard publishes only current stats. */
interface RefreshRequest extends StatsFilters {
  mapId: string;
}

interface RefreshResult {
  patch: string;         // patch the snapshot was tagged with
  fetchedAt: string;
  entriesSaved: number;  // 0 = the source has no data for this query; nothing saved
}

// ── Errors ───────────────────────────────────────────────────────────────────
type ApiErrorKind =
  | 'invalid-input'       // unknown mapId / patch, bad enum value
  | 'network'             // no connection, timeout, DNS
  | 'rate-limited'        // source returned 429; retry later
  | 'source-unavailable'  // source returned 5xx (incl. Blizzard throttling, 503)
  | 'source-format'       // response did not match the expected shape
  | 'storage'             // SQLite / disk error
  | 'internal';           // anything else; a bug

interface ApiError {
  kind: ApiErrorKind;
  /** English, for logs and the details tooltip. The UI picks the user-facing text by `kind`. */
  message: string;
}
```

## Errors

- A failed command rejects its promise with an `ApiError` object, which is what `invoke` throws.
  Rust maps `AppError` → `ApiError` **only at the command boundary**.
- `lib/api` exposes an `isApiError(value: unknown): value is ApiError` guard. Code that catches
  an error narrows it with the guard and treats anything else as `internal`.
- A query with no data is **not** an error. `getMapMeta` returns `entries: []` and
  `fetchedAt: null`. The same holds for `refreshStats`: when the source has no stats for the
  query (an empty answer, or a map outside the competitive pool), it returns `entriesSaved: 0`
  and the cached snapshot stays as it was.
- If `refreshStats` fails, the cached snapshot stays as it was. The UI keeps showing it with a
  `StatusBanner` (DESIGN.md: "never an empty screen if cache exists").

## Behaviour notes

- **Refresh flow (UI):** call `refreshStats` with the current filters and map, then call
  `getMapMeta` again. The refresh button is shown only when the selected patch is the current
  one.
- **Concurrency:** the backend runs one refresh at a time. A second call waits for the first
  call to finish and does not start another request. The UI also disables the button while a
  refresh runs.
- **Unknown heroes** in a source response (a hero released after the catalog was seeded) are
  skipped and logged. Updating the catalog is out of scope for beta.
- **Ban rate** is in the source (competitive only) but not in the contract. It is not part of
  the beta UI, and adding it later is a non-breaking change.

## Changing the contract

1. Open a PR that edits this file together with the Rust DTOs, the TS types and the mock fixtures.
2. If the change is breaking (renamed or removed field, changed meaning), use `!` in the commit
   type (`feat(core)!: …`) and describe the migration in the PR.
3. Both collaborators must approve.
