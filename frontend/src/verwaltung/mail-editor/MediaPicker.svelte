<script lang="ts">
  // "Bild wählen" of the image block: the images of "Medien" to pick from. Uploading is the dialog of "Medien"
  // itself, so there is one way to upload; the new image lands in "Medien" and in this list.
  import { ImagePlus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import MediaUpload from '../MediaUpload.svelte';
  import { size, type ListedMedium } from '../media';

  let { open = $bindable(false), onpick, flagMissingDescription = true }: {
    open: boolean;
    onpick: (m: ListedMedium) => void;
    /** Off where the description plays no part, e.g. the logo of the administration. */
    flagMissingDescription?: boolean;
  } = $props();

  let list = $state<ListedMedium[] | null>(null);
  let failed = $state<string | null>(null);
  let uploading = $state(false);

  async function load() {
    failed = null;
    const r = await anfrage<{ media: ListedMedium[] }>('GET', 'media');
    if (r.status === 200) list = r.daten.media.filter((m) => m.mime.startsWith('image/'));
    else failed = r.fehler ?? 'Die Bilder lassen sich gerade nicht laden.';
  }
  $effect(() => {
    if (open) void load();
  });
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-2xl" data-testid="media-picker">
    <Dialog.Header>
      <Dialog.Title>Bild wählen</Dialog.Title>
      <Dialog.Description>Bilder aus „Medien“. Ein neues Bild landet beim Hochladen dort und steht danach hier.</Dialog.Description>
    </Dialog.Header>
    <div class="flex">
      <Button type="button" variant="outline" onclick={() => (uploading = true)}><ImagePlus size={16} aria-hidden="true" /> Hochladen</Button>
    </div>
    {#if failed}
      <Meldung>{failed} <button type="button" class="cursor-pointer border-0 bg-transparent p-0 font-semibold underline" onclick={() => void load()}>Erneut versuchen</button></Meldung>
    {:else if !list}
      <Laden text="Bilder werden geladen …" />
    {:else if !list.length}
      <p class="m-0 rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">Unter „Medien“ gibt es noch kein Bild. Mit „Hochladen“ kommt das erste dazu.</p>
    {:else}
      <ul class="m-0 grid list-none grid-cols-2 gap-3 p-0 sm:grid-cols-3">
        {#each list as m (m.id)}
          <li>
            <button type="button" class="flex w-full cursor-pointer flex-col gap-1 rounded-lg border bg-background p-2 text-left hover:bg-muted" onclick={() => { onpick(m); open = false; }}>
              <img src={m.preview} alt="" class="aspect-[4/3] w-full rounded bg-muted object-contain" loading="lazy" />
              <span class="truncate text-sm font-medium" title={m.filename}>{m.filename}</span>
              <span class="text-xs text-muted-foreground">{m.width} × {m.height} · {size(m.bytes)}</span>
              {#if flagMissingDescription && !m.alt_text.trim()}<span class="text-xs font-medium text-destructive">Beschreibung fehlt</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </Dialog.Content>
</Dialog.Root>

<MediaUpload bind:open={uploading} onclose={() => void load()} />
