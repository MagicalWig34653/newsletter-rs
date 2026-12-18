<script lang="ts">
  // Status eines Empfängers als kleines Etikett.
  let { status, unzustellbar = false }: { status: string; unzustellbar?: boolean } = $props();
  const text: Record<string, string> = {
    subscribed: 'angemeldet',
    pending: 'unbestätigt',
    unsubscribed: 'abgemeldet',
    cleaned: 'dauerhaft ausgeschlossen',
    ohne: 'kein newsletter',
  };
  const stil = $derived(
    unzustellbar
      ? 'border-destructive/40 text-destructive'
      : status === 'subscribed'
        ? 'border-ok/40 text-ok'
        : status === 'pending'
          ? 'border-warn/40 bg-warn-soft text-warn'
          : 'text-muted-foreground',
  );
</script>

<span class="inline-flex h-6 items-center rounded-full border px-2 text-xs font-medium whitespace-nowrap {stil}">
  {unzustellbar ? 'unzustellbar' : (text[status] ?? status)}
</span>
