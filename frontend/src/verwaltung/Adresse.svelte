<script lang="ts">
  // Target of the link in the mail to the new sign-in address: only the click here changes it.
  import { onMount } from 'svelte';
  import { Mail } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, geheZu, href, sitzungLaden } from './api.svelte';
  import AuthRahmen from './AuthRahmen.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';

  const token = new URLSearchParams(app.suche).get('token') ?? '';
  let zustand = $state<'pruefen' | 'gueltig' | 'ungueltig' | 'ausfall' | 'fertig'>('pruefen');
  let email = $state('');
  let grund = $state('');
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);

  async function pruefen() {
    zustand = 'pruefen';
    document.title = 'Neue Anmelde-Adresse · Newsletter-Verwaltung';
    const r = await anfrage<{ email: string }>('GET', `address?token=${encodeURIComponent(token)}`);
    if (r.status === 200) {
      email = r.daten.email;
      zustand = 'gueltig';
    } else if (r.status === 0 || r.status >= 500) {
      zustand = 'ausfall';
      grund = r.fehler ?? '';
    } else {
      zustand = 'ungueltig';
      grund =
        r.status === 410
          ? 'Der Link ist abgelaufen.'
          : r.status === 404
            ? 'Der Link wurde schon verwendet oder ist ungültig.'
            : (r.fehler ?? '');
    }
  }
  onMount(pruefen);

  async function bestaetigen() {
    if (laeuft) return;
    laeuft = true;
    fehler = null;
    const r = await anfrage('POST', 'address', { token });
    laeuft = false;
    if (r.status === 200) zustand = 'fertig';
    else fehler = r.fehler;
  }

  async function weiter() {
    await sitzungLaden();
    geheZu('/', true);
  }
</script>

<AuthRahmen>
  {#if zustand === 'pruefen'}
    <Laden form="formular" karten={0} text="Link wird geprüft …" />
  {:else if zustand === 'ausfall'}
    <h1>Link noch nicht geprüft</h1>
    <div class="meldung"><Ladefehler text={grund} erneut={pruefen} /></div>
  {:else if zustand === 'ungueltig'}
    <h1>Link nicht gültig</h1>
    <div class="meldung"><Meldung>{grund}</Meldung></div>
    <p class="einleitung">Einen neuen Link fordern Sie in der Verwaltung unter „Mein Konto“ an.</p>
    <Button class="knopf" variant="outline" href={href('/')}>Zur Verwaltung</Button>
  {:else if zustand === 'fertig'}
    <h1>Adresse geändert</h1>
    <div class="meldung"><Meldung art="ok">Ihre Anmelde-Adresse ist jetzt {email}.</Meldung></div>
    <Button class="knopf knopf-marke" onclick={weiter}>Weiter zur Verwaltung</Button>
  {:else}
    <span class="symbol" aria-hidden="true"><Mail size={22} /></span>
    <h1>Neue Anmelde-Adresse</h1>
    <p class="einleitung">
      Künftig gehen Links zur Anmeldung an:
      <strong class="my-1 block wrap-anywhere text-foreground">{email}</strong>
      Ihr Passkey bleibt derselbe.
    </p>
    {#if fehler}<div class="meldung"><Meldung>{fehler}</Meldung></div>{/if}
    <Button class="knopf knopf-marke" disabled={laeuft} onclick={bestaetigen}>Adresse bestätigen</Button>
  {/if}
</AuthRahmen>
