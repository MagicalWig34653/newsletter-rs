<script lang="ts">
  import { AlignCenter, AlignLeft, AlignRight, Bold, FileText, Italic, Link, List } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import Feld from '../Feld.svelte';
  import ImageSettings from './ImageSettings.svelte';
  import LookSettings from './LookSettings.svelte';
  import PageSettings from './PageSettings.svelte';
  import ScheduleSettings from './ScheduleSettings.svelte';
  import MediaPicker from './MediaPicker.svelte';
  import type { ListedMedium } from '../media';
  import NumberChoice from './NumberChoice.svelte';
  import { applyMarkup, blockName, type Align, type Block, type Part } from './blocks';

  // Settings of the chosen block in the left column. Every change goes up as a whole new block.
  let { block, error, onchange, onrefresh = () => {}, onremove = () => {}, target = 'mail', defaults = {} }: { block: Block; error: string | null; onchange: (b: Block) => void; onrefresh?: () => void; onremove?: () => void; target?: 'mail' | 'page'; defaults?: Partial<Record<Part, string>> } = $props();

  // A line from the settings stands in its field to start from; an emptied field stays empty while typing.
  let emptied = $state(false);
  const smallText = $derived(block.type !== 'small' ? '' : block.text || (emptied || !block.part ? '' : (defaults[block.part] ?? '')));
  let pickingLogo = $state(false);

  let area = $state<HTMLTextAreaElement | null>(null);
  const set = (patch: Partial<Block>) => onchange({ ...block, ...patch } as Block);

  function mark(kind: 'bold' | 'italic' | 'link' | 'list') {
    if (!area || !('text' in block) || block.type === 'small') return;
    const r = applyMarkup(block.text, area.selectionStart, area.selectionEnd, kind);
    set({ text: r.value });
    const el = area;
    requestAnimationFrame(() => {
      el.focus();
      el.setSelectionRange(r.start, r.end);
    });
  }

  // A PDF of „Medien“ as link target: of the button, or around the chosen words of a text.
  let picking = $state(false);
  function linkPdf(m: ListedMedium) {
    if (block.type === 'button') return set({ url: m.url });
    if (!('text' in block) || block.type === 'small') return;
    const [start, end] = area ? [area.selectionStart, area.selectionEnd] : [block.text.length, block.text.length];
    const label = block.text.slice(start, end) || m.filename;
    set({ text: `${block.text.slice(0, start)}[${label}](${m.url})${block.text.slice(end)}` });
  }
  /** The file name of a link to a PDF of „Medien“, to say in words what the address means. */
  const linkedPdf = $derived(block.type === 'button' ? (/\/media\/[\w-]+\/([\w.-]+\.pdf)$/.exec(block.url)?.[1] ?? null) : null);

  const controlFields = [
    { key: 'waiting', label: 'Satz während der Bestätigung', max: 300 },
    { key: 'prompt', label: 'Satz auf der Seite', max: 500 },
    { key: 'alternative', label: 'Satz für den anderen Fall (z. B. Anmeldung abgeschaltet oder Wartezeit eine Stunde)', max: 500 },
    { key: 'email_label', label: 'Beschriftung des E-Mail-Felds', max: 100 },
    { key: 'button', label: 'Beschriftung des Knopfs', max: 60 },
    { key: 'second_button', label: 'Beschriftung des zweiten Knopfs', max: 60 },
  ] as const;

  // The form's first empty required field, in the order the server checks them: the refusal stands right there.
  const missing = $derived(
    block.type === 'form' && error ? ((['email_label', 'button_label', 'consent_text'] as const).find((key) => !block[key].trim()) ?? null) : null,
  );
  const invalid = (key: typeof missing, id: string) =>
    missing === key ? ({ 'aria-invalid': 'true', 'aria-describedby': `${id}-fehler` } as const) : {};

  const tool = 'inline-flex size-8 cursor-pointer items-center justify-center rounded-md border bg-background hover:bg-muted aria-pressed:bg-muted';
</script>

{#snippet alignment(a: Align | undefined)}
  <div class="flex items-center gap-2">
    <span class="text-sm">Ausrichtung</span>
    <div class="flex gap-1" role="group" aria-label="Ausrichtung">
      <button type="button" class={tool} aria-pressed={(a ?? 'left') === 'left'} aria-label="Links" title="Links" onclick={() => set({ align: 'left' })}><AlignLeft size={16} aria-hidden="true" /></button>
      <button type="button" class={tool} aria-pressed={a === 'center'} aria-label="Mittig" title="Mittig" onclick={() => set({ align: 'center' })}><AlignCenter size={16} aria-hidden="true" /></button>
      <button type="button" class={tool} aria-pressed={a === 'right'} aria-label="Rechts" title="Rechts" onclick={() => set({ align: 'right' })}><AlignRight size={16} aria-hidden="true" /></button>
    </div>
  </div>
{/snippet}

{#if block.type === 'image' || block.type === 'columns'}
  <ImageSettings {block} {error} {onchange} {target} ondescribed={onrefresh} />
  {#if target === 'mail'}<div class="mt-3"><LookSettings {block} {onchange} /></div>{/if}
{:else}
<section class="flex flex-col gap-3" aria-labelledby="block-settings-title" data-testid="block-settings">
  <h3 id="block-settings-title" class="m-0 text-sm font-semibold">{blockName(block)} einstellen</h3>
  {#if block.type === 'heading'}
    <Feld id="block-heading" titel="Überschrift" fehler={error}>
      <Input id="block-heading" value={block.text} oninput={(e) => set({ text: e.currentTarget.value })} aria-invalid={error ? 'true' : undefined} />
    </Feld>
    {@render alignment(block.align)}
  {:else if block.type === 'text' || block.type === 'note'}
    <div class="flex flex-col gap-1.5">
      <label for="block-text" class="text-sm font-medium">Text</label>
      <div class="flex gap-1" role="toolbar" aria-label="Text gestalten">
        <button type="button" class={tool} aria-label="Fett" title="Fett" onclick={() => mark('bold')}><Bold size={16} aria-hidden="true" /></button>
        <button type="button" class={tool} aria-label="Kursiv" title="Kursiv" onclick={() => mark('italic')}><Italic size={16} aria-hidden="true" /></button>
        <button type="button" class={tool} aria-label="Link" title="Link" onclick={() => mark('link')}><Link size={16} aria-hidden="true" /></button>
        <button type="button" class={tool} aria-label="Liste" title="Liste" onclick={() => mark('list')}><List size={16} aria-hidden="true" /></button>
        {#if target === 'mail'}
          <button type="button" class="{tool} w-auto gap-1 px-2 text-xs font-medium" title="Ein PDF aus „Medien“ verlinken" aria-label="PDF verlinken" onclick={() => (picking = true)}><FileText size={16} aria-hidden="true" />PDF</button>
        {/if}
      </div>
      <textarea id="block-text" bind:this={area} rows="8" class="w-full min-w-0 rounded-md border bg-background px-3 py-2 text-sm" value={block.text} oninput={(e) => set({ text: e.currentTarget.value })} aria-invalid={error ? 'true' : undefined} aria-describedby="block-text-hinweis{error ? ' block-text-fehler' : ''}"></textarea>
      <p id="block-text-hinweis" class="m-0 text-xs text-muted-foreground">Leerzeile = neuer Absatz. **fett**, *kursiv*, [Linktext](https://…), Zeilen mit „- “ werden eine Liste.</p>
      {#if error}<p id="block-text-fehler" class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
    </div>
    {#if block.type === 'text'}{@render alignment(block.align)}{/if}
  {:else if block.type === 'button'}
    <Feld id="block-label" titel="Beschriftung">
      <Input id="block-label" value={block.label} oninput={(e) => set({ label: e.currentTarget.value })} />
    </Feld>
    <Feld id="block-url" titel="Link" hinweis="Beginnt mit https://, http:// oder mailto:" fehler={error}>
      <Input id="block-url" type="url" inputmode="url" value={block.url} oninput={(e) => set({ url: e.currentTarget.value })} aria-invalid={error ? 'true' : undefined} aria-describedby="block-url-hinweis{error ? ' block-url-fehler' : ''}" />
    </Feld>
    {#if target === 'mail'}
      {#if linkedPdf}<p class="m-0 text-xs text-muted-foreground">Verlinkt ist „{linkedPdf}“ aus „Medien“. Beim Versand steht dort Ihre Adresse für E-Mails.</p>{/if}
      <Button type="button" variant="outline" size="sm" class="h-auto min-h-8 max-w-full self-start py-1 whitespace-normal" onclick={() => (picking = true)}><FileText size={16} aria-hidden="true" />PDF aus „Medien“ wählen</Button>
    {/if}
    {@render alignment(block.align)}
  {:else if block.type === 'spacer'}
    <div class="flex flex-col gap-1.5">
      <span class="text-sm font-medium" id="spacer-size">Höhe</span>
      <div class="flex gap-1" role="group" aria-labelledby="spacer-size">
        {#each [['small', 'Klein'], ['medium', 'Mittel'], ['large', 'Groß']] as [v, l] (v)}
          <button type="button" class="h-8 cursor-pointer rounded-md border bg-background px-3 text-sm hover:bg-muted aria-pressed:bg-muted aria-pressed:font-semibold" aria-pressed={(block.size ?? 'medium') === v} onclick={() => set({ size: v as 'small' })}>{l}</button>
        {/each}
      </div>
    </div>
  {:else if block.type === 'form'}
    <p class="m-0 text-xs text-muted-foreground">Das Formular steht immer auf der Anmeldeseite. Sie können es verschieben und beschriften.</p>
    <Feld label="Beschriftung über dem E-Mail-Feld" id="block-form-label" error={missing === 'email_label' ? error : null}>
      <Input id="block-form-label" {...invalid('email_label', 'block-form-label')} value={block.email_label} maxlength={100} oninput={(e) => set({ email_label: e.currentTarget.value })} />
    </Feld>
    <Feld label="Platzhalter im E-Mail-Feld (freiwillig)" id="block-form-placeholder">
      <Input id="block-form-placeholder" value={block.email_placeholder} maxlength={100} placeholder="z. B. name@beispiel.de" oninput={(e) => set({ email_placeholder: e.currentTarget.value })} />
    </Feld>
    <Feld label="Einwilligungstext" id="block-form-consent" error={missing === 'consent_text' ? error : null}>
      <textarea id="block-form-consent" {...invalid('consent_text', 'block-form-consent')} class="min-h-24 w-full rounded-md border bg-background px-3 py-2 text-sm aria-invalid:border-2 aria-invalid:border-destructive" maxlength={500} value={block.consent_text} oninput={(e) => set({ consent_text: e.currentTarget.value.replace(/[\r\n]+/g, ' ') })}></textarea>
    </Feld>
    <Feld label="Hinweis zur Abmeldung" id="block-form-hint" hint="Steht hinter dem Einwilligungstext und sagt, wie man sich wieder abmeldet. Beides wird bei jeder Anmeldung als Nachweis gespeichert. Leer gilt der übliche Satz.">
      <textarea id="block-form-hint" class="min-h-20 w-full rounded-md border bg-background px-3 py-2 text-sm" maxlength={300} value={block.consent_hint || 'Die Abmeldung ist jederzeit über den Link in jeder E-Mail möglich.'} oninput={(e) => set({ consent_hint: e.currentTarget.value.replace(/[\r\n]+/g, ' ') })}></textarea>
    </Feld>
    <Feld label="Beschriftung des Knopfs" id="block-form-button" error={missing === 'button_label' ? error : null}>
      <Input id="block-form-button" {...invalid('button_label', 'block-form-button')} value={block.button_label} maxlength={40} oninput={(e) => set({ button_label: e.currentTarget.value })} />
    </Feld>
    <details class="rounded-md border px-3 py-2" open={!!(block.choice_title || block.choice_more || block.choice_hint)}>
      <summary class="cursor-pointer text-sm font-medium pointer-coarse:min-h-11 pointer-coarse:content-center">Texte bei mehreren Newslettern</summary>
      <div class="mt-3 flex flex-col gap-3">
        <p class="m-0 text-xs text-muted-foreground">Stehen nur auf der Seite, wenn es mehrere öffentliche Newsletter zur Auswahl gibt. Leer gilt der übliche Text.</p>
        <Feld label="Frage über der Auswahl" id="block-form-choice">
          <Input id="block-form-choice" value={block.choice_title ?? ''} maxlength={200} placeholder="Das möchte ich per E-Mail erhalten:" oninput={(e) => set({ choice_title: e.currentTarget.value })} />
        </Feld>
        <Feld label="Knopf für die übrigen Newsletter" id="block-form-more">
          <Input id="block-form-more" value={block.choice_more ?? ''} maxlength={60} placeholder="Weitere Newsletter anzeigen" oninput={(e) => set({ choice_more: e.currentTarget.value })} />
        </Feld>
        <Feld label="Hinweis unter dem Formular" id="block-form-choice-hint">
          <textarea id="block-form-choice-hint" class="min-h-20 w-full rounded-md border bg-background px-3 py-2 text-sm" maxlength={500} value={block.choice_hint ?? ''} placeholder="Für jeden gewählten Newsletter bekommen Sie eine eigene Bestätigungs-Mail. …" oninput={(e) => set({ choice_hint: e.currentTarget.value.replace(/[\r\n]+/g, ' ') })}></textarea>
        </Feld>
      </div>
    </details>
    {#if error && !missing}<p class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
  {:else if block.type === 'send_numbers'}
    <p class="m-0 text-sm text-muted">Die Zahlen trägt das Programm bei jedem Versand ein.</p>
    <Feld label="Text vor der Zahl der gesendeten Mails" id="block-numbers-sent" error={error}>
      <Input id="block-numbers-sent" value={block.sent || 'Gesendet'} maxlength={200} oninput={(e) => set({ sent: e.currentTarget.value })} />
    </Feld>
    <Feld label="Text vor der Zahl der übersprungenen" id="block-numbers-skipped">
      <Input id="block-numbers-skipped" value={block.skipped || 'Übersprungen (inzwischen abgemeldet)'} maxlength={200} oninput={(e) => set({ skipped: e.currentTarget.value })} />
    </Feld>
    <Feld label="Text vor der Zahl der nicht erreichbaren" id="block-numbers-failed">
      <Input id="block-numbers-failed" value={block.failed || 'Nicht erreichbar'} maxlength={200} oninput={(e) => set({ failed: e.currentTarget.value })} />
    </Feld>
  {:else if block.type === 'unreachable'}
    <p class="m-0 text-sm text-muted">Adressen und Gründe trägt das Programm ein. Wurden alle erreicht, fehlt dieser Teil in der Mail.</p>
    <Feld label="Überschrift" id="block-unreachable-title" error={error}>
      <Input id="block-unreachable-title" value={block.title || 'Nicht erreichbare Adressen'} maxlength={200} oninput={(e) => set({ title: e.currentTarget.value })} />
    </Feld>
    <Feld label="Hinweis unter der Liste" id="block-unreachable-hint">
      <Input id="block-unreachable-hint" value={block.hint ?? ''} maxlength={500} oninput={(e) => set({ hint: e.currentTarget.value })} />
      <p class="m-0 text-sm text-muted">Leer: Das Programm schreibt einen passenden Hinweis zu den Gründen.</p>
    </Feld>
  {:else if block.type === 'controls'}
    <p class="m-0 text-xs text-muted-foreground">Gehört zu dieser Seite: Sie lässt sich verschieben und beschriften, nicht entfernen.</p>
    {#each controlFields as f (f.key)}
      {#if block[f.key] !== undefined}
        <Feld label={f.label} id={`block-controls-${f.key}`}>
          <Input id={`block-controls-${f.key}`} value={block[f.key]} maxlength={f.max} oninput={(e) => set({ [f.key]: e.currentTarget.value })} />
        </Feld>
      {/if}
    {/each}
    {#if error}<p class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
  {:else if block.type === 'others'}
    <p class="m-0 text-xs text-muted-foreground">Steht nur da, wenn die Person noch andere Newsletter bekommt. Die Namen setzt das Programm ein.</p>
    <Feld label="Überschrift" id="block-others-title" error={error}>
      <Input id="block-others-title" value={block.title || 'Sie erhalten noch:'} maxlength={200} oninput={(e) => set({ title: e.currentTarget.value })} />
    </Feld>
    <Feld label="Beschriftung des Knopfs" id="block-others-button">
      <Input id="block-others-button" value={block.button || 'Auch von allen anderen Newslettern abmelden'} maxlength={60} oninput={(e) => set({ button: e.currentTarget.value })} />
    </Feld>
    <Feld label="Satz nach dem Klick" id="block-others-done">
      <Input id="block-others-done" value={block.done || 'Sie sind jetzt auch von allen anderen Newslettern abgemeldet.'} maxlength={300} oninput={(e) => set({ done: e.currentTarget.value })} />
    </Feld>
  {:else if block.type === 'logo'}
    <p class="m-0 text-xs text-muted-foreground">{block.media ? 'Hier steht ein eigenes Bild aus „Medien“.' : `Hier steht das Logo aus den Einstellungen${target === 'page' ? ', ohne Logo der Name des Absenders' : ''}.`}</p>
    <Button type="button" variant="outline" size="sm" class="h-auto min-h-8 self-start py-1 whitespace-normal" onclick={() => (pickingLogo = true)}>Anderes Bild wählen</Button>
    {#if block.media}
      <Button type="button" variant="ghost" size="sm" class="h-auto min-h-8 self-start px-0 py-1 whitespace-normal underline underline-offset-2" onclick={() => set({ media: undefined })}>Wieder das Logo aus den Einstellungen</Button>
    {/if}
    <NumberChoice id="logo-width" label="Breite des Logos" value={block.width} min={16} max={600} onchange={(v) => set({ width: v })} />
    {@render alignment(block.align)}
    <Feld id="block-logo-link" titel="Link beim Antippen (freiwillig)" hinweis="Beginnt mit https://, http:// oder mailto:" fehler={error}>
      <Input id="block-logo-link" type="url" inputmode="url" value={block.link ?? ''} oninput={(e) => set({ link: e.currentTarget.value })} aria-invalid={error ? 'true' : undefined} />
    </Feld>
  {:else if block.type === 'small'}
    <div class="flex flex-col gap-1.5">
      <label for="block-small" class="text-sm font-medium">Text</label>
      <textarea id="block-small" rows="5" class="w-full min-w-0 rounded-md border bg-background px-3 py-2 text-sm" value={smallText} oninput={(e) => { emptied = !e.currentTarget.value; set({ text: e.currentTarget.value }); }} aria-invalid={error ? 'true' : undefined} aria-describedby="block-small-hint"></textarea>
      <p id="block-small-hint" class="m-0 text-xs text-muted-foreground">
        {#if block.part === 'link_fallback'}Ohne eigenen Text steht hier: „Falls der Knopf nicht geht:“ mit der Adresse des Knopfs.
        {:else if block.part === 'reason'}Ohne eigenen Text kommt der übliche Satz mit dem Abmeldelink. Der Platzhalter in Klammern hinter dem Linktext ist der persönliche Link und muss stehen bleiben.
        {:else if block.part}Ohne eigenen Text kommen die Angaben aus den Einstellungen und ändern sich mit ihnen.
        {:else}Jede Zeile bleibt eine Zeile. [Linktext](https://…) wird ein Link.{/if}
      </p>
      {#if error}<p class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
    </div>
    {#if block.part && block.text}
      <Button type="button" variant="ghost" size="sm" class="h-auto min-h-8 self-start px-0 py-1 whitespace-normal underline underline-offset-2" onclick={() => { emptied = false; set({ text: undefined }); }}>Wieder aus den Einstellungen</Button>
    {/if}
  {:else if block.type === 'html'}
    <p class="m-0 text-sm text-muted-foreground">
      Dieser Teil stammt aus der eingefügten Mail; seine Gestaltung bleibt, wie sie war. Wörter und Links darin ändern Sie unter
      „Text ändern“. Verschieben, kopieren oder löschen geht in der Mail.
    </p>
    <div class="flex flex-col gap-1.5">
      <label for="block-html" class="text-sm font-medium">HTML dieses Stücks</label>
      <textarea id="block-html" rows="10" spellcheck="false" class="w-full min-w-0 rounded-md border bg-background px-3 py-2 font-mono text-xs" value={block.html} oninput={(e) => set({ html: e.currentTarget.value })} aria-invalid={error ? 'true' : undefined} aria-describedby="block-html-hinweis{error ? ' block-html-fehler' : ''}"></textarea>
      <p id="block-html-hinweis" class="m-0 text-xs text-muted-foreground">Für Fachleute.</p>
      {#if error}<p id="block-html-fehler" class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
    </div>
  {:else if block.type === 'schedule'}
    <ScheduleSettings {block} {error} {onchange} />
  {:else if block.type === 'page'}
    <!-- A mail made of blocks only keeps this one; going back to the usual look only drops its colours and sizes. -->
    <PageSettings {block} {error} {onchange} onreset={block.whole ? () => onchange({ type: 'page', whole: true }) : onremove} />
  {:else}
    <p class="m-0 text-sm text-muted-foreground">Eine Trennlinie hat keinen Text; Farbe und Abstand stehen unter „Aussehen“. Verschieben, kopieren oder löschen geht in der {target === 'page' ? 'Seite' : 'Mail'}.</p>
  {/if}
  {#if target === 'mail' && block.type !== 'page' && block.type !== 'form' && block.type !== 'html' && block.type !== 'logo'}
    <LookSettings {block} {onchange} />
  {/if}
</section>
{/if}

<MediaPicker bind:open={picking} kind="pdf" onpick={linkPdf} />
<MediaPicker bind:open={pickingLogo} onpick={(m) => set({ media: m.id })} />
