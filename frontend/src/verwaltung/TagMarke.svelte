<script lang="ts">
  // Ein Tag an einer Adresse; `entfernen`: mit Kreuz zum Abnehmen.
  import { X } from '@lucide/svelte';
  let { name, entfernen, gesperrt = false }: { name: string; entfernen?: () => void; gesperrt?: boolean } = $props();
</script>

<span class="inline-flex min-h-6 max-w-full items-center gap-1 rounded-full bg-muted px-2.5 text-xs font-medium">
  <span class="[overflow-wrap:anywhere]">{name}</span>
  {#if entfernen}
    <!-- Größere Trefffläche als das Zeichen, ohne die Marke höher zu machen. -->
    <button type="button" class="-my-2 -mr-2.5 inline-flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-full text-muted-foreground hover:text-foreground disabled:opacity-50 md:size-8" aria-label={`Tag „${name}“ entfernen`} disabled={gesperrt} onclick={entfernen}>
      <X size={14} aria-hidden="true" />
    </button>
  {/if}
</span>
