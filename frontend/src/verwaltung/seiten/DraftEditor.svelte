<script lang="ts">
  // One draft: subject as the title, content, preview and the column "Versand". A draft saves by itself; creating it
  // and correcting a paused send stay deliberate clicks. `resume`: the same editor for a paused campaign, with test
  // and resume instead of test and release.
  import { onMount, untrack } from 'svelte';
  import { ArrowLeft, ChevronDown, Maximize2, Minimize2 } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, geheZu, href, leave, zahl, zeit } from '../api.svelte';
  import { fromServer, noTags, pickedKey, type AudienceTag, type Bucket, type Excluded, type Picked, type TagChoice } from '../audience';
  import { Autosave, type SaveResult } from '../draft-autosave.svelte';
  import Assign from '../Assign.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import DeleteDrafts, { deletionMessage, type Deletion } from '../DeleteDrafts.svelte';
  import DraftRecipients from '../DraftRecipients.svelte';
  import DraftRelease from '../DraftRelease.svelte';
  import Feld from '../Feld.svelte';
  import Laden from '../Laden.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import MailEditor from '../mail-editor/MailEditor.svelte';
  import { starter, type Block } from '../mail-editor/blocks';
  import Meldung from '../Meldung.svelte';
  import SaveTemplate from '../SaveTemplate.svelte';
  import SpamCheck from '../SpamCheck.svelte';
  import Vorschau from '../Vorschau.svelte';

  let { id, resume = false }: { id: string; resume?: boolean } = $props();
  const neu = $derived(id === 'neu');
  $effect(() => {
    if (neu) app.detail = 'Neuer Entwurf';
  });

  type MailServer = { id: number; bezeichnung: string; absender_name: string; absender_adresse: string; standard: boolean };
  type Saved = { at: string; by: string | null } | null;
  type V = { id: number; betreff: string; status: string; angelegt: string; text: string; html: string | null; blocks: Block[] | null; text_manual: boolean; getestet: boolean; mailserver: MailServer | null; tags: AudienceTag[]; buckets: Record<Bucket, AudienceTag[]>; audience_sentence: string | null; revision: string; saved: Saved };
  type Daten = { versand: V; empfaenger_bei_freigabe: number; excluded: Excluded[]; bericht: { sent: number; pending: number; release_pending: boolean } };
  type State = { revision: string; saved: Saved; getestet: boolean };
  type Content = { betreff: string; text: string; html: string | null; blocks: string; textManual: boolean; tags: Picked };

  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let betreff = $state('');
  let text = $state('');
  let html = $state('');
  // The mail built from blocks, or null for text and pasted HTML. Saved with the HTML the program builds from it.
  let blocks = $state<Block[] | null>(null);
  let textManual = $state(false);
  let picked = $state<Picked>(noTags());
  let mayChoose = $state<boolean | null>(null);
  let tagsFailed = $state(false);
  let choices = $state<TagChoice[]>([]);
  let feldFehler = $state<Record<string, string>>({});
  let htmlOpen = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let busy = $state(false);
  let code = $state('');
  let auswahl = $state<MailServer[]>([]);
  // Said by the page before ("copied as a new draft").
  let note = $state<string | null>(null);
  // What the server holds, as far as this page knows; `revision` is the version the fields were loaded from.
  let base = $state<Content>({ betreff: '', text: '', html: null, blocks: 'null', textManual: false, tags: noTags() });
  let revision = '';
  let saved = $state<Saved>(null);
  let failure = $state('');
  let conflict = $state<Saved>(null);
  let fullscreen = $state(false);
  let detailsOpen = $state(false);
  let view = $state<'content' | 'preview'>('content');
  let now = $state(Date.now());
  let destroyed = false;

  const bearbeitbar = $derived(app.darf('versand.bearbeiten'));
  const savedTags = $derived(d?.versand.tags ?? []);
  const savedLabel = $derived(d?.versand.audience_sentence ?? null);
  const savedGone = $derived(savedTags.some((t) => t.name === null));
  // The server refuses every change to a tag draft without rights for all newsletters, so none is offered.
  const locked = $derived(savedTags.length > 0 && mayChoose === false);
  const editable = $derived(bearbeitbar && !locked);

  // The list shows what became of it: this page has nothing left to show, and nothing is saved any more.
  function deleted(result: Deletion) {
    autosave.reset();
    app.meldung = deletionMessage(result);
    geheZu('/drafts');
  }
  function templateSaved(name: string) {
    note = `Als Vorlage „${name}“ gespeichert. Unter „Entwürfe“ legt „Aus Vorlage“ daraus neue Entwürfe an.`;
  }
  const audienceChanged = $derived(!resume && !!mayChoose && pickedKey(picked) !== pickedKey(base.tags));
  const nobody = $derived(savedTags.length > 0 && d?.empfaenger_bei_freigabe === 0);
  const htmlContent = () => (html.trim() ? html : null);
  const blocksKey = () => JSON.stringify($state.snapshot(blocks));
  const dirty = () => betreff !== base.betreff || text !== base.text || htmlContent() !== base.html || blocksKey() !== base.blocks || (blocks !== null && textManual !== base.textManual) || audienceChanged;

  const autosave = new Autosave(dirty, save);
  // A draft saves by itself; a paused send only on the button, each of its versions stops it until a new test mail.
  const automatic = $derived(!neu && !resume && editable);
  $effect(() => {
    void [betreff, text, html, blocksKey(), textManual, pickedKey(picked), mayChoose];
    // The state of the save is not a reason to run again: only a change of the content is.
    if (automatic && d) untrack(() => autosave.changed());
  });
  const unsaved = $derived(resume ? dirty() : autosave.state === 'failed' || autosave.state === 'invalid' || autosave.state === 'conflict');
  const pending = $derived(dirty() || autosave.state !== 'saved');
  const tested = $derived(!!d?.versand.getestet && !pending);
  // A change after a test mail voids it: the bar goes back to "Test-Mail", and the person is told why.
  let wasTested = false;
  let voidedByChange = $state(false);
  $effect(() => {
    if (tested) voidedByChange = false;
    else if (wasTested) voidedByChange = true;
    wasTested = tested;
  });

  const ago = (at: string) => {
    const minutes = Math.floor((now - new Date(at).getTime()) / 60000);
    if (minutes < 1) return 'gerade eben';
    if (minutes < 60) return minutes === 1 ? 'vor 1 Minute' : `vor ${minutes} Minuten`;
    return `am ${zeit(at)}`;
  };
  const saveText = $derived.by(() => {
    if (unsaved) return 'Nicht gespeichert';
    if (autosave.state !== 'saved') return 'Wird gespeichert …';
    if (!saved) return 'Gespeichert';
    return `Gespeichert ${ago(saved.at)}${saved.by ? ` von ${saved.by}` : ''}`;
  });

  const content = (v: V): Content => ({ betreff: v.betreff, text: v.text, html: v.html?.trim() ? v.html : null, blocks: JSON.stringify(v.blocks ?? null), textManual: v.text_manual, tags: fromServer(v.buckets) });

  /** Loads the draft. `fresh` puts the server's content into the fields; otherwise only what surrounds it changes. */
  async function laden(fresh = false) {
    fehler = null;
    const r = await anfrage<Daten>('GET', `versaende/${encodeURIComponent(id)}`);
    if (destroyed) return;
    if (r.status !== 200) {
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Entwurf gibt es nicht.' : r.fehler;
      return;
    }
    // Released ones belong to the sends; only a paused one can still be changed there.
    const v = r.daten.versand;
    if (v.status !== (resume ? 'paused' : 'draft')) return geheZu(v.status === 'draft' ? `/drafts/${id}` : `/campaigns/${id}`, true);
    const first = !d;
    d = r.daten;
    app.detail = base.betreff && !fresh ? betreff : v.betreff;
    if (first || fresh) {
      base = content(v);
      betreff = base.betreff;
      text = base.text;
      html = base.html ?? '';
      blocks = v.blocks ? structuredClone(v.blocks) : null;
      textManual = v.text_manual;
      picked = structuredClone($state.snapshot(base.tags));
      revision = v.revision;
      saved = v.saved;
      autosave.reset();
    }
  }

  // Without rights for all newsletters the list stays empty.
  async function loadTags() {
    tagsFailed = false;
    const r = await anfrage<{ allowed: boolean; tags: TagChoice[] }>('GET', `versaende/tags${neu ? '' : `?versand=${id}`}`);
    if (r.status !== 200) {
      tagsFailed = true;
      return;
    }
    choices = r.daten.tags;
    mayChoose = r.daten.allowed;
  }

  const payload = () => ({ betreff, text, html: htmlContent(), blocks: $state.snapshot(blocks), text_manual: blocks ? textManual : undefined });
  const audience = () => ({ tags_all: picked.all, tags_any: picked.any, tags_none: picked.none });

  async function save(): Promise<SaveResult> {
    const sent: Content = { betreff, text, html: htmlContent(), blocks: blocksKey(), textManual, tags: structuredClone($state.snapshot(picked)) };
    // The audience goes along only when it was changed: a deleted tag in it must not block saving the text.
    const tags = audienceChanged ? audience() : {};
    const r = await anfrage<State & { conflict?: Saved; feld?: string }>('POST', `versaende/${id}`, { ...payload(), ...tags, base: resume ? undefined : revision });
    if (r.status === 200) {
      base = audienceChanged ? sent : { ...sent, tags: base.tags };
      revision = r.daten.revision;
      saved = r.daten.saved;
      now = Date.now();
      if (d) d.versand.getestet = r.daten.getestet;
      feldFehler = {};
      message = null;
      // Numbers, sender line and spam assessment follow the stored draft.
      if (!destroyed) void Promise.all([laden(), loadTags()]);
      return 'saved';
    }
    if (r.status === 409 && r.daten.conflict !== undefined) {
      conflict = r.daten.conflict;
      return 'conflict';
    }
    if (r.status === 422 && typeof r.daten.feld === 'string') {
      feldFehler = { [r.daten.feld]: r.fehler ?? '' };
      // A closed section would hide the message.
      if (r.daten.feld === 'html') htmlOpen = true;
      return 'invalid';
    }
    failure = r.fehler ?? 'Keine Verbindung zum Server.';
    // Released or removed in the meantime: show where it went.
    if (r.status === 409 || r.status === 404) void laden();
    return 'failed';
  }

  /** Writes this page's content over the newer version, after the person chose to. */
  async function keepMine() {
    const r = await anfrage<Daten>('GET', `versaende/${encodeURIComponent(id)}`);
    if (r.status !== 200) return;
    revision = r.daten.versand.revision;
    conflict = null;
    autosave.reset();
    autosave.changed();
    await autosave.run();
  }

  async function reload() {
    conflict = null;
    feldFehler = {};
    await laden(true);
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    message = null;
    if (neu) {
      feldFehler = {};
      const r = await anfrage('POST', 'versaende', { ...payload(), ...(mayChoose ? audience() : {}) });
      busy = false;
      if (r.status === 200) return geheZu(`/drafts/${r.daten.id}`, true);
      if (r.status === 422 && typeof r.daten.feld === 'string') {
        feldFehler = { [r.daten.feld]: r.fehler ?? '' };
        if (r.daten.feld === 'html') htmlOpen = true;
      } else message = { art: 'fehler', text: r.fehler ?? '' };
      return;
    }
    // Paused send: saved on this button only.
    const result = await save();
    busy = false;
    if (result === 'saved') message = { art: 'ok', text: 'Gespeichert. Vor dem Fortsetzen bitte eine neue Test-Mail schicken.' };
    else if (result === 'failed') message = { art: 'fehler', text: failure };
  }

  async function test() {
    busy = true;
    // The test mail shows what is stored, so store first.
    if (resume) {
      if (dirty() && (await save()) !== 'saved') return void (busy = false);
    } else if (!(await autosave.flush())) return void (busy = false);
    message = null;
    const r = await anfrage<{ an?: string; doppelt?: boolean }>('POST', `versaende/${id}/test`);
    busy = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      const what = resume ? 'zum Fortsetzen' : 'für die Freigabe';
      message = r.daten.doppelt
        ? { art: 'ok', text: `Die Test-Mail ist schon unterwegs. Darin steht der Code ${what}.` }
        : { art: 'ok', text: `Test-Mail an ${r.daten.an} verschickt. Darin steht der Code ${what}.` };
      code = '';
      await laden();
    } else message = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function release(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    message = null;
    const r = await anfrage<{ sendungen: number }>('POST', `versaende/${id}/${resume ? 'fortsetzen' : 'freigeben'}`, { code: code.trim() });
    busy = false;
    if (r.status === 200) {
      code = '';
      // Released means: from now on a send. The person sees its progress there.
      const released = `Freigegeben. ${r.daten.sendungen === 1 ? '1 Mail wird' : `${zahl(r.daten.sendungen)} Mails werden`} nach und nach verschickt.`;
      app.meldung = { art: 'ok', text: resume ? 'Der Versand läuft mit der neuen Fassung weiter.' : released };
      geheZu(`/campaigns/${id}`, true);
    } else message = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function chooseServer(e: Event) {
    const mailserver = Number((e.currentTarget as HTMLSelectElement).value);
    busy = true;
    message = null;
    if (!(await autosave.flush())) return void (busy = false);
    const r = await anfrage<State>('POST', `versaende/${id}/mailserver`, { mailserver });
    busy = false;
    if (r.status === 200) {
      revision = r.daten.revision;
      saved = r.daten.saved;
      message = { art: 'ok', text: 'Mailserver gewählt. Für die Freigabe bitte eine neue Test-Mail schicken.' };
      await laden();
    } else message = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function loadServers() {
    const r = await anfrage<{ mailserver: MailServer[] }>('GET', 'mailserver/auswahl');
    if (r.status === 200) auswahl = r.daten.mailserver;
  }

  function setFullscreen(on: boolean) {
    fullscreen = on;
    // Navigation and top bar are behind the fullscreen view and must not get the keyboard.
    for (const el of document.querySelectorAll<HTMLElement>('#leiste, .app-topbar')) el.inert = on;
  }

  onMount(() => {
    if (app.meldung) {
      note = app.meldung.text;
      app.meldung = null;
    }
    if (app.darf('versand.bearbeiten')) void loadTags();
    if (!neu) {
      void laden(true);
      if (app.darf('versand.bearbeiten') && !resume) void loadServers();
    }
    const clock = setInterval(() => (now = Date.now()), 30000);
    const escape = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && fullscreen && !document.querySelector('[role="dialog"]')) setFullscreen(false);
    };
    // Closing or reloading the tab with something unsaved asks first.
    const beforeUnload = (e: BeforeUnloadEvent) => {
      if (!neu && d && editable && pending) e.preventDefault();
    };
    window.addEventListener('keydown', escape);
    window.addEventListener('beforeunload', beforeUnload);
    leave.ask = () => !(!neu && editable && unsaved) || confirm('Die letzte Änderung ist noch nicht gespeichert. Trotzdem verlassen?');
    return () => {
      // Leaving within the pause after typing still saves.
      if (automatic && d && autosave.state === 'pending') void autosave.flush();
      destroyed = true;
      leave.ask = null;
      clearInterval(clock);
      window.removeEventListener('keydown', escape);
      window.removeEventListener('beforeunload', beforeUnload);
      setFullscreen(false);
    };
  });

  // The column „Versand“ stands above these two on a narrow screen: the chosen one comes to the top.
  function show(next: typeof view, e: MouseEvent) {
    view = next;
    (e.currentTarget as HTMLElement).parentElement?.scrollIntoView({ block: 'start' });
  }

  const people = (n: number) => (n === 1 ? '1 Person' : `${zahl(n)} Personen`);
  const subscribers = (n: number) => `${zahl(n)} ${n === 1 ? 'angemeldeten' : 'angemeldete'} Empfänger`;
  const after = $derived.by(() => {
    if (resume) return 'Danach läuft der Versand mit der neuen Fassung weiter.';
    if (audienceChanged) return 'Danach geht der Newsletter an die neu gewählten Empfänger.';
    if (savedGone) return 'Freigeben geht erst, wenn neue Empfänger gewählt sind.';
    const n = d?.empfaenger_bei_freigabe ?? 0;
    return savedLabel ? `Danach geht der Newsletter an ${people(n)} ${savedLabel}.` : `Danach geht der Newsletter an ${subscribers(n)}.`;
  });
  const releaseLabel = $derived(
    resume ? `Fortsetzen an ${zahl(d?.bericht.pending ?? 0)} offene Empfänger` : audienceChanged ? 'Freigeben und versenden' : `An ${zahl(d?.empfaenger_bei_freigabe ?? 0)} Empfänger freigeben und versenden`,
  );
  const msText = (m: MailServer) => `${m.bezeichnung}${m.standard ? ' (Standard)' : ''}`;
  const tab = 'inline-flex h-10 flex-1 items-center justify-center rounded-md px-3 text-sm font-medium text-muted-foreground aria-pressed:bg-background aria-pressed:text-foreground aria-pressed:shadow-sm';
</script>

{#snippet back()}
  <a class="page-back inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href(resume ? `/campaigns/${id}` : '/drafts')}><ArrowLeft size={16} aria-hidden="true" />{resume ? 'Zurück zum Versand' : 'Alle Entwürfe'}</a>
{/snippet}

{#snippet mailPreview()}
  <Vorschau id={neu ? null : Number(id)} {betreff} {text} {html} tags={editable && mayChoose ? picked : undefined} mailserverId={d?.versand.mailserver?.id ?? null} fussnote={editable ? undefined : 'Mailprogramme stellen manches anders dar. Der Link am Ende ist in der Vorschau nur ein Platzhalter.'} />
{/snippet}

{#snippet fullscreenButton()}
  {#if fullscreen}
    <Button type="button" variant="outline" onclick={() => setFullscreen(false)}><Minimize2 size={16} aria-hidden="true" />Vollbild beenden</Button>
  {:else}
    <Button type="button" variant="outline" class="max-xl:hidden" onclick={() => setFullscreen(true)}><Maximize2 size={16} aria-hidden="true" />Vollbild</Button>
  {/if}
{/snippet}

{#if fehler}
  <div class="mb-4">{@render back()}</div>
  <Ladefehler text={fehler} erneut={() => laden(true)} endgueltig={nichtDa} />
{:else if !neu && (!d || (d.versand.tags.length && mayChoose === null && !tagsFailed && bearbeitbar))}
  <div class="mb-4">{@render back()}</div>
  <h1 class="mb-6">{resume ? 'Text ändern' : 'Entwurf'}</h1>
  <div class="page-scroll page-columns"><Laden form="formular" /></div>
{:else if neu && !bearbeitbar}
  <div class="mb-4">{@render back()}</div>
  <h1 class="mb-6">Neuer Entwurf</h1>
  <Meldung art="warnung">Neue Entwürfe schreiben darf eine Person mit dem Recht „Versand bearbeiten“.</Meldung>
{:else}
  <div class="draft-view" class:draft-fullscreen={fullscreen}>
    <header class="draft-head mb-3 flex flex-col gap-1">
      <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
        {#if !fullscreen}{@render back()}{/if}
        {#if neu}
          <span class="text-muted-foreground">Neuer Entwurf, noch nicht angelegt</span>
        {:else if editable}
          <span data-testid="save-state" role="status" class={unsaved ? 'font-medium text-destructive' : 'text-muted-foreground'}>{saveText}</span>
        {:else if d}
          <span class="text-muted-foreground">Entwurf · angelegt {zeit(d.versand.angelegt)}</span>
        {/if}
        {#if d && !neu}<ObjectHistory linkOnly={editable} type="campaign" id={d.versand.id} back={`/drafts/${d.versand.id}`} backLabel={resume ? 'zum Versand' : 'zum Entwurf'} />{/if}
        {#if d && !neu && !resume && !fullscreen && editable}
          <span class="ml-auto"><SaveTemplate campaign={d.versand.id} suggestion={d.versand.betreff} disabled={pending} ondone={templateSaved} /></span>
        {/if}
      </div>
      <h1 class="sr-only">{neu ? 'Neuer Entwurf' : betreff}</h1>
      <div class="flex flex-wrap items-end gap-3">
        <div class="min-w-0 flex-1 basis-64">
          {#if editable}
            <label for="betreff" class="block text-xs font-medium text-muted-foreground">Betreff</label>
            <textarea id="betreff" rows="1" maxlength="255" placeholder="Worum geht es?" class="draft-subject w-full" value={betreff} oninput={(e) => (betreff = e.currentTarget.value.replace(/\n/g, ' '))} onkeydown={(e) => e.key === 'Enter' && e.preventDefault()} aria-invalid={feldFehler.betreff ? 'true' : undefined} aria-describedby={feldFehler.betreff ? 'betreff-fehler' : undefined}></textarea>
            {#if feldFehler.betreff}<p id="betreff-fehler" class="m-0 text-sm text-destructive" role="alert">{feldFehler.betreff}</p>{/if}
          {:else}
            <p class="m-0 text-2xl font-semibold break-words" aria-hidden="true">{betreff}</p>
          {/if}
        </div>
        {#if !neu}{@render fullscreenButton()}{/if}
        {#if d && !neu && !resume && !fullscreen}
          {#if app.darf('superadmin')}<Assign type="campaign" ids={[d.versand.id]} what={`Entwurf „${d.versand.betreff}“`} ondone={() => geheZu('/drafts')} />{/if}
          {#if editable}<DeleteDrafts size="sm" choice={[{ id: d.versand.id, subject: d.versand.betreff }]} ondone={deleted} />{/if}
        {/if}
      </div>
      {#if resume && d}
        <p class="m-0 text-sm font-medium">{d.bericht.sent === 0 ? 'Noch hat niemand die Mail bekommen.' : `${people(d.bericht.sent)} ${d.bericht.sent === 1 ? 'hat' : 'haben'} die Mail schon.`} {d.bericht.pending === 1 ? 'Änderungen bekommt nur die eine noch offene Person.' : `Änderungen bekommen nur die ${zahl(d.bericht.pending)} noch offenen Empfänger.`}</p>
      {/if}
    </header>

    {#if note}<div class="mb-3"><Meldung art="ok">{note}</Meldung></div>{/if}
    {#if !editable && !neu}
      <div class="mb-3">
        <Meldung art="warnung">
          {#if locked}Dieser Entwurf geht nur an Personen {savedLabel}. Bearbeiten, testen und freigeben darf eine Person mit Rechten für alle Newsletter.
          {:else}Sie können diesen Entwurf ansehen. Ändern, testen und freigeben darf eine Person mit dem Recht „Versand bearbeiten“.{/if}
        </Meldung>
      </div>
    {/if}
    {#if autosave.state === 'failed' && !resume}
      <div class="mb-3">
        <Meldung>
          <strong>Ihre letzte Änderung ist noch nicht gespeichert:</strong> {failure} Die Änderung bleibt hier erhalten; das
          Speichern wird alle 10 Sekunden erneut versucht. Test-Mail und Freigabe gehen erst wieder, wenn gespeichert ist.
          <button type="button" class="cursor-pointer border-0 bg-transparent p-0 font-semibold underline underline-offset-4" onclick={() => void autosave.run()}>Jetzt erneut speichern</button>
        </Meldung>
      </div>
    {:else if autosave.state === 'conflict'}
      <div class="mb-3">
        <Meldung>
          <strong>{conflict?.by ?? 'Jemand'} hat diesen Entwurf inzwischen geändert{conflict ? ` (${ago(conflict.at)})` : ''}.</strong>
          Ihre Änderung ist nicht gespeichert.
          <span class="mt-2 flex flex-wrap gap-2">
            <Button type="button" variant="outline" size="sm" onclick={reload}>Neu laden</Button>
            <Button type="button" variant="outline" size="sm" onclick={keepMine}>Meine Fassung behalten</Button>
          </span>
        </Meldung>
      </div>
    {:else if autosave.state === 'invalid'}
      <div class="mb-3"><Meldung art="warnung">Noch nicht gespeichert. Bitte das markierte Feld berichtigen.</Meldung></div>
    {/if}
    {#if message && (neu || !editable)}<div class="mb-3"><Meldung art={message.art}>{message.text}</Meldung></div>{/if}

    <div class="draft-grid page-scroll page-columns grid content-start gap-4 xl:items-start {editable && !fullscreen ? (blocks ? 'xl:grid-cols-[minmax(0,1fr)_16.5rem]' : 'xl:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)_16.5rem]') : editable && !blocks ? 'xl:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)]' : ''}">
      {#if editable}
        <!-- With blocks the editor has its own tab "Vorschau": no second column, no second way. -->
        <div class="order-2 flex scroll-mt-16 gap-1 rounded-lg bg-muted p-1 xl:hidden {blocks ? 'hidden' : ''}" role="group" aria-label="Ansicht">
          <button type="button" class={tab} aria-pressed={view === 'content'} onclick={(e) => show('content', e)}>Inhalt</button>
          <button type="button" class={tab} aria-pressed={view === 'preview'} onclick={(e) => show('preview', e)}>Vorschau</button>
        </div>
        <div class="order-3 flex min-w-0 flex-col xl:order-1 {view === 'preview' && !blocks ? 'max-xl:hidden' : ''}">
          <form class="draft-form flex flex-col gap-4 rounded-xl border p-5" onsubmit={submit} novalidate>
            <h2 class="m-0 text-base">Inhalt</h2>
            {#if blocks}
              <MailEditor bind:blocks bind:html bind:text bind:textManual {editable} preview={mailPreview} ownPreview htmlError={feldFehler.html ?? null} />
            {:else}
              <div class="draft-text">
                <Feld id="text" titel="Text" hinweis="Reiner Text. Der Abmeldelink wird automatisch angehängt." fehler={feldFehler.text}>
                  <Textarea id="text" rows={14} bind:value={text} aria-invalid={feldFehler.text ? 'true' : undefined} aria-describedby="text-hinweis{feldFehler.text ? ' text-fehler' : ''}" />
                </Feld>
              </div>
              <details class="rounded-lg border px-3 py-2" bind:open={htmlOpen}>
                <summary class="cursor-pointer text-sm font-medium">HTML-Fassung (freiwillig)</summary>
                <div class="mt-3">
                  <Feld id="html" titel="HTML" hinweis="Leer lassen, dann geht nur der Text hinaus." fehler={feldFehler.html}>
                    <Textarea id="html" rows={8} class="font-mono text-xs" bind:value={html} aria-invalid={feldFehler.html ? 'true' : undefined} aria-describedby="html-hinweis{feldFehler.html ? ' html-fehler' : ''}" />
                  </Feld>
                </div>
              </details>
              <div>
                <Button type="button" variant="outline" size="sm" data-testid="use-blocks" onclick={() => (blocks = starter())}>Mit Bausteinen gestalten</Button>
              </div>
            {/if}
            {#if neu || resume}
              <div class="draft-save flex flex-wrap gap-2">
                <Button type="submit" variant={neu ? 'default' : 'outline'} disabled={busy || (!neu && !dirty()) || (neu && mayChoose === null)}>{neu ? 'Entwurf anlegen' : 'Speichern'}</Button>
              </div>
            {/if}
          </form>
        </div>
      {/if}
      <div class="min-w-0 {editable ? `order-4 xl:order-2 ${view === 'content' ? 'max-xl:hidden' : ''}` : ''} {blocks ? 'hidden' : ''}">
        {#if neu || d}
          <Vorschau id={neu ? null : Number(id)} {betreff} {text} {html} tags={editable && mayChoose ? picked : undefined} mailserverId={d?.versand.mailserver?.id ?? null} fussnote={editable ? undefined : 'Mailprogramme stellen manches anders dar. Der Link am Ende ist in der Vorschau nur ein Platzhalter.'} />
        {/if}
      </div>
      {#if editable}
        <section class="draft-send order-1 flex min-w-0 flex-col rounded-xl border xl:order-3 {fullscreen ? 'hidden' : ''}" aria-labelledby="send-title">
          <div class="draft-send-settings flex flex-col gap-4 p-4">
            <h2 id="send-title" class="m-0 text-base">Versand</h2>
            {#if !neu}
              <button type="button" class="flex cursor-pointer items-center justify-between gap-2 border-0 bg-transparent p-0 text-left text-sm underline underline-offset-4 xl:hidden" aria-expanded={detailsOpen} onclick={() => (detailsOpen = !detailsOpen)}>
                Empfänger, Absender und Spam-Einschätzung<ChevronDown size={16} class="shrink-0 {detailsOpen ? 'rotate-180' : ''}" aria-hidden="true" />
              </button>
            {/if}
            <div class="flex flex-col gap-3 {neu || detailsOpen ? '' : 'max-xl:hidden'}">
              <DraftRecipients bind:picked {choices} {mayChoose} failed={tagsFailed} retry={loadTags} saved={savedTags} savedSentence={savedLabel} savedCount={d ? (resume ? d.bericht.pending : d.empfaenger_bei_freigabe) : null} savedExcluded={d && !resume ? d.excluded : []} beforeList={() => autosave.flush()} changed={audienceChanged} editable={!resume} isNew={neu} draftId={neu ? null : id} {busy} />
              {#if d && !resume}
                {#if auswahl.length > 1}
                  <Feld id="mailserver" titel="Versenden über" hinweis={d.versand.mailserver ? `Absender: ${d.versand.mailserver.absender_name} <${d.versand.mailserver.absender_adresse}>` : 'Bestimmt Absender und Postfach dieses Newsletters.'}>
                    <select id="mailserver" class="h-9 w-full min-w-0 rounded-md border bg-background px-3 text-sm" value={d.versand.mailserver?.id ?? ''} onchange={chooseServer} disabled={busy} aria-describedby="mailserver-hinweis">
                      {#each auswahl as m (m.id)}<option value={m.id}>{msText(m)}</option>{/each}
                    </select>
                  </Feld>
                {:else if d.versand.mailserver}
                  <p class="m-0 text-sm break-words text-muted-foreground">Absender: {d.versand.mailserver.absender_name} &lt;{d.versand.mailserver.absender_adresse}&gt;</p>
                {:else}
                  <Meldung art="warnung">Es ist noch kein Mailserver eingerichtet. Ohne ihn geht keine Test-Mail hinaus.</Meldung>
                {/if}
              {/if}
              {#if d}
                <!-- A new stored state is assessed anew. -->
                <div class="draft-spam">
                  {#key JSON.stringify([d.versand.betreff, d.versand.text, d.versand.html, d.versand.mailserver?.absender_adresse])}
                    <SpamCheck {id} {unsaved} />
                  {/key}
                </div>
              {/if}
            </div>
            {#if neu}<p class="m-0 text-sm text-muted-foreground">Test-Mail und Freigabe kommen, sobald der Entwurf angelegt ist.</p>{/if}
          </div>
          {#if d}
            {#if resume && !d.bericht.release_pending && !dirty()}
              <p class="draft-release m-0 border-t p-4 text-sm text-muted-foreground">Noch nichts geändert. Ohne Änderung läuft der Versand auf seiner Seite mit „Fortsetzen“ weiter.</p>
            {:else}
              <DraftRelease {resume} {tested} voided={voidedByChange && !resume} blocked={unsaved} {busy} {message} {after} label={releaseLabel} {nobody} bind:code ontest={test} onrelease={release} />
            {/if}
          {/if}
        </section>
      {/if}
    </div>
  </div>
{/if}
