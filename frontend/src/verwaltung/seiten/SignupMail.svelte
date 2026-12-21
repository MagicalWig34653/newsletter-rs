<script lang="ts">
  // One signup mail (card DD603CB1): change, test mail to me, publish, back to default; the welcome mail can be
  // switched off. Readers get a change only after a test mail of exactly that version and "Übernehmen".
  import { onMount } from 'svelte';
  import { Switch } from 'bits-ui';
  import { ArrowLeft, Send } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import * as Dialog from '$lib/components/ui/dialog';
  import { adminRequest as request, href, zeit } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import Field from '../Feld.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import Alert from '../Meldung.svelte';
  import Columns from '../Spalten.svelte';
  import Preview from '../Vorschau.svelte';
  import type { MailDetail, Template } from '../signupMails';

  let { mailKey }: { mailKey: string } = $props();

  let mail = $state<MailDetail | null>(null);
  let loadError = $state<string | null>(null);
  let missing = $state(false);
  let subject = $state('');
  let text = $state('');
  let html = $state('');
  let htmlOpen = $state(false);
  let fieldErrors = $state<Record<string, string>>({});
  let notice = $state<{ kind: 'ok' | 'fehler'; text: string } | null>(null);
  let busy = $state(false);
  let resetOpen = $state(false);
  let textArea = $state<HTMLTextAreaElement | null>(null);

  /** The version the fields start from: the open change, otherwise what readers get now. */
  const base = $derived<Template | null>(mail ? (mail.draft ?? mail.current) : null);
  const dirty = $derived(!!base && (subject !== base.subject || text !== base.text || html.trim() !== (base.html ?? '').trim()));
  const canPublish = $derived(!!mail && mail.state === 'draft' && mail.draft_tested && !dirty);

  function fill(m: MailDetail) {
    mail = m;
    const t = m.draft ?? m.current;
    subject = t.subject;
    text = t.text;
    html = t.html ?? '';
    htmlOpen = htmlOpen || !!t.html;
    fieldErrors = {};
  }

  async function load() {
    loadError = null;
    const r = await request<MailDetail>('GET', `signup-mails/${mailKey}`);
    if (r.status === 200) fill(r.data);
    else if (r.status === 404) missing = true;
    else loadError = r.error ?? 'Die Mail konnte nicht geladen werden.';
  }
  onMount(load);

  /** Sends an action; on success the answer is the mail's new state. */
  async function act(path: string, payload?: unknown): Promise<MailDetail | null> {
    busy = true;
    fieldErrors = {};
    const r = await request<MailDetail & { feld?: string }>('POST', path, payload ?? {});
    busy = false;
    if (r.cancelled) return null;
    if (r.status === 200) return r.data;
    if (r.status === 422 && r.data?.feld) fieldErrors = { [r.data.feld]: r.error ?? 'Bitte prüfen.' };
    else notice = { kind: 'fehler', text: r.error ?? 'Das hat nicht geklappt. Bitte noch einmal versuchen.' };
    return null;
  }

  async function save(): Promise<boolean> {
    notice = null;
    const m = await act(`signup-mails/${mailKey}`, { subject, text, html: html.trim() ? html : null });
    if (m) fill(m);
    return !!m;
  }

  async function onSubmit(e: SubmitEvent) {
    e.preventDefault();
    await save();
  }

  async function sendTest() {
    if (dirty && !(await save())) return;
    notice = null;
    const m = await act(`signup-mails/${mailKey}/test`);
    if (!m) return;
    const to = (m as MailDetail & { sent_to?: string }).sent_to;
    fill(m);
    notice = { kind: 'ok', text: `Test-Mail an ${to} geschickt. Ihre Links melden niemanden an.` };
  }

  async function publish() {
    notice = null;
    const m = await act(`signup-mails/${mailKey}/publish`);
    if (m) fill(m);
  }

  async function reset() {
    notice = null;
    const m = await act(`signup-mails/${mailKey}/reset`);
    resetOpen = false;
    if (m) fill(m);
  }

  async function setEnabled(on: boolean) {
    notice = null;
    const m = await act(`signup-mails/${mailKey}/enabled`, { enabled: on });
    if (m && mail) mail = { ...mail, enabled: m.enabled };
  }

  /** Puts a placeholder where the cursor stands in the text (or at the end). */
  function insert(code: string) {
    const el = textArea;
    const at = el && document.activeElement === el ? el.selectionStart : (el?.selectionStart ?? text.length);
    text = text.slice(0, at) + code + text.slice(at);
    requestAnimationFrame(() => {
      el?.focus();
      el?.setSelectionRange(at + code.length, at + code.length);
    });
  }

  const intro = $derived(
    mail?.kind === 'welcome'
      ? 'Geht raus, sobald jemand den Link in der Bestätigungs-Mail geklickt hat.'
      : 'Geht gleich nach dem Eintragen raus; erst der Klick darin meldet an.',
  );
  const textHint = $derived(
    mail?.kind === 'welcome'
      ? 'Unten kommen immer dazu: warum die Mail kommt, der Abmeldelink, Impressum und Datenschutz.'
      : 'Pflicht ist {{confirm_link}} an der Stelle, an der der Link stehen soll. Unten kommen immer dazu: warum die Mail kommt, Impressum und Datenschutz.',
  );
</script>

<a class="mb-3 inline-flex items-center gap-1 text-sm" href={href('/anmelde-mails')}><ArrowLeft size={16} aria-hidden="true" />Alle Anmelde-Mails</a>

{#if missing}
  <PageHeader title="Anmelde-Mails" description="" />
  <LoadError text="Diese Mail gibt es nicht. Vielleicht wurde der Newsletter entfernt." endgueltig />
{:else if loadError}
  <PageHeader title="Anmelde-Mails" description="" />
  <LoadError text={loadError} erneut={load} />
{:else if !mail}
  <PageHeader title="Anmelde-Mails" description="" />
  <Loading form="formular" text="Mail wird geladen …" />
{:else}
  <PageHeader title={mail.label} description={mail.name !== 'Newsletter' ? `„${mail.name}“: ${intro}` : intro} />

  <div class="mb-4 flex flex-col gap-3" aria-live="polite">
    {#if mail.state === 'draft' && !mail.draft_tested}
      <Alert art="warnung">Ihre Änderung ist gespeichert. Leser bekommen noch die bisherige Fassung. Schicken Sie eine Test-Mail; danach können Sie übernehmen.</Alert>
    {:else if mail.state === 'draft'}
      <Alert art="info">Die Test-Mail mit diesem Stand ist raus. Passt alles, übernehmen Sie die Änderung. Leser bekommen noch die bisherige Fassung.</Alert>
    {:else if mail.state === 'own'}
      <Alert art="info">Neue Anmeldungen bekommen Ihren eigenen Text{mail.published_at ? ` (übernommen ${zeit(mail.published_at)}${mail.published_by ? ` von ${mail.published_by}` : ''})` : ''}.</Alert>
    {:else}
      <Alert art="info">Neue Anmeldungen bekommen den Standardtext. Ändern Sie ihn hier, wenn Sie möchten.</Alert>
    {/if}
    {#if notice}<Alert art={notice.kind}>{notice.text}</Alert>{/if}
  </div>

  <Columns linksTitel="Schreiben">
    {#snippet links()}
      {#if mail!.kind === 'welcome'}
        <section class="flex flex-col gap-1.5 rounded-xl border p-5">
          <div class="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-1">
            <span id="welcome-switch-title" class="text-sm font-medium">Willkommens-Mail senden</span>
            <span class="flex items-center gap-2">
              <Switch.Root
                id="welcome-switch"
                checked={mail!.enabled}
                disabled={busy}
                onCheckedChange={(on) => void setEnabled(on)}
                aria-labelledby="welcome-switch-title"
                aria-describedby="welcome-switch-hint"
                class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none data-[state=checked]:bg-primary"
              >
                <Switch.Thumb class="pointer-events-none block size-5 translate-x-1 rounded-full bg-background transition-transform data-[state=checked]:translate-x-6" />
              </Switch.Root>
              <span class="w-8 text-sm" aria-hidden="true">{mail!.enabled ? 'An' : 'Aus'}</span>
            </span>
          </div>
          <p id="welcome-switch-hint" class="m-0 text-xs text-muted-foreground">
            {mail!.enabled
              ? 'Wer die Anmeldung bestätigt, bekommt diese Mail. Gilt sofort.'
              : 'Ausgeschaltet: Nach der Bestätigung geht keine Willkommens-Mail raus. Der Text bleibt für später erhalten.'}
          </p>
        </section>
      {/if}

      <form class="flex flex-col gap-4 rounded-xl border p-5" onsubmit={onSubmit} novalidate>
        <h2 class="m-0 text-base">Inhalt</h2>
        <Field id="signup-subject" titel="Betreff" fehler={fieldErrors.subject}>
          <Input id="signup-subject" bind:value={subject} maxlength={200} aria-invalid={fieldErrors.subject ? 'true' : undefined} aria-describedby={fieldErrors.subject ? 'signup-subject-fehler' : undefined} />
        </Field>
        <Field id="signup-text" titel="Text" hinweis={textHint} fehler={fieldErrors.text}>
          <Textarea id="signup-text" rows={12} bind:ref={textArea} bind:value={text} aria-invalid={fieldErrors.text ? 'true' : undefined} aria-describedby="signup-text-hinweis{fieldErrors.text ? ' signup-text-fehler' : ''}" />
        </Field>
        <div class="flex flex-col gap-2">
          <span id="placeholders-title" class="text-sm font-medium">Platzhalter</span>
          <p class="m-0 text-xs text-muted-foreground">Ein Klick setzt ihn an die Stelle im Text, an der Sie gerade schreiben. In der Mail steht dann der echte Wert.</p>
          <ul class="m-0 flex list-none flex-wrap gap-2 p-0" aria-labelledby="placeholders-title">
            {#each mail!.placeholders as ph (ph.code)}
              <li>
                <button type="button" class="inline-flex min-h-9 flex-wrap items-center gap-x-2 rounded-md border px-2.5 py-1 text-left text-sm hover:bg-muted" onclick={() => insert(ph.code)}>
                  <span>{ph.label}</span>
                  <code class="text-xs text-muted-foreground">{ph.code}</code>
                  {#if ph.required}<span class="text-xs font-medium">Pflicht</span>{/if}
                </button>
              </li>
            {/each}
          </ul>
        </div>
        <details class="rounded-lg border px-3 py-2" bind:open={htmlOpen}>
          <summary class="cursor-pointer text-sm font-medium">HTML-Fassung (freiwillig)</summary>
          <div class="mt-3">
            <Field id="signup-html" titel="HTML" hinweis={mail!.kind === 'confirm' ? 'Leer lassen, dann geht nur der Text hinaus. Mit HTML muss der Link darin stehen, etwa <a href="{{confirm_link}}">Anmeldung bestätigen</a>.' : 'Leer lassen, dann geht nur der Text hinaus.'} fehler={fieldErrors.html}>
              <Textarea id="signup-html" rows={8} class="font-mono text-xs" bind:value={html} aria-invalid={fieldErrors.html ? 'true' : undefined} aria-describedby="signup-html-hinweis{fieldErrors.html ? ' signup-html-fehler' : ''}" />
            </Field>
          </div>
        </details>
        <div class="flex flex-wrap items-center gap-2">
          <Button type="submit" variant="outline" disabled={busy || !dirty}>Speichern</Button>
          {#if dirty}<span class="text-sm text-muted-foreground">Nicht gespeicherte Änderungen</span>{/if}
        </div>
      </form>

      <section class="flex flex-col gap-3 rounded-xl border p-5" aria-labelledby="steps-title">
        <h2 id="steps-title" class="m-0 text-base">Prüfen und übernehmen</h2>
        <p class="m-0 text-sm text-muted-foreground">Die Test-Mail geht an Ihre Adresse und zeigt genau diesen Stand. Erst danach lässt er sich übernehmen.</p>
        <div class="flex flex-wrap gap-2">
          <Button type="button" variant="outline" disabled={busy || (mail!.state !== 'draft' && !dirty)} onclick={sendTest}><Send size={16} aria-hidden="true" />Test-Mail an mich</Button>
          <Button type="button" disabled={busy || !canPublish} onclick={publish} aria-describedby="publish-hint">Übernehmen</Button>
        </div>
        <p id="publish-hint" class="m-0 text-xs text-muted-foreground">
          {#if canPublish}Neue Anmeldungen bekommen ab dann diesen Text.
          {:else if mail!.state === 'draft' || dirty}Übernehmen geht erst nach einer Test-Mail mit diesem Stand.
          {:else}Ändern Sie zuerst Betreff oder Text.{/if}
        </p>
        {#if mail!.state !== 'default'}
          <div><Button type="button" variant="ghost" class="px-0 underline underline-offset-2" disabled={busy} onclick={() => (resetOpen = true)}>Zurück auf Standard</Button></div>
        {/if}
      </section>
    {/snippet}
    {#snippet rechts()}
      <Preview
        pfad="signup-mails/{mailKey}/preview"
        betreff={subject}
        {text}
        {html}
        ohneHtml="Zu dieser Mail gibt es keine HTML-Fassung."
        fussnote="Mailprogramme stellen manches anders dar. Die Links führen in Vorschau und Test-Mail auf eine Hinweisseite; angemeldet wird dabei niemand."
      />
    {/snippet}
  </Columns>

  <Dialog.Root bind:open={resetOpen}>
    <Dialog.Content>
      <Dialog.Header>
        <Dialog.Title>Zurück auf Standard?</Dialog.Title>
        <Dialog.Description>Ihr eigener Text fällt weg, eine nicht übernommene Änderung ebenso. Neue Anmeldungen bekommen ab sofort wieder den Standardtext.</Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (resetOpen = false)}>Abbrechen</Button>
        <Button type="button" variant="destructive" disabled={busy} onclick={reset}>Zurück auf Standard</Button>
      </Dialog.Footer>
    </Dialog.Content>
  </Dialog.Root>
{/if}
