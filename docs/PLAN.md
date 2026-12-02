# Beta implementation plan

> Ukrainian translation: [PLAN.uk.md](PLAN.uk.md). This English file is the source of truth.
> Rules: [CLAUDE.md](../CLAUDE.md) · UI: [DESIGN.md](../DESIGN.md) · Process: [CONTRIBUTE.md](../CONTRIBUTE.md)

**Beta goal (v0.1.0):** pick a patch and a map → see meta heroes per role, from real Blizzard stats,
cached locally, within the performance budgets.

## Roles

Tasks are assigned **by difficulty**: the backend, data pipeline, integration and release (the critical path)
go to **V**; UI components, frontend helpers, static data, i18n, CI and repository settings go to **D**.
The split still follows layers, so merge conflicts stay rare.

| Who | GitHub | Takes | Main folders |
|---|---|---|---|
| **V — Volodymyr** | `volodaboyar1-star` | Rust core, SQLite, stats source, snapshots, integration, performance, release | `apps/desktop/src-tauri/`, `data/snapshots/` |
| **D — Dmytro** | `kubarskijj` | Svelte components, `lib/domain`, i18n, static data, CI, repo settings (repo owner) | `apps/desktop/src/`, `data/static/`, `.github/` |

Shared: the **API contract** (Tauri commands + DTOs). It is changed only via a PR that both approve.

Tracking: every task below is a GitHub issue (linked in the `#` column) with a milestone M0–M4,
on the board [OW Meta — Beta](https://github.com/users/volodaboyar1-star/projects/2). Owner column: **V**, **D**, or ✅ = already done.

## How we parallelize

1. **Contract first.** In Milestone 0 both agree on command names and DTO shapes (`docs/api.md`).
2. **D works against a mock.** `lib/api` has a mock implementation returning fixture data with the
   agreed DTOs, so UI does not wait for the backend.
3. **V works against tests.** Services and sources are covered by `cargo test` with recorded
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
| 0.1 [#5](https://github.com/kubarskijj/Overwatch-Tracker/issues/5) | Scaffold Tauri 2 + Svelte 5 + TS in `apps/desktop`, pnpm workspace, `.gitignore`, `.gitattributes` | ✅ | — |
| 0.2 [#6](https://github.com/kubarskijj/Overwatch-Tracker/issues/6) | Lint/format setup: ESLint, Prettier, svelte-check, rustfmt, clippy; `pnpm` scripts from CLAUDE.md | ✅ | 0.1 |
| 0.3 [#7](https://github.com/kubarskijj/Overwatch-Tracker/issues/7) | GitHub Actions CI: lint + test for TS and Rust on PRs (Windows runner) | D | 0.2 |
| 0.4 [#8](https://github.com/kubarskijj/Overwatch-Tracker/issues/8) | `docs/api.md` — finalize the API contract above | V + D | — |
| 0.5 [#9](https://github.com/kubarskijj/Overwatch-Tracker/issues/9) | **Spike:** verify the stats source (OverFast `/heroes/stats` vs official page): map filter, rank/input params, rate limits, response shape. Write findings to `docs/adr/0001-stats-source.md` | V | — |
| 0.6 [#10](https://github.com/kubarskijj/Overwatch-Tracker/issues/10) | GitHub setup: labels from CONTRIBUTE.md, PR template, branch protection on `main` (PR + 1 approval + CI green, squash only) | D | 0.3 |
| 0.7 [#36](https://github.com/kubarskijj/Overwatch-Tracker/issues/36) | Move the project board to the repo owner account, link it to the repo, give V admin access | D | — |

✅ Exit: empty app window opens; CI green; contract and data source agreed.

### M1 — Data model & UI skeleton (week 2)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 1.1 [#11](https://github.com/kubarskijj/Overwatch-Tracker/issues/11) | Static data: `data/static/heroes.json`, `maps.json`, `patches.json` | D | 0.5 |
| 1.2 [#12](https://github.com/kubarskijj/Overwatch-Tracker/issues/12) | SQLite schema + migrations; repositories for heroes/maps/patches/stats | V | 0.1 |
| 1.3 [#13](https://github.com/kubarskijj/Overwatch-Tracker/issues/13) | Rust domain types + `meta_score()` with unit tests | V | 0.4 |
| 1.4 [#14](https://github.com/kubarskijj/Overwatch-Tracker/issues/14) | Command `get_catalog` (seed DB from static JSON on first launch) | V | 1.1, 1.2 |
| 1.5 [#15](https://github.com/kubarskijj/Overwatch-Tracker/issues/15) | `tokens.css` + base styles from DESIGN.md | ✅ | 0.1 |
| 1.6 [#16](https://github.com/kubarskijj/Overwatch-Tracker/issues/16) | `lib/api` typed wrappers + mock implementation with fixtures | D | 0.4 |
| 1.7 [#17](https://github.com/kubarskijj/Overwatch-Tracker/issues/17) | `lib/domain`: tier from percentile, rate/delta formatting — with Vitest tests | D | 0.4 |
| 1.8 [#18](https://github.com/kubarskijj/Overwatch-Tracker/issues/18) | `lib/i18n` (en, uk) with initial keys | D | 0.1 |

✅ Exit: backend serves the catalog; frontend has tokens, API client (mocked) and tested domain helpers.

### M2 — Stats pipeline & main screen (weeks 3–4)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 2.1 [#19](https://github.com/kubarskijj/Overwatch-Tracker/issues/19) | `StatsSource` trait + implementation for the chosen source; tests on recorded fixtures | V | 0.5, 1.3 |
| 2.2 [#20](https://github.com/kubarskijj/Overwatch-Tracker/issues/20) | Rate limiting, generic User-Agent, error mapping to `AppError` | V | 2.1 |
| 2.3 [#21](https://github.com/kubarskijj/Overwatch-Tracker/issues/21) | Snapshot service: tag with current patch, save to DB; command `refresh_stats` | V | 1.2, 2.1 |
| 2.4 [#22](https://github.com/kubarskijj/Overwatch-Tracker/issues/22) | Command `get_map_meta` incl. TTL (`isStale`) and deltas vs previous patch | V | 2.3 |
| 2.5 [#23](https://github.com/kubarskijj/Overwatch-Tracker/issues/23) | Layout: `TopBar` (selects), `MapSidebar` (search, groups, keyboard) | D | 1.5, 1.6 |
| 2.6 [#24](https://github.com/kubarskijj/Overwatch-Tracker/issues/24) | `RoleColumn`, `HeroRow`, `TierBadge`, `Delta`; responsive tabs < 1100 px | D | 1.7 |
| 2.7 [#25](https://github.com/kubarskijj/Overwatch-Tracker/issues/25) | App store (`*.svelte.ts`): selected patch/map/filters, persisted between launches | D | 1.6 |

✅ Exit: backend returns real meta for a map; UI renders the full main screen on mock data.

### M3 — Integration (week 5)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 3.1 [#26](https://github.com/kubarskijj/Overwatch-Tracker/issues/26) | 🔗 Switch `lib/api` from mock to real commands; fix contract mismatches together | V (D reviews) | 2.4, 2.7 |
| 3.2 [#27](https://github.com/kubarskijj/Overwatch-Tracker/issues/27) | UI states: first launch, stale banner, refreshing, offline/error, empty — per DESIGN.md | D | 3.1 |
| 3.3 [#28](https://github.com/kubarskijj/Overwatch-Tracker/issues/28) | Hero portrait download + disk cache (WebP), served to UI | V | 1.4 |
| 3.4 [#29](https://github.com/kubarskijj/Overwatch-Tracker/issues/29) | Seed snapshots: fetch current patch for all maps → `data/snapshots/<patch>.json`; import on first launch | V | 2.3 |
| 3.5 [#30](https://github.com/kubarskijj/Overwatch-Tracker/issues/30) | About screen: source, last refresh, disclaimer, version | D | 3.1 |

✅ Exit: end-to-end flow works on real data, offline after first refresh.

### M4 — Beta hardening & release (week 6)

| # | Task | Owner | Depends on |
|---|---|---|---|
| 4.1 [#31](https://github.com/kubarskijj/Overwatch-Tracker/issues/31) | Performance check vs budgets (RAM idle, cold start, switch < 100 ms, installer size); fix regressions; results in PR | V | 3.x |
| 4.2 [#32](https://github.com/kubarskijj/Overwatch-Tracker/issues/32) | Accessibility pass: focus order, focus ring, shortcuts (`Ctrl+K`, `Ctrl+R`, `1/2/3`), contrast | D | 3.2 |
| 4.3 [#33](https://github.com/kubarskijj/Overwatch-Tracker/issues/33) | Release workflow: GitHub Action builds Windows installer on tag `v*` | V | 0.3 |
| 4.4 [#34](https://github.com/kubarskijj/Overwatch-Tracker/issues/34) | Version bump to 0.1.0, changelog, tag, GitHub Release | V + D | 4.1–4.3 |
| 4.5 [#35](https://github.com/kubarskijj/Overwatch-Tracker/issues/35) | Cross-testing: each tests the other's area on own PC, files bugs | V + D | 3.x |

✅ Exit: `v0.1.0` installer published; all budgets met.

## Dependency map

```
0.1 ─┬─ 0.2 ─ 0.3 ─ 0.6 ─ 0.7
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
