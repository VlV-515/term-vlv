<script lang="ts">
  import { X } from '@lucide/svelte';
  import { onMount } from 'svelte';
  import { app, type Popup } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import Bookmarks from './Bookmarks.svelte';
  import Favorites from './Favorites.svelte';
  import HistoryList from './HistoryList.svelte';
  import Servers from './Servers.svelte';

  let { popup, left }: { popup: Popup; left: number } = $props();
  const CONTENT = { bookmarks: Bookmarks, favorites: Favorites, history: HistoryList, servers: Servers };
  const Content = $derived(CONTENT[popup]);
  let box: HTMLElement;
  const close = () => app.toggle(popup);

  onMount(() => {
    // Anywhere else closes it, except what it opens on top.
    const outside = (e: PointerEvent) => {
      if (!(e.target as Element).closest('.quick, .popup, .menu, .cover, dialog')) app.popup = null;
    };
    addEventListener('pointerdown', outside, true);
    return () => removeEventListener('pointerdown', outside, true);
  });
  $effect(() => {
    void popup;
    (box.querySelector<HTMLElement>('input') ?? box).focus();
  });
  /** The arrows go over the rows. */
  function keys(e: KeyboardEvent) {
    if (e.key === 'Escape') return close();
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step || e.metaKey) return;
    e.preventDefault();
    const rows = [...box.querySelectorAll<HTMLElement>('.open')];
    const at = rows.indexOf(document.activeElement as HTMLElement);
    if (at + step < 0) (box.querySelector<HTMLElement>('input') ?? box).focus();
    else rows[Math.min(at + step, rows.length - 1)]?.focus();
  }
</script>

<div class="quick" role="dialog" aria-label={t(popup)} tabindex="-1" bind:this={box} style:left="min({left + 8}px, max(8px, 100vw - 368px))" onkeydown={keys}>
  <div class="head">
    <h2 class="grow">{t(popup)}</h2>
    <button class="icon last" aria-label={t('close')} title="{t('close')} (Esc)" onclick={close}><X size={15} /></button>
  </div>
  <Content />
</div>

<style>
  .quick { position: absolute; top: 8px; z-index: 10; display: flex; flex-direction: column; width: min(360px, calc(100vw - 16px)); max-height: min(560px, calc(100% - 16px)); background: var(--panel); border: 1px solid var(--line); border-radius: 12px; box-shadow: var(--shadow); overflow: hidden; }
  .quick:focus { outline: none; }
  .head { display: flex; align-items: center; min-height: 40px; padding: 6px 8px 2px 14px; }
  h2 { font-size: 13px; color: var(--strong); }
  /* Shared by the four contents. */
  .quick :global(.tools) { display: grid; gap: 7px; padding: 2px 10px 8px; }
  .quick :global(.list) { flex: 1; min-height: 0; overflow: auto; padding: 0 8px 8px; }
  .quick :global(.note) { padding: 7px 14px; border-top: 1px solid var(--line); font-size: 12px; color: var(--muted); }
  .quick :global(.empty) { padding: 18px 14px; text-align: center; color: var(--muted); }
  .quick :global(.item) { position: relative; display: flex; align-items: center; gap: 8px; min-height: 32px; padding: 4px 4px 4px 8px; border-radius: 8px; }
  .quick :global(.item:hover) { background: var(--raised); }
  .quick :global(.item > svg) { color: var(--muted); }
  .quick :global(.item > svg), .quick :global(.item > .text), .quick :global(.item > .production) { position: relative; pointer-events: none; }
  .quick :global(.item > .text) { flex: 1; }
  .quick :global(.item small) { display: block; font-size: 12px; color: var(--muted); }
  .quick :global(.item code) { font: 12px/1.45 var(--mono); color: var(--strong); }
  .quick :global(.open) { position: absolute; inset: 0; border-radius: 8px; }
  .quick :global(.open:hover:not(:disabled)) { background: none; }
  .quick :global(.side) { position: relative; display: none; }
  .quick :global(.side .icon) { width: 24px; height: 24px; }
  .quick :global(.side .icon:hover) { background: var(--line); }
  .quick :global(.item:hover .side), .quick :global(.item:focus-within .side) { display: flex; }
</style>
