<script lang="ts">
  import { Bold, CaseUpper, Italic } from '@lucide/svelte';
  import type { Block, Frame, Look } from './blocks';
  import BoxSettings from './BoxSettings.svelte';
  import ColorChoice from './ColorChoice.svelte';
  import FontChoice from './FontChoice.svelte';
  import NumberChoice from './NumberChoice.svelte';

  // "Aussehen" of one block: words, box, space and column. Folded away until wanted.
  let { block, onchange }: { block: Block; onchange: (b: Block) => void } = $props();

  const look = $derived(block.look ?? {});
  const set = (patch: Partial<Look>) => onchange({ ...block, look: { ...look, ...patch } });
  const words = $derived(block.type !== 'divider' && block.type !== 'spacer' && block.type !== 'image' && block.type !== 'html');
  // The box right around the block; a box around that one stays as it is.
  const depth = $derived((look.frames?.length ?? 0) - 1);
  const frame = $derived(depth < 0 ? null : look.frames![depth]);
  const setFrame = (f: Frame) => set({ frames: look.frames!.map((old, i) => (i === depth ? f : old)) });
  const toggleBox = (on: boolean) =>
    set({ frames: on ? [{ background: '#f3f4f6', padding: [16, 16, 16, 16], radius: 8 }] : (look.frames ?? []).slice(0, -1) });

  const tool = 'inline-flex size-9 pointer-coarse:size-11 cursor-pointer items-center justify-center rounded-md border bg-background hover:bg-muted aria-pressed:border-foreground aria-pressed:bg-muted';
  const boldByDefault = $derived(block.type === 'heading' || block.type === 'button' || block.type === 'schedule');
  const bold = $derived(look.bold ?? boldByDefault);
</script>

<details class="rounded-md border px-3" data-testid="look-settings">
  <summary class="cursor-pointer py-2 pointer-coarse:py-3 text-sm font-semibold">Aussehen</summary>
  <div class="flex flex-col gap-2 pb-3">
    {#if words}
      <FontChoice id="look-font" value={look.font} onchange={(v) => set({ font: v })} />
      <NumberChoice id="look-size" label="Schriftgröße" value={look.size} min={8} max={72} onchange={(v) => set({ size: v })} />
      <ColorChoice id="look-color" label="Schriftfarbe" value={look.color} fallback={block.type === 'button' ? '#ffffff' : '#1f2937'} onchange={(v) => set({ color: v })} />
      {#if block.type !== 'button'}
        <ColorChoice id="look-link" label="Farbe der Links" value={look.link_color} fallback="#0054a3" onchange={(v) => set({ link_color: v })} />
      {/if}
      <div class="flex gap-1" role="group" aria-label="Schriftart">
        <button type="button" class={tool} aria-pressed={bold} aria-label="Ganz fett" title="Ganz fett" onclick={() => set({ bold: !bold })}><Bold size={16} aria-hidden="true" /></button>
        <button type="button" class={tool} aria-pressed={!!look.italic} aria-label="Ganz kursiv" title="Ganz kursiv" onclick={() => set({ italic: !look.italic || undefined })}><Italic size={16} aria-hidden="true" /></button>
        <button type="button" class={tool} aria-pressed={!!look.uppercase} aria-label="Großbuchstaben" title="Großbuchstaben" onclick={() => set({ uppercase: !look.uppercase || undefined })}><CaseUpper size={16} aria-hidden="true" /></button>
      </div>
    {/if}
    {#if block.type === 'button'}
      <ColorChoice id="look-fill" label="Knopffarbe" value={block.fill} fallback="#0054a3" onchange={(v) => onchange({ ...block, fill: v })} />
      <NumberChoice id="look-button-radius" label="Runde Ecken am Knopf" value={block.radius} max={60} onchange={(v) => onchange({ ...block, radius: v })} />
    {/if}
    <NumberChoice id="look-space" label="Abstand darunter" value={look.space} max={120} onchange={(v) => set({ space: v })} />
    <label class="flex min-h-9 pointer-coarse:min-h-11 items-center gap-2 text-sm">
      <input type="checkbox" class="size-4" checked={!!frame} onchange={(e) => toggleBox(e.currentTarget.checked)} />
      Kasten darum
    </label>
    {#if frame}
      <BoxSettings id="look-box" {frame} onchange={setFrame} />
    {/if}
    <div class="flex min-h-9 items-center justify-between gap-2">
      <label for="look-column" class="text-sm">Spalte</label>
      <select id="look-column" class="h-9 pointer-coarse:h-11 rounded-md border bg-background px-2 text-sm" value={look.column ?? 0} onchange={(e) => set({ column: Number(e.currentTarget.value) || undefined, column_width: undefined })}>
        <option value={0}>Ganze Breite</option>
        {#each [1, 2, 3, 4] as n (n)}<option value={n}>Spalte {n}</option>{/each}
      </select>
    </div>
    <p class="m-0 text-xs text-muted-foreground">Bausteine nacheinander in Spalte 1 und 2 stehen nebeneinander. Gleiche Kästen hintereinander werden ein Kasten.</p>
  </div>
</details>
