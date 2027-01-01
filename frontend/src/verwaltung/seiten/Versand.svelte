<script lang="ts">
  import type { AudienceTag } from '../audience';
  import { onMount } from 'svelte';
  import { ArrowLeft, ChevronDown, Copy, Pause, Pencil, Play, RotateCw, Send } from '@lucide/svelte';
  import MoreMenu from '../MoreMenu.svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, geheZu, germanMoment, href, zahl, zeit } from '../api.svelte';
  import PlannedSend from '../PlannedSend.svelte';
  import Laden from '../Laden.svelte';
  import Assign from '../Assign.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import CampaignStatus from '../CampaignStatus.svelte';
  import StatusIcon from '../StatusIcon.svelte';
  import Vorschau from '../Vorschau.svelte';
  import StatisticsSwitch from '../StatisticsSwitch.svelte';
  import ResendDialog, { type Resend } from '../ResendDialog.svelte';
  import { count, statistics } from '../statistics.svelte';

  // A released newsletter („Versand“): its state and the one thing to do with it, the numbers that are not zero,
  // undeliverable ones and the mail below; what is needed seldom stands in "⋯" (card BB05585F).
  let { id }: { id: string } = $props();

  type V = { id: number; betreff: string; status: string; zustand: string; angelegt: string; freigegeben: string | null; fertig: string | null; text: string; html: string | null; mailserver: { id: number | null; bezeichnung: string } | null; pause_reason: string | null; tags: AudienceTag[]; tags_label: string | null; scheduled_at: string | null };
  type Bericht = { total: number; sent: number; pending: number; skipped: number; failed: { email: string; grund: string; group: Group; recipient_id?: number }[]; failed_deleted: number; wartet: string | null; outage: string | null; changed_at: string | null; sent_before_change: number; release_pending: boolean; failed_count: number; unsubscribed: number };
  type Daten = { versand: V; bericht: Bericht; hinweis: string | null; resend: Resend | null };
  type Group = 'not_delivered' | 'unclear' | 'dead';
  const groups: { key: Group; title: string; about: string }[] = [
    { key: 'not_delivered', title: 'Sicher nicht angekommen', about: 'Der Mailserver hat abgelehnt oder war nicht zu erreichen.' },
    { key: 'unclear', title: 'Unklar', about: 'Die Verbindung brach ab oder die Antwort war unverständlich. Die Mail kann angekommen sein.' },
    { key: 'dead', title: 'Adresse funktioniert nicht', about: 'Endgültig abgewiesen oder zurückgekommen. Dorthin wird nicht noch einmal gesendet.' },
  ];
  let asking = $state(false);

  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let meldung = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string; tooLate?: boolean } | null>(null);
  let laeuft = $state(false);
  let editing = $state(false);
  // The mail and the single numbers of a send that is not finished are folded.
  let mailOpen = $state(false);
  let numbersOpen = $state(false);
  let form = $state<'html' | 'text' | null>(null);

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

  async function sentAgain(recipients: number) {
    meldung = { art: 'ok', text: `Wird noch einmal an ${recipients === 1 ? '1 Person' : `${zahl(recipients)} Personen`} gesendet.` };
    await laden();
  }

  // A sent campaign stays as it was; its content and audience start a new draft.
  async function copy() {
    laeuft = true;
    meldung = null;
    const r = await anfrage<{ id: number }>('POST', `campaigns/${id}/copy`);
    laeuft = false;
    if (r.status === 200) {
      app.meldung = { art: 'ok', text: 'Als neuer Entwurf übernommen. Der gesendete bleibt, wie er war.' };
      geheZu(`/drafts/${r.daten.id}`);
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  const fortschritt = $derived(d && d.bericht.total > 0 ? (d.bericht.sent + d.bericht.failed_count + d.bericht.skipped) / d.bericht.total : 0);
  // From the count: the simple view gets no addresses.
  const failedCount = $derived(d?.bericht.failed_count ?? 0);
  const planned = $derived(!!d?.versand.scheduled_at && d.versand.status === 'approved');
  const done = $derived(d?.versand.status === 'done');
</script>

{#snippet back()}
  <a class="page-back mb-3 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground pointer-coarse:min-h-11" href={href('/campaigns')}><ArrowLeft size={16} aria-hidden="true" />Versände</a>
{/snippet}

{#snippet numbers(b: Daten, all: boolean)}
  {@const rows = [['Gesamt', b.bericht.total, false], ['Offen', b.bericht.pending, false], ['Übersprungen', b.bericht.skipped, false], ['Gescheitert', failedCount, failedCount > 0]] as const}
  {@const shown = rows.filter(([name, n]) => all || (name !== 'Gesamt' && n > 0))}
  {#if shown.length}
    <dl class="m-0 mt-3 flex flex-wrap gap-x-8 gap-y-3">
      {#each shown as [name, n, bad] (name)}
        <div><dt class="flex items-center gap-1 text-xs text-muted-foreground">{#if bad}<StatusIcon status="failed" size={14} />{/if}{name}</dt><dd class="figure m-0 mt-1 text-[26px] {bad ? 'text-destructive' : ''}">{zahl(n)}</dd></div>
      {/each}
    </dl>
  {/if}
{/snippet}

{#snippet fold(label: string, open: boolean, toggle: () => void)}
  <button type="button" class="flex w-full cursor-pointer items-center justify-between gap-2 border-0 border-t bg-transparent py-2 text-left text-sm underline underline-offset-4 pointer-coarse:min-h-11" aria-expanded={open} onclick={toggle}>{label}<ChevronDown size={16} class="shrink-0 {open ? 'rotate-180' : ''}" aria-hidden="true" /></button>
{/snippet}

<!-- The one thing to do with this send. -->
{#snippet controls(b: Daten)}
  {#if b.versand.status === 'done'}
    {@const again = b.resend?.allowed ? b.resend : null}
    <div class="mt-3 flex flex-wrap gap-2">
      {#if again}
        <Button class="h-auto min-h-11 whitespace-normal py-2 max-sm:w-full" onclick={() => (asking = true)}><RotateCw size={16} aria-hidden="true" />{again.not_delivered === 0 ? 'Unklare prüfen' : again.not_delivered === 1 ? 'An 1 nicht erreichte Person senden' : `An die ${zahl(again.not_delivered)} nicht Erreichten senden`}</Button>
      {/if}
      {#if app.darf('versand.bearbeiten')}
        <Button variant={again ? 'outline' : 'default'} class="h-auto min-h-11 whitespace-normal py-2 max-sm:w-full" disabled={laeuft} onclick={copy}><Copy size={16} aria-hidden="true" />Als neuen Entwurf übernehmen</Button>
      {/if}
    </div>
    {#if b.resend && !b.resend.allowed}<p class="m-0 mt-3 text-sm text-muted-foreground">Noch einmal an die nicht Erreichten senden darf eine Person mit dem Recht „Versand freigeben“.</p>{/if}
  {:else if b.versand.status === 'paused'}
    {@const edit = href(`/campaigns/${b.versand.id}/edit`)}
    <div class="mt-3 flex flex-wrap gap-2">
      {#if b.bericht.release_pending}
        <!-- Changed text goes out only after a test mail of exactly this version. -->
        {#if app.darf('versand.bearbeiten') || app.darf('versand.freigeben')}<Button class="max-lg:h-11" href={edit}><Send size={16} aria-hidden="true" />Testen und fortsetzen</Button>{/if}
      {:else}
        {#if app.darf('versand.bearbeiten')}<Button variant="outline" class="max-lg:h-11" href={edit}><Pencil size={16} aria-hidden="true" />Text ändern</Button>{/if}
        {#if app.darf('versand.freigeben')}<Button class="max-lg:h-11" disabled={laeuft} onclick={() => schalten('resume')}><Play size={16} aria-hidden="true" />Fortsetzen</Button>{/if}
      {/if}
    </div>
  {:else if app.darf('versand.freigeben')}
    <Button variant="outline" class="mt-3 max-lg:h-11" disabled={laeuft} onclick={() => schalten('pause')}><Pause size={16} aria-hidden="true" />Anhalten</Button>
  {:else}
    <p class="m-0 mt-3 text-sm text-muted-foreground">Anhalten darf eine Person mit dem Recht „Versand freigeben“.</p>
  {/if}
  {#if b.versand.scheduled_at && b.versand.status !== 'done'}<p class="m-0 mt-3 text-sm">Geplant {germanMoment(b.versand.scheduled_at)}. Bis „Fortsetzen“ geht nichts raus.</p>{/if}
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
  <div class="grid grid-cols-1 content-start gap-4" data-testid="simple-report">
    {#if planned}
      <PlannedSend bind:editing id={b.versand.id} at={b.versand.scheduled_at!} recipients={b.bericht.total} onchange={(message) => { meldung = message; void laden(); }} />
    {:else if !done && b.versand.status !== 'paused' && b.bericht.sent === 0 && b.bericht.failed_count === 0}
      <section class="rounded-xl border p-5">
        <p class="m-0 text-sm">Noch keine Zahlen. Der Versand hat gerade erst begonnen.</p>
        <div class="mt-3"><Button variant="outline" class="max-lg:h-11" onclick={() => laden()}><RotateCw size={16} aria-hidden="true" />Aktualisieren</Button></div>
        {@render controls(b)}
        {@render notes(b)}
      </section>
    {:else}
      {@const unclear = b.bericht.failed.filter((f) => f.group === 'unclear').length}
      {@const missed = failedCount - unclear}
      <section class="rounded-xl border p-5">
        {#if done}
          <p class="m-0 text-lg"><strong>{count(b.bericht.sent)}</strong> {b.bericht.sent === 1 ? 'Person hat' : 'Personen haben'} den Newsletter bekommen.</p>
        {:else}
          <p class="m-0 text-lg">{b.versand.status === 'paused' ? 'Angehalten.' : 'Wird gerade gesendet.'} Bisher {b.bericht.sent === 1 ? 'hat' : 'haben'} <strong>{count(b.bericht.sent)}</strong> von {count(b.bericht.total)} den Newsletter bekommen.</p>
        {/if}
        {#if missed}<p class="m-0 mt-2 text-sm">Bei {count(missed)} {missed === 1 ? 'Adresse' : 'Adressen'} kam er nicht an{unclear ? `, bei ${zahl(unclear)} ist das unklar` : ''}.</p>
        {:else if unclear}<p class="m-0 mt-2 text-sm">Bei {count(unclear)} {unclear === 1 ? 'Adresse' : 'Adressen'} ist unklar, ob er ankam.</p>{/if}
        {#if b.bericht.unsubscribed}<p class="m-0 mt-2 text-sm">{count(b.bericht.unsubscribed)} {b.bericht.unsubscribed === 1 ? 'Person hat' : 'Personen haben'} sich danach abgemeldet.</p>{/if}
        {@render controls(b)}
        {@render notes(b)}
      </section>
      {#if done && !b.resend}<p class="m-0 text-sm text-muted-foreground">Sie müssen nichts tun.</p>{/if}
    {/if}
  </div>
{/snippet}

<div class="page-scroll mx-auto flex w-full max-w-[880px] flex-col">
{#if fehler && !d}
  <div>{@render back()}</div>
  <div class="mb-4 flex flex-wrap items-center justify-between gap-3"><h1>Versand</h1><StatisticsSwitch /></div>
  <Ladefehler text={statistics.simple && !nichtDa ? 'Der Bericht konnte nicht geladen werden. Der Versand ist davon nicht betroffen.' : fehler} {erneut} endgueltig={nichtDa} />
{:else if !d}
  <div>{@render back()}</div>
  <div class="mb-4 flex flex-wrap items-center justify-between gap-3"><h1>Versand</h1><StatisticsSwitch /></div>
  <Laden form={statistics.simple ? 'liste' : 'formular'} rows={1} />
{:else}
  {@const b = d}
  <!-- An outage while reloading: the last state stays; once reloading works again, the note disappears. -->
  {#if fehler}<div class="mb-4"><Ladefehler text="{fehler} Angezeigt wird der letzte Stand." {erneut} /></div>{/if}
  <div>{@render back()}</div>
  <div class="mb-4 flex flex-wrap items-start gap-x-3 gap-y-2">
    <div class="min-w-0 flex-1">
      <h1 class="min-w-0 break-words" title={d.versand.betreff}>{d.versand.betreff}</h1>
      {#if d.versand.tags.length}<p class="m-0 text-sm">Empfänger: {d.versand.tags_label}</p>{/if}
    </div>
    <MoreMenu>
      <p class="m-0 px-3 py-1.5 text-xs text-muted-foreground" data-testid="send-facts">
        Freigegeben {zeit(d.versand.freigegeben)}{#if d.versand.mailserver?.bezeichnung}<br />Mailserver: {d.versand.mailserver.bezeichnung}{/if}
      </p>
      {#if done}
        {#if !statistics.simple}<button type="button" aria-pressed={form === 'text'} onclick={() => (form = form === 'text' ? 'html' : 'text')}>{form === 'text' ? 'Vorschau als HTML' : 'Vorschau als Text'}</button>{/if}
        {#if app.darf('superadmin')}<Assign type="campaign" ids={[d.versand.id]} what={`Versand „${d.versand.betreff}“`} ondone={() => geheZu('/campaigns')} />{/if}
      {/if}
    </MoreMenu>
    {#if statistics.mayDetail}<div class="max-sm:w-full"><StatisticsSwitch /></div>{/if}
  </div>

  <!-- "…are being sent" from the release page is outdated once the campaign is done. -->
  {#if meldung && !(meldung.art === 'ok' && d.versand.status === 'done')}<div class="mb-4"><!-- A late change was answered while it was still going out: once done, there is nothing left to stop. -->
    <Meldung art={meldung.art}>{meldung.tooLate && d.versand.status === 'done' ? 'Der Versand ist schon abgeschlossen. Zeit ändern und Abbrechen gehen nicht mehr.' : meldung.text}</Meldung></div>{/if}

  {#if statistics.simple}
    {@render simple(b)}
  {:else}
  <div class="flex flex-col gap-4">
    {#if planned}
      <PlannedSend bind:editing id={b.versand.id} at={b.versand.scheduled_at!} recipients={b.bericht.total} onchange={(message) => { meldung = message; void laden(); }} />
    {:else}
      <section class="rounded-xl border p-5" aria-label="Fortschritt">
        <h2 class="figure m-0 text-[28px] leading-tight">
          {#if done}<span class="text-key" data-testid="delivered-figure">{zahl(b.bericht.sent)}</span> von {zahl(b.bericht.total)} zugestellt
          {:else}{b.versand.status === 'paused' ? 'Angehalten' : 'Wird gesendet'}: <span class="text-key" data-testid="delivered-figure">{zahl(b.bericht.sent)}</span> von {zahl(b.bericht.total)}{/if}
        </h2>
        <p class="m-0 mt-1 text-sm text-muted-foreground" data-testid="zustand">
          <CampaignStatus status={b.versand.status} word={done ? `fertig gesendet am ${zeit(b.versand.fertig)}` : b.versand.zustand.replace(/^freigegeben, /, '')} sent={b.bericht.sent} failed={failedCount} />
        </p>
        {#if !done}
          <div class="mt-3 h-3.5 overflow-hidden rounded-[7px] bg-muted" role="progressbar" aria-label="Fortschritt des Versands" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(fortschritt * 100)}>
            <div class="h-full rounded-[7px] bg-chart-1 transition-[width]" style:width="{Math.round(fortschritt * 100)}%"></div>
          </div>
        {/if}
        {@render controls(b)}
        {@render notes(b)}
        {#if done}
          {@render numbers(b, false)}
        {:else}
          <div class="mt-3">
            {@render fold('Einzelzahlen', numbersOpen, () => (numbersOpen = !numbersOpen))}
            {#if numbersOpen}{@render numbers(b, true)}{/if}
          </div>
        {/if}
      </section>
    {/if}
    {#if failedCount}
      <section class="rounded-xl border p-5" aria-labelledby="fehlschlaege">
        <h2 id="fehlschlaege" class="text-base">{b.bericht.failed.some((f) => f.group === 'unclear') ? 'Nicht zugestellt oder unklar' : 'Nicht zustellbar'}</h2>
          {#each groups as group (group.key)}
            {@const rows = b.bericht.failed.filter((f) => f.group === group.key)}
            {#if rows.length}
              <div class="mt-3 first-of-type:mt-1" data-testid="group-{group.key}">
                <h3 class="m-0 text-sm font-semibold">{group.title} ({zahl(rows.length)})</h3>
                <p class="m-0 text-sm text-muted-foreground">{group.about}</p>
                <ul class="m-0 flex list-none flex-col divide-y p-0 text-sm">
                  {#each rows as f, i (i)}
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
                {#if group.key === 'dead' && b.hinweis}<div class="mt-2"><Meldung art="warnung">{b.hinweis}</Meldung></div>{/if}
              </div>
            {/if}
          {/each}
          {#if b.bericht.failed_deleted}
            <p class="m-0 pt-2 text-sm text-muted-foreground">{b.bericht.failed_deleted === 1 ? `Eine ${b.bericht.failed.length ? 'weitere ' : ''}nicht erreichbare Adresse wurde inzwischen gelöscht.` : `${zahl(b.bericht.failed_deleted)} ${b.bericht.failed.length ? 'weitere ' : ''}nicht erreichbare Adressen wurden inzwischen gelöscht.`}</p>
          {/if}
        </section>
    {/if}
    {#if !done}
      <div>
        {@render fold('Vorschau der Mail', mailOpen, () => (mailOpen = !mailOpen))}
      </div>
    {/if}
    {#if done || mailOpen}
      <Vorschau id={b.versand.id} betreff={b.versand.betreff} text={b.versand.text} html={b.versand.html ?? ''} mailserverId={b.versand.mailserver?.id ?? null} bind:wahl={form} switchable={!done} />
    {/if}
  </div>
  {/if}
  {#if b.resend?.allowed}<ResendDialog bind:open={asking} id={b.versand.id} resend={b.resend} onsent={sentAgain} />{/if}
{/if}
</div>
