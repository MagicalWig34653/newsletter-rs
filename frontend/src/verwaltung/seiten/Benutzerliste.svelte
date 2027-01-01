<script lang="ts">
  import { onMount } from 'svelte';
  import { ChevronRight, Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, datum, href, type Benutzer } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import ListFilter from '../ListFilter.svelte';
  import LinkHandOver from '../LinkHandOver.svelte';
  import Meldung from '../Meldung.svelte';
  import PersonStatus from '../PersonStatus.svelte';

  // Whoever has several newsletters must see for which one they are creating.
  const kunde = $derived((app.sitzung?.mandanten.length ?? 0) > 1 ? app.sitzung?.mandant.name : null);
  // Samples for the placeholder (Laden.svelte): only the length counts, they never appear as text.
  const BEISPIELE: Benutzer[] = [0, 1, 2, 3].map((i) => ({
    id: -i - 1,
    email: 'person@example.test',
    name: 'Beispielperson',
    gesperrt: false,
    removed: false,
    letzte_anmeldung: '2026-12-14T10:00:00',
    angelegt: '2026-12-14T10:00:00',
    eingerichtet: true,
    roles: ['Verwaltung'],
    group_roles: [],
    sperrbar: true,
    changeable: true,
    removable: true,
  }));
  let benutzer = $state<Benutzer[] | null>(null);
  let roles = $state<string[]>([]);
  // Roles the signed-in person cannot hand out: they stay visible but disabled, each with its reason.
  let locked = $state<Record<string, string>>({});
  let ich = $state(app.sitzung?.benutzer.id ?? 0);
  let fehler = $state<string | null>(null);
  let meldung = $state<{ art: 'ok' | 'warnung'; text: string } | null>(null);
  let handOver = $state<{ title: string; name: string; link: string; lost: string } | null>(null);

  let neu = $state(false);
  let neuName = $state('');
  let neuEmail = $state('');
  let newRoles = $state<string[]>(['Adresspflege']);
  let byMail = $state(true);
  let neuFehler = $state<Record<string, string>>({});
  let laeuft = $state(false);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ benutzer: Benutzer[]; roles: string[]; locked_roles: Record<string, string>; ich: number }>('GET', 'users');
    if (r.status === 200) {
      benutzer = r.daten.benutzer;
      roles = r.daten.roles;
      locked = r.daten.locked_roles;
      // The preselected role may not exist (renamed or deleted).
      newRoles = newRoles.filter((g) => roles.includes(g) && !locked[g]);
      ich = r.daten.ich;
    } else fehler = r.fehler;
  }
  onMount(laden);

  async function anlegen(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    neuFehler = {};
    meldung = null;
    const name = neuName.trim();
    const r = await anfrage<{ vorhanden?: boolean; link?: string; mail_sent?: boolean; feld?: string }>('POST', 'users', { name, email: neuEmail.trim(), roles: newRoles, send_mail: byMail });
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      neu = false;
      const { vorhanden, link, mail_sent } = r.daten;
      if (link) {
        handOver = { title: `${name} ist angelegt`, name, link, lost: 'Verloren? Auf der Seite der Person zeigen Sie einen neuen an.' };
      } else if (mail_sent === false) {
        meldung = { art: 'warnung', text: `${name} ist angelegt, aber die E-Mail ging nicht raus. Auf der Seite der Person schicken Sie sie später noch einmal oder geben den Link selbst weiter.` };
      } else if (vorhanden) {
        meldung = {
          art: 'ok',
          text: `${name} hatte schon ein Konto und hat jetzt auch hier Zugang. ${byMail ? 'Eine E-Mail sagt Bescheid; angemeldet' : 'Es braucht keinen Link; angemeldet'} wird wie bisher.`,
        };
      } else {
        meldung = { art: 'ok', text: `${name} ist angelegt und bekommt eine E-Mail mit einem Link zum Einrichten von Passwort oder Passkey (48 Stunden gültig).` };
      }
      neuName = '';
      neuEmail = '';
      byMail = true;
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
  {#if !selected.length}<p class="m-0 mt-2 text-xs text-muted-foreground">Bitte mindestens eine Rolle wählen.</p>{/if}
{/snippet}

<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
  <h2 class="m-0 text-base">Personen</h2>
  <Button onclick={() => { neu = true; neuFehler = {}; }}><Plus size={16} aria-hidden="true" />Person anlegen</Button>
</div>

{#if meldung}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

{#snippet karte(b: Benutzer)}
      <!-- The whole tile opens the person, where every change happens: the link of the name covers it. -->
      <li class="list-row relative flex flex-col gap-3 rounded-xl border p-4 has-[a:active]:bg-muted has-[a:focus-visible]:outline-2 has-[a:focus-visible]:-outline-offset-2 has-[a:focus-visible]:outline-ring">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <strong class="min-w-0 [overflow-wrap:anywhere]">
                <a class="outline-none after:absolute after:inset-0 after:rounded-xl" href={href(`/people/person/${b.id}`)}><span class="laden-wert">{b.name}</span></a>
              </strong>
              {#if b.id === ich}<span class="rounded-sm bg-brand-soft px-2 text-xs font-medium text-brand">Du</span>{/if}
              <span class="laden-wert"><PersonStatus removed={b.removed} blocked={b.gesperrt} setUp={b.eingerichtet} /></span>
            </div>
            <div class="text-sm [overflow-wrap:anywhere] text-muted-foreground"><span class="laden-wert">{b.email}</span></div>
          </div>
          <ChevronRight size={18} aria-hidden="true" class="mt-0.5 shrink-0 text-muted-foreground" />
        </div>
        <div class="text-xs text-muted-foreground">Angelegt <span class="laden-wert">{datum(b.angelegt)}</span> · Letzte Anmeldung <span class="laden-wert">{b.letzte_anmeldung ? datum(b.letzte_anmeldung) : 'noch nie'}</span></div>
        <div class="flex flex-wrap items-center gap-1.5 text-sm">
          {#if b.gesperrt && (b.roles.length || b.group_roles.length)}<span class="text-xs text-muted-foreground">Nach dem Entsperren wieder:</span>{/if}
          {#each b.roles as g (g)}<span class="laden-wert rounded-md bg-secondary px-2 py-0.5 text-xs font-medium">{g}</span>{/each}
          {#each b.group_roles as g (g)}<span class="laden-wert rounded-md border px-2 py-0.5 text-xs font-medium">{g}</span>{/each}
          {#if !b.roles.length && !b.group_roles.length}<span class="text-xs text-muted-foreground">Keine Rolle – darf nichts</span>{/if}
        </div>
      </li>
{/snippet}

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else}
    <ListFilter list="people" data={benutzer}>
      {#snippet children(keep)}
        <!-- The filter bar stands while loading, so nothing jumps when the people arrive. -->
        {#if !benutzer}
          <Laden form="liste">
            <ul class="m-0 grid list-none items-start gap-3 p-0 md:grid-cols-2">
              {#each BEISPIELE as b (b.id)}{@render karte(b)}{/each}
            </ul>
          </Laden>
        {:else}
        <ul class="m-0 grid list-none items-start gap-3 p-0 md:grid-cols-2">
          {#each benutzer!.filter((b) => keep(b.id)) as b (b.id)}
            {@render karte(b)}
          {/each}
        </ul>
        {/if}
      {/snippet}
    </ListFilter>
  {/if}
</div>

<Dialog.Root bind:open={neu}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={anlegen} novalidate>
      <Dialog.Header>
        <Dialog.Title>Person {kunde ? `für ${kunde} ` : ''}anlegen</Dialog.Title>
        <Dialog.Description>{kunde ? `Zugang für den Newsletter ${kunde}. ` : ''}Die Person richtet über einen Link selbst ein Passwort oder einen Passkey ein (Passkey: Fingerabdruck, Gesichtserkennung oder Geräte-PIN).</Dialog.Description>
      </Dialog.Header>
      <Feld id="neu-name" titel="Name" fehler={neuFehler.name}>
        <Input id="neu-name" autocomplete="off" bind:value={neuName} aria-invalid={neuFehler.name ? 'true' : undefined} />
      </Feld>
      <Feld id="neu-benutzer-email" titel="E-Mail-Adresse" fehler={neuFehler.email}>
        <Input id="neu-benutzer-email" type="email" autocomplete="off" bind:value={neuEmail} aria-invalid={neuFehler.email ? 'true' : undefined} />
      </Feld>
      <fieldset class="m-0 border-0 p-0">
        <legend class="mb-2 text-sm font-medium">Rollen</legend>
        {#each roles as g (g)}
          {@render choice(g, newRoles.includes(g), (an) => (newRoles = umschalten(newRoles, g, an)))}
        {/each}
        {@render hints(newRoles)}
      </fieldset>
      <fieldset class="m-0 border-0 p-0">
        <legend class="mb-2 text-sm font-medium">Einladung</legend>
        <label class="flex items-start gap-2.5 text-sm">
          <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" bind:checked={byMail} />
          <span>Per E-Mail schicken<span class="block text-xs text-muted-foreground">{byMail ? 'Die Person bekommt den Link zum Einrichten zugeschickt.' : 'Sie bekommen den Link gleich angezeigt und geben ihn selbst weiter.'}</span></span>
        </label>
      </fieldset>
      {#if neuFehler.allgemein}<Meldung>{neuFehler.allgemein}</Meldung>{/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (neu = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !neuName.trim() || !neuEmail.trim() || !newRoles.length}>{byMail ? 'Anlegen und einladen' : 'Anlegen ohne E-Mail'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<LinkHandOver bind:shown={handOver} />
