<script lang="ts">
  import { CodeXml, Download, Scale, UserRound } from '@lucide/svelte';
  import { version } from '../../package.json';
  import logo from '../../src-tauri/icons/icon.svg';
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';

  // Rust only opens the addresses listed in `capabilities/default.json`.
  const REPO = 'https://github.com/VlV-515/term-vlv';
  const links = $derived([
    { text: t('profile'), icon: UserRound, url: 'https://github.com/VlV-515' },
    { text: t('source'), icon: CodeXml, url: REPO },
    { text: 'SourceForge', icon: Download, url: 'https://sourceforge.net/projects/term-vlv/' },
    { text: t('license'), icon: Scale, url: `${REPO}/blob/master/LICENSE` },
  ]);
</script>

<div class="about">
  <img src={logo} alt="" width="112" height="112" />
  <h3>Term vlv</h3>
  <p class="muted selectable">{t('version', { version })}</p>
  <p class="tagline">{t('tagline')}</p>
  <div class="links">
    {#each links as { text, icon: Icon, url } (url)}
      <button class="row" onclick={() => app.openUrl(url)}><Icon size={15} />{text}</button>
    {/each}
  </div>
  <p class="muted">{t('createdBy')}</p>
  <p class="muted">{t('copyright')}</p>
</div>

<style>
  .about { display: grid; justify-items: center; padding-top: 14px; text-align: center; }
  h3 { margin-top: 4px; font-size: 22px; line-height: 1.3; color: var(--strong); }
  .tagline { margin-top: 12px; }
  .links { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin: 18px 0; }
  .links button { padding: 7px 12px; background: var(--raised); }
  .links button:hover { background: var(--line); }
</style>
