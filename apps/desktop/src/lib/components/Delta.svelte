<script lang="ts">
  import { formatDelta } from '$lib/domain/format';

  /** Change vs the previous patch in percentage points; null = no previous data. */
  let { value }: { value: number | null } = $props();

  const text = $derived(formatDelta(value));
  // Same rounding as the text, so "0.0" never gets an arrow or a color.
  const direction = $derived(
    value === null || text === formatDelta(0) ? 'none' : value > 0 ? 'up' : 'down',
  );
</script>

<span class="delta {direction}">
  {#if direction === 'up'}<span aria-hidden="true">▲</span>{/if}
  {#if direction === 'down'}<span aria-hidden="true">▼</span>{/if}
  {text}
</span>

<style>
  .delta {
    color: var(--color-text-muted);
    font-size: var(--text-xs);
    line-height: var(--leading-xs);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .up {
    color: var(--color-positive);
  }

  .down {
    color: var(--color-negative);
  }
</style>
