<script lang="ts">
  // Ein neues Passwort wählen: sichtbar machen oder vier Wörter vorschlagen lassen (Einladung und „Mein Konto“).
  import { Eye, EyeOff, Wand } from '@lucide/svelte';
  import { Input } from '$lib/components/ui/input';
  import { anfrage } from './api.svelte';
  import Feld from './Feld.svelte';

  let { wert = $bindable(''), fehler = $bindable(null) }: { wert?: string; fehler?: string | null } = $props();
  let sichtbar = $state(false);
  let vorgeschlagen = $state(false);

  async function vorschlagen() {
    const r = await anfrage<{ passwort: string }>('GET', 'password-suggestion');
    if (r.status !== 200) return;
    wert = r.daten.passwort;
    fehler = null;
    sichtbar = vorgeschlagen = true;
  }
</script>

<Feld id="neues-passwort" titel="Neues Passwort" hinweis="Mindestens 12 Zeichen, zum Beispiel vier Wörter. Sonderzeichen sind nicht nötig." {fehler}>
  <div class="relative">
    <Input
      id="neues-passwort"
      type={sichtbar ? 'text' : 'password'}
      class="h-11 pr-11"
      autocomplete="new-password"
      autocapitalize="none"
      spellcheck="false"
      maxlength={128}
      bind:value={wert}
      oninput={() => { vorgeschlagen = false; fehler = null; }}
      aria-describedby={fehler ? 'neues-passwort-hinweis neues-passwort-fehler' : 'neues-passwort-hinweis'}
      aria-invalid={fehler ? true : undefined}
    />
    <button
      type="button"
      class="absolute inset-y-0 right-0 grid w-11 cursor-pointer place-items-center text-muted-foreground hover:text-foreground"
      aria-label={sichtbar ? 'Eingabe verbergen' : 'Eingabe anzeigen'}
      onclick={() => (sichtbar = !sichtbar)}
    >
      {#if sichtbar}<EyeOff size={17} aria-hidden="true" />{:else}<Eye size={17} aria-hidden="true" />{/if}
    </button>
  </div>
</Feld>
<button type="button" class="mt-1 flex cursor-pointer items-center gap-1.5 self-start py-1.5 text-sm font-medium underline underline-offset-4" onclick={vorschlagen}>
  <Wand size={15} aria-hidden="true" />Passwort vorschlagen
</button>
{#if vorgeschlagen}
  <p class="m-0 text-xs text-muted-foreground" role="status">Speichern Sie das Passwort im Browser oder schreiben Sie es auf einen Zettel, den nur Sie erreichen.</p>
{/if}
