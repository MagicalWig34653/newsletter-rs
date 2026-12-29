<script lang="ts">
  // The two charts of the overview as tiles, and the large view with exact numbers and a table. The third chart, the
  // last sends, exists only in the large view; the card "Letzter Versand" opens it (`show`). Whatever is shown here
  // comes from the one series endpoint; the tile row never changes its height between loading, empty, error and chart,
  // so nothing jumps when the numbers arrive.
  import { segmented } from './segmented';
  import { innerHeight } from 'svelte/reactivity/window';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { href, zahl } from './api.svelte';
  import OverviewChart from './OverviewChart.svelte';
  import SendBars from './SendBars.svelte';
  import {
    changePoints,
    changesText,
    rangeText,
    sendDate,
    sendsText,
    subscriberPoints,
    subscribersText,
    type Range,
    type Series,
  } from './overview-chart';

  type Which = 'subscribers' | 'changes' | 'sends';

  let {
    tile,
    onopen,
    series,
    error = null,
    retry,
    load,
    loading = false,
    sentBefore = false,
  }: {
    /** Render this one tile; without it the component is the large view only. */
    tile?: Which;
    onopen?: (which: Which) => void;
    series: Series | null;
    error?: string | null;
    retry?: () => unknown;
    /** Series of another range for the large view (the page caches them). */
    load?: (range: Range) => Promise<Series>;
    /** Placeholder while the page loads: no data, no buttons. */
    loading?: boolean;
    /** The customer has sent at least one newsletter at some time. */
    sentBefore?: boolean;
  } = $props();

  // A low laptop window gets lower charts, so the whole overview stays in view.
  const tileChart = $derived((innerHeight.current ?? 900) < 860 && window.innerWidth >= 1024 ? 160 : 190);
  const titles: Record<Which, string> = {
    subscribers: 'Angemeldete Empfänger',
    changes: 'Anmeldungen und Abmeldungen',
    sends: 'Versände vergleichen',
  };
  const rangeShort: Record<Range, string> = { '30d': 'in 30 Tagen', '12m': 'in 12 Monaten', all: 'seit dem Start' };
  const ranges: [Range, string][] = [['30d', '30 Tage'], ['12m', '12 Monate'], ['all', 'Alles']];

  function delta(s: Series): string {
    const p = s.subscribers;
    if (p.length < 2) return '';
    const d = p[p.length - 1].value - p[0].value;
    return d === 0 ? `unverändert ${rangeShort[s.range]}` : `${d > 0 ? '+' : '−'}${zahl(Math.abs(d))} ${rangeShort[s.range]}`;
  }
  function sum(s: Series, key: 'signups' | 'unsubscribes'): number {
    return s.changes.reduce((n, c) => n + c[key], 0);
  }
  /** Head of a tile: the position under the pointer, else the sum of the range. */
  let marked = $state({ subscribers: -1, changes: -1, sends: -1 });
  const chart: Partial<Record<Which, OverviewChart>> = $state({});
  function readout(which: 'subscribers' | 'changes', s: Series): string {
    const point = pointsFor(which, s)[marked[which]];
    if (point) return which === 'subscribers' ? `${point.axis}: ${zahl(point.values[0])}` : `${point.axis}: ${zahl(point.values[0])} neu, ${zahl(point.values[1])} ab`;
    return which === 'subscribers' ? delta(s) : `${zahl(sum(s, 'signups'))} neu · ${zahl(sum(s, 'unsubscribes'))} abgemeldet`;
  }
  function srText(which: Which, s: Series): string {
    return which === 'subscribers' ? subscribersText(s) : which === 'changes' ? changesText(s) : sendsText(s.sends ?? []);
  }
  const isEmpty = (which: Which, s: Series) => (which === 'sends' ? !(s.sends?.length) : which === 'subscribers' ? !s.subscribers.length : !s.changes.length);

  // ---------------------------------------------------------------- Large view
  let open = $state<Which | null>(null);
  let bigRange = $state<Range>('12m');
  let big = $state<Series | null>(null);
  let bigError = $state<string | null>(null);
  let seq = 0;

  async function fetchBig() {
    if (!load) return;
    const mine = ++seq;
    big = null;
    bigError = null;
    try {
      const s = await load(bigRange);
      if (mine === seq) big = s;
    } catch (e) {
      if (mine === seq) bigError = e instanceof Error ? e.message : 'Die Zahlen konnten nicht geladen werden.';
    }
  }
  export function show(which: Which) {
    bigRange = series?.range ?? '30d';
    open = which;
    void fetchBig();
  }
  function pickRange(r: Range) {
    bigRange = r;
    void fetchBig();
  }
  const pointsFor = (which: Which, s: Series) => (which === 'subscribers' ? subscriberPoints(s) : changePoints(s));
</script>

{#snippet legend(items: [string, string][])}
  <span class="flex flex-wrap items-center gap-x-3 text-[13px] text-muted-foreground">
    {#each items as [name, colour] (name)}
      <span class="inline-flex items-center gap-1.5"><span class="inline-block size-2.5 rounded-sm {colour}" aria-hidden="true"></span>{name}</span>
    {/each}
  </span>
{/snippet}

{#snippet empty(which: Which)}
  <div class="flex h-full flex-col items-start justify-center gap-2 text-sm text-muted-foreground" data-testid="chart-empty">
    {#if which === 'sends'}
      {#if sentBefore}
        <p class="m-0">In {rangeText[series?.range ?? '30d']} wurde kein Newsletter gesendet.</p>
      {:else}
        <p class="m-0">Noch kein Newsletter gesendet. Nach dem ersten Versand sehen Sie hier, wie viele Mails ankamen.</p>
      {/if}
    {:else if which === 'subscribers'}
      <p class="m-0">Noch niemand angemeldet. Sobald sich jemand anmeldet, erscheint hier der Verlauf.</p>
      <a class="quiet-link relative text-foreground" href={href('/forms')}>Anmeldeformular einrichten</a>
    {:else}
      <p class="m-0">Hier erscheinen neue Anmeldungen und Abmeldungen, sobald es sie gibt.</p>
    {/if}
  </div>
{/snippet}

<!-- A chart tile has the same height in every state. -->
{#if tile}
  {@const which = tile}
  {@const key = which as 'subscribers' | 'changes'}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section
    class="relative min-w-0 rounded-xl border bg-card dark:border-transparent px-5 pt-[18px] pb-[18px]"
    aria-labelledby="chart-title-{which}"
    data-testid="chart-{which}"
    onpointermove={(e) => chart[which]?.mark(e)}
    onpointerleave={() => (marked[key] = -1)}
  >
    <!-- The numbers always stand under the title: beside it they wrapped only once they had arrived, and the tile grew. -->
    <div>
      <!-- The coloured words are the legend of the columns. -->
      <h2 id="chart-title-{which}" class="m-0">
        {#if which === 'changes'}<span class="text-key">Neu</span> und <span class="text-chart-2">abgemeldet</span>{:else}{which === 'sends' ? 'Letzte Versände' : titles[which]}{/if}
      </h2>
      <div class="min-h-[22px] text-[15px] font-semibold text-muted-foreground" data-testid="chart-readout">
        {#if loading}
          <span class="laden-wert">+12 in 30 Tagen</span>
        {:else if which !== 'sends' && series && !isEmpty(which, series)}{readout(key, series)}{/if}
      </div>
    </div>
    <!-- A chart takes its new width one frame after the window changed; until then it must not widen the page. -->
    <div class="mt-2.5 overflow-hidden" style="height:{tileChart}px">
      {#if loading || (!series && !error)}
        <Skeleton class="h-full w-full" />
      {:else if error || !series}
        <div class="flex h-full flex-col items-start justify-center gap-2" role="alert">
          <p class="m-0">Die Zahlen konnten nicht geladen werden.</p>
          <Button variant="outline" onclick={() => retry?.()}>Erneut versuchen</Button>
        </div>
      {:else if isEmpty(which, series)}
        {@render empty(which)}
      {:else if which === 'sends'}
        <SendBars sends={(series.sends ?? []).slice(-5)} />
        <p class="sr-only" id="chart-text-{which}">{srText(which, series)}</p>
      {:else}
        <OverviewChart
          bind:this={chart[which]}
          bind:marked={marked[key]}
          kind={which === 'subscribers' ? 'line' : 'columns'}
          points={pointsFor(which, series)}
          names={[]}
          height={tileChart}
        />
        <p class="sr-only" id="chart-text-{which}">{srText(which, series)}</p>
      {/if}
    </div>
    {#if !loading && series && !error && !isEmpty(which, series)}
      <button
        type="button"
        class="absolute inset-0 rounded-xl focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
        aria-haspopup="dialog"
        aria-describedby="chart-text-{which}"
        title="Genaue Zahlen ansehen"
        data-testid="chart-open-{which}"
        onclick={() => onopen?.(which)}
      >
        <span class="sr-only">{titles[which]}: Großansicht mit genauen Zahlen und Tabelle öffnen</span>
      </button>
    {/if}
  </section>
{:else}

<Dialog.Root open={open !== null} onOpenChange={(o) => !o && (open = null)}>
  <Dialog.Content class="p-4 sm:p-6 max-h-[calc(100dvh-2rem)] grid-cols-[minmax(0,1fr)] gap-3 overflow-x-hidden overflow-y-auto sm:max-w-3xl [&>*]:min-w-0" data-testid="chart-dialog">
    {#if open}
      {@const which = open}
      <Dialog.Header>
        <Dialog.Title>{titles[which]}</Dialog.Title>
        <Dialog.Description>
          {#if which === 'subscribers'}Wie viele Empfänger den Newsletter bekommen, jeweils am Ende des Tages oder Monats. Die Achse beginnt nicht bei 0.
          {:else if which === 'changes'}Wie viele Personen sich neu angemeldet oder abgemeldet haben, je Tag oder Monat.
          {:else}Wie viele Mails der letzten Versände angekommen sind und wie viele endgültig nicht.{/if}
        </Dialog.Description>
      </Dialog.Header>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="segmented" use:segmented role="group" aria-label="Zeitraum">
          {#each ranges as [r, text] (r)}
            <button
              type="button"
              aria-pressed={bigRange === r}
              data-testid="big-range-{r}"
              onclick={() => pickRange(r)}
            >{text}</button>
          {/each}
        </div>
        {#if which === 'changes'}{@render legend([['Anmeldungen', 'bg-chart-1'], ['Abmeldungen', 'bg-chart-2']])}
        {:else if which === 'sends'}{@render legend([['zugestellt', 'bg-chart-1'], ['gescheitert', 'bg-destructive']])}{/if}
      </div>
      {#if bigError}
        <div class="flex flex-col items-start gap-2 text-sm" role="alert">
          <p class="m-0">Die Zahlen konnten nicht geladen werden.</p>
          <Button variant="outline" onclick={fetchBig}>Erneut versuchen</Button>
        </div>
      {:else if !big}
        <Skeleton class="h-[280px] w-full" />
      {:else if isEmpty(which, big)}
        <div class="h-[120px]">{@render empty(which)}</div>
      {:else}
        <p class="m-0 text-sm text-muted-foreground" data-testid="chart-text">{srText(which, big)}</p>
        <div data-testid="chart-big">
          {#if which === 'sends'}
            <SendBars sends={big.sends ?? []} />
          {:else}
            <OverviewChart
              kind={which === 'subscribers' ? 'line' : 'columns'}
              points={pointsFor(which, big)}
              names={which === 'subscribers' ? ['Angemeldet'] : ['Anmeldungen', 'Abmeldungen']}
              height={280}
              interactive
              label={titles[which]}
            />
          {/if}
        </div>
        <div class="max-h-56 overflow-auto rounded-lg border">
          <table class="w-full text-[13px] sm:text-sm" data-testid="chart-table">
            <caption class="sr-only">{titles[which]} als Tabelle</caption>
            <thead class="sticky top-0 bg-background text-left text-xs text-muted-foreground">
              <tr>
                {#if which === 'sends'}
                  <th class="px-1.5 sm:px-3 py-2 font-medium" scope="col">Versand</th><th class="px-1.5 sm:px-3 py-2 font-medium" scope="col"><span class="sm:hidden">Datum</span><span class="hidden sm:inline">Freigegeben</span></th>
                  <th class="px-1.5 sm:px-3 py-2 text-right font-medium" scope="col">Zugestellt</th><th class="px-1.5 sm:px-3 py-2 text-right font-medium" scope="col">Gescheitert</th>
                {:else if which === 'subscribers'}
                  <th class="px-1.5 sm:px-3 py-2 font-medium" scope="col">{big.unit === 'day' ? 'Tag' : 'Monat'}</th>
                  <th class="px-1.5 sm:px-3 py-2 text-right font-medium" scope="col">Angemeldet</th>
                  <th class="px-1.5 sm:px-3 py-2 text-right font-medium" scope="col">Neu</th><th class="px-1.5 sm:px-3 py-2 text-right font-medium" scope="col">Abgemeldet</th>
                {:else}
                  <th class="px-1.5 sm:px-3 py-2 font-medium" scope="col">{big.unit === 'day' ? 'Tag' : 'Monat'}</th>
                  <th class="px-1.5 sm:px-3 py-2 text-right font-medium" scope="col">Anmeldungen</th><th class="px-1.5 sm:px-3 py-2 text-right font-medium" scope="col">Abmeldungen</th>
                {/if}
              </tr>
            </thead>
            <tbody>
              {#if which === 'sends'}
                {#each big.sends ?? [] as s (s.id)}
                  <tr class="border-t"><th class="px-1.5 sm:px-3 py-1.5 text-left font-normal [overflow-wrap:anywhere]" scope="row">{s.subject}</th><td class="px-1.5 sm:px-3 py-1.5 whitespace-nowrap">{sendDate(s)}</td><td class="px-1.5 sm:px-3 py-1.5 text-right">{zahl(s.delivered)}</td><td class="px-1.5 sm:px-3 py-1.5 text-right">{zahl(s.failed)}</td></tr>
                {/each}
              {:else if which === 'subscribers'}
                {#each subscriberPoints(big) as p, i (p.key)}
                  <tr class="border-t"><th class="px-1.5 sm:px-3 py-1.5 text-left font-normal whitespace-nowrap" scope="row">{p.row}</th><td class="px-1.5 sm:px-3 py-1.5 text-right">{zahl(p.values[0])}</td><td class="px-1.5 sm:px-3 py-1.5 text-right">{zahl(big.changes[i]?.signups ?? 0)}</td><td class="px-1.5 sm:px-3 py-1.5 text-right">{zahl(big.changes[i]?.unsubscribes ?? 0)}</td></tr>
                {/each}
              {:else}
                {#each changePoints(big) as p (p.key)}
                  <tr class="border-t"><th class="px-1.5 sm:px-3 py-1.5 text-left font-normal whitespace-nowrap" scope="row">{p.row}</th><td class="px-1.5 sm:px-3 py-1.5 text-right">{zahl(p.values[0])}</td><td class="px-1.5 sm:px-3 py-1.5 text-right">{zahl(p.values[1])}</td></tr>
                {/each}
              {/if}
            </tbody>
          </table>
        </div>
      {/if}
    {/if}
  </Dialog.Content>
</Dialog.Root>
{/if}
