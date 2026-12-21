<script lang="ts">
  // One entry of a card list with its tick on the left, a large area to tap.
  import type { Snippet } from 'svelte';
  import { Checkbox } from '$lib/components/ui/checkbox';

  let { column, selectable = column, checked, label, onchange, children }: {
    /** The list has ticks: entries without one keep the place. */
    column: boolean;
    selectable?: boolean;
    checked: boolean;
    /** What the tick selects, for screen readers. */
    label: string;
    onchange: (on: boolean) => void;
    children: Snippet;
  } = $props();
</script>

<li class="list-row flex items-stretch rounded-xl border" class:bg-muted={checked}>
  {#if column && selectable}
    <label class="flex w-11 shrink-0 cursor-pointer items-center justify-center">
      <Checkbox aria-label={label} {checked} onCheckedChange={onchange} />
    </label>
  {:else if column}
    <span class="w-11 shrink-0"></span>
  {/if}
  {@render children()}
</li>
