<script lang="ts">
  // "Als Vorlage speichern" for the open draft: asks for a name, then the draft's blocks and text are a template
  // of its newsletter. The draft itself stays as it is.
  import { LayoutTemplate } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import { anfrage } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';

  let { campaign, suggestion, disabled = false, ondone }: { campaign: number; suggestion: string; disabled?: boolean; ondone: (name: string) => unknown } = $props();

  let open = $state(false);
  let name = $state('');
  let running = $state(false);
  let error = $state<string | null>(null);

  function start() {
    name = suggestion.trim().slice(0, 120);
    error = null;
    open = true;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    running = true;
    error = null;
    const r = await anfrage('POST', 'templates', { campaign, name });
    running = false;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    open = false;
    await ondone(name.trim());
  }
</script>

<Button type="button" variant="outline" size="sm" {disabled} onclick={start}><LayoutTemplate size={16} aria-hidden="true" />Als Vorlage speichern</Button>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-md">
    <form class="grid gap-4" onsubmit={save} novalidate>
      <Dialog.Header>
        <Dialog.Title>Als Vorlage speichern</Dialog.Title>
        <Dialog.Description>Bausteine und Text dieses Entwurfs werden für spätere Newsletter gemerkt, ohne Empfänger. Der Entwurf bleibt, wie er ist. Neue Entwürfe aus der Vorlage lassen sich beliebig ändern.</Dialog.Description>
      </Dialog.Header>
      <Feld id="template-name" titel="Name der Vorlage" hinweis="Zum Beispiel „Monatsbrief“. Der Name erscheint nur in der Verwaltung.">
        <Input id="template-name" bind:value={name} maxlength={120} required autocomplete="off" />
      </Feld>
      {#if error}<Meldung>Die Vorlage ist nicht gespeichert. {error}</Meldung>{/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
        <Button type="submit" disabled={running || !name.trim()}>{running ? 'Wird gespeichert …' : 'Vorlage speichern'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
