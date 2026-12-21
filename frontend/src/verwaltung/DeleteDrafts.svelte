<script module lang="ts">
  export type DraftRef = { id: number; subject: string };
  /** What the server did: see `Store::delete_drafts`. */
  export type Deletion = { deleted: DraftRef[]; skipped: DraftRef[]; missing: number };

  const drafts = (n: number) => (n === 1 ? '1 Entwurf' : `${n} Entwürfe`);

  /** The result in words; a warning if not everything that was ticked is gone. */
  export function deletionMessage(d: Deletion): { art: 'ok' | 'warnung'; text: string } {
    const parts = [d.deleted.length ? `${drafts(d.deleted.length)} gelöscht.` : 'Nichts gelöscht.'];
    if (d.skipped.length) {
      const names = d.skipped.map((s) => `„${s.subject}“`).join(', ');
      parts.push(`Nicht gelöscht, weil schon freigegeben: ${names}. ${d.skipped.length === 1 ? 'Der Newsletter steht' : 'Diese Newsletter stehen'} unter „Versände“.`);
    }
    if (d.missing) parts.push(`${drafts(d.missing)} gab es nicht mehr.`);
    return { art: d.skipped.length || d.missing ? 'warnung' : 'ok', text: parts.join(' ') };
  }
</script>

<script lang="ts">
  // "Delete" for one draft or several: asks with the subjects first, and deleting is for good.
  import { Trash2 } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';

  let { choice, size = 'default', ondone }: {
    choice: DraftRef[];
    size?: 'sm' | 'default';
    ondone: (result: Deletion) => unknown;
  } = $props();

  let open = $state(false);
  let running = $state(false);
  let error = $state<string | null>(null);

  async function remove() {
    running = true;
    error = null;
    const r = await anfrage<Deletion>('POST', 'drafts/delete', { ids: choice.map((d) => d.id), confirm: true });
    running = false;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    open = false;
    await ondone(r.daten);
  }
</script>

<Button type="button" variant="destructive" {size} onclick={() => { error = null; open = true; }}>
  <Trash2 size={16} aria-hidden="true" />Löschen
</Button>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg">
    <Dialog.Header>
      <Dialog.Title>{choice.length === 1 ? 'Entwurf löschen?' : `${choice.length} Entwürfe löschen?`}</Dialog.Title>
      <Dialog.Description>Das lässt sich nicht rückgängig machen.</Dialog.Description>
    </Dialog.Header>
    <ul class="m-0 grid max-h-[40dvh] min-w-0 list-none gap-1 overflow-y-auto rounded-xl border p-3 text-sm [overflow-wrap:anywhere]">
      {#each choice as d (d.id)}<li class="font-medium">{d.subject}</li>{/each}
    </ul>
    {#if error}<Meldung>Nichts wurde gelöscht. {error}</Meldung>{/if}
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
      <Button type="button" variant="destructive" disabled={running} onclick={remove}>{running ? 'Wird gelöscht …' : 'Endgültig löschen'}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
