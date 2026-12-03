import { describe, expect, it } from 'vitest';
import type { GameMap } from '$lib/api';
import { groupMaps } from './maps';

const MAPS: GameMap[] = [
  { id: 'busan', name: 'Busan', mode: 'control' },
  { id: 'ilios', name: 'Ilios', mode: 'control' },
  { id: 'dorado', name: 'Dorado', mode: 'escort' },
  { id: 'esperanca', name: 'Esperança', mode: 'push' },
  { id: 'kings-row', name: 'King’s Row', mode: 'hybrid' },
];

function ids(query: string): string[][] {
  return groupMaps(MAPS, query).map((group) => group.maps.map((map) => map.id));
}

describe('groupMaps', () => {
  it('groups all maps by mode in catalog order when the query is empty', () => {
    expect(groupMaps(MAPS, '').map((group) => group.mode)).toEqual([
      'control',
      'escort',
      'push',
      'hybrid',
    ]);
    expect(ids('')).toEqual([['busan', 'ilios'], ['dorado'], ['esperanca'], ['kings-row']]);
  });

  it('filters by name, ignoring case and surrounding spaces', () => {
    expect(ids('  IL ')).toEqual([['ilios']]);
  });

  it('matches inside a name', () => {
    expect(ids('ra')).toEqual([['dorado'], ['esperanca']]);
  });

  it('ignores diacritics', () => {
    expect(ids('esperanca')).toEqual([['esperanca']]);
  });

  it('drops groups without matches and returns nothing when no map matches', () => {
    expect(ids('zzz')).toEqual([]);
  });

  it('handles an empty catalog', () => {
    expect(groupMaps([], 'a')).toEqual([]);
  });
});
