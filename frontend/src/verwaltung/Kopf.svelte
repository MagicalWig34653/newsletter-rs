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

<div class="mb-5 flex flex-wrap items-end justify-between gap-x-3.5 gap-y-3 {switched ? 'max-sm:flex-col max-sm:items-stretch' : ''}">
  <div class="min-w-0 {switched ? 'max-sm:contents' : ''}">
    <h1 class={switched ? 'max-sm:order-1' : ''}>{title ?? titel}</h1>
    <p class="m-0 text-muted-foreground {switched ? 'max-sm:order-3' : ''}">{#if details}{@render details()}{:else}{description ?? text}{/if}</p>
  </div>
  {#if headerActions || switched}
    <div class="flex flex-wrap items-center gap-x-3.5 gap-y-2 max-sm:w-full {switched ? 'max-sm:contents' : ''}">
      {#if headerActions}<div class="contents {switched ? 'max-sm:flex max-sm:order-4 max-sm:flex-wrap max-sm:items-center max-sm:gap-x-3.5 max-sm:gap-y-2' : ''}">{@render headerActions()}</div>{/if}
      {#if switched}<div class="max-sm:order-2 max-sm:self-start"><StatisticsSwitch /></div>{/if}
    </div>
  {/if}
</div>
