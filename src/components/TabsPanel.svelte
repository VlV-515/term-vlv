<script lang="ts">
  import { ArrowDown, ArrowUp, ChevronDown, ChevronRight, CopyPlus, Ellipsis, FolderPlus, Hourglass, CircleCheck, CircleX, Pencil, Plus, Server, SquareTerminal, Ungroup, X } from '@lucide/svelte';
  import { app } from '../lib/app.svelte';
  import { drag } from '../lib/drag.svelte';
  import { t } from '../lib/i18n.svelte';
  import { keysOf } from '../lib/shortcuts';
  import { ui, type MenuItem } from '../lib/ui.svelte';
  import { COLORS, type Group, type Tab } from '../lib/workspace';

  const loose = $derived(app.tabs.filter((tab) => !app.groups.some((group) => group.id === tab.group)));
  const SIGNS = { waiting: Hourglass, done: CircleCheck, failed: CircleX };

  const tabMenu = (tab: Tab): MenuItem[] => [
    { label: t('rename'), icon: Pencil, run: () => app.renameTab(tab) },
    { label: t('duplicate'), icon: CopyPlus, run: () => app.duplicate(tab) },
    { label: t('moveUp'), icon: ArrowUp, key: keysOf('move-up'), run: () => app.moveTab(tab.id, -1) },
    { label: t('moveDown'), icon: ArrowDown, key: keysOf('move-down'), run: () => app.moveTab(tab.id, 1) },
    ...app.groups.filter((group) => group.id !== tab.group).map((group, at) => ({ label: t('moveToGroup', { name: group.name }), color: `var(--group-${group.color})`, divider: at === 0, run: () => app.toGroup(tab.id, group.id) })),
    ...(tab.group ? [{ label: t('noGroup'), icon: Ungroup, run: () => app.toGroup(tab.id, null) }] : []),
    { label: t('newGroup'), icon: FolderPlus, run: () => app.newGroup(tab.id) },
    { label: t('close'), icon: X, divider: true, run: () => app.closeTabs([tab]) },
  ];
  const groupMenu = (group: Group): MenuItem[] => [
    { label: t('newTab'), icon: Plus, run: () => app.newTab(undefined, { group: group.id }) },
    { label: t('rename'), icon: Pencil, run: async () => { const name = await ui.askName(t('rename'), group.name); if (name) app.changeGroup(group.id, { name }); } },
    ...COLORS.map((color, at) => ({ label: t(`color.${color}`), color: `var(--group-${color})`, checked: group.color === color, divider: at === 0, run: () => app.changeGroup(group.id, { color }) })),
    { label: t('ungroup'), icon: Ungroup, divider: true, run: () => app.ungroup(group.id) },
    { label: t('closeGroup'), icon: X, danger: true, run: () => app.closeGroup(group) },
  ];

  const isGroup = (id: string) => app.groups.some((group) => group.id === id);
  function dragTab(event: PointerEvent, tab: Tab) {
    drag.start(event, {
      label: app.titleOf(tab),
      over: (id, at) => {
        if (isGroup(id) || id === 'loose') return { id, where: 'inside' };
        // Files and bookmarks can also be under the pointer.
        const isTab = id !== tab.id && app.tabs.some((other) => other.id === id);
        return isTab ? { id, where: at < 0.5 ? 'before' : 'after' } : null;
      },
      drop: ({ id, where }) => {
        if (id === 'loose') app.toGroup(tab.id, null);
        else if (where === 'inside') app.toGroup(tab.id, id);
        else app.dropTab(tab.id, id, where === 'after');
      },
    });
  }
  function dragGroup(event: PointerEvent, group: Group) {
    drag.start(event, {
      label: group.name,
      over: (id, at) => (id !== group.id && isGroup(id) ? { id, where: at < 0.5 ? 'before' : 'after' } : null),
      drop: ({ id, where }) => app.moveGroup(group.id, id, where === 'after'),
    });
  }
</script>

{#snippet row(tab: Tab)}
  {const notice = $derived(app.noticeOf(tab))}
  {const status = $derived(app.status[tab.focus])}
  {const Icon = $derived(notice ? SIGNS[notice.kind] : status?.host ? Server : SquareTerminal)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class={['tab', { on: tab.id === app.activeId, notice }, notice?.kind, drag.over(tab.id)]} data-drop={tab.id} onpointerdown={(e) => dragTab(e, tab)} oncontextmenu={(e) => ui.openMenu(e, app.titleOf(tab), tabMenu(tab))} onauxclick={(e) => e.button === 1 && app.closeTabs([tab])}>
    <button class="open" aria-current={tab.id === app.activeId ? 'page' : undefined} aria-label="{app.titleOf(tab)}, {app.subtitleOf(tab)}" onclick={() => app.goTo(tab.id)} ondblclick={() => app.renameTab(tab)}></button>
    <span class="sign">{#if !notice && status?.command && !status.host}<i class="spin"></i>{:else}<Icon size={15} />{/if}</span>
    <span class="text">
      <b class="cut">{app.titleOf(tab)}</b>
      <span class="sub cut">{app.subtitleOf(tab)}</span>
    </span>
    {#if app.isProduction(status?.host)}<span class="production">{t('production')}</span>{/if}
    <span class="side">
      <button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, app.titleOf(tab), tabMenu(tab))}><Ellipsis size={15} /></button>
      <button class="icon" aria-label={t('close')} title={t('close')} onclick={() => app.closeTabs([tab])}><X size={15} /></button>
    </span>
  </div>
{/snippet}

<aside aria-label={t('tabs')}>
  <div class="head">
    <h2 class="grow">{t('tabs')}</h2>
    <button class="icon" aria-label={t('newGroup')} title={t('newGroup')} onclick={() => app.newGroup()}><FolderPlus size={15} /></button>
    <button class="icon" aria-label={t('newTab')} title="{t('newTab')} (⌘T)" onclick={() => app.newTab()}><Plus size={16} /></button>
  </div>
  <div class="list">
    {#each app.groups as group (group.id)}
      {const tabs = $derived(app.tabs.filter((tab) => tab.group === group.id))}
      <section style:--color="var(--group-{group.color})">
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class={['group', drag.over(group.id)]} data-drop={group.id} onpointerdown={(e) => dragGroup(e, group)} oncontextmenu={(e) => ui.openMenu(e, group.name, groupMenu(group))}>
          <button class="name" aria-expanded={group.open} onclick={() => app.changeGroup(group.id, { open: !group.open })}>
            {#if group.open}<ChevronDown size={14} />{:else}<ChevronRight size={14} />{/if}
            <i class="dot"></i><span class="cut">{group.name}</span>
            <span class="muted">{tabs.length}</span>
            {#if !group.open && tabs.some((tab) => app.noticeOf(tab))}<i class="dot pulse"></i>{/if}
          </button>
          <span class="side"><button class="icon" aria-label={t('more')} title={t('more')} onclick={(e) => ui.openMenu(e, group.name, groupMenu(group))}><Ellipsis size={15} /></button></span>
        </div>
        {#if group.open}<div class="inside">{#each tabs as tab (tab.id)}{@render row(tab)}{/each}</div>{/if}
      </section>
    {/each}
    {#each loose as tab (tab.id)}{@render row(tab)}{/each}
    <div class={['rest', drag.over('loose')]} data-drop="loose"></div>
  </div>
</aside>

<style>
  aside { display: flex; flex-direction: column; height: 100%; background: var(--panel); }
  .head { display: flex; align-items: center; min-height: 36px; padding: 4px 8px 0 14px; }
  h2 { font-size: 12px; font-weight: 600; color: var(--muted); }
  .list { flex: 1; display: flex; flex-direction: column; overflow: auto; padding: 0 8px; }
  .rest { flex: 1; min-height: 28px; margin-top: 2px; border-radius: 8px; }
  section { margin-top: 6px; }
  .tab, .group { position: relative; display: flex; align-items: center; border-radius: 8px; }
  .tab { gap: 9px; margin-top: 2px; padding: 6px 6px 6px 9px; }
  .tab:hover { background: color-mix(in srgb, var(--raised) 60%, transparent); }
  .tab.on { background: var(--raised); }
  .tab.on .sign { color: var(--accent-ink); }
  .open { position: absolute; inset: 0; border-radius: 8px; }
  .open:hover:not(:disabled) { background: none; }
  .sign { display: grid; place-items: center; width: 15px; color: var(--muted); flex: none; }
  .sign, .text, .production { position: relative; pointer-events: none; }
  .text { flex: 1; }
  b, .sub { display: block; }
  b { font-weight: 500; color: var(--strong); }
  .sub { font-size: 12px; color: var(--muted); }
  .side { position: relative; display: none; }
  .side .icon { width: 24px; height: 24px; }
  .tab:hover .side, .tab:focus-within .side { display: flex; }
  .group .side { display: flex; opacity: 0; }
  .group:hover .side, .group:focus-within .side { opacity: 1; }
  .name { flex: 1; display: flex; align-items: center; gap: 7px; padding: 4px 6px; font-weight: 600; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--color); flex: none; }
  .pulse { background: var(--accent); }
  .inside { margin-left: 12px; padding-left: 6px; border-left: 1px solid var(--line); }
  .spin { width: 13px; height: 13px; border-radius: 50%; border: 2px solid var(--line); border-top-color: var(--accent); animation: turn 1s linear infinite; }
  @keyframes turn { to { transform: rotate(1turn); } }
  .notice { background: color-mix(in srgb, var(--tone) 16%, transparent); animation: glow 1.5s ease-in-out infinite; }
  .notice .sign, .notice .sub { color: var(--tone-ink, var(--tone)); }
  .notice .sub { font-weight: 500; }
  @keyframes glow {
    0%, 100% { box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--tone) 45%, transparent); }
    50% { box-shadow: inset 0 0 0 2px var(--tone), 0 0 14px color-mix(in srgb, var(--tone) 55%, transparent); }
  }
  @media (prefers-reduced-motion: reduce) {
    .spin { animation: none; }
    .notice { animation: none; box-shadow: inset 0 0 0 2px var(--tone); }
  }
</style>
