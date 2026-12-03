<script lang="ts">
  import type { GameMap } from '$lib/api';
  import { groupMaps } from '$lib/domain/maps';
  import { SHORTCUT_KEYS } from '$lib/domain/shortcuts';
  import { i18n } from '$lib/stores/i18n.svelte';
  import MapModeHeading from './MapModeHeading.svelte';

  interface Props {
    maps: readonly GameMap[];
    selectedMapId: string;
    onselect: (mapId: string) => void;
  }

  let { maps, selectedMapId, onselect }: Props = $props();

  let query = $state('');
  let list: HTMLElement | undefined = $state();
  let search: HTMLInputElement | undefined = $state();

  /** For the `Ctrl+K` shortcut: focus the search and select its text for a new query. */
  export function focusSearch(): void {
    search?.focus();
    search?.select();
  }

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
    aria-keyshortcuts={SHORTCUT_KEYS.focusSearch}
    title="{t('maps.search')} (Ctrl+K)"
    bind:this={search}
    bind:value={query}
    onkeydown={handleSearchKey}
  />
  <div class="groups" bind:this={list}>
    {#each groups as group (group.mode)}
      <section aria-labelledby="mode-{group.mode}">
        <MapModeHeading id="mode-{group.mode}" mode={group.mode} count={group.maps.length} />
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

  section + section {
    margin-top: var(--space-4);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .map {
    position: relative;
    width: 100%;
    min-height: var(--space-8);
    padding: 0 var(--space-3) 0 calc(var(--space-6) + var(--space-2));
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-sm);
    text-align: left;
    cursor: pointer;
  }

  /* Inset ring: the scrolling list would clip an outer one. */
  .map:focus-visible {
    outline-offset: calc(var(--border-width) * -2);
  }

  .map:hover {
    background: var(--color-surface-raised);
  }

  /* Accent bar on the current map, so it does not rely on color of the text alone. */
  .map[aria-current='true'] {
    background: var(--color-surface-raised);
    color: var(--color-accent);
    font-weight: 600;
  }

  .map[aria-current='true']::before {
    content: '';
    position: absolute;
    inset: var(--space-2) auto var(--space-2) 0;
    width: calc(var(--border-width) * 3);
    border-radius: var(--radius-sm);
    background: var(--color-accent);
  }

  .empty {
    margin: var(--space-3) 0;
    color: var(--color-text-muted);
    font-size: var(--text-sm);
  }
</style>
