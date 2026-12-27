<script lang="ts">
  import { X } from '@lucide/svelte';
  import { app } from '../lib/app.svelte';
  import { files, type Side } from '../lib/files.svelte';
  import { size } from '../lib/format';
  import { t } from '../lib/i18n.svelte';
  import { clamp } from '../lib/settings';
  import { normalSizes } from '../lib/workspace';
  import FileSide from './FileSide.svelte';
  import Splitter from './Splitter.svelte';

  let { side }: { side: Side } = $props();
  let width = $state(0);
</script>

<div class="panel">
  <div class="columns" bind:clientWidth={width}>
    {#if files.both}
      <div class="half" style:width="{app.sizes.both * 100}%"><FileSide side={files.mac} main={false} /></div>
      <Splitter direction="row" value={app.sizes.both * 100} onstart={() => { const { both } = app.sizes; return (moved) => app.resize({ both: clamp(both + moved / width, 0.2, 0.8) }); }} onreset={() => app.resize({ both: normalSizes.both })} />
    {/if}
    <FileSide {side} main />
  </div>
  {#if files.transfers.length}
    <div class="transfers">
      {#each files.transfers as { id, name, to, progress } (id)}
        <div class="row"><span class="cut grow">{name} · {to}</span><span class="muted">{size(progress.done)} / {size(progress.total)}</span><button class="icon" aria-label="{t('cancel')}: {name}" title={t('cancel')} onclick={() => files.stop(id)}><X size={14} /></button></div>
        <progress max={progress.total || 1} value={progress.done} aria-label={name}></progress>
      {/each}
    </div>
  {/if}
</div>

<style>
  .panel { display: flex; flex-direction: column; height: 100%; }
  .columns { flex: 1; display: flex; min-height: 0; }
  .half { flex: none; }
  .transfers { max-height: 30%; overflow: auto; padding: 6px 6px 10px 12px; border-top: 1px solid var(--line); background: var(--panel); font-size: 12px; }
  progress { display: block; width: calc(100% - 6px); height: 4px; appearance: none; border: 0; }
  progress::-webkit-progress-bar { background: var(--line); border-radius: 2px; }
  progress::-webkit-progress-value { background: var(--accent); border-radius: 2px; }
</style>
