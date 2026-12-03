import type { GameMap, MapMode } from '$lib/api';

export interface MapGroup {
  mode: MapMode;
  maps: GameMap[];
}

/** Lower case without diacritics, so "esperanca" finds "Esperança". */
function normalize(text: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLowerCase()
    .trim();
}

/**
 * Maps whose name contains `query`, grouped by mode. Groups and maps keep the catalog order
 * (sorted by mode, then name); groups left without maps are dropped.
 */
export function groupMaps(maps: readonly GameMap[], query: string): MapGroup[] {
  const needle = normalize(query);
  const groups = new Map<MapMode, GameMap[]>();
  for (const map of maps) {
    if (!normalize(map.name).includes(needle)) continue;
    const group = groups.get(map.mode);
    if (group) group.push(map);
    else groups.set(map.mode, [map]);
  }
  return [...groups].map(([mode, groupMaps]) => ({ mode, maps: groupMaps }));
}
