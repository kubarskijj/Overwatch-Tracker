import { describe, expect, it } from 'vitest';
import type { ApiError, HeroMeta, MapMeta } from '$lib/api';
import { needsInitialRefresh, screenState, type ScreenInput } from './screen';

const ENTRY: HeroMeta = {
  heroId: 'ana',
  role: 'support',
  winRate: 50,
  pickRate: 20,
  metaScore: 20,
  winRateDelta: null,
  pickRateDelta: null,
  lowSample: false,
};

const FRESH: MapMeta = { entries: [ENTRY], fetchedAt: '2026-12-03T10:00:00Z', isStale: false };
const STALE: MapMeta = { ...FRESH, isStale: true };
const NO_DATA: MapMeta = { entries: [], fetchedAt: null, isStale: false };
const NETWORK: ApiError = { kind: 'network', message: 'offline' };
const STORAGE: ApiError = { kind: 'storage', message: 'disk' };

function state(input: Partial<ScreenInput>) {
  return screenState({
    meta: null,
    error: null,
    refreshing: false,
    isCurrentPatch: true,
    ...input,
  });
}

describe('screenState', () => {
  it('shows nothing before the first local read', () => {
    expect(state({})).toEqual({ kind: 'pending', banner: null });
  });

  it('shows an error when even the local read failed', () => {
    expect(state({ error: STORAGE })).toEqual({
      kind: 'pending',
      banner: { kind: 'error', error: STORAGE, retryable: false, hasCache: false },
    });
  });

  it('shows fresh content without a banner', () => {
    expect(state({ meta: FRESH })).toEqual({ kind: 'content', banner: null });
  });

  it('warns about stale content', () => {
    expect(state({ meta: STALE })).toEqual({ kind: 'content', banner: { kind: 'stale' } });
  });

  it('keeps content and drops the stale warning while refreshing', () => {
    expect(state({ meta: STALE, refreshing: true })).toEqual({ kind: 'content', banner: null });
  });

  it('keeps cached content when a refresh fails', () => {
    expect(state({ meta: STALE, error: NETWORK })).toEqual({
      kind: 'content',
      banner: { kind: 'error', error: NETWORK, retryable: true, hasCache: true },
    });
  });

  it('shows the skeleton while the first fetch runs', () => {
    expect(state({ meta: NO_DATA, refreshing: true })).toEqual({ kind: 'loading' });
  });

  it('shows the empty state with a link to the latest patch for a past patch', () => {
    expect(state({ meta: NO_DATA, isCurrentPatch: false })).toEqual({
      kind: 'empty',
      banner: null,
      canShowLatest: true,
    });
  });

  it('shows the empty state with the error when the first fetch fails', () => {
    expect(state({ meta: NO_DATA, error: NETWORK })).toEqual({
      kind: 'empty',
      banner: { kind: 'error', error: NETWORK, retryable: true, hasCache: false },
      canShowLatest: false,
    });
  });
});

describe('needsInitialRefresh', () => {
  it('fetches the current patch when it was never fetched', () => {
    expect(needsInitialRefresh(NO_DATA, true)).toBe(true);
  });

  it('never fetches a past patch: the source only has current stats', () => {
    expect(needsInitialRefresh(NO_DATA, false)).toBe(false);
  });

  it('does not refresh data that exists, even when stale', () => {
    expect(needsInitialRefresh(STALE, true)).toBe(false);
  });
});
