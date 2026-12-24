<script lang="ts">
  import { onMount } from 'svelte';
  import { anfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';
  import Laden from './Laden.svelte';
  import FrameSkeleton from './FrameSkeleton.svelte';
  import { Button } from '$lib/components/ui/button';
  import type { Picked } from './audience';
  import type { Block } from './mail-editor/blocks';

  // Vorschau der Mail wie sie rausgeht (Aufbau vom Server, derselbe wie beim Versand). Das HTML läuft in einem
  // `iframe` mit leerer `sandbox` und eigener Richtlinie: kein Skript, keine Formulare, Klicks bleiben im Rahmen.
  // `mailserverId` gehört dazu, weil der Absender (Von, Fußzeile) vom gewählten Mailserver kommt.
  // `pfad`: another source with the same answer (e.g. a signup mail); `fussnote` replaces the note below.
  let { id = null, betreff, text, html, mailserverId = null, tags, blocks = null, textManual = true, pfad, fussnote, ohneHtml, bare = false }: {
    id?: number | null; betreff: string; text: string; html: string; mailserverId?: number | null; tags?: Picked;
    pfad?: string; fussnote?: string;
    /** A signup or system mail built from blocks: the server builds it from them, as for test mail and sending. */
    blocks?: Block[] | null;
    /** Its text version is written by hand; otherwise the server builds it from the blocks. */
    textManual?: boolean; ohneHtml?: string;
    /** Without its heading, where the place around it already says what this is. */
    bare?: boolean;
  } = $props();

  type Antwort = { betreff: string; absender: string | null; text: string; hat_html: boolean; url: string | null };
  let v = $state<Antwort | null>(null);
  let fehler = $state<string | null>(null);
  // Ohne eigene Wahl zeigt die Vorschau, was die Mail hat: nur Text, dann „Text“.
  let wahl = $state<'html' | 'text' | null>(null);
  const ansicht = $derived(wahl ?? (html.trim() ? 'html' : 'text'));
  let breite = $state<'handy' | 'rechner'>('handy');
  let zaehler = 0;
  /** The frame has its document; until then a placeholder lies over it. */
  let shown = $state(false);
  let rahmenBreite = $state(0);
  let flaecheBreite = $state(0);

  // A signup or system mail: where the place is narrower than a phone, the whole phone view is scaled down
  // instead of cutting the mail off at the right. 16: the frame's padding.
  const verkleinerung = $derived(pfad && breite === 'handy' && flaecheBreite ? Math.min(1, (flaecheBreite - 16) / 390) : 1);

  async function laden() {
    const mein = ++zaehler;
    fehler = null;
    const r = pfad
      ? await anfrage<Antwort>('POST', pfad, { subject: betreff, text, html: blocks ? null : html, blocks, text_manual: textManual })
      : await anfrage<Antwort>('POST', 'campaigns/preview', { id, betreff, text, html, ...(tags ? { tags_all: tags.all, tags_any: tags.any, tags_none: tags.none } : {}) });
    if (mein !== zaehler) return; // eine neuere Anfrage ist unterwegs
    if (r.status === 200) {
      v = r.daten;
      fehler = null;
    } else {
      v = null; // kein Stand von vorher als aktuell zeigen
      shown = false;
      fehler = r.fehler ?? 'Die Vorschau lässt sich gerade nicht laden.';
    }
  }

  // Neu holen nur, wenn sich die Mail ändert, nicht bei jedem Neuladen der Seite drumherum (bei laufendem Versand
  // alle paar Sekunden): `$derived` meldet nur dann weiter, wenn der Wert ein anderer ist.
  const stand = $derived(JSON.stringify([id, betreff, text, html, mailserverId, tags, blocks, textManual, pfad]));
  // Beim Tippen nach kurzer Pause neu holen; sonst bei jeder Änderung eine Anfrage.
  let timer: ReturnType<typeof setTimeout> | undefined;
  // The first one at once.
  let asked = false;
  $effect(() => {
    void stand;
    clearTimeout(timer);
    timer = setTimeout(() => void laden(), asked ? 400 : 0);
    asked = true;
    return () => clearTimeout(timer);
  });
  onMount(() => () => clearTimeout(timer));

  const zeigeHtml = $derived(ansicht === 'html' && !!v?.hat_html && !!v?.url);
  const sender = $derived(v?.absender?.match(/^(.*?)\s*(<[^<>]*>)$/));
  const reiter = 'inline-flex h-9 items-center rounded-md border px-3 text-sm font-medium aria-pressed:bg-muted aria-pressed:border-foreground/40';
</script>

<section class="preview flex flex-col gap-4 rounded-xl border p-5" aria-labelledby={bare ? undefined : 'vorschau-titel'} aria-label={bare ? 'Vorschau' : undefined}>
  <div class="flex flex-wrap items-center justify-between gap-3">
    {#if !bare}<h2 id="vorschau-titel" class="m-0 text-base">Vorschau</h2>{/if}
    <div class="flex flex-wrap gap-2">
      <div class="flex gap-1" role="group" aria-label="Fassung">
        <button type="button" class={reiter} aria-pressed={ansicht === 'html'} onclick={() => (wahl = 'html')}>HTML</button>
        <button type="button" class={reiter} aria-pressed={ansicht === 'text'} onclick={() => (wahl = 'text')}>Text</button>
      </div>
      <!-- Solange die Vorschau lädt, steht die Gruppe unsichtbar schon da: Sonst rutscht sie am Handy in eine zweite Zeile
           und der Inhalt springt nach unten. -->
      {#if zeigeHtml || (!v && !fehler && ansicht === 'html')}
        <div class="flex gap-1" class:invisible={!v} aria-hidden={!v ? 'true' : undefined} inert={!v} role="group" aria-label="Breite">
          <button type="button" class={reiter} aria-pressed={breite === 'handy'} onclick={() => (breite = 'handy')}>Handy</button>
          <button type="button" class={reiter} aria-pressed={breite === 'rechner'} onclick={() => (breite = 'rechner')}>Rechner</button>
        </div>
      {/if}
    </div>
  </div>

  {#if fehler}
    <Meldung>{fehler} Ihre Eingaben sind nicht verloren.</Meldung>
    <div><Button type="button" variant="outline" onclick={() => void laden()}>Erneut versuchen</Button></div>
  {:else if !v}
    <Laden form="vorschau" text="Vorschau wird geladen …" immediate />
  {:else}
    <div class="preview-body @container flex flex-col gap-4">
    <dl class="m-0 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1 text-sm">
      <dt class="text-muted-foreground">Von</dt>
      <!-- In a narrow column the address stands on its own line, and two lines are kept: whether "Name <address>"
           fits side by side would depend on the font, and the content would jump when it arrives. -->
      <dd class="m-0 break-words @max-md:min-h-10">
        {#if sender}{sender[1]} <span class="@max-md:block">{sender[2]}</span>{:else}{v.absender ?? 'Noch kein Mailserver eingerichtet'}{/if}
      </dd>
      <dt class="text-muted-foreground">Betreff</dt>
      <dd class="m-0 font-medium break-words">{v.betreff}</dd>
    </dl>

    {#if ansicht === 'html' && !v.hat_html}
      <Meldung art="info">{ohneHtml ?? 'Zu diesem Newsletter gibt es keine HTML-Fassung.'} Es geht nur der Text hinaus, so wie unter „Text“ gezeigt.</Meldung>
    {/if}

    {#if zeigeHtml && v.url}
      <p class="m-0 text-xs text-muted-foreground" role="status">
        {breite === 'handy' ? 'So sieht die Mail auf einem Handy aus' : 'So sieht die Mail am Rechner aus'}, {Math.round(rahmenBreite)} Pixel breit{verkleinerung < 1 ? ', hier verkleinert' : rahmenBreite > flaecheBreite - 16 ? '. Seitlich wischen zeigt den Rest' : ''}.
      </p>
      <div class="relative">
      <div class="preview-frame overflow-x-auto rounded-lg border bg-muted/40 p-2" bind:clientWidth={flaecheBreite}>
        <!-- Leere sandbox: keine Skripte, keine Formulare, kein Zugriff auf die Oberfläche. Weiß, weil Mails es meist erwarten. -->
        <iframe
          title="Vorschau der Mail (HTML)"
          src={v.url}
          sandbox=""
          referrerpolicy="no-referrer"
          class="preview-mail mx-auto block h-[56rem] border-0 bg-white xl:h-[max(20rem,calc(100vh-25rem))]"
          style:width={breite === 'handy' ? '390px' : '720px'}
          style:max-width={breite === 'handy' && !pfad ? '100%' : 'none'}
          style:zoom={verkleinerung}
          bind:clientWidth={rahmenBreite}
          onload={() => (shown = true)}
        ></iframe>
      </div>
      {#if !shown}<FrameSkeleton text="Vorschau wird geladen …" />{/if}
      </div>
    {:else}
      <pre class="preview-text m-0 max-h-[34rem] overflow-auto xl:max-h-[max(20rem,calc(100vh-25rem))] rounded-lg border bg-background p-4 font-sans text-sm whitespace-pre-wrap break-words">{v.text}</pre>
    {/if}
    </div>
  {/if}

  <p class="m-0 text-xs text-muted-foreground">{fussnote ?? 'Mailprogramme stellen manches anders dar. Die Test-Mail vor der Freigabe bleibt Pflicht. Der Link am Ende ist in der Vorschau nur ein Platzhalter.'}</p>
</section>
