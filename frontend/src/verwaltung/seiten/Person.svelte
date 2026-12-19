<script lang="ts">
  // Eine Person mit allen Kunden (nur für die Verwaltung aller Kunden): Zugang geben, Gruppen setzen,
  // verschieben, entfernen. Den letzten Kunden zu entfernen sperrt den Zugang, mit Rückfrage.
  import { onMount } from 'svelte';
  import { ArrowLeft } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, href, sitzungLaden, type Benutzer } from '../api.svelte';
  import Hinweisseite from './Hinweisseite.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  let { id }: { id: string } = $props();

  type Kunde = { id: number; name: string; mitglied: boolean; gruppen: string[]; gewaehlt: string[] };

  let person = $state<(Benutzer & { superadmin: boolean }) | null>(null);
  let kunden = $state<Kunde[]>([]);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);
  // Angehakte Gruppen je Kunde, solange sie noch nicht gespeichert sind.
  let wahl = $state<Record<number, string[]>>({});

  // Ein Dialog für „Zugang geben“ und „Verschieben“.
  let dialog = $state<{ art: 'hinzufuegen' | 'verschieben'; kunde: Kunde } | null>(null);
  let nach = $state(0);
  let neueGruppen = $state<string[]>([]);
  let entfernenFrage = $state<Kunde | null>(null);

  const bei = $derived(kunden.filter((k) => k.mitglied));
  const ohne = $derived(kunden.filter((k) => !k.mitglied));
  const ich = $derived(person?.id === app.sitzung?.benutzer.id);
  const ziel = $derived(dialog?.art === 'verschieben' ? ohne.find((k) => k.id === nach) : dialog?.kunde);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ person: Benutzer & { superadmin: boolean }; kunden: Kunde[] }>('GET', `personen/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      person = r.daten.person;
      kunden = r.daten.kunden;
      wahl = Object.fromEntries(kunden.map((k) => [k.id, [...k.gewaehlt]]));
      app.detail = person.name;
    } else {
      nichtDa = r.status === 404;
      fehler = r.fehler;
    }
  }
  onMount(() => {
    if (app.sitzung?.superadmin) void laden();
  });

  async function senden(inhalt: Record<string, unknown>, ok: (mail: boolean) => string) {
    laeuft = true;
    meldung = null;
    const r = await anfrage<{ mail?: boolean }>('POST', `personen/${encodeURIComponent(id)}/kunden`, inhalt);
    laeuft = false;
    if (r.abgebrochen) return;
    dialog = null;
    entfernenFrage = null;
    const text = r.status === 200 ? ok(r.daten.mail ?? false) : (r.fehler ?? '');
    meldung = text ? { art: r.status === 200 ? 'ok' : 'fehler', text } : null;
    // Die eigenen Kunden stehen auch im Umschalter.
    await Promise.all([laden(), ich ? sitzungLaden() : null]);
  }

  const mailSatz = (mail: boolean) => (mail ? ' Eine E-Mail sagt Bescheid.' : ' Es ging keine E-Mail raus.');

  function oeffnen(art: 'hinzufuegen' | 'verschieben', kunde: Kunde) {
    dialog = { art, kunde };
    nach = art === 'verschieben' ? (ohne[0]?.id ?? 0) : kunde.id;
    neueGruppen = [];
  }

  function zielWaehlen(v: number) {
    nach = v;
    // Jeder Kunde hat eigene Gruppen.
    neueGruppen = [];
  }

  function speichernNeu(e: SubmitEvent) {
    e.preventDefault();
    if (!dialog || !person || !ziel) return;
    const name = person.name;
    const zielName = ziel.name;
    const von = dialog.kunde;
    if (dialog.art === 'hinzufuegen') {
      void senden({ aktion: 'hinzufuegen', kunde: von.id, gruppen: neueGruppen }, (mail) => `${name} hat jetzt Zugang bei ${zielName}.${mailSatz(mail)}`);
    } else {
      void senden({ aktion: 'verschieben', kunde: von.id, nach: ziel.id, gruppen: neueGruppen }, (mail) => `${name} ist von ${von.name} zu ${zielName} verschoben.${mailSatz(mail)}`);
    }
  }

  function entfernen(k: Kunde) {
    if (!person) return;
    const name = person.name;
    const letzter = bei.length === 1;
    void senden({ aktion: 'entfernen', kunde: k.id, sperren: letzter }, // Beim Sperren sagt es schon der Hinweis auf der Seite.
      () => (letzter ? '' : `${name} hat keinen Zugang mehr bei ${k.name}.`));
  }

  const geaendert = (k: Kunde) => [...(wahl[k.id] ?? [])].sort().join('\n') !== [...k.gewaehlt].sort().join('\n');

  function umschalten(liste: string[], g: string, an: boolean) {
    return an ? [...new Set([...liste, g])] : liste.filter((x) => x !== g);
  }
</script>

{#snippet haken(gruppen: string[], gewaehlt: string[], setzen: (w: string[]) => void)}
  <div class="flex flex-wrap gap-x-5">
    {#each gruppen as g (g)}
      <label class="flex min-h-9 items-center gap-2.5 text-sm">
        <input type="checkbox" class="size-4 accent-[var(--color-brand)]" checked={gewaehlt.includes(g)} onchange={(e) => setzen(umschalten(gewaehlt, g, e.currentTarget.checked))} />{g}
      </label>
    {/each}
  </div>
{/snippet}

{#if !app.sitzung?.superadmin}
  <Hinweisseite titel="Nicht freigegeben" text="Diese Seite ist nur für die Verwaltung aller Kunden." />
{:else}
  <a class="mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/personen')}><ArrowLeft size={16} aria-hidden="true" />Alle Benutzer</a>

  {#if fehler}
    <Ladefehler text={nichtDa ? 'Diese Person gibt es nicht.' : fehler} erneut={laden} endgueltig={nichtDa} />
  {:else if !person}
    <h1 class="mb-6">Person</h1>
    <Laden form="liste" />
  {:else}
    <div class="mb-6 min-w-0">
      <h1 class="break-words">{person.name}</h1>
      <p class="m-0 break-all text-muted-foreground">{person.email}</p>
      <div class="mt-2 flex flex-wrap gap-2 empty:mt-0">
        {#if ich}<span class="rounded-full bg-brand-soft px-2 text-xs font-medium text-brand">Du</span>{/if}
        {#if person.gesperrt}<span class="rounded-full border border-destructive/40 px-2 text-xs font-medium text-destructive">gesperrt</span>{/if}
        {#if !person.eingerichtet}<span class="rounded-full border border-warn/40 bg-warn-soft px-2 text-xs font-medium text-warn">Einladung offen</span>{/if}
        {#if person.superadmin}<span class="rounded-full border px-2 text-xs font-medium text-muted-foreground">verwaltet alle Kunden</span>{/if}
      </div>
    </div>

    {#if meldung}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

    {#if person.gesperrt}
      <div class="mb-4">
        <Meldung art="warnung">
          <p class="m-0">Der Zugang ist gesperrt: {person.name} kann sich nicht anmelden. Die Zuordnung bleibt, bis Sie entsperren.</p>
          <Button class="mt-2" variant="outline" size="sm" disabled={laeuft} onclick={() => senden({ aktion: 'entsperren' }, () => `${person!.name} ist entsperrt.`)}>Entsperren</Button>
        </Meldung>
      </div>
    {/if}
    {#if person.superadmin}
      <p class="mb-4 text-sm text-muted-foreground">Darf bei jedem Kunden alles, auch ohne Zugang oder Gruppe dort.</p>
    {/if}

    <h2 class="text-base">Kunden</h2>
    <ul class="m-0 grid list-none items-start gap-3 p-0 lg:grid-cols-2">
      {#each kunden as k (k.id)}
        <li class="flex flex-col gap-3 rounded-xl border p-4 {k.mitglied ? '' : 'bg-muted/40'}" aria-label={k.name}>
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h3 class="m-0 min-w-0 text-sm font-semibold break-words">{k.name}</h3>
            {#if k.mitglied}
              <span class="rounded-full border border-ok/40 px-2 text-xs font-medium text-ok">hat Zugang</span>
            {:else}
              <span class="rounded-full border px-2 text-xs font-medium text-muted-foreground">kein Zugang</span>
            {/if}
          </div>
          {#if k.mitglied}
            <fieldset class="m-0 border-0 p-0">
              <legend class="mb-1 text-xs text-muted-foreground">Gruppen bei {k.name}</legend>
              {@render haken(k.gruppen, wahl[k.id] ?? [], (w) => (wahl[k.id] = w))}
              {#if !(wahl[k.id] ?? []).length && !person.superadmin}
                <p class="m-0 text-xs text-muted-foreground">Keine Gruppe – darf hier nichts.</p>
              {/if}
            </fieldset>
            <div class="flex flex-wrap gap-2">
              {#if geaendert(k)}
                <Button size="sm" disabled={laeuft} onclick={() => senden({ aktion: 'gruppen', kunde: k.id, gruppen: wahl[k.id] }, () => `Gruppen bei ${k.name} gespeichert.`)} aria-label="Gruppen bei {k.name} speichern">Gruppen speichern</Button>
              {/if}
              {#if ohne.length}
                <Button variant="outline" size="sm" disabled={laeuft} onclick={() => oeffnen('verschieben', k)} aria-label="Von {k.name} verschieben">Verschieben</Button>
              {/if}
              {#if bei.length > 1 || (!person.gesperrt && !ich)}
                <Button variant="destructive" size="sm" disabled={laeuft} onclick={() => (entfernenFrage = k)} aria-label="Bei {k.name} entfernen">Entfernen</Button>
              {/if}
            </div>
            {#if bei.length === 1 && ich}
              <p class="m-0 text-xs text-muted-foreground">Entfernen nicht möglich: Es ist Ihr letzter Kunde.</p>
            {/if}
          {:else}
            <div>
              <Button variant="outline" size="sm" disabled={laeuft} onclick={() => oeffnen('hinzufuegen', k)} aria-label="Zugang bei {k.name} geben">Zugang geben</Button>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
{/if}

<Dialog.Root open={dialog !== null} onOpenChange={(o) => { if (!o) dialog = null; }}>
  <Dialog.Content class="max-h-[90dvh] overflow-y-auto sm:max-w-md">
    {#if dialog && person}
      <form class="grid gap-4" onsubmit={speichernNeu}>
        <Dialog.Header>
          <Dialog.Title>{dialog.art === 'hinzufuegen' ? `Zugang bei ${dialog.kunde.name} geben` : `${person.name} verschieben`}</Dialog.Title>
          <Dialog.Description>
            {dialog.art === 'hinzufuegen'
              ? `${person.name} kommt zusätzlich zu diesem Kunden dazu.`
              : `Der Zugang bei ${dialog.kunde.name} endet, die Gruppen dort entfallen.`}
          </Dialog.Description>
        </Dialog.Header>
        {#if dialog.art === 'verschieben'}
          <label class="grid gap-1.5 text-sm font-medium">
            Neuer Kunde
            <select class="feld-auswahl h-10 rounded-lg border border-input bg-transparent px-3 text-sm font-normal dark:bg-input/30" value={nach} onchange={(e) => zielWaehlen(Number(e.currentTarget.value))}>
              {#each ohne as k (k.id)}<option value={k.id}>{k.name}</option>{/each}
            </select>
          </label>
        {/if}
        <fieldset class="m-0 border-0 p-0">
          <legend class="mb-1 text-sm font-medium">Gruppen bei {ziel?.name}</legend>
          {@render haken(ziel?.gruppen ?? [], neueGruppen, (w) => (neueGruppen = w))}
          {#if !neueGruppen.length && !person.superadmin}
            <p class="m-0 text-xs text-muted-foreground">Ohne Gruppe darf die Person dort nichts.</p>
          {/if}
        </fieldset>
        <Dialog.Footer>
          <Button type="button" variant="outline" onclick={() => (dialog = null)}>Abbrechen</Button>
          <Button type="submit" disabled={laeuft || !ziel}>{dialog.art === 'hinzufuegen' ? 'Zugang geben' : 'Verschieben'}</Button>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={entfernenFrage !== null} onOpenChange={(o) => { if (!o) entfernenFrage = null; }}>
  <Dialog.Content class="sm:max-w-md">
    {#if entfernenFrage && person}
      <Dialog.Header>
        <Dialog.Title>{bei.length === 1 ? `Zugang von ${person.name} sperren?` : `Bei ${entfernenFrage.name} entfernen?`}</Dialog.Title>
        <Dialog.Description>
          {bei.length === 1
            ? `${entfernenFrage.name} ist der letzte Kunde. Ihn zu entfernen sperrt den Zugang: ${person.name} wird sofort abgemeldet und kann sich nicht mehr anmelden, auch nicht über den Assistenten. Entsperren geht jederzeit.`
            : `${person.name} sieht ${entfernenFrage.name} danach nicht mehr. Die Gruppen dort entfallen.`}
        </Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button variant="outline" onclick={() => (entfernenFrage = null)}>Abbrechen</Button>
        <Button variant="destructive" disabled={laeuft} onclick={() => entfernenFrage && entfernen(entfernenFrage)}>{bei.length === 1 ? 'Zugang sperren' : 'Entfernen'}</Button>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>
