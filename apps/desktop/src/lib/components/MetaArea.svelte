<script lang="ts">
  import type { Hero, MapMeta } from '$lib/api';
  import type { Banner, ScreenState } from '$lib/domain/screen';
  import { i18n } from '$lib/stores/i18n.svelte';
  import MetaBoard from './MetaBoard.svelte';
  import Skeleton from './Skeleton.svelte';
  import StatusBanner from './StatusBanner.svelte';

  interface Props {
    screen: ScreenState;
    meta: MapMeta | null;
    heroes: readonly Hero[];
    patch: string;
    onrefresh: () => void;
    onshowlatest: () => void;
  }

  let { screen, meta, heroes, patch, onrefresh, onshowlatest }: Props = $props();

  const t = $derived(i18n.t);
  const refreshAction = $derived({ label: t('action.refresh'), run: onrefresh });

  function bannerMessage(banner: Banner): string {
    if (banner.kind === 'stale') return t('status.stale');
    const reason = t(`error.${banner.error.kind}`);
    return banner.hasCache ? `${reason} ${t('status.showingCached')}` : reason;
  }
</script>

{#if screen.kind !== 'loading' && screen.banner}
  {@const banner = screen.banner}
  <StatusBanner
    tone={banner.kind === 'stale' ? 'warning' : 'error'}
    message={bannerMessage(banner)}
    details={banner.kind === 'error' ? banner.error.message : undefined}
    action={banner.kind === 'stale' || banner.retryable ? refreshAction : undefined}
  />
{/if}

{#if screen.kind === 'loading'}
  <Skeleton />
{:else if screen.kind === 'empty'}
  <div class="empty">
    <p>{t('status.empty', { patch })}</p>
    {#if screen.canShowLatest}
      <button type="button" class="link" onclick={onshowlatest}>
        {t('action.showLatestPatch')}
      </button>
    {/if}
  </div>
{:else if screen.kind === 'content' && meta}
  <MetaBoard entries={meta.entries} {heroes} fetchedAt={meta.fetchedAt} />
{/if}

<style>
  .empty {
    display: grid;
    justify-items: start;
    gap: var(--space-2);
    padding: var(--space-6) 0;
    color: var(--color-text-muted);
  }

  .empty p {
    margin: 0;
  }

  .link {
    min-height: var(--space-8);
    padding: 0;
    border: none;
    background: none;
    color: var(--color-accent);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
