<script lang="ts">
  // Preview of the chosen branding before saving: the real signup page and confirmation mail as the server builds
  // them, and the browser tab with the symbol.
  import { anfrage } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import PagePreview from '../PagePreview.svelte';

  let { name, look, waiting }: { name: string; look: Record<string, string>; waiting: boolean } = $props();

  const TABS = [['page', 'Anmeldeseite'], ['mail', 'Mail'], ['tab', 'Browser-Tab']] as const;
  let tab = $state<(typeof TABS)[number][0]>('page');
  let scheme = $state<'light' | 'dark'>('light');
  let symbol = $state<string | null>(null);
  let failed = $state<string | null>(null);
  let count = 0;

  const stand = $derived(tab === 'tab' && !waiting ? JSON.stringify(look) : '');
  $effect(() => {
    if (!stand) return;
    const mine = ++count;
    void anfrage<{ symbol: string }>('POST', 'settings/preview', { view: 'tab', ...JSON.parse(stand) }).then((r) => {
      if (mine !== count) return;
      failed = r.status === 200 ? null : (r.fehler ?? 'Die Vorschau lässt sich gerade nicht laden.');
      symbol = r.status === 200 ? r.daten.symbol : null;
    });
  });

  function arrows(e: KeyboardEvent) {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = (TABS.findIndex((t) => t[0] === tab) + step + TABS.length) % TABS.length;
    tab = TABS[next][0];
    (e.currentTarget as HTMLElement).querySelectorAll('button')[next].focus();
  }
</script>

<section class="grid min-w-0 content-start gap-3 rounded-xl border p-5" aria-label="Vorschau">
  <h3 class="m-0 text-sm font-semibold">Vorschau</h3>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div class="flex flex-wrap gap-1 rounded-lg border p-1" role="tablist" tabindex="-1" aria-label="Was die Vorschau zeigt" onkeydown={arrows}>
      {#each TABS as [id, label] (id)}
        <button type="button" role="tab" aria-selected={tab === id} tabindex={tab === id ? 0 : -1} class="min-h-9 rounded-md px-3 text-sm aria-selected:bg-muted aria-selected:font-medium pointer-coarse:min-h-11" onclick={() => (tab = id)}>{label}</button>
      {/each}
    </div>
    {#if tab === 'page'}
      <label class="flex min-h-9 items-center gap-2 text-sm">
        <input type="checkbox" checked={scheme === 'dark'} onchange={(e) => (scheme = e.currentTarget.checked ? 'dark' : 'light')} />
        Dunkles Gerät
      </label>
    {/if}
  </div>
  {#if waiting}
    <Laden form="vorschau" text="Vorschau wird geladen …" />
  {:else if tab === 'tab'}
    {#if failed}
      <Meldung>{failed} Ihre Eingaben sind nicht verloren.</Meldung>
    {:else if !symbol}
      <Laden form="vorschau" text="Vorschau wird geladen …" />
    {:else}
      <div class="flex flex-wrap items-end gap-6" data-testid="preview-tab">
        <figure class="m-0 grid gap-1.5">
          <div class="flex w-56 items-center gap-2 rounded-t-lg border border-b-0 bg-muted px-3 py-2">
            <img src={symbol} alt="Symbol im Browser-Tab" class="size-4 shrink-0" />
            <span class="truncate text-sm">Anmeldung</span>
          </div>
          <figcaption class="text-xs text-muted-foreground">Im Browser-Tab</figcaption>
        </figure>
        <figure class="m-0 grid w-24 justify-items-center gap-1.5">
          <img src={symbol} alt="Symbol auf dem Home-Bildschirm" class="size-16 rounded-2xl border" />
          <span class="w-full truncate text-center text-xs" title={name}>{name}</span>
          <figcaption class="text-xs text-muted-foreground">Home-Bildschirm</figcaption>
        </figure>
      </div>
    {/if}
  {:else}
    {#key tab}
      <div data-testid="preview-{tab}"><PagePreview pfad="settings/preview" body={{ view: tab, ...look }} {scheme} tall={tab === 'mail' ? 760 : undefined} /></div>
    {/key}
    <p class="m-0 text-xs text-muted-foreground">{tab === 'page' ? 'Die Anmeldeseite auf einem Handy, mit den Angaben oben, noch vor dem Speichern.' : 'Die Bestätigungs-Mail auf einem Handy, mit den Angaben oben, noch vor dem Speichern.'}</p>
  {/if}
</section>
