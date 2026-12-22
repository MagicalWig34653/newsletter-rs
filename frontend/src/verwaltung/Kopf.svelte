<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, description, actions, titel, text, aktionen, details }: {
    title?: string; description?: string; actions?: Snippet;
    titel?: string; text?: string; aktionen?: Snippet;
    /** Description with links, in place of the plain text. */
    details?: Snippet;
  } = $props();
  const headerActions = $derived(actions ?? aktionen);
</script>

<div class="mb-6 flex flex-wrap items-end justify-between gap-4">
  <div class="min-w-0">
    <h1>{title ?? titel}</h1>
    <p class="m-0 text-muted-foreground">{#if details}{@render details()}{:else}{description ?? text}{/if}</p>
  </div>
  {#if headerActions}<div class="flex flex-wrap gap-2">{@render headerActions()}</div>{/if}
</div>
