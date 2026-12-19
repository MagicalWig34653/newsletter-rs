<script lang="ts">
  // Status eines Empfängers als kleines Etikett.
  // `zweizeilig` (Liste): Unter 1280 px bricht das lange „dauerhaft ausgeschlossen“ in der gleich hohen Marke um, sonst
  // drängt es die Nachbarspalten in eine zweite Zeile (Sprung beim Laden).
  let { status, unzustellbar = false, zweizeilig = false }: { status: string; unzustellbar?: boolean; zweizeilig?: boolean } = $props();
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

<span class="inline-flex h-6 items-center rounded-full align-middle border px-2 text-xs font-medium {zweizeilig ? 'max-xl:max-w-32 max-xl:text-center max-xl:text-[11px] max-xl:leading-[11px] xl:whitespace-nowrap' : 'whitespace-nowrap'} {stil}">
  {unzustellbar ? 'unzustellbar' : (text[status] ?? status)}
</span>
