<script lang="ts">
  // Live preview of the signup page and of a mail with the chosen branding, before saving.
  import { FONTS, readable } from './model';

  let { name, color, font, logo, heading, intro, button }: {
    name: string; color: string; font: string; logo: string | null; heading: string; intro: string; button: string;
  } = $props();
  let tab = $state<'page' | 'mail'>('page');
  const accent = $derived(readable(color).color);
  const family = $derived(FONTS.find((f) => f.value === font) ?? FONTS[0]);
  const pageFont = $derived(family.css);
  const mailFont = $derived(family.value === 'sans' ? 'Arial, Helvetica, sans-serif' : family.css);
</script>

<section class="grid content-start gap-3 rounded-xl border p-5" aria-label="Vorschau">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <h3 class="m-0 text-sm font-semibold">Vorschau</h3>
    <div class="flex gap-1 rounded-lg border p-1" role="tablist" aria-label="Was die Vorschau zeigt">
      {#each [['page', 'Anmeldeseite'], ['mail', 'Mail']] as const as [id, label] (id)}
        <button type="button" role="tab" aria-selected={tab === id} class="min-h-9 rounded-md px-3 text-sm aria-selected:bg-muted aria-selected:font-medium" onclick={() => (tab = id)}>{label}</button>
      {/each}
    </div>
  </div>
  <!-- Readers see light paper; the preview stays light in the dark administration too. -->
  <div class="grid gap-3 rounded-lg border bg-white p-4 text-sm text-neutral-900" style:font-family={tab === 'page' ? pageFont : mailFont}>
    {#if logo}<img class="max-h-14 max-w-48 justify-self-start" src={logo} alt={`Logo ${name}`} />{:else}<strong class="text-base" style:color={accent}>{name}</strong>{/if}
    {#if tab === 'page'}
      <strong class="text-lg leading-tight">{heading || `Newsletter von ${name}`}</strong>
      {#if intro}<p class="m-0 line-clamp-3 whitespace-pre-line">{intro}</p>{/if}
      <div class="rounded-md border border-neutral-300 px-3 py-2 text-neutral-500">Ihre E-Mail-Adresse</div>
      <span class="justify-self-start rounded-md px-4 py-2 font-semibold text-white" data-testid="preview-button" style:background-color={accent} style:font-family={pageFont}>{button || 'Anmelden'}</span>
    {:else}
      <div class="grid gap-3" data-testid="preview-mail">
        <strong class="text-lg leading-tight">Bitte bestätigen Sie Ihre Anmeldung</strong>
        <p class="m-0">Guten Tag,<br />mit einem Klick erhalten Sie den Newsletter von {name}.</p>
        <span class="justify-self-start rounded-md px-4 py-2 font-bold text-white" style:background-color={accent}>Anmeldung bestätigen</span>
        <p class="m-0 text-xs text-neutral-600">{name} · <span class="underline" style:color={accent}>Impressum</span></p>
      </div>
    {/if}
  </div>
</section>
