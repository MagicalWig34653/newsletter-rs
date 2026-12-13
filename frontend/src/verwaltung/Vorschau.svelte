<script lang="ts">
  import { onMount } from 'svelte';
  import { anfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';

  // Vorschau der Mail wie sie rausgeht (Aufbau vom Server, derselbe wie beim Versand). Das HTML läuft in einem
  // `iframe` mit leerer `sandbox` und eigener Richtlinie: kein Skript, keine Formulare, Klicks bleiben im Rahmen.
  let { id, betreff, text, html }: { id: number | null; betreff: string; text: string; html: string } = $props();

  type Antwort = { betreff: string; absender: string | null; text: string; hat_html: boolean; url: string | null };
  let v = $state<Antwort | null>(null);
  let fehler = $state<string | null>(null);
  let ansicht = $state<'html' | 'text'>('html');
  let breite = $state<'handy' | 'rechner'>('handy');
  let zaehler = 0;

  async function laden() {
    const mein = ++zaehler;
    const r = await anfrage<Antwort>('POST', 'versaende/vorschau', { id, betreff, text, html });
    if (mein !== zaehler) return; // eine neuere Anfrage ist unterwegs
    if (r.status === 200) {
      v = r.daten;
      fehler = null;
    } else fehler = r.fehler ?? 'Die Vorschau lässt sich gerade nicht laden.';
  }

  // Beim Tippen nach kurzer Pause neu holen; sonst bei jeder Änderung eine Anfrage.
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void [id, betreff, text, html];
    clearTimeout(timer);
    timer = setTimeout(() => void laden(), 400);
    return () => clearTimeout(timer);
  });
  onMount(() => () => clearTimeout(timer));

  const zeigeHtml = $derived(ansicht === 'html' && !!v?.hat_html && !!v?.url);
  const reiter = 'inline-flex h-9 items-center rounded-md border px-3 text-sm font-medium aria-pressed:bg-muted aria-pressed:border-foreground/40';
</script>

<section class="flex flex-col gap-4 rounded-xl border p-5" aria-labelledby="vorschau-titel">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2 id="vorschau-titel" class="m-0 text-base">Vorschau</h2>
    <div class="flex flex-wrap gap-2">
      <div class="flex gap-1" role="group" aria-label="Fassung">
        <button type="button" class={reiter} aria-pressed={ansicht === 'html'} onclick={() => (ansicht = 'html')}>HTML</button>
        <button type="button" class={reiter} aria-pressed={ansicht === 'text'} onclick={() => (ansicht = 'text')}>Text</button>
      </div>
      {#if zeigeHtml}
        <div class="flex gap-1" role="group" aria-label="Breite">
          <button type="button" class={reiter} aria-pressed={breite === 'handy'} onclick={() => (breite = 'handy')}>Handy</button>
          <button type="button" class={reiter} aria-pressed={breite === 'rechner'} onclick={() => (breite = 'rechner')}>Rechner</button>
        </div>
      {/if}
    </div>
  </div>

  {#if fehler}
    <Meldung>{fehler}</Meldung>
  {:else if v}
    <dl class="m-0 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1 text-sm">
      <dt class="text-muted-foreground">Von</dt>
      <dd class="m-0 break-words">{v.absender ?? 'Noch kein Mailserver eingerichtet'}</dd>
      <dt class="text-muted-foreground">Betreff</dt>
      <dd class="m-0 font-medium break-words">{v.betreff}</dd>
    </dl>

    {#if ansicht === 'html' && !v.hat_html}
      <Meldung art="info">Zu diesem Newsletter gibt es keine HTML-Fassung. Es geht nur der Text hinaus, so wie unter „Text“ gezeigt.</Meldung>
    {/if}

    {#if zeigeHtml && v.url}
      <div class="overflow-x-auto rounded-lg border bg-muted/40 p-2">
        <!-- Leere sandbox: keine Skripte, keine Formulare, kein Zugriff auf die Oberfläche. Weiß, weil Mails es meist erwarten. -->
        <iframe
          title="Vorschau der Mail (HTML)"
          src={v.url}
          sandbox=""
          referrerpolicy="no-referrer"
          class="mx-auto block h-[46rem] max-w-full border-0 bg-white"
          style:width={breite === 'handy' ? '390px' : '720px'}
        ></iframe>
      </div>
    {:else}
      <pre class="m-0 max-h-[34rem] overflow-auto rounded-lg border bg-background p-4 font-sans text-sm whitespace-pre-wrap break-words">{v.text}</pre>
    {/if}
  {/if}

  <p class="m-0 text-xs text-muted-foreground">Mailprogramme stellen manches anders dar. Die Test-Mail vor der Freigabe bleibt Pflicht. Der Abmeldelink in der Vorschau ist nur ein Platzhalter.</p>
</section>
