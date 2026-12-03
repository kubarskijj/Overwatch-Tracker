/** Tier letters, best first. Shown as a badge next to each hero (DESIGN.md → Data presentation). */
export type Tier = 'S' | 'A' | 'B' | 'C' | 'D';

/**
 * Upper percentile bound (exclusive) of each tier, best first: S is the top 10 %, A the next 20 %,
 * B the next 40 %, C the next 20 %, D the remaining 10 %. Source: DESIGN.md.
 */
export const TIER_PERCENTILE_BOUNDS: readonly (readonly [Tier, number])[] = [
  ['S', 0.1],
  ['A', 0.3],
  ['B', 0.7],
  ['C', 0.9],
  ['D', 1],
];

/** Tier for a percentile in `[0, 1)`, where 0 is the best hero of the role. */
export function tierForPercentile(percentile: number): Tier {
  const match = TIER_PERCENTILE_BOUNDS.find(([, bound]) => percentile < bound);
  return match ? match[0] : 'D';
}

/**
 * Tiers for the meta scores of one role, returned in the same order as `scores`.
 *
 * A hero's percentile is the share of heroes ranked strictly above it (`higher / count`),
 * so the best hero is always S and equal scores always share a tier — the better one.
 */
export function assignTiers(scores: readonly number[]): Tier[] {
  const descending = [...scores].sort((a, b) => b - a);
  return scores.map((score) => {
    const higher = descending.findIndex((other) => other <= score);
    return tierForPercentile(higher / scores.length);
  });
}
