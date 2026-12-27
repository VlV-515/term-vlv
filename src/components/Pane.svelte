<script lang="ts">
  import { ClipboardPaste, Columns2, Copy, Eraser, Rows2, Search, Server, SquareTerminal, X } from '@lucide/svelte';
  import { untrack } from 'svelte';
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { files } from '../lib/files.svelte';
  import { t } from '../lib/i18n.svelte';
  import { keysOf } from '../lib/shortcuts';
  import { terminals } from '../lib/terminals';
  import { ui } from '../lib/ui.svelte';
  import { shortPath } from '../lib/workspace';
  import FindBar from './FindBar.svelte';

  let { id, several }: { id: string; several: boolean } = $props();
  const host = $derived(app.status[id]?.host ?? null);
  const production = $derived(app.isProduction(host));
  const active = $derived(app.pane === id);
  const browsing = $derived(files.open && active);

  // Only the pane decides when it starts: its state must not start it again.
  const attach = (element: HTMLElement) => untrack(() => terminals.attach(id, element, app.paneOptions(id)));

  function browse() {
    const show = !browsing;
    app.focusPane(id);
    files.open = show;
  }
  function menu(event: MouseEvent) {
    app.focusPane(id);
    const text = terminals.selection(id);
    const action = (id: string) => ({ key: keysOf(id), run: () => app.run(id) });
    ui.openMenu(event, t('terminal'), [
      { label: t('copy'), icon: Copy, key: '⌘C', disabled: !text, run: () => api.copyText(text).catch(ui.fail) },
      { label: t('paste'), icon: ClipboardPaste, key: '⌘V', run: () => api.readClipboard().then((text) => terminals.paste(id, text), ui.fail) },
      { label: t('findInTerminal'), icon: Search, divider: true, ...action('find') },
      { label: t('clear'), icon: Eraser, ...action('clear') },
      { label: t('splitRight'), icon: Columns2, divider: true, ...action('split-right') },
      { label: t('splitDown'), icon: Rows2, ...action('split-down') },
      { label: t('close'), icon: X, ...action('close') },
    ]);
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={['pane', { dim: several && !active }]} data-pane={id} onfocusin={() => app.focusPane(id)} onpointerdown={() => app.focusPane(id)}>
  {#if host || several}
    <div class={['bar', { danger: production }]}>
      {#if host}<Server size={14} />{:else}<SquareTerminal size={14} />{/if}
      <span class="grow cut">
        {#if host}{t('connectedTo')} <b>{host.user ? `${host.user}@${host.address}` : host.address}</b>{:else}{shortPath(app.folderOf(id) ?? app.home, app.home)}{/if}
      </span>
      {#if production}<span class="production">{t('production')}</span>{/if}
      {#if host}<button class={browsing ? 'soft' : 'primary'} onclick={browse}>{browsing ? t('hideFiles') : t('browse')}</button>{/if}
      {#if several}<button class="icon" aria-label={t('closePane')} title="{t('closePane')} (⌘W)" onclick={() => app.closePane(id)}><X size={15} /></button>{/if}
    </div>
  {/if}
  <div class="area">
    <div class="terminal" oncontextmenu={menu} {@attach attach}></div>
    {#if active && app.finding}<FindBar pane={id} />{/if}
  </div>
  {#if app.flash?.pane === id}<div class="flash {app.flash.kind}" onanimationend={() => (app.flash = null)}></div>{/if}
</div>

<style>
  .pane { position: relative; display: flex; flex-direction: column; height: 100%; background: var(--bg); }
  .bar { display: flex; align-items: center; gap: 7px; min-height: 36px; padding: 4px 6px 4px 12px; border-bottom: 1px solid var(--line); font-size: 12px; color: var(--muted); }
  .bar.danger { background: color-mix(in srgb, var(--danger) 18%, var(--bg)); color: var(--ink); font-weight: inherit; }
  .bar button:not(.icon) { padding: 2px 10px; white-space: nowrap; }
  b { font-weight: 500; color: var(--strong); }
  .area { position: relative; flex: 1; min-height: 0; }
  .terminal { position: absolute; inset: 0; padding: 8px 0 4px 12px; overflow: hidden; }
  .dim .terminal { opacity: 0.68; }
  .terminal :global(.terminal-host) { height: 100%; }
  .flash { position: absolute; inset: 0; z-index: 3; pointer-events: none; animation: flash 1.6s ease-out both; }
  @keyframes flash {
    0%, 40% { box-shadow: inset 0 0 0 2px var(--tone), inset 0 0 40px color-mix(in srgb, var(--tone) 35%, transparent); }
    100% { box-shadow: none; }
  }
</style>
