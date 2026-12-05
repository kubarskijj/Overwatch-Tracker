import { describe, expect, it } from 'vitest';
import { isApiError } from '../errors';
import type { MetaQuery } from '../types';
import { createMockCommands } from './index';

const NOW = new Date('2026-12-02T12:00:00Z');
const HOUR_MS = 60 * 60 * 1000;
const FILTERS = { rankTier: 'all', input: 'pc', region: 'europe' } as const;

function query(mapId: string, patch = '2026.11.05'): MetaQuery {
  return { ...FILTERS, mapId, patch };
}

function createMock(now: () => Date = () => NOW) {
  return createMockCommands({ now, refreshDelayMs: 0 });
}

describe('mock get_map_meta', () => {
  it('returns fresh entries sorted by metaScore with deltas vs the previous patch', async () => {
    const meta = await createMock().get_map_meta({ query: query('kings-row') });

    expect(meta.isStale).toBe(false);
    expect(meta.fetchedAt).toBe(new Date(NOW.getTime() - HOUR_MS).toISOString());
    const scores = meta.entries.map((entry) => entry.metaScore);
    expect(scores).toEqual([...scores].sort((a, b) => b - a));

    const ana = meta.entries.find((entry) => entry.heroId === 'ana');
    expect(ana).toMatchObject({ role: 'support', pickRate: 29.1, pickRateDelta: 4.1 });
    const tracer = meta.entries.find((entry) => entry.heroId === 'tracer');
    expect(tracer).toMatchObject({ winRateDelta: null, pickRateDelta: null });
    // Same threshold as the backend: a pick rate under 2 %.
    expect(meta.entries.every((entry) => entry.lowSample === entry.pickRate < 2)).toBe(true);
  });

  it('marks an old snapshot of the current patch as stale', async () => {
    const meta = await createMock().get_map_meta({ query: query('ilios') });
    expect(meta.isStale).toBe(true);
    expect(meta.entries.every((entry) => entry.winRateDelta === null)).toBe(true);
  });

  it('never marks a past patch as stale', async () => {
    const meta = await createMock().get_map_meta({ query: query('kings-row', '2026.11.03') });
    expect(meta.isStale).toBe(false);
    expect(meta.entries.length).toBeGreaterThan(0);
  });

  it('returns no data, not an error, for a map without a snapshot', async () => {
    const meta = await createMock().get_map_meta({ query: query('dorado') });
    expect(meta).toEqual({ entries: [], fetchedAt: null, isStale: false });
  });

  it('rejects an unknown map or patch with invalid-input', async () => {
    const mock = createMock();
    for (const bad of [query('atlantis'), query('kings-row', '1999.01.01')]) {
      const error: unknown = await mock.get_map_meta({ query: bad }).catch((e: unknown) => e);
      expect(isApiError(error) && error.kind).toBe('invalid-input');
    }
  });
});

describe('mock refresh_stats', () => {
  it('creates a snapshot for a map without data, tagged with the current patch', async () => {
    const mock = createMock();
    const result = await mock.refresh_stats({ request: { ...FILTERS, mapId: 'dorado' } });

    expect(result).toEqual({ patch: '2026.11.05', fetchedAt: NOW.toISOString(), entriesSaved: 15 });
    const meta = await mock.get_map_meta({ query: query('dorado') });
    expect(meta.entries).toHaveLength(15);
  });

  it('makes a stale snapshot fresh again', async () => {
    const mock = createMock();
    await mock.refresh_stats({ request: { ...FILTERS, mapId: 'ilios' } });
    const meta = await mock.get_map_meta({ query: query('ilios') });
    expect(meta).toMatchObject({ isStale: false, fetchedAt: NOW.toISOString() });
  });
});
