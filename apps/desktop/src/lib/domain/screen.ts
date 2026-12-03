import type { ApiError, ApiErrorKind, MapMeta } from '$lib/api';

/** A message above the content (DESIGN.md → States). */
export type Banner =
  { kind: 'stale' } | { kind: 'error'; error: ApiError; retryable: boolean; hasCache: boolean };

/** What the meta area shows. */
export type ScreenState =
  /** Nothing loaded yet: local reads are fast, so show nothing rather than flash a skeleton. */
  | { kind: 'pending'; banner: Banner | null }
  /** No stats yet and they are being fetched: skeleton rows + "Loading stats…". */
  | { kind: 'loading' }
  | { kind: 'content'; banner: Banner | null }
  /** No stats for this map and patch; a past patch can link to the latest one. */
  | { kind: 'empty'; banner: Banner | null; canShowLatest: boolean };

export interface ScreenInput {
  meta: MapMeta | null;
  error: ApiError | null;
  refreshing: boolean;
  isCurrentPatch: boolean;
}

/** Errors that a new refresh may fix; the others are bugs or local problems. */
const RETRYABLE_ERRORS: readonly ApiErrorKind[] = [
  'network',
  'rate-limited',
  'source-unavailable',
  'source-format',
];

function errorBanner(error: ApiError, hasCache: boolean): Banner {
  return { kind: 'error', error, retryable: RETRYABLE_ERRORS.includes(error.kind), hasCache };
}

/** Picks the screen state from what is loaded; the States table in DESIGN.md, as code. */
export function screenState({ meta, error, refreshing, isCurrentPatch }: ScreenInput): ScreenState {
  const hasCache = (meta?.entries.length ?? 0) > 0;
  if (!meta) return { kind: 'pending', banner: error ? errorBanner(error, false) : null };
  if (!hasCache) {
    if (refreshing) return { kind: 'loading' };
    return {
      kind: 'empty',
      banner: error ? errorBanner(error, false) : null,
      canShowLatest: !isCurrentPatch,
    };
  }
  if (error) return { kind: 'content', banner: errorBanner(error, true) };
  if (meta.isStale && !refreshing) return { kind: 'content', banner: { kind: 'stale' } };
  return { kind: 'content', banner: null };
}

/**
 * First launch for this map: nothing was ever fetched for the current patch, so fetch it
 * without waiting for a click. Stale data is not refreshed automatically: the user decides.
 */
export function needsInitialRefresh(meta: MapMeta, isCurrentPatch: boolean): boolean {
  return isCurrentPatch && meta.fetchedAt === null;
}
