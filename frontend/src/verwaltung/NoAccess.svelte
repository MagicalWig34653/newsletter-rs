<script lang="ts">
  // Signed in, but no newsletter is open to this person (no role, or their newsletter is deactivated).
  import { Lock } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import AuthRahmen from './AuthRahmen.svelte';
  import { abmelden, app, sitzungLaden } from './api.svelte';

  const paused = $derived(app.sitzung?.paused ?? []);
</script>

<AuthRahmen>
  <div class="symbol"><Lock size={22} aria-hidden="true" /></div>
  <h1>Ihnen ist noch kein Newsletter freigegeben.</h1>
  <p class="einleitung">
    {#if paused.length}
      Zurzeit deaktiviert: {paused.join(', ')}. Auskunft gibt {app.sitzung?.operator}.
    {:else}
      Fragen Sie eine Person, die Zugänge verwaltet, ob sie Ihnen eine Rolle gibt. Danach prüfen Sie hier erneut.
    {/if}
  </p>
  <div class="grid gap-2">
    <Button class="knopf knopf-marke" onclick={sitzungLaden}>Erneut prüfen</Button>
    <Button class="knopf" variant="outline" onclick={abmelden}>Abmelden</Button>
  </div>
</AuthRahmen>
