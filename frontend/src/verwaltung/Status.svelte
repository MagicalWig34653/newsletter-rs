<script lang="ts">
  // Status of a recipient as a small label.
  // `zweizeilig` (list): below 1280 px the long „dauerhaft ausgeschlossen“ wraps inside the equally tall badge,
  // otherwise it pushes the neighbouring columns into a second line (jump while loading).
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
      ? 'font-semibold text-destructive'
      : status === 'subscribed'
        ? 'text-muted-foreground'
        : status === 'pending'
          ? 'font-semibold'
          : 'text-muted-foreground',
  );
</script>

<span class="inline-flex h-6 items-center gap-2 align-middle text-sm {zweizeilig ? 'max-xl:max-w-32 max-xl:text-[11px] max-xl:leading-[11px] xl:whitespace-nowrap' : 'whitespace-nowrap'} {stil}">
  <!-- The one status that waits for the reader: a small yellow dot. -->
  {#if status === 'pending' && !unzustellbar}<span class="size-[9px] shrink-0 rounded-full bg-(--unconfirmed)" aria-hidden="true"></span>{/if}
  {unzustellbar ? 'unzustellbar' : (text[status] ?? status)}
</span>
