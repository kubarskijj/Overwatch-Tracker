<script lang="ts">
  import { ROLES } from '$lib/domain/meta';
  import { i18n } from '$lib/stores/i18n.svelte';

  /** Placeholder rows per column: about one screen, the real lists are 15–20 heroes. */
  const ROWS_PER_COLUMN = 6;
  const rows = Array.from({ length: ROWS_PER_COLUMN }, (_, index) => index);
</script>

<div class="skeleton">
  <p class="label" role="status">{i18n.t('status.loading')}</p>
  <div class="columns" aria-hidden="true">
    {#each ROLES as role (role)}
      <div class="column">
        <div class="bar title"></div>
        {#each rows as row (row)}
          <div class="row">
            <div class="bar badge"></div>
            <div class="bar portrait"></div>
            <div class="bar text"></div>
          </div>
        {/each}
      </div>
    {/each}
  </div>
</div>

<style>
  .label {
    margin: 0 0 var(--space-4);
    color: var(--color-text-muted);
    font-size: var(--text-sm);
  }

  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(calc(var(--space-8) * 7), 1fr));
    gap: var(--space-6);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
  }

  .bar {
    border-radius: var(--radius-sm);
    background: var(--color-surface-raised);
    animation: pulse calc(var(--duration-fast) * 10) var(--easing) infinite alternate;
  }

  .title {
    height: var(--space-6);
    margin-bottom: var(--space-3);
  }

  .badge {
    width: var(--space-6);
    height: var(--space-6);
  }

  .portrait {
    width: var(--space-8);
    height: var(--space-8);
  }

  .text {
    flex: 1;
    height: var(--space-3);
  }

  /* Opacity only (DESIGN.md → Motion); reduced motion sets the duration to 0, so it stays still. */
  @keyframes pulse {
    to {
      opacity: 0.5;
    }
  }
</style>
