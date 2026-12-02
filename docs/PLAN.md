# Beta implementation plan

> Ukrainian translation: [PLAN.uk.md](PLAN.uk.md). This English file is the source of truth.
> Rules: [CLAUDE.md](../CLAUDE.md) · UI: [DESIGN.md](../DESIGN.md) · Process: [CONTRIBUTE.md](../CONTRIBUTE.md)

**Beta goal (v0.1.0):** pick a patch and a map → see meta heroes per role, from real Blizzard stats,
cached locally, within the performance budgets.

## Roles

The work is split **by layer**, so two people can work in parallel with few merge conflicts.
Who takes which role is decided by the team; swap freely later.

| Role | Owns | Main folders |
|---|---|---|
| **Dev A — Backend & data** | Rust core, SQLite, stats source, snapshots, packaging | `apps/desktop/src-tauri/`, `data/` |
| **Dev B — Frontend & UX** | Svelte UI, design tokens, i18n, frontend domain, CI | `apps/desktop/src/`, `.github/` |

Shared: the **API contract** (Tauri commands + DTOs). It is changed only via a PR that both approve.

## How we parallelize

1. **Contract first.** In Milestone 0 both agree on command names and DTO shapes (`docs/api.md`).
2. **Dev B works against a mock.** `lib/api` has a mock implementation returning fixture data with the
   agreed DTOs, so UI does not wait for the backend.
3. **Dev A works against tests.** Services and sources are covered by `cargo test` with recorded
   JSON fixtures, so backend does not wait for the UI.
4. **Integration points** are explicit (🔗 in the tables below) — the only moments one person blocks the other.

## API contract (draft, to be finalized in M0)

```ts
// Commands (lib/api ↔ src-tauri/commands)
getCatalog(): Promise<Catalog>                       // heroes, maps, patches — static, from DB
getMapMeta(q: MetaQuery): Promise<MapMeta>           // local DB only, never network
refreshStats(f: StatsFilters): Promise<RefreshResult> // network → snapshot → DB

type Role = "tank" | "damage" | "support";
interface Catalog { heroes: Hero[]; maps: GameMap[]; patches: Patch[] }
interface Hero    { id: string; name: string; role: Role; portraitUrl: string }
interface GameMap { id: string; name: string; mode: string }
interface Patch   { version: string; releasedAt: string }           // ISO date

interface StatsFilters { rankTier: string; input: "pc" | "console" }
interface MetaQuery extends StatsFilters { patch: string; mapId: string }

interface MapMeta {
  entries: HeroMeta[];
  fetchedAt: string | null;   // null = no data yet
  isStale: boolean;           // older than TTL
}
interface HeroMeta {
  heroId: string; role: Role;
  winRate: number; pickRate: number; metaScore: number;
  winRateDelta: number | null; pickRateDelta: number | null;  // vs previous patch
  lowSample: boolean;
}
interface RefreshResult { patch: string; fetchedAt: string; entriesSaved: number }
```

Decision: `metaScore` is computed in **Rust `domain`**; tier letters (S–D) are derived from it in
**TS `lib/domain`** (presentation concern, see DESIGN.md).

## Milestones

Estimates assume part-time work (~10–15 h/week each). Each row ≈ one issue ≈ one PR.

### M0 — Foundation (week 1)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 0.1 | Scaffold Tauri 2 + Svelte 5 + TS in `apps/desktop`, pnpm workspace, `.gitignore`, `.gitattributes` | A | — |
| 0.2 | Lint/format setup: ESLint, Prettier, svelte-check, rustfmt, clippy; `pnpm` scripts from CLAUDE.md | B | 0.1 |
| 0.3 | GitHub Actions CI: lint + test for TS and Rust on PRs (Windows runner) | B | 0.2 |
| 0.4 | `docs/api.md` — finalize the API contract above | A + B (pair, ~1 h) | — |
| 0.5 | **Spike:** verify the stats source (OverFast `/heroes/stats` vs official page): map filter, rank/input params, rate limits, response shape. Write findings to `docs/adr/0001-stats-source.md` | A | — |
| 0.6 | GitHub setup: labels from CONTRIBUTE.md, PR template, branch protection on `main` (PR + 1 approval + CI green, squash only) | B | 0.3 |

✅ Exit: empty app window opens; CI green; contract and data source agreed.

### M1 — Data model & UI skeleton (week 2)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 1.1 | Static data: `data/static/heroes.json`, `maps.json`, `patches.json` | A | 0.5 |
| 1.2 | SQLite schema + migrations; repositories for heroes/maps/patches/stats | A | 0.1 |
| 1.3 | Rust domain types + `meta_score()` with unit tests | A | 0.4 |
| 1.4 | Command `get_catalog` (seed DB from static JSON on first launch) | A | 1.1, 1.2 |
| 1.5 | `tokens.css` + base styles from DESIGN.md | B | 0.1 |
| 1.6 | `lib/api` typed wrappers + mock implementation with fixtures | B | 0.4 |
| 1.7 | `lib/domain`: tier from percentile, rate/delta formatting — with Vitest tests | B | 0.4 |
| 1.8 | `lib/i18n` (en, uk) with initial keys | B | 0.1 |

✅ Exit: backend serves the catalog; frontend has tokens, API client (mocked) and tested domain helpers.

### M2 — Stats pipeline & main screen (weeks 3–4)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 2.1 | `StatsSource` trait + implementation for the chosen source; tests on recorded fixtures | A | 0.5, 1.3 |
| 2.2 | Rate limiting, generic User-Agent, error mapping to `AppError` | A | 2.1 |
| 2.3 | Snapshot service: tag with current patch, save to DB; command `refresh_stats` | A | 1.2, 2.1 |
| 2.4 | Command `get_map_meta` incl. TTL (`isStale`) and deltas vs previous patch | A | 2.3 |
| 2.5 | Layout: `TopBar` (selects), `MapSidebar` (search, groups, keyboard) | B | 1.5, 1.6 |
| 2.6 | `RoleColumn`, `HeroRow`, `TierBadge`, `Delta`; responsive tabs < 1100 px | B | 1.7 |
| 2.7 | App store (`*.svelte.ts`): selected patch/map/filters, persisted between launches | B | 1.6 |

✅ Exit: backend returns real meta for a map; UI renders the full main screen on mock data.

### M3 — Integration (week 5)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 3.1 | 🔗 Switch `lib/api` from mock to real commands; fix contract mismatches together | B (A reviews) | 2.4, 2.7 |
| 3.2 | UI states: first launch, stale banner, refreshing, offline/error, empty — per DESIGN.md | B | 3.1 |
| 3.3 | Hero portrait download + disk cache (WebP), served to UI | A | 1.4 |
| 3.4 | Seed snapshots: fetch current patch for all maps → `data/snapshots/<patch>.json`; import on first launch | A | 2.3 |
| 3.5 | About screen: source, last refresh, disclaimer, version | B | 3.1 |

✅ Exit: end-to-end flow works on real data, offline after first refresh.

### M4 — Beta hardening & release (week 6)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 4.1 | Performance check vs budgets (RAM idle, cold start, switch < 100 ms, installer size); fix regressions; results in PR | A | 3.x |
| 4.2 | Accessibility pass: focus order, focus ring, shortcuts (`Ctrl+K`, `Ctrl+R`, `1/2/3`), contrast | B | 3.2 |
| 4.3 | Release workflow: GitHub Action builds Windows installer on tag `v*` | B | 0.3 |
| 4.4 | Version bump to 0.1.0, changelog, tag, GitHub Release | A + B | 4.1–4.3 |
| 4.5 | Cross-testing: each tests the other's area on own PC, files bugs | A + B | 3.x |

✅ Exit: `v0.1.0` installer published; all budgets met.

## Dependency map

```
0.1 ─┬─ 0.2 ─ 0.3 ─ 0.6
     ├─ 1.2 ─┬─ 1.4 ──────────────── 3.3
     │       └─ 2.3 ─ 2.4 ─┐
0.5 ─┴─ 1.1  2.1 ─ 2.2     │
0.4 ─┬─ 1.3 ─ 2.1          ├─ 🔗 3.1 ─ 3.2 ─ 4.2
     ├─ 1.6 ─ 2.5, 2.7 ────┘          └ 3.5
     └─ 1.7 ─ 2.6
```

Critical path: **0.5 (data source spike) → 2.1 → 2.3 → 2.4 → 3.1**. If the spike shows no usable
map filter, we re-plan before M2 (fallback: parse the official page directly).

## Team rituals

- **Async daily** (chat, 2 lines): done yesterday / doing today / blocked by.
- **Weekly sync** (30 min): demo of merged work, close milestone or move tasks, update this plan.
- **Issues:** every task above becomes an issue with `area:*` label and milestone; take an issue by assigning yourself.
- **Reviews** within 24 h (CONTRIBUTE.md §6). Integration PRs (🔗) are reviewed by both.
- **Contract changes:** PR to `docs/api.md` + both Rust DTOs and TS types in the same PR.

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Stats source has no map filter or changes format | Blocks M2 | Spike 0.5 first; `StatsSource` trait allows swapping; recorded fixtures in tests |
| Source rate-limits / blocks requests | Refresh fails | Caching (TTL 6 h), rate limiting, seed snapshots shipped with app |
| Detecting the current patch | Wrong snapshot tags | Maintain `patches.json` manually in beta; snapshot uses the latest patch with `releasedAt ≤ fetch date` |
| Contract drift between Rust and TS | Runtime errors | Contract PRs touch both sides; later consider generating TS types (e.g. `ts-rs`) |
| One person unavailable | Milestone slips | Small PRs, docs up to date, either person can pick up any open issue |

## Out of scope for beta

Player profiles, match history, hero detail pages, history charts, overlay, auto-update, macOS/Linux builds.
Ideas go to issues with label `type:feat` + `later`.
