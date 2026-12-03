<script lang="ts">
  import type { GameMap } from '$lib/api';
  import { groupMaps } from '$lib/domain/maps';
  import { i18n } from '$lib/stores/i18n.svelte';

  interface Props {
    maps: readonly GameMap[];
    selectedMapId: string;
    onselect: (mapId: string) => void;
  }

  let { maps, selectedMapId, onselect }: Props = $props();

  let query = $state('');
  let list: HTMLElement | undefined = $state();

  const t = $derived(i18n.t);
  const groups = $derived(groupMaps(maps, query));

  function mapButtons(): HTMLButtonElement[] {
    return list ? [...list.querySelectorAll<HTMLButtonElement>('button')] : [];
  }

  /** ↑/↓ move focus through the visible maps; from the search field ↓ enters the list. */
  function moveFocus(event: KeyboardEvent): void {
    const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    if (step === 0) return;
    const buttons = mapButtons();
    if (buttons.length === 0) return;
    event.preventDefault();
    const current = buttons.findIndex((button) => button === document.activeElement);
    const next = current === -1 ? 0 : Math.min(Math.max(current + step, 0), buttons.length - 1);
    buttons[next]?.focus();
  }

  /** Enter in the search field picks the first match; Escape clears the search. */
  function handleSearchKey(event: KeyboardEvent): void {
    if (event.key === 'Enter') {
      const first = groups[0]?.maps[0];
      if (first) onselect(first.id);
    } else if (event.key === 'Escape') {
      query = '';
    }
  }
</script>

<!-- Arrow keys bubble here from the search field and the map buttons. -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<nav class="sidebar" aria-label={t('maps.title')} onkeydown={moveFocus}>
  <input
    class="search"
    type="search"
    placeholder={t('maps.search')}
    aria-label={t('maps.search')}
    bind:value={query}
    onkeydown={handleSearchKey}
  />
  <div class="groups" bind:this={list}>
    {#each groups as group (group.mode)}
      <section aria-labelledby="mode-{group.mode}">
        <h2 id="mode-{group.mode}" class="mode">{t(`mode.${group.mode}`)}</h2>
        <ul>
          {#each group.maps as map (map.id)}
            <li>
              <button
                type="button"
                class="map"
                aria-current={map.id === selectedMapId ? 'true' : undefined}
                onclick={() => onselect(map.id)}
              >
                {map.name}
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {:else}
      <p class="empty">{t('maps.noResults')}</p>
    {/each}
  </div>
</nav>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-height: 0;
    padding: var(--space-3);
    border-right: var(--border-width) solid var(--color-border);
    background: var(--color-surface);
  }

  .search {
    min-height: var(--space-8);
    padding: 0 var(--space-3);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-sm);
  }

  .groups {
    overflow-y: auto;
  }

  .mode {
    margin: var(--space-3) 0 var(--space-1);
    color: var(--color-text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    line-height: var(--leading-xs);
    text-transform: uppercase;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .map {
    width: 100%;
    min-height: var(--space-8);
    padding: 0 var(--space-3);
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }

  .map:hover {
    background: var(--color-surface-raised);
  }

  .map[aria-current='true'] {
    background: var(--color-surface-raised);
    color: var(--color-accent);
    font-weight: 600;
  }

  .empty {
    margin: var(--space-3) 0;
    color: var(--color-text-muted);
    font-size: var(--text-sm);
  }
</style>
