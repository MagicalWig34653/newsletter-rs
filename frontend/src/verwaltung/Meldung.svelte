<script lang="ts">
  import { CircleAlert, CircleCheck, TriangleAlert } from '@lucide/svelte';
  import type { Snippet } from 'svelte';
  let { art = 'fehler', children }: { art?: 'fehler' | 'warnung' | 'ok' | 'info'; children: Snippet } = $props();
  const stil = {
    fehler: 'border-destructive/40 text-destructive',
    warnung: 'border-warn/40 bg-warn-soft text-warn',
    ok: 'border-ok/40 text-ok',
    info: 'bg-muted',
  };
</script>

<div class="flex items-start gap-2.5 rounded-lg border px-3.5 py-2.5 text-sm {stil[art]}" role={art === 'fehler' ? 'alert' : 'status'}>
  {#if art === 'fehler'}<CircleAlert size={16} class="mt-0.5 shrink-0" aria-hidden="true" />
  {:else if art === 'warnung'}<TriangleAlert size={16} class="mt-0.5 shrink-0" aria-hidden="true" />
  {:else if art === 'ok'}<CircleCheck size={16} class="mt-0.5 shrink-0" aria-hidden="true" />{/if}
  <div class="min-w-0 wrap-anywhere">{@render children()}</div>
</div>
