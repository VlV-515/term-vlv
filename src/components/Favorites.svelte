<script lang="ts">
  import { Copy, CornerDownLeft, Ellipsis, FolderPlus, Pencil, Play, Plus, Star, Trash2 } from '@lucide/svelte';
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { drag } from '../lib/drag.svelte';
  import { t } from '../lib/i18n.svelte';
  import { pieces, type Favorite } from '../lib/library';
  import { ui, type MenuItem } from '../lib/ui.svelte';
  import Grouped from './Grouped.svelte';

  const list = $derived(app.library.favorites);
  const menu = (favorite: Favorite): MenuItem[] => [
    { label: t('insert'), icon: CornerDownLeft, run: () => app.useFavorite(favorite, false) },
    { label: t('run'), icon: Play, run: () => app.useFavorite(favorite, true) },
    { label: t('copy'), icon: Copy, run: () => api.copyText(favorite.command).then(() => ui.toast(t('copied')), ui.fail) },
    { label: t('edit'), icon: Pencil, divider: true, run: () => app.editFavorite(favorite) },
    ...app.groupItems('favorites', favorite.id, favorite.group),
    { label: t('remove'), icon: Trash2, danger: true, divider: true, run: () => app.removeFavorite(favorite.id) },
  ];
  const dragItem = (event: PointerEvent, favorite: Favorite) =>
    drag.start(event, {
      label: favorite.name,
      over(id, at) {
        if (id === 'no-group' || app.library.groups.favorites.some((x) => x.id === id)) return { id, where: 'inside' };
        return id !== favorite.id && list.some((x) => x.id === id) ? { id, where: at < 0.5 ? 'before' : 'after' } : null;
      },
      drop({ id, where }) {
        if (where === 'inside') app.toListGroup('favorites', favorite.id, id === 'no-group' ? null : id);
        else app.moveFavorite(favorite.id, id, where === 'after');
      },
    });
</script>

<div class="tools">
  <button class="soft row" onclick={() => app.editFavorite()}><Plus size={15} />{t('newFavorite')}</button>
  <button class="soft row" aria-label={t('newGroup')} title={t('newGroup')} onclick={() => app.newListGroup('favorites')}><FolderPlus size={15} /></button>
</div>
<Grouped kind="favorites" items={list} empty={t('emptyFavorites')}>
  {#snippet row(favorite: Favorite)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class={['item', drag.over(favorite.id)]} data-drop={favorite.id} onpointerdown={(e) => dragItem(e, favorite)} oncontextmenu={(e) => ui.openMenu(e, favorite.name, menu(favorite))}>
      <button class="open" aria-label="{t('insert')}: {favorite.name}" title={favorite.command} onclick={() => app.useFavorite(favorite, false)}></button>
      <Star size={15} />
      <span class="text"><span class="cut">{favorite.name}</span><code class="cut">{#each pieces(favorite.command) as piece, at (at)}{#if piece.hole}<em>{piece.text}</em>{:else}{piece.text}{/if}{/each}</code></span>
      <span class="side">
        <button class="icon" aria-label={t('run')} title={t('run')} onclick={() => app.useFavorite(favorite, true)}><Play size={14} /></button>
        <button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, favorite.name, menu(favorite))}><Ellipsis size={15} /></button>
      </span>
    </div>
  {/snippet}
</Grouped>

<style>
  .tools { grid-template-columns: minmax(0, 1fr) auto; }
  .cut { display: block; }
  em { font-style: normal; color: var(--keyword); }
</style>
