<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import type { Hero, HeroMeta } from '$lib/api';
  import { buildRoleRows, ROLES } from '$lib/domain/meta';
  import { i18n } from '$lib/stores/i18n.svelte';
  import { roleTab } from '$lib/stores/role-tab.svelte';
  import RoleColumn from './RoleColumn.svelte';

  interface Props {
    entries: readonly HeroMeta[];
    heroes: readonly Hero[];
    fetchedAt: string | null;
  }

  let { entries, heroes, fetchedAt }: Props = $props();

  // Below this width the three columns become tabs (DESIGN.md → Layout).
  // A media query cannot read CSS custom properties, so the breakpoint lives here.
  const narrow = new MediaQuery('max-width: 1099px');

  const activeRole = $derived(roleTab.current);

  const columns = $derived(
    ROLES.map((role) => ({ role, rows: buildRoleRows(entries, heroes, role) })),
  );
  /** ←/→ switch tabs, as in the WAI-ARIA tabs pattern; only the active tab is in the Tab order. */
  function handleTabKey(event: KeyboardEvent & { currentTarget: HTMLElement }): void {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const next = ROLES[(ROLES.indexOf(activeRole) + step + ROLES.length) % ROLES.length];
    if (!next) return;
    roleTab.current = next;
    event.currentTarget.querySelector<HTMLElement>(`#role-tab-${next}`)?.focus();
  }

  const visibleColumns = $derived(
    narrow.current ? columns.filter((column) => column.role === activeRole) : columns,
  );
</script>

{#if narrow.current}
  <div
    class="tabs"
    role="tablist"
    aria-label={i18n.t('roles.label')}
    tabindex="-1"
    onkeydown={handleTabKey}
  >
    {#each ROLES as role (role)}
      <button
        type="button"
        role="tab"
        id="role-tab-{role}"
        class="tab role-{role}"
        aria-selected={role === activeRole}
        aria-controls="role-panel-{role}"
        tabindex={role === activeRole ? 0 : -1}
        aria-keyshortcuts={String(ROLES.indexOf(role) + 1)}
        onclick={() => (roleTab.current = role)}
      >
        {i18n.t(`role.${role}`)}
      </button>
    {/each}
  </div>
{/if}

<div class="board" class:narrow={narrow.current}>
  {#each visibleColumns as column (column.role)}
    <RoleColumn
      role={column.role}
      rows={column.rows}
      {fetchedAt}
      tabpanel={narrow.current
        ? { id: `role-panel-${column.role}`, labelledBy: `role-tab-${column.role}` }
        : undefined}
    />
  {/each}
</div>

<style>
  .board {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-6);
  }

  .board.narrow {
    grid-template-columns: minmax(0, 1fr);
  }

  .tabs {
    display: flex;
    gap: var(--space-1);
    margin-bottom: var(--space-4);
    border-bottom: var(--border-width) solid var(--color-border);
  }

  .tab {
    min-height: var(--space-8);
    padding: 0 var(--space-4);
    border: none;
    border-bottom: calc(var(--border-width) * 2) solid transparent;
    background: transparent;
    color: var(--color-text-muted);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }

  .tab:hover {
    color: var(--color-text);
  }

  .tab[aria-selected='true'] {
    border-bottom-color: currentColor;
    font-weight: 600;
  }

  .tab.role-tank[aria-selected='true'] {
    color: var(--color-role-tank);
  }

  .tab.role-damage[aria-selected='true'] {
    color: var(--color-role-damage);
  }

  .tab.role-support[aria-selected='true'] {
    color: var(--color-role-support);
  }
</style>
