<script lang="ts">
  // A setup link to pass on by hand. It is shown once and never sent anywhere from here.
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import Meldung from './Meldung.svelte';

  type Shown = { title: string; name: string; link: string; lost: string };
  let { shown = $bindable() }: { shown: Shown | null } = $props();
  let copied = $state<boolean | null>(null);

  async function copy() {
    try {
      await navigator.clipboard.writeText(shown!.link);
      copied = true;
    } catch {
      copied = false;
    }
  }
</script>

<Dialog.Root open={shown !== null} onOpenChange={(o) => { if (!o) { shown = null; copied = null; } }}>
  <Dialog.Content class="max-h-[90dvh] overflow-y-auto sm:max-w-md">
    {#if shown}
      <Dialog.Header>
        <Dialog.Title>{shown.title}</Dialog.Title>
        <Dialog.Description>Es ging keine E-Mail raus. Geben Sie diesen Link nur {shown.name} selbst. Wer ihn öffnet, richtet den Zugang ein.</Dialog.Description>
      </Dialog.Header>
      <div class="grid min-w-0 gap-2 text-sm">
        <label class="grid gap-1.5 font-medium">
          Link
          <textarea class="w-full min-w-0 resize-none rounded-lg border border-input bg-muted px-3 py-2 font-normal break-all" rows="3" readonly value={shown.link} onfocus={(e) => e.currentTarget.select()}></textarea>
        </label>
        <p class="m-0 text-muted-foreground">48 Stunden gültig, einmal benutzbar. {shown.lost}</p>
        <p class="m-0 text-muted-foreground">Am sichersten ohne E-Mail ist ein Passkey. Mit Passwort braucht ein neues Gerät sonst einen Code per E-Mail.</p>
        {#if copied === false}<Meldung>Kopieren ging nicht. Bitte den Link markieren und selbst kopieren.</Meldung>{/if}
      </div>
      <Dialog.Footer>
        <Button variant="outline" onclick={copy}>{copied ? 'Kopiert' : 'Link kopieren'}</Button>
        <Button onclick={() => { shown = null; copied = null; }}>Fertig</Button>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>
