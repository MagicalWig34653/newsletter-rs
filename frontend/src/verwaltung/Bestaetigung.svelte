<script lang="ts">
  // Vor sensiblen Änderungen noch einmal Passkey oder Passwort (Server: 403 „bestaetigung“, siehe api.svelte.ts).
  import { KeyRound, Lock } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import { onMount } from 'svelte';
  import { anfrage, nachfrage } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';
  import { passkeyFehler, passkeyHolen } from './passkey';

  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  // Welche Wege diese Person hat; bis die Antwort da ist, wird keiner angeboten.
  let wege = $state<{ passkey: boolean; passwort: boolean; zweistufig: boolean } | null>(null);
  let passwort = $state('');
  let code = $state('');

  onMount(async () => {
    const r = await anfrage<{ passwort: boolean; zweistufig: boolean; passkeys: number; nur_mit_zweiter_stufe: boolean }>('GET', 'konto/anmeldung');
    const d = r.daten;
    wege =
      r.status === 200
        ? { passkey: d.passkeys > 0, passwort: d.passwort && (d.zweistufig || !d.nur_mit_zweiter_stufe), zweistufig: d.zweistufig }
        : { passkey: true, passwort: false, zweistufig: false };
  });

  async function mitPasswort(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft) return;
    if (!passwort) {
      fehler = 'Bitte das Passwort eintragen.';
      return;
    }
    laeuft = true;
    fehler = null;
    const r = await anfrage('POST', 'bestaetigung', { passwort, code });
    laeuft = false;
    if (r.status === 200) nachfrage.beenden(true);
    else fehler = r.fehler;
  }

  async function bestaetigen() {
    if (laeuft) return;
    laeuft = true;
    fehler = null;
    try {
      const o = await anfrage<Record<string, unknown>>('POST', 'bestaetigung/optionen');
      if (o.status !== 200) {
        fehler = o.fehler;
        return;
      }
      let antwort: Record<string, unknown>;
      try {
        antwort = await passkeyHolen(o.daten);
      } catch (e) {
        fehler = passkeyFehler(e);
        return;
      }
      const r = await anfrage('POST', 'bestaetigung', { credential: antwort });
      if (r.status === 200) nachfrage.beenden(true);
      else fehler = r.fehler;
    } finally {
      laeuft = false;
    }
  }
</script>

<Dialog.Root open onOpenChange={(o) => { if (!o) nachfrage.beenden(false); }}>
  <Dialog.Content class="gap-3 p-6 sm:max-w-md" showCloseButton={false}>
    <span class="grid size-12 place-items-center rounded-xl bg-brand-soft text-foreground" aria-hidden="true"><Lock size={22} /></span>
    <Dialog.Header>
      <Dialog.Title class="text-lg">Bitte bestätigen Sie, dass Sie es sind</Dialog.Title>
      <Dialog.Description>{nachfrage.text}</Dialog.Description>
    </Dialog.Header>
    {#if fehler}<Meldung>{fehler}</Meldung>{/if}
    {#if !wege}
      <p class="m-0 text-sm text-muted-foreground" role="status">Einen Moment …</p>
    {:else}
      {#if wege.passwort}
        <form class="flex flex-col gap-3" onsubmit={mitPasswort} novalidate>
          <Feld id="bestaetigen-passwort" titel="Passwort">
            <Input id="bestaetigen-passwort" type="password" class="h-11" autocomplete="current-password" bind:value={passwort} />
          </Feld>
          {#if wege.zweistufig}
            <Feld id="bestaetigen-code" titel="Code aus der App oder Wiederherstellungscode">
              <Input id="bestaetigen-code" class="h-11" autocomplete="one-time-code" spellcheck="false" maxlength={20} bind:value={code} />
            </Feld>
          {/if}
          <Button type="submit" class="h-11 w-full bg-brand text-brand-foreground hover:bg-brand/90" disabled={laeuft}>Mit Passwort bestätigen</Button>
        </form>
      {/if}
      {#if wege.passkey}
        <Button variant={wege.passwort ? 'outline' : 'default'} class="h-11 w-full {wege.passwort ? '' : 'bg-brand text-brand-foreground hover:bg-brand/90'}" disabled={laeuft} onclick={bestaetigen}>
          <KeyRound size={17} aria-hidden="true" />{laeuft && !wege.passwort ? 'Warte auf den Passkey …' : 'Mit Passkey bestätigen'}
        </Button>
      {/if}
    {/if}
    <Button variant="outline" class="h-11 w-full" onclick={() => nachfrage.beenden(false)}>Abbrechen</Button>
    <p class="m-0 text-xs text-muted-foreground">Die Bestätigung gilt 5 Minuten, auch für weitere sensible Änderungen.</p>
  </Dialog.Content>
</Dialog.Root>
