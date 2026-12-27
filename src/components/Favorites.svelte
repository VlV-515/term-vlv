<script lang="ts">
  import { Copy, CornerDownLeft, Ellipsis, FolderPlus, Pencil, Play, Plus, Star, Trash2 } from '@lucide/svelte';
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';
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
    ...app.placeItems('favorites', favorite.id, favorite.group),
    { label: t('remove'), icon: Trash2, danger: true, divider: true, run: () => app.removeFavorite(favorite.id) },
  ];
</script>

<div class="tools">
  <button class="soft row" onclick={() => app.editFavorite()}><Plus size={15} />{t('newFavorite')}</button>
  <button class="soft row" aria-label={t('newGroup')} title={t('newGroup')} onclick={() => app.newListGroup('favorites')}><FolderPlus size={15} /></button>
</div>
<Grouped kind="favorites" items={list} {menu} empty={t('emptyFavorites')}>
  {#snippet row(favorite: Favorite)}
    <button class="open" aria-label="{t('insert')}: {favorite.name}" title={favorite.command} onclick={() => app.useFavorite(favorite, false)}></button>
    <Star size={15} />
    <span class="text"><span class="cut">{favorite.name}</span><code class="cut">{#each pieces(favorite.command) as piece, at (at)}{#if piece.hole}<em>{piece.text}</em>{:else}{piece.text}{/if}{/each}</code></span>
    <span class="side">
      <button class="icon" aria-label={t('run')} title={t('run')} onclick={() => app.useFavorite(favorite, true)}><Play size={14} /></button>
      <button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, favorite.name, menu(favorite))}><Ellipsis size={15} /></button>
    </span>
  {/snippet}
</Grouped>

<style>
  .tools { grid-template-columns: minmax(0, 1fr) auto; }
  .cut { display: block; }
  em { font-style: normal; color: var(--keyword); }
</style>
