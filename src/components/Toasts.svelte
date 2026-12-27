<script lang="ts">
  import { CircleCheck, TriangleAlert, X } from '@lucide/svelte';
  import { t } from '../lib/i18n.svelte';
  import { ui } from '../lib/ui.svelte';
</script>

<div class="stack" role="status" aria-live="polite">
  {#each ui.toasts as toast (toast.id)}
    <div class={['toast', { error: toast.error }]}>
      <span class="sign">{#if toast.error}<TriangleAlert size={16} />{:else}<CircleCheck size={16} />{/if}</span>
      <div class="grow">
        <p>{toast.text}</p>
        {#if toast.detail}<pre class="selectable">{toast.detail}</pre>{/if}
      </div>
      <button class="icon" aria-label={t('close')} onclick={() => ui.dismiss(toast.id)}><X size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .stack { position: fixed; right: 12px; bottom: 38px; z-index: 20; display: grid; gap: 8px; width: min(360px, 90vw); pointer-events: none; }
  .toast { display: flex; gap: 9px; padding: 7px 6px 7px 12px; background: var(--raised); border: 1px solid var(--line); border-radius: 10px; box-shadow: var(--shadow); pointer-events: auto; }
  .sign { padding-top: 5px; color: var(--added); }
  .error { border-color: var(--danger); }
  .error .sign { color: var(--danger); }
  p { padding-top: 3px; color: var(--strong); }
  pre { margin: 2px 0 3px; max-height: 120px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font: 12px/1.45 var(--mono); color: var(--muted); }
</style>
