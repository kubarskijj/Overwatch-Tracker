import type { Catalog } from '$lib/api';
import { resolveSelection, type Selection } from '$lib/domain/selection';

/** Versioned, so a future change of the saved shape can start clean instead of misreading it. */
export const SELECTION_STORAGE_KEY = 'ow-meta.selection.v1';

export type SelectionStorage = Pick<Storage, 'getItem' | 'setItem'>;

function readSaved(storage: SelectionStorage | undefined): unknown {
  const raw = storage?.getItem(SELECTION_STORAGE_KEY);
  if (!raw) return null;
  try {
    return JSON.parse(raw);
  } catch {
    // A corrupted value is treated as nothing saved; resolveSelection falls back to defaults.
    return null;
  }
}

/** Selected patch, map and filters; persisted between launches (DESIGN.md → Interaction). */
export class SelectionStore {
  /** Null until `restore` runs with a catalog that has patches and maps. */
  current = $state<Selection | null>(null);

  readonly #storage: SelectionStorage | undefined;

  constructor(storage?: SelectionStorage) {
    this.#storage = storage;
  }

  /** Restores the saved selection, corrected against the catalog. Call once the catalog loads. */
  restore(catalog: Catalog): void {
    this.current = resolveSelection(readSaved(this.#storage), catalog);
  }

  /** Changes part of the selection and saves it. Ignored before `restore`. */
  update(change: Partial<Selection>): void {
    if (!this.current) return;
    this.current = { ...this.current, ...change };
    this.#save(this.current);
  }

  #save(selection: Selection): void {
    try {
      this.#storage?.setItem(SELECTION_STORAGE_KEY, JSON.stringify(selection));
    } catch {
      // Storage full or disabled: the selection still works for this session, so keep going.
    }
  }
}

function browserStorage(): SelectionStorage | undefined {
  return typeof window === 'undefined' ? undefined : window.localStorage;
}

/** The app-wide selection. */
export const selection = new SelectionStore(browserStorage());
