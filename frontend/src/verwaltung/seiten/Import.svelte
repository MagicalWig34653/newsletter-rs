<script lang="ts">
  import { LoaderCircle } from '@lucide/svelte';
  import { Button, buttonVariants } from '$lib/components/ui/button';
  import { anfrage, zahl } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Meldung from '../Meldung.svelte';

  type Art = 'zip' | 'angemeldet' | 'abgemeldet' | 'bereinigt';
  // Mailchimp names the files in English; the hint says which file belongs where.
  const ARTEN: { id: Art; titel: string; hinweis: string }[] = [
    { id: 'zip', titel: 'ZIP-Datei aus Mailchimp', hinweis: 'So wählen, wie sie heruntergeladen wurde (nicht entpacken). Enthält alle Kontakte.' },
    { id: 'angemeldet', titel: 'Angemeldete', hinweis: 'Im Mailchimp-Export die Datei, deren Name mit „subscribed“ beginnt.' },
    { id: 'abgemeldet', titel: 'Abgemeldete', hinweis: 'Die Datei, deren Name mit „unsubscribed“ beginnt.' },
    { id: 'bereinigt', titel: 'Nicht mehr erreichbare', hinweis: 'Die Datei, deren Name mit „cleaned“ beginnt (Mailchimp hat diese Adressen aussortiert).' },
  ];
  const ZONEN = [
    { id: 'Europe/Berlin', titel: 'Deutschland' },
    { id: 'Europe/Vienna', titel: 'Österreich' },
    { id: 'Europe/Zurich', titel: 'Schweiz' },
    { id: 'UTC', titel: 'Weltzeit (UTC)' },
  ];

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
    tags: { name: string; people: number; added: number; created: boolean; blocked: string | null }[];
    fields: { column: string; people: number }[];
    ignored_columns: string[];
    supplemented: number;
    domain_doubts: Hinweis[];
    domains_unchecked: number;
    text: string;
  };

  let dateien = $state<Partial<Record<Art, File>>>({});
  let zeitzone = $state('Europe/Berlin');
  let ohneBestaetigung = $state(false);
  let bericht = $state<Bericht | null>(null);
  let probeOk = $state(false);
  const NO_MAIL_NOTICE = 'Beim Import werden keine Mails verschickt. Schon freigegebene Newsletter gehen nicht an die neuen Kontakte.';
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  let echt = $state(false);

  function gewaehlt(art: Art, e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    dateien = { ...dateien, [art]: f };
    probeOk = false;
    bericht = null;
  }

  // The ZIP is binary: send as Base64, in pieces because of the argument limit of fromCharCode.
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
  const STATUS: Record<string, string> = { pending: 'wartend', subscribed: 'angemeldet', unsubscribed: 'abgemeldet', cleaned: 'dauerhaft ausgeschlossen' };
  const wechsel = (k: string) => k.split(' -> ').map((s) => STATUS[s] ?? s).join(' → ');
  const gelesen = $derived(bericht ? bericht.dateien.reduce((a, d) => a + d.zeilen, 0) : 0);
  // Every line read ends up in exactly one item; the sum gives „gelesen“.
  const posten = $derived<[string, number, string][]>(
    bericht
      ? [
          ['Neu', summe(bericht.neu), bericht.gespeichert ? 'sind hinzugekommen' : 'kommen hinzu'],
          ['Geändert', summe(bericht.geaendert), bericht.gespeichert ? 'Stand angepasst' : 'Stand wird angepasst'],
          ['Unverändert', bericht.unveraendert, 'Status bleibt'],
          ['Doppelt', bericht.doppelte, 'dieselbe Adresse mehrmals, einmal gezählt'],
          ['Übersprungen', bericht.uebersprungen.length, 'unten mit Grund'],
        ]
      : [],
  );
  const etwas = $derived(Object.values(dateien).some(Boolean));
  const JE_STATUS = [
    { art: 'angemeldet', status: 'subscribed', titel: 'Angemeldet' },
    { art: 'abgemeldet', status: 'unsubscribed', titel: 'Abgemeldet' },
    { art: 'bereinigt', status: 'cleaned', titel: 'Nicht mehr erreichbar' },
  ];
  // Column names from Mailchimp in everyday language.
  const ANGABEN: Record<string, string> = {
    OPTIN_TIME: 'Zeitpunkt der Anmeldung',
    OPTIN_IP: 'IP-Adresse bei der Anmeldung',
    CONFIRM_TIME: 'Zeitpunkt der Bestätigung',
    CONFIRM_IP: 'IP-Adresse bei der Bestätigung',
    UNSUB_TIME: 'Zeitpunkt der Abmeldung',
    CLEAN_TIME: 'Seit wann nicht mehr erreichbar',
  };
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

<Kopf titel="Import" text={`Adressen und Tags aus einem Mailchimp-Export übernehmen. Immer zuerst ein Probelauf, der nichts speichert. ${NO_MAIL_NOTICE}`} />

<div class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]">
  <section class="flex flex-col gap-4 rounded-xl border p-5" aria-labelledby="dateien">
    <h2 id="dateien" class="m-0 text-base">1. Dateien wählen</h2>
    {#snippet feld(a: (typeof ARTEN)[number])}
      <div class="flex flex-col gap-1.5">
        <span id="datei-{a.id}-titel" class="text-sm font-medium">{a.titel}</span>
        <!-- Own button instead of the browser's label („Choose File“): always German. -->
        <div class="flex min-w-0 items-center gap-3 rounded-full border border-input p-1 pr-3">
          <input
            id="datei-{a.id}"
            type="file"
            accept={a.id === 'zip' ? '.zip,application/zip' : '.csv,text/csv'}
            class="peer sr-only"
            aria-labelledby="datei-{a.id}-titel"
            aria-describedby="datei-{a.id}-name datei-{a.id}-hinweis"
            onchange={(e) => gewaehlt(a.id, e)}
          />
          <label
            for="datei-{a.id}"
            class="{buttonVariants({ variant: a.id === 'zip' && !etwas ? 'default' : 'outline' })} shrink-0 cursor-pointer peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-ring"
            >Datei wählen</label
          >
          <span id="datei-{a.id}-name" class="min-w-0 text-sm {dateien[a.id] ? '' : 'text-muted-foreground'}">{dateien[a.id]?.name ?? 'Keine Datei gewählt'}</span>
        </div>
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
      <label for="zeitzone" class="text-sm font-medium">Uhrzeiten in den Dateien gelten für</label>
      <select id="zeitzone" class="feld-auswahl h-10 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={zeitzone} onchange={() => (probeOk = false)} aria-describedby="zeitzone-hinweis">
        {#each ZONEN as z (z.id)}<option value={z.id}>{z.titel}</option>{/each}
      </select>
      <p id="zeitzone-hinweis" class="m-0 text-xs text-muted-foreground">Mailchimp schreibt die Uhrzeit der Anmeldung ohne Angabe des Landes. Für eine Praxis in Deutschland stimmt „Deutschland“.</p>
    </div>
    <label class="flex items-start gap-2.5 text-sm">
      <input type="checkbox" class="mt-1 size-4 accent-[var(--color-brand)]" bind:checked={ohneBestaetigung} onchange={() => (probeOk = false)} aria-describedby="ohne-hinweis" />
      <span>
        Angemeldete ohne Nachweis der Bestätigung weglassen
        <span id="ohne-hinweis" class="block text-xs text-muted-foreground">Bei manchen Angemeldeten fehlt in Mailchimp der Zeitpunkt, an dem sie ihre Anmeldung per E-Mail bestätigt haben. Ohne Haken werden sie trotzdem übernommen.</span>
      </span>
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
      {#if !bericht.gespeichert}<p class="mt-3 mb-0 text-sm">{NO_MAIL_NOTICE}</p>{/if}
      <p class="mt-4 mb-2 text-sm">
        <strong data-testid="import-gelesen">{zahl(gelesen)}</strong> Zeilen gelesen. Davon:
      </p>
      <dl class="m-0 grid grid-cols-2 gap-4 sm:grid-cols-3" data-testid="import-posten">
        {#each posten as [titel, n, hinweis] (titel)}
          <div>
            <dt class="text-xs text-muted-foreground">{titel}</dt>
            <dd class="m-0 text-xl font-semibold" data-testid="import-{titel.toLowerCase().replace(/\s+/g, '-')}">{zahl(n)}</dd>
            <dd class="m-0 text-xs text-muted-foreground">{hinweis}</dd>
          </div>
        {/each}
      </dl>
      {#if bericht.supplemented}
        <p class="mt-3 mb-0 text-sm" data-testid="import-ergaenzt">
          {bericht.gespeichert ? 'Außerdem ergänzt' : 'Außerdem wird ergänzt'}: Tags oder fehlende Nachweise bei {zahl(bericht.supplemented)} {bericht.supplemented === 1 ? 'vorhandenen Person' : 'vorhandenen Personen'}.
        </p>
      {/if}
      {#if bericht.tags.length}
        <h3 class="mt-5 text-sm">Tags</h3>
        <table class="mt-1 w-full text-sm tabular-nums" data-testid="import-tags">
          <thead>
            <tr class="border-b text-xs text-muted-foreground">
              <th class="py-1.5 text-left font-normal">Tag</th>
              <th class="py-1.5 pl-2 text-right font-normal">Personen in den Dateien</th>
              <th class="py-1.5 pl-2 text-right font-normal">{bericht.gespeichert ? 'Neu gesetzt' : 'Wird neu gesetzt'}</th>
            </tr>
          </thead>
          <tbody>
            {#each bericht.tags as t (t.name)}
              <tr class="border-b">
                <th class="py-1.5 text-left font-medium [overflow-wrap:anywhere]">
                  {t.name}
                  {#if t.created && !t.blocked}<span class="ml-1 rounded-sm bg-muted px-2 py-0.5 text-xs font-normal whitespace-nowrap">{bericht.gespeichert ? 'neu angelegt' : 'wird angelegt'}</span>{/if}
                  {#if t.blocked}<span class="block text-xs font-normal text-muted-foreground">{bericht.gespeichert ? 'Wurde' : 'Wird'} {t.blocked}.</span>{/if}
                </th>
                <td class="py-1.5 pl-2 text-right align-top">{zahl(t.people)}</td>
                <td class="py-1.5 pl-2 text-right align-top">{zahl(t.added)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        <p class="mt-2 mb-0 text-xs text-muted-foreground">Importierte Tags zählen beim Versand: Ein Versand an einen Tag erreicht alle angemeldeten Personen mit diesem Tag. Abgemeldete und nicht mehr Erreichbare bekommen keine Tags.</p>
      {/if}
      {#if bericht.fields.length}
        <h3 class="mt-5 text-sm">Übernommene Angaben</h3>
        <ul class="m-0 mt-1 pl-5 text-sm" data-testid="import-angaben">
          {#each bericht.fields as f (f.column)}<li>{ANGABEN[f.column] ?? f.column}: {zahl(f.people)} {f.people === 1 ? 'Person' : 'Personen'}</li>{/each}
        </ul>
      {/if}
      {#if bericht.ignored_columns.length}
        <h3 class="mt-5 text-sm">Nicht übernommene Spalten</h3>
        <p class="m-0 mt-1 text-sm [overflow-wrap:anywhere]" data-testid="import-ignoriert">{bericht.ignored_columns.join(', ')}</p>
        <p class="m-0 mt-1 text-xs text-muted-foreground">So heißen die Spalten in Mailchimp. Dafür gibt es hier kein Feld.</p>
      {/if}
      <h3 class="mt-5 text-sm">Je Status</h3>
      <table class="mt-1 w-full text-sm tabular-nums">
        <thead>
          <tr class="border-b text-xs text-muted-foreground">
            <th class="py-1.5 text-left font-normal">Status</th>
            <th class="py-1.5 pl-2 text-right font-normal">In den Dateien</th>
            <th class="py-1.5 pl-2 text-right font-normal">Neu</th>
            <th class="py-1.5 pl-2 text-right font-normal">Geändert</th>
          </tr>
        </thead>
        <tbody>
          {#each jeStatus as z (z.status)}
            <tr class="border-b">
              <th class="py-1.5 text-left font-medium">{z.titel}</th>
              <td class="py-1.5 pl-2 text-right">{zahl(z.gelesen)}</td>
              <td class="py-1.5 pl-2 text-right">{zahl(z.neu)}</td>
              <td class="py-1.5 pl-2 text-right">{zahl(z.geaendert)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="mt-2 text-xs text-muted-foreground">Newsletter bekommen nur Angemeldete. Abgemeldete und nicht mehr Erreichbare werden gespeichert, damit sie nicht wieder angeschrieben werden.</p>
      {#if bericht.ohne_bestaetigungszeit}
        <p class="mt-4 mb-0 text-sm" data-testid="import-ohne-bestaetigung">
          {zahl(bericht.ohne_bestaetigungszeit)}
          {#if bericht.ohne_bestaetigungszeit === 1}
            angemeldete Person hat in Mailchimp keinen Nachweis der Bestätigung{ohneBestaetigung ? ' und wird weggelassen (unter „Übersprungen“).' : '; sie ist oben mitgezählt und wird übernommen.'}
          {:else}
            Angemeldete haben in Mailchimp keinen Nachweis der Bestätigung{ohneBestaetigung ? ' und werden weggelassen (unter „Übersprungen“).' : '; sie sind oben mitgezählt und werden übernommen.'}
          {/if}
        </p>
      {/if}
      {#if bericht.aktiv_geblieben}<p class="mt-2 mb-0 text-sm">Hier neu angemeldet, deshalb aktiv geblieben: {zahl(bericht.aktiv_geblieben)}</p>{/if}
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
      {#if bericht.domain_doubts.length}
        <div class="mt-5" data-testid="import-domains">
          <Meldung art="warnung">
            <h3 class="m-0 text-sm font-semibold">Schreibweise prüfen ({zahl(bericht.domain_doubts.length)})</h3>
            <p class="m-0 mt-1 text-sm">
              Mails an diese Adressen kommen vermutlich nicht an. Sie {bericht.gespeichert ? 'wurden trotzdem übernommen' : 'werden trotzdem übernommen'}.
            </p>
            <ul class="m-0 mt-2 list-disc pl-5 text-sm [overflow-wrap:anywhere] [&>li+li]:mt-2">
              {#each bericht.domain_doubts.slice(0, 50) as h, i (i)}<li>{h.datei}, Zeile {h.zeile}: {h.adresse} – {h.grund}</li>{/each}
            </ul>
            {#if bericht.domain_doubts.length > 50}<p class="m-0 mt-1 text-sm">Und {zahl(bericht.domain_doubts.length - 50)} weitere.</p>{/if}
          </Meldung>
        </div>
      {/if}
      {#if bericht.domains_unchecked}
        <p class="mt-3 mb-0 text-sm">Für {zahl(bericht.domains_unchecked)} {bericht.domains_unchecked === 1 ? 'Domain' : 'Domains'} reichte die Zeit zum Prüfen nicht.</p>
      {/if}
      {#if bericht.uebersprungen.length}
        <h3 class="mt-5 text-sm">Übersprungene Zeilen ({bericht.uebersprungen.length})</h3>
        <ul class="m-0 mt-1 pl-5 text-sm [overflow-wrap:anywhere]">
          {#each bericht.uebersprungen.slice(0, 50) as h, i (i)}<li>{h.datei}, Zeile {h.zeile}: {h.adresse} – {h.grund}</li>{/each}
        </ul>
      {/if}
    {/if}
  </section>
</div>
