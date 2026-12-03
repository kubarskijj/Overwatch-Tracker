import { describe, expect, it } from 'vitest';
import { formatAge, formatDate, formatDateTime } from './dates';

const NOW = new Date('2026-12-03T12:00:00Z');

function ago(ms: number): string {
  return new Date(NOW.getTime() - ms).toISOString();
}

const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;

describe('formatAge', () => {
  it.each([
    [0, 'this minute'],
    [59 * 1000, 'this minute'],
    [5 * MINUTE, '5 min. ago'],
    [59 * MINUTE, '59 min. ago'],
    [HOUR, '1 hr. ago'],
    [2 * HOUR + 59 * MINUTE, '2 hr. ago'],
    [47 * HOUR, '47 hr. ago'],
    [48 * HOUR, '2 days ago'],
    [10 * 24 * HOUR, '10 days ago'],
  ])('formats an age of %d ms as %s', (ageMs, expected) => {
    expect(formatAge(ago(ageMs), NOW, 'en')).toBe(expected);
  });

  it('treats a time in the future as now', () => {
    expect(formatAge(ago(-HOUR), NOW, 'en')).toBe('this minute');
  });

  it('uses the given locale', () => {
    expect(formatAge(ago(2 * HOUR), NOW, 'uk')).toContain('2');
    expect(formatAge(ago(2 * HOUR), NOW, 'uk')).not.toBe(formatAge(ago(2 * HOUR), NOW, 'en'));
  });
});

describe('formatDate', () => {
  it('formats an API date in the locale without shifting the day', () => {
    expect(formatDate('2026-11-18', 'en')).toBe('Nov 18, 2026');
    expect(formatDate('2026-01-01', 'en')).toBe('Jan 1, 2026');
  });
});

describe('formatDateTime', () => {
  it('formats a timestamp with date and time', () => {
    expect(formatDateTime('2026-12-03T09:05:00Z', 'en', 'UTC')).toBe('Dec 3, 2026, 9:05 AM');
  });
});
