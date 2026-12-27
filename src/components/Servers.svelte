<script lang="ts">
  import { Ellipsis, FolderOpen, Server, ShieldAlert, SquareTerminal } from '@lucide/svelte';
  import { app } from '../lib/app.svelte';
  import { files } from '../lib/files.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { Host } from '../lib/types';
  import { ui, type MenuItem } from '../lib/ui.svelte';

  const production = (name: string) => app.library.production.includes(name);
  function connectFiles(name: string) {
    app.connect(name);
    files.open = true;
  }
  const menu = ({ name }: Host): MenuItem[] => [
    { label: t('connect'), icon: SquareTerminal, run: () => app.connect(name) },
    { label: t('connectFiles'), icon: FolderOpen, run: () => connectFiles(name) },
    { label: production(name) ? t('unmarkProduction') : t('markProduction'), icon: ShieldAlert, divider: true, run: () => app.toggleProduction(name) },
  ];
</script>

<div class="list">
  {#each app.servers as server (server.name)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="item" oncontextmenu={(e) => ui.openMenu(e, server.name, menu(server))}>
      <button class="open" aria-label="{t('connect')}: {server.name}" onclick={() => app.connect(server.name)}></button>
      <Server size={15} />
      <span class="text"><span class="cut">{server.name}</span><small class="cut">{[server.user, server.address].filter(Boolean).join('@')}</small></span>
      {#if production(server.name)}<span class="production">{t('production')}</span>{/if}
      <span class="side">
        <button class="icon" aria-label={t('connectFiles')} title={t('connectFiles')} onclick={() => connectFiles(server.name)}><FolderOpen size={14} /></button>
        <button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, server.name, menu(server))}><Ellipsis size={15} /></button>
      </span>
    </div>
  {:else}<p class="empty">{t('emptyServers')}</p>{/each}
</div>
<p class="note">{t('serversNote')}</p>

<style>
  .cut { display: block; }
</style>
