<script lang="ts">
  import { KeyRound } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, href, type Sitzung } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';
  import { passkeyFehler, passkeyHolen, passkeysMoeglich } from './passkey';

  let email = $state('');
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  let verloren = $state(false);
  let gesendet = $state(false);
  const moeglich = passkeysMoeglich();

  $effect(() => {
    document.title = verloren ? 'Kein Passkey zur Hand · Newsletter-Verwaltung' : 'Anmelden · Newsletter-Verwaltung';
  });

  async function anmelden() {
    if (laeuft) return;
    laeuft = true;
    fehler = null;
    try {
      const o = await anfrage<Record<string, unknown>>('POST', 'passkey/optionen');
      if (o.status !== 200) {
        fehler = o.fehler;
        return;
      }
      let antwort: Record<string, unknown>;
      try {
        antwort = await passkeyHolen(o.daten);
      } catch (e) {
        fehler = passkeyFehler(e);
        return;
      }
      const r = await anfrage<Sitzung>('POST', 'anmelden', { credential: antwort });
      if (r.status === 200) {
        app.hinweis = null;
        app.sitzung = r.daten;
      } else fehler = r.fehler;
    } finally {
      laeuft = false;
    }
  }

  async function anfordern(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft) return;
    if (!email.trim()) {
      fehler = 'Bitte Ihre E-Mail-Adresse eintragen.';
      return;
    }
    laeuft = true;
    fehler = null;
    const r = await anfrage('POST', 'link-anfordern', { email: email.trim() });
    laeuft = false;
    if (r.status === 200) gesendet = true;
    else fehler = r.fehler;
  }
</script>

<main class="grid min-h-screen place-items-center px-4 py-10">
  <div class="w-full max-w-sm">
    <div class="mb-6">
      <h1 class="m-0 text-2xl">Newsletter-Verwaltung</h1>
      <p class="m-0 text-sm text-muted-foreground">Empfänger, Versände und Zugänge</p>
    </div>

    {#if !verloren}
      <div class="rounded-xl border bg-card p-6 shadow-sm">
        <h2 class="mb-1">Anmelden</h2>
        <p class="text-sm text-muted-foreground">Mit Ihrem Passkey: Fingerabdruck, Gesichtserkennung oder Geräte-PIN. Ein Passwort gibt es nicht.</p>
        {#if app.hinweis}<div class="mt-3"><Meldung art="info">{app.hinweis}</Meldung></div>{/if}
        {#if !moeglich}
          <div class="mt-3"><Meldung>Dieser Browser kann keine Passkeys. Bitte einen aktuellen Browser verwenden.</Meldung></div>
        {/if}
        {#if fehler}<div class="mt-4"><Meldung>{fehler}</Meldung></div>{/if}
        <Button class="mt-5 w-full" disabled={laeuft || !moeglich} onclick={anmelden}>
          <KeyRound size={16} aria-hidden="true" />
          {laeuft ? 'Warte auf den Passkey …' : 'Mit Passkey anmelden'}
        </Button>
        <button type="button" class="mt-4 text-sm text-muted-foreground underline underline-offset-4 hover:text-foreground" onclick={() => { verloren = true; fehler = null; }}>Kein Passkey zur Hand?</button>
      </div>
    {:else}
      <form class="rounded-xl border bg-card p-6 shadow-sm" onsubmit={anfordern} novalidate>
        <h2 class="mb-1">Kein Passkey zur Hand</h2>
        {#if gesendet}
          <div class="mt-3">
            <Meldung art="ok">Wenn die Adresse einen Zugang hat, ist eine E-Mail mit einem Link unterwegs. Über ihn richten Sie auf diesem Gerät einen neuen Passkey ein. Der Link gilt 60 Minuten.</Meldung>
          </div>
        {:else}
          <p class="text-sm text-muted-foreground">Ist der Passkey auf einem anderen Gerät, etwa Ihrem Handy, wählen Sie bei „Mit Passkey anmelden“ das andere Gerät. Sonst bekommen Sie hier einen Link für einen neuen Passkey.</p>
          <Feld id="verloren-email" titel="E-Mail-Adresse" fehler={fehler}>
            <Input id="verloren-email" name="email" type="email" autocomplete="username" autocapitalize="none" spellcheck="false" required bind:value={email} />
          </Feld>
          <Button type="submit" class="mt-5 w-full" disabled={laeuft}>{laeuft ? 'Wird gesendet …' : 'Link anfordern'}</Button>
        {/if}
        <a class="mt-4 inline-block text-sm text-muted-foreground underline underline-offset-4 hover:text-foreground" href={href('/')} onclick={(e) => { e.preventDefault(); verloren = false; gesendet = false; fehler = null; }}>Zurück zur Anmeldung</a>
      </form>
    {/if}
  </div>
</main>
