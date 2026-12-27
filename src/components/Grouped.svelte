<!-- A list with groups, shared by the favorites and the servers. -->
<script lang="ts" generics="T extends { id: string; name: string; group: string | null }">
  import { ChevronDown, ChevronRight, Ellipsis, Pencil, Trash2 } from '@lucide/svelte';
  import type { Snippet } from 'svelte';
  import { app } from '../lib/app.svelte';
  import { drag } from '../lib/drag.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { Kind } from '../lib/library';
  import { ui, type MenuItem } from '../lib/ui.svelte';
  import { COLORS, type Group } from '../lib/workspace';

  interface Props {
    kind: Kind;
    items: T[];
    empty: string;
    /** What is inside the row of an item. */
    row: Snippet<[T]>;
    menu: (item: T) => MenuItem[];
    /** What else can be done with a group. */
    actions?: (group: Group, items: T[]) => MenuItem[];
  }
  let { kind, items, empty, row, menu, actions = () => [] }: Props = $props();
  /** Place at the end for what has no group. No item has this id. */
  const LOOSE = '';
  const groups = $derived(app.library.groups[kind]);
  const inside = $derived((id: string | null) => items.filter((item) => item.group === id));

  const groupMenu = (group: Group): MenuItem[] => [
    ...actions(group, inside(group.id)),
    { label: t('rename'), icon: Pencil, run: async () => { const name = await ui.askName(t('rename'), group.name); if (name) app.changeListGroup(kind, group.id, { name }); } },
    ...COLORS.map((color, at) => ({ label: t(`color.${color}`), color: `var(--group-${color})`, checked: group.color === color, divider: at === 0, run: () => app.changeListGroup(kind, group.id, { color }) })),
    ...app.stepItems(groups.map((x) => x.id), group.id, (target, after) => app.moveListGroup(kind, group.id, target, after)),
    { label: t('removeGroup'), icon: Trash2, danger: true, divider: true, run: () => app.removeListGroup(kind, group.id) },
  ];
  const dragGroup = (event: PointerEvent, group: Group) =>
    drag.start(event, {
      label: group.name,
      over(id, at) {
        if (id !== group.id && groups.some((x) => x.id === id)) return { id, where: at < 0.5 ? 'before' : 'after' };
        // Over what another group has inside, it goes after that group.
        const other = items.find((x) => x.id === id)?.group;
        return other && other !== group.id ? { id: other, where: 'after' } : null;
      },
      drop: ({ id, where }) => app.moveListGroup(kind, group.id, id, where === 'after'),
    });
  const dragItem = (event: PointerEvent, item: T) =>
    drag.start(event, {
      label: item.name,
      over(id, at) {
        if (id === LOOSE || groups.some((x) => x.id === id)) return (item.group ?? LOOSE) !== id ? { id, where: 'inside' } : null;
        return id !== item.id && items.some((x) => x.id === id) ? { id, where: at < 0.5 ? 'before' : 'after' } : null;
      },
      drop({ id, where }) {
        if (where === 'inside') app.toListGroup(kind, item.id, id || null);
        else app.moveItem(kind, item.id, id, where === 'after');
      },
    });
</script>

{#snippet line(item: T)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class={['item', drag.over(item.id)]} data-drop={item.id} onpointerdown={(e) => dragItem(e, item)} oncontextmenu={(e) => ui.openMenu(e, item.name, menu(item))}>
    {@render row(item)}
  </div>
{/snippet}

<div class="list">
  {#each groups as group (group.id)}
    {const own = $derived(inside(group.id))}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class={['item', 'group', drag.over(group.id)]} data-drop={group.id} onpointerdown={(e) => dragGroup(e, group)} oncontextmenu={(e) => ui.openMenu(e, group.name, groupMenu(group))}>
      <button class="open" aria-label={group.name} aria-expanded={group.open} onclick={() => app.changeListGroup(kind, group.id, { open: !group.open })}></button>
      {#if group.open}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}
      <span class="text cut"><i style:background="var(--group-{group.color})"></i>{group.name} <span class="muted">{own.length}</span></span>
      <span class="side"><button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, group.name, groupMenu(group))}><Ellipsis size={15} /></button></span>
    </div>
    {#if group.open}
      <div class="inside">{#each own as item (item.id)}{@render line(item)}{:else}<p class="muted">{t('emptyGroup')}</p>{/each}</div>
    {/if}
  {/each}
  {#each inside(null) as item (item.id)}{@render line(item)}{/each}
  {#if !items.length}<p class="empty">{empty}</p>{/if}
  {#if groups.length}<div class={['end', drag.over(LOOSE)]} data-drop={LOOSE}></div>{/if}
</div>

<style>
  .group { font-weight: 600; }
  i { display: inline-block; width: 8px; height: 8px; margin-right: 7px; border-radius: 50%; }
  .inside { margin-left: 14px; padding-left: 6px; border-left: 1px solid var(--line); }
  .inside p { padding: 4px 8px; font-size: 12px; }
  .end { height: 22px; border-radius: 8px; }
</style>
