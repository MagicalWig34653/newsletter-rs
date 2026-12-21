<script lang="ts">
  // One mail or page to readers (cards DD603CB1, 336C5489) in the one mail editor of the program: change, then test
  // mail (pages: the preview next to it) and "Übernehmen"; back to default; the welcome mail can be switched off.
  // Readers get a change only after "Übernehmen". Pages have no HTML: they run on the newsletter's address.
  import { onMount } from 'svelte';
  import { Switch } from 'bits-ui';
  import { ArrowLeft, Copy, Send } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { adminRequest as request, href, zeit } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import Field from '../Feld.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import Alert from '../Meldung.svelte';
  import Preview from '../Vorschau.svelte';
  import PagePreview from '../PagePreview.svelte';
  import MailEditor from '../mail-editor/MailEditor.svelte';
  import TextVersion from '../mail-editor/TextVersion.svelte';
  import type { Block } from '../mail-editor/blocks';
  import type { MailDetail, Template } from '../signupMails';

  let { mailKey }: { mailKey: string } = $props();

  let mail = $state<MailDetail | null>(null);
  let loadError = $state<string | null>(null);
  let missing = $state(false);
  let subject = $state('');
  let text = $state('');
  let html = $state('');
  let blocks = $state<Block[] | null>(null);
  let textManual = $state(true);
  let fieldErrors = $state<Record<string, string>>({});
  let notice = $state<{ kind: 'ok' | 'fehler'; text: string } | null>(null);
  let busy = $state(false);
  let resetOpen = $state(false);
  // A new editor for each loaded version: the editor keeps its own undo history and mode.
  let version = $state(0);

  const isPage = $derived(!!mail?.is_page);
  /** The version the fields start from: the open change, otherwise what readers get now. */
  const base = $derived<Template | null>(mail ? (mail.draft ?? mail.current) : null);
  const sameBlocks = (a: Block[] | null, b: Block[] | null) => JSON.stringify(a) === JSON.stringify(b);
  const dirty = $derived(
    !!base &&
      (subject !== base.subject ||
        !sameBlocks(blocks, base.blocks) ||
        (!isPage && text !== base.text) ||
        (!isPage && !blocks && html.trim() !== (base.html ?? '').trim())),
  );
  /** Required placeholders that are missing (the confirmation or unsubscribe link): they block test and publish. */
  const missingRequired = $derived(
    (mail?.placeholders ?? []).filter((p) => p.required && (!text.includes(p.code) || (!!html.trim() && !html.includes(p.code)))),
  );
  const locked = $derived(missingRequired.length > 0);
  const canPublish = $derived(
    !!mail && !locked && (isPage ? mail.state === 'draft' || dirty : mail.state === 'draft' && mail.draft_tested && !dirty),
  );

  function fill(m: MailDetail) {
    mail = m;
    const t = m.draft ?? m.current;
    subject = t.subject;
    text = t.text;
    html = t.html ?? '';
    blocks = t.blocks ? structuredClone(t.blocks) : null;
    textManual = (m as MailDetail & { text_manual?: boolean }).text_manual ?? true;
    fieldErrors = {};
    version++;
  }

  async function load() {
    loadError = null;
    const r = await request<MailDetail>('GET', `signup-mails/${mailKey}`);
    if (r.status === 200) fill(r.data);
    else if (r.status === 404) missing = true;
    else loadError = r.error ?? 'Die Mail konnte nicht geladen werden.';
  }
  onMount(load);

  // From 1280 px the preview stands next to the editor; below, the editor's own "Vorschau" switch shows it (once).
  let wide = $state(false);
  onMount(() => {
    const mq = window.matchMedia('(min-width: 1280px)');
    wide = mq.matches;
    const on = (e: MediaQueryListEvent) => (wide = e.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  });

  /** Sends an action; on success the answer is the new state. */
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
    const m = await act(`signup-mails/${mailKey}`, {
      subject,
      text: isPage ? '' : text,
      html: isPage || blocks || !html.trim() ? null : html,
      blocks,
      text_manual: textManual,
    });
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
    if (dirty && !(await save())) return;
    notice = null;
    // A page: the preview next to the editor is the step before "Übernehmen".
    if (isPage && !(await act(`signup-mails/${mailKey}/test`))) return;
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

  async function copy(code: string) {
    await navigator.clipboard?.writeText(code).catch(() => {});
    notice = { kind: 'ok', text: `${code} kopiert. Fügen Sie ihn in einen Text oder als Link eines Knopfs ein.` };
  }

  const intro = $derived.by(() => {
    switch (mail?.kind) {
      case 'welcome':
        return 'Geht raus, sobald jemand den Link in der Bestätigungs-Mail geklickt hat.';
      case 'unsubscribe_link':
        return 'Geht raus, wenn jemand auf der Abmeldeseite einen neuen Abmelde-Link anfordert.';
      case 'page_pending':
        return 'Sehen Leser direkt nach dem Eintragen: Sie sollen den Link in der Mail klicken.';
      case 'page_confirmed':
        return 'Sehen Leser nach dem Klick auf den Bestätigungslink.';
      case 'page_unsubscribed':
        return 'Sehen Leser, nachdem sie sich abgemeldet haben.';
      case 'page_link_expired':
        return 'Sehen Leser, wenn ihr Bestätigungslink abgelaufen oder schon benutzt ist.';
      default:
        return 'Geht gleich nach dem Eintragen raus; erst der Klick darin meldet an.';
    }
  });
  const footerNote = $derived.by(() => {
    if (isPage) return 'Rahmen mit Absender und Farben sowie die Links zu Impressum und Datenschutz setzt das Programm selbst.';
    if (mail?.kind === 'welcome') return 'Unten kommen immer dazu: warum die Mail kommt, der Abmeldelink, Impressum und Datenschutz.';
    return 'Unten kommen immer dazu: warum die Mail kommt, Impressum und Datenschutz.';
  });
  const audience = $derived(isPage ? 'Leser sehen' : mail?.kind === 'unsubscribe_link' ? 'Neue Anfragen bekommen' : 'Neue Anmeldungen bekommen');
</script>

<a class="mb-3 inline-flex items-center gap-1 text-sm" href={href('/mails-an-leser')}><ArrowLeft size={16} aria-hidden="true" />Alle Mails und Seiten</a>

{#if missing}
  <PageHeader title="Mails an Leser" description="" />
  <LoadError text="Diese Mail gibt es nicht. Vielleicht wurde der Newsletter entfernt." endgueltig />
{:else if loadError}
  <PageHeader title="Mails an Leser" description="" />
  <LoadError text={loadError} erneut={load} />
{:else if !mail}
  <PageHeader title="Mails an Leser" description="" />
  <Loading form="formular" text="Wird geladen …" />
{:else}
  <PageHeader title={isPage ? `Seite „${mail.label}“` : mail.label} description={mail.name !== 'Newsletter' ? `„${mail.name}“: ${intro}` : intro} />

  <div class="mb-4 flex flex-col gap-3" aria-live="polite">
    {#if mail.state === 'draft' && isPage}
      <Alert art="warnung">Ihre Änderung ist gespeichert. Leser sehen noch die bisherige Fassung. Prüfen Sie die Vorschau; danach übernehmen Sie.</Alert>
    {:else if mail.state === 'draft' && !mail.draft_tested}
      <Alert art="warnung">Ihre Änderung ist gespeichert. Leser bekommen noch die bisherige Fassung. Schicken Sie eine Test-Mail; danach können Sie übernehmen.</Alert>
    {:else if mail.state === 'draft'}
      <Alert art="info">Die Test-Mail mit diesem Stand ist raus. Passt alles, übernehmen Sie die Änderung. Leser bekommen noch die bisherige Fassung.</Alert>
    {:else if mail.state === 'own'}
      <Alert art="info">{audience} Ihren eigenen Text{mail.published_at ? ` (übernommen ${zeit(mail.published_at)}${mail.published_by ? ` von ${mail.published_by}` : ''})` : ''}.</Alert>
    {:else}
      <Alert art="info">{audience} den Standardtext. Ändern Sie ihn hier, wenn Sie möchten.</Alert>
    {/if}
    {#if locked}
      <Alert art="warnung">
        {#each missingRequired as p (p.code)}Der {p.label} fehlt ({p.code}). Ohne ihn {p.code === '{{unsubscribe_link}}' ? 'kann sich niemand abmelden' : 'kann niemand bestätigen'}.{/each}
        Test-Mail und Übernehmen gehen erst, wenn er wieder drin ist, etwa als Link eines Knopfs.
      </Alert>
    {/if}
    {#if notice}<Alert art={notice.kind}>{notice.text}</Alert>{/if}
  </div>

  {#snippet editorPreview()}
    {#if isPage}
      <PagePreview pfad="signup-mails/{mailKey}/preview" title={subject} {blocks} />
    {:else}
      <Preview pfad="signup-mails/{mailKey}/preview" betreff={subject} {text} {html} ohneHtml="Zu dieser Mail gibt es keine HTML-Fassung." fussnote="Mailprogramme stellen manches anders dar. Die Links führen in Vorschau und Test-Mail auf eine Hinweisseite; angemeldet wird dabei niemand." />
    {/if}
  {/snippet}
  <div class="grid gap-6 xl:grid-cols-[minmax(0,1fr)_20rem] xl:items-start">
    <div class="flex min-w-0 flex-col gap-6">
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
        <Field id="signup-subject" titel={isPage ? 'Überschrift' : 'Betreff'} fehler={fieldErrors.subject}>
          <Input id="signup-subject" bind:value={subject} maxlength={200} aria-invalid={fieldErrors.subject ? 'true' : undefined} aria-describedby={fieldErrors.subject ? 'signup-subject-fehler' : undefined} />
        </Field>
        {#key version}
          <MailEditor bind:blocks bind:html bind:text bind:textManual preview={editorPreview} {footerNote} allowHtml={!isPage} target={isPage ? 'page' : 'mail'}
            htmlError={fieldErrors.html ?? null} emptyNote={!isPage && !blocks && !html.trim() && text.trim() ? 'Diese Mail geht bisher als reiner Text hinaus (unter „Textfassung“). Mit Bausteinen oder HTML bekommt sie eine Gestaltung.' : null} />
        {/key}
        {#if fieldErrors.blocks}<Alert>{fieldErrors.blocks}</Alert>{/if}
        {#if !isPage}
          <TextVersion bind:text bind:textManual auto={!!blocks} error={fieldErrors.text ?? null} />
        {/if}
        <div class="flex flex-col gap-2">
          <span id="placeholders-title" class="text-sm font-medium">Platzhalter</span>
          <p class="m-0 text-xs text-muted-foreground">Ein Klick kopiert ihn; dann in einen Text oder als Link eines Knopfs einfügen. Leser sehen den echten Wert.</p>
          <ul class="m-0 flex list-none flex-wrap gap-2 p-0" aria-labelledby="placeholders-title">
            {#each mail!.placeholders as ph (ph.code)}
              <li>
                <button type="button" class="inline-flex min-h-9 flex-wrap items-center gap-x-2 rounded-md border px-2.5 py-1 text-left text-sm hover:bg-muted" onclick={() => void copy(ph.code)}>
                  <span>{ph.label}</span>
                  <code class="text-xs text-muted-foreground">{ph.code}</code>
                  {#if ph.required}<span class="text-xs font-medium">Pflicht</span>{/if}
                  <Copy size={14} aria-hidden="true" class="text-muted-foreground" />
                </button>
              </li>
            {/each}
          </ul>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <Button type="submit" variant="outline" disabled={busy || !dirty}>Speichern</Button>
          {#if dirty}<span class="text-sm text-muted-foreground">Nicht gespeicherte Änderungen</span>{/if}
        </div>
      </form>

      {#if wide}{@render editorPreview()}{/if}
    </div>
    <div class="flex min-w-0 flex-col gap-6 xl:sticky xl:top-[76px]">
      <section class="flex flex-col gap-3 rounded-xl border p-5" aria-labelledby="steps-title">
        <h2 id="steps-title" class="m-0 text-base">Prüfen und übernehmen</h2>
        {#if isPage}
          <p class="m-0 text-sm text-muted-foreground">Die Vorschau zeigt die Seite so, wie Leser sie im Browser sehen. Passt alles, übernehmen Sie.</p>
        {:else}
          <p class="m-0 text-sm text-muted-foreground">Die Test-Mail geht an Ihre Adresse und zeigt genau diesen Stand. Erst danach lässt er sich übernehmen.</p>
        {/if}
        <div class="flex flex-wrap gap-2">
          {#if !isPage}
            <Button type="button" variant="outline" disabled={busy || locked || (mail!.state !== 'draft' && !dirty)} onclick={sendTest}><Send size={16} aria-hidden="true" />Test-Mail an mich</Button>
          {/if}
          <Button type="button" disabled={busy || !canPublish} onclick={publish} aria-describedby="publish-hint">Übernehmen</Button>
        </div>
        <p id="publish-hint" class="m-0 text-xs text-muted-foreground">
          {#if locked}Erst den Pflicht-Link einfügen.
          {:else if canPublish}{isPage ? 'Leser sehen ab dann diese Seite.' : `${audience} ab dann diesen Text.`}
          {:else if !isPage && (mail!.state === 'draft' || dirty)}Übernehmen geht erst nach einer Test-Mail mit diesem Stand.
          {:else}Ändern Sie zuerst {isPage ? 'Überschrift oder Inhalt' : 'Betreff oder Text'}.{/if}
        </p>
        {#if mail!.state !== 'default'}
          <div><Button type="button" variant="ghost" class="px-0 underline underline-offset-2" disabled={busy} onclick={() => (resetOpen = true)}>Zurück auf Standard</Button></div>
        {/if}
      </section>
    </div>
  </div>

  <Dialog.Root bind:open={resetOpen}>
    <Dialog.Content>
      <Dialog.Header>
        <Dialog.Title>Zurück auf Standard?</Dialog.Title>
        <Dialog.Description>Ihr eigener Text fällt weg, eine nicht übernommene Änderung ebenso. {audience} ab sofort wieder den Standardtext.</Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (resetOpen = false)}>Abbrechen</Button>
        <Button type="button" variant="destructive" disabled={busy} onclick={reset}>Zurück auf Standard</Button>
      </Dialog.Footer>
    </Dialog.Content>
  </Dialog.Root>
{/if}
