<script lang="ts">
  import type { Patch } from '$lib/api';
  import { formatAge, formatDate } from '$lib/domain/dates';
  import { INPUTS, RANK_TIERS, REGIONS, type Selection } from '$lib/domain/selection';
  import { SHORTCUT_KEYS } from '$lib/domain/shortcuts';
  import { i18n } from '$lib/stores/i18n.svelte';
  import InfoIcon from './InfoIcon.svelte';
  import RefreshIcon from './RefreshIcon.svelte';
  import Select from './Select.svelte';

  interface Props {
    appName: string;
    patches: readonly Patch[];
    selection: Selection;
    /** When the shown stats were fetched; null = no stats yet. */
    fetchedAt: string | null;
    refreshing: boolean;
    /** Reference time for "updated N ago"; the caller decides when it moves. */
    now: Date;
    onchange: (change: Partial<Selection>) => void;
    onrefresh: () => void;
    onabout: () => void;
  }

  let {
    appName,
    patches,
    selection,
    fetchedAt,
    refreshing,
    now,
    onchange,
    onrefresh,
    onabout,
  }: Props = $props();

  const t = $derived(i18n.t);
  const patchOptions = $derived(
    patches.map((patch) => ({
      value: patch.version,
      label: `${patch.version} · ${formatDate(patch.releasedAt, i18n.locale)}`,
    })),
  );
  const rankOptions = $derived(
    RANK_TIERS.map((rank) => ({ value: rank, label: t(`rank.${rank}`) })),
  );
  const inputOptions = $derived(
    INPUTS.map((input) => ({ value: input, label: t(`input.${input}`) })),
  );
  const regionOptions = $derived(
    REGIONS.map((region) => ({ value: region, label: t(`region.${region}`) })),
  );
  const updated = $derived(
    fetchedAt ? t('status.updatedAt', { time: formatAge(fetchedAt, now, i18n.locale) }) : '',
  );
</script>

<header class="top-bar">
  <span class="app-name">{appName}</span>
  <Select
    label={t('filter.patch')}
    value={selection.patch}
    options={patchOptions}
    onchange={(patch) => onchange({ patch })}
  />
  <Select
    label={t('filter.rank')}
    value={selection.rankTier}
    options={rankOptions}
    onchange={(rankTier) => onchange({ rankTier })}
  />
  <Select
    label={t('filter.input')}
    value={selection.input}
    options={inputOptions}
    onchange={(input) => onchange({ input })}
  />
  <Select
    label={t('filter.region')}
    value={selection.region}
    options={regionOptions}
    onchange={(region) => onchange({ region })}
  />
  <button
    class="refresh"
    class:refreshing
    type="button"
    title="{t('action.refresh')} (Ctrl+R)"
    aria-keyshortcuts={SHORTCUT_KEYS.refresh}
    aria-label={updated ? `${t('action.refresh')}. ${updated}` : t('action.refresh')}
    aria-busy={refreshing}
    disabled={refreshing}
    onclick={onrefresh}
  >
    <RefreshIcon />
    <span>{refreshing ? t('status.refreshing') : updated}</span>
  </button>
  <button
    type="button"
    class="about"
    title={t('about.title')}
    aria-label={t('about.title')}
    onclick={onabout}
  >
    <InfoIcon />
  </button>
</header>

<style>
  .top-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-2) var(--space-4);
    border-bottom: var(--border-width) solid var(--color-border);
    background: var(--color-surface);
  }

  .app-name {
    margin-right: var(--space-2);
    font-weight: 700;
  }

  .refresh,
  .about {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--space-8);
    margin-left: auto;
    padding: 0 var(--space-3);
    border: var(--border-width) solid transparent;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--color-text-muted);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .about {
    margin-left: 0;
    padding: 0 var(--space-2);
  }

  .refresh:hover:not(:disabled),
  .about:hover {
    background: var(--color-surface-raised);
    color: var(--color-text);
  }

  .refresh:disabled {
    cursor: progress;
  }

  .refreshing :global(svg) {
    animation: spin calc(var(--duration-fast) * 8) linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(1turn);
    }
  }
</style>
