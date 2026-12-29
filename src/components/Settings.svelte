<script lang="ts">
  import { Archive, CircleArrowUp, Info, Keyboard, Minus, Plus, Server, SlidersHorizontal, X } from '@lucide/svelte';
  import { app, type Section } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { FONT, LANGUAGES, THEMES } from '../lib/settings';
  import { SHORTCUTS } from '../lib/shortcuts';
  import About from './About.svelte';
  import Modal from './Modal.svelte';
  import Segmented from './Segmented.svelte';
  import Updates from './Updates.svelte';

  let { section }: { section: Section } = $props();

  const SECTIONS = [
    { id: 'general', icon: SlidersHorizontal },
    { id: 'shortcuts', icon: Keyboard },
    { id: 'servers', icon: Server },
    { id: 'backup', icon: Archive },
    { id: 'updates', icon: CircleArrowUp },
    { id: 'about', icon: Info },
  ] as const;
  const FLAGS = { en: '🇺🇸 English', es: '🇲🇽 Español' };
  const SWITCHES = [
    { id: 'restore', note: 'restoreNote' },
    { id: 'notify', note: 'notifyNote' },
    { id: 'safePaste', note: 'safePasteNote' },
  ] as const;
  const close = () => {
    if (app.ending) return;
    app.section = null;
    app.focusTerminal();
  };
</script>

<Modal quiet label={t('settings')} width="680px" onclose={close}>
  <header class="row">
    <h2 class="grow">{t('settings')}</h2>
    <button class="icon" aria-label={t('close')} title="{t('close')} (Esc)" onclick={close}><X size={17} /></button>
  </header>
  <div class="columns">
    <nav aria-label={t('settings')}>
      {#each SECTIONS as { id, icon: Icon } (id)}
        <button class="row" aria-current={section === id ? 'page' : undefined} onclick={() => (app.section = id)}><Icon size={15} />{t(`section.${id}`)}</button>
      {/each}
    </nav>
    <section aria-label={t(`section.${section}`)}>
      {#if section === 'general'}
        <div class="option">
          <span>{t('language')}</span>
          <Segmented name="language" label={t('language')} value={app.settings.language} options={LANGUAGES.map((id) => ({ id, text: FLAGS[id] }))} onchange={(language) => app.change({ language })} />
        </div>
        <div class="option">
          <span>{t('theme')}</span>
          <Segmented name="theme" label={t('theme')} value={app.settings.theme} options={THEMES.map((id) => ({ id, text: t(`theme.${id}`) }))} onchange={(theme) => app.change({ theme })} />
        </div>
        <div class="option">
          <span>{t('fontSize')}</span>
          <span class="row">
            <button class="icon" aria-label={t('smaller')} title="{t('smaller')} (⌘-)" disabled={app.settings.fontSize <= FONT.min} onclick={() => app.run('smaller')}><Minus size={15} /></button>
            <output>{app.settings.fontSize}</output>
            <button class="icon" aria-label={t('bigger')} title="{t('bigger')} (⌘=)" disabled={app.settings.fontSize >= FONT.max} onclick={() => app.run('bigger')}><Plus size={15} /></button>
          </span>
        </div>
        {#each SWITCHES as { id, note } (id)}
          <label class="option"><span>{t(id)}<small>{t(note)}</small></span><input type="checkbox" checked={app.settings[id]} onchange={(e) => app.change({ [id]: e.currentTarget.checked })} /></label>
        {/each}
      {:else if section === 'shortcuts'}
        <dl>
          {#each SHORTCUTS as { id, label, keys } (id)}<div><dt>{id === 'palette' ? t('search') : t(label)}</dt><dd>{keys}</dd></div>{/each}
          <div><dt>{t('goToTabs')}</dt><dd>⌘1 – ⌘9</dd></div>
        </dl>
      {:else if section === 'servers'}
        <p class="muted">{t('serversNote')}</p>
        {#each app.servers as { name, user, address } (name)}
          <label class="option"><span>{name}<small>{[user, address].filter(Boolean).join('@')}</small></span><span class="row muted">{t('production')}<input type="checkbox" checked={app.library.production.includes(name)} onchange={() => app.toggleProduction(name)} /></span></label>
        {:else}<p class="muted">{t('emptyServers')}</p>{/each}
      {:else if section === 'backup'}
        <div class="option"><span>{t('exportTitle')}<small>{t('exportNote')}</small></span><button class="primary" onclick={() => app.exportBackup()}>{t('exportTitle')}…</button></div>
        <div class="option"><span>{t('importTitle')}<small>{t('importNote')}</small></span><button class="soft" onclick={() => app.importBackup()}>{t('importTitle')}…</button></div>
      {:else if section === 'updates'}
        <Updates />
      {:else}
        <About />
      {/if}
    </section>
  </div>
</Modal>

<style>
  header { padding: 10px 10px 10px 18px; border-bottom: 1px solid var(--line); }
  h2 { font-size: 15px; color: var(--strong); }
  .columns { display: grid; grid-template-columns: 150px minmax(0, 1fr); height: min(480px, calc(92vh - 50px)); }
  nav { display: flex; flex-direction: column; gap: 2px; padding: 12px 8px; border-right: 1px solid var(--line); background: var(--panel); }
  nav button { padding: 6px 10px; text-align: left; }
  nav [aria-current] { background: var(--raised); color: var(--strong); }
  section { padding: 8px 20px 20px; overflow: auto; }
  section > p { padding: 10px 0; }
  .option { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 11px 0; border-bottom: 1px solid var(--line); }
  .option:has(:global([role='radiogroup'])) { flex-wrap: wrap; }
  .option > button { flex: none; }
  small { display: block; font-size: 12px; color: var(--muted); }
  output { min-width: 22px; text-align: center; font-variant-numeric: tabular-nums; }
  input[type='checkbox'] { width: 16px; height: 16px; margin: 0; accent-color: var(--accent); flex: none; }
  dl { margin: 0; }
  dl div { display: flex; justify-content: space-between; gap: 12px; padding: 5px 0; border-bottom: 1px solid var(--line); }
  dd { margin: 0; color: var(--muted); white-space: nowrap; }
</style>
