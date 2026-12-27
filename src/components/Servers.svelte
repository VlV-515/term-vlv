<script lang="ts">
  import { AppWindow, Ellipsis, FolderOpen, FolderPlus, Server, ShieldAlert, SquareTerminal } from '@lucide/svelte';
  import { app } from '../lib/app.svelte';
  import { drag } from '../lib/drag.svelte';
  import { files } from '../lib/files.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { Host } from '../lib/types';
  import { ui, type MenuItem } from '../lib/ui.svelte';
  import Grouped from './Grouped.svelte';

  type Row = Host & { id: string; group: string | null };
  const list = $derived(
    app.servers.map((server): Row => ({ ...server, id: server.name, group: app.library.serverGroup[server.name] ?? null })),
  );

  const production = (name: string) => app.library.production.includes(name);
  function connectFiles(name: string) {
    app.connect(name);
    files.open = true;
  }
  const menu = ({ name, group }: Row): MenuItem[] => [
    { label: t('connect'), icon: SquareTerminal, run: () => app.connect(name) },
    { label: t('connectFiles'), icon: FolderOpen, run: () => connectFiles(name) },
    { label: production(name) ? t('unmarkProduction') : t('markProduction'), icon: ShieldAlert, divider: true, run: () => app.toggleProduction(name) },
    ...app.groupItems('servers', name, group),
  ];
  // Their order is the one of the file, so another server only tells the group.
  const dragItem = (event: PointerEvent, server: Row) =>
    drag.start(event, {
      label: server.name,
      over(id) {
        const target = list.find((x) => x.id === id);
        const group = target ? (target.group ?? 'no-group') : id;
        const known = group === 'no-group' || app.library.groups.servers.some((x) => x.id === group);
        return known && group !== (server.group ?? 'no-group') ? { id: group, where: 'inside' } : null;
      },
      drop: ({ id }) => app.toListGroup('servers', server.name, id === 'no-group' ? null : id),
    });
</script>

{#if list.length}
  <div class="tools"><button class="soft row" onclick={() => app.newListGroup('servers')}><FolderPlus size={15} />{t('newGroup')}</button></div>
{/if}
<Grouped kind="servers" items={list} empty={t('emptyServers')} actions={(group, items) => [{ label: t('openAll'), icon: AppWindow, disabled: !items.length, run: () => app.connectAll(group, items.map((x) => x.name)) }]}>
  {#snippet row(server: Row)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="item" data-drop={server.id} onpointerdown={(e) => dragItem(e, server)} oncontextmenu={(e) => ui.openMenu(e, server.name, menu(server))}>
      <button class="open" aria-label="{t('connect')}: {server.name}" onclick={() => app.connect(server.name)}></button>
      <Server size={15} />
      <span class="text"><span class="cut">{server.name}</span><small class="cut">{[server.user, server.address].filter(Boolean).join('@')}</small></span>
      {#if production(server.name)}<span class="production">{t('production')}</span>{/if}
      <span class="side">
        <button class="icon" aria-label={t('connectFiles')} title={t('connectFiles')} onclick={() => connectFiles(server.name)}><FolderOpen size={14} /></button>
        <button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, server.name, menu(server))}><Ellipsis size={15} /></button>
      </span>
    </div>
  {/snippet}
</Grouped>
<p class="note">{t('serversNote')}</p>

<style>
  .cut { display: block; }
</style>
