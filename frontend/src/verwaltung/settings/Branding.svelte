<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { app, href } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Meldung from '../Meldung.svelte';
  import { categoryForm } from './form.svelte';
  import { FONTS, readable, type Data } from './model';
  import Preview from './Preview.svelte';
  import SymbolCard from '../SymbolCard.svelte';
  import SaveBar from './SaveBar.svelte';
  import SharePreview from './SharePreview.svelte';

  let { d, reload }: { d: Data; reload: () => Promise<void> } = $props();
  const text = (key: string) => String(d.eigene?.[key] ?? '');
  const form = categoryForm(
    () => ({ akzentfarbe: text('akzentfarbe'), font: text('font') || 'sans', logo_media_id: text('logo_media_id'), logo_dark_media_id: text('logo_dark_media_id'), share_title: text('share_title'), share_description: text('share_description'), share_media_id: text('share_media_id') }),
    () => reload(),
  );
  const f = form.values;
  const editable = $derived(!!d.eigene);
  const color = $derived(editable && /^#[0-9a-f]{6}$/i.test(f.akzentfarbe) ? f.akzentfarbe : d.kunde.akzentfarbe);
  const src = (id: string) => d.logo_choices?.find((m) => String(m.id) === id)?.src ?? null;
  const logo = $derived(editable ? src(f.logo_media_id) : (d.kunde.logo_src ?? null));
  const darkLogo = $derived(editable ? src(f.logo_dark_media_id) : (d.kunde.logo_dark_src ?? null));
  const colorError = $derived(form.error('Akzentfarbe'));

  // The preview follows what is typed, before it is saved; without an own image the logo stands in.
  const shared = $derived.by(() => {
    if (!editable) return d.link_preview;
    const own = d.logo_choices?.find((m) => String(m.id) === f.share_media_id);
    const picture = own ?? d.logo_choices?.find((m) => String(m.id) === f.logo_media_id);
    return {
      ...d.link_preview,
      title: f.share_title.trim() || d.link_preview.default_title,
      description: f.share_description.trim() || null,
      image: picture ? { src: picture.src, large: !!own && own.width >= 600 } : null,
    };
  });

  function reset() {
    if (!confirm('Farbe, Schrift, Logos und Symbol auf den Standard zurücksetzen?')) return;
    void form.send({ akzentfarbe: '', font: '', logo_media_id: '', logo_dark_media_id: '', symbol_media_id: '' });
  }
</script>

{#snippet chooser(id: string, title: string, key: 'logo_media_id' | 'logo_dark_media_id', hint: string, dark: boolean)}
  <Feld {id} titel={title} hinweis={hint} fehler={key === 'logo_media_id' ? form.error('Logo') : null}>
    <select {id} class="h-10 w-full rounded-md border bg-background px-3 text-base" bind:value={f[key]}>
      <option value="">Ohne Logo</option>
      {#each d.logo_choices ?? [] as m (m.id)}<option value={String(m.id)}>{m.name}</option>{/each}
    </select>
    {#if src(f[key])}<img class="max-h-20 max-w-full self-start rounded border p-2 {dark ? 'bg-neutral-900' : 'bg-white'}" src={src(f[key])} alt={`Gewählt: ${title}`} />{/if}
  </Feld>
{/snippet}

{#snippet cards()}
<div class="grid items-start gap-4 xl:grid-cols-2">
  <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="branding">
    <div id="logo">
      <h2 id="branding" class="text-base">Branding</h2>
      <p class="m-0 text-sm text-muted-foreground">Gilt für Anmeldeseite, Seiten zum Bestätigen und Abmelden, E-Mails und Formulare dieses Newsletters.</p>
    </div>
    <div class="text-sm">
      <span class="block text-muted-foreground">Name</span>
      <strong class="break-words">{d.kunde.name}</strong>
      {#if app.darf('newsletter.bearbeiten')}<span class="block text-xs text-muted-foreground">Geändert wird er unter <a class="underline underline-offset-2" href={href('/newsletter')}>Newsletter</a>.</span>{/if}
    </div>
    {#if editable}
      <div class="grid gap-4">
        {@render chooser('logo-image', 'Logo (hell)', 'logo_media_id', 'Die Bilder kommen aus „Medien“.', false)}
        {@render chooser('logo-dark', 'Logo für dunklen Hintergrund', 'logo_dark_media_id', 'Ohne eigenes: das helle Logo auf weißem Feld.', true)}
        {#if app.darf('versand.lesen')}<a class="-mt-2 self-start text-sm underline underline-offset-2" href={href('/media')}>Neues Bild unter „Medien“ hochladen</a>{/if}
        <Feld id="farbe" titel="Akzentfarbe" hinweis="Farbe der Knöpfe und Verweise. Im Farbfeld wählen oder als Code eintragen, z. B. #0054a3." fehler={colorError}>
          <div class="flex items-center gap-2">
            <input type="color" class="h-10 w-14 shrink-0 cursor-pointer rounded-md border bg-background p-1" aria-label="Farbe wählen" value={color} oninput={(e) => (f.akzentfarbe = e.currentTarget.value)} />
            <Input id="farbe" autocomplete="off" placeholder={d.kunde.akzentfarbe} bind:value={f.akzentfarbe} aria-invalid={colorError ? 'true' : undefined} />
          </div>
        </Feld>
        {#if readable(color).hard}<Meldung art="warnung">Weiße Schrift auf dieser Farbe ist schwer lesbar. Auf Seiten und in E-Mails wird sie deshalb etwas dunkler verwendet.</Meldung>{/if}
        <Feld id="font" titel="Schrift">
          <select id="font" class="h-10 w-full rounded-md border bg-background px-3 text-base" bind:value={f.font}>
            {#each FONTS as option (option.value)}<option value={option.value}>{option.label}</option>{/each}
          </select>
        </Feld>
      </div>
    {:else}
      <dl class="m-0 grid gap-3 text-sm [&>dd]:m-0">
        <dt class="text-muted-foreground">Akzentfarbe</dt>
        <dd class="flex items-center gap-2"><span class="inline-block size-4 rounded border" style:background-color={d.kunde.akzentfarbe} aria-hidden="true"></span>Farbcode {d.kunde.akzentfarbe}</dd>
        <dt class="text-muted-foreground">Schrift</dt><dd>{(FONTS.find((o) => o.value === d.kunde.font) ?? FONTS[0]).label}</dd>
        <dt class="text-muted-foreground">Logo (hell)</dt><dd>{#if logo}<img class="max-h-20 max-w-full rounded border bg-white p-2" src={logo} alt="Logo (hell)" />{:else}Ohne Logo{/if}</dd>
        <dt class="text-muted-foreground">Logo für dunklen Hintergrund</dt><dd>{#if darkLogo}<img class="max-h-20 max-w-full rounded border bg-neutral-900 p-2" src={darkLogo} alt="Logo für dunklen Hintergrund" />{:else}Ohne eigenes{/if}</dd>
      </dl>
    {/if}
  </section>
  <Preview name={d.kunde.name} {color} font={editable ? f.font : (d.kunde.font ?? 'sans')} {logo} heading={d.texte.ueberschrift} intro={d.texte.einleitung} button={d.texte.knopf} />
</div>

<section class="grid gap-4 rounded-xl border p-5" aria-labelledby="share">
  <div>
    <h2 id="share" class="text-base">Vorschau beim Teilen von Links</h2>
    <p class="m-0 text-sm text-muted-foreground">Das zeigen Messenger und soziale Netze, wenn jemand die Anmeldeseite verschickt. Ohne eigene Angaben: Name und Logo des Newsletters. Seiten hinter persönlichen Links (Bestätigen, Abmelden) zeigen immer nur Name und Logo. Manche Dienste merken sich eine Vorschau einige Tage.</p>
  </div>
  <div class="grid items-start gap-4 xl:grid-cols-2">
    {#if editable}
      <div class="grid gap-4">
        <Feld id="share-title" titel="Titel" fehler={form.error('Titel der Link-Vorschau')}>
          <Input id="share-title" autocomplete="off" maxlength={100} placeholder={d.link_preview.default_title} bind:value={f.share_title} />
        </Feld>
        <Feld id="share-description" titel="Beschreibung" hinweis="Ein bis zwei Sätze, bis 200 Zeichen. Leer: keine Beschreibung." fehler={form.error('Beschreibung der Link-Vorschau')}>
          <Textarea id="share-description" rows={3} maxlength={200} bind:value={f.share_description} />
        </Feld>
        <Feld id="share-image" titel="Bild" hinweis="Am besten quer, 1200 × 630 Pixel. Die Bilder kommen aus „Medien“." fehler={form.error('Bild der Link-Vorschau')}>
          <select id="share-image" class="h-10 w-full rounded-md border bg-background px-3 text-base" bind:value={f.share_media_id}>
            <option value="">Wie das Logo</option>
            {#each d.logo_choices ?? [] as m (m.id)}<option value={String(m.id)}>{m.name}</option>{/each}
          </select>
        </Feld>
      </div>
    {/if}
    <SharePreview preview={shared} />
  </div>
</section>
{/snippet}

{#if editable}
  <form class="grid gap-4" onsubmit={form.save} novalidate>
    {@render cards()}
    <SaveBar {form}><Button type="button" variant="outline" disabled={form.running} onclick={reset}>Auf Standard zurücksetzen</Button></SaveBar>
  </form>
{:else}
  <div class="grid gap-4">{@render cards()}</div>
{/if}

<!-- Saves at once, on its own (card F687B460). -->
<div class="mt-4">
  <!-- Without an own image the symbol carries the accent color: fetch the preview again when that changes. -->
  {#key d.kunde.akzentfarbe}<SymbolCard value={String(d.eigene?.symbol_media_id ?? '')} choices={d.logo_choices ?? []} editable={!!d.eigene} prefix={d.symbol_prefix} saved={reload} />{/key}
</div>
