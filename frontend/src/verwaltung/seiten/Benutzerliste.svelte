<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, datum, href, type Benutzer } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  // Wer mehrere Kunden hat, muss sehen, für welchen er einlädt.
  const kunde = $derived((app.sitzung?.mandanten.length ?? 0) > 1 ? app.sitzung?.mandant.name : null);
  // Beispiele für den Platzhalter (Laden.svelte): nur die Länge zählt, sie erscheinen nie als Text.
  const BEISPIELE: Benutzer[] = [0, 1, 2, 3].map((i) => ({
    id: -i - 1,
    email: 'person@example.test',
    name: 'Beispielperson',
    gesperrt: false,
    removed: false,
    letzte_anmeldung: '2026-12-14T10:00:00',
    angelegt: '2026-12-14T10:00:00',
    eingerichtet: true,
    gruppen: ['Verwaltung'],
    sperrbar: true,
    changeable: true,
    removable: true,
  }));
  let benutzer = $state<Benutzer[] | null>(null);
  let gruppen = $state<string[]>([]);
  // Groups the signed-in person cannot hand out: they stay visible but disabled, each with its reason.
  let locked = $state<Record<string, string>>({});
  let ich = $state(app.sitzung?.benutzer.id ?? 0);
  let fehler = $state<string | null>(null);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);

  let neu = $state(false);
  let neuName = $state('');
  let neuEmail = $state('');
  let neuGruppen = $state<string[]>(['Adresspflege']);
  let neuFehler = $state<Record<string, string>>({});
  let laeuft = $state(false);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ benutzer: Benutzer[]; gruppen: string[]; locked_groups: Record<string, string>; ich: number }>('GET', 'benutzer');
    if (r.status === 200) {
      benutzer = r.daten.benutzer;
      gruppen = r.daten.gruppen;
      locked = r.daten.locked_groups;
      neuGruppen = neuGruppen.filter((g) => !locked[g]);
      ich = r.daten.ich;
    } else fehler = r.fehler;
  }
  onMount(laden);

  async function anlegen(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    neuFehler = {};
    const r = await anfrage('POST', 'benutzer', { name: neuName.trim(), email: neuEmail.trim(), gruppen: neuGruppen });
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      neu = false;
      meldung = {
        art: 'ok',
        text: r.daten.vorhanden
          ? `${neuName.trim()} hatte schon ein Konto und hat jetzt auch hier Zugang. Eine E-Mail sagt Bescheid; angemeldet wird wie bisher.`
          : `${neuName.trim()} ist angelegt und bekommt eine E-Mail mit einem Link zum Einrichten von Passwort oder Passkey (48 Stunden gültig).`,
      };
      neuName = '';
      neuEmail = '';
      await laden();
    } else if (typeof r.daten.feld === 'string') neuFehler = { [r.daten.feld]: r.fehler ?? '' };
    else neuFehler = { allgemein: r.fehler ?? '' };
  }

  function umschalten(liste: string[], g: string, an: boolean) {
    return an ? [...new Set([...liste, g])] : liste.filter((x) => x !== g);
  }
</script>

{#snippet choice(g: string, checked: boolean, set: (an: boolean) => void)}
  <label class="flex items-start gap-2.5 py-1 text-sm {locked[g] ? 'text-muted-foreground' : ''}">
    <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" {checked} disabled={!!locked[g]} onchange={(e) => set(e.currentTarget.checked)} />
    <span>{g}{#if locked[g]}<span class="block text-xs">{locked[g]}</span>{/if}</span>
  </label>
{/snippet}

{#snippet hints(selected: string[])}
  {#if !selected.length}<p class="m-0 mt-2 text-xs text-muted-foreground">Bitte mindestens eine Gruppe wählen.</p>{/if}
{/snippet}

<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
  <h2 class="m-0 text-base">Benutzer</h2>
  <Button onclick={() => { neu = true; neuFehler = {}; }}><Plus size={16} aria-hidden="true" />Benutzer einladen</Button>
</div>

{#if meldung}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

{#snippet karte(b: Benutzer)}
      <li class="flex flex-col gap-3 rounded-xl border p-4">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <strong class="truncate"><span class="laden-wert">{b.name}</span></strong>
              {#if b.id === ich}<span class="rounded-full bg-brand-soft px-2 text-xs font-medium text-brand">Du</span>{/if}
              {#if b.gesperrt}<span class="rounded-full border border-destructive/40 px-2 text-xs font-medium text-destructive">{b.removed ? 'entfernt' : 'gesperrt'}</span>{/if}
              {#if !b.eingerichtet && !b.gesperrt}<span class="rounded-full border border-warn/40 bg-warn-soft px-2 text-xs font-medium text-warn">Einladung offen</span>{/if}
            </div>
            <div class="truncate text-sm text-muted-foreground"><span class="laden-wert">{b.email}</span></div>
          </div>
        </div>
        <div class="text-xs text-muted-foreground">Angelegt <span class="laden-wert">{datum(b.angelegt)}</span> · Letzte Anmeldung <span class="laden-wert">{b.letzte_anmeldung ? datum(b.letzte_anmeldung) : 'noch nie'}</span></div>
        <div class="flex flex-wrap items-center gap-1.5 text-sm">
          {#if b.gesperrt && b.gruppen.length}<span class="text-xs text-muted-foreground">Nach dem Entsperren wieder:</span>{/if}
          {#if b.gruppen.length}
            {#each b.gruppen as g (g)}<span class="laden-wert rounded-md bg-secondary px-2 py-0.5 text-xs font-medium">{g}</span>{/each}
          {:else}
            <span class="text-xs text-muted-foreground">Keine Gruppe – darf nichts</span>
          {/if}
        </div>
        <!-- Every change happens on the person's page: the only way to edit. -->
        <div class="mt-auto">
          <Button variant="outline" size="sm" href={href(`/personen/person/${b.id}`)} aria-label="{b.name} bearbeiten">Bearbeiten</Button>
        </div>
      </li>
{/snippet}

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if !benutzer}
    <Laden form="liste">
      <ul class="m-0 grid list-none items-start gap-3 p-0 md:grid-cols-2">
        {#each BEISPIELE as b (b.id)}{@render karte(b)}{/each}
      </ul>
    </Laden>
  {:else}
    <ul class="m-0 grid list-none items-start gap-3 p-0 md:grid-cols-2">
      {#each benutzer as b (b.id)}
        {@render karte(b)}
      {/each}
    </ul>
  {/if}
</div>

<Dialog.Root bind:open={neu}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={anlegen} novalidate>
      <Dialog.Header>
        <Dialog.Title>Benutzer {kunde ? `für ${kunde} ` : ''}einladen</Dialog.Title>
        <Dialog.Description>{kunde ? `Zugang für den Kunden ${kunde}. ` : ''}Die Person bekommt eine E-Mail mit einem Link, über den sie ein Passwort oder einen Passkey einrichtet (Passkey: Fingerabdruck, Gesichtserkennung oder Geräte-PIN).</Dialog.Description>
      </Dialog.Header>
      <Feld id="neu-name" titel="Name" fehler={neuFehler.name}>
        <Input id="neu-name" autocomplete="off" bind:value={neuName} aria-invalid={neuFehler.name ? 'true' : undefined} />
      </Feld>
      <Feld id="neu-benutzer-email" titel="E-Mail-Adresse" fehler={neuFehler.email}>
        <Input id="neu-benutzer-email" type="email" autocomplete="off" bind:value={neuEmail} aria-invalid={neuFehler.email ? 'true' : undefined} />
      </Feld>
      <fieldset class="m-0 border-0 p-0">
        <legend class="mb-2 text-sm font-medium">Gruppen</legend>
        {#each gruppen as g (g)}
          {@render choice(g, neuGruppen.includes(g), (an) => (neuGruppen = umschalten(neuGruppen, g, an)))}
        {/each}
        {@render hints(neuGruppen)}
      </fieldset>
      {#if neuFehler.allgemein}<Meldung>{neuFehler.allgemein}</Meldung>{/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (neu = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !neuName.trim() || !neuEmail.trim() || !neuGruppen.length}>Einladen</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
