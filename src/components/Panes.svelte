<script lang="ts">
  import { app } from '../lib/app.svelte';
  import { place, setRatio, type Tab } from '../lib/workspace';
  import Pane from './Pane.svelte';
  import Splitter from './Splitter.svelte';

  let { tab }: { tab: Tab } = $props();
  let width = $state(0);
  let height = $state(0);
  const placed = $derived(place(tab.layout));
  const percent = (value: number) => `${value * 100}%`;
</script>

<div class="panes" bind:clientWidth={width} bind:clientHeight={height}>
  {#each placed.panes as pane (pane.id)}
    <div class="place" style:left={percent(pane.left)} style:top={percent(pane.top)} style:width={percent(pane.width)} style:height={percent(pane.height)}>
      <Pane id={pane.id} several={placed.panes.length > 1} />
    </div>
  {/each}
  {#each placed.edges as edge (edge.path)}
    {const row = $derived(edge.direction === 'row')}
    <Splitter
      direction={edge.direction}
      value={edge.ratio * 100}
      style="position: absolute; {row
        ? `left: ${percent(edge.left + edge.width * edge.ratio)}; top: ${percent(edge.top)}; height: ${percent(edge.height)}`
        : `top: ${percent(edge.top + edge.height * edge.ratio)}; left: ${percent(edge.left)}; width: ${percent(edge.width)}`}"
      onstart={() => {
        const size = row ? edge.width * width : edge.height * height;
        const { ratio, path } = edge;
        return (moved) => app.changeTab(tab.id, { layout: setRatio(tab.layout, path, ratio + moved / size) });
      }}
      onreset={() => app.changeTab(tab.id, { layout: setRatio(tab.layout, edge.path, 0.5) })}
    />
  {/each}
</div>

<style>
  .panes { position: relative; height: 100%; overflow: hidden; }
  .place { position: absolute; }
</style>
