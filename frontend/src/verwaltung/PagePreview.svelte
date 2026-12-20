<script lang="ts">
  import { onMount } from 'svelte';
  import { anfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';
  import Laden from './Laden.svelte';
  import { Button } from '$lib/components/ui/button';
  import type { Block } from './mail-editor/blocks';

  // Preview of a confirmation page (card 336C5489): the reader app itself shows the page with its frame (sender,
  // colours, imprint and privacy policy), so this is exactly what readers see. Nothing is saved.
  let { pfad, title, blocks }: { pfad: string; title: string; blocks: Block[] | null } = $props();

  let url = $state<string | null>(null);
  let fehler = $state<string | null>(null);
  let breite = $state<'handy' | 'rechner'>('handy');
  let zaehler = 0;

  async function laden() {
    const mein = ++zaehler;
    const r = await anfrage<{ url: string }>('POST', pfad, { subject: title, blocks });
    if (mein !== zaehler) return;
    if (r.status === 200) {
      url = r.daten.url;
      fehler = null;
    } else {
      url = null;
      fehler = r.fehler ?? 'Die Vorschau lässt sich gerade nicht laden.';
    }
  }

  const stand = $derived(JSON.stringify([pfad, title, blocks]));
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void stand;
    clearTimeout(timer);
    timer = setTimeout(() => void laden(), 400);
    return () => clearTimeout(timer);
  });
  onMount(() => () => clearTimeout(timer));

  const reiter = 'inline-flex h-9 items-center rounded-md border px-3 text-sm font-medium aria-pressed:bg-muted aria-pressed:border-foreground/40';
</script>

<section class="preview flex flex-col gap-4 rounded-xl border p-5" aria-labelledby="vorschau-titel">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2 id="vorschau-titel" class="m-0 text-base">Vorschau</h2>
    <div class="flex gap-1" role="group" aria-label="Breite">
      <button type="button" class={reiter} aria-pressed={breite === 'handy'} onclick={() => (breite = 'handy')}>Handy</button>
      <button type="button" class={reiter} aria-pressed={breite === 'rechner'} onclick={() => (breite = 'rechner')}>Rechner</button>
    </div>
  </div>

  {#if fehler}
    <Meldung>{fehler} Ihre Eingaben sind nicht verloren.</Meldung>
    <div><Button type="button" variant="outline" onclick={() => void laden()}>Erneut versuchen</Button></div>
  {:else if !url}
    <Laden form="vorschau" text="Vorschau wird geladen …" />
  {:else}
    <p class="m-0 text-xs text-muted-foreground" role="status">
      {breite === 'handy' ? 'So sieht die Seite auf einem Handy aus' : 'So sieht die Seite am Rechner aus'}, im Browser der Leser mit Ihrem
      Absender und Ihren Farben.
    </p>
    <div class="preview-frame overflow-x-auto rounded-lg border bg-muted/40 p-2">
      <iframe
        title="Vorschau der Seite"
        src={url}
        referrerpolicy="no-referrer"
        class="mx-auto block h-[44rem] border-0 bg-background xl:h-[max(20rem,calc(100vh-22rem))]"
        style:width={breite === 'handy' ? '390px' : '1024px'}
        style:max-width={breite === 'handy' ? '100%' : 'none'}
      ></iframe>
    </div>
  {/if}
  <p class="m-0 text-xs text-muted-foreground">Rahmen, Absender und die Links zu Impressum und Datenschutz setzt das Programm selbst. Die Werte der Platzhalter sind Beispiele.</p>
</section>
