<script lang="ts">
  import { Download, RefreshCw } from '@lucide/svelte';
  import { version } from '../../package.json';
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { errorText } from '../lib/ui.svelte';
  import { plainNotes } from '../lib/update';
  import { updates } from '../lib/updates.svelte';

  const { phase, percent, error } = $derived(updates);
  const notes = $derived(plainNotes(updates.notes));
</script>

<label class="option"><span>{t('autoUpdate')}<small>{t('autoUpdateNote')}</small></span><input type="checkbox" checked={app.settings.autoUpdate} onchange={(e) => app.change({ autoUpdate: e.currentTarget.checked })} /></label>
<div class="option">
  <span>{t('version', { version })}<small role="status">{phase === 'latest' ? t('updateNone') : ''}</small></span>
  <button class="soft" disabled={updates.busy || phase === 'ready'} onclick={() => updates.check()}>{t(phase === 'checking' ? 'updateChecking' : 'updateCheck')}</button>
</div>
{#if error}
  <div class="wrong" role="alert">
    <p>{errorText(error)}</p>
    {#if error.detail}<small class="selectable">{error.detail}</small>{/if}
  </div>
{/if}
{#if updates.version}
  <div class="new">
    <h3>{t('updateTitle', { version: updates.version })}</h3>
    {#if notes}<div class="notes selectable">{notes}</div>{/if}
    {#if phase === 'downloading'}<progress max="100" value={percent} aria-label={t('updateDownloading', { percent })}></progress>{/if}
    <div class="row">
      <small class="grow">{phase === 'downloading' ? t('updateDownloading', { percent }) : t('updateRestart')}</small>
      <button class="primary row" disabled={updates.busy} onclick={() => updates.install()}>
        {#if phase === 'installing'}<RefreshCw size={14} />{:else}<Download size={14} />{/if}{t(phase === 'installing' ? 'updateInstalling' : 'updateNow')}
      </button>
    </div>
  </div>
{/if}

<style>
  .option { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 11px 0; border-bottom: 1px solid var(--line); }
  .option > button, .new button { flex: none; }
  small { display: block; font-size: 12px; color: var(--muted); }
  input { width: 16px; height: 16px; margin: 0; accent-color: var(--accent); flex: none; }
  .wrong { padding-top: 11px; color: var(--danger); overflow-wrap: anywhere; }
  .new { display: grid; gap: 10px; margin-top: 14px; padding: 14px; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); }
  h3 { font-size: 14px; color: var(--strong); }
  .notes { max-height: 190px; overflow: auto; padding: 9px 11px; border: 1px solid var(--line); border-radius: 8px; background: var(--bg); white-space: pre-wrap; overflow-wrap: anywhere; }
  progress { width: 100%; accent-color: var(--accent); }
</style>
