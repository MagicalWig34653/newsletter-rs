<script lang="ts">
  // One card per domain with the DNS entries to copy and their state (card 3E4351D2). The page adds them; the
  // table turns into one block per entry where the card is narrow.
  import { onMount } from 'svelte';
  import { Check, CircleHelp, Copy, LoaderCircle, Plus, RefreshCw, TriangleAlert, X } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, zeit } from './api.svelte';
  import ConfirmDialog from './ConfirmDialog.svelte';
  import { cardState, PURPOSES, STATE_WORD, type Domain, type EntryState, type Purpose } from './domains';
  import Feld from './Feld.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';

  let { adding = $bindable(false) }: { adding?: boolean } = $props();

  let domains = $state<Domain[] | null>(null);
  let loadError = $state<string | null>(null);
  let checking = $state<string[]>([]);
  let failures = $state<Record<string, string>>({});
  let copied = $state('');
  let removing = $state<Domain | null>(null);
  let asking = $state(false);

  let name = $state('');
  let chosen = $state<Record<Purpose, boolean>>({ sender: false, links: false, website: false });
  let nameError = $state<string | null>(null);
  let purposeError = $state<string | null>(null);
  let saving = $state(false);

  async function load() {
    loadError = null;
    const r = await anfrage<{ domains: Domain[] }>('GET', 'domains');
    if (r.status !== 200) {
      loadError = r.fehler;
      return;
    }
    domains = r.daten.domains;
    // A domain that appeared by being used has no entries yet: ask for them right away, one after the other.
    for (const d of r.daten.domains.filter((d) => !d.checked_at || d.stale)) await check(d.name);
  }
  onMount(load);

  function replace(d: Domain) {
    domains = domains?.some((x) => x.name === d.name) ? domains.map((x) => (x.name === d.name ? d : x)) : [...(domains ?? []), d];
  }

  async function check(domain: string) {
    checking = [...checking, domain];
    delete failures[domain];
    const r = await anfrage<{ domain: Domain }>('POST', 'domains/check', { domain });
    checking = checking.filter((n) => n !== domain);
    if (r.abgebrochen) return;
    if (r.status === 200) replace(r.daten.domain);
    else failures[domain] = r.fehler ?? 'Die Prüfung hat nicht geklappt.';
  }

  $effect(() => {
    if (adding) return;
    name = '';
    chosen = { sender: false, links: false, website: false };
    nameError = purposeError = null;
  });

  async function add(event: SubmitEvent) {
    event.preventDefault();
    saving = true;
    nameError = purposeError = null;
    const purposes = PURPOSES.map((p) => p.id).filter((p) => chosen[p]);
    const r = await anfrage<{ domain: Domain; feld?: string }>('POST', 'domains', { domain: name, purposes });
    saving = false;
    if (r.status !== 200) {
      if (r.daten?.feld === 'purposes') purposeError = r.fehler ?? '';
      else nameError = r.fehler ?? '';
      return;
    }
    replace(r.daten.domain);
    adding = false;
    queueMicrotask(() => document.getElementById(`domain-${r.daten.domain.name}`)?.scrollIntoView({ block: 'start' }));
  }

  async function remove(d: Domain) {
    const r = await anfrage('POST', 'domains/remove', { domain: d.name });
    if (r.status !== 200) {
      failures[d.name] = r.fehler ?? '';
      return;
    }
    domains = (domains ?? []).filter((x) => x.name !== d.name);
  }

  async function copy(key: string, text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = key;
    } catch {
      copied = '';
    }
  }

  const TONE = { ok: 'border-border bg-muted text-ok-mark', bad: 'border-warn/50 bg-warn-soft text-warn', open: 'border-border bg-muted text-muted-foreground' };
  const toneOf = (s: EntryState) => (s === 'found' || s === 'not_needed' ? 'ok' : s === 'missing' || s === 'wrong' || s === 'warning' ? 'bad' : 'open');

  /** Placeholder while loading: only the length counts. */
  const EXAMPLE: Domain = {
    name: 'beispielpraxis.example.test',
    purposes: ['sender'],
    uses: ['Absender news@beispielpraxis.example.test'],
    removable: false,
    state: 'ok',
    problems: 0,
    stale: false,
    checked_at: null,
    succeeded_at: null,
    entries: ['spf', 'dmarc'].map((id) => ({ id, title: 'SPF: wer für die Domain senden darf', type: 'TXT', host: 'beispielpraxis.example.test', value: 'v=spf1 include:mail.example.test ~all', hint: null, message: '', found: [], optional: false, state: 'found' as const, last_state: null, last_at: null })),
  };
</script>

{#snippet badge(tone: 'ok' | 'bad' | 'open', word: string)}
  <span class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[13px] {TONE[tone]}">
    {#if tone === 'ok'}<Check size={14} aria-hidden="true" />{:else if tone === 'bad'}<TriangleAlert size={14} aria-hidden="true" />{:else}<CircleHelp size={14} aria-hidden="true" />{/if}
    <span class="text-foreground">{word}</span>
  </span>
{/snippet}

{#snippet copyable(key: string, label: string, text: string)}
  <!-- A long key is cut off after four lines; the button copies all of it. -->
  <span class="flex min-w-0 items-start gap-1.5">
    <code class="min-w-0 flex-1 rounded bg-muted px-1.5 py-1 text-[13px] break-all" title={text}><span class="line-clamp-4">{text}</span></code>
    <span class="relative shrink-0">
      <Button variant="outline" size="sm" class="size-8 p-0 max-lg:size-11" onclick={() => copy(key, text)} aria-label="{label} kopieren" title="Kopieren">
        {#if copied === key}<Check size={15} aria-hidden="true" />{:else}<Copy size={15} aria-hidden="true" />{/if}
      </Button>
      <span role="status" class="pointer-events-none absolute top-full right-0 text-xs whitespace-nowrap text-muted-foreground">{copied === key ? 'Kopiert' : ''}</span>
    </span>
  </span>
{/snippet}

{#snippet card(d: Domain)}
  {@const state = cardState(d)}
  {@const running = checking.includes(d.name)}
  <section class="@container grid gap-3 rounded-xl border bg-card p-4" aria-labelledby="domain-{d.name}" data-testid="domain-card" data-domain={d.name} data-state={d.state}>
    <div class="flex flex-wrap items-start justify-between gap-x-3 gap-y-2">
      <div class="min-w-0">
        <h2 id="domain-{d.name}" class="m-0 text-[17px] font-semibold wrap-anywhere">{d.name}</h2>
        <p class="m-0 mt-1 flex flex-wrap gap-1.5 text-[13px]">
          {#each d.uses as use (use)}<span class="rounded-full border px-2.5 py-0.5 wrap-anywhere">{use}</span>{:else}<span class="text-muted-foreground">Wird noch nicht genutzt.</span>{/each}
        </p>
      </div>
      <div class="flex flex-wrap items-center gap-2 max-sm:w-full">
        <span role="status">{@render badge(state.tone, state.word)}</span>
        <Button variant="outline" class="min-h-9 max-lg:min-h-11" disabled={running} onclick={() => check(d.name)}>
          {#if running}<LoaderCircle size={16} class="animate-spin motion-reduce:animate-none" aria-hidden="true" />Prüfung läuft …{:else}<RefreshCw size={16} aria-hidden="true" />Jetzt prüfen{/if}
        </Button>
        <Button variant="outline" class="min-h-9 max-lg:min-h-11" disabled={!d.removable} aria-describedby={d.removable ? undefined : `domain-${d.name}-locked`} onclick={() => { removing = d; asking = true; }}>Entfernen</Button>
      </div>
    </div>

    {#if failures[d.name]}<Meldung>{failures[d.name]}</Meldung>{/if}
    {#if d.state === 'unchecked' && d.checked_at && !d.stale && !running}
      <Meldung art="warnung">
        Die Prüfung hat nicht geklappt: Der Namensdienst hat nicht geantwortet. Das heißt nicht, dass Einträge fehlen.
        {d.succeeded_at ? `Letzte vollständige Prüfung: ${zeit(d.succeeded_at)}.` : 'Bisher gibt es keine vollständige Prüfung.'}
      </Meldung>
    {:else if d.state !== 'ok' && d.entries.length}
      <p class="m-0 text-sm text-muted-foreground">
        Diese Einträge legen Sie beim Anbieter Ihrer Domain an (meist unter „DNS“). Danach prüft das System sie selbst, jeden Tag und auf Knopfdruck.
      </p>
    {/if}

    {#if d.entries.length}
      <div role="table" aria-label="DNS-Einträge von {d.name}" class="text-sm">
        <div role="row" class="hidden gap-3 border-b pb-1.5 text-[13px] text-muted-foreground @2xl:grid @2xl:grid-cols-[3.5rem_minmax(0,1.3fr)_minmax(0,1.3fr)_8rem]">
          <span role="columnheader">Art</span><span role="columnheader">Name</span><span role="columnheader">Wert</span><span role="columnheader">Stand</span>
        </div>
        {#each d.entries as e (e.id)}
          <div role="row" data-testid="domain-entry-{e.id}" data-state={e.state} class="grid gap-2 border-b py-3 last:border-b-0 @max-2xl:rounded-lg @max-2xl:border @max-2xl:p-3 @max-2xl:not-first:mt-2 @max-2xl:last:border-b @2xl:grid-cols-[3.5rem_minmax(0,1.3fr)_minmax(0,1.3fr)_8rem] @2xl:items-start @2xl:gap-3">
            <span role="cell" class="flex items-center justify-between gap-2 pt-1 font-semibold">
              <span>{e.type}</span>
              <span class="@2xl:hidden">{@render badge(toneOf(e.state), STATE_WORD[e.state])}</span>
            </span>
            <span role="cell" class="grid min-w-0 gap-1">
              <span class="text-[13px] text-muted-foreground @2xl:hidden">Name</span>
              <!-- Without the provider's selector there is no name to copy yet. -->
              {#if e.host.startsWith('<')}<span class="pt-1 text-muted-foreground">nennt Ihr Anbieter</span>
              {:else}{@render copyable(`${d.name}-${e.id}-host`, `Name (${e.title})`, e.host)}{/if}
            </span>
            <span role="cell" class="grid min-w-0 gap-1">
              <span class="text-[13px] text-muted-foreground @2xl:hidden">Wert</span>
              {#if e.value}{@render copyable(`${d.name}-${e.id}-value`, `Wert (${e.title})`, e.value)}
              {:else}<span class="pt-1 text-muted-foreground">nennt Ihr Anbieter</span>{/if}
            </span>
            <span role="cell" class="hidden gap-1 pt-0.5 @2xl:grid">
              <span>{@render badge(toneOf(e.state), STATE_WORD[e.state])}</span>
              {#if e.optional}<span class="text-xs text-muted-foreground">freiwillig</span>{/if}
              {#if e.state === 'unchecked' && e.last_state}<span class="text-xs text-muted-foreground">zuletzt {STATE_WORD[e.last_state]}{e.last_at ? `, ${zeit(e.last_at)}` : ''}</span>{/if}
            </span>
            {#if (e.state !== 'found' && e.state !== 'unchecked' && e.state !== 'not_needed') || (e.state === 'unchecked' && e.last_state) || e.optional}
              <span role="cell" class="grid gap-1 text-[13px] text-muted-foreground @2xl:col-start-2 @2xl:col-end-5" class:@2xl:hidden={e.state === 'found' || e.state === 'unchecked'}>
                {#if e.optional}<span class="@2xl:hidden">Freiwillig.</span>{/if}
                {#if e.state === 'unchecked' && e.last_state}<span class="@2xl:hidden">Zuletzt {STATE_WORD[e.last_state]}{e.last_at ? `, ${zeit(e.last_at)}` : ''}.</span>{/if}
                {#if e.state !== 'found' && e.state !== 'unchecked' && e.state !== 'not_needed'}
                  <span class="text-foreground">{e.message}</span>
                  {#each e.found.filter((f) => f !== e.value) as found (found)}<span class="break-all">Jetzt bei der Domain: <code>{found}</code></span>{/each}
                  {#if e.hint}<span>{e.hint}</span>{/if}
                {/if}
              </span>
            {/if}
          </div>
        {/each}
      </div>
    {:else if running}
      <Laden karten={0} rows={2} />
    {/if}

    {#if !d.removable}
      <p id="domain-{d.name}-locked" class="m-0 text-[13px] wrap-anywhere text-muted-foreground">Entfernen geht erst, wenn nichts mehr diese Domain nutzt: {d.uses.join(', ')}.</p>
    {/if}
  </section>
{/snippet}

{#if loadError}
  <Ladefehler text={loadError} erneut={load} />
{:else if !domains}
  <Laden form="formular">{@render card(EXAMPLE)}</Laden>
{:else if domains.length === 0}
  <section class="grid justify-items-start gap-2 rounded-xl border border-dashed p-5" data-testid="domains-empty">
    <p class="m-0 font-medium">Noch keine Domain.</p>
    <p class="m-0 text-sm text-muted-foreground">Ohne eigene Domain laufen Mails und Links über die Adresse des Systems.</p>
    <Button variant="outline" class="min-h-10" onclick={() => (adding = true)}><Plus size={16} aria-hidden="true" />Domain hinzufügen</Button>
  </section>
{:else}
  <div class="grid gap-4">
    {#each domains as d (d.name)}{@render card(d)}{/each}
  </div>
{/if}

<Dialog.Root bind:open={adding}>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg">
    <form onsubmit={add} novalidate class="grid gap-4">
      <Dialog.Header>
        <Dialog.Title>Domain hinzufügen</Dialog.Title>
        <Dialog.Description>Danach zeigt die Seite die DNS-Einträge, die Sie beim Anbieter Ihrer Domain anlegen.</Dialog.Description>
      </Dialog.Header>
      <Feld id="domain-name" titel="Domain" fehler={nameError}>
        <Input id="domain-name" class="h-11" autocomplete="off" autocapitalize="off" spellcheck="false" inputmode="url" placeholder="ihre-praxis.de" bind:value={name} oninput={() => (nameError = null)} aria-invalid={nameError ? 'true' : undefined} aria-describedby={nameError ? 'domain-name-fehler' : undefined} />
      </Feld>
      <fieldset class="m-0 grid gap-1 border-0 p-0" aria-describedby={purposeError ? 'purpose-error' : undefined}>
        <legend class="mb-1 p-0 text-sm font-medium">Wofür?</legend>
        {#each PURPOSES as p (p.id)}
          <label class="flex min-h-11 cursor-pointer items-center gap-3 text-sm">
            <Checkbox bind:checked={chosen[p.id]} onCheckedChange={() => (purposeError = null)} />
            <span><span class="block font-medium">{p.title}</span><span class="block text-muted-foreground">{p.text}</span></span>
          </label>
        {/each}
        {#if purposeError}<p id="purpose-error" class="m-0 text-sm text-destructive" role="alert">{purposeError}</p>{/if}
      </fieldset>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (adding = false)}>Abbrechen</Button>
        <Button type="submit" disabled={saving || !name.trim()}>{saving ? 'Wird geprüft …' : 'DNS-Einträge zeigen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<ConfirmDialog bind:open={asking} title="Domain entfernen?" action="Entfernen" highlight={removing?.name}
  text="{removing?.name} verschwindet nur aus dieser Liste. Beim Anbieter der Domain ändert sich nichts."
  onconfirm={() => { if (removing) void remove(removing); }} />
