<script lang="ts">
  import { CircleAlert, CircleCheck, TriangleAlert } from '@lucide/svelte';
  import type { Snippet } from 'svelte';
  let { art = 'fehler', children }: { art?: 'fehler' | 'warnung' | 'ok' | 'info'; children: Snippet } = $props();
  const stil = {
    fehler: 'border-l-destructive text-destructive',
    warnung: 'border-l-warn text-warn',
    ok: 'border-l-ok text-ok',
    info: 'border-l-brand',
  };
</script>

<div class="flex items-start gap-2.5 border border-l-3 bg-card px-3.5 py-2.5 text-sm {stil[art]}" role={art === 'fehler' ? 'alert' : 'status'}>
  {#if art === 'fehler'}<CircleAlert size={16} class="mt-0.5 shrink-0" aria-hidden="true" />
  {:else if art === 'warnung'}<TriangleAlert size={16} class="mt-0.5 shrink-0" aria-hidden="true" />
  {:else if art === 'ok'}<CircleCheck size={16} class="mt-0.5 shrink-0" aria-hidden="true" />{/if}
  <div class="min-w-0 wrap-anywhere">{@render children()}</div>
</div>
