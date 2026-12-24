<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Button, buttonVariants } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, leave } from '../api.svelte';
  import { brand, loadBrand, logoSrc, refreshBrandAssets } from '../brand.svelte';
  import Feld from '../Feld.svelte';
  import Meldung from '../Meldung.svelte';
  import { readable } from './model';

  let name = $state('');
  let color = $state('');
  /** Chosen files as base64; '' removes the stored one, undefined leaves it. */
  let logo = $state<string | undefined>(undefined);
  let symbol = $state<string | undefined>(undefined);
  let fileNames = $state<Record<string, string>>({});
  let running = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let inputs = $state(0);
  /** The stored values are in the fields; filling them later would replace what was typed. */
  let loaded = $state(false);

  function fill() {
    name = brand.name ?? '';
    color = brand.color ?? '';
    logo = symbol = undefined;
    fileNames = {};
    inputs += 1;
  }
  const dirty = $derived(name !== (brand.name ?? '') || color !== (brand.color ?? '') || logo !== undefined || symbol !== undefined);
  const question = () => !dirty || confirm('Ihre Änderungen sind noch nicht gespeichert. Trotzdem verlassen?');
  onMount(() => {
    leave.ask = question;
    void loadBrand().then(() => {
      fill();
      loaded = true;
    });
  });
  onDestroy(() => {
    if (leave.ask === question) leave.ask = null;
  });

  async function choose(e: Event, set: (data: string | undefined) => void) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    fileNames[input.id] = file?.name ?? '';
    if (!file) return set(undefined);
    const bytes = new Uint8Array(await file.arrayBuffer());
    let binary = '';
    for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    set(btoa(binary));
  }

  async function send(body: Record<string, string | boolean | undefined>) {
    running = true;
    message = null;
    const r = await anfrage('POST', 'branding', body);
    running = false;
    if (r.status !== 200) {
      message = { art: 'fehler', text: r.fehler ?? '' };
      return;
    }
    await loadBrand();
    refreshBrandAssets();
    fill();
    message = { art: 'ok', text: 'Gespeichert.' };
  }
  const save = (e: SubmitEvent) => {
    e.preventDefault();
    void send({ name, color, logo, symbol });
  };
  const error = (field: string) => (message?.art === 'fehler' && message.text.startsWith(field) ? message.text : null);
  const shown = $derived(/^#[0-9a-f]{6}$/i.test(color) ? color : '#0054a3');
  const picture = $derived(logo ? `data:image/*;base64,${logo}` : logoSrc());
</script>

<!-- Own button instead of the browser's file control, which is bare text in this look and speaks the browser's language. -->
{#snippet upload(id: string, set: (data: string | undefined) => void)}
  <div class="flex min-w-0 items-center gap-3 rounded-full border border-input p-1 pr-3">
    <input {id} type="file" accept="image/png,image/jpeg,image/webp" class="peer sr-only" onchange={(e) => choose(e, set)} />
    <label for={id} class="{buttonVariants({ variant: 'outline' })} shrink-0 cursor-pointer peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-ring peer-disabled:pointer-events-none peer-disabled:opacity-50">Datei wählen</label>
    <span class="min-w-0 truncate text-sm {fileNames[id] ? '' : 'text-muted-foreground'}">{fileNames[id] || 'Keine Datei gewählt'}</span>
  </div>
{/snippet}

<div class="grid items-start gap-4 xl:grid-cols-2">
  <form class="grid gap-4 rounded-xl border p-5" aria-labelledby="admin-appearance" onsubmit={save} novalidate>
    <div>
      <h2 id="admin-appearance" class="text-base">Aussehen der Verwaltung</h2>
      <p class="m-0 text-sm text-muted-foreground">Gilt für alle Newsletter: Anmeldung der Verwaltung, Menü, Browser-Tab und App auf dem Handy.</p>
    </div>
    <fieldset class="contents" disabled={!loaded}>
      <Feld id="admin-name" titel="Name der Verwaltung" hinweis="Bis 40 Zeichen. Leer: Name des Programms." fehler={error('Name')}>
        <Input id="admin-name" autocomplete="off" maxlength={40} placeholder="Newsletter" bind:value={name} />
      </Feld>
      {#key inputs}
        <Feld id="admin-logo" titel="Logo" hinweis="Bild für Menü und Anmeldung." fehler={error('Logo')}>
          {@render upload('admin-logo', (v) => (logo = v))}
          {#if brand.has_logo}<Button type="button" variant="outline" size="sm" class="self-start" disabled={running} onclick={() => send({ logo: '' })}>Logo entfernen</Button>{/if}
        </Feld>
        <Feld id="admin-symbol" titel="Symbol (Tab und App auf dem Handy)" hinweis="Quadratisch, ab 180 Pixel." fehler={error('Symbol')}>
          {@render upload('admin-symbol', (v) => (symbol = v))}
          {#if brand.has_symbol}<Button type="button" variant="outline" size="sm" class="self-start" disabled={running} onclick={() => send({ symbol: '' })}>Symbol entfernen</Button>{/if}
        </Feld>
      {/key}
      <Feld id="admin-color" titel="Akzentfarbe" hinweis="Leer: die bisherige Farbe." fehler={error('Farbe')}>
        <div class="flex items-center gap-2">
          <input type="color" class="h-10 w-14 shrink-0 cursor-pointer rounded-md border bg-background p-1" aria-label="Farbe wählen" value={shown} oninput={(e) => (color = e.currentTarget.value)} />
          <Input id="admin-color" autocomplete="off" placeholder="#0054a3" bind:value={color} />
        </div>
      </Feld>
    </fieldset>
    {#if color && readable(color).hard}<Meldung art="warnung">Weiße Schrift auf dieser Farbe ist schwer lesbar. Die Verwaltung verwendet sie deshalb etwas dunkler.</Meldung>{/if}
    {#if message}<Meldung art={message.art}>{message.text}</Meldung>{/if}
    <div class="flex flex-wrap items-center gap-3">
      <Button type="submit" disabled={running || !loaded}>Speichern</Button>
      <Button type="button" variant="outline" disabled={running || !loaded} onclick={() => send({ reset: true })}>Auf Standard zurücksetzen</Button>
      {#if dirty}<span class="text-sm font-medium text-warn" role="status">Ungespeicherte Änderungen</span>{/if}
    </div>
    <p class="m-0 text-xs text-muted-foreground">Zurücksetzen: wieder Name, Zeichen und Farbe des Programms.</p>
  </form>
  <section class="grid content-start gap-3 rounded-xl border p-5" aria-label="Vorschau Anmeldung der Verwaltung">
    <h3 class="m-0 text-sm font-semibold">Vorschau Anmeldung der Verwaltung</h3>
    <div class="grid justify-items-start gap-3 rounded-lg border bg-white p-5 text-sm text-neutral-900">
      <span class="flex items-center gap-2"><img class="max-h-10 max-w-40 rounded" src={picture} alt="" /><strong class="text-base break-all">{name.trim() || 'newsletter'}</strong></span>
      <span class="text-lg font-semibold">Anmelden</span>
      <span class="rounded-md px-4 py-2 font-semibold text-white" style:background-color={readable(shown).color}>Mit Passkey anmelden</span>
    </div>
  </section>
</div>
