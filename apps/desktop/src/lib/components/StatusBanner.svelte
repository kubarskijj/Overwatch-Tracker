<script lang="ts">
  import WarningIcon from './WarningIcon.svelte';

  interface Props {
    tone: 'warning' | 'error';
    message: string;
    /** Full technical text, shown as a tooltip. */
    details?: string | undefined;
    action?: { label: string; run: () => void } | undefined;
  }

  let { tone, message, details, action }: Props = $props();
</script>

<!-- Errors interrupt screen readers; a stale warning waits its turn. -->
<div class="banner {tone}" role={tone === 'error' ? 'alert' : 'status'} title={details}>
  <span class="icon"><WarningIcon /></span>
  <span class="message">{message}</span>
  {#if action}
    <button type="button" class="action" onclick={action.run}>{action.label}</button>
  {/if}
</div>

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-bottom: var(--space-4);
    padding: var(--space-2) var(--space-3);
    border: var(--border-width) solid currentColor;
    border-radius: var(--radius-md);
    background: var(--color-surface);
    font-size: var(--text-sm);
    line-height: var(--leading-sm);
  }

  .warning {
    color: var(--color-warning);
  }

  .error {
    color: var(--color-negative);
  }

  .icon {
    display: inline-flex;
  }

  .message {
    flex: 1;
    color: var(--color-text);
  }

  .action {
    min-height: var(--space-8);
    padding: 0 var(--space-3);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font: inherit;
    cursor: pointer;
  }

  .action:hover {
    border-color: var(--color-text-muted);
  }
</style>
