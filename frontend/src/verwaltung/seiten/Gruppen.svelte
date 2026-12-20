<script lang="ts">
  import { onMount } from 'svelte';
  import { Pencil, Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, nachBereich, type RechtName } from '../api.svelte';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import Feld from '../Feld.svelte';
  import Assign from '../Assign.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Gruppe = {
    id: number;
    name: string;
    beschreibung: string;
    rechte: string[];
    mitglieder: number;
    alle_newsletter: boolean;
    newsletter: number[];
    changeable: boolean;
    locked_reason: string | null;
  };
  /** What the signed-in person holds: per right all newsletters or these ones. */
  type Own = Record<string, { alle: boolean; ids: number[] }>;
  type Newsletter = { id: number; kennung: string; name: string };
  let gruppen = $state<Gruppe[] | null>(null);
  let rechte = $state<RechtName[]>([]);
  let newsletter = $state<Newsletter[]>([]);
  let nlRechte = $state<string[]>([]);
  let own = $state<Own>({});
  let entwurf = $state<Record<number, string[]>>({});
  let nlEntwurf = $state<Record<number, { alle: boolean; ids: number[] }>>({});
  let fehler = $state<string | null>(null);
  // With `gruppe` the message belongs to that card (next to its button), otherwise to the top of the page.
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string; gruppe?: number } | null>(null);
  let laeuft = $state(false);

  // One dialog for a new group (`edit` empty) and for the name and description of an existing one.
  let dialog = $state(false);
  let edit = $state<Gruppe | null>(null);
  let neuName = $state('');
  let neuBeschreibung = $state('');
  let neuFehler = $state<string | null>(null);

  function openDialog(g: Gruppe | null) {
    edit = g;
    neuName = g?.name ?? '';
    neuBeschreibung = g?.beschreibung ?? '';
    neuFehler = null;
    dialog = true;
  }

  async function laden() {
    fehler = null;
    const r = await anfrage<{ gruppen: Gruppe[]; rechte: RechtName[]; newsletter: Newsletter[]; newsletter_rechte: string[]; own_rights: Own }>('GET', 'gruppen');
    if (r.status === 200) {
      gruppen = r.daten.gruppen;
      rechte = r.daten.rechte;
      newsletter = r.daten.newsletter;
      nlRechte = r.daten.newsletter_rechte;
      own = r.daten.own_rights;
      entwurf = Object.fromEntries(gruppen.map((g) => [g.id, [...g.rechte]]));
      nlEntwurf = Object.fromEntries(gruppen.map((g) => [g.id, { alle: g.alle_newsletter, ids: [...g.newsletter] }]));
    } else fehler = r.fehler;
  }
  onMount(laden);

  // Die Wahl der Newsletter gibt es erst, wenn der Kunde mehrere führt.
  const mehrere = $derived(newsletter.length > 1);
  const nlGeaendert = (g: Gruppe) => {
    const w = nlEntwurf[g.id];
    return !!w && (w.alle !== g.alle_newsletter || (!w.alle && [...w.ids].sort().join() !== [...g.newsletter].sort().join()));
  };
  const nlGueltig = (g: Gruppe) => !nlEntwurf[g.id] || nlEntwurf[g.id].alle || nlEntwurf[g.id].ids.length > 0;
  const geaendert = (g: Gruppe) =>
    [...(entwurf[g.id] ?? [])].sort().join() !== [...g.rechte].sort().join() || nlGeaendert(g);
  const hatNlRecht = (g: Gruppe) => (entwurf[g.id] ?? []).some((r) => nlRechte.includes(r));

  // Rechte und Newsletter-Auswahl gehen in einer Anfrage: Der Server speichert beides oder nichts.
  async function speichern(g: Gruppe) {
    laeuft = true;
    const w = nlEntwurf[g.id];
    const r = await anfrage('POST', `gruppen/${g.id}/rechte`, {
      rechte: entwurf[g.id],
      ...(mehrere && w ? { newsletter: { alle: w.alle, ids: w.alle ? [] : w.ids } } : {}),
    });
    laeuft = false;
    meldung =
      r.status === 200
        ? { art: 'ok', text: `Rechte der Gruppe „${g.name}“ gespeichert.`, gruppe: g.id }
        : { art: 'fehler', text: r.fehler ?? 'Das Speichern ist fehlgeschlagen.', gruppe: g.id };
    // Nothing was saved (e.g. confirmation cancelled): keep the selection so the person can try again.
    if (r.status === 200) await laden();
  }

  // Wen die Gruppe laut Auswahl sieht (für den Satz unter den Rechten).
  const sichtbar = (g: Gruppe) => {
    const w = nlEntwurf[g.id];
    if (!w || w.alle) return 'Mitglieder sehen unter „Empfänger“ die Personen aller Newsletter, auch später angelegter.';
    const namen = newsletter.filter((n) => w.ids.includes(n.id)).map((n) => n.name);
    if (namen.length === 0) return '';
    return `Mitglieder sehen unter „Empfänger“ nur Personen, die bei ${namen.join(' oder ')} angemeldet sind, und nur den Status dort.`;
  };
  const nlRecht = (r: RechtName) => nlRechte.includes(r.recht);
  // Nobody hands out more than they hold; the server decides, this only greys out what it would refuse.
  const mayGive = (g: Gruppe, right: string) => {
    const mine = own[right];
    if (!mine) return false;
    const w = nlEntwurf[g.id];
    return !nlRechte.includes(right) || mine.alle || (!!w && !w.alle && w.ids.every((id) => mine.ids.includes(id)));
  };
  const rightDisabled = (g: Gruppe, right: string) => !g.changeable || (!entwurf[g.id]?.includes(right) && !mayGive(g, right));
  const chosenNlRights = (g: Gruppe) => (entwurf[g.id] ?? []).filter((r) => nlRechte.includes(r));
  const mayGiveAll = (g: Gruppe) => chosenNlRights(g).every((r) => own[r]?.alle);
  const mayGiveNewsletter = (g: Gruppe, id: number) => chosenNlRights(g).every((r) => own[r]?.alle || own[r]?.ids.includes(id));

  async function saveDialog(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    neuFehler = null;
    const g = edit;
    const text = { name: neuName.trim(), beschreibung: neuBeschreibung.trim() };
    const r = await anfrage('POST', g ? `gruppen/${g.id}` : 'gruppen', g ? text : { ...text, rechte: [] });
    laeuft = false;
    if (r.status !== 200) {
      neuFehler = r.fehler;
      return;
    }
    dialog = false;
    meldung = g
      ? { art: 'ok', text: `Gruppe „${text.name}“ gespeichert.`, gruppe: g.id }
      : { art: 'ok', text: `Gruppe „${text.name}“ angelegt. Jetzt die Rechte wählen.` };
    // Only the texts changed: an unsaved choice of rights on this page stays.
    if (g && gruppen) gruppen = gruppen.map((x) => (x.id === g.id ? { ...x, ...text } : x));
    else await laden();
  }
</script>

<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
  <h2 class="m-0 text-base">Gruppen und Rechte</h2>
  <Button onclick={() => openDialog(null)}><Plus size={16} aria-hidden="true" />Gruppe anlegen</Button>
</div>

{#if meldung && meldung.gruppe === undefined}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if !gruppen}
    <Laden form="liste">
      <!-- Zwei Spalten wie die Karten; die Höhe hängt von den Rechten und Newslettern ab und ist nur geschätzt. -->
      <div class="grid gap-4 lg:grid-cols-2">
        {#each { length: 2 }, i (i)}
          <div class="flex flex-col gap-3 rounded-xl border p-4">
            <div>
              <Skeleton class="h-5 w-1/3" />
              <Skeleton class="mt-2 h-4 w-2/3" />
            </div>
            {#each { length: 8 }, j (j)}
              <div class="flex items-start gap-2.5"><Skeleton class="mt-1 size-4 shrink-0" /><Skeleton class="h-4 w-4/5" /></div>
            {/each}
            <Skeleton class="h-9 w-32" />
          </div>
        {/each}
      </div>
    </Laden>
  {:else}
    <div class="grid gap-4 lg:grid-cols-2">
      {#each gruppen as g (g.id)}
        <section class="flex flex-col gap-3 rounded-xl border p-4" aria-labelledby="gruppe-{g.id}">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <h3 id="gruppe-{g.id}" class="break-words">{g.name}</h3>
              <p class="m-0 break-words text-sm text-muted-foreground">{g.beschreibung || 'Ohne Beschreibung'} · {g.mitglieder} {g.mitglieder === 1 ? 'Mitglied' : 'Mitglieder'}</p>
            </div>
            {#if g.changeable}
              <Button variant="outline" size="sm" class="min-h-9 shrink-0" aria-label="Name und Beschreibung der Gruppe {g.name} ändern" onclick={() => openDialog(g)}><Pencil size={16} aria-hidden="true" />Umbenennen</Button>
            {/if}
          </div>
          {#if !g.changeable}
            <p class="m-0 rounded-md bg-muted px-3 py-2 text-sm">{g.locked_reason} Ändern kann die Gruppe nur, wer mindestens so viel darf.</p>
          {:else if rechte.some((r) => rightDisabled(g, r.recht))}
            <p class="m-0 text-xs text-muted-foreground">Ausgegraute Rechte können Sie nicht vergeben, weil Sie sie selbst nicht haben.</p>
          {/if}
          {#snippet rechteListe(bereiche: [string, RechtName[]][])}
            {#each bereiche as [bereich, liste] (bereich)}
              <fieldset class="m-0 border-0 p-0">
                <legend class="mb-1 text-xs font-medium text-muted-foreground">{bereich}</legend>
                <ul class="m-0 flex list-none flex-col gap-0.5 p-0">
                  {#each liste as r (r.recht)}
                    <li>
                      <label class="flex items-start gap-2.5 rounded-md px-1 py-1 text-sm hover:bg-muted">
                        <input
                          type="checkbox"
                          class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]"
                          checked={entwurf[g.id]?.includes(r.recht)}
                          disabled={rightDisabled(g, r.recht)}
                          onchange={(e) => {
                            const an = e.currentTarget.checked;
                            const l = entwurf[g.id] ?? [];
                            entwurf[g.id] = an ? [...l, r.recht] : l.filter((x) => x !== r.recht);
                          }}
                        />
                        <span class={rightDisabled(g, r.recht) ? 'text-muted-foreground' : ''}>{r.beschreibung}</span>
                      </label>
                    </li>
                  {/each}
                </ul>
              </fieldset>
            {/each}
          {/snippet}
          {#if mehrere && nlEntwurf[g.id]}
            <fieldset class="m-0 rounded-lg border p-3" data-testid="gruppe-newsletter-{g.id}">
              <legend class="px-1 text-sm font-medium">Für welche Newsletter</legend>
              <label class="flex items-start gap-2.5 rounded-md px-1 py-1 text-sm hover:bg-muted">
                <input
                  type="radio"
                  name="nl-{g.id}"
                  class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]"
                  checked={nlEntwurf[g.id].alle}
                  disabled={!g.changeable || (!nlEntwurf[g.id].alle && !mayGiveAll(g))}
                  onchange={() => (nlEntwurf[g.id].alle = true)}
                />
                <span><span class="font-medium">Alle Newsletter</span><br /><span class="text-muted-foreground">auch später angelegte</span></span>
              </label>
              <label class="flex items-start gap-2.5 rounded-md px-1 py-1 text-sm hover:bg-muted">
                <input
                  type="radio"
                  name="nl-{g.id}"
                  class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]"
                  checked={!nlEntwurf[g.id].alle}
                  disabled={!g.changeable}
                  onchange={() => (nlEntwurf[g.id].alle = false)}
                />
                <span class="font-medium">Nur diese:</span>
              </label>
              <ul class="m-0 ml-7 flex list-none flex-col gap-0.5 p-0">
                {#each newsletter as n (n.id)}
                  <li>
                    <label class="flex items-start gap-2.5 rounded-md px-1 py-1 text-sm hover:bg-muted">
                      <input
                        type="checkbox"
                        class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]"
                        disabled={!g.changeable || nlEntwurf[g.id].alle || (!nlEntwurf[g.id].ids.includes(n.id) && !mayGiveNewsletter(g, n.id))}
                        checked={nlEntwurf[g.id].alle || nlEntwurf[g.id].ids.includes(n.id)}
                        onchange={(e) => {
                          const an = e.currentTarget.checked;
                          const l = nlEntwurf[g.id].ids;
                          nlEntwurf[g.id].ids = an ? [...l, n.id] : l.filter((x) => x !== n.id);
                        }}
                      />
                      <span>{n.name}</span>
                    </label>
                  </li>
                {/each}
              </ul>
              {#if !nlGueltig(g)}<p class="m-0 mt-1 text-sm text-destructive" role="alert">Bitte mindestens einen Newsletter wählen.</p>{/if}
            </fieldset>
            <div class="flex flex-col gap-3">
              <p class="m-0 text-sm font-medium">Rechte, die nur für die gewählten Newsletter gelten</p>
              {@render rechteListe(nachBereich(rechte.filter(nlRecht)))}
              <p class="m-0 mt-1 text-sm font-medium">Rechte für alles (nicht auf die Auswahl begrenzt)</p>
              {@render rechteListe(nachBereich(rechte.filter((r) => !nlRecht(r))))}
            </div>
            {#if sichtbar(g)}
              <p class="m-0 rounded-md bg-muted px-3 py-2 text-sm" data-testid="gruppe-sichtbar-{g.id}">{sichtbar(g)}</p>
            {/if}
          {:else}
            {@render rechteListe(nachBereich(rechte))}
          {/if}
          {#if meldung?.gruppe === g.id && (meldung.art === 'fehler' || !geaendert(g))}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
          <div class="flex flex-wrap items-start gap-2">
            {#if g.changeable}
              <Button size="sm" class="min-h-9" disabled={laeuft || !geaendert(g) || !nlGueltig(g)} onclick={() => speichern(g)}>Rechte speichern</Button>
            {/if}
            <Assign type="group" ids={[g.id]} what={`Gruppe „${g.name}“`} ariaLabel="Gruppe {g.name} einem anderen Newsletter zuweisen" ondone={laden} />
          </div>
        </section>
      {/each}
    </div>
  {/if}
</div>

<Dialog.Root bind:open={dialog}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={saveDialog} novalidate>
      <Dialog.Header>
        <Dialog.Title>{edit ? 'Gruppe umbenennen' : 'Gruppe anlegen'}</Dialog.Title>
        <Dialog.Description>{edit ? 'Mitglieder und Rechte bleiben wie sie sind.' : 'Eine neue Gruppe hat zunächst keine Rechte.'}</Dialog.Description>
      </Dialog.Header>
      <Feld id="gruppe-name" titel="Name" fehler={neuFehler}>
        <Input id="gruppe-name" autocomplete="off" bind:value={neuName} oninput={() => (neuFehler = null)} />
      </Feld>
      <Feld id="gruppe-beschreibung" titel="Beschreibung">
        <Input id="gruppe-beschreibung" autocomplete="off" bind:value={neuBeschreibung} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (dialog = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !neuName.trim()}>{edit ? 'Speichern' : 'Anlegen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
