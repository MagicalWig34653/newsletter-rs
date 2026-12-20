<script lang="ts">
  import { tagsLabel, type AudienceTag, type TagMatch } from '../audience';
  import { onMount } from 'svelte';
  import { ArrowLeft, Pause, Play } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, geheZu, href, zahl, zeit } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Assign from '../Assign.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import Spalten from '../Spalten.svelte';
  import Vorschau from '../Vorschau.svelte';

  // Bericht eines freigegebenen Newsletters („Versand“): Stand, Zahlen, Nicht zustellbare, Vorschau daneben.
  let { id }: { id: string } = $props();

  type V = { id: number; betreff: string; status: string; zustand: string; angelegt: string; freigegeben: string | null; fertig: string | null; text: string; html: string | null; mailserver: { id: number | null; bezeichnung: string } | null; pause_reason: string | null; tags: AudienceTag[]; tag_match: TagMatch | null };
  type Bericht = { total: number; sent: number; pending: number; skipped: number; failed: { email: string; grund: string }[]; wartet: string | null; outage: string | null };
  type Daten = { versand: V; bericht: Bericht; hinweis: string | null };

  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);

  async function laden() {
    const r = await anfrage<Daten>('GET', `versaende/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      // Ein Entwurf gehört zu den Entwürfen.
      if (r.daten.versand.status === 'draft') return geheZu(`/drafts/${id}`, true);
      d = r.daten;
      fehler = null;
      app.detail = d.versand.betreff;
    } else {
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Versand gibt es nicht.' : r.fehler;
    }
  }

  function erneut() {
    fehler = null;
    void laden();
  }

  onMount(() => {
    // Nach der Freigabe kommt die Meldung („Freigegeben …“) von der Seite davor.
    if (app.meldung) {
      meldung = app.meldung;
      app.meldung = null;
    }
    void laden();
    // Laufender Versand: Fortschritt alle 5 Sekunden neu holen.
    const t = setInterval(() => {
      if (d && (d.versand.status === 'approved' || d.versand.status === 'sending')) void laden();
    }, 5000);
    return () => clearInterval(t);
  });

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

{#snippet back()}
  <a class="page-back mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/campaigns')}><ArrowLeft size={16} aria-hidden="true" />Alle Versände</a>
{/snippet}

{#if fehler && !d}
  {@render back()}
  <Ladefehler text={fehler} {erneut} endgueltig={nichtDa} />
{:else if !d}
  {@render back()}
  <h1 class="mb-6">Versand</h1>
  <div class="page-scroll page-columns"><Laden form="formular" /></div>
{:else}
  {@const b = d}
  <!-- Ein Ausfall beim Nachladen: der letzte Stand bleibt stehen; klappt das Nachladen wieder, verschwindet der Hinweis. -->
  {#if fehler}<div class="mb-4"><Ladefehler text="{fehler} Angezeigt wird der letzte Stand." {erneut} /></div>{/if}
  <div class="page-head mb-6">
    {@render back()}
    <h1 class="min-w-0 break-words" title={d.versand.betreff}>{d.versand.betreff}</h1>
    {#if d.versand.tags.length}<p class="m-0 text-sm">Empfänger: {tagsLabel(d.versand.tags, d.versand.tag_match)}</p>{/if}
    <p class="m-0 text-muted-foreground">{d.versand.zustand.replace(/^freigegeben, /, '')} · freigegeben {zeit(d.versand.freigegeben)}{d.versand.fertig ? ` · beendet ${zeit(d.versand.fertig)}` : ''}</p>
    {#if d.versand.status === 'done' && app.darf('superadmin')}
      <div class="mt-3"><Assign type="campaign" ids={[d.versand.id]} what={`Versand „${d.versand.betreff}“`} ondone={() => geheZu('/campaigns')} /></div>
    {/if}
  </div>

  <!-- "…are being sent" from the release page is outdated once the campaign is done. -->
  {#if meldung && !(meldung.art === 'ok' && d.versand.status === 'done')}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

  <Spalten linksTitel="Bericht">
    {#snippet links()}
      <section class="rounded-xl border p-5" aria-labelledby="fortschritt">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <h2 id="fortschritt" class="m-0 text-base">Fortschritt</h2>
          {#if app.darf('versand.freigeben')}
            {#if b.versand.status === 'approved' || b.versand.status === 'sending'}
              <Button variant="outline" disabled={laeuft} onclick={() => schalten('anhalten')}><Pause size={16} aria-hidden="true" />Anhalten</Button>
            {:else if b.versand.status === 'paused'}
              <Button disabled={laeuft} onclick={() => schalten('fortsetzen')}><Play size={16} aria-hidden="true" />Fortsetzen</Button>
            {/if}
          {/if}
        </div>
        <div class="mt-4 h-2.5 overflow-hidden rounded-full bg-muted" role="progressbar" aria-label="Fortschritt des Versands" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(fortschritt * 100)}>
          <div class="h-full rounded-full bg-brand transition-[width]" style:width="{Math.round(fortschritt * 100)}%"></div>
        </div>
        {#if b.versand.mailserver?.bezeichnung}<p class="m-0 mt-3 text-sm text-muted-foreground">Mailserver: {b.versand.mailserver.bezeichnung}</p>{/if}
        {#if b.versand.pause_reason === 'mail_server_changed'}<div class="mt-4"><Meldung art="warnung">Angehalten: Der Betreiber hat den Mailserver umgestellt und die neuen Angaben mit einer Test-Mail geprüft. Mit „Fortsetzen“ geht der Rest darüber hinaus.</Meldung></div>{/if}
        {#if b.bericht.outage && (b.versand.status === 'approved' || b.versand.status === 'sending')}<div class="mt-4"><Meldung art="warnung">Der Versand stockt. {b.bericht.outage} Neue Versuche laufen von selbst.</Meldung></div>{/if}
        {#if b.bericht.wartet}<div class="mt-4"><Meldung art="warnung">Der Versand wartet. {b.bericht.wartet} Danach läuft er von selbst weiter.</Meldung></div>{/if}
        <dl class="m-0 mt-4 grid grid-cols-2 gap-4 sm:grid-cols-5">
          <div><dt class="text-xs text-muted-foreground">Gesamt</dt><dd class="m-0 text-xl font-semibold">{zahl(b.bericht.total)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Zugestellt</dt><dd class="m-0 text-xl font-semibold">{zahl(b.bericht.sent)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Offen</dt><dd class="m-0 text-xl font-semibold">{zahl(b.bericht.pending)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Übersprungen</dt><dd class="m-0 text-xl font-semibold">{zahl(b.bericht.skipped)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Gescheitert</dt><dd class="m-0 text-xl font-semibold">{zahl(b.bericht.failed.length)}</dd></div>
        </dl>
      </section>
      {#if b.bericht.failed.length}
        <section class="rounded-xl border p-5" aria-labelledby="fehlschlaege">
          <h2 id="fehlschlaege" class="text-base">Nicht zustellbar</h2>
          {#if b.hinweis}<div class="mb-3"><Meldung art="warnung">{b.hinweis}</Meldung></div>{/if}
          <ul class="m-0 flex list-none flex-col divide-y p-0 text-sm">
            {#each b.bericht.failed as f, i (i)}
              <li class="flex flex-col py-2 sm:flex-row sm:justify-between sm:gap-4"><span class="font-medium break-all">{f.email}</span><span class="text-muted-foreground">{f.grund}</span></li>
            {/each}
          </ul>
        </section>
      {/if}
    {/snippet}
    {#snippet rechts()}
      <Vorschau id={b.versand.id} betreff={b.versand.betreff} text={b.versand.text} html={b.versand.html ?? ''} mailserverId={b.versand.mailserver?.id ?? null} />
    {/snippet}
  </Spalten>
{/if}
