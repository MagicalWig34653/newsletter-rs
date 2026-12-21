<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import type { Block } from './blocks';

  // "In Bausteine umwandeln": the server recognises headings, texts, images, buttons and lines in pasted HTML
  // (`mail-blocks/convert`); the rest stays as an HTML piece. Before and after stand side by side (on a phone one
  // at a time); nothing changes until "Übernehmen", which hands the blocks to the editor. The editor saves them
  // like any other change, and "Rückgängig" brings the pasted mail back.
  let { open = $bindable(), html, ontake }: { open: boolean; html: string; ontake: (blocks: Block[]) => void } = $props();

  type Converted = { blocks: Block[]; summary: string; html: string };
  type Preview = { url: string | null };
  let result = $state<Converted | null>(null);
  let urls = $state<{ before: string; after: string } | null>(null);
  let failure = $state<string | null>(null);
  // A refusal from the server (nothing to recognise) does not change on a second try; a lost connection might.
  let retry = $state(false);
  let side = $state<'before' | 'after'>('after');
  let round = 0;

  // The mail as it goes out (with sender and footer), served by the server into a frame without scripts.
  async function previewUrl(mail: string): Promise<string | null> {
    const r = await anfrage<Preview>('POST', 'versaende/vorschau', { id: null, betreff: '', text: '', html: mail });
    return r.status === 200 ? r.daten.url : null;
  }

  async function load() {
    const mine = ++round;
    result = null;
    urls = null;
    failure = null;
    side = 'after';
    const r = await anfrage<Converted>('POST', 'mail-blocks/convert', { html });
    if (mine !== round) return;
    if (r.status !== 200) {
      retry = r.status !== 422;
      failure = r.status === 422 && r.fehler ? r.fehler : 'Die Mail lässt sich gerade nicht umwandeln. Sie bleibt, wie sie ist.';
      return;
    }
    const [before, after] = await Promise.all([previewUrl(html), previewUrl(r.daten.html)]);
    if (mine !== round) return;
    if (!before || !after) {
      retry = true;
      failure = 'Der Vergleich lässt sich gerade nicht anzeigen. Die Mail bleibt, wie sie ist.';
      return;
    }
    result = r.daten;
    urls = { before, after };
  }

  $effect(() => {
    if (open) void load();
    else round++;
  });

  function take() {
    if (!result) return;
    ontake(result.blocks);
    open = false;
  }

  const toggle = 'inline-flex h-8 flex-1 cursor-pointer items-center justify-center rounded-md border-0 bg-transparent px-3 text-sm font-medium aria-pressed:bg-background aria-pressed:shadow-sm';
</script>

{#snippet pane(which: 'before' | 'after', url: string)}
  <figure class="m-0 flex min-h-0 min-w-0 flex-1 flex-col gap-2 {side === which ? 'flex' : 'max-lg:hidden'}" data-testid="convert-{which}">
    <figcaption class="text-sm font-semibold">{which === 'before' ? 'Vorher: die eingefügte Mail' : 'Nachher: mit Bausteinen'}</figcaption>
    <div class="min-h-0 flex-1 overflow-hidden rounded-lg border bg-muted/40 p-2">
      <!-- Empty sandbox: no scripts, no forms, no access to the administration. -->
      <iframe title={which === 'before' ? 'Mail vorher' : 'Mail nachher'} src={url} sandbox="" referrerpolicy="no-referrer" class="block h-full min-h-[24rem] w-full border-0 bg-white"></iframe>
    </div>
  </figure>
{/snippet}

<Dialog.Root bind:open>
  <Dialog.Content class="flex h-[92vh] w-[96vw] max-w-[96vw] flex-col gap-4 sm:max-w-[min(96vw,1400px)]" data-testid="convert-dialog">
    <Dialog.Header>
      <Dialog.Title>In Bausteine umwandeln</Dialog.Title>
      <Dialog.Description>
        Links die Mail, wie sie jetzt ist, rechts mit Bausteinen. Texte und Links bleiben gleich; was das Programm nicht sicher
        erkennt, bleibt als HTML-Stück, wie es war. Gespeichert wird erst mit „Übernehmen“.
      </Dialog.Description>
    </Dialog.Header>

    {#if failure}
      <Meldung art="warnung">{failure}</Meldung>
      {#if retry}
        <div class="flex"><Button type="button" variant="outline" onclick={() => void load()}>Erneut versuchen</Button></div>
      {/if}
    {:else if !result || !urls}
      <div class="min-h-0 flex-1"><Laden form="vorschau" text="Die Mail wird umgewandelt …" /></div>
    {:else}
      <p class="m-0 text-sm" role="status" data-testid="convert-summary">{result.summary}</p>
      <div class="flex gap-1 rounded-lg bg-muted p-1 lg:hidden" role="group" aria-label="Ansicht">
        <button type="button" class={toggle} aria-pressed={side === 'before'} onclick={() => (side = 'before')}>Vorher</button>
        <button type="button" class={toggle} aria-pressed={side === 'after'} onclick={() => (side = 'after')}>Nachher</button>
      </div>
      <div class="flex min-h-0 flex-1 gap-4">
        {@render pane('before', urls.before)}
        {@render pane('after', urls.after)}
      </div>
    {/if}

    <Dialog.Footer class="gap-2">
      <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
      {#if !failure}
        <Button type="button" disabled={!result || !urls} onclick={take} data-testid="convert-take">Übernehmen</Button>
      {/if}
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
