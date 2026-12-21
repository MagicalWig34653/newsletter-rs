<script lang="ts">
  // A plain SVG chart without a library: one line, or stacked columns (two series on top of each other) per position. In the large view
  // (`interactive`) pointing at or arrowing to a position shows the exact numbers next to it. The picture itself is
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
  }: {
    kind: 'line' | 'columns';
    points: Point[];
    /** One name per value of a point, in the order of the values. */
    names: string[];
    height?: number;
    interactive?: boolean;
    label?: string;
  } = $props();

  let width = $state(0);
  let active = $state(-1);

  const pad = $derived({ l: kind === 'line' ? 44 : 32, r: kind === 'line' ? 46 : 10, t: 10, b: 24 });
  const plotW = $derived(Math.max(1, width - pad.l - pad.r));
  const plotH = $derived(Math.max(1, height - pad.t - pad.b));
  // Columns stack their series, so the axis must reach the sum of a position.
  const all = $derived(kind === 'line' ? points.flatMap((p) => p.values) : points.map((p) => p.values.reduce((a, b) => a + b, 0)));
  // A line may leave out the zero (the axis would flatten it); columns always start at zero, else they lie about size.
  const ticks = $derived(
    kind === 'line'
      ? niceTicks(Math.min(...all), Math.max(...all), 3)
      : niceTicks(0, Math.max(1, ...all), 3),
  );
  const lo = $derived(ticks[0]);
  const hi = $derived(ticks[ticks.length - 1]);
  const y = (v: number) => pad.t + (1 - (v - lo) / (hi - lo || 1)) * plotH;
  const band = $derived(plotW / Math.max(1, kind === 'line' ? points.length - 1 : points.length));
  const x = (i: number) => (kind === 'line' ? pad.l + (points.length === 1 ? plotW / 2 : i * band) : pad.l + (i + 0.5) * band);
  // About one label per 54 px, always including the last position.
  const every = $derived(Math.max(1, Math.ceil(points.length / Math.max(1, Math.floor(plotW / 54)))));
  const showLabel = (i: number) => (points.length - 1 - i) % every === 0;
  const barW = $derived(Math.max(4, Math.min(24, band * 0.86)));
  // The second series of the columns is hatched: it stays tellable from the first without colour vision.
  const uid = `hatch-${Math.random().toString(36).slice(2, 8)}`;
  const path = $derived(points.map((p, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)},${y(p.values[0]).toFixed(1)}`).join(''));
  const fmt = (v: number) => zahl(v);

  function pick(event: PointerEvent) {
    if (!interactive || !points.length) return;
    const box = (event.currentTarget as SVGElement).getBoundingClientRect();
    const rel = event.clientX - box.left - pad.l;
    const i = kind === 'line' ? Math.round(rel / (band || 1)) : Math.floor(rel / (band || 1));
    active = Math.min(points.length - 1, Math.max(0, i));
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
      <defs>
        <pattern id={uid} width="4" height="4" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <rect width="4" height="4" fill="var(--background)" />
          <rect width="2" height="4" fill="var(--chart-2)" />
        </pattern>
      </defs>
      {#each ticks as t (t)}
        <line x1={pad.l} x2={width - pad.r} y1={y(t)} y2={y(t)} stroke="var(--border)" stroke-width="1" />
        <text x={pad.l - 6} y={y(t) + 4} text-anchor="end" class="fill-muted-foreground text-[11px]">{fmt(t)}</text>
      {/each}
      {#if kind === 'line'}
        <path d={path} fill="none" stroke="var(--chart-1)" stroke-width="2.25" stroke-linejoin="round" stroke-linecap="round" />
        {@const last = points.length - 1}
        <circle cx={x(last)} cy={y(points[last].values[0])} r="4" fill="var(--chart-1)" stroke="var(--background)" stroke-width="2" />
        {#if active < 0}
          <text x={x(last) + 8} y={y(points[last].values[0]) + 4} class="fill-foreground text-xs font-bold">{fmt(points[last].values[0])}</text>
        {/if}
      {:else}
        {#each points as p, i (p.key)}
          {#each p.values as v, s (s)}
            {@const below = p.values.slice(0, s).reduce((a, b) => a + b, 0)}
            {#if v > 0}
              <rect x={x(i) - barW / 2} y={y(below + v)} width={barW} height={Math.max(1, y(below) - y(below + v))} rx="1.5" fill={s === 1 ? `url(#${uid})` : `var(--chart-${s + 1})`} stroke={s === 1 ? 'var(--chart-2)' : 'none'} stroke-width="1" opacity={active < 0 || active === i ? 1 : 0.45} />
            {/if}
          {/each}
        {/each}
      {/if}
      {#each points as p, i (p.key)}
        {#if showLabel(i)}
          <text x={x(i)} y={height - 7} text-anchor="middle" class="fill-muted-foreground text-[11px] {i === active ? 'font-bold' : ''}">{p.axis}</text>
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
