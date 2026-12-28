<script lang="ts">
  import { CircleCheck, CircleHelp, TriangleAlert } from '@lucide/svelte';
  import type { SenderStatusInfo } from './senders';

  /** One line per sender: are the DNS entries of its domain in place? */
  let { status, domain }: { status: SenderStatusInfo; domain: string } = $props();
  // Missing records first, then those present but not confirmed from here (the row says „offen“).
  const incomplete = $derived(
    [
      status.missing.length ? `Bei ${domain} fehlt noch: ${status.missing.join(', ')}.` : '',
      status.unconfirmed?.length ? `${status.missing.length ? 'Nicht bestätigt' : `Bei ${domain} nicht bestätigt`}: ${status.unconfirmed.join(', ')} (kann trotzdem stimmen)` : '',
    ]
      .filter(Boolean)
      .join(' ')
      .replace(/\.$/, ''),
  );
</script>

{#if status.state === 'ready'}
  <p class="m-0 flex items-center gap-2 text-sm font-medium text-ok" data-testid="sender-state" data-state="ready">
    <CircleCheck size={16} class="text-ok-mark" aria-hidden="true" />{domain} ist eingerichtet
  </p>
{:else if status.state === 'incomplete'}
  <p class="m-0 flex items-start gap-2 text-sm font-medium text-warn" data-testid="sender-state" data-state="incomplete">
    <TriangleAlert size={16} class="mt-0.5 shrink-0" aria-hidden="true" /><span>{incomplete}</span>
  </p>
{:else}
  <p class="m-0 flex items-center gap-2 text-sm text-muted-foreground" data-testid="sender-state" data-state="unchecked">
    <CircleHelp size={16} aria-hidden="true" />DNS-Einträge noch nicht geprüft
  </p>
{/if}
