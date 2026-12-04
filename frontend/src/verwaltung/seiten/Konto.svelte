<script lang="ts">
  import { onMount } from 'svelte';
  import { Info, KeyRound, Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, datum } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import { geraetename, passkeyErzeugen, passkeyFehler, passkeysMoeglich } from '../passkey';

  type Passkey = { id: number; name: string; angelegt: string; zuletzt: string | null };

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

  async function laden() {
    const r = await anfrage<{ passkeys: Passkey[] }>('GET', 'konto/passkeys');
    if (r.status === 200) passkeys = r.daten.passkeys;
    else ladeFehler = r.fehler;
  }
  onMount(laden);

  async function anlegen(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft) return;
    laeuft = true;
    neuFehler = null;
    try {
      const o = await anfrage<Record<string, unknown>>('POST', 'konto/passkeys/optionen');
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
      const r = await anfrage('POST', 'konto/passkeys', { name: neuName, credential: antwort });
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
    const r = await anfrage('POST', `konto/passkeys/${umbenennen.id}/name`, { name: umName });
    laeuft = false;
    if (r.status === 200) {
      umbenennen = null;
      meldung = { art: 'ok', text: 'Name gespeichert.' };
      await laden();
    } else umFehler = r.fehler;
  }

  async function entfernen(p: Passkey) {
    laeuft = true;
    const r = await anfrage('POST', `konto/passkeys/${p.id}/entfernen`);
    laeuft = false;
    entfernenFrage = null;
    meldung = r.status === 200 ? { art: 'ok', text: `Passkey „${p.name}“ ist entfernt.` } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
  }

  const BESCHREIBUNG: Record<string, string> = {
    'kontakte.lesen': 'Empfänger und Übersicht ansehen',
    'kontakte.anlegen': 'Empfänger anlegen',
    'kontakte.aendern': 'Adresse eines Empfängers ändern',
    'kontakte.abmelden': 'Empfänger abmelden',
    'kontakte.export': 'Empfänger exportieren',
    'versand.lesen': 'Versände ansehen',
    'versand.bearbeiten': 'Entwürfe bearbeiten und testen',
    'versand.freigeben': 'Versand freigeben und anhalten',
    'import.ausfuehren': 'Mailchimp-Import',
    'benutzer.verwalten': 'Benutzer verwalten',
    'gruppen.verwalten': 'Gruppen und Rechte verwalten',
    'einstellungen.lesen': 'Einstellungen ansehen',
    'assistent.lesen': 'Assistent: lesen',
    'assistent.versenden': 'Assistent: Entwürfe und Versand',
  };
</script>

<Kopf titel="Konto" text="Ihr Zugang zur Newsletter-Verwaltung." />

<div class="grid gap-4 lg:grid-cols-2">
  <section class="rounded-xl border p-5" aria-labelledby="person">
    <h2 id="person" class="text-base">Person</h2>
    <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
      <dt class="text-muted-foreground">Name</dt><dd class="m-0">{s.benutzer.name}</dd>
      <dt class="text-muted-foreground">E-Mail</dt><dd class="m-0 break-all">{s.benutzer.email}</dd>
      <dt class="text-muted-foreground">Gruppen</dt><dd class="m-0">{s.benutzer.gruppen.join(', ') || 'keine'}</dd>
      <dt class="text-muted-foreground">Angelegt</dt><dd class="m-0">{datum(s.benutzer.angelegt)}</dd>
    </dl>
  </section>
  <section class="rounded-xl border p-5" aria-labelledby="rechte">
    <h2 id="rechte" class="text-base">Rechte</h2>
    {#if s.rechte.length === 0}
      <p class="text-sm text-muted-foreground">Keine. Eine Person mit Zugang zu „Personen & Rechte“ kann Ihnen eine Gruppe zuweisen.</p>
    {:else}
      <ul class="m-0 flex list-none flex-col gap-1 p-0 text-sm">
        {#each s.rechte as r (r)}<li>{BESCHREIBUNG[r] ?? r}</li>{/each}
      </ul>
    {/if}
  </section>
  <section class="rounded-xl border p-5 lg:col-span-2" aria-labelledby="passkeys">
    <div class="mb-3 flex flex-wrap items-center justify-between gap-3">
      <h2 id="passkeys" class="m-0 text-base">Passkeys</h2>
      <Button variant="outline" size="sm" disabled={!moeglich} onclick={() => { neu = true; neuFehler = null; }}><Plus size={16} aria-hidden="true" />Passkey hinzufügen</Button>
    </div>
    <p class="text-sm text-muted-foreground">Legen Sie am besten für ein zweites Gerät (z. B. Ihr Handy) einen weiteren Passkey an, damit Sie bei Verlust nicht ausgesperrt sind.</p>
    {#if !moeglich}<div class="mb-3"><Meldung art="warnung">Dieser Browser kann keine Passkeys anlegen. Bitte einen aktuellen Browser verwenden.</Meldung></div>{/if}
    {#if meldung}<div class="mb-3"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}
    {#if ladeFehler}
      <Meldung>{ladeFehler}</Meldung>
    {:else if !passkeys}
      <Laden />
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
              {#if passkeys.length > 1}
                <Button variant="destructive" size="sm" onclick={() => (entfernenFrage = p)} aria-label="Passkey {p.name} entfernen">Entfernen</Button>
              {/if}
            </div>
            {#if passkeys.length === 1}
              <p class="m-0 flex basis-full items-start gap-1.5 border-t pt-2 text-xs text-muted-foreground">
                <Info size={14} class="mt-px shrink-0" aria-hidden="true" />Ihr einziger Passkey lässt sich nicht entfernen, sonst könnten Sie sich nicht mehr anmelden.
              </p>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
</div>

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
      <Dialog.Description>Mit diesem Passkey können Sie sich danach nicht mehr anmelden. Ihre anderen Passkeys bleiben gültig.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (entfernenFrage = null)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={() => entfernenFrage && entfernen(entfernenFrage)}>Entfernen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
