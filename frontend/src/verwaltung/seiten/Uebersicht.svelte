<script lang="ts">
  import { CircleCheck, Clock, LogOut, Send, TriangleAlert, UserRound } from '@lucide/svelte';
  import { onMount, untrack } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { anfrage, app, href, prozent, zahl, zeit } from '../api.svelte';
  import Envelope from '../Envelope.svelte';
  import Kopf from '../Kopf.svelte';
  import SimpleOverview from '../SimpleOverview.svelte';
  import { statistics } from '../statistics.svelte';
  import OverviewCharts from '../OverviewCharts.svelte';
  import type { Range, Series } from '../overview-chart';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Letzter = {
    id: number;
    betreff: string;
    status: string;
    zustand: string;
    freigegeben: string | null;
    gesendet: number;
    offen: number;
    fehlgeschlagen: number;
    zustellquote: number | null;
    abmeldequote: number | null;
    unsubscribed: number;
  };
  const setupTasks = {
    mail_server: { text: 'Richten Sie den Postausgang ein, damit der Newsletter Mails senden kann.', path: '/mail-servers', label: 'Mailserver einrichten' },
    test_email: { text: 'Schicken Sie sich eine Test-Mail über den Mailserver des Standard-Absenders und prüfen Sie Ihr Postfach.', path: '/mail-servers', label: 'Mailserver für Test-Mail öffnen' },
    assistant_test_address: { text: 'Hinterlegen Sie, an wen der Assistent Test-Mails schicken darf.', path: '/settings/sending', label: 'Adresse für Test-Mails eintragen' },
    report_address: { text: 'Legen Sie fest, wer den Bericht nach dem Versand per E-Mail erhält.', path: '/settings/sending', label: 'Adresse für Versandberichte eintragen' },
    backup_passkey: { text: 'Legen Sie einen Passkey auf einem zweiten Gerät an, damit Sie sich auch bei einem Geräteverlust anmelden können.', path: '/account', label: 'Zweiten Passkey hinzufügen' },
  };
  type SetupTask = keyof typeof setupTasks;
  type Notice = { art: string; text: string; versand?: number };
  type Daten = {
    angemeldet: number;
    unbestaetigt: number;
    abgemeldet: number;
    bereinigt: number;
    unzustellbar: number;
    letzter_versand: Letzter | null;
    next_send: Pick<Letzter, 'id' | 'betreff' | 'zustand'> | null;
    hat_entwurf: boolean;
    heute_gesendet: number;
    new_subscribers_30d: number;
    warnungen: Notice[];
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

  // The series of the charts: one request per range, kept for the large view and for switching back.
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
    // The course over time belongs to the detailed statistics; the server refuses it otherwise.
    if (statistics.simple) return;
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
  let charts = $state<OverviewCharts | null>(null);
  // Warnings and a send that is running are always one line on top; "Ansehen" opens the list. The line is there with and without warnings,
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
    running: 'Versand läuft',
  };
  // The number comes from the warning itself (same text as in the opened list), never from another tile.
  function warningLabel(w: { art: string; text: string }): string {
    if (w.art === 'unzustellbar') {
      const n = w.text.match(/^\d+/)?.[0];
      return n ? `${n} Empfänger nicht erreichbar` : 'Empfänger nicht erreichbar';
    }
    return warningLabels[w.art] ?? 'Hinweis';
  }
  /** A send that is on its way right now stands in the same line as the warnings, before them. */
  function notices(d: Daten, warnings: Notice[]): Notice[] {
    const l = d.letzter_versand;
    if (l?.status !== 'sending' || !l.offen || warnings.some((w) => w.versand === l.id)) return warnings;
    return [{ art: 'running', text: `„${l.betreff}“ wird gerade verschickt.`, versand: l.id }, ...warnings];
  }
  onMount(laden);
  // Also on switching to "Ausführlich", when the charts have nothing yet.
  $effect(() => {
    if (!statistics.simple) untrack(() => void loadSeries());
  });

  // An installation nobody has named yet is called "Standard"; that is no sender.
  const sender = $derived(app.sitzung?.mandant.name === 'Standard' ? '' : app.sitzung?.mandant.name);
  const card = 'rounded-xl border bg-card dark:border-transparent';
  const notice = 'flex min-h-[62px] items-center gap-2.5 rounded-xl border bg-card dark:border-transparent py-2 pr-5 pl-3.5';
  const subject = 'm-0 font-heading text-[22px] leading-[1.2] font-bold';
  // As high with a send as without one, so the line below stays where it is.
  const sendCard = 'min-h-[360px] sm:min-h-[224px] xl:min-h-[161px]';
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
      status: 'done',
      zustand: 'fertig verschickt',
      freigegeben: '2026-12-14T10:00:00',
      gesendet: 1234,
      offen: 0,
      fehlgeschlagen: 0,
      zustellquote: 0.99,
      abmeldequote: 0.01,
      unsubscribed: 12,
    },
    next_send: null,
    hat_entwurf: false,
    heute_gesendet: 1234,
    new_subscribers_30d: 123,
    warnungen: [],
    setup_tasks: [],
  };
</script>

<Kopf titel="Übersicht" text="Wie es um den Newsletter steht." statistics>
  {#snippet aktionen()}
    {#if !statistics.simple}
      <div class="segmented" role="group" aria-label="Zeitraum der Diagramme">
        {#each [['30d', '30 Tage'], ['12m', '12 Monate']] as [r, label] (r)}
          <button type="button" aria-pressed={range === r} data-testid="range-{r}" onclick={() => setRange(r as Range)}>{label}</button>
        {/each}
      </div>
    {/if}
    {#if app.darf('versand.bearbeiten')}
      <!-- Without a mail server, setting one up is the main action of the page. -->
      <Button variant={d?.setup_tasks?.includes('mail_server') ? 'outline' : 'default'} class="max-lg:h-11 max-sm:flex-1" href={href('/drafts/new')}>Neuer Entwurf</Button>
    {/if}
  {/snippet}
</Kopf>

{#snippet noticeIcon(Icon: typeof Send, tone = 'text-key')}
  <span class="flex size-[38px] shrink-0 items-center justify-center rounded-md bg-muted {tone}"><Icon size={19} aria-hidden="true" /></span>
{/snippet}

{#snippet noticeLine(list: Notice[], d: Daten | null)}
  <section class="mb-4" aria-label="Warnungen" data-testid="warnings">
    <div class={notice}>
      {#if !d}
        <Skeleton class="size-[38px] shrink-0 rounded-md" /><Skeleton class="h-4 w-40" />
      {:else if list.length === 0}
        {@render noticeIcon(CircleCheck, 'text-muted-foreground')}<span class="text-muted-foreground">Keine Hinweise</span>
      {:else if list.length === 1 && list[0].art === 'running'}
        {@render noticeIcon(Send)}<span class="min-w-0">{list[0].text}</span>
        {#if app.darf('versand.lesen')}<a class="quiet-link ml-auto shrink-0" href={href(`/campaigns/${list[0].versand}`)}>Ansehen</a>{/if}
      {:else}
        {@render noticeIcon(TriangleAlert)}<span class="min-w-0 sm:truncate"><span class="font-semibold">{list.length} {list.length === 1 ? 'Hinweis' : 'Hinweise'}</span>{#if !warningsOpen}<span class="hidden sm:inline">{': '}</span><span class="line-clamp-1 text-sm text-muted-foreground sm:inline sm:text-[length:inherit] sm:text-inherit">{list.map((w) => warningLabel(w)).join(' · ')}</span>{/if}</span>
        <button type="button" class="quiet-link ml-auto shrink-0" aria-expanded={warningsOpen} onclick={() => (warningsOpen = !warningsOpen)}>{warningsOpen ? 'Schließen' : 'Ansehen'}</button>
      {/if}
    </div>
    {#if d && list.length && warningsOpen}
      <div class="mt-2 flex flex-col gap-2">
        {#each list as w (`${w.art}-${w.versand ?? ''}-${w.text}`)}
          <Meldung art={w.art === 'running' ? 'info' : 'warnung'}>
            {w.text}
            {#if w.art === 'absendername' && app.darf('mailserver.verwalten')}
              <a class="quiet-link ml-1" href={href('/senders')}>Zu den Absendern</a>
            {/if}
            {#if w.versand && app.darf('versand.lesen')}
              <a class="quiet-link ml-1" href={href(`/campaigns/${w.versand}`)}>Zum Versand</a>
            {/if}
          </Meldung>
        {/each}
      </div>
    {/if}
  </section>
{/snippet}

{#snippet figureCard(title: string, value: number, text: string, status: string, Icon: typeof Send, main = false, muted = false)}
  <a class="{card} relative flex flex-col px-[18px] py-[15px] max-[359px]:px-3.5 text-muted-foreground hover:bg-muted" href={href(`/recipients?status=${status}`)}>
    <Icon size={19} class="absolute top-[13px] right-3 max-[359px]:right-2.5 sm:top-4 sm:right-4 {main ? 'text-key' : ''}" aria-hidden="true" />
    <span>{title}</span>
    <b class="figure mt-[3px] mb-1 text-[38px] {muted ? '' : main ? 'text-key' : 'text-foreground'}" data-testid={main ? 'zahl-angemeldet' : undefined}><span class="laden-wert">{zahl(value)}</span></b>
    <span class="text-sm">{text}</span>
  </a>
{/snippet}

{#snippet inhalt(d: Daten, mailServerMissing = false, loadingCharts = false)}
  <!-- Noch gar keine Empfänger: die Nullen treten zurück, der nächste Schritt steht darunter. -->
  {@const nobody = d.angemeldet + d.unbestaetigt + d.abgemeldet + d.bereinigt === 0}
  <h2 class="sr-only">Auf einen Blick</h2>
  <div class="grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-4">
    {@render figureCard('Angemeldet', d.angemeldet, `${d.angemeldet === 1 ? 'bekommt' : 'bekommen'} den Newsletter`, 'angemeldet', UserRound, true, nobody)}
    {@render figureCard('Unbestätigt', d.unbestaetigt, `${d.unbestaetigt === 1 ? 'wartet' : 'warten'} auf die Bestätigung`, 'unbestaetigt', Clock, false, nobody)}
    {@render figureCard('Abgemeldet', d.abgemeldet, `${d.abgemeldet === 1 ? 'bekommt' : 'bekommen'} nichts mehr`, 'abgemeldet', LogOut, false, nobody)}
    {@render figureCard('Unzustellbar', d.unzustellbar, 'letzte Sendung gescheitert', 'unzustellbar', TriangleAlert, false, nobody)}

    {#if loadingCharts}
      <OverviewCharts series={null} loading />
    {:else}
      <OverviewCharts bind:this={charts} {series} error={seriesError} retry={loadSeries} load={fetchSeries} sentBefore={d.letzter_versand != null} />
    {/if}
  </div>

  <section class="{card} {sendCard} mt-4 flex flex-col justify-center px-5 py-[18px] max-[359px]:px-4 sm:py-3.5" aria-labelledby="last-send-title" data-testid="last-send">
    {#if d.letzter_versand}
      {@const l = d.letzter_versand}
      {@const total = l.gesendet + l.offen + l.fehlgeschlagen}
      <div class="grid grid-cols-[minmax(0,1fr)] items-center gap-x-[22px] gap-y-4 sm:grid-cols-[190px_minmax(0,1fr)] xl:grid-cols-[190px_minmax(0,1fr)_auto]">
        <Envelope subject={loadingCharts ? '' : l.betreff} {sender} stamp={l.id} />
        <div class="min-w-0">
          <h2 id="last-send-title" class="m-0 font-sans text-[15px] leading-[1.45] font-normal text-muted-foreground">Letzter Versand · <span class="laden-wert">{l.zustand}</span></h2>
          <p class="{subject} truncate"><span class="laden-wert">{l.betreff}</span></p>
          <p class="m-0">Freigegeben am <span class="laden-wert">{zeit(l.freigegeben)}</span></p>
          {#if l.status === 'sending' && l.offen}
            <p class="m-0 mt-1 text-sm text-muted-foreground"><span class="font-bold text-key-small">{zahl(l.gesendet + l.fehlgeschlagen)}</span> von {zahl(total)} verschickt<span class="progress mt-1" style:--share="{((l.gesendet + l.fehlgeschlagen) / total) * 100}%"></span></p>
          {/if}
          {#if app.darf('versand.lesen')}
            <p class="m-0 mt-1 flex flex-wrap gap-x-5 gap-y-1 pointer-coarse:gap-y-5">
              <a class="laden-wert quiet-link" href={href(`/campaigns/${l.id}`)}>Bericht ansehen</a>
              <button type="button" class="laden-wert quiet-link" aria-haspopup="dialog" data-testid="chart-open-sends" onclick={() => charts?.show('sends')}>Versände vergleichen</button>
            </p>
          {/if}
        </div>
        <!-- Side by side down to 320 px; a wider font wraps a figure as a whole, never inside the number. -->
        <dl class="m-0 flex flex-wrap justify-between gap-x-2 gap-y-2 whitespace-nowrap sm:gap-x-[26px] sm:col-span-2 xl:col-span-1">
          <div><dt class="text-sm max-[359px]:text-[13px] text-muted-foreground">Zugestellt</dt><dd class="figure m-0 text-[26px] max-[359px]:text-[24px]"><span class="laden-wert">{zahl(l.gesendet)}</span></dd></div>
          <div><dt class="text-sm max-[359px]:text-[13px] text-muted-foreground">Zustellquote</dt><dd class="figure m-0 text-[26px] max-[359px]:text-[24px] text-key"><span class="laden-wert">{prozent(l.zustellquote)}</span></dd></div>
          <div><dt class="text-sm max-[359px]:text-[13px] text-muted-foreground">Abmeldequote</dt><dd class="figure m-0 text-[26px] max-[359px]:text-[24px]"><span class="laden-wert">{prozent(l.abmeldequote)}</span></dd></div>
        </dl>
      </div>
    {:else}
      <div class="grid grid-cols-[minmax(0,1fr)] items-center gap-x-[22px] gap-y-4 sm:grid-cols-[190px_minmax(0,1fr)]">
        <Envelope {sender} />
        <div class="min-w-0">
          <h2 id="last-send-title" class="m-0 font-sans text-[15px] leading-[1.45] font-normal text-muted-foreground">Letzter Versand</h2>
          {#if d.next_send}
            <p class={subject}>Noch kein Newsletter verschickt.</p>
          {:else if !d.hat_entwurf}
            <p class={subject}>Noch kein Newsletter verschickt.</p>
            {#if !mailServerMissing}<p class="m-0">Vor dem Versand kommt eine Test-Mail an Sie.</p>{/if}
          {:else}
            <p class={subject}>Noch kein Newsletter freigegeben.</p>
            {#if app.darf('versand.lesen')}<p class="m-0">Geschrieben und freigegeben wird unter <a class="quiet-link" href={href('/drafts')}>Entwürfe</a>.</p>{/if}
          {/if}
        </div>
      </div>
    {/if}
  </section>
  {#if d.next_send}
    <p class="m-0 mt-2.5 px-5 text-sm break-words" data-testid="next-send">
      Nächster Versand: <span class="laden-wert">{d.next_send.zustand}</span> · {#if app.darf('versand.lesen')}<a class="quiet-link" href={href(`/campaigns/${d.next_send.id}`)}>{d.next_send.betreff}</a>{:else}{d.next_send.betreff}{/if}
    </p>
  {/if}
  <p class="m-0 mt-2.5 px-5 text-sm text-muted-foreground" data-testid="today-line">Heute versendet: <span class="laden-wert">{zahl(d.heute_gesendet)}</span> {d.heute_gesendet === 1 ? 'Mail' : 'Mails'}<span class="hidden sm:inline">{' · '}</span><span class="block sm:inline">Dauerhaft ausgeschlossen: <span class="laden-wert">{zahl(d.bereinigt)}</span></span></p>
{/snippet}

{#snippet setupChecklist(pendingTasks: SetupTask[], first: boolean)}
  <section class={first ? 'mb-4' : 'mt-4'} aria-labelledby="setup-heading">
    <div class="{notice} flex-wrap gap-x-3">
      <h2 id="setup-heading" class="m-0 pl-1.5 font-sans text-[15px] font-semibold">Noch offen</h2>
      <span class="text-muted-foreground">{pendingTasks.length} {pendingTasks.length === 1 ? 'Schritt' : 'Schritte'}</span>
      {#if !setupOpen && pendingTasks.includes('mail_server')}
        <Button href={href(setupTasks.mail_server.path)}>{setupTasks.mail_server.label}</Button>
      {/if}
      <button type="button" class="quiet-link ml-auto shrink-0" aria-expanded={setupOpen} aria-controls="setup-list" onclick={() => (setupOpen = !setupOpen)}>{setupOpen ? 'Zuklappen' : 'Alle anzeigen'}</button>
    </div>
    {#if setupOpen}
      <ul id="setup-list" class="m-0 mt-2 list-none divide-y rounded-xl border bg-card px-4 dark:border-transparent sm:px-5">
        {#each pendingTasks as task (task)}
          {@const details = setupTasks[task]}
          <li class="py-3 text-sm lg:flex lg:items-center lg:justify-between lg:gap-4 lg:py-1.5">
            <p class="m-0 text-muted-foreground">{details.text}</p>
            {#if task === 'mail_server'}
              <Button class="mt-2 lg:mt-0 lg:shrink-0" href={href(details.path)}>{details.label}</Button>
            {:else}
              <a class="mt-1 inline-flex min-h-8 items-center quiet-link lg:mt-0 lg:shrink-0" href={href(details.path)}>{details.label}</a>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/snippet}

{#if fehler}
  <Ladefehler text={statistics.simple ? 'Die Zahlen konnten nicht geladen werden. Ihr Newsletter arbeitet weiter.' : fehler} erneut={laden} />
{:else if !d}
  <div class="page-scroll">
    {@render noticeLine([], null)}
    {#if statistics.simple}<SimpleOverview data={null} />{:else}<Laden form="kacheln">{@render inhalt(BEISPIEL, false, true)}</Laden>{/if}
  </div>
{:else}
  {@const pendingTasks = d.setup_tasks?.filter((task) => Object.hasOwn(setupTasks, task)) ?? []}
  {@const needsMailServer = pendingTasks.includes('mail_server')}
  {@const mailServerMissing = needsMailServer || d.warnungen.some((warning) => warning.art === 'mailserver')}
  {@const list = notices(d, d.warnungen.filter((warning) => warning.art !== 'mailserver' || !needsMailServer))}
  <!-- One line on top as in the placeholder: the open steps take the place of "Keine Hinweise". -->
  {@const setupFirst = pendingTasks.length > 0 && (needsMailServer || !list.length)}
  <div class="page-scroll inhalt-ein">
    {#if list.length || !setupFirst}{@render noticeLine(list, d)}{/if}
    {#if setupFirst}{@render setupChecklist(pendingTasks, true)}{/if}
    {#if statistics.simple}<SimpleOverview data={d} />{:else}{@render inhalt(d, mailServerMissing)}{/if}
    {#if !setupFirst && pendingTasks.length}{@render setupChecklist(pendingTasks, false)}{/if}
  </div>
{/if}
