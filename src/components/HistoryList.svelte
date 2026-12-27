<script lang="ts">
  import { CornerDownLeft, Copy, Download, Ellipsis, Play, Star, Trash2 } from '@lucide/svelte';
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { ago, duration } from '../lib/format';
  import { t } from '../lib/i18n.svelte';
  import type { HistoryEntry } from '../lib/types';
  import { ui, type MenuItem } from '../lib/ui.svelte';
  import { shortPath } from '../lib/workspace';

  const FILTERS = ['all', 'here', 'servers', 'failed'] as const;
  let filter = $state<(typeof FILTERS)[number]>('all');
  let text = $state('');
  let found = $state.raw<HistoryEntry[] | null>(null);
  let request = 0;

  async function search() {
    const mine = ++request;
    const query = { text, cwd: filter === 'here' ? app.folderOf(app.pane) : null, servers: filter === 'servers', failed: filter === 'failed', limit: 200 };
    const entries = await api.searchHistory(query).catch((error) => (ui.fail(error), []));
    if (mine === request) found = entries;
  }
  $effect(() => {
    void search();
  });
  async function change(run: () => Promise<unknown>) {
    await run().catch(ui.fail);
    await search();
  }
  const importZsh = () => change(async () => ui.toast(t('imported', { count: await api.importHistory() })));
  async function clear() {
    if (await ui.ask({ title: `${t('clearHistory')}?`, text: t('clearHistoryBody'), action: t('clearHistory'), danger: true })) await change(api.clearHistory);
  }
  const menu = (entry: HistoryEntry): MenuItem[] => [
    { label: t('insert'), icon: CornerDownLeft, run: () => app.type(entry.command) },
    { label: t('run'), icon: Play, run: () => app.type(entry.command, true) },
    { label: t('copy'), icon: Copy, run: () => api.copyText(entry.command).then(() => ui.toast(t('copied')), ui.fail) },
    { label: t('saveFavorite'), icon: Star, run: () => app.editFavorite({ command: entry.command }) },
    { label: t('forget'), icon: Trash2, danger: true, divider: true, run: () => change(() => api.removeHistory(entry.command)) },
  ];
  const about = (entry: HistoryEntry) =>
    [entry.at ? ago(entry.at) : '', entry.host ?? (entry.cwd ? shortPath(entry.cwd, app.home) : ''), entry.ms >= 1000 ? duration(entry.ms) : ''].filter(Boolean).join(' · ');
</script>

<div class="tools">
  <input class="field" type="search" placeholder={t('searchHistory')} aria-label={t('searchHistory')} spellcheck="false" bind:value={text} />
  <div class="row chips">
    {#each FILTERS as id (id)}<button aria-pressed={filter === id} onclick={() => (filter = id)}>{t(`filter.${id}`)}</button>{/each}
    <span class="grow"></span>
    <button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, t('history'), [{ label: t('importZsh'), icon: Download, run: importZsh }, { label: t('clearHistory'), icon: Trash2, danger: true, run: clear }])}><Ellipsis size={15} /></button>
  </div>
</div>
<div class="list">
  {#each found ?? [] as entry (entry.command)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="item" oncontextmenu={(e) => ui.openMenu(e, entry.command, menu(entry))}>
      <button class="open" aria-label="{t('insert')}: {entry.command}" title={entry.command} onclick={() => app.type(entry.command)}></button>
      <i class={{ bad: entry.code }} title={entry.code ? t('failed') : undefined}></i>
      <span class="text"><code class="cut">{entry.command.replace(/\n/g, ' ↵ ')}</code><small class="cut">{about(entry)}</small></span>
      <span class="side"><button class="icon" aria-label={t('saveFavorite')} title={t('saveFavorite')} onclick={() => app.editFavorite({ command: entry.command })}><Star size={14} /></button><button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, entry.command, menu(entry))}><Ellipsis size={15} /></button></span>
    </div>
  {:else}
    {#if found}<p class="empty">{t('nothing')}</p>{#if !text && filter === 'all'}<button class="soft row import" onclick={importZsh}><Download size={15} />{t('importZsh')}</button>{/if}{/if}
  {/each}
</div>
<p class="note">{t('historyNote')}</p>

<style>
  .chips button:not(.icon) { padding: 2px 9px; font-size: 12px; background: var(--raised); }
  .chips button[aria-pressed='true']:not(.icon) { background: var(--accent); color: var(--on-accent); }
  .chips { gap: 4px; }
  .cut { display: block; }
  i { width: 6px; height: 6px; border-radius: 50%; background: var(--line); flex: none; }
  .bad { background: var(--danger); }
  .import { margin: 0 auto 12px; }
</style>
