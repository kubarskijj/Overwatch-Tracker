# ADR 0003: run WebView2 without GPU acceleration

- Status: proposed
- Date: 2026-12-06
- Related: task 4.1 (#31), idle RAM budget in CLAUDE.md (< 150 MB)

## Context

On `main` (ae0a185), the release build idles at **~193–213 MB** private bytes for the whole
process tree. That is over the 150 MB budget. WebView2's **GPU process alone holds ~100 MB**.
Our own Rust process holds ~5 MB.

Measured on Windows 10, WebView2 runtime 158.0.4370.61, release build, after 40–60 s idle, with
a separate WebView2 data folder so the dev app's browser process is not shared:

| WebView2 flags | Private bytes, tree | GPU process | CPU in 20 s idle |
|---|---|---|---|
| defaults | 193 MB | 100 MB | 62 ms |
| `--disable-gpu-compositing` | 162 MB | 60 MB | 31 ms |
| `--disable-gpu` | **111 MB** | 16 MB | 31 ms |

The UI is text, small images and simple CSS: no canvas, no WebGL, no video, no heavy filters.
It does not need the GPU.

## Decision

Pass `--disable-gpu` to WebView2 through `additionalBrowserArgs` on the main window in
`tauri.conf.json`. Setting that field replaces wry's default arguments, so they are repeated:
`--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`.

## Consequences

- Idle RAM drops by ~80 MB and fits the budget; idle CPU drops too.
- Pages are rasterized and composited on the CPU. For our UI this is cheap, but a future heavy
  visual feature (charts with many points, large animations) should re-measure. If scrolling
  or animation ever stutters, `--disable-gpu-compositing` is the middle ground (162 MB).
- Re-check after WebView2 runtime updates; the numbers above depend on the runtime and driver.
