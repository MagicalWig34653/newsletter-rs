<script lang="ts">
  // Appears with the first tick and stays in sight below the top bar while the page scrolls.
  import type { Snippet } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { zahl } from './api.svelte';

  let { count, onclear, note, actions }: {
    count: number;
    onclear: () => void;
    /** Beside the number, e.g. "all hits of the filter". */
    note?: Snippet;
    actions: Snippet;
  } = $props();
</script>

{#if count > 0}
  <div class="sticky top-[68px] z-10 mb-3 flex flex-wrap items-center gap-x-4 gap-y-2 rounded-xl border border-foreground bg-background px-3.5 py-2.5" data-testid="selection-bar">
    <p class="m-0 text-sm font-semibold" role="status">{zahl(count)} ausgewählt</p>
    {@render note?.()}
    <span class="ml-auto flex flex-wrap justify-end gap-2">
      <Button variant="ghost" onclick={onclear}>Auswahl aufheben</Button>
      {@render actions()}
    </span>
  </div>
{/if}
