<script lang="ts" generics="T extends string">
  interface Props {
    name: string;
    label: string;
    value: T;
    options: { id: T; text: string }[];
    onchange: (value: T) => void;
  }
  let { name, label, value, options, onchange }: Props = $props();
</script>

<div role="radiogroup" aria-label={label}>
  {#each options as { id, text } (id)}
    <label class={{ on: id === value }}><input type="radio" {name} value={id} checked={id === value} onchange={() => onchange(id)} />{text}</label>
  {/each}
</div>

<style>
  div { display: flex; padding: 2px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); }
  label { padding: 3px 11px; border-radius: 6px; white-space: nowrap; }
  label:hover { color: var(--strong); }
  .on { background: var(--raised); color: var(--strong); }
  /* The arrow keys move between options, as in any radio group. */
  input { position: absolute; opacity: 0; pointer-events: none; }
  label:has(:focus-visible) { outline: 2px solid var(--accent); }
</style>
