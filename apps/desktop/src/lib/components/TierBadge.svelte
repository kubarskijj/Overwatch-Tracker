<script lang="ts">
  import type { Tier } from '$lib/domain/tier';
  import { i18n } from '$lib/stores/i18n.svelte';

  let { tier }: { tier: Tier } = $props();
</script>

<!-- Letter and color together: color is never the only signal (DESIGN.md). -->
<span class="badge tier-{tier.toLowerCase()}" title={i18n.t('tier.label', { tier })}>{tier}</span>

<style>
  .badge {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--space-6);
    height: var(--space-6);
    border-radius: var(--radius-sm);
    color: var(--color-bg);
    font-size: var(--text-sm);
    font-weight: 700;
    line-height: 1;
  }

  .tier-s {
    background: var(--color-tier-s);
  }

  .tier-a {
    background: var(--color-tier-a);
  }

  .tier-b {
    background: var(--color-tier-b);
  }

  .tier-c {
    background: var(--color-tier-c);
  }

  .tier-d {
    background: var(--color-tier-d);
  }
</style>
