<script lang="ts">
  // Upload of several files (concept view M.3): one after the other, each with before/after size; images also with a
  // description. `kind` limits the choice where only a picture or only a PDF fits.
  import { FilePlus, FileText, ImagePlus, LoaderCircle } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from './api.svelte';
  import { encodeFile, isPdf, MAX_DESCRIPTION, reduction, size, type MediumDetail } from './media';
  import StatusIcon from './StatusIcon.svelte';
  import StatusLabel from './StatusLabel.svelte';

  let { open = $bindable(false), onclose, kind }: { open: boolean; onclose: (uploaded: number[]) => void; kind?: 'image' | 'pdf' } = $props();

  const words = $derived(
    {
      image: { title: 'Bilder hochladen', hint: 'JPEG, PNG, GIF oder WebP, je höchstens 15 MB. Große Bilder werden auf 1200 Pixel Breite verkleinert.', many: 'Bilder', accept: 'image/*' },
      pdf: { title: 'PDF hochladen', hint: 'Je höchstens 15 MB. PDFs bleiben, wie sie sind.', many: 'PDFs', accept: 'application/pdf' },
      both: { title: 'Dateien hochladen', hint: 'Bilder (JPEG, PNG, GIF, WebP) und PDFs, je höchstens 15 MB. Große Bilder werden auf 1200 Pixel Breite verkleinert, PDFs bleiben, wie sie sind.', many: 'Dateien', accept: 'image/*,application/pdf' },
    }[kind ?? 'both'],
  );

  type Item = {
    key: number;
    name: string;
    before: number;
    state: 'waiting' | 'uploading' | 'done' | 'failed';
    error: string | null;
    medium: MediumDetail | null;
    description: string;
    saved: string;
  };

  let items = $state<Item[]>([]);
  let input = $state<HTMLInputElement>();
  let next = 0;
  // One upload and one save at a time; closing waits for both.
  let uploads: Promise<unknown> = Promise.resolve();
  let saves: Promise<unknown> = Promise.resolve();

  const busy = $derived(items.some((i) => i.state === 'waiting' || i.state === 'uploading'));
  // Failed files stay on top.
  const shown = $derived([...items].sort((a, b) => Number(b.state === 'failed') - Number(a.state === 'failed')));

  async function upload(key: number, file: File) {
    const item = () => items.find((i) => i.key === key);
    const current = item();
    if (!current) return;
    current.state = 'uploading';
    const encoded = await encodeFile(file);
    let error = 'error' in encoded ? encoded.error : null;
    let medium: MediumDetail | null = null;
    if ('data' in encoded) {
      const r = await anfrage<MediumDetail>('POST', 'media', { filename: file.name, data: encoded.data });
      if (r.status === 200) medium = r.daten;
      else error = r.fehler;
    }
    const done = item();
    if (!done) return;
    done.medium = medium;
    done.error = error;
    done.state = medium ? 'done' : 'failed';
  }

  // Files dropped on the area count like chosen ones.
  let dragging = $state(false);

  function choose() {
    const files = [...(input?.files ?? [])];
    if (input) input.value = '';
    add(files);
  }

  function dropped(event: DragEvent) {
    event.preventDefault();
    dragging = false;
    add([...(event.dataTransfer?.files ?? [])]);
  }

  function add(files: File[]) {
    for (const file of files) {
      const key = ++next;
      items.push({ key, name: file.name, before: file.size, state: 'waiting', error: null, medium: null, description: '', saved: '' });
      uploads = uploads.then(() => upload(key, file));
    }
  }

  function save(item: Item) {
    const text = item.description.trim();
    if (!item.medium || text === item.saved) return;
    const id = item.medium.id;
    item.saved = text;
    saves = saves.then(async () => {
      const r = await anfrage('POST', `media/${id}/alt-text`, { alt_text: text });
      if (r.status !== 200) {
        item.saved = '';
        item.error = `Die Beschreibung ist noch nicht gespeichert. ${r.fehler ?? ''}`;
      }
    });
  }

  async function finish() {
    open = false;
    await uploads;
    items.forEach(save);
    await saves;
    const uploaded = items.flatMap((i) => (i.medium ? [i.medium.id] : []));
    items = [];
    onclose(uploaded);
  }
</script>

<Dialog.Root bind:open={() => open, (value) => { if (!value) void finish(); }}>
  <Dialog.Content class="flex max-h-[calc(100dvh-2rem)] flex-col sm:max-w-xl">
    <Dialog.Header>
      <Dialog.Title>{words.title}</Dialog.Title>
      <Dialog.Description>{words.hint}</Dialog.Description>
    </Dialog.Header>

    <input bind:this={input} type="file" accept={words.accept} multiple class="sr-only" tabindex="-1" aria-label={`${words.many} auswählen`} onchange={choose} />
    <div
      role="group"
      aria-label={`${words.many} ablegen`}
      data-testid="drop-area"
      class="flex flex-col items-center gap-2 rounded-lg border-2 border-dashed p-4 text-center transition-colors {dragging ? 'border-on bg-muted' : 'border-border'}"
      ondragover={(e) => { e.preventDefault(); dragging = true; }}
      ondragleave={() => (dragging = false)}
      ondrop={dropped}
    >
      <p class="m-0 text-sm text-muted-foreground">{dragging ? 'Zum Hochladen loslassen' : `${kind ? words.many : 'Bilder und PDFs'} hierher ziehen oder auswählen`}</p>
      <Button type="button" variant={items.length ? 'outline' : 'default'} class="h-10" onclick={() => input?.click()}>
        {#if kind === 'image'}<ImagePlus size={16} aria-hidden="true" />{:else}<FilePlus size={16} aria-hidden="true" />{/if}{items.length ? `Weitere ${words.many} auswählen` : `${words.many} auswählen`}
      </Button>
    </div>

    {#if items.length}
      <ul class="m-0 flex min-h-0 flex-1 list-none flex-col gap-2 overflow-y-auto p-0">
        {#each shown as item (item.key)}
          <li class="flex flex-col gap-2 rounded-lg border p-3 {item.state === 'failed' ? 'border-destructive/40' : ''}">
            <div class="flex items-start gap-3">
              <div class="flex size-14 shrink-0 items-center justify-center overflow-hidden rounded-md bg-muted">
                {#if item.medium && isPdf(item.medium)}
                  <FileText size={24} class="text-muted-foreground" aria-hidden="true" />
                {:else if item.medium}
                  <img src={item.medium.preview} alt="" class="size-full object-contain" />
                {:else if item.state === 'failed'}
                  <StatusIcon status="failed" size={20} />
                {:else}
                  <LoaderCircle size={20} class="animate-spin text-muted-foreground" aria-hidden="true" />
                {/if}
              </div>
              <div class="min-w-0 flex-1">
                <p class="m-0 truncate font-medium" title={item.name}>{item.name}</p>
                <p class="m-0 text-xs text-muted-foreground" role="status">
                  {#if item.medium}
                    <StatusLabel status="ok" word="Hochgeladen: {reduction(item.medium).line}" size={14} />
                  {:else if item.state === 'uploading'}
                    Wird hochgeladen … ({size(item.before)})
                  {:else if item.state === 'waiting'}
                    <StatusLabel status="waiting" word="Wartet ({size(item.before)})" size={14} />
                  {:else}
                    Nicht hochgeladen
                  {/if}
                </p>
                {#if item.medium}<p class="m-0 text-xs text-muted-foreground">{reduction(item.medium).notes.join(' ')}</p>{/if}
                {#if item.medium && item.medium.filename !== item.name}<p class="m-0 text-xs text-muted-foreground" data-testid="link-name">Im Link heißt die Datei „{item.medium.filename}“, ohne Leer- und Sonderzeichen.</p>{/if}
                {#if item.medium?.first_frame_only}<p class="m-0 text-[13px]"><StatusLabel status="warning" word="Die Animation war größer als 1 MB, übernommen ist nur das erste Bild." /></p>{/if}
                {#if item.error}<p class="m-0 text-sm text-destructive" role="alert">{item.error}</p>{/if}
              </div>
            </div>
            {#if item.medium && !isPdf(item.medium)}
              <Input
                aria-label={`Beschreibung für ${item.name}`}
                placeholder="Beschreibung: Was ist zu sehen?"
                maxlength={MAX_DESCRIPTION}
                class="h-10"
                bind:value={item.description}
                onchange={() => save(item)}
              />
            {/if}
          </li>
        {/each}
      </ul>
      {#if items.some((i) => i.medium && !isPdf(i.medium))}
        <p class="m-0 text-xs text-muted-foreground">Die Beschreibung wird vorgelesen und erscheint, wenn ein Bild nicht lädt. Sie lässt sich auch später eintragen.</p>
      {/if}
    {/if}

    <Dialog.Footer>
      <Button type="button" variant="outline" class="h-10" onclick={finish}>{busy ? 'Schließen, Rest lädt weiter' : 'Fertig'}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
