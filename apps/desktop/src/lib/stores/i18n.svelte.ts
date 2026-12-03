import {
  createTranslator,
  DEFAULT_LOCALE,
  detectLocale,
  type Locale,
  type Translate,
} from '$lib/i18n';

/** Current UI language and its translator; components read `i18n.t`. */
export class I18nStore {
  locale = $state<Locale>(DEFAULT_LOCALE);
  readonly t: Translate = $derived(createTranslator(this.locale));

  constructor(locale: Locale = DEFAULT_LOCALE) {
    this.locale = locale;
  }
}

function systemLocale(): Locale {
  return typeof navigator === 'undefined' ? DEFAULT_LOCALE : detectLocale(navigator.languages);
}

/** The app-wide language, taken from the system until a language setting exists. */
export const i18n = new I18nStore(systemLocale());
