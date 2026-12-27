<script lang="ts">
  import { Info, SlidersHorizontal, X } from '@lucide/svelte';
  import { app, type Section } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { LANGUAGES, THEMES } from '../lib/settings';
  import About from './About.svelte';
  import Modal from './Modal.svelte';
  import Segmented from './Segmented.svelte';

  let { section }: { section: Section } = $props();

  const SECTIONS = [
    { id: 'general', icon: SlidersHorizontal },
    { id: 'about', icon: Info },
  ] as const;
  const FLAGS = { en: '🇺🇸 English', es: '🇲🇽 Español' };
  const close = () => (app.section = null);
</script>

<Modal quiet label={t('settings')} width="640px" onclose={close}>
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
      {:else}
        <About />
      {/if}
    </section>
  </div>
</Modal>

<style>
  header { padding: 10px 10px 10px 18px; border-bottom: 1px solid var(--line); }
  h2 { font-size: 15px; color: var(--strong); }
  .columns { display: grid; grid-template-columns: 150px minmax(0, 1fr); min-height: 380px; }
  nav { display: flex; flex-direction: column; gap: 2px; padding: 12px 8px; border-right: 1px solid var(--line); background: var(--panel); }
  nav button { padding: 6px 10px; text-align: left; }
  nav [aria-current] { background: var(--raised); color: var(--strong); }
  section { padding: 8px 20px 20px; }
  .option { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; padding: 12px 0; border-bottom: 1px solid var(--line); }
</style>
