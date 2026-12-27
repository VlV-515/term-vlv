<script lang="ts">
  import { X } from '@lucide/svelte';
  import { api } from '../lib/api';
  import { files } from '../lib/files.svelte';
  import { size } from '../lib/format';
  import { t } from '../lib/i18n.svelte';
  import { ui } from '../lib/ui.svelte';
  import Modal from './Modal.svelte';

  let { preview }: { preview: NonNullable<typeof files.preview> } = $props();
  const { content, side, path } = $derived(preview);
</script>

<Modal quiet label={preview.name} width="860px" onclose={files.closePreview}>
  <header class="row">
    <div class="grow"><h2 class="cut">{preview.name}</h2><p class="muted cut selectable">{side.label}: {path}</p></div>
    {#if content}<span class="muted">{size(content.size)}</span>{/if}
    <button class="icon" aria-label={t('close')} title="{t('close')} (Esc)" onclick={files.closePreview}><X size={17} /></button>
  </header>
  {#if preview.error}<p class="empty" role="alert">{preview.error}</p>
  {:else if !content}<p class="empty">{t('loading')}</p>
  {:else if content.text === null}<p class="empty">{t('noPreview')}</p>
  {:else}
    <pre class="selectable">{content.text}</pre>
    {#if content.truncated}<p class="cutted muted">{t('previewCut')}</p>{/if}
  {/if}
  {#if side.pane === null && !preview.error}
    <footer class="row"><span class="grow"></span><button class="soft" onclick={() => api.revealFile(path).catch(ui.fail)}>{t('reveal')}</button><button class="primary" onclick={() => api.openFile(path).catch(ui.fail)}>{t('open')}</button></footer>
  {/if}
</Modal>

<style>
  header { padding: 10px 10px 10px 18px; border-bottom: 1px solid var(--line); }
  h2 { font-size: 15px; color: var(--strong); }
  header p { font-size: 12px; }
  pre { margin: 0; padding: 12px 18px; max-height: 64vh; overflow: auto; font: 12.5px/1.55 var(--mono); tab-size: 4; }
  .empty { padding: 40px; text-align: center; color: var(--muted); }
  .cutted { padding: 6px 18px; font-size: 12px; border-top: 1px solid var(--line); }
  footer { padding: 10px 14px; border-top: 1px solid var(--line); }
</style>
