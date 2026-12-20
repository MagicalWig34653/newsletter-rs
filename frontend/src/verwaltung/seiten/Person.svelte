<script lang="ts">
  // One person with all their customers (only for who manages all customers): groups (apply at once), assign to
  // another customer, remove, add. Removing the last customer blocks the access, after asking.
  import { onMount } from 'svelte';
  import { ArrowLeft, Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, href, sitzungLaden, zeit } from '../api.svelte';
  import Assign from '../Assign.svelte';
  import Hinweisseite from './Hinweisseite.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  let { id }: { id: string } = $props();

  type Access = { id: number; name: string; member: boolean; groups: string[]; selected: string[] };
  type Person = { id: number; email: string; name: string; blocked: boolean; set_up: boolean; manages_all: boolean; block: { reason: string; by: string | null; at: string } | null };

  let person = $state<Person | null>(null);
  let customers = $state<Access[]>([]);
  let loadError = $state<string | null>(null);
  let missing = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let busy = $state(false);

  let adding = $state(false);
  let addTo = $state(0);
  let addGroups = $state<string[]>([]);
  let removing = $state<Access | null>(null);

  const member = $derived(customers.filter((k) => k.member));
  const others = $derived(customers.filter((k) => !k.member));
  const own = $derived(person?.id === app.sitzung?.benutzer.id);
  const addCustomer = $derived(others.find((k) => k.id === addTo));

  async function load() {
    loadError = null;
    const r = await anfrage<{ person: Person; customers: Access[] }>('GET', `people/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      person = r.daten.person;
      customers = r.daten.customers;
      app.detail = person.name;
    } else {
      missing = r.status === 404;
      loadError = r.fehler;
    }
  }
  onMount(() => {
    if (app.sitzung?.superadmin) void load();
  });

  async function send(body: Record<string, unknown>, ok: (mail: boolean) => string) {
    busy = true;
    message = null;
    const r = await anfrage<{ mail?: boolean }>('POST', `people/${encodeURIComponent(id)}/customers`, body);
    busy = false;
    // Cancelled: the boxes must show the saved state again.
    if (r.abgebrochen) return void load();
    adding = false;
    removing = null;
    const text = r.status === 200 ? ok(r.daten.mail ?? false) : (r.fehler ?? '');
    message = text ? { art: r.status === 200 ? 'ok' : 'fehler', text } : null;
    // One's own customers also show in the switcher.
    await Promise.all([load(), own ? sitzungLaden() : null]);
  }

  const mailSentence = (mail: boolean) => (mail ? ' Eine E-Mail sagt Bescheid.' : ' Es ging keine E-Mail raus.');

  function setGroup(k: Access, group: string, on: boolean) {
    const groups = on ? [...k.selected, group] : k.selected.filter((g) => g !== group);
    void send({ action: 'groups', customer: k.id, groups }, () => `Gruppen bei ${k.name} gespeichert.`);
  }

  function openAdd() {
    addTo = 0;
    addGroups = [];
    adding = true;
  }

  function add(e: SubmitEvent) {
    e.preventDefault();
    if (!addCustomer || !person) return;
    const text = `${person.name} gehört jetzt zu ${addCustomer.name}.`;
    void send({ action: 'add', customer: addCustomer.id, groups: addGroups }, (mail) => text + mailSentence(mail));
  }

  function remove(k: Access) {
    if (!person) return;
    const name = person.name;
    const last = member.length === 1;
    // When this blocks the access, the notice on the page says so.
    void send({ action: 'remove', customer: k.id, block: last }, () => (last && !person?.manages_all ? '' : `${name} gehört nicht mehr zu ${k.name}.`));
  }
</script>

{#snippet boxes(groups: string[], selected: string[], set: (group: string, on: boolean) => void)}
  <div class="flex flex-wrap gap-x-5">
    {#each groups as g (g)}
      <label class="flex min-h-9 items-center gap-2.5 text-sm">
        <input type="checkbox" class="size-4 accent-[var(--color-brand)]" disabled={busy} checked={selected.includes(g)} onchange={(e) => set(g, e.currentTarget.checked)} />{g}
      </label>
    {/each}
  </div>
{/snippet}

{#if !app.sitzung?.superadmin}
  <Hinweisseite titel="Nicht freigegeben" text="Diese Seite ist nur für die Verwaltung aller Kunden." />
{:else}
  <a class="mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/personen')}><ArrowLeft size={16} aria-hidden="true" />Alle Personen</a>

  {#if loadError}
    <Ladefehler text={missing ? 'Diese Person gibt es nicht.' : loadError} erneut={load} endgueltig={missing} />
  {:else if !person}
    <h1 class="mb-6">Person</h1>
    <Laden form="liste" />
  {:else}
    <div class="mb-6 min-w-0">
      <h1 class="break-words">{person.name}</h1>
      <p class="m-0 break-all text-muted-foreground">{person.email}</p>
      <div class="mt-2 flex flex-wrap gap-2 empty:mt-0">
        {#if own}<span class="rounded-full bg-brand-soft px-2 text-xs font-medium text-brand">Du</span>{/if}
        {#if person.blocked}<span class="rounded-full border border-destructive/40 px-2 text-xs font-medium text-destructive">gesperrt</span>{/if}
        {#if !person.set_up && !person.blocked}<span class="rounded-full border border-warn/40 bg-warn-soft px-2 text-xs font-medium text-warn">Einladung offen</span>{/if}
        {#if person.manages_all && !person.blocked}<span class="rounded-full border px-2 text-xs font-medium text-muted-foreground">verwaltet alle Kunden</span>{/if}
      </div>
    </div>

    {#if message}<div class="mb-4"><Meldung art={message.art}>{message.text}</Meldung></div>{/if}

    {#if person.blocked}
      <Meldung art="warnung">
        <p class="m-0">Der Zugang ist gesperrt: {person.name} kann sich nicht anmelden. Zuordnung und Gruppen bleiben gespeichert.</p>
        {#if person.block}
          <p class="m-0 mt-1 [overflow-wrap:anywhere]">Grund: {person.block.reason} ({person.block.by ? `${person.block.by}, ` : ''}{zeit(person.block.at)})</p>
        {/if}
        <Button class="mt-2 text-foreground" variant="outline" size="sm" disabled={busy} onclick={() => send({ action: 'unlock' }, () => `${person!.name} ist entsperrt.`)}>Entsperren</Button>
      </Meldung>
      <h2 class="mt-6 text-base">Gespeicherte Zuordnung</h2>
      <ul class="m-0 grid list-none gap-1 p-0 text-sm">
        {#each member as k (k.id)}<li class="[overflow-wrap:anywhere]">{k.name}: {k.selected.join(', ') || 'keine Gruppe'}</li>{/each}
      </ul>
    {:else}
      {#if person.manages_all}
        <p class="mb-4 text-sm text-muted-foreground">Darf bei jedem Kunden alles, auch ohne Zugang oder Gruppe dort.</p>
      {/if}

      <h2 class="text-base">Kunden</h2>
      {#if !member.length}
        <p class="text-sm text-muted-foreground">Diese Person gehört zu keinem Kunden.</p>
      {/if}
      <ul class="m-0 grid list-none items-start gap-3 p-0 lg:grid-cols-2">
        {#each member as k (k.id)}
          <li class="flex min-w-0 flex-col gap-3 rounded-xl border p-4" aria-label={k.name}>
            <h3 class="m-0 text-sm font-semibold break-words">{k.name}</h3>
            <fieldset class="m-0 border-0 p-0">
              <legend class="mb-1 text-xs text-muted-foreground">Gruppen bei {k.name} – Änderungen gelten sofort</legend>
              {@render boxes(k.groups, k.selected, (g, on) => setGroup(k, g, on))}
              {#if !k.selected.length && !person.manages_all}
                <p class="m-0 text-xs text-muted-foreground">Keine Gruppe – darf hier nichts.</p>
              {/if}
            </fieldset>
            <div class="flex flex-wrap items-start gap-2">
              {#if others.length && !person.manages_all}
                <Assign type="person" ids={[person.id]} source={k.id} what={`${person.name} (bisher „${k.name}“)`} ariaLabel="Von {k.name} einem anderen Kunden zuweisen" ondone={() => Promise.all([load(), own ? sitzungLaden() : null])} />
              {/if}
              {#if member.length > 1 || person.manages_all || !own}
                <Button variant="destructive" size="sm" class="min-h-9" disabled={busy} onclick={() => (removing = k)} aria-label="Bei {k.name} entfernen">Entfernen</Button>
              {/if}
            </div>
            {#if member.length === 1 && own && !person.manages_all}
              <p class="m-0 text-xs text-muted-foreground">Entfernen nicht möglich: Es ist Ihr letzter Kunde.</p>
            {/if}
          </li>
        {/each}
      </ul>
      {#if others.length}
        <Button class="mt-4" variant="outline" disabled={busy} onclick={openAdd}><Plus size={16} aria-hidden="true" />Kunde hinzufügen</Button>
      {/if}
    {/if}
  {/if}
{/if}

<Dialog.Root bind:open={adding}>
  <Dialog.Content class="max-h-[90dvh] overflow-y-auto sm:max-w-md">
    {#if person}
      <form class="grid min-w-0 gap-4" onsubmit={add}>
        <Dialog.Header>
          <Dialog.Title>Kunde hinzufügen</Dialog.Title>
          <Dialog.Description>{person.name} bekommt zusätzlich Zugang bei diesem Kunden.</Dialog.Description>
        </Dialog.Header>
        <label class="grid gap-1.5 text-sm font-medium">
          Kunde
          <select class="feld-auswahl h-10 min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm font-normal dark:bg-input/30" value={addTo} onchange={(e) => { addTo = Number(e.currentTarget.value); addGroups = []; }}>
            <option value={0}>Bitte wählen</option>
            {#each others as k (k.id)}<option value={k.id}>{k.name}</option>{/each}
          </select>
        </label>
        {#if addCustomer}
          <fieldset class="m-0 border-0 p-0">
            <legend class="mb-1 text-sm font-medium">Gruppen bei {addCustomer.name}</legend>
            {@render boxes(addCustomer.groups, addGroups, (g, on) => (addGroups = on ? [...addGroups, g] : addGroups.filter((x) => x !== g)))}
            {#if !addGroups.length && !person.manages_all}
              <p class="m-0 text-xs text-muted-foreground">Ohne Gruppe darf die Person dort nichts.</p>
            {/if}
          </fieldset>
        {/if}
        <Dialog.Footer>
          <Button type="button" variant="outline" onclick={() => (adding = false)}>Abbrechen</Button>
          <Button type="submit" disabled={busy || !addCustomer}>Hinzufügen</Button>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={removing !== null} onOpenChange={(o) => { if (!o) removing = null; }}>
  <Dialog.Content class="sm:max-w-md">
    {#if removing && person}
      {@const blocks = member.length === 1 && !person.manages_all}
      <Dialog.Header>
        <Dialog.Title>{blocks ? `Zugang von ${person.name} sperren?` : `Bei ${removing.name} entfernen?`}</Dialog.Title>
        <Dialog.Description>
          {blocks
            ? `${removing.name} ist der letzte Kunde. Ihn zu entfernen sperrt den Zugang: ${person.name} wird sofort abgemeldet und kann sich nicht mehr anmelden, auch nicht über den Assistenten. Entsperren geht jederzeit.`
            : `${person.name} sieht ${removing.name} danach nicht mehr. Die Gruppen dort entfallen.`}
        </Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button variant="outline" onclick={() => (removing = null)}>Abbrechen</Button>
        <Button variant="destructive" disabled={busy} onclick={() => removing && remove(removing)}>{blocks ? 'Zugang sperren' : 'Entfernen'}</Button>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>
