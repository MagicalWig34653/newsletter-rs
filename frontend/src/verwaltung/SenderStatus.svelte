<script lang="ts">
  import StatusLabel from './StatusLabel.svelte';
  import type { SenderStatusInfo } from './senders';

  /** One line per sender: are the DNS entries of its domain in place? */
  let { status, domain, wrong = [] }: { status: SenderStatusInfo; domain: string; wrong?: string[] } = $props();
  const missing = $derived(status.missing.filter((record) => !status.warnings?.includes(record)));
  const incomplete = $derived.by(() => {
    const parts: string[] = [];
    const absent = missing.filter((record) => !wrong.includes(record));
    if (absent.length) parts.push(`Bei ${domain} fehlt noch: ${absent.join(', ')}`);
    const incorrect = missing.filter((record) => wrong.includes(record));
    if (incorrect.length) parts.push(`${parts.length ? 'Falsch' : `Bei ${domain} falsch`}: ${incorrect.join(', ')}`);
    if (status.warnings?.length) parts.push(`${parts.length ? 'Bitte prüfen' : `Bei ${domain} bitte prüfen`}: ${status.warnings.join(', ')}`);
    if (status.unconfirmed?.length) parts.push(`${parts.length ? 'Nicht bestätigt' : `Bei ${domain} nicht bestätigt`}: ${status.unconfirmed.join(', ')} (kann trotzdem stimmen)`);
    return parts.join('. ');
  });
  const mark = $derived(status.state === 'ready' ? 'ok' : missing.length ? 'failed' : status.warnings?.length ? 'warning' : 'unchecked');
  const word = $derived(status.state === 'ready'
    ? `${domain} ist eingerichtet`
    : status.state === 'incomplete' ? incomplete : 'DNS-Einträge noch nicht geprüft');
</script>

<p class="m-0 min-h-5 text-sm" data-testid="sender-state" data-state={status.state}>
  <StatusLabel status={mark} {word} class="font-medium" />
</p>
