<script lang="ts">
  import type { Snippet } from 'svelte';
  import StatusIcon from './StatusIcon.svelte';
  let { art = 'fehler', children }: { art?: 'fehler' | 'warnung' | 'ok' | 'info'; children: Snippet } = $props();
  const marks = { fehler: 'failed', warnung: 'warning', ok: 'ok' };
</script>

<div class="flex items-start gap-2.5 rounded-lg border bg-card px-3.5 py-2.5 text-sm {art === 'fehler' ? 'text-destructive' : ''}" role={art === 'fehler' ? 'alert' : 'status'}>
  {#if art !== 'info'}<StatusIcon status={marks[art]} size={16} class="mt-0.5" />{/if}
  <div class="min-w-0 wrap-anywhere">{@render children()}</div>
</div>
