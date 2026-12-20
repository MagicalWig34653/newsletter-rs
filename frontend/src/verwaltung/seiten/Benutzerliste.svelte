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
  // Beispiele für den Platzhalter (Laden.svelte): nur die Länge zählt, sie erscheinen nie als Text. Die erste Karte ist die
  // eigene (mit „Du“, ohne Einrichtungs-Knopf, gesperrtem Sperren-Knopf und dem Hinweis dazu), die übrigen sind die
  // anderer Personen: So hoch sind die Karten später, auch wenn die Knöpfe je nach Breite umbrechen.
  const BEISPIELE = $derived<Benutzer[]>(
    [0, 1, 2, 3].map((i) => ({
      id: i === 0 ? (app.sitzung?.benutzer.id ?? -1) : -i - 1,
      email: 'person@example.test',
      name: 'Beispielperson',
      gesperrt: false,
      removed: false,
      letzte_anmeldung: '2026-12-14T10:00:00',
      angelegt: '2026-12-14T10:00:00',
      eingerichtet: true,
      gruppen: ['Verwaltung'],
      sperrbar: i !== 0,
      changeable: true,
      removable: i !== 0,
      sperr_grund: i === 0 ? 'Sich selbst kann man nicht sperren.' : undefined,
    })),
  );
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

  let bearbeiten = $state<Benutzer | null>(null);
  let wahl = $state<string[]>([]);
  let sperrFrage = $state<Benutzer | null>(null);
  let removeFrage = $state<Benutzer | null>(null);
  const customer = $derived(app.sitzung?.mandant.name ?? 'diesem Kunden');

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

  async function gruppenSpeichern() {
    if (!bearbeiten) return;
    laeuft = true;
    const r = await anfrage('POST', `benutzer/${bearbeiten.id}/gruppen`, { gruppen: wahl });
    laeuft = false;
    const name = bearbeiten.name;
    bearbeiten = null;
    meldung = r.status === 200 ? { art: 'ok', text: `Gruppen von ${name} gespeichert.` } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
  }

  async function linkSchicken(b: Benutzer) {
    laeuft = true;
    const r = await anfrage('POST', `benutzer/${b.id}/link`);
    laeuft = false;
    if (r.abgebrochen) return;
    meldung =
      r.status === 200
        ? { art: 'ok', text: `${b.name} bekommt eine E-Mail mit einem neuen Link für Passwort oder Passkey (48 Stunden gültig).` }
        : { art: 'fehler', text: r.fehler ?? '' };
  }

  async function sperren(b: Benutzer, an: boolean) {
    laeuft = true;
    const r = await anfrage('POST', `benutzer/${b.id}/${an ? 'sperren' : 'entsperren'}`);
    laeuft = false;
    sperrFrage = null;
    meldung = r.status === 200 ? { art: 'ok', text: an ? `${b.name} ist gesperrt und sofort abgemeldet.` : `${b.name} ist entsperrt.` } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
  }

  async function remove(b: Benutzer) {
    laeuft = true;
    const r = await anfrage('POST', `benutzer/${b.id}/remove`);
    laeuft = false;
    removeFrage = null;
    if (r.abgebrochen) return;
    meldung = r.status === 200 ? { art: 'ok', text: `${b.name} hat keinen Zugang mehr zu ${customer}.` } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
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

<!-- Both buttons take the access away; this says when to use which. -->
{#if !app.sitzung?.superadmin}
  <p class="m-0 mb-4 text-sm text-muted-foreground"><strong class="font-medium text-foreground">Sperren</strong> ist eine Pause, zum Beispiel bei einem verlorenen Handy: Die Person bleibt im Team. <strong class="font-medium text-foreground">Entfernen</strong> heißt: Sie gehört nicht mehr zu {customer}.</p>
{/if}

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
        <div class="mt-auto flex flex-wrap gap-2">
          <!-- Who manages all customers changes groups on the person's page, together with the customers. -->
          {#if app.sitzung?.superadmin}
            <Button variant="outline" size="sm" href={href(`/personen/person/${b.id}`)} aria-label="Kunden und Gruppen von {b.name}">Kunden und Gruppen</Button>
          {:else}
            <Button variant="outline" size="sm" disabled={b.changeable === false} onclick={() => { bearbeiten = b; wahl = [...b.gruppen]; }} aria-label="Gruppen von {b.name} ändern">Gruppen ändern</Button>
          {/if}
          {#if !b.gesperrt && b.id !== ich}
            <Button variant="outline" size="sm" disabled={laeuft || b.changeable === false} onclick={() => linkSchicken(b)} aria-label="{b.name} einen neuen Einrichtungslink schicken">{b.eingerichtet ? 'Neuen Einrichtungslink schicken' : 'Einladung erneut schicken'}</Button>
          {/if}
          {#if b.gesperrt}
            <Button variant="outline" size="sm" disabled={laeuft || b.changeable === false} onclick={() => sperren(b, false)} aria-label="{b.name} entsperren">Entsperren</Button>
          {:else if b.sperrbar === false}
            <Button variant="destructive" size="sm" disabled aria-label="{b.name} sperren" aria-describedby="sperr-grund-{b.id}">Sperren</Button>
          {:else}
            <Button variant="destructive" size="sm" onclick={() => (sperrFrage = b)} aria-label="{b.name} sperren">Sperren</Button>
          {/if}
          {#if b.id !== ich && !app.sitzung?.superadmin}
            <Button variant="destructive" size="sm" disabled={laeuft || !b.removable} onclick={() => (removeFrage = b)} aria-label="{b.name} entfernen" aria-describedby={b.removed ? `state-${b.id}` : undefined}>Entfernen</Button>
          {/if}
        </div>
        {#if b.changeable === false}
          <p class="m-0 rounded-md bg-muted px-3 py-2 text-xs">{b.name} darf mehr als Sie. Ändern, sperren oder entfernen kann das nur, wer mindestens so viel darf.</p>
        {/if}
        {#if b.gesperrt && b.changeable !== false}
          <p id="state-{b.id}" class="m-0 rounded-md bg-muted px-3 py-2 text-xs">
            {#if b.removed}
              {b.name} ist entfernt und kann sich nicht mehr anmelden. „Entfernen“ ist deshalb grau. „Entsperren“ gibt den Zugang zurück.
            {:else}
              {b.name} ist gesperrt und kann sich nicht anmelden. „Entsperren“ hebt die Pause auf.
            {/if}
          </p>
        {/if}
        {#if !b.gesperrt && b.changeable !== false && b.sperrbar === false && b.sperr_grund}
          <p id="sperr-grund-{b.id}" class="m-0 text-xs text-muted-foreground">Sperren nicht möglich: {b.sperr_grund}</p>
        {/if}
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

<Dialog.Root open={bearbeiten !== null} onOpenChange={(o) => { if (!o) bearbeiten = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Gruppen von {bearbeiten?.name}</Dialog.Title>
      <Dialog.Description>Die Rechte ergeben sich aus den Gruppen.</Dialog.Description>
    </Dialog.Header>
    <fieldset class="m-0 border-0 p-0">
      <legend class="sr-only">Gruppen</legend>
      {#each gruppen as g (g)}
        {@render choice(g, wahl.includes(g), (an) => (wahl = umschalten(wahl, g, an)))}
      {/each}
      {@render hints(wahl)}
    </fieldset>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (bearbeiten = null)}>Abbrechen</Button>
      <Button disabled={laeuft || !wahl.length} onclick={gruppenSpeichern}>Speichern</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={sperrFrage !== null} onOpenChange={(o) => { if (!o) sperrFrage = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{sperrFrage?.name} sperren?</Dialog.Title>
      <Dialog.Description>Die Person wird sofort abgemeldet und kann sich nicht mehr anmelden, auch nicht über den Assistenten. Sie bleibt im Team und steht als „gesperrt“ in der Liste. Entsperren geht jederzeit.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (sperrFrage = null)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={() => sperrFrage && sperren(sperrFrage, true)}>Sperren</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={removeFrage !== null} onOpenChange={(o) => { if (!o) removeFrage = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>{removeFrage?.name} bei {customer} entfernen?</Dialog.Title>
      <Dialog.Description>{removeFrage?.name} gehört dann nicht mehr zu {customer} und kann dort nichts mehr ansehen oder ändern. Hat die Person keinen anderen Kunden, steht sie als „entfernt“ in der Liste und kann sich nicht mehr anmelden; „Entsperren“ gibt den Zugang zurück.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (removeFrage = null)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={() => removeFrage && remove(removeFrage)}>Entfernen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
