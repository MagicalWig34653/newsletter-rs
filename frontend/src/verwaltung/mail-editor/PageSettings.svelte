<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import type { Block, Frame, Look } from './blocks';
  import BoxSettings from './BoxSettings.svelte';
  import ColorChoice from './ColorChoice.svelte';
  import FontChoice from './FontChoice.svelte';
  import NumberChoice from './NumberChoice.svelte';

  // The look of the whole mail: around it, the card in the middle and the words.
  let { block, error, onchange, onreset }: { block: Extract<Block, { type: 'page' }>; error: string | null; onchange: (b: Block) => void; onreset: () => void } = $props();

  const look = $derived(block.look ?? {});
  const set = (patch: Partial<Look>) => onchange({ ...block, look: { ...look, ...patch } });
  // Without a card of its own the mail stands on the usual white one.
  const usual = $derived<Frame>({ background: '#ffffff', radius: 8, padding: block.whole ? [32, 48, 20, 48] : [32, 32, 16, 32] });
  const card = $derived(block.card ?? usual);
</script>

<ColorChoice id="page-background" label="Farbe um die Mail" value={block.background} fallback="#f4f4f5" onchange={(v) => onchange({ ...block, background: v })} />
<NumberChoice id="page-width" label="Breite der Mail" value={block.width} min={320} max={900} onchange={(v) => onchange({ ...block, width: v })} />
<BoxSettings id="page-card" frame={card} onchange={(f) => onchange({ ...block, card: f })} />
<FontChoice id="page-font" value={look.font} onchange={(v) => set({ font: v })} />
<NumberChoice id="page-size" label="Schriftgröße" value={look.size} min={8} max={72} onchange={(v) => set({ size: v })} />
<ColorChoice id="page-color" label="Schriftfarbe" value={look.color} fallback="#1f2937" onchange={(v) => set({ color: v })} />
<ColorChoice id="page-link" label="Farbe der Links" value={look.link_color} fallback="#0054a3" onchange={(v) => set({ link_color: v })} />
{#if error}<p class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
<Button type="button" variant="outline" size="sm" class="self-start" onclick={onreset}>Zurück zum üblichen Aussehen</Button>
