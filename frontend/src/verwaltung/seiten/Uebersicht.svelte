<script lang="ts">
  import { CircleCheck, TriangleAlert } from '@lucide/svelte';
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { anfrage, app, datum, href, prozent, zahl } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import OverviewCharts from '../OverviewCharts.svelte';
  import type { Range, Series } from '../overview-chart';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Letzter = {
    id: number;
    betreff: string;
    zustand: string;
    freigegeben: string | null;
    gesendet: number;
    offen: number;
    fehlgeschlagen: number;
    zustellquote: number | null;
    abmeldequote: number | null;
  };
  const setupTasks = {
    mail_server: { text: 'Richten Sie den Postausgang ein, damit der Newsletter Mails senden kann.', path: '/mail-servers', label: 'Mailserver einrichten' },
    test_email: { text: 'Schicken Sie sich eine Test-Mail über den Mailserver des Standard-Absenders und prüfen Sie Ihr Postfach.', path: '/mail-servers', label: 'Mailserver für Test-Mail öffnen' },
    assistant_test_address: { text: 'Hinterlegen Sie, an wen der Assistent Test-Mails schicken darf.', path: '/settings/sending', label: 'Adresse für Test-Mails eintragen' },
    report_address: { text: 'Legen Sie fest, wer den Bericht nach dem Versand per E-Mail erhält.', path: '/settings/sending', label: 'Adresse für Versandberichte eintragen' },
    backup_passkey: { text: 'Legen Sie einen Passkey auf einem zweiten Gerät an, damit Sie sich auch bei einem Geräteverlust anmelden können.', path: '/account', label: 'Zweiten Passkey hinzufügen' },
  };
  type SetupTask = keyof typeof setupTasks;
  type Daten = {
    angemeldet: number;
    unbestaetigt: number;
    abgemeldet: number;
    bereinigt: number;
    unzustellbar: number;
    letzter_versand: Letzter | null;
    hat_entwurf: boolean;
    heute_gesendet: number;
    warnungen: { art: string; text: string; versand?: number }[];
    setup_tasks?: SetupTask[];
  };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<Daten>('GET', 'overview');
    if (r.status === 200) d = r.daten;
    else fehler = r.fehler;
  }

  // The series of the three charts: one request per range, kept for the large view and for switching back.
  let range = $state<Range>('30d');
  let series = $state<Series | null>(null);
  let seriesError = $state<string | null>(null);
  const cache = new Map<Range, Series>();
  async function fetchSeries(r: Range): Promise<Series> {
    const cached = cache.get(r);
    if (cached) return cached;
    const res = await anfrage<Series>('GET', `overview/series?range=${r}`);
    if (res.status !== 200) throw new Error(res.fehler ?? 'Fehler');
    cache.set(r, res.daten);
    return res.daten;
  }
  async function loadSeries() {
    seriesError = null;
    const wanted = range;
    try {
      const s = await fetchSeries(wanted);
      if (wanted === range) series = s;
    } catch (e) {
      if (wanted === range) seriesError = e instanceof Error ? e.message : 'Fehler';
    }
  }
  function setRange(r: Range) {
    if (r === range) return;
    range = r;
    series = cache.get(r) ?? null;
    loadSeries();
  }
  // Warnings are always one line on top; "Ansehen" opens the list. The line is there with and without warnings,
  // so the page below never moves.
  let warningsOpen = $state(false);
  // "Noch offen" starts as one line so the charts stay in view; the steps open on demand.
  let setupOpen = $state(false);
  const warningLabels: Record<string, string> = {
    angehalten: 'Versand angehalten',
    fehlschlaege: 'Sendungen gescheitert',
    wartet: 'Versand wartet',
    outage: 'Versand stockt',
    mailserver: 'Mailserver fehlt',
    absendername: 'Absendername prüfen',
    grenze: 'Mengengrenze erreicht',
  };
  // The number comes from the warning itself (same text as in the opened list), never from another tile.
  function warningLabel(w: { art: string; text: string }): string {
    if (w.art === 'unzustellbar') {
      const n = w.text.match(/^\d+/)?.[0];
      return n ? `${n} Empfänger nicht erreichbar` : 'Empfänger nicht erreichbar';
    }
    return warningLabels[w.art] ?? 'Hinweis';
  }
  onMount(() => {
    laden();
    loadSeries();
  });

  const kachel = 'rounded-xl border bg-card p-4 sm:p-5';
  // Mit und ohne Versand gleich hoch (mindestens so hoch wie die gefüllte Karte, auch mit den breiteren Schriften der CI), damit die Zeile darunter nicht springt.
  const versandHoehe = 'min-h-[16rem] sm:min-h-[12.25rem]';
  // Beispielwerte für den Platzhalter (Laden.svelte): nur die Länge zählt, sie erscheinen nie als Text.
  const BEISPIEL: Daten = {
    angemeldet: 1234,
    unbestaetigt: 1234,
    abgemeldet: 1234,
    bereinigt: 1234,
    unzustellbar: 1234,
    letzter_versand: {
      id: 0,
      betreff: 'Newsletter der Beispielpraxis',
      zustand: 'fertig verschickt',
      freigegeben: '2026-12-14T10:00:00',
      gesendet: 1234,
      offen: 0,
      fehlgeschlagen: 0,
      zustellquote: 0.99,
      abmeldequote: 0.01,
    },
    hat_entwurf: false,
    heute_gesendet: 1234,
    warnungen: [],
    setup_tasks: [],
  };
</script>

<Kopf titel="Übersicht" text="Wie es um den Newsletter steht.">
  {#snippet aktionen()}
    <div class="inline-flex rounded-md border p-0.5" role="group" aria-label="Zeitraum der Diagramme">
      {#each [['30d', '30 Tage'], ['12m', '12 Monate']] as [r, label] (r)}
        <button
          type="button"
          class="min-h-8 rounded px-3 text-sm {range === r ? 'bg-muted font-medium' : 'text-muted-foreground hover:bg-muted/60'}"
          aria-pressed={range === r}
          data-testid="range-{r}"
          onclick={() => setRange(r as Range)}
        >{label}</button>
      {/each}
    </div>
  {/snippet}
</Kopf>

{#snippet warningLine(warnings: Daten['warnungen'], d: Daten | null)}
  <section class="mb-3" aria-label="Warnungen" data-testid="warnings">
    <div class="flex min-h-9 items-center gap-2 rounded-lg border px-3 text-sm {warnings.length ? 'border-warn/40 bg-warn-soft text-warn' : 'text-muted-foreground'}">
      {#if !d}
        <Skeleton class="h-4 w-40" />
      {:else if warnings.length === 0}
        <CircleCheck size={16} class="shrink-0" aria-hidden="true" /><span>Keine Hinweise</span>
      {:else}
        <TriangleAlert size={16} class="shrink-0" aria-hidden="true" /><span class="min-w-0 truncate"><span class="font-medium">{warnings.length} {warnings.length === 1 ? 'Hinweis' : 'Hinweise'}</span>{#if !warningsOpen}<span class="hidden sm:inline">: {warnings.map((w) => warningLabel(w)).join(' · ')}</span>{/if}</span>
        <button type="button" class="ml-auto shrink-0 font-medium text-brand underline underline-offset-4" aria-expanded={warningsOpen} onclick={() => (warningsOpen = !warningsOpen)}>{warningsOpen ? 'Schließen' : 'Ansehen'}</button>
      {/if}
    </div>
    {#if d && warnings.length && warningsOpen}
      <div class="mt-2 flex flex-col gap-2">
        {#each warnings as w (`${w.art}-${w.versand ?? ''}-${w.text}`)}
          <Meldung art="warnung">
            {w.text}
            {#if w.art === 'absendername' && app.darf('mailserver.verwalten')}
              <a class="ml-1 font-medium underline underline-offset-4" href={href('/senders')}>Zu den Absendern</a>
            {/if}
            {#if w.versand && app.darf('versand.lesen')}
              <a class="ml-1 font-medium underline underline-offset-4" href={href(`/campaigns/${w.versand}`)}>Zum Versand</a>
            {/if}
          </Meldung>
        {/each}
      </div>
    {/if}
  </section>
{/snippet}

{#snippet inhalt(d: Daten, mailServerMissing = false, loadingCharts = false)}
  <!-- Noch gar keine Empfänger: die Nullen treten zurück, der nächste Schritt steht darunter. -->
  {@const zahlfarbe = d.angemeldet + d.unbestaetigt + d.abgemeldet + d.bereinigt === 0 ? 'text-muted-foreground' : ''}
  <h2 class="sr-only">Auf einen Blick</h2>
  <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
    <a class="{kachel} hover:bg-muted" href={href('/recipients?status=angemeldet')}>
      <div class="text-sm text-muted-foreground">Angemeldet</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight {zahlfarbe}" data-testid="zahl-angemeldet"><span class="laden-wert">{zahl(d.angemeldet)}</span></div>
      <div class="mt-1 text-sm text-muted-foreground sm:text-xs">{d.angemeldet === 1 ? 'bekommt' : 'bekommen'} den Newsletter</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/recipients?status=unbestaetigt')}>
      <div class="text-sm text-muted-foreground">Unbestätigt</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight {zahlfarbe}"><span class="laden-wert">{zahl(d.unbestaetigt)}</span></div>
      <div class="mt-1 text-sm text-muted-foreground sm:text-xs">{d.unbestaetigt === 1 ? 'wartet' : 'warten'} auf die Bestätigung</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/recipients?status=abgemeldet')}>
      <div class="text-sm text-muted-foreground">Abgemeldet</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight {zahlfarbe}"><span class="laden-wert">{zahl(d.abgemeldet)}</span></div>
      <div class="mt-1 text-sm text-muted-foreground sm:text-xs">{d.abgemeldet === 1 ? 'bekommt' : 'bekommen'} nichts mehr</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/recipients?status=unzustellbar')}>
      <div class="text-sm text-muted-foreground">Unzustellbar</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight {zahlfarbe}"><span class="laden-wert">{zahl(d.unzustellbar)}</span></div>
      <div class="mt-1 text-sm text-muted-foreground sm:text-xs">letzte Sendung gescheitert</div>
    </a>

    <OverviewCharts
      series={loadingCharts ? null : series}
      error={seriesError}
      retry={loadSeries}
      load={fetchSeries}
      loading={loadingCharts}
      sentBefore={d.letzter_versand != null}
    />
  </div>

  <section class="{kachel} {versandHoehe} mt-3 flex flex-col" aria-labelledby="last-send-title" data-testid="last-send">
    <h2 id="last-send-title" class="m-0 mb-2 text-sm font-medium text-muted-foreground">Letzter Versand</h2>
    {#if d.letzter_versand}
      {@const l = d.letzter_versand}
      <div class="grid gap-4 sm:grid-cols-[1fr_auto]">
        <div class="min-w-0">
          <div class="truncate text-lg font-medium"><span class="laden-wert">{l.betreff}</span></div>
          <div class="text-sm text-muted-foreground">Freigegeben am <span class="laden-wert">{datum(l.freigegeben)} · {l.zustand}</span></div>
          {#if app.darf('versand.lesen')}
            <a class="laden-wert mt-2 inline-block text-sm font-medium text-brand underline-offset-4 hover:underline" href={href(`/campaigns/${l.id}`)}>Bericht ansehen</a>
          {/if}
        </div>
        <dl class="m-0 grid grid-cols-3 gap-4 text-center sm:min-w-80">
          <div><dt class="text-xs text-muted-foreground">Zugestellt</dt><dd class="m-0 text-xl font-semibold"><span class="laden-wert">{zahl(l.gesendet)}</span></dd></div>
          <div><dt class="text-xs text-muted-foreground">Zustellquote</dt><dd class="m-0 text-xl font-semibold"><span class="laden-wert">{prozent(l.zustellquote)}</span></dd></div>
          <div><dt class="text-xs text-muted-foreground">Abmeldequote</dt><dd class="m-0 text-xl font-semibold"><span class="laden-wert">{prozent(l.abmeldequote)}</span></dd></div>
        </dl>
      </div>
    {:else if !d.hat_entwurf}
      <div class="flex flex-col items-start justify-center gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <p class="m-0 font-medium">Noch kein Newsletter verschickt.</p>
          {#if !mailServerMissing}
            <p class="m-0 text-sm text-muted-foreground">Vor dem Versand kommt eine Test-Mail an Sie.</p>
          {/if}
        </div>
        {#if !mailServerMissing && app.darf('versand.bearbeiten')}
          <Button href={href('/drafts/new')}>Ersten Entwurf schreiben</Button>
        {/if}
      </div>
    {:else}
      <p class="m-0 text-sm text-muted-foreground">Noch kein Newsletter freigegeben.{#if app.darf('versand.lesen')}{' '}Geschrieben und freigegeben wird unter <a class="font-medium underline underline-offset-4" href={href('/drafts')}>Entwürfe</a>.{/if}</p>
    {/if}
    <p class="mt-auto border-t pt-2 text-sm text-muted-foreground" data-testid="today-line">Heute versendet: <span class="laden-wert">{zahl(d.heute_gesendet)}</span> {d.heute_gesendet === 1 ? 'Mail' : 'Mails'}<span class="hidden sm:inline">{' · '}</span><span class="block sm:inline">Dauerhaft ausgeschlossen: <span class="laden-wert">{zahl(d.bereinigt)}</span></span></p>
  </section>
{/snippet}

{#snippet setupChecklist(pendingTasks: SetupTask[], first: boolean)}
  <section class={first ? 'mb-3' : 'mt-3'} aria-labelledby="setup-heading">
    <div class="flex min-h-9 flex-wrap items-center gap-x-3 gap-y-1 rounded-lg border bg-card px-3 py-1 text-sm">
      <h2 id="setup-heading" class="m-0 text-sm font-semibold">Noch offen</h2>
      <span class="text-muted-foreground">{pendingTasks.length} {pendingTasks.length === 1 ? 'Schritt' : 'Schritte'}</span>
      {#if !setupOpen && pendingTasks.includes('mail_server')}
        <Button size="sm" href={href(setupTasks.mail_server.path)}>{setupTasks.mail_server.label}</Button>
      {/if}
      <button type="button" class="ml-auto inline-flex min-h-8 shrink-0 items-center font-medium text-brand underline underline-offset-4" aria-expanded={setupOpen} aria-controls="setup-list" onclick={() => (setupOpen = !setupOpen)}>{setupOpen ? 'Zuklappen' : 'Alle anzeigen'}</button>
    </div>
    {#if setupOpen}
      <ul id="setup-list" class="m-0 mt-2 list-none divide-y rounded-xl border bg-card px-4 sm:px-5">
        {#each pendingTasks as task (task)}
          {@const details = setupTasks[task]}
          <li class="py-3 text-sm lg:flex lg:items-center lg:justify-between lg:gap-4 lg:py-1.5">
            <p class="m-0 text-muted-foreground">{details.text}</p>
            {#if task === 'mail_server'}
              <Button class="mt-2 lg:mt-0 lg:shrink-0" href={href(details.path)}>{details.label}</Button>
            {:else}
              <a class="mt-1 inline-flex min-h-8 items-center font-medium lg:mt-0 lg:shrink-0 text-brand underline underline-offset-4" href={href(details.path)}>{details.label}</a>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/snippet}

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !d}
  <div class="page-scroll">{@render warningLine([], null)}<Laden form="kacheln">{@render inhalt(BEISPIEL, false, true)}</Laden></div>
{:else}
  {@const pendingTasks = d.setup_tasks?.filter((task) => Object.hasOwn(setupTasks, task)) ?? []}
  {@const needsMailServer = pendingTasks.includes('mail_server')}
  {@const mailServerMissing = needsMailServer || d.warnungen.some((warning) => warning.art === 'mailserver')}
  {@const warnings = d.warnungen.filter((warning) => warning.art !== 'mailserver' || !needsMailServer)}
  <div class="page-scroll inhalt-ein">
  {@render warningLine(warnings, d)}
  {#if needsMailServer}{@render setupChecklist(pendingTasks, true)}{/if}
  {@render inhalt(d, mailServerMissing)}
  {#if !needsMailServer && pendingTasks.length}{@render setupChecklist(pendingTasks, false)}{/if}

  </div>
{/if}
