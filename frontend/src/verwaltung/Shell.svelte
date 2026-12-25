<script lang="ts">
  import { brand, loadBrand, logoSrc } from './brand.svelte';
  void loadBrand();
  import { tick, type Snippet } from 'svelte';
  import { Tooltip } from 'bits-ui';
  import { ChevronRight, ChevronsUpDown, LogOut, Palette, PanelLeft, UserRound, X } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { abmelden, app, href, kundeWechseln, teilpfad, type NewsletterShort } from './api.svelte';
  import { BEREICHE, MENU_GROUPS, bereichZu, sichtbar } from './navigation';
  import Darstellung from './Darstellung.svelte';

  let { titel, children }: { titel: string; children: Snippet } = $props();

  let schublade = $state(false);
  let handy = $state(window.matchMedia('(max-width: 1023px)').matches);
  let darstellung = $state(false);
  let inhalt = $state<HTMLElement | null>(null);
  let leiste = $state<HTMLElement | null>(null);
  let ausloeser = $state<HTMLElement | null>(null);

  // Laptop and larger: the sidebar as a strip of icons, remembered in this browser (the pattern of the
  // shadcn-svelte sidebar, Cmd/Ctrl+B). The phone drawer ignores it.
  const SIDEBAR_KEY = 'newsletter.sidebar';
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);
  const shortcut = mac ? '⌘B' : 'Strg+B';
  let collapsedChoice = $state(storedChoice());
  const collapsed = $derived(collapsedChoice && !handy);

  function storedChoice() {
    try {
      return localStorage.getItem(SIDEBAR_KEY) === 'collapsed';
    } catch {
      return false; // no storage: expanded
    }
  }

  function setCollapsed(value: boolean) {
    collapsedChoice = value;
    try {
      localStorage.setItem(SIDEBAR_KEY, value ? 'collapsed' : 'expanded');
    } catch {
      /* no storage: only for this page */
    }
  }

  function toggleSidebar() {
    if (handy) schublade = !schublade;
    else setCollapsed(!collapsedChoice);
  }

  // Which customer is open is chosen in the expanded sidebar only.
  async function chooseCustomer() {
    setCollapsed(false);
    await tick();
    leiste?.querySelector('select')?.focus();
  }

  const teil = $derived(teilpfad());
  const aktiv = $derived(teil === '/account' ? null : bereichZu(teil));
  const eintraege = $derived(BEREICHE.filter((b) => sichtbar(b, (r) => app.darf(r))));
  // Kopf der Seitenleiste: der aktive Newsletter. Der erste heißt ab Werk „Standard“; allein und nicht umbenannt ist das
  // kein Name, dann steht dort nur „Newsletter“.
  const name = $derived.by(() => {
    const s = app.sitzung;
    if (!s || (s.mandanten.length < 2 && s.mandant.name === 'Standard')) return brand.name ?? 'Newsletter';
    return s.mandant.name;
  });
  // Der Umschalter sortiert nach den Gruppen, die der Betreiber angelegt hat; ohne Gruppe stehen sie oben.
  const ohneGruppe = $derived((app.sitzung?.mandanten ?? []).filter((m) => !m.group));
  const gruppen = $derived.by(() => {
    const nach = new Map<string, NewsletterShort[]>();
    for (const m of app.sitzung?.mandanten ?? []) if (m.group) nach.set(m.group, [...(nach.get(m.group) ?? []), m]);
    return [...nach].map(([name, newsletters]) => ({ name, newsletters }));
  });
  // Nur wer mehrere Newsletter hat, kann sie verwechseln.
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

  // The marked entry is on the screen, also when the menu is longer than the window (or the drawer just opened).
  $effect(() => {
    void [aktiv?.id, eintraege.length, handy, schublade];
    // Scrolls the menu itself: scrollIntoView would also move where Tab starts, past the link "Zum Inhalt".
    void tick().then(() => {
      const menu = leiste?.querySelector('nav');
      const marked = menu?.querySelector('[aria-current="page"]');
      if (!menu || !marked) return;
      const m = menu.getBoundingClientRect();
      const e = marked.getBoundingClientRect();
      menu.scrollTop += Math.min(0, e.top - m.top) + Math.max(0, e.bottom - m.bottom);
    });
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
    document.title = `${titel} · ${brand.name ?? 'Newsletter-Verwaltung'}`;
  });

  function taste(e: KeyboardEvent) {
    if (e.key === 'Escape' && schublade) schublade = false;
    // On a Mac Ctrl+B moves the cursor in text fields, so only Cmd+B counts there.
    if (e.key.toLowerCase() === 'b' && (mac ? e.metaKey : e.ctrlKey) && !e.shiftKey && !e.altKey) {
      e.preventDefault();
      toggleSidebar();
    }
  }

  const link = $derived(
    `flex min-h-10 items-center gap-2.5 rounded-md px-2.5 py-2 text-sm hover:bg-muted focus-visible:outline-offset-[-2px] ${collapsed ? 'justify-center' : ''}`,
  );
  const label = $derived(collapsed ? 'sr-only' : 'truncate');
</script>

<!-- Collapsed, an entry is only its icon; its name appears next to it on hover and on keyboard focus. -->
{#snippet tip(text: string, entry: Snippet<[Record<string, unknown>]>)}
  <Tooltip.Root disabled={!collapsed}>
    <Tooltip.Trigger>
      {#snippet child({ props })}{@render entry(props)}{/snippet}
    </Tooltip.Trigger>
    <Tooltip.Portal>
      <Tooltip.Content
        role="tooltip"
        side="right"
        sideOffset={8}
        class="z-50 rounded-md bg-foreground px-2.5 py-1.5 text-xs text-background shadow-md">{text}</Tooltip.Content
      >
    </Tooltip.Portal>
  </Tooltip.Root>
{/snippet}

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

<Tooltip.Provider delayDuration={0}>
  <aside
    id="leiste"
    class="app-sidebar fixed inset-y-0 left-0 z-40 flex flex-col border-r bg-sidebar py-4 lg:transition-[width] {collapsed ? 'w-16 px-2' : 'w-64 px-3'}"
    data-open={schublade}
    data-state={collapsed ? 'collapsed' : 'expanded'}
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
    {#snippet home(props: Record<string, unknown>)}
      <a {...props} class="mb-3 flex items-center gap-2.5 rounded-lg border border-transparent py-2 hover:border-border hover:bg-muted {collapsed ? 'justify-center' : 'px-2'}" href={href('/')}>
        <img class="size-9 shrink-0 rounded-lg" src={logoSrc()} alt="" width="36" height="36" />
        <span class="min-w-0 leading-tight {collapsed ? 'sr-only' : ''}">
          <strong class="block truncate text-[15px] tracking-tight">{name}</strong>
          {#if name !== (brand.name ?? 'Newsletter')}<span class="block text-xs text-muted-foreground">{brand.name ?? 'Newsletter'}</span>{/if}
        </span>
      </a>
    {/snippet}
    {@render tip(name, home)}

    {#if (app.sitzung?.mandanten.length ?? 0) > 1}
      {#if collapsed}
        {#snippet customer(props: Record<string, unknown>)}
          <button {...props} type="button" class="{link} w-full" aria-label="Newsletter wechseln: {kunde}" onclick={chooseCustomer}>
            <ChevronsUpDown size={18} class="shrink-0 text-muted-foreground" aria-hidden="true" />
          </button>
        {/snippet}
        {@render tip(`Newsletter: ${kunde}`, customer)}
      {:else}
        <label class="flex flex-col gap-1 px-2 pb-1 text-xs font-medium text-muted-foreground">
          Newsletter
          <select
            class="feld-auswahl min-h-10 w-full rounded-md border bg-background px-2 pr-8 text-sm font-normal text-foreground"
            onchange={(e) => {
              if (!kundeWechseln(Number(e.currentTarget.value))) e.currentTarget.value = String(app.sitzung?.mandant.id);
            }}
          >
            {#each ohneGruppe as m (m.id)}
              <option value={m.id} selected={m.id === app.sitzung?.mandant.id}>{m.name}</option>
            {/each}
            {#each gruppen as g (g.name)}
              <optgroup label={g.name}>
                {#each g.newsletters as m (m.id)}
                  <option value={m.id} selected={m.id === app.sitzung?.mandant.id}>{m.name}</option>
                {/each}
              </optgroup>
            {/each}
          </select>
        </label>
      {/if}
    {/if}

    <nav class="scroll-hint min-h-0 flex-1 overflow-x-hidden overflow-y-auto" aria-label="Hauptnavigation">
      {#each MENU_GROUPS as group (group)}
        {@const list = eintraege.filter((b) => b.group === group)}
        {#if list.length}
          <div role={group ? 'group' : undefined} aria-label={group || undefined}>
            {#if group && collapsed}
              <div class="mx-1 my-2 border-t"></div>
            {:else if group}
              <div class="px-2.5 pt-4 pb-1.5 text-xs font-medium text-muted-foreground" aria-hidden="true">{group}</div>
            {/if}
            {#each list as b (b.id)}
              {@const hier = aktiv?.id === b.id}
              {#snippet entry(props: Record<string, unknown>)}
                <a {...props} class="{link} {hier ? 'bg-secondary font-medium' : ''}" href={href(b.pfad)} aria-current={hier ? 'page' : undefined} title={collapsed ? undefined : b.beschreibung}>
                  <b.icon size={18} class="shrink-0 text-muted-foreground" aria-hidden="true" />
                  <span class={label}>{b.titel}</span>
                </a>
              {/snippet}
              {@render tip(b.titel, entry)}
            {/each}
          </div>
        {/if}
      {/each}
    </nav>

    <div class="mt-auto border-t pt-3">
      {#snippet account(props: Record<string, unknown>)}
        <a {...props} class="{link} {teil === '/account' ? 'bg-secondary font-medium' : ''}" href={href('/account')} aria-current={teil === '/account' ? 'page' : undefined}>
          <UserRound size={16} class="shrink-0" aria-hidden="true" /><span class={label}>{app.sitzung?.benutzer.name ?? 'Konto'}</span>
        </a>
      {/snippet}
      {@render tip(app.sitzung?.benutzer.name ?? 'Konto', account)}
      {#snippet signOut(props: Record<string, unknown>)}
        <button {...props} type="button" class="{link} w-full text-left" onclick={abmelden}>
          <LogOut size={16} class="shrink-0" aria-hidden="true" /><span class={label}>Abmelden</span>
        </button>
      {/snippet}
      {@render tip('Abmelden', signOut)}
    </div>
  </aside>
</Tooltip.Provider>

{#if schublade}
  <button type="button" class="fixed inset-0 z-30 bg-black/40 lg:hidden" aria-label="Navigation schließen" tabindex="-1" onclick={() => (schublade = false)}></button>
{/if}

<div class="lg:transition-[margin] {collapsed ? 'lg:ml-16' : 'lg:ml-64'}" inert={handy && schublade}>
  <header class="app-topbar sticky top-0 z-20 flex h-[60px] items-center justify-between gap-3 border-b px-4 sm:px-7">
    <div class="flex min-w-0 items-center gap-2">
      <!-- Phone: opens the drawer. Laptop and larger: collapses the sidebar. CSS shows exactly one of the two. -->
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
      <Button
        variant="ghost"
        size="icon"
        class="hidden lg:inline-flex"
        aria-label={collapsed ? 'Seitenleiste ausklappen' : 'Seitenleiste einklappen'}
        title={`Seitenleiste ${collapsed ? 'ausklappen' : 'einklappen'} (${shortcut})`}
        aria-expanded={!collapsed}
        aria-controls="leiste"
        onclick={toggleSidebar}><PanelLeft size={18} aria-hidden="true" /></Button
      >
      <div class="min-w-0 leading-tight">
      <!-- Phone and collapsed sidebar: the choice is out of sight, the active customer must still show. -->
      {#if kunde}<strong class="block truncate text-sm {collapsed ? '' : 'lg:hidden'}"><span class="sr-only">Newsletter: </span>{kunde}</strong>{/if}
      <nav class="flex min-w-0 items-center gap-1 text-sm text-muted-foreground" aria-label="Pfad">
        <img class="mr-1 size-6 shrink-0 rounded-md" src={logoSrc()} alt="" width="24" height="24" />
        <span class="hidden sm:inline">{brand.name ?? 'Newsletter'}</span>
        <ChevronRight size={14} class="hidden shrink-0 sm:inline" aria-hidden="true" />
        {#if app.detail && aktiv}
          <a class="hidden shrink-0 hover:text-foreground sm:inline" href={href(aktiv.pfad)}>{aktiv.titel}</a>
          <ChevronRight size={14} class="hidden shrink-0 sm:inline" aria-hidden="true" />
          <span class="truncate text-foreground" aria-current="page">{app.detail}</span>
        {:else}
          <span class="truncate">{teil === '/account' ? 'Mein Konto' : (aktiv?.titel ?? titel)}</span>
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
