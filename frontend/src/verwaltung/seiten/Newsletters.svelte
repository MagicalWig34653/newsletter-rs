<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, sitzungLaden } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import BreakableAddress from '../BreakableAddress.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import StatusLabel from '../StatusLabel.svelte';
  import NewsletterRemove from '../NewsletterRemove.svelte';

  type Entry = {
    id: number;
    name: string;
    kennung: string | null;
    former_addresses: string[];
    link_mode: string;
    anmeldeseite: string;
    signup_page: boolean;
    /** Only for who manages all newsletters, else null. */
    subscribers: number | null;
    access_people: number | null;
    storage_limit_mb: number | null;
    first: boolean;
    archived_at: string | null;
    group: { id: number; name: string } | null;
  };
  type Group = { id: number; name: string; newsletters: number; people: string[] };
  // Without superadmin (right `newsletter.bearbeiten`) the page lists the person's newsletters, to rename only.
  // The address of the signup page is changed by superadmins, in the same window as the name.
  const admin = $derived(app.sitzung?.superadmin ?? false);
  let newsletters = $state<Entry[] | null>(null);
  let groups = $state<Group[]>([]);
  let fehler = $state<string | null>(null);
  let meldung = $state<string | null>(null);
  let laeuft = $state(false);
  let aktionFehler = $state<string | null>(null);

  // One dialog for „Neuer Newsletter“ (current = null) and „Bearbeiten“.
  let offen = $state(false);
  let current = $state<Entry | null>(null);
  let name = $state('');
  let namenFehler = $state<string | null>(null);
  let address = $state('');
  let addressTouched = $state(false);
  let addressError = $state<string | null>(null);
  let storageLimit = $state('');
  let storageError = $state<string | null>(null);
  let systemUrl = $state('');

  /** The address the program would take from the name (`mandanten::kennung_aus`). */
  function suggestion(from: string) {
    const umlauts: Record<string, string> = { ä: 'ae', ö: 'oe', ü: 'ue', ß: 'ss' };
    return from
      .trim()
      .toLowerCase()
      .replace(/[äöüß]/g, (c) => umlauts[c])
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-/, '')
      .slice(0, 36)
      .replace(/-$/, '');
  }
  // The first newsletter's pages are at the root; it has no address of its own.
  const hasAddress = $derived(admin && (!current || current.kennung !== null));
  const shownAddress = $derived(current || addressTouched ? address.trim() : suggestion(name));
  const validAddress = $derived(/^[a-z0-9-]{1,40}$/.test(shownAddress));
  const pageUrl = (key: string) => `${systemUrl}/c/${key}/subscribe`;
  const changesAddress = $derived(!!current && hasAddress && address.trim() !== current.kennung);

  async function laden() {
    fehler = null;
    const [r, g] = await Promise.all([
      anfrage<{ mandanten: Entry[]; system_url: string }>('GET', 'customers'),
      admin ? anfrage<{ groups: Group[] }>('GET', 'newsletter-groups') : { status: 200, daten: { groups: [] as Group[] }, fehler: '' },
    ]);
    if (r.status !== 200) fehler = r.fehler;
    else if (g.status !== 200) fehler = g.fehler;
    else {
      newsletters = r.daten.mandanten;
      systemUrl = r.daten.system_url;
      groups = g.daten.groups;
    }
  }
  // Groups are not loaded without superadmin, so every newsletter is listed flat.
  const ohneGruppe = $derived((newsletters ?? []).filter((k) => !admin || !k.group));
  const inGruppe = (id: number) => (newsletters ?? []).filter((k) => k.group?.id === id);
  onMount(laden);

  function oeffnen(k: Entry | null) {
    current = k;
    name = k?.name ?? '';
    namenFehler = null;
    address = k?.kennung ?? '';
    addressTouched = false;
    addressError = null;
    storageLimit = String(k?.storage_limit_mb ?? '');
    storageError = null;
    offen = true;
  }

  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    namenFehler = null;
    addressError = null;
    storageError = null;
    const neu = name.trim();
    const before = current;
    // Creating without touching the field leaves the choice to the program (it skips taken addresses).
    const send: { name: string; address?: string; storage_limit_mb?: number } =
      hasAddress && (before ? changesAddress : addressTouched) ? { name: neu, address: address.trim() } : { name: neu };
    // Only for who manages all newsletters, and only when changed. Anything but a whole number is refused by the server.
    const limit = storageLimit.trim();
    if (admin && before && limit !== String(before.storage_limit_mb)) send.storage_limit_mb = /^\d{1,9}$/.test(limit) ? Number(limit) : 0;
    const r = await anfrage<{ id?: number; field?: string }>('POST', before ? `customers/${before.id}` : 'customers', send);
    laeuft = false;
    if (r.status !== 200) {
      if (r.daten.field === 'address') addressError = r.fehler;
      else if (r.daten.field === 'storage_limit_mb') storageError = r.fehler;
      else namenFehler = r.fehler;
      return;
    }
    offen = false;
    meldung = null;
    // The switcher in the side bar shows the new state too.
    await Promise.all([laden(), sitzungLaden()]);
    const saved = (newsletters ?? []).find((k) => k.id === (before?.id ?? r.daten.id));
    if (!before) {
      meldung = `${neu} ist angelegt und versendet mit dem Standard-Absender. Einen anderen wählen Sie unter „Absender“.${saved ? ` Anmeldeseite: ${saved.anmeldeseite}` : ''}`;
    } else if (saved && saved.kennung !== before.kennung) {
      meldung = changedText(saved);
    } else {
      meldung = neu === before.name ? 'Gespeichert.' : `Umbenannt in ${neu}.`;
    }
  }

  function changedText(k: Entry) {
    const system = k.kennung ? pageUrl(k.kennung) : k.anmeldeseite;
    if (k.link_mode === 'subdomain')
      return `Gespeichert. Die Anmeldeseite von ${k.name} bleibt ${k.anmeldeseite}. Auf dem Newsletter-System gilt jetzt ${system}; die bisherige Adresse führt weiter dorthin.`;
    const website = k.link_mode === 'website' ? ' Links in E-Mails führen weiter auf die Website.' : '';
    return `Gespeichert. Die Anmeldeseite von ${k.name} hat jetzt die Adresse ${system}. Die bisherige Adresse führt weiter dorthin.${website}`;
  }

  // Pause, switch on again and delete for good (docs/konzept/newsletter-list.md, „Newsletter löschen“).
  let removing = $state<Entry | null>(null);
  let pausing = $state<number | null>(null);

  async function pause(k: Entry) {
    pausing = k.id;
    meldung = null;
    fehler = null;
    const r = await anfrage('POST', `customers/${k.id}/archive`);
    pausing = null;
    if (r.status !== 200) {
      aktionFehler = r.fehler;
      return;
    }
    aktionFehler = null;
    meldung = `„${k.name}“ ist stillgelegt: keine Anmeldung und kein Versand mehr, die Daten bleiben. Sie können den Newsletter jederzeit wieder einschalten.`;
    await Promise.all([laden(), sitzungLaden()]);
  }

  async function resume(k: Entry) {
    pausing = k.id;
    meldung = null;
    const r = await anfrage('POST', `customers/${k.id}/restore`);
    pausing = null;
    if (r.status !== 200) {
      aktionFehler = r.fehler;
      return;
    }
    aktionFehler = null;
    meldung = `„${k.name}“ ist wieder eingeschaltet. Angehaltene Versände bleiben angehalten, bis Sie sie fortsetzen.`;
    await Promise.all([laden(), sitzungLaden()]);
  }

  async function removed(kind: 'deleted' | 'archived', name: string) {
    removing = null;
    aktionFehler = null;
    meldung =
      kind === 'deleted'
        ? `„${name}“ ist gelöscht. Alle Adressen, Nachweise, Entwürfe und Versände sind weg.`
        : `„${name}“ ist stillgelegt: keine Anmeldung und kein Versand mehr, die Daten bleiben. Sie können den Newsletter jederzeit wieder einschalten.`;
    await Promise.all([laden(), sitzungLaden()]);
  }

  // Dialog for a newsletter group: new (group = null) or rename, with delete.
  let gruppeOffen = $state(false);
  let gruppe = $state<Group | null>(null);
  let gruppenName = $state('');
  let gruppenFehler = $state<string | null>(null);
  let loeschenFrage = $state(false);

  function gruppeOeffnen(g: Group | null) {
    gruppe = g;
    gruppenName = g?.name ?? '';
    gruppenFehler = null;
    loeschenFrage = false;
    gruppeOffen = true;
  }

  async function gruppeSpeichern(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    gruppenFehler = null;
    const neu = gruppenName.trim();
    const r = await anfrage('POST', gruppe ? `newsletter-groups/${gruppe.id}` : 'newsletter-groups', { name: neu });
    laeuft = false;
    if (r.status !== 200) {
      gruppenFehler = r.fehler;
      return;
    }
    gruppeOffen = false;
    meldung = gruppe ? `Gruppe umbenannt in ${neu}.` : `Gruppe ${neu} ist angelegt. Ordnen Sie ihr Newsletter über „Gruppe ändern“ zu.`;
    await Promise.all([laden(), sitzungLaden()]);
  }

  async function gruppeLoeschen() {
    if (!gruppe) return;
    laeuft = true;
    const r = await anfrage('POST', `newsletter-groups/${gruppe.id}/delete`);
    laeuft = false;
    if (r.status !== 200) {
      gruppenFehler = r.fehler;
      return;
    }
    gruppeOffen = false;
    meldung = `Gruppe ${gruppe.name} ist gelöscht. Die Newsletter darin sind jetzt ohne Gruppe.`;
    await Promise.all([laden(), sitzungLaden()]);
  }

  // Dialog „Gruppe ändern“ for one newsletter.
  let zuweisenOffen = $state(false);
  let zuweisen = $state<Entry | null>(null);
  let zielGruppe = $state('');
  let zuweisenFehler = $state<string | null>(null);

  function zuweisenOeffnen(k: Entry) {
    zuweisen = k;
    zielGruppe = k.group ? String(k.group.id) : '';
    zuweisenFehler = null;
    zuweisenOffen = true;
  }

  // What the chosen group changes for people; read before anything is saved.
  type AccessChange = { gain: string[]; lose: string[] };
  let change = $state<AccessChange | null>(null);
  $effect(() => {
    const k = zuweisen;
    const group = zielGruppe;
    change = null;
    zuweisenFehler = null;
    if (!zuweisenOffen || !k) return;
    void anfrage<AccessChange>('GET', `customers/${k.id}/group${group ? `?group=${group}` : ''}`).then((r) => {
      if (zuweisen?.id !== k.id || zielGruppe !== group) return;
      if (r.status === 200) change = r.daten;
      else zuweisenFehler = r.fehler;
    });
  });

  const persons = (n: number) => (n === 1 ? '1 Person' : `${n} Personen`);
  function accessLines(c: AccessChange, name: string): string[] {
    const lines = [];
    if (c.gain.length) lines.push(`${persons(c.gain.length)} ${c.gain.length === 1 ? 'bekommt' : 'bekommen'} dadurch Zugriff auf „${name}“, je nach Rolle auch auf die Adressen: ${c.gain.join('; ')}.`);
    if (c.lose.length) lines.push(`${persons(c.lose.length)} ${c.lose.length === 1 ? 'verliert' : 'verlieren'} dadurch den Zugriff auf „${name}“: ${c.lose.join('; ')}.`);
    return lines;
  }

  async function zuweisenSpeichern(e: SubmitEvent) {
    e.preventDefault();
    if (!zuweisen) return;
    laeuft = true;
    zuweisenFehler = null;
    const r = await anfrage<AccessChange>('POST', `customers/${zuweisen.id}/group`, { group: zielGruppe ? Number(zielGruppe) : null });
    laeuft = false;
    if (r.status !== 200) {
      zuweisenFehler = r.fehler;
      return;
    }
    zuweisenOffen = false;
    const ziel = groups.find((g) => String(g.id) === zielGruppe);
    const saved = ziel ? `${zuweisen.name} ist jetzt in der Gruppe ${ziel.name}.` : `${zuweisen.name} ist jetzt in keiner Gruppe.`;
    meldung = [saved, ...accessLines(r.daten, zuweisen.name)].join(' ');
    await Promise.all([laden(), sitzungLaden()]);
  }
</script>

{#snippet zeile(k: Entry)}
  <li class="list-row flex flex-wrap items-center justify-between gap-3 rounded-xl border p-4">
    <div class="min-w-0">
      <div class="flex flex-wrap items-center gap-2">
        <strong>{k.name}</strong>
        {#if k.id === app.sitzung?.mandant.id}<span class="rounded-md bg-secondary px-2 py-0.5 text-xs font-medium">gerade gewählt</span>{/if}
        {#if k.archived_at}<StatusLabel status="neutral" word="Stillgelegt" class="text-[13px] font-medium" />{/if}
        {#if k.subscribers !== null}<span class="text-sm text-muted-foreground">{k.subscribers.toLocaleString('de-DE')} angemeldet · Zugriff: {persons(k.access_people ?? 0)}</span>{/if}
      </div>
      <div class="text-sm wrap-anywhere text-muted-foreground">Anmeldeseite: {#if k.signup_page}<a class="inline-block py-1.5" href={k.anmeldeseite} target="_blank" rel="noopener">{k.anmeldeseite}</a>{:else}ausgeschaltet{/if}</div>
    </div>
    <div class="flex flex-wrap gap-2">
      <Button variant="outline" size="sm" onclick={() => oeffnen(k)} aria-label="{k.name} {admin ? 'bearbeiten' : 'umbenennen'}">{admin ? 'Bearbeiten' : 'Umbenennen'}</Button>
      {#if groups.length}
        <Button variant="outline" size="sm" onclick={() => zuweisenOeffnen(k)} aria-label="Gruppe von {k.name} ändern">Gruppe ändern</Button>
      {/if}
      {#if !admin}
        <!-- creating, pausing and deleting stay with superadmins -->
      {:else if k.first}
        <span class="self-center text-sm text-muted-foreground">Der erste Newsletter bleibt: Über ihn laufen Anmelde- und Einladungsmails.</span>
      {:else if k.archived_at}
        <Button variant="outline" size="sm" disabled={pausing === k.id} onclick={() => resume(k)} aria-label="{k.name} wieder einschalten">Wieder einschalten</Button>
        <Button variant="destructive" size="sm" onclick={() => (removing = k)} aria-label="{k.name} endgültig löschen">Endgültig löschen</Button>
      {:else}
        <Button variant="outline" size="sm" disabled={pausing === k.id} onclick={() => pause(k)} aria-label="{k.name} stilllegen">Stilllegen</Button>
        <Button variant="destructive" size="sm" onclick={() => (removing = k)} aria-label="{k.name} endgültig löschen">Endgültig löschen</Button>
      {/if}
    </div>
  </li>
{/snippet}

<Kopf titel="Newsletter" text={admin
  ? 'Jeder Newsletter hat eigene Empfänger, Entwürfe, Mailserver, Personen und eine eigene Anmeldeseite. „Stilllegen“ hält Anmeldung und Versand an, die Daten bleiben; „Endgültig löschen“ entfernt alles.'
  : 'Hier ändern Sie die Namen Ihrer Newsletter. Anlegen, stilllegen und löschen kann nur eine Person, die alles verwalten darf.'}>
  {#snippet aktionen()}
    {#if admin}
      <Button variant="outline" onclick={() => gruppeOeffnen(null)}>Neue Gruppe</Button>
      <Button onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neuer Newsletter</Button>
    {/if}
  {/snippet}
</Kopf>

{#if meldung}<div class="mb-4"><Meldung art="ok">{meldung}</Meldung></div>{/if}
{#if aktionFehler}<div class="mb-4"><Meldung>{aktionFehler}</Meldung></div>{/if}

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !newsletters}
  <Laden />
{:else}
  {#each groups as g (g.id)}
    <section class="mb-6" aria-label="Gruppe {g.name}">
      <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
        <h2 class="m-0 text-base font-semibold">{g.name}</h2>
        <Button variant="outline" size="sm" onclick={() => gruppeOeffnen(g)} aria-label="Gruppe {g.name} verwalten">Gruppe verwalten</Button>
      </div>
      {#if inGruppe(g.id).length}
        <ul class="m-0 flex list-none flex-col gap-3 p-0">{#each inGruppe(g.id) as k (k.id)}{@render zeile(k)}{/each}</ul>
      {:else}
        <p class="m-0 rounded-xl border border-dashed p-4 text-sm text-muted-foreground">Noch kein Newsletter in dieser Gruppe. Über „Gruppe ändern“ bei einem Newsletter ordnen Sie ihn hier ein.</p>
      {/if}
    </section>
  {/each}
  {#if ohneGruppe.length}
    <section aria-label="Newsletter ohne Gruppe">
      {#if groups.length}<h2 class="mb-2 text-base font-semibold">Ohne Gruppe</h2>{/if}
      <ul class="m-0 flex list-none flex-col gap-3 p-0">{#each ohneGruppe as k (k.id)}{@render zeile(k)}{/each}</ul>
    </section>
  {/if}
{/if}

<NewsletterRemove target={removing} onclose={() => (removing = null)} ondone={removed} />

{#snippet ownDomainHint(k: Entry)}
  <p class="m-0 text-sm text-muted-foreground">
    {#if k.id === app.sitzung?.mandant.id}
      Eine eigene Domain wie news.ihre-praxis.de richten Sie unter „Domains & Website“ ein.
    {:else}
      Für eine eigene Domain wie news.ihre-praxis.de wechseln Sie in der Seitenleiste zuerst zu „{k.name}“ und öffnen dann „Domains & Website“.
    {/if}
  </p>
{/snippet}

<Dialog.Root bind:open={offen}>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-md">
    <form class="grid min-w-0 gap-4" onsubmit={speichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>{current ? (admin ? 'Newsletter bearbeiten' : 'Newsletter umbenennen') : 'Neuer Newsletter'}</Dialog.Title>
        <Dialog.Description>
          {!admin ? 'Die Adresse der Anmeldeseite bleibt gleich.' : hasAddress ? 'Name des Newsletters, Adresse seiner Anmeldeseite und Speicher.' : current ? 'Name des Newsletters und Speicher.' : 'Name des Newsletters.'}
        </Dialog.Description>
      </Dialog.Header>
      <Feld id="newsletter-name" titel="Name" fehler={namenFehler}>
        <Input id="newsletter-name" autocomplete="off" bind:value={name} />
      </Feld>
      {#if hasAddress}
        <Feld id="newsletter-address" titel="Kurzname in der Adresse" hinweis={addressError ? undefined : 'Kleine Buchstaben, Ziffern und Bindestriche.'} fehler={addressError}>
          <Input
            id="newsletter-address"
            autocomplete="off"
            autocapitalize="off"
            spellcheck={false}
            maxlength={40}
            aria-invalid={addressError ? true : undefined}
            aria-describedby={addressError ? 'newsletter-address-fehler' : 'newsletter-address-hinweis'}
            value={shownAddress}
            oninput={(e) => {
              address = e.currentTarget.value;
              addressTouched = true;
              addressError = null;
            }}
          />
        </Feld>
        {#if validAddress && !addressError}
          <div class="grid gap-1 rounded-lg bg-muted p-3 text-sm">
            <strong>{current || addressTouched ? 'So lautet die Anmeldeseite' : 'Vorschlag für die Anmeldeseite'}</strong>
            {#if current?.link_mode === 'subdomain'}
              <BreakableAddress url={current.anmeldeseite} />
              <span class="text-muted-foreground">Dieser Newsletter hat eine eigene Domain, der Kurzname steht dort nicht drin. Er wirkt nur auf der Adresse des Newsletter-Systems:</span>
              <span class="text-muted-foreground"><BreakableAddress url={pageUrl(shownAddress)} /></span>
            {:else}
              <!-- Wraps only after a slash, like BreakableAddress; the short name stays highlighted. -->
              <span class="wrap-break-word">{systemUrl}/<wbr />c/<wbr /><strong>{shownAddress}</strong>/<wbr />subscribe</span>
              {#if current?.link_mode === 'website'}
                <span class="text-muted-foreground">Links in E-Mails führen auf die Seite auf der Website. Daran ändert der Kurzname nichts.</span>
              {/if}
            {/if}
          </div>
        {/if}
        {#if changesAddress && validAddress && !addressError}
          <p class="m-0 text-sm">Die bisherige Adresse{current?.link_mode === 'subdomain' ? ' auf dem Newsletter-System' : ''} führt weiter hierher. Links in verschickten E-Mails gelten weiter.</p>
        {:else if !changesAddress && current?.former_addresses.length}
          <div class="grid gap-1 text-sm text-muted-foreground">
            <strong>Frühere Adressen, führen weiter hierher</strong>
            {#each current.former_addresses as former (former)}<BreakableAddress url={pageUrl(former)} />{/each}
          </div>
        {/if}
        {#if current && current.link_mode !== 'subdomain'}{@render ownDomainHint(current)}{/if}
      {:else if admin && current}
        <p class="m-0 text-sm text-muted-foreground">
          {current.link_mode === 'subdomain'
            ? 'Der erste Newsletter hat eine eigene Domain. Seine Anmeldeseite: '
            : 'Der erste Newsletter nutzt die Hauptadresse ohne Zusatz: '}<span class="block"><BreakableAddress url={current.anmeldeseite} /></span>
        </p>
        {#if current.link_mode !== 'subdomain'}{@render ownDomainHint(current)}{/if}
      {/if}
      {#if admin && current}
        <Feld id="newsletter-storage" titel="Speicher für Bilder und PDFs (MB)" hinweis={storageError ? undefined : 'Üblich sind 500. Ist er voll, lässt sich unter „Medien“ nichts mehr hochladen.'} fehler={storageError}>
          <Input
            id="newsletter-storage"
            inputmode="numeric"
            autocomplete="off"
            aria-invalid={storageError ? true : undefined}
            aria-describedby={storageError ? 'newsletter-storage-fehler' : 'newsletter-storage-hinweis'}
            value={storageLimit}
            oninput={(e) => {
              storageLimit = e.currentTarget.value;
              storageError = null;
            }}
          />
        </Feld>
      {/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (offen = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !name.trim()}>{current ? 'Speichern' : 'Anlegen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={gruppeOffen}>
  <Dialog.Content class="sm:max-w-lg">
    <form class="grid gap-4" onsubmit={gruppeSpeichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>{gruppe ? 'Gruppe verwalten' : 'Neue Gruppe'}</Dialog.Title>
        <Dialog.Description>
          Eine Gruppe fasst Newsletter zusammen, etwa nach Standort. Im Umschalter stehen sie dann unter dem Namen der Gruppe.
        </Dialog.Description>
      </Dialog.Header>
      <Feld id="gruppen-name" titel="Name der Gruppe" fehler={gruppenFehler}>
        <Input id="gruppen-name" autocomplete="off" bind:value={gruppenName} />
      </Feld>
      {#if gruppe && loeschenFrage}
        <Meldung art="warnung">
          {inGruppe(gruppe.id).length
            ? `Beim Löschen bleiben die Newsletter erhalten (${inGruppe(gruppe.id).map((k) => k.name).join(', ')}), sie sind danach ohne Gruppe.`
            : gruppe.people.length
              ? 'Die Gruppe enthält keinen Newsletter.'
              : 'Die Gruppe ist leer, beim Löschen geht nichts verloren.'}
          {#if gruppe.people.length}Diese Personen verlieren ihre Rollen für die Gruppe: {gruppe.people.join(', ')}.{/if}
        </Meldung>
      {/if}
      <Dialog.Footer>
        {#if gruppe}
          {#if loeschenFrage}
            <Button type="button" variant="destructive" disabled={laeuft} onclick={gruppeLoeschen}>Gruppe endgültig löschen</Button>
          {:else}
            <Button type="button" variant="outline" onclick={() => (loeschenFrage = true)}>Gruppe löschen</Button>
          {/if}
        {/if}
        <Button type="button" variant="outline" onclick={() => (gruppeOffen = false)}>Abbrechen</Button>
        {#if !loeschenFrage}<Button type="submit" disabled={laeuft || !gruppenName.trim()}>{gruppe ? 'Umbenennen' : 'Anlegen'}</Button>{/if}
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={zuweisenOffen}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={zuweisenSpeichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>Gruppe ändern{zuweisen ? `: ${zuweisen.name}` : ''}</Dialog.Title>
        <Dialog.Description>Ein Newsletter ist in höchstens einer Gruppe.</Dialog.Description>
      </Dialog.Header>
      <Feld id="newsletter-gruppe" titel="Gruppe" fehler={zuweisenFehler}>
        <select id="newsletter-gruppe" class="feld-auswahl h-11 w-full rounded-lg border border-input bg-transparent px-3 text-sm sm:h-10 dark:bg-input/30" bind:value={zielGruppe}>
          <option value="">Keine Gruppe</option>
          {#each groups as g (g.id)}<option value={String(g.id)}>{g.name}</option>{/each}
        </select>
      </Feld>
      {#if change && zuweisen && (change.gain.length || change.lose.length)}
        <Meldung art="warnung">
          {#each accessLines(change, zuweisen.name) as line (line)}<p>{line}</p>{/each}
        </Meldung>
      {/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (zuweisenOffen = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !change}>Speichern</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
