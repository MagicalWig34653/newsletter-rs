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
  }: { form?: 'liste' | 'tabelle' | 'formular' | 'kacheln' | 'vorschau'; text?: string; zeilen?: number; karten?: 0 | 1 | 2 } = $props();

  let zeigen = $state(false);
  onMount(() => {
    const t = setTimeout(() => (zeigen = true), 200);
    return () => clearTimeout(t);
  });
</script>

<p class="sr-only" role="status">{text}</p>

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
      <!-- Wie die Empfängerliste: Zahl darüber, breit eine Tabelle, schmal Karten. -->
      <Skeleton class="mb-3 h-4 w-28" />
      <div class="hidden overflow-hidden rounded-xl border md:block">
        <div class="bg-muted/50 px-4 py-3"><Skeleton class="h-4 w-24" /></div>
        {#each { length: 8 }, i (i)}
          <div class="grid grid-cols-[2fr_1fr_2fr_1fr] gap-4 border-t px-4 py-3">
            <Skeleton class="h-4 w-4/5" />
            <Skeleton class="h-4 w-20 rounded-full" />
            <Skeleton class="h-4 w-3/5" />
            <Skeleton class="h-4 w-20" />
          </div>
        {/each}
      </div>
    {/if}
    {#if form === 'liste' || form === 'tabelle'}
      <div class="flex flex-col gap-2 {form === 'tabelle' ? 'md:hidden' : ''}">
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
      <Skeleton class="mb-3 h-5 w-36" />
      <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {#each { length: 4 }, i (i)}
          <div class="flex flex-col gap-3 rounded-xl border p-4 sm:p-5">
            <Skeleton class="h-4 w-20" />
            <Skeleton class="h-8 w-14" />
            <Skeleton class="h-3 w-full max-w-32" />
          </div>
        {/each}
      </div>
      <Skeleton class="mt-8 mb-3 h-5 w-36" />
      <div class="flex flex-col gap-3 rounded-xl border p-4 sm:p-5">
        <Skeleton class="h-5 w-2/3 max-w-80" />
        <Skeleton class="h-4 w-1/2 max-w-56" />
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
      <div class="mb-4 flex flex-col gap-2">
        <Skeleton class="h-4 w-2/3 max-w-72" />
        <Skeleton class="h-4 w-1/2 max-w-56" />
      </div>
      <div class="rounded-lg border bg-muted/40 p-2">
        <div class="mx-auto flex h-[56rem] max-w-[390px] flex-col gap-3 p-4">
          <Skeleton class="h-6 w-1/2" />
          <Skeleton class="h-32 w-full" />
          <Skeleton class="h-4 w-full" />
          <Skeleton class="h-4 w-5/6" />
          <Skeleton class="h-4 w-2/3" />
        </div>
      </div>
    {/if}
  </div>
{/if}
