<script lang="ts">
  // The one switch of the statistics pages; not there for who only has the simple ones.
  import { segmented } from './segmented';
  import { statistics, type View } from './statistics.svelte';
  const VIEWS: [View, string][] = [['simple', 'Einfach'], ['detailed', 'Ausführlich']];
</script>

{#if statistics.mayDetail}
  <div class="segmented" use:segmented role="group" aria-label="Ansicht der Statistik">
    {#each VIEWS as [view, label] (view)}
      <button type="button" aria-pressed={statistics.view === view} onclick={() => statistics.set(view)}>{label}</button>
    {/each}
  </div>
{/if}
