import { describe, expect, it } from 'vitest';
import { en } from './en';
import { createTranslator, DEFAULT_LOCALE, detectLocale, isLocale, LOCALES } from './index';
import { uk } from './uk';

const PLACEHOLDER = /\{\w+\}/g;

function placeholdersOf(message: string): string[] {
  return (message.match(PLACEHOLDER) ?? []).sort();
}

describe('createTranslator', () => {
  it('returns the message for the locale', () => {
    expect(createTranslator('en')('role.tank')).toBe('Tank');
    expect(createTranslator('uk')('role.tank')).toBe('Танк');
  });

  it('fills placeholders', () => {
    const t = createTranslator('en');
    expect(t('status.empty', { patch: '2026.11.18' })).toBe(
      'No stats for this map in patch 2026.11.18.',
    );
    expect(t('about.version', { version: 1 })).toBe('Version 1');
  });

  it('keeps a placeholder that has no value', () => {
    expect(createTranslator('en')('status.updatedAt', {})).toBe('Updated {time}');
  });

  it('ignores extra params', () => {
    expect(createTranslator('en')('role.tank', { unused: 'x' })).toBe('Tank');
  });
});

describe('detectLocale', () => {
  it('matches a region tag to its language', () => {
    expect(detectLocale(['uk-UA', 'en-US'])).toBe('uk');
  });

  it('takes the first supported language', () => {
    expect(detectLocale(['de-DE', 'en-GB', 'uk'])).toBe('en');
  });

  it('falls back to the default locale', () => {
    expect(detectLocale(['de-DE'])).toBe(DEFAULT_LOCALE);
    expect(detectLocale([])).toBe(DEFAULT_LOCALE);
  });
});

describe('isLocale', () => {
  it('accepts only supported locales', () => {
    expect(LOCALES.every(isLocale)).toBe(true);
    expect(isLocale('de')).toBe(false);
    expect(isLocale('toString')).toBe(false);
  });
});

describe('translations', () => {
  it('use the same placeholders as English', () => {
    for (const key of Object.keys(en) as (keyof typeof en)[]) {
      expect(placeholdersOf(uk[key]), key).toEqual(placeholdersOf(en[key]));
    }
  });

  it('have no empty messages', () => {
    for (const message of [...Object.values(en), ...Object.values(uk)]) {
      expect(message.trim()).not.toBe('');
    }
  });
});
