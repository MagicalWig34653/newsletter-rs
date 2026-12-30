<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { CircleCheck, LayoutGrid, List, UserRound } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, href, shortMoment, zahl } from '../api.svelte';
  import Assign from '../Assign.svelte';
  import DraftPreview from '../DraftPreview.svelte';
  import { filterDrafts, storedView, storeView, testState, type Draft, type DraftsView } from '../draft-list';
  import FilterBar, { type FilterKind } from '../FilterBar.svelte';
  import DeleteDrafts, { deletionMessage, type Deletion } from '../DeleteDrafts.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import SelectableCard from '../SelectableCard.svelte';
  import SelectionBar from '../SelectionBar.svelte';
  import StatusLabel from '../StatusLabel.svelte';
  import { Selection } from '../selection.svelte';
  import { leftDrafts } from '../left-drafts.svelte';

  let liste = $state<Draft[] | null>(null);
  let fehler = $state<string | null>(null);

  // Also carries the result of deleting the draft that was open.
  let notice = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string } | null>(app.meldung);
  app.meldung = null;

  let noticeBox = $state<HTMLElement | null>(null);

  let view = $state<DraftsView>(storedView());
  function show(next: DraftsView) {
    view = next;
    storeView(next);
  }

  // At most this many previews at once.
  const PAGE = 24;
  let limit = $state(PAGE);
  let search = $state('');
  let values = $state<Record<string, string>>({});
  const kinds: FilterKind[] = [
    { name: 'Stand', hint: 'Mit oder ohne Test-Mail', icon: CircleCheck, keys: ['tested'] },
    { name: 'Geändert von', hint: 'Wer zuletzt gespeichert hat', icon: UserRound, keys: ['changed_by'] },
  ];
  let filterOpen = $state(false);
  let kind = $state<FilterKind | null>(null);
  const people = $derived([...new Set((liste ?? []).flatMap((v) => (v.changed_by ? [v.changed_by] : [])))].sort((a, b) => a.localeCompare(b, 'de')));
  const choices = $derived(
    kind?.name === 'Stand' ? [['true', testState(true)], ['false', testState(false)]] : people.map((p) => [p, p]),
  );
  const hits = $derived(filterDrafts(liste ?? [], search, values));
  const shown = $derived(hits.slice(0, limit));

  // What is ticked must be in sight: a new search or filter ends the selection.
  function narrow(next: Record<string, string>, term = search) {
    values = next;
    search = term;
    limit = PAGE;
    clear();
  }
  function pick(item: FilterKind | null) {
    kind = item;
    filterOpen = true;
  }
  function choose(value: string) {
    narrow({ ...values, [kind!.keys[0]]: value });
    filterOpen = false;
  }

  const selection = new Selection();
  // Only drafts this person may edit have a tick.
  const editable = $derived(hits.filter((v) => v.editable).map((v) => v.id));
  const chosen = $derived((liste ?? []).filter((v) => selection.has(v.id)));
  // Ticks only after "Auswählen": most visits open one draft.
  let selecting = $state(false);
  function stop() {
    selecting = false;
    clear();
  }

  async function laden() {
    fehler = null;
    const r = await anfrage<{ versaende: Draft[] }>('GET', 'campaigns');
    // Only what is not released yet; changed last comes first.
    if (r.status === 200) liste = r.daten.versaende.filter((v) => v.status === 'draft').sort((a, b) => b.changed_at.localeCompare(a.changed_at) || b.id - a.id);
    else fehler = r.fehler;
  }
  onMount(laden);
  // A draft that was left and got stored only now: the list still shows the state from before.
  const storedAtStart = leftDrafts.storedCount;
  $effect(() => {
    if (leftDrafts.storedCount > storedAtStart) untrack(() => void laden());
  });

  // A result belongs to the action that made it: a new tick or action ends it.
  const toggle = (id: number, on: boolean) => { notice = null; selection.toggle(id, on); };
  const toggleAll = (on: boolean) => { notice = null; selection.toggleAll(editable, on); };
  const clear = () => { notice = null; selection.clear(); };

  async function reload() {
    selecting = false;
    selection.clear();
    await laden();
  }
  // The button that was used is gone with the selection: keyboard focus goes to the result, or to the page.
  async function deleted(result: Deletion) {
    await reload();
    notice = deletionMessage(result);
    await tick();
    noticeBox?.focus({ preventScroll: true });
  }
  // The dialog of "assign" is part of the bar: it goes away with the selection and, on its way out, gives the focus
  // back to a button that is gone. So the page takes the focus again, unless it is somewhere sensible by then.
  function focusPage() {
    const take = () => {
      if (!document.activeElement || document.activeElement === document.body) document.getElementById('inhalt')?.focus({ preventScroll: true });
    };
    for (const ms of [0, 150, 400]) setTimeout(take, ms);
  }
  async function assigned() {
    notice = null;
    await reload();
    focusPage();
  }
</script>

<Kopf titel="Entwürfe" text="Gesendete Newsletter stehen unter „Versände“.">
  {#snippet aktionen()}
    {#if app.darf('versand.bearbeiten')}
      <Button class="max-lg:h-11 max-sm:flex-1" href={href('/drafts/new')}>Neuen Newsletter schreiben</Button>
    {/if}
  {/snippet}
</Kopf>

{#if liste && !app.darf('versand.bearbeiten')}
  <div class="mb-4"><Meldung art="warnung">Sie können die Entwürfe ansehen. Schreiben und ändern darf eine Person mit dem Recht „Versand bearbeiten“.</Meldung></div>
{/if}

{#if notice}<div class="mb-4 outline-none" tabindex="-1" bind:this={noticeBox}><Meldung art={notice.art}>{notice.text}</Meldung></div>{/if}

{#snippet facts(v: Draft)}
  <span class="min-w-0 [overflow-wrap:anywhere]">{v.tags_label ?? 'Alle Abonnenten'} · {zahl(v.recipients)} Empfänger</span>
  <span class="flex flex-wrap items-center gap-2 justify-self-start">
    <StatusLabel status="neutral" word="Entwurf" class="min-h-6 text-[13px] font-medium" />
    <span class="rounded-sm border px-2 py-0.5 text-xs font-medium {v.tested ? 'bg-muted text-foreground' : 'border-dashed'}">{testState(v.tested)}</span>
  </span>
  <span class="min-w-0 [overflow-wrap:anywhere]">{v.changed_by ? `Geändert von ${v.changed_by}` : 'Geändert'} · {shortMoment(v.changed_at)}</span>
{/snippet}

<div class="page-fill">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if liste?.length === 0}
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      Noch kein Entwurf.{#if app.darf('versand.bearbeiten')}{' '}Legen Sie oben Ihren ersten an.{/if} Schon gesendete Newsletter stehen unter <a class="font-medium underline underline-offset-4" href={href('/campaigns')}>Versände</a>.
    </div>
  {:else}
    <!-- Filter chips come after the view switch, so that it keeps its place in the first row. -->
    <div class="mb-3 flex flex-wrap items-center gap-2 [&>div:not([role])]:order-2">
      <Input class="h-10 min-w-40 flex-1 sm:max-w-xs" type="search" aria-label="Betreff suchen" placeholder="Betreff suchen" bind:value={() => search, (term) => narrow(values, term)} />
      <div class="ml-auto flex gap-1 rounded-lg bg-muted p-1 sm:order-1" role="group" aria-label="Ansicht">
        {#each [['tiles', 'Kacheln', LayoutGrid], ['list', 'Liste', List]] as const as [key, name, Icon] (key)}
          <button type="button" class="inline-flex h-9 items-center gap-1.5 rounded-md px-3 text-sm font-medium text-muted-foreground aria-pressed:bg-background aria-pressed:text-foreground aria-pressed:shadow-sm hover:text-foreground active:bg-background/60" aria-pressed={view === key} onclick={() => show(key)}><Icon size={16} aria-hidden="true" />{name}</button>
        {/each}
      </div>
      <FilterBar {kinds} {values} {kind} bind:open={filterOpen} {pick} description="Wählen Sie einen Wert."
        offered={(item) => item.name !== 'Geändert von' || people.length > 0}
        chip={(item) => `${item.name}: ${item.name === 'Stand' ? testState(values.tested === 'true') : values.changed_by}`}
        remove={(keys) => narrow(Object.fromEntries(Object.entries(values).filter(([k]) => !keys.includes(k))))}>
        {#if kind}
          <div class="grid gap-1">
            {#each choices as [value, label] (value)}
              <Button class="h-auto min-h-11 justify-start whitespace-normal text-left" variant={values[kind.keys[0]] === value ? 'secondary' : 'ghost'} onclick={() => choose(value)}>{label}</Button>
            {/each}
          </div>
          <Dialog.Footer><Button variant="outline" onclick={() => (filterOpen = false)}>Abbrechen</Button></Dialog.Footer>
        {/if}
      </FilterBar>
      <!-- Holds its place while the drafts load: with a wide font it wraps and would push them down on a phone. -->
      {#if liste ? liste.some((v) => v.editable) : app.darf('versand.bearbeiten')}
        <Button variant="ghost" class="order-2 max-lg:-my-0.5 max-lg:h-11 {liste ? '' : 'invisible'}" aria-pressed={selecting} onclick={() => (selecting ? stop() : (selecting = true))}>{selecting ? 'Fertig' : 'Auswählen'}</Button>
      {/if}
    </div>
    <!-- Filters already stand while the drafts load, so that nothing moves when they arrive. -->
    {#if selecting}
      <label class="mb-2 flex min-h-10 w-fit cursor-pointer items-center gap-2 pr-2 text-sm">
        <span class="flex w-11 shrink-0 justify-center">
          <Checkbox checked={selection.all(editable)} indeterminate={!selection.all(editable) && selection.some(editable)} onCheckedChange={(on) => toggleAll(on)} />
        </span>
        Alle auswählen
      </label>
    {/if}
    {#if !liste}
      <div class="page-scroll"><Laden form={view === 'tiles' ? 'tiles' : 'drafts'} /></div>
    {:else if hits.length === 0}
      <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
        <p class="mt-0">Keine Entwürfe passen zu Suche und Filter.</p>
        <Button variant="outline" onclick={() => narrow({}, '')}>Alle Entwürfe anzeigen</Button>
      </div>
    {:else}
      <div class="page-scroll">
        <ul class="m-0 grid list-none gap-3 p-0 {view === 'tiles' ? 'grid-cols-1 sm:grid-cols-2 xl:grid-cols-3' : 'grid-cols-1'}" data-view={view}>
          {#each shown as v (v.id)}
            <SelectableCard tile={view === 'tiles'} column={selecting} selectable={selecting && !!v.editable} checked={selection.has(v.id)} label={`Entwurf „${v.betreff}“ auswählen`} onchange={(on) => toggle(v.id, on)}>
              {#if view === 'tiles'}
                <a class="flex min-w-0 flex-1 flex-col gap-2 rounded-xl" href={href(`/drafts/${v.id}`)}>
                  <span class="block aspect-[4/3]"><DraftPreview id={v.id} subject={v.betreff} /></span>
                  <span class="grid gap-1 px-2 pb-1 text-sm text-muted-foreground">
                    <b class="line-clamp-2 text-base leading-6 text-foreground [overflow-wrap:anywhere]" data-testid="subject" title={v.betreff}>{v.betreff}</b>
                    {@render facts(v)}
                  </span>
                </a>
              {:else}
                <a class="flex min-w-0 flex-1 items-start gap-3 rounded-xl p-2 lg:items-center" href={href(`/drafts/${v.id}`)}>
                  <span class="block h-20 w-20 shrink-0 sm:w-28"><DraftPreview id={v.id} subject={v.betreff} /></span>
                  <span class="grid min-w-0 flex-1 gap-1 text-sm text-muted-foreground lg:grid-cols-[minmax(0,2fr)_minmax(0,1.3fr)_14rem_minmax(0,1.3fr)] lg:items-center lg:gap-4">
                    <b class="line-clamp-2 text-base leading-6 text-foreground [overflow-wrap:anywhere]" data-testid="subject" title={v.betreff}>{v.betreff}</b>
                    {@render facts(v)}
                  </span>
                </a>
              {/if}
            </SelectableCard>
          {/each}
        </ul>
        {#if hits.length > shown.length}
          <div class="mt-3 flex justify-center"><Button variant="outline" onclick={() => (limit += PAGE)}>Mehr laden</Button></div>
        {/if}
      </div>
    {/if}
    <SelectionBar count={chosen.length} onclear={stop}>
      {#snippet actions()}
        {#if app.darf('superadmin')}
          <Assign type="campaign" size="default" label="Newsletter zuweisen" ids={selection.ids} what={chosen.length === 1 ? `Entwurf „${chosen[0].betreff}“` : `${chosen.length} Entwürfe`} ondone={assigned} />
        {/if}
        <DeleteDrafts choice={chosen.map((v) => ({ id: v.id, subject: v.betreff }))} ondone={deleted} />
      {/snippet}
    </SelectionBar>
  {/if}
</div>
