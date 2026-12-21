<script lang="ts">
  // One signup mail (card DD603CB1): change, test mail to me, publish, back to default; the welcome mail can be
  // switched off. Readers get a change only after a test mail of exactly that version and "Übernehmen".
  import { onMount } from 'svelte';
  import { Switch } from 'bits-ui';
  import { ArrowLeft, History, Send } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import * as Dialog from '$lib/components/ui/dialog';
  import { adminRequest as request, app, href, zeit } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import Field from '../Feld.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import Alert from '../Meldung.svelte';
  import Columns from '../Spalten.svelte';
  import Preview from '../Vorschau.svelte';
  import type { MailDetail, Template, Version } from '../signupMails';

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
  /** Someone else saved since this page loaded: their sentence, then „Neu laden“ or „Meine Fassung behalten“. */
  let conflict = $state<string | null>(null);
  /** The earlier version to bring back, once asked. */
  let restoring = $state<Version | null>(null);
  /** Earlier versions opened to read. */
  let opened = $state<Record<number, boolean>>({});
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
    const r = await request<MailDetail & { feld?: string; conflict?: boolean }>('POST', path, payload ?? {});
    busy = false;
    if (r.cancelled) return null;
    if (r.status === 200) return r.data;
    if (r.status === 409 && r.data?.conflict) {
      conflict = r.error ?? 'Diese Mail wurde inzwischen geändert.';
      return null;
    }
    if (r.status === 422 && r.data?.feld) fieldErrors = { [r.data.feld]: r.error ?? 'Bitte prüfen.' };
    else notice = { kind: 'fehler', text: r.error ?? 'Das hat nicht geklappt. Bitte noch einmal versuchen.' };
    return null;
  }

  /** Saves the fields; with `keepMine` over a newer change by someone else. */
  async function save(keepMine = false): Promise<boolean> {
    notice = null;
    const m = await act(`signup-mails/${mailKey}`, {
      subject,
      text,
      html: html.trim() ? html : null,
      revision: keepMine ? null : mail?.revision,
    });
    if (m) fill(m);
    if (m && keepMine) notice = { kind: 'ok', text: 'Ihre Fassung ist gespeichert und ersetzt die andere Änderung.' };
    return !!m;
  }

  async function keepMine() {
    conflict = null;
    await save(true);
  }

  async function reload() {
    conflict = null;
    notice = null;
    await load();
  }

  async function restore() {
    const v = restoring;
    if (!v) return;
    notice = null;
    const m = await act(`signup-mails/${mailKey}/restore`, { version: v.id });
    restoring = null;
    if (!m) return;
    fill(m);
    notice = { kind: 'ok', text: `Die Fassung „${v.subject}“ steht jetzt im Editor. Schicken Sie eine Test-Mail; danach können Sie übernehmen.` };
    window.scrollTo({ top: 0, behavior: 'smooth' });
  }

  /** When a version was in use, in words. */
  function versionWhen(v: Version): string {
    if (!v.published_at) return `Nicht übernommene Änderung${v.published_by ? ` von ${v.published_by}` : ''}, ersetzt ${zeit(v.replaced_at)}`;
    return `Übernommen ${zeit(v.published_at)}${v.published_by ? ` von ${v.published_by}` : ''}, ersetzt ${zeit(v.replaced_at)}`;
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
      : 'Pflicht ist der Bestätigungslink: Der Knopf „Bestätigungslink“ unter dem Text setzt ihn an die Stelle, an der Sie schreiben. Unten kommen immer dazu: warum die Mail kommt, Impressum und Datenschutz.',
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
    {#if !mail.sent}
      <Alert art="warnung">
        Die Bestätigungs-Mail ist in den Einstellungen ausgeschaltet. Neue Anmeldungen gelten sofort, {mail.kind === 'welcome' ? 'und auch diese Willkommens-Mail' : 'diese Mail'} geht gerade nicht raus.
        {#if app.darf('einstellungen.lesen')}<a class="underline underline-offset-2" href={href('/einstellungen')}>Zu den Einstellungen</a>{/if}
      </Alert>
    {/if}
    {#if mail.missing_legal.length > 0}
      <Alert art="warnung">
        Im Fuß der Mail fehlt der Link zu{mail.missing_legal.length > 1 ? ' Impressum und Datenschutzerklärung' : mail.missing_legal[0] === 'Impressum' ? 'm Impressum' : 'r Datenschutzerklärung'}, weil in den Einstellungen keiner eingetragen ist.
        {#if app.darf('einstellungen.lesen')}<a class="underline underline-offset-2" href={href('/einstellungen')}>Zu den Einstellungen</a>{/if}
      </Alert>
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
          <Button type="button" class="disabled:bg-muted disabled:text-muted-foreground disabled:opacity-100" disabled={busy || !canPublish} onclick={publish} aria-describedby="publish-hint">Übernehmen</Button>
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

      <section class="flex flex-col gap-3 rounded-xl border p-5" aria-labelledby="versions-title">
        <h2 id="versions-title" class="m-0 flex items-center gap-2 text-base"><History size={16} aria-hidden="true" />Frühere Fassungen</h2>
        {#if mail!.versions.length === 0}
          <p class="m-0 text-sm text-muted-foreground">Noch keine. Sobald Sie eine Änderung übernehmen oder auf Standard zurücksetzen, steht die vorige Fassung hier und lässt sich zurückholen.</p>
        {:else}
          <p class="m-0 text-sm text-muted-foreground">Zurückholen setzt eine Fassung wieder in den Editor. Leser bekommen sie erst nach Test-Mail und Übernehmen.</p>
          <ul class="m-0 flex list-none flex-col gap-2 p-0">
            {#each mail!.versions as v (v.id)}
              <li class="flex flex-col gap-2 rounded-lg border p-3">
                <div class="flex flex-col gap-0.5">
                  <span class="text-sm font-medium break-words">{v.subject}</span>
                  <span class="text-xs text-muted-foreground">{versionWhen(v)}</span>
                </div>
                {#if opened[v.id]}
                  <pre class="m-0 max-h-60 overflow-auto rounded-md bg-muted p-2 text-xs whitespace-pre-wrap" aria-label="Text der Fassung">{v.text}</pre>
                {/if}
                <div class="flex flex-wrap gap-2">
                  <Button type="button" variant="outline" aria-expanded={!!opened[v.id]} onclick={() => (opened = { ...opened, [v.id]: !opened[v.id] })}>{opened[v.id] ? 'Text ausblenden' : 'Text ansehen'}</Button>
                  <Button type="button" variant="outline" disabled={busy} onclick={() => (restoring = v)}>Zurückholen</Button>
                </div>
              </li>
            {/each}
          </ul>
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
        <Dialog.Description>Neue Anmeldungen bekommen ab sofort wieder den Standardtext. Ihr eigener Text und eine nicht übernommene Änderung bleiben unter „Frühere Fassungen“; dort holen Sie sie zurück.</Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (resetOpen = false)}>Abbrechen</Button>
        <Button type="button" variant="destructive" disabled={busy} onclick={reset}>Zurück auf Standard</Button>
      </Dialog.Footer>
    </Dialog.Content>
  </Dialog.Root>

  <Dialog.Root open={restoring !== null} onOpenChange={(o) => { if (!o) restoring = null; }}>
    <Dialog.Content>
      <Dialog.Header>
        <Dialog.Title>Fassung zurückholen?</Dialog.Title>
        <Dialog.Description>
          „{restoring?.subject}“ kommt als Änderung in den Editor. Leser bekommen sie erst nach Test-Mail und Übernehmen.{mail.state === 'draft' ? ' Ihre offene Änderung bleibt unter „Frühere Fassungen“.' : ''}{dirty ? ' Nicht gespeicherte Eingaben gehen verloren.' : ''}
        </Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (restoring = null)}>Abbrechen</Button>
        <Button type="button" disabled={busy} onclick={restore}>Zurückholen</Button>
      </Dialog.Footer>
    </Dialog.Content>
  </Dialog.Root>

  <Dialog.Root open={conflict !== null} onOpenChange={(o) => { if (!o) conflict = null; }}>
    <Dialog.Content>
      <Dialog.Header>
        <Dialog.Title>Inzwischen geändert</Dialog.Title>
        <Dialog.Description>{conflict}</Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button type="button" variant="outline" disabled={busy} onclick={reload}>Neu laden</Button>
        <Button type="button" disabled={busy} onclick={keepMine}>Meine Fassung behalten</Button>
      </Dialog.Footer>
    </Dialog.Content>
  </Dialog.Root>
{/if}
