<script lang="ts">
  import { onDestroy } from 'svelte';
  import { KeyRound, Mail } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, href, uhrzeit, type Sitzung } from './api.svelte';
  import AuthRahmen from './AuthRahmen.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';
  import { passkeyFehler, passkeyHolen, passkeysMoeglich } from './passkey';

  // Ein Satz für jede gescheiterte Anmeldung, damit nichts verrät, woran es lag.
  const FEHLGESCHLAGEN = 'Anmeldung fehlgeschlagen. Bitte Passkey prüfen oder einen Link per E-Mail anfordern.';

  let email = $state('');
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  let verloren = $state(false);
  let gesendet = $state(false);
  let sperre = $state<{ bis: Date; konto: boolean } | null>(null);
  let wecker: ReturnType<typeof setTimeout> | undefined;
  const moeglich = passkeysMoeglich();

  $effect(() => {
    document.title = verloren ? 'Kein Passkey zur Hand · Newsletter-Verwaltung' : 'Anmelden · Newsletter-Verwaltung';
  });
  onDestroy(() => clearTimeout(wecker));

  /** Antwortet der Server mit einer Sperre, bleibt der Knopf bis zu deren Ende aus. */
  function gesperrt(daten: unknown): boolean {
    const d = daten as { gesperrt_bis?: string; konto?: boolean };
    if (!d.gesperrt_bis) return false;
    // Auf die volle Minute aufrunden: Zur angezeigten Uhrzeit geht es wirklich wieder.
    const bis = new Date(Math.ceil(new Date(d.gesperrt_bis).getTime() / 60_000) * 60_000);
    sperre = { bis, konto: d.konto === true };
    fehler = null;
    clearTimeout(wecker);
    wecker = setTimeout(() => (sperre = null), Math.max(0, bis.getTime() - Date.now()));
    return true;
  }

  async function anmelden() {
    if (laeuft || sperre) return;
    laeuft = true;
    fehler = null;
    try {
      const o = await anfrage<Record<string, unknown>>('POST', 'passkey/optionen');
      if (o.status !== 200) {
        if (!gesperrt(o.daten)) fehler = o.fehler;
        return;
      }
      let antwort: Record<string, unknown>;
      try {
        antwort = await passkeyHolen(o.daten);
      } catch (e) {
        const name = e instanceof Error ? e.name : '';
        fehler = name === 'NotAllowedError' || name === 'AbortError' ? FEHLGESCHLAGEN : passkeyFehler(e);
        return;
      }
      const r = await anfrage<Sitzung>('POST', 'anmelden', { credential: antwort });
      if (r.status === 200) {
        app.hinweis = null;
        app.sitzung = r.daten;
      } else if (!gesperrt(r.daten)) fehler = r.fehler;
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

  function zurueck(e: MouseEvent) {
    e.preventDefault();
    verloren = false;
    gesendet = false;
    fehler = null;
  }
</script>

<AuthRahmen>
  {#if !verloren}
    <h1>Willkommen zurück.</h1>
    {#if sperre}
      <div class="meldung">
        <Meldung>Zu viele Versuche. Die Anmeldung {sperre.konto ? 'für dieses Konto' : 'von diesem Gerät'} ist bis {uhrzeit(sperre.bis)} Uhr gesperrt.</Meldung>
      </div>
    {:else if fehler}
      <div class="meldung"><Meldung>{fehler}</Meldung></div>
    {:else}
      <p class="einleitung">Melden Sie sich an, um Ihre Newsletter im Blick zu behalten.</p>
    {/if}
    {#if app.hinweis && !fehler && !sperre}<div class="meldung"><Meldung art="info">{app.hinweis}</Meldung></div>{/if}
    {#if !moeglich}
      <div class="meldung"><Meldung>Dieser Browser kann keine Passkeys. Bitte einen aktuellen Browser verwenden.</Meldung></div>
    {/if}
    <Button class="knopf knopf-marke" disabled={laeuft || !moeglich || sperre !== null} onclick={anmelden}>
      <KeyRound size={17} aria-hidden="true" />
      {#if sperre}Mit Passkey anmelden (gesperrt bis {uhrzeit(sperre.bis)} Uhr){:else if laeuft}Warte auf den Passkey …{:else}Mit Passkey anmelden{/if}
    </Button>
    {#if !sperre}<p class="hinweis">Fingerabdruck, Gesicht, Geräte&#8209;PIN oder Sicherheitsschlüssel</p>{/if}
    <div class="trenner">{sperre ? 'Sie kommen nicht mehr hinein?' : 'Kein Passkey zur Hand?'}</div>
    <Button variant="outline" class="knopf" onclick={() => { verloren = true; fehler = null; }}>
      <Mail size={17} aria-hidden="true" />Link per E-Mail anfordern
    </Button>
    <p class="hinweis">
      {sperre
        ? 'Der Link funktioniert auch während der Sperre. Mit ihm richten Sie einen neuen Passkey ein.'
        : 'Mit dem Link richten Sie einen neuen Passkey ein. Er gilt 60 Minuten.'}
    </p>
  {:else}
    <form onsubmit={anfordern} novalidate>
      <h1>Kein Passkey zur Hand?</h1>
      {#if gesendet}
        <div class="meldung">
          <Meldung art="ok">Wenn die Adresse einen Zugang hat, ist eine E-Mail mit einem Link unterwegs. Über ihn richten Sie auf diesem Gerät einen neuen Passkey ein. Der Link gilt 60 Minuten.</Meldung>
        </div>
      {:else}
        <p class="einleitung">Ist der Passkey auf einem anderen Gerät, etwa Ihrem Handy, wählen Sie bei „Mit Passkey anmelden“ das andere Gerät. Sonst bekommen Sie hier einen Link für einen neuen Passkey.</p>
        <Feld id="verloren-email" titel="E-Mail-Adresse" fehler={fehler}>
          <Input id="verloren-email" name="email" type="email" class="h-11" autocomplete="username" autocapitalize="none" spellcheck="false" required bind:value={email} />
        </Feld>
        <div class="mt-5">
          <Button type="submit" class="knopf knopf-marke" disabled={laeuft}>{laeuft ? 'Wird gesendet …' : 'Link anfordern'}</Button>
        </div>
      {/if}
      <p class="hinweis !mt-5">
        <a class="underline underline-offset-4 hover:text-foreground" href={href('/')} onclick={zurueck}>Zurück zur Anmeldung</a>
      </p>
    </form>
  {/if}
</AuthRahmen>
