<script lang="ts">
  import { formatDateTime } from '$lib/domain/dates';
  import { formatRate } from '$lib/domain/format';
  import type { RoleRow } from '$lib/domain/meta';
  import { i18n } from '$lib/stores/i18n.svelte';
  import Delta from './Delta.svelte';
  import TierBadge from './TierBadge.svelte';
  import WarningIcon from './WarningIcon.svelte';

  interface Props {
    row: RoleRow;
    fetchedAt: string | null;
    /** First row of a new tier: separated from the previous tier. */
    tierStart: boolean;
  }

  let { row, fetchedAt, tierStart }: Props = $props();

  const t = $derived(i18n.t);
  // Tooltip: exact values, sample note and fetch date (DESIGN.md → Data presentation).
  const tooltip = $derived(
    [
      `${t('stat.winRate')}: ${row.meta.winRate}%`,
      `${t('stat.pickRate')}: ${row.meta.pickRate}%`,
      row.meta.lowSample ? t('stat.lowSample') : null,
      fetchedAt ? t('stat.fetchedAt', { time: formatDateTime(fetchedAt, i18n.locale) }) : null,
    ]
      .filter((line) => line !== null)
      .join('\n'),
  );
</script>

<li class="row" class:tier-start={tierStart} class:low-sample={row.meta.lowSample} title={tooltip}>
  <TierBadge tier={row.tier} />
  <img
    class="portrait"
    src={row.hero.portraitUrl}
    alt={row.hero.name}
    width="32"
    height="32"
    loading="lazy"
    decoding="async"
  />
  <span class="name">
    {row.hero.name}
    {#if row.meta.lowSample}
      <span class="warning" role="img" aria-label={t('stat.lowSample')}><WarningIcon /></span>
    {/if}
  </span>
  <span class="stat win">
    <span class="label">{t('stat.winRate')}</span>
    <span class="value">{formatRate(row.meta.winRate)}</span>
    <Delta value={row.meta.winRateDelta} />
  </span>
  <span class="stat pick">
    <span class="label">{t('stat.pickRate')}</span>
    <span class="value">{formatRate(row.meta.pickRate)}</span>
  </span>
</li>

<style>
  .row {
    display: grid;
    grid-template-columns: auto auto 1fr auto;
    grid-template-areas:
      'badge portrait name name'
      'badge portrait win pick';
    align-items: center;
    column-gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
  }

  .row:hover {
    background: var(--color-surface-raised);
  }

  .tier-start {
    margin-top: var(--space-3);
    border-top: var(--border-width) solid var(--color-border);
    border-radius: 0 0 var(--radius-md) var(--radius-md);
  }

  .row > :global(:first-child) {
    grid-area: badge;
  }

  .portrait {
    grid-area: portrait;
    width: var(--space-8);
    height: var(--space-8);
    border-radius: var(--radius-sm);
    background: var(--color-surface-raised);
  }

  .name {
    grid-area: name;
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    font-weight: 500;
  }

  .warning {
    display: inline-flex;
    color: var(--color-warning);
  }

  .stat {
    display: inline-flex;
    align-items: baseline;
    gap: var(--space-1);
    font-size: var(--text-sm);
    line-height: var(--leading-sm);
  }

  .win {
    grid-area: win;
  }

  .pick {
    grid-area: pick;
  }

  .label {
    color: var(--color-text-muted);
  }

  .value {
    font-variant-numeric: tabular-nums;
  }

  .low-sample .name,
  .low-sample .value {
    color: var(--color-text-muted);
  }
</style>
