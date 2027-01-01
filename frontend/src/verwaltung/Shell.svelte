<script lang="ts">
  import { brand, loadBrand, logoSrc } from './brand.svelte';
  void loadBrand();
  import { tick, untrack, type Snippet } from 'svelte';
  import { Tooltip } from 'bits-ui';
  import { ChevronsUpDown, LogOut, Menu, Moon, PanelLeft, Send, UserRound, X } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { abmelden, app, href, kundeWechseln, teilpfad, type NewsletterShort } from './api.svelte';
  import { BEREICHE, MENU_GROUPS, bereichZu, sichtbar, viewsOf } from './navigation';
  import Darstellung from './Darstellung.svelte';
  import LeftDraftNotes from './LeftDraftNotes.svelte';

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
  // Head of the sidebar: the active newsletter. The first one is called „Standard“ out of the box; alone and not
  // renamed that is not a name, then it only says „Newsletter“.
  const name = $derived.by(() => {
    const s = app.sitzung;
    if (!s || (s.mandanten.length < 2 && s.mandant.name === 'Standard')) return brand.name ?? 'Newsletter';
    return s.mandant.name;
  });
  // The switcher sorts by the groups the operator created; those without a group are at the top.
  const ohneGruppe = $derived((app.sitzung?.mandanten ?? []).filter((m) => !m.group));
  const gruppen = $derived.by(() => {
    const nach = new Map<string, NewsletterShort[]>();
    for (const m of app.sitzung?.mandanten ?? []) if (m.group) nach.set(m.group, [...(nach.get(m.group) ?? []), m]);
    return [...nach].map(([name, newsletters]) => ({ name, newsletters }));
  });
  // The four everyday areas: in the top bar on a tablet. A phone has them in „Menü“ only.
  const mainAreas = $derived(['uebersicht', 'empfaenger', 'entwuerfe', 'versaende'].flatMap((id) => eintraege.filter((b) => b.id === id)));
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

  // After every page change: drawer closed, focus on the content. A switch between the two views of „Personen &
  // Rechte“ keeps the focus on the switch.
  let previous: string | null = null;
  $effect(() => {
    void app.pfad;
    schublade = false;
    const from = previous;
    previous = untrack(teilpfad);
    if (from === null || (viewsOf(from) === 'people' && viewsOf(previous) === 'people')) return;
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

  // Focus into the drawer on opening, back to the trigger on closing.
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

  /** The strip is narrow: a name that does not fit is replaced by its initials, never cut off ("Ku…"). */
  function wholeOrSign(node: HTMLElement, name: string) {
    const fit = () => {
      node.textContent = name;
      if (node.scrollWidth <= node.clientWidth) return;
      const words = name.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
      const sign = words.length > 1 ? words.slice(0, 3).map((w) => w[0]).join('') : (words[0] ?? name).slice(0, 2);
      node.textContent = sign.toLocaleUpperCase('de-DE');
    };
    // The strip is still narrowing when the name appears: measure again whenever its width changes.
    const watch = new ResizeObserver(fit);
    watch.observe(node);
    return { destroy: () => watch.disconnect() };
  }

  function taste(e: KeyboardEvent) {
    if (e.key === 'Escape' && schublade) schublade = false;
    // On a Mac Ctrl+B moves the cursor in text fields, so only Cmd+B counts there.
    if (e.key.toLowerCase() === 'b' && (mac ? e.metaKey : e.ctrlKey) && !e.shiftKey && !e.altKey) {
      e.preventDefault();
      toggleSidebar();
    }
  }

  const link = $derived(
    `menu-entry flex items-center gap-[11px] text-[15px] focus-visible:outline-offset-[-2px] ${collapsed ? 'justify-center px-2' : 'px-2.5'}`,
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
    class="app-sidebar fixed z-40 flex flex-col px-2.5 pt-3.5 pb-2.5 lg:transition-[width] {collapsed ? 'w-16' : 'w-[262px] lg:w-[238px]'}"
    data-open={schublade}
    data-state={collapsed ? 'collapsed' : 'expanded'}
    bind:this={leiste}
    inert={handy && !schublade}
    aria-label="Seitenleiste"
  >
    {#if handy}
      <!-- Visible close in the drawer (phone); the top bar lies under the grey surface meanwhile. -->
      <div class="mb-1 flex justify-end">
        <Button variant="ghost" size="sm" onclick={() => (schublade = false)}><X size={18} aria-hidden="true" />Schließen</Button>
      </div>
    {/if}
    {#snippet tile()}
      <!-- An own logo of the administration takes the place of the built-in tile. -->
    {#if brand.has_logo}
      <!-- A wide logo keeps its shape and the name moves below it; the narrow strip shows the own symbol if there is one. -->
      <img class="h-10 shrink-0 rounded-[11px] object-contain {collapsed ? 'w-10' : 'w-auto max-w-full'}" src={collapsed && brand.has_symbol ? `/admin/branding/symbol?v=${brand.version}` : logoSrc()} alt="" height="40" data-testid="app-tile" />
    {:else}
      <span class="grid size-10 shrink-0 place-items-center rounded-[11px] border bg-(--window) text-muted-foreground" data-testid="app-tile"><Send size={23} aria-hidden="true" /></span>
    {/if}
    {/snippet}
    {#snippet names()}
      <span class="min-w-28 flex-1 leading-tight {collapsed ? 'sr-only' : ''}">
        <strong class="line-clamp-2 font-heading text-[18px] leading-[1.1] font-bold break-words">{name}</strong>
        {#if name !== (brand.name ?? 'Newsletter')}<span class="block text-[13px]">{brand.name ?? 'Newsletter'}</span>{/if}
      </span>
    {/snippet}
    {#snippet home(props: Record<string, unknown>)}
      <a {...props} class="-mt-1.5 mb-1.5 flex flex-wrap items-center gap-x-3 gap-y-1.5 rounded-[11px] p-1.5 {collapsed ? 'justify-center' : ''}" href={href('/')}>{@render tile()}{@render names()}</a>
    {/snippet}

    {#if !kunde}
      {@render tip(name, home)}
    {:else if collapsed}
      {@render tip(name, home)}
      {#snippet customer(props: Record<string, unknown>)}
        <button {...props} type="button" class="{link} w-full flex-col !gap-0.5 !px-0" aria-label="Newsletter wechseln: {kunde}" onclick={chooseCustomer}>
          <ChevronsUpDown size={18} class="shrink-0" aria-hidden="true" />
          <!-- Which newsletter is open stays visible in the icon strip. -->
          {#key kunde}<span class="-mx-2 self-stretch overflow-hidden text-center text-[11px] leading-tight whitespace-nowrap" use:wholeOrSign={kunde}></span>{/key}
        </button>
      {/snippet}
      {@render tip(`Newsletter: ${kunde}`, customer)}
    {:else}
      <!-- With several newsletters the head is the switch: the choice of the browser lies invisibly over it, so it opens
           with a tap, a click and the keyboard. -->
      <label class="relative -mt-1.5 mb-1.5 flex cursor-pointer flex-wrap items-center gap-x-3 gap-y-1.5 rounded-[11px] p-1.5 hover:bg-accent has-[select:focus-visible]:outline-2 has-[select:focus-visible]:outline-ring">
        {@render tile()}
        {@render names()}
        <ChevronsUpDown size={16} class="shrink-0 text-muted-foreground" aria-hidden="true" />
        <select
          class="feld-auswahl absolute inset-0 size-full cursor-pointer text-base text-foreground opacity-0"
          aria-label="Newsletter"
          onchange={async (e) => {
              const select = e.currentTarget;
              if (!(await kundeWechseln(Number(select.value)))) select.value = String(app.sitzung?.mandant.id);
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

    <nav class="min-h-0 flex-1 overflow-x-hidden overflow-y-auto" aria-label="Hauptnavigation">
      {#each MENU_GROUPS as group (group)}
        {@const list = eintraege.filter((b) => b.group === group)}
        {#if list.length}
          <div role={group ? 'group' : undefined} aria-label={group || undefined}>
            {#if group && collapsed}
              <div class="mx-1 my-2 border-t"></div>
            {:else if group}
              <div class="menu-heading px-2.5 pt-3 pb-1.5 text-[13px] leading-none font-semibold text-muted-foreground" aria-hidden="true">{group}</div>
            {/if}
            {#each list as b (b.id)}
              {@const hier = aktiv?.id === b.id}
              {#snippet entry(props: Record<string, unknown>)}
                <a {...props} class={link} href={href(b.pfad)} aria-current={hier ? 'page' : undefined} title={collapsed ? undefined : b.beschreibung}>
                  <b.icon size={19} class="shrink-0" aria-hidden="true" />
                  <span class={label}>{b.titel}</span>
                </a>
              {/snippet}
              {@render tip(b.titel, entry)}
            {/each}
          </div>
        {/if}
      {/each}
    </nav>

    <div class="mt-auto pt-2">
      <div class="flex {collapsed ? 'flex-col' : 'items-center'}">
        {#snippet appearance(props: Record<string, unknown>)}
          <button {...props} type="button" class="{link} min-w-0 flex-1 text-left" aria-label="Darstellung ändern" onclick={() => (darstellung = true)}>
            <Moon size={19} class="shrink-0" aria-hidden="true" /><span class={label}>Darstellung</span>
          </button>
        {/snippet}
        {@render tip('Darstellung', appearance)}
        <!-- On a laptop the sidebar collapses; on smaller screens it is a drawer with its own close button. -->
        {#if !handy}
          <button
            type="button"
            class="{link} shrink-0 justify-center"
            aria-label={collapsed ? 'Seitenleiste ausklappen' : 'Seitenleiste einklappen'}
            title={`Seitenleiste ${collapsed ? 'ausklappen' : 'einklappen'} (${shortcut})`}
            aria-expanded={!collapsed}
            aria-controls="leiste"
            onclick={toggleSidebar}><PanelLeft size={19} aria-hidden="true" /></button
          >
        {/if}
      </div>
      <div class="flex {collapsed || handy ? 'flex-col' : 'items-center'}">
        {#snippet account(props: Record<string, unknown>)}
          <a {...props} class="{link} min-w-0 flex-1" href={href('/account')} aria-current={teil === '/account' ? 'page' : undefined}>
            <UserRound size={19} class="shrink-0" aria-hidden="true" /><span class={label}>{app.sitzung?.benutzer.name ?? 'Konto'}</span>
          </a>
        {/snippet}
        {@render tip(app.sitzung?.benutzer.name ?? 'Konto', account)}
        <!-- Laptop: a quiet icon next to the name; in the drawer there is room for the word. -->
        {#snippet signOut(props: Record<string, unknown>)}
          <button {...props} type="button" class="{link} shrink-0 {handy ? 'text-left' : 'justify-center'}" aria-label="Abmelden" title={collapsed || handy ? undefined : 'Abmelden'} onclick={abmelden}>
            <LogOut size={19} class="shrink-0" aria-hidden="true" />{#if handy}<span>Abmelden</span>{/if}
          </button>
        {/snippet}
        {@render tip('Abmelden', signOut)}
      </div>
    </div>
  </aside>
</Tooltip.Provider>

{#if schublade}
  <button type="button" class="fixed inset-0 z-30 bg-black/40 lg:hidden" aria-label="Navigation schließen" tabindex="-1" onclick={() => (schublade = false)}></button>
{/if}

<div class="flex min-h-dvh flex-col lg:transition-[margin] lg:ml-(--page-left) {collapsed ? 'lg:[--page-left:76px]' : 'lg:[--page-left:250px]'}" inert={handy && schublade}>
  <!-- Tablet and phone only; a laptop has the sidebar. -->
  <header class="app-topbar sticky top-0 z-20 h-[72px] shrink-0 px-2.5 pt-2.5 pb-1.5 lg:hidden">
    <div class="topbar-card flex h-14 items-center gap-0.5 px-2.5">
      <Button
        variant="ghost"
        bind:ref={ausloeser}
        class="h-11 gap-2 rounded-[11px] px-3 font-medium"
        aria-label={schublade ? 'Menü: Navigation schließen' : 'Menü: Navigation öffnen'}
        aria-expanded={schublade}
        aria-controls="leiste"
        onclick={() => (schublade = !schublade)}><Menu size={19} aria-hidden="true" />Menü</Button
      >
      <!-- The choice is out of sight here; the active newsletter must still show. -->
      {#if kunde}<strong class="ml-auto min-w-0 truncate pr-2 text-sm font-semibold sm:ml-2"><span class="sr-only">Newsletter: </span>{kunde}</strong>{/if}
      <nav class="ml-auto hidden shrink-0 gap-0.5 sm:flex [&_.area]:flex [&_.area]:h-11 [&_.area]:items-center [&_.area]:gap-2 [&_.area]:px-3 [&_.area_svg]:hidden md:[&_.area_svg]:block" aria-label="Hauptbereiche">
        {#each mainAreas as b (b.id)}
          <a class="area" href={href(b.pfad)} aria-current={aktiv?.id === b.id ? 'page' : undefined}>
            <b.icon size={19} aria-hidden="true" /><span>{b.titel}</span>
          </a>
        {/each}
      </nav>
    </div>
  </header>

  <main id="inhalt" bind:this={inhalt} tabindex="-1" class="app-main mx-auto w-full max-w-6xl flex-1 px-4 pt-3 pb-6 outline-none sm:px-[22px] lg:px-8 lg:pt-[26px] lg:pb-10">
    <LeftDraftNotes />
    {@render children()}
  </main>
</div>

<Darstellung bind:open={darstellung} />
