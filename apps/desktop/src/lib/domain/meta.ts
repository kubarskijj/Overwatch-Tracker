import type { Hero, HeroMeta, Role } from '$lib/api';
import { assignTiers, type Tier } from './tier';

/** Role columns, in display order. */
export const ROLES: readonly Role[] = ['tank', 'damage', 'support'];

/** One line of a role column: the hero, its stats and its tier within the role. */
export interface RoleRow {
  hero: Hero;
  meta: HeroMeta;
  tier: Tier;
}

/**
 * Rows of one role, best meta score first, with tiers assigned within the role.
 * Entries whose hero is missing from the catalog are skipped: there is nothing to show for them.
 */
export function buildRoleRows(
  entries: readonly HeroMeta[],
  heroes: readonly Hero[],
  role: Role,
): RoleRow[] {
  const heroesById = new Map(heroes.map((hero) => [hero.id, hero]));
  const rows = entries
    .filter((meta) => meta.role === role)
    .flatMap((meta) => {
      const hero = heroesById.get(meta.heroId);
      return hero ? [{ hero, meta }] : [];
    })
    .sort((a, b) => b.meta.metaScore - a.meta.metaScore);
  const tiers = assignTiers(rows.map((row) => row.meta.metaScore));
  return rows.map((row, index) => ({ ...row, tier: tiers[index] ?? 'D' }));
}
