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
  } from '$lib/api';
  import AboutScreen from '$lib/components/AboutScreen.svelte';
  import KeyboardShortcuts from '$lib/components/KeyboardShortcuts.svelte';
  import MapSidebar from '$lib/components/MapSidebar.svelte';
  import MetaArea from '$lib/components/MetaArea.svelte';
  import StatusBanner from '$lib/components/StatusBanner.svelte';
  import TopBar from '$lib/components/TopBar.svelte';
  import { screenState } from '$lib/domain/screen';
  import { i18n } from '$lib/stores/i18n.svelte';
  import { MetaStore } from '$lib/stores/meta.svelte';
  import { selection } from '$lib/stores/selection.svelte';

  let appInfo = $state<AppInfo | null>(null);
  let catalog = $state<Catalog | null>(null);
  /** Catalog or app info could not be read: nothing can be shown. */
  let appError = $state<ApiError | null>(null);
  /** The main area shows the meta, or the About screen instead of it. */
  let view = $state<'meta' | 'about'>('meta');
  let sidebar: MapSidebar | undefined = $state();

  const t = $derived(i18n.t);
  const currentMap = $derived(catalog?.maps.find((map) => map.id === selection.current?.mapId));
  const latestPatch = $derived(catalog?.patches[0]?.version);
  const isCurrentPatch = $derived(selection.current?.patch === latestPatch);
  const metaStore = new MetaStore(
    () => (selection.current ? { query: selection.current, isCurrentPatch } : null),
    { getMapMeta, refreshStats },
  );
  const screen = $derived(
    screenState({
      meta: metaStore.meta,
      error: metaStore.error,
      refreshing: metaStore.refreshing,
      isCurrentPatch,
    }),
  );
  const refresh = () => metaStore.refresh();

  async function loadApp(): Promise<void> {
    try {
      [appInfo, catalog] = await Promise.all([getAppInfo(), getCatalog()]);
      selection.restore(catalog);
    } catch (caught) {
      appError = toApiError(caught);
    }
  }

  loadApp();

  // Reload whenever the selection changes; reading selection.current subscribes this effect.
  $effect(() => {
    if (selection.current) metaStore.load();
  });
</script>

<KeyboardShortcuts onfocussearch={() => sidebar?.focusSearch()} onrefresh={refresh} />

{#if appInfo && catalog && selection.current}
  <div class="app">
    <TopBar
      appName={appInfo.name}
      patches={catalog.patches}
      selection={selection.current}
      fetchedAt={metaStore.meta?.fetchedAt ?? null}
      refreshing={metaStore.refreshing}
      now={new Date(metaStore.loadedAt)}
      onchange={(change) => selection.update(change)}
      onrefresh={refresh}
      onabout={() => (view = 'about')}
    />
    <MapSidebar
      bind:this={sidebar}
      maps={catalog.maps}
      selectedMapId={selection.current.mapId}
      onselect={(mapId) => {
        selection.update({ mapId });
        view = 'meta';
      }}
    />
    <main class="content">
      {#if view === 'about'}
        <AboutScreen
          {appInfo}
          lastRefresh={metaStore.meta?.fetchedAt ?? null}
          onclose={() => (view = 'meta')}
        />
      {:else}
        {#if currentMap}
          <h1>{currentMap.name} · {t(`mode.${currentMap.mode}`)}</h1>
        {/if}
        <MetaArea
          {screen}
          meta={metaStore.meta}
          heroes={catalog.heroes}
          patch={selection.current.patch}
          onrefresh={refresh}
          onshowlatest={() => latestPatch && selection.update({ patch: latestPatch })}
        />
      {/if}
    </main>
  </div>
{:else if appError}
  <div class="content">
    <StatusBanner tone="error" message={t(`error.${appError.kind}`)} details={appError.message} />
  </div>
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
</style>
