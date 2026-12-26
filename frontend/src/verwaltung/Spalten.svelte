<script lang="ts">
  import type { Snippet } from 'svelte';

  // Two columns for pages with a preview: on a desktop (from 1280 px) the preview stands right of the content and
  // stays in view while scrolling. Below that, a switch at the top toggles between the two (one tap); both parts
  // stay mounted, so input and preview are not lost when switching.
  // `third` is a narrow column right of the preview; below 1280 px it follows the left part.
  let { linksTitel, links, rechts, third }: { linksTitel: string; links: Snippet; rechts: Snippet; third?: Snippet } = $props();
  let ansicht = $state<'links' | 'rechts'>('links');
  const knopf = 'inline-flex h-10 flex-1 items-center justify-center rounded-md px-3 text-sm font-medium text-muted-foreground aria-pressed:bg-background aria-pressed:text-foreground aria-pressed:shadow-sm';
</script>

<div class="mb-4 flex gap-1 rounded-lg bg-muted p-1 xl:hidden" role="group" aria-label="Ansicht">
  <button type="button" class={knopf} aria-pressed={ansicht === 'links'} onclick={() => (ansicht = 'links')}>{linksTitel}</button>
  <button type="button" class={knopf} aria-pressed={ansicht === 'rechts'} onclick={() => (ansicht = 'rechts')}>Vorschau</button>
</div>

<div class="page-scroll page-columns grid content-start gap-6 xl:items-start {third ? 'xl:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)_16.5rem]' : 'xl:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)]'}">
  <div class="flex min-w-0 flex-col gap-6 {ansicht === 'rechts' ? 'hidden xl:flex' : ''}">{@render links()}</div>
  <div class="min-w-0 xl:sticky xl:top-[76px] xl:max-h-[calc(100vh-92px)] xl:overflow-y-auto {ansicht === 'links' ? 'hidden xl:block' : ''}">{@render rechts()}</div>
  {#if third}<div class="min-w-0 {ansicht === 'rechts' ? 'hidden xl:block' : ''}">{@render third()}</div>{/if}
</div>
