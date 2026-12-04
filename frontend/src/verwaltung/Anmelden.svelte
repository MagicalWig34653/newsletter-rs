<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, href, type Sitzung } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';

  let email = $state('');
  let passwort = $state('');
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  let vergessen = $state(false);
  let gesendet = $state(false);

  $effect(() => {
    document.title = vergessen ? 'Passwort vergessen · Newsletter-Verwaltung' : 'Anmelden · Newsletter-Verwaltung';
  });

  async function anmelden(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft) return;
    laeuft = true;
    fehler = null;
    const r = await anfrage<Sitzung>('POST', 'anmelden', { email: email.trim(), passwort });
    laeuft = false;
    passwort = '';
    if (r.status === 200) {
      app.hinweis = null;
      app.sitzung = r.daten;
    } else {
      fehler = r.status === 401 ? 'Adresse oder Passwort stimmen nicht.' : r.fehler;
    }
  }

  async function anfordern(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft) return;
    laeuft = true;
    fehler = null;
    const r = await anfrage('POST', 'passwort-vergessen', { email: email.trim() });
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

    {#if !vergessen}
      <form class="rounded-xl border bg-card p-6 shadow-sm" onsubmit={anmelden} novalidate>
        <h2 class="mb-1">Anmelden</h2>
        {#if app.hinweis}<div class="mt-3"><Meldung art="info">{app.hinweis}</Meldung></div>{/if}
        <div class="mt-3">
          <Feld id="anmelden-email" titel="E-Mail-Adresse">
            <Input id="anmelden-email" name="email" type="email" autocomplete="username" autocapitalize="none" spellcheck="false" required bind:value={email} aria-invalid={fehler ? 'true' : undefined} />
          </Feld>
        </div>
        <div class="mt-4">
          <Feld id="anmelden-passwort" titel="Passwort">
            <Input id="anmelden-passwort" name="passwort" type="password" autocomplete="current-password" required bind:value={passwort} aria-invalid={fehler ? 'true' : undefined} aria-describedby={fehler ? 'anmelden-fehler' : undefined} />
          </Feld>
        </div>
        {#if fehler}<p id="anmelden-fehler" class="mt-4 text-sm text-destructive" role="alert">{fehler}</p>{/if}
        <Button type="submit" class="mt-5 w-full" disabled={laeuft || !email || !passwort}>{laeuft ? 'Anmelden …' : 'Anmelden'}</Button>
        <button type="button" class="mt-4 text-sm text-muted-foreground underline underline-offset-4 hover:text-foreground" onclick={() => { vergessen = true; fehler = null; }}>Passwort vergessen?</button>
      </form>
    {:else}
      <form class="rounded-xl border bg-card p-6 shadow-sm" onsubmit={anfordern} novalidate>
        <h2 class="mb-1">Passwort vergessen</h2>
        {#if gesendet}
          <div class="mt-3">
            <Meldung art="ok">Wenn die Adresse einen Zugang hat, ist eine E-Mail mit einem Link unterwegs. Der Link gilt 60 Minuten.</Meldung>
          </div>
        {:else}
          <p class="text-sm text-muted-foreground">Sie bekommen einen Link, mit dem Sie ein neues Passwort festlegen.</p>
          <Feld id="vergessen-email" titel="E-Mail-Adresse" fehler={fehler}>
            <Input id="vergessen-email" name="email" type="email" autocomplete="username" autocapitalize="none" spellcheck="false" required bind:value={email} />
          </Feld>
          <Button type="submit" class="mt-5 w-full" disabled={laeuft || !email}>{laeuft ? 'Wird gesendet …' : 'Link anfordern'}</Button>
        {/if}
        <a class="mt-4 inline-block text-sm text-muted-foreground underline underline-offset-4 hover:text-foreground" href={href('/')} onclick={(e) => { e.preventDefault(); vergessen = false; gesendet = false; fehler = null; }}>Zurück zur Anmeldung</a>
      </form>
    {/if}
  </div>
</main>
