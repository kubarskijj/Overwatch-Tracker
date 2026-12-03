<script lang="ts">
  import type { Role } from '$lib/api';
  import type { RoleRow } from '$lib/domain/meta';
  import { i18n } from '$lib/stores/i18n.svelte';
  import HeroRow from './HeroRow.svelte';

  interface Props {
    role: Role;
    rows: readonly RoleRow[];
    fetchedAt: string | null;
    /** Set in the tabs layout, where the column is the panel of a role tab. */
    tabpanel?: { id: string; labelledBy: string } | undefined;
  }

  let { role, rows, fetchedAt, tabpanel }: Props = $props();
</script>

<section
  class="column role-{role}"
  id={tabpanel?.id}
  role={tabpanel ? 'tabpanel' : undefined}
  aria-labelledby={tabpanel?.labelledBy ?? `role-title-${role}`}
>
  <h2 class="title" id="role-title-{role}">
    <span class="marker" aria-hidden="true"></span>
    {i18n.t(`role.${role}`)}
  </h2>
  <ol class="rows">
    {#each rows as row, index (row.hero.id)}
      <HeroRow {row} {fetchedAt} tierStart={index > 0 && rows[index - 1]?.tier !== row.tier} />
    {/each}
  </ol>
</section>

<style>
  .column {
    min-width: 0;
  }

  .role-tank {
    --role-color: var(--color-role-tank);
  }

  .role-damage {
    --role-color: var(--color-role-damage);
  }

  .role-support {
    --role-color: var(--color-role-support);
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-2);
    padding-bottom: var(--space-2);
    border-bottom: var(--border-width) solid var(--role-color);
    color: var(--role-color);
    font-size: var(--text-lg);
    line-height: var(--leading-lg);
    text-transform: uppercase;
  }

  .marker {
    width: var(--space-2);
    height: var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--role-color);
  }

  .rows {
    margin: 0;
    padding: 0;
    list-style: none;
  }
</style>
