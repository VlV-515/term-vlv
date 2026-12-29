<script lang="ts">
  import { Columns2, Download, FolderOpen, History, PanelLeft, Plus, Rows2, Search, Server, Settings, Star } from '@lucide/svelte';
  import { app, type Popup } from '../lib/app.svelte';
  import { files } from '../lib/files.svelte';
  import { t, type Key } from '../lib/i18n.svelte';
  import { keysOf } from '../lib/shortcuts';
  import { updates } from '../lib/updates.svelte';

  const popups = [
    { id: 'favorites', icon: Star },
    { id: 'history', icon: History },
    { id: 'servers', icon: Server },
  ] as const satisfies { id: Popup; icon: unknown }[];
  const worst = $derived(app.tabs.map((tab) => app.noticeOf(tab)?.kind).filter(Boolean).sort().at(-1));
  const update = $derived(updates.phase === 'downloading' ? t('updateDownloading', { percent: updates.percent }) : t('updateTo', { version: updates.version }));
  const tip = (label: Key, id: string) => `${t(label)} (${keysOf(id)})`;
</script>

<header data-tauri-drag-region>
  <button class="icon tabs" aria-label={t('toggleTabs')} title={tip('toggleTabs', 'tabs')} aria-pressed={app.panelShown} onclick={() => app.run('tabs')}>
    <PanelLeft size={16} />
    {#if !app.panelShown && app.noticeCount}<span class="badge {worst}" aria-label={t('noticeCount', { count: app.noticeCount })}>{app.noticeCount}</span>{/if}
  </button>
  <i></i>
  {#each popups as { id, icon: Icon } (id)}
    <button class="icon popup" aria-label={t(id)} title={tip(id, id)} aria-expanded={app.popup === id} aria-pressed={app.popup === id} onclick={() => app.toggle(id)}><Icon size={16} /></button>
  {/each}
  <button class="search" onclick={() => app.run('palette')}><Search size={14} /><span class="cut">{t('palette')}</span><kbd>⌘K</kbd></button>
  {#if updates.version}
    <button class="update row" aria-label={update} title={update} onclick={() => (app.section = 'updates')}><Download size={14} /><span>{updates.phase === 'downloading' ? `${updates.percent}%` : update}</span></button>
  {/if}
  <button class="icon" aria-label={t('newTab')} title={tip('newTab', 'new-tab')} onclick={() => app.run('new-tab')}><Plus size={17} /></button>
  <button class="icon wide" aria-label={t('splitRight')} title={tip('splitRight', 'split-right')} onclick={() => app.run('split-right')}><Columns2 size={16} /></button>
  <button class="icon wide" aria-label={t('splitDown')} title={tip('splitDown', 'split-down')} onclick={() => app.run('split-down')}><Rows2 size={16} /></button>
  <button class="icon" aria-label={t('files')} title={tip('files', 'files')} aria-pressed={files.open} onclick={files.toggle}><FolderOpen size={16} /></button>
  <button class="icon" aria-label={t('settings')} title={tip('settings', 'settings')} onclick={() => app.run('settings')}><Settings size={16} /></button>
</header>

<style>
  /* The left side is where macOS draws the window buttons. */
  header { display: flex; align-items: center; gap: 2px; padding: 0 8px 0 84px; background: var(--panel); border-bottom: 1px solid var(--line); }
  i { width: 1px; height: 18px; margin: 0 4px; background: var(--line); flex: none; }
  .icon { width: 28px; height: 28px; }
  .tabs { position: relative; }
  .search { display: flex; align-items: center; gap: 8px; flex: 0 1 420px; margin: 0 auto; padding: 3px 10px; background: var(--bg); border: 1px solid var(--line); color: var(--muted); }
  .update { flex: none; margin-right: 4px; padding: 3px 10px; border: 1px solid var(--accent); color: var(--accent-ink); }
  .badge { position: absolute; top: -1px; right: -3px; min-width: 15px; padding: 0 4px; border-radius: 8px; background: var(--tone); color: var(--bg); font-size: 10px; font-weight: 700; line-height: 15px; }
  @media (max-width: 640px) { .wide, .search kbd, .update span { display: none; } }
</style>
