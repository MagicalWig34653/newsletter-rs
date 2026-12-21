<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api } from '$lib/api';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import { Label } from '$lib/components/ui/label';
  import { Card } from '$lib/components/ui/card';
  import { Alert, AlertDescription } from '$lib/components/ui/alert';

  type Ansicht =
    | 'laden'
    | 'anmelden'
    | 'danke'
    | 'angemeldet'
    | 'bestaetigen'
    | 'bestaetigt'
    | 'abmelden'
    | 'abgemeldet'
    | 'abmeldelink'
    | 'abmeldelink-danke'
    | 'vormerkung-bestaetigen'
    | 'vormerkung-bestaetigt'
    | 'vormerkung-austragen'
    | 'vormerkung-ausgetragen'
    | 'vormerkung-ungueltig'
    | 'link-ungueltig'
    | 'geschlossen'
    | 'zuviele'
    | 'stoerung'
    | 'unbekannt';

  // Texte der Anmeldeseite kommen aus der Konfiguration (/api/einstellungen); dies sind die Standardwerte.
  let texte = $state({
    ueberschrift: 'Newsletter',
    einleitung: 'Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein.',
    knopf: 'Anmelden',
    thema: '',
  });
  // Gültigkeit des Bestätigungslinks in Tagen; kommt nur vom Server, damit es genau einen Wert gibt.
  let fristTage = $state(0);

  const titel: Record<Exclude<Ansicht, 'anmelden'>, string> = {
    laden: 'Newsletter',
    danke: 'Bitte prüfen Sie Ihr Postfach',
    angemeldet: 'Vielen Dank!',
    bestaetigen: 'Anmeldung bestätigen',
    bestaetigt: 'Sie sind angemeldet',
    abmelden: 'Vom Newsletter abmelden',
    abgemeldet: 'Sie sind abgemeldet',
    abmeldelink: 'Vom Newsletter abmelden',
    'abmeldelink-danke': 'Bitte prüfen Sie Ihr Postfach',
    'link-ungueltig': 'Dieser Link ist nicht mehr gültig',
    geschlossen: 'Zurzeit keine Anmeldung',
    'vormerkung-bestaetigen': 'Eintrag bestätigen',
    'vormerkung-bestaetigt': 'Ihr Eintrag ist bestätigt.',
    'vormerkung-austragen': 'Austragen',
    'vormerkung-ausgetragen': 'Sie sind ausgetragen.',
    'vormerkung-ungueltig': 'Dieser Link ist nicht mehr gültig.',
    zuviele: 'Einen Moment bitte',
    stoerung: 'Das hat leider nicht geklappt',
    unbekannt: 'Seite nicht gefunden',
  };

  const params = new URLSearchParams(window.location.search);
  const token = params.get('token') ?? '';
  // Public pages of further customers live under /k/<id>/…; the first customer has them at the root.
  // On a customer's own address (news.…) there is no /k/…; the server then names the customer in the page head.
  const ausPfad = window.location.pathname.match(/^\/k\/([a-z0-9-]+)(?=\/|$)/)?.[1] ?? '';
  const kunde =
    ausPfad ||
    (document.querySelector('meta[name="newsletter-customer"]')?.getAttribute('content') ?? '');
  const basis = ausPfad ? `/k/${ausPfad}` : '';
  const pfad = window.location.pathname.slice(basis.length).replace(/\/+$/, '') || '/';
  // /anmelden/<kennung>: die Seite eines Newsletters, er ist vorausgewählt.
  const seite = pfad.match(/^\/anmelden\/([a-z0-9-]+)$/)?.[1] ?? '';

  type Newsletter = { kennung: string; name: string; beschreibung: string };
  // Öffentliche Newsletter; mit mehr als einem wird aus dem Formular eine Auswahl.
  let liste = $state<Newsletter[]>([]);
  let gewaehlt = $state<string[]>(seite ? [seite] : []);
  let weitereZeigen = $state(!seite);
  // Name des Newsletters, um den es bei Bestätigung und Abmeldung geht (leer, wenn es nur einen gibt).
  let newsletter = $state('');
  // Nach der Abmeldung: was die Person noch erhält, und ob sie gerade alles abgemeldet hat.
  let weitere = $state<string[]>([]);
  let alleAbgemeldet = $state(false);

  const mehrere = $derived(liste.length > 1);
  const angezeigt = $derived(
    [...liste]
      .sort((a, b) => Number(b.kennung === seite) - Number(a.kennung === seite))
      .filter((n) => weitereZeigen || n.kennung === seite),
  );

  function waehle(kennung: string, an: boolean) {
    gewaehlt = an ? [...gewaehlt, kennung] : gewaehlt.filter((k) => k !== kennung);
  }

  let ansicht = $state<Ansicht>('laden');
  let absender = $state('');
  // Links zu Datenschutz und Impressum, nur die beim Kunden eingetragenen.
  let rechtliches = $state<{ name: string; adresse: string }[]>([]);
  let art = $state<'bestaetigen' | 'abmelden'>('bestaetigen');
  // Links aus der Mail zur Vormerkung (`/vormerkung/…`): welcher Schritt und für welchen Tag.
  const vormerkung = pfad === '/vormerkung/bestaetigen' ? 'bestaetigen' : pfad === '/vormerkung/abmelden' ? 'abmelden' : null;
  let tag = $state('');
  let email = $state('');
  let einwilligung = $state(false);
  let website = $state('');
  // Signup protection: the page loads the widget only if the customer switched it on for this way.
  type Schutz = { sitekey: string; action: string; script: string; api: string };
  let schutz = $state<Schutz | null>(null);
  let schutzFeld = $state<HTMLElement | null>(null);
  let schutzToken = '';
  let schutzWartet: (() => void) | null = null;
  type Widget = { render: (el: HTMLElement, o: Record<string, unknown>) => string; reset: (el: HTMLElement) => void };
  const widget = () => (window as unknown as { turnstile?: Widget }).turnstile;
  let fehler = $state('');
  let fehlerFeld = $state('');
  let sendet = $state(false);
  let ueberschrift = $state<HTMLElement | null>(null);
  // Woher die Drosselung kam: Anmeldung oder Anfrage eines neuen Abmelde-Links.
  let zuvieleBei = $state<'anmelden' | 'abmeldelink'>('anmelden');
  let retryHour = $state(false);

  const kopf = $derived(ansicht === 'anmelden' ? texte.ueberschrift : titel[ansicht]);

  $effect(() => {
    document.title = absender ? `${kopf} – ${absender}` : kopf;
  });

  async function zeige(a: Ansicht) {
    const wechsel = ansicht !== 'laden' && a !== ansicht;
    ansicht = a;
    // Nach einem Wechsel die neue Überschrift ansteuern (für Bildschirmleser und Tastatur).
    if (wechsel) {
      await tick();
      ueberschrift?.focus();
    }
  }

  function linkFehler(status: number, a: 'bestaetigen' | 'abmelden') {
    if (status === 404 || status === 410) {
      art = a;
      zeige('link-ungueltig');
    } else {
      zeige('stoerung');
    }
  }

  function vormerkFehler(status: number) {
    zeige(status === 404 || status === 410 ? 'vormerkung-ungueltig' : 'stoerung');
  }

  onMount(async () => {
    const q = new URLSearchParams();
    if (kunde) q.set('kunde', kunde);
    if (seite) q.set('newsletter', seite);
    const einst = api('GET', `/api/einstellungen${q.size ? `?${q}` : ''}`).then((r) => {
      if (typeof r.daten.absender === 'string') absender = r.daten.absender;
      for (const k of ['ueberschrift', 'einleitung', 'knopf', 'thema'] as const) {
        const v = r.daten[k];
        if (typeof v === 'string' && (v || k === 'thema')) texte[k] = v;
      }
      if (Array.isArray(r.daten.liste)) liste = r.daten.liste as Newsletter[];
      if (typeof r.daten.frist_tage === 'number') fristTage = r.daten.frist_tage;
      const p = r.daten.protection as Schutz | undefined;
      if (p && typeof p.sitekey === 'string') schutz = p;
      rechtliches = [
        { name: 'Datenschutz', adresse: r.daten.datenschutz_url },
        { name: 'Impressum', adresse: r.daten.impressum_url },
      ].filter((l): l is { name: string; adresse: string } => typeof l.adresse === 'string' && l.adresse !== '');
      return r;
    });
    if (vormerkung) {
      const [r] = await Promise.all([api('GET', `/api/interesse/${vormerkung}?token=${encodeURIComponent(token)}`), einst]);
      if (typeof r.daten.tag === 'string') tag = r.daten.tag;
      if (r.status === 200) zeige(vormerkung === 'bestaetigen' ? 'vormerkung-bestaetigen' : 'vormerkung-austragen');
      else vormerkFehler(r.status);
    } else if (pfad === '/anmelden' || seite) {
      const r = await einst;
      if (seite && r.status === 404) zeige('unbekannt');
      else if (r.daten.paused === true || (Array.isArray(r.daten.liste) && !liste.length)) zeige('geschlossen');
      else zeige('anmelden');
    } else if (pfad === '/abmelden' && !token) {
      await einst;
      zeige('abmeldelink');
    } else if (pfad === '/bestaetigen' || pfad === '/abmelden') {
      const a = pfad === '/bestaetigen' ? 'bestaetigen' : 'abmelden';
      const [r] = await Promise.all([api('GET', `/api/${a}?token=${encodeURIComponent(token)}`), einst]);
      if (typeof r.daten.newsletter === 'string') newsletter = r.daten.newsletter;
      if (r.status === 200) zeige(a);
      else linkFehler(r.status, a);
    } else {
      await einst;
      zeige('unbekannt');
    }
  });

  // Loads the widget once the form is shown; it starts on the first input and fills in its answer by itself.
  $effect(() => {
    const el = schutzFeld;
    const s = schutz;
    if (!el || !s) return;
    const start = () =>
      widget()?.render(el, {
        sitekey: s.sitekey,
        action: s.action,
        callback: (t: string) => {
          schutzToken = t;
          schutzWartet?.();
        },
        'expired-callback': () => (schutzToken = ''),
      });
    if (widget()) {
      start();
      return;
    }
    const tag = document.createElement('script');
    tag.src = `${s.script}?render=explicit`;
    tag.dataset.apiBase = s.api;
    tag.onload = start;
    document.head.append(tag);
  });

  /** Waits until the widget has its answer (it is usually ready before the person submits). */
  function schutzBereit(): Promise<void> {
    if (!schutz || schutzToken) return Promise.resolve();
    return new Promise((fertig) => {
      const ende = setTimeout(fertig, 60000);
      schutzWartet = () => {
        clearTimeout(ende);
        schutzWartet = null;
        fertig();
      };
    });
  }

  async function anmelden(e: SubmitEvent) {
    e.preventDefault();
    if (sendet) return;
    sendet = true;
    fehler = '';
    fehlerFeld = '';
    await schutzBereit();
    const antwort = schutzToken;
    // Each answer counts once: after this attempt the widget computes a new one.
    schutzToken = '';
    if (schutz && schutzFeld) widget()?.reset(schutzFeld);
    const r = await api('POST', '/api/anmelden', {
      protection: antwort,
      email: email.trim(),
      // In der Auswahl sind die Haken selbst die Einwilligung.
      einwilligung: mehrere ? gewaehlt.length > 0 : einwilligung,
      website,
      quelle: params.get('quelle') ?? '',
      kunde,
      newsletters: mehrere ? gewaehlt : seite ? [seite] : undefined,
    });
    sendet = false;
    if (r.status === 200) zeige(r.daten.sofort === true ? 'angemeldet' : 'danke');
    else if (r.status === 422 || r.status === 400) await fehlerZeigen(r.daten);
    else if (r.status === 429) {
      retryHour = r.daten.retry === 'hour';
      zuvieleBei = 'anmelden';
      zeige('zuviele');
    } else zeige('stoerung');
  }

  async function fehlerZeigen(daten: Record<string, unknown>) {
    fehler = String(daten.fehler ?? 'Bitte versuchen Sie es noch einmal.');
    fehlerFeld = String(daten.feld ?? 'email');
    await tick();
    document.getElementById('fehler')?.focus();
  }

  async function linkAnfordern(e: SubmitEvent) {
    e.preventDefault();
    if (sendet) return;
    sendet = true;
    fehler = '';
    fehlerFeld = '';
    const r = await api('POST', '/api/abmeldelink', { email: email.trim(), website, kunde });
    sendet = false;
    if (r.status === 200) zeige('abmeldelink-danke');
    else if (r.status === 422 || r.status === 400) await fehlerZeigen(r.daten);
    else if (r.status === 429) {
      retryHour = r.daten.retry === 'hour';
      zuvieleBei = 'abmeldelink';
      zeige('zuviele');
    }
    else zeige('stoerung');
  }

  async function bestaetigen(e: SubmitEvent) {
    e.preventDefault();
    if (sendet) return;
    sendet = true;
    const r = await api('POST', '/api/bestaetigen', { token });
    sendet = false;
    if (r.status !== 200) return linkFehler(r.status, 'bestaetigen');
    if (typeof r.daten.thema === 'string') texte.thema = r.daten.thema;
    zeige('bestaetigt');
  }

  async function abmelden(e: SubmitEvent, alle = false) {
    e.preventDefault();
    if (sendet) return;
    sendet = true;
    const r = await api('POST', '/api/abmelden', { token, alle });
    sendet = false;
    if (r.status !== 200) return linkFehler(r.status, 'abmelden');
    weitere = Array.isArray(r.daten.weitere) ? (r.daten.weitere as string[]) : [];
    alleAbgemeldet = alle;
    await zeige('abgemeldet');
    // Der Knopf „Auch von allen anderen …“ verschwindet; der Fokus geht auf die Überschrift.
    if (alle) ueberschrift?.focus();
  }

  async function vormerken(e: SubmitEvent) {
    e.preventDefault();
    if (sendet || !vormerkung) return;
    sendet = true;
    const r = await api('POST', `/api/interesse/${vormerkung}`, { token });
    sendet = false;
    if (r.status === 200) zeige(vormerkung === 'bestaetigen' ? 'vormerkung-bestaetigt' : 'vormerkung-ausgetragen');
    else vormerkFehler(r.status);
  }

  const knopf =
    'h-auto min-h-[54px] w-full rounded-md px-6 py-3 text-[1.0625rem] font-semibold leading-snug whitespace-normal hover:bg-primary-hover sm:w-auto sm:min-w-56';
  const absatz = 'mb-5';
  const leise = 'mb-5 text-[0.975rem] text-muted-foreground';
  const haken =
    'mt-0.5 size-6 rounded-[5px] border-[1.5px] border-input bg-card dark:bg-card data-[state=checked]:border-primary data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground dark:data-[state=checked]:bg-primary aria-invalid:border-destructive [&_[data-slot=checkbox-indicator]>svg]:size-5';
  const link = 'text-primary underline decoration-1 underline-offset-[0.18em] hover:text-primary-hover';
  // Zerlegt Text so, dass Wörter wie „E-Mail“ als Ganzes (ohne Trennung am Bindestrich) ausgegeben werden.
  function ohneTrennung(text: string): { text: string; fest: boolean }[] {
    return text.split(/(E-Mail(?:-[\p{L}]+)?)/u).map((t, i) => ({ text: t, fest: i % 2 === 1 }));
  }
  const newsletterVon = $derived(absender ? `den Newsletter von ${absender}` : 'unseren Newsletter');
</script>

<!-- Gibt Text aus, in dem „E-Mail“ (auch „E-Mail-Adresse“) nie am Bindestrich umbricht. -->
{#snippet ungetrennt(text: string)}
  {#each ohneTrennung(text) as teil, i (i)}{#if teil.fest}<span class="whitespace-nowrap">{teil.text}</span
      >{:else}{teil.text}{/if}{/each}
{/snippet}

{#snippet fehlerHinweis()}
  {#if fehler}
    <Alert
      variant="destructive"
      id="fehler"
      tabindex={-1}
      class="mb-5 rounded-md border-0 border-l-4 border-destructive bg-destructive-bg px-4 py-3 text-base font-semibold"
    >
      <AlertDescription class="text-base font-semibold text-pretty text-destructive">{@render ungetrennt(fehler)}</AlertDescription>
    </Alert>
  {/if}
{/snippet}

{#snippet emailFeld()}
  <div>
    <Label for="email" class="mb-2 block text-[1.0625rem] leading-normal font-semibold">Ihre <span class="whitespace-nowrap">E-Mail-Adresse</span></Label>
    <Input
      type="email"
      id="email"
      name="email"
      bind:value={email}
      required
      maxlength={254}
      autocomplete="email"
      spellcheck={false}
      aria-invalid={fehlerFeld === 'email' ? 'true' : undefined}
      aria-describedby={fehlerFeld === 'email' ? 'fehler' : undefined}
      class="h-[52px] rounded-md border-[1.5px] border-input bg-card px-3.5 text-[1.0625rem] md:text-[1.0625rem] dark:bg-card aria-invalid:border-2 aria-invalid:border-destructive dark:aria-invalid:border-destructive"
    />
  </div>
{/snippet}

{#snippet linkFormular(neu: boolean)}
  <p class={absatz}>
    Geben Sie Ihre <span class="whitespace-nowrap">E-Mail-Adresse</span> ein, dann schicken wir Ihnen einen {neu ? 'neuen ' : ''}Abmelde-Link.
  </p>
  {@render fehlerHinweis()}
  <form method="post" class="mt-7" onsubmit={linkAnfordern}>
    {@render emailFeld()}
    <div class="versteckt" aria-hidden="true">
      <label for="website">Dieses Feld bitte leer lassen</label>
      <input type="text" id="website" name="website" bind:value={website} tabindex="-1" autocomplete="off" />
    </div>
    <Button type="submit" class={`${knopf} mt-7`} disabled={sendet}>Abmelde-Link senden</Button>
  </form>
{/snippet}

<main class="flex min-h-screen justify-center px-4 py-[clamp(16px,6vh,72px)]">
  <Card
    class="h-fit w-full max-w-xl gap-0 rounded-xl border border-border p-[clamp(24px,6vw,48px)] text-[1.0625rem] shadow-(--schatten) ring-0 [&>:last-child]:mb-0"
  >
    <p class="mb-7 border-b border-border pb-4 text-lg font-bold tracking-wide text-primary" data-testid="marke">
      {absender || ' '}
    </p>

    {#if ansicht === 'laden'}
      <p class="text-muted-foreground" aria-live="polite">Einen Moment bitte …</p>
    {:else}
      <h1
        bind:this={ueberschrift}
        tabindex="-1"
        class="mb-3 text-[clamp(1.5rem,5.5vw,2rem)] leading-tight font-bold break-words hyphens-auto outline-none"
      >
        {@render ungetrennt(kopf)}
      </h1>
    {/if}

    {#if ansicht === 'anmelden'}
      <p class={absatz} data-testid="einleitung">{@render ungetrennt(texte.einleitung)}</p>
      {@render fehlerHinweis()}
      <form method="post" action={`${basis}/anmelden`} class="mt-7" onsubmit={anmelden}>
        {#if mehrere}
          <fieldset class="mb-6" aria-describedby={fehlerFeld === 'newsletter' ? 'fehler' : undefined}>
            <legend class="mb-2 font-semibold">
              Das möchte ich {absender ? `von ${absender} ` : ''}per <span class="whitespace-nowrap">E-Mail</span> erhalten:
            </legend>
            <div class="divide-y divide-border rounded-lg border border-border px-4">
              {#each angezeigt as n (n.kennung)}
                <div class="grid grid-cols-[auto_1fr] items-start gap-3.5 py-4">
                  <Checkbox
                    id={`nl-${n.kennung}`}
                    checked={gewaehlt.includes(n.kennung)}
                    onCheckedChange={(an) => waehle(n.kennung, an)}
                    aria-invalid={fehlerFeld === 'newsletter' ? 'true' : undefined}
                    class={haken}
                  />
                  <Label for={`nl-${n.kennung}`} class="block cursor-pointer text-[1.0625rem] leading-normal font-normal">
                    <span class="block font-semibold break-words">{n.name}</span>
                    {#if n.beschreibung}<span class="block text-muted-foreground">{@render ungetrennt(n.beschreibung)}</span>{/if}
                  </Label>
                </div>
              {/each}
            </div>
            {#if !weitereZeigen}
              <button type="button" class={`${link} mt-3 min-h-11 cursor-pointer`} onclick={() => (weitereZeigen = true)}>
                Weitere Newsletter anzeigen
              </button>
            {/if}
          </fieldset>
          {@render emailFeld()}
          <div class="mb-7"></div>
        {:else}
          {@render emailFeld()}
          <div class="mt-6 mb-7 grid grid-cols-[auto_1fr] items-start gap-3.5">
            <Checkbox
              id="einwilligung"
              name="einwilligung"
              value="ja"
              bind:checked={einwilligung}
              aria-invalid={fehlerFeld === 'einwilligung' ? 'true' : undefined}
              aria-describedby={fehlerFeld === 'einwilligung' ? 'fehler' : undefined}
              class={haken}
            />
            <!-- Wer diesen Satz ändert, setzt `STANDARD_EINWILLIGUNG` (src/newsletter.rs) hoch: Er ist der Nachweis. -->
            <Label for="einwilligung" class="block cursor-pointer text-[1.0625rem] leading-normal font-normal">
              Ich möchte {newsletterVon} per <span class="whitespace-nowrap">E-Mail</span> erhalten. Die Abmeldung ist jederzeit über den Link in jeder <span class="whitespace-nowrap">E-Mail</span>
              möglich.
            </Label>
          </div>
        {/if}
        <div class="versteckt" aria-hidden="true">
          <label for="website">Dieses Feld bitte leer lassen</label>
          <input type="text" id="website" name="website" bind:value={website} tabindex="-1" autocomplete="off" />
        </div>
        {#if schutz}
          <div bind:this={schutzFeld} class="mb-4 min-h-6 text-[0.975rem] text-muted-foreground" data-testid="schutz"></div>
        {/if}
        <!-- So breit wie das E-Mail-Feld, auch am Rechner. -->
        <Button type="submit" class={`${knopf} sm:w-full`} disabled={sendet}>{@render ungetrennt(texte.knopf)}</Button>
      </form>
      {#if mehrere}
        <p class="mt-5 text-[0.975rem] text-muted-foreground">
          Für jeden gewählten Newsletter bekommen Sie eine eigene Bestätigungs-Mail. Erst mit dem Klick auf den Link darin sind Sie
          angemeldet. Von jedem Newsletter können Sie sich jederzeit über den Link in jeder <span class="whitespace-nowrap">E-Mail</span> abmelden.
        </p>
      {/if}
    {:else if ansicht === 'danke' && mehrere}
      <p class={absatz}>
        Vielen Dank für Ihr Interesse! Wir schicken Ihnen je gewähltem Newsletter eine eigene <span class="whitespace-nowrap">E-Mail</span>. Bitte
        klicken Sie in jeder auf den Link, um die Anmeldung zu bestätigen.
      </p>
      <p class={leise}>
        Keine <span class="whitespace-nowrap">E-Mail</span> bekommen? Bitte schauen Sie auch im Spam-Ordner nach. {#if fristTage}Die Links sind {fristTage} Tage gültig.{/if} Für
        Newsletter, für die Sie schon angemeldet sind, schicken wir Ihnen keine weitere <span class="whitespace-nowrap">E-Mail</span>.
      </p>
    {:else if ansicht === 'danke'}
      <p class={absatz}>
        Vielen Dank für Ihr Interesse! Wir haben Ihnen eine <span class="whitespace-nowrap">E-Mail</span> geschickt. Bitte klicken Sie auf den Link darin, um
        Ihre Anmeldung zu bestätigen. Erst dann erhalten Sie unseren Newsletter.
      </p>
      <p class={leise}>
        Keine <span class="whitespace-nowrap">E-Mail</span> bekommen? Bitte schauen Sie auch im Spam-Ordner nach. {#if fristTage}Der Link ist {fristTage} Tage gültig.{/if} Wenn Sie schon
        angemeldet sind, schicken wir Ihnen keine weitere <span class="whitespace-nowrap">E-Mail</span>.
      </p>
    {:else if ansicht === 'angemeldet'}
      <p class={absatz}>
        Ihre Anmeldung ist eingegangen. Ab jetzt erhalten Sie unseren Newsletter{texte.thema ? ' mit ' : ''}{@render ungetrennt(texte.thema)}.
      </p>
      <p class={leise}>
        Haben Sie sich früher abgemeldet? Dann haben wir Ihnen eine <span class="whitespace-nowrap">E-Mail</span> geschickt; erst der Klick darin meldet Sie wieder an.
        Abmelden können Sie sich jederzeit über den Link in jeder <span class="whitespace-nowrap">E-Mail</span>.
      </p>
    {:else if ansicht === 'bestaetigen'}
      <p class={absatz}>
        Bitte bestätigen Sie mit einem Klick, dass Sie {newsletter ? `den Newsletter „${newsletter}“` : 'unseren Newsletter'} per <span
          class="whitespace-nowrap">E-Mail</span
        > erhalten möchten.
      </p>
      <form method="post" class="mt-7" onsubmit={bestaetigen}>
        <Button type="submit" class={knopf} disabled={sendet}>Anmeldung bestätigen</Button>
      </form>
    {:else if ansicht === 'bestaetigt'}
      <p class={absatz}>
        Vielen Dank! Ab jetzt erhalten Sie {newsletter ? `den Newsletter „${newsletter}“` : 'unseren Newsletter'}{texte.thema ? ' mit ' : ''}{@render ungetrennt(texte.thema)}. Zur Begrüßung
        haben wir Ihnen eine kurze <span class="whitespace-nowrap">E-Mail</span> geschickt.
      </p>
      <p class={leise}>Abmelden können Sie sich jederzeit über den Link in jeder <span class="whitespace-nowrap">E-Mail</span>.</p>
    {:else if ansicht === 'abmelden'}
      <p class={absatz}>
        Möchten Sie {newsletter ? `den Newsletter „${newsletter}“` : newsletterVon} nicht mehr erhalten? Dann klicken Sie bitte auf den Knopf.
      </p>
      <!-- Ohne JavaScript schickt der Knopf das Formular direkt an den Abmelde-Link (wird im Programm verarbeitet). -->
      <form method="post" action={`${basis}/abmelden?token=${encodeURIComponent(token)}`} class="mt-7" onsubmit={abmelden}>
        <Button type="submit" class={knopf} disabled={sendet}>Abmelden</Button>
      </form>
    {:else if ansicht === 'abgemeldet'}
      {#if alleAbgemeldet}
        <p class={absatz}>Sie erhalten von uns keine Newsletter mehr.</p>
      {:else if newsletter}
        <p class={absatz}>Von „{newsletter}“ bekommen Sie keine <span class="whitespace-nowrap">E-Mails</span> mehr.</p>
      {:else}
        <p class={absatz}>Sie erhalten ab jetzt keinen Newsletter mehr von uns.</p>
      {/if}
      {#if weitere.length}
        <div class="mb-5 rounded-lg border border-border p-4">
          <p class="mb-2 font-semibold">Sie erhalten noch:</p>
          <ul class="mb-4 text-muted-foreground">
            {#each weitere as name, i (i)}<li class="break-words">{name}</li>{/each}
          </ul>
          <form method="post" onsubmit={(e) => abmelden(e, true)}>
            <Button type="submit" class={knopf} disabled={sendet}>Auch von allen anderen Newslettern abmelden</Button>
          </form>
        </div>
      {/if}
      <p class={absatz}>
        Möchten Sie {newsletter || alleAbgemeldet ? 'später wieder E-Mails von uns' : 'den Newsletter später wieder'} erhalten?
        Dann können Sie sich jederzeit <a class={link} href={`${basis}/anmelden`}>neu anmelden</a>.
      </p>
    {:else if ansicht === 'geschlossen'}
      <p class={absatz}>Hier ist gerade keine Anmeldung möglich.</p>
    {:else if ansicht === 'vormerkung-bestaetigen' || ansicht === 'vormerkung-austragen'}
      {#if tag}<p class={absatz}>{tag}</p>{/if}
      {#if ansicht === 'vormerkung-austragen'}
        <p class={absatz}>Nach dem Austragen bekommen Sie dazu keine Mails mehr. Ein Newsletter-Abo bleibt bestehen.</p>
      {/if}
      <form method="post" class="mt-7" onsubmit={vormerken}>
        <Button type="submit" class={knopf} disabled={sendet}>{ansicht === 'vormerkung-bestaetigen' ? 'Bestätigen' : 'Austragen'}</Button>
      </form>
    {:else if ansicht === 'vormerkung-bestaetigt' || ansicht === 'vormerkung-ausgetragen'}
      <p class={leise}>Sie können diese Seite schließen.</p>
    {:else if ansicht === 'vormerkung-ungueltig'}
      <p class={absatz}>
        {#if vormerkung === 'bestaetigen'}
          Bitte tragen Sie sich auf der Website noch einmal ein.
        {:else}
          Wenn Sie keine Mails mehr möchten, antworten Sie auf die Mail, die Sie bekommen haben.
        {/if}
      </p>
    {:else if ansicht === 'abmeldelink'}
      {@render linkFormular(false)}
    {:else if ansicht === 'abmeldelink-danke'}
      <p class={absatz}>
        Wenn diese Adresse für unseren Newsletter angemeldet ist, haben wir Ihnen eine <span class="whitespace-nowrap">E-Mail</span> mit einem
        Abmelde-Link geschickt. Bitte klicken Sie auf den Link darin.
      </p>
      <p class={leise}>Keine <span class="whitespace-nowrap">E-Mail</span> bekommen? Bitte schauen Sie auch im Spam-Ordner nach.</p>
    {:else if ansicht === 'link-ungueltig'}
      {#if art === 'abmelden'}
        <p class={absatz}>Wir können diesen Abmelde-Link leider nicht zuordnen.</p>
        {@render linkFormular(true)}
      {:else}
        <p class={absatz}>
          Haben Sie Ihre Anmeldung bereits bestätigt? Dann ist alles erledigt und Sie müssen nichts weiter tun.
        </p>
        <p class={absatz}>
          Ansonsten ist der Link abgelaufen {#if fristTage}(er gilt {fristTage} Tage){/if} oder wurde durch eine neuere <span class="whitespace-nowrap">E-Mail</span> ersetzt. Sie können sich
          einfach noch einmal anmelden.
        </p>
        <p><Button href={`${basis}/anmelden`} class={knopf}>Zur Anmeldung</Button></p>
      {/if}
    {:else if ansicht === 'zuviele' && zuvieleBei === 'abmeldelink'}
      <p class={absatz}>
        {retryHour ? 'Zurzeit gehen zu viele Anfragen ein.' : 'Von Ihrem Internetanschluss kamen gerade sehr viele Anfragen.'} Bitte versuchen Sie es in {retryHour ? 'einer Stunde' : 'einer Minute'} erneut.
      </p>
      <p><Button href={`${basis}/abmelden`} class={knopf}>Zurück zum Formular</Button></p>
    {:else if ansicht === 'zuviele'}
      <p class={absatz}>
        {retryHour ? 'Zurzeit gehen zu viele Anmeldungen ein. Ihre Adresse wurde noch nicht eingetragen.' : 'Von Ihrem Internetanschluss kamen gerade sehr viele Anmeldungen.'} Bitte versuchen Sie es in {retryHour ? 'einer Stunde' : 'einer Minute'} erneut.
      </p>
      <p><Button href={`${basis}/anmelden`} class={knopf}>Zur Anmeldung</Button></p>
    {:else if ansicht === 'stoerung'}
      <p class={absatz}>Gerade gibt es eine Störung bei uns. Bitte versuchen Sie es später noch einmal.</p>
      {#if !vormerkung}<p><Button href={`${basis}/anmelden`} class={knopf}>Zur Anmeldung</Button></p>{/if}
    {:else if ansicht === 'unbekannt'}
      <p class={absatz}>
        Diese Seite gibt es leider nicht. Bitte prüfen Sie die Adresse oder melden Sie sich hier für unseren Newsletter
        an.
      </p>
      <p><Button href={`${basis}/anmelden`} class={knopf}>Zur Anmeldung</Button></p>
    {/if}

    {#if ansicht !== 'laden' && rechtliches.length}
      <nav aria-label="Rechtliches" class="mt-8 flex flex-wrap gap-x-6 gap-y-1 border-t border-border pt-3 text-[0.975rem]">
        {#each rechtliches as l (l.name)}
          <!-- Neuer Tab: die eingetragene Adresse im Formular bleibt stehen. -->
          <a class={`${link} inline-block py-1`} href={l.adresse} target="_blank" rel="noopener">{l.name}</a>
        {/each}
      </nav>
    {/if}
  </Card>
</main>
