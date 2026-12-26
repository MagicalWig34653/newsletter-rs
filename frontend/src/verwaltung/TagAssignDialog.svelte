<script lang="ts" module>
  export type Skipped = Record<string, number>;
  export type Outcome = { name: string; matched: number; eligible: number; assigned: number; queued: number; skipped: Skipped; skipped_text: string };
  export type Confirmation = 'email' | 'none';
</script>

<script lang="ts">
  // „Tag setzen“ for one or several addresses: with a confirmation mail or without. What happens is said before
  // sending.
  import { Mail } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, href, zahl } from './api.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';

  type Target = { newsletter: boolean; tag_id?: number; name: string };
  let {
    open = $bindable(false),
    contacts,
    filter = undefined,
    count,
    email = undefined,
    done,
  }: {
    open?: boolean;
    contacts: number[];
    /** All hits of this filter instead of single addresses. */
    filter?: Record<string, unknown>;
    count: number;
    email?: string;
    done: (o: Outcome, confirmation: Confirmation) => void;
  } = $props();

  let targets = $state<Target[] | null>(null);
  let targetsError = $state<string | null>(null);
  let chosen = $state('');
  let confirmation = $state<Confirmation>('email');
  let preview = $state<Outcome | null>(null);
  let error = $state<string | null>(null);
  let running = $state(false);

  const key = (t: Target) => (t.newsletter ? 'newsletter' : String(t.tag_id));
  const target = $derived(targets?.find((t) => key(t) === chosen));
  // Only the newsletter is confirmed by mail; a tag applies at once.
  const mode = $derived<Confirmation>(target?.newsletter ? confirmation : 'none');
  const body = $derived(
    target && { target: target.newsletter ? { newsletter: true } : { tag_id: target.tag_id }, confirmation: mode, contacts, ...(filter ? { filter } : {}) },
  );
  const addresses = (n: number) => `${zahl(n)} ${n === 1 ? 'Adresse' : 'Adressen'}`;

  async function loadTargets() {
    targets = null;
    targetsError = null;
    const r = await anfrage<Target[]>('GET', 'tag-assignments/targets');
    if (r.status !== 200) {
      targetsError = r.fehler;
      return;
    }
    targets = r.daten;
    chosen = targets.length ? key(targets[0]) : '';
  }

  $effect(() => {
    if (!open) return;
    confirmation = 'email';
    error = null;
    preview = null;
    void loadTargets();
  });

  let latest = 0;
  async function loadPreview(payload: unknown) {
    const mine = ++latest;
    preview = null;
    error = null;
    const r = await anfrage<Outcome>('POST', 'tag-assignments/preview', payload);
    if (mine !== latest) return;
    if (r.status === 200) preview = r.daten;
    else error = r.fehler;
  }
  $effect(() => {
    if (open && body) void loadPreview(body);
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!body || !preview?.eligible) return;
    running = true;
    error = null;
    // The number of mails is in the dialog, the button is the confirmation.
    const r = await anfrage<Outcome>('POST', 'tag-assignments', body, false, mode === 'email');
    running = false;
    if (r.abgebrochen) return;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    open = false;
    done(r.daten, mode);
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg">
    <form onsubmit={submit} novalidate class="grid gap-4">
      <Dialog.Header>
        <Dialog.Title class="[overflow-wrap:anywhere]">Tag setzen für {email ?? addresses(count)}</Dialog.Title>
      </Dialog.Header>

      {#if targetsError}
        <Ladefehler text={targetsError} erneut={loadTargets} />
      {:else if !targets}
        <Laden form="formular" karten={0} text="Tags werden geladen …" />
      {:else if targets.length === 0}
        <Meldung art="info">Es gibt noch keinen Tag. <a class="underline" href={href('/tags')}>Legen Sie zuerst einen an.</a></Meldung>
      {:else}
        <div>
          <label for="assign-tag" class="mb-1.5 block text-sm font-medium">Tag</label>
          <select id="assign-tag" class="feld-auswahl h-10 w-full rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={chosen}>
            {#each targets as t (key(t))}<option value={key(t)}>{t.newsletter && t.name !== 'Newsletter' ? `${t.name} (Newsletter)` : t.name}</option>{/each}
          </select>
        </div>

        {#if target?.newsletter}
        <fieldset class="m-0 grid gap-2 border-0 p-0">
          <legend class="mb-2 p-0 text-sm font-medium">Soll die Person vorher zustimmen?</legend>
          {#each [{ value: 'email', title: 'Mit Bestätigungs-Mail', help: `Jede Person bekommt eine Mail und erhält „${target?.name}“ erst, wenn sie auf den Link klickt.` }, { value: 'none', title: 'Ohne Bestätigung', help: 'Gilt sofort, keine Mail. Nur wählen, wenn die Zustimmung schon vorliegt.' }] as option (option.value)}
            <label class="flex cursor-pointer items-start gap-3 rounded-lg border px-3.5 py-3 has-checked:border-foreground has-checked:ring-1 has-checked:ring-foreground">
              <input type="radio" name="confirmation" value={option.value} bind:group={confirmation} class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" />
              <span class="min-w-0">
                <span class="block text-sm font-medium">{option.title}</span>
                <span class="block text-sm text-muted-foreground">{option.help}</span>
              </span>
            </label>
          {/each}
        </fieldset>
        {/if}

        <div aria-live="polite">
          {#if error}
            <Meldung>{error}</Meldung>
          {:else if !preview}
            <Laden form="liste" rows={1} text="Wird geprüft …" />
          {:else if preview.eligible === 0}
            <Meldung art="warnung">Für keine der Adressen lässt sich „{preview.name}“ so setzen.</Meldung>
          {:else if mode === 'email'}
            <div class="flex items-start gap-2.5 rounded-lg border bg-muted/40 px-3.5 py-2.5 text-sm">
              <Mail size={16} class="mt-0.5 shrink-0" aria-hidden="true" />
              <p class="m-0 font-medium">Beim Speichern {preview.eligible === 1 ? 'geht 1 Mail' : `gehen ${zahl(preview.eligible)} Mails`} raus.</p>
            </div>
          {:else if !target?.newsletter}
            <Meldung art="info">
              {addresses(preview.eligible)} {preview.eligible === 1 ? 'erhält' : 'erhalten'} „{preview.name}“ sofort. Es geht keine Mail raus, ein Tag braucht keine Bestätigung.
              Die Zuordnung steht im Protokoll, mit Ihrem Namen, Datum, Adresse und Tag.
            </Meldung>
          {:else}
            <Meldung art="warnung">
              <strong>Es wird protokolliert:</strong> „Ohne Bestätigung zugeordnet von {app.sitzung?.benutzer.name || app.sitzung?.benutzer.email}“, mit Datum, Adresse und Tag.
              {addresses(preview.eligible)} {preview.eligible === 1 ? 'erhält' : 'erhalten'} „{preview.name}“ sofort.
            </Meldung>
          {/if}
          {#if preview?.skipped_text}
            <p class="mt-2 mb-0 text-sm text-muted-foreground">Übersprungen: {preview.skipped_text}</p>
          {/if}
        </div>
      {/if}

      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
        <Button type="submit" disabled={running || !preview?.eligible}>
          {mode === 'none' ? (target?.newsletter ? 'Ohne Mail zuordnen' : 'Tag setzen') : preview?.eligible === 1 ? '1 Mail senden' : preview?.eligible ? `${zahl(preview.eligible)} Mails senden` : 'Mails senden'}
        </Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
