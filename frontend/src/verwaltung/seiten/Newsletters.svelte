<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, kundeWechseln, sitzungLaden } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Entry = { id: number; name: string; anmeldeseite: string; group: { id: number; name: string } | null };
  type Group = { id: number; name: string; newsletters: number };
  let newsletters = $state<Entry[] | null>(null);
  let groups = $state<Group[]>([]);
  let fehler = $state<string | null>(null);
  let meldung = $state<string | null>(null);
  let laeuft = $state(false);

  // One dialog for „Neuer Newsletter“ (current = null) and „Umbenennen“.
  let offen = $state(false);
  let current = $state<Entry | null>(null);
  let name = $state('');
  let namenFehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const [r, g] = await Promise.all([
      anfrage<{ mandanten: Entry[] }>('GET', 'mandanten'),
      anfrage<{ groups: Group[] }>('GET', 'newsletter-groups'),
    ]);
    if (r.status !== 200) fehler = r.fehler;
    else if (g.status !== 200) fehler = g.fehler;
    else {
      newsletters = r.daten.mandanten;
      groups = g.daten.groups;
    }
  }
  const ohneGruppe = $derived((newsletters ?? []).filter((k) => !k.group));
  const inGruppe = (id: number) => (newsletters ?? []).filter((k) => k.group?.id === id);
  onMount(laden);

  function oeffnen(k: Entry | null) {
    current = k;
    name = k?.name ?? '';
    namenFehler = null;
    offen = true;
  }

  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    namenFehler = null;
    const neu = name.trim();
    const r = await anfrage('POST', current ? `mandanten/${current.id}` : 'mandanten', { name: neu });
    laeuft = false;
    if (r.status !== 200) {
      namenFehler = r.fehler;
      return;
    }
    offen = false;
    meldung = current
      ? `Umbenannt in ${neu}.`
      : `${neu} ist angelegt. Als Nächstes zu diesem Newsletter wechseln und unter „Mailserver“ den Postausgang eintragen.`;
    // Der Umschalter in der Leiste zeigt den neuen Stand.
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

  async function zuweisenSpeichern(e: SubmitEvent) {
    e.preventDefault();
    if (!zuweisen) return;
    laeuft = true;
    zuweisenFehler = null;
    const r = await anfrage('POST', `mandanten/${zuweisen.id}/group`, { group: zielGruppe ? Number(zielGruppe) : null });
    laeuft = false;
    if (r.status !== 200) {
      zuweisenFehler = r.fehler;
      return;
    }
    zuweisenOffen = false;
    const ziel = groups.find((g) => String(g.id) === zielGruppe);
    meldung = ziel ? `${zuweisen.name} ist jetzt in der Gruppe ${ziel.name}.` : `${zuweisen.name} ist jetzt in keiner Gruppe.`;
    await Promise.all([laden(), sitzungLaden()]);
  }
</script>

{#snippet zeile(k: Entry)}
  <li class="flex flex-wrap items-center justify-between gap-3 rounded-xl border p-4">
    <div class="min-w-0">
      <div class="flex flex-wrap items-center gap-2">
        <strong>{k.name}</strong>
        {#if k.id === app.sitzung?.mandant.id}<span class="rounded-md bg-secondary px-2 py-0.5 text-xs font-medium">gerade gewählt</span>{/if}
      </div>
      <div class="text-sm break-all text-muted-foreground">Anmeldeseite: <a href={k.anmeldeseite} target="_blank" rel="noopener">{k.anmeldeseite}</a></div>
    </div>
    <div class="flex flex-wrap gap-2">
      <Button variant="outline" size="sm" onclick={() => oeffnen(k)} aria-label="{k.name} umbenennen">Umbenennen</Button>
      {#if groups.length}
        <Button variant="outline" size="sm" onclick={() => zuweisenOeffnen(k)} aria-label="Gruppe von {k.name} ändern">Gruppe ändern</Button>
      {/if}
      {#if k.id !== app.sitzung?.mandant.id}
        <Button variant="outline" size="sm" onclick={() => kundeWechseln(k.id)} aria-label="Zu {k.name} wechseln">Wechseln</Button>
      {/if}
    </div>
  </li>
{/snippet}

<Kopf titel="Newsletter" text="Jeder Newsletter hat eigene Empfänger, Mailserver, Personen und eine eigene Anmeldeseite.">
  {#snippet aktionen()}
    <Button variant="outline" onclick={() => gruppeOeffnen(null)}>Neue Gruppe</Button>
    <Button onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neuer Newsletter</Button>
  {/snippet}
</Kopf>

{#if meldung}<div class="mb-4"><Meldung art="ok">{meldung}</Meldung></div>{/if}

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

<Dialog.Root bind:open={offen}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={speichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>{current ? 'Newsletter umbenennen' : 'Neuer Newsletter'}</Dialog.Title>
        <Dialog.Description>
          {current
            ? 'Die Adresse der Anmeldeseite bleibt gleich, damit Links in verschickten Mails weiter gelten.'
            : 'Der Name steht auch in der Adresse der Anmeldeseite.'}
        </Dialog.Description>
      </Dialog.Header>
      <Feld id="newsletter-name" titel="Name" fehler={namenFehler}>
        <Input id="newsletter-name" autocomplete="off" bind:value={name} />
      </Feld>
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
            : 'Die Gruppe ist leer, beim Löschen geht nichts verloren.'}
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
        <select id="newsletter-gruppe" class="feld-auswahl" bind:value={zielGruppe}>
          <option value="">Keine Gruppe</option>
          {#each groups as g (g.id)}<option value={String(g.id)}>{g.name}</option>{/each}
        </select>
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (zuweisenOffen = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft}>Speichern</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
