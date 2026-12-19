<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { ArrowLeft, Check, Send } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, geheZu, href, zahl, zeit } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import Spalten from '../Spalten.svelte';
  import SpamCheck from '../SpamCheck.svelte';
  import Vorschau from '../Vorschau.svelte';

  let { id }: { id: string } = $props();
  const neu = $derived(id === 'neu');
  $effect(() => {
    if (neu) app.detail = 'Neuer Entwurf';
  });

  type V = { id: number; betreff: string; status: string; zustand: string; angelegt: string; freigegeben: string | null; fertig: string | null; text: string; html: string | null; getestet: boolean; mailserver: MsKurz | null; tag: { id: number; name: string | null } | null };
  type MsKurz = { id: number; bezeichnung: string; absender_name: string; absender_adresse: string; standard: boolean };
  type Daten = { versand: V; empfaenger_bei_freigabe: number; without_proof: number };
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
  let geaendert = $state(false);
  let auswahl = $state<MsKurz[]>([]);
  // Audience: 0 = all subscribers, otherwise a tag. Without rights for all newsletters the list stays empty.
  // `mayChoose` stays null until the list has loaded: unknown is not the same as "not allowed".
  let tag = $state(0);
  let tagChoices = $state<TagChoice[]>([]);
  let mayChoose = $state<boolean | null>(null);

  let tagsFailed = $state(false);

  async function loadTags() {
    tagsFailed = false;
    const r = await anfrage<{ allowed: boolean; tags: TagChoice[] }>('GET', 'versaende/tags');
    if (r.status !== 200) {
      tagsFailed = true;
      return;
    }
    tagChoices = r.daten.tags;
    mayChoose = r.daten.allowed;
  }

  const people = (n: number) => (n === 1 ? '1 Person' : `${zahl(n)} Personen`);
  const savedTagName = $derived(d?.versand.tag ? (d.versand.tag.name ?? 'gelöschter Tag') : null);
  const chosen = $derived(tagChoices.find((t) => t.id === tag));
  const tagGone = $derived(!!mayChoose && tag > 0 && !chosen);
  const showChoice = $derived(!!mayChoose && (tagChoices.length > 0 || tag > 0));
  const savedGone = $derived(!!d?.versand.tag && d.versand.tag.name === null);
  // The server refuses every change to a tag draft without rights for all newsletters, so none is offered.
  const locked = $derived(!!d?.versand.tag && mayChoose === false);
  // The counts below belong to the saved audience, so they are hidden while another one is selected.
  const audienceChanged = $derived(!!mayChoose && tag !== (d?.versand.tag?.id ?? 0));
  const nobody = $derived(!!d?.versand.tag && d.empfaenger_bei_freigabe === 0);

  const subscribers = (n: number) => `${zahl(n)} ${n === 1 ? 'angemeldeten' : 'angemeldete'} Empfänger`;

  function audienceHint() {
    if (tagGone) return 'Diesen Tag gibt es nicht mehr. Bitte neu wählen.';
    if (!chosen) return 'Alle, die den Newsletter abonniert haben.';
    const more = chosen.without_proof;
    const byHand = more === 0 ? '' : more === 1 ? ' 1 weitere Person hat den Tag nur von Hand bekommen und erhält die Mail nicht.' : ` ${zahl(more)} weitere Personen haben den Tag nur von Hand bekommen und erhalten die Mail nicht.`;
    const none = chosen.recipients === 0 ? ' Freigeben geht erst, wenn sich jemand eingetragen hat.' : '';
    return `Nur wer sich selbst für diesen Tag eingetragen hat. Jede Mail hat einen Link zum Austragen.${byHand}${none}`;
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
      // Freigegebenes gehört zu den Versänden.
      if (r.daten.versand.status !== 'draft') return geheZu(`/campaigns/${id}`, true);
      d = r.daten;
      app.detail = d.versand.betreff;
      if (!geaendert) {
        betreff = d.versand.betreff;
        text = d.versand.text;
        html = d.versand.html ?? '';
        tag = d.versand.tag?.id ?? 0;
      }
    } else {
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Entwurf gibt es nicht.' : r.fehler;
    }
  }

  onMount(() => {
    if (app.darf('versand.bearbeiten')) void loadTags();
    if (neu) return;
    void laden();
    if (app.darf('versand.bearbeiten')) void auswahlLaden();
  });

  const bearbeitbar = $derived(app.darf('versand.bearbeiten'));
  // Test-Mail zum aktuellen Stand ist raus: ab jetzt ist der Code dran (Schritt 2).
  const getestet = $derived(!!d?.versand.getestet && !geaendert);

  async function speichern(e?: SubmitEvent) {
    e?.preventDefault();
    laeuft = true;
    feldFehler = {};
    meldung = null;
    // Without the list the saved audience stays as it is.
    const inhalt = { betreff, text, html: html.trim() ? html : null, tag: mayChoose ? tag : undefined };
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
      meldung = { art: 'ok', text: 'Gespeichert. Für die Freigabe bitte eine neue Test-Mail schicken.' };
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
      meldung = r.daten.doppelt
        ? { art: 'ok', text: 'Die Test-Mail ist schon unterwegs. Darin steht der Code für die Freigabe.' }
        : { art: 'ok', text: `Test-Mail an ${r.daten.an} verschickt. Darin steht der Code für die Freigabe.` };
      await laden();
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function freigeben(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    meldung = null;
    const r = await anfrage<{ sendungen: number }>('POST', `versaende/${id}/freigeben`, { code: code.trim() });
    laeuft = false;
    if (r.status === 200) {
      code = '';
      // Freigegeben heißt: ab jetzt ein Versand. Die Person sieht dort den Fortschritt.
      app.meldung = { art: 'ok', text: `Freigegeben. ${r.daten.sendungen === 1 ? '1 Mail wird' : `${zahl(r.daten.sendungen)} Mails werden`} nach und nach verschickt.` };
      geheZu(`/campaigns/${id}`, true);
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }
</script>

<a class="mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/drafts')}><ArrowLeft size={16} aria-hidden="true" />Alle Entwürfe</a>

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} endgueltig={nichtDa} />
{:else if !neu && (!d || (d.versand.tag && mayChoose === null && !tagsFailed && app.darf('versand.bearbeiten')))}
  <h1 class="mb-6">Entwurf</h1>
  <Laden form="formular" />
{:else}
  <div class="mb-6">
    <h1 class="break-words">{neu ? 'Neuer Entwurf' : d?.versand.betreff}</h1>
    {#if d}<p class="m-0 text-muted-foreground">Entwurf · angelegt {zeit(d.versand.angelegt)}</p>{/if}
  </div>

  <!-- Rückmeldungen zu Test und Freigabe stehen im Kasten „Test und Freigabe“ (auf dem Handy sonst außer Sicht). -->
  {#if meldung && (neu || !d)}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

  {#if bearbeitbar && !locked}
    <Spalten linksTitel="Schreiben">
      {#snippet links()}
        <form class="flex flex-col gap-4 rounded-xl border p-5" onsubmit={speichern} novalidate>
          <h2 class="m-0 text-base">Inhalt</h2>
          {#if showChoice}
            <Feld id="audience" label="Empfänger" hint={audienceHint()}>
              <select id="audience" class="h-9 w-full min-w-0 rounded-md border bg-background px-3 text-sm" bind:value={tag} onchange={() => (geaendert = true)} disabled={laeuft} aria-describedby="audience-hinweis">
                <option value={0}>Alle Abonnenten</option>
                {#each tagChoices as t (t.id)}<option value={t.id}>Tag „{t.name}“ ({people(t.recipients)})</option>{/each}
                {#if tagGone}<option value={tag}>Gelöschter Tag</option>{/if}
              </select>
            </Feld>
          {:else if tagsFailed}
            {#if savedTagName}<p class="m-0 text-sm">Empfänger: Personen mit dem Tag „{savedTagName}“.</p>{/if}
            <Ladefehler text={neu ? 'Die Empfängerauswahl konnte nicht geladen werden. Anlegen geht erst, wenn sie da ist.' : 'Die Empfängerauswahl konnte nicht geladen werden.'} erneut={loadTags} />
          {:else if mayChoose === null}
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
          <Feld id="text" titel="Text" hinweis={tag > 0 ? 'Reiner Text. Der Link zum Austragen wird automatisch angehängt.' : 'Reiner Text. Der Abmeldelink wird automatisch angehängt.'} fehler={feldFehler.text}>
            <Textarea id="text" rows={14} bind:value={text} oninput={() => (geaendert = true)} aria-invalid={feldFehler.text ? 'true' : undefined} aria-describedby="text-hinweis{feldFehler.text ? ' text-fehler' : ''}" />
          </Feld>
          <details class="rounded-lg border px-3 py-2" bind:open={htmlOpen}>
            <summary class="cursor-pointer text-sm font-medium">HTML-Fassung (freiwillig)</summary>
            <div class="mt-3">
              <Feld id="html" titel="HTML" hinweis="Leer lassen, dann geht nur der Text hinaus." fehler={feldFehler.html}>
                <Textarea id="html" rows={8} class="font-mono text-xs" bind:value={html} oninput={() => (geaendert = true)} aria-invalid={feldFehler.html ? 'true' : undefined} aria-describedby="html-hinweis{feldFehler.html ? ' html-fehler' : ''}" />
              </Feld>
            </div>
          </details>
          <div class="flex flex-wrap gap-2">
            <Button type="submit" variant={neu ? 'default' : 'outline'} disabled={laeuft || (!neu && !geaendert) || (neu && mayChoose === null)}>{neu ? 'Entwurf anlegen' : 'Speichern'}</Button>
          </div>
        </form>

        {#if !neu && d}
          <section class="flex flex-col gap-4 rounded-xl border p-5" aria-labelledby="freigabe">
            <h2 id="freigabe" class="m-0 text-base">Test und Freigabe</h2>
            {#if meldung}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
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
            {#key JSON.stringify([d.versand.betreff, d.versand.text, d.versand.html, d.versand.mailserver?.absender_adresse])}
              <SpamCheck {id} unsaved={geaendert} />
            {/key}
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
              {#if audienceChanged}
                Danach geht der Newsletter an die oben gewählten Empfänger. Die Zahl steht hier nach dem Speichern.
              {:else if savedGone}
                Freigeben geht erst, wenn oben neue Empfänger gewählt und gespeichert sind.
              {:else if savedTagName}
                Danach geht der Newsletter an {people(d!.empfaenger_bei_freigabe)} mit dem Tag „{savedTagName}“.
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
                <Feld id="code" titel="Code aus der Test-Mail" hinweis={d.versand.getestet ? 'Der Code gilt für den aktuellen Stand des Entwurfs.' : 'Erst nach einer Test-Mail mit dem aktuellen Stand möglich.'}>
                  <Input id="code" inputmode="numeric" autocomplete="one-time-code" maxlength={6} bind:value={code} disabled={!d.versand.getestet || geaendert} aria-describedby="code-hinweis" />
                </Feld>
                <Button type="submit" disabled={laeuft || !d.versand.getestet || geaendert || nobody || code.trim().length !== 6}>{audienceChanged ? 'Freigeben und versenden' : `An ${zahl(d.empfaenger_bei_freigabe)} Empfänger freigeben und versenden`}</Button>
              </form>
            {:else}
              <p class="m-0 text-sm text-muted-foreground">Freigeben darf eine Person mit dem Recht „Versand freigeben“.</p>
            {/if}
          </section>
        {/if}
      {/snippet}
      {#snippet rechts()}
        <Vorschau id={neu ? null : Number(id)} {betreff} {text} {html} tag={mayChoose ? tag : undefined} mailserverId={d?.versand.mailserver?.id ?? null} />
      {/snippet}
    </Spalten>
  {:else if neu}
    <Meldung art="warnung">Neue Entwürfe schreiben darf eine Person mit dem Recht „Versand bearbeiten“.</Meldung>
  {:else if d}
    {#if locked}
      <div class="mb-4"><Meldung art="warnung">Dieser Entwurf geht nur an Personen mit dem Tag „{savedTagName}“. Bearbeiten, testen und freigeben darf eine Person mit Rechten für alle Newsletter.</Meldung></div>
    {/if}
    <Vorschau id={d.versand.id} betreff={d.versand.betreff} text={d.versand.text} html={d.versand.html ?? ''} mailserverId={d.versand.mailserver?.id ?? null} />
  {/if}
{/if}
