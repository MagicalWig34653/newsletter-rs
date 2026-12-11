<script lang="ts">
  // Vor sensiblen Änderungen noch einmal der Passkey (Server: 403 „bestaetigung“, siehe api.svelte.ts).
  import { KeyRound, Lock } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, nachfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';
  import { passkeyFehler, passkeyHolen } from './passkey';

  let fehler = $state<string | null>(null);
  let laeuft = $state(false);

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
    <Button class="h-11 w-full bg-brand text-brand-foreground hover:bg-brand/90" disabled={laeuft} onclick={bestaetigen}>
      <KeyRound size={17} aria-hidden="true" />{laeuft ? 'Warte auf den Passkey …' : 'Mit Passkey bestätigen'}
    </Button>
    <Button variant="outline" class="h-11 w-full" onclick={() => nachfrage.beenden(false)}>Abbrechen</Button>
    <p class="m-0 text-xs text-muted-foreground">Die Bestätigung gilt 5 Minuten, auch für weitere sensible Änderungen.</p>
  </Dialog.Content>
</Dialog.Root>
