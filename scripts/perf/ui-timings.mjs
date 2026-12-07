// Measures the UI budgets of a release build: cold start, map switch and patch switch.
//
// Usage (repo root, after `pnpm build` and one refresh so the DB has data):
//   node scripts/perf/ui-timings.mjs [path/to/ow-meta.exe]
//
// The app runs with a throwaway WebView2 profile and a DevTools port. Startup is read back from
// buffered performance entries, and the port is not touched for the first seconds: polling it
// while WebView2 starts slows the start by ~0.5 s.
import { spawn, execSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const EXE =
  process.argv[2] ?? "apps/desktop/src-tauri/target/release/ow-meta.exe";
const PORT = 9333;
/** Same arguments as `additionalBrowserArgs` in tauri.conf.json, plus the DevTools port. */
const BROWSER_ARGS = `--disable-gpu --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port=${PORT}`;
const STARTUP_SETTLE_MS = 4000;
const STARTUP_RUNS = 5;
const QUIET_MS = 500;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const median = (values) =>
  [...values].sort((a, b) => a - b)[values.length >> 1];
const summary = (values) => {
  const sorted = [...values].sort((a, b) => a - b);
  return `median ${median(sorted)} ms, p90 ${sorted[Math.floor(sorted.length * 0.9)]} ms, max ${sorted.at(-1)} ms (n=${sorted.length})`;
};

/** Starts the app and returns a CDP `evaluate` bound to its page, plus a `close`. */
async function launch(profile) {
  const spawnedAt = Date.now();
  const child = spawn(EXE, [], {
    env: {
      ...process.env,
      WEBVIEW2_USER_DATA_FOLDER: profile,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: BROWSER_ARGS,
    },
    stdio: "ignore",
  });
  await sleep(STARTUP_SETTLE_MS);
  const page = await findPage();
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve) => (ws.onopen = resolve));
  let nextId = 0;
  const pending = new Map();
  ws.onmessage = (event) => {
    const message = JSON.parse(event.data);
    pending.get(message.id)?.(message.result?.result?.value);
    pending.delete(message.id);
  };
  const evaluate = (expression) =>
    new Promise((resolve) => {
      const id = ++nextId;
      pending.set(id, resolve);
      const params = { expression, awaitPromise: true, returnByValue: true };
      ws.send(JSON.stringify({ id, method: "Runtime.evaluate", params }));
    });
  const close = () => {
    ws.close();
    execSync(`taskkill /PID ${child.pid} /T /F`, { stdio: "ignore" });
  };
  return { spawnedAt, evaluate, close };
}

async function findPage() {
  for (;;) {
    try {
      const targets = await (
        await fetch(`http://127.0.0.1:${PORT}/json`)
      ).json();
      const page = targets.find((target) => target.type === "page");
      if (page) return page;
    } catch {
      // DevTools endpoint not up yet.
    }
    await sleep(50);
  }
}

/** Launch → the meta of the first map is painted (its map heading is the LCP element). */
async function measureStartup(profile) {
  const app = await launch(profile);
  const page = JSON.parse(
    await app.evaluate(`new Promise(resolve => {
      const meta = performance.getEntriesByType('resource').find(r => r.name.includes('get_map_meta'));
      new PerformanceObserver(list => resolve(JSON.stringify({
        origin: performance.timeOrigin,
        metaEnd: meta?.responseEnd ?? null,
        lcp: list.getEntries().at(-1).startTime,
        rows: document.querySelectorAll('li.row').length,
      }))).observe({ type: 'largest-contentful-paint', buffered: true });
    })`),
  );
  app.close();
  await sleep(1000);
  const navigation = page.origin - app.spawnedAt;
  return {
    navigation: Math.round(navigation),
    metaLoaded:
      page.metaEnd === null ? null : Math.round(navigation + page.metaEnd),
    painted: Math.round(navigation + page.lcp),
    rows: page.rows,
  };
}

/** Click → the DOM is quiet again; the result is the time of the last mutation. */
const SETTLE_IN_PAGE = `
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  async function settle(action) {
    await sleep(300);
    let last = null;
    const observer = new MutationObserver(() => { last = performance.now(); });
    observer.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
    const start = performance.now();
    action();
    while (performance.now() - (last ?? start) < ${QUIET_MS}) await sleep(50);
    observer.disconnect();
    return last === null ? null : Math.round(last - start);
  }`;

async function measureMapSwitches(app) {
  return JSON.parse(
    await app.evaluate(`(async () => {
      ${SETTLE_IN_PAGE}
      const maps = [...document.querySelectorAll('button.map')];
      const out = [];
      for (let i = 1; i <= maps.length; i++) out.push(await settle(() => maps[i % maps.length].click()));
      return JSON.stringify(out);
    })()`),
  );
}

async function measurePatchSwitches(app) {
  return JSON.parse(
    await app.evaluate(`(async () => {
      ${SETTLE_IN_PAGE}
      const select = [...document.querySelectorAll('select')]
        .find(s => [...s.options].some(o => /^\\d{4}\\.\\d{2}\\.\\d{2}$/.test(o.value)));
      const patches = [...select.options].map(o => o.value);
      const out = [];
      for (let i = 1; i <= patches.length * 3; i++) {
        const patch = patches[i % patches.length];
        const ms = await settle(() => {
          select.value = patch;
          select.dispatchEvent(new Event('change', { bubbles: true }));
        });
        out.push([patch, ms, document.querySelectorAll('li.row').length]);
      }
      return JSON.stringify(out);
    })()`),
  );
}

const profile = mkdtempSync(join(tmpdir(), "ow-meta-perf-"));
try {
  console.log(
    "Cold start, launch → meta painted (first run uses a fresh WebView2 profile):",
  );
  for (let run = 1; run <= STARTUP_RUNS; run++)
    console.log(`  run ${run}:`, await measureStartup(profile));

  const app = await launch(profile);
  // The first pass may fetch maps that were never fetched; only the second one is served from the DB.
  await measureMapSwitches(app);
  const maps = (await measureMapSwitches(app)).filter((ms) => ms !== null);
  console.log(`Map switch, click → settled: ${summary(maps)}`);
  const patches = await measurePatchSwitches(app);
  const withData = patches.filter(([, , rows]) => rows > 0).map(([, ms]) => ms);
  const empty = patches.filter(([, , rows]) => rows === 0).map(([, ms]) => ms);
  console.log(
    `Patch switch to a patch with data: ${withData.length ? summary(withData) : "none"}`,
  );
  console.log(
    `Patch switch to a patch without data: ${empty.length ? summary(empty) : "none"}`,
  );
  app.close();
} finally {
  // WebView2 child processes release the profile a moment after the tree is killed.
  rmSync(profile, {
    recursive: true,
    force: true,
    maxRetries: 10,
    retryDelay: 500,
  });
}
