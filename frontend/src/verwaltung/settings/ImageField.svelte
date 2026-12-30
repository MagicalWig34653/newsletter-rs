<script lang="ts">
  // One image of the branding: what is chosen, "Ändern" (pick or upload, the dialog of "Medien") and "Entfernen".
  // Nothing is saved here; the page's "Speichern" does that.
  import { Button } from '$lib/components/ui/button';
  import MediaPicker from '../mail-editor/MediaPicker.svelte';
  import type { ListedMedium } from '../media';

  let {
    id,
    title,
    hint,
    src,
    dark = false,
    error = null,
    onpick,
    onremove,
    flagMissingDescription = true,
  }: {
    id: string;
    title: string;
    /** What happens without an own image, or what suits. */
    hint: string;
    src: string | null;
    dark?: boolean;
    error?: string | null;
    onpick: (m: ListedMedium) => void;
    onremove: () => void;
    flagMissingDescription?: boolean;
  } = $props();

  let picking = $state(false);
</script>

<div {id} class="grid gap-1.5" role="group" aria-labelledby="{id}-title">
  <span id="{id}-title" class="text-sm font-medium">{title}</span>
  <div class="flex flex-wrap items-center gap-2">
    {#if src}<img class="max-h-20 max-w-40 rounded border p-2 {dark ? 'bg-neutral-900' : 'bg-white'}" {src} alt={`Gewählt: ${title}`} />{/if}
    <span class="flex gap-2">
      <Button type="button" variant="outline" class="min-h-10" onclick={() => (picking = true)}>{src ? 'Ändern' : 'Bild wählen'}</Button>
      {#if src}<Button type="button" variant="ghost" class="min-h-10" onclick={onremove}>Entfernen</Button>{/if}
    </span>
  </div>
  <p class="m-0 text-xs text-muted-foreground"><span class="laden-wert">{hint}</span></p>
  {#if error}<p class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
</div>
<MediaPicker bind:open={picking} {onpick} {flagMissingDescription} />
