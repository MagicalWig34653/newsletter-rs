<script lang="ts">
  import { segmented } from '../segmented';
  import { MediaQuery } from 'svelte/reactivity';
  import { ChevronDown, Plus } from '@lucide/svelte';
  import { onMount, tick, untrack } from 'svelte';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Button } from '$lib/components/ui/button';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { anfrage, app, datum, href, prozent, zahl, zeit } from '../api.svelte';
  import Envelope from '../Envelope.svelte';
  import Kopf from '../Kopf.svelte';
  import SimpleOverview from '../SimpleOverview.svelte';
  import { statistics } from '../statistics.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ExtraTile from '../ExtraTile.svelte';
  import OverviewCharts from '../OverviewCharts.svelte';
  import TileFrame from '../TileFrame.svelte';
  import { moved, STANDARD, type Layout, type Size, type Tile } from '../overview-layout';
  import type { Range, Series } from '../overview-chart';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import CampaignStatus from '../CampaignStatus.svelte';
  import StatusIcon from '../StatusIcon.svelte';
  import StatusLabel from '../StatusLabel.svelte';

  type Letzter = {
    id: number;
    betreff: string;
    status: string;
    zustand: string;
    freigegeben: string | null;
    fertig: string | null;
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
    open_draft: { id: number; subject: string; saved_at: string } | null;
    drafts: { total: number; ready: number };
    heute_gesendet: number;
    new_subscribers_30d: number;
    new_since: string;
    total: number;
    warnungen: Notice[];
    setup_tasks?: SetupTask[];
  };
  let d = $state<Daten | null>(null);
  // „Zahlen und Verlauf“: the charts and tiles, closed until asked for (card BB05585F).
  let figures = $state(false);
  const mayWrite = $derived(app.darf('versand.bearbeiten'));
  /** „heute, 19:09“ for today, otherwise date and time. */
  const savedWhen = (at: string) => (datum(at) === datum(new Date().toISOString().slice(0, 19)) ? `heute, ${zeit(at).split(', ')[1]}` : zeit(at));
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
    domain: 'Domain prüfen',
    grenze: 'Mengengrenze erreicht',
    running: 'Versand läuft',
  };
  // The number comes from the warning itself (same text as in the opened list), never from another tile.
  function warningLabel(w: { art: string; text: string }): string {
    if (w.art === 'unzustellbar') {
      const n = w.text.match(/^\d+/)?.[0];
      return n ? `${n} Empfänger nicht erreichbar` : 'Empfänger nicht erreichbar';
    }
    // Two domains with a gap would otherwise read as the same words twice.
    const domain = w.art === 'domain' && w.text.match(/^Bei der Domain (\S+) /)?.[1];
    if (domain) return `${domain} prüfen`;
    return warningLabels[w.art] ?? 'Hinweis';
  }
  /** A send that is on its way right now stands in the same line as the warnings, before them. */
  function notices(d: Daten, warnings: Notice[]): Notice[] {
    const l = d.letzter_versand;
    if (l?.status !== 'sending' || !l.offen || warnings.some((w) => w.versand === l.id)) return warnings;
    return [{ art: 'running', text: `„${l.betreff}“ wird gerade gesendet.`, versand: l.id }, ...warnings];
  }
  // The own arrangement. Every change is saved at once; the view keeps what was arranged also when saving fails.
  let layout = $state<Layout | null>(null);
  let layoutError = $state(false);
  // What could not be saved; repeating does the same again.
  let failed = $state<'' | 'tiles' | 'reset'>('');
  let editing = $state(false);
  let adding = $state(false);
  let resetting = $state(false);
  let announcement = $state('');
  let grid = $state<HTMLElement | null>(null);
  let tooTall = $state(false);
  let dragged = '';
  // One write after the other, so the last arrangement wins.
  let writes: Promise<unknown> = Promise.resolve();
  const tiles = $derived(layout?.tiles ?? STANDARD);
  // Same condition as the grip in TileFrame.
  const dragging = new MediaQuery('(min-width: 1024px) and (pointer: fine)');
  const arrangeHelp = $derived(
    `${dragging.current ? 'Verschieben: am Griff ziehen oder Pfeiltasten.' : 'Verschieben mit ↑ ↓.'} Größe: S klein, M mittel, L groß. × entfernt. Gilt nur für Sie und diesen Newsletter.`,
  );
  const entryOf = (id: string) => layout?.catalog.find((e) => e.id === id);

  async function loadLayout() {
    layoutError = false;
    const r = await anfrage<Layout>('GET', 'overview/layout');
    if (r.status === 200) layout = r.daten;
    else layoutError = true;
  }
  function write(path: string, body: unknown) {
    writes = writes.then(async () => {
      const r = await anfrage<Layout>('POST', path, body);
      const isReset = path.endsWith('reset');
      failed = r.status === 200 ? '' : isReset ? 'reset' : 'tiles';
      if (r.status === 200 && isReset) {
        layout = r.daten;
        announcement = 'Die Übersicht steht wieder auf dem Standard.';
      }
    });
  }
  function save(next: Tile[]) {
    if (!layout || next === layout.tiles) return;
    layout = { ...layout, tiles: next, customized: true };
    write('overview/layout', { tiles: next });
    void measure();
  }
  /** "Does not fit without scrolling any more": the height without the bars for arranging and this hint, against the
   *  room the normal view has (the head is taller while arranging, so its top is taken before). */
  let normalTop = 0;
  const scroller = () => grid?.closest<HTMLElement>('.page-scroll');
  async function measure() {
    await tick();
    const page = scroller();
    if (!editing || !grid || !page || !normalTop || window.innerWidth < 1024) return void (tooTall = false);
    const rows = new Set([...grid.querySelectorAll<HTMLElement>('[data-testid="tile"]')].map((t) => t.offsetTop));
    const bar = grid.querySelector<HTMLElement>('[data-testid="tile"] > [role="group"]')?.offsetHeight ?? 0;
    // The tiles as arranged must fit the window; they open below the cards, so only they count (card BB05585F).
    const height = grid.offsetHeight - rows.size * (bar + 14);
    tooTall = height > window.innerHeight - normalTop - 12 + 4;
  }
  function toggleFigures() {
    figures = !figures;
    if (!figures && editing) edit(false);
  }
  function edit(on: boolean) {
    if (on && !editing) normalTop = scroller()?.getBoundingClientRect().top ?? normalTop;
    editing = on;
    announcement = on ? 'Anpassen: Kacheln verschieben, Größe wählen oder entfernen.' : 'Anordnung übernommen.';
    void measure();
  }
  const control = (id: string, name: string) => grid?.querySelector<HTMLElement>(`[data-tile="${id}"] [data-control="${name}"]`);
  async function move(from: number, to: number, name?: string) {
    const next = moved(tiles, from, to);
    if (next === tiles) return;
    const id = tiles[from].id;
    save(next);
    announcement = `${entryOf(id)?.name} steht jetzt an Stelle ${to + 1} von ${next.length}.`;
    await tick();
    if (name) control(id, name)?.focus();
  }
  function resize(id: string, size: Size) {
    save(tiles.map((t) => (t.id === id ? { ...t, size } : t)));
  }
  async function remove(id: string) {
    const at = tiles.findIndex((t) => t.id === id);
    const next = tiles.filter((t) => t.id !== id);
    save(next);
    announcement = `${entryOf(id)?.name} entfernt.`;
    await tick();
    const neighbour = next[Math.min(at, next.length - 1)];
    if (neighbour) control(neighbour.id, 'remove')?.focus();
  }
  async function add(id: string) {
    const sizes = entryOf(id)?.sizes ?? ['s'];
    save([...tiles, { id, size: sizes[0] }]);
    adding = false;
    edit(true);
    announcement = `${entryOf(id)?.name} hinzugefügt.`;
    await tick();
    grid?.querySelector(`[data-tile="${id}"]`)?.scrollIntoView({ block: 'nearest' });
  }
  function reset() {
    if (!layout) return;
    write('overview/layout/reset', {});
    void writes.then(measure);
  }

  onMount(() => {
    laden();
    loadLayout();
  });
  // Also on switching to "Ausführlich", when the charts have nothing yet.
  $effect(() => {
    if (!statistics.simple) untrack(() => void loadSeries());
  });
  // The simple view has no tiles to arrange; switching to it while arranging leaves the arrangement as saved.
  const arranging = $derived(editing && !statistics.simple);
  const hasCharts = $derived(tiles.some((t) => t.id.endsWith('_chart')));

  // An installation nobody has named yet is called "Standard"; that is no sender.
  const sender = $derived(app.sitzung?.mandant.name === 'Standard' ? '' : app.sitzung?.mandant.name);
  const card = 'rounded-xl border bg-card dark:border-transparent';
  const notice = 'flex min-h-[62px] items-center gap-2.5 rounded-xl border bg-card dark:border-transparent py-2 pr-5 pl-3.5';
  const subject = 'm-0 font-heading text-[22px] leading-[1.2] font-bold';
  // As high with a send as without one, so the line below stays where it is.
  const sendCard = 'min-h-[360px] sm:min-h-[224px] xl:min-h-[161px]';
  // Sample values for the placeholder (Laden.svelte): only the length counts, they never appear as text.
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
      zustand: 'fertig gesendet',
      freigegeben: '2026-12-14T10:00:00',
      fertig: '2026-12-14T10:05:00',
      gesendet: 1234,
      offen: 0,
      fehlgeschlagen: 0,
      zustellquote: 0.99,
      abmeldequote: 0.01,
      unsubscribed: 12,
    },
    next_send: null,
    hat_entwurf: true,
    open_draft: { id: 0, subject: 'Newsletter der Beispielpraxis', saved_at: '2026-12-14T10:00:00' },
    drafts: { total: 1, ready: 0 },
    heute_gesendet: 1234,
    new_subscribers_30d: 123,
    new_since: '2026-12-01',
    total: 1234,
    warnungen: [],
    setup_tasks: [],
  };
</script>

<svelte:window onresize={measure} />

{#snippet writeButton()}
  <!-- Writing is possible while the numbers load and when they fail. Primary unless a started draft or the missing
       mail server is the next step. -->
  {#if mayWrite}
    <Button variant={d?.open_draft || d?.setup_tasks?.includes('mail_server') ? 'outline' : 'default'} class="max-lg:h-11 max-sm:flex-1" href={href('/drafts/new')}>Neuen Newsletter schreiben</Button>
  {/if}
{/snippet}

<div class="mx-auto w-full max-w-[880px]">
  <Kopf titel="Übersicht" aktionen={writeButton} statistics />
</div>

{#snippet noticeIcon(status: string)}
  <span class="flex size-[38px] shrink-0 items-center justify-center rounded-md bg-muted"><StatusIcon {status} size={19} /></span>
{/snippet}

{#snippet noticeLine(list: Notice[])}
  <section class="mb-4" aria-label="Warnungen" data-testid="warnings">
    <div class={notice}>
      {#if list.length === 1 && list[0].art === 'running'}
        {@render noticeIcon('waiting')}<span class="min-w-0">{list[0].text}</span>
        {#if app.darf('versand.lesen')}<a class="quiet-link ml-auto shrink-0" href={href(`/campaigns/${list[0].versand}`)}>Ansehen</a>{/if}
      {:else}
        {@render noticeIcon('warning')}<span class="min-w-0 sm:truncate"><span class="font-semibold">{list.length} {list.length === 1 ? 'Hinweis' : 'Hinweise'}</span>{#if !warningsOpen}<span class="hidden sm:inline">{': '}</span><span class="line-clamp-1 text-sm text-muted-foreground sm:inline sm:text-[length:inherit] sm:text-inherit">{list.map((w) => warningLabel(w)).join(' · ')}</span>{/if}</span>
        <button type="button" class="quiet-link ml-auto shrink-0" aria-expanded={warningsOpen} onclick={() => (warningsOpen = !warningsOpen)}>{warningsOpen ? 'Schließen' : 'Ansehen'}</button>
      {/if}
    </div>
    {#if list.length && warningsOpen}
      <div class="mt-2 flex flex-col gap-2">
        {#each list as w (`${w.art}-${w.versand ?? ''}-${w.text}`)}
          <Meldung art={w.art === 'running' ? 'info' : 'warnung'}>
            {w.text}
            {#if w.art === 'domain' && app.darf('mailserver.verwalten')}
              <a class="quiet-link ml-1" href={href('/domains-and-website')}>Zu Domains & Website</a>
            {/if}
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

{#snippet figureCard(title: string, value: number, text: string, query: string, mark: string, main = false, muted = false)}
  <a class="{card} relative flex flex-col px-[18px] py-[15px] max-[359px]:px-3.5 text-muted-foreground hover:bg-muted" href={href(`/recipients${query}`)}>
    <StatusIcon status={mark} size={19} class="absolute top-[13px] right-3 max-[359px]:right-2.5 sm:top-4 sm:right-4" />
    <span>{title}</span>
    <b class="figure mt-[3px] mb-1 text-[38px] {muted ? '' : main ? 'text-key' : 'text-foreground'}" data-testid={main ? 'zahl-angemeldet' : undefined}><span class="laden-wert">{zahl(value)}</span></b>
    <span class="text-sm">{text}</span>
  </a>
{/snippet}

{#snippet lastSend(d: Daten, size: Size, loadingCharts: boolean, mailServerMissing: boolean)}
  <div class="flex min-w-0 flex-col">
  <section class="{card} {size === 'l' ? sendCard : ''} flex flex-col justify-center px-5 py-[18px] max-[359px]:px-4 sm:py-3.5" aria-labelledby="last-send-title" data-testid="last-send">
    {#if d.letzter_versand}
      {@const l = d.letzter_versand}
      {@const total = l.gesendet + l.offen + l.fehlgeschlagen}
      <div class="grid grid-cols-[minmax(0,1fr)] items-center gap-x-[22px] gap-y-4 {size === 'l' ? 'sm:grid-cols-[190px_minmax(0,1fr)] xl:grid-cols-[190px_minmax(0,1fr)_auto]' : ''}">
        {#if size === 'l'}<Envelope subject={loadingCharts ? '' : l.betreff} {sender} stamp={l.id} />{/if}
        <div class="min-w-0">
          <h2 id="last-send-title" class="m-0 flex flex-wrap items-center gap-x-1 font-sans text-[15px] leading-[1.45] font-normal text-muted-foreground">
            <span>Letzter Versand ·</span>
            <span class="laden-wert flex"><CampaignStatus status={l.status} word={l.zustand} sent={l.gesendet} failed={l.fehlgeschlagen} /></span>
          </h2>
          <p class="{subject} truncate"><span class="laden-wert">{l.betreff}</span></p>
          <p class="m-0">Freigegeben am <span class="laden-wert">{zeit(l.freigegeben)}</span></p>
          {#if l.status === 'sending' && l.offen}
            <p class="m-0 mt-1 text-sm text-muted-foreground"><span class="font-bold text-key-small">{zahl(l.gesendet + l.fehlgeschlagen)}</span> von {zahl(total)} gesendet<span class="progress mt-1" style:--share="{((l.gesendet + l.fehlgeschlagen) / total) * 100}%"></span></p>
          {/if}
          {#if app.darf('versand.lesen')}
            <p class="m-0 mt-1 flex flex-wrap gap-x-5 gap-y-1 pointer-coarse:gap-y-5">
              <a class="laden-wert quiet-link" href={href(`/campaigns/${l.id}`)}>Bericht ansehen</a>
              <button type="button" class="laden-wert quiet-link" aria-haspopup="dialog" data-testid="chart-open-sends" onclick={() => charts?.show('sends')}>Versände vergleichen</button>
            </p>
          {/if}
        </div>
        <!-- Side by side down to 320 px; a wider font wraps a figure as a whole, never inside the number. -->
        <dl class="m-0 flex flex-wrap justify-between gap-x-2 gap-y-2 whitespace-nowrap sm:gap-x-[26px] {size === 'l' ? 'sm:col-span-2 xl:col-span-1' : ''}">
          <div><dt class="text-sm max-[359px]:text-[13px] text-muted-foreground">Zugestellt</dt><dd class="figure m-0 text-[26px] max-[359px]:text-[24px]"><span class="laden-wert">{zahl(l.gesendet)}</span></dd></div>
          <div><dt class="text-sm max-[359px]:text-[13px] text-muted-foreground">Zustellquote</dt><dd class="figure m-0 text-[26px] max-[359px]:text-[24px] text-key"><span class="laden-wert">{prozent(l.zustellquote)}</span></dd></div>
          <div><dt class="text-sm max-[359px]:text-[13px] text-muted-foreground">Abmeldequote</dt><dd class="figure m-0 text-[26px] max-[359px]:text-[24px]"><span class="laden-wert">{prozent(l.abmeldequote)}</span></dd></div>
        </dl>
      </div>
    {:else}
      <div class="grid grid-cols-[minmax(0,1fr)] items-center gap-x-[22px] gap-y-4 {size === 'l' ? 'sm:grid-cols-[190px_minmax(0,1fr)]' : ''}">
        {#if size === 'l'}<Envelope {sender} />{/if}
        <div class="min-w-0">
          <h2 id="last-send-title" class="m-0 font-sans text-[15px] leading-[1.45] font-normal text-muted-foreground">Letzter Versand</h2>
          {#if d.next_send}
            <p class={subject}>Noch kein Newsletter gesendet.</p>
          {:else if !d.hat_entwurf}
            <p class={subject}>Noch kein Newsletter gesendet.</p>
            {#if !mailServerMissing}<p class="m-0">Vor dem Versand kommt eine Test-Mail an Sie.</p>{/if}
          {:else}
            <p class={subject}>Noch kein Newsletter gesendet.</p>
            {#if app.darf('versand.lesen')}<p class="m-0">Geschrieben und gesendet wird unter <a class="quiet-link" href={href('/drafts')}>Entwürfe</a>.</p>{/if}
          {/if}
        </div>
      </div>
    {/if}
  </section>
  {#if d.next_send}
    <p class="m-0 mt-2.5 px-5 text-sm break-words" data-testid="next-send">
      Nächster Versand: <span class="laden-wert"><StatusLabel status="waiting" word={d.next_send.zustand} /></span> · {#if app.darf('versand.lesen')}<a class="quiet-link" href={href(`/campaigns/${d.next_send.id}`)}>{d.next_send.betreff}</a>{:else}{d.next_send.betreff}{/if}
    </p>
  {/if}
  </div>
{/snippet}

{#snippet tileContent(tile: Tile, d: Daten, mailServerMissing: boolean, loadingCharts: boolean)}
  <!-- No recipients at all yet: the zeros step back, the next step is stated below. -->
  {@const nobody = d.angemeldet + d.unbestaetigt + d.abgemeldet + d.bereinigt === 0}
  {#if tile.id === 'subscribed'}
    {@render figureCard('Angemeldet', d.angemeldet, `${d.angemeldet === 1 ? 'bekommt' : 'bekommen'} den Newsletter`, '?status=angemeldet', 'subscribed', true, nobody)}
  {:else if tile.id === 'pending'}
    {@render figureCard('Unbestätigt', d.unbestaetigt, `${d.unbestaetigt === 1 ? 'wartet' : 'warten'} auf die Bestätigung`, '?status=unbestaetigt', 'pending', false, nobody)}
  {:else if tile.id === 'unsubscribed'}
    {@render figureCard('Abgemeldet', d.abgemeldet, `${d.abgemeldet === 1 ? 'bekommt' : 'bekommen'} nichts mehr`, '?status=abgemeldet', 'unsubscribed', false, nobody)}
  {:else if tile.id === 'undeliverable'}
    {@render figureCard('Unzustellbar', d.unzustellbar, 'letzte Mail kam nicht an', '?status=unzustellbar', 'undeliverable', false, nobody)}
  {:else if tile.id === 'subscribers_chart' || tile.id === 'changes_chart' || tile.id === 'sends_chart'}
    {@const which = tile.id === 'subscribers_chart' ? 'subscribers' : tile.id === 'changes_chart' ? 'changes' : 'sends'}
    {#if loadingCharts}
      <OverviewCharts tile={which} series={null} loading />
    {:else}
      <OverviewCharts tile={which} onopen={(w) => charts?.show(w)} {series} error={seriesError} retry={loadSeries} sentBefore={d.letzter_versand != null} />
    {/if}
  {:else if tile.id === 'last_send'}
    {@render lastSend(d, tile.size, loadingCharts, mailServerMissing)}
  {:else if tile.id === 'sending_today'}
    {#if tile.size === 'l'}
      <p class="m-0 -mt-1.5 px-5 text-sm text-muted-foreground" data-testid="today-line">Heute gesendet: <span class="laden-wert">{zahl(d.heute_gesendet)}</span> {d.heute_gesendet === 1 ? 'Mail' : 'Mails'}<span class="hidden sm:inline">{' · '}</span><span class="block sm:inline">Dauerhaft ausgeschlossen: <span class="laden-wert">{zahl(d.bereinigt)}</span></span></p>
    {:else}
      <section class="{card} flex flex-col px-[18px] py-[15px] text-muted-foreground" data-testid="today-line">
        <span>Heute gesendet</span>
        <b class="figure mt-[3px] mb-1 text-[38px] text-foreground">{zahl(d.heute_gesendet)}</b>
        <span class="text-sm">Dauerhaft ausgeschlossen: {zahl(d.bereinigt)}</span>
      </section>
    {/if}
  {:else if tile.id === 'running_send' || tile.id === 'drafts' || tile.id === 'log' || tile.id === 'domains'}
    <ExtraTile id={tile.id} send={d.letzter_versand} drafts={d.drafts} changed={laden} />
  {/if}
{/snippet}

{#snippet inhalt(d: Daten, mailServerMissing = false, loadingCharts = false)}
  <h2 class="sr-only">Auf einen Blick</h2>
  {#if tiles.length === 0}
    <section class="{card} flex flex-col items-start gap-3 px-5 py-6" data-testid="overview-empty">
      <h2 class="m-0">Ihre Übersicht ist leer</h2>
      <p class="m-0 text-muted-foreground">Holen Sie sich Kacheln zurück oder nehmen Sie wieder den Standard. Hinweise stehen weiter oben.</p>
      <div class="flex flex-wrap gap-2">
        <Button variant="outline" class="max-lg:h-11" onclick={() => (adding = true)}>Kachel hinzufügen</Button>
        <Button variant="outline" class="max-lg:h-11" onclick={reset}>Auf Standard zurücksetzen</Button>
      </div>
    </section>
  {/if}
  <div class="grid grid-cols-2 gap-3 sm:gap-4 lg:grid-cols-4" bind:this={grid} data-testid="tiles">
    {#each tiles as tile, index (tile.id)}
      <TileFrame
        {tile}
        {index}
        count={tiles.length}
        entry={entryOf(tile.id)}
        {editing}
        onmove={(to, name) => move(index, to, name)}
        onresize={(size) => resize(tile.id, size)}
        onremove={() => remove(tile.id)}
        ondragged={() => (dragged = tile.id)}
        ondropped={() => move(tiles.findIndex((t) => t.id === dragged), index)}
      >
        {@render tileContent(tile, d, mailServerMissing, loadingCharts)}
      </TileFrame>
    {/each}
  </div>
  {#if !loadingCharts}
    <!-- The large view of the charts; the tiles and "Versände vergleichen" open it. -->
    <OverviewCharts bind:this={charts} {series} load={fetchSeries} sentBefore={d.letzter_versand != null} />
  {/if}
{/snippet}

{#snippet openDraft(d: Daten, mailServerMissing: boolean)}
  {#if !mayWrite}
    <Meldung art="warnung">Einen Newsletter schreiben darf eine Person mit dem Recht „Versand bearbeiten“.</Meldung>
  {/if}
  {#if d.open_draft && mayWrite}
    <section class="{card} px-5 py-4" data-testid="open-draft">
      <p class="m-0 text-sm text-muted-foreground">Angefangen</p>
      <h2 class="{subject} break-words"><span class="laden-wert">{d.open_draft.subject}</span></h2>
      <div class="mt-2 flex flex-wrap items-center justify-between gap-2">
        <span class="text-sm text-muted-foreground">Gespeichert <span class="laden-wert">{savedWhen(d.open_draft.saved_at)}</span></span>
        <Button variant={mailServerMissing ? 'outline' : 'default'} class="h-11 max-sm:w-full" href={href(`/drafts/${d.open_draft.id}`)}>Weiterschreiben</Button>
      </div>
    </section>
  {/if}
{/snippet}

{#snippet cards(d: Daten, mailServerMissing = false)}
  {@const l = d.letzter_versand}
  {@const nobody = d.angemeldet + d.unbestaetigt + d.abgemeldet + d.bereinigt === 0}
  <div class="flex flex-col gap-4">
    {@render openDraft(d, mailServerMissing)}
    <section class="{card} px-5 py-4" data-testid="last-sent">
      {#if l}
        <p class="m-0 text-sm text-muted-foreground">{l.status === 'done' ? 'Zuletzt gesendet' : 'Letzter Versand'} · <span class="laden-wert">{l.status === 'done' ? datum(l.fertig ?? l.freigegeben).replace(/\d{4}$/, '') : l.zustand}</span></p>
        <h2 class="{subject} break-words"><span class="laden-wert">{l.betreff}</span></h2>
        <div class="mt-1 flex flex-wrap items-center justify-between gap-2">
          <span><span class="laden-wert">{zahl(l.gesendet)} von {zahl(l.gesendet + l.offen + l.fehlgeschlagen)} zugestellt</span></span>
          {#if app.darf('versand.lesen')}<a class="quiet-link inline-flex min-h-11 items-center" href={href(`/campaigns/${l.id}`)}>Bericht ›</a>{/if}
        </div>
      {:else}
        <!-- As high as with a send, so that nothing below moves when the content arrives (card 23B1B90B). -->
        <div class="min-h-[5.775rem]">
          <h2 class="m-0 text-lg">Noch kein Newsletter gesendet.</h2>
          {#if mayWrite && !d.hat_entwurf && !mailServerMissing}<p class="m-0 mt-1 text-muted-foreground">Schreiben Sie den ersten. Vor dem Senden bekommen Sie eine Test-Mail.</p>{/if}
        </div>
      {/if}
      {#if d.next_send}
        <p class="m-0 mt-2 border-t pt-2 text-sm break-words" data-testid="next-send">
          Nächster Versand: <span class="laden-wert">{d.next_send.zustand}</span> · {#if app.darf('versand.lesen')}<a class="quiet-link" href={href(`/campaigns/${d.next_send.id}`)}>{d.next_send.betreff}</a>{:else}{d.next_send.betreff}{/if}
        </p>
      {/if}
    </section>
    <section class="{card} px-5 py-4" data-testid="recipients-card">
      {#if nobody}
        <h2 class="m-0 text-lg">Noch keine Empfänger.</h2>
        <p class="m-0 mt-1 text-muted-foreground">Legen Sie ein Anmeldeformular an oder importieren Sie eine vorhandene Liste.</p>
        <div class="mt-3 flex flex-wrap gap-2">
          {#if app.darf('kontakte.lesen')}<Button variant="outline" class="max-lg:h-11" href={href('/forms')}>Formular anlegen</Button>{/if}
          {#if app.darf('import.ausfuehren')}<Button variant="outline" class="max-lg:h-11" href={href('/import')}>Liste importieren</Button>{/if}
        </div>
      {:else}
        <!-- The link stays beside the text: whether it wraps must not depend on how long the number is. -->
        <div class="flex items-center justify-between gap-2">
          <span class="min-w-0"><b class="figure mr-1.5 text-[26px]" data-testid="zahl-angemeldet"><span class="laden-wert">{zahl(d.angemeldet)}</span></b>{d.angemeldet === 1 ? 'Person bekommt' : 'Personen bekommen'} den Newsletter</span>
          <a class="quiet-link inline-flex min-h-11 shrink-0 items-center" href={href('/recipients?status=angemeldet')}>Empfänger ›</a>
        </div>
      {/if}
      <div class="mt-2 border-t pt-1">
        <button type="button" class="quiet-link inline-flex min-h-11 cursor-pointer items-center gap-1.5" aria-expanded={figures} data-testid="figures-toggle" onclick={toggleFigures}>{figures ? 'Zahlen und Verlauf verbergen' : 'Zahlen und Verlauf anzeigen'}<ChevronDown size={16} class={figures ? 'rotate-180' : ''} aria-hidden="true" /></button>
      </div>
    </section>
  </div>
{/snippet}

{#snippet figureControls()}
  <div class="mt-4 mb-3 flex flex-wrap items-center justify-end gap-2">
    {#if editing}
      <p class="m-0 w-full text-sm text-muted-foreground">{arrangeHelp}</p>
      <Button variant="outline" class="max-lg:h-11" onclick={() => (adding = true)}><Plus aria-hidden="true" />Kachel hinzufügen</Button>
      <Button variant="outline" class="max-lg:h-11" disabled={!layout?.customized} onclick={() => (resetting = true)}>Auf Standard zurücksetzen</Button>
      <Button class="max-lg:h-11" data-testid="customize-done" onclick={() => edit(false)}>Fertig</Button>
    {:else}
      {#if hasCharts}
        <div class="segmented" use:segmented role="group" aria-label="Zeitraum der Diagramme">
          {#each [['30d', '30 Tage'], ['12m', '12 Monate']] as [r, label] (r)}
            <button type="button" aria-pressed={range === r} data-testid="range-{r}" onclick={() => setRange(r as Range)}>{label}</button>
          {/each}
        </div>
      {/if}
      <Button variant="outline" class="max-lg:h-11" disabled={!layout} data-testid="customize" onclick={() => edit(true)}>Anpassen</Button>
    {/if}
  </div>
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

<!-- Outside the scrolling part and fixed to the window: a failed save is seen wherever the page stands. -->
{#if failed}
  <div class="fixed inset-x-4 bottom-[calc(96px+env(safe-area-inset-bottom))] z-30 rounded-xl shadow-lg sm:bottom-6 sm:left-auto sm:w-[26rem]" data-testid="layout-save-error">
    <Meldung art="fehler">{failed === 'reset' ? 'Zurücksetzen hat nicht geklappt.' : 'Anordnung nicht gespeichert.'} <button type="button" class="quiet-link" onclick={() => (failed === 'reset' ? reset() : write('overview/layout', { tiles }))}>Erneut versuchen</button></Meldung>
  </div>
{/if}

{#if fehler}
  <div class="mx-auto w-full max-w-[880px]"><Ladefehler text={statistics.simple ? 'Die Zahlen konnten nicht geladen werden. Ihr Newsletter arbeitet weiter.' : fehler} erneut={laden} /></div>
{:else if !d}
  <div class="page-scroll mx-auto w-full max-w-[880px]"><Laden form="kacheln">{#if statistics.simple}<SimpleOverview data={BEISPIEL} tile={figureCard} />{:else}{@render cards(BEISPIEL)}{/if}</Laden></div>
{:else}
  {@const pendingTasks = d.setup_tasks?.filter((task) => Object.hasOwn(setupTasks, task)) ?? []}
  {@const needsMailServer = pendingTasks.includes('mail_server')}
  {@const mailServerMissing = needsMailServer || d.warnungen.some((warning) => warning.art === 'mailserver')}
  {@const list = notices(d, d.warnungen.filter((warning) => warning.art !== 'mailserver' || !needsMailServer))}
  <!-- Without a mail server nothing can be sent: its setup comes first. -->
  <div class="page-scroll inhalt-ein mx-auto w-full max-w-[880px]">
    {#if list.length}{@render noticeLine(list)}{/if}
    {#if needsMailServer}{@render setupChecklist(pendingTasks, true)}{/if}
    {#if statistics.simple}
      <!-- "Einfach": the started newsletter as the next step, then the six tiles (card FBC41CA2). -->
      <div class="flex flex-col gap-3">
        {@render openDraft(d, mailServerMissing)}
        <SimpleOverview data={d} tile={figureCard} />
      </div>
    {:else}
      {@render cards(d, mailServerMissing)}
    {/if}
    {#if !needsMailServer && pendingTasks.length}{@render setupChecklist(pendingTasks, false)}{/if}
    {#if figures && !statistics.simple}
      {#if !layout && !layoutError}
        <div class="mt-4"><Laden form="kacheln" /></div>
      {:else}
        {@render figureControls()}
        {#if layoutError}
          <div class="mb-3"><Meldung art="warnung">Ihre Anordnung konnte nicht geladen werden; hier steht der Standard. <button type="button" class="quiet-link" onclick={loadLayout}>Erneut versuchen</button></Meldung></div>
        {/if}
        {#if arranging && tooTall}
          <p class="m-0 mb-3 text-sm text-muted-foreground" data-testid="too-tall">Passt nicht mehr ohne Scrollen auf den Bildschirm. Kleinere Kacheln helfen.</p>
        {/if}
        {@render inhalt(d, mailServerMissing)}
      {/if}
    {/if}
  </div>
{/if}

<p class="sr-only" aria-live="polite">{announcement}</p>

<Dialog.Root bind:open={adding}>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] grid-cols-[minmax(0,1fr)] overflow-y-auto sm:max-w-2xl" data-testid="tile-catalog">
    <Dialog.Header>
      <Dialog.Title>Kachel hinzufügen</Dialog.Title>
      <Dialog.Description>Neue Kacheln stehen zunächst am Ende Ihrer Übersicht.</Dialog.Description>
    </Dialog.Header>
    <ul class="m-0 grid list-none gap-2 p-0 sm:grid-cols-2">
      {#each layout?.catalog ?? [] as e (e.id)}
        <li class="flex items-center justify-between gap-3 rounded-lg border px-3 py-2.5" data-catalog={e.id}>
          <span class="min-w-0">
            <strong class="block font-semibold">{e.name}</strong>
            <span class="text-sm text-muted-foreground">{e.description}</span>
          </span>
          {#if tiles.some((t) => t.id === e.id)}
            <span class="shrink-0 text-sm text-muted-foreground">Schon da</span>
          {:else}
            <Button variant="outline" class="shrink-0 pointer-coarse:h-11" aria-label="{e.name} hinzufügen" onclick={() => add(e.id)}>Hinzufügen</Button>
          {/if}
        </li>
      {/each}
    </ul>
  </Dialog.Content>
</Dialog.Root>

<ConfirmDialog bind:open={resetting} title="Auf Standard zurücksetzen?" text="Ihre eigene Anordnung für diesen Newsletter geht verloren." action="Zurücksetzen" onconfirm={reset} />
