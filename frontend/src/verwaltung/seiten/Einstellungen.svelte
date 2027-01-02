<script lang="ts">
  // Settings in categories: list on the left and the chosen one on the right; on a phone the list, then one subpage.
  import { onMount, tick } from 'svelte';
  import { ChevronLeft, ChevronRight } from '@lucide/svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, geheZu, href, teilpfad } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import AdminAppearance from '../settings/AdminAppearance.svelte';
  import AssignNewsletter from '../settings/AssignNewsletter.svelte';
  import Branding from '../settings/Branding.svelte';
  import Contact from '../settings/Contact.svelte';
  import DeletionPeriods from '../settings/DeletionPeriods.svelte';
  import { CATEGORIES, EXAMPLE, FORMER_ANCHORS, SETTINGS, type Data } from '../settings/model';
  import Sending from '../settings/Sending.svelte';
  import Signup from '../settings/Signup.svelte';

  let d = $state<Data | null>(null);
  let failure = $state<string | null>(null);
  let query = $state('');

  const categories = $derived(CATEGORIES.filter((c) => (!c.admin || app.darf('superadmin')) && (!c.right || app.darf(c.right))));
  const chosen = $derived(teilpfad().split('/')[2]);
  const current = $derived(categories.find((c) => c.id === chosen) ?? categories[0]);
  /** `/settings` itself: on a phone the list of categories. */
  const overview = $derived(!chosen);
  /** List and page side by side; narrower, a chosen category is a page of its own with its name as title. */
  const wide = new MediaQuery('(min-width: 48rem)');
  const subpage = $derived(!overview && !wide.current);
  const found = $derived.by(() => {
    const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    return SETTINGS.flatMap(([category, id, label, more]) => {
      const c = categories.find((x) => x.id === category);
      return c && words.every((w) => `${label} ${more} ${c.title}`.toLowerCase().includes(w)) ? [{ c, id, label }] : [];
    });
  });

  const scrollTo = (id: string) => document.getElementById(id)?.scrollIntoView({ block: 'center' });

  async function load() {
    failure = null;
    const r = await anfrage<Data>('GET', 'settings');
    if (r.status !== 200) failure = r.fehler;
    else d = r.daten;
  }

  onMount(() => {
    const anchor = location.hash.slice(1);
    const former = FORMER_ANCHORS[anchor];
    if (overview && former) {
      // The settings keep their component across categories, so loading goes on here.
      geheZu(`/settings/${former}#${anchor}`, true);
    }
    void load().then(async () => {
      await tick();
      if (anchor) scrollTo(anchor);
    });
  });

  // Same category: the page stays, so scroll here; another one scrolls after it has loaded.
  async function pick(id: string) {
    query = '';
    await tick();
    scrollTo(id);
  }
</script>

{#snippet content(data: Data)}
  {#if current.id === 'branding'}<Branding d={data} reload={load} />
  {:else if current.id === 'signup'}<Signup d={data} reload={load} />
  {:else if current.id === 'sending'}<Sending d={data} reload={load} />
  {:else if current.id === 'contact'}<Contact d={data} reload={load} />
  {:else if current.id === 'assign'}<AssignNewsletter d={data} reload={load} />
  {:else}<AdminAppearance />{/if}
{/snippet}

<!-- One line whatever the name's length: the placeholder does not know it, so the content would jump. -->
{#if subpage}<a class="mb-2 inline-flex min-h-11 items-center gap-1 text-sm" href={href('/settings')}><ChevronLeft size={16} aria-hidden="true" />Einstellungen</a>{/if}
<Kopf titel={subpage ? current.title : 'Einstellungen'}>
  {#snippet details()}
    {#if current.id === 'admin-appearance' && !(overview && !wide.current)}
      <span class="block truncate">Gilt für alle Newsletter dieser Installation</span>
    {:else}
      <span class="block truncate" title={d?.kunde.name}>{d ? `Für den Newsletter „${d.kunde.name}“` : '\u00a0'}</span>
    {/if}
  {/snippet}
</Kopf>

<div class="grid items-start gap-4 md:grid-cols-[16rem_minmax(0,1fr)]">
  <div class="grid gap-3 {overview ? '' : 'hidden md:grid'}">
    <Input type="search" aria-label="Einstellung suchen" placeholder="Einstellung suchen …" autocomplete="off" bind:value={query} />
    {#if query.trim()}
      <ul class="m-0 grid list-none gap-1 rounded-xl border p-2" aria-label="Gefundene Einstellungen">
        {#each found as hit (hit.id)}
          <li><a class="block min-h-11 rounded-md px-3 py-2 text-sm hover:bg-muted" href={href(`/settings/${hit.c.id}#${hit.id}`)} onclick={() => void pick(hit.id)}>{hit.label}<span class="block text-xs text-muted-foreground">{hit.c.title}</span></a></li>
        {:else}
          <li class="px-3 py-2 text-sm text-muted-foreground">Keine Einstellung gefunden.</li>
        {/each}
      </ul>
    {/if}
    <nav class="grid gap-1" aria-label="Kategorien">
      {#each categories as c (c.id)}
        {#if c.id === 'admin-appearance'}<span class="mt-3 px-3 text-xs font-semibold text-muted-foreground">Für alle Newsletter</span>{/if}
        <a
          class="flex min-h-11 items-center gap-2 rounded-lg border px-3 py-2 text-sm hover:bg-muted md:border-transparent {!overview && c.id === current.id ? 'bg-muted' : ''} {overview && c.id === current.id ? 'md:bg-muted' : ''}"
          href={href(`/settings/${c.id}`)}
          aria-current={c.id === current.id ? 'page' : undefined}
        >
          <span class="min-w-0 flex-1"><span class="block font-medium">{c.title}</span><span class="block text-xs text-muted-foreground">{c.summary}</span></span>
          <ChevronRight size={16} class="shrink-0 text-muted-foreground md:hidden" aria-hidden="true" />
        </a>
      {/each}
    </nav>
  </div>

  <div class="min-w-0 {overview ? 'hidden md:block' : ''}">
    {#if current.id === 'admin-appearance'}
      <AdminAppearance />
    {:else if current.id === 'deletion'}
      <DeletionPeriods />
    {:else if failure}
      <Ladefehler text={failure} erneut={load} />
    {:else if !d}
      <!-- With the right to change, the placeholder has the form too, so nothing jumps. -->
      <Laden form="formular">{@render content(app.darf('kunde.verwalten') ? { ...EXAMPLE, eigene: {}, logo_choices: [] } : EXAMPLE)}</Laden>
    {:else}
      {#key current.id}<div class="inhalt-ein">
        {#if !d.eigene && current.id !== 'assign'}<div class="mb-4"><Meldung art="info">Sie können die Einstellungen ansehen. Ändern darf, wer den Newsletter verwaltet.</Meldung></div>{/if}
        {@render content(d)}
      </div>{/key}
    {/if}
  </div>
</div>
