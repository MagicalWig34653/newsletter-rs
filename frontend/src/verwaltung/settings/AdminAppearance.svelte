<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, leave } from '../api.svelte';
  import { brand, loadBrand, logoSrc, refreshBrandAssets } from '../brand.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import { readable } from './model';

  type Kind = 'logo' | 'symbol';
  const IMAGES: [Kind, string, string][] = [
    ['logo', 'Logo', 'Bild für Menü und Anmeldung.'],
    ['symbol', 'Symbol (Tab und App auf dem Handy)', 'Quadratisch, ab 180 Pixel.'],
  ];

  let name = $state('');
  let color = $state('');
  /** Chosen files as base64; '' removes the stored one on saving, undefined leaves it. */
  let chosen = $state<Record<Kind, string | undefined>>({ logo: undefined, symbol: undefined });
  let inputs: Partial<Record<Kind, HTMLInputElement>> = {};
  let running = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  /** The stored values are in the fields; filling them later would replace what was typed. */
  let loaded = $state(false);
  let failed = $state(false);
  async function load() {
    failed = false;
    if (!(await loadBrand())) {
      failed = true;
      return;
    }
    fill();
    loaded = true;
  }
  /** What is being asked about. */
  let asking = $state<Kind | 'reset' | null>(null);

  function fill() {
    name = brand.name ?? '';
    color = brand.color ?? '';
    chosen = { logo: undefined, symbol: undefined };
  }
  const dirty = $derived(name !== (brand.name ?? '') || color !== (brand.color ?? '') || chosen.logo !== undefined || chosen.symbol !== undefined);
  const question = () => !dirty || confirm('Ihre Änderungen sind noch nicht gespeichert. Trotzdem verlassen?');
  const unload = (e: BeforeUnloadEvent) => {
    if (dirty) e.preventDefault();
  };
  onMount(() => {
    leave.ask = question;
    window.addEventListener('beforeunload', unload);
    void load();
  });
  onDestroy(() => {
    if (leave.ask === question) leave.ask = null;
    window.removeEventListener('beforeunload', unload);
  });

  async function choose(e: Event, kind: Kind) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const bytes = new Uint8Array(await file.arrayBuffer());
    let binary = '';
    for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    chosen[kind] = btoa(binary);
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
    void send({ name, color, logo: chosen.logo, symbol: chosen.symbol });
  };
  const FIELDS = ['Name', 'Logo', 'Symbol', 'Farbe'];
  const error = (field: string) => (message?.art === 'fehler' && message.text.startsWith(field) ? message.text : null);
  const atField = $derived(message?.art === 'fehler' && FIELDS.some((f) => error(f)));
  /** The own colour, once it is complete; without one the orange of the program applies. */
  const own = $derived(/^#[0-9a-f]{6}$/i.test(color) ? color : null);

  /** What is shown for an image: the chosen file, else the stored one; null without one. */
  function picture(kind: Kind): string | null {
    const data = chosen[kind];
    if (data !== undefined) return data ? `data:image/png;base64,${data}` : null;
    if (kind === 'logo') return brand.has_logo ? logoSrc() : null;
    return brand.has_symbol ? `/admin/branding/symbol${brand.version ? `?v=${brand.version}` : ''}` : null;
  }
  const asked = $derived(
    asking === 'reset'
      ? { title: 'Aussehen der Verwaltung zurücksetzen?', action: 'Zurücksetzen', text: 'Name, Logo, Symbol und Farbe gehen auf die des Programms zurück, für alle Newsletter. Die hochgeladenen Bilder werden gelöscht.' }
      : asking === 'symbol'
        ? { title: 'Symbol entfernen?', action: 'Symbol entfernen', text: 'Mit „Speichern“ wird das Symbol gelöscht. Dann gilt wieder das des Programms.' }
        : { title: 'Logo entfernen?', action: 'Logo entfernen', text: 'Mit „Speichern“ wird das Logo gelöscht. Dann gilt wieder das des Programms.' },
  );
  function confirmed() {
    if (asking === 'reset') void send({ reset: true });
    else if (asking) chosen[asking] = (asking === 'logo' ? brand.has_logo : brand.has_symbol) ? '' : undefined;
  }
</script>

{#if failed}
  <Ladefehler text="Das Aussehen der Verwaltung konnte nicht geladen werden." retry={load} />
{:else}
<div class="grid items-start gap-4 xl:grid-cols-2">
  <form class="grid gap-4 rounded-xl border p-5" aria-labelledby="admin-appearance" onsubmit={save} novalidate>
    <div>
      <h2 id="admin-appearance" class="text-base">Aussehen der Verwaltung</h2>
      <p class="m-0 text-sm text-muted-foreground">Gilt für Anmeldung der Verwaltung, Menü, Browser-Tab und App auf dem Handy. Nur sichtbar mit dem Recht für Servereinstellungen.</p>
    </div>
    <fieldset class="contents" disabled={!loaded}>
      <Feld id="admin-name" titel="Name der Verwaltung" hinweis="Bis 40 Zeichen. Leer: Name des Programms." fehler={error('Name')}>
        <Input id="admin-name" autocomplete="off" maxlength={40} placeholder="Newsletter" bind:value={name} />
      </Feld>
      {#each IMAGES as [kind, title, hint] (kind)}
        {@const src = picture(kind)}
        <div id="admin-{kind}" class="grid gap-1.5" role="group" aria-labelledby="admin-{kind}-title">
          <span id="admin-{kind}-title" class="text-sm font-medium">{title}</span>
          <div class="flex flex-wrap items-center gap-2">
            {#if src}<img class="max-h-16 max-w-48 rounded border bg-white p-2" {src} alt={`Gewählt: ${kind === 'logo' ? 'Logo' : 'Symbol'}`} />{/if}
            <input bind:this={inputs[kind]} type="file" accept="image/png,image/jpeg,image/webp" class="sr-only" tabindex="-1" aria-label={`Datei für das ${kind === 'logo' ? 'Logo' : 'Symbol'} auswählen`} onchange={(e) => choose(e, kind)} />
            <Button type="button" variant="outline" class="min-h-10" disabled={running || !loaded} onclick={() => inputs[kind]?.click()}>{src ? 'Ändern' : 'Bild wählen'}</Button>
            {#if src}<Button type="button" variant="ghost" class="min-h-10" disabled={running || !loaded} onclick={() => (asking = kind)}>Entfernen</Button>{/if}
          </div>
          <p class="m-0 text-xs text-muted-foreground">{hint}{chosen[kind] === '' ? ' Wird beim Speichern entfernt.' : src ? '' : ' Ohne eigenes: das des Programms.'}</p>
          {#if error(kind === 'logo' ? 'Logo' : 'Symbol')}<p class="m-0 text-sm text-destructive" role="alert">{error(kind === 'logo' ? 'Logo' : 'Symbol')}</p>{/if}
        </div>
      {/each}
      <Feld id="admin-color" titel="Akzentfarbe" hinweis="Leer: Orange, die Farbe des Programms." fehler={error('Farbe')}>
        <div class="flex items-center gap-2">
          <input type="color" class="h-10 w-14 shrink-0 cursor-pointer rounded-md border bg-background p-1" aria-label="Farbe wählen" value={own ?? '#f4822f'} oninput={(e) => (color = e.currentTarget.value)} />
          <Input id="admin-color" autocomplete="off" placeholder="#f4822f" bind:value={color} />
        </div>
      </Feld>
    </fieldset>
    {#if color && readable(color).hard}<Meldung art="warnung">Weiße Schrift auf dieser Farbe ist schwer lesbar. Die Verwaltung verwendet sie deshalb etwas dunkler.</Meldung>{/if}
    {#if message}<Meldung art={message.art}>{atField ? 'Noch nicht gespeichert. Bitte den Hinweis beim Feld beachten.' : message.text}</Meldung>{/if}
    <div class="flex flex-wrap items-center gap-3">
      <Button type="submit" disabled={running || !loaded}>Speichern</Button>
      <Button type="button" variant="outline" disabled={running || !loaded} onclick={() => (asking = 'reset')}>Auf Standard zurücksetzen</Button>
      {#if dirty}<span class="text-sm font-medium text-warn" role="status">Ungespeicherte Änderungen</span>{/if}
    </div>
    <p class="m-0 text-xs text-muted-foreground">Zurücksetzen: wieder Name, Logo, Symbol und Farbe des Programms.</p>
  </form>
  <section class="grid content-start gap-3 rounded-xl border p-5" aria-label="Vorschau Anmeldung der Verwaltung">
    <h3 class="m-0 text-sm font-semibold">Vorschau Anmeldung der Verwaltung</h3>
    <!-- The look of the sign-in page; a picture, nothing in it can be pressed. -->
    <div class="grid justify-items-stretch gap-3 rounded-xl border bg-background p-5 text-sm text-foreground" data-testid="login-preview">
      <span class="flex min-w-0 items-center gap-2"><img class="max-h-10 max-w-40 rounded-md" src={picture('logo') ?? '/admin/icon/kachel.svg'} alt="" /><strong class="text-base break-all">{name.trim() || 'Newsletter'}</strong></span>
      <span class="font-heading text-2xl font-bold">Willkommen zurück.</span>
      <span class="rounded-lg border border-input px-3 py-2.5 text-muted-foreground">E-Mail-Adresse</span>
      <span class="rounded-lg border border-input px-3 py-2.5 text-muted-foreground">Passwort</span>
      <span class="rounded-full bg-(--action-default) px-4 py-2.5 text-center font-semibold text-(--action-default-ink)" data-testid="login-preview-button" style:background-color={own ? readable(own).color : null} style:color={own ? '#ffffff' : null}>Anmelden</span>
      <span class="rounded-full border px-4 py-2.5 text-center font-semibold">Mit Passkey anmelden</span>
    </div>
  </section>
</div>
{/if}
<ConfirmDialog bind:open={() => asking !== null, (open) => !open && (asking = null)} title={asked.title} text={asked.text} action={asked.action} onconfirm={confirmed} />
