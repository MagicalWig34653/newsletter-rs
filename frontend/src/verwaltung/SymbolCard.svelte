<script lang="ts">
  // Symbol of the newsletter on its reader pages (card F687B460): upload or pick an image, see it in the browser tab
  // and on the home screen. Saves at once; the page's "Speichern" does not touch it.
  import { ImagePlus, LoaderCircle } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, href } from './api.svelte';
  import { encodeFile } from './media';
  import Meldung from './Meldung.svelte';

  let {
    value,
    choices,
    editable,
    prefix,
    saved,
  }: {
    /** Id of the chosen image, empty without one. */
    value: string;
    choices: { id: number; name: string; src: string }[];
    editable: boolean;
    /** Path the reader pages of this newsletter live below. */
    prefix: string;
    saved: () => Promise<void>;
  } = $props();

  let input = $state<HTMLInputElement>();
  let running = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  // The preview shows exactly what readers get; this makes the browser fetch it again after a change.
  let version = $state(Date.now());

  async function choose(id: string) {
    running = true;
    message = null;
    const r = await anfrage('POST', 'settings', { symbol_media_id: id });
    if (r.status === 200) {
      await saved();
      version = Date.now();
      message = { art: 'ok', text: id ? 'Gespeichert. Leser sehen das neue Symbol, spätestens nach einer Stunde.' : 'Entfernt. Leser sehen wieder den Anfangsbuchstaben.' };
    } else message = { art: 'fehler', text: r.fehler ?? 'Das Symbol ließ sich nicht speichern.' };
    running = false;
  }

  async function upload() {
    const file = input?.files?.[0];
    if (input) input.value = '';
    if (!file) return;
    running = true;
    message = null;
    const encoded = await encodeFile(file);
    let error = 'error' in encoded ? encoded.error : null;
    if ('data' in encoded) {
      const r = await anfrage<{ id: number }>('POST', 'media', { filename: file.name, data: encoded.data });
      if (r.status === 200) return choose(String(r.daten.id));
      error = r.fehler ?? 'Das Bild ließ sich nicht hochladen.';
    }
    message = { art: 'fehler', text: error ?? '' };
    running = false;
  }
</script>

<section class="grid content-start gap-4 rounded-xl border p-5 lg:col-span-2" aria-labelledby="symbol">
  <div>
    <h2 id="symbol" class="text-base">Symbol</h2>
    <p class="m-0 text-sm text-muted-foreground">Erscheint auf allen Seiten für Leser im Browser-Tab und auf dem Home-Bildschirm. Am besten ein quadratisches Bild, mindestens 512 × 512 Pixel.</p>
    {#if editable}<p class="m-0 mt-1 text-sm font-medium">Wird beim Wählen sofort gespeichert, ohne den Knopf „Speichern“.</p>{/if}
  </div>

  <div class="flex flex-wrap items-end gap-6">
    <figure class="m-0 grid gap-1.5">
      <div class="flex w-56 items-center gap-2 rounded-t-lg border border-b-0 bg-muted px-3 py-2">
        <img src={`${prefix}/favicon.ico?v=${version}`} alt="Symbol im Browser-Tab" class="size-4 shrink-0" />
        <span class="truncate text-sm">Anmeldung</span>
      </div>
      <figcaption class="text-xs text-muted-foreground">Im Browser-Tab</figcaption>
    </figure>
    <figure class="m-0 grid justify-items-center gap-1.5">
      <img src={`${prefix}/apple-touch-icon.png?v=${version}`} alt="Symbol auf dem Home-Bildschirm" class="size-16 rounded-2xl border" />
      <figcaption class="text-xs text-muted-foreground">Auf dem Home-Bildschirm</figcaption>
    </figure>
  </div>
  {#if editable && !value}<p class="m-0 text-sm text-muted-foreground">Ohne eigenes Bild steht dort der Anfangsbuchstabe auf der Akzentfarbe.</p>{/if}

  {#if editable}
    <input bind:this={input} type="file" accept="image/png,image/jpeg,image/webp,image/gif" class="sr-only" tabindex="-1" aria-label="Bild für das Symbol auswählen" onchange={upload} />
    <div class="flex flex-wrap items-center gap-2">
      <Button type="button" variant="outline" class="h-10" disabled={running} onclick={() => input?.click()}>
        {#if running}<LoaderCircle size={16} class="animate-spin" aria-hidden="true" />{:else}<ImagePlus size={16} aria-hidden="true" />{/if}Bild hochladen
      </Button>
      {#if value}<Button type="button" variant="ghost" class="h-10" disabled={running} onclick={() => choose('')}>Symbol entfernen</Button>{/if}
    </div>
    {#if choices.length}
      <label class="grid max-w-md gap-1.5 text-sm">
        Oder ein Bild aus den Medien nehmen
        <select class="h-10 w-full rounded-md border bg-background px-3 text-base" disabled={running} {value} onchange={(e) => choose(e.currentTarget.value)}>
          <option value="">Ohne eigenes Bild</option>
          {#each choices as m (m.id)}<option value={String(m.id)}>{m.name}</option>{/each}
        </select>
      </label>
    {/if}
    <p class="m-0 text-xs text-muted-foreground">Hochgeladene Bilder liegen auch unter <a class="underline underline-offset-2" href={href('/media')}>Medien</a>.</p>
  {/if}
  {#if message}<Meldung art={message.art}>{message.text}</Meldung>{/if}
</section>
