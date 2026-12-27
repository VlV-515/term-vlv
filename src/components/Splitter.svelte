<script lang="ts">
  import { followPointer } from '../lib/drag.svelte';
  import { t } from '../lib/i18n.svelte';

  /** Edge that changes a size by dragging, with the arrow keys, or back to normal with a double click. */
  interface Props {
    /** `row`: what it divides is side by side. */
    direction: 'row' | 'column';
    /** Percentage, or pixels. */
    value: number;
    /** Returns how to change the size, given the pixels moved since the start. */
    onstart: () => (moved: number) => void;
    onreset: () => void;
    style?: string;
  }
  let { direction, value, onstart, onreset, style }: Props = $props();
  const row = $derived(direction === 'row');

  function drag(event: PointerEvent) {
    const move = onstart();
    followPointer(event, (dx, dy) => move(row ? dx : dy));
  }
  function keys(event: KeyboardEvent) {
    const steps: Record<string, number> = row ? { ArrowLeft: -16, ArrowRight: 16 } : { ArrowUp: -16, ArrowDown: 16 };
    const step = steps[event.key];
    if (!step || event.metaKey) return;
    event.preventDefault();
    onstart()(step);
  }
</script>

<!-- A focusable separator is the ARIA pattern for an edge that changes a size. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={direction}
  {style}
  role="separator"
  tabindex="0"
  title={t('resize')}
  aria-label={t('resize')}
  aria-orientation={row ? 'vertical' : 'horizontal'}
  aria-valuenow={Math.round(value)}
  onpointerdown={drag}
  ondblclick={onreset}
  onkeydown={keys}
></div>

<style>
  div { position: relative; z-index: 4; flex: none; background: var(--line); touch-action: none; }
  .row { width: 1px; cursor: col-resize; }
  .column { height: 1px; cursor: row-resize; }
  div::before { content: ''; position: absolute; inset: 0 -4px; }
  .column::before { inset: -4px 0; }
  div:hover, div:active, div:focus-visible { background: var(--accent); outline: 1px solid var(--accent); outline-offset: 0; }
</style>
