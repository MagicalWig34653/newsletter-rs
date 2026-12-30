<script lang="ts">
  // "Aus Vorlage" when starting a new draft: pick one of the templates, a new draft with its content opens.
  import { onMount } from 'svelte';
  import { LayoutTemplate } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, geheZu, href } from './api.svelte';
  import Laden from './Laden.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Meldung from './Meldung.svelte';
  import TemplateThumb from './TemplateThumb.svelte';
  import type { TemplateInfo } from './templates';

  // `paper`: on the white of the mail canvas, also in the dark look.
  let { paper = false }: { paper?: boolean } = $props();

  let open = $state(false);
  let list = $state<TemplateInfo[] | null>(null);
  let loadError = $state<string | null>(null);
  let working = $state<number | null>(null);
  let error = $state<string | null>(null);

  async function load() {
    loadError = null;
    const r = await anfrage<{ templates: TemplateInfo[] }>('GET', 'templates');
    if (r.status === 200) list = r.daten.templates.filter((t) => t.editable);
    else loadError = r.fehler;
  }
  onMount(load);

  async function use(t: TemplateInfo) {
    working = t.id;
    error = null;
    const r = await anfrage<{ id: number }>('POST', `templates/${t.id}/draft`, {});
    working = null;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    app.meldung = { art: 'ok', text: `Neuer Entwurf aus der Vorlage „${t.name}“. Betreff, Bausteine und Text lassen sich ändern.` };
    open = false;
    geheZu(`/drafts/${r.daten.id}`);
  }
</script>

<Button type="button" variant="outline" class="max-lg:h-11 {paper ? 'border-[#d4d4d8] bg-white text-[#1f2937] hover:bg-[#f4f4f5] hover:text-[#1f2937]' : ''}" onclick={() => { error = null; open = true; }}><LayoutTemplate size={16} aria-hidden="true" />Aus Vorlage</Button>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-2xl">
    <Dialog.Header>
      <Dialog.Title>Neuer Entwurf aus einer Vorlage</Dialog.Title>
      <Dialog.Description>Die Vorlage bleibt unverändert. Der neue Entwurf ist ohne Empfängerauswahl und lässt sich frei ändern.</Dialog.Description>
    </Dialog.Header>
    {#if loadError}
      <Ladefehler text={loadError} erneut={load} />
    {:else if !list}
      <Laden form="kacheln" />
    {:else if list.length === 0}
      <p class="m-0 rounded-xl border border-dashed p-6 text-center text-sm text-muted-foreground">
        Noch keine Vorlage. Öffnen Sie einen fertigen Entwurf und wählen Sie „Als Vorlage speichern“. Alle Vorlagen stehen unter <a class="font-medium underline underline-offset-4" href={href('/templates')}>Vorlagen</a>.
      </p>
    {:else}
      {#if error}<Meldung>Der Entwurf wurde nicht angelegt. {error}</Meldung>{/if}
      <ul class="m-0 grid list-none gap-3 p-0 sm:grid-cols-2">
        {#each list as t (t.id)}
          <li class="flex min-w-0 flex-col gap-2 rounded-xl border p-3">
            <TemplateThumb id={t.id} name={t.name} />
            <div class="min-w-0">
              <p class="m-0 truncate font-medium">{t.name}</p>
              {#if t.newsletter}<p class="m-0 truncate text-xs text-muted-foreground">{t.newsletter}</p>{/if}
            </div>
            <Button type="button" size="sm" disabled={working !== null} onclick={() => use(t)} aria-label={`Neuen Entwurf aus der Vorlage ${t.name} anlegen`}>{working === t.id ? 'Wird angelegt …' : 'Diese Vorlage nehmen'}</Button>
          </li>
        {/each}
      </ul>
    {/if}
  </Dialog.Content>
</Dialog.Root>
