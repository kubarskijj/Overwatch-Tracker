import { describe, expect, it } from 'vitest';
import type { Catalog } from '$lib/api';
import { DEFAULT_FILTERS, resolveSelection, type Selection } from './selection';

const CATALOG: Catalog = {
  heroes: [],
  maps: [
    { id: 'busan', name: 'Busan', mode: 'control' },
    { id: 'kings-row', name: "King's Row", mode: 'hybrid' },
  ],
  patches: [
    { version: '2026.11.18', releasedAt: '2026-11-18', notes: '' },
    { version: '2026.10.21', releasedAt: '2026-10-21', notes: '' },
  ],
};

const FALLBACK: Selection = { patch: '2026.11.18', mapId: 'busan', ...DEFAULT_FILTERS };

describe('resolveSelection', () => {
  it('keeps a valid saved selection', () => {
    const saved: Selection = {
      patch: '2026.10.21',
      mapId: 'kings-row',
      rankTier: 'diamond',
      input: 'console',
      region: 'asia',
    };
    expect(resolveSelection(saved, CATALOG)).toEqual(saved);
  });

  it.each([null, undefined, 'text', 42, []])(
    'falls back to latest patch, first map and default filters for %j',
    (saved) => {
      expect(resolveSelection(saved, CATALOG)).toEqual(FALLBACK);
    },
  );

  it('replaces only the values that are no longer valid', () => {
    const saved = {
      patch: '2025.01.01',
      mapId: 'removed-map',
      rankTier: 'champion',
      input: 'console',
      region: 42,
    };
    expect(resolveSelection(saved, CATALOG)).toEqual({ ...FALLBACK, input: 'console' });
  });

  it('ignores unknown fields', () => {
    expect(resolveSelection({ ...FALLBACK, theme: 'light' }, CATALOG)).toEqual(FALLBACK);
  });

  it('returns null when the catalog has no patches or no maps', () => {
    expect(resolveSelection(FALLBACK, { ...CATALOG, patches: [] })).toBeNull();
    expect(resolveSelection(FALLBACK, { ...CATALOG, maps: [] })).toBeNull();
  });
});
