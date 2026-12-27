<script lang="ts">
  import { t } from '../lib/i18n.svelte';
  import type { ui } from '../lib/ui.svelte';
  import Modal from './Modal.svelte';

  let { question }: { question: NonNullable<typeof ui.question> } = $props();
  const uid = $props.id();
  const fields = $derived(question.fields ?? []);

  function answer(form: HTMLFormElement, other = false) {
    const values = Object.fromEntries([...new FormData(form)].map(([name, value]) => [name, String(value)]));
    question.answer(other ? { ...values, other: 'yes' } : values);
  }
  /** The first field, with its text selected; without fields, the way out if it is dangerous. */
  let form: HTMLFormElement;
  function focus() {
    const field = form.querySelector<HTMLInputElement>('input, textarea, select');
    (field ?? form.querySelector<HTMLElement>(question.danger ? '.out' : '[type=submit]'))?.focus();
    if (field && 'select' in field) field.select();
  }
</script>

<Modal label={question.title} width="480px" onopen={focus} onclose={() => question.answer(null)}>
  <form bind:this={form} onsubmit={(e) => { e.preventDefault(); answer(form); }}>
    <h2>{question.title}{#if question.production}<span class="production">{t('production')}</span>{/if}</h2>
    {#if question.text}<p>{question.text}</p>{/if}
    {#if question.problem}<p class="problem" role="alert">{question.problem}</p>{/if}
    {#if question.code}<pre class="selectable">{question.code}</pre>{/if}
    {#if fields.length}
      <div class="fields">
        {#each fields as field, at (field.name)}
          <div class={['part', { half: field.half }]}>
            <label for="{uid}-{at}">{field.label}</label>
            {#if field.options}
              <select class="field" id="{uid}-{at}" name={field.name} value={field.value ?? field.options[0]?.value}>
                {#each field.options as { value, label } (value)}<option {value}>{label}</option>{/each}
              </select>
            {:else}
              <input class={['field', { mono: field.mono }]} id="{uid}-{at}" name={field.name} value={field.value ?? ''} autocomplete="off" autocapitalize="off" spellcheck="false" aria-describedby={field.hint ? `${uid}-${at}-hint` : undefined} />
            {/if}
            {#if field.hint}<small class="muted" id="{uid}-{at}-hint">{field.hint}</small>{/if}
          </div>
        {/each}
      </div>
    {/if}
    <div class="row">
      <span class="grow"></span>
      <button type="button" class="out" onclick={() => question.answer(null)}>{t('cancel')}</button>
      {#if question.other}<button type="button" class="soft" onclick={() => answer(form, true)}>{question.other}</button>{/if}
      <button type="submit" class={question.danger ? 'danger' : 'primary'}>{question.action}</button>
    </div>
  </form>
</Modal>

<style>
  form { display: grid; gap: 12px; padding: 18px; }
  h2 { display: flex; align-items: center; gap: 8px; font-size: 15px; color: var(--strong); overflow-wrap: anywhere; }
  form .problem { color: var(--danger); }
  .fields { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .part { display: grid; grid-column: 1 / -1; align-content: start; gap: 4px; min-width: 0; }
  .half { grid-column: auto; }
  .mono, pre { font: 12.5px/1.5 var(--mono); }
  pre { margin: 0; padding: 9px 11px; max-height: 38vh; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; }
  .row { margin-top: 4px; }
</style>
