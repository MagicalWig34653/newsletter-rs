<script lang="ts">
  import { onDestroy } from 'svelte';
  import { ArrowLeft, ArrowRight, KeyRound, Mail, ShieldCheck } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, angemeldet, app, href, uhrzeit, type Sitzung } from './api.svelte';
  import AuthRahmen from './AuthRahmen.svelte';
  import Codefeld from './Codefeld.svelte';
  import Schritte from './Schritte.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';
  import { autofillAvailable, passkeyFehler, passkeyHolen, passkeysMoeglich } from './passkey';

  // Ein Satz je Weg für jede gescheiterte Anmeldung, damit nichts verrät, woran es lag.
  const FEHLGESCHLAGEN = 'Anmeldung fehlgeschlagen. Bitte Passkey prüfen oder einen Link per E-Mail anfordern.';

  let email = $state('');
  let passwort = $state('');
  // Der zweite Schritt nach dem Passwort: Code aus der E-Mail (neues Gerät) oder aus der Authenticator-App.
  let schritt = $state<{ art: 'code' | 'zweitfaktor'; vorgang: string } | null>(null);
  let code = $state('');
  let codefeld = $state<{ fokus: () => void }>();
  let merken = $state(false);
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);
  let verloren = $state(false);
  let gesendet = $state(false);
  type Weg = 'passwort' | 'passkey';
  let sperre = $state<{ bis: Date; konto: boolean; weg: Weg } | null>(null);
  // Eine Sperre für das Konto trifft nur den benutzten Weg, eine Sperre für die Adresse beide.
  const passwortGesperrt = $derived(sperre !== null && (!sperre.konto || sperre.weg === 'passwort'));
  const passkeyGesperrt = $derived(sperre !== null && (!sperre.konto || sperre.weg === 'passkey'));
  let wecker: ReturnType<typeof setTimeout> | undefined;
  const moeglich = passkeysMoeglich();

  $effect(() => {
    document.title = verloren ? 'Passwort vergessen · Newsletter-Verwaltung' : 'Anmelden · Newsletter-Verwaltung';
  });
  onDestroy(() => clearTimeout(wecker));

  // The passkey offer in the email field's autofill list: pending while the sign-in form is shown.
  let autofill: AbortController | undefined;
  let autofillRenewal: ReturnType<typeof setTimeout> | undefined;
  const formShown = $derived(!schritt && !verloren);
  $effect(() => {
    if (!formShown) return;
    offerPasskey();
    return stopOffer;
  });

  function stopOffer() {
    autofill?.abort();
    clearTimeout(autofillRenewal);
  }

  // Silent on every failure: nobody asked for anything yet, the button below reports problems.
  async function offerPasskey() {
    const controller = (autofill = new AbortController());
    if (!(await autofillAvailable()) || controller.signal.aborted) return;
    const o = await anfrage<Record<string, unknown>>('POST', 'passkey/optionen?autofill=true');
    if (o.status !== 200 || controller.signal.aborted) return;
    // The server's challenge expires, so renew the pending request shortly before.
    autofillRenewal = setTimeout(() => {
      stopOffer();
      offerPasskey();
    }, Number(o.daten.timeout) - 30_000);
    let credential: Record<string, unknown>;
    try {
      credential = await passkeyHolen(o.daten, controller.signal);
    } catch {
      return;
    }
    if (controller.signal.aborted) return;
    stopOffer();
    laeuft = true;
    fehler = null;
    await signInWithPasskey(credential);
    laeuft = false;
  }

  /** Sends the device's answer; after a refusal the autofill offer is renewed. */
  async function signInWithPasskey(credential: Record<string, unknown>) {
    const r = await anfrage<Sitzung>('POST', 'anmelden', { credential });
    if (r.status === 200) return angemeldet(r.daten);
    if (!gesperrt(r.daten, 'passkey')) fehler = r.fehler;
    stopOffer();
    offerPasskey();
  }

  /** Antwortet der Server mit einer Sperre, bleibt der Knopf bis zu deren Ende aus. */
  function gesperrt(daten: unknown, weg: Weg): boolean {
    const d = daten as { gesperrt_bis?: string; konto?: boolean };
    if (!d.gesperrt_bis) return false;
    // Auf die volle Minute aufrunden: Zur angezeigten Uhrzeit geht es wirklich wieder.
    const bis = new Date(Math.ceil(new Date(d.gesperrt_bis).getTime() / 60_000) * 60_000);
    sperre = { bis, konto: d.konto === true, weg };
    fehler = null;
    clearTimeout(wecker);
    wecker = setTimeout(() => (sperre = null), Math.max(0, bis.getTime() - Date.now()));
    return true;
  }

  async function mitPasswort(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft || passwortGesperrt) return;
    if (!email.trim() || !passwort) {
      fehler = 'Bitte E-Mail-Adresse und Passwort eintragen.';
      return;
    }
    laeuft = true;
    fehler = null;
    const r = await anfrage<Record<string, unknown>>('POST', 'anmelden/passwort', { email: email.trim(), passwort });
    laeuft = false;
    if (r.status !== 200) {
      if (!gesperrt(r.daten, 'passwort')) fehler = r.fehler;
    } else if (r.daten.schritt) {
      schritt = { art: r.daten.schritt as 'code' | 'zweitfaktor', vorgang: String(r.daten.vorgang) };
      code = '';
      passwort = '';
    } else angemeldet(r.daten as unknown as Sitzung);
  }

  async function mitCode(e?: SubmitEvent) {
    e?.preventDefault();
    if (laeuft || !schritt) return;
    if (!code.trim()) {
      fehler = 'Bitte den Code eintragen.';
      return;
    }
    laeuft = true;
    fehler = null;
    const r = await anfrage<Sitzung>('POST', 'anmelden/code', { vorgang: schritt.vorgang, code: code.trim(), merken });
    laeuft = false;
    if (r.status === 200) angemeldet(r.daten);
    else if (gesperrt(r.daten, 'passwort')) schritt = null;
    else {
      // Wie bei Fleet: Kästchen leeren, Fehler melden, gleich neu eintippen lassen.
      fehler = r.fehler;
      code = '';
      codefeld?.fokus();
    }
  }

  async function anmelden() {
    if (laeuft || passkeyGesperrt) return;
    stopOffer();
    laeuft = true;
    fehler = null;
    try {
      const o = await anfrage<Record<string, unknown>>('POST', 'passkey/optionen');
      if (o.status !== 200) {
        if (!gesperrt(o.daten, 'passkey')) fehler = o.fehler;
        offerPasskey();
        return;
      }
      let antwort: Record<string, unknown>;
      try {
        antwort = await passkeyHolen(o.daten);
      } catch (e) {
        const name = e instanceof Error ? e.name : '';
        fehler = name === 'NotAllowedError' || name === 'AbortError' ? FEHLGESCHLAGEN : passkeyFehler(e);
        offerPasskey();
        return;
      }
      await signInWithPasskey(antwort);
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
    schritt = null;
    fehler = null;
  }
</script>

<AuthRahmen>
  {#if schritt}
    <form onsubmit={mitCode} novalidate>
      <Schritte />
      {#if schritt.art === 'code'}
        <span class="symbol" aria-hidden="true"><Mail size={22} /></span>
        <h1>Neues Gerät bestätigen</h1>
        <p class="einleitung">Dieses Gerät kennen wir noch nicht. Wir haben einen sechsstelligen Code an <strong class="wrap-anywhere">{email.trim()}</strong> geschickt. Er gilt 10 Minuten.</p>
        <Codefeld bind:this={codefeld} id="anmelde-code" titel="Anmelde-Code" bind:wert={code} pruefend={laeuft} {fehler} hinweis="Keine E-Mail? Schauen Sie im Spam-Ordner nach. Für einen neuen Code melden Sie sich noch einmal an." />
        <label class="mt-4 flex cursor-pointer items-start gap-2.5 text-sm">
          <input type="checkbox" class="mt-0.5 size-4.5 shrink-0" style:accent-color="var(--akzent, #0054a3)" bind:checked={merken} />
          <span>Dieses Gerät 90 Tage merken<span class="block text-xs text-muted-foreground">Nur an Ihrem eigenen Gerät.</span></span>
        </label>
      {:else}
        <span class="symbol" aria-hidden="true"><ShieldCheck size={22} /></span>
        <h1>Code aus der App</h1>
        <p class="einleitung">Öffnen Sie Ihre Authenticator-App und geben Sie den sechsstelligen Code für die Newsletter-Verwaltung ein.</p>
        <Codefeld bind:this={codefeld} id="anmelde-code" titel="Code" bind:wert={code} fertig={() => mitCode()} pruefend={laeuft} {fehler} wiederherstellung hinweis="App nicht zur Hand? Nehmen Sie einen Ihrer Wiederherstellungscodes." />
      {/if}
      <div class="mt-5">
        <Button type="submit" class="knopf knopf-marke justify-between" disabled={laeuft}><span>{laeuft ? 'Code wird geprüft …' : 'Bestätigen & anmelden'}</span><ArrowRight size={17} aria-hidden="true" /></Button>
      </div>
      <p class="hinweis !mt-5 !text-left">
        <a class="inline-flex items-center gap-1.5 hover:text-foreground" href={href('/')} onclick={zurueck}><ArrowLeft size={14} aria-hidden="true" />Zurück zur Anmeldung</a>
      </p>
    </form>
  {:else if !verloren}
    <h1>Willkommen zurück.</h1>
    {#if sperre}
      <div class="meldung">
        <Meldung>Zu viele Versuche. Die Anmeldung {sperre.konto ? (sperre.weg === 'passwort' ? 'mit Passwort für diese Adresse' : 'für dieses Konto') : 'über diesen Internetanschluss'} ist bis {uhrzeit(sperre.bis)} Uhr gesperrt.{sperre.konto ? '' : ' Das betrifft alle, die ihn mitnutzen, etwa im selben WLAN.'}</Meldung>
      </div>
    {:else if fehler}
      <div class="meldung"><Meldung>{fehler}</Meldung></div>
    {:else}
      <p class="einleitung">Melden Sie sich an, um Ihre Newsletter im Blick zu behalten.</p>
    {/if}
    {#if app.hinweis && !fehler && !sperre}<div class="meldung"><Meldung art="info">{app.hinweis}</Meldung></div>{/if}
    <form class="flex flex-col gap-3.5" onsubmit={mitPasswort} novalidate>
      <Feld id="anmelden-email" titel="E-Mail-Adresse">
        <Input id="anmelden-email" name="email" type="email" class="h-11" autocomplete="username webauthn" autocapitalize="none" spellcheck="false" required bind:value={email} />
      </Feld>
      <Feld id="anmelden-passwort" titel="Passwort">
        <Input id="anmelden-passwort" name="passwort" type="password" class="h-11" autocomplete="current-password" required bind:value={passwort} />
      </Feld>
      <Button type="submit" class="knopf knopf-marke" disabled={laeuft || passwortGesperrt}>
        {passwortGesperrt ? `Anmelden (gesperrt bis ${uhrzeit(sperre!.bis)} Uhr)` : 'Anmelden'}
      </Button>
    </form>
    <p class="hinweis">
      <button type="button" class="cursor-pointer py-1 underline underline-offset-4 hover:text-foreground" onclick={() => { verloren = true; fehler = null; }}>
        Passwort vergessen? Link per E-Mail anfordern
      </button>
    </p>
    {#if sperre}<p class="hinweis !mt-0">Der Link funktioniert auch während der Sperre. Mit ihm legen Sie ein neues Passwort oder einen neuen Passkey fest.{sperre.konto && sperre.weg === 'passwort' ? '' : ` Nutzen Sie eine Authenticator-App, geht das erst ab ${uhrzeit(sperre.bis)} Uhr.`}</p>{/if}
    <div class="trenner">{sperre ? 'Oder' : 'Lieber ohne Passwort?'}</div>
    <Button variant="outline" class="knopf" disabled={laeuft || !moeglich || passkeyGesperrt} onclick={anmelden}>
      <KeyRound size={17} aria-hidden="true" />
      {#if passkeyGesperrt}Mit Passkey anmelden (gesperrt bis {uhrzeit(sperre!.bis)} Uhr){:else}Mit Passkey anmelden{/if}
    </Button>
    <p class="hinweis">
      {moeglich ? 'Fingerabdruck, Gesicht, Geräte\u2011PIN oder Sicherheitsschlüssel' : 'Dieser Browser kann keine Passkeys.'}
    </p>
  {:else}
    <form onsubmit={anfordern} novalidate>
      <h1>Passwort vergessen?</h1>
      {#if gesendet}
        <div class="meldung">
          <Meldung art="ok">Wenn die Adresse einen Zugang hat, ist eine E-Mail mit einem Link unterwegs. Über ihn legen Sie ein neues Passwort oder einen neuen Passkey fest. Der Link gilt 60 Minuten.</Meldung>
        </div>
      {:else}
        <p class="einleitung">Wir schicken Ihnen einen Link. Damit legen Sie ein neues Passwort fest – oder einen neuen Passkey, falls Ihrer nicht zur Hand ist.</p>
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
