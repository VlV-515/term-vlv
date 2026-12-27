<script lang="ts">
  import { ArrowUp, ClipboardPaste, Columns2, Copy, CopyPlus, Download, Eye, EyeOff, File, FilePlus, FileSymlink, Folder, FolderOpen, FolderPlus, Laptop, Link, Pencil, RefreshCw, Scissors, Server, SquareArrowOutUpRight, SquareTerminal, Trash2, Upload, X } from '@lucide/svelte';
  import { api } from '../lib/api';
  import { drag } from '../lib/drag.svelte';
  import { steps } from '../lib/file-list';
  import { files, type Side } from '../lib/files.svelte';
  import { date, size } from '../lib/format';
  import { t } from '../lib/i18n.svelte';
  import type { FileEntry } from '../lib/types';
  import { ui, type MenuItem } from '../lib/ui.svelte';
  import { joinPath, parentPath } from '../lib/workspace';

  let { side, main }: { side: Side; main: boolean } = $props();
  const key = $derived(main ? 'main' : 'mac');
  const chosen = $derived(side.selected);
  const held = $derived(files.clipboard);
  const isCut = (name: string) => !!held?.cut && held.from.pane === side.pane && held.from.server === side.place.server && held.from.folder === side.folder && held.names.includes(name);
  const canSend = $derived(!!side.server || !!files.other(side)?.server);
  let list = $state<HTMLElement>();

  function menu(entry?: FileEntry): MenuItem[] {
    const local = side.pane === null;
    const paste: MenuItem = { label: t('paste'), icon: ClipboardPaste, key: '⌘V', disabled: !held, run: () => files.paste(side) };
    if (!entry)
      return [
        { label: t('newFolder'), icon: FolderPlus, run: () => files.make(side, true) },
        { label: t('newFile'), icon: FilePlus, run: () => files.make(side, false) },
        paste,
        { label: t('copyPath'), icon: Link, divider: true, run: () => files.copyPath(side) },
        { label: t('goHere'), icon: SquareTerminal, run: () => files.goHere(side) },
        { label: t('reload'), icon: RefreshCw, run: side.reload },
      ];
    const names = side.selected;
    const path = joinPath(side.folder, entry.name);
    return [
      { label: entry.opens ? t('open') : t('preview'), icon: entry.opens ? FolderOpen : Eye, disabled: names.length > 1, run: () => files.enter(side, entry) },
      ...(local ? [{ label: t('reveal'), icon: SquareArrowOutUpRight, run: () => api.revealFile(path).catch(ui.fail) }] : []),
      ...(canSend ? [{ label: side.server ? t('download') : t('upload'), icon: side.server ? Download : Upload, run: () => files.send(side, names) }] : []),
      { label: t('copy'), icon: Copy, key: '⌘C', divider: true, run: () => files.hold(side, names, false) },
      { label: t('cut'), icon: Scissors, key: '⌘X', run: () => files.hold(side, names, true) },
      paste,
      { label: t('duplicate'), icon: CopyPlus, run: () => files.transfer(side.place, names, side.place, false) },
      { label: t('rename'), icon: Pencil, key: '↩', disabled: names.length > 1, run: () => files.rename(side, entry.name) },
      { label: t('copyPath'), icon: Link, run: () => files.copyPath(side, entry.name) },
      { label: local ? t('toTrashAction') : t('remove'), icon: Trash2, key: '⌘⌫', danger: true, divider: true, run: () => files.remove(side, names) },
    ];
  }
  function openMenu(event: MouseEvent, entry?: FileEntry) {
    if (entry && !side.selected.includes(entry.name)) side.pick(entry.name);
    ui.openMenu(event, entry?.name ?? side.label, menu(entry));
  }

  /** Column and folder of a place to drop: `main`, or `main:name`. */
  function target(id: string) {
    const [where, name] = [id.split(':')[0], id.slice(id.indexOf(':') + 1)];
    const to = where === 'main' ? files.side : where === 'mac' ? files.mac : null;
    return to && { to, folder: id.includes(':') ? joinPath(to.folder, name) : to.folder, name: id.includes(':') ? name : null };
  }
  function dragFiles(event: PointerEvent, entry: FileEntry) {
    const names = side.selected.includes(entry.name) ? side.selected : [entry.name];
    drag.start(event, {
      label: names.length > 1 ? t('items', { count: names.length }) : entry.name,
      over(id) {
        const found = target(id);
        if (!found || (found.to === side && (!found.name || names.includes(found.name)))) return null;
        return { id, where: 'inside' };
      },
      // As in Finder: inside the same place it moves, unless ⌥ is pressed.
      drop: ({ id }, e) => {
        const { to, folder } = target(id)!;
        void files.transfer(side.place, names, { ...to.place, folder }, to.pane === side.pane && !e.altKey);
      },
    });
  }
  function pick(event: MouseEvent, entry: FileEntry) {
    side.pick(entry.name, { one: event.metaKey, range: event.shiftKey });
  }
  function keys(e: KeyboardEvent) {
    const entry = side.shown.find((x) => x.name === side.selected[0]);
    const actions: Record<string, () => unknown> = e.metaKey
      ? {
          c: () => files.hold(side, chosen, false),
          x: () => files.hold(side, chosen, true),
          v: () => files.paste(side),
          a: () => (side.selected = side.shown.map((x) => x.name)),
          Backspace: () => files.remove(side, chosen),
          ArrowUp: () => side.go(parentPath(side.folder)),
          ArrowDown: () => entry && files.enter(side, entry),
        }
      : {
          Enter: () => entry && files.rename(side, entry.name),
          ' ': () => entry && files.enter(side, entry),
          ArrowDown: () => move(1, e.shiftKey),
          ArrowUp: () => move(-1, e.shiftKey),
        };
    const action = actions[e.key];
    if (!action || e.altKey || e.ctrlKey) return;
    e.preventDefault();
    e.stopPropagation();
    action();
  }
  function move(by: 1 | -1, range: boolean) {
    const name = side.step(by, range);
    if (name) list?.querySelector(`[data-name="${CSS.escape(name)}"]`)?.scrollIntoView({ block: 'nearest' });
  }
  /** The Edit menu of macOS sends these, not the keys. */
  function clipboard(event: ClipboardEvent, run: () => unknown) {
    event.preventDefault();
    run();
  }
  const columns = [
    { by: 'name', label: 'name' },
    { by: 'size', label: 'size' },
    { by: 'modified', label: 'modified' },
  ] as const;
</script>

<section class={['column', drag.over(key)]} data-drop={key} data-files={key} aria-label={t('filesOf', { name: side.label })}>
  <div class="path">
    <button class="icon" aria-label={t('parent')} title="{t('parent')} (⌘↑)" disabled={side.folder === '/' || !side.folder} onclick={() => side.go(parentPath(side.folder))}><ArrowUp size={15} /></button>
    <span class="row where" title={side.label}>{#if side.server}<Server size={14} />{:else}<Laptop size={14} />{/if}<b class="cut">{side.label}</b></span>
    <nav aria-label={t('folder')} {@attach (nav) => { void side.folder; nav.scrollLeft = nav.scrollWidth; }}>
      {#each steps(side.folder) as step, at (step.path)}{#if at > 1}<i>/</i>{/if}<button onclick={() => side.go(step.path)}>{step.name}</button>{/each}
    </nav>
    {#if main}
      <button class="icon" aria-label={t('besideMac')} title={t('besideMac')} aria-pressed={files.both} onclick={() => files.toggleBoth()}><Columns2 size={15} /></button>
      <button class="icon" aria-label={t('hideFiles')} title="{t('hideFiles')} (⇧⌘E)" onclick={files.toggle}><X size={15} /></button>
    {/if}
  </div>
  <div class="tools">
    <input class="field" type="search" placeholder={t('filterFiles')} aria-label={t('filterFiles')} spellcheck="false" bind:value={side.filter} />
    <button class="icon" aria-label={t('hidden')} title={t('hidden')} aria-pressed={side.hidden} onclick={() => (side.hidden = !side.hidden)}>{#if side.hidden}<Eye size={15} />{:else}<EyeOff size={15} />{/if}</button>
    <button class="icon" aria-label={t('newFolder')} title={t('newFolder')} onclick={() => files.make(side, true)}><FolderPlus size={15} /></button>
    <button class="icon" aria-label={t('newFile')} title={t('newFile')} onclick={() => files.make(side, false)}><FilePlus size={15} /></button>
    <button class="icon" aria-label={t('goHere')} title={t('goHere')} onclick={() => files.goHere(side)}><SquareTerminal size={15} /></button>
    <button class="icon" aria-label={t('reload')} title={t('reload')} onclick={side.reload}><RefreshCw size={14} /></button>
  </div>
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="files" role="listbox" aria-multiselectable="true" aria-label={side.folder} tabindex="0" bind:this={list} onkeydown={keys} oncontextmenu={(e) => openMenu(e)}
    oncopy={(e) => clipboard(e, () => files.hold(side, chosen, false))} oncut={(e) => clipboard(e, () => files.hold(side, chosen, true))} onpaste={(e) => clipboard(e, () => files.paste(side))}>
    <div class="line top" role="presentation">
      {#each columns as { by, label } (by)}<button tabindex="-1" onclick={() => side.sortBy(by)}>{t(label)}{side.sort.by === by ? (side.sort.up ? ' ↑' : ' ↓') : ''}</button>{/each}
      <span>{t('permissions')}</span>
    </div>
    {#if side.error}
      <div class="empty" role="alert"><p>{side.error}</p><button class="soft" onclick={side.reload}>{t('retry')}</button></div>
    {:else}
      {#each side.shown as entry (entry.name)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
        <div class={['line', { on: chosen.includes(entry.name), cutted: isCut(entry.name) }, entry.opens && drag.over(`${key}:${entry.name}`)]} role="option" aria-selected={chosen.includes(entry.name)} data-name={entry.name} data-drop={entry.opens ? `${key}:${entry.name}` : undefined}
          onpointerdown={(e) => dragFiles(e, entry)} onclick={(e) => pick(e, entry)} ondblclick={() => files.enter(side, entry)} oncontextmenu={(e) => openMenu(e, entry)}>
          <span class={['name', { folder: entry.opens }]}>{#if entry.kind === 'link'}<FileSymlink size={15} />{:else if entry.opens}<Folder size={15} />{:else}<File size={15} />{/if}<span class="cut">{entry.name}</span></span>
          <span>{entry.opens ? '' : size(entry.size)}</span><span>{date(entry.modified)}</span><span class="mode">{entry.mode}</span>
        </div>
      {:else}<p class="empty">{side.loading ? t('loading') : side.filter ? t('nothing') : t('emptyFiles')}</p>{/each}
    {/if}
  </div>
  <div class="bottom">
    {#if chosen.length}
      <span class="grow cut">{t('selected', { count: chosen.length })}</span>
      {#if canSend}<button class="icon" aria-label={side.server ? t('download') : t('upload')} title={side.server ? t('download') : t('upload')} onclick={() => files.send(side, chosen)}>{#if side.server}<Download size={15} />{:else}<Upload size={15} />{/if}</button>{/if}
      <button class="icon" aria-label={t('copy')} title="{t('copy')} (⌘C)" onclick={() => files.hold(side, chosen, false)}><Copy size={15} /></button>
      <button class="icon" aria-label={t('cut')} title="{t('cut')} (⌘X)" onclick={() => files.hold(side, chosen, true)}><Scissors size={15} /></button>
      <button class="icon" aria-label={t('rename')} title={t('rename')} disabled={chosen.length > 1} onclick={() => files.rename(side, chosen[0])}><Pencil size={15} /></button>
      <button class="icon" aria-label={side.pane ? t('remove') : t('toTrashAction')} title={side.pane ? t('remove') : t('toTrashAction')} onclick={() => files.remove(side, chosen)}><Trash2 size={15} /></button>
    {:else}<span class="grow cut">{t('items', { count: side.shown.length })}</span>{/if}
    {#if held}<button class="row" title="{t('paste')} (⌘V)" onclick={() => files.paste(side)}><ClipboardPaste size={14} />{t('paste')} ({held.names.length})</button>{/if}
  </div>
</section>

<style>
  .column { flex: 1; display: flex; flex-direction: column; min-height: 0; height: 100%; container-type: inline-size; background: var(--bg); }
  .path, .tools, .bottom { display: flex; align-items: center; gap: 2px; padding: 4px 6px; min-height: 36px; }
  .path { border-bottom: 1px solid var(--line); background: var(--panel); }
  .where { flex: 0 1 auto; max-width: 45%; color: var(--muted); }
  b { font-weight: 500; color: var(--strong); }
  nav { flex: 1; display: flex; align-items: center; overflow-x: auto; scrollbar-width: none; margin-left: 4px; }
  nav::-webkit-scrollbar { display: none; }
  nav button { padding: 2px 4px; white-space: nowrap; flex: none; }
  nav i { flex: none; font-style: normal; color: var(--muted); }
  .files { flex: 1; min-height: 0; overflow: auto; padding: 0 6px 14px; }
  .files:focus-visible { outline: none; box-shadow: inset 0 0 0 1px var(--accent); }
  .line { display: grid; grid-template-columns: minmax(0, 1fr) 66px 100px 82px; gap: 8px; align-items: center; height: 28px; padding: 0 8px; border-radius: 6px; color: var(--muted); white-space: nowrap; font-variant-numeric: tabular-nums; content-visibility: auto; contain-intrinsic-height: 28px; }
  .line > :nth-child(2), .line > :nth-child(3) { text-align: right; }
  .top { position: sticky; top: 0; z-index: 1; border-radius: 0; background: var(--bg); font-size: 12px; content-visibility: visible; }
  .top button { padding: 0; text-align: left; }
  .top button:hover:not(:disabled) { background: none; color: var(--strong); }
  .line:not(.top):hover { background: color-mix(in srgb, var(--raised) 60%, transparent); }
  .line.on, .line.on:hover { background: var(--selection); color: var(--ink); }
  .name { display: flex; align-items: center; gap: 8px; color: var(--strong); }
  .name :global(svg) { color: var(--muted); }
  .folder :global(svg) { color: var(--accent-ink); }
  .mode { font: 11.5px var(--mono); }
  .cutted { opacity: 0.5; }
  .empty { display: grid; justify-items: center; gap: 10px; padding: 26px 14px; text-align: center; color: var(--muted); }
  .bottom { border-top: 1px solid var(--line); background: var(--panel); font-size: 12px; color: var(--muted); padding-left: 12px; }
  .bottom button.row { white-space: nowrap; }
  @container (max-width: 240px) { .tools .icon:nth-child(n + 4) { display: none; } }
  @container (max-width: 450px) { .line { grid-template-columns: minmax(0, 1fr) 66px 100px; } .line > :nth-child(4) { display: none; } }
  @container (max-width: 310px) { .line { grid-template-columns: minmax(0, 1fr) 62px; } .line > :nth-child(3) { display: none; } }
</style>
