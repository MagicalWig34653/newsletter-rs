<script lang="ts">
  // One entry of a card list with its tick on the left, a large area to tap.
  import type { Snippet } from 'svelte';
  import { Checkbox } from '$lib/components/ui/checkbox';

  let { column, selectable = column, checked, label, onchange, children, tile = false }: {
    /** The list has ticks: entries without one keep the place. */
    column: boolean;
    selectable?: boolean;
    checked: boolean;
    /** What the tick selects, for screen readers. */
    label: string;
    onchange: (on: boolean) => void;
    children: Snippet;
    /** A card in a grid: the tick sits in the top right corner, where mails rarely have their heading. */
    tile?: boolean;
  } = $props();
</script>

<li class="list-row relative flex items-stretch rounded-xl border {tile ? 'flex-col p-2' : ''}" class:bg-muted={checked}>
  {#if column && selectable}
    <label class="flex cursor-pointer items-center justify-center {tile ? 'absolute top-2 right-2 z-10 size-11' : 'w-11 shrink-0'}">
      <!-- On a tile the tick lies over the mail preview: its own ground keeps it visible in light and dark. -->
      <span class={tile ? 'flex rounded-md bg-card p-1 shadow-sm' : 'contents'}><Checkbox aria-label={label} {checked} onCheckedChange={onchange} /></span>
    </label>
  {:else if column && !tile}
    <span class="w-11 shrink-0"></span>
  {/if}
  {@render children()}
</li>
