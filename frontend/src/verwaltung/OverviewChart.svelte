<script lang="ts">
  // A plain SVG chart without a library: one line, or columns with the second series below the base line (so the two
  // stay apart without colour vision). In the large view (`interactive`) pointing at or arrowing to a position shows the exact numbers next to it. The picture itself is
  // hidden from screen readers; the sentence and the table next to it say the same.
  import { zahl } from './api.svelte';
  import { niceTicks, type Point } from './overview-chart';

  let {
    kind,
    points,
    names,
    height = 150,
    interactive = false,
    label = '',
    marked = $bindable(-1),
  }: {
    kind: 'line' | 'columns';
    points: Point[];
    /** One name per value of a point, in the order of the values. */
    names: string[];
    height?: number;
    interactive?: boolean;
    label?: string;
    /** Position under the pointer in a tile; the tile shows its numbers in its head. */
    marked?: number;
  } = $props();

  let width = $state(0);
  let active = $state(-1);

  const pad = $derived({ l: interactive ? 48 : 36, r: 10, t: 12, b: 24 });
  const plotW = $derived(Math.max(1, width - pad.l - pad.r));
  const plotH = $derived(Math.max(1, height - pad.t - pad.b));
  const top = $derived(Math.max(1, ...points.map((p) => p.values[0])));
  const bottom = $derived(kind === 'line' ? Math.min(...points.map((p) => p.values[0])) : Math.max(0, ...points.map((p) => p.values[1] ?? 0)));
  // A line may leave out the zero (the axis would flatten it); columns always start at zero, else they lie about size.
  // Both directions of the columns have the same scale.
  const ticks = $derived(kind === 'line' ? niceTicks(bottom, top, 3) : [...(bottom ? [-bottom] : []), 0, top]);
  const lo = $derived(ticks[0]);
  const hi = $derived(ticks[ticks.length - 1]);
  const y = (v: number) => pad.t + (1 - (v - lo) / (hi - lo || 1)) * plotH;
  const band = $derived(plotW / Math.max(1, kind === 'line' ? points.length - 1 : points.length));
  const x = (i: number) => (kind === 'line' ? pad.l + (points.length === 1 ? plotW / 2 : i * band) : pad.l + (i + 0.5) * band);
  // About one label per 54 px, always including the last position.
  const every = $derived(Math.max(1, Math.ceil(points.length / Math.max(1, Math.floor(plotW / 72)))));
  const showLabel = (i: number) => (points.length - 1 - i) % every === 0;
  const barW = $derived(Math.max(6, Math.min(24, band * 0.56)));
  const path = $derived(points.map((p, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)},${y(p.values[0]).toFixed(1)}`).join(''));
  const area = $derived(`${path}L${x(points.length - 1).toFixed(1)},${pad.t + plotH}L${x(0).toFixed(1)},${pad.t + plotH}z`);
  const fmt = (v: number) => zahl(v);

  let drawing = $state<SVGSVGElement | null>(null);
  function at(clientX: number): number {
    const rel = clientX - (drawing?.getBoundingClientRect().left ?? 0) - pad.l;
    const i = kind === 'line' ? Math.round(rel / (band || 1)) : Math.floor(rel / (band || 1));
    return Math.min(points.length - 1, Math.max(0, i));
  }
  function pick(event: PointerEvent) {
    if (interactive && points.length) active = at(event.clientX);
  }
  /** For a tile, whose button lies over the chart: marks the position under the pointer. */
  export function mark(event: PointerEvent) {
    if (points.length) marked = at(event.clientX);
  }

  function key(event: KeyboardEvent) {
    if (!interactive) return;
    const last = points.length - 1;
    const next = { ArrowLeft: active - 1, ArrowRight: active + 1, Home: 0, End: last }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    active = Math.min(last, Math.max(0, next));
  }

  const tip = $derived.by(() => {
    if (active < 0 || !points[active]) return null;
    const p = points[active];
    const lines = [p.title, ...p.values.map((v, i) => `${names[i]}: ${fmt(v)}`), ...(p.extra ? [p.extra] : [])];
    const w = Math.max(...lines.map((l) => l.length)) * 6.6 + 20;
    const h = lines.length * 17 + 8;
    const px = x(active);
    const right = px + 14 + w < width - 4;
    const bx = right ? px + 14 : Math.max(4, px - 14 - w);
    const top = kind === 'line' ? y(p.values[0]) : pad.t;
    const by = Math.max(pad.t, Math.min(top - 4, height - pad.b - h - 2));
    return { lines, w, h, bx, by, px };
  });
</script>

<div bind:clientWidth={width} class="w-full" style="height:{height}px">
  {#if width > 0 && points.length}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
    <svg
      bind:this={drawing}
      {width}
      {height}
      role={interactive ? 'group' : undefined}
      aria-hidden={interactive ? undefined : 'true'}
      aria-label={interactive ? `${label}, mit den Pfeiltasten durch die Werte gehen. Die Tabelle darunter enthält dieselben Zahlen.` : undefined}
      tabindex={interactive ? 0 : undefined}
      class="block touch-pan-y overflow-visible rounded-md focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      onpointermove={pick}
      onpointerdown={pick}
      onpointerleave={() => (active = -1)}
      onfocus={() => active < 0 && (active = points.length - 1)}
      onblur={() => (active = -1)}
      onkeydown={key}
    >
      {#each ticks as t (t)}
        {#if kind === 'line'}<line x1={pad.l} x2={width} y1={y(t)} y2={y(t)} stroke="var(--border)" stroke-width="1.5" />{/if}
        {#if t >= 0 || y(t) - y(0) > 14}<text x="0" y={y(t) + 4} class="fill-muted-foreground text-[13px]">{fmt(Math.abs(t))}</text>{/if}
      {/each}
      {#if kind === 'line'}
        {@const last = points.length - 1}
        <path d={area} fill="var(--chart-1)" opacity="0.13" />
        <path d={path} fill="none" stroke="var(--chart-1)" stroke-width="2.5" stroke-linejoin="round" />
        <circle cx={x(last)} cy={y(points[last].values[0])} r="5" fill="var(--chart-1)" />
      {:else}
        {#each points as p, i (p.key)}
          {#each p.values as v, s (s)}
            {#if v > 0}
              <rect x={x(i) - barW / 2} y={s ? y(0) + 2 : y(v)} width={barW} height={Math.max(1, Math.abs(y(v) - y(0)) - (s ? 2 : 0))} rx="1" fill="var(--chart-{s + 1})" opacity={active < 0 || active === i ? 1 : 0.45} />
            {/if}
          {/each}
        {/each}
        <line x1={pad.l} x2={width} y1={y(0)} y2={y(0)} stroke="var(--foreground)" stroke-width="1.5" />
      {/if}
      {#if marked >= 0 && points[marked]}
        <line x1={x(marked)} x2={x(marked)} y1={pad.t} y2={height - pad.b} stroke="var(--muted-foreground)" stroke-width="1.5" />
      {/if}
      {#each points as p, i (p.key)}
        {#if showLabel(i)}
          {@const edge = x(i) + 28 > width}
          <text x={edge ? width : x(i)} y={height - 4} text-anchor={edge ? 'end' : 'middle'} class="fill-muted-foreground text-[13px] {i === active ? 'font-bold' : ''}">{p.axis}</text>
        {/if}
      {/each}
      {#if tip}
        {#if kind === 'line'}
          <line x1={tip.px} x2={tip.px} y1={pad.t} y2={height - pad.b} stroke="var(--muted-foreground)" stroke-dasharray="3 3" />
          <circle cx={tip.px} cy={y(points[active].values[0])} r="5" fill="var(--chart-1)" stroke="var(--background)" stroke-width="2" />
        {:else}
          <rect x={x(active) - band / 2} y={pad.t} width={band} height={plotH} fill="var(--foreground)" opacity="0.06" />
        {/if}
        <g data-testid="chart-tip" pointer-events="none">
          <rect x={tip.bx} y={tip.by} width={tip.w} height={tip.h} rx="8" fill="var(--background)" stroke="var(--border)" />
          {#each tip.lines as line, i (i)}
            <text x={tip.bx + 10} y={tip.by + 18 + i * 17} class="text-xs {i === 0 ? 'fill-foreground font-bold' : i <= names.length ? 'fill-foreground' : 'fill-muted-foreground'}">{line}</text>
          {/each}
        </g>
      {/if}
    </svg>
    {#if interactive}
      <p class="sr-only" aria-live="polite">{tip ? tip.lines.join(', ') : ''}</p>
    {/if}
  {/if}
</div>
