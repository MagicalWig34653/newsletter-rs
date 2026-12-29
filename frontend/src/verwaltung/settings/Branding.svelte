<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { app, href } from '../api.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import Feld from '../Feld.svelte';
  import Meldung from '../Meldung.svelte';
  import { categoryForm } from './form.svelte';
  import ImageField from './ImageField.svelte';
  import { EXAMPLE, FONTS, readable, type Data } from './model';
  import Preview from './Preview.svelte';
  import SaveBar from './SaveBar.svelte';
  import SharePreview from './SharePreview.svelte';

  let { d, reload }: { d: Data; reload: () => Promise<void> } = $props();
  const text = (key: string) => String(d.eigene?.[key] ?? '');
  const form = categoryForm(
    () => ({ akzentfarbe: text('akzentfarbe'), font: text('font') || 'sans', logo_media_id: text('logo_media_id'), logo_dark_media_id: text('logo_dark_media_id'), symbol_media_id: text('symbol_media_id'), share_title: text('share_title'), share_description: text('share_description'), share_media_id: text('share_media_id') }),
    () => reload(),
  );
  const f = form.values;
  const editable = $derived(!!d.eigene);
  /** The placeholder while loading: its values are examples and nothing is asked for. */
  const waiting = $derived(d.kunde === EXAMPLE.kunde);
  const color = $derived(editable && /^#[0-9a-f]{6}$/i.test(f.akzentfarbe) ? f.akzentfarbe : d.kunde.akzentfarbe);
  const src = (id: string) => d.logo_choices?.find((m) => String(m.id) === id)?.src ?? null;
  const colorError = $derived(form.error('Akzentfarbe'));
  type ImageKey = 'logo_media_id' | 'logo_dark_media_id' | 'symbol_media_id' | 'share_media_id';
  // A new upload is not among the choices yet: fetch them again (typed values stay).
  const pick = (key: ImageKey) => (m: { id: number }) => {
    f[key] = String(m.id);
    void reload();
  };

  // The preview follows what is typed, before it is saved.
  const look = $derived<Record<string, string>>(
    editable ? { akzentfarbe: f.akzentfarbe, font: f.font, logo_media_id: f.logo_media_id, logo_dark_media_id: f.logo_dark_media_id, symbol_media_id: f.symbol_media_id } : {},
  );
  // Without an own image the logo stands in.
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

  let asking = $state(false);
  const reset = () => void form.send({ akzentfarbe: '', font: '', logo_media_id: '', logo_dark_media_id: '', symbol_media_id: '' });
</script>

{#snippet cards()}
<div class="grid items-start gap-4 xl:grid-cols-2">
  <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="branding">
    <div id="logo">
      <h2 id="branding" class="text-base">Branding</h2>
      <p class="m-0 text-sm text-muted-foreground">Gilt für Anmeldeseite, Seiten zum Bestätigen und Abmelden, E-Mails und Formulare dieses Newsletters.</p>
    </div>
    <div class="text-sm">
      <span class="block text-muted-foreground">Name</span>
      <strong class="laden-wert break-words">{d.kunde.name}</strong>
      {#if app.darf('newsletter.bearbeiten')}<span class="block text-xs text-muted-foreground">Geändert wird er unter <a class="underline underline-offset-2" href={href('/newsletter')}>Newsletter</a>.</span>{/if}
    </div>
    {#if editable}
      <div class="grid gap-4">
        <ImageField id="logo-image" title="Logo (hell)" src={src(f.logo_media_id)} error={form.error('Logo')}
          hint={f.logo_media_id ? 'Steht oben auf den Seiten und in den E-Mails.' : 'Noch kein Logo. Bis dahin steht der Name in der Akzentfarbe oben.'}
          onpick={pick('logo_media_id')} onremove={() => (f.logo_media_id = '')} />
        <ImageField id="logo-dark" title="Logo für dunklen Hintergrund" dark src={src(f.logo_dark_media_id)}
          hint="Ohne eigenes: helles Logo auf weißem Feld."
          onpick={pick('logo_dark_media_id')} onremove={() => (f.logo_dark_media_id = '')} />
        <ImageField id="symbol" title="Symbol (Browser-Tab und Home-Bildschirm)" src={src(f.symbol_media_id)} error={form.error('Symbol')}
          hint={f.symbol_media_id ? 'Leser sehen ein neues Symbol spätestens nach einer Stunde.' : 'Ohne eigenes: der Anfangsbuchstabe auf der Akzentfarbe. Am besten quadratisch, ab 512 × 512 Pixel.'}
          onpick={pick('symbol_media_id')} onremove={() => (f.symbol_media_id = '')} />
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
        <dd class="flex items-center gap-2"><span class="inline-block size-4 rounded border" style:background-color={waiting ? undefined : d.kunde.akzentfarbe} aria-hidden="true"></span><span class="laden-wert">Farbcode {d.kunde.akzentfarbe}</span></dd>
        <dt class="text-muted-foreground">Schrift</dt><dd><span class="laden-wert">{(FONTS.find((o) => o.value === d.kunde.font) ?? FONTS[0]).label}</span></dd>
        <dt class="text-muted-foreground">Logo (hell)</dt><dd>{#if d.kunde.logo_src}<img class="max-h-20 max-w-full rounded border bg-white p-2" src={d.kunde.logo_src} alt="Logo (hell)" />{:else}<span class="laden-wert">Noch kein Logo. Bis dahin steht der Name in der Akzentfarbe oben.</span>{/if}</dd>
        <dt class="text-muted-foreground">Logo für dunklen Hintergrund</dt><dd>{#if d.kunde.logo_dark_src}<img class="max-h-20 max-w-full rounded border bg-neutral-900 p-2" src={d.kunde.logo_dark_src} alt="Logo für dunklen Hintergrund" />{:else}<span class="laden-wert">Ohne eigenes: helles Logo auf weißem Feld.</span>{/if}</dd>
      </dl>
    {/if}
  </section>
  <Preview name={d.kunde.name} {look} {waiting} />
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
        <ImageField id="share-image" title="Bild der Link-Vorschau" src={src(f.share_media_id)} error={form.error('Bild der Link-Vorschau')}
          hint={f.share_media_id ? 'Am besten quer, 1200 × 630 Pixel.' : 'Ohne eigenes: das Logo. Am besten quer, 1200 × 630 Pixel.'}
          onpick={pick('share_media_id')} onremove={() => (f.share_media_id = '')} />
      </div>
    {/if}
    <SharePreview preview={shared} />
  </div>
</section>
{/snippet}

{#if editable}
  <form class="grid gap-4" onsubmit={form.save} novalidate>
    {@render cards()}
    <SaveBar {form} fields={['Akzentfarbe', 'Logo', 'Symbol', 'Titel der Link-Vorschau', 'Beschreibung der Link-Vorschau', 'Bild der Link-Vorschau']}><Button type="button" variant="outline" disabled={form.running} onclick={() => (asking = true)}>Auf Standard zurücksetzen</Button></SaveBar>
  </form>
  <ConfirmDialog bind:open={asking} title="Branding auf den Standard zurücksetzen?" action="Zurücksetzen" onconfirm={reset}
    text="Farbe, Schrift, beide Logos und das Symbol gehen auf den Standard zurück. Die Bilder bleiben unter „Medien“, die Angaben zur Link-Vorschau bleiben." />
{:else}
  <div class="grid gap-4">{@render cards()}</div>
{/if}
