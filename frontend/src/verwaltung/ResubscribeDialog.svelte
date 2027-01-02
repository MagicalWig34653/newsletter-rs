<script lang="ts">
  // „Wieder anmelden“ for addresses that unsubscribed: with a confirmation mail (only the click subscribes) or, with
  // its own right, at once. The dialog says first what happens and how many are affected.
  import { Mail } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, zahl } from './api.svelte';
  import ColumnCue from './ColumnCue.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';
  import type { Confirmation, Outcome } from './TagAssignDialog.svelte';

  let {
    open = $bindable(false),
    contacts,
    count,
    email = undefined,
    done,
  }: {
    open?: boolean;
    contacts: number[];
    count: number;
    email?: string;
    done: (o: Outcome, confirmation: Confirmation) => void;
  } = $props();

  let confirmation = $state<Confirmation>('email');
  let preview = $state<Outcome | null>(null);
  let error = $state<string | null>(null);
  let running = $state(false);
  let scroller = $state<HTMLElement>();
  // Coming back needs the person's own request; the log keeps who confirmed that.
  let requested = $state(false);

  const withoutAllowed = $derived(app.darf('contacts.resubscribe_unconfirmed'));
  const body = $derived({ confirmation, contacts });
  const addresses = (n: number) => `${zahl(n)} ${n === 1 ? 'Adresse' : 'Adressen'}`;

  $effect(() => {
    if (!open) return;
    confirmation = 'email';
    requested = false;
    error = null;
    preview = null;
  });

  let latest = 0;
  let checkFailed = $state<string | null>(null);
  let again = $state(0);
  $effect(() => {
    if (!open) return;
    void again;
    const payload = body;
    const mine = ++latest;
    preview = null;
    error = null;
    checkFailed = null;
    void anfrage<Outcome>('POST', 'resubscribe/preview', payload).then((r) => {
      if (mine !== latest) return;
      if (r.status === 200) preview = r.daten;
      else checkFailed = r.fehler;
    });
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!preview?.eligible || !requested) return;
    running = true;
    error = null;
    // The number of mails is in the dialog, the button is the confirmation.
    const r = await anfrage<Outcome>('POST', 'resubscribe', { ...body, requested }, false, confirmation === 'email');
    running = false;
    if (r.abgebrochen) return;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    open = false;
    done(r.daten, confirmation);
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="flex max-h-[calc(100dvh-2rem)] flex-col sm:max-w-lg">
    <!-- The buttons stay in sight; on a small screen only what is above them scrolls. -->
    <form onsubmit={submit} novalidate class="flex min-h-0 flex-col">
      <div bind:this={scroller} class="relative -mx-4 -mt-4 grid min-h-0 gap-4 overflow-y-auto p-4">
      <Dialog.Header>
        <Dialog.Title class="[overflow-wrap:anywhere]">Wieder anmelden: {email ?? addresses(count)}</Dialog.Title>
        <Dialog.Description>Für Adressen, die sich abgemeldet haben. Wer sich nicht abgemeldet hat oder nicht erreichbar ist, wird übersprungen.</Dialog.Description>
      </Dialog.Header>

      <fieldset class="m-0 grid gap-2 border-0 p-0">
        <legend class="mb-2 p-0 text-sm font-medium">Soll die Person vorher zustimmen?</legend>
        <label class="flex cursor-pointer items-start gap-3 rounded-lg border px-3.5 py-3 has-checked:border-foreground has-checked:ring-1 has-checked:ring-foreground">
          <input type="radio" name="resubscribe-confirmation" value="email" bind:group={confirmation} class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" />
          <span class="min-w-0">
            <span class="block text-sm font-medium">Mit Bestätigungs-Mail</span>
            <span class="block text-sm text-muted-foreground">Jede Person bekommt eine Mail und ist erst wieder angemeldet, wenn sie auf den Link klickt. Bis dahin bekommt sie keinen Newsletter.</span>
          </span>
        </label>
        {#if withoutAllowed}
          <label class="flex cursor-pointer items-start gap-3 rounded-lg border px-3.5 py-3 has-checked:border-foreground has-checked:ring-1 has-checked:ring-foreground">
            <input type="radio" name="resubscribe-confirmation" value="none" bind:group={confirmation} class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" />
            <span class="min-w-0">
              <span class="block text-sm font-medium">Ohne Bestätigung</span>
              <span class="block text-sm text-muted-foreground">Gilt sofort, keine Mail. Nur wählen, wenn die Person ausdrücklich wieder Newsletter bekommen will.</span>
            </span>
          </label>
        {/if}
      </fieldset>

      <div aria-live="polite">
        {#if error}
          <Meldung>{error}</Meldung>
        {:else if checkFailed}
          <Ladefehler message={checkFailed} retry={() => again++} />
        {:else if !preview}
          <Laden form="liste" rows={1} text="Wird geprüft …" />
        {:else if preview.eligible === 0}
          <Meldung art="warnung">Keine dieser Adressen lässt sich wieder anmelden.{preview.skipped_text ? ` ${preview.skipped_text}.` : ''}</Meldung>
        {:else if confirmation === 'email'}
          <div class="flex items-start gap-2.5 rounded-lg border bg-muted/40 px-3.5 py-2.5 text-sm">
            <Mail size={16} class="mt-0.5 shrink-0" aria-hidden="true" />
            <p class="m-0 font-medium">Beim Absenden {preview.eligible === 1 ? 'geht 1 Mail' : `gehen ${zahl(preview.eligible)} Mails`} raus. Angemeldet {preview.eligible === 1 ? 'ist die Person' : 'sind die Personen'} erst nach dem Klick auf den Link.</p>
          </div>
        {:else}
          <Meldung art="warnung">
            <strong>Es wird protokolliert:</strong> „Ohne Bestätigung wieder angemeldet von {app.sitzung?.benutzer.name || app.sitzung?.benutzer.email}“, mit Datum.
            {addresses(preview.eligible)} {preview.eligible === 1 ? 'bekommt' : 'bekommen'} sofort wieder den Newsletter. Bitte nur, wenn die Zustimmung vorliegt. Eine frühere Bestätigung bleibt gespeichert, das Abmeldedatum steht danach nur im Protokoll.
          </Meldung>
        {/if}
        {#if preview?.skipped_text && preview.eligible > 0}
          <p class="mt-2 mb-0 text-sm text-muted-foreground">Übersprungen: {preview.skipped_text}</p>
        {/if}
      </div>

      {#if preview?.eligible}
        <label class="flex cursor-pointer items-start gap-2 rounded-xl border p-3 text-sm">
          <Checkbox bind:checked={requested} class="mt-0.5" />
          <span>
            <span class="block font-medium">{count === 1 ? 'Diese Person hat mich gebeten, sie wieder anzumelden.' : 'Diese Personen haben mich gebeten, sie wieder anzumelden.'}</span>
            <span class="mt-1 block text-muted-foreground">Ohne diese Bitte kann schon die Mail unerlaubte Werbung sein. Ihr Häkchen steht mit Name und Datum im Protokoll.</span>
          </span>
        </label>
      {/if}

      </div>
      <div class="-mx-4 shrink-0"><ColumnCue target={scroller} /></div>
      <Dialog.Footer class="shrink-0">
        <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
        <Button type="submit" disabled={running || !preview?.eligible || !requested}>
          {confirmation === 'none' ? 'Ohne Mail wieder anmelden' : preview?.eligible === 1 ? '1 Mail senden' : preview?.eligible ? `${zahl(preview.eligible)} Mails senden` : 'Mails senden'}
        </Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
