<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, X, Tags, Users, CalendarDays, MapPin, CircleCheck, Mail } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, zahl } from './api.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';

  type Values = Record<string, string>;
  type Option = { id: number; name: string; anzahl?: number; count?: number };
  type Preview = { sentence: string; gesamt: number };
  let {
    values,
    search,
    apply,
    onTags,
  }: { values: Values; search: string; onTags: (ids: string[]) => void; apply: (next: Values) => void } = $props();
  const buckets = [
    ['tags_all', 'Muss alle haben'],
    ['tags_any', 'Muss mindestens einen haben'],
    ['tags_none', 'Darf keinen haben'],
  ];
  const kinds = [
    { name: 'Tags', hint: 'Alle, mindestens einen oder keinen der Tags', icon: Tags, keys: buckets.map((b) => b[0]) },
    { name: 'Gruppe', hint: 'Mitglieder einer Gruppe', icon: Users, keys: ['groups'] },
    { name: 'Herkunft', hint: 'Anmeldeseite, Verwaltung oder Import', icon: MapPin, keys: ['sources'] },
    { name: 'Status', hint: 'Zum Beispiel angemeldet oder unbestätigt', icon: CircleCheck, keys: ['statuses'] },
    { name: 'Zeitraum', hint: 'Datum der Eintragung', icon: CalendarDays, keys: ['signed_up_from', 'signed_up_to'] },
    { name: 'Zustellbarkeit', hint: 'Ob die letzte Zustellung fehlgeschlagen ist', icon: Mail, keys: ['deliverable'] },
  ];
  const options: Record<string, string[][]> = {
    statuses: [
      ['subscribed', 'Angemeldet'],
      ['pending', 'Unbestätigt'],
      ['unsubscribed', 'Abgemeldet'],
      ['cleaned', 'Dauerhaft ausgeschlossen'],
      ['none', 'Kein Newsletter'],
      ['undeliverable', 'Unzustellbar'],
    ],
    sources: [
      ['form', 'Anmeldeseite'],
      ['staff', 'Verwaltung'],
      ['import', 'Import'],
    ],
    deliverable: [
      ['true', 'Zustellbar'],
      ['false', 'Unzustellbar'],
    ],
  };
  let tags = $state<Option[]>([]);
  let groups = $state<Option[]>([]);
  let loadError = $state('');
  let ready = $state(false);
  async function load() {
    loadError = '';
    const [t, g] = await Promise.all([
      anfrage<Option[]>('GET', 'tags'),
      app.sitzung?.all_contacts ? anfrage<Option[]>('GET', 'contact-groups') : { status: 200, daten: [] },
    ]);
    if (t.status !== 200 || g.status !== 200) {
      loadError = t.status !== 200 ? 'Die Tags konnten nicht geladen werden.' : 'Die Gruppen konnten nicht geladen werden.';
      return;
    }
    tags = t.daten;
    onTags(tags.map((tag) => String(tag.id)));
    groups = g.daten;
    ready = true;
  }
  onMount(load);
  let open = $state(false);
  let kind = $state<(typeof kinds)[number] | null>(null);
  let draft = $state<Values>({});
  let terms = $state<Values>({});
  let active = $state('');
  let preview = $state<Preview | null>(null);
  let error = $state('');
  let retry = $state(0);
  function edit(item: typeof kind) {
    kind = item;
    draft = { ...values };
    terms = {};
    active = '';
    open = true;
  }
  function move(key: string, id: string) {
    for (const [other] of buckets) {
      if (other !== key && selected(other).includes(id)) toggle(other, id);
    }
    if (!selected(key).includes(id)) toggle(key, id);
  }
  function selected(key: string) {
    return draft[key]?.split(',').filter(Boolean) ?? [];
  }
  function toggle(key: string, id: string) {
    const current = selected(key);
    const next = current.includes(id) ? current.filter((v) => v !== id) : [...current, id];
    if (next.length) draft[key] = key === 'deliverable' ? id : next.join(',');
    else delete draft[key];
    terms[key] = '';
    active = '';
  }
  function remove(keys: string[]) {
    const next = { ...values };
    for (const key of keys) delete next[key];
    apply(next);
  }
  const clean = $derived(Object.fromEntries(Object.entries(draft).filter(([, v]) => v)));
  const query = $derived(new URLSearchParams({ ...clean, search }).toString());
  $effect(() => {
    if (!open || !kind) return;
    void retry;
    const url = query;
    preview = null;
    error = '';
    if (draft.signed_up_to && draft.signed_up_from > draft.signed_up_to) {
      error = 'Das Enddatum liegt vor dem Anfangsdatum.';
      return;
    }
    let cancelled = false;
    const timer = setTimeout(async () => {
      const result = await anfrage<Preview>('GET', 'empfaenger?' + url);
      if (cancelled) return;
      if (result.status === 200) preview = result.daten;
      else error = result.fehler ?? 'Die Treffer konnten nicht geladen werden.';
    }, 120);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  });
</script>

<Button id="add-filter" variant="outline" class="h-10" onclick={() => edit(null)}><Plus aria-hidden="true" size={16} />Filter</Button>

{#snippet chips(key: string, label: string)}
  {@const matches = tags.filter(
    (t) =>
      !buckets.some(([k]) => selected(k).includes(String(t.id))) && t.name.toLowerCase().includes((terms[key] ?? '').trim().toLowerCase()),
  )}
  <div
    class="grid min-w-0 gap-1.5"
    role="group"
    aria-label={label + ' – Tags'}
    ondragover={(e) => e.preventDefault()}
    ondrop={(e) => {
      e.preventDefault();
      const id = e.dataTransfer?.getData('application/x-tag-id');
      if (id && tags.some((t) => String(t.id) === id)) move(key, id);
    }}
  >
    <label class="font-medium" for={key}>{label}</label>
    <div class="flex flex-wrap items-center gap-1.5 rounded-lg border border-input p-1.5 focus-within:ring-2 focus-within:ring-ring">
      {#each selected(key) as id (id)}
        {@const name = tags.find((t) => String(t.id) === id)?.name ?? 'Gelöschter Tag'}
        <button
          type="button"
          draggable="true"
          ondragstart={(e) => e.dataTransfer?.setData('application/x-tag-id', id)}
          class="flex min-h-8 max-w-full items-center gap-1 rounded-md bg-accent px-2 text-accent-foreground [overflow-wrap:anywhere]"
          aria-label={name + ' entfernen'}
          onclick={() => toggle(key, id)}>{name}<X size={14} class="shrink-0" /></button
        >
      {/each}
      <input
        id={key}
        class="h-8 min-w-24 flex-1 px-1 outline-none"
        autocomplete="off"
        placeholder="Tag suchen"
        bind:value={terms[key]}
        onfocus={() => (active = key)}
        onclick={() => (active = key)}
        oninput={() => (active = key)}
        onkeydown={(e) => {
          if (e.key === 'Enter' && matches.length) {
            e.preventDefault();
            toggle(key, String(matches[0].id));
          }
        }}
      />
    </div>
    {#if active === key}
      <div class="max-h-32 overflow-auto rounded-lg bg-muted/50">
        {#each matches as tag (tag.id)}
          <button
            type="button"
            class="flex min-h-10 w-full items-center justify-between gap-2 px-3 text-left hover:bg-accent [overflow-wrap:anywhere]"
            aria-label={tag.name + ' hinzufügen'}
            onclick={() => toggle(key, String(tag.id))}>{tag.name}<span class="text-muted-foreground">{zahl(tag.anzahl ?? 0)}</span></button
          >
        {:else}
          <p class="m-2 text-muted-foreground">Kein weiterer passender Tag.</p>
        {/each}
      </div>
    {/if}
  </div>
{/snippet}

<Dialog.Root bind:open>
  <Dialog.Content
    class="max-h-[94dvh] overflow-y-auto sm:max-w-lg max-sm:top-auto max-sm:bottom-0 max-sm:max-w-full max-sm:translate-y-0 max-sm:rounded-b-none"
  >
    <Dialog.Header>
      <Dialog.Title>{kind?.name ?? 'Filter hinzufügen'}</Dialog.Title>
      <Dialog.Description
        >{!kind
          ? 'Wonach möchten Sie filtern?'
          : kind.name === 'Tags'
            ? 'Wählen Sie für jedes Fach die passenden Tags. Leere Fächer zählen nicht.'
            : kind.name === 'Zeitraum'
              ? 'Wann wurde die Adresse eingetragen? Beide Tage zählen mit.'
              : 'Wählen Sie die passenden Werte.'}</Dialog.Description
      >
    </Dialog.Header>
    {#if !kind}
      <div class="grid gap-1">
        {#each kinds as item (item.name)}
          {#if (item.name !== 'Gruppe' || groups.length) && (item.name !== 'Herkunft' || app.sitzung?.all_contacts)}
            <Button
              class="h-auto min-h-12 justify-start gap-3 whitespace-normal py-2 text-left"
              aria-label={item.name}
              variant="ghost"
              onclick={() => edit(item)}
              ><item.icon aria-hidden="true" size={18} /><span
                >{item.name}<span class="block text-xs font-normal text-muted-foreground">{item.hint}</span></span
              ></Button
            >
          {/if}
        {/each}
      </div>
    {:else}
      {#if kind.name === 'Tags'}
        {#if !ready && !loadError}<Laden form="formular" />
        {:else if !tags.length}<p>Noch keine Tags vorhanden.</p>
        {:else}
          {#each buckets as [key, label] (key)}{@render chips(key, label)}{/each}
        {/if}
      {:else if kind.name === 'Zeitraum'}
        <div class="grid gap-3 sm:grid-cols-2">
          <label>Von<Input type="date" bind:value={draft.signed_up_from} /></label>
          <label>Bis<Input type="date" bind:value={draft.signed_up_to} /></label>
        </div>
      {:else}
        {@const key = kind.keys[0]}
        {@const choices = key === 'groups' ? groups.map((g) => [String(g.id), g.name + ' (' + g.count + ')']) : options[key]}
        <div class="grid">
          {#each choices as [id, label] (id)}
            <label class="flex min-h-11 cursor-pointer items-center gap-3 [overflow-wrap:anywhere]">
              <input class="size-4 shrink-0" type="checkbox" checked={selected(key).includes(id)} onchange={() => toggle(key, id)} />{label}
            </label>
          {/each}
        </div>
      {/if}
      <div class="border-t pt-3 [overflow-wrap:anywhere]" aria-live="polite">
        {#if error}
          {#if draft.signed_up_to && draft.signed_up_from > draft.signed_up_to}<p role="alert">{error}</p>
          {:else}<Ladefehler message={error} retry={() => retry++} />{/if}
        {:else if preview}<p class="m-0">{preview.sentence || 'Alle Empfänger'}</p>
        {:else}<div class="h-5 rounded bg-muted" aria-label="Treffer werden gezählt"></div>{/if}
      </div>
      <Dialog.Footer>
        <Button variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
        <Button
          disabled={!preview}
          onclick={() => {
            apply(clean);
            open = false;
          }}>{preview ? zahl(preview.gesamt) + ' Treffer anzeigen' : '… Treffer anzeigen'}</Button
        >
      </Dialog.Footer>
    {/if}
    {#if loadError}<Ladefehler message={loadError} retry={load} />{/if}
  </Dialog.Content>
</Dialog.Root>

{#if loadError && !open}<div class="w-full"><Ladefehler message={loadError} retry={load} /></div>{/if}
{#if Object.keys(values).length}
  <div class="flex w-full flex-wrap gap-2">
    {#each kinds as item (item.name)}
      {#if item.keys.some((k) => values[k])}
        {@const count = item.keys.reduce((n, k) => n + (values[k]?.split(',').length ?? 0), 0)}
        <span class="inline-flex items-center rounded-full border bg-muted/50 text-sm">
          <button class="min-h-9 rounded-l-full pl-3 pr-2 font-medium hover:underline" onclick={() => edit(item)}
            >{item.name}{item.name !== 'Zeitraum' ? ' · ' + count : ''}</button
          >
          <button
            class="grid size-9 place-items-center rounded-full hover:bg-accent"
            aria-label={item.name + ' entfernen'}
            onclick={() => remove(item.keys)}><X size={15} /></button
          >
        </span>
      {/if}
    {/each}
  </div>
{/if}
