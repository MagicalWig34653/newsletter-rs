<script lang="ts">
  import { withTags, type AudienceTag, type TagMatch } from '../audience';
  import { onMount, type Snippet } from 'svelte';
  import { ArrowLeft, Check, Send } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, geheZu, href, zahl, zeit } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Assign from '../Assign.svelte';
  import DeleteDrafts, { deletionMessage, type Deletion } from '../DeleteDrafts.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import Spalten from '../Spalten.svelte';
  import SpamCheck from '../SpamCheck.svelte';
  import Vorschau from '../Vorschau.svelte';

  // `resume`: the same editor for a paused campaign, with test and resume instead of test and release.
  let { id, resume = false }: { id: string; resume?: boolean } = $props();
  const neu = $derived(id === 'neu');
  $effect(() => {
    if (neu) app.detail = 'Neuer Entwurf';
  });

  type V = { id: number; betreff: string; status: string; zustand: string; angelegt: string; freigegeben: string | null; fertig: string | null; text: string; html: string | null; getestet: boolean; mailserver: MsKurz | null; tags: AudienceTag[]; tag_match: TagMatch | null };
  type MsKurz = { id: number; bezeichnung: string; absender_name: string; absender_adresse: string; standard: boolean };
  type Daten = { versand: V; empfaenger_bei_freigabe: number; without_proof: number; bericht: { sent: number; pending: number; release_pending: boolean } };
  type TagChoice = { id: number; name: string; recipients: number; without_proof: number };

  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let betreff = $state('');
  let text = $state('');
  let html = $state('');
  let feldFehler = $state<Record<string, string>>({});
  let htmlOpen = $state(false);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);
  let code = $state('');
  // Said by the page before ("copied as a new draft").
  let note = $state<string | null>(null);
  let geaendert = $state(false);
  let auswahl = $state<MsKurz[]>([]);
  // Audience: no tag = all subscribers. Without rights for all newsletters the list stays empty.
  // `mayChoose` stays null until the list has loaded: unknown is not the same as "not allowed".
  let picked = $state<number[]>([]);
  let match = $state<TagMatch>('any');
  // Numbers for the current (possibly unsaved) selection.
  let selection = $state<{ recipients: number; without_proof: number } | null>(null);
  let tagChoices = $state<TagChoice[]>([]);
  let mayChoose = $state<boolean | null>(null);

  let tagsFailed = $state(false);

  async function loadTags() {
    tagsFailed = false;
    const r = await anfrage<{ allowed: boolean; tags: TagChoice[] }>('GET', `versaende/tags${neu ? '' : `?versand=${id}`}`);
    if (r.status !== 200) {
      tagsFailed = true;
      return;
    }
    tagChoices = r.daten.tags;
    mayChoose = r.daten.allowed;
  }

  let countFailed = $state(false);
  let recount = $state(0);
  $effect(() => {
    void recount;
    const query = picked.length && mayChoose ? `ids=${picked.join(',')}&match=${match}${neu ? '' : `&versand=${id}`}` : '';
    selection = null;
    countFailed = false;
    if (!query) return;
    let current = true;
    void anfrage<{ selection: { recipients: number; without_proof: number } }>('GET', `versaende/tags?${query}`).then((r) => {
      if (!current) return;
      if (r.status === 200) selection = r.daten.selection;
      else countFailed = true;
    });
    return () => (current = false);
  });

  function toggleTag(tag: number, on: boolean) {
    picked = on ? [...picked, tag] : picked.filter((t) => t !== tag);
    geaendert = true;
  }

  const people = (n: number) => (n === 1 ? '1 Person' : `${zahl(n)} Personen`);
  const savedTags = $derived(d?.versand.tags ?? []);
  const savedLabel = $derived(savedTags.length ? withTags(savedTags, d!.versand.tag_match) : null);
  // Chosen tags in the order of the list, a deleted one last: the words below then match the server's.
  const pickedTags = $derived<AudienceTag[]>([
    ...tagChoices.filter((t) => picked.includes(t.id)),
    ...picked.filter((id) => !tagChoices.some((t) => t.id === id)).map((id) => ({ id, name: null })),
  ]);
  let audienceOpen = $state(false);
  const goneTags = $derived(mayChoose ? pickedTags.filter((t) => t.name === null) : []);
  const showChoice = $derived(!resume && !!mayChoose && (tagChoices.length > 0 || picked.length > 0));
  const savedGone = $derived(savedTags.some((t) => t.name === null));
  // The server refuses every change to a tag draft without rights for all newsletters, so none is offered.
  const locked = $derived(savedTags.length > 0 && mayChoose === false);
  // The counts below belong to the saved audience, so they are hidden while another one is selected.
  const key = (ids: number[], word: TagMatch | null) => `${[...ids].sort((x, y) => x - y)}:${ids.length > 1 ? word : ''}`;
  const audienceChanged = $derived(!!mayChoose && key(picked, match) !== key(savedTags.map((t) => t.id), d?.versand.tag_match ?? null));
  const nobody = $derived(savedTags.length > 0 && d?.empfaenger_bei_freigabe === 0);

  // Who has the tag and still gets nothing: neither subscribed nor entered themselves.
  function leftOut(n: number) {
    if (n === 0) return '';
    const has = picked.length > 1 ? 'passende Tags' : 'den Tag';
    const why = 'aber weder den Newsletter abonniert noch sich selbst dafür eingetragen';
    return n === 1 ? ` 1 weitere Person hat ${has}, ${why}, und erhält die Mail nicht.` : ` ${zahl(n)} weitere Personen haben ${has}, ${why}, und erhalten die Mail nicht.`;
  }

  const subscribers = (n: number) => `${zahl(n)} ${n === 1 ? 'angemeldeten' : 'angemeldete'} Empfänger`;

  function audienceHint() {
    if (goneTags.length) return 'Ein gewählter Tag wurde gelöscht. Bitte den Haken entfernen und neu wählen.';
    if (!picked.length) return 'Alle, die den Newsletter abonniert haben.';
    if (countFailed) return 'Die Empfänger konnten nicht gezählt werden.';
    if (!selection) return 'Empfänger werden gezählt …';
    const word = picked.length > 1 ? 'diese Tags' : 'diesen Tag';
    const none = selection.recipients === 0 ? ' Freigeben geht erst, wenn jemand dazu passt.' : '';
    return `Geht an ${people(selection.recipients)} ${withTags(pickedTags, match)}. Es zählt, wer den Newsletter abonniert oder sich selbst für ${word} eingetragen hat; jede Mail hat einen Link zum Abmelden.${leftOut(selection.without_proof)}${none}`;
  }

  async function auswahlLaden() {
    const r = await anfrage<{ mailserver: MsKurz[] }>('GET', 'mailserver/auswahl');
    if (r.status === 200) auswahl = r.daten.mailserver;
  }

  async function mailserverWaehlen(e: Event) {
    const wert = Number((e.currentTarget as HTMLSelectElement).value);
    laeuft = true;
    meldung = null;
    const r = await anfrage('POST', `versaende/${id}/mailserver`, { mailserver: wert });
    laeuft = false;
    if (r.status === 200) {
      meldung = { art: 'ok', text: 'Mailserver gewählt. Für die Freigabe bitte eine neue Test-Mail schicken.' };
      await laden();
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  // Kurz, damit die Auswahl auch auf dem Handy nicht abgeschnitten wird; der Absender steht im Hinweis darunter.
  const msText = (m: MsKurz) => `${m.bezeichnung}${m.standard ? ' (Standard)' : ''}`;

  async function laden() {
    fehler = null;
    const r = await anfrage<Daten>('GET', `versaende/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      // Freigegebenes gehört zu den Versänden; nur ein angehaltener lässt sich dort noch ändern.
      const status = r.daten.versand.status;
      if (status !== (resume ? 'paused' : 'draft')) return geheZu(status === 'draft' ? `/drafts/${id}` : `/campaigns/${id}`, true);
      d = r.daten;
      app.detail = d.versand.betreff;
      if (!geaendert) {
        betreff = d.versand.betreff;
        text = d.versand.text;
        html = d.versand.html ?? '';
        picked = d.versand.tags.map((t) => t.id);
        match = d.versand.tag_match ?? 'any';
      }
    } else {
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Entwurf gibt es nicht.' : r.fehler;
    }
  }

  onMount(() => {
    if (app.meldung) {
      note = app.meldung.text;
      app.meldung = null;
    }
    if (app.darf('versand.bearbeiten')) void loadTags();
    if (neu) return;
    void laden();
    if (app.darf('versand.bearbeiten') && !resume) void auswahlLaden();
  });

  const bearbeitbar = $derived(app.darf('versand.bearbeiten'));

  // The list shows what became of it: this page has nothing left to show.
  function deleted(result: Deletion) {
    app.meldung = deletionMessage(result);
    geheZu('/drafts');
  }
  // Test-Mail zum aktuellen Stand ist raus: ab jetzt ist der Code dran (Schritt 2).
  const getestet = $derived(!!d?.versand.getestet && !geaendert);

  async function speichern(e?: SubmitEvent) {
    e?.preventDefault();
    laeuft = true;
    feldFehler = {};
    meldung = null;
    // Without the list the saved audience stays as it is.
    const audience = mayChoose && !resume;
    const inhalt = { betreff, text, html: html.trim() ? html : null, tags: audience ? picked : undefined, tag_match: audience && picked.length > 1 ? match : undefined };
    const r = neu
      ? await anfrage('POST', 'versaende', inhalt)
      : await anfrage('POST', `versaende/${id}`, inhalt);
    laeuft = false;
    if (r.status === 200) {
      geaendert = false;
      if (neu) {
        geheZu(`/drafts/${r.daten.id}`, true);
        return;
      }
      meldung = { art: 'ok', text: `Gespeichert. ${resume ? 'Vor dem Fortsetzen' : 'Für die Freigabe'} bitte eine neue Test-Mail schicken.` };
      await Promise.all([laden(), loadTags()]);
    } else if (r.status === 422 && typeof r.daten.feld === 'string') {
      feldFehler = { [r.daten.feld]: r.fehler ?? '' };
      // A closed section would hide the message.
      if (r.daten.feld === 'html') htmlOpen = true;
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function testen() {
    if (geaendert) await speichern();
    laeuft = true;
    meldung = null;
    const r = await anfrage<{ an?: string; doppelt?: boolean }>('POST', `versaende/${id}/test`);
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      const what = resume ? 'zum Fortsetzen' : 'für die Freigabe';
      meldung = r.daten.doppelt
        ? { art: 'ok', text: `Die Test-Mail ist schon unterwegs. Darin steht der Code ${what}.` }
        : { art: 'ok', text: `Test-Mail an ${r.daten.an} verschickt. Darin steht der Code ${what}.` };
      await laden();
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function freigeben(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    meldung = null;
    const r = await anfrage<{ sendungen: number }>('POST', `versaende/${id}/${resume ? 'fortsetzen' : 'freigeben'}`, { code: code.trim() });
    laeuft = false;
    if (r.status === 200) {
      code = '';
      // Freigegeben heißt: ab jetzt ein Versand. Die Person sieht dort den Fortschritt.
      const released = resume ? '' : `Freigegeben. ${r.daten.sendungen === 1 ? '1 Mail wird' : `${zahl(r.daten.sendungen)} Mails werden`} nach und nach verschickt.`;
      app.meldung = { art: 'ok', text: released || 'Der Versand läuft mit der neuen Fassung weiter.' };
      geheZu(`/campaigns/${id}`, true);
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }
</script>

{#snippet back()}
  <a class="page-back mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href(resume ? `/campaigns/${id}` : '/drafts')}><ArrowLeft size={16} aria-hidden="true" />{resume ? 'Zurück zum Versand' : 'Alle Entwürfe'}</a>
{/snippet}

{#if fehler}
  {@render back()}
  <Ladefehler text={fehler} erneut={laden} endgueltig={nichtDa} />
{:else if !neu && (!d || (d.versand.tags.length && mayChoose === null && !tagsFailed && app.darf('versand.bearbeiten')))}
  {@render back()}
  <h1 class="mb-6">{resume ? 'Text ändern' : 'Entwurf'}</h1>
  <div class="page-scroll page-columns"><Laden form="formular" /></div>
{:else}
  <div class="page-head mb-6">
    {@render back()}
    <h1 class="min-w-0 break-words" title={neu ? undefined : d?.versand.betreff}>{neu ? 'Neuer Entwurf' : d?.versand.betreff}</h1>
    {#if d}<p class="m-0 text-muted-foreground">{resume ? 'Angehaltener Versand' : 'Entwurf'} · angelegt {zeit(d.versand.angelegt)}</p>{/if}
    <!-- In the head, not as a box above the columns: at 1280x800 a box pushes the resume button out of view. -->
    {#if resume && d}<p class="m-0 text-sm font-medium">{d.bericht.sent === 0 ? 'Noch hat niemand die Mail bekommen.' : `${people(d.bericht.sent)} ${d.bericht.sent === 1 ? 'hat' : 'haben'} die Mail schon.`} {d.bericht.pending === 1 ? 'Änderungen bekommt nur die eine noch offene Person.' : `Änderungen bekommen nur die ${zahl(d.bericht.pending)} noch offenen Empfänger.`}</p>{/if}
    {#if d && !neu && !resume && (app.darf('superadmin') || (bearbeitbar && !locked))}
      <div class="mt-3 flex flex-wrap items-center gap-2">
        <Assign type="campaign" ids={[d.versand.id]} what={`Entwurf „${d.versand.betreff}“`} ondone={() => geheZu('/drafts')} />
        {#if bearbeitbar && !locked}<DeleteDrafts size="sm" choice={[{ id: d.versand.id, subject: d.versand.betreff }]} ondone={deleted} />{/if}
      </div>
    {/if}
  </div>

  {#if note}<div class="mb-4"><Meldung art="ok">{note}</Meldung></div>{/if}

  <!-- Rückmeldungen zu Test und Freigabe stehen im Kasten „Test und Freigabe“ (auf dem Handy sonst außer Sicht). -->
  {#if meldung && (neu || !d)}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

  {#snippet release()}
    {#if d}
      <section class="draft-release flex flex-col gap-4 rounded-xl border p-5" aria-labelledby="freigabe">
        <h2 id="freigabe" class="m-0 text-base">{resume ? 'Test und Fortsetzen' : 'Test und Freigabe'}</h2>
        {#if meldung}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
        {#if resume && !d.bericht.release_pending && !geaendert}
          <p class="m-0 text-sm text-muted-foreground">Noch nichts geändert. Ohne Änderung läuft der Versand auf seiner Seite mit „Fortsetzen“ weiter.</p>
        {:else}
        {#if auswahl.length > 1}
          <Feld id="mailserver" titel="Versenden über" hinweis={d.versand.mailserver ? `Absender: ${d.versand.mailserver.absender_name} <${d.versand.mailserver.absender_adresse}>` : 'Bestimmt Absender und Postfach dieses Newsletters.'}>
            <select id="mailserver" class="h-9 rounded-md border bg-background px-3 text-sm" value={d.versand.mailserver?.id ?? ''} onchange={mailserverWaehlen} disabled={laeuft} aria-describedby="mailserver-hinweis">
              {#each auswahl as m (m.id)}<option value={m.id}>{msText(m)}</option>{/each}
            </select>
          </Feld>
        {:else if d.versand.mailserver}
          <p class="m-0 text-sm text-muted-foreground">Absender: {d.versand.mailserver.absender_name} &lt;{d.versand.mailserver.absender_adresse}&gt;</p>
        {:else}
          <Meldung art="warnung">Es ist noch kein Mailserver eingerichtet. Ohne ihn geht keine Test-Mail hinaus.</Meldung>
        {/if}
        <!-- A new saved state is assessed anew. -->
        <div class="draft-spam">
          {#key JSON.stringify([d.versand.betreff, d.versand.text, d.versand.html, d.versand.mailserver?.absender_adresse])}
            <SpamCheck {id} unsaved={geaendert} />
          {/key}
        </div>
        {#snippet schritt(nr: number, erledigt: boolean, aktuell: boolean, inhalt: Snippet)}
          <li class="flex gap-2.5 {aktuell ? 'font-semibold' : 'text-muted-foreground'}" aria-current={aktuell ? 'step' : undefined}>
            <span aria-hidden="true" class="flex size-5 shrink-0 items-center justify-center rounded-full border text-xs font-semibold {erledigt ? 'border-ok/40 text-ok' : aktuell ? 'border-primary bg-primary text-primary-foreground' : ''}">
              {#if erledigt}<Check size={12} />{:else}{nr}{/if}
            </span>
            <span class="min-w-0">{@render inhalt()}</span>
          </li>
        {/snippet}
        {#snippet eins()}
          {#if getestet}
            <span class="sr-only">Erledigt: </span>Test-Mail verschickt.
            <button type="button" class="ml-1 cursor-pointer border-0 bg-transparent p-0 py-1 text-sm font-normal underline underline-offset-4 hover:text-foreground disabled:opacity-50" disabled={laeuft} onclick={testen}>Erneut senden</button>
          {:else}
            Test-Mail an die eigene Adresse ({app.sitzung?.benutzer.email}) schicken und prüfen.
          {/if}
        {/snippet}
        {#snippet zwei()}Den sechsstelligen Code aus der Test-Mail hier eingeben.{/snippet}
        {#snippet drei()}
          {#if resume}
            Danach läuft der Versand mit der neuen Fassung weiter.
          {:else if audienceChanged}
            Danach geht der Newsletter an die oben gewählten Empfänger. Die Zahl steht hier nach dem Speichern.
          {:else if savedGone}
            Freigeben geht erst, wenn oben neue Empfänger gewählt und gespeichert sind.
          {:else if savedLabel}
            Danach geht der Newsletter an {people(d!.empfaenger_bei_freigabe)} {savedLabel}.
          {:else}
            Danach geht der Newsletter an {subscribers(d!.empfaenger_bei_freigabe)}.
          {/if}
        {/snippet}
        <ol class="m-0 flex list-none flex-col gap-2 p-0 text-sm">
          {@render schritt(1, getestet, !getestet, eins)}
          {@render schritt(2, false, getestet, zwei)}
          {@render schritt(3, false, false, drei)}
        </ol>
        {#if !getestet}
          <Button variant="outline" disabled={laeuft} onclick={testen}><Send size={16} aria-hidden="true" />Test-Mail an mich</Button>
        {/if}
        {#if app.darf('versand.freigeben')}
          <form class="flex flex-col gap-3" onsubmit={freigeben} novalidate>
            <Feld id="code" titel="Code aus der Test-Mail" hinweis={d.versand.getestet ? `Der Code gilt für den aktuellen Stand${resume ? '' : ' des Entwurfs'}.` : 'Erst nach einer Test-Mail mit dem aktuellen Stand möglich.'}>
              <Input id="code" inputmode="numeric" autocomplete="one-time-code" maxlength={6} bind:value={code} disabled={!d.versand.getestet || geaendert} aria-describedby="code-hinweis" />
            </Feld>
            <Button type="submit" class="h-auto min-h-9 py-1.5 whitespace-normal" disabled={laeuft || !d.versand.getestet || geaendert || (nobody && !resume) || code.trim().length !== 6}>{resume ? `Fortsetzen an ${zahl(d.bericht.pending)} offene Empfänger` : audienceChanged ? 'Freigeben und versenden' : `An ${zahl(d.empfaenger_bei_freigabe)} Empfänger freigeben und versenden`}</Button>
          </form>
        {:else}
          <p class="m-0 text-sm text-muted-foreground">{resume ? 'Fortsetzen' : 'Freigeben'} darf eine Person mit dem Recht „Versand freigeben“.</p>
        {/if}
        {/if}
      </section>
    {/if}
  {/snippet}

  {#if bearbeitbar && !locked}
    <Spalten linksTitel="Schreiben" third={neu ? undefined : release}>
      {#snippet links()}
        <form class="draft-form flex flex-col gap-4 rounded-xl border p-5" onsubmit={speichern} novalidate>
          <h2 class="m-0 text-base">Inhalt</h2>
          {#if showChoice}
            <fieldset class="m-0 flex min-w-0 flex-col gap-2 border-0 p-0" disabled={laeuft} aria-describedby="audience-hinweis">
              <legend class="mb-1 p-0 text-sm font-medium">Empfänger</legend>
              <!-- Side by side the choice stays closed until asked for, so that the text field gets the height. -->
              <div class="audience-said flex flex-col gap-2">
                <div class="flex items-start justify-between gap-3">
                  <p id="audience-hinweis" class="m-0 min-w-0 text-sm" aria-live="polite">{audienceHint()}</p>
                  {#if goneTags.length === 0}<Button type="button" variant="outline" size="sm" class="audience-toggle shrink-0" aria-expanded={audienceOpen} aria-controls="audience-choice" onclick={() => (audienceOpen = !audienceOpen)}>{audienceOpen ? 'Auswahl schließen' : 'Tags wählen'}</Button>{/if}
                </div>
                {#if countFailed}<Button type="button" variant="outline" size="sm" class="self-start" onclick={() => recount++}>Erneut zählen</Button>{/if}
              </div>
              <div id="audience-choice" class="audience-choice flex flex-col gap-2" class:open={audienceOpen || goneTags.length > 0}>
              <p class="m-0 text-sm text-muted-foreground">Ohne Haken geht der Newsletter an alle Abonnenten. Mit Haken nur an Personen mit diesen Tags.</p>
              <div class="draft-tags flex flex-col gap-2">
              {#each tagChoices as t (t.id)}
                <label class="flex items-start gap-2 text-sm">
                  <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" checked={picked.includes(t.id)} onchange={(e) => toggleTag(t.id, e.currentTarget.checked)} />
                  <span class="min-w-0 break-words">Tag „{t.name}“ <span class="text-muted-foreground">({people(t.recipients)})</span></span>
                </label>
              {/each}
              {#each goneTags as t (t.id)}
                <label class="flex items-start gap-2 text-sm">
                  <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" checked onchange={() => toggleTag(t.id, false)} />
                  <span>Gelöschter Tag</span>
                </label>
              {/each}
              </div>
              {#if picked.length > 1}
                <div class="mt-1 flex flex-col gap-2 rounded-md border p-3" role="radiogroup" aria-labelledby="match-title">
                  <span id="match-title" class="text-sm font-medium">Wer bekommt die Mail?</span>
                  <label class="flex items-start gap-2 text-sm">
                    <input type="radio" name="tag-match" value="any" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" bind:group={match} onchange={() => (geaendert = true)} />
                    <span><strong>oder</strong>: wer mindestens einen dieser Tags hat</span>
                  </label>
                  <label class="flex items-start gap-2 text-sm">
                    <input type="radio" name="tag-match" value="all" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" bind:group={match} onchange={() => (geaendert = true)} />
                    <span><strong>und</strong>: nur wer alle diese Tags hat</span>
                  </label>
                </div>
              {/if}
              </div>
            </fieldset>
          {:else if tagsFailed && !resume}
            {#if savedLabel}<p class="m-0 text-sm">Empfänger: Personen {savedLabel}.</p>{/if}
            <Ladefehler text={neu ? 'Die Empfängerauswahl konnte nicht geladen werden. Anlegen geht erst, wenn sie da ist.' : 'Die Empfängerauswahl konnte nicht geladen werden.'} erneut={loadTags} />
          {:else if mayChoose === null && !resume}
            <Laden karten={0}>
              <div class="flex flex-col gap-1.5">
                <span class="text-sm font-medium">Empfänger</span>
                <span class="laden-wert flex h-9 items-center text-sm">Alle Abonnenten und alle Tags</span>
              </div>
            </Laden>
          {/if}
          <Feld id="betreff" titel="Betreff" fehler={feldFehler.betreff}>
            <Input id="betreff" bind:value={betreff} oninput={() => (geaendert = true)} maxlength={255} aria-invalid={feldFehler.betreff ? 'true' : undefined} aria-describedby={feldFehler.betreff ? 'betreff-fehler' : undefined} />
          </Feld>
          <div class="draft-text">
          <Feld id="text" titel="Text" hinweis="Reiner Text. Der Abmeldelink wird automatisch angehängt." fehler={feldFehler.text}>
            <Textarea id="text" rows={14} bind:value={text} oninput={() => (geaendert = true)} aria-invalid={feldFehler.text ? 'true' : undefined} aria-describedby="text-hinweis{feldFehler.text ? ' text-fehler' : ''}" />
          </Feld>
          </div>
          <details class="rounded-lg border px-3 py-2" bind:open={htmlOpen}>
            <summary class="cursor-pointer text-sm font-medium">HTML-Fassung (freiwillig)</summary>
            <div class="mt-3">
              <Feld id="html" titel="HTML" hinweis="Leer lassen, dann geht nur der Text hinaus." fehler={feldFehler.html}>
                <Textarea id="html" rows={8} class="font-mono text-xs" bind:value={html} oninput={() => (geaendert = true)} aria-invalid={feldFehler.html ? 'true' : undefined} aria-describedby="html-hinweis{feldFehler.html ? ' html-fehler' : ''}" />
              </Feld>
            </div>
          </details>
          <div class="draft-save flex flex-wrap gap-2">
            <Button type="submit" variant={neu ? 'default' : 'outline'} disabled={laeuft || (!neu && !geaendert) || (neu && mayChoose === null)}>{neu ? 'Entwurf anlegen' : 'Speichern'}</Button>
          </div>
        </form>
      {/snippet}
      {#snippet rechts()}
        <Vorschau id={neu ? null : Number(id)} {betreff} {text} {html} tags={mayChoose ? picked : undefined} {match} mailserverId={d?.versand.mailserver?.id ?? null} />
      {/snippet}
    </Spalten>
  {:else if neu}
    <Meldung art="warnung">Neue Entwürfe schreiben darf eine Person mit dem Recht „Versand bearbeiten“.</Meldung>
  {:else if d}
    {#if locked}
      <div class="mb-4"><Meldung art="warnung">Dieser Entwurf geht nur an Personen {savedLabel}. Bearbeiten, testen und freigeben darf eine Person mit Rechten für alle Newsletter.</Meldung></div>
    {/if}
    <div class="page-scroll page-columns grid">
      <Vorschau id={d.versand.id} betreff={d.versand.betreff} text={d.versand.text} html={d.versand.html ?? ''} mailserverId={d.versand.mailserver?.id ?? null} />
    </div>
  {/if}
{/if}
