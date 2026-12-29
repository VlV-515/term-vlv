<script lang="ts">
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { onMount, untrack } from 'svelte';
  import Dialog from './components/Dialog.svelte';
  import FilePreview from './components/FilePreview.svelte';
  import FilesPanel from './components/FilesPanel.svelte';
  import Footer from './components/Footer.svelte';
  import Header from './components/Header.svelte';
  import MenuList from './components/MenuList.svelte';
  import Palette from './components/Palette.svelte';
  import Panes from './components/Panes.svelte';
  import QuickWindow from './components/QuickWindow.svelte';
  import Settings from './components/Settings.svelte';
  import Splitter from './components/Splitter.svelte';
  import TabsPanel from './components/TabsPanel.svelte';
  import Toasts from './components/Toasts.svelte';
  import { api, inApp } from './lib/api';
  import { app } from './lib/app.svelte';
  import { drag } from './lib/drag.svelte';
  import { files } from './lib/files.svelte';
  import { clamp } from './lib/settings';
  import { shortcutOf } from './lib/shortcuts';
  import { terminals } from './lib/terminals';
  import { ui } from './lib/ui.svelte';
  import { updates } from './lib/updates.svelte';
  import { hostKey, joinPath, normalSizes, quote } from './lib/workspace';
  import './app.css';

  const systemLight = matchMedia('(prefers-color-scheme: light)');
  let light = $state(systemLight.matches);
  let windowWidth = $state(innerWidth);
  let work = $state<HTMLElement>();
  /** In a small window the files go below the terminal. */
  const narrow = $derived(windowWidth < 1080);

  onMount(() => {
    const onScheme = () => (light = systemLight.matches);
    systemLight.addEventListener('change', onScheme);
    const listeners = [api.onMenu((id) => app.run(id)), api.onTerminal((event) => app.onTerminal(event)), api.onGoToPane((pane) => app.goToPane(pane)), api.onClose(() => app.quit())];
    if (inApp) listeners.push(getCurrentWebview().onDragDropEvent(({ payload }) => payload.type === 'drop' && dropFiles(payload.paths, payload.position)));
    app.setFocused(document.hasFocus());
    void Promise.all(listeners).then(() => app.start());
    return () => {
      systemLight.removeEventListener('change', onScheme);
      for (const listener of listeners) void listener.then((stop) => stop());
    };
  });

  /** Files from Finder: a terminal gets their paths, and the file manager a copy. */
  function dropFiles(paths: string[], position: { x: number; y: number }) {
    // In macOS the position is already in the units of the page.
    const element = document.elementFromPoint(position.x, position.y);
    const column = element?.closest<HTMLElement>('[data-files]')?.dataset.files;
    const pane = element?.closest<HTMLElement>('[data-pane]')?.dataset.pane;
    const side = column === 'mac' ? files.mac : column ? files.side : null;
    if (side) {
      const folder = element?.closest<HTMLElement>('.line[data-drop]')?.dataset.name;
      void files.receive(paths, { ...side.place, folder: folder ? joinPath(side.folder, folder) : side.folder });
    } else if (pane) {
      terminals.type(pane, `${paths.map(quote).join(' ')} `, false);
    }
  }

  $effect(() => {
    const { theme, language, fontSize, safePaste } = app.settings;
    document.documentElement.dataset.theme = theme === 'system' ? (light ? 'light' : 'dark') : theme;
    document.documentElement.lang = language;
    terminals.setUp(fontSize, safePaste);
  });
  $effect(() => {
    if (app.ready) app.keepSession(app.session);
  });
  $effect(() => {
    api.setBadge(app.noticeCount).catch(() => {});
  });
  $effect(() => {
    if (!app.ready || !app.settings.autoUpdate) return;
    untrack(() => updates.tick());
    const timer = setInterval(() => updates.tick(), 5 * 60_000);
    return () => clearInterval(timer);
  });
  // The files follow the active terminal.
  const server = $derived(app.host && hostKey(app.host));
  const folder = $derived(app.folderOf(app.pane));
  $effect(() => {
    const [open, pane, key, cwd] = [files.open, app.pane, server, folder];
    if (open && pane) untrack(() => files.follow(pane, key ? app.host : null, cwd));
  });
  $effect(() => {
    files.keep(app.tabs.flatMap((tab) => Object.keys(tab.folders)));
  });

  function onkeydown(e: KeyboardEvent) {
    const id = shortcutOf(e);
    // In the app, the menu answers the rest.
    if (!id || (inApp && !id.startsWith('tab-'))) return;
    e.preventDefault();
    app.run(id);
  }
  function oncontextmenu(e: MouseEvent) {
    if (!(e.target as Element).closest('.selectable, input, textarea')) e.preventDefault();
  }
</script>

<svelte:window bind:innerWidth={windowWidth} {onkeydown} {oncontextmenu} onfocus={() => app.setFocused(true)} onblur={() => app.setFocused(false)} />

<div class="shell">
  <Header />
  <div class="body">
    {#if app.panelShown}
      <div class="tabs" style:width="{app.sizes.tabs}px"><TabsPanel /></div>
      <Splitter direction="row" value={app.sizes.tabs} onstart={() => { const { tabs } = app.sizes; return (moved) => app.resize({ tabs: clamp(tabs + moved, 180, 460) }); }} onreset={() => app.resize({ tabs: normalSizes.tabs })} />
    {/if}
    <main class={{ narrow }} bind:this={work}>
      <div class="terminals">{#if app.tab}{#key app.tab.id}<Panes tab={app.tab} />{/key}{/if}</div>
      {#if files.open && files.side}
        <Splitter
          direction={narrow ? 'column' : 'row'}
          value={app.sizes.files * 100}
          onstart={() => {
            const start = app.sizes.files;
            const size = narrow ? work!.clientHeight : work!.clientWidth;
            return (moved) => app.resize({ files: clamp(start - moved / size, 0.15, 0.85) });
          }}
          onreset={() => app.resize({ files: normalSizes.files })}
        />
        <div class="files" style:flex-basis="{app.sizes.files * 100}%"><FilesPanel side={files.side} /></div>
      {/if}
    </main>
    {#if app.popup}<QuickWindow popup={app.popup} left={app.panelShown ? app.sizes.tabs : 0} />{/if}
  </div>
  <Footer />
</div>

{#if app.section}<Settings section={app.section} />{/if}
{#if files.preview}<FilePreview preview={files.preview} />{/if}
{#if app.palette}<Palette />{/if}
{#if ui.question}{#key ui.question}<Dialog question={ui.question} />{/key}{/if}
{#if ui.menu}<MenuList menu={ui.menu} />{/if}
<Toasts />
{#if drag.now}<div class="ghost" style:left="{drag.now.x + 12}px" style:top="{drag.now.y + 8}px">{drag.now.label}</div>{/if}

<style>
  .shell { display: grid; grid-template-rows: 40px minmax(0, 1fr) 28px; height: 100%; }
  .body { position: relative; display: flex; min-height: 0; }
  .tabs { flex: none; max-width: 50vw; }
  main { flex: 1; display: flex; min-height: 0; }
  .narrow { flex-direction: column; }
  .terminals { flex: 1; min-height: 0; }
  .files { flex: none; min-height: 0; overflow: hidden; }
  .ghost { position: fixed; z-index: 40; max-width: 260px; padding: 3px 10px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; pointer-events: none; background: var(--raised); border: 1px solid var(--accent); border-radius: 7px; box-shadow: var(--shadow); }
</style>
