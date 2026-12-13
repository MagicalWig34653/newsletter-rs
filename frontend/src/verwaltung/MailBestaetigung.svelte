<script lang="ts">
  // Gemeinsame Rückfrage vor jeder Mail, die eine Aktion der Verwaltung auslöst (Server: 428 „mail_bestaetigung“,
  // siehe api.svelte.ts). Sie nennt immer, an wen und was verschickt wird; „Zurück“ lässt alle Eingaben stehen.
  import { Mail } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { mailfrage } from './api.svelte';

  const m = $derived(mailfrage.angaben);
  // Ein Doppelklick auf den Knopf zählt einmal (der Server fängt das zusätzlich ab).
  let abgeschickt = false;

  function senden() {
    if (abgeschickt) return;
    abgeschickt = true;
    mailfrage.beenden(true);
  }
</script>

<Dialog.Root open onOpenChange={(o) => { if (!o && !abgeschickt) mailfrage.beenden(false); }}>
  <Dialog.Content class="gap-3 p-6 sm:max-w-md" showCloseButton={false} data-testid="mail-rueckfrage">
    <span class="grid size-12 place-items-center rounded-xl bg-brand-soft text-foreground" aria-hidden="true"><Mail size={22} /></span>
    {#if m}
      <Dialog.Header>
        <Dialog.Title class="text-lg">Jetzt geht eine E-Mail an {m.an} raus</Dialog.Title>
        <Dialog.Description>{m.inhalt} Erst wenn Sie „{m.knopf}“ wählen, geht die Mail raus; bis dahin ändert sich nichts.</Dialog.Description>
      </Dialog.Header>
      <dl class="m-0 grid gap-2 rounded-lg border border-border bg-muted/40 p-3 text-sm">
        <div><dt class="text-xs text-muted-foreground">An</dt><dd class="m-0 break-words font-medium">{m.an}</dd></div>
        <div><dt class="text-xs text-muted-foreground">Betreff</dt><dd class="m-0 break-words">{m.betreff}</dd></div>
        <div><dt class="text-xs text-muted-foreground">Absender</dt><dd class="m-0 break-words">{m.absender}</dd></div>
        {#if m.gueltig}<div><dt class="text-xs text-muted-foreground">Link gültig</dt><dd class="m-0">{m.gueltig}, nur einmal verwendbar</dd></div>{/if}
      </dl>
      {#if m.hinweis}<p class="m-0 text-sm text-muted-foreground">{m.hinweis}</p>{/if}
      <Button class="h-11 w-full bg-brand text-brand-foreground hover:bg-brand/90" onclick={senden}>{m.knopf}</Button>
      <Button variant="outline" class="h-11 w-full" onclick={() => mailfrage.beenden(false)}>Zurück</Button>
    {/if}
  </Dialog.Content>
</Dialog.Root>
