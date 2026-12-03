import { en, type MessageKey, type Messages } from './en';
import { uk } from './uk';

export type { MessageKey, Messages };

const DICTIONARIES = { en, uk } as const satisfies Record<string, Messages>;

export type Locale = keyof typeof DICTIONARIES;

export const LOCALES = Object.keys(DICTIONARIES) as Locale[];
export const DEFAULT_LOCALE: Locale = 'en';

/** Values for `{name}` placeholders. */
export type MessageParams = Readonly<Record<string, string | number>>;

export type Translate = (key: MessageKey, params?: MessageParams) => string;

const PLACEHOLDER = /\{(\w+)\}/g;

export function isLocale(value: string): value is Locale {
  return Object.hasOwn(DICTIONARIES, value);
}

/**
 * First supported locale from a preference list such as `navigator.languages`
 * (`"uk-UA"` matches `uk`); `DEFAULT_LOCALE` when none matches.
 */
export function detectLocale(preferred: readonly string[]): Locale {
  const match = preferred.map((tag) => tag.split('-')[0]?.toLowerCase() ?? '').find(isLocale);
  return match ?? DEFAULT_LOCALE;
}

/**
 * A `t(key, params)` bound to one locale. Placeholders without a value stay as `{name}`,
 * so a missing parameter is visible in the UI instead of silently empty.
 */
export function createTranslator(locale: Locale): Translate {
  const messages = DICTIONARIES[locale];
  return (key, params) => {
    const message = messages[key];
    if (!params) return message;
    return message.replace(PLACEHOLDER, (placeholder, name: string) =>
      Object.hasOwn(params, name) ? String(params[name]) : placeholder,
    );
  };
}
