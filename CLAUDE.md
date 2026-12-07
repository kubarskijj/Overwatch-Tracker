# CLAUDE.md — Overwatch Tracker

> Ukrainian translation: [CLAUDE.uk.md](CLAUDE.uk.md). **This English file is the source of truth** —
> when you change a rule here, update the translation in the same commit.
>
> Related docs: [DESIGN.md](DESIGN.md) — UI/UX rules and design tokens (read before any UI work);
> [CONTRIBUTE.md](CONTRIBUTE.md) — setup, PR process, review, releases.

## Project

A lightweight desktop "meta tracker" for Overwatch (in the spirit of Valorant trackers).

**Beta goal (the only thing that matters right now):** for a selected **game patch** and **map**,
show the player which heroes are meta — ranked per role (Tank / Damage / Support) by pick rate
and win rate.

Out of scope for beta: player profiles, match history, accounts, overlays, notifications.
Do not build these unless the task explicitly asks.

Team: two collaborators, both work through pull requests (see [Git workflow](#git-workflow)).

## Non-functional requirements

The app must be **light and fast**. Treat these as hard budgets; a PR that breaks one needs a reason.

| Metric | Budget |
|---|---|
| Idle RAM (whole app, incl. all WebView2 processes, private bytes) | < 150 MB (empty skeleton: ~130 MB, our Rust process ~5 MB) |
| Cold start to interactive UI | < 1.5 s |
| Switching map / patch | < 100 ms (served from local DB, no network) |
| Installer size | < 15 MB |
| Background CPU when idle | ~0 % — no polling loops, no timers while minimized |

Consequences:
- Network only on explicit refresh or when cached data is stale (TTL, see Data).
- No heavy dependencies: no UI kits, no charting megalibs, no lodash/moment. Check bundle size before adding a package.
- Images (hero portraits, map thumbnails) are lazy-loaded and cached on disk.

## Tech stack

| Layer | Choice | Why |
|---|---|---|
| Shell | **Tauri 2** | Uses system WebView2 → small binary, low RAM (vs Electron 150–300 MB) |
| Backend | **Rust** (stable, edition 2024) | Fetching, parsing, caching, persistence |
| HTTP | `reqwest` (rustls) + `tokio` | Async, no OpenSSL dependency |
| Serialization | `serde` / `serde_json` | — |
| Storage | **SQLite** via `rusqlite` (`bundled`) | Embedded, zero setup, fast queries |
| Errors | `thiserror` (lib errors), no `unwrap()` outside tests | — |
| Frontend | **Svelte 5** (runes) + **TypeScript 6** (strict) + **Vite** | Compiles away, tiny runtime. TS 7 is not yet supported by typescript-eslint / svelte-check |
| Styling | Svelte scoped CSS + CSS custom properties (design tokens) | No CSS framework runtime |
| Tests | `cargo test`, **Vitest** (+ @testing-library/svelte for components) | — |
| Lint / format | `rustfmt`, `clippy -D warnings`, ESLint, Prettier, `svelte-check` | — |
| Package manager | **pnpm** | — |

Rejected for now: Electron (too heavy), .NET/Avalonia (larger binary), pure web app (we want a desktop app; the Svelte UI can still be shipped as a site later).

## Repository layout (target)

```
apps/desktop/
  src/                     # Svelte frontend
    lib/
      api/                 # the ONLY place that calls Tauri `invoke` — typed wrappers
      domain/              # pure TS types + logic (meta score, sorting) — no Svelte, no IO
      components/          # reusable UI components
      stores/              # app state (Svelte runes, *.svelte.ts)
    routes/ or pages/      # screens
  src-tauri/
    src/
      commands/            # #[tauri::command] handlers — thin, delegate to services
      services/            # use cases (get_meta, refresh_stats, ...)
      domain/              # Rust domain types (Hero, Map, Patch, HeroMapStat)
      sources/             # external data sources (Blizzard stats), one module per source
      db/                  # SQLite schema, migrations, repositories
      error.rs
data/
  snapshots/               # committed JSON snapshots of meta per patch (seed data)
  static/                  # heroes.json, maps.json, patches.json
docs/                      # ADRs and notes
```

Dependency direction: `commands → services → (domain, db, sources)`. `domain` depends on nothing.
Frontend: `components/pages → stores → api`; `domain` is pure and imported by anyone.

## Data

**Source:** official Blizzard hero statistics (pick rate / win rate, filterable by map, role, rank
tier, input, region). Access via the OverFast API, which mirrors it, or by parsing the official
page directly — verify the current endpoint and its parameters before implementing; wrap whichever
we use behind a `StatsSource` trait so it can be swapped.

**Patches:** Blizzard exposes only *current* stats, no history. So we build history ourselves:
- On refresh, store a **snapshot** tagged with the current patch version and fetch date.
- Snapshots used as seed data are committed to `data/snapshots/<patch>.json`.
- Patch list (version, release date, short notes) lives in `data/static/patches.json`.

**Caching:** stats in SQLite, TTL 6 h; outside TTL the UI shows cached data immediately and offers refresh.
Never block the UI on the network.

**Core model:**
- `Hero { id, name, role }`
- `Map { id, name, mode }`
- `Patch { version, released_at }`
- `HeroMapStat { patch, map_id, hero_id, rank_tier, pick_rate, win_rate, fetched_at }`

**Meta score:** a single pure function (in `domain`, unit-tested) combining win rate and pick rate.
Keep the formula documented in its doc-comment; changes to it need an ADR in `docs/`.

Respect the source: identify the client with a generic User-Agent, rate-limit requests, cache aggressively.

## Code rules (clean code)

General:
- Names say what, not how: `fetch_hero_stats`, `metaScore`, not `doStuff`, `data2`, `tmp`.
- Functions do one thing; aim for < 30 lines. Over ~3 parameters → pass a struct/object.
- No magic numbers/strings — named constants (`STATS_TTL`, `MIN_SAMPLE_PICK_RATE`).
- Early returns over nested `if`s. No dead code, no commented-out code.
- Comments explain **why**, not what. Public items get doc comments.
- No premature abstraction: extract on the second or third repetition, not the first.
- Every new piece of logic in `domain` / `services` comes with tests.
- Identifiers, code comments and commit messages are in **English**.

Rust:
- `cargo fmt` + `cargo clippy --all-targets -- -D warnings` must pass.
- No `unwrap()` / `expect()` / `panic!` in non-test code. Use `Result<T, AppError>` and `?`.
- Commands return `Result<T, String>`-compatible serializable errors; map `AppError` at the command boundary only.
- Commands are thin: validate input, call a service, return DTO.
- No blocking IO on the async runtime; DB work through a dedicated connection / `spawn_blocking`.
- SQL lives in `db/`, uses parameters (never string formatting), schema changes go through migrations.

TypeScript / Svelte:
- `strict: true`; no `any` (use `unknown` + narrowing). No `// @ts-ignore`.
- Components < ~150 lines; split when larger. Props are typed.
- Components do not call `invoke` directly — only through `lib/api`.
- Business logic in `lib/domain` (pure functions), not in components.
- Svelte 5 runes (`$state`, `$derived`, `$props`), no legacy `export let` / `$:`.
- Keep DTO types in sync with Rust structs (`#[serde(rename_all = "camelCase")]` on Rust side).

## Commands

> Run from the repo root (scripts forward to `apps/desktop`). Keep this list accurate.

```bash
pnpm install                       # install frontend deps
pnpm dev                           # run the app in dev mode (= pnpm tauri dev)
pnpm dev:ui                        # UI only, in a browser at :1420, on the lib/api mock
pnpm build                         # production build / NSIS installer
pnpm lint && pnpm check            # ESLint + svelte-check
pnpm test                          # Vitest
cargo fmt --check                  # in apps/desktop/src-tauri
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --example fetch_seed_snapshot   # fetch data/snapshots/<patch>.json (network)
node scripts/perf/ui-timings.mjs          # cold start, map/patch switch of a release build (docs/perf.md)
powershell -File scripts/perf/idle.ps1    # idle RAM and CPU of a release build (docs/perf.md)
```

Before every commit: format, lint and tests pass locally.

## Git workflow

- `main` is always buildable. No direct pushes to `main` — work in branches, merge via PR.
- Branch names: `<type>/<short-kebab-description>`, e.g. `feat/map-meta-view`, `fix/stats-cache-ttl`.
- Every PR is reviewed by the other collaborator. Squash-merge; the squash message follows the commit convention.
- Keep PRs small and focused (one feature / fix). Do not mix refactoring with behaviour changes.

### Commit messages — Conventional Commits

```
<type>(<scope>): <imperative summary, lower case, no period, ≤ 72 chars>

<optional body: what and why, wrapped at 72>

<optional footer: BREAKING CHANGE: ..., Refs #12>
```

Types: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `style`, `build`, `ci`, `chore`.
Scopes: `ui`, `core` (Rust services/domain), `data` (sources, snapshots, DB), `build`, `ci`, `docs`.

Examples:
- `feat(ui): add map selector with per-role hero ranking`
- `fix(data): respect cache ttl when patch changes`
- `perf(core): batch sqlite inserts for snapshot import`

One logical change per commit. Never commit secrets, `.env`, build outputs (`target/`, `dist/`, `node_modules/`).

## Working with Claude in this repo

- Stay inside the beta scope; propose (do not implement) anything beyond it.
- Prefer editing existing modules over creating new layers.
- After changes, run the relevant lint/test commands and report results honestly.
- If a dependency is needed, state its size/impact and why it is worth it.
