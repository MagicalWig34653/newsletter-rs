<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { app, href, leave } from './api.svelte';
  import { leftDrafts, type LeftDraft } from './left-drafts.svelte';
  import Meldung from './Meldung.svelte';

  const notes = $derived(leftDrafts.list.filter((e) => e.visible));
  $effect(() => {
    for (const e of notes) e.told = true;
  });
  const stored = $derived(leftDrafts.stored?.path === app.pfad ? leftDrafts.stored : null);
  // Gone with the page it was said on.
  $effect(() => {
    if (leftDrafts.stored && leftDrafts.stored.path !== app.pfad) leftDrafts.stored = null;
  });

  const problem = (e: LeftDraft<unknown>) =>
    e.autosave.state === 'failed'
      ? // „Bitte später noch einmal versuchen“ would contradict the sentence after it.
        `${e.reason().replace(' Bitte später noch einmal versuchen.', '')} Das Speichern wird alle 10 Sekunden erneut versucht.`
      : e.autosave.state === 'conflict'
        ? 'Jemand hat den Entwurf inzwischen geändert. Im Entwurf wählen Sie, welche Fassung gilt.'
        : e.autosave.state === 'invalid'
          ? 'Ein Feld muss noch berichtigt werden, der Entwurf zeigt welches.'
          : 'Der Server antwortet gerade nicht.';

  function unload(event: BeforeUnloadEvent) {
    if (!leave.agreed && leftDrafts.holds) event.preventDefault();
  }
</script>

<svelte:window onbeforeunload={unload} />

{#each notes as e (e.id)}
  <div class="mb-3" data-testid="left-draft">
    <Meldung art={e.autosave.state === 'failed' ? 'fehler' : 'warnung'}>
      <strong>Ihre letzte Änderung am Entwurf „{e.subject()}“ ist noch nicht gespeichert.</strong>
      {problem(e)} Ihr Text bleibt erhalten, solange Sie diesen Tab nicht schließen oder neu laden.
      <span class="mt-2 block text-foreground">
        <Button variant="outline" size="sm" href={href(`/drafts/${e.id}`)}>Zurück zum Entwurf</Button>
      </span>
    </Meldung>
  </div>
{/each}
{#if stored}
  <div class="mb-3" data-testid="left-draft-saved">
    <Meldung art="ok">Der Entwurf „{stored.subject}“ ist jetzt gespeichert.</Meldung>
  </div>
{/if}
