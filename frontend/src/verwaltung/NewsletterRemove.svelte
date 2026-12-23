<script lang="ts">
  // Delete a newsletter for good: shows what goes, offers the addresses with their consent proofs for download,
  // asks for the name and a tick, and offers "Stilllegen" as the gentle alternative. Server: customers/{id}/…
  import { Download } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import { API, anfrage, BASIS } from './api.svelte';
  import Feld from './Feld.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';

  type Preview = { name: string; recipients: number; campaigns: number; persons: string[]; mails_in_flight: number };
  let {
    target,
    onclose,
    ondone,
  }: {
    target: { id: number; name: string; archived_at?: string | null } | null;
    onclose: () => void;
    ondone: (kind: 'deleted' | 'archived', name: string) => void;
  } = $props();

  let preview = $state<Preview | null>(null);
  let loadError = $state<string | null>(null);
  let typed = $state('');
  let understood = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let downloadNote = $state<string | null>(null);
  // An already deactivated newsletter cannot be deactivated again: only the delete is left.
  const paused = $derived(!!target?.archived_at);

  $effect(() => {
    // Every time the dialog opens for a newsletter: start clean and read the numbers.
    preview = null;
    loadError = null;
    typed = '';
    understood = false;
    error = null;
    downloadNote = null;
    if (target) read(target.id);
  });

  function read(id: number) {
    loadError = null;
    anfrage<Preview>('GET', `customers/${id}/deletion`).then((r) => {
      if (target?.id !== id) return;
      if (r.status === 200) preview = r.daten;
      else loadError = r.fehler;
    });
  }

  // While mails are still going out nothing can be deleted: the button waits, the note above says why.
  const ready = $derived(!!preview && preview.mails_in_flight === 0 && typed.trim() === preview.name && understood && !busy);

  async function download() {
    if (!target) return;
    downloadNote = null;
    // The proofs are sensitive: ask for the passkey or password first (if needed), then start the download.
    const r = await anfrage('GET', 'confirmation');
    if (r.status !== 200) {
      downloadNote = r.status === 403 ? 'Nicht heruntergeladen, weil Sie nicht bestätigt haben.' : r.fehler;
      return;
    }
    const a = document.createElement('a');
    a.href = `${API}/customers/${target.id}/consent-proofs.csv`;
    a.download = 'einwilligungs-nachweise.csv';
    a.click();
    downloadNote = 'Die Tabelle wird heruntergeladen.';
  }

  async function remove(e: SubmitEvent) {
    e.preventDefault();
    if (!target || !ready || !preview) return;
    busy = true;
    error = null;
    const r = await anfrage('POST', `customers/${target.id}/delete`, { name: typed.trim() });
    busy = false;
    if (r.status !== 200) {
      error =
        r.daten.code === 'mails_in_flight'
          ? 'Ein paar Mails sind noch unterwegs. Bitte in ein paar Minuten noch einmal versuchen.'
          : r.fehler;
      return;
    }
    ondone('deleted', preview.name);
  }

  async function archive() {
    if (!target) return;
    busy = true;
    error = null;
    const r = await anfrage('POST', `customers/${target.id}/archive`);
    busy = false;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    ondone('archived', target.name);
  }
</script>

<Dialog.Root open={!!target} onOpenChange={(open) => !open && onclose()}>
  <Dialog.Content class="sm:max-w-lg">
    <form class="grid gap-4" onsubmit={remove} novalidate>
      <Dialog.Header>
        <Dialog.Title>„{target?.name}“ endgültig löschen?</Dialog.Title>
        <Dialog.Description>Das lässt sich nicht rückgängig machen. Laufende Versände werden vorher angehalten.</Dialog.Description>
      </Dialog.Header>

      {#if loadError}
        <Ladefehler message={loadError} retry={() => target && read(target.id)} />
      {:else if !preview}
        <Laden />
      {:else}
        <div class="grid gap-2 text-sm">
          <p class="m-0">
            Gelöscht werden <strong>{preview.recipients} Empfänger</strong> mit ihren
            Einwilligungsnachweisen, <strong>{preview.campaigns} {preview.campaigns === 1 ? 'Versand oder Entwurf' : 'Versände und Entwürfe'}</strong>
            sowie alle Tags, Formulare, Bilder und die Website-Anbindung. Ein eigener Mailserver wird mit gelöscht; ein gemeinsam genutzter
            bleibt für die anderen bestehen.
          </p>
          {#if preview.persons.length}
            <p class="m-0">
              Diese {preview.persons.length === 1 ? 'Person gehört' : 'Personen gehören'} nur zu diesem Newsletter und {preview.persons.length === 1 ? 'wird' : 'werden'}
              mit gelöscht: <strong>{preview.persons.join(', ')}</strong>.
            </p>
          {/if}
          {#if preview.mails_in_flight > 0}
            <Meldung art="warnung">Ein paar Mails sind noch unterwegs. Das Löschen geht erst, wenn sie raus sind – in ein paar Minuten noch einmal versuchen.</Meldung>
          {/if}
        </div>

        <div class="grid gap-1">
          <Button type="button" variant="outline" onclick={download}>
            <Download size={16} aria-hidden="true" />Adressen und Nachweise herunterladen
          </Button>
          <p class="m-0 text-sm text-muted-foreground">
            {downloadNote ?? 'Die Nachweise brauchen Sie, falls später jemand fragt, wann und wie er zugestimmt hat. Nach dem Löschen gibt es sie nicht mehr.'}
          </p>
        </div>

        <Feld id="remove-name" titel="Zum Bestätigen den Namen eintippen" fehler={null}>
          <Input id="remove-name" autocomplete="off" placeholder={preview.name} bind:value={typed} />
        </Feld>
        <label class="flex items-start gap-2 text-sm">
          <Checkbox bind:checked={understood} aria-label="Ich weiß: Das lässt sich nicht rückgängig machen." class="mt-0.5" />
          <span>Ich weiß: Das lässt sich nicht rückgängig machen.</span>
        </label>
        {#if paused}
          <p class="m-0 text-sm text-muted-foreground">
            Dieser Newsletter ist schon stillgelegt: Anmeldung und Versand stehen still. Mit „Wieder einschalten“ auf der Seite geht er zurück.
          </p>
        {:else}
          <p class="m-0 text-sm text-muted-foreground">
            Nur vorübergehend aufhören? „Stilllegen“ hält Anmeldung und Versand an, die Daten bleiben.
          </p>
        {/if}
      {/if}

      {#if error}<Meldung>{error}</Meldung>{/if}

      <Dialog.Footer class="gap-2">
        <Button type="button" variant="outline" onclick={onclose}>Abbrechen</Button>
        {#if !paused}
          <Button type="button" variant="outline" disabled={busy || !preview} onclick={archive}>Stilllegen</Button>
        {/if}
        <Button type="submit" variant="destructive" disabled={!ready}>Endgültig löschen</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
