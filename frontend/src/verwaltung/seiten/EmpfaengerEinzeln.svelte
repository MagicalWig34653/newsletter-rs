<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, fassung, href, zeit } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import Status from '../Status.svelte';

  let { id }: { id: string } = $props();

  type Kontakt = {
    id: number;
    email: string;
    status: string;
    herkunft: string;
    herkunft_text: string;
    einwilligung_version: string | null;
    angemeldet_am: string | null;
    anmelde_ip: string | null;
    bestaetigt_am: string | null;
    bestaetigungs_ip: string | null;
    abgemeldet_am: string | null;
    angelegt: string;
    unzustellbar: boolean;
    neue_adresse: string | null;
    neue_adresse_abgelaufen: boolean;
  };
  type Eintrag = { art: string; text: string; zeit: string; ip?: string | null; status?: string };
  let k = $state<Kontakt | null>(null);
  let verlauf = $state<Eintrag[]>([]);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let aktionsfehler = $state<string | null>(null);
  let frage = $state(false);
  let laeuft = $state(false);
  let ok = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ kontakt: Kontakt; verlauf: Eintrag[] }>('GET', `empfaenger/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      k = r.daten.kontakt;
      app.detail = k.email;
      verlauf = r.daten.verlauf;
    } else {
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Empfänger gibt es nicht.' : r.fehler;
    }
  }
  onMount(laden);

  let wechsel = $state(false);
  let neueEmail = $state('');
  let wechselFehler = $state<string | null>(null);

  async function adresse(email: string) {
    laeuft = true;
    ok = wechselFehler = aktionsfehler = null;
    const r = await anfrage<{ ergebnis: string; email?: string }>('POST', `empfaenger/${encodeURIComponent(id)}/adresse`, { email });
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      const ersetzt = k?.status === 'pending';
      wechsel = false;
      // Erst neu laden, damit Meldung und Hinweis nie nebeneinander widersprechen.
      await laden();
      ok =
        r.daten.ergebnis === 'verworfen'
          ? 'Die neue Adresse ist verworfen. Der Link aus der Mail gilt nicht mehr.'
          : `${ersetzt ? 'Adresse geändert. ' : ''}Bestätigungs-Mail an ${r.daten.email} verschickt.`;
    } else if (wechsel) wechselFehler = r.fehler;
    else aktionsfehler = r.fehler;
  }

  async function abmelden() {
    laeuft = true;
    ok = aktionsfehler = null;
    const r = await anfrage('POST', `empfaenger/${encodeURIComponent(id)}/abmelden`);
    laeuft = false;
    frage = false;
    if (r.status === 200) {
      ok = 'Abgemeldet. Die Adresse bekommt keine Newsletter mehr.';
      await laden();
    } else aktionsfehler = r.fehler;
  }

  const punkt: Record<string, string> = {
    anmeldung: 'bg-muted-foreground',
    bestaetigung: 'bg-ok',
    abmeldung: 'bg-destructive',
    sendung: 'bg-brand',
    mitarbeiter: 'bg-warn',
    anfrage: 'bg-warn',
  };
</script>

<a class="mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/empfaenger')}><ArrowLeft size={16} aria-hidden="true" />Alle Empfänger</a>

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} endgueltig={nichtDa} />
{:else if !k}
  <h1 class="mb-6">Empfänger</h1>
  <Laden form="formular" />
{:else}
  <div class="mb-6 flex flex-wrap items-end justify-between gap-4">
    <div class="min-w-0">
      <h1 class="break-all">{k.email}</h1>
      <div class="flex items-center gap-2"><Status status={k.status} unzustellbar={k.unzustellbar} /></div>
    </div>
    {#if k.status !== 'unsubscribed' && k.status !== 'cleaned'}
      <div class="flex flex-wrap gap-2">
        {#if app.darf('kontakte.aendern')}
          <Button variant="outline" onclick={() => { wechsel = true; neueEmail = ''; wechselFehler = null; }}>Adresse ändern</Button>
        {/if}
        {#if app.darf('kontakte.abmelden')}
          <Button variant="destructive" onclick={() => (frage = true)}>Empfänger abmelden</Button>
        {/if}
      </div>
    {/if}
  </div>
  {#if ok}<div class="mb-4"><Meldung art="ok">{ok}</Meldung></div>{/if}
  {#if aktionsfehler}<div class="mb-4"><Meldung>{aktionsfehler}</Meldung></div>{/if}
  {#if k.neue_adresse}
    <div class="mb-4">
      <Meldung art="warnung">
        <p class="m-0 break-words">
          {#if k.neue_adresse_abgelaufen}
            Der Bestätigungs-Link für {k.neue_adresse} ist abgelaufen. Der Newsletter geht weiter an die bisherige Adresse. Für einen neuen Versuch „Adresse ändern“ wählen.
          {:else}
            Neue Adresse {k.neue_adresse} wartet auf Bestätigung. Bis dahin geht der Newsletter an die bisherige Adresse.
          {/if}
        </p>
        {#if app.darf('kontakte.aendern')}
          <Button class="mt-2" variant="outline" size="sm" disabled={laeuft} onclick={() => adresse(k!.email)}>Neue Adresse verwerfen</Button>
        {/if}
      </Meldung>
    </div>
  {/if}
  {#if k.status === 'cleaned' && app.darf('kontakte.anlegen')}
    <p class="mb-4 text-sm text-muted-foreground">Gibt es eine neue Adresse? Dann in der Liste <a class="underline hover:text-foreground" href={href('/empfaenger')}>Empfänger</a> mit „Empfänger hinzufügen“ eintragen.</p>
  {/if}

  <div class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)]">
    <section class="rounded-xl border p-5" aria-labelledby="nachweis">
      <h2 id="nachweis" class="text-base">Einwilligung</h2>
      <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        <dt class="text-muted-foreground">Herkunft</dt><dd class="m-0">{k.herkunft_text}</dd>
        <dt class="text-muted-foreground">Eingetragen am</dt><dd class="m-0">{zeit(k.angemeldet_am)}{k.anmelde_ip ? ` · IP‑Adresse ${k.anmelde_ip}` : ''}</dd>
        <dt class="text-muted-foreground">Bestätigt</dt><dd class="m-0">{zeit(k.bestaetigt_am)}{k.bestaetigungs_ip ? ` · IP‑Adresse ${k.bestaetigungs_ip}` : ''}</dd>
        <dt class="text-muted-foreground">Einwilligungstext</dt><dd class="m-0">{fassung(k.einwilligung_version)}</dd>
        {#if k.abgemeldet_am}<dt class="text-muted-foreground">Abgemeldet</dt><dd class="m-0">{zeit(k.abgemeldet_am)}</dd>{/if}
      </dl>
    </section>
    <section class="rounded-xl border p-5" aria-labelledby="verlauf">
      <h2 id="verlauf" class="text-base">Verlauf</h2>
      {#if verlauf.length === 0}
        <p class="text-sm text-muted-foreground">Noch keine Einträge.</p>
      {:else}
        <ol class="m-0 list-none border-l p-0 pl-5">
          {#each verlauf as v, i (i)}
            <li class="relative pb-4 last:pb-0">
              <span class="absolute top-2 -left-[25px] size-2.5 rounded-full {punkt[v.art] ?? 'bg-muted-foreground'}" aria-hidden="true"></span>
              <div class="text-sm [overflow-wrap:anywhere]">{v.text}</div>
              <div class="text-xs text-muted-foreground">{zeit(v.zeit)}{v.ip ? ` · IP‑Adresse ${v.ip}` : ''}</div>
            </li>
          {/each}
        </ol>
      {/if}
    </section>
  </div>
{/if}

<Dialog.Root bind:open={frage}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Empfänger abmelden?</Dialog.Title>
      <Dialog.Description>{k?.email} bekommt danach keine Newsletter mehr. Wieder anmelden kann sich die Person nur selbst.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (frage = false)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={abmelden}>{laeuft ? 'Wird abgemeldet …' : 'Empfänger abmelden'}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={wechsel}>
  <Dialog.Content class="sm:max-w-md">
    <form onsubmit={(e) => { e.preventDefault(); adresse(neueEmail.trim()); }} novalidate class="grid gap-4">
      <Dialog.Header>
        <Dialog.Title>Adresse ändern</Dialog.Title>
        <Dialog.Description class="break-words">
          {#if k?.status === 'pending'}
            {k.email} ist noch nicht bestätigt und wird sofort ersetzt. Die neue Adresse bekommt eine Bestätigungs-Mail.
          {:else}
            Die neue Adresse bekommt eine Bestätigungs-Mail. Bis zur Bestätigung geht der Newsletter weiter an {k?.email}.
          {/if}
        </Dialog.Description>
      </Dialog.Header>
      <Feld id="wechsel-email" titel="Neue E-Mail-Adresse" fehler={wechselFehler}>
        <Input id="wechsel-email" type="email" autocomplete="off" required bind:value={neueEmail} oninput={() => (wechselFehler = null)} aria-invalid={wechselFehler ? 'true' : undefined} aria-describedby={wechselFehler ? 'wechsel-email-fehler' : undefined} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (wechsel = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !neueEmail.trim()}>{laeuft ? 'Wird gesendet …' : 'Bestätigungs-Mail senden'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
