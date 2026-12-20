<script lang="ts">
  import { tick, type Snippet } from 'svelte';
  import { ChevronRight, LogOut, Palette, PanelLeft, UserRound, X } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { abmelden, app, href, kundeWechseln, teilpfad } from './api.svelte';
  import { BEREICHE, bereichZu, sichtbar } from './navigation';
  import Darstellung from './Darstellung.svelte';

  let { titel, children }: { titel: string; children: Snippet } = $props();

  let schublade = $state(false);
  let handy = $state(false);
  let darstellung = $state(false);
  let inhalt = $state<HTMLElement | null>(null);
  let leiste = $state<HTMLElement | null>(null);
  let ausloeser = $state<HTMLElement | null>(null);

  const teil = $derived(teilpfad());
  const aktiv = $derived(teil === '/konto' ? null : bereichZu(teil));
  const eintraege = $derived(BEREICHE.filter((b) => sichtbar(b, (r) => app.darf(r))));
  // Kopf der Seitenleiste: der aktive Kunde. Der erste heißt ab Werk „Standard“; allein und nicht umbenannt ist das
  // kein Name, dann steht dort nur „Newsletter“.
  const name = $derived.by(() => {
    const s = app.sitzung;
    if (!s || (s.mandanten.length < 2 && s.mandant.name === 'Standard')) return 'Newsletter';
    return s.mandant.name;
  });
  // Nur wer mehrere Kunden hat, kann sie verwechseln.
  const kunde = $derived((app.sitzung?.mandanten.length ?? 0) > 1 ? app.sitzung?.mandant.name : null);

  $effect(() => {
    const m = window.matchMedia('(max-width: 1023px)');
    const neu = () => {
      handy = m.matches;
      if (!handy) schublade = false;
    };
    neu();
    m.addEventListener('change', neu);
    return () => m.removeEventListener('change', neu);
  });

  // Nach jedem Seitenwechsel: Schublade zu, Fokus auf den Inhalt.
  let erster = true;
  $effect(() => {
    void app.pfad;
    schublade = false;
    if (erster) {
      erster = false;
      return;
    }
    void tick().then(() => inhalt?.focus({ preventScroll: true }));
  });

  // Fokus beim Öffnen in die Schublade, beim Schließen zurück auf den Auslöser.
  let war = false;
  $effect(() => {
    const offen = schublade;
    if (offen === war) return;
    war = offen;
    void tick().then(() => {
      if (offen) {
        leiste?.querySelector<HTMLElement>('a[href], button:not([disabled])')?.focus();
      } else {
        const a = document.activeElement;
        if (!a || a === document.body || leiste?.contains(a)) ausloeser?.focus();
      }
    });
  });

  $effect(() => {
    document.title = `${titel} · Newsletter-Verwaltung`;
  });

  function taste(e: KeyboardEvent) {
    if (e.key === 'Escape' && schublade) schublade = false;
  }

  const link =
    'flex min-h-10 items-center gap-2.5 rounded-md px-2.5 py-2 text-sm hover:bg-muted focus-visible:outline-offset-[-2px]';
</script>

<svelte:window onkeydown={taste} />

<a
  href="#inhalt"
  class="fixed top-[-100px] left-0 z-[100] bg-background p-3 focus:top-0"
  inert={handy && schublade}
  onclick={(e) => {
    e.preventDefault();
    inhalt?.focus();
  }}>Zum Inhalt</a
>

<aside
  id="leiste"
  class="app-sidebar fixed inset-y-0 left-0 z-40 flex w-64 flex-col border-r bg-sidebar px-3 py-4"
  data-open={schublade}
  bind:this={leiste}
  inert={handy && !schublade}
  aria-label="Seitenleiste"
>
  {#if handy}
    <!-- Sichtbares Schließen in der Schublade (Handy); die Kopfleiste liegt währenddessen unter der grauen Fläche. -->
    <div class="mb-1 flex justify-end">
      <Button variant="ghost" size="sm" onclick={() => (schublade = false)}><X size={18} aria-hidden="true" />Schließen</Button>
    </div>
  {/if}
  <a class="mb-3 flex items-center gap-2.5 rounded-lg border border-transparent px-2 py-2 hover:border-border hover:bg-muted" href={href('/')}>
    <img class="size-9 shrink-0 rounded-lg" src="/verwaltung/icon/kachel.svg" alt="" width="36" height="36" />
    <span class="min-w-0 leading-tight">
      <strong class="block truncate text-[15px] tracking-tight">{name}</strong>
      {#if name !== 'Newsletter'}<span class="block text-xs text-muted-foreground">Newsletter</span>{/if}
    </span>
  </a>

  {#if (app.sitzung?.mandanten.length ?? 0) > 1}
    <label class="flex flex-col gap-1 px-2 pb-1 text-xs font-medium text-muted-foreground">
      Newsletter
      <select
        class="feld-auswahl min-h-10 w-full rounded-md border bg-background px-2 pr-8 text-sm font-normal text-foreground"
        onchange={(e) => kundeWechseln(Number(e.currentTarget.value))}
      >
        {#each app.sitzung?.mandanten ?? [] as m (m.id)}
          <option value={m.id} selected={m.id === app.sitzung?.mandant.id}>{m.name}</option>
        {/each}
      </select>
    </label>
  {/if}

  <nav class="min-h-0 flex-1 overflow-auto" aria-label="Hauptnavigation">
    {#each ['Newsletter', 'Verwaltung'] as gruppe (gruppe)}
      {@const liste = eintraege.filter((b) => b.gruppe === gruppe)}
      {#if liste.length}
        <div class="px-2.5 pt-4 pb-1.5 text-xs font-medium text-muted-foreground">{gruppe}</div>
        {#each liste as b (b.id)}
          {@const hier = aktiv?.id === b.id}
          <a class="{link} {hier ? 'bg-secondary font-medium' : ''}" href={href(b.pfad)} aria-current={hier ? 'page' : undefined} title={b.beschreibung}>
            <b.icon size={18} class="shrink-0 text-muted-foreground" aria-hidden="true" />
            <span>{b.titel}</span>
          </a>
        {/each}
      {/if}
    {/each}
  </nav>

  <div class="mt-auto border-t pt-3">
    <a class="{link} {teil === '/konto' ? 'bg-secondary font-medium' : ''}" href={href('/konto')} aria-current={teil === '/konto' ? 'page' : undefined}>
      <UserRound size={16} aria-hidden="true" /><span class="truncate">{app.sitzung?.benutzer.name ?? 'Konto'}</span>
    </a>
    <button type="button" class="{link} w-full text-left" onclick={abmelden}>
      <LogOut size={16} aria-hidden="true" />Abmelden
    </button>
  </div>
</aside>

{#if schublade}
  <button type="button" class="fixed inset-0 z-30 bg-black/40 lg:hidden" aria-label="Navigation schließen" tabindex="-1" onclick={() => (schublade = false)}></button>
{/if}

<div class="lg:ml-64" inert={handy && schublade}>
  <header class="app-topbar sticky top-0 z-20 flex h-[60px] items-center justify-between gap-3 border-b px-4 sm:px-7">
    <div class="flex min-w-0 items-center gap-2">
      <Button
        variant="ghost"
        size="icon"
        bind:ref={ausloeser}
        class="lg:hidden"
        aria-label={schublade ? 'Navigation schließen' : 'Navigation öffnen'}
        aria-expanded={schublade}
        aria-controls="leiste"
        onclick={() => (schublade = !schublade)}><PanelLeft size={18} aria-hidden="true" /></Button
      >
      <div class="min-w-0 leading-tight">
      <!-- Handy: der Umschalter liegt in der Schublade, der aktive Kunde muss trotzdem zu sehen sein. -->
      {#if kunde}<strong class="block truncate text-sm lg:hidden"><span class="sr-only">Newsletter: </span>{kunde}</strong>{/if}
      <nav class="flex min-w-0 items-center gap-1 text-sm text-muted-foreground" aria-label="Pfad">
        <img class="mr-1 size-6 shrink-0 rounded-md" src="/verwaltung/icon/kachel.svg" alt="" width="24" height="24" />
        <span class="hidden sm:inline">Newsletter</span>
        <ChevronRight size={14} class="hidden shrink-0 sm:inline" aria-hidden="true" />
        {#if app.detail && aktiv}
          <a class="hidden shrink-0 hover:text-foreground sm:inline" href={href(aktiv.pfad)}>{aktiv.titel}</a>
          <ChevronRight size={14} class="hidden shrink-0 sm:inline" aria-hidden="true" />
          <span class="truncate text-foreground" aria-current="page">{app.detail}</span>
        {:else}
          <span class="truncate">{teil === '/konto' ? 'Mein Konto' : (aktiv?.titel ?? titel)}</span>
        {/if}
      </nav>
      </div>
    </div>
    <Button variant="ghost" size="icon" aria-label="Darstellung ändern" onclick={() => (darstellung = true)}><Palette size={18} aria-hidden="true" /></Button>
  </header>

  <main id="inhalt" bind:this={inhalt} tabindex="-1" class="app-main mx-auto w-full max-w-6xl px-4 py-6 outline-none sm:px-7 sm:py-8">
    {@render children()}
  </main>
</div>

<Darstellung bind:open={darstellung} />
