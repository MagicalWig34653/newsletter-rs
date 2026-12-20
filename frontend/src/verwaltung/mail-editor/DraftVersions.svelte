<script lang="ts">
  // "Frühere Fassungen" of a draft (concept 6): what the draft looked like before a save changed it. Bringing one
  // back keeps the content until now as an earlier version too, so nothing is lost either way.
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, zeit } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Version = { id: number; subject: string; edited_at: string | null; edited_by: string | null; kind: 'blocks' | 'html' | 'text'; excerpt: string };

  let {
    open = $bindable(false),
    draft,
    editable,
    before,
    onrestored,
  }: {
    open: boolean;
    draft: number;
    editable: boolean;
    /** Saves what is not saved yet; false = not saved, nothing is restored. */
    before: () => Promise<boolean>;
    onrestored: () => Promise<void>;
  } = $props();

  let list = $state<Version[] | null>(null);
  let failed = $state<string | null>(null);
  let asking = $state<Version | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  const kinds = { blocks: 'Bausteine', html: 'HTML', text: 'Nur Text' } as const;

  async function load() {
    failed = null;
    list = null;
    const r = await anfrage<{ versions: Version[] }>('GET', `versaende/${draft}/versions`);
    if (r.status === 200) list = r.daten.versions;
    else failed = r.fehler ?? 'Die früheren Fassungen lassen sich gerade nicht laden.';
  }
  $effect(() => {
    if (open) {
      asking = null;
      error = null;
      void load();
    }
  });

  async function restore(v: Version) {
    busy = true;
    error = null;
    if (!(await before())) {
      busy = false;
      error = 'Ihre letzte Änderung ist noch nicht gespeichert. Bitte kurz warten und erneut versuchen.';
      return;
    }
    const r = await anfrage('POST', `versaende/${draft}/versions/restore`, { version: v.id });
    busy = false;
    if (r.status === 200) {
      open = false;
      await onrestored();
    } else error = r.fehler ?? 'Die Fassung ließ sich nicht zurückholen.';
  }
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-xl" data-testid="draft-versions">
    <Dialog.Header>
      <Dialog.Title>Frühere Fassungen</Dialog.Title>
      <Dialog.Description>
        Beim Speichern bleibt der Stand davor erhalten: höchstens alle zwei Minuten, immer bevor jemand anderes ändert,
        und die letzten 30.
      </Dialog.Description>
    </Dialog.Header>
    {#if error}<Meldung>{error}</Meldung>{/if}
    {#if failed}
      <Meldung>{failed} <button type="button" class="cursor-pointer border-0 bg-transparent p-0 font-semibold underline" onclick={() => void load()}>Erneut versuchen</button></Meldung>
    {:else if !list}
      <Laden text="Frühere Fassungen werden geladen …" />
    {:else if !list.length}
      <p class="m-0 rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
        Noch keine frühere Fassung. Sobald der Entwurf geändert und gespeichert ist, steht der Stand davor hier.
      </p>
    {:else}
      <ul class="m-0 flex list-none flex-col gap-2 p-0">
        {#each list as v (v.id)}
          <li class="flex flex-col gap-2 rounded-lg border p-3">
            <div class="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
              <span class="text-sm font-medium">{v.edited_at ? zeit(v.edited_at) : 'Ohne Zeitangabe'}{v.edited_by ? ` · ${v.edited_by}` : ''}</span>
              <span class="text-xs text-muted-foreground">{kinds[v.kind]}</span>
            </div>
            <p class="m-0 truncate text-sm" title={v.subject}>{v.subject}</p>
            {#if v.excerpt}<p class="m-0 line-clamp-2 text-xs text-muted-foreground">{v.excerpt}</p>{/if}
            {#if editable}
              {#if asking?.id === v.id}
                <div class="flex flex-wrap items-center gap-2 rounded-md bg-muted p-2">
                  <span class="text-sm">Diese Fassung zurückholen? Der jetzige Stand bleibt als frühere Fassung erhalten.</span>
                  <Button type="button" size="sm" disabled={busy} onclick={() => void restore(v)}>{busy ? 'Wird zurückgeholt …' : 'Zurückholen'}</Button>
                  <Button type="button" size="sm" variant="outline" disabled={busy} onclick={() => (asking = null)}>Abbrechen</Button>
                </div>
              {:else}
                <div><Button type="button" size="sm" variant="outline" onclick={() => (asking = v)}>Zurückholen …</Button></div>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </Dialog.Content>
</Dialog.Root>
