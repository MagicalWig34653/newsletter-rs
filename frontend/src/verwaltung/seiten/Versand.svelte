<script lang="ts">
  import type { AudienceTag } from '../audience';
  import { onMount } from 'svelte';
  import { ArrowLeft, Copy, Pause, Pencil, Play, RotateCw, Send } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, geheZu, germanMoment, href, zahl, zeit } from '../api.svelte';
  import PlannedSend from '../PlannedSend.svelte';
  import Laden from '../Laden.svelte';
  import Assign from '../Assign.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import Spalten from '../Spalten.svelte';
  import CampaignStatus from '../CampaignStatus.svelte';
  import StatusIcon from '../StatusIcon.svelte';
  import Vorschau from '../Vorschau.svelte';
  import StatisticsSwitch from '../StatisticsSwitch.svelte';
  import { count, statistics } from '../statistics.svelte';

  // Report of a released newsletter („Versand“): state, numbers, undeliverable ones, preview next to it.
  let { id }: { id: string } = $props();

  type V = { id: number; betreff: string; status: string; zustand: string; angelegt: string; freigegeben: string | null; fertig: string | null; text: string; html: string | null; mailserver: { id: number | null; bezeichnung: string } | null; pause_reason: string | null; tags: AudienceTag[]; tags_label: string | null; scheduled_at: string | null };
  type Bericht = { total: number; sent: number; pending: number; skipped: number; failed: { email: string; grund: string; recipient_id?: number }[]; failed_deleted: number; wartet: string | null; outage: string | null; changed_at: string | null; sent_before_change: number; release_pending: boolean; failed_count: number; unsubscribed: number };
  type Daten = { versand: V; bericht: Bericht; hinweis: string | null };

  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let meldung = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string; tooLate?: boolean } | null>(null);
  let laeuft = $state(false);
  let editing = $state(false);

  async function laden() {
    const r = await anfrage<Daten>('GET', `campaigns/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      // A draft belongs to the drafts.
      if (r.daten.versand.status === 'draft') return geheZu(`/drafts/${id}`, true);
      d = r.daten;
      fehler = null;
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
    // After the release the message („Freigegeben …“) comes from the page before.
    if (app.meldung) {
      meldung = app.meldung;
      app.meldung = null;
    }
    void laden();
    // Running send: fetch the progress again every 5 seconds.
    const t = setInterval(() => {
      if (!editing && d && (d.versand.status === 'approved' || d.versand.status === 'sending')) void laden();
    }, 5000);
    return () => clearInterval(t);
  });

  async function schalten(was: 'pause' | 'resume') {
    laeuft = true;
    meldung = null;
    const r = await anfrage('POST', `campaigns/${id}/${was}`);
    laeuft = false;
    if (r.status === 200) {
      meldung = { art: 'ok', text: was === 'pause' ? 'Versand angehalten.' : 'Versand läuft weiter.' };
      await laden();
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  // A sent campaign stays as it was; its content and audience start a new draft.
  async function copy() {
    laeuft = true;
    meldung = null;
    const r = await anfrage<{ id: number }>('POST', `campaigns/${id}/copy`);
    laeuft = false;
    if (r.status === 200) {
      app.meldung = { art: 'ok', text: 'Als neuer Entwurf übernommen. Der versendete bleibt, wie er war.' };
      geheZu(`/drafts/${r.daten.id}`);
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  const fortschritt = $derived(d && d.bericht.total > 0 ? (d.bericht.sent + d.bericht.failed_count + d.bericht.skipped) / d.bericht.total : 0);
</script>

{#snippet back()}
  <a class="page-back mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/campaigns')}><ArrowLeft size={16} aria-hidden="true" />Alle Versände</a>
{/snippet}

{#snippet buttons(v: V)}
  {#if v.status === 'done' && (app.darf('versand.bearbeiten') || app.darf('superadmin'))}
    {#if app.darf('versand.bearbeiten')}
      <Button variant="outline" size="sm" class="min-h-9" disabled={laeuft} onclick={copy}><Copy size={16} aria-hidden="true" />Als neuen Entwurf übernehmen</Button>
    {/if}
    {#if app.darf('superadmin')}<Assign type="campaign" ids={[v.id]} what={`Versand „${v.betreff}“`} ondone={() => geheZu('/campaigns')} />{/if}
  {/if}
{/snippet}

{#snippet controls(b: Daten)}
          {#if b.versand.status === 'paused'}
            {@const edit = href(`/campaigns/${b.versand.id}/edit`)}
            <div class="flex flex-wrap gap-2">
              {#if b.bericht.release_pending}
                <!-- Changed text goes out only after a test mail of exactly this version. -->
                {#if app.darf('versand.bearbeiten') || app.darf('versand.freigeben')}<Button href={edit}><Send size={16} aria-hidden="true" />Testen und fortsetzen</Button>{/if}
              {:else}
                {#if app.darf('versand.bearbeiten')}<Button variant="outline" href={edit}><Pencil size={16} aria-hidden="true" />Text ändern</Button>{/if}
                {#if app.darf('versand.freigeben')}<Button disabled={laeuft} onclick={() => schalten('resume')}><Play size={16} aria-hidden="true" />Fortsetzen</Button>{/if}
              {/if}
            </div>
          {:else if app.darf('versand.freigeben') && (b.versand.status === 'approved' || b.versand.status === 'sending')}
            <Button variant="outline" disabled={laeuft} onclick={() => schalten('pause')}><Pause size={16} aria-hidden="true" />Anhalten</Button>
          {/if}
{/snippet}

{#snippet notes(b: Daten)}
        {#if b.versand.status === 'paused' && b.bericht.release_pending}<div class="mt-4"><Meldung art="warnung">Der Text wurde geändert. Der Versand läuft erst weiter, wenn eine Test-Mail mit diesem Stand geprüft und ihr Code eingegeben ist.</Meldung></div>{/if}
        {#if b.bericht.changed_at}<p class="m-0 mt-3 text-sm">Text am {zeit(b.bericht.changed_at)} geändert. {b.bericht.sent_before_change === 0 ? 'Bis dahin hatte niemand die Mail bekommen.' : `${zahl(b.bericht.sent_before_change)} ${b.bericht.sent_before_change === 1 ? 'Person hatte' : 'Personen hatten'} die Mail schon in der früheren Fassung.`}</p>{/if}
        {#if b.versand.pause_reason === 'mail_server_changed'}<div class="mt-4"><Meldung art="warnung">Angehalten: Der Betreiber hat den Mailserver umgestellt und die neuen Angaben mit einer Test-Mail geprüft. Mit „Fortsetzen“ geht der Rest darüber hinaus.</Meldung></div>{/if}
        {#if b.bericht.outage && (b.versand.status === 'approved' || b.versand.status === 'sending')}<div class="mt-4"><Meldung art="warnung">Der Versand stockt. {b.bericht.outage} Neue Versuche laufen von selbst.</Meldung></div>{/if}
        {#if b.bericht.wartet}<div class="mt-4"><Meldung art="warnung">Der Versand wartet. {b.bericht.wartet} Danach läuft er von selbst weiter.</Meldung></div>{/if}
{/snippet}

<!-- "Einfach": the report in whole sentences; warnings and the way out of a stopped send stay. -->
{#snippet simple(b: Daten)}
  <div class="page-scroll grid max-w-2xl content-start gap-4" data-testid="simple-report">
    {#if b.versand.scheduled_at && b.versand.status === 'approved'}
      <PlannedSend bind:editing id={b.versand.id} at={b.versand.scheduled_at} recipients={b.bericht.total} server={b.versand.mailserver?.bezeichnung ?? null} onchange={(message) => { meldung = message; void laden(); }} />
    {:else if b.versand.status !== 'done' && b.versand.status !== 'paused' && b.bericht.sent === 0 && b.bericht.failed_count === 0}
      <section class="grid gap-3 rounded-xl border p-5">
        <p class="m-0 text-sm">Noch keine Zahlen. Der Versand hat gerade erst begonnen.</p>
        <div class="flex flex-wrap gap-2"><Button onclick={() => laden()}><RotateCw size={16} aria-hidden="true" />Aktualisieren</Button>{@render controls(b)}</div>
        {@render notes(b)}
      </section>
    {:else}
      <section class="grid gap-2 rounded-xl border p-5">
        {#if b.versand.status === 'done'}
          <p class="m-0 text-lg"><strong>{count(b.bericht.sent)}</strong> {b.bericht.sent === 1 ? 'Person hat' : 'Personen haben'} den Newsletter bekommen.</p>
        {:else}
          <p class="m-0 text-lg">{b.versand.status === 'paused' ? 'Angehalten.' : 'Wird gerade verschickt.'} Bisher {b.bericht.sent === 1 ? 'hat' : 'haben'} <strong>{count(b.bericht.sent)}</strong> von {count(b.bericht.total)} den Newsletter bekommen.</p>
        {/if}
        {#if b.bericht.failed_count}<p class="m-0 text-sm">Bei {count(b.bericht.failed_count)} {b.bericht.failed_count === 1 ? 'Adresse' : 'Adressen'} kam er nicht an.</p>{/if}
        {#if b.bericht.unsubscribed}<p class="m-0 text-sm">{count(b.bericht.unsubscribed)} {b.bericht.unsubscribed === 1 ? 'Person hat' : 'Personen haben'} sich danach abgemeldet.</p>{/if}
        {#if b.versand.scheduled_at && b.versand.status === 'paused'}<p class="m-0 text-sm">Geplant {germanMoment(b.versand.scheduled_at)}. Bis „Fortsetzen“ geht nichts raus.</p>{/if}
        {#if b.versand.status !== 'done'}<div class="mt-1 flex flex-wrap gap-2 empty:hidden">{@render controls(b)}</div>{/if}
        {@render notes(b)}
      </section>
      {#if b.versand.status === 'done'}<p class="m-0 text-sm text-muted-foreground">Sie müssen nichts tun.</p>{/if}
    {/if}
  </div>
{/snippet}

{#if fehler && !d}
  {@render back()}
  <div class="report-head mb-6"><h1>Versand</h1><div class="switch"><StatisticsSwitch /></div></div>
  <Ladefehler text={statistics.simple && !nichtDa ? 'Der Bericht konnte nicht geladen werden. Der Versand ist davon nicht betroffen.' : fehler} {erneut} endgueltig={nichtDa} />
{:else if !d}
  {@render back()}
  <div class="report-head mb-6"><h1>Versand</h1><div class="switch"><StatisticsSwitch /></div></div>
  <div class="page-scroll page-columns">{#if statistics.simple}<div class="max-w-2xl"><Laden form="liste" rows={1} /></div>{:else}<Laden form="formular" />{/if}</div>
{:else}
  {@const b = d}
  <!-- From the count: the simple view gets no addresses. -->
  {@const failed = b.bericht.failed_count}
  <!-- An outage while reloading: the last state stays; once reloading works again, the note disappears. -->
  {#if fehler}<div class="mb-4"><Ladefehler text="{fehler} Angezeigt wird der letzte Stand." {erneut} /></div>{/if}
  <!-- Head of both views. Wide: back link, state and buttons on top, below them the title with the switch at the
       right. On a phone everything in a row below each other, the switch right below the title. -->
  <div class="report-head mb-6">
    {@render back()}
    <h1 title={d.versand.betreff}>{d.versand.betreff}</h1>
    <div class="switch"><StatisticsSwitch /></div>
    <div class="state">
      {#if d.versand.tags.length}<p class="m-0 text-sm">Empfänger: {d.versand.tags_label}</p>{/if}
      <p class="m-0 flex flex-wrap items-baseline gap-x-2 gap-y-1 text-sm text-muted-foreground">
        <span data-testid="zustand">
          <CampaignStatus status={b.versand.status} word={b.versand.scheduled_at && b.versand.status === 'approved' ? 'geplant' : b.versand.zustand.replace(/^freigegeben, /, '')} sent={b.bericht.sent} {failed} />
        </span>
        <span>· freigegeben {zeit(b.versand.freigegeben)}{b.versand.fertig ? ` · beendet ${zeit(b.versand.fertig)}` : ''}</span>
      </p>
    </div>
    <div class="buttons">{@render buttons(d.versand)}</div>
  </div>

  <!-- "…are being sent" from the release page is outdated once the campaign is done. -->
  {#if meldung && !(meldung.art === 'ok' && d.versand.status === 'done')}<div class="mb-4"><!-- A late change was answered while it was still going out: once done, there is nothing left to stop. -->
    <Meldung art={meldung.art}>{meldung.tooLate && d.versand.status === 'done' ? 'Der Versand ist schon abgeschlossen. Zeit ändern und Abbrechen gehen nicht mehr.' : meldung.text}</Meldung></div>{/if}

  {#if statistics.simple}
    {@render simple(d)}
  {:else}
  <Spalten linksTitel="Bericht">
    {#snippet links()}
      {#if b.versand.scheduled_at && b.versand.status === 'approved'}
        <PlannedSend bind:editing id={b.versand.id} at={b.versand.scheduled_at} recipients={b.bericht.total} server={b.versand.mailserver?.bezeichnung ?? null} onchange={(message) => { meldung = message; void laden(); }} />
      {:else}
      <section class="rounded-xl border p-5" aria-labelledby="fortschritt">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <h2 id="fortschritt" class="m-0 text-base">Fortschritt</h2>
          {@render controls(b)}
        </div>
        {#if b.versand.scheduled_at}<p class="m-0 mt-3 text-sm">Geplant {germanMoment(b.versand.scheduled_at)}. Bis „Fortsetzen“ geht nichts raus.</p>{/if}
        <div class="mt-4 h-3.5 overflow-hidden rounded-[7px] bg-muted" role="progressbar" aria-label="Fortschritt des Versands" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(fortschritt * 100)}>
          <div class="h-full rounded-[7px] bg-chart-1 transition-[width]" style:width="{Math.round(fortschritt * 100)}%"></div>
        </div>
        {@render notes(b)}
        {#if b.versand.mailserver?.bezeichnung}<p class="m-0 mt-3 text-sm text-muted-foreground">Mailserver: {b.versand.mailserver.bezeichnung}</p>{/if}
        <dl class="m-0 mt-4 grid grid-cols-2 gap-4 sm:grid-cols-5">
          <div><dt class="text-xs text-muted-foreground">Gesamt</dt><dd class="figure m-0 mt-1 text-[26px]">{zahl(b.bericht.total)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Zugestellt</dt><dd class="figure m-0 mt-1 text-[26px] text-key" data-testid="delivered-figure">{zahl(b.bericht.sent)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Offen</dt><dd class="figure m-0 mt-1 text-[26px]">{zahl(b.bericht.pending)}</dd></div>
          <div><dt class="text-xs text-muted-foreground">Übersprungen</dt><dd class="figure m-0 mt-1 text-[26px]">{zahl(b.bericht.skipped)}</dd></div>
          <div>
            <dt class="flex items-center gap-1 text-xs text-muted-foreground">
              {#if failed}<StatusIcon status="failed" size={14} />{/if}Gescheitert
            </dt>
            <dd class="figure m-0 mt-1 text-[26px] {failed ? 'text-destructive' : ''}">{zahl(failed)}</dd>
          </div>
        </dl>
      </section>
      {/if}
      {#if failed}
        <section class="rounded-xl border p-5" aria-labelledby="fehlschlaege">
          <h2 id="fehlschlaege" class="text-base">Nicht zustellbar</h2>
          {#if b.hinweis}<div class="mb-3"><Meldung art="warnung">{b.hinweis}</Meldung></div>{/if}
          <ul class="m-0 flex list-none flex-col divide-y p-0 text-sm">
            {#each b.bericht.failed as f, i (i)}
              <li class="flex flex-col py-2 sm:flex-row sm:justify-between sm:gap-4">
                {#if f.recipient_id}
                  <!-- On the phone the link is as tall as a finger needs. -->
                  <a class="-my-2 py-3 font-medium break-all underline underline-offset-2 sm:my-0 sm:max-w-1/2 sm:shrink-0 sm:py-0" href={href(`/recipients/${f.recipient_id}`)}>{f.email}</a>
                {:else}
                  <span class="font-medium break-all sm:max-w-1/2 sm:shrink-0">{f.email}</span>
                {/if}
                <span class="text-muted-foreground">{f.grund}</span>
              </li>
            {/each}
          </ul>
          {#if b.bericht.failed_deleted}
            <p class="m-0 pt-2 text-sm text-muted-foreground">{b.bericht.failed_deleted === 1 ? `Eine ${b.bericht.failed.length ? 'weitere ' : ''}nicht erreichbare Adresse wurde inzwischen gelöscht.` : `${zahl(b.bericht.failed_deleted)} ${b.bericht.failed.length ? 'weitere ' : ''}nicht erreichbare Adressen wurden inzwischen gelöscht.`}</p>
          {/if}
        </section>
      {/if}
    {/snippet}
    {#snippet rechts()}
      <Vorschau id={b.versand.id} betreff={b.versand.betreff} text={b.versand.text} html={b.versand.html ?? ''} mailserverId={b.versand.mailserver?.id ?? null} />
    {/snippet}
  </Spalten>
  {/if}
{/if}

<style>
  .report-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: 1rem;
    row-gap: 0.5rem;
  }
  .report-head > :global(.page-back),
  .report-head > .state,
  .report-head > .buttons,
  .report-head > h1 {
    flex-basis: 100%;
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .switch:empty,
  .buttons:empty {
    display: none;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  @media (min-width: 768px) {
    .report-head > :global(.page-back) {
      flex-basis: auto;
      order: -4;
    }
    .report-head > .state {
      flex-basis: auto;
      order: -3;
    }
    .report-head > .buttons {
      flex-basis: auto;
      order: -2;
      margin-left: auto;
    }
    /* Ends the top row. */
    .report-head::before {
      content: '';
      order: -1;
      flex-basis: 100%;
    }
    .report-head > h1 {
      flex: 1 1 0;
    }
  }
</style>
