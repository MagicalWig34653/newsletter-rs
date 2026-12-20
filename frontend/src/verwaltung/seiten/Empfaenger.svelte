<script lang="ts">
  import { onMount } from 'svelte';
  import { Download, ListChecks, Plus, Search } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, BASIS, datum, geheZu, href, zahl } from '../api.svelte';
  import Assign from '../Assign.svelte';
  import Kopf from '../Kopf.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import Status from '../Status.svelte';
  import TagMarke from '../TagMarke.svelte';

  type Zeile = { id: number; email: string; status: string; herkunft: string; herkunft_text: string; angemeldet_am: string | null; bestaetigt_am: string | null; abgemeldet_am: string | null; unzustellbar: boolean; tags?: { id: number; name: string }[] };
  type Daten = { empfaenger: Zeile[]; gesamt: number; seite: number; pro_seite: number };

  const FILTER = [
    { id: 'alle', titel: 'Alle' },
    { id: 'angemeldet', titel: 'Angemeldet' },
    { id: 'unbestaetigt', titel: 'Unbestätigt' },
    { id: 'abgemeldet', titel: 'Abgemeldet' },
    { id: 'bereinigt', titel: 'Dauerhaft ausgeschlossen' },
    { id: 'ohne', titel: 'Kein Newsletter' },
    { id: 'unzustellbar', titel: 'Unzustellbar' },
  ];

  const q = new URLSearchParams(app.suche);
  let suche = $state(q.get('suche') ?? '');
  let status = $state(q.get('status') ?? 'alle');
  let tag = $state(q.get('tag') ?? 'alle');
  let tags = $state<{ id: number; name: string }[]>([]);
  let tagFehler = $state<string | null>(null);
  let seite = $state(Number(q.get('seite') ?? '1') || 1);
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);

  let neu = $state(false);
  let neuEmail = $state('');
  let neuFehler = $state<string | null>(null);
  let neuLaeuft = $state(false);
  let ok = $state<string | null>(null);

  // Only for who manages all customers: tick recipients to assign them to another customer. The checkboxes show only
  // on request: an extra column wraps the rows at medium width, and the placeholder cannot know that.
  const assignable = $derived(app.darf('superadmin'));
  let selecting = $state(false);
  let chosen = $state<number[]>([]);
  const toggle = (id: number, on: boolean) => (chosen = on ? [...new Set([...chosen, id])] : chosen.filter((x) => x !== id));
  const pageIds = $derived(d?.empfaenger.map((e) => e.id) ?? []);
  const allOnPage = $derived(pageIds.length > 0 && pageIds.every((id) => chosen.includes(id)));
  const toggleAll = (on: boolean) => (chosen = on ? [...new Set([...chosen, ...pageIds])] : chosen.filter((id) => !pageIds.includes(id)));

  const parameter = $derived(
    new URLSearchParams({ ...(suche.trim() ? { suche: suche.trim() } : {}), ...(status !== 'alle' ? { status } : {}), ...(tag !== 'alle' ? { tag } : {}) }).toString(),
  );

  async function laden() {
    fehler = null;
    const p = new URLSearchParams(parameter);
    if (seite > 1) p.set('seite', String(seite));
    history.replaceState(null, '', `${BASIS}/empfaenger${p.size ? `?${p}` : ''}`);
    const r = await anfrage<Daten>('GET', `empfaenger?${p}`);
    if (r.status === 200) d = r.daten;
    else fehler = r.fehler;
  }

  async function tagsLaden() {
    tagFehler = null;
    const r = await anfrage<{ id: number; name: string }[]>('GET', 'tags');
    if (r.status !== 200) {
      tagFehler = r.fehler;
      return;
    }
    tags = r.daten;
    // Ein alter Link auf einen gelöschten Tag: wieder alle zeigen.
    if (tag !== 'alle' && !tags.some((t) => String(t.id) === tag)) tag = 'alle';
  }
  onMount(tagsLaden);

  function zuruecksetzen() {
    suche = '';
    status = 'alle';
    tag = 'alle';
    seite = 1;
  }

  $effect(() => {
    void parameter;
    chosen = [];
  });

  let zeitgeber: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void parameter;
    void seite;
    clearTimeout(zeitgeber);
    zeitgeber = setTimeout(laden, d ? 250 : 0);
    return () => clearTimeout(zeitgeber);
  });

  async function anlegen(e: SubmitEvent) {
    e.preventDefault();
    neuLaeuft = true;
    neuFehler = null;
    const r = await anfrage<{ id: number; bestaetigung_gesendet: boolean; grund?: 'angemeldet' | 'sperrfrist' | null }>('POST', 'empfaenger', { email: neuEmail.trim() });
    neuLaeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      neu = false;
      ok = r.daten.bestaetigung_gesendet
        ? `${neuEmail.trim()} ist eingetragen und bekommt eine Bestätigungs-Mail. Erst nach der Bestätigung gehen Newsletter an die Adresse.`
        : r.daten.grund === 'sperrfrist'
          ? `${neuEmail.trim()} steht schon in der Liste. Es geht keine weitere Bestätigungs-Mail raus: Zwischen zwei Mails liegen mindestens 15 Minuten, und je Adresse gehen höchstens 5 in 24 Stunden.`
          : `${neuEmail.trim()} ist bereits eingetragen und angemeldet. Es geht keine Mail raus.`;
      neuEmail = '';
      await laden();
    } else neuFehler = r.fehler;
  }

  const seiten = $derived(d ? Math.max(1, Math.ceil(d.gesamt / d.pro_seite)) : 1);

  // Die Spalte erst, wenn etwas darin steht: leer nimmt sie den Adressen bei mittlerer Breite den Platz.
  const mitTags = $derived(!!d?.empfaenger.some((e) => e.tags?.length));

  let ladeAbbruch = $state<string | null>(null);

  /** Die Adressen sind sensibel: erst bestätigen lassen (falls nötig), dann den Download starten. */
  async function herunterladen() {
    ladeAbbruch = null;
    const r = await anfrage('GET', 'bestaetigung');
    if (r.status !== 200) {
      ladeAbbruch = r.status === 403 ? 'Nicht heruntergeladen, weil Sie nicht bestätigt haben.' : r.fehler;
      return;
    }
    const a = document.createElement('a');
    a.href = `${BASIS}/api/empfaenger.csv?kunde=${app.sitzung?.mandant.id}${parameter ? `&${parameter}` : ''}`;
    a.download = 'empfaenger.csv';
    a.click();
  }
</script>

<Kopf titel="Empfänger" text="Wer den Newsletter bekommt und wer nicht.">
  {#snippet aktionen()}
    {#if assignable}
      <Button variant="outline" onclick={() => { selecting = !selecting; chosen = []; }}>
        <ListChecks size={16} aria-hidden="true" />{selecting ? 'Auswahl beenden' : 'Empfänger auswählen'}
      </Button>
    {/if}
    {#if app.darf('kontakte.export')}
      <Button variant="outline" onclick={herunterladen}>
        <Download size={16} aria-hidden="true" />Als Tabelle herunterladen
      </Button>
    {/if}
    {#if app.darf('kontakte.anlegen')}
      <Button onclick={() => { neu = true; neuFehler = null; }}><Plus size={16} aria-hidden="true" />Empfänger hinzufügen</Button>
    {/if}
  {/snippet}
</Kopf>

{#if ok}<div class="mb-4"><Meldung art="ok">{ok}</Meldung></div>{/if}
{#if ladeAbbruch}<div class="mb-4"><Meldung>{ladeAbbruch}</Meldung></div>{/if}

<div class="mb-4 flex flex-col gap-3 sm:flex-row sm:items-end">
  <div class="relative flex-1">
    <label for="suche" class="mb-1.5 block text-sm font-medium">Suche</label>
    <Search size={16} class="pointer-events-none absolute bottom-3 left-3 text-muted-foreground" aria-hidden="true" />
    <Input id="suche" type="search" class="h-10 pl-9" placeholder="Teil der Adresse" autocomplete="off" bind:value={suche} oninput={() => (seite = 1)} />
  </div>
  <div class="sm:w-56">
    <label for="status" class="mb-1.5 block text-sm font-medium">Status</label>
    <select id="status" class="feld-auswahl h-10 w-full rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={status} onchange={() => (seite = 1)}>
      {#each FILTER as f (f.id)}<option value={f.id}>{f.titel}</option>{/each}
    </select>
  </div>
  {#if tags.length}
    <div class="sm:w-56">
      <label for="tag" class="mb-1.5 block text-sm font-medium">Tag</label>
      <!-- Werte als Text wie in der Adresse (`?tag=3`). -->
      <select id="tag" class="feld-auswahl h-10 w-full rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={tag} onchange={() => (seite = 1)}>
        <option value="alle">Alle</option>
        {#each tags as t (t.id)}<option value={String(t.id)}>{t.name}</option>{/each}
      </select>
    </div>
  {/if}
</div>

{#if tagFehler}<div class="mb-4"><Ladefehler text="Die Tags konnten nicht geladen werden." erneut={tagsLaden} /></div>{/if}

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !d}
  <Laden form="tabelle" zeilen={8} />
{:else}
  <div class="inhalt-ein">
  <p class="text-sm text-muted-foreground" role="status" aria-live="polite">{zahl(d.gesamt)} {d.gesamt === 1 ? 'Empfänger' : 'Empfänger'}</p>
  {#if selecting}
    <div class="mb-3 flex flex-wrap items-center gap-2 rounded-xl border bg-muted/40 p-3 text-sm">
      <span class="font-medium">{chosen.length ? `${zahl(chosen.length)} ausgewählt` : 'Haken Sie an, wer zu einem anderen Kunden soll.'}</span>
      {#if chosen.length}
      <Assign type="recipient" ids={chosen} what={`${chosen.length} ${chosen.length === 1 ? 'Empfänger' : 'Empfänger'}`} ondone={() => { chosen = []; void laden(); }} />
      {/if}
    </div>
  {/if}
  {#if d.empfaenger.length === 0}
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <!-- Liegt es nur am Tag, sagt der Satz das. -->
      <p class="m-0">{tag !== 'alle' && status === 'alle' && !suche.trim() ? 'Niemand hat diesen Tag.' : 'Keine Empfänger für diese Auswahl.'}</p>
      {#if parameter}
        <Button variant="outline" class="mt-3" onclick={zuruecksetzen}>Suche und Filter zurücksetzen</Button>
      {/if}
    </div>
  {:else}
    <!-- Breit: Tabelle -->
    <div class="hidden overflow-hidden rounded-xl border md:block">
      <!-- Unter 1280 px engerer Innenabstand: „Eingetragen am“ ist breiter als das Datum, der Platz darf den anderen Spalten
           nicht fehlen (sonst bricht die Zeile um). -->
      <table class="w-full text-sm">
        <thead class="bg-muted/50 text-left text-muted-foreground">
          <tr>
            {#if selecting}<th scope="col" class="w-10 py-2.5 pl-3"><input type="checkbox" class="size-4 align-middle accent-[var(--color-brand)]" aria-label="Alle auf dieser Seite auswählen" checked={allOnPage} onchange={(e) => toggleAll(e.currentTarget.checked)} /></th>{/if}
            <th scope="col" class="px-2 py-2.5 xl:px-4 font-medium">Adresse</th>
            <th scope="col" class="px-2 py-2.5 xl:px-4 font-medium">Status</th>
            <th scope="col" class="px-2 py-2.5 xl:px-4 font-medium">Herkunft</th>
            {#if mitTags}<th scope="col" class="px-2 py-2.5 xl:px-4 font-medium">Tags</th>{/if}
            <th scope="col" class="px-2 py-2.5 xl:px-4 font-medium whitespace-nowrap">Eingetragen am</th>
          </tr>
        </thead>
        <tbody>
          {#each d.empfaenger as e (e.id)}
            <tr class="border-t hover:bg-muted/40">
              {#if selecting}<td class="py-2.5 pl-3"><input type="checkbox" class="size-4 align-middle accent-[var(--color-brand)]" aria-label="{e.email} auswählen" checked={chosen.includes(e.id)} onchange={(ev) => toggle(e.id, ev.currentTarget.checked)} /></td>{/if}
              <td class="px-2 py-2.5 xl:px-4"><a class="font-medium hover:underline" href={href(`/empfaenger/${e.id}`)}>{e.email}</a></td>
              <td class="px-2 py-2.5 xl:px-4"><Status status={e.status} unzustellbar={e.unzustellbar} zweizeilig /></td>
              <td class="px-2 py-2.5 xl:px-4 text-muted-foreground">{e.herkunft_text}</td>
              {#if mitTags}
                <td class="px-2 py-2.5 xl:px-4">
                  <span class="flex flex-wrap gap-1">{#each e.tags ?? [] as t (t.id)}<TagMarke name={t.name} />{/each}</span>
                </td>
              {/if}
              <td class="px-2 py-2.5 xl:px-4 text-muted-foreground">{datum(e.angemeldet_am)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <!-- Schmal: Karten -->
    <ul class="m-0 flex list-none flex-col gap-2 p-0 md:hidden">
      {#each d.empfaenger as e (e.id)}
        <li class="flex items-start gap-1">
          {#if selecting}
            <label class="flex min-h-11 w-9 shrink-0 items-center justify-center"><input type="checkbox" class="size-4 accent-[var(--color-brand)]" aria-label="{e.email} auswählen" checked={chosen.includes(e.id)} onchange={(ev) => toggle(e.id, ev.currentTarget.checked)} /></label>
          {/if}
          <a class="block min-w-0 flex-1 rounded-xl border p-3 hover:bg-muted" href={href(`/empfaenger/${e.id}`)}>
            <span class="block font-medium [overflow-wrap:anywhere]">{e.email}</span>
            <span class="mt-1 flex items-center gap-2">
              <Status status={e.status} unzustellbar={e.unzustellbar} zweizeilig />
              <!-- Zwei enge Zeilen sind so hoch wie die Marke: Ein Umbruch macht die Karte nicht höher. -->
              <span class="min-w-0 text-xs leading-3 text-muted-foreground">{e.herkunft_text} · {datum(e.angemeldet_am)}</span>
            </span>
            {#if e.tags?.length}
              <span class="mt-2 flex flex-wrap gap-1.5">{#each e.tags as t (t.id)}<TagMarke name={t.name} />{/each}</span>
            {/if}
          </a>
        </li>
      {/each}
    </ul>
    {#if seiten > 1}
      <nav class="mt-4 flex items-center justify-between gap-2" aria-label="Seiten">
        <Button variant="outline" disabled={seite <= 1} onclick={() => (seite -= 1)}>Zurück</Button>
        <span class="text-sm text-muted-foreground">Seite {seite} von {seiten}</span>
        <Button variant="outline" disabled={seite >= seiten} onclick={() => (seite += 1)}>Weiter</Button>
      </nav>
    {/if}
  {/if}
  </div>
{/if}

<Dialog.Root bind:open={neu}>
  <Dialog.Content class="sm:max-w-md">
    <form onsubmit={anlegen} novalidate class="grid gap-4">
      <Dialog.Header>
        <Dialog.Title>Empfänger hinzufügen</Dialog.Title>
        <Dialog.Description>Die Adresse bekommt eine Bestätigungs-Mail. Newsletter gehen erst nach der Bestätigung hinaus.</Dialog.Description>
      </Dialog.Header>
      <Feld id="neu-email" titel="E-Mail-Adresse" fehler={neuFehler}>
        <Input id="neu-email" type="email" autocomplete="off" required bind:value={neuEmail} aria-invalid={neuFehler ? 'true' : undefined} aria-describedby={neuFehler ? 'neu-email-fehler' : undefined} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (neu = false)}>Abbrechen</Button>
        <Button type="submit" disabled={neuLaeuft || !neuEmail.trim()}>{neuLaeuft ? 'Wird eingetragen …' : 'Hinzufügen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
