<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, nachBereich, type RechtName } from '../api.svelte';
  import Feld from '../Feld.svelte';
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
  };
  type Newsletter = { id: number; kennung: string; name: string };
  let gruppen = $state<Gruppe[] | null>(null);
  let rechte = $state<RechtName[]>([]);
  let newsletter = $state<Newsletter[]>([]);
  let nlRechte = $state<string[]>([]);
  let entwurf = $state<Record<number, string[]>>({});
  let nlEntwurf = $state<Record<number, { alle: boolean; ids: number[] }>>({});
  let fehler = $state<string | null>(null);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);

  let neu = $state(false);
  let neuName = $state('');
  let neuBeschreibung = $state('');
  let neuFehler = $state<string | null>(null);

  async function laden() {
    const r = await anfrage<{ gruppen: Gruppe[]; rechte: RechtName[]; newsletter: Newsletter[]; newsletter_rechte: string[] }>('GET', 'gruppen');
    if (r.status === 200) {
      gruppen = r.daten.gruppen;
      rechte = r.daten.rechte;
      newsletter = r.daten.newsletter;
      nlRechte = r.daten.newsletter_rechte;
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

  async function speichern(g: Gruppe) {
    laeuft = true;
    let r = await anfrage('POST', `gruppen/${g.id}/rechte`, { rechte: entwurf[g.id] });
    if (r.status === 200 && nlGeaendert(g)) {
      r = await anfrage('POST', `gruppen/${g.id}/newsletter`, { alle: nlEntwurf[g.id].alle, ids: nlEntwurf[g.id].alle ? [] : nlEntwurf[g.id].ids });
    }
    laeuft = false;
    meldung = r.status === 200 ? { art: 'ok', text: `Rechte der Gruppe „${g.name}“ gespeichert.` } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
  }

  async function anlegen(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    neuFehler = null;
    const r = await anfrage('POST', 'gruppen', { name: neuName.trim(), beschreibung: neuBeschreibung.trim(), rechte: [] });
    laeuft = false;
    if (r.status === 200) {
      neu = false;
      meldung = { art: 'ok', text: `Gruppe „${neuName.trim()}“ angelegt. Jetzt die Rechte wählen.` };
      neuName = '';
      neuBeschreibung = '';
      await laden();
    } else neuFehler = r.fehler;
  }
</script>

<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
  <h2 class="m-0 text-base">Gruppen und Rechte</h2>
  <Button onclick={() => { neu = true; neuFehler = null; }}><Plus size={16} aria-hidden="true" />Gruppe anlegen</Button>
</div>

{#if meldung}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

{#if fehler}
  <Meldung>{fehler}</Meldung>
{:else if !gruppen}
  <Laden />
{:else}
  <div class="grid gap-4 lg:grid-cols-2">
    {#each gruppen as g (g.id)}
      <section class="flex flex-col gap-3 rounded-xl border p-4" aria-labelledby="gruppe-{g.id}">
        <div>
          <h3 id="gruppe-{g.id}">{g.name}</h3>
          <p class="m-0 text-sm text-muted-foreground">{g.beschreibung || 'Ohne Beschreibung'} · {g.mitglieder} {g.mitglieder === 1 ? 'Mitglied' : 'Mitglieder'}</p>
        </div>
        {#each nachBereich(rechte) as [bereich, liste] (bereich)}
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
                    onchange={(e) => {
                      const an = e.currentTarget.checked;
                      const l = entwurf[g.id] ?? [];
                      entwurf[g.id] = an ? [...l, r.recht] : l.filter((x) => x !== r.recht);
                    }}
                  />
                  <span>{r.beschreibung}</span>
                </label>
              </li>
            {/each}
          </ul>
        </fieldset>
        {/each}
        {#if mehrere && hatNlRecht(g) && nlEntwurf[g.id]}
          <fieldset class="m-0 border-0 p-0" data-testid="gruppe-newsletter-{g.id}">
            <legend class="mb-1 text-xs font-medium text-muted-foreground">Gilt für diese Newsletter</legend>
            <label class="flex items-start gap-2.5 rounded-md px-1 py-1 text-sm hover:bg-muted">
              <input
                type="radio"
                name="nl-{g.id}"
                class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]"
                checked={nlEntwurf[g.id].alle}
                onchange={() => (nlEntwurf[g.id].alle = true)}
              />
              <span>Alle Newsletter, auch später angelegte</span>
            </label>
            <label class="flex items-start gap-2.5 rounded-md px-1 py-1 text-sm hover:bg-muted">
              <input
                type="radio"
                name="nl-{g.id}"
                class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]"
                checked={!nlEntwurf[g.id].alle}
                onchange={() => (nlEntwurf[g.id].alle = false)}
              />
              <span>Nur diese:</span>
            </label>
            <ul class="m-0 ml-7 flex list-none flex-col gap-0.5 p-0">
              {#each newsletter as n (n.id)}
                <li>
                  <label class="flex items-start gap-2.5 rounded-md px-1 py-1 text-sm hover:bg-muted">
                    <input
                      type="checkbox"
                      class="mt-1 size-4 shrink-0 accent-[var(--color-brand)]"
                      disabled={nlEntwurf[g.id].alle}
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
            {#if !nlGueltig(g)}<p class="m-0 mt-1 text-sm text-destructive">Bitte mindestens einen Newsletter wählen.</p>{/if}
          </fieldset>
        {/if}
        <div><Button size="sm" disabled={laeuft || !geaendert(g) || !nlGueltig(g)} onclick={() => speichern(g)}>Rechte speichern</Button></div>
      </section>
    {/each}
  </div>
{/if}

<Dialog.Root bind:open={neu}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={anlegen} novalidate>
      <Dialog.Header>
        <Dialog.Title>Gruppe anlegen</Dialog.Title>
        <Dialog.Description>Eine neue Gruppe hat zunächst keine Rechte.</Dialog.Description>
      </Dialog.Header>
      <Feld id="gruppe-name" titel="Name" fehler={neuFehler}>
        <Input id="gruppe-name" autocomplete="off" bind:value={neuName} />
      </Feld>
      <Feld id="gruppe-beschreibung" titel="Beschreibung">
        <Input id="gruppe-beschreibung" autocomplete="off" bind:value={neuBeschreibung} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (neu = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !neuName.trim()}>Anlegen</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
