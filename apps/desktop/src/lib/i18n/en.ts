/**
 * English UI strings: the default locale and the source of the key set.
 * `{name}` placeholders are filled by `t(key, params)`. Hero and map names are not translated.
 */
export const en = {
  'role.tank': 'Tank',
  'role.damage': 'Damage',
  'role.support': 'Support',

  'mode.control': 'Control',
  'mode.escort': 'Escort',
  'mode.hybrid': 'Hybrid',
  'mode.push': 'Push',
  'mode.flashpoint': 'Flashpoint',
  'mode.clash': 'Clash',

  'rank.all': 'All ranks',
  'rank.bronze': 'Bronze',
  'rank.silver': 'Silver',
  'rank.gold': 'Gold',
  'rank.platinum': 'Platinum',
  'rank.emerald': 'Emerald',
  'rank.diamond': 'Diamond',
  'rank.master': 'Master',
  'rank.grandmaster': 'Grandmaster',

  'input.pc': 'PC',
  'input.console': 'Console',

  'region.europe': 'Europe',
  'region.americas': 'Americas',
  'region.asia': 'Asia',

  'filter.patch': 'Patch',
  'filter.rank': 'Rank',
  'filter.input': 'Input',
  'filter.region': 'Region',

  'action.refresh': 'Refresh',
  'action.showLatestPatch': 'Show latest patch',
  'action.back': 'Back to meta',

  'maps.title': 'Maps',
  'maps.search': 'Search maps',
  'maps.noResults': 'No maps found',

  'stat.winRate': 'Win rate',
  'stat.pickRate': 'Pick rate',
  'stat.lowSample': 'Low sample size: treat with caution',
  'stat.fetchedAt': 'Fetched {time}',
  'tier.label': 'Tier {tier}',
  'roles.label': 'Roles',

  'status.loading': 'Loading stats…',
  'status.refreshing': 'Refreshing…',
  'status.updatedAt': 'Updated {time}',
  'status.stale': 'Stats are older than 6 hours.',
  'status.showingCached': 'Showing cached stats.',
  'status.empty': 'No stats for this map in patch {patch}.',

  'error.invalid-input': 'Invalid request.',
  'error.network': 'No connection.',
  'error.rate-limited': 'Too many requests. Try again in a minute.',
  'error.source-unavailable': 'The stats source is unavailable.',
  'error.source-format': 'The stats source changed its format.',
  'error.storage': 'Could not read or save local data.',
  'error.internal': 'Something went wrong.',

  'about.title': 'About',
  'about.version': 'Version {version}',
  'about.sourceLabel': 'Data source',
  'about.never': 'never',
  'about.source': 'Data: official Overwatch hero statistics.',
  'about.lastRefresh': 'Last refresh: {time}',
  'about.disclaimer':
    'Fan-made tool, not affiliated with or endorsed by Blizzard Entertainment. Overwatch and hero images are trademarks of Blizzard Entertainment, Inc.',
} as const;

export type MessageKey = keyof typeof en;

/** A full translation: a missing or unknown key is a type error. */
export type Messages = Readonly<Record<MessageKey, string>>;
