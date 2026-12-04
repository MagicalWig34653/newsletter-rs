<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, geheZu, href } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';

  const token = new URLSearchParams(app.suche).get('token') ?? '';
  let zustand = $state<'pruefen' | 'gueltig' | 'ungueltig' | 'fertig'>('pruefen');
  let grund = $state('');
  let eins = $state('');
  let zwei = $state('');
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  const kurz = $derived(eins.length > 0 && eins.length < 12);
  const ungleich = $derived(zwei.length > 0 && eins !== zwei);

  onMount(async () => {
    document.title = 'Passwort festlegen · Newsletter-Verwaltung';
    if (!token) {
      zustand = 'ungueltig';
      grund = 'Der Link ist unvollständig. Bitte den Link aus der E-Mail vollständig öffnen.';
      return;
    }
    const r = await anfrage('GET', `passwort?token=${encodeURIComponent(token)}`);
    if (r.status === 200) zustand = 'gueltig';
    else {
      zustand = 'ungueltig';
      grund =
        r.status === 410
          ? 'Der Link ist abgelaufen (er gilt 60 Minuten).'
          : r.status === 404
            ? 'Der Link wurde schon verwendet oder ist ungültig.'
            : (r.fehler ?? '');
    }
  });

  async function setzen(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft || kurz || ungleich || !eins) return;
    laeuft = true;
    fehler = null;
    const r = await anfrage('POST', 'passwort', { token, passwort: eins });
    laeuft = false;
    if (r.status === 200) {
      zustand = 'fertig';
      app.sitzung = null;
      app.hinweis = 'Das Passwort ist festgelegt. Bitte melden Sie sich jetzt an.';
    } else fehler = r.fehler;
  }
</script>

<main class="grid min-h-screen place-items-center px-4 py-10">
  <div class="w-full max-w-sm">
    <div class="mb-6">
      <h1 class="m-0 text-2xl">Newsletter-Verwaltung</h1>
      <p class="m-0 text-sm text-muted-foreground">Passwort festlegen</p>
    </div>
    <div class="rounded-xl border bg-card p-6 shadow-sm">
      {#if zustand === 'pruefen'}
        <p class="m-0 text-sm text-muted-foreground" role="status">Link wird geprüft …</p>
      {:else if zustand === 'ungueltig'}
        <h2 class="mb-3">Link nicht gültig</h2>
        <Meldung>{grund}</Meldung>
        <p class="mt-4 mb-0 text-sm">Einen neuen Link gibt es unter „Passwort vergessen?“ auf der Anmeldeseite.</p>
        <Button class="mt-4 w-full" variant="outline" href={href('/')}>Zur Anmeldung</Button>
      {:else if zustand === 'fertig'}
        <h2 class="mb-3">Passwort festgelegt</h2>
        <Meldung art="ok">Sie können sich jetzt mit dem neuen Passwort anmelden.</Meldung>
        <Button class="mt-4 w-full" onclick={() => geheZu('/', true)}>Zur Anmeldung</Button>
      {:else}
        <form onsubmit={setzen} novalidate>
          <h2 class="mb-1">Neues Passwort</h2>
          <p class="text-sm text-muted-foreground">Mindestens 12 Zeichen. Der Link gilt einmal.</p>
          <Feld id="pw-eins" titel="Neues Passwort" fehler={kurz ? 'Bitte mindestens 12 Zeichen verwenden.' : null}>
            <Input id="pw-eins" type="password" autocomplete="new-password" required bind:value={eins} aria-invalid={kurz ? 'true' : undefined} aria-describedby={kurz ? 'pw-eins-fehler' : undefined} />
          </Feld>
          <div class="mt-4">
            <Feld id="pw-zwei" titel="Passwort wiederholen" fehler={ungleich ? 'Die beiden Eingaben sind verschieden.' : null}>
              <Input id="pw-zwei" type="password" autocomplete="new-password" required bind:value={zwei} aria-invalid={ungleich ? 'true' : undefined} aria-describedby={ungleich ? 'pw-zwei-fehler' : undefined} />
            </Feld>
          </div>
          {#if fehler}<div class="mt-4"><Meldung>{fehler}</Meldung></div>{/if}
          <Button type="submit" class="mt-5 w-full" disabled={laeuft || !eins || kurz || ungleich || eins !== zwei}>{laeuft ? 'Wird gespeichert …' : 'Passwort festlegen'}</Button>
        </form>
      {/if}
    </div>
  </div>
</main>
