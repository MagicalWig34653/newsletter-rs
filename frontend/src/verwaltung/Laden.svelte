<script lang="ts">
  import { onMount, untrack, type Snippet } from 'svelte';
  import { Skeleton } from '$lib/components/ui/skeleton';

  // Platzhalter in Form des Inhalts. Zu sehen erst nach 200 ms, damit schnelle Seiten nicht flackern;
  // der Text bleibt für Vorlesegeräte von Anfang an da. `karten={0}`: ohne Rahmen (schon in einer Karte).
  let {
    form = 'liste',
    text = 'Wird geladen …',
    rows,
    zeilen = 4,
    karten = 2,
    immediate = false,
    children,
  }: {
    form?: 'liste' | 'tabelle' | 'formular' | 'kacheln' | 'vorschau' | 'envelopes' | 'lines';
    text?: string;
    rows?: number;
    zeilen?: number;
    karten?: 0 | 1 | 2;
    // For a part that appears where a placeholder has just been: without the delay, so it is never blank in between.
    immediate?: boolean;
    // Der Aufbau des fertigen Inhalts mit Beispielwerten: Beschriftungen bleiben stehen, Werte (`laden-wert`) und Knöpfe
    // werden zu Balken. Dann brechen die Zeilen bei jeder Breite wie im Inhalt um und beim Eintreffen springt nichts.
    children?: Snippet;
  } = $props();

  let zeigen = $state(untrack(() => immediate));
  onMount(() => {
    const t = setTimeout(() => (zeigen = true), 200);
    return () => clearTimeout(t);
  });
</script>

<p class="sr-only" role="status" data-loading>{text}</p>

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
  <div aria-hidden="true" inert data-testid="platzhalter" data-form={form} class="w-full text-left">
    {#if children}
      <div class="laden-text">{@render children()}</div>
    {:else if form === 'tabelle'}
      <!-- Wie die Empfängerliste: Zahl darüber (Zeile 20 px + 12 px Abstand), breit eine Tabelle, schmal Karten. Die echte
           Seite hat 50 Zeilen und reicht über jedes Fenster; 20 Zeilen füllen es ebenso (sonst endet der Platzhalter früher). -->
      <div class="mb-3">{@render zeile('h-5', 'h-3 w-24')}</div>
      <div class="hidden overflow-hidden rounded-xl border md:block">
        <div class="flex h-10 items-center bg-muted/50 px-4"><Skeleton class="h-4 w-24" /></div>
        {#each { length: 20 }, i (i)}
          <div class="grid h-[45px] grid-cols-[2fr_1fr_2fr_1fr] items-center gap-4 border-t px-4">
            <Skeleton class="h-4 w-4/5" />
            <Skeleton class="h-6 w-20 rounded-full" />
            <Skeleton class="h-4 w-3/5" />
            <Skeleton class="h-4 w-20" />
          </div>
        {/each}
      </div>
      <div class="flex flex-col gap-2 md:hidden">
        {#each { length: rows ?? zeilen }, i (i)}
          <div class="flex h-[78px] flex-col gap-1 rounded-xl border p-3">
            {@render zeile('h-6', 'h-4 w-2/3 max-w-72')}
            <div class="flex items-center gap-2">
              <Skeleton class="h-6 w-20 shrink-0 rounded-full" />
              <Skeleton class="h-2.5 w-1/2 max-w-48" />
            </div>
          </div>
        {/each}
      </div>
    {:else if form === 'lines'}
      <!-- Plain text bars, no boxes: for pages whose head depends on the data (title length, notes), where a drawn box
           could not stand where the real one will. -->
      {#each { length: rows ?? zeilen }, i (i)}
        {@render zeile('h-7', i % 2 ? 'h-4 w-1/2 max-w-72' : 'h-4 w-4/5 max-w-xl')}
      {/each}
    {:else if form === 'envelopes'}
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {#each { length: rows ?? zeilen }, i (i)}
          <div class="flex flex-col gap-2 rounded-xl border p-2">
            <Skeleton class="aspect-[2.1] w-full sm:aspect-[1.55]" />
            <div class="px-2 pb-1">{@render zeile('h-6', 'h-3 w-1/2')}</div>
          </div>
        {/each}
      </div>
    {:else if form === 'liste'}
      <div class="flex flex-col gap-2">
        {#each { length: rows ?? zeilen }, i (i)}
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
      <!-- Cards with a picture, like the templates. -->
      <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {#each { length: rows ?? 3 }, i (i)}
          <div class="flex flex-col gap-3 rounded-xl border p-4">
            <Skeleton class="h-44 w-full" />
            <div>
              {@render zeile('h-6', 'h-4 w-2/3')}
              {@render zeile('h-5', 'h-3 w-1/2')}
              {@render zeile('h-4', 'h-2.5 w-1/3')}
            </div>
            <Skeleton class="h-8 w-40" />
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
      <div class="preview-body @container flex flex-col gap-4">
        <div data-platz="von" class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1">
          <div class="w-10">{@render zeile('h-5', 'h-3 w-8')}</div>
          <div class="flex flex-col">
            {@render zeile('h-5', 'h-3 w-2/3 max-w-72')}
            <div class="hidden @max-md:block">{@render zeile('h-5', 'h-3 w-1/3')}</div>
          </div>
          <div>{@render zeile('h-5', 'h-3 w-10')}</div>
          {@render zeile('h-5', 'h-3 w-1/2 max-w-56')}
        </div>
        <!-- Der Satz der Vorschau selbst (Breite in Pixeln dreistellig): Er bricht je nach Schrift und Breite um. -->
        <div data-platz="hinweis" class="laden-text">
          <p class="m-0 text-xs text-muted-foreground"><span class="laden-wert">So sieht die Mail auf einem Handy aus, 390 Pixel breit.</span></p>
        </div>
        <div class="preview-frame rounded-lg border bg-muted/40 p-2">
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
