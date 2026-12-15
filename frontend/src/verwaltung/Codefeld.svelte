<script lang="ts">
  // Codeeingabe im Stil der Fleet-Anmeldung (thermoctl-fleet: templates/ui/login.html, static/ui/auth.js):
  // ein einziges echtes Eingabefeld (Beschriftung, Einfügen, Ziffernblock, „Code aus SMS/E-Mail“ des Handys) liegt fast
  // unsichtbar über sechs Kästchen, die nur seinen Inhalt zeigen. Nach der sechsten Ziffer wird der Code von selbst
  // abgeschickt (`fertig`), ein Knopf ist nur der Ausweg. Wer keine App zur Hand hat, wechselt zum Wiederherstellungscode.
  import { onDestroy } from 'svelte';
  import { Input } from '$lib/components/ui/input';
  import { Label } from '$lib/components/ui/label';

  let {
    id,
    titel,
    wert = $bindable(''),
    fertig,
    pruefend = false,
    fehler = null,
    hinweis,
    wiederherstellung = false,
  }: {
    id: string;
    titel: string;
    wert?: string;
    /** Wird 220 ms nach der sechsten Ziffer aufgerufen. Ohne diese Funktion schickt nur der Knopf des Formulars ab. */
    fertig?: () => void;
    pruefend?: boolean;
    fehler?: string | null;
    hinweis?: string;
    /** Bietet den Wechsel zum Wiederherstellungscode an (zweite Stufe mit App). */
    wiederherstellung?: boolean;
  } = $props();

  const LAENGE = 6;
  let eingabe = $state<HTMLInputElement>();
  let stelle = $state(0);
  let geaendert = $state(false);
  let wiederherstellen = $state(false);
  let wecker: ReturnType<typeof setTimeout> | undefined;
  const ungueltig = $derived(!!fehler && !geaendert);
  const aktuell = $derived(Math.min(stelle, LAENGE - 1));
  const beschreibt = $derived(`${id}-hinweis${fehler ? ` ${id}-fehler` : ''}`);

  // Eine neue Fehlermeldung gilt, bis die Person etwas ändert.
  $effect(() => {
    if (fehler) geaendert = false;
  });
  onDestroy(() => clearTimeout(wecker));

  export function fokus() {
    eingabe?.focus();
  }

  function merkeStelle() {
    stelle = eingabe?.selectionStart ?? wert.length;
  }

  function beiEingabe(e: Event & { currentTarget: HTMLInputElement }) {
    const feld = e.currentTarget;
    const ziffern = feld.value.replace(/\D/g, '').slice(0, LAENGE);
    if (feld.value !== ziffern) feld.value = ziffern;
    wert = ziffern;
    geaendert = true;
    merkeStelle();
    clearTimeout(wecker);
    if (fertig && ziffern.length === LAENGE && !pruefend) {
      wecker = setTimeout(() => {
        if (wert.length === LAENGE && !pruefend) fertig();
      }, 220);
    }
  }

  function wechseln() {
    wiederherstellen = !wiederherstellen;
    wert = '';
    geaendert = false;
    clearTimeout(wecker);
    queueMicrotask(() => eingabe?.focus());
  }
</script>

<div class="flex flex-col gap-1.5">
  {#if wiederherstellen}
    <Label for={id}>Wiederherstellungscode</Label>
    <Input
      {id}
      bind:ref={eingabe}
      class="h-11"
      autocomplete="one-time-code"
      autocapitalize="characters"
      spellcheck="false"
      maxlength={20}
      bind:value={wert}
      oninput={() => (geaendert = true)}
      aria-invalid={ungueltig ? true : undefined}
      aria-describedby={beschreibt}
    />
    <p id="{id}-hinweis" class="m-0 text-xs text-muted-foreground">Einer der Codes, die Sie beim Einschalten der zweiten Stufe notiert haben. Jeder gilt nur einmal.</p>
  {:else}
    <Label for={id}>{titel}</Label>
    <div class="code-area" class:pruefend class:ungueltig>
      <input
        {id}
        bind:this={eingabe}
        class="eingabe"
        type="text"
        inputmode="numeric"
        autocomplete="one-time-code"
        spellcheck="false"
        value={wert}
        readonly={pruefend}
        aria-invalid={ungueltig ? true : undefined}
        aria-describedby={beschreibt}
        oninput={beiEingabe}
        onfocus={merkeStelle}
        onclick={merkeStelle}
        onkeyup={merkeStelle}
        onselect={merkeStelle}
      />
      <div class="code-boxes" aria-hidden="true">
        {#each { length: LAENGE } as _, i (i)}
          <span class="code-box" class:filled={i < wert.length} class:current={i === aktuell}>{#if wert[i]}{wert[i]}{/if}</span>
        {/each}
      </div>
    </div>
    <p id="{id}-hinweis" class="m-0 text-xs text-muted-foreground" role="status" aria-live="polite">
      {#if pruefend}Code wird geprüft …{:else}{#if fertig}Nach der sechsten Ziffer wird der Code automatisch geprüft. Einfügen ist auch möglich.{' '}{/if}{hinweis ?? ''}{/if}
    </p>
  {/if}
  {#if fehler}<p id="{id}-fehler" class="m-0 text-sm text-destructive" role="alert">{fehler}</p>{/if}
  {#if wiederherstellung}
    <button type="button" class="wechsel" onclick={wechseln}>
      {wiederherstellen ? 'Lieber den Code aus der App eingeben' : 'Wiederherstellungscode verwenden'}
    </button>
  {/if}
</div>

<style>
  .code-area {
    --cm: var(--marke, var(--akzent, #0054a3));
    position: relative;
    border-radius: 8px;
  }
  .eingabe {
    position: absolute;
    inset: 0;
    z-index: 2;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    opacity: 0.015;
    background: transparent;
    color: transparent;
    caret-color: transparent;
    font-size: 24px;
    cursor: text;
  }
  .code-boxes {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 9px;
    pointer-events: none;
  }
  .code-box {
    height: 58px;
    display: grid;
    place-items: center;
    border: 1px solid var(--input);
    border-radius: 8px;
    background: var(--background);
    color: var(--foreground);
    font-size: 25px;
    font-variant-numeric: tabular-nums;
    box-shadow: 0 2px 3px color-mix(in oklab, var(--foreground) 8%, transparent);
    transition:
      background-color 0.2s,
      border-color 0.2s,
      box-shadow 0.2s;
  }
  /* Dunkel: Rand und Fläche heller als der Grund, sonst verschwinden die Kästchen. */
  :global(.dark) .code-box {
    border-color: color-mix(in oklab, var(--foreground) 28%, transparent);
    background: color-mix(in oklab, var(--foreground) 6%, var(--background));
    box-shadow: none;
  }
  :global(.dark) .code-box:empty::before {
    background: color-mix(in oklab, var(--foreground) 35%, transparent);
  }
  .code-box:nth-child(3) {
    margin-right: 3px;
  }
  .code-box:nth-child(4) {
    margin-left: 3px;
  }
  .code-box:empty::before {
    content: '';
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--input);
  }
  .code-area .code-box.filled {
    background: color-mix(in oklab, var(--cm) 9%, var(--background));
    border-color: color-mix(in oklab, var(--cm) 35%, var(--border));
  }
  .code-area:focus-within {
    outline: 2px solid color-mix(in oklab, var(--cm) 55%, transparent);
    outline-offset: 4px;
  }
  .code-area:focus-within .code-box.current {
    border-color: var(--cm);
    box-shadow: 0 0 0 1px var(--cm);
  }
  .code-area:focus-within .code-box.current:empty::before {
    width: 1px;
    height: 23px;
    border-radius: 0;
    background: var(--cm);
  }
  .code-area.ungueltig .code-box,
  :global(.dark) .code-area.ungueltig .code-box {
    border-color: var(--destructive);
    background: color-mix(in oklab, var(--destructive) 8%, var(--background));
  }
  .code-area.pruefend .code-box {
    animation: pruefen 0.8s ease-in-out infinite;
  }
  .code-area.pruefend .code-box:nth-child(2) { animation-delay: 55ms; }
  .code-area.pruefend .code-box:nth-child(3) { animation-delay: 110ms; }
  .code-area.pruefend .code-box:nth-child(4) { animation-delay: 165ms; }
  .code-area.pruefend .code-box:nth-child(5) { animation-delay: 220ms; }
  .code-area.pruefend .code-box:nth-child(6) { animation-delay: 275ms; }
  .code-area.pruefend:focus-within .code-box.current {
    box-shadow: none;
  }
  @keyframes pruefen {
    0%,
    100% {
      background: color-mix(in oklab, var(--cm) 9%, var(--background));
    }
    50% {
      background: color-mix(in oklab, var(--cm) 22%, var(--background));
    }
  }
  @media (max-width: 480px) {
    .code-boxes {
      gap: 6px;
    }
    .code-box {
      height: 54px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .code-box {
      animation: none !important;
      transition: none;
    }
  }
  .wechsel {
    align-self: flex-start;
    margin-top: 6px;
    padding: 4px 0;
    border: 0;
    background: transparent;
    color: var(--muted-foreground);
    font-size: 0.8125rem;
    text-decoration: underline;
    text-underline-offset: 4px;
    cursor: pointer;
  }
  .wechsel:hover {
    color: var(--foreground);
  }
</style>
