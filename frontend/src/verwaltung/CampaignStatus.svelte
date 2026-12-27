<script lang="ts">
  import StatusLabel from './StatusLabel.svelte';
  import type { StatusKind } from './status-marks';

  let { status, word, sent = 0, failed = 0 }: { status: string; word: string; sent?: number; failed?: number } = $props();
  const marks: Record<string, StatusKind> = { approved: 'waiting', sending: 'waiting', paused: 'warning', done: 'ok' };
  // The worker counts a send as done even if it could not deliver to any address.
  const hasFailed = $derived(status === 'failed' || (status === 'done' && sent === 0 && failed > 0));
</script>

<StatusLabel status={hasFailed ? 'failed' : marks[status] ?? 'neutral'} word={hasFailed ? 'gescheitert' : word} class="min-h-5 text-[13px] font-medium" />
