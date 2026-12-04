<script lang="ts">
  import type { AppInfo } from '$lib/api';
  import { formatDateTime } from '$lib/domain/dates';
  import { i18n } from '$lib/stores/i18n.svelte';

  interface Props {
    appInfo: AppInfo;
    /** Fetch time of the stats on screen; null = never fetched. */
    lastRefresh: string | null;
    onclose: () => void;
  }

  let { appInfo, lastRefresh, onclose }: Props = $props();

  const t = $derived(i18n.t);
  const refreshedAt = $derived(
    lastRefresh ? formatDateTime(lastRefresh, i18n.locale) : t('about.never'),
  );
  let heading: HTMLHeadingElement | undefined = $state();

  // Move focus into the screen, so keyboard and screen reader users land on its title.
  $effect(() => heading?.focus());

  function handleKey(event: KeyboardEvent): void {
    if (event.key === 'Escape') onclose();
  }
</script>

<svelte:window onkeydown={handleKey} />

<section class="about" aria-labelledby="about-title">
  <h1 id="about-title" tabindex="-1" bind:this={heading}>{t('about.title')}</h1>
  <dl>
    <dt>{appInfo.name}</dt>
    <dd>{t('about.version', { version: appInfo.version })}</dd>
    <dt>{t('about.sourceLabel')}</dt>
    <dd>{t('about.source')}</dd>
    <dd>{t('about.lastRefresh', { time: refreshedAt })}</dd>
  </dl>
  <p class="disclaimer">{t('about.disclaimer')}</p>
  <button type="button" class="back" onclick={onclose}>{t('action.back')}</button>
</section>

<style>
  .about {
    display: grid;
    justify-items: start;
    gap: var(--space-4);
    max-width: calc(var(--space-8) * 20);
  }

  h1 {
    margin: 0;
    font-size: var(--text-xl);
    line-height: var(--leading-xl);
  }

  dl {
    display: grid;
    gap: var(--space-1);
    margin: 0;
  }

  dt {
    margin-top: var(--space-3);
    font-weight: 600;
  }

  dt:first-child {
    margin-top: 0;
  }

  dd {
    margin: 0;
    color: var(--color-text-muted);
    font-size: var(--text-sm);
  }

  .disclaimer {
    margin: 0;
    padding: var(--space-3);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    color: var(--color-text-muted);
    font-size: var(--text-xs);
    line-height: var(--leading-xs);
  }

  .back {
    min-height: var(--space-8);
    padding: 0 var(--space-4);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .back:hover {
    border-color: var(--color-text-muted);
  }
</style>
