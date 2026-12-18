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
  import Vorschau from '../Vorschau.svelte';

  let { id }: { id: string } = $props();
  const neu = $derived(id === 'neu');
  $effect(() => {
    if (neu) app.detail = 'Neuer Entwurf';
  });

  type V = { id: number; betreff: string; status: string; zustand: string; angelegt: string; freigegeben: string | null; fertig: string | null; text: string; html: string | null; getestet: boolean; mailserver: MsKurz | null };
  type MsKurz = { id: number; bezeichnung: string; absender_name: string; absender_adresse: string; standard: boolean };
  type Daten = { versand: V; empfaenger_bei_freigabe: number };

  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let betreff = $state('');
  let text = $state('');
  let html = $state('');
  let feldFehler = $state<Record<string, string>>({});
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);
  let code = $state('');
  let geaendert = $state(false);
  let auswahl = $state<MsKurz[]>([]);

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
      }
    } else {
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Entwurf gibt es nicht.' : r.fehler;
    }
  }

  onMount(() => {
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
    const inhalt = { betreff, text, html: html.trim() ? html : null };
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
      await laden();
    } else if (r.status === 422 && typeof r.daten.feld === 'string') {
      feldFehler = { [r.daten.feld]: r.fehler ?? '' };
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
{:else if !neu && !d}
  <h1 class="mb-6">Entwurf</h1>
  <Laden form="formular" />
{:else}
  <div class="mb-6">
    <h1 class="break-words">{neu ? 'Neuer Entwurf' : d?.versand.betreff}</h1>
    {#if d}<p class="m-0 text-muted-foreground">Entwurf · angelegt {zeit(d.versand.angelegt)}</p>{/if}
  </div>

  <!-- Rückmeldungen zu Test und Freigabe stehen im Kasten „Test und Freigabe“ (auf dem Handy sonst außer Sicht). -->
  {#if meldung && (neu || !d)}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

  {#if bearbeitbar}
    <Spalten linksTitel="Schreiben">
      {#snippet links()}
        <form class="flex flex-col gap-4 rounded-xl border p-5" onsubmit={speichern} novalidate>
          <h2 class="m-0 text-base">Inhalt</h2>
          <Feld id="betreff" titel="Betreff" fehler={feldFehler.betreff}>
            <Input id="betreff" bind:value={betreff} oninput={() => (geaendert = true)} maxlength={255} aria-invalid={feldFehler.betreff ? 'true' : undefined} aria-describedby={feldFehler.betreff ? 'betreff-fehler' : undefined} />
          </Feld>
          <Feld id="text" titel="Text" hinweis="Reiner Text. Der Abmeldelink wird automatisch angehängt." fehler={feldFehler.text}>
            <Textarea id="text" rows={14} bind:value={text} oninput={() => (geaendert = true)} aria-invalid={feldFehler.text ? 'true' : undefined} aria-describedby="text-hinweis{feldFehler.text ? ' text-fehler' : ''}" />
          </Feld>
          <details class="rounded-lg border px-3 py-2">
            <summary class="cursor-pointer text-sm font-medium">HTML-Fassung (freiwillig)</summary>
            <div class="mt-3">
              <Feld id="html" titel="HTML" hinweis="Leer lassen, dann geht nur der Text hinaus.">
                <Textarea id="html" rows={8} class="font-mono text-xs" bind:value={html} oninput={() => (geaendert = true)} aria-describedby="html-hinweis" />
              </Feld>
            </div>
          </details>
          <div class="flex flex-wrap gap-2">
            <Button type="submit" variant={neu ? 'default' : 'outline'} disabled={laeuft || (!neu && !geaendert)}>{neu ? 'Entwurf anlegen' : 'Speichern'}</Button>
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
            {#snippet drei()}Danach geht der Newsletter an {zahl(d!.empfaenger_bei_freigabe)} angemeldete Empfänger.{/snippet}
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
                <Button type="submit" disabled={laeuft || !d.versand.getestet || geaendert || code.trim().length !== 6}>An {zahl(d.empfaenger_bei_freigabe)} Empfänger freigeben und versenden</Button>
              </form>
            {:else}
              <p class="m-0 text-sm text-muted-foreground">Freigeben darf eine Person mit dem Recht „Versand freigeben“.</p>
            {/if}
          </section>
        {/if}
      {/snippet}
      {#snippet rechts()}
        <Vorschau id={neu ? null : Number(id)} {betreff} {text} {html} mailserverId={d?.versand.mailserver?.id ?? null} />
      {/snippet}
    </Spalten>
  {:else if neu}
    <Meldung art="warnung">Neue Entwürfe schreiben darf eine Person mit dem Recht „Versand bearbeiten“.</Meldung>
  {:else if d}
    <Vorschau id={d.versand.id} betreff={d.versand.betreff} text={d.versand.text} html={d.versand.html ?? ''} mailserverId={d.versand.mailserver?.id ?? null} />
  {/if}
{/if}
