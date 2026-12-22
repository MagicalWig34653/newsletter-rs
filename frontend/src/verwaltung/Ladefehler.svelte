<script lang="ts">
  // Lade- oder Netzfehler: die Meldung mit „Erneut versuchen“. `endgueltig`: Was es nicht gibt, kommt auch beim
  // zweiten Versuch nicht.
  import { RotateCw } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import Meldung from './Meldung.svelte';

  let { message, retry, text, erneut, endgueltig = false }: {
    message?: string; retry?: () => unknown; text?: string; erneut?: () => unknown; endgueltig?: boolean;
  } = $props();

  // The server's general text says nothing about what failed; here it is always loading.
  const shown = $derived((message ?? text)?.replace(' Bitte später noch einmal versuchen.', '').replace('Das hat nicht geklappt.', 'Das konnte nicht geladen werden.'));

  function klick() {
    // Der Knopf verschwindet gleich; der Fokus bleibt beim Inhalt.
    document.getElementById('inhalt')?.focus({ preventScroll: true });
    void (retry ?? erneut)?.();
  }
</script>

<Meldung>
  <p class="m-0">{endgueltig ? (message ?? text) : shown}</p>
  {#if !endgueltig}
    <Button class="mt-2 min-h-10 text-foreground" variant="outline" onclick={klick}><RotateCw size={16} aria-hidden="true" />Erneut versuchen</Button>
  {/if}
</Meldung>
