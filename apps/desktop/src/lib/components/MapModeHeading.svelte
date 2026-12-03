<script lang="ts">
  import type { MapMode } from '$lib/api';
  import { i18n } from '$lib/stores/i18n.svelte';
  import ModeIcon from './ModeIcon.svelte';

  interface Props {
    id: string;
    mode: MapMode;
    /** Maps shown in this group. */
    count: number;
  }

  let { id, mode, count }: Props = $props();
</script>

<h2 {id} class="heading">
  <span class="icon"><ModeIcon {mode} /></span>
  <span class="name">{i18n.t(`mode.${mode}`)}</span>
  <span class="count">{count}</span>
</h2>

<style>
  .heading {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-1);
    color: var(--color-text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    line-height: var(--leading-xs);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .icon {
    display: inline-grid;
    place-items: center;
    width: var(--space-6);
    height: var(--space-6);
    border-radius: var(--radius-sm);
    background: var(--color-surface-raised);
    color: var(--color-accent);
  }

  .name {
    flex: 1;
  }

  .count {
    font-variant-numeric: tabular-nums;
  }
</style>
