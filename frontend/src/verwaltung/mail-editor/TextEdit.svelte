<script lang="ts">
  import { getContext, onMount, tick, untrack, type Snippet } from 'svelte';
  import { Undo2 } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import type { CanvasFrame } from '../signupMails';
  import type { Block } from './blocks';
  import ReaderFrame from './ReaderFrame.svelte';
  import { markPlaceholders } from './mail-part';
  import type { ReportLeft, ReportTyped } from './typed';

  // "Text ändern": type right in the mail, for any HTML (also pasted from another program). The server marks the
  // texts and links of the mail (`campaigns/text-edit`) and serves it into a frame of the same origin without
  // scripts; this page only reads what is typed there. Changes go back by number (`text-edit/apply`), the server
  // escapes them and leaves the rest of the HTML byte for byte. The result goes to `onchange` and is saved like
  // any other change of the draft. Meant for the `textEdit` place of the mail editor, which owns the mode switch,
  // the phone/desktop width and the footer note.
  //
  // A mail from blocks sends `blocks` instead: the server writes what was typed into the block it stands in, so
  // bold, italics, links and lists stay, and the editor builds HTML and text from the blocks as always.
  // What is typed but not stored yet is reported to the mail editor, so nothing claims to be saved meanwhile.
  //
  // A reader page (`page`) is blocks only and has no text version; its title (`head`) is a field of the page and
  // stands above the content here too, as on "Gestalten".
  let {
    html = '',
    blocks = null,
    text,
    syncText = true,
    mail,
    frame: around = null,
    own = false,
    onshowtext,
    page = false,
    head,
    headChange = null,
    width = 'desktop',
    marks = [],
    onchange = () => {},
    onblocks = () => {},
  }: {
    html?: string;
    blocks?: Block[] | null;
    text: string;
    /** False while the text version is built from the blocks anyway. */
    syncText?: boolean;
    /** Key of a mail or page under "Mails an Leser": shown with its logo and footer, and under its own right. */
    mail?: string;
    /** The reader page's logo and footer, as on "Gestalten"; a mail brings its own from the server. */
    frame?: CanvasFrame | null;
    /** Logo and footer are blocks of this mail or page, changed under "Gestalten". */
    own?: boolean;
    /** Unfolds the text version where it is folded away, before the focus moves there. */
    onshowtext?: () => void | Promise<void>;
    /** A page readers see in the browser: named as a page. */
    page?: boolean;
    /** What stands above the content and is not part of it (a page's title). */
    head?: Snippet;
    /** A change typed into `head`, so the list of changes names it too. */
    headChange?: { label: string; from: string; to: string; revert: () => void } | null;
    width?: 'phone' | 'desktop';
    /** Placeholders the mail shows by name, as in "Gestalten". */
    marks?: { code: string; label: string }[];
    onchange?: (html: string, text: string) => void;
    onblocks?: (blocks: Block[], text: string) => void;
  } = $props();

  type Opened = { url: string; texts: string[]; links: string[] };
  type Applied = { html?: string; blocks?: Block[]; text: string; text_unchanged: number[] };

  const readerMail = $derived(!!mail);
  const thing = $derived(page ? 'Seite' : 'Mail');
  let opened = $state<Opened | null>(null);
  let failure = $state<string | null>(null);
  let linkError = $state<string | null>(null);
  let applyFailed = $state<string | null>(null);
  // The server said no to what was typed: sending the same again would not help.
  let refused = $state(false);
  // The mail when "Text ändern" opened: every change counts from there, so applying is repeatable.
  let base: ({ html: string; reader_mail?: boolean } | { blocks: Block[] }) & { mail?: string } = { html: '' };
  // What each text is in the text version by now (it follows typed passages one step at a time).
  let synced: string[] = [];
  // The mail as last opened or handed to the page: when it comes back as that, it is our own change, not a new mail.
  let emitted: string | null = null;
  let frame = $state<HTMLIFrameElement | null>(null);
  let doc: Document | null = null;
  // The frame is as tall as the mail: no empty area below it and no second scroll bar.
  let frameHeight = $state(320);
  let scale = 1;
  // A page's frame and content are two parts, so both are shrunk together: the card is as wide as on a reader's phone.
  const PAGE_CARD = 356;
  let wrapWidth = $state(0);
  let pageRoom = $state(0);
  let pageHeight = $state(0);
  const pageScale = $derived(pageRoom && pageRoom < PAGE_CARD ? pageRoom / PAGE_CARD : 1);
  const padding = (el: Element) => parseFloat(getComputedStyle(el).paddingLeft) + parseFloat(getComputedStyle(el).paddingRight);
  function fit() {
    const root = doc?.documentElement;
    if (!root || !frame) return;
    // The button of a reader page is as wide as the card on a phone (`mail_blocks::ReaderLook`).
    root.style.setProperty('--reader-button-min', width === 'phone' ? '100%' : '14rem');
    // Measured at the smallest height, so the frame also gets smaller again (e.g. from phone to desktop width).
    // The box around it keeps its height meanwhile: the page never gets shorter, so it does not scroll away.
    const box = frame.parentElement;
    if (box) box.style.minHeight = `${box.offsetHeight}px`;
    // Inside a page's frame the content takes the width of the card and only the height it needs.
    if (box && !around) {
      const room = Math.min(width === 'phone' ? 375 : 640, box.clientWidth - padding(box));
      // Narrower than a phone (the editor on one): a mail to readers is laid out as wide as on theirs and shown smaller,
      // so the logo keeps its size and the room beside it.
      const layout = mail && room < 375 ? 390 : room;
      scale = room / layout;
      frame.style.transform = '';
      frame.style.margin = '';
      frame.style.width = `${layout}px`;
      frame.style.maxWidth = 'none';
      const need = root.scrollWidth;
      // A pasted mail with fixed columns can be wider than that. It then shows whole, scaled down, at either width.
      if (need > layout) {
        frame.style.width = `${need}px`;
        scale = room / need;
      }
    }
    frame.style.height = '0';
    frameHeight = Math.max(around ? 40 : 320, around ? (doc?.body.scrollHeight ?? 0) : root.scrollHeight);
    frame.style.height = `${frameHeight}px`;
    // Scaled with a transform: WebKit applies a CSS `zoom` on a frame a second time to the mail inside it. The negative
    // margins give back the room the unscaled frame would keep.
    if (scale < 1) {
      frame.style.transformOrigin = 'top left';
      frame.style.transform = `scale(${scale})`;
      // Centred in the room of the box.
      const left = Math.max(0, (box!.clientWidth - padding(box!) - frame.offsetWidth * scale) / 2);
      frame.style.margin = `0 ${-frame.offsetWidth * (1 - scale)}px ${-frameHeight * (1 - scale)}px ${left}px`;
    }
    if (box) box.style.minHeight = '';
    placePanel();
  }
  // A narrower frame (phone width, a smaller window) wraps the mail onto more lines.
  $effect(() => {
    void width;
    void pageScale;
    // Fullscreen changes the room without a resize of the window.
    void wrapWidth;
    requestAnimationFrame(fit);
  });
  let texts = $state<string[]>([]);
  let links = $state<string[]>([]);
  let linkPicked = $state<number | null>(null);
  let textUnchanged = $state<number[]>([]);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let waiting = $state(false);
  let sending = $state(0);
  function later() {
    clearTimeout(timer);
    waiting = true;
    timer = setTimeout(() => void apply(), 500);
  }
  let round = 0;
  // Said once a key does nothing here (a line break, bold, italics), so a key press is never silently lost.
  let blocked = $state<string | null>(null);

  async function open() {
    const mine = ++round;
    failure = null;
    linkPicked = null;
    linkError = null;
    applyFailed = null;
    base = blocks ? { blocks: $state.snapshot(blocks) as Block[], mail } : { html, reader_mail: readerMail, mail };
    const r = await anfrage<Opened>('POST', 'campaigns/text-edit', base);
    if (mine !== round) return;
    if (r.status === 200) {
      opened = r.daten;
      texts = [...r.daten.texts];
      links = [...r.daten.links];
      synced = [...r.daten.texts];
      textUnchanged = [];
    } else {
      opened = null;
      failure = r.fehler ?? '„Text ändern“ lässt sich gerade nicht öffnen.';
    }
  }

  $effect(() => {
    const now = blocks ? JSON.stringify(blocks) : html;
    if (now === emitted) return;
    emitted = now;
    untrack(() => void open());
  });
  // Typed within the last half second and already switching away: it still goes into the mail, and a page that saves
  // by itself waits for it.
  const left = getContext<ReportLeft | undefined>('mail-typed-left');
  onMount(() => () => {
    if (waiting || sending) left?.(flush());
    report?.(null);
  });

  const report = getContext<ReportTyped | undefined>('mail-typed');
  /** Sends what is waiting; false when something typed could not be stored. */
  async function flush() {
    if (waiting) void apply();
    await queue;
    return !applyFailed && !linkError;
  }
  $effect(() => {
    const state = applyFailed || linkError ? 'failed' : waiting || sending ? 'typing' : null;
    untrack(() => report?.(state && { state, flush }));
  });

  // Reads the typed texts from the frame; numbers follow the marks of the server.
  function read() {
    if (!doc) return;
    for (const el of doc.querySelectorAll<HTMLElement>('[data-edit-text]')) {
      const i = Number(el.dataset.editText);
      if (i < texts.length) texts[i] = raw(el);
    }
  }

  // A named placeholder stands for its code again.
  function raw(node: Node): string {
    if (node.nodeType === Node.TEXT_NODE) return node.textContent ?? '';
    const el = node as HTMLElement;
    return el.dataset?.code ?? Array.from(node.childNodes, raw).join('');
  }
  function put(el: HTMLElement, value: string) {
    el.textContent = value;
    markPlaceholders(el, marks);
  }
  const named = (s: string) => marks.reduce((out, m) => out.replaceAll(m.code, m.label), s);

  // A place emptied would have no size left: it keeps a marked spot, so one can tap it and type again.
  function markEmptied() {
    for (const el of doc?.querySelectorAll<HTMLElement>('[data-edit-text]') ?? [])
      el.classList.toggle('emptied', !raw(el).trim());
  }

  function changed() {
    markEmptied();
    read();
    fit();
    later();
  }

  const textChanges = $derived(
    opened ? texts.flatMap((value, index) => (value !== opened!.texts[index] ? [{ index, value }] : [])) : [],
  );
  const linkChanges = $derived(
    opened ? links.flatMap((value, index) => (value.trim() !== opened!.links[index] ? [{ index, value }] : [])) : [],
  );

  // One request after the other: each one builds on what the previous one wrote into the text version.
  let queue: Promise<void> = Promise.resolve();
  function apply() {
    clearTimeout(timer);
    waiting = false;
    sending++;
    queue = queue.then(send).finally(() => sending--);
    return queue;
  }

  async function send() {
    if (!opened) return;
    const sync = texts.flatMap((value, index) => (value !== synced[index] ? [{ index, old: synced[index], new: value }] : []));
    const r = await anfrage<Applied>('POST', 'campaigns/text-edit/apply', {
      ...base,
      text,
      texts: textChanges,
      links: linkChanges,
      text_sync: syncText ? sync : [],
    });
    if (r.status === 200) {
      linkError = null;
      for (const s of sync) synced[s.index] = s.new;
      // A passage the text version does not have stays named until it is the original again.
      textUnchanged = [...new Set([...textUnchanged, ...r.daten.text_unchanged])].filter((i) => texts[i] !== opened!.texts[i]);
      if (r.daten.blocks) {
        emitted = JSON.stringify(r.daten.blocks);
        onblocks(r.daten.blocks, r.daten.text);
      } else if (r.daten.html !== undefined) {
        emitted = r.daten.html;
        onchange(r.daten.html, r.daten.text);
      }
    } else if (r.status === 422 && linkPicked !== null && r.fehler?.includes('Link-Adresse')) {
      linkError = r.fehler;
    } else {
      // The typed text stays in the frame; trying again sends it once more.
      applyFailed = r.fehler ?? 'Die Änderung ließ sich gerade nicht übernehmen.';
      refused = r.status === 422;
      return;
    }
    applyFailed = null;
  }

  // The frame keeps its own document: the page only adds a mark where one can type and listens.
  function loaded() {
    doc = frame?.contentDocument ?? null;
    if (!doc) return;
    const style = doc.createElement('style');
    style.textContent =
      '[data-edit-text]{cursor:text;border-radius:2px}' +
      '[data-edit-text]:hover{outline:1px dashed #64748b;outline-offset:2px}' +
      '[data-edit-text]:focus{outline:2px solid #2563eb;outline-offset:2px}' +
      '[data-edit-text].emptied{display:inline-block;min-width:5em;min-height:1.2em;vertical-align:bottom;background:#fff;color:#111827;outline:2px dashed #b91c1c;outline-offset:0}' +
      'a[data-edit-link]{cursor:pointer}' +
      '.placeholder-mark{display:inline-block;border-radius:4px;background:#dbeafe;color:#1e40af;padding:0 .35em;font-size:.9em;line-height:1.5}';
    doc.head?.append(style) ?? doc.documentElement.append(style);
    // Typing again after reopening keeps what was typed before.
    for (const el of doc.querySelectorAll<HTMLElement>('[data-edit-text]')) {
      const i = Number(el.dataset.editText);
      if (texts[i] !== undefined && el.textContent !== texts[i]) el.textContent = texts[i];
    }
    markPlaceholders(doc.body, marks);
    markEmptied();
    doc.addEventListener('input', () => {
      blocked = null;
      changed();
    });
    fit();
    // One text stays one text: a line break would only show as a space in most mails.
    doc.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        blocked = `Ein Text bleibt ein Absatz: Zeilenumbrüche gehen hier nicht, neue Absätze unter „${blocks ? 'Gestalten' : 'HTML'}“.`;
      }
    });
    // Plain text only, so line breaks and indents of the source stay invisible as in the mail itself
    // ("plaintext-only" would show them): no bold or italics, pasting and dropping bring only the text.
    doc.addEventListener('beforeinput', (e) => {
      if (e.inputType.startsWith('format')) {
        e.preventDefault();
        blocked = `Fett und Kursiv gehen unter „${blocks ? 'Gestalten' : 'HTML'}“; hier ändern Sie nur den Wortlaut.`;
      }
    });
    const plain = (e: Event, data: DataTransfer | null) => {
      e.preventDefault();
      const t = (data?.getData('text/plain') ?? '').replace(/\s+/g, ' ');
      if (t) doc?.execCommand('insertText', false, t);
    };
    doc.addEventListener('paste', (e) => plain(e, e.clipboardData));
    doc.addEventListener('drop', (e) => plain(e, e.dataTransfer));
    doc.addEventListener('click', (e) => {
      // No link leads anywhere from here, also not those of the footer.
      if ((e.target as Element | null)?.closest?.('a')) e.preventDefault();
      const a = (e.target as Element | null)?.closest?.('a[data-edit-link]') as HTMLElement | null;
      if (!a) return closeLink();
      void openLink(Number(a.dataset.editLink));
    });
  }

  // The link's address opens right below the link, on top of the mail: nothing moves, so the second click of a double
  // click still hits the word under the mouse.
  let wrap = $state<HTMLElement | null>(null);
  let panel = $state<HTMLElement | null>(null);
  let panelTop = $state(0);
  let reveal: ReturnType<typeof setTimeout> | undefined;
  function placePanel() {
    if (linkPicked === null || !doc || !frame || !wrap) return;
    const a = doc.querySelector(`a[data-edit-link="${linkPicked}"]`);
    if (!a) return;
    panelTop = frame.getBoundingClientRect().top - wrap.getBoundingClientRect().top + a.getBoundingClientRect().bottom * scale * (around ? pageScale : 1) + 10;
  }
  async function openLink(i: number) {
    if (linkPicked !== i) closeLink();
    linkPicked = i;
    placePanel();
    await tick();
    // Only after a double click is over does the page scroll the field into view.
    clearTimeout(reveal);
    reveal = setTimeout(() => panel?.scrollIntoView({ block: 'nearest' }), 600);
  }
  function closeLink() {
    clearTimeout(reveal);
    // A refused address stays said after its field is gone.
    if (linkError) {
      applyFailed = linkError;
      refused = true;
      linkError = null;
    }
    linkPicked = null;
  }
  /** An address the program fills in itself (the confirmation or unsubscribe link). */
  const filledIn = (i: number) => marks.find((m) => m.code === opened?.links[i])?.label;

  function revertText(i: number) {
    texts[i] = opened!.texts[i];
    const el = doc?.querySelector<HTMLElement>(`[data-edit-text="${i}"]`);
    if (el) put(el, texts[i]);
    markEmptied();
    void apply();
  }

  function revertLink(i: number) {
    links[i] = opened!.links[i];
    linkError = null;
    void apply();
  }

  const short = (s: string) => {
    const t = s.replace(/\s+/g, ' ').trim();
    const shown = named(t);
    return shown.length > 60 ? `${shown.slice(0, 57)} …` : shown || '(leer)';
  };
  const linkText = (i: number) =>
    short(doc?.querySelector(`a[data-edit-link="${i}"]`)?.textContent ?? '') || `Link ${i + 1}`;
  const summary = $derived(
    [
      headChange?.label,
      textChanges.length && `${textChanges.length} ${textChanges.length === 1 ? 'Text' : 'Texte'}`,
      linkChanges.length && `${linkChanges.length} ${linkChanges.length === 1 ? 'Link' : 'Links'}`,
    ]
      .filter(Boolean)
      .join(', '),
  );
  // The draft calls it "Fassung ohne Gestaltung" (card BB05585F); the mails to readers keep "Textfassung".
  const version = $derived(readerMail ? 'Textfassung' : 'Fassung ohne Gestaltung');
  // It sits in "Versand" on wide screens and below the mail on narrow ones, in a draft under "Erweitert".
  async function toTextVersion() {
    await onshowtext?.();
    const field = document.getElementById('text');
    field?.scrollIntoView({ block: 'center' });
    field?.focus({ preventScroll: true });
  }
  const tab = 'inline-flex h-9 items-center rounded-md border px-3 text-sm font-medium aria-pressed:bg-muted aria-pressed:border-foreground/40';
</script>

<svelte:window onresize={fit} />

<!-- A mail to readers on a phone: no second box around it, the width goes to the mail. -->
<section class="text-edit flex flex-col gap-3 rounded-xl border p-5 {mail ? 'max-sm:border-0 max-sm:p-0' : ''}" aria-labelledby="text-edit-title">
  <h2 id="text-edit-title" class="sr-only">Text ändern</h2>
  <p class="text-edit-help m-0 text-sm text-muted-foreground">
    Klicken Sie in einen Text und tippen Sie; ein Klick auf einen {page ? 'verlinkten Knopf oder Link' : 'Link'} zeigt seine Adresse.
    {#if blocks}
      Fett, Kursiv, Links und Listen bleiben erhalten. Neue Absätze und neue Formatierung gehen unter „Gestalten“.
    {:else}
      Nur Texte und Links ändern sich, Aufbau und Gestaltung der Mail bleiben genau so. Fett und Kursiv gehen unter „HTML“.
    {/if}
    {#if mail}
      {#if own}
        Logo und Fuß sehen Sie wie die Leser. Beides ändern Sie unter „Gestalten“.
      {:else if page || blocks}
        Logo und Fuß sehen Sie wie die Leser. Das Logo ändern Sie unter „Einstellungen“ → „Branding“, den Fuß unter „Einstellungen“ → „Kontakt und Rechtliches“.
      {:else}
        Den Fuß der Mail sehen Sie wie die Leser. Sie ändern ihn unter „Einstellungen“ → „Kontakt und Rechtliches“.
      {/if}
    {/if}
  </p>

  {#if failure}
    <Ladefehler message={failure} retry={open} />
  {:else if !opened}
    <Laden form="vorschau" text="{thing} wird geöffnet …" />
  {:else}
    <div class="relative" bind:this={wrap} bind:clientWidth={wrapWidth}>
      {#snippet typed(framed: boolean)}
        <!-- Same origin so the page can read the typing; still no scripts (no allow-scripts, and the server's policy). -->
        <iframe
          bind:this={frame}
          title="{thing} zum Ändern"
          src={opened!.url}
          sandbox="allow-same-origin"
          referrerpolicy="no-referrer"
          onload={loaded}
          class="mx-auto block border-0 bg-white"
          style:height="{frameHeight}px"
          style:width={framed ? '100%' : width === 'phone' ? '375px' : '640px'}
          style:max-width="100%"
        ></iframe>
      {/snippet}
      <div class="overflow-x-auto rounded-lg border p-2 {around ? 'bg-[#f4f4f5]' : 'bg-muted/40'}">
        {#if around}
          <!-- A reader page: its frame as on "Gestalten", the title and the content one types into inside. -->
          <div bind:clientWidth={pageRoom}>
            <div
              class="mx-auto overflow-hidden rounded-lg bg-white text-[#1f2937]"
              style:max-width={pageScale < 1 ? null : width === 'phone' ? '375px' : '600px'}
              style:width={pageScale < 1 ? `${PAGE_CARD}px` : null}
              style:transform={pageScale < 1 ? `scale(${pageScale})` : null}
              style:transform-origin="top left"
              style:margin={pageScale < 1 ? `0 ${-PAGE_CARD * (1 - pageScale)}px ${-pageHeight * (1 - pageScale)}px 0` : null}
              bind:offsetHeight={pageHeight}
              data-testid="text-edit-page"
            >
              <ReaderFrame frame={around} page {own}>
                {#if head}<div class="flow-root" data-testid="text-edit-head">{@render head()}</div>{/if}
                {@render typed(true)}
              </ReaderFrame>
            </div>
          </div>
        {:else}
          {@render typed(false)}
        {/if}
      </div>
      {#if linkPicked !== null}
        <div bind:this={panel} class="absolute inset-x-2 z-20 flex scroll-mb-24 flex-col gap-1.5 rounded-lg border bg-background p-3 shadow-lg" style:top="{panelTop}px">
          {#if filledIn(linkPicked)}
            <p class="m-0 text-sm">Die Adresse von „{linkText(linkPicked)}“ setzt das Programm {page ? 'selbst' : 'beim Versand'} ein: {filledIn(linkPicked)}.</p>
            <div><button type="button" class={tab} onclick={closeLink}>Fertig</button></div>
          {:else}
            <label for="text-edit-link" class="text-sm font-medium">Link-Adresse von „{linkText(linkPicked)}“</label>
            <div class="flex flex-wrap gap-2">
              <Input
                id="text-edit-link"
                type="url"
                inputmode="url"
                class="min-w-0 flex-1 basis-64"
                value={links[linkPicked]}
                oninput={(e) => {
                  links[linkPicked!] = e.currentTarget.value;
                  later();
                }}
                aria-invalid={linkError ? 'true' : undefined}
                aria-describedby={linkError ? 'text-edit-link-error' : undefined}
              />
              <button type="button" class={tab} onclick={closeLink}>Fertig</button>
            </div>
            {#if linkError}<p id="text-edit-link-error" class="m-0 text-sm text-destructive" role="alert">{linkError}</p>{/if}
          {/if}
        </div>
      {/if}
    </div>
    <!-- Below the mail and stuck to the bottom of the window (above the save bar of a phone): in view wherever one types,
         also far down a long mail, and the mail never moves under the mouse. -->
    <div class="sticky bottom-3 z-10 flex flex-col gap-2 max-sm:bottom-20">
      {#if applyFailed}
        <div class="rounded-lg bg-background shadow-md">
          <Meldung>
            {applyFailed} Ihre Änderung steht weiter in der {thing} und ist noch nicht gespeichert.
            {#if refused}
              Bis die Stelle anders lautet oder unten zurückgenommen ist, wird hier nichts gespeichert.
            {:else}
              <button type="button" class="cursor-pointer border-0 bg-transparent p-0 font-semibold underline underline-offset-4" onclick={() => void apply()}>Erneut versuchen</button>
            {/if}
          </Meldung>
        </div>
      {/if}
      <p class="m-0 text-sm {blocked ? 'rounded-lg border bg-background px-3 py-2 shadow-md' : ''}" role="status" data-testid="text-edit-blocked">{blocked ?? ''}</p>
    </div>

    {#if summary}
      <div class="flex flex-col gap-2" data-testid="text-edit-changes">
        <h3 class="m-0 text-sm font-semibold" role="status">Geändert: {summary}</h3>
        <ul class="m-0 flex list-none flex-col gap-1.5 p-0 text-sm">
          {#if headChange}
            <li class="flex items-start justify-between gap-2">
              <span class="min-w-0 break-words">{headChange.label}: <span class="text-muted-foreground line-through">{short(headChange.from)}</span> → {short(headChange.to)}</span>
              <button type="button" class="inline-flex shrink-0 cursor-pointer items-center gap-1 border-0 bg-transparent p-0 underline underline-offset-4" onclick={headChange.revert}><Undo2 size={14} aria-hidden="true" />Zurücknehmen</button>
            </li>
          {/if}
          {#each textChanges as c (`t${c.index}`)}
            <li class="flex items-start justify-between gap-2">
              <span class="min-w-0 break-words"><span class="text-muted-foreground line-through">{short(opened.texts[c.index])}</span> → {short(c.value)}</span>
              <button type="button" class="inline-flex shrink-0 cursor-pointer items-center gap-1 border-0 bg-transparent p-0 underline underline-offset-4" onclick={() => revertText(c.index)}><Undo2 size={14} aria-hidden="true" />Zurücknehmen</button>
            </li>
          {/each}
          {#each linkChanges as c (`l${c.index}`)}
            <li class="flex items-start justify-between gap-2">
              <span class="min-w-0 break-words">Link „{linkText(c.index)}“: {short(c.value)}</span>
              <button type="button" class="inline-flex shrink-0 cursor-pointer items-center gap-1 border-0 bg-transparent p-0 underline underline-offset-4" onclick={() => revertLink(c.index)}><Undo2 size={14} aria-hidden="true" />Zurücknehmen</button>
            </li>
          {/each}
        </ul>
        {#if textUnchanged.length > 0}
          <Meldung art="info">
            {textUnchanged.length === 1 ? 'Eine geänderte Stelle steht' : `${textUnchanged.length} geänderte Stellen stehen`} so nicht in der
            {version}. Bitte dort selbst anpassen; die {version} geht an alle, deren Mailprogramm kein HTML zeigt.
            <button type="button" class="cursor-pointer border-0 bg-transparent p-0 font-semibold underline underline-offset-4" onclick={toTextVersion}>Zur {version}</button>
          </Meldung>
        {/if}
      </div>
    {/if}
  {/if}
</section>
