<script lang="ts">
  // The question before a finished newsletter goes out again to those it did not reach (card 8F648176).
  import { Button } from '$lib/components/ui/button';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import * as Dialog from '$lib/components/ui/dialog';
  import Meldung from './Meldung.svelte';
  import { anfrage, zahl } from './api.svelte';

  export type Resend = { allowed: boolean; not_delivered: number; unclear_count: number; unclear: string[] };
  let { open = $bindable(false), id, resend, onsent }: { open: boolean; id: number; resend: Resend; onsent: (recipients: number) => void } = $props();

  let include = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  const recipients = $derived(resend.not_delivered + (include ? resend.unclear_count : 0));
  const people = (n: number) => (n === 1 ? '1 Person' : `${zahl(n)} Personen`);

  // Every opening starts with the unclear ones left out.
  $effect(() => {
    if (open) {
      include = false;
      error = null;
    }
  });

  async function send() {
    busy = true;
    error = null;
    const r = await anfrage<{ recipients: number }>('POST', `campaigns/${id}/resend`, { include_unclear: include });
    busy = false;
    if (r.status === 200) {
      open = false;
      onsent(r.daten.recipients);
    } else error = r.fehler ?? '';
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-md" data-testid="resend">
    <Dialog.Header>
      <Dialog.Title>Noch einmal senden?</Dialog.Title>
      <Dialog.Description>
        {#if resend.not_delivered}Dieselbe Mail geht an {people(resend.not_delivered)}, die sie sicher nicht bekommen {resend.not_delivered === 1 ? 'hat' : 'haben'}.{:else}Übrig sind nur unklare Adressen. Senden geht erst mit Haken.{/if}
        Wer schon zugestellt ist, bekommt nichts. Wer sich inzwischen abgemeldet hat, wird übersprungen.
      </Dialog.Description>
    </Dialog.Header>
    {#if resend.unclear_count}
      <div class="text-sm">
        <label class="flex cursor-pointer items-start gap-2.5 pointer-coarse:min-h-11">
          <Checkbox bind:checked={include} class="mt-0.5" />
          <span class="font-medium">{resend.not_delivered ? 'Auch die' : 'Die'} {resend.unclear_count === 1 ? 'unklare Adresse' : `${zahl(resend.unclear_count)} unklaren Adressen`} mitschicken</span>
        </label>
        <ul class="m-0 mt-2 flex max-h-32 list-none flex-col gap-1 overflow-y-auto p-0 pl-7 text-muted-foreground" aria-label="Unklare Adressen">
          {#each resend.unclear as address, i (i)}<li class="break-all">{address}</li>{/each}
        </ul>
        {#if include}<div class="mt-3"><Meldung art="warnung">{resend.unclear_count === 1 ? 'Diese Person hat die Mail vielleicht schon und bekommt sie dann ein zweites Mal.' : 'Diese Personen haben die Mail vielleicht schon und bekommen sie dann ein zweites Mal.'}</Meldung></div>{/if}
      </div>
    {/if}
    {#if error}<Meldung art="fehler">{error}</Meldung>{/if}
    <Dialog.Footer>
      <Button type="button" variant="outline" class="max-lg:h-11" onclick={() => (open = false)}>Abbrechen</Button>
      <Button type="button" class="max-lg:h-11" disabled={busy || recipients === 0} onclick={send}>{busy ? 'Wird geprüft …' : recipients === 0 ? 'Senden' : `An ${people(recipients)} senden`}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
