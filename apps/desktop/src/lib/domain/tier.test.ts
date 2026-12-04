import { describe, expect, it } from 'vitest';
import { assignTiers, tierForPercentile } from './tier';

describe('tierForPercentile', () => {
  it.each([
    [0, 'S'],
    [0.099, 'S'],
    [0.1, 'A'],
    [0.299, 'A'],
    [0.3, 'B'],
    [0.699, 'B'],
    [0.7, 'C'],
    [0.899, 'C'],
    [0.9, 'D'],
    [0.999, 'D'],
  ] as const)('maps %d to %s', (percentile, tier) => {
    expect(tierForPercentile(percentile)).toBe(tier);
  });
});

describe('assignTiers', () => {
  it('returns an empty list for no heroes', () => {
    expect(assignTiers([])).toEqual([]);
  });

  it('makes a single hero S', () => {
    expect(assignTiers([42])).toEqual(['S']);
  });

  it('splits ten distinct scores 1/2/4/2/1', () => {
    const scores = [10, 9, 8, 7, 6, 5, 4, 3, 2, 1];
    expect(assignTiers(scores)).toEqual(['S', 'A', 'A', 'B', 'B', 'B', 'B', 'C', 'C', 'D']);
  });

  it('keeps the input order', () => {
    expect(assignTiers([1, 10, 5, 3, 8])).toEqual(['C', 'S', 'B', 'B', 'A']);
  });

  it('gives tied scores the same, better tier', () => {
    expect(assignTiers([10, 9, 9, 9, 1])).toEqual(['S', 'A', 'A', 'A', 'C']);
  });

  it('makes every hero S when all scores tie', () => {
    expect(assignTiers([5, 5, 5])).toEqual(['S', 'S', 'S']);
  });

  it('handles negative scores', () => {
    expect(assignTiers([-1, -3, -2, -4])).toEqual(['S', 'B', 'A', 'C']);
  });
});
