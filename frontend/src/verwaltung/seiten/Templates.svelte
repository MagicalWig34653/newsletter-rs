<script lang="ts">
  // The templates of the customer: small picture, name, rename and delete. New ones come from an open draft
  // ("Als Vorlage speichern"); a new draft from one is started under "Entwürfe" ("Aus Vorlage").
  import { onMount } from 'svelte';
  import { Pencil, Trash2 } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, datum, href } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import TemplateThumb from '../TemplateThumb.svelte';
  import type { TemplateInfo } from '../templates';

  let list = $state<TemplateInfo[] | null>(null);
  let loadError = $state<string | null>(null);
  let notice = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string } | null>(null);

  async function load() {
    loadError = null;
    const r = await anfrage<{ templates: TemplateInfo[] }>('GET', 'templates');
    if (r.status === 200) list = r.daten.templates;
    else loadError = r.fehler;
  }
  onMount(load);

  let renaming = $state<TemplateInfo | null>(null);
  let newName = $state('');
  let deleting = $state<TemplateInfo | null>(null);
  let running = $state(false);
  let error = $state<string | null>(null);

  const renameOpen = $derived(renaming !== null);
  const deleteOpen = $derived(deleting !== null);

  function startRename(t: TemplateInfo) {
    renaming = t;
    newName = t.name;
    error = null;
  }
  async function rename(e: SubmitEvent) {
    e.preventDefault();
    if (!renaming) return;
    running = true;
    error = null;
    const r = await anfrage('POST', `templates/${renaming.id}`, { name: newName });
    running = false;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    notice = { art: 'ok', text: `Die Vorlage heißt jetzt „${newName.trim()}“.` };
    renaming = null;
    await load();
  }
  async function remove() {
    if (!deleting) return;
    running = true;
    error = null;
    const r = await anfrage('POST', `templates/${deleting.id}/delete`, {});
    running = false;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    notice = { art: 'ok', text: `Die Vorlage „${deleting.name}“ ist gelöscht. Entwürfe, die daraus entstanden sind, bleiben.` };
    deleting = null;
    await load();
  }
</script>

<Kopf titel="Vorlagen" text="Fertige Entwürfe zum Wiederverwenden. Aus einer Vorlage entsteht beim nächsten Mal mit „Aus Vorlage“ unter „Entwürfe“ ein neuer Entwurf." />

{#if notice}<div class="mb-4"><Meldung art={notice.art}>{notice.text}</Meldung></div>{/if}

<div class="page-fill">
  {#if loadError}
    <Ladefehler text={loadError} erneut={load} />
  {:else if !list}
    <Laden form="kacheln" />
  {:else if list.length === 0}
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      Noch keine Vorlagen. Öffnen Sie unter <a class="font-medium underline underline-offset-4" href={href('/drafts')}>Entwürfe</a> einen fertigen Entwurf und wählen Sie „Als Vorlage speichern“.
    </div>
  {:else}
    <div class="page-scroll">
      <ul class="m-0 grid list-none gap-4 p-0 sm:grid-cols-2 xl:grid-cols-3">
        {#each list as t (t.id)}
          <li class="list-row flex min-w-0 flex-col gap-3 rounded-xl border p-4" data-testid="template-card">
            <TemplateThumb id={t.id} name={t.name} />
            <div class="min-w-0">
              <h2 class="m-0 text-base wrap-break-word sm:truncate">{t.name}</h2>
              {#if t.subject}<p class="m-0 text-sm wrap-break-word text-muted-foreground sm:truncate">Betreff: {t.subject}</p>{/if}
              <p class="m-0 text-xs text-muted-foreground">{t.newsletter ? `${t.newsletter} · ` : ''}Geändert {datum(t.updated)}</p>
            </div>
            {#if t.editable && app.darf('versand.bearbeiten')}
              <div class="mt-auto flex flex-wrap gap-2">
                <Button type="button" variant="outline" size="sm" onclick={() => startRename(t)} aria-label={`Vorlage ${t.name} umbenennen`}><Pencil size={16} aria-hidden="true" />Umbenennen</Button>
                <Button type="button" variant="destructive" size="sm" onclick={() => { deleting = t; error = null; }} aria-label={`Vorlage ${t.name} löschen`}><Trash2 size={16} aria-hidden="true" />Löschen</Button>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<Dialog.Root open={renameOpen} onOpenChange={(o) => { if (!o) renaming = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <form class="grid gap-4" onsubmit={rename} novalidate>
      <Dialog.Header><Dialog.Title>Vorlage umbenennen</Dialog.Title></Dialog.Header>
      <Feld id="rename-template" titel="Neuer Name">
        <Input id="rename-template" bind:value={newName} maxlength={120} autocomplete="off" />
      </Feld>
      {#if error}<Meldung>Nicht umbenannt. {error}</Meldung>{/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (renaming = null)}>Abbrechen</Button>
        <Button type="submit" disabled={running || !newName.trim()}>{running ? 'Wird gespeichert …' : 'Umbenennen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={deleteOpen} onOpenChange={(o) => { if (!o) deleting = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Vorlage löschen?</Dialog.Title>
      <Dialog.Description>„{deleting?.name}“ wird endgültig gelöscht. Entwürfe, die daraus entstanden sind, bleiben.</Dialog.Description>
    </Dialog.Header>
    {#if error}<Meldung>Nichts gelöscht. {error}</Meldung>{/if}
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (deleting = null)}>Abbrechen</Button>
      <Button type="button" variant="destructive" disabled={running} onclick={remove}>{running ? 'Wird gelöscht …' : 'Endgültig löschen'}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
