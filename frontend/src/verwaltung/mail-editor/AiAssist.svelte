<script lang="ts" module>
  import type { Block, BlockType } from './blocks';

  export type AiStatus = { available: boolean; model: string; daily_limit: number; used_today: number; can_configure: boolean };
  export type Action = 'generate' | 'rewrite' | 'repair';
  export type Style = 'rewrite' | 'shorten' | 'improve';
  /** What "Text überarbeiten" works on: the chosen text block, or the marked piece of the HTML. */
  export type Source =
    | { kind: 'block'; index: number; type: BlockType; text: string }
    | { kind: 'html'; start: number; end: number; text: string };
  export type Proposal = { kind: 'blocks' | 'text' | 'html'; blocks?: Block[]; text?: string; html?: string; model: string; used: number; limit: number };
  export type Applied = { action: Action; proposal: Proposal; source: Source | null };
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  // "KI-Hilfe" of the mail editor: three ways to ask Claude (write a mail, rework a piece of text, repair HTML).
  // The answer is only a proposal: before and after side by side, nothing changes until "Übernehmen". The server
  // sends nothing but the mail content to Claude (never recipients) and keeps the key, the model and the limit.
  import { Lock, Sparkles } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, href } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import { blockLabel } from './blocks';
  import { mailPart } from './mail-part';

  let {
    open = $bindable(false),
    status,
    blocks,
    html,
    parts,
    source,
    onapply,
    onused,
  }: {
    open: boolean;
    status: AiStatus;
    /** The mail as it is now (null: pasted HTML). */
    blocks: Block[] | null;
    html: string;
    /** The server's HTML of each block (the canvas), for "Vorher". */
    parts: string[];
    source: Source | null;
    onapply: (a: Applied) => void;
    /** Says the used count of today after an answer. */
    onused: (used: number, limit: number) => void;
  } = $props();

  const labels: Record<Action, string> = { generate: 'Mail neu schreiben', rewrite: 'Text überarbeiten', repair: 'HTML reparieren' };
  const styles: { id: Style; label: string; hint: string }[] = [
    { id: 'rewrite', label: 'Umschreiben', hint: 'Andere Worte, gleiche Aussage' },
    { id: 'shorten', label: 'Kürzen', hint: 'Dasselbe in weniger Worten' },
    { id: 'improve', label: 'Verbessern', hint: 'Klarer und flüssiger' },
  ];

  let action = $state<Action>('generate');
  let style = $state<Style>('rewrite');
  let instruction = $state('');
  /** The optional wish for "Text überarbeiten"; the description of a new mail is a different field. */
  let wish = $state('');
  let useCurrent = $state(false);
  let step = $state<'form' | 'waiting' | 'result'>('form');
  let error = $state<string | null>(null);
  let proposal = $state<Proposal | null>(null);
  let usedSource = $state<Source | null>(null);
  let beforeParts = $state<string[]>([]);
  let afterParts = $state<string[]>([]);
  let previewNote = $state<string | null>(null);

  const hasMail = $derived(!!blocks?.length || (!blocks && html.trim() !== ''));
  const canRepair = $derived(!blocks && html.trim() !== '');
  const remaining = $derived(Math.max(0, status.daily_limit - status.used_today));

  // One number per question and per closed window: an answer that arrives for an older one is discarded.
  let round = 0;

  // Every time the dialog opens: start from the form, with the most likely action.
  $effect(() => {
    if (!open) {
      round++;
      return;
    }
    untrack(() => {
      step = 'form';
      error = null;
      proposal = null;
      action = source ? 'rewrite' : 'generate';
      useCurrent = false;
    });
  });

  function sourceLabel(s: Source): string {
    const text = s.text.replace(/\s+/g, ' ').trim();
    const shortText = text.length > 90 ? `${text.slice(0, 90)} …` : text;
    return s.kind === 'block' ? `${blockLabel(s.type)}: „${shortText}“` : `Markierter Ausschnitt im HTML: ${shortText}`;
  }

  const canAsk = $derived(
    action === 'generate' ? instruction.trim() !== '' : action === 'rewrite' ? !!source : canRepair,
  );

  async function render(list: Block[]): Promise<string[]> {
    const r = await anfrage<{ parts: string[] }>('POST', 'mail-blocks/render', { blocks: list });
    return r.status === 200 ? r.daten.parts : [];
  }

  async function ask() {
    const mine = ++round;
    error = null;
    step = 'waiting';
    const body: Record<string, unknown> = { action };
    if (action === 'generate') {
      body.instruction = instruction;
      if (useCurrent && hasMail) {
        if (blocks) body.blocks = blocks;
        else body.html = html;
      }
    } else if (action === 'rewrite' && source) {
      body.style = style;
      body.input = source.text;
      body.format = source.kind === 'block' ? 'text' : 'html';
      body.instruction = wish;
    } else if (action === 'repair') {
      body.html = html;
    }
    const r = await anfrage<Proposal & { text?: string }>('POST', 'ai-assist', body);
    if (mine !== round) {
      // The proposal is gone, the count is not: the server has used it up.
      if (r.status === 200) onused(Math.max(status.used_today, r.daten.used), r.daten.limit);
      return;
    }
    if (r.status !== 200) {
      const d = r.daten as unknown as { text?: string };
      error = d.text ?? r.fehler ?? 'Die KI-Hilfe hat gerade nicht geklappt. Bitte später noch einmal versuchen.';
      step = 'form';
      return;
    }
    const p = r.daten;
    onused(p.used, p.limit);
    let before: string[] = [];
    let after: string[] = [];
    if (p.kind === 'blocks' && p.blocks) {
      after = await render(p.blocks);
      before = blocks ? parts : [];
    } else if (p.kind === 'text' && source?.kind === 'block' && typeof p.text === 'string') {
      before = await render([{ type: source.type, text: source.text } as Block]);
      after = await render([{ type: source.type, text: p.text } as Block]);
    }
    if (mine !== round) return;
    usedSource = action === 'rewrite' ? source : null;
    previewNote = null;
    beforeParts = before;
    afterParts = after;
    proposal = p;
    step = 'result';
  }

  function apply() {
    if (!proposal) return;
    onapply({ action, proposal, source: usedSource });
    open = false;
  }

  /** Text of the "Vorher" panel for code proposals. */
  const beforeCode = $derived(action === 'repair' ? html : usedSource?.kind === 'html' ? usedSource.text : '');
  const tabClass = 'inline-flex min-h-9 cursor-pointer items-center rounded-md border-0 bg-transparent px-3 text-sm font-medium aria-pressed:bg-background aria-pressed:shadow-sm disabled:cursor-default disabled:opacity-50';
  const panel = 'min-w-0 rounded-lg border p-3';
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-3xl" data-testid="ai-assist">
    <Dialog.Header>
      <Dialog.Title class="flex items-center gap-2"><Sparkles size={18} aria-hidden="true" /> KI-Hilfe</Dialog.Title>
      <Dialog.Description>
        Claude macht einen Vorschlag. Es ändert sich nichts, bevor Sie „Übernehmen“ wählen. Gesendet wird nur der Inhalt der
        Mail, keine Empfängerdaten.
      </Dialog.Description>
    </Dialog.Header>

    {#if !status.available}
      <div class="flex flex-col gap-3" data-testid="ai-locked">
        <Meldung art="info">
          <span class="flex items-start gap-2"><Lock size={16} class="mt-0.5 shrink-0" aria-hidden="true" />
            <span>
              <strong>Die KI-Hilfe ist noch nicht eingerichtet.</strong>
              {#if status.can_configure}
                In den Einstellungen einrichten: Unter „Server“ den Schlüssel von Claude eintragen.
              {:else}
                In den Einstellungen einrichten muss sie, wer den Server verwaltet. Bitte dort nachfragen.
              {/if}
            </span>
          </span>
        </Meldung>
        {#if status.can_configure}
          <div><a class="inline-flex h-9 items-center rounded-lg border px-3 text-sm font-medium hover:bg-muted" href={href('/server')} target="_blank" rel="noopener">Einstellungen „Server“ öffnen</a></div>
        {/if}
      </div>
    {:else if step === 'result' && proposal}
      <div class="flex flex-col gap-3" data-testid="ai-result">
        <h3 class="m-0 text-sm font-semibold">Vorschlag: {labels[action]}</h3>
        <div class="grid min-w-0 gap-3 sm:grid-cols-2">
          <section class={panel} aria-labelledby="ai-vorher">
            <h4 id="ai-vorher" class="m-0 mb-2 text-xs font-semibold tracking-wide text-muted-foreground uppercase">Vorher</h4>
            {#if proposal.kind === 'html'}
              <pre class="m-0 max-h-80 overflow-auto font-mono text-xs break-words whitespace-pre-wrap" data-testid="ai-before">{beforeCode}</pre>
            {:else if beforeParts.length}
              <div class="ai-mail max-h-80 overflow-auto rounded bg-white p-3 text-[#1f2937]" data-testid="ai-before">
                {#each beforeParts as part, i (i)}<div class="contents" use:mailPart={part}></div>{/each}
              </div>
            {:else}
              <p class="m-0 text-sm text-muted-foreground" data-testid="ai-before">Die Mail ist noch leer.</p>
            {/if}
          </section>
          <section class={panel} aria-labelledby="ai-nachher">
            <h4 id="ai-nachher" class="m-0 mb-2 text-xs font-semibold tracking-wide text-muted-foreground uppercase">Nachher (Vorschlag)</h4>
            {#if proposal.kind === 'html'}
              <pre class="m-0 max-h-80 overflow-auto font-mono text-xs break-words whitespace-pre-wrap" data-testid="ai-after">{proposal.html}</pre>
            {:else if afterParts.length}
              <div class="ai-mail max-h-80 overflow-auto rounded bg-white p-3 text-[#1f2937]" data-testid="ai-after">
                {#each afterParts as part, i (i)}<div class="contents" use:mailPart={part}></div>{/each}
              </div>
            {:else}
              <p class="m-0 text-sm text-muted-foreground" data-testid="ai-after">Der Vorschlag lässt sich gerade nicht darstellen.</p>
            {/if}
          </section>
        </div>
        {#if previewNote}<Meldung art="warnung">{previewNote}</Meldung>{/if}
        <p class="m-0 text-xs text-muted-foreground">
          {#if action === 'generate'}„Übernehmen“ ersetzt die ganze Mail durch den Vorschlag. „Rückgängig“ holt sie zurück.{:else}„Übernehmen“ ändert nur diesen Teil. „Rückgängig“ holt ihn zurück.{/if}
          Vor dem Versand bleibt die Test-Mail Pflicht, und freigegeben wird wie immer von Ihnen.
        </p>
        <div class="flex flex-wrap gap-2">
          <Button type="button" onclick={apply} data-testid="ai-apply">Übernehmen</Button>
          <Button type="button" variant="outline" onclick={() => (open = false)} data-testid="ai-discard">Verwerfen</Button>
          <Button type="button" variant="ghost" onclick={() => (step = 'form')}>Anders versuchen</Button>
        </div>
      </div>
    {:else if step === 'waiting'}
      <div class="flex flex-col gap-3" data-testid="ai-waiting">
        <Laden form="formular" text="Claude arbeitet an einem Vorschlag … Das kann bis zu einer Minute dauern." karten={0} />
        <p class="m-0 text-sm text-muted-foreground">Claude arbeitet an einem Vorschlag … Das kann bis zu einer Minute dauern.</p>
      </div>
    {:else}
      <form class="flex flex-col gap-4" onsubmit={(e) => { e.preventDefault(); if (canAsk) void ask(); }} novalidate>
        <div class="flex w-fit max-w-full flex-wrap gap-1 rounded-lg bg-muted p-1" role="group" aria-label="Was soll Claude tun?">
          {#each Object.entries(labels) as [id, label] (id)}
            <button type="button" class={tabClass} aria-pressed={action === id} onclick={() => { action = id as Action; error = null; }}>{label}</button>
          {/each}
        </div>

        {#if action === 'generate'}
          <div class="flex flex-col gap-1.5">
            <label for="ai-instruction" class="text-sm font-medium">Was soll in der Mail stehen?</label>
            <textarea id="ai-instruction" rows="5" maxlength="4000" class="w-full min-w-0 rounded-md border bg-background px-3 py-2 text-sm" placeholder="z. B. Einladung zum Sommerfest am Samstag, freundlich und kurz, mit einem Knopf zur Anmeldung." bind:value={instruction}></textarea>
            <p class="m-0 text-xs text-muted-foreground">Claude baut daraus Überschrift, Text und Knöpfe. Bilder wählen Sie danach selbst.</p>
          </div>
          {#if hasMail}
            <label class="flex items-start gap-3 text-sm">
              <input type="checkbox" class="mt-0.5 size-4 shrink-0" bind:checked={useCurrent} />
              <span>Die jetzige Mail als Ausgangspunkt mitschicken<span class="block text-xs text-muted-foreground">Dann kann die Beschreibung eine Änderung sein, z. B. „Mach den Ton förmlicher“. Ohne Haken wird die Mail ganz neu geschrieben.</span></span>
            </label>
          {/if}
        {:else if action === 'rewrite'}
          {#if source}
            <div class="rounded-lg border bg-muted/40 p-3 text-sm" data-testid="ai-source"><span class="font-medium">Das wird überarbeitet:</span> {sourceLabel(source)}</div>
            <fieldset class="m-0 flex min-w-0 flex-col gap-2 border-0 p-0">
              <legend class="mb-1 text-sm font-medium">Was soll passieren?</legend>
              <div class="flex flex-wrap gap-2">
                {#each styles as s (s.id)}
                  <label class="flex min-w-36 flex-1 cursor-pointer items-start gap-2 rounded-lg border p-3 text-sm has-[:checked]:border-on has-[:checked]:bg-muted/50">
                    <input type="radio" name="ai-style" class="mt-0.5" value={s.id} bind:group={style} />
                    <span><strong>{s.label}</strong><span class="block text-xs text-muted-foreground">{s.hint}</span></span>
                  </label>
                {/each}
              </div>
            </fieldset>
            <div class="flex flex-col gap-1.5">
              <label for="ai-wish" class="text-sm font-medium">Wunsch (freiwillig)</label>
              <input id="ai-wish" maxlength="400" class="h-10 w-full min-w-0 rounded-lg border bg-background px-3 text-sm" placeholder="z. B. freundlicher, ohne Fachwörter" bind:value={wish} />
            </div>
          {:else}
            <Meldung art="info">
              Wählen Sie zuerst einen Text, eine Überschrift oder einen Hinweis-Kasten in der Mail aus. Im HTML markieren Sie
              dafür einen Ausschnitt. Danach geht es hier weiter.
            </Meldung>
          {/if}
        {:else}
          {#if canRepair}
            <p class="m-0 text-sm">Claude macht das HTML dieser Mail mailtauglich: Tabellen statt freier Layouts, Stile direkt an den Elementen, kaputte Tags geschlossen. Inhalt und Links bleiben.</p>
          {:else if blocks}
            <Meldung art="info">Diese Mail ist aus Bausteinen gebaut, ihr HTML ist schon mailtauglich. Reparieren lässt sich eingefügtes HTML.</Meldung>
          {:else}
            <Meldung art="info">Es gibt noch kein HTML zum Reparieren. Fügen Sie es im Reiter „HTML“ ein.</Meldung>
          {/if}
        {/if}

        {#if error}<Meldung>{error}</Meldung>{/if}
        <div class="flex flex-wrap items-center gap-3">
          <Button type="submit" disabled={!canAsk || remaining === 0} data-testid="ai-ask">Vorschlag holen</Button>
          <span class="text-xs text-muted-foreground" data-testid="ai-usage">Heute genutzt: {status.used_today} von {status.daily_limit}{remaining === 0 ? '. Morgen geht es wieder.' : ''}</span>
        </div>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>

<style>
  .ai-mail :global(ul) {
    list-style: disc;
  }
  .ai-mail :global(a) {
    pointer-events: none;
  }
</style>
