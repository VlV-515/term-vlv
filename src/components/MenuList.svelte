<script lang="ts">
  import { Check } from '@lucide/svelte';
  import { clamp } from '../lib/settings';
  import { ui } from '../lib/ui.svelte';

  let { menu }: { menu: NonNullable<typeof ui.menu> } = $props();
  const MARGIN = 8;
  const before = document.activeElement as HTMLElement | null;

  function close() {
    ui.menu = null;
    before?.focus();
  }
  /** Below the anchor when it fits, otherwise above, and always inside the window. */
  function place(node: HTMLElement) {
    const { offsetWidth: width, offsetHeight: height } = node;
    const { anchor } = menu;
    const left = anchor.left + width + MARGIN <= innerWidth ? anchor.left : anchor.right - width;
    const top = anchor.bottom + height + MARGIN <= innerHeight ? anchor.bottom : anchor.top - height;
    node.style.left = `${clamp(left, MARGIN, Math.max(MARGIN, innerWidth - width - MARGIN))}px`;
    node.style.top = `${clamp(top, MARGIN, Math.max(MARGIN, innerHeight - height - MARGIN))}px`;
    node.focus();
  }
  function keys(e: KeyboardEvent) {
    const list = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step) {
      e.preventDefault();
      const at = list.indexOf(document.activeElement as HTMLButtonElement);
      list.at(at < 0 && step < 0 ? -1 : (at + step) % list.length)?.focus();
    } else if (e.key === 'Escape' || e.key === 'Tab') {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }
</script>

<svelte:window onresize={close} onblur={close} />
<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div class="cover" onclick={close} oncontextmenu={close}></div>
<div class="menu" role="menu" aria-label={menu.label} tabindex="-1" onkeydown={keys} {@attach place}>
  {#each menu.items as item, at (at)}
    <button
      class={{ red: item.danger, divider: item.divider }}
      role={item.checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
      aria-checked={item.checked}
      disabled={item.disabled}
      onclick={() => { close(); item.run(); }}
    >
      <span class="sign">{#if item.color}<i style:background={item.color}></i>{:else if item.icon}{const Icon = $derived(item.icon)}<Icon size={15} />{/if}</span>
      <span class="grow cut">{item.label}</span>
      {#if item.checked}<Check size={14} />{/if}
      {#if item.key}<kbd>{item.key}</kbd>{/if}
    </button>
  {/each}
</div>

<style>
  .cover { position: fixed; inset: 0; z-index: 30; }
  .menu { position: fixed; z-index: 31; display: grid; min-width: 200px; max-width: min(340px, 94vw); max-height: calc(100vh - 16px); overflow: auto; padding: 5px; background: var(--panel); border: 1px solid var(--line); border-radius: 10px; box-shadow: var(--shadow); outline: none; }
  button { position: relative; display: flex; align-items: center; gap: 9px; text-align: left; padding: 4px 9px; }
  button:hover:not(:disabled), button:focus { background: var(--raised); outline: none; }
  .sign { display: grid; place-items: center; width: 15px; color: var(--muted); flex: none; }
  .sign i { width: 10px; height: 10px; border-radius: 50%; }
  .red, .red .sign { color: var(--danger); }
  .divider { margin-top: 9px; }
  .divider::before { content: ''; position: absolute; inset: -5px 4px auto; border-top: 1px solid var(--line); }
</style>
