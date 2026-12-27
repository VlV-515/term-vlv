<script lang="ts">
  import { Settings as Gear, X } from '@lucide/svelte';
  import { onMount } from 'svelte';
  import logo from '../src-tauri/icons/icon.svg';
  import Settings from './components/Settings.svelte';
  import { api } from './lib/api';
  import { app } from './lib/app.svelte';
  import { t } from './lib/i18n.svelte';
  import './app.css';

  const systemLight = matchMedia('(prefers-color-scheme: light)');
  let light = $state(systemLight.matches);

  onMount(() => {
    const onScheme = () => (light = systemLight.matches);
    systemLight.addEventListener('change', onScheme);
    const menu = api.onMenu((id) => app.menu(id));
    void app.start();
    return () => {
      systemLight.removeEventListener('change', onScheme);
      void menu.then((stop) => stop());
    };
  });

  $effect(() => {
    const { theme } = app.settings;
    document.documentElement.dataset.theme = theme === 'system' ? (light ? 'light' : 'dark') : theme;
    document.documentElement.lang = app.settings.language;
  });

  function oncontextmenu(e: MouseEvent) {
    if (!(e.target as Element).closest('.selectable, input, textarea')) e.preventDefault();
  }
</script>

<svelte:window {oncontextmenu} />

<div class="shell">
  <header data-tauri-drag-region>
    <h1 class="muted" data-tauri-drag-region>Term vlv</h1>
    <button class="icon" aria-label={t('settings')} title="{t('settings')} (⌘,)" onclick={() => (app.section = 'general')}><Gear size={16} /></button>
  </header>
  <main>
    <img src={logo} alt="" width="128" height="128" />
    <p class="tagline">{t('tagline')}</p>
    <p class="muted">{t('soon')}</p>
  </main>
  {#if app.error}
    <div class="error row" role="alert">
      <span class="grow selectable">{app.error}</span>
      <button class="icon" aria-label={t('close')} title={t('close')} onclick={() => (app.error = '')}><X size={15} /></button>
    </div>
  {/if}
</div>

{#if app.section}<Settings section={app.section} />{/if}

<style>
  .shell { display: grid; grid-template-rows: 40px minmax(0, 1fr) auto; height: 100%; }
  /* The left side is where macOS draws the window buttons. */
  header { display: flex; align-items: center; justify-content: flex-end; position: relative; padding: 0 8px 0 84px; background: var(--panel); border-bottom: 1px solid var(--line); }
  h1 { position: absolute; inset: 0 90px; display: grid; place-items: center; font-size: 13px; font-weight: 600; }
  main { display: grid; align-content: center; justify-items: center; gap: 6px; padding: 24px; text-align: center; }
  .tagline { margin-top: 10px; font-size: 16px; color: var(--strong); }
  .error { padding: 6px 8px 6px 14px; border-top: 1px solid var(--line); background: var(--panel); color: var(--danger); }
</style>
