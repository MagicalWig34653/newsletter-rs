<script lang="ts">
  // Appears with the first tick, below the list and stays in sight at the bottom edge of the window while the page
  // scrolls: below the rows, it never pushes the row that was just ticked away from the finger.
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
  <!-- The backdrop, in the colour of the page, hides rows that scroll past the rounded corners. On a phone: the number and "clear" in one line,
       the actions (slimmer buttons) in a second one. -->
  <div class="sticky bottom-(--bottom-space,0px) z-10 -mx-1 bg-(--desk) px-1 pt-3 pb-[max(0.5rem,env(safe-area-inset-bottom))]">
    <div class="flex flex-wrap items-center gap-x-3 gap-y-1.5 rounded-xl border border-foreground bg-background px-3 py-2 sm:gap-x-4 sm:px-3.5 sm:py-2.5" data-testid="selection-bar">
      <p class="m-0 text-sm font-semibold max-sm:flex-1" role="status">{zahl(count)} ausgewählt</p>
      {@render note?.()}
      <Button variant="ghost" size="sm" class="sm:order-3 sm:ml-auto" onclick={onclear}>Auswahl aufheben</Button>
      <span class="flex flex-wrap gap-2 max-sm:w-full max-sm:[&>button]:h-8 max-sm:[&>button]:gap-1.5 max-sm:[&>button]:px-2.5 max-sm:[&>button]:text-[13px] sm:order-4">{@render actions()}</span>
    </div>
  </div>
{/if}
