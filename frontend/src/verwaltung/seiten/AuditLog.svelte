<script lang="ts">
  import { untrack } from 'svelte';
  import { ArrowLeft, Box, CalendarDays, ChevronDown, Download, Shapes, User, Zap } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { API, anfrage, app, BASIS, datum, geheZu, germanDay, href, teilpfad, timeZone, uhrzeit, zahl, zeit } from '../api.svelte';
  import FilterBar, { type FilterKind } from '../FilterBar.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';

  type Entry = {
    id: number; at: string; who: string; name: string; via_assistant: boolean; area: string; text: string;
    object_kind: string; details: string;
    object: { type: string; id: number; label: string | null; deleted: boolean; link: string | null } | null;
  };
  type Log = {
    entries: Entry[]; more: boolean; total: number; object_label: string | null;
    filters: { people: { id: number; name: string }[]; areas: { key: string; label: string }[]; actions: { key: string; label: string }[] };
  };

  const kinds: FilterKind[] = [
    { name: 'Person', hint: 'Wer etwas getan hat', icon: User, keys: ['person'] },
    { name: 'Bereich', hint: 'Zum Beispiel Entwürfe oder Empfänger', icon: Shapes, keys: ['area'] },
    { name: 'Aktion', hint: 'Genau eine Art von Änderung', icon: Zap, keys: ['action'] },
    { name: 'Zeitraum', hint: 'Heute, die letzten Tage oder von – bis', icon: CalendarDays, keys: ['from', 'to'] },
    { name: 'Zu', hint: '', icon: Box, keys: ['object_type', 'object_id'], fixed: true },
  ];

  /** The filters live in the address, so a filtered log can be linked and „Back“ works. */
  const values = $derived(Object.fromEntries(new URLSearchParams(app.suche)) as Record<string, string>);
  const filtered = $derived(kinds.some((k) => k.keys.some((key) => values[key])));
  /** Where „Zurück“ leads (an object page that sent us here); only paths inside the administration. */
  const backPath = $derived(values.back?.startsWith('/') && !values.back.startsWith('//') && values.back_label ? values.back : null);
  /** The table of exactly what is shown: the same filters, no paging, no „Zurück“. */
  const csvLink = $derived.by(() => {
    const q = new URLSearchParams(Object.entries(values).filter(([k]) => kinds.some((x) => x.keys.includes(k))));
    q.set('kunde', String(app.sitzung?.mandant.id));
    return `${API}/audit-log/export?${q}`;
  });

  let log = $state<Log | null>(null);
  let error = $state<string | null>(null);
  let loading = $state(true);
  let loadingMore = $state(false);
  let moreError = $state<string | null>(null);
  let opened = $state<number | null>(null);
  let request = 0;

  async function load(before?: number) {
    const mine = ++request;
    const q = new URLSearchParams(values);
    if (before) q.set('before', String(before));
    else loading = true;
    loadingMore = !!before;
    error = null;
    moreError = null;
    const r = await anfrage<Log>('GET', q.size ? `audit-log?${q}` : 'audit-log');
    if (mine !== request) return;
    loading = loadingMore = false;
    if (r.status === 200) log = before && log ? { ...r.daten, entries: [...log.entries, ...r.daten.entries] } : r.daten;
    else if (before) moreError = r.fehler;
    else error = r.fehler;
  }
  $effect(() => {
    void app.suche;
    untrack(() => {
      // Already leaving: the address belongs to the next page.
      if (teilpfad() !== '/audit-log') return;
      opened = null;
      void load();
    });
  });

  function apply(next: Record<string, string>) {
    const q = new URLSearchParams(next).toString();
    geheZu(`/audit-log${q ? `?${q}` : ''}`);
  }
  function remove(keys: string[]) {
    apply(Object.fromEntries(Object.entries(values).filter(([k]) => !keys.includes(k))));
  }

  /** A day as the server expects it, `back` days before today. */
  function day(back = 0) {
    return germanDay(new Date(), back);
  }
  const presets = [
    { label: 'Heute', back: 0 },
    { label: 'Letzte 7 Tage', back: 6 },
    { label: 'Letzte 30 Tage', back: 29 },
  ];
  const period = $derived.by(() => {
    const { from, to } = values;
    const preset = presets.find((p) => from === day(p.back) && (!to || to === day()));
    if (preset) return preset.back ? preset.label.replace('Letzte', 'letzte') : 'heute';
    if (from && to) return from === to ? datum(`${from}T12:00`) : `${datum(`${from}T12:00`)} bis ${datum(`${to}T12:00`)}`;
    return from ? `ab ${datum(`${from}T12:00`)}` : to ? `bis ${datum(`${to}T12:00`)}` : '';
  });
  const personName = $derived(log?.filters.people.find((p) => String(p.id) === values.person)?.name ?? 'eine Person');
  const areaName = $derived(log?.filters.areas.find((a) => a.key === values.area)?.label ?? 'ohne Einträge');
  const actionName = $derived(log?.filters.actions.find((a) => a.key === values.action)?.label ?? 'ohne Einträge');
  function chip(item: FilterKind) {
    if (item.name === 'Person') return `Person: ${personName}`;
    if (item.name === 'Bereich') return `Bereich: ${areaName}`;
    if (item.name === 'Aktion') return `Aktion: ${actionName}`;
    if (item.name === 'Zeitraum') return `Zeitraum: ${period}`;
    return log?.object_label ?? 'Ein Objekt';
  }
  const nothing = $derived(
    'Keine Einträge' +
      (values.person ? ` von ${personName}` : '') +
      (values.area ? ` im Bereich „${areaName}“` : '') +
      (values.action ? ` mit „${actionName}“` : '') +
      (values.object_id ? ` zu ${log?.object_label ?? 'diesem Objekt'}` : '') +
      (values.from || values.to ? ` im Zeitraum ${period}` : '') +
      '.',
  );

  let open = $state(false);
  let kind = $state<FilterKind | null>(null);
  let draft = $state({ from: '', to: '' });
  function pick(item: FilterKind | null) {
    kind = item;
    draft = { from: values.from ?? '', to: values.to ?? '' };
    open = true;
  }
  function choose(next: Record<string, string>) {
    open = false;
    const rest = { ...values };
    if ('from' in next) {
      delete rest.from;
      delete rest.to;
    }
    apply(Object.fromEntries(Object.entries({ ...rest, ...next }).filter(([, v]) => v)));
  }
  const choices = $derived.by(() => {
    if (!log || !kind) return [];
    if (kind.name === 'Person') return log.filters.people.map((p) => ({ key: 'person', value: String(p.id), label: p.name }));
    if (kind.name === 'Bereich') return log.filters.areas.map((a) => ({ key: 'area', value: a.key, label: a.label }));
    return log.filters.actions.map((a) => ({ key: 'action', value: a.key, label: a.label }));
  });

  function dayName(at: string) {
    const d = new Date(at);
    if (germanDay(d) === germanDay()) return 'Heute';
    if (germanDay(d) === germanDay(new Date(), 1)) return 'Gestern';
    return d.toLocaleDateString('de-DE', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', timeZone });
  }
  const days = $derived.by(() => {
    const out: { name: string; entries: Entry[] }[] = [];
    for (const e of log?.entries ?? []) {
      const name = dayName(e.at);
      if (out.at(-1)?.name === name) out.at(-1)!.entries.push(e);
      else out.push({ name, entries: [e] });
    }
    return out;
  });
  const initials = (name: string) =>
    name
      .split(/[\s@.]+/)
      .filter((w) => /^\p{L}/u.test(w))
      .slice(0, 2)
      .map((w) => w[0].toUpperCase())
      .join('');
</script>

{#if backPath}
  <a class="mb-2 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href(backPath)}><ArrowLeft size={16} aria-hidden="true" />Zurück {values.back_label}</a>
{/if}
<Kopf title="Protokoll" description="Wer wann was getan hat, bei diesem Newsletter. Ohne Adressen von Empfängern.">
  {#snippet actions()}
    <a class="inline-flex min-h-10 items-center pointer-coarse:min-h-11 gap-2 rounded-lg border px-3 text-sm font-medium hover:bg-accent" href={csvLink} download="protokoll.csv"><Download size={16} aria-hidden="true" />Als Tabelle herunterladen</a>
  {/snippet}
</Kopf>

<div class="mb-3 flex flex-wrap items-center gap-2">
  <FilterBar {kinds} {values} {kind} bind:open {pick} {remove} {chip} offered={() => !!log} description={kind?.name === 'Zeitraum' ? 'Beide Tage zählen mit.' : 'Antippen wählt aus.'}>
    {#if kind?.name === 'Zeitraum'}
      <div class="flex flex-wrap gap-2">
        {#each presets as p (p.label)}
          <Button variant="outline" class="min-h-10" onclick={() => choose({ from: day(p.back), to: '' })}>{p.label}</Button>
        {/each}
      </div>
      <form
        class="grid gap-3"
        onsubmit={(e) => {
          e.preventDefault();
          choose(draft);
        }}
      >
        <div class="grid gap-3 sm:grid-cols-2">
          <label>Von<Input type="date" max={draft.to || undefined} bind:value={draft.from} /></label>
          <label>Bis<Input type="date" min={draft.from || undefined} bind:value={draft.to} /></label>
        </div>
        <Dialog.Footer>
          <Button variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
          <Button type="submit" disabled={!draft.from && !draft.to}>Anzeigen</Button>
        </Dialog.Footer>
      </form>
    {:else if kind}
      <div class="grid">
        {#each choices as c (c.value)}
          <Button variant={values[c.key] === c.value ? 'secondary' : 'ghost'} class="h-auto min-h-11 justify-start whitespace-normal text-left [overflow-wrap:anywhere]" aria-pressed={values[c.key] === c.value} onclick={() => choose({ [c.key]: c.value })}
            >{c.label}</Button
          >
        {:else}
          <p class="m-0 text-muted-foreground">Noch nichts zur Auswahl.</p>
        {/each}
      </div>
    {/if}
  </FilterBar>
</div>

<!-- The line keeps its room while the log loads, so the entries do not move down. -->
<p class="mb-3 mt-0 min-h-5 text-sm text-muted-foreground" role="status">
  {#if log && !loading && !error && (log.total > 0 || filtered)}
    {zahl(log.total)} {log.total === 1 ? 'Eintrag' : 'Einträge'}
    {#if filtered}· <button class="text-brand underline-offset-2 hover:underline" onclick={() => apply({})}>Filter zurücksetzen</button>{/if}
  {/if}
</p>

<div class="page-scroll">
  {#if error}
    <Ladefehler text={error} erneut={() => load()} />
  {:else if !log || loading}
    <Laden text="Protokoll wird geladen …">
      <h2 class="m-0 mb-1.5 text-sm font-semibold"><span class="laden-wert">Heute</span></h2>
      <ul class="m-0 flex list-none flex-col divide-y rounded-xl border p-0">
        {#each { length: 6 }, i (i)}
          <li class="flex items-start gap-3 px-3 py-2.5 text-sm sm:px-4">
            <span class="size-8 shrink-0 rounded-full bg-muted"></span>
            <p class="m-0 min-w-0 flex-1 pt-1.5"><span class="laden-wert">Clara Chef: Entwurf angelegt</span></p>
            <span class="size-9 shrink-0"></span>
          </li>
        {/each}
      </ul>
    </Laden>
  {:else if log.entries.length === 0}
    <div class="mb-1.5 h-5" aria-hidden="true"></div>
    <div class="rounded-xl border border-dashed p-6 text-center">
      {#if filtered}
        <p class="m-0 font-medium">{nothing}</p>
        {#if values.from || values.to}
          <Button class="mt-3 min-h-10" variant="outline" onclick={() => remove(['from', 'to'])}>Ganzen Zeitraum zeigen</Button>
        {:else}
          <Button class="mt-3 min-h-10" variant="outline" onclick={() => apply({})}>Alle Einträge zeigen</Button>
        {/if}
      {:else}
        <p class="m-0 font-medium">Noch keine Einträge.</p>
        <p class="m-0 text-sm text-muted-foreground">Sobald jemand bei diesem Newsletter etwas anlegt, ändert oder verschickt, steht es hier.</p>
      {/if}
    </div>
  {:else}
    {#each days as group (group.name)}
      <section class="mb-4" aria-label={group.name}>
        <h2 class="m-0 mb-1.5 text-sm font-semibold text-muted-foreground">{group.name}</h2>
        <ul class="m-0 flex list-none flex-col divide-y rounded-xl border p-0">
          {#each group.entries as e (e.id)}
            <li class="list-row first:rounded-t-xl last:rounded-b-xl">
              <div class="flex items-start gap-3 px-3 py-2.5 text-sm sm:px-4">
                <time class="hidden w-12 shrink-0 pt-1.5 text-xs tabular-nums text-muted-foreground sm:block" datetime={e.at}>{uhrzeit(new Date(e.at))}</time>
                <span class="grid size-8 shrink-0 place-items-center rounded-full bg-muted text-xs font-semibold" aria-hidden="true">{initials(e.name)}</span>
                <p class="m-0 min-w-0 flex-1 pt-1.5 [overflow-wrap:anywhere]">
                  <strong class="font-semibold">{e.name}</strong>{e.via_assistant ? ' über den Assistenten' : ''}: {e.text}
                  {#if e.object}
                    <span class="text-muted-foreground">·</span>
                    {#if e.object.link}
                      <a class="text-brand underline-offset-2 hover:underline" href={href(e.object.link)}>{e.object.label}</a>
                    {:else if e.object.deleted}
                      <span class="text-muted-foreground">{e.object_kind} (gelöscht)</span>
                    {:else}
                      {e.object.type === 'contact' ? 'Empfänger' : e.object.label}
                    {/if}
                  {/if}
                  {#if (!e.object || e.object.deleted || e.object.type === 'contact' || e.area === 'Anmeldungen') && e.details}<span class="block text-muted-foreground">{e.details}</span>{/if}
                  <time class="block text-xs tabular-nums text-muted-foreground sm:hidden" datetime={e.at}>{uhrzeit(new Date(e.at))} Uhr</time>
                </p>
                <button
                  class="grid size-9 shrink-0 pointer-coarse:w-11 place-items-center rounded-md hover:bg-accent"
                  aria-expanded={opened === e.id}
                  aria-label={`Einzelheiten: ${e.text}, ${uhrzeit(new Date(e.at))} Uhr`}
                  onclick={() => (opened = opened === e.id ? null : e.id)}
                  ><ChevronDown size={16} aria-hidden="true" class={opened === e.id ? 'rotate-180' : ''} /></button
                >
              </div>
              {#if opened === e.id}
                <div class="border-t bg-muted/30 px-3 py-3 text-sm sm:pl-28">
                  <dl class="m-0 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 [overflow-wrap:anywhere]">
                    <dt class="text-muted-foreground">Zeitpunkt</dt>
                    <dd class="m-0">{zeit(e.at)}</dd>
                    <dt class="text-muted-foreground">Wer</dt>
                    <dd class="m-0">{e.who}</dd>
                    <dt class="text-muted-foreground">Bereich</dt>
                    <dd class="m-0">{e.area}</dd>
                    {#if e.object}
                      <dt class="text-muted-foreground">{e.object_kind}</dt>
                      <dd class="m-0">{e.object.deleted ? 'Gibt es nicht mehr' : e.object.type === 'contact' ? 'Über den Verweis oben ansehen' : e.object.label}</dd>
                    {/if}
                    {#if e.details}
                      <dt class="text-muted-foreground">Angaben</dt>
                      <dd class="m-0">{e.details}</dd>
                    {/if}
                  </dl>
                  {#if e.object && !values.object_id}
                    <Button class="mt-3 min-h-10" variant="outline" size="sm" onclick={() => choose({ object_type: e.object!.type, object_id: String(e.object!.id) })}
                      >Alle Einträge dazu</Button
                    >
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/each}
    {#if moreError}<Ladefehler text={moreError} erneut={() => load(log!.entries.at(-1)!.id)} />{/if}
    {#if log.more}
      <Button class="min-h-10" variant="outline" disabled={loadingMore} onclick={() => load(log!.entries.at(-1)!.id)}>{loadingMore ? 'Wird geladen …' : 'Mehr laden'}</Button>
    {/if}
  {/if}
</div>
