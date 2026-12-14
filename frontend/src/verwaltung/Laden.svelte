<script lang="ts">
  import { onMount } from 'svelte';
  import { Skeleton } from '$lib/components/ui/skeleton';

  // Platzhalter in Form des Inhalts. Zu sehen erst nach 200 ms, damit schnelle Seiten nicht flackern;
  // der Text bleibt für Vorlesegeräte von Anfang an da. `karten={0}`: ohne Rahmen (schon in einer Karte).
  let {
    form = 'liste',
    text = 'Wird geladen …',
    zeilen = 4,
    karten = 2,
    art = 'felder',
    spalten,
  }: {
    form?: 'liste' | 'tabelle' | 'formular' | 'kacheln' | 'vorschau';
    text?: string;
    zeilen?: number;
    karten?: 0 | 1 | 2;
    // `werte`: Karten mit Beschriftung und Wert je Zeile (Einstellungen) statt Eingabefeldern.
    art?: 'felder' | 'werte';
    // Zwei Spalten ab dieser Breite (Benutzer: `md`, Gruppen: `lg`), wie die echte Kartenliste.
    spalten?: 'md' | 'lg';
  } = $props();

  let zeigen = $state(false);
  onMount(() => {
    const t = setTimeout(() => (zeigen = true), 200);
    return () => clearTimeout(t);
  });
</script>

<p class="sr-only" role="status">{text}</p>

<!-- Eine Zeile so hoch wie die Textzeile im echten Inhalt, der Balken darin mittig: So liegen Platzhalter und Inhalt
     Zeile für Zeile übereinander und beim Eintreffen springt nichts. -->
{#snippet zeile(hoehe: string, balken: string)}
  <div class="flex items-center {hoehe}"><Skeleton class={balken} /></div>
{/snippet}

{#snippet felder()}
  <Skeleton class="h-5 w-40" />
  {#each { length: 2 }, i (i)}
    <div class="flex flex-col gap-2">
      <Skeleton class="h-4 w-24" />
      <Skeleton class="h-10 w-full" />
    </div>
  {/each}
  <Skeleton class="h-10 w-32" />
{/snippet}

{#if zeigen}
  <div aria-hidden="true" data-testid="platzhalter" data-form={form} class="platz-ein w-full text-left">
    {#if form === 'tabelle'}
      <!-- Wie die Empfängerliste: Zahl darüber (Zeile 20 px + 12 px Abstand), breit eine Tabelle, schmal Karten. -->
      <div class="mb-3">{@render zeile('h-5', 'h-3 w-24')}</div>
      <div class="hidden overflow-hidden rounded-xl border md:block">
        <div class="flex h-10 items-center bg-muted/50 px-4"><Skeleton class="h-4 w-24" /></div>
        {#each { length: 10 }, i (i)}
          <div class="grid h-[45px] grid-cols-[2fr_1fr_2fr_1fr] items-center gap-4 border-t px-4">
            <Skeleton class="h-4 w-4/5" />
            <Skeleton class="h-6 w-20 rounded-full" />
            <Skeleton class="h-4 w-3/5" />
            <Skeleton class="h-4 w-20" />
          </div>
        {/each}
      </div>
      <div class="flex flex-col gap-2 md:hidden">
        {#each { length: zeilen }, i (i)}
          <div class="flex h-[66px] items-center justify-between gap-3 rounded-xl border p-3">
            <div class="flex min-w-0 flex-1 flex-col">
              {@render zeile('h-6', 'h-4 w-2/3 max-w-72')}
              {@render zeile('h-4', 'h-2.5 w-1/2 max-w-48')}
            </div>
            <Skeleton class="h-6 w-20 shrink-0 rounded-full" />
          </div>
        {/each}
      </div>
    {:else if form === 'liste' && spalten}
      <!-- Kartenliste in zwei Spalten wie Personen und Gruppen: Name, Zeile, Chips, Knöpfe. -->
      <div class="grid gap-3 {spalten === 'md' ? 'md:grid-cols-2' : 'lg:grid-cols-2'}">
        {#each { length: zeilen }, i (i)}
          <div class="flex flex-col gap-3 rounded-xl border p-4">
            <div>
              <Skeleton class="h-4 w-1/2 max-w-48" />
              <Skeleton class="mt-2 h-3 w-2/3 max-w-60" />
            </div>
            <Skeleton class="h-3 w-3/4 max-w-72" />
            <div class="flex gap-1.5"><Skeleton class="h-5 w-16" /><Skeleton class="h-5 w-20" /></div>
            <div class="flex gap-2"><Skeleton class="h-8 w-28" /><Skeleton class="h-8 w-24" /></div>
          </div>
        {/each}
      </div>
    {:else if form === 'liste'}
      <div class="flex flex-col gap-2">
        {#each { length: zeilen }, i (i)}
          <div class="flex items-center justify-between gap-4 rounded-xl border p-4">
            <div class="flex min-w-0 flex-1 flex-col gap-2">
              <Skeleton class="h-4 w-2/3 max-w-72" />
              <Skeleton class="h-3 w-1/3 max-w-40" />
            </div>
            <Skeleton class="h-6 w-20 shrink-0 rounded-full" />
          </div>
        {/each}
      </div>
    {:else if form === 'kacheln'}
      <!-- Wie die Übersicht: Zwischenüberschrift (Zeile 24 px + 12 px), vier Kacheln, Überschrift, Karte, Fußzeile. -->
      <div class="mb-3">{@render zeile('h-6', 'h-4 w-36')}</div>
      <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {#each { length: 4 }, i (i)}
          <div class="rounded-xl border p-4 sm:p-5">
            {@render zeile('h-5', 'h-3 w-20')}
            <div class="mt-1">{@render zeile('h-9', 'h-7 w-14')}</div>
            <div class="mt-1 flex flex-col">
              {@render zeile('h-4', 'h-2.5 w-full max-w-32')}
              <div class="sm:hidden">{@render zeile('h-4', 'h-2.5 w-1/2')}</div>
            </div>
          </div>
        {/each}
      </div>
      <div class="mt-8 mb-3">{@render zeile('h-6', 'h-4 w-36')}</div>
      <div class="grid gap-4 rounded-xl border p-4 sm:grid-cols-[1fr_auto] sm:p-5">
        <div class="min-w-0">
          {@render zeile('h-7', 'h-5 w-2/3 max-w-80')}
          {@render zeile('h-5', 'h-3 w-1/2 max-w-56')}
          <div class="mt-2">{@render zeile('h-5', 'h-3 w-24')}</div>
        </div>
        <div class="grid grid-cols-3 gap-4 sm:min-w-80">
          {#each { length: 3 }, i (i)}
            <div class="flex flex-col items-center">
              {@render zeile('h-4', 'h-2.5 w-14')}
              {@render zeile('h-7', 'h-5 w-10')}
            </div>
          {/each}
        </div>
      </div>
      <div class="mt-4">{@render zeile('h-4', 'h-2.5 w-56')}</div>
    {:else if form === 'formular' && art === 'werte'}
      <!-- Wie die Einstellungen: Karten mit Überschrift und Beschriftung/Wert je Zeile (am Handy untereinander). -->
      <div class="grid gap-4 lg:grid-cols-2">
        {#each { length: 2 }, k (k)}
          <div class="rounded-xl border p-5">
            <div class="mb-3">{@render zeile('h-6', 'h-4 w-48')}</div>
            <div class="grid gap-x-4 sm:grid-cols-[auto_1fr] sm:gap-y-2 max-sm:[&>div:nth-child(even)]:mb-2">
              {#each { length: k === 0 ? 5 : 3 }, i (i)}
                <div class="sm:w-44">{@render zeile('h-5', 'h-3 w-32')}</div>
                <div>
                  {@render zeile('h-5', 'h-3 w-3/5')}
                  <!-- Karte 1: Anmeldeseite bricht am Rechner um, der Einwilligungstext (letzte Zeile) hat einen langen Hinweis. -->
                  {#if k === 0 && i === 2}<div class="hidden sm:block">{@render zeile('h-5', 'h-3 w-2/5')}</div>{/if}
                  {#if k === 0 && i === 4}
                    {#each { length: 4 }, j (j)}{@render zeile('h-4', 'h-2.5 w-full')}{/each}
                    <div class="hidden sm:block">{@render zeile('h-4', 'h-2.5 w-2/3')}</div>
                  {/if}
                </div>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    {:else if form === 'formular'}
      {#if karten === 0}
        <div class="flex flex-col gap-4">{@render felder()}</div>
      {:else}
        <div class="grid gap-4 {karten === 2 ? 'lg:grid-cols-2' : ''}">
          {#each { length: karten }, i (i)}
            <div class="flex flex-col gap-4 rounded-xl border p-5">{@render felder()}</div>
          {/each}
        </div>
      {/if}
    {:else}
      <!-- Wie die Vorschau: Von/Betreff, Hinweiszeile, Rahmen der Mail (Abstände wie im echten Inhalt: 16 px). -->
      <div class="flex flex-col gap-4">
        <div data-platz="von" class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1">
          <div class="w-10">{@render zeile('h-5', 'h-3 w-8')}</div>
          <div class="flex flex-col">
            {@render zeile('h-5', 'h-3 w-2/3 max-w-72')}
            <div class="sm:hidden">{@render zeile('h-5', 'h-3 w-1/3')}</div>
          </div>
          <div>{@render zeile('h-5', 'h-3 w-10')}</div>
          {@render zeile('h-5', 'h-3 w-1/2 max-w-56')}
        </div>
        <div data-platz="hinweis">{@render zeile('h-4', 'h-2.5 w-64 max-w-full')}</div>
        <div class="rounded-lg border bg-muted/40 p-2">
          <div class="mx-auto flex h-[56rem] w-[390px] max-w-full flex-col gap-3 p-4">
            <Skeleton class="h-6 w-1/2" />
            <Skeleton class="h-32 w-full" />
            <Skeleton class="h-4 w-full" />
            <Skeleton class="h-4 w-5/6" />
            <Skeleton class="h-4 w-2/3" />
          </div>
        </div>
      </div>
    {/if}
  </div>
{/if}
