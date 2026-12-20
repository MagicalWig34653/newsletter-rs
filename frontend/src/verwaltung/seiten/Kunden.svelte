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

  type Kunde = { id: number; name: string; anmeldeseite: string };
  let kunden = $state<Kunde[] | null>(null);
  let fehler = $state<string | null>(null);
  let meldung = $state<string | null>(null);
  let laeuft = $state(false);

  // Ein Dialog für „Neuer Kunde“ (kunde = null) und „Umbenennen“.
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
      : `${neu} ist angelegt und versendet über den Standard-Mailserver. Einen anderen weisen Sie unter „Mailserver“ zu.`;
    // Der Umschalter in der Leiste zeigt den neuen Stand.
    await Promise.all([laden(), sitzungLaden()]);
  }
</script>

<Kopf titel="Kunden" text="Jeder Kunde hat eigene Empfänger, Newsletter, Mailserver, Personen und eine eigene Anmeldeseite.">
  {#snippet aktionen()}
    <Button onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neuer Kunde</Button>
  {/snippet}
</Kopf>

{#if meldung}<div class="mb-4"><Meldung art="ok">{meldung}</Meldung></div>{/if}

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
          </div>
          <div class="text-sm break-all text-muted-foreground">Anmeldeseite: <a href={k.anmeldeseite} target="_blank" rel="noopener">{k.anmeldeseite}</a></div>
        </div>
        <div class="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" onclick={() => oeffnen(k)} aria-label="{k.name} umbenennen">Umbenennen</Button>
          {#if k.id !== app.sitzung?.mandant.id}
            <Button variant="outline" size="sm" onclick={() => kundeWechseln(k.id)} aria-label="Zu {k.name} wechseln">Wechseln</Button>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
{/if}

<Dialog.Root bind:open={offen}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={speichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>{kunde ? 'Kunde umbenennen' : 'Neuer Kunde'}</Dialog.Title>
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
