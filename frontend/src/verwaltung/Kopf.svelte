<script lang="ts">
  import type { Snippet } from 'svelte';
  let { titel, text, aktionen }: { titel: string; text: string; aktionen?: Snippet } = $props();
</script>

<div class="mb-6 flex flex-wrap items-end justify-between gap-4">
  <div class="min-w-0">
    <h1>{titel}</h1>
    <p class="m-0 text-muted-foreground">{text}</p>
  </div>
  {#if aktionen}<div class="flex flex-wrap gap-2">{@render aktionen()}</div>{/if}
</div>
