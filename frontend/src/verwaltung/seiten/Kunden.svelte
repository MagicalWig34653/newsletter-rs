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
  import NewsletterRemove from '../NewsletterRemove.svelte';

  type Kunde = { id: number; name: string; anmeldeseite: string; first: boolean; archived_at: string | null };
  let kunden = $state<Kunde[] | null>(null);
  let fehler = $state<string | null>(null);
  let meldung = $state<string | null>(null);
  let laeuft = $state(false);
  let aktionFehler = $state<string | null>(null);

  // Ein Dialog für „Neuer Newsletter“ (kunde = null) und „Umbenennen“.
  let offen = $state(false);
  let kunde = $state<Kunde | null>(null);
  let name = $state('');
  let namenFehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ mandanten: Kunde[] }>('GET', 'mandanten');
    if (r.status === 200) kunden = r.daten.mandanten;
    else fehler = r.fehler;
  }
  onMount(laden);

  // Stilllegen, wieder einschalten und endgültig löschen (docs/konzept/newsletter-list.md, „Newsletter löschen“).
  let removing = $state<Kunde | null>(null);
  let pausing = $state<number | null>(null);

  async function pause(k: Kunde) {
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

  async function resume(k: Kunde) {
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

  function oeffnen(k: Kunde | null) {
    kunde = k;
    name = k?.name ?? '';
    namenFehler = null;
    offen = true;
  }

  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    namenFehler = null;
    const neu = name.trim();
    const r = await anfrage('POST', kunde ? `mandanten/${kunde.id}` : 'mandanten', { name: neu });
    laeuft = false;
    if (r.status !== 200) {
      namenFehler = r.fehler;
      return;
    }
    offen = false;
    meldung = kunde
      ? `Umbenannt in ${neu}.`
      : `${neu} ist angelegt. Als Nächstes zu diesem Newsletter wechseln und unter „Mailserver“ den Postausgang eintragen.`;
    // Der Umschalter in der Leiste zeigt den neuen Stand.
    await Promise.all([laden(), sitzungLaden()]);
  }
</script>

<Kopf titel="Newsletter" text="Jeder Newsletter hat eigene Empfänger, Entwürfe, Mailserver, Personen und eine eigene Anmeldeseite. „Stilllegen“ hält Anmeldung und Versand an, die Daten bleiben; „Endgültig löschen“ entfernt alles.">
  {#snippet aktionen()}
    <Button onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neuer Newsletter</Button>
  {/snippet}
</Kopf>

{#if meldung}<div class="mb-4"><Meldung art="ok">{meldung}</Meldung></div>{/if}
{#if aktionFehler}<div class="mb-4"><Meldung>{aktionFehler}</Meldung></div>{/if}

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !kunden}
  <Laden />
{:else}
  <ul class="m-0 flex list-none flex-col gap-3 p-0">
    {#each kunden as k (k.id)}
      <li class="flex flex-wrap items-center justify-between gap-3 rounded-xl border p-4">
        <div class="min-w-0">
          <div class="flex flex-wrap items-center gap-2">
            <strong>{k.name}</strong>
            {#if k.id === app.sitzung?.mandant.id}<span class="rounded-md bg-secondary px-2 py-0.5 text-xs font-medium">gerade gewählt</span>{/if}
            {#if k.archived_at}<span class="rounded-md bg-warn-soft px-2 py-0.5 text-xs font-medium text-warn">Stillgelegt</span>{/if}
          </div>
          <div class="text-sm break-all text-muted-foreground">Anmeldeseite: <a href={k.anmeldeseite} target="_blank" rel="noopener">{k.anmeldeseite}</a></div>
        </div>
        <div class="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" onclick={() => oeffnen(k)} aria-label="{k.name} umbenennen">Umbenennen</Button>
          {#if k.id !== app.sitzung?.mandant.id && !k.archived_at}
            <Button variant="outline" size="sm" onclick={() => kundeWechseln(k.id)} aria-label="Zu {k.name} wechseln">Wechseln</Button>
          {/if}
          {#if k.first}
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
    {/each}
  </ul>
{/if}

<NewsletterRemove target={removing} onclose={() => (removing = null)} ondone={removed} />

<Dialog.Root bind:open={offen}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={speichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>{kunde ? 'Newsletter umbenennen' : 'Neuer Newsletter'}</Dialog.Title>
        <Dialog.Description>
          {kunde
            ? 'Die Adresse der Anmeldeseite bleibt gleich, damit Links in verschickten Mails weiter gelten.'
            : 'Der Name steht auch in der Adresse der Anmeldeseite.'}
        </Dialog.Description>
      </Dialog.Header>
      <Feld id="kunde-name" titel="Name" fehler={namenFehler}>
        <Input id="kunde-name" autocomplete="off" bind:value={name} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (offen = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !name.trim()}>{kunde ? 'Speichern' : 'Anlegen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
