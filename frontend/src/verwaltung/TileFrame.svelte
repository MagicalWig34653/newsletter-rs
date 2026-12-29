<script lang="ts">
  // One tile of the overview. While the person arranges the overview every tile gets its own bar above the content:
  // grip (mouse and arrow keys) or ↑ ↓ (phone and touch), size, and remove. The content itself does nothing then.
  import { segmented } from './segmented';
  import { ArrowDown, ArrowUp, GripVertical, X } from '@lucide/svelte';
  import type { Snippet } from 'svelte';
  import { sizeNames, span, type CatalogEntry, type Size, type Tile } from './overview-layout';

  let {
    tile,
    index,
    count,
    entry,
    editing,
    children,
    onmove,
    onresize,
    onremove,
    ondragged,
    ondropped,
  }: {
    tile: Tile;
    index: number;
    count: number;
    entry: CatalogEntry | undefined;
    editing: boolean;
    children: Snippet;
    onmove: (to: number, control: 'grip' | 'earlier' | 'later') => void;
    onresize: (size: Size) => void;
    onremove: () => void;
    ondragged: () => void;
    ondropped: () => void;
  } = $props();

  let over = $state(false);
  const name = $derived(entry?.name ?? '');
  const button = 'grid size-9 shrink-0 place-items-center rounded-md hover:bg-muted aria-disabled:opacity-35 aria-disabled:hover:bg-transparent pointer-coarse:size-11';
  function keys(e: KeyboardEvent) {
    const step = e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : 0;
    if (!step) return;
    e.preventDefault();
    onmove(index + step, 'grip');
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="flex min-w-0 flex-col {editing ? `rounded-xl border border-dashed border-key p-1 ${over ? 'bg-muted' : ''}` : ''} {span(tile)}"
  data-testid="tile"
  data-tile={tile.id}
  data-size={tile.size}
  draggable={editing}
  ondragstart={(e) => {
    e.dataTransfer?.setData('text/plain', tile.id);
    ondragged();
  }}
  ondragover={(e) => {
    if (!editing) return;
    e.preventDefault();
    over = true;
  }}
  ondragleave={() => (over = false)}
  ondrop={(e) => {
    if (!editing) return;
    e.preventDefault();
    over = false;
    ondropped();
  }}
>
  {#if editing}
    <div class="mb-1 flex flex-wrap items-center gap-1" role="group" aria-label="{name} anordnen">
      <button
        type="button"
        class="{button} hidden cursor-grab lg:pointer-fine:grid"
        aria-label="{name} verschieben (ziehen oder Pfeiltasten)"
        title="Ziehen oder mit den Pfeiltasten verschieben"
        data-control="grip"
        onkeydown={keys}><GripVertical size={18} aria-hidden="true" /></button>
      <span class="flex gap-1 lg:pointer-fine:hidden">
        <button type="button" class={button} aria-label="{name} nach vorn" aria-disabled={index === 0} data-control="earlier" onclick={() => onmove(index - 1, 'earlier')}><ArrowUp size={18} aria-hidden="true" /></button>
        <button type="button" class={button} aria-label="{name} nach hinten" aria-disabled={index === count - 1} data-control="later" onclick={() => onmove(index + 1, 'later')}><ArrowDown size={18} aria-hidden="true" /></button>
      </span>
      <span class="segmented ml-auto" use:segmented role="group" aria-label="Größe von {name}">
        {#each entry?.sizes ?? [] as size (size)}
          <button type="button" aria-pressed={tile.size === size} aria-label={sizeNames[size]} title={sizeNames[size]} onclick={() => onresize(size)}>{size.toUpperCase()}</button>
        {/each}
      </span>
      <button type="button" class={button} aria-label="{name} entfernen" title="Entfernen" data-control="remove" onclick={onremove}><X size={18} aria-hidden="true" /></button>
    </div>
    <!-- Only small tiles are half a row on a phone. -->
    {#if entry && !entry.sizes.includes('s')}
      <p class="m-0 mb-1 px-1 text-xs text-muted-foreground {tile.id.endsWith('_chart') ? 'sm:hidden' : 'lg:hidden'}">Größe wirkt am Rechner.</p>
    {/if}
  {/if}
  <div class="flex min-w-0 flex-1 flex-col [&>*]:flex-1" inert={editing}>
    {@render children()}
  </div>
</div>
