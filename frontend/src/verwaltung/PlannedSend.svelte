<script lang="ts">
  // A planned send: when it goes out, "change time" and "cancel planning". Editing text or recipients goes
  // through cancelling, so that nothing untested is sent.
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, geheZu, germanMoment, zahl } from './api.svelte';
  import CampaignStatus from './CampaignStatus.svelte';
  import Meldung from './Meldung.svelte';
  import { fromStored, proposal, sendAt, spoken, usable } from './send-time';
  import WhenFields from './WhenFields.svelte';

  let { id, at, recipients, onchange, editing = $bindable(false) }: {
    id: number;
    at: string;
    recipients: number;
    onchange: (message: { art: 'ok' | 'fehler'; text: string; tooLate?: boolean }) => void;
    /** A dialog is open: the page does not reload underneath it. */
    editing?: boolean;
  } = $props();

  let open = $state<'time' | 'cancel' | null>(null);
  let chosen = $state(proposal('later'));
  let busy = $state(false);
  let error = $state<string | null>(null);

  $effect(() => {
    editing = open !== null;
  });

  const readers = $derived(recipients === 1 ? '1 Person' : `${zahl(recipients)} Personen`);

  function show(what: 'time' | 'cancel') {
    error = null;
    if (what === 'time') chosen = fromStored(at);
    open = what;
  }

  async function send(path: 'schedule' | 'cancel', body: object) {
    busy = true;
    error = null;
    const r = await anfrage<{ scheduled_at?: string | null }>('POST', `campaigns/${id}/${path}`, body);
    busy = false;
    if (r.status === 200) {
      open = null;
      if (path === 'cancel') {
        app.meldung = { art: 'ok', text: 'Planung abgebrochen. Nichts wurde gesendet.' };
        geheZu(`/drafts/${id}`, true);
      } else onchange({ art: 'ok', text: r.daten.scheduled_at ? `Zeit geändert. Der Newsletter geht ${germanMoment(r.daten.scheduled_at)} raus.` : `Der Versand an ${readers} beginnt jetzt.` });
    } else if (r.status === 409 && r.fehler?.includes('gehen nicht mehr')) {
      // Too late: close the dialog and show the send as it is now.
      open = null;
      onchange({ art: 'fehler', text: r.fehler, tooLate: true });
    } else error = r.fehler;
  }
</script>

<section class="rounded-xl border p-5" aria-labelledby="planned" data-testid="planned-send">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <h2 id="planned" class="m-0 text-base">Geplanter Versand</h2>
    <span data-testid="zustand"><CampaignStatus status="approved" word="geplant" /></span>
  </div>
  <p class="m-0 mt-3 text-xl font-semibold first-letter:uppercase">{germanMoment(at).replace(/^am /, '')}</p>
  <p class="m-0 mt-1 text-sm">Geht dann an {readers}. Noch ist nichts gesendet.</p>
  {#if app.darf('versand.freigeben')}
    <div class="mt-4 flex flex-wrap gap-2">
      <Button variant="outline" class="min-h-11 sm:min-h-9" onclick={() => show('time')}>Zeit ändern</Button>
      <Button variant="outline" class="min-h-11 sm:min-h-9" onclick={() => show('cancel')}>Planung abbrechen</Button>
    </div>
    <p class="m-0 mt-3 text-xs text-muted-foreground">Text oder Empfänger ändern? Planung abbrechen: Der Newsletter liegt dann wieder in den Entwürfen.</p>
  {:else}
    <p class="m-0 mt-3 text-sm text-muted-foreground">Zeit ändern oder abbrechen darf eine Person mit dem Recht „Versand freigeben“.</p>
  {/if}
</section>

<Dialog.Root open={open === 'time'} onOpenChange={(o) => !o && (open = null)}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Versandzeit ändern</Dialog.Title>
      <Dialog.Description>{chosen.when === 'now' ? `Geht sofort an ${readers}, ohne neuen Code. Gesendete Mails lassen sich nicht zurückholen.` : 'Text und Empfänger bleiben. Sie brauchen keinen neuen Code.'}</Dialog.Description>
    </Dialog.Header>
    <WhenFields bind:value={chosen} />
    {#if error}<Meldung art="fehler">{error}</Meldung>{/if}
    <Dialog.Footer class="gap-2">
      <Button variant="outline" onclick={() => (open = null)}>Zurück</Button>
      <Button disabled={busy || !usable(chosen)} title={spoken(chosen)} onclick={() => send('schedule', { send_at: sendAt(chosen) })}>{chosen.when === 'now' ? `Jetzt an ${readers} senden` : 'Zeit speichern'}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={open === 'cancel'} onOpenChange={(o) => !o && (open = null)}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Planung abbrechen?</Dialog.Title>
      <Dialog.Description>Es wird nichts gesendet. Der Newsletter geht zurück in die Entwürfe. Zum Senden brauchen Sie dann eine neue Test-Mail.</Dialog.Description>
    </Dialog.Header>
    {#if error}<Meldung art="fehler">{error}</Meldung>{/if}
    <Dialog.Footer class="gap-2">
      <Button variant="outline" onclick={() => (open = null)}>Geplant lassen</Button>
      <Button variant="destructive" disabled={busy} onclick={() => send('cancel', {})}>Planung abbrechen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
