// The only module that talks to the backend. Components and stores import from `$lib/api`.
import { call } from './client';
import type { AppInfo, Catalog, MapMeta, MetaQuery, RefreshRequest, RefreshResult } from './types';

export * from './types';
export { isApiError, toApiError } from './errors';

export function getAppInfo(): Promise<AppInfo> {
  return call('get_app_info', undefined);
}

/** Heroes, maps and patches. Local DB only. */
export function getCatalog(): Promise<Catalog> {
  return call('get_catalog', undefined);
}

/** Meta for one map and filters. Local DB only, never network. */
export function getMapMeta(query: MetaQuery): Promise<MapMeta> {
  return call('get_map_meta', { query });
}

/** Fetches fresh stats for the current patch and saves a snapshot. The only network call. */
export function refreshStats(request: RefreshRequest): Promise<RefreshResult> {
  return call('refresh_stats', { request });
}
