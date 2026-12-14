<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft, Pause, Play, Send } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, geheZu, href, zahl, zeit } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import Vorschau from '../Vorschau.svelte';

  let { id }: { id: string } = $props();
  const neu = $derived(id === 'neu');
  $effect(() => {
    if (neu) app.detail = 'Neuer Entwurf';
  });

  type V = { id: number; betreff: string; status: string; zustand: string; angelegt: string; freigegeben: string | null; fertig: string | null; text: string; html: string | null; getestet: boolean; mailserver: MsKurz | null };
  type MsKurz = { id: number; bezeichnung: string; absender_name: string; absender_adresse: string; standard: boolean };
  type Bericht = { total: number; sent: number; pending: number; skipped: number; failed: { email: string; grund: string }[]; wartet: string | null };
  type Daten = { versand: V; bericht: Bericht; hinweis: string | null; empfaenger_bei_freigabe: number };

  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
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
    const r = await anfrage<Daten>('GET', `versaende/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      d = r.daten;
      app.detail = d.versand.betreff;
      if (!geaendert) {
        betreff = d.versand.betreff;
        text = d.versand.text;
        html = d.versand.html ?? '';
      }
    } else fehler = r.status === 404 ? 'Diesen Versand gibt es nicht.' : r.fehler;
  }

  onMount(() => {
    if (neu) return;
    void laden();
    if (app.darf('versand.bearbeiten')) void auswahlLaden();
    // Laufender Versand: Fortschritt alle 5 Sekunden neu holen.
    const t = setInterval(() => {
      if (d && (d.versand.status === 'approved' || d.versand.status === 'sending')) void laden();
    }, 5000);
    return () => clearInterval(t);
  });

  const entwurf = $derived(neu || d?.versand.status === 'draft');
  const bearbeitbar = $derived(entwurf && app.darf('versand.bearbeiten'));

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
        geheZu(`/versaende/${r.daten.id}`, true);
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
      meldung = { art: 'ok', text: `Freigegeben. ${zahl(r.daten.sendungen)} Mails werden nach und nach verschickt.` };
      await laden();
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function schalten(was: 'anhalten' | 'fortsetzen') {
    laeuft = true;
    meldung = null;
    const r = await anfrage('POST', `versaende/${id}/${was}`);
    laeuft = false;
    if (r.status === 200) {
      meldung = { art: 'ok', text: was === 'anhalten' ? 'Versand angehalten.' : 'Versand läuft weiter.' };
      await laden();
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  const fortschritt = $derived(d && d.bericht.total > 0 ? (d.bericht.sent + d.bericht.failed.length + d.bericht.skipped) / d.bericht.total : 0);
</script>

<a class="mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/versaende')}><ArrowLeft size={16} aria-hidden="true" />Alle Versände</a>

{#if fehler}
  <Meldung>{fehler}</Meldung>
{:else if !neu && !d}
  <h1 class="mb-6">Versand</h1>
  <Laden form="formular" />
{:else}
  <div class="mb-6">
    <h1 class="break-words">{neu ? 'Neuer Entwurf' : d?.versand.betreff}</h1>
    {#if d}<p class="m-0 text-muted-foreground">{d.versand.zustand} · angelegt {zeit(d.versand.angelegt)}</p>{/if}
  </div>

  <!-- Rückmeldungen zu Test und Freigabe stehen im Kasten „Test und Freigabe“ (auf dem Handy sonst außer Sicht). -->
  {#if meldung && !(bearbeitbar && !neu && d)}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

  {#if bearbeitbar}
    <div class="grid gap-6 lg:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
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
          <ol class="m-0 flex list-decimal flex-col gap-1 pl-5 text-sm text-muted-foreground">
            <li>Test-Mail an die eigene Adresse ({app.sitzung?.benutzer.email}) schicken und prüfen.</li>
            <li>Den sechsstelligen Code aus der Test-Mail hier eingeben.</li>
            <li>Danach geht der Newsletter an {zahl(d.empfaenger_bei_freigabe)} angemeldete Empfänger.</li>
          </ol>
          <Button variant="outline" disabled={laeuft} onclick={testen}><Send size={16} aria-hidden="true" />Test-Mail an mich</Button>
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
    </div>
    <div class="mt-6"><Vorschau id={neu ? null : Number(id)} {betreff} {text} {html} mailserverId={d?.versand.mailserver?.id ?? null} /></div>
  {:else if d}
    {#if d.versand.status !== 'draft'}
      <section class="mb-6 rounded-xl border p-5" aria-labelledby="fortschritt">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <h2 id="fortschritt" class="m-0 text-base">Fortschritt</h2>
          {#if app.darf('versand.freigeben')}
            {#if d.versand.status === 'approved' || d.versand.status === 'sending'}
              <Button variant="outline" disabled={laeuft} onclick={() => schalten('anhalten')}><Pause size={16} aria-hidden="true" />Anhalten</Button>
            {:else if d.versand.status === 'paused'}
              <Button disabled={laeuft} onclick={() => schalten('fortsetzen')}><Play size={16} aria-hidden="true" />Fortsetzen</Button>
            {/if}
          {/if}
        </div>
        <div class="mt-4 h-2.5 overflow-hidden rounded-full bg-muted" role="progressbar" aria-label="Fortschritt des Versands" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(fortschritt * 100)}>
          <div class="h-full rounded-full bg-brand transition-[width]" style:width="{Math.round(fortschritt * 100)}%"></div>
        </div>
        {#if d.bericht.wartet}<div class="mt-4"><Meldung art="warnung">Der Versand wartet. {d.bericht.wartet} Danach läuft er von selbst weiter.</Meldung></div>{/if}
        <dl class="m-0 mt-4 grid grid-cols-2 gap-4 sm:grid-cols-5">
          <div><dt class="text-xs text-muted-foreground">Gesamt</dt><dd class="m-0 text-xl font-semibold">{zahl(d.bericht.total)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Zugestellt</dt><dd class="m-0 text-xl font-semibold">{zahl(d.bericht.sent)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Offen</dt><dd class="m-0 text-xl font-semibold">{zahl(d.bericht.pending)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Übersprungen</dt><dd class="m-0 text-xl font-semibold">{zahl(d.bericht.skipped)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Gescheitert</dt><dd class="m-0 text-xl font-semibold">{zahl(d.bericht.failed.length)}</dd></div>
        </dl>
      </section>
      {#if d.bericht.failed.length}
        <section class="mb-6 rounded-xl border p-5" aria-labelledby="fehlschlaege">
          <h2 id="fehlschlaege" class="text-base">Nicht zustellbar</h2>
          {#if d.hinweis}<div class="mb-3"><Meldung art="warnung">{d.hinweis}</Meldung></div>{/if}
          <ul class="m-0 flex list-none flex-col divide-y p-0 text-sm">
            {#each d.bericht.failed as f, i (i)}
              <li class="flex flex-col py-2 sm:flex-row sm:justify-between sm:gap-4"><span class="font-medium break-all">{f.email}</span><span class="text-muted-foreground">{f.grund}</span></li>
            {/each}
          </ul>
        </section>
      {/if}
    {/if}
    <Vorschau id={d.versand.id} betreff={d.versand.betreff} text={d.versand.text} html={d.versand.html ?? ''} mailserverId={d.versand.mailserver?.id ?? null} />
  {/if}
{/if}
