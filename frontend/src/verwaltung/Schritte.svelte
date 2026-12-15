<script lang="ts">
  // „1 Anmelden – 2 Bestätigen“ wie bei der Fleet-Anmeldung; hier immer auf Schritt 2, weil Schritt 1 schon erledigt ist.
  import { Check } from '@lucide/svelte';
</script>

<div class="schritte" role="group" aria-label="Anmeldung, Schritt 2 von 2">
  <span class="schritt erledigt"><span class="nummer"><Check size={12} aria-hidden="true" /></span>Anmelden</span>
  <span class="linie"></span>
  <span class="schritt aktiv" aria-current="step"><span class="nummer">2</span>Bestätigen</span>
</div>

<style>
  .schritte {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 28px;
    font-size: 0.75rem;
    color: var(--muted-foreground);
  }
  .schritt {
    display: flex;
    align-items: center;
    gap: 7px;
    white-space: nowrap;
  }
  .nummer {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border: 1px solid var(--border);
    border-radius: 50%;
    font-size: 0.6875rem;
    background: var(--muted);
  }
  .aktiv {
    color: var(--foreground);
  }
  .aktiv .nummer {
    border-color: color-mix(in oklab, var(--marke, var(--akzent, #0054a3)) 40%, var(--border));
    background: color-mix(in oklab, var(--marke, var(--akzent, #0054a3)) 14%, var(--background));
    font-weight: 650;
  }
  .erledigt .nummer {
    color: var(--marke, var(--akzent, #0054a3));
  }
  .linie {
    width: 31px;
    height: 1px;
    background: var(--border);
  }
</style>
