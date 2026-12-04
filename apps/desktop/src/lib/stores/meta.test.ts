import { describe, expect, it, vi } from 'vitest';
import type { MapMeta, MetaQuery } from '$lib/api';
import { MetaStore, type MetaApi, type MetaTarget } from './meta.svelte';

const QUERY: MetaQuery = {
  patch: '2026.11.05',
  mapId: 'ilios',
  rankTier: 'all',
  input: 'pc',
  region: 'europe',
};
const NO_DATA: MapMeta = { entries: [], fetchedAt: null, isStale: false };
const FETCHED: MapMeta = { entries: [], fetchedAt: '2026-12-03T10:00:00Z', isStale: false };

function deferred<T>() {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((done) => (resolve = done));
  return { promise, resolve };
}

function setup(api: Partial<MetaApi>, target: MetaTarget = { query: QUERY, isCurrentPatch: true }) {
  const fullApi: MetaApi = {
    getMapMeta: vi.fn(async () => FETCHED),
    refreshStats: vi.fn(async () => undefined),
    ...api,
  };
  const current = { target: target as MetaTarget | null };
  return { store: new MetaStore(() => current.target, fullApi), api: fullApi, current };
}

describe('MetaStore.load', () => {
  it('stores the loaded meta and clears the error', async () => {
    const { store } = setup({});
    store.error = { kind: 'network', message: 'old' };
    await store.load();
    expect(store.meta).toEqual(FETCHED);
    expect(store.error).toBeNull();
  });

  it('does nothing without a selection', async () => {
    const { store, api, current } = setup({});
    current.target = null;
    await store.load();
    expect(api.getMapMeta).not.toHaveBeenCalled();
  });

  it('keeps only the answer of the latest call', async () => {
    const slow = deferred<MapMeta>();
    const fast: MapMeta = { ...FETCHED, fetchedAt: '2026-12-03T11:00:00Z' };
    const getMapMeta = vi.fn().mockReturnValueOnce(slow.promise).mockResolvedValueOnce(fast);
    const { store } = setup({ getMapMeta });
    const first = store.load();
    await store.load();
    slow.resolve(FETCHED);
    await first;
    expect(store.meta).toEqual(fast);
  });

  it('turns a failed read into an ApiError', async () => {
    const { store } = setup({ getMapMeta: vi.fn().mockRejectedValue(new Error('disk')) });
    await store.load();
    expect(store.error).toEqual({ kind: 'internal', message: 'disk' });
  });

  it('fetches a map of the current patch that was never fetched', async () => {
    const getMapMeta = vi.fn().mockResolvedValueOnce(NO_DATA).mockResolvedValueOnce(FETCHED);
    const { store, api } = setup({ getMapMeta });
    await store.load();
    expect(api.refreshStats).toHaveBeenCalledTimes(1);
    expect(store.meta).toEqual(FETCHED);
  });

  it('never fetches a past patch', async () => {
    const { store, api } = setup(
      { getMapMeta: vi.fn(async () => NO_DATA) },
      { query: QUERY, isCurrentPatch: false },
    );
    await store.load();
    expect(api.refreshStats).not.toHaveBeenCalled();
  });
});

describe('MetaStore.refresh', () => {
  it('fetches, reloads and resets the refreshing flag', async () => {
    const { store, api } = setup({});
    await store.refresh();
    expect(api.refreshStats).toHaveBeenCalledTimes(1);
    expect(api.getMapMeta).toHaveBeenCalledTimes(1);
    expect(store.refreshing).toBe(false);
  });

  it('ignores a second refresh while one is running', async () => {
    const running = deferred<undefined>();
    const { store, api } = setup({ refreshStats: vi.fn(() => running.promise) });
    const first = store.refresh();
    await store.refresh();
    running.resolve(undefined);
    await first;
    expect(api.refreshStats).toHaveBeenCalledTimes(1);
  });

  it('keeps the meta and reports the error when the fetch fails', async () => {
    const offline = { kind: 'network', message: 'offline' };
    const { store } = setup({ refreshStats: vi.fn().mockRejectedValue(offline) });
    await store.load();
    await store.refresh();
    expect(store.meta).toEqual(FETCHED);
    expect(store.error).toEqual(offline);
    expect(store.refreshing).toBe(false);
  });
});
