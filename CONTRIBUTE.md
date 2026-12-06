# CONTRIBUTE.md — how we work

> Ukrainian translation: [CONTRIBUTE.uk.md](CONTRIBUTE.uk.md). This English file is the source of truth;
> update both in the same commit. Code rules and stack: [CLAUDE.md](CLAUDE.md). UI: [DESIGN.md](DESIGN.md).

## 1. Setup

Prerequisites:

| Tool | Version |
|---|---|
| Node.js | 24+ LTS |
| pnpm | 12 (`npm install -g pnpm@12`; corepack is no longer bundled with Node 25+) |
| Rust | stable, via `rustup` (`rustfmt`, `clippy` components) |
| Tauri prerequisites | see tauri.app → "Prerequisites" for your OS |
| Windows | WebView2 Runtime (preinstalled on Windows 10/11), MSVC Build Tools ("Desktop development with C++") |

First run:

```bash
git clone https://github.com/kubarskijj/Overwatch-Tracker.git
cd Overwatch-Tracker
pnpm install
pnpm dev        # first run compiles Rust deps, takes a few minutes
```

Recommended editor setup: rust-analyzer, Svelte for VS Code / JetBrains Svelte plugin, ESLint, Prettier,
format on save enabled.

## 2. Workflow

1. **Pick or create an issue.** Every change starts from a GitHub issue (except typos).
   Assign yourself so the other person knows it is taken.
2. **Branch from fresh `main`:**
   ```bash
   git switch main && git pull
   git switch -c feat/map-meta-view
   ```
   Branch name: `<type>/<short-kebab-description>` — types as in commits below.
3. **Commit often, in small logical steps** (see §3).
4. **Before pushing,** run the full check (§4).
5. **Open a PR** into `main`, fill in the template (§5), link the issue (`Closes #12`).
6. **Review** by the other collaborator (§6). Fix comments with new commits, do not force-push during review.
7. **Squash-merge** by the PR author after approval and green CI. Delete the branch.

Keep branches short-lived (≤ 2–3 days). If `main` moved, `git rebase main` before requesting review.

## 3. Commits — Conventional Commits

```
<type>(<scope>): <summary>

<body: what and why>

<footer>
```

- **Language:** English.
- **Summary:** imperative mood ("add", not "added"), lower case, no trailing period, ≤ 72 chars.
- **Body:** optional; explains *why*, wrapped at 72 columns.
- **Footer:** `Closes #12`, `Refs #7`, `BREAKING CHANGE: <description>`.

| Type | When |
|---|---|
| `feat` | New user-visible functionality |
| `fix` | Bug fix |
| `refactor` | Code change without behaviour change |
| `perf` | Performance improvement |
| `test` | Adding or fixing tests only |
| `docs` | Documentation only |
| `style` | Formatting only (no logic) |
| `build` | Dependencies, build config, Tauri config |
| `ci` | GitHub Actions and other CI |
| `chore` | Anything else (tooling, cleanup) |

Scopes: `ui`, `core`, `data`, `build`, `ci`, `docs` (scope is optional for repo-wide changes).

Good:
```
feat(ui): show win rate delta vs previous patch
fix(data): handle missing map filter in stats response
refactor(core): extract meta score into domain module
```

Bad: `update`, `fixes`, `WIP`, `feat: Added new stuff.`

One commit = one logical change. Do not mix formatting, refactoring and features in one commit.

## 4. Definition of done / pre-push checklist

```bash
pnpm lint && pnpm check && pnpm test
cd apps/desktop/src-tauri
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

A change is done when:
- [ ] All checks above pass locally and in CI.
- [ ] New logic in `domain` / `services` has tests.
- [ ] UI follows [DESIGN.md](DESIGN.md): tokens only, keyboard accessible, all states handled (loading/stale/error/empty).
- [ ] Performance budgets from CLAUDE.md are not broken (check RAM in Task Manager for UI/data changes).
- [ ] New dependency? Justified in the PR (size, why no lighter option).
- [ ] Docs updated if behaviour, commands or rules changed (EN + UK).
- [ ] No secrets, debug `console.log` / `dbg!`, commented-out code or TODOs without an issue number.

## 5. Pull requests

Title: same format as a commit (`feat(ui): add map sidebar search`) — it becomes the squash commit.

Description template:

```markdown
## What
Short description of the change.

## Why
Problem / issue it solves. Closes #

## How to test
1. ...
2. ...

## Screenshots
(for UI changes: before / after)

## Notes
Dependencies added, trade-offs, follow-ups.
```

Size: aim for < 400 changed lines (excluding lock files and snapshot data). Bigger → split.

## 6. Code review

Reviewer:
- Responds within 24 h (or says when they will).
- Checks: correctness, readability, tests, adherence to CLAUDE.md / DESIGN.md, performance impact.
- Prefix comments to show weight:
  - `blocker:` must be fixed before merge
  - `suggestion:` worth doing, author decides
  - `nit:` minor style, optional
  - `question:` asking to understand
- Approve when there are no blockers left. Be specific and kind: comment the code, not the person.

Author:
- Self-review the diff before requesting review.
- Reply to every comment (fix, or explain why not). The reviewer resolves threads.

## 7. Issues & labels

Issue title: short and concrete ("Map sidebar loses selection after refresh").
Bug reports include steps to reproduce, expected vs actual, app version, OS.

Labels: `type:feat`, `type:bug`, `type:chore`, `area:ui`, `area:core`, `area:data`,
`priority:high`, `good first task`, `blocked`.

## 8. Data snapshots

Meta snapshots per patch are seed data in `data/snapshots/<patch>.json`.

- Add or update a snapshot in a **separate PR** with type `feat(data)` or `fix(data)`.
- Include in the PR: patch version, fetch date, source, filters used.
- Never edit numbers by hand in a fetched snapshot — re-fetch instead.
- Fetch: `cargo run --example fetch_seed_snapshot` in `apps/desktop/src-tauri` (all maps, default
  filters, ~35 s), then add the file to `BUNDLED_SEEDS` in `src/services/seed.rs`. The app
  imports it on start, never over a newer refresh. If any map fails to fetch, nothing is
  written: run it again (`-- --allow-partial` writes the rest, but CI rejects a seed that
  misses a map).
- New patch → add it to `data/static/patches.json` in the same PR.

## 9. Versioning & releases

- SemVer, beta stays in `0.x.y`: `feat` → minor, `fix`/`perf` → patch.
- Release = tag `v0.y.z` on `main` + GitHub Release with installer and changelog generated from commits.
- Version is bumped in `package.json`, `Cargo.toml` and `tauri.conf.json` together (`build: bump version to 0.y.z`).
- Pushing the tag runs `.github/workflows/release.yml`: it checks the tag matches the version, builds
  the NSIS installer, warns if it is over the 15 MB budget, and creates a **draft** Release with the
  installer and the commit list since the previous tag. Check the installer, then publish the draft.
- To try the build without a tag: Actions → Release → Run workflow (the installer is a workflow artifact).

## 10. Working with Claude / AI tools

- AI-generated code follows the same rules and review as any other code; the author is responsible for it.
- CLAUDE.md is the shared instruction file for Claude — improve it via PR when you notice a repeated mistake.
