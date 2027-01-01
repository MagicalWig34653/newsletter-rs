<script lang="ts">
  // Saved views of a list: a filter under a name, for the person alone or for everyone of the newsletter.
  // The button names the view shown right now; its menu applies, saves, renames and deletes views.
  import { onMount, tick } from 'svelte';
  import { Check, ChevronDown, Ellipsis } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, zahl } from './api.svelte';
  import { viewKey, type ViewFilter } from './saved-views';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';

  type View = { id: number; name: string; shared: boolean; mine: boolean; can_change: boolean; filter: ViewFilter; count: number };

  let {
    current,
    apply,
    list = 'recipients',
    noun = 'Empfänger',
  }: {
    current: ViewFilter;
    apply: (filter: ViewFilter) => void;
    list?: string;
    /** What the list holds, in the plural. */
    noun?: string;
  } = $props();

  let views = $state<View[]>([]);
  let total = $state(0);
  let loaded = $state(false);
  let loadError = $state('');
  let open = $state(false);
  // The view whose „⋯“ is open, and what is being done with it.
  let menu = $state<number | null>(null);
  let step = $state<'actions' | 'rename' | 'overwrite' | 'delete'>('actions');
  let renamed = $state('');
  let name = $state('');
  let shared = $state(false);
  let busy = $state(false);
  let error = $state('');
  // The view just overwritten, with the filter it had: „Rückgängig“ puts it back.
  let undo = $state<{ id: number; filter: ViewFilter } | null>(null);
  // The window was opened to save: the focus starts in the name field.
  let toName = false;

  async function load() {
    loadError = '';
    const r = await anfrage<{ views: View[]; total: number }>('GET', `saved-views?list=${list}`);
    if (r.abgebrochen) return;
    if (r.status !== 200) {
      loadError = 'Die Ansichten konnten nicht geladen werden.';
      return;
    }
    views = r.daten.views;
    total = r.daten.total;
    loaded = true;
  }
  onMount(load);

  const now = $derived(viewKey(current));
  const unfiltered = $derived(now === viewKey({}));
  const fromDraft = $derived(!!current.campaign);
  const match = $derived(views.find((v) => viewKey(v.filter) === now));
  const label = $derived(unfiltered ? `Alle ${noun}` : (match?.name ?? (loaded ? 'nicht gespeichert' : '…')));

  // A button that leaves the page hands the focus on; left alone it lands on „Alle Empfänger“, where Enter drops the filter.
  async function focus(id: string) {
    await tick();
    const target = document.getElementById(id);
    target?.focus();
    target?.closest('[data-view-box]')?.scrollIntoView({ block: 'nearest' });
  }
  function show(save = false) {
    toName = save;
    undo = null;
    open = true;
    menu = null;
    error = '';
    name = '';
    shared = false;
    void load();
  }
  function choose(filter: ViewFilter) {
    apply(filter);
    open = false;
  }
  function toggleMenu(view: View) {
    menu = menu === view.id ? null : view.id;
    step = 'actions';
    error = '';
    undo = null;
  }
  function ask(next: 'overwrite' | 'delete') {
    step = next;
    error = '';
    void focus('view-cancel');
  }
  function back(view: View) {
    step = 'actions';
    error = '';
    void focus(`view-menu-${view.id}`);
  }
  async function change(path: string, body: unknown, then: string, failed = then) {
    busy = true;
    error = '';
    const r = await anfrage('POST', path, body);
    busy = false;
    if (r.abgebrochen) return false;
    if (r.status !== 200) {
      error = r.fehler ?? 'Das hat nicht geklappt.';
      void focus(failed);
      return false;
    }
    menu = null;
    undo = null;
    await load();
    void focus(then);
    return true;
  }
  async function overwrite(view: View) {
    const before = view.filter;
    if (await change(`saved-views/${view.id}`, { filter: current }, `view-menu-${view.id}`, 'view-cancel')) undo = { id: view.id, filter: before };
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (await change('saved-views', { list, name, shared, filter: current }, 'view-list', 'view-name')) {
      name = '';
      shared = false;
    }
  }
  function startRename(view: View) {
    renamed = view.name;
    step = 'rename';
    error = '';
    void focus('view-rename');
  }
</script>

<Button variant="outline" class="h-10 max-w-full min-w-0 justify-between sm:max-w-80" onclick={() => show()}>
  <span class="min-w-0 truncate">Ansicht: {label}</span><ChevronDown aria-hidden="true" size={16} />
</Button>
{#if loaded && !unfiltered && !fromDraft && !match}
  <Button variant="link" class="h-10 px-1 underline" onclick={() => show(true)}>Als Ansicht speichern</Button>
{/if}

{#snippet row(title: string, note: string, count: number, active: boolean, pick: () => void)}
  <button type="button" class="flex min-h-12 min-w-0 flex-1 items-center gap-3 rounded-lg px-2 py-1.5 text-left hover:bg-accent" aria-current={active ? 'true' : undefined} onclick={pick}>
    <Check aria-hidden="true" size={16} class={'shrink-0 ' + (active ? '' : 'invisible')} />
    <span class="min-w-0 flex-1 [overflow-wrap:anywhere]">
      <span class="block font-medium">{title}</span>
      {#if note}<span class="block text-xs text-muted-foreground">{note}</span>{/if}
    </span>
    <span class="shrink-0 text-muted-foreground tabular-nums">{zahl(count)}</span>
  </button>
{/snippet}

<Dialog.Root bind:open>
  <Dialog.Content
    class="max-h-[94dvh] overflow-y-auto sm:top-[8dvh] sm:max-h-[88dvh] sm:max-w-lg sm:translate-y-0 max-sm:top-auto max-sm:bottom-0 max-sm:max-w-full max-sm:translate-y-0 max-sm:rounded-b-none"
    onOpenAutoFocus={(e) => {
      const field = toName ? document.getElementById('view-name') : null;
      if (!field) return;
      e.preventDefault();
      field.focus();
    }}
  >
    <Dialog.Header>
      <Dialog.Title>Ansichten</Dialog.Title>
      <Dialog.Description>Gespeicherte Filter {list === 'recipients' ? 'der Empfängerliste' : `der Liste „${noun}“`}. Die Zahl zeigt, wie viele {noun} gerade dazu passen.</Dialog.Description>
    </Dialog.Header>
    {#if loadError}<Ladefehler message={loadError} retry={load} />
    {:else if !loaded}<Laden form="liste" zeilen={3} karten={0} />
    {:else}
      <ul id="view-list" tabindex="-1" class="m-0 grid list-none gap-1 p-0">
        <li class="flex items-center gap-1">
          {@render row(`Alle ${noun}`, '', total, unfiltered, () => choose({}))}
          <span class="w-10 shrink-0"></span>
        </li>
        {#each views as view (view.id)}
          <li>
            <div class="flex items-center gap-1">
              {@render row(view.name, view.shared ? 'für alle dieses Newsletters' : 'nur für mich', view.count, match?.id === view.id, () => choose(view.filter))}
              {#if view.can_change}
                <Button id={`view-menu-${view.id}`} variant="ghost" class="size-10 shrink-0 p-0" aria-label={`Ansicht „${view.name}“ bearbeiten`} aria-expanded={menu === view.id} onclick={() => toggleMenu(view)}><Ellipsis aria-hidden="true" size={18} /></Button>
              {:else}<span class="w-10 shrink-0"></span>{/if}
            </div>
            {#if menu === view.id}
              <div data-view-box class="mt-1 mb-2 ml-7 grid gap-2 rounded-lg border p-2">
                {#if step === 'rename'}
                  <form class="grid gap-2" onsubmit={(e) => { e.preventDefault(); void change(`saved-views/${view.id}`, { name: renamed }, `view-menu-${view.id}`, 'view-rename'); }}>
                    <label class="text-sm font-medium" for="view-rename">Neuer Name</label>
                    <Input id="view-rename" class="h-10" maxlength={80} autocomplete="off" aria-invalid={error ? 'true' : undefined} aria-describedby={error ? 'view-error' : undefined} bind:value={renamed} />
                    {#if error}<div id="view-error"><Meldung>{error}</Meldung></div>{/if}
                    <div class="flex flex-wrap justify-end gap-2">
                      <Button type="button" variant="outline" onclick={() => back(view)}>Abbrechen</Button>
                      <Button type="submit" disabled={busy || !renamed.trim()}>Umbenennen</Button>
                    </div>
                  </form>
                {:else if step === 'delete'}
                  <p class="m-0 text-sm [overflow-wrap:anywhere]">Ansicht „{view.name}“ löschen?{view.shared ? ' Sie verschwindet für alle.' : ''} Die {noun} bleiben, wie sie sind.</p>
                  {#if error}<Meldung>{error}</Meldung>{/if}
                  <div class="flex flex-wrap justify-end gap-2">
                    <Button id="view-cancel" type="button" variant="outline" onclick={() => back(view)}>Abbrechen</Button>
                    <Button type="button" variant="destructive" disabled={busy} onclick={() => change(`saved-views/${view.id}/delete`, {}, 'view-list', 'view-cancel')}>Löschen</Button>
                  </div>
                {:else if step === 'overwrite'}
                  <p class="m-0 text-sm [overflow-wrap:anywhere]">Ansicht „{view.name}“ mit den aktuellen Filtern überschreiben?{view.shared ? ' Sie ändert sich für alle.' : ''} Die bisherigen Filter dieser Ansicht werden ersetzt.</p>
                  {#if error}<Meldung>{error}</Meldung>{/if}
                  <div class="flex flex-wrap justify-end gap-2">
                    <Button id="view-cancel" type="button" variant="outline" onclick={() => back(view)}>Abbrechen</Button>
                    <Button type="button" variant="destructive" disabled={busy} onclick={() => overwrite(view)}>Überschreiben</Button>
                  </div>
                {:else}
                  <Button variant="ghost" class="h-10 justify-start" onclick={() => startRename(view)}>Umbenennen</Button>
                  {#if view.mine}
                    <Button variant="ghost" class="h-10 justify-start" disabled={busy} onclick={() => change(`saved-views/${view.id}`, { shared: !view.shared }, `view-menu-${view.id}`)}>{view.shared ? 'Nur noch für mich zeigen' : 'Für alle dieses Newsletters zeigen'}</Button>
                  {/if}
                  {#if !unfiltered && !fromDraft && viewKey(view.filter) !== now}
                    <Button variant="ghost" class="h-auto min-h-10 justify-start whitespace-normal text-left" disabled={busy} onclick={() => ask('overwrite')}>Mit den aktuellen Filtern überschreiben</Button>
                  {/if}
                  <Button variant="ghost" class="h-10 justify-start text-destructive" onclick={() => ask('delete')}>Löschen</Button>
                  {#if error}<Meldung>{error}</Meldung>{/if}
                {/if}
              </div>
            {/if}
            {#if undo?.id === view.id}
              <div class="mb-2 ml-7 flex flex-wrap items-center gap-2 text-sm">
                <span role="status">Ansicht überschrieben.</span>
                <Button type="button" variant="outline" disabled={busy} onclick={() => change(`saved-views/${view.id}`, { filter: undo?.filter }, `view-menu-${view.id}`)}>Rückgängig</Button>
              </div>
              {#if error && menu === null}<div class="mb-2 ml-7"><Meldung>{error}</Meldung></div>{/if}
            {/if}
          </li>
        {/each}
      </ul>
      {#if !views.length}
        <p class="m-0 rounded-lg border border-dashed p-4 text-center text-sm text-muted-foreground">Noch keine Ansichten gespeichert.</p>
      {/if}
      {#if error && menu === null && !undo}<Meldung>{error}</Meldung>{/if}
      <div class="border-t pt-3">
        {#if fromDraft}
          <p class="m-0 text-sm text-muted-foreground">Die Auswahl aus einem Entwurf lässt sich nicht als Ansicht speichern.</p>
        {:else if unfiltered}
          <p class="m-0 text-sm text-muted-foreground">Zum Speichern zuerst einen Filter setzen oder etwas suchen.</p>
        {:else if match}
          <p class="m-0 text-sm text-muted-foreground [overflow-wrap:anywhere]">Die aktuelle Auswahl ist als „{match.name}“ gespeichert.</p>
        {:else}
          <form class="grid gap-3" onsubmit={save}>
            <div class="grid gap-1.5">
              <label class="text-sm font-medium" for="view-name">Aktuelle Filter als Ansicht speichern</label>
              <Input id="view-name" class="h-10" maxlength={80} autocomplete="off" placeholder="Name der Ansicht" bind:value={name} />
            </div>
            <fieldset class="m-0 grid border-0 p-0 text-sm">
              <legend class="sr-only">Wer sieht die Ansicht?</legend>
              <label class="flex min-h-10 cursor-pointer items-center gap-3"><input type="radio" class="size-4" name="view-shared" checked={!shared} onchange={() => (shared = false)} />Nur für mich</label>
              <label class="flex min-h-10 cursor-pointer items-center gap-3"><input type="radio" class="size-4" name="view-shared" checked={shared} onchange={() => (shared = true)} />Für alle dieses Newsletters</label>
            </fieldset>
            <Dialog.Footer>
              <Button type="submit" disabled={busy || !name.trim()}>Ansicht speichern</Button>
            </Dialog.Footer>
          </form>
        {/if}
      </div>
    {/if}
  </Dialog.Content>
</Dialog.Root>
