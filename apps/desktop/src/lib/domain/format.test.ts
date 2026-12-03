import { describe, expect, it } from 'vitest';
import { formatDelta, formatRate, NO_DELTA } from './format';

describe('formatRate', () => {
  it.each([
    [54.1, '54.1%'],
    [54.06, '54.1%'],
    [50, '50.0%'],
    [0, '0.0%'],
    [100, '100.0%'],
    [3.04, '3.0%'],
  ])('formats %d as %s', (rate, expected) => {
    expect(formatRate(rate)).toBe(expected);
  });
});

describe('formatDelta', () => {
  it.each([
    [1.2, '+1.2'],
    [1.25, '+1.3'],
    [-0.8, '−0.8'],
    [-12.34, '−12.3'],
    [0, '0.0'],
    [0.04, '0.0'],
    [-0.04, '0.0'],
  ])('formats %d as %s', (delta, expected) => {
    expect(formatDelta(delta)).toBe(expected);
  });

  it('shows a dash when there is no previous patch', () => {
    expect(formatDelta(null)).toBe(NO_DELTA);
  });
});
