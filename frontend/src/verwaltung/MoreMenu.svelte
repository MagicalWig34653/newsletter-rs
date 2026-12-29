<script lang="ts">
  // "⋯": what is needed seldom. The content stays mounted while closed, so that the dialogs of its buttons live on
  // after the choice; a choice closes the panel and hands the focus back to the button first.
  import type { Snippet } from 'svelte';
  import { Ellipsis } from '@lucide/svelte';

  let { children }: { children: Snippet } = $props();
  let open = $state(false);
  let root: HTMLElement;
  let trigger: HTMLButtonElement;

  function close() {
    open = false;
    trigger.focus();
  }
  function chosen(e: MouseEvent) {
    if ((e.target as Element).closest('button, a[href]')) close();
  }
</script>

<svelte:window
  onclick={(e) => open && !root.contains(e.target as Node) && (open = false)}
  onkeydown={(e) => open && e.key === 'Escape' && close()}
/>

<div class="relative" bind:this={root}>
  <button bind:this={trigger} type="button" class="inline-flex size-11 cursor-pointer items-center justify-center rounded-full border bg-background hover:bg-muted aria-expanded:bg-muted" aria-label="Mehr" title="Mehr" aria-expanded={open} onclick={() => (open = !open)}>
    <Ellipsis size={20} aria-hidden="true" />
  </button>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="more-panel absolute right-0 top-full z-40 mt-1 max-h-[70dvh] w-72 max-w-[calc(100vw-2rem)] overflow-y-auto rounded-xl border bg-background p-1.5 shadow-lg" data-testid="more-menu" hidden={!open} onclick={chosen}>
    {@render children()}
  </div>
</div>

<style>
  .more-panel :global(button),
  .more-panel :global(a) {
    display: flex;
    width: 100%;
    min-height: 44px;
    align-items: center;
    justify-content: flex-start;
    gap: 0.5rem;
    border: 0;
    border-radius: 0.5rem;
    background: transparent;
    padding: 0.375rem 0.75rem;
    text-align: left;
    font-size: 15px;
    font-weight: 400;
    text-decoration: none;
    cursor: pointer;
  }
  .more-panel :global(button:hover:not(:disabled)),
  .more-panel :global(a:hover) {
    background: var(--muted);
  }
  .more-panel :global(button:disabled) {
    opacity: 0.5;
    cursor: default;
  }
  /* The wrappers some of the parts bring must not add their own spacing. */
  .more-panel :global([data-testid='object-history']) {
    display: block;
  }
  .more-panel :global(hr) {
    margin: 0.25rem 0;
    border-color: var(--border);
  }
</style>
