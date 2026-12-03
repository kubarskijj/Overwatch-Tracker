<script lang="ts" generics="T extends string">
  interface Props {
    label: string;
    value: T;
    options: readonly { value: T; label: string }[];
    onchange: (value: T) => void;
  }

  let { label, value, options, onchange }: Props = $props();

  // Map back through the options, so the callback only ever gets a known value.
  function handleChange(event: Event & { currentTarget: HTMLSelectElement }): void {
    const picked = options.find((option) => option.value === event.currentTarget.value);
    if (picked) onchange(picked.value);
  }
</script>

<label class="select">
  <span class="label">{label}</span>
  <select {value} onchange={handleChange}>
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
</label>

<style>
  .select {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }

  .label {
    color: var(--color-text-muted);
    font-size: var(--text-sm);
    line-height: var(--leading-sm);
  }

  select {
    min-height: var(--space-8);
    padding: 0 var(--space-2);
    border: var(--border-width) solid var(--color-border);
    border-radius: var(--radius-md);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font: inherit;
    font-size: var(--text-sm);
  }

  select:hover {
    border-color: var(--color-text-muted);
  }
</style>
