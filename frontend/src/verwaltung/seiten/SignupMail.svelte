<script lang="ts">
  // One mail or page to readers (cards DD603CB1, 336C5489) in the one mail editor of the program: change, then test
  // mail (pages: the preview next to it) and "Übernehmen"; back to default; the welcome mail can be switched off.
  // Readers get a change only after "Übernehmen". Pages have no HTML: they run on the newsletter's address.
  import { askBeforeLeaving } from '../leave-guard';
  import { onMount } from 'svelte';
  import { Switch } from 'bits-ui';
  import { ArrowLeft, Copy, Send } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { adminRequest as request, app, href, zeit } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import Field from '../Feld.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import Alert from '../Meldung.svelte';
  import Preview from '../Vorschau.svelte';
  import PagePreview from '../PagePreview.svelte';
  import MailEditor, { startWidth, type EditorSave } from '../mail-editor/MailEditor.svelte';
  import VersionHistory, { type VersionContent } from '../mail-editor/VersionHistory.svelte';
  import TextVersion from '../mail-editor/TextVersion.svelte';
  import TextEdit from '../mail-editor/TextEdit.svelte';
  import { isWhole, kindsOf, type Block } from '../mail-editor/blocks';
  import type { MailDetail, Template, Version } from '../signupMails';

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
  /** Someone else saved since this page loaded: their sentence, then „Neu laden“ or „Meine Fassung behalten“. */
  let conflict = $state<string | null>(null);
  let historyOpen = $state(false);
  // Kept here: the editor is built anew after every save.
  let full = $state(false);
  let unstored = $state<'typing' | 'failed' | null>(null);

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
  askBeforeLeaving(() => dirty || !!unstored);
  /** The footer of welcome and "already subscribed" brings the unsubscribe link, unless its line was rewritten. */
  const footerCarries = (code: string) => code === mail?.footer_link && (!isWhole(blocks) || !!blocks?.some((b) => b.type === 'small' && b.part === 'reason' && !b.text?.trim()));
  /** Required placeholders that are missing (the confirmation or unsubscribe link): they block test and publish. */
  const missingRequired = $derived(
    (mail?.placeholders ?? []).filter((p) => p.required && !footerCarries(p.code) && (!text.includes(p.code) || (!!html.trim() && !html.includes(p.code)) || (isWhole(blocks) && !JSON.stringify(blocks).includes(p.code)))),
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
      text: isPage ? '' : text,
      html: isPage || blocks || !html.trim() ? null : html,
      blocks,
      text_manual: textManual,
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

  async function restore(id: number): Promise<string | null> {
    const v = mail?.versions.find((x) => x.id === id);
    notice = null;
    const m = await act(`signup-mails/${mailKey}/restore`, { version: id });
    if (!m) return 'Die Fassung ließ sich nicht wiederherstellen.';
    fill(m);
    notice = { kind: 'ok', text: `Die Fassung „${v?.subject}“ steht jetzt im Editor. ${isPage ? 'Prüfen Sie die Vorschau' : 'Schicken Sie eine Test-Mail'}; danach können Sie übernehmen.` };
    window.scrollTo({ top: 0, behavior: 'smooth' });
    return null;
  }

  async function versionContent(id: number): Promise<VersionContent | string> {
    const v = mail?.versions.find((x) => x.id === id);
    return v ? { subject: v.subject, text: v.text, html: v.html, blocks: v.blocks } : 'Diese frühere Fassung gibt es nicht (mehr).';
  }

  // A refused save is explained beside the editor, so it must leave fullscreen.
  const refused = $derived(notice?.kind === 'fehler' || !!conflict || Object.keys(fieldErrors).length > 0);
  const editorSave = $derived<EditorSave>({
    label: dirty || unstored ? 'Speichern' : 'Gespeichert',
    status: refused ? 'Nicht gespeichert, Hinweis siehe unten' : dirty || unstored ? 'Noch nicht gespeichert' : '',
    disabled: busy || !dirty,
    done: !dirty && !unstored,
    problem: refused,
    onsave: () => void save(),
  });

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
      case 'page_signup':
        return 'Hier tragen sich Leser für den Newsletter ein.';
      case 'welcome':
        return 'Geht raus, sobald jemand den Link in der Bestätigungs-Mail geklickt hat.';
      case 'unsubscribe_link':
        return 'Geht raus, wenn jemand auf der Abmeldeseite einen neuen Abmelde-Link anfordert.';
      case 'already_subscribed':
        return 'Geht raus, wenn sich jemand erneut einträgt, der den Newsletter schon abonniert hat: über ein Formular mit Tag immer, sonst je nach „Einstellungen“ → „Anmeldung“. Bei einem neuen Tag steht der Name des Tags im Platzhalter „Thema“. Höchstens eine solche Mail je Adresse in 24 Stunden.';
      case 'page_pending':
        return 'Sehen Leser direkt nach dem Eintragen: Sie sollen den Link in der Mail klicken.';
      case 'page_confirmed':
        return 'Sehen Leser nach dem Klick auf den Bestätigungslink.';
      case 'page_unsubscribed':
        return 'Sehen Leser, nachdem sie sich abgemeldet haben.';
      case 'page_link_expired':
        return 'Sehen Leser, wenn ihr Bestätigungslink abgelaufen oder schon benutzt ist.';
      case 'page_pending_all':
        return 'Sehen Leser, die sich für mehrere Newsletter auf einmal eingetragen haben.';
      case 'page_signed_up':
        return 'Sehen Leser, wenn sie ohne Bestätigungs-Mail sofort angemeldet sind.';
      case 'page_confirm':
        return 'Sehen Leser, die den Link in der Bestätigungs-Mail geklickt haben, bis die Anmeldung bestätigt ist.';
      case 'page_already':
        return 'Sehen Leser, die einen schon benutzten Bestätigungslink öffnen.';
      case 'page_unsub':
        return 'Sehen Leser nach dem Klick auf den Abmelde-Link.';
      case 'page_unsub_request':
        return 'Hier fordern Leser ohne Link einen Abmelde-Link an.';
      case 'page_unsub_sent':
        return 'Sehen Leser, nachdem sie einen Abmelde-Link angefordert haben.';
      case 'page_unsub_invalid':
        return 'Sehen Leser, deren Abmelde-Link nicht mehr stimmt.';
      case 'page_closed':
        return 'Sehen Leser, wenn die Anmeldung gerade nicht offen ist.';
      case 'page_busy':
        return 'Sehen Leser, wenn gerade zu viele Anmeldungen eingehen.';
      case 'page_busy_unsub':
        return 'Sehen Leser, wenn gerade zu viele Anfragen nach Abmelde-Links eingehen.';
      case 'page_error':
        return 'Sehen Leser, wenn bei uns etwas nicht klappt.';
      case 'page_not_found':
        return 'Sehen Leser, die eine falsche Adresse öffnen.';
      case 'page_tag_confirm':
        return 'Sehen Leser nach dem Klick auf den Link einer Vormerkung.';
      case 'page_tag_confirmed':
        return 'Sehen Leser, wenn ihre Vormerkung bestätigt ist.';
      case 'page_tag_leave':
        return 'Sehen Leser, die eine Vormerkung beenden möchten.';
      case 'page_tag_left':
        return 'Sehen Leser, nachdem sie sich ausgetragen haben.';
      case 'page_tag_invalid':
        return 'Sehen Leser, deren Vormerk-Link nicht mehr gültig ist.';
      case 'access_notice':
        return 'Geht raus, wenn Sie jemanden einladen, der schon ein Konto hat.';
      case 'invitation':
        return 'Geht raus, wenn Sie jemanden in die Verwaltung einladen. Wer schon ein Konto hat, bekommt stattdessen den „Hinweis bei vorhandenem Konto“.';
      case 'send_report':
        return 'Geht nach dem Versand eines Newsletters an die Personen, die diesen Bericht eingeschaltet haben.';
      case 'signin_reset':
        return 'Geht raus, wenn die Verwaltung den Zugang einer Person zurücksetzt.';
      case 'signin_recovery':
        return 'Geht raus, wenn jemand auf der Anmeldeseite einen Link per E-Mail anfordert.';
      case 'signin_code':
        return 'Geht raus, wenn sich jemand mit Passwort auf einem neuen Gerät anmeldet.';
      case 'new_device':
        return 'Geht raus, wenn sich jemand auf einem neuen Gerät angemeldet hat.';
      case 'account_locked':
        return 'Geht an die Verwaltung, wenn ein Zugang nach vielen Fehlversuchen gesperrt ist.';
      case 'address_confirm':
        return 'Geht an die neue Adresse, wenn jemand seine Anmelde-Adresse ändert.';
      case 'address_changed':
        return 'Geht an die alte Adresse, nachdem die Anmelde-Adresse geändert wurde.';
      case 'delete_code':
        return 'Geht raus, wenn der Assistent einen Newsletter endgültig löschen soll.';
      case 'sender_probe':
        return 'Die Test-Mail zum Prüfen der Unterschrift eines Absenders.';
      case 'server_test':
        return 'Die Test-Mail zum Prüfen eines Mailservers.';
      case 'page_list_gone':
        return 'Sehen Leser, die einen Link eines gelöschten Newsletters öffnen.';
      case 'page_form_gone':
        return 'Sehen Leser, die ein Formular ohne Skript absenden, das es nicht mehr gibt.';
      case 'page_form_failed':
        return 'Sehen Leser, wenn das Absenden ohne Skript wegen einer Störung nicht klappt.';
      case 'page_test_mail':
        return 'Wohin die Links aus Test-Mails und Vorschau führen.';
      case 'page_form_limit':
        return 'Sehen Leser, die ein Formular ohne Skript zu oft abgesendet haben.';
      case 'page_form_partial':
        return 'Sehen Leser, deren Formular ohne Skript abgesendet wurde und noch nicht angekommen ist.';
      default:
        return 'Geht gleich nach dem Eintragen raus; erst der Klick darin meldet an.';
    }
  });
  /** The confirmation mail made of blocks only: nothing is added around it. */
  const whole = $derived(isWhole(blocks));
  /** What the program adds to one's own text version: differs per mail (only the welcome mail has an unsubscribe link). */
  const textNote = $derived.by(() => {
    if (mail?.section === 'account') return 'Für Mailprogramme ohne HTML.';
    if (mail?.kind === 'invitation') return 'Für Mailprogramme ohne HTML. Der Einrichtungslink muss darin stehen.';
    if (mail?.kind === 'send_report') return 'Für Mailprogramme ohne HTML.';
    if (mail?.kind === 'access_notice') return 'Für Mailprogramme ohne HTML. Der Link zur Verwaltung muss darin stehen.';
    if (whole) return `Für Mailprogramme ohne HTML. Der ${mail?.kind === 'confirm' ? 'Bestätigungslink' : 'Abmeldelink'} muss darin stehen; die Zeilen unten in der Mail kommen dazu.`;
    switch (mail?.kind) {
      case 'welcome':
        return 'Für Mailprogramme ohne HTML. Abmeldelink, Kontaktdaten, Impressum und Datenschutz kommen unten dazu.';
      case 'unsubscribe_link':
        return 'Für Mailprogramme ohne HTML. Der Abmeldelink muss darin stehen; Kontaktdaten, Impressum und Datenschutz kommen unten dazu.';
      case 'already_subscribed':
        return 'Für Mailprogramme ohne HTML. Abmeldelink, Kontaktdaten, Impressum und Datenschutz kommen unten dazu.';
      default:
        return 'Für Mailprogramme ohne HTML. Der Bestätigungslink muss darin stehen; Kontaktdaten, Impressum und Datenschutz kommen unten dazu.';
    }
  });
  /** Phone or desktop width: one switch in the editor's toolbar for the canvas and the page preview. */
  let width = $state<'phone' | 'desktop'>(startWidth());
  /** Invitation and report go to people who work with the newsletter, not to readers. */
  const who = $derived(mail?.section === 'team' || mail?.section === 'account' ? 'Die Empfänger' : 'Leser');
  // States of the reader pages and the mails to invited people exist once: no newsletter's name before them.
  const forAll = $derived(mail?.section === 'states' || mail?.section === 'account' || mail?.section === 'installation' || mail?.kind === 'invitation' || mail?.kind === 'access_notice');
  const audience = $derived(isPage ? 'Leser sehen' : mail?.section === 'account' ? 'Neue Mails bekommen' : mail?.kind === 'invitation' ? 'Neue Einladungen bekommen' : mail?.kind === 'send_report' ? 'Neue Berichte bekommen' : mail?.kind === 'access_notice' ? 'Neue Hinweise bekommen' : mail?.kind === 'unsubscribe_link' ? 'Neue Anfragen bekommen' : mail?.kind === 'already_subscribed' ? 'Neue Eintragungen bekommen' : 'Neue Anmeldungen bekommen');
</script>

<a class="mb-3 inline-flex items-center gap-1 text-sm max-lg:min-h-11" href={href('/reader-mails')}><ArrowLeft size={16} aria-hidden="true" />Alle Mails und Seiten</a>

{#if missing}
  <PageHeader title="Mails an Leser" description="" />
  <LoadError text="Diese Mail gibt es nicht. Vielleicht wurde der Newsletter entfernt." endgueltig />
{:else if loadError}
  <PageHeader title="Mails an Leser" description="" />
  <LoadError text={loadError} erneut={load} />
{:else if !mail}
  <PageHeader title="Mails an Leser" description="" />
  <div class="page-wide"><Loading form="formular" text="Wird geladen …" /></div>
{:else}
  <PageHeader title={isPage ? `Seite „${mail.label}“` : mail.label} description={mail.name !== 'Newsletter' && !forAll ? `„${mail.name}“: ${intro}` : intro} />

  <div class="mb-4 flex flex-col gap-3" aria-live="polite">
    {#if mail.state === 'draft' && isPage}
      <Alert art="warnung">Ihre Änderung ist gespeichert. Leser sehen noch die bisherige Fassung. Prüfen Sie die Vorschau; danach übernehmen Sie.</Alert>
    {:else if mail.state === 'draft' && !mail.draft_tested}
      <Alert art="warnung">Ihre Änderung ist gespeichert. {who} bekommen noch die bisherige Fassung. Schicken Sie eine Test-Mail; danach können Sie übernehmen.</Alert>
    {:else if mail.state === 'draft'}
      <Alert art="info">Die Test-Mail mit diesem Stand ist raus. Passt alles, übernehmen Sie die Änderung. {who} bekommen noch die bisherige Fassung.</Alert>
    {:else if mail.state === 'own'}
      <Alert art="info">{audience} Ihren eigenen Text{mail.published_at ? ` (übernommen ${zeit(mail.published_at)}${mail.published_by ? ` von ${mail.published_by}` : ''})` : ''}.</Alert>
    {:else}
      <Alert art="info">{audience} den Standardtext. Ändern Sie ihn hier, wenn Sie möchten.</Alert>
    {/if}
    {#if locked}
      <Alert art="warnung">
        {#each missingRequired as p (p.code)}Der {p.label} fehlt. Ohne ihn {p.code === '{{unsubscribe_link}}' ? 'kann sich niemand abmelden' : p.code === '{{setup_link}}' ? 'kann sich niemand anmelden' : 'kann niemand bestätigen'}.{/each}
        Test-Mail und Übernehmen gehen erst, wenn er wieder drin ist, etwa als Link eines Knopfs.
      </Alert>
    {/if}
    {#if !mail.sent}
      <Alert art="warnung">
        Die Bestätigungs-Mail ist in den Einstellungen ausgeschaltet. Neue Anmeldungen gelten sofort, {mail.kind === 'welcome' ? 'und auch diese Willkommens-Mail' : 'diese Mail'} geht gerade nicht raus.
        {#if app.darf('einstellungen.lesen')}<a class="underline underline-offset-2" href={href('/settings/signup')}>Zu den Einstellungen</a>{/if}
      </Alert>
    {/if}
    {#if mail.several_newsletters}
      <Alert art="info">Diese Mail gilt für alle Newsletter. Wer mehrere abonniert hat, bekommt den Abmelde-Knopf und seine Hilfszeile je Newsletter. „{'{{newsletter}}'}“ in der Beschriftung steht für dessen Namen. Vorschau und Test-Mail zeigen das mit allen Newslettern.</Alert>
    {/if}
    {#if mail.missing_legal.length > 0}
      <Alert art="warnung">
        Im Fuß der {isPage ? 'Seite' : 'Mail'} fehlt der Link zu{mail.missing_legal.length > 1 ? ' Impressum und Datenschutzerklärung' : mail.missing_legal[0] === 'Impressum' ? 'm Impressum' : 'r Datenschutzerklärung'}, weil in den Einstellungen keiner eingetragen ist.
        {#if app.darf('einstellungen.lesen')}<a class="underline underline-offset-2" href={href('/settings/contact')}>Zu den Einstellungen</a>{/if}
      </Alert>
    {/if}
    {#if mail.legal_removed && mail.missing_legal.length === 0}
      <Alert art="warnung">Diese {isPage ? 'Seite' : 'Mail'} zeigt Impressum oder Datenschutz nicht mehr. Das ist möglich, aber meist nicht gewollt: Der Baustein „Impressum und Datenschutz“ bringt beides zurück.</Alert>
    {/if}
    {#if notice}<Alert art={notice.kind}>{notice.text}</Alert>{/if}
  </div>

  <!-- "Text ändern" for pasted HTML, as in a draft; the mail editor brings its own for a mail from blocks. -->
  {#snippet textEdit(width: 'phone' | 'desktop')}
    <TextEdit {html} {text} syncText={textManual} mail={mailKey} marks={mail!.placeholders} {width} onchange={(h, t) => ((html = h), (text = t))} />
  {/snippet}
  {#snippet editorPreview()}
    {#if isPage}
      <PagePreview pfad="signup-mails/{mailKey}/preview" title={subject} {blocks} {width} />
    {:else}
      <Preview pfad="signup-mails/{mailKey}/preview" betreff={subject} {text} {html} {blocks} {textManual} ohneHtml="Zu dieser Mail gibt es keine HTML-Fassung." fussnote="Mailprogramme stellen manches anders dar. Die Links führen in Vorschau und Test-Mail auf eine Hinweisseite; angemeldet wird dabei niemand." />
    {/if}
  {/snippet}
  <div class="grid gap-6 2xl:grid-cols-[minmax(0,1fr)_20rem] 2xl:items-start">
    <div class="flex min-w-0 flex-col gap-6 2xl:col-start-1">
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
                class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none data-[state=checked]:bg-on"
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

      <form class="flex flex-col gap-4 rounded-xl border p-5 [--mail-bar-surface:var(--background)]" onsubmit={onSubmit} novalidate>
        <h2 class="m-0 text-base">Inhalt</h2>
        {#if !isPage}
          <Field id="signup-subject" titel="Betreff" fehler={fieldErrors.subject}>
            <Input id="signup-subject" bind:value={subject} maxlength={200} aria-invalid={fieldErrors.subject ? 'true' : undefined} aria-describedby={fieldErrors.subject ? 'signup-subject-fehler' : undefined} />
          </Field>
        {/if}
        {#snippet pageTitle()}
          <!-- The page's title stands where readers see it: above the content, in the page's own heading style. -->
          <div class="mb-4 flex flex-col gap-1">
            <label for="signup-subject" class="text-xs font-medium text-[#4b5563]">Titel der Seite</label>
            <!-- A title wraps like on the page; it stays one line (Enter does nothing). -->
            <textarea
              id="signup-subject"
              rows="1"
              bind:value={subject}
              maxlength={200}
              onkeydown={(e) => e.key === 'Enter' && e.preventDefault()}
              oninput={(e) => (subject = e.currentTarget.value.replace(/\s*\n\s*/g, ' '))}
              class="w-full min-w-0 resize-none rounded-md border border-dashed border-[#d1d5db] bg-white px-2 py-1 text-2xl leading-tight font-bold text-[#111827] [field-sizing:content] hover:border-[#9ca3af] focus:border-[#0054a3] focus:outline-none"
              aria-invalid={fieldErrors.subject ? 'true' : undefined}
              aria-describedby={fieldErrors.subject ? 'signup-subject-fehler' : undefined}
            ></textarea>
            {#if fieldErrors.subject}<p id="signup-subject-fehler" class="m-0 text-sm text-[#b91c1c]" role="alert">{fieldErrors.subject}</p>{/if}
          </div>
        {/snippet}
        {#key version}
          <MailEditor bind:blocks bind:html bind:text bind:textManual bind:width head={isPage ? pageTitle : undefined} headChange={isPage && base && subject !== base.subject ? { label: 'Titel', from: base.subject, to: subject, revert: () => (subject = base.subject) } : null} preview={editorPreview} save={editorSave} onhistory={() => (historyOpen = true)} bind:full bind:unstored textEdit={!isPage && !blocks && html.trim() ? textEdit : undefined} frame={whole ? null : mail.frame} frameLook={mail.frame} extraKinds={kindsOf(mail.default.blocks)} footerNote="" allowHtml={!isPage} target={isPage ? 'page' : 'mail'} {mailKey} textMail={mailKey} partDefaults={mail.footer_defaults} marks={mail.placeholders}
            htmlError={fieldErrors.html ?? null} emptyNote={!isPage && !blocks && !html.trim() && text.trim() ? 'Diese Mail geht bisher als reiner Text hinaus (unter „Textfassung“). Mit Bausteinen oder HTML bekommt sie eine Gestaltung.' : null} />
        {/key}
        {#if fieldErrors.blocks}<Alert>{fieldErrors.blocks}</Alert>{/if}
        {#if !isPage}
          <TextVersion bind:text bind:textManual auto={!!blocks} marks={mail!.placeholders} error={fieldErrors.text ?? null} note={textNote} />
        {/if}
        <div class="flex flex-col gap-2">
          <span id="placeholders-title" class="text-sm font-medium">Platzhalter</span>
          <p id="placeholders-hint" class="m-0 text-xs text-muted-foreground">Ein Klick kopiert ihn; dann in einen Text oder als Link eines Knopfs einfügen. {who} sehen den echten Wert.</p>
          <ul class="m-0 flex list-none flex-wrap gap-2 p-0" aria-labelledby="placeholders-title">
            {#each mail!.placeholders as ph (ph.code)}
              <li>
                <button type="button" class="inline-flex min-h-9 flex-wrap items-center gap-x-2 rounded-md border px-2.5 py-1 text-left text-sm hover:bg-muted" title="{ph.label} kopieren" onclick={() => void copy(ph.code)}>
                  <span>{ph.label}</span>
                  {#if ph.required}<span class="text-xs font-medium">Pflicht</span>{/if}
                  <Copy size={14} aria-hidden="true" class="text-muted-foreground" />
                </button>
              </li>
            {/each}
          </ul>
        </div>
      </form>
    </div>
    <div class="flex min-w-0 flex-col gap-6 2xl:sticky 2xl:top-[76px] 2xl:col-start-2 2xl:row-span-2 2xl:row-start-1">
      <section class="flex flex-col gap-3 rounded-xl border p-5" aria-labelledby="steps-title">
        <h2 id="steps-title" class="m-0 text-base">Prüfen und übernehmen</h2>
        {#if isPage}
          <p class="m-0 text-sm text-muted-foreground">Die Vorschau zeigt die Seite so, wie Leser sie im Browser sehen. Passt alles, übernehmen Sie.</p>
        {:else}
          <p class="m-0 text-sm text-muted-foreground">Die Test-Mail geht an Ihre Adresse und zeigt genau diesen Stand. Erst danach lässt er sich übernehmen.</p>
        {/if}
        <div class="flex flex-wrap gap-2">
          {#if !isPage}
            <Button type="button" variant="outline" disabled={busy || locked || !!unstored || (mail!.state !== 'draft' && !dirty)} onclick={sendTest}><Send size={16} aria-hidden="true" />Test-Mail an mich</Button>
          {/if}
          <Button type="button" class="disabled:bg-muted disabled:text-muted-foreground disabled:opacity-100" disabled={busy || !!unstored || !canPublish} onclick={publish} aria-describedby="publish-hint">Übernehmen</Button>
        </div>
        <p id="publish-hint" class="m-0 text-xs text-muted-foreground">
          {#if unstored === 'failed'}Erst die Änderung unter „Text ändern“ berichtigen oder zurücknehmen.
          {:else if locked}Erst den Pflicht-Link einfügen.
          {:else if canPublish}{isPage ? 'Leser sehen ab dann diese Seite.' : `${audience} ab dann diesen Text.`}
          {:else if !isPage && (mail!.state === 'draft' || dirty)}Übernehmen geht erst nach einer Test-Mail mit diesem Stand.
          {:else}Ändern Sie zuerst {isPage ? 'Titel oder Inhalt' : 'Betreff oder Text'}.{/if}
        </p>
        {#if mail!.state !== 'default'}
          <div><Button type="button" variant="ghost" class="px-0 underline underline-offset-2" disabled={busy} onclick={() => (resetOpen = true)}>Zurück auf Standard</Button></div>
        {/if}
      </section>
    </div>
    <!-- Under the editor: from 1536 px the actions stand beside both, below that between editor and preview. -->
    {#if wide}<div class="min-w-0 2xl:col-start-1">{@render editorPreview()}</div>{/if}
  </div>

  <Dialog.Root bind:open={resetOpen}>
    <Dialog.Content>
      <Dialog.Header>
        <Dialog.Title>Zurück auf Standard?</Dialog.Title>
        <Dialog.Description>{audience} ab sofort wieder den Standardtext. Ihr eigener Text und eine nicht übernommene Änderung bleiben unter „Frühere Fassungen“; dort holen Sie sie zurück.</Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (resetOpen = false)}>Abbrechen</Button>
        <Button type="button" variant="destructive" disabled={busy} onclick={reset}>Zurück auf Standard</Button>
      </Dialog.Footer>
    </Dialog.Content>
  </Dialog.Root>

  {#snippet versionFrame(c: VersionContent)}
    {#if isPage}
      <PagePreview pfad="signup-mails/{mailKey}/preview" title={c.subject} blocks={(c.blocks ?? null) as Block[] | null} {width} />
    {:else}
      <Preview pfad="signup-mails/{mailKey}/preview" betreff={c.subject} text={c.text} html={c.html ?? ''} blocks={(c.blocks ?? null) as Block[] | null} ohneHtml="Zu dieser Mail gibt es keine HTML-Fassung." fussnote="" bare />
    {/if}
  {/snippet}
  <VersionHistory
    bind:open={historyOpen}
    versions={mail.versions.map((v) => ({ id: v.id, subject: v.subject, when: versionWhen(v), excerpt: v.text.slice(0, 120) }))}
    content={versionContent}
    current={{ subject, text, html, blocks }}
    frame={versionFrame}
    intro="Wiederherstellen setzt eine Fassung wieder in den Editor. {who} bekommen sie erst nach {isPage ? 'Übernehmen' : 'Test-Mail und Übernehmen'}."
    empty={mail.state === 'own'
      ? 'Ihr übernommener Text ist die erste eigene Fassung. Ändern Sie ihn noch einmal oder setzen Sie ihn zurück, steht er danach hier und lässt sich wiederherstellen.'
      : 'Noch keine. Sobald Sie eine Änderung übernehmen oder auf Standard zurücksetzen, steht die vorige Fassung hier und lässt sich wiederherstellen.'}
    canRestore={true}
    restoreNote="Sie kommt als Änderung in den Editor.{mail.state === 'draft' ? ' Ihre offene Änderung bleibt unter „Frühere Fassungen“.' : ''}{dirty ? ' Nicht gespeicherte Eingaben gehen verloren.' : ''}"
    {restore}
  />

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
