<script lang="ts">
  import {
    getAppInfo,
    getCatalog,
    getMapMeta,
    refreshStats,
    toApiError,
    type ApiError,
    type AppInfo,
    type Catalog,
    type MapMeta,
  } from '$lib/api';
  import MapSidebar from '$lib/components/MapSidebar.svelte';
  import MetaBoard from '$lib/components/MetaBoard.svelte';
  import TopBar from '$lib/components/TopBar.svelte';
  import { i18n } from '$lib/stores/i18n.svelte';
  import { selection } from '$lib/stores/selection.svelte';

  let appInfo = $state<AppInfo | null>(null);
  let catalog = $state<Catalog | null>(null);
  let meta = $state<MapMeta | null>(null);
  let error = $state<ApiError | null>(null);
  let refreshing = $state(false);
  let now = $state(new Date());

  const t = $derived(i18n.t);
  const currentMap = $derived(catalog?.maps.find((map) => map.id === selection.current?.mapId));

  async function loadApp(): Promise<void> {
    try {
      [appInfo, catalog] = await Promise.all([getAppInfo(), getCatalog()]);
      selection.restore(catalog);
    } catch (caught) {
      error = toApiError(caught);
    }
  }

  async function loadMeta(): Promise<void> {
    const query = selection.current;
    if (!query) return;
    try {
      meta = await getMapMeta({ ...query });
      now = new Date();
      error = null;
    } catch (caught) {
      error = toApiError(caught);
    }
  }

  async function refresh(): Promise<void> {
    const query = selection.current;
    if (!query || refreshing) return;
    refreshing = true;
    try {
      await refreshStats({ ...query });
      await loadMeta();
    } catch (caught) {
      error = toApiError(caught);
    } finally {
      refreshing = false;
    }
  }

  loadApp();

  // Reload whenever the selection changes; reading selection.current subscribes this effect.
  $effect(() => {
    if (selection.current) loadMeta();
  });
</script>

{#if appInfo && catalog && selection.current}
  <div class="app">
    <TopBar
      appName={appInfo.name}
      patches={catalog.patches}
      selection={selection.current}
      fetchedAt={meta?.fetchedAt ?? null}
      {refreshing}
      {now}
      onchange={(change) => selection.update(change)}
      onrefresh={refresh}
    />
    <MapSidebar
      maps={catalog.maps}
      selectedMapId={selection.current.mapId}
      onselect={(mapId) => selection.update({ mapId })}
    />
    <main class="content">
      {#if currentMap}
        <h1>{currentMap.name} · {t(`mode.${currentMap.mode}`)}</h1>
      {/if}
      {#if error}
        <p class="error" title={error.message}>{t(`error.${error.kind}`)}</p>
      {/if}
      {#if meta}
        <MetaBoard entries={meta.entries} heroes={catalog.heroes} fetchedAt={meta.fetchedAt} />
      {/if}
    </main>
  </div>
{:else if error}
  <p class="error" title={error.message}>{t(`error.${error.kind}`)}</p>
{/if}

<style>
  .app {
    display: grid;
    grid-template:
      'top top' auto
      'side main' 1fr
      / minmax(calc(var(--space-8) * 6), 18%) 1fr;
    height: 100vh;
  }

  .app > :global(header) {
    grid-area: top;
  }

  .content {
    overflow-y: auto;
    padding: var(--space-4) var(--space-6);
  }

  h1 {
    margin: 0 0 var(--space-4);
    font-size: var(--text-xl);
    line-height: var(--leading-xl);
  }

  .error {
    color: var(--color-negative);
  }
</style>
