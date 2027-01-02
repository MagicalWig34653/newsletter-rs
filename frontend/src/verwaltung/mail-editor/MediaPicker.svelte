<script lang="ts">
  // Picking from "Medien": an image for the image block and the branding, a PDF as link target. Uploading is the
  // dialog of "Medien" itself, so there is one way to upload; the new file lands in "Medien" and in this list.
  import { FilePlus, FileText, ImagePlus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import MediaUpload from '../MediaUpload.svelte';
  import { isPdf, isStorageFull, size, type ListedMedium, type StorageUse } from '../media';

  let { open = $bindable(false), onpick, kind = 'image', flagMissingDescription = true }: {
    open: boolean;
    onpick: (m: ListedMedium) => void;
    kind?: 'image' | 'pdf';
    /** Off where the description plays no part, e.g. the logo of the administration. */
    flagMissingDescription?: boolean;
  } = $props();
  const pdf = $derived(kind === 'pdf');

  let list = $state<ListedMedium[] | null>(null);
  let failed = $state<string | null>(null);
  let uploading = $state(false);
  // A full storage refuses every upload, so the button is locked and says why.
  let full = $state(false);

  async function load() {
    failed = null;
    const r = await anfrage<StorageUse & { media: ListedMedium[] }>('GET', 'media');
    if (r.status === 200) {
      list = r.daten.media.filter((m) => isPdf(m) === pdf);
      full = isStorageFull(r.daten);
    } else failed = r.fehler ?? '„Medien“ lässt sich gerade nicht laden.';
  }
  $effect(() => {
    if (open) void load();
  });
  // One window at a time: the upload takes the place of the list, and a single new file is chosen by itself.
  function upload() {
    open = false;
    uploading = true;
  }
  async function afterUpload(ids: number[]) {
    // Nothing uploaded: the list is back at once, not after a reload that could open it over the next click.
    if (!ids.length) {
      open = true;
      return;
    }
    await load();
    const made = ids.length === 1 ? list?.find((m) => m.id === ids[0]) : undefined;
    if (made) onpick(made);
    else open = true;
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-2xl" data-testid="media-picker">
    <Dialog.Header>
      <Dialog.Title>{pdf ? 'PDF wählen' : 'Bild wählen'}</Dialog.Title>
      <Dialog.Description>{pdf ? 'PDFs aus „Medien“. In der Mail steht der Link, die Datei hängt nicht an.' : 'Bilder aus „Medien“. Ein neues Bild landet beim Hochladen dort und steht danach hier.'}</Dialog.Description>
    </Dialog.Header>
    <div class="flex">
      <Button type="button" variant="outline" disabled={full} onclick={upload}>{#if pdf}<FilePlus size={16} aria-hidden="true" />{:else}<ImagePlus size={16} aria-hidden="true" />{/if} Hochladen</Button>
    </div>
    {#if full}<p class="m-0 text-sm text-destructive" role="alert">Der Speicher ist voll. Löschen Sie unter „Medien“ Bilder oder PDFs, die „Noch nicht verwendet“ sind, dann geht das Hochladen wieder.</p>{/if}
    {#if failed}
      <Ladefehler message={failed} retry={load} />
    {:else if !list}
      <Laden text={pdf ? 'PDFs werden geladen …' : 'Bilder werden geladen …'} />
    {:else if !list.length}
      <p class="m-0 rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">Unter „Medien“ gibt es noch kein {pdf ? 'PDF' : 'Bild'}. Mit „Hochladen“ kommt das erste dazu.</p>
    {:else}
      <ul class="m-0 grid list-none grid-cols-2 gap-3 p-0 sm:grid-cols-3">
        {#each list as m (m.id)}
          <li>
            <button type="button" class="flex w-full cursor-pointer flex-col gap-1 rounded-lg border bg-background p-2 text-left hover:bg-muted" onclick={() => { onpick(m); open = false; }}>
              {#if pdf}
                <span class="flex aspect-[4/3] w-full items-center justify-center rounded bg-muted text-muted-foreground"><FileText size={40} aria-hidden="true" /></span>
              {:else}
                <img src={m.preview} alt="" class="aspect-[4/3] w-full rounded bg-muted object-contain" loading="lazy" />
              {/if}
              <span class="text-sm font-medium [overflow-wrap:anywhere]">{m.filename}</span>
              <span class="text-xs text-muted-foreground">{pdf ? 'PDF' : `${m.width} × ${m.height}`} · {size(m.bytes)}</span>
              {#if !pdf && flagMissingDescription && !m.alt_text.trim()}<span class="text-xs font-medium text-destructive">Beschreibung fehlt</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </Dialog.Content>
</Dialog.Root>

<MediaUpload bind:open={uploading} {kind} onclose={(ids) => void afterUpload(ids)} />
