<!-- A list with groups, shared by the favorites and the servers. -->
<script lang="ts" generics="T extends { id: string; group: string | null }">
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
    row: Snippet<[T]>;
    /** What else can be done with a group. */
    actions?: (group: Group, items: T[]) => MenuItem[];
  }
  let { kind, items, empty, row, actions = () => [] }: Props = $props();
  const groups = $derived(app.library.groups[kind]);
  const inside = $derived((id: string | null) => items.filter((item) => item.group === id));

  const menu = (group: Group): MenuItem[] => [
    ...actions(group, inside(group.id)),
    { label: t('rename'), icon: Pencil, run: async () => { const name = await ui.askName(t('rename'), group.name); if (name) app.changeListGroup(kind, group.id, { name }); } },
    ...COLORS.map((color, at) => ({ label: t(`color.${color}`), color: `var(--group-${color})`, checked: group.color === color, divider: at === 0, run: () => app.changeListGroup(kind, group.id, { color }) })),
    { label: t('removeGroup'), icon: Trash2, danger: true, divider: true, run: () => app.removeListGroup(kind, group.id) },
  ];
  const dragGroup = (event: PointerEvent, group: Group) =>
    drag.start(event, {
      label: group.name,
      over: (id, at) => (id !== group.id && groups.some((x) => x.id === id) ? { id, where: at < 0.5 ? 'before' : 'after' } : null),
      drop: ({ id, where }) => app.moveListGroup(kind, group.id, id, where === 'after'),
    });
</script>

<div class="list">
  {#each groups as group (group.id)}
    {const own = $derived(inside(group.id))}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class={['item', 'group', drag.over(group.id)]} data-drop={group.id} onpointerdown={(e) => dragGroup(e, group)} oncontextmenu={(e) => ui.openMenu(e, group.name, menu(group))}>
      <button class="open" aria-label={group.name} aria-expanded={group.open} onclick={() => app.changeListGroup(kind, group.id, { open: !group.open })}></button>
      {#if group.open}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}
      <span class="text cut"><i style:background="var(--group-{group.color})"></i>{group.name} <span class="muted">{own.length}</span></span>
      <span class="side"><button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, group.name, menu(group))}><Ellipsis size={15} /></button></span>
    </div>
    {#if group.open}
      <div class="inside">{#each own as item (item.id)}{@render row(item)}{:else}<p class="muted">{t('emptyGroup')}</p>{/each}</div>
    {/if}
  {/each}
  {#each inside(null) as item (item.id)}{@render row(item)}{/each}
  {#if !items.length}<p class="empty">{empty}</p>{/if}
  {#if groups.length}<div class={['end', drag.over('no-group')]} data-drop="no-group"></div>{/if}
</div>

<style>
  .group { font-weight: 600; }
  i { display: inline-block; width: 8px; height: 8px; margin-right: 7px; border-radius: 50%; }
  .inside { margin-left: 14px; padding-left: 6px; border-left: 1px solid var(--line); }
  .inside p { padding: 4px 8px; font-size: 12px; }
  .end { height: 22px; border-radius: 8px; }
</style>
