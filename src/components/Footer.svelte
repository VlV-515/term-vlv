<script lang="ts">
  import { GitBranch, Laptop, Server } from '@lucide/svelte';
  import { app } from '../lib/app.svelte';
  import { t } from '../lib/i18n.svelte';
  import { shortPath } from '../lib/workspace';

  const status = $derived(app.status[app.pane]);
</script>

<footer>
  {#if app.host}<span class="row"><Server size={13} /><span class="cut">{app.host.name}</span></span>
  {:else}<span class="row"><Laptop size={13} /><span class="cut selectable">{shortPath(app.folderOf(app.pane) ?? app.home, app.home)}</span></span>
    {#if status?.branch}<span class="row"><GitBranch size={13} /><span class="cut">{status.branch}</span></span>{/if}{/if}
  <span class="grow"></span>
  {#if status?.waiting}<span class="waiting">{t('waiting')}</span>{:else if status?.command && !status.host}<span class="cut">{status.command}</span>{/if}
</footer>

<style>
  footer { display: flex; align-items: center; gap: 14px; padding: 0 12px; background: var(--panel); border-top: 1px solid var(--line); font-size: 12px; color: var(--muted); }
  .waiting { color: var(--accent-ink); }
</style>
