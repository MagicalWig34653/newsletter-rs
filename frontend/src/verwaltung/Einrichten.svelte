<script lang="ts">
  import { onMount } from 'svelte';
  import { KeyRound } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, geheZu, href, type Sitzung } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';
  import { geraetename, passkeyErzeugen, passkeyFehler, passkeysMoeglich } from './passkey';

  const token = new URLSearchParams(app.suche).get('token') ?? '';
  let zustand = $state<'pruefen' | 'gueltig' | 'ungueltig' | 'fertig'>('pruefen');
  let grund = $state('');
  let person = $state({ name: '', email: '', eingerichtet: false, passkeys: true });
  let name = $state(geraetename());
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  const moeglich = passkeysMoeglich();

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

  async function einrichten(e: SubmitEvent) {
    e.preventDefault();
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
      const r = await anfrage<Sitzung>('POST', 'einrichten', { token, name, credential: antwort });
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

<main class="grid min-h-screen place-items-center px-4 py-10">
  <div class="w-full max-w-sm">
    <div class="mb-6">
      <h1 class="m-0 text-2xl">Newsletter-Verwaltung</h1>
      <p class="m-0 text-sm text-muted-foreground">Passkey einrichten</p>
    </div>
    <div class="rounded-xl border bg-card p-6 shadow-sm">
      {#if zustand === 'pruefen'}
        <p class="m-0 text-sm text-muted-foreground" role="status">Link wird geprüft …</p>
      {:else if zustand === 'ungueltig'}
        <h2 class="mb-3">Link nicht gültig</h2>
        <Meldung>{grund}</Meldung>
        <p class="mt-4 mb-0 text-sm">Einen neuen Link gibt es auf der Anmeldeseite unter „Kein Passkey zur Hand?“ oder bei der Person, die Sie eingeladen hat.</p>
        <Button class="mt-4 w-full" variant="outline" href={href('/')}>Zur Anmeldung</Button>
      {:else if zustand === 'fertig'}
        <h2 class="mb-3">Passkey eingerichtet</h2>
        <Meldung art="ok">Sie sind angemeldet. Künftig melden Sie sich mit diesem Passkey an. Weitere Geräte fügen Sie unter „Konto“ hinzu.</Meldung>
        <Button class="mt-4 w-full" onclick={() => geheZu('/', true)}>Weiter zur Verwaltung</Button>
      {:else}
        <form onsubmit={einrichten} novalidate>
          <h2 class="mb-1">Willkommen, {person.name}</h2>
          <p class="text-sm text-muted-foreground">
            Sie melden sich künftig mit einem Passkey an: Fingerabdruck, Gesichtserkennung oder Geräte-PIN. Ein Passwort gibt es nicht. Der Passkey gilt für {person.email}.
          </p>
          {#if person.eingerichtet}
            <div class="mb-3"><Meldung art="info">Dieser Link fügt einen weiteren Passkey hinzu. Ihre bisherigen Passkeys bleiben gültig; offene Sitzungen werden beendet.</Meldung></div>
          {/if}
          {#if !person.passkeys}
            <div class="mb-3"><Meldung>Die Anmeldung mit Passkey ist auf diesem Server noch nicht eingerichtet. Bitte die Verwaltung des Servers fragen.</Meldung></div>
          {:else if !moeglich}
            <div class="mb-3"><Meldung>Dieser Browser kann keine Passkeys. Bitte einen aktuellen Browser verwenden.</Meldung></div>
          {/if}
          <Feld id="passkey-name" titel="Name für dieses Gerät" hinweis="Hilft später beim Unterscheiden, z. B. „Büro-PC“ oder „iPhone“.">
            <Input id="passkey-name" maxlength={64} autocomplete="off" aria-describedby="passkey-name-hinweis" bind:value={name} />
          </Feld>
          {#if fehler}<div class="mt-4"><Meldung>{fehler}</Meldung></div>{/if}
          <Button type="submit" class="mt-5 w-full" disabled={laeuft || !moeglich || !person.passkeys}>
            <KeyRound size={16} aria-hidden="true" />
            {laeuft ? 'Warte auf den Passkey …' : 'Passkey einrichten'}
          </Button>
        </form>
      {/if}
    </div>
  </div>
</main>
