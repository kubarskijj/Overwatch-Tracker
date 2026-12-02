<script lang="ts">
  import { getAppInfo } from '$lib/api/app';

  const appInfo = getAppInfo();
</script>

<main class="placeholder">
  {#await appInfo then info}
    <h1>{info.name}</h1>
    <p class="version">v{info.version}</p>
  {:catch error}
    <p class="error">{String(error)}</p>
  {/await}
</main>

<style>
  .placeholder {
    display: grid;
    place-content: center;
    gap: var(--space-2);
    min-height: 100vh;
    text-align: center;
  }

  h1 {
    margin: 0;
    font-size: var(--text-xl);
    line-height: var(--leading-xl);
  }

  .version {
    margin: 0;
    color: var(--color-text-muted);
    font-size: var(--text-sm);
  }

  .error {
    color: var(--color-negative);
  }
</style>
