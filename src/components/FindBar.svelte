<script lang="ts">
  import { ArrowDown, ArrowUp, X } from '@lucide/svelte';
  import { onMount } from 'svelte';
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { terminals } from '../lib/terminals';

  let { pane }: { pane: string } = $props();
  let text = $state('');
  let at = $state(-1);
  let count = $state(0);
  let input: HTMLInputElement;

  $effect(() => {
    if (app.finds) input.select();
    input.focus();
  });
  onMount(() => {
    const stop = terminals.onFound(pane, (now, all) => ([at, count] = [now, all]));
    return () => {
      stop();
      terminals.endFind(pane);
    };
  });
  function close() {
    app.finding = false;
    app.focusTerminal();
  }
  function keys(e: KeyboardEvent) {
    if (e.key === 'Enter') terminals.find(pane, text, e.shiftKey ? 'previous' : 'next');
    if (e.key === 'Escape') close();
  }
</script>

<div class="find" role="search">
  <input bind:this={input} class="field" type="text" placeholder={t('findInTerminal')} aria-label={t('findInTerminal')} spellcheck="false" autocomplete="off" bind:value={text} oninput={() => { if (!text) [at, count] = [-1, 0]; terminals.find(pane, text, 'first'); }} onkeydown={keys} />
  <span class="muted" role="status">{text ? (count ? `${at + 1}/${count}` : t('nothing')) : ''}</span>
  <button class="icon" aria-label={t('previous')} title="{t('previous')} (⇧↩)" disabled={!count} onclick={() => terminals.find(pane, text, 'previous')}><ArrowUp size={15} /></button>
  <button class="icon" aria-label={t('next')} title="{t('next')} (↩)" disabled={!count} onclick={() => terminals.find(pane, text, 'next')}><ArrowDown size={15} /></button>
  <button class="icon" aria-label={t('close')} title="{t('close')} (Esc)" onclick={close}><X size={15} /></button>
</div>

<style>
  .find { position: absolute; top: 8px; right: 16px; z-index: 5; display: flex; align-items: center; gap: 2px; max-width: calc(100% - 24px); padding: 4px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; box-shadow: var(--shadow); }
  .field { width: 180px; }
  span { padding: 0 6px; font-size: 12px; white-space: nowrap; font-variant-numeric: tabular-nums; }
</style>
