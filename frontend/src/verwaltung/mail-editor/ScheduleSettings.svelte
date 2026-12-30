<script lang="ts">
  import { Plus, Trash2 } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import type { Block, ScheduleRow } from './blocks';
  import ColorChoice from './ColorChoice.svelte';

  let { block, error, onchange }: { block: Extract<Block, { type: 'schedule' }>; error: string | null; onchange: (b: Block) => void } = $props();

  const rows = (next: ScheduleRow[]) => onchange({ ...block, rows: next });
  const row = (i: number, patch: Partial<ScheduleRow>) => rows(block.rows.map((r, j) => (j === i ? { ...r, ...patch } : r)));
</script>

<ul class="m-0 flex list-none flex-col gap-2 p-0">
  {#each block.rows as r, i (i)}
    <li class="flex flex-col gap-1 rounded-md border p-2">
      <div class="flex gap-1">
        <Input aria-label="Uhrzeit, Zeile {i + 1}" value={r.time} oninput={(e) => row(i, { time: e.currentTarget.value })} />
        <button type="button" class="inline-flex size-9 pointer-coarse:size-11 shrink-0 cursor-pointer items-center justify-center rounded-md border bg-background hover:bg-muted disabled:cursor-default disabled:opacity-40" aria-label="Zeile {i + 1} löschen" title="Zeile löschen" disabled={block.rows.length === 1} onclick={() => rows(block.rows.filter((_, j) => j !== i))}><Trash2 size={15} aria-hidden="true" /></button>
      </div>
      <Input aria-label="Was dann ist, Zeile {i + 1}" value={r.text} oninput={(e) => row(i, { text: e.currentTarget.value })} />
    </li>
  {/each}
</ul>
<Button type="button" variant="outline" size="sm" class="self-start" onclick={() => rows([...block.rows, { time: '', text: '' }])}><Plus size={16} aria-hidden="true" />Zeile dazu</Button>
<ColorChoice id="schedule-time-color" label="Farbe der Uhrzeiten" value={block.time_color} fallback="#1f2937" onchange={(v) => onchange({ ...block, time_color: v })} />
<ColorChoice id="schedule-line-color" label="Farbe der Linien" value={block.line_color} fallback="#e5e7eb" onchange={(v) => onchange({ ...block, line_color: v })} />
{#if error}<p class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
