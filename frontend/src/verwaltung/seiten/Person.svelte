<script lang="ts">
  // The page per person: everything known about them and every change to them, in every state (active, invited,
  // locked, removed). Who manages all customers sees all of them here; a customer's administration its own.
  import { onMount } from 'svelte';
  import { ArrowLeft, Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, datum, href, sitzungLaden, zeit } from '../api.svelte';
  import Assign from '../Assign.svelte';
  import Hinweisseite from './Hinweisseite.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import LinkHandOver from '../LinkHandOver.svelte';
  import Meldung from '../Meldung.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';

  let { id }: { id: string } = $props();

  type Access = { id: number; name: string; member: boolean; roles: string[]; selected: string[]; via_group: string[]; locked: Record<string, string> };
  type GroupAccess = { id: number; name: string; newsletters: string[]; roles: string[]; selected: string[] };
  type Page = {
    person: {
      id: number;
      email: string;
      name: string;
      blocked: boolean;
      removed: boolean;
      set_up: boolean;
      manages_all: boolean;
      statistics_level: 'simple' | 'detailed';
      created_at: string;
      last_login_at: string | null;
      block: { reason: string; by: string | null; at: string } | null;
    };
    customers: Access[];
    groups: GroupAccess[];
    own: boolean;
    account_customer: number;
    created_by: string | null;
    sign_in: { passkeys: { name: string; last_used_at: string | null }[]; password: boolean; second_step: boolean; invitation_until: string | null };
    devices: { sessions: { device: string; last_seen: string }[]; remembered: number; assistants: string[] };
    activity: { at: string; who: string; action: string; text: string; details: string; customer: string | null }[];
    may: { account: string | null; lock: string | null; remove: boolean; manages_all: boolean };
  };
  type Confirm = { title: string; text: string; label: string; danger: boolean; run: () => Promise<void> };

  const superadmin = $derived(!!app.sitzung?.superadmin);
  const allowed = $derived(superadmin || app.darf('benutzer.verwalten'));

  let page = $state<Page | null>(null);
  let loadError = $state<string | null>(null);
  let missing = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let busy = $state(false);

  let editing = $state<'name' | 'email' | null>(null);
  let draft = $state('');
  let confirm = $state<Confirm | null>(null);
  let adding = $state(false);
  let addTo = $state(0);
  let addRoles = $state<string[]>([]);
  let allEntries = $state(false);
  let handOver = $state<{ title: string; name: string; link: string; lost: string } | null>(null);
  const SHOWN = 4;

  const person = $derived(page?.person);
  const member = $derived(page?.customers.filter((k) => k.member) ?? []);
  const others = $derived(page?.customers.filter((k) => !k.member) ?? []);
  const addCustomer = $derived(others.find((k) => k.id === addTo));
  const signedIn = $derived((page?.devices.sessions.length ?? 0) + (page?.devices.remembered ?? 0) + (page?.devices.assistants.length ?? 0));

  /** Entries about roles and membership name their customer. */
  const OF_CUSTOMER = ['benutzer.anlegen', 'benutzer.kunde_hinzu', 'benutzer.kunde_entfernt', 'benutzer.gruppen'];
  /** The customer, if the access was blocked because „Entfernen“ hit the last one. The membership stays then. */
  const lastRemoved = (reason: string) => /^Letzter (?:Kunde|Newsletter) entfernt: (.*)$/.exec(reason)?.[1]; // old-wording: stored by the earlier version
  function entry(a: Page['activity'][number]) {
    const where = OF_CUSTOMER.includes(a.action) && a.customer && !/(Kunde|Newsletter):/.test(a.details) ? `Newsletter: ${a.customer}` : ''; // old-wording: earlier entries
    return { label: a.text, details: [where, a.details].filter(Boolean).join('; ') };
  }

  async function load() {
    loadError = null;
    const r = await anfrage<Page>('GET', `people/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      page = r.daten;
    } else {
      missing = r.status === 404;
      loadError = r.fehler;
    }
  }
  onMount(() => {
    if (allowed) void load();
  });

  /** One change, then the page again; `done` words the success. */
  async function change(path: string, body: unknown, done: (answer: { mail?: boolean }) => string, customer?: number) {
    busy = true;
    message = null;
    const r = await anfrage<{ mail?: boolean }>('POST', path, body, false, false, customer);
    confirm = null;
    // Cancelled: the fields must show the saved state again.
    if (!r.abgebrochen) {
      const ok = r.status === 200;
      if (ok) {
        editing = null;
        adding = false;
      }
      const text = ok ? done(r.daten) : (r.fehler ?? '');
      message = text ? { art: ok ? 'ok' : 'fehler', text } : null;
    }
    // Buttons stay disabled until the page shows the new state. One's own customers also show in the switcher.
    await Promise.all([load(), page?.own ? sitzungLaden() : null]);
    busy = false;
  }

  const people = (tail: string) => `people/${encodeURIComponent(id)}/${tail}`;
  /** Lock, unlock and setup link run at the person's own customer. */
  const account = (tail: string, done: string) => change(`users/${person!.id}/${tail}`, {}, () => done, page!.account_customer);
  const mailSentence = (mail?: boolean) => (mail ? ' Eine E-Mail sagt Bescheid.' : ' Es ging keine E-Mail raus.');

  async function showLink() {
    busy = true;
    message = null;
    const r = await anfrage<{ link: string }>('POST', people('setup-link'), {}, false, false, page!.account_customer);
    if (r.status === 200) handOver = { title: `Link für ${person!.name}`, name: person!.name, link: r.daten.link, lost: 'Verloren? Zeigen Sie hier einfach einen neuen an.' };
    else if (!r.abgebrochen) message = { art: 'fehler', text: r.fehler ?? '' };
    await load();
    busy = false;
  }

  function edit(field: 'name' | 'email') {
    editing = field;
    draft = field === 'name' ? person!.name : person!.email;
    message = null;
  }

  function save(e: SubmitEvent) {
    e.preventDefault();
    const value = draft.trim();
    if (editing === 'name') void change(people('name'), { name: value }, () => `Der Name ist jetzt ${value}.`);
    else void change(people('email'), { email: value }, (a) => `Die Anmelde-Adresse ist geändert.${a.mail ? ' Ein Hinweis ging an die alte Adresse.' : ' Es ging keine E-Mail raus.'}`);
  }

  function setRole(k: Access, role: string, on: boolean) {
    const roles = on ? [...k.selected, role] : k.selected.filter((g) => g !== role);
    const done = () => `Rollen bei ${k.name} gespeichert.`;
    if (superadmin) void change(people('customers'), { action: 'roles', customer: k.id, roles }, done);
    else void change(`users/${person!.id}/roles`, { roles }, done);
  }

  function setGroupRole(g: GroupAccess, role: string, on: boolean) {
    const roles = on ? [...g.selected, role] : g.selected.filter((r) => r !== role);
    void change(people('customers'), { action: 'group_roles', group: g.id, roles }, () => `Rollen für die Gruppe ${g.name} gespeichert.`);
  }

  function askRemove(k: Access) {
    const name = person!.name;
    if (!superadmin) {
      // A customer's administration only knows its own customer; whether it was the last one, the server decides.
      confirm = {
        title: `${name} bei ${k.name} entfernen?`,
        text: `${name} gehört dann nicht mehr zu ${k.name} und kann dort nichts mehr ansehen oder ändern. Hat die Person keinen anderen Newsletter, steht sie als „entfernt“ in der Liste und kann sich nicht mehr anmelden; „Entsperren“ gibt den Zugang zurück.`,
        label: 'Entfernen',
        danger: true,
        run: async () => {
          await change(`users/${person!.id}/remove`, {}, () => `${name} hat keinen Zugang mehr zu ${k.name}.`);
          // Last customer: the membership stays, only the access is gone. The box above says that.
          if (!missing && person?.removed && message?.art === 'ok') message = null;
        },
      };
      return;
    }
    const blocks = member.length === 1 && !person!.manages_all;
    confirm = {
      title: blocks ? `Zugang von ${name} sperren?` : `Bei ${k.name} entfernen?`,
      text: blocks
        ? `${k.name} ist der letzte Newsletter. Ihn zu entfernen sperrt den Zugang: ${name} wird sofort abgemeldet und kann sich nicht mehr anmelden, auch nicht über den Assistenten. Entsperren geht jederzeit.`
        : `${name} sieht ${k.name} danach nicht mehr. Die Rollen dort entfallen.`,
      label: blocks ? 'Zugang sperren' : 'Entfernen',
      danger: true,
      // When this blocks the access, the state on the page says so.
      run: () => change(people('customers'), { action: 'remove', customer: k.id, block: blocks }, () => (blocks ? '' : `${name} gehört nicht mehr zu ${k.name}.`)),
    };
  }

  function askLock() {
    const name = person!.name;
    confirm = {
      title: `${name} sperren?`,
      text: 'Die Person wird sofort abgemeldet und kann sich nicht mehr anmelden, auch nicht über den Assistenten. Zuordnung und Rollen bleiben gespeichert. Entsperren geht jederzeit.',
      label: 'Sperren',
      danger: true,
      run: () => account('block', `${name} ist gesperrt und sofort abgemeldet.`),
    };
  }

  function askSignOut() {
    const name = person!.name;
    confirm = {
      title: `${name} von allen Geräten abmelden?`,
      text: 'Alle Browser, gemerkten Geräte und verbundenen Assistenten werden getrennt. Beim nächsten Mal meldet sich die Person neu an.',
      label: 'Von allen Geräten abmelden',
      danger: true,
      run: () => change(people('sign-out'), {}, () => `${name} ist auf allen Geräten abgemeldet.`),
    };
  }

  function askManagesAll(on: boolean) {
    const name = person!.name;
    confirm = {
      title: on ? `${name} alle Newsletter verwalten lassen?` : `${name} das Recht für alle Newsletter entziehen?`,
      text: on
        ? 'Die Person darf dann bei jedem Newsletter alles: Empfänger, Versände, Personen und Einstellungen.'
        : 'Die Person behält nur ihre Newsletter und Rollen.',
      label: on ? 'Recht erteilen' : 'Recht entziehen',
      danger: !on,
      run: () => change(people('manages-all'), { on }, () => (on ? `${name} verwaltet jetzt alle Newsletter.` : `${name} verwaltet nicht mehr alle Newsletter.`)),
    };
  }

  function openAdd() {
    addTo = 0;
    addRoles = [];
    adding = true;
  }

  function add(e: SubmitEvent) {
    e.preventDefault();
    if (!addCustomer || !person) return;
    const text = `${person.name} gehört jetzt zu ${addCustomer.name}.`;
    void change(people('customers'), { action: 'add', customer: addCustomer.id, roles: addRoles }, (a) => text + mailSentence(a.mail));
  }
</script>

{#snippet boxes(roles: string[], selected: string[], locked: Record<string, string>, set: (role: string, on: boolean) => void)}
  <div class="flex flex-wrap gap-x-4">
    {#each roles as g (g)}
      <label class="flex min-h-8 items-center gap-2 text-sm {locked[g] ? 'text-muted-foreground' : ''}">
        <input type="checkbox" class="size-4 accent-[var(--color-brand)]" disabled={busy || !!locked[g]} checked={selected.includes(g)} onchange={(e) => set(g, e.currentTarget.checked)} />{g}
      </label>
    {/each}
  </div>
  {#each [...new Set(Object.values(locked))] as reason (reason)}
    <p class="m-0 text-xs text-muted-foreground">{Object.keys(locked).filter((g) => locked[g] === reason).join(', ')}: {reason}</p>
  {/each}
{/snippet}

{#snippet value(label: string, field: 'name' | 'email', text: string)}
  <div>
    <dt class="flex items-center justify-between gap-2 text-xs text-muted-foreground">
      {label}
      {#if editing !== field && !page!.may.account}
        <button type="button" class="cursor-pointer rounded-sm px-1 text-sm font-medium text-brand hover:underline" onclick={() => edit(field)} aria-label="{label} ändern">Ändern</button>
      {/if}
    </dt>
    <dd class="m-0">
      {#if editing === field}
        <form class="grid gap-2" onsubmit={save}>
          <Input aria-label={label} type={field === 'email' ? 'email' : 'text'} bind:value={draft} autocomplete="off" />
          {#if field === 'email'}
            <p class="m-0 text-xs text-muted-foreground">Gilt sofort. Offene Einrichtungslinks an die alte Adresse verfallen; wer schon angemeldet war, bekommt dort einen Hinweis.</p>
          {/if}
          <div class="flex gap-2">
            <Button type="submit" size="sm" disabled={busy || !draft.trim()}>Speichern</Button>
            <Button type="button" size="sm" variant="outline" onclick={() => (editing = null)}>Abbrechen</Button>
          </div>
        </form>
      {:else}
        <span class="break-words [overflow-wrap:anywhere]">{text}</span>
      {/if}
    </dd>
  </div>
{/snippet}

<!-- The four areas of the page with sample values. -->
{#snippet loading()}
  <div class="grid items-start gap-3 lg:grid-cols-3 xl:grid-cols-[1fr_1fr_1fr_1fr]">
    {#each [['Profil', ['Name', 'E-Mail-Adresse', 'Angelegt', 'Letzte Anmeldung']], ['Anmeldung und Geräte', ['Anmeldung', 'Angemeldet']]] as const as [title, labels] (title)}
      <section class="min-w-0 rounded-xl border p-4">
        <h2 class="m-0 mb-2 text-base">{title}</h2>
        <dl class="m-0 grid gap-2 text-sm">
          {#each labels as label (label)}
            <div>
              <dt class="text-xs text-muted-foreground">{label === 'E-Mail-Adresse' ? 'Anmelde-Adresse' : label}</dt>
              <dd class="m-0"><span class="laden-wert">beispiel@example.test</span></dd>
            </div>
          {/each}
        </dl>
      </section>
    {/each}
    <section class="min-w-0 rounded-xl border p-4">
      <h2 class="m-0 mb-2 text-base">Statistiken</h2>
      <div class="grid gap-2 text-sm"><span class="laden-wert min-h-11">Einfach</span><span class="laden-wert min-h-11">Einfach und ausführlich</span></div>
    </section>
    <section class="min-w-0">
      <h2 class="m-0 mb-2 text-base">Newsletter und Rollen</h2>
      <div class="grid gap-2 rounded-xl border p-3 text-sm">
        <span class="laden-wert font-semibold">Beispielpraxis</span>
        {#each ['Verwaltung', 'Redaktion', 'Adresspflege'] as group (group)}<span class="laden-wert min-h-8">{group}</span>{/each}
      </div>
    </section>
    <section class="min-w-0 rounded-xl border p-4">
      <h2 class="m-0 mb-2 text-base">Verlauf</h2>
      <div class="grid gap-1.5 text-sm">
        {#each [1, 2, 3, 4] as i (i)}
          <div><span class="laden-wert">Name geändert</span><span class="block text-xs"><span class="laden-wert">20.12.2026, 12:00 · Leitung</span></span></div>
        {/each}
      </div>
    </section>
  </div>
{/snippet}

{#if !allowed}
  <Hinweisseite titel="Nicht freigegeben" text="Diese Seite zeigt eine Person. Dafür fehlt Ihnen die Berechtigung. Fragen Sie jemanden, der die Personen dieses Newsletters verwaltet." />
{:else}
  <a class="mb-2 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/people')}><ArrowLeft size={16} aria-hidden="true" />Alle Personen</a>

  {#if missing && message?.art === 'ok'}
    <!-- Removed from the only customer one may see: the page is gone, the success stays. -->
    <Meldung art="ok">{message.text}</Meldung>
  {:else if loadError}
    <Ladefehler text={missing ? 'Diese Person gibt es nicht.' : loadError} erneut={load} endgueltig={missing} />
  {:else if !page || !person}
    <h1 class="mb-4">Person</h1>
    <Laden>
      {@render loading()}
    </Laden>
  {:else}
    <div class="mb-4 flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
      <h1 class="m-0 break-words">{person.name}</h1>
      {#if page.own}<span class="rounded-sm bg-brand-soft px-2 text-xs font-medium text-brand">Du</span>{/if}
      {#if person.blocked}<span class="rounded-sm border border-destructive/40 px-2 text-xs font-medium text-destructive">{person.removed ? 'entfernt' : 'gesperrt'}</span>
      {:else if !person.set_up}<span class="rounded-sm border border-warn/40 bg-warn-soft px-2 text-xs font-medium text-warn">noch nicht eingerichtet</span>
      {:else}<span class="rounded-sm border border-ok/40 px-2 text-xs font-medium text-ok">aktiv</span>{/if}
      {#if person.manages_all}<span class="rounded-sm border px-2 text-xs font-medium text-muted-foreground">verwaltet alle Newsletter</span>{/if}
    </div>

    {#if message}<div class="mb-3"><Meldung art={message.art}>{message.text}</Meldung></div>{/if}
    {#if person.blocked}
      <div class="mb-3">
        <Meldung art="warnung">
          <p class="m-0">
            {#if person.removed}
              {person.name} ist entfernt und kann sich nicht anmelden. „Entsperren“ gibt den Zugang zurück.
            {:else}
              Der Zugang ist gesperrt: {person.name} kann sich nicht anmelden. Alles auf dieser Seite lässt sich trotzdem ändern.
            {/if}
          </p>
          {#if person.block}
            {@const last = lastRemoved(person.block.reason)}
            <p class="m-0 [overflow-wrap:anywhere]">Grund: {last ? `„Entfernen“ beim letzten Newsletter (${last}) sperrt den Zugang.` : person.block.reason} ({person.block.by ? `${person.block.by}, ` : ''}{zeit(person.block.at)})</p>
          {/if}
        </Meldung>
      </div>
    {/if}
    {#if page.own}
      <p class="m-0 mb-3 text-sm text-muted-foreground">Das ist Ihr eigener Zugang. Name, Adresse, Passkeys und Geräte ändern Sie unter <a class="text-brand underline-offset-2 hover:underline" href={href('/account')}>Mein Konto</a>.</p>
    {:else if page.may.account}
      <p class="m-0 mb-3 text-sm text-muted-foreground">{page.may.account}</p>
    {/if}

    <!-- Four columns on a desktop window; where that is not enough, this area scrolls, not the page. -->
    <div class="page-scroll grid content-start items-start gap-3 lg:grid-cols-3 xl:grid-cols-[1fr_1fr_1fr_1fr]">
      <section class="min-w-0 rounded-xl border p-4" aria-label="Profil">
        <h2 class="m-0 mb-2 text-base">Profil</h2>
        <dl class="m-0 grid gap-2 text-sm">
          {@render value('Name', 'name', person.name)}
          {@render value('Anmelde-Adresse', 'email', person.email)}
          <div>
            <dt class="text-xs text-muted-foreground">Angelegt</dt>
            <dd class="m-0">{datum(person.created_at)}{page.created_by ? ` von ${page.created_by}` : ''}</dd>
          </div>
          <div>
            <dt class="text-xs text-muted-foreground">Letzte Anmeldung</dt>
            <dd class="m-0">{person.last_login_at ? zeit(person.last_login_at) : 'noch nie'}</dd>
          </div>
        </dl>
        {#if page.may.manages_all}
          <label class="mt-3 flex items-start gap-2 text-sm">
            <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" disabled={busy} checked={person.manages_all} onchange={(e) => { const on = e.currentTarget.checked; e.currentTarget.checked = person!.manages_all; askManagesAll(on); }} />
            <span>Verwaltet alle Newsletter<span class="block text-xs text-muted-foreground">Darf bei jedem Newsletter alles, auch ohne Rolle.</span></span>
          </label>
        {/if}
      </section>

      <section class="min-w-0 rounded-xl border p-4">
        <fieldset class="m-0 grid gap-2 border-0 p-0" disabled={busy || page.own || !!page.may.account}>
          <legend class="float-left mb-2 w-full p-0 font-heading text-base font-bold">Statistiken</legend>
          {#each [['simple', 'Einfach'], ['detailed', 'Einfach und ausführlich']] as const as [level, label] (level)}
            <label class="clear-both flex min-h-11 items-center gap-2.5 rounded-lg border px-3 py-2 text-sm has-checked:border-key">
              <input type="radio" name="statistics-level" class="size-4 shrink-0 accent-[var(--color-brand)]" checked={person.statistics_level === level} onchange={() => change(people('statistics-level'), { level }, () => 'Gespeichert. Gilt ab sofort.')} />
              <span>{label}</span>
            </label>
          {/each}
        </fieldset>
        <p class="m-0 mt-2 text-xs text-muted-foreground">
          {#if page.own}Die eigenen Statistiken stellt jemand anderes für Sie um.{:else}Einfach: die wichtigsten Zahlen in Sätzen, ohne Umschalter. Einfach und ausführlich: oben auf jeder Statistik-Seite umschalten. Gilt in allen Newslettern, auch für den Assistenten dieser Person.{/if}
        </p>
      </section>

      <section class="min-w-0 rounded-xl border p-4" aria-label="Anmeldung und Geräte">
        <h2 class="m-0 mb-2 text-base">Anmeldung und Geräte</h2>
        {#if page.own || !page.may.account}
          <dl class="m-0 grid gap-2 text-sm">
            <div>
              <dt class="text-xs text-muted-foreground">Anmeldung</dt>
              <dd class="m-0">
                {#if person.set_up}
                  {#each page.sign_in.passkeys.slice(0, 2) as p, i (i)}
                    <span class="block [overflow-wrap:anywhere]">Passkey „{p.name}“</span>
                  {/each}
                  {#if page.sign_in.passkeys.length > 2}<span class="block">und {page.sign_in.passkeys.length - 2} weitere Passkeys</span>{/if}
                  {#if page.sign_in.password}<span class="block">Passwort{page.sign_in.second_step ? ' mit zweiter Stufe' : ' ohne zweite Stufe'}</span>{/if}
                {:else}
                  Noch nicht eingerichtet.
                {/if}
                {#if page.sign_in.invitation_until}<span class="block text-muted-foreground">Ein Einrichtungslink gilt bis {zeit(page.sign_in.invitation_until)}.</span>{/if}
              </dd>
            </div>
            <div>
              <dt class="text-xs text-muted-foreground">Angemeldet</dt>
              <dd class="m-0">
                {#each page.devices.sessions.slice(0, 3) as s, i (i)}
                  <span class="block">{s.device} <span class="text-xs text-muted-foreground">zuletzt {zeit(s.last_seen)}</span></span>
                {/each}
                {#if page.devices.sessions.length > 3}<span class="block">und {page.devices.sessions.length - 3} weitere</span>{/if}
                {#if page.devices.remembered}<span class="block">{page.devices.remembered === 1 ? '1 gemerktes Gerät' : `${page.devices.remembered} gemerkte Geräte`}</span>{/if}
                {#if page.devices.assistants.length}<span class="block [overflow-wrap:anywhere]">Assistenten: {page.devices.assistants.join(', ')}</span>{/if}
                {#if !signedIn}Auf keinem Gerät.{/if}
              </dd>
            </div>
          </dl>
        {:else}
          <p class="m-0 text-sm text-muted-foreground">Nur sichtbar für Personen, die diesen Zugang ändern dürfen.</p>
        {/if}

        {#if !page.own}
          <div class="mt-3 grid gap-2">
            {#if !page.may.account}
              <Button variant="outline" size="sm" class="h-auto min-h-7 whitespace-normal py-1" disabled={busy} onclick={askSignOut}>Von allen Geräten abmelden</Button>
              {#if person.blocked}
                <!-- A blocked access gets no link; unlocking comes first. -->
              {:else if person.set_up}
                <Button variant="outline" size="sm" class="h-auto min-h-7 whitespace-normal py-1" disabled={busy} onclick={() => account('link', `${person!.name} bekommt eine E-Mail mit einem neuen Link (48 Stunden gültig).`)}>Zugang zurücksetzen</Button>
                <p class="m-0 text-xs text-muted-foreground">
                  Die Person bekommt einen Link per E-Mail und richtet damit {person.manages_all && !page.sign_in.second_step ? 'einen neuen Passkey ein. Ein Passwort geht bei Personen, die alle Newsletter verwalten, nur mit zweiter Stufe.' : 'ein neues Passwort oder einen neuen Passkey ein.'} Bis dahin gilt der alte Zugang, danach nicht mehr.
                </p>
              {:else}
                <Button variant="outline" size="sm" class="h-auto min-h-7 whitespace-normal py-1" disabled={busy} onclick={() => account('link', `${person!.name} bekommt eine E-Mail mit dem Link zum Einrichten von Passwort oder Passkey (48 Stunden gültig).`)}>Einladung per E-Mail schicken</Button>
                {#if superadmin || !person.manages_all}
                  <Button variant="outline" size="sm" class="h-auto min-h-7 whitespace-normal py-1" disabled={busy} onclick={showLink}>Link zum Weitergeben anzeigen</Button>
                {/if}
              {/if}
            {/if}
            {#if person.blocked}
              <Button variant="outline" size="sm" disabled={busy || !!page.may.lock} onclick={() => account('unblock', `${person!.name} ist entsperrt.`)}>Entsperren</Button>
            {:else}
              <Button variant="destructive" size="sm" disabled={busy || !!page.may.lock} onclick={askLock}>Sperren</Button>
              <p class="m-0 text-xs text-muted-foreground">{page.may.lock && !page.may.account ? `Sperren nicht möglich: ${page.may.lock}` : 'Sperren ist eine Pause, zum Beispiel bei einem verlorenen Handy. Die Zuordnung bleibt.'}</p>
            {/if}
          </div>
        {/if}
      </section>

      <section class="min-w-0" aria-label="Newsletter und Rollen">
        <h2 class="m-0 mb-2 text-base">{superadmin ? 'Newsletter und Rollen' : 'Rollen'}</h2>
        {#if person.blocked && member.length}
          <p class="m-0 mb-2 text-xs font-medium text-destructive [overflow-wrap:anywhere]">Ruht: {person.name} kann sich nicht anmelden. Zuordnung und Rollen bleiben gespeichert; Änderungen gelten, sobald der Zugang wieder offen ist.</p>
        {/if}
        {#if !member.length}
          <p class="text-sm text-muted-foreground">Diese Person gehört zu keinem Newsletter.</p>
        {/if}
        <ul class="m-0 grid list-none gap-2 p-0">
          {#each member as k (k.id)}
            <li class="list-row min-w-0 rounded-xl border p-3" aria-label={k.name}>
              <fieldset class="m-0 border-0 p-0">
                <legend class="mb-0.5 text-sm font-semibold break-words">{k.name}</legend>
                <p class="sr-only">Rollen bei {k.name}{person.blocked ? '' : ' – Änderungen gelten sofort'}</p>
                {@render boxes(k.roles, k.selected, k.locked, (g, on) => setRole(k, g, on))}
                {#if k.via_group.length}
                  <p class="m-0 text-xs text-muted-foreground">{k.selected.length ? 'Zusätzlich über' : 'Über'} die Newsletter-Gruppe: {k.via_group.join(', ')}. {superadmin ? 'Geändert wird das unten bei der Gruppe.' : 'Ändern kann das nur, wer alle Newsletter verwaltet.'}</p>
                {/if}
                {#if !k.selected.length && !k.via_group.length && !person.manages_all}
                  <p class="m-0 text-xs text-muted-foreground">Keine Rolle – darf hier nichts.</p>
                {/if}
              </fieldset>
              <div class="mt-1 flex flex-wrap items-start justify-end gap-2 empty:hidden">
                {#if superadmin && others.length && !person.manages_all && !person.blocked && !k.via_group.length}
                  <Assign type="person" ids={[person.id]} source={k.id} what={`${person.name} (bisher „${k.name}“)`} ariaLabel="Von {k.name} einem anderen Newsletter zuweisen" ondone={() => Promise.all([load(), page?.own ? sitzungLaden() : null])} />
                {/if}
                {#if !k.via_group.length && (superadmin ? (member.length > 1 || person.manages_all || (!page.own && !person.blocked)) : page.may.remove)}
                  <Button variant="ghost" size="sm" class="text-destructive" disabled={busy} onclick={() => askRemove(k)} aria-label="Bei {k.name} entfernen">Entfernen</Button>
                {/if}
              </div>
              {#if member.length === 1 && page.own && !person.manages_all}
                <p class="m-0 text-xs text-muted-foreground">Entfernen nicht möglich: Es ist Ihr letzter Newsletter.</p>
              {/if}
            </li>
          {/each}
        </ul>
        {#if superadmin && others.length}
          <Button class="mt-2" variant="outline" size="sm" disabled={busy} onclick={openAdd}><Plus size={16} aria-hidden="true" />Newsletter hinzufügen</Button>
        {/if}
        {#if superadmin && page.groups.length}
          <h3 class="m-0 mt-4 text-sm font-semibold">Für ganze Newsletter-Gruppen</h3>
          <p class="m-0 mb-2 text-xs text-muted-foreground">Eine Rolle hier gilt bei jedem Newsletter der Gruppe, auch bei später hinzukommenden.</p>
          <ul class="m-0 grid list-none gap-2 p-0">
            {#each page.groups as g (g.id)}
              <li class="min-w-0 rounded-xl border p-3" aria-label="Gruppe {g.name}">
                <fieldset class="m-0 border-0 p-0">
                  <legend class="mb-0.5 text-sm font-semibold break-words">Gruppe {g.name}</legend>
                  <p class="m-0 text-xs break-words text-muted-foreground">{g.newsletters.length ? `Zurzeit: ${g.newsletters.join(', ')}` : 'Noch kein Newsletter in dieser Gruppe.'}</p>
                  {@render boxes(g.roles, g.selected, {}, (role, on) => setGroupRole(g, role, on))}
                </fieldset>
              </li>
            {/each}
          </ul>
        {/if}
        <p class="m-0 mt-2 text-xs text-muted-foreground">
          {#if !person.blocked}Rollen gelten sofort. Sie bestimmen, was die Person darf.{/if}
          {#if !superadmin && page.may.remove}„Entfernen“ heißt: Die Person gehört nicht mehr zu {app.sitzung?.mandant.name}.{/if}
        </p>
      </section>

      <section class="min-w-0 rounded-xl border p-4" aria-label="Verlauf">
        <div class="mb-2 flex flex-wrap items-baseline justify-between gap-x-3">
          <h2 class="m-0 text-base">Verlauf</h2>
          <span class="text-sm"><ObjectHistory type="user" id={person.id} back={`/people/person/${person.id}`} backLabel="zur Person" linkOnly /></span>
        </div>
        {#if page.activity.length}
          <ul class="m-0 grid list-none gap-1.5 p-0 text-sm">
            {#each allEntries ? page.activity : page.activity.slice(0, SHOWN) as a, i (i)}
              {@const e = entry(a)}
              <li class="min-w-0 [overflow-wrap:anywhere]">
                {e.label}
                {#if e.details}<span class="block text-xs">{e.details}</span>{/if}
                <span class="block text-xs text-muted-foreground">{zeit(a.at)} · {a.who}</span>
              </li>
            {/each}
          </ul>
          {#if page.activity.length > SHOWN}
            <Button class="mt-2" variant="outline" size="sm" onclick={() => (allEntries = !allEntries)}>{allEntries ? 'Weniger anzeigen' : `Alle ${page.activity.length} Einträge anzeigen`}</Button>
          {/if}
        {:else}
          <p class="m-0 text-sm text-muted-foreground">Noch keine Einträge.</p>
        {/if}
      </section>
    </div>
  {/if}
{/if}

<Dialog.Root bind:open={adding}>
  <Dialog.Content class="max-h-[90dvh] overflow-y-auto sm:max-w-md">
    {#if person}
      <form class="grid min-w-0 gap-4" onsubmit={add}>
        <Dialog.Header>
          <Dialog.Title>Newsletter hinzufügen</Dialog.Title>
          <Dialog.Description>{person.name} bekommt zusätzlich Zugang bei diesem Newsletter.</Dialog.Description>
        </Dialog.Header>
        <label class="grid gap-1.5 text-sm font-medium">
          Newsletter
          <select class="feld-auswahl h-10 min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm font-normal dark:bg-input/30" value={addTo} onchange={(e) => { addTo = Number(e.currentTarget.value); addRoles = []; }}>
            <option value={0}>Bitte wählen</option>
            {#each others as k (k.id)}<option value={k.id}>{k.name}</option>{/each}
          </select>
        </label>
        {#if addCustomer}
          <fieldset class="m-0 border-0 p-0">
            <legend class="mb-1 text-sm font-medium">Rollen bei {addCustomer.name}</legend>
            {@render boxes(addCustomer.roles, addRoles, addCustomer.locked, (g, on) => (addRoles = on ? [...addRoles, g] : addRoles.filter((x) => x !== g)))}
            {#if !addRoles.length && !person.manages_all}
              <p class="m-0 text-xs text-muted-foreground">Ohne Rolle darf die Person dort nichts.</p>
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

<Dialog.Root open={confirm !== null} onOpenChange={(o) => { if (!o) confirm = null; }}>
  <Dialog.Content class="sm:max-w-md">
    {#if confirm}
      <Dialog.Header>
        <Dialog.Title>{confirm.title}</Dialog.Title>
        <Dialog.Description>{confirm.text}</Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button variant="outline" onclick={() => (confirm = null)}>Abbrechen</Button>
        <Button variant={confirm.danger ? 'destructive' : 'default'} disabled={busy} onclick={() => confirm?.run()}>{confirm.label}</Button>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>

<LinkHandOver bind:shown={handOver} />
