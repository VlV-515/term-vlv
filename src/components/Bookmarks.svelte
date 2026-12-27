<script lang="ts">
  import { AppWindow, BookmarkPlus, ChevronDown, ChevronRight, Ellipsis, Folder as FolderIcon, FolderInput, FolderPlus, Laptop, Pencil, Server, Trash2 } from '@lucide/svelte';
  import { app } from '../lib/app.svelte';
  import { drag } from '../lib/drag.svelte';
  import { t } from '../lib/i18n.svelte';
  import { bookmarksIn, canMove, findItem, isFolder, type Item } from '../lib/library';
  import { ui, type MenuItem } from '../lib/ui.svelte';
  import { COLORS, serverName, shortPath, type Color } from '../lib/workspace';

  const items = $derived(app.library.bookmarks);

  function menu(item: Item): MenuItem[] {
    const own: MenuItem[] = isFolder(item)
      ? [
          { label: t('openAll'), icon: AppWindow, disabled: !bookmarksIn(item.items).length, run: () => { app.popup = null; app.openAll(item); } },
          { label: t('newFolderInside'), icon: FolderPlus, run: () => app.newFolder(item.id) },
        ]
      : [{ label: t('openInTab'), icon: AppWindow, run: () => app.openBookmark(item) }];
    const colors: MenuItem[] = isFolder(item)
      ? COLORS.map((color: Color, at) => ({ label: t(`color.${color}`), color: `var(--group-${color})`, checked: item.color === color, divider: at === 0, run: () => app.changeBookmark(item.id, { color }) }))
      : [];
    return [
      ...own,
      { label: t('rename'), icon: Pencil, run: () => app.renameBookmark(item.id, item.name) },
      { label: t('moveTo'), icon: FolderInput, run: () => app.moveBookmark(item.id) },
      ...colors,
      { label: t('remove'), icon: Trash2, danger: true, divider: true, run: () => app.removeBookmark(item.id) },
    ];
  }
  function dragItem(event: PointerEvent, item: Item) {
    drag.start(event, {
      label: item.name,
      over(id, at) {
        if (id === 'top') return { id, where: 'inside' };
        const target = findItem(items, id);
        if (!target || !canMove(items, item.id, id)) return null;
        // The middle of a folder is its inside.
        if (isFolder(target) && at > 0.25 && at < 0.75) return { id, where: 'inside' };
        return { id, where: at < 0.5 ? 'before' : 'after' };
      },
      drop: ({ id, where }) => app.dropBookmark(item.id, id === 'top' ? null : id, where),
    });
  }
</script>

{#snippet row(item: Item)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class={['item', drag.over(item.id)]} data-drop={item.id} onpointerdown={(e) => dragItem(e, item)} oncontextmenu={(e) => ui.openMenu(e, item.name, menu(item))}>
    {#if isFolder(item)}
      <button class="open" aria-label={item.name} aria-expanded={item.open} onclick={() => app.changeBookmark(item.id, { open: !item.open })}></button>
      {#if item.open}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}
      <span class="text cut"><FolderIcon size={15} color="var(--group-{item.color})" /> {item.name}</span>
    {:else}
      <button class="open" aria-label={item.name} onclick={() => app.openBookmark(item)}></button>
      {#if item.server}<Server size={15} />{:else}<Laptop size={15} />{/if}
      <span class="text"><span class="cut">{item.name}</span><small class="cut">{[item.server, item.folder && (item.server ? item.folder : shortPath(item.folder, app.home))].filter(Boolean).join(':')}</small></span>
      {#if item.server && app.library.production.includes(serverName(item.server))}<span class="production">{t('production')}</span>{/if}
    {/if}
    <span class="side"><button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, item.name, menu(item))}><Ellipsis size={15} /></button></span>
  </div>
  {#if isFolder(item) && item.open}
    <div class="inside">
      {#each item.items as child (child.id)}{@render row(child)}{:else}<p class="muted">{t('emptyFolder')}</p>{/each}
    </div>
  {/if}
{/snippet}

<div class="tools row">
  <button class="soft row" title="{t('addBookmark')} (⌥⌘B)" onclick={() => app.addBookmark()}><BookmarkPlus size={15} /><span class="cut">{t('addBookmark')}</span></button>
  <button class="soft row" title={t('newFolder')} aria-label={t('newFolder')} onclick={() => app.newFolder()}><FolderPlus size={15} /></button>
</div>
<div class="list">
  {#each items as item (item.id)}{@render row(item)}{:else}<p class="empty">{t('emptyBookmarks')}</p>{/each}
  <div class={['end', drag.over('top')]} data-drop="top"></div>
</div>

<style>
  .tools { grid-template-columns: minmax(0, 1fr) auto; }
  .cut { display: block; }
  .text :global(svg) { vertical-align: -3px; margin-right: 3px; }
  .inside { margin-left: 14px; padding-left: 6px; border-left: 1px solid var(--line); }
  .inside p { padding: 4px 8px; font-size: 12px; }
  .end { height: 22px; border-radius: 8px; }
</style>
