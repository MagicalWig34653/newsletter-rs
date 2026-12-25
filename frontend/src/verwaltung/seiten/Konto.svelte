<script lang="ts">
  import { onMount } from 'svelte';
  import { Info, KeyRound, Monitor, Plus, Smartphone } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, datum, nachBereich, sitzungLaden, zeit } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import KontoAnmeldung, { type Anmeldestand } from './KontoAnmeldung.svelte';
  import { geraetename, passkeyErzeugen, passkeyFehler, passkeysMoeglich } from '../passkey';

  type Passkey = { id: number; name: string; angelegt: string; zuletzt: string | null };
  type Angemeldet = { id: number; geraet: string; aktuell: boolean; zuletzt: string };
  type Meldetext = { art: 'ok' | 'fehler'; text: string };

  const s = $derived(app.sitzung!);
  let passkeys = $state<Passkey[] | null>(null);
  let ladeFehler = $state<string | null>(null);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);
  let neu = $state(false);
  let neuName = $state(geraetename());
  let neuFehler = $state<string | null>(null);
  let umbenennen = $state<Passkey | null>(null);
  let umName = $state('');
  let umFehler = $state<string | null>(null);
  let entfernenFrage = $state<Passkey | null>(null);
  const moeglich = passkeysMoeglich();
  let anmeldestand = $state<Anmeldestand | null>(null);
  // Mit Passwort darf auch der letzte Passkey weg (bei Rechten über alle Kunden nur mit zweiter Stufe).
  const passwortTraegt = $derived(!!anmeldestand && anmeldestand.passwort && (anmeldestand.zweistufig || !anmeldestand.nur_mit_zweiter_stufe));

  async function laden() {
    ladeFehler = null;
    const r = await anfrage<{ passkeys: Passkey[] }>('GET', 'account/passkeys');
    if (r.status === 200) passkeys = r.daten.passkeys;
    else ladeFehler = r.fehler;
  }
  onMount(() => {
    laden();
    geraeteLaden();
  });

  // ---- Profil: der Name gilt sofort, die Anmelde-Adresse erst nach dem Klick in der Mail.
  let profil = $state<Meldetext | null>(null);
  let aendern = $state<'name' | 'adresse' | null>(null);
  let eingabe = $state('');
  let eingabeFehler = $state<string | null>(null);

  function bearbeiten(was: 'name' | 'adresse') {
    aendern = was;
    eingabe = was === 'name' ? s.benutzer.name : '';
    eingabeFehler = null;
    profil = null;
  }

  async function profilSpeichern(e: SubmitEvent) {
    e.preventDefault();
    if (!aendern || laeuft) return;
    laeuft = true;
    eingabeFehler = null;
    const wert = eingabe.trim();
    const name = aendern === 'name';
    const r = await anfrage('POST', name ? 'account/name' : 'account/address', name ? { name: wert } : { email: wert });
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status !== 200) {
      eingabeFehler = r.fehler;
      return;
    }
    aendern = null;
    profil = {
      art: 'ok',
      text: name
        ? 'Name gespeichert.'
        : `Wir haben eine E-Mail an ${wert} geschickt. Die neue Adresse gilt, sobald Sie darin auf den Link klicken. Bis dahin bleibt alles, wie es ist.`,
    };
    if (name) await sitzungLaden();
  }

  // ---- Angemeldete Geräte
  let geraete = $state<Angemeldet[] | null>(null);
  let geraeteFehler = $state<string | null>(null);
  let geraeteMeldung = $state<Meldetext | null>(null);

  async function geraeteLaden() {
    geraeteFehler = null;
    const r = await anfrage<{ sitzungen: Angemeldet[] }>('GET', 'account/sessions');
    if (r.status === 200) geraete = r.daten.sitzungen;
    else geraeteFehler = r.fehler;
  }

  async function geraetAbmelden(pfad: string, ok: string) {
    laeuft = true;
    geraeteMeldung = null;
    const r = await anfrage('POST', `account/sessions/${pfad}`);
    laeuft = false;
    geraeteMeldung = r.status === 200 ? { art: 'ok', text: ok } : { art: 'fehler', text: r.fehler ?? '' };
    await geraeteLaden();
  }

  async function anlegen(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft) return;
    laeuft = true;
    neuFehler = null;
    try {
      const o = await anfrage<Record<string, unknown>>('POST', 'account/passkeys/options');
      if (o.status !== 200) {
        neuFehler = o.fehler;
        return;
      }
      let antwort: Record<string, unknown>;
      try {
        antwort = await passkeyErzeugen(o.daten);
      } catch (err) {
        neuFehler = passkeyFehler(err);
        return;
      }
      const r = await anfrage('POST', 'account/passkeys', { name: neuName, credential: antwort });
      if (r.status === 200) {
        neu = false;
        meldung = { art: 'ok', text: `Passkey „${neuName.trim() || 'Passkey'}“ ist angelegt.` };
        neuName = geraetename();
        await laden();
      } else neuFehler = r.fehler;
    } finally {
      laeuft = false;
    }
  }

  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    if (!umbenennen || laeuft) return;
    laeuft = true;
    umFehler = null;
    const r = await anfrage('POST', `account/passkeys/${umbenennen.id}/name`, { name: umName });
    laeuft = false;
    if (r.status === 200) {
      umbenennen = null;
      meldung = { art: 'ok', text: 'Name gespeichert.' };
      await laden();
    } else umFehler = r.fehler;
  }

  async function entfernen(p: Passkey) {
    laeuft = true;
    const r = await anfrage('POST', `account/passkeys/${p.id}/remove`);
    laeuft = false;
    entfernenFrage = null;
    meldung = r.status === 200 ? { art: 'ok', text: `Passkey „${p.name}“ ist entfernt.` } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
  }

</script>

<Kopf titel="Mein Konto" text="Ihr Profil, Ihre Anmeldung und Ihre Geräte." />

<div class="grid gap-4 lg:grid-cols-2">
  <section class="rounded-xl border p-5" aria-labelledby="profil">
    <h2 id="profil" class="text-base">Profil</h2>
    {#if profil}<div class="mb-3"><Meldung art={profil.art}>{profil.text}</Meldung></div>{/if}
    <dl class="m-0 flex flex-col gap-3 text-sm">
      <div class="flex items-center justify-between gap-3">
        <div class="min-w-0"><dt class="text-muted-foreground">Name</dt><dd class="m-0 break-words">{s.benutzer.name}</dd></div>
        <Button variant="outline" size="sm" aria-label="Name ändern" onclick={() => bearbeiten('name')}>Ändern</Button>
      </div>
      <div class="flex items-center justify-between gap-3">
        <div class="min-w-0">
          <dt class="text-muted-foreground">Anmelde-Adresse</dt>
          <dd class="m-0 break-all">{s.benutzer.email}</dd>
          <dd class="m-0 text-xs text-muted-foreground">Ändern mit Bestätigung per Mail</dd>
        </div>
        <Button variant="outline" size="sm" aria-label="Anmelde-Adresse ändern" onclick={() => bearbeiten('adresse')}>Ändern</Button>
      </div>
      <div>
        <dt class="text-muted-foreground">Rollen</dt>
        <dd class="m-0 mt-1 flex flex-wrap gap-1.5">
          {#each [...s.benutzer.roles, ...s.benutzer.group_roles] as g (g)}<span class="rounded-sm bg-muted px-2.5 py-0.5 text-xs font-medium">{g}</span>{:else}keine{/each}
        </dd>
      </div>
      <div><dt class="text-muted-foreground">Angelegt</dt><dd class="m-0">{datum(s.benutzer.angelegt)}</dd></div>
    </dl>
  </section>
  <section class="rounded-xl border p-5" aria-labelledby="passkeys">
    <h2 id="passkeys" class="text-base">Passkeys</h2>
    <p class="text-sm text-muted-foreground">
      {passkeys?.length === 0
        ? 'Mit einem Passkey melden Sie sich ohne Passwort an, mit Fingerabdruck, Gesicht oder PIN Ihres Geräts.'
        : 'Legen Sie am besten für ein zweites Gerät (z. B. Ihr Handy) einen weiteren Passkey an, damit Sie bei Verlust nicht ausgesperrt sind.'}
    </p>
    {#if !moeglich}<div class="mb-3"><Meldung art="warnung">Dieser Browser kann keine Passkeys anlegen. Bitte einen aktuellen Browser verwenden.</Meldung></div>{/if}
    {#if meldung}<div class="mb-3"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}
    {#if ladeFehler}
      <Ladefehler text={ladeFehler} erneut={laden} />
    {:else if !passkeys}
      <!-- One passkey, as most accounts have, so the rows below do not move. -->
      <Laden>
        <ul class="m-0 flex list-none flex-col gap-2 p-0">
          <li class="flex flex-wrap items-center justify-between gap-3 rounded-lg border px-3.5 py-2.5">
            <div class="flex min-w-0 items-center gap-2.5">
              <KeyRound size={16} class="shrink-0" />
              <div class="min-w-0">
                <div class="truncate text-sm font-medium"><span class="laden-wert">Mein Rechner</span></div>
                <div class="text-xs text-muted-foreground"><span class="laden-wert">Angelegt 01.01.2026 · Noch nicht benutzt</span></div>
              </div>
            </div>
            <div class="flex gap-2"><Button variant="outline" size="sm">Umbenennen</Button></div>
            <p class="m-0 flex basis-full items-start gap-1.5 border-t pt-2 text-xs text-muted-foreground">
              <Info size={14} class="mt-px shrink-0" /><span class="laden-wert">Ihr einziger Passkey lässt sich nicht entfernen, sonst könnten Sie sich nicht mehr anmelden.</span>
            </p>
          </li>
        </ul>
      </Laden>
    {:else}
      <ul class="m-0 flex list-none flex-col gap-2 p-0" aria-label="Ihre Passkeys">
        {#each passkeys as p (p.id)}
          <li class="flex flex-wrap items-center justify-between gap-3 rounded-lg border px-3.5 py-2.5">
            <div class="flex min-w-0 items-center gap-2.5">
              <KeyRound size={16} class="shrink-0 text-muted-foreground" aria-hidden="true" />
              <div class="min-w-0">
                <div class="truncate text-sm font-medium">{p.name}</div>
                <div class="text-xs text-muted-foreground">Angelegt {datum(p.angelegt)} · {p.zuletzt ? `Zuletzt benutzt ${datum(p.zuletzt)}` : 'Noch nicht benutzt'}</div>
              </div>
            </div>
            <div class="flex gap-2">
              <Button variant="outline" size="sm" onclick={() => { umbenennen = p; umName = p.name; umFehler = null; }} aria-label="Passkey {p.name} umbenennen">Umbenennen</Button>
              {#if passkeys.length > 1 || passwortTraegt}
                <Button variant="destructive" size="sm" onclick={() => (entfernenFrage = p)} aria-label="Passkey {p.name} entfernen">Entfernen</Button>
              {/if}
            </div>
            {#if passkeys.length === 1 && !passwortTraegt}
              <p class="m-0 flex basis-full items-start gap-1.5 border-t pt-2 text-xs text-muted-foreground">
                <Info size={14} class="mt-px shrink-0" aria-hidden="true" />Ihr einziger Passkey lässt sich nicht entfernen, sonst könnten Sie sich nicht mehr anmelden.
              </p>
            {/if}
          </li>
        {:else}
          <li class="text-sm text-muted-foreground">Noch kein Passkey.</li>
        {/each}
      </ul>
    {/if}
    <Button class="mt-3 h-11 w-full" disabled={!moeglich} onclick={() => { neu = true; neuFehler = null; }}><Plus size={16} aria-hidden="true" />Passkey hinzufügen</Button>
  </section>
  <KontoAnmeldung passkeys={passkeys?.length ?? 0} bind:stand={anmeldestand} geaendert={geraeteLaden} />
  <section class="rounded-xl border p-5" aria-labelledby="geraete">
    <h2 id="geraete" class="text-base">Angemeldete Geräte</h2>
    {#if geraeteMeldung}<div class="mb-3"><Meldung art={geraeteMeldung.art}>{geraeteMeldung.text}</Meldung></div>{/if}
    {#if geraeteFehler}
      <Ladefehler text={geraeteFehler} erneut={geraeteLaden} />
    {:else if !geraete}
      <Laden>
        <ul class="m-0 flex list-none flex-col gap-2 p-0">
          <li class="flex flex-wrap items-center justify-between gap-3 rounded-lg border px-3.5 py-2.5">
            <div class="flex min-w-0 items-center gap-2.5">
              <Monitor size={16} class="shrink-0" />
              <div class="min-w-0">
                <div class="text-sm font-medium"><span class="laden-wert">Dieses Gerät</span></div>
                <div class="text-xs text-muted-foreground"><span class="laden-wert">Browser auf diesem Gerät · jetzt aktiv</span></div>
              </div>
            </div>
          </li>
        </ul>
        <p class="mt-3 mb-0 text-sm text-muted-foreground"><span class="laden-wert">Sie sind nur auf diesem Gerät angemeldet.</span></p>
      </Laden>
    {:else}
      <ul class="m-0 flex list-none flex-col gap-2 p-0" aria-label="Angemeldete Geräte">
        {#each geraete as g (g.id)}
          <li class="flex flex-wrap items-center justify-between gap-3 rounded-lg border px-3.5 py-2.5">
            <div class="flex min-w-0 items-center gap-2.5">
              {#if /iPhone|Android/.test(g.geraet)}<Smartphone size={16} class="shrink-0 text-muted-foreground" aria-hidden="true" />
              {:else}<Monitor size={16} class="shrink-0 text-muted-foreground" aria-hidden="true" />{/if}
              <div class="min-w-0">
                <div class="text-sm font-medium">{g.aktuell ? 'Dieses Gerät' : g.geraet}</div>
                <div class="text-xs text-muted-foreground">{g.aktuell ? `${g.geraet} · jetzt aktiv` : `zuletzt ${zeit(g.zuletzt)}`}</div>
              </div>
            </div>
            {#if !g.aktuell}
              <Button variant="outline" size="sm" disabled={laeuft} aria-label="{g.geraet} abmelden" onclick={() => geraetAbmelden(`${g.id}/sign-out`, `${g.geraet} ist abgemeldet.`)}>Abmelden</Button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if geraete.length > 1}
        <Button class="mt-3" variant="outline" disabled={laeuft} onclick={() => geraetAbmelden('sign-out-others', 'Alle anderen Geräte sind abgemeldet.')}>Überall außer hier abmelden</Button>
      {:else}
        <p class="mt-3 mb-0 text-sm text-muted-foreground">Sie sind nur auf diesem Gerät angemeldet.</p>
      {/if}
    {/if}
  </section>
  <section class="rounded-xl border p-5" aria-labelledby="rechte">
    <h2 id="rechte" class="text-base">Rechte</h2>
    {#if s.rechte.length === 0}
      <p class="text-sm text-muted-foreground">Keine. Eine Person mit Zugang zu „Personen & Rechte“ kann Ihnen eine Rolle geben.</p>
    {:else}
      {#each nachBereich(s.rechte_namen) as [bereich, liste] (bereich)}
        <h3 class="mt-4 mb-1 text-sm first-of-type:mt-0">{bereich}</h3>
        <ul class="m-0 flex list-none flex-col gap-1 p-0 text-sm">
          {#each liste as r (r.recht)}<li>{r.beschreibung}</li>{/each}
        </ul>
      {/each}
    {/if}
  </section>
</div>

<Dialog.Root open={aendern !== null} onOpenChange={(o) => { if (!o) aendern = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={profilSpeichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>{aendern === 'adresse' ? 'Anmelde-Adresse ändern' : 'Name ändern'}</Dialog.Title>
        <Dialog.Description>
          {aendern === 'adresse'
            ? 'Wir schicken einen Link an die neue Adresse. Erst wenn Sie darauf klicken, gilt sie.'
            : 'So sehen Sie die anderen unter „Personen & Rechte“ und im Protokoll.'}
        </Dialog.Description>
      </Dialog.Header>
      <Feld id="profil-eingabe" titel={aendern === 'adresse' ? 'Neue E-Mail-Adresse' : 'Name'} fehler={eingabeFehler}>
        <Input id="profil-eingabe" type={aendern === 'adresse' ? 'email' : 'text'} maxlength={aendern === 'adresse' ? 254 : 100} autocomplete="off" autocapitalize={aendern === 'adresse' ? 'none' : undefined} bind:value={eingabe} aria-describedby={eingabeFehler ? 'profil-eingabe-fehler' : undefined} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (aendern = null)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !eingabe.trim()}>{aendern === 'adresse' ? 'Link senden' : 'Speichern'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={neu}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={anlegen} novalidate>
      <Dialog.Header>
        <Dialog.Title>Passkey hinzufügen</Dialog.Title>
        <Dialog.Description>Ihr Gerät fragt nach Fingerabdruck, Gesichtserkennung oder Geräte-PIN. Für ein anderes Gerät, etwa Ihr Handy, wählen Sie dort „anderes Gerät“ und scannen den Code.</Dialog.Description>
      </Dialog.Header>
      <Feld id="neu-passkey-name" titel="Name für dieses Gerät" fehler={neuFehler}>
        <Input id="neu-passkey-name" maxlength={64} autocomplete="off" bind:value={neuName} aria-describedby={neuFehler ? 'neu-passkey-name-fehler' : undefined} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (neu = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft}>{laeuft ? 'Warte auf den Passkey …' : 'Passkey anlegen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={umbenennen !== null} onOpenChange={(o) => { if (!o) umbenennen = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={speichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>Passkey umbenennen</Dialog.Title>
        <Dialog.Description>Der Name hilft nur Ihnen beim Unterscheiden der Geräte.</Dialog.Description>
      </Dialog.Header>
      <Feld id="passkey-umbenennen" titel="Name" fehler={umFehler}>
        <Input id="passkey-umbenennen" maxlength={64} autocomplete="off" bind:value={umName} aria-describedby={umFehler ? 'passkey-umbenennen-fehler' : undefined} />
      </Feld>
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (umbenennen = null)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft || !umName.trim()}>Speichern</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={entfernenFrage !== null} onOpenChange={(o) => { if (!o) entfernenFrage = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Passkey „{entfernenFrage?.name}“ entfernen?</Dialog.Title>
      <Dialog.Description>Mit diesem Passkey können Sie sich danach nicht mehr anmelden. {passkeys && passkeys.length > 1 ? 'Ihre anderen Passkeys bleiben gültig.' : 'Danach melden Sie sich mit Ihrem Passwort an.'}</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (entfernenFrage = null)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={() => entfernenFrage && entfernen(entfernenFrage)}>Entfernen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
