<script lang="ts">
  import type { Snippet } from 'svelte';
  import StatisticsSwitch from './StatisticsSwitch.svelte';
  import { statistics as views } from './statistics.svelte';
  let { title, description, actions, titel, text, aktionen, details, statistics = false }: {
    title?: string; description?: string; actions?: Snippet;
    titel?: string; text?: string; aktionen?: Snippet;
    /** Description with links, in place of the plain text. */
    details?: Snippet;
    /** A statistics page: the switch stands at the right of the heading, on a phone right below it. */
    statistics?: boolean;
  } = $props();
  const headerActions = $derived(actions ?? aktionen);
  const switched = $derived(statistics && views.mayDetail);
</script>

{#snippet heading(cls: string)}<h1 class={cls}>{title ?? titel}</h1>{/snippet}
{#snippet intro(cls: string)}<p class="m-0 text-muted-foreground {cls}">{#if details}{@render details()}{:else}{description ?? text}{/if}</p>{/snippet}

{#if switched}
  <!-- Wide: heading, actions and switch in the title row. Below that the actions stand under the description, so the
       switch keeps its place at the right edge. The narrow gaps keep title, three actions and switch in one row
       also in a wide font (1280 px). Phone: heading, switch, description, actions below each other. -->
  <div class="mb-5 flex flex-wrap items-center gap-x-2 max-sm:flex-col max-sm:items-stretch max-sm:gap-y-3">
    {@render heading('order-1')}
    {#if headerActions}<div class="order-2 flex min-w-0 flex-1 flex-wrap items-center justify-end gap-x-2 gap-y-2 max-xl:order-5 max-xl:w-full max-xl:flex-none max-xl:justify-start sm:max-xl:pt-3">{@render headerActions()}</div>{/if}
    <div class="order-3 ml-auto max-sm:order-2 max-sm:ml-0 max-sm:self-start"><StatisticsSwitch /></div>
    {@render intro('order-4 w-full max-sm:order-3')}
  </div>
{:else}
  <div class="mb-5 flex flex-wrap items-end justify-between gap-x-3.5 gap-y-3">
    <div class="min-w-0">
      {@render heading('')}
      {@render intro('')}
    </div>
    {#if headerActions}
      <div class="flex flex-wrap items-center gap-x-3.5 gap-y-2 max-sm:w-full">{@render headerActions()}</div>
    {/if}
  </div>
{/if}
