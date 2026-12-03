<script lang="ts">
  import type { MapMode } from '$lib/api';

  let { mode }: { mode: MapMode } = $props();

  // Our own simple glyphs, not the official game icons (DESIGN.md → Our own identity).
  const PATHS: Record<MapMode, string> = {
    // A capture point: ring with a center.
    control: 'M8 2a6 6 0 1 1 0 12A6 6 0 0 1 8 2Z M8 6.5a1.5 1.5 0 1 1 0 3a1.5 1.5 0 0 1 0-3Z',
    // A payload cart moving right.
    escort:
      'M1.5 5h8v5.5h-8Z M3.5 13a1 1 0 1 1 0-.01 M7.5 13a1 1 0 1 1 0-.01 M11.5 8h3 M13 6.5l1.5 1.5-1.5 1.5',
    // A point first, then the payload route.
    hybrid: 'M4.5 5a3 3 0 1 1 0 6a3 3 0 0 1 0-6Z M9.5 8h5 M13 6.5l1.5 1.5-1.5 1.5',
    // Pushing forward.
    push: 'M3 4l4 4-4 4 M9 4l4 4-4 4',
    // A sudden flash.
    flashpoint: 'M9 1.5 3.5 9H8l-1 5.5L12.5 7H8l1-5.5Z',
    // Two sides meeting in the middle.
    clash: 'M1.5 8h4.5 M4.5 6l2 2-2 2 M14.5 8H10 M11.5 6l-2 2 2 2',
  };
</script>

<svg viewBox="0 0 16 16" width="16" height="16" fill="none" aria-hidden="true">
  <path
    d={PATHS[mode]}
    stroke="currentColor"
    stroke-width="1.5"
    stroke-linecap="round"
    stroke-linejoin="round"
  />
</svg>
