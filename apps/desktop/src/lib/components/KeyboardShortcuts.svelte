<script lang="ts">
  import { shortcutFor } from '$lib/domain/shortcuts';
  import { roleTab } from '$lib/stores/role-tab.svelte';

  interface Props {
    onfocussearch: () => void;
    onrefresh: () => void;
  }

  let { onfocussearch, onrefresh }: Props = $props();

  function isEditable(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    return target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
  }

  // Ctrl+R would reload the WebView, so a matched shortcut always cancels the default.
  function handleKeydown(event: KeyboardEvent): void {
    const { key, ctrlKey, metaKey, altKey, shiftKey } = event;
    const inEditable = isEditable(event.target);
    const shortcut = shortcutFor({ key, ctrlKey, metaKey, altKey, shiftKey, inEditable });
    if (!shortcut) return;
    event.preventDefault();
    if (shortcut.kind === 'focus-search') onfocussearch();
    else if (shortcut.kind === 'refresh') onrefresh();
    else roleTab.current = shortcut.role;
  }
</script>

<svelte:window onkeydown={handleKeydown} />
