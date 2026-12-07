# Performance check against budgets

Task 4.1 ([#31](https://github.com/kubarskijj/Overwatch-Tracker/issues/31)). Budgets are in
[CLAUDE.md](../CLAUDE.md#non-functional-requirements). Re-run this check before a release and
after a WebView2 runtime update ([ADR 0003](adr/0003-webview-without-gpu.md)).

## Results

Measured on 2026-12-07 at `39b32e0` (after #76). Release build, real data (all 31 maps fetched),
Windows 11 Pro, Intel Core i7-3770 (2012, 4 cores / 8 threads), 32 GB RAM, Radeon RX 560,
WebView2 runtime 158.0.4370.61.

| Budget                                        | Result                                                                |     |
| --------------------------------------------- | --------------------------------------------------------------------- | --- |
| Idle RAM, whole tree, private bytes: < 150 MB | **107.8 MB** shown, 107.2 MB minimized                                | ✅  |
| Cold start to interactive UI: < 1.5 s         | meta loaded **0.88–1.27 s**, largest paint 0.96–1.38 s after launch   | ✅  |
| Map switch: < 100 ms                          | median **22 ms**, p90 27 ms, max 36 ms (31 maps)                      | ✅  |
| Patch switch: < 100 ms                        | median **26 ms** to a patch with data, 2 ms to one without            | ✅  |
| `get_map_meta` on a full DB (~180k rows)      | median **0.31 ms**                                                    | ✅  |
| Installer: < 15 MB                            | **2.34 MiB**                                                          | ✅  |
| Idle CPU: ~0 %                                | **0 ms** in `ow-meta.exe`; 0.3–0.5 % of one thread for the whole tree | ✅  |

No regressions to fix.

### Notes

- **Cold start** is measured from process launch to two points: the `get_map_meta` answer for the
  selected map arriving in the page (the hero rows render from it), and the largest contentful
  paint (the map heading), which came after that answer in every run. Five runs; the first uses
  a fresh WebView2 profile, like a first launch after install. Of the ~1 s, 0.74–1.09 s pass
  before the page starts to load. Most of that is WebView2 starting up: our Rust setup (DB open,
  migrations, seeding) is done when the WebView2 browser process is spawned, 105–127 ms after
  launch. From the start of the page load to the largest paint takes 230–320 ms.
- **Switching** is measured in the page, from the click to the last DOM change. A map that was
  never fetched is fetched first, by design (`needsInitialRefresh`); that is network, so the
  script times the second pass, served from the DB.
- **Idle CPU:** after 60 s idle, the tree used 281 ms of CPU per 60 s with the window shown and
  219 ms minimized. Almost all of it is the WebView2 browser process's own housekeeping;
  `ow-meta.exe` used 0 ms and the renderer (our UI) 16–31 ms. The UI has no timers or polling
  (the only `setTimeout` is in the `lib/api` mock).
- **RAM by process** (window shown): renderer 33.6 MB, WebView2 browser 31.4 MB, GPU process
  15.7 MB, two utility processes 18.7 MB, `ow-meta.exe` 5.4 MB, crashpad 3.0 MB.

## How to measure

From the repo root, in this order:

```bash
# 1. Backend: get_map_meta on a full DB. Run it BEFORE `pnpm build`: `cargo test --release`
#    rebuilds target/release/ow-meta.exe without Tauri's custom protocol, and that exe
#    then loads the dev server URL (http://localhost:1420) instead of the bundled UI.
cd apps/desktop/src-tauri && cargo test --release -- --ignored answers_within_budget --nocapture && cd -

# 2. Release build; the installer size is printed at the end.
pnpm build

# 3. Launch the app once and press Refresh, so the DB has data. Then close it.

# 4. Cold start, map switch, patch switch (Node >= 22 for the built-in WebSocket).
node scripts/perf/ui-timings.mjs

# 5. Idle RAM and CPU (takes ~2.5 min).
powershell -ExecutionPolicy Bypass -File scripts/perf/idle.ps1
```

Both scripts run the app with a throwaway WebView2 profile, so close any running instance first:
a second instance shares the first one's browser process and shows only ~5 MB. They use the
real app data folder (`%APPDATA%\io.github.kubarskijj.owmeta`), so step 3 is needed once.

`ui-timings.mjs` opens a DevTools port (`--remote-debugging-port`) but does not touch it during
the first 4 s: polling it while WebView2 starts slows the start by ~0.5 s. Startup times are read
back from buffered performance entries instead.
