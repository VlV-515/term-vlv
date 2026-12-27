<script lang="ts">
  import { Bookmark, History, Server, SquareTerminal, Star, Zap } from '@lucide/svelte';
  import type { Component } from 'svelte';
  import { api } from '../lib/api';
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { bookmarksIn } from '../lib/library';
  import { SHORTCUTS } from '../lib/shortcuts';
  import type { HistoryEntry } from '../lib/types';
  import Modal from './Modal.svelte';

  interface Result {
    icon: Component<{ size?: number }>;
    kind: string;
    text: string;
    note?: string;
    code?: boolean;
    run: () => unknown;
  }
  let text = $state('');
  let at = $state(0);
  let past = $state.raw<HistoryEntry[]>([]);
  let list = $state<HTMLElement>();
  const close = () => {
    app.palette = false;
    app.focusTerminal();
  };

  const fixed = $derived<Result[]>([
    ...app.order.map((tab) => ({ icon: SquareTerminal, kind: t('tabs'), text: app.titleOf(tab), note: app.subtitleOf(tab), run: () => app.goTo(tab.id) })),
    ...bookmarksIn(app.library.bookmarks).map((bookmark) => ({ icon: Bookmark, kind: t('bookmarks'), text: bookmark.name, note: [bookmark.server, bookmark.folder].filter(Boolean).join(':'), run: () => app.openBookmark(bookmark) })),
    ...app.library.favorites.map((favorite) => ({ icon: Star, kind: t('favorites'), text: favorite.name, note: favorite.command, run: () => app.useFavorite(favorite, false) })),
    ...app.servers.map((server) => ({ icon: Server, kind: t('servers'), text: server.name, note: server.address, run: () => app.connect(server.name) })),
    ...SHORTCUTS.filter(({ id }) => id !== 'palette').map(({ id, label, keys }) => ({ icon: Zap, kind: t('action'), text: t(label), note: keys, run: () => app.run(id) })),
  ]);
  const words = $derived(text.toLowerCase().split(/\s+/).filter(Boolean));
  const results = $derived<Result[]>([
    ...fixed
      .filter((result) => words.every((word) => `${result.text} ${result.note} ${result.kind}`.toLowerCase().includes(word)))
      // What starts with the text goes first.
      .sort((a, b) => Number(b.text.toLowerCase().startsWith(words[0] ?? '')) - Number(a.text.toLowerCase().startsWith(words[0] ?? '')))
      .slice(0, 40),
    ...past.map((entry) => ({ icon: History, kind: t('history'), text: entry.command.replace(/\n/g, ' ↵ '), code: true, run: () => app.type(entry.command) })),
  ]);

  let request = 0;
  $effect(() => {
    const mine = ++request;
    if (!text.trim()) return void (past = []);
    void api.searchHistory({ text, cwd: null, servers: false, failed: false, limit: 12 }).then((entries) => mine === request && (past = entries), () => {});
  });
  function choose(result: Result | undefined) {
    if (!result) return;
    app.palette = false;
    const { popup, finds } = app;
    result.run();
    // Some results open something that needs the keyboard.
    if (app.finds === finds && (app.popup === popup || !app.popup)) app.focusTerminal();
  }
  function keys(e: KeyboardEvent) {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step && results.length) {
      e.preventDefault();
      at = (at + step + results.length) % results.length;
      list?.children[at]?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter') {
      e.preventDefault();
      choose(results[at]);
    }
  }
</script>

<Modal top label={t('palette')} width="600px" onclose={close}>
  <!-- svelte-ignore a11y_autofocus -->
  <input autofocus type="text" role="combobox" aria-expanded="true" aria-controls="results" aria-activedescendant={results.length ? `result-${at}` : undefined} placeholder={t('palette')} aria-label={t('palette')} spellcheck="false" autocomplete="off" bind:value={text} oninput={() => (at = 0)} onkeydown={keys} />
  <div class="results" id="results" role="listbox" aria-label={t('palette')} bind:this={list}>
    {#each results as result, index (index)}
      {const Icon = $derived(result.icon)}
      <button id="result-{index}" role="option" aria-selected={index === at} tabindex="-1" onpointermove={() => (at = index)} onclick={() => choose(result)}>
        <Icon size={15} /><span class={['cut', { code: result.code }]}>{result.text}</span><span class="note muted cut grow">{result.note}</span><span class="muted kind">{result.kind}</span>
      </button>
    {:else}<p class="muted">{t('nothing')}</p>{/each}
  </div>
</Modal>

<style>
  input { width: 100%; padding: 13px 16px; font-size: 15px; background: none; border: 0; border-bottom: 1px solid var(--line); outline: none; -webkit-user-select: text; user-select: text; }
  input::placeholder { color: var(--muted); opacity: 1; }
  .results { max-height: min(440px, 60vh); overflow: auto; padding: 6px; }
  button { display: flex; align-items: center; gap: 10px; width: 100%; padding: 6px 10px; text-align: left; }
  button:hover:not(:disabled) { background: none; }
  button[aria-selected='true'], button[aria-selected='true']:hover:not(:disabled) { background: var(--raised); }
  button > :global(svg) { color: var(--muted); }
  .cut { flex: 0 1 auto; }
  .note { font-size: 12px; flex: 1 1 0; }
  .kind { font-size: 12px; white-space: nowrap; }
  .code { font: 12px/1.5 var(--mono); }
  p { padding: 18px; text-align: center; }
</style>
