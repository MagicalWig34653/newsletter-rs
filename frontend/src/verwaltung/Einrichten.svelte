<script lang="ts">
  import { onMount } from 'svelte';
  import { KeyRound } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, geheZu, href, type Sitzung } from './api.svelte';
  import AuthRahmen from './AuthRahmen.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';
  import { geraetename, passkeyErzeugen, passkeyFehler, passkeysMoeglich } from './passkey';

  const token = new URLSearchParams(app.suche).get('token') ?? '';
  let zustand = $state<'pruefen' | 'gueltig' | 'ungueltig' | 'fertig'>('pruefen');
  let grund = $state('');
  let person = $state({ name: '', email: '', eingerichtet: false, passkeys: true, absender: '', noch_minuten: 0 });
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  const moeglich = passkeysMoeglich();

  const restzeit = $derived.by(() => {
    const m = person.noch_minuten;
    if (m > 120) return `${Math.floor(m / 60)} Stunden`;
    return m === 1 ? '1 Minute' : `${m} Minuten`;
  });

  onMount(async () => {
    document.title = 'Passkey einrichten · Newsletter-Verwaltung';
    if (!token) {
      zustand = 'ungueltig';
      grund = 'Der Link ist unvollständig. Bitte den Link aus der E-Mail vollständig öffnen.';
      return;
    }
    const r = await anfrage<typeof person>('GET', `einrichten?token=${encodeURIComponent(token)}`);
    if (r.status === 200) {
      person = r.daten;
      zustand = 'gueltig';
    } else {
      zustand = 'ungueltig';
      grund =
        r.status === 410
          ? 'Der Link ist abgelaufen.'
          : r.status === 404
            ? 'Der Link wurde schon verwendet oder ist ungültig.'
            : (r.fehler ?? '');
    }
  });

  async function einrichten() {
    if (laeuft) return;
    laeuft = true;
    fehler = null;
    try {
      const o = await anfrage<Record<string, unknown>>('POST', 'einrichten/optionen', { token });
      if (o.status !== 200) {
        fehler = o.fehler;
        return;
      }
      let antwort: Record<string, unknown>;
      try {
        antwort = await passkeyErzeugen(o.daten);
      } catch (err) {
        fehler = passkeyFehler(err);
        return;
      }
      const r = await anfrage<Sitzung>('POST', 'einrichten', { token, name: geraetename(), credential: antwort });
      if (r.status === 200) {
        app.hinweis = null;
        app.sitzung = r.daten;
        zustand = 'fertig';
      } else fehler = r.fehler;
    } finally {
      laeuft = false;
    }
  }
</script>

<AuthRahmen>
  {#if zustand === 'pruefen'}
    <Laden form="formular" karten={0} text="Link wird geprüft …" />
  {:else if zustand === 'ungueltig'}
    <h1>Link nicht gültig</h1>
    <div class="meldung"><Meldung>{grund}</Meldung></div>
    <p class="einleitung">Einen neuen Link bekommen Sie auf der Anmeldeseite unter „Link per E-Mail anfordern“ oder von der Person, die Sie eingeladen hat.</p>
    <Button class="knopf" variant="outline" href={href('/')}>Zur Anmeldung</Button>
  {:else if zustand === 'fertig'}
    <h1>Passkey eingerichtet</h1>
    <div class="meldung">
      <Meldung art="ok">Sie sind angemeldet. Künftig melden Sie sich mit diesem Passkey an. Weitere Geräte fügen Sie unter „Mein Konto“ hinzu.</Meldung>
    </div>
    <Button class="knopf knopf-marke" onclick={() => geheZu('/', true)}>Weiter zur Verwaltung</Button>
  {:else}
    <span class="symbol" aria-hidden="true"><KeyRound size={22} /></span>
    <h1 class="break-words">Willkommen, {person.name}.</h1>
    <p class="einleitung">
      {#if person.eingerichtet}
        Richten Sie auf diesem Gerät einen neuen Passkey ein. Ihre bisherigen Passkeys bleiben gültig, offene Anmeldungen werden beendet.
      {:else}
        Sie wurden zur Newsletter-Verwaltung von {person.absender} eingeladen. Richten Sie jetzt Ihren Passkey ein, dann melden Sie sich künftig ohne Passwort an.
      {/if}
    </p>
    <dl class="m-0 mb-5 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 rounded-lg border px-4 py-3 text-sm">
      <dt class="text-muted-foreground">Name</dt><dd class="m-0 break-words">{person.name}</dd>
      <dt class="text-muted-foreground">Adresse</dt><dd class="m-0 wrap-anywhere">{person.email}</dd>
    </dl>
    {#if !person.passkeys}
      <div class="meldung"><Meldung>Die Anmeldung mit Passkey ist auf diesem Server noch nicht eingerichtet. Bitte die Verwaltung des Servers fragen.</Meldung></div>
    {:else if !moeglich}
      <div class="meldung"><Meldung>Dieser Browser kann keine Passkeys. Bitte einen aktuellen Browser verwenden.</Meldung></div>
    {/if}
    {#if fehler}<div class="meldung"><Meldung>{fehler}</Meldung></div>{/if}
    <Button class="knopf knopf-marke" disabled={laeuft || !moeglich || !person.passkeys} onclick={einrichten}>
      <KeyRound size={17} aria-hidden="true" />
      {laeuft ? 'Warte auf den Passkey …' : 'Passkey einrichten'}
    </Button>
    <p class="hinweis">Ihr Gerät fragt nach Fingerabdruck, Gesicht oder PIN. Der Link gilt noch {restzeit}.</p>
  {/if}
</AuthRahmen>
