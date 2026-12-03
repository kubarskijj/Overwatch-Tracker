import { describe, expect, it } from 'vitest';
import type { Hero, HeroMeta, Role } from '$lib/api';
import { buildRoleRows } from './meta';

function hero(id: string, role: Role): Hero {
  return { id, name: id.toUpperCase(), role, portraitUrl: `${id}.png` };
}

function meta(heroId: string, role: Role, metaScore: number): HeroMeta {
  return {
    heroId,
    role,
    winRate: 50,
    pickRate: 10,
    metaScore,
    winRateDelta: null,
    pickRateDelta: null,
    lowSample: false,
  };
}

const HEROES = [hero('ana', 'support'), hero('mercy', 'support'), hero('dva', 'tank')];

describe('buildRoleRows', () => {
  it('keeps only the role, best meta score first', () => {
    const entries = [
      meta('dva', 'tank', 9),
      meta('mercy', 'support', 3),
      meta('ana', 'support', 7),
    ];
    const rows = buildRoleRows(entries, HEROES, 'support');
    expect(rows.map((row) => row.hero.id)).toEqual(['ana', 'mercy']);
  });

  it('assigns tiers within the role', () => {
    const entries = [
      meta('dva', 'tank', 99),
      meta('ana', 'support', 7),
      meta('mercy', 'support', 3),
    ];
    expect(buildRoleRows(entries, HEROES, 'support').map((row) => row.tier)).toEqual(['S', 'B']);
    expect(buildRoleRows(entries, HEROES, 'tank').map((row) => row.tier)).toEqual(['S']);
  });

  it('joins the hero from the catalog and skips unknown heroes', () => {
    const entries = [meta('ana', 'support', 5), meta('new-hero', 'support', 9)];
    const rows = buildRoleRows(entries, HEROES, 'support');
    expect(rows).toHaveLength(1);
    expect(rows[0]?.hero.name).toBe('ANA');
    expect(rows[0]?.meta.metaScore).toBe(5);
  });

  it('returns no rows when the role has no entries', () => {
    expect(buildRoleRows([], HEROES, 'damage')).toEqual([]);
  });
});
