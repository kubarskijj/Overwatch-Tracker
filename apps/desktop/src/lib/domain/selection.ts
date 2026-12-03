import type { Catalog, Input, MetaQuery, RankTier, Region, StatsFilters } from '$lib/api';

/** What the user is looking at: one patch, one map and the stats filters. */
export type Selection = MetaQuery;

/** Selector options, in display order. */
export const RANK_TIERS: readonly RankTier[] = [
  'all',
  'bronze',
  'silver',
  'gold',
  'platinum',
  'emerald',
  'diamond',
  'master',
  'grandmaster',
];
export const INPUTS: readonly Input[] = ['pc', 'console'];
export const REGIONS: readonly Region[] = ['europe', 'americas', 'asia'];

/** Filters on first launch. Region has no "all" in the source, so it defaults to Europe (ADR 0001). */
export const DEFAULT_FILTERS: StatsFilters = { rankTier: 'all', input: 'pc', region: 'europe' };

function knownOr<T extends string>(value: unknown, known: readonly T[], fallback: T): T {
  return known.find((candidate) => candidate === value) ?? fallback;
}

function fieldsOf(saved: unknown): Partial<Record<keyof Selection, unknown>> {
  return typeof saved === 'object' && saved !== null ? saved : {};
}

/**
 * The selection to show on start: each saved value is kept only if it is still valid for the
 * catalog, otherwise it falls back to the latest patch, the first map or the default filter.
 * `saved` is whatever was persisted, so any shape is accepted.
 * Returns null when the catalog has no patches or no maps.
 */
export function resolveSelection(saved: unknown, catalog: Catalog): Selection | null {
  const latestPatch = catalog.patches[0];
  const firstMap = catalog.maps[0];
  if (!latestPatch || !firstMap) return null;

  const fields = fieldsOf(saved);
  const versions = catalog.patches.map((patch) => patch.version);
  const mapIds = catalog.maps.map((map) => map.id);
  return {
    patch: knownOr(fields.patch, versions, latestPatch.version),
    mapId: knownOr(fields.mapId, mapIds, firstMap.id),
    rankTier: knownOr(fields.rankTier, RANK_TIERS, DEFAULT_FILTERS.rankTier),
    input: knownOr(fields.input, INPUTS, DEFAULT_FILTERS.input),
    region: knownOr(fields.region, REGIONS, DEFAULT_FILTERS.region),
  };
}
