import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// Shapes follow the Catalog types in docs/api.md; values are checked, not only parsed.
const ROLES = ['tank', 'damage', 'support'];
const MAP_MODES = ['control', 'escort', 'hybrid', 'push', 'flashpoint', 'clash'];
const KEBAB_CASE_ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const ISO_DATE = /^\d{4}-\d{2}-\d{2}$/;

function readJson(relativePath: string): unknown {
  return JSON.parse(readFileSync(new URL(relativePath, import.meta.url), 'utf8'));
}

function readStaticRecords(fileName: string): Record<string, unknown>[] {
  const data = readJson(`../../../data/static/${fileName}`);
  if (!Array.isArray(data)) throw new Error(`${fileName} must be an array`);
  return data as Record<string, unknown>[];
}

function expectUniqueIds(records: Record<string, unknown>[]): void {
  const ids = records.map((record) => record.id);
  expect(new Set(ids).size).toBe(ids.length);
  for (const id of ids) expect(id).toMatch(KEBAB_CASE_ID);
}

describe('data/static/heroes.json', () => {
  const heroes = readStaticRecords('heroes.json');

  it('has valid heroes with unique ids', () => {
    expect(heroes.length).toBeGreaterThan(0);
    expectUniqueIds(heroes);
    for (const hero of heroes) {
      expect(Object.keys(hero).sort()).toEqual(['id', 'name', 'portraitUrl', 'role']);
      expect(hero.name).toBeTypeOf('string');
      expect(ROLES).toContain(hero.role);
      expect(hero.portraitUrl).toMatch(/^https:\/\//);
    }
  });

  it('covers every hero in the recorded stats response', () => {
    const stats = readJson('../src-tauri/tests/fixtures/overfast/stats_pc_comp_eu_all_maps.json');
    const statsHeroIds = (stats as { hero: string }[]).map((entry) => entry.hero);
    const heroIds = heroes.map((hero) => hero.id);
    expect(heroIds).toEqual(expect.arrayContaining(statsHeroIds));
  });
});

describe('data/static/maps.json', () => {
  const maps = readStaticRecords('maps.json');

  it('has valid role-queue maps with unique ids', () => {
    expect(maps.length).toBeGreaterThan(0);
    expectUniqueIds(maps);
    for (const map of maps) {
      expect(Object.keys(map).sort()).toEqual(['id', 'mode', 'name']);
      expect(map.name).toBeTypeOf('string');
      expect(MAP_MODES).toContain(map.mode);
    }
  });
});

describe('data/static/patches.json', () => {
  const patches = readStaticRecords('patches.json');

  it('has valid patches, newest first', () => {
    expect(patches.length).toBeGreaterThan(0);
    for (const patch of patches) {
      expect(Object.keys(patch).sort()).toEqual(['notes', 'releasedAt', 'version']);
      expect(patch.releasedAt).toMatch(ISO_DATE);
      expect(patch.notes).toBeTypeOf('string');
      // Versions are named after the release date, e.g. "2026.11.03".
      expect(patch.version).toBe(String(patch.releasedAt).replaceAll('-', '.'));
    }
    const dates = patches.map((patch) => String(patch.releasedAt));
    expect(dates).toEqual([...dates].sort().reverse());
    expect(new Set(dates).size).toBe(dates.length);
  });
});
