<script lang="ts">
  // The filter bar of the lists „Versände“, „Personen“, „Tags“ and „Formulare“: search, „+ Filter“, chips, saved views,
  // the sentence and the number of hits. The server decides what matches and words the sentence (src/list_filter.rs);
  // the page draws the entries `keep` lets through. The filter lives in the address.
  import { untrack, type Snippet } from 'svelte';
  import { CalendarDays, CircleCheck, Mail, Tag, UserRound } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, geheZu, zahl } from './api.svelte';
  import FilterBar, { type FilterKind } from './FilterBar.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import SavedViews from './SavedViews.svelte';
  import type { ViewFilter } from './saved-views';

  type List = 'sends' | 'people' | 'tags' | 'forms';
  type Choice = { id: string; name: string };
  type Way = { kind: string; name: string; count: number };
  type Result = { query: string; ids: number[]; total: number; all: number; sentence: string; ways: Way[]; choices: Record<string, Choice[]>; dropped: boolean };

  let {
    list,
    data,
    placeholder = 'liste',
    children,
  }: {
    list: List;
    /** The entries of the page: when they change, the filter runs again. */
    data: unknown;
    placeholder?: 'liste' | 'envelopes';
    children: Snippet<[(id: number) => boolean]>;
  } = $props();

  const zustand: FilterKind = { name: 'Zustand', hint: '', icon: CircleCheck, keys: ['states'] };
  const texts: Record<List, { noun: string; search: string; kinds: FilterKind[] }> = {
    sends: {
      noun: 'Versände',
      search: 'Betreff suchen',
      kinds: [
        { name: 'Zeitraum', hint: 'Wann verschickt wurde', icon: CalendarDays, keys: ['from', 'to'] },
        { ...zustand, hint: 'Geplant, läuft, angehalten, fertig' },
        { name: 'Tag', hint: 'An welche Tags der Versand ging', icon: Tag, keys: ['tags'] },
      ],
    },
    people: {
      noun: 'Personen',
      search: 'Name oder E-Mail suchen',
      kinds: [
        { name: 'Rolle', hint: 'Was die Person darf', icon: UserRound, keys: ['roles'] },
        { ...zustand, hint: 'Aktiv, noch nicht eingerichtet, gesperrt, entfernt' },
      ],
    },
    tags: { noun: 'Tags', search: 'Tag suchen', kinds: [] },
    forms: {
      noun: 'Formulare',
      search: 'Formular suchen',
      kinds: [{ name: 'Bestätigungs-Mail', hint: 'Mit oder ohne', icon: Mail, keys: ['confirmation'] }],
    },
  };
  const text = $derived(texts[list]);
  const keys = $derived(['search', ...text.kinds.flatMap((k) => k.keys)]);

  const values = $derived.by(() => {
    const all = new URLSearchParams(app.suche);
    return Object.fromEntries(keys.flatMap((k) => (all.get(k) ? [[k, all.get(k)!]] : []))) as Record<string, string>;
  });
  const query = $derived(new URLSearchParams(values).toString());
  const filtered = $derived(query !== '');

  let result = $state<Result | null>(null);
  let failed = $state(false);
  let retries = $state(0);
  $effect(() => {
    const wanted = query;
    void data;
    void retries;
    let stale = false;
    failed = false;
    void anfrage<Result>('GET', `list-filter/${list}?${wanted}`).then((r) => {
      if (stale || r.abgebrochen) return;
      if (r.status === 200) result = { ...r.daten, query: wanted };
      else failed = true;
    });
    return () => {
      stale = true;
    };
  });
  const current = $derived(result?.query === query ? result : null);
  const shown = $derived(filtered && current ? new Set(current.ids) : null);
  const keep = (id: number) => !shown || shown.has(id);

  function go(next: Record<string, string>, replace = false) {
    const all = new URLSearchParams(app.suche);
    for (const k of keys) all.delete(k);
    for (const [k, v] of Object.entries(next)) if (v) all.set(k, v);
    const q = all.toString();
    geheZu(location.pathname + (q ? `?${q}` : ''), replace);
  }
  const without = (gone: string[]) => go(Object.fromEntries(Object.entries(values).filter(([k]) => !gone.includes(k))));

  // Typing replaces the address after a short pause.
  let typed = $state('');
  // The address holds the trimmed text; what is being typed keeps its spaces.
  $effect(() => {
    const wanted = values.search ?? '';
    untrack(() => {
      if (typed.trim() !== wanted) typed = wanted;
    });
  });
  let timer: ReturnType<typeof setTimeout>;
  function type(value: string) {
    typed = value;
    clearTimeout(timer);
    timer = setTimeout(() => go({ ...values, search: value.trim() }, true), 250);
  }

  // The dialog of one kind: a draft, counted before it is applied.
  let open = $state(false);
  let kind = $state<FilterKind | null>(null);
  let draft = $state<Record<string, string>>({});
  let preview = $state<Result | null>(null);
  function pick(next: FilterKind | null) {
    kind = next;
    draft = Object.fromEntries((next?.keys ?? []).map((k) => [k, values[k] ?? '']));
    open = true;
  }
  const next = $derived(Object.fromEntries(Object.entries({ ...values, ...draft }).filter(([, v]) => v)) as Record<string, string>);
  const wrongPeriod = $derived(!!draft.from && !!draft.to && draft.from > draft.to);
  $effect(() => {
    const wanted = new URLSearchParams(next).toString();
    preview = null;
    if (!open || !kind || wrongPeriod) return;
    let stale = false;
    void anfrage<Result>('GET', `list-filter/${list}?${wanted}`).then((r) => {
      if (!stale && r.status === 200) preview = r.daten;
    });
    return () => {
      stale = true;
    };
  });
  function applyDraft(e: SubmitEvent) {
    e.preventDefault();
    open = false;
    go(next);
  }
  const choices = (key: string) => result?.choices[key] ?? [];
  const chosen = (key: string) => (draft[key] ?? '').split(',').filter(Boolean);
  const toggle = (key: string, id: string, on: boolean) => (draft = { ...draft, [key]: (on ? [...chosen(key), id] : chosen(key).filter((x) => x !== id)).join(',') });

  const day = (iso: string) => iso.split('-').reverse().join('.');
  function chip(item: FilterKind) {
    if (item.keys[0] === 'from') {
      const { from, to } = values;
      return 'Zeitraum: ' + (from && to ? `${day(from)} bis ${day(to)}` : from ? `ab ${day(from)}` : `bis ${day(to)}`);
    }
    const key = item.keys[0];
    // Only tags and roles can be gone; until the choices are there, the name is not known yet.
    const unknown = !result ? '…' : key === 'roles' ? 'Gelöschte Rolle' : 'Gelöschter Tag';
    const names = values[key].split(',').map((id) => choices(key).find((c) => c.id === id)?.name ?? unknown);
    return `${item.name}: ${names.join(' oder ')}`;
  }
  const gone = $derived.by(() => {
    const [one, many, them] = list === 'people' ? ['Eine Rolle', 'Mehrere Rollen', 'sie'] : ['Einen Tag', 'Mehrere Tags', 'ihn'];
    const key = list === 'people' ? 'roles' : 'tags';
    const several = (values[key]?.split(',').filter((id) => !choices(key).some((c) => c.id === id)).length ?? 0) > 1;
    return `${several ? many : one} aus diesem Filter gibt es nicht mehr. Die Liste zeigt die Treffer ohne ${several ? 'sie' : them}.`;
  });

  // Saved views hold lists as lists, the address as comma separated text.
  const viewFilter = $derived(Object.fromEntries(Object.entries(values).map(([k, v]) => [k, ['search', 'from', 'to'].includes(k) ? v : v.split(',')])) as ViewFilter);
  const applyView = (filter: ViewFilter) => go(Object.fromEntries(Object.entries(filter).map(([k, v]) => [k, Array.isArray(v) ? v.join(',') : String(v ?? '')])));

  const quoted = (name: string) => `„${name}“`;
  const wayName = (way: Way) => (way.kind === 'search' ? 'Suche' : `Filter ${quoted(way.name)}`);
  const cause = $derived.by(() => {
    if (!current || Object.keys(values).length < 2) return '';
    const names = current.ways.map(wayName);
    if (names.length === 1) return `${current.ways[0].kind === 'search' ? 'Die Suche' : `Der Filter ${quoted(current.ways[0].name)}`} schließt alle aus, die der Rest durchlässt.`;
    if (names.length > 1) return `${names.slice(0, -1).join(', ')} und ${names[names.length - 1]} passen nicht zusammen.`;
    return 'Erst wenn mehrere Einschränkungen wegfallen, gibt es wieder Treffer.';
  });
  const wayKeys = (way: Way) => (way.kind === 'period' ? ['from', 'to'] : [way.kind]);
</script>

<div class="mb-4 flex flex-col gap-2" data-testid="list-filter">
  <div class="flex flex-wrap items-center gap-2">
    <Input type="search" class="h-10 w-0 min-w-40 flex-1 sm:w-64 sm:flex-none" aria-label={text.search} placeholder={text.search} maxlength={100} value={typed} oninput={(e) => type(e.currentTarget.value)} />
    {#if text.kinds.length}
      <FilterBar
        kinds={text.kinds}
        {values}
        {kind}
        bind:open
        {pick}
        remove={without}
        {chip}
        offered={() => !!result}
        description={kind?.keys[0] === 'from' ? 'Beide Tage zählen mit.' : 'Mehrere Werte bedeuten: einer davon reicht.'}
      >
        {#if !kind && !result}
          {#if failed}
            <Ladefehler text="Die Filter konnten nicht geladen werden." erneut={() => retries++} />
          {:else}
            <Laden form="liste" zeilen={2} />
          {/if}
        {:else if kind}
          <form class="grid gap-3" onsubmit={applyDraft}>
            {#if kind.keys[0] === 'from'}
              <label class="grid gap-1.5 text-sm font-medium">Von<Input type="date" class="h-11" value={draft.from} onchange={(e) => (draft = { ...draft, from: e.currentTarget.value })} /></label>
              <label class="grid gap-1.5 text-sm font-medium">Bis<Input type="date" class="h-11" value={draft.to} onchange={(e) => (draft = { ...draft, to: e.currentTarget.value })} /></label>
              {#if wrongPeriod}<p class="m-0 text-sm text-destructive" role="alert">„Von“ liegt nach „Bis“.</p>{/if}
            {:else}
              {@const key = kind.keys[0]}
              <fieldset class="m-0 grid max-h-[45dvh] overflow-y-auto border-0 p-0">
                <legend class="sr-only">{kind.name}</legend>
                {#each choices(key) as c (c.id)}
                  <label class="flex min-h-11 cursor-pointer items-center gap-3 text-sm [overflow-wrap:anywhere]">
                    <input type="checkbox" class="size-4 shrink-0 accent-[var(--color-brand)]" checked={chosen(key).includes(c.id)} onchange={(e) => toggle(key, c.id, e.currentTarget.checked)} />{c.name}
                  </label>
                {/each}
              </fieldset>
              {#if !choices(key).length}<p class="m-0 text-sm text-muted-foreground">Hier gibt es noch nichts zur Auswahl.</p>{/if}
            {/if}
            <div class="border-t pt-3 text-sm [overflow-wrap:anywhere]" aria-live="polite" data-testid="dialog-sentence">
              {#if preview}<p class="m-0">{preview.sentence || `Alle ${text.noun}`}</p>{:else}<div class="h-5"></div>{/if}
            </div>
            <Dialog.Footer>
              <Button variant="outline" class="h-11" onclick={() => (open = false)}>Abbrechen</Button>
              <Button type="submit" class="h-11" disabled={wrongPeriod}>{preview === null ? 'Anzeigen' : `${zahl(preview.total)} Treffer anzeigen`}</Button>
            </Dialog.Footer>
          </form>
        {/if}
      </FilterBar>
    {/if}
    <SavedViews {list} noun={text.noun} current={viewFilter} apply={applyView} />
  </div>
  {#if filtered && current}
    <p class="m-0 text-sm text-muted-foreground [overflow-wrap:anywhere]" role="status" data-testid="filter-sentence">
      {zahl(current.total)} von {zahl(current.all)} angezeigt{#if current.sentence}: {current.sentence}{/if}
    </p>
    {#if current.dropped}<p class="m-0 text-sm font-medium">{gone}</p>{/if}
  {/if}
</div>

{#if filtered && failed}
  <Ladefehler text={`Die ${text.noun} konnten nicht geladen werden.`} erneut={() => retries++} />
{:else if filtered && !current}
  <Laden form={placeholder} zeilen={3} />
{:else if filtered && current && !current.total}
  <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground" data-testid="no-hits">
    <p class="m-0 font-medium text-foreground">Keine Treffer.</p>
    {#if cause}<p class="mt-1 mb-0">{cause}</p>{/if}
    <div class="mt-3 flex flex-col items-center gap-2">
      {#each current.ways as way, i (way.kind)}
        <Button variant={i === 0 ? 'default' : 'outline'} class="h-auto min-h-11 whitespace-normal py-2" onclick={() => without(wayKeys(way))}>{wayName(way)} entfernen: {zahl(way.count)} Treffer</Button>
      {/each}
      {#if !current.ways.length || Object.keys(values).length > 1}
        <Button variant={current.ways.length ? 'link' : 'default'} class="min-h-11" onclick={() => go({})}>{values.search ? 'Suche und Filter zurücksetzen' : 'Alle Filter zurücksetzen'}</Button>
      {/if}
    </div>
  </div>
{:else}
  {@render children(keep)}
{/if}
