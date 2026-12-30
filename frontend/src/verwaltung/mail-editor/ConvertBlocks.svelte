<script lang="ts">
  import { Sparkles } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import type { AiStatus } from './AiAssist.svelte';
  import type { Block } from './blocks';

  // "In Bausteine umwandeln": the server rebuilds pasted HTML from blocks by fixed rules (`mail-blocks/convert`);
  // what they cannot express stays as an HTML piece. Only when the person presses the button, Claude rebuilds it
  // instead (`ai-assist`, action `convert`): the mail then goes to Claude, and only checked blocks come back. Before and after stand side by side (on a phone one
  // at a time); nothing changes until "Übernehmen", which hands the blocks to the editor. The editor saves them
  // like any other change, and "Rückgängig" brings the pasted mail back.
  let {
    open = $bindable(),
    html,
    ai = null,
    ontake,
    onused = () => {},
  }: { open: boolean; html: string; ai?: AiStatus | null; ontake: (blocks: Block[]) => void; onused?: (used: number, limit: number) => void } = $props();

  type Converted = { blocks: Block[]; summary: string; html: string };
  type Preview = { url: string | null };
  let result = $state<Converted | null>(null);
  let urls = $state<{ before: string; after: string } | null>(null);
  let failure = $state<string | null>(null);
  // A refusal from the server (nothing to recognise) does not change on a second try; a lost connection might.
  let retry = $state(false);
  let side = $state<'before' | 'after'>('after');
  let asking = $state(false);
  let claudeFailure = $state<string | null>(null);
  let byClaude = $state(false);
  let round = 0;
  // Rules of the mail for narrow screens: only their padding can be taken over.
  const phoneRules = $derived(/@media[^{]*max-width/i.test(html));

  // The mail as it goes out (with sender and footer), served by the server into a frame without scripts.
  async function previewUrl(mail: string): Promise<string | null> {
    const r = await anfrage<Preview>('POST', 'campaigns/preview', { id: null, betreff: '', text: '', html: mail });
    return r.status === 200 ? r.daten.url : null;
  }

  async function load() {
    const mine = ++round;
    result = null;
    urls = null;
    failure = null;
    claudeFailure = null;
    asking = false;
    byClaude = false;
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

  async function askClaude() {
    const mine = ++round;
    asking = true;
    claudeFailure = null;
    type Proposal = { blocks: Block[]; text: string; html: string; used: number; limit: number };
    const r = await anfrage<Proposal>('POST', 'ai-assist', { action: 'convert', html });
    if (mine !== round) return;
    if (r.status !== 200) {
      asking = false;
      const why = (r.daten as { text?: string } | undefined)?.text;
      claudeFailure = why ?? 'Claude lässt sich gerade nicht erreichen. Es wurde nichts geändert.';
      return;
    }
    onused(r.daten.used, r.daten.limit);
    const [before, after] = await Promise.all([previewUrl(html), previewUrl(r.daten.html)]);
    if (mine !== round) return;
    asking = false;
    if (!before || !after) {
      claudeFailure = 'Der Vergleich lässt sich gerade nicht anzeigen. Es wurde nichts geändert.';
      return;
    }
    result = { blocks: r.daten.blocks, summary: r.daten.text, html: r.daten.html };
    urls = { before, after };
    failure = null;
    byClaude = true;
    side = 'after';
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

  // Mails are laid out for about 600 px. A narrower frame (phone) shows the whole mail scaled down instead of cutting
  // its right edge off; the page policy allows setting these styles through the style object. Scaled with a transform:
  // WebKit applies a CSS `zoom` on a frame a second time to the page inside it.
  const MAIL_WIDTH = 640;
  let box = $state({ before: { w: 0, h: 0 }, after: { w: 0, h: 0 } });
  const scale = (which: 'before' | 'after') => (box[which].w && box[which].w < MAIL_WIDTH ? box[which].w / MAIL_WIDTH : 1);

  const toggle = 'inline-flex h-8 flex-1 cursor-pointer items-center justify-center rounded-md border-0 bg-transparent px-3 text-sm font-medium aria-pressed:bg-background aria-pressed:shadow-sm';
</script>

{#snippet pane(which: 'before' | 'after', url: string)}
  <figure class="m-0 flex min-h-0 min-w-0 flex-1 flex-col gap-2 {side === which ? 'flex' : 'max-lg:hidden'}" data-testid="convert-{which}">
    <figcaption class="text-sm font-semibold">{which === 'before' ? 'Vorher: die eingefügte Mail' : 'Nachher: mit Bausteinen'}</figcaption>
    <div class="min-h-0 flex-1 rounded-lg border bg-muted/40 p-2">
      <div class="relative h-full overflow-hidden lg:min-h-[24rem]" bind:clientWidth={box[which].w} bind:clientHeight={box[which].h}>
        <!-- Empty sandbox: no scripts, no forms, no access to the administration. -->
        <iframe
          title={which === 'before' ? 'Mail vorher' : 'Mail nachher'}
          src={url}
          sandbox=""
          referrerpolicy="no-referrer"
          class="absolute inset-0 block h-full w-full border-0 bg-white"
          style:width={scale(which) < 1 ? `${MAIL_WIDTH}px` : null}
          style:height={scale(which) < 1 ? `${box[which].h / scale(which)}px` : null}
          style:transform={scale(which) < 1 ? `scale(${scale(which)})` : null}
          style:transform-origin="top left"
          data-testid="convert-frame"
        ></iframe>
      </div>
    </div>
  </figure>
{/snippet}

<Dialog.Root bind:open>
  <Dialog.Content class="flex {failure ? '' : 'h-[92vh]'} w-[96vw] max-w-[96vw] flex-col gap-4 sm:max-w-[min(96vw,1400px)]" data-testid="convert-dialog">
    <Dialog.Header>
      <Dialog.Title>In Bausteine umwandeln</Dialog.Title>
      <Dialog.Description class="max-w-[75ch]" data-testid="convert-intro">
        {#if failure}
          <span class="sr-only">Ergebnis des Umwandelns</span>
        {:else}
          <span class="max-lg:hidden">Links die Mail, wie sie jetzt ist, rechts mit Bausteinen.</span>
          <span class="lg:hidden">Oben zwischen Vorher und Nachher wechseln.</span>
          Texte und Links bleiben, Farben, Schrift, Kästen und Spalten werden übernommen. Bilder aus „Medien“ werden zu
          „Bild“-Bausteinen. Andere Bilder und alles, was sich nicht sicher als Baustein nachbauen lässt, bleiben als
          HTML-Stück, wie sie waren. Gespeichert wird erst mit „Übernehmen“; zurück geht es danach mit „Rückgängig“ oder unter
          „Frühere Fassungen“.
        {/if}
      </Dialog.Description>
    </Dialog.Header>

    {#if phoneRules && !failure}
      <p class="m-0 max-w-[75ch] text-sm" data-testid="convert-phone-note">
        Die Mail hat eigene Regeln für Handys. Davon wird nur der Abstand innen übernommen; am Handy kann sie deshalb etwas
        anders aussehen.
      </p>
    {/if}
    {#if claudeFailure}<div data-testid="convert-claude-failed"><Meldung art="warnung">{claudeFailure}</Meldung></div>{/if}

    {#if asking}
      <p class="m-0 text-sm font-medium" role="status" data-testid="convert-busy">Claude baut die Mail mit Bausteinen nach. Das kann eine Minute dauern.</p>
      <div class="min-h-0 flex-1 overflow-hidden"><Laden form="vorschau" text="Claude arbeitet …" /></div>
    {:else if failure}
      <Meldung art="warnung">{failure}</Meldung>
      {#if retry}
        <div class="flex"><Button type="button" variant="outline" onclick={() => void load()}>Erneut versuchen</Button></div>
      {/if}
    {:else if !result || !urls}
      <div class="min-h-0 flex-1 overflow-hidden"><Laden form="vorschau" text="Die Mail wird umgewandelt …" /></div>
    {:else}
      <p class="m-0 text-sm" role="status" data-testid="convert-summary">{byClaude ? 'Von Claude nachgebaut, Wörter und Links geprüft. ' : ''}{result.summary}</p>
      <div class="flex gap-1 rounded-lg bg-muted p-1 lg:hidden" role="group" aria-label="Ansicht">
        <button type="button" class={toggle} aria-pressed={side === 'before'} onclick={() => (side = 'before')}>Vorher</button>
        <button type="button" class={toggle} aria-pressed={side === 'after'} onclick={() => (side = 'after')}>Nachher</button>
      </div>
      <div class="flex min-h-0 flex-1 gap-4">
        {@render pane('before', urls.before)}
        {@render pane('after', urls.after)}
      </div>
    {/if}

    <Dialog.Footer class="gap-2 sm:items-center">
      {#if ai && !byClaude}
        <div class="flex flex-col items-start gap-1 sm:basis-full sm:flex-row sm:items-center sm:gap-3 lg:flex-1 lg:basis-0">
          <Button type="button" variant="outline" disabled={!ai.available || asking || (!result && !failure)} onclick={() => void askClaude()} data-testid="convert-claude" aria-describedby="convert-claude-hint">
            <Sparkles size={15} aria-hidden="true" />Mit Claude nachbauen
          </Button>
          <span id="convert-claude-hint" class="text-xs text-muted-foreground" data-testid="convert-claude-hint">
            {ai.available
              ? 'Sieht es noch nicht richtig aus? Dabei geht der Inhalt dieser Mail an Claude (Anthropic).'
              : 'Dafür fehlt der Schlüssel von Claude: in den Einstellungen unter „Server“ eintragen.'}
          </span>
        </div>
      {/if}
      <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
      {#if !failure}
        <Button type="button" disabled={!result || !urls || asking} onclick={take} data-testid="convert-take">Übernehmen</Button>
      {/if}
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
