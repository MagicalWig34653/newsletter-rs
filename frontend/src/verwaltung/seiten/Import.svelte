<script lang="ts">
  import { LoaderCircle } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, zahl } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Meldung from '../Meldung.svelte';

  type Art = 'zip' | 'angemeldet' | 'abgemeldet' | 'bereinigt';
  const ARTEN: { id: Art; titel: string; hinweis: string }[] = [
    { id: 'zip', titel: 'ZIP-Datei aus Mailchimp', hinweis: 'So wählen, wie sie heruntergeladen wurde (nicht entpacken). Enthält alle Kontakte.' },
    { id: 'angemeldet', titel: 'Angemeldete (subscribed)', hinweis: 'Datei „subscribed_…csv“ aus dem Mailchimp-Export' },
    { id: 'abgemeldet', titel: 'Abgemeldete (unsubscribed)', hinweis: 'Datei „unsubscribed_…csv“' },
    { id: 'bereinigt', titel: 'Bereinigte (cleaned)', hinweis: 'Datei „cleaned_…csv“' },
  ];
  const ZONEN = ['Europe/Berlin', 'Europe/Vienna', 'Europe/Zurich', 'UTC'];

  type Hinweis = { datei: string; zeile: number; adresse: string; grund: string };
  type Bericht = {
    gespeichert: boolean;
    dateien: { art: string; datei: string; zeilen: number }[];
    neu: Record<string, number>;
    geaendert: Record<string, number>;
    unveraendert: number;
    doppelte: number;
    ohne_bestaetigungszeit: number;
    aktiv_geblieben: number;
    uebersprungen: Hinweis[];
    leer_gelassen: Hinweis[];
    ausgelassen: string[];
    text: string;
  };

  let dateien = $state<Partial<Record<Art, File>>>({});
  let zeitzone = $state('Europe/Berlin');
  let ohneBestaetigung = $state(false);
  let bericht = $state<Bericht | null>(null);
  let probeOk = $state(false);
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  let echt = $state(false);

  function gewaehlt(art: Art, e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    dateien = { ...dateien, [art]: f };
    probeOk = false;
    bericht = null;
  }

  // Das ZIP ist binär: als Base64 schicken, in Stücken wegen der Argumentgrenze von fromCharCode.
  async function base64(f: File) {
    const b = new Uint8Array(await f.arrayBuffer());
    let s = '';
    for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
    return btoa(s);
  }

  async function lauf(ausfuehren: boolean) {
    laeuft = true;
    echt = ausfuehren;
    fehler = null;
    const liste = await Promise.all(
      (Object.entries(dateien) as [Art, File | undefined][])
        .filter((e): e is [Art, File] => !!e[1])
        .map(async ([art, f]) => ({ art, name: f.name, inhalt: art === 'zip' ? await base64(f) : await f.text() })),
    );
    const r = await anfrage<Bericht>('POST', 'import', { dateien: liste, zeitzone, ohne_bestaetigung_ueberspringen: ohneBestaetigung, ausfuehren });
    laeuft = false;
    if (r.status === 200) {
      bericht = r.daten;
      probeOk = !ausfuehren;
    } else {
      fehler = r.fehler;
      probeOk = false;
    }
  }

  const summe = (m: Record<string, number>) => Object.values(m).reduce((a, b) => a + b, 0);
  const STATUS: Record<string, string> = { pending: 'wartend', subscribed: 'angemeldet', unsubscribed: 'abgemeldet', cleaned: 'bereinigt' };
  const wechsel = (k: string) => k.split(' -> ').map((s) => STATUS[s] ?? s).join(' → ');
  const etwas = $derived(Object.values(dateien).some(Boolean));
  const JE_STATUS = [
    { art: 'angemeldet', status: 'subscribed', titel: 'Angemeldet' },
    { art: 'abgemeldet', status: 'unsubscribed', titel: 'Abgemeldet' },
    { art: 'bereinigt', status: 'cleaned', titel: 'Bereinigt' },
  ];
  const jeStatus = $derived(
    bericht
      ? JE_STATUS.map((z) => ({
          ...z,
          gelesen: summe(Object.fromEntries(bericht!.dateien.filter((d) => d.art === z.art).map((d, i) => [i, d.zeilen]))),
          neu: bericht!.neu[z.status] ?? 0,
          geaendert: summe(Object.fromEntries(Object.entries(bericht!.geaendert).filter(([k]) => k.endsWith(`-> ${z.status}`)))),
        }))
      : [],
  );
</script>

<Kopf titel="Import" text="Adressen aus einem Mailchimp-Export übernehmen. Immer zuerst ein Probelauf, der nichts speichert." />

<div class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]">
  <section class="flex flex-col gap-4 rounded-xl border p-5" aria-labelledby="dateien">
    <h2 id="dateien" class="m-0 text-base">1. Dateien wählen</h2>
    {#snippet feld(a: (typeof ARTEN)[number])}
      <div class="flex flex-col gap-1.5">
        <label for="datei-{a.id}" class="text-sm font-medium">{a.titel}</label>
        <input
          id="datei-{a.id}"
          type="file"
          accept={a.id === 'zip' ? '.zip,application/zip' : '.csv,text/csv'}
          class="block w-full rounded-lg border border-input text-sm file:mr-3 file:h-10 file:border-0 file:border-r file:bg-muted file:px-3 file:text-sm file:font-medium"
          aria-describedby="datei-{a.id}-hinweis"
          onchange={(e) => gewaehlt(a.id, e)}
        />
        <p id="datei-{a.id}-hinweis" class="m-0 text-xs text-muted-foreground">{a.hinweis}</p>
      </div>
    {/snippet}
    {@render feld(ARTEN[0])}
    <details>
      <summary class="cursor-pointer text-sm text-muted-foreground">Stattdessen einzelne CSV-Dateien wählen</summary>
      <div class="mt-3 flex flex-col gap-4">
        <p class="m-0 text-xs text-muted-foreground">Nur nötig, wenn das ZIP schon entpackt ist. Gewählte ZIP- und CSV-Dateien werden zusammen gelesen.</p>
        {#each ARTEN.slice(1) as a (a.id)}{@render feld(a)}{/each}
      </div>
    </details>
    <div class="flex flex-col gap-1.5">
      <label for="zeitzone" class="text-sm font-medium">Zeitzone der Zeitangaben</label>
      <select id="zeitzone" class="feld-auswahl h-10 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={zeitzone} onchange={() => (probeOk = false)}>
        {#each ZONEN as z (z)}<option value={z}>{z}</option>{/each}
      </select>
    </div>
    <label class="flex items-start gap-2.5 text-sm">
      <input type="checkbox" class="mt-1 size-4 accent-[var(--color-brand)]" bind:checked={ohneBestaetigung} onchange={() => (probeOk = false)} />
      <span
        >Angemeldete ohne Bestätigungszeit überspringen
        <span class="block text-xs text-muted-foreground">Bei ihnen fehlt der Zeitpunkt der Bestätigung als Nachweis. Ohne Häkchen werden sie übernommen; wie viele es sind, zeigt der Probelauf.</span></span
      >
    </label>
    <div class="flex flex-wrap gap-2">
      <Button variant={etwas && !probeOk ? 'default' : 'outline'} disabled={laeuft || !etwas} onclick={() => lauf(false)}>{laeuft && !echt ? 'Probelauf läuft …' : 'Probelauf'}</Button>
      <Button variant={probeOk ? 'default' : 'outline'} disabled={laeuft || !probeOk} onclick={() => lauf(true)}>{laeuft && echt ? 'Import läuft …' : 'Import ausführen'}</Button>
    </div>
    {#if !etwas}<p class="m-0 text-xs text-muted-foreground">Zuerst eine Datei wählen.</p>
    {:else if !probeOk}<p class="m-0 text-xs text-muted-foreground">„Import ausführen“ wird nach einem Probelauf mit denselben Dateien möglich.</p>{/if}
  </section>

  <section class="rounded-xl border p-5" aria-labelledby="bericht" aria-live="polite">
    <h2 id="bericht" class="text-base">2. Bericht</h2>
    {#if laeuft}
      <p class="flex items-start gap-2.5 text-sm" role="status">
        <LoaderCircle size={16} class="mt-0.5 shrink-0 animate-spin" aria-hidden="true" />
        {echt ? 'Import läuft … Die Kontakte werden gespeichert.' : 'Probelauf läuft … Die Dateien werden gelesen und mit den gespeicherten Adressen verglichen.'}
      </p>
    {:else if fehler}
      <Meldung>{fehler}</Meldung>
    {:else if !bericht}
      <p class="text-sm text-muted-foreground">Nach dem Probelauf steht hier, was der Import ändern würde. Adressen erscheinen nur gekürzt.</p>
    {:else}
      <Meldung art={bericht.gespeichert ? 'ok' : 'info'}>
        {bericht.gespeichert ? 'Import ausgeführt und gespeichert.' : 'Probelauf: Es wurde nichts gespeichert.'}
      </Meldung>
      <dl class="m-0 mt-4 grid grid-cols-2 gap-4 sm:grid-cols-4">
        <div><dt class="text-xs text-muted-foreground">Gelesen</dt><dd class="m-0 text-xl font-semibold">{zahl(bericht.dateien.reduce((a, d) => a + d.zeilen, 0))}</dd></div>
        <div><dt class="text-xs text-muted-foreground">Neu</dt><dd class="m-0 text-xl font-semibold" data-testid="import-neu">{zahl(summe(bericht.neu))}</dd></div>
        <div><dt class="text-xs text-muted-foreground">Geändert</dt><dd class="m-0 text-xl font-semibold">{zahl(summe(bericht.geaendert))}</dd></div>
        <div><dt class="text-xs text-muted-foreground">Unverändert</dt><dd class="m-0 text-xl font-semibold">{zahl(bericht.unveraendert)}</dd></div>
      </dl>
      <h3 class="mt-5 text-sm">Je Status</h3>
      <table class="mt-1 w-full text-sm tabular-nums">
        <thead>
          <tr class="border-b text-xs text-muted-foreground">
            <th class="py-1.5 text-left font-normal">Status</th>
            <th class="py-1.5 text-right font-normal">In den Dateien</th>
            <th class="py-1.5 text-right font-normal">Neu</th>
            <th class="py-1.5 text-right font-normal">Geändert</th>
          </tr>
        </thead>
        <tbody>
          {#each jeStatus as z (z.status)}
            <tr class="border-b">
              <th class="py-1.5 text-left font-medium">{z.titel}</th>
              <td class="py-1.5 text-right">{zahl(z.gelesen)}</td>
              <td class="py-1.5 text-right">{zahl(z.neu)}</td>
              <td class="py-1.5 text-right">{zahl(z.geaendert)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="mt-2 text-xs text-muted-foreground">Newsletter bekommen nur Angemeldete. Abgemeldete und Bereinigte (unzustellbar) werden gespeichert, damit sie nicht wieder angeschrieben werden.</p>
      <ul class="m-0 mt-2 pl-5 text-sm">
        <li>Angemeldet ohne Bestätigungszeit: {zahl(bericht.ohne_bestaetigungszeit)}</li>
        <li>Doppelte zusammengeführt: {zahl(bericht.doppelte)}</li>
        {#if bericht.aktiv_geblieben}<li>Hier neu angemeldet, deshalb aktiv geblieben: {zahl(bericht.aktiv_geblieben)}</li>{/if}
      </ul>
      {#if Object.keys(bericht.geaendert).length}
        <h3 class="mt-5 text-sm">Änderungen</h3>
        <ul class="m-0 mt-1 pl-5 text-sm [overflow-wrap:anywhere]">
          {#each Object.entries(bericht.geaendert) as [k, v] (k)}<li>{wechsel(k)}: {zahl(v)}</li>{/each}
        </ul>
      {/if}
      {#if bericht.ausgelassen.length}
        <h3 class="mt-5 text-sm">Nicht übernommen</h3>
        <ul class="m-0 mt-1 pl-5 text-sm [overflow-wrap:anywhere]">
          {#each bericht.ausgelassen as d (d)}<li>{d}</li>{/each}
        </ul>
      {/if}
      {#if bericht.uebersprungen.length}
        <h3 class="mt-5 text-sm">Übersprungene Zeilen ({bericht.uebersprungen.length})</h3>
        <ul class="m-0 mt-1 pl-5 text-sm [overflow-wrap:anywhere]">
          {#each bericht.uebersprungen.slice(0, 50) as h, i (i)}<li>{h.datei}, Zeile {h.zeile}: {h.adresse} – {h.grund}</li>{/each}
        </ul>
      {/if}
      <details class="mt-5">
        <summary class="cursor-pointer text-sm font-medium">Bericht als Text</summary>
        <pre class="mt-2 overflow-auto rounded-lg bg-muted p-3 text-xs whitespace-pre-wrap">{bericht.text}</pre>
      </details>
    {/if}
  </section>
</div>
