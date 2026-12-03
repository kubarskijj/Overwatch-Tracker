const MINUTE_MS = 60 * 1000;
const HOUR_MS = 60 * MINUTE_MS;
const DAY_MS = 24 * HOUR_MS;
/** Up to this age the text stays in hours ("30 hr. ago"), so a day-old snapshot is still precise. */
const MAX_HOURS_SHOWN = 48;

/**
 * How long ago `fetchedAt` was, in the given locale: "5 min. ago", "2 hr. ago", "3 days ago".
 * Uses Intl, so no strings are needed in the dictionaries. A time in the future counts as now.
 */
export function formatAge(fetchedAt: string, now: Date, locale: string): string {
  const ageMs = Math.max(0, now.getTime() - new Date(fetchedAt).getTime());
  const format = new Intl.RelativeTimeFormat(locale, { numeric: 'auto', style: 'short' });
  if (ageMs < HOUR_MS) return format.format(-Math.floor(ageMs / MINUTE_MS), 'minute');
  if (ageMs < MAX_HOURS_SHOWN * HOUR_MS) return format.format(-Math.floor(ageMs / HOUR_MS), 'hour');
  return format.format(-Math.floor(ageMs / DAY_MS), 'day');
}

/** A "YYYY-MM-DD" date from the API in the given locale, e.g. "Nov 18, 2026". */
export function formatDate(isoDate: string, locale: string): string {
  // The API date has no time zone; reading and printing it as UTC keeps the same calendar day.
  return new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeZone: 'UTC' }).format(
    new Date(`${isoDate}T00:00:00Z`),
  );
}

/** A timestamp from the API (RFC 3339) in the given locale and the local time zone. */
export function formatDateTime(timestamp: string, locale: string, timeZone?: string): string {
  return new Intl.DateTimeFormat(locale, {
    dateStyle: 'medium',
    timeStyle: 'short',
    timeZone,
  }).format(new Date(timestamp));
}
