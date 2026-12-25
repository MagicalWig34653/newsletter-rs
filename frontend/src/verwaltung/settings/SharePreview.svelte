<script lang="ts">
  import type { LinkPreview } from './model';

  let { preview: p }: { preview: LinkPreview } = $props();
</script>

<figure class="m-0 grid max-w-md gap-1" data-testid="link-preview">
  <figcaption class="text-sm text-muted-foreground">So etwa sieht ein geteilter Link aus:</figcaption>
  <div class="overflow-hidden rounded-xl border bg-muted {p.image && !p.image.large ? 'grid grid-cols-[5rem_1fr] items-center gap-3 p-3' : ''}">
    {#if p.image}
      <img class={p.image.large ? 'block aspect-[1.91/1] w-full bg-white object-cover' : 'block size-20 rounded-md bg-white object-contain p-1'} src={p.image.src} alt="Bild der Vorschau" />
    {/if}
    <div class="min-w-0 {p.image && !p.image.large ? '' : 'p-3'}">
      <p class="m-0 truncate text-xs text-muted-foreground"><span class="laden-wert">{p.domain}</span></p>
      <p class="m-0 line-clamp-2 font-semibold [overflow-wrap:anywhere]" data-testid="link-preview-title"><span class="laden-wert">{p.title}</span></p>
      {#if p.description}<p class="m-0 line-clamp-2 text-sm [overflow-wrap:anywhere]" data-testid="link-preview-description">{p.description}</p>{/if}
    </div>
  </div>
</figure>
