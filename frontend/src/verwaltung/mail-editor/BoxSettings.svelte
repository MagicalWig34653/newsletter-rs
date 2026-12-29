<script lang="ts">
  import type { Border, Frame } from './blocks';
  import ColorChoice from './ColorChoice.svelte';
  import NumberChoice from './NumberChoice.svelte';

  // One box: background, line around it, corners and the room inside.
  let { id, frame, onchange }: { id: string; frame: Frame; onchange: (f: Frame) => void } = $props();

  const set = (patch: Partial<Frame>) => onchange({ ...frame, ...patch });
  const border = (patch: Partial<Border>) => set({ border: { width: 1, color: '#d1d5db', ...frame.border, ...patch } });
  const pad = $derived(frame.padding ?? [0, 0, 0, 0]);
  const padding = (tb: number, lr: number) => set({ padding: [tb, lr, tb, lr] });
</script>

<ColorChoice id="{id}-background" label="Hintergrund" value={frame.background} fallback="#ffffff" onchange={(v) => set({ background: v })} />
<div class="flex min-h-9 items-center justify-between gap-2">
  <label for="{id}-line" class="text-sm">Rahmen</label>
  <select id="{id}-line" class="h-9 pointer-coarse:h-11 rounded-md border bg-background px-2 text-sm" value={frame.border ? (frame.border.style ?? 'solid') : ''} onchange={(e) => (e.currentTarget.value ? border({ style: e.currentTarget.value as 'solid' }) : set({ border: undefined }))}>
    <option value="">Ohne</option>
    <option value="solid">Durchgezogen</option>
    <option value="dashed">Gestrichelt</option>
    <option value="dotted">Gepunktet</option>
  </select>
</div>
{#if frame.border}
  <ColorChoice id="{id}-line-color" label="Rahmenfarbe" value={frame.border.color} fallback="#d1d5db" onchange={(v) => border({ color: v ?? '#d1d5db' })} />
  <NumberChoice id="{id}-line-width" label="Rahmenstärke" value={frame.border.width} min={1} max={20} onchange={(v) => border({ width: v ?? 1 })} />
  <div class="flex min-h-9 items-center justify-between gap-2">
    <label for="{id}-line-sides" class="text-sm">Rahmen wo</label>
    <select id="{id}-line-sides" class="h-9 pointer-coarse:h-11 rounded-md border bg-background px-2 text-sm" value={frame.border.sides ?? 'all'} onchange={(e) => border({ sides: e.currentTarget.value as 'all' })}>
      <option value="all">Ringsum</option>
      <option value="left">Links</option>
      <option value="top">Oben</option>
      <option value="bottom">Unten</option>
    </select>
  </div>
{/if}
<NumberChoice id="{id}-radius" label="Runde Ecken" value={frame.radius} max={60} onchange={(v) => set({ radius: v })} />
<NumberChoice id="{id}-padding-y" label="Innen oben und unten" value={pad[0]} max={80} onchange={(v) => padding(v ?? 0, pad[1])} />
<NumberChoice id="{id}-padding-x" label="Innen links und rechts" value={pad[1]} max={80} onchange={(v) => padding(pad[0], v ?? 0)} />
