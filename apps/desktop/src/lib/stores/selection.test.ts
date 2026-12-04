import { describe, expect, it } from 'vitest';
import type { Catalog } from '$lib/api';
import { SELECTION_STORAGE_KEY, SelectionStore, type SelectionStorage } from './selection.svelte';

const CATALOG: Catalog = {
  heroes: [],
  maps: [
    { id: 'busan', name: 'Busan', mode: 'control' },
    { id: 'kings-row', name: "King's Row", mode: 'hybrid' },
  ],
  patches: [{ version: '2026.11.18', releasedAt: '2026-11-18', notes: '' }],
};

function memoryStorage(initial: Record<string, string> = {}): SelectionStorage & {
  items: Map<string, string>;
} {
  const items = new Map(Object.entries(initial));
  return {
    items,
    getItem: (key) => items.get(key) ?? null,
    setItem: (key, value) => void items.set(key, value),
  };
}

describe('SelectionStore', () => {
  it('is empty before restore and ignores updates', () => {
    const store = new SelectionStore(memoryStorage());
    store.update({ mapId: 'kings-row' });
    expect(store.current).toBeNull();
  });

  it('restores defaults when nothing is saved', () => {
    const store = new SelectionStore(memoryStorage());
    store.restore(CATALOG);
    expect(store.current).toMatchObject({ patch: '2026.11.18', mapId: 'busan', rankTier: 'all' });
  });

  it('restores what was saved', () => {
    const saved = JSON.stringify({ mapId: 'kings-row', rankTier: 'gold' });
    const store = new SelectionStore(memoryStorage({ [SELECTION_STORAGE_KEY]: saved }));
    store.restore(CATALOG);
    expect(store.current).toMatchObject({ mapId: 'kings-row', rankTier: 'gold' });
  });

  it('falls back to defaults when the saved value is corrupted', () => {
    const store = new SelectionStore(memoryStorage({ [SELECTION_STORAGE_KEY]: '{not json' }));
    store.restore(CATALOG);
    expect(store.current?.mapId).toBe('busan');
  });

  it('saves updates so the next launch restores them', () => {
    const storage = memoryStorage();
    const store = new SelectionStore(storage);
    store.restore(CATALOG);
    store.update({ mapId: 'kings-row', input: 'console' });

    const nextLaunch = new SelectionStore(storage);
    nextLaunch.restore(CATALOG);
    expect(nextLaunch.current).toEqual(store.current);
    expect(nextLaunch.current).toMatchObject({ mapId: 'kings-row', input: 'console' });
  });

  it('keeps working when storage fails', () => {
    const store = new SelectionStore({
      getItem: () => null,
      setItem: () => {
        throw new Error('QuotaExceededError');
      },
    });
    store.restore(CATALOG);
    store.update({ mapId: 'kings-row' });
    expect(store.current?.mapId).toBe('kings-row');
  });

  it('works without storage', () => {
    const store = new SelectionStore();
    store.restore(CATALOG);
    store.update({ region: 'asia' });
    expect(store.current?.region).toBe('asia');
  });
});
