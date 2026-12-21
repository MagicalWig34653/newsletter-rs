<script lang="ts" module>
  export type FilterKind = {
    name: string;
    hint: string;
    icon: typeof import('@lucide/svelte').Plus;
    keys: string[];
    /** Set elsewhere: shown as a chip that can only be removed, not offered in the list. */
    fixed?: boolean;
  };
</script>

<script lang="ts">
  // The filter bar of long lists: „+ Filter“, the dialog with the kinds of filter, and one chip per active filter.
  // What a kind asks for is the page's content (`children`).
  import type { Snippet } from 'svelte';
  import { Plus, X } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';

  let {
    kinds,
    values,
    kind,
    open = $bindable(false),
    description = '',
    offered = () => true,
    chip,
    pick,
    remove,
    children,
  }: {
    kinds: FilterKind[];
    values: Record<string, string>;
    /** The kind being edited; `null`: the list of kinds. */
    kind: FilterKind | null;
    open?: boolean;
    description?: string;
    offered?: (kind: FilterKind) => boolean;
    chip: (kind: FilterKind) => string;
    pick: (kind: FilterKind | null) => void;
    remove: (keys: string[]) => void;
    children: Snippet;
  } = $props();
</script>

<Button id="add-filter" variant="outline" class="h-10" onclick={() => pick(null)}><Plus aria-hidden="true" size={16} />Filter</Button>

<Dialog.Root bind:open>
  <Dialog.Content
    class="max-h-[94dvh] overflow-y-auto sm:top-[8dvh] sm:max-h-[88dvh] sm:max-w-lg sm:translate-y-0 max-sm:top-auto max-sm:bottom-0 max-sm:max-w-full max-sm:translate-y-0 max-sm:rounded-b-none"
  >
    <Dialog.Header>
      <Dialog.Title>{kind?.name ?? 'Filter hinzufügen'}</Dialog.Title>
      <Dialog.Description>{kind ? description : 'Wonach möchten Sie filtern?'}</Dialog.Description>
    </Dialog.Header>
    {#if !kind}
      <div class="grid gap-1">
        {#each kinds as item (item.name)}
          {#if !item.fixed && offered(item)}
            <Button class="h-auto min-h-12 justify-start gap-3 whitespace-normal py-2 text-left" aria-label={item.name} variant="ghost" onclick={() => pick(item)}
              ><item.icon aria-hidden="true" size={18} /><span>{item.name}<span class="block text-xs font-normal text-muted-foreground">{item.hint}</span></span></Button
            >
          {/if}
        {/each}
      </div>
    {/if}
    {@render children()}
  </Dialog.Content>
</Dialog.Root>

{#if kinds.some((item) => item.keys.some((k) => values[k]))}
  <div class="flex w-full flex-wrap gap-2">
    {#each kinds as item (item.name)}
      {#if item.keys.some((k) => values[k])}
        <span class="inline-flex max-w-full items-stretch rounded-2xl border bg-muted/50 text-sm">
          {#if item.fixed}
            <span class="min-w-0 py-2 pl-3 pr-2 font-medium [overflow-wrap:anywhere]">{chip(item)}</span>
          {:else}
            <button class="min-h-9 min-w-0 rounded-l-2xl py-1.5 pl-3 pr-2 text-left font-medium [overflow-wrap:anywhere] hover:underline" onclick={() => pick(item)}>{chip(item)}</button>
          {/if}
          <button class="grid w-9 shrink-0 place-items-center rounded-r-2xl hover:bg-accent" aria-label={item.name + ' entfernen'} onclick={() => remove(item.keys)}><X size={15} /></button>
        </span>
      {/if}
    {/each}
  </div>
{/if}
