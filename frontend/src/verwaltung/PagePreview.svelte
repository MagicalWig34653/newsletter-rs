<script lang="ts" module>
  // Heights seen before, so the next frame of the same kind starts at its size.
  const heights = new Map<string, number>();
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { anfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';
  import FrameSkeleton from './FrameSkeleton.svelte';
  import { Button } from '$lib/components/ui/button';
  import type { Block } from './mail-editor/blocks';

  // Preview of a confirmation page (card 336C5489): the reader app itself shows the page with its frame (sender,
  // colours, imprint and privacy policy), so this is exactly what readers see. Nothing is saved. The width comes from
  // the editor's switch (one switch for canvas and preview); the frame is as tall as the page.
  let {
    pfad,
    title = '',
    blocks = null,
    width = 'phone',
    body,
    scheme,
    tall,
    hold = false,
  }: {
    pfad: string;
    title?: string;
    blocks?: Block[] | null;
    width?: 'phone' | 'desktop';
    /** Settings, "Branding": asks with these values instead of a text, and only the frame is shown. */
    body?: Record<string, string>;
    scheme?: 'light' | 'dark';
    /** A fixed height, like a phone's screen: the frame is this tall from the first moment and stays so. */
    tall?: number;
    /** The values are not there yet: show the frame's place, ask later. */
    hold?: boolean;
  } = $props();

  let url = $state<string | null>(null);
  let fehler = $state<string | null>(null);
  /** Height of the page in the frame; until it is known, a modest one. */
  const kind = untrack(() => `${pfad} ${body?.view ?? ''}`);
  let height = $state(untrack(() => tall) ?? heights.get(kind) ?? 480);
  /** The document is in the frame; until then a placeholder lies over it. */
  let shown = $state(false);
  let observer: ResizeObserver | undefined;
  /** Room for the frame; a desktop-wide page is shown smaller to fit, never cut off. */
  let room = $state(0);
  const frameWidth = $derived(width === 'phone' ? 390 : 1024);
  const scale = $derived(room > 0 ? Math.min(1, room / frameWidth) : 1);

  // A frame cannot be given a color scheme of its own, so with `scheme` the page's rules for dark devices are switched
  // on or off in the preview.
  let shownDoc: Document | undefined;
  const original = new WeakMap<object, string>();
  function paint(doc: Document) {
    if (!scheme) return;
    const media = (key: object, text: string, set: (value: string) => void) => {
      const first = original.get(key) ?? text;
      if (!first.includes('prefers-color-scheme: dark')) return;
      original.set(key, first);
      const wanted = scheme === 'dark' ? first.replaceAll('prefers-color-scheme: dark', 'min-width: 0px') : 'not all';
      if (text !== wanted) set(wanted);
    };
    const walk = (rules: CSSRuleList) => {
      for (const rule of Array.from(rules)) {
        // The rule classes are those of the frame's window, so look at the shape, not at `instanceof`.
        const r = rule as CSSRule & { media?: MediaList; cssRules?: CSSRuleList; styleSheet?: CSSStyleSheet };
        if (r.media && !r.styleSheet) media(r, r.media.mediaText, (v) => (r.media!.mediaText = v));
        if (r.styleSheet) walk(r.styleSheet.cssRules);
        else if (r.cssRules) walk(r.cssRules);
      }
    };
    for (const sheet of Array.from(doc.styleSheets)) walk(sheet.cssRules);
    for (const source of Array.from(doc.querySelectorAll('source[media]'))) media(source, source.getAttribute('media')!, (v) => source.setAttribute('media', v));
    doc.documentElement.style.colorScheme = scheme;
  }
  $effect(() => {
    void scheme;
    if (shownDoc) paint(shownDoc);
  });

  /** The preview runs on the program's own address, so its height can be read and followed when it changes. */
  function onLoad(e: Event) {
    observer?.disconnect();
    const frame = e.currentTarget as HTMLIFrameElement;
    const doc = frame.contentDocument;
    const win = frame.contentWindow as (Window & typeof globalThis) | null;
    if (!doc || !win) return;
    // The reader page fills at least the window; what counts is its card plus the space below it.
    const main = doc.querySelector('main');
    const card = main?.firstElementChild;
    shownDoc = doc;
    // Switching the page's rules for dark devices must not be seen: its controls would fade from dark to light.
    if (scheme) {
      const still = new win.CSSStyleSheet();
      still.replaceSync('*, *::before, *::after { transition: none !important; }');
      doc.adoptedStyleSheets = [...doc.adoptedStyleSheets, still];
    }
    const measure = () => {
      paint(doc);
      if (tall) return;
      const end = card && main ? card.getBoundingClientRect().bottom + win.scrollY + parseFloat(win.getComputedStyle(main).paddingBottom) : doc.documentElement.scrollHeight;
      height = Math.max(320, Math.ceil(end));
      heights.set(kind, height);
    };
    measure();
    // A frame later: resizing the frame from within the notification would make the observer complain (WebKit).
    observer = new win.ResizeObserver(() => requestAnimationFrame(measure));
    observer.observe(card ?? doc.documentElement);
    shown = true;
  }
  let zaehler = 0;

  async function laden() {
    const mein = ++zaehler;
    const r = await anfrage<{ url: string }>('POST', pfad, body ?? { subject: title, blocks });
    if (mein !== zaehler) return;
    if (r.status === 200) {
      url = r.daten.url;
      fehler = null;
    } else {
      url = null;
      shown = false;
      fehler = r.fehler ?? 'Die Vorschau lässt sich gerade nicht laden.';
    }
  }

  const stand = $derived(JSON.stringify([pfad, title, blocks, body]));
  let timer: ReturnType<typeof setTimeout> | undefined;
  // The first one at once; after that only after a pause in typing.
  let asked = false;
  $effect(() => {
    void stand;
    clearTimeout(timer);
    if (hold) return;
    timer = setTimeout(() => void laden(), asked ? 400 : 0);
    asked = true;
    return () => clearTimeout(timer);
  });
  onMount(() => () => {
    clearTimeout(timer);
    observer?.disconnect();
  });
</script>

{#snippet frame()}
    <div class="preview-frame rounded-lg border bg-muted/40 p-2">
      <!-- Its width comes from the page, never from the frame inside, or the frame would hold its own room open. -->
      <div class="relative [contain:inline-size]">
        <!-- The width is read from an empty box: the height that follows from it must not be part of what is watched. -->
        <div bind:clientWidth={room}></div>
        <div class="mx-auto max-w-full overflow-hidden" style:width="{frameWidth * scale}px" style:height="{height * scale}px">
          {#if url}
            <iframe
              title="Vorschau der Seite"
              src={url}
              referrerpolicy="no-referrer"
              class="block origin-top-left border-0 bg-background"
              onload={onLoad}
              style:width="{frameWidth}px"
              style:height="{height}px"
              style:transform={scale < 1 ? `scale(${scale})` : undefined}
            ></iframe>
          {/if}
        </div>
        {#if !shown}<FrameSkeleton text="Vorschau wird geladen …" />{/if}
      </div>
    </div>
{/snippet}

{#if body}
  {#if fehler}
    <Meldung>{fehler} Ihre Eingaben sind nicht verloren.</Meldung>
    <div><Button type="button" variant="outline" onclick={() => void laden()}>Erneut versuchen</Button></div>
  {:else}
    {@render frame()}
  {/if}
{:else}
<section class="preview flex flex-col gap-4 rounded-xl border p-5" aria-labelledby="vorschau-titel">
  <h2 id="vorschau-titel" class="m-0 text-base">Vorschau</h2>

  {#if fehler}
    <Meldung>{fehler} Ihre Eingaben sind nicht verloren.</Meldung>
    <div><Button type="button" variant="outline" onclick={() => void laden()}>Erneut versuchen</Button></div>
  {:else}
    <p class="m-0 text-xs text-muted-foreground" role="status">
      {width === 'phone' ? 'So sieht die Seite auf einem Handy aus' : `So sieht die Seite am Rechner aus${scale < 1 ? ', verkleinert' : ''}`}, im Browser der Leser mit Ihrem
      Absender und Ihren Farben.
    </p>
    {@render frame()}
  {/if}
  <p class="m-0 text-xs text-muted-foreground">Rahmen, Absender und die Links zu Impressum und Datenschutz setzt das Programm selbst. Die Werte der Platzhalter sind Beispiele.</p>
</section>
{/if}
