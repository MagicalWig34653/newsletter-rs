<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, fassung, href, leave, oderStrich, sitzungLaden } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Assign from '../Assign.svelte';
  import LinkAddressCard, { type LinkAddress } from '../LinkAddressCard.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import MailSchalter from '../MailSchalter.svelte';
  import Meldung from '../Meldung.svelte';
  import SymbolCard from '../SymbolCard.svelte';

  type Eigene = Record<
    'akzentfarbe' | 'ueberschrift' | 'einleitung' | 'knopf' | 'thema' | 'datenschutz_url' | 'impressum_url' | 'contact_name' | 'contact_street' | 'contact_city' | 'contact_phone' | 'contact_email' | 'contact_website' | 'logo_media_id' | 'share_title' | 'share_description' | 'share_media_id' | 'rueckmeldung_an' | 'pruefadressen',
    string | null
  >;
  type LinkPreview = {
    title: string;
    default_title: string;
    description: string | null;
    image: { src: string; large: boolean } | null;
    domain: string;
  };
  type Daten = {
    absender: string;
    einwilligung_version: string;
    /** The sentence next to the checkbox of the signup page. */
    consent_text: string;
    bestaetigungsmail: boolean;
    /** Key of the standard newsletter's confirmation mail (page „Anmelde-Mails“). */
    confirm_mail: string | null;
    texte: { ueberschrift: string; einleitung: string; knopf: string; thema: string };
    versuche: number;
    rueckmeldung_an: number;
    kunde: {
      name: string;
      anmeldeseite: string;
      signup_page: boolean;
      akzentfarbe: string;
      datenschutz_url: string | null;
      impressum_url: string | null;
    contact?: Record<string, string>;
      website: boolean;
    };
    link_address: LinkAddress;
    /** Nur mit dem Recht, sie zu ändern. */
    eigene?: Eigene & { symbol_media_id: number | null };
    /** Path the reader pages live below (`/c/<key>`, empty for the first newsletter). */
    symbol_prefix: string;
    logo_choices?: { id: number; name: string; width: number; src: string }[];
    link_preview: LinkPreview;
  };
  // Contact details in the footer of system mails and reader pages (API keys `contact_*`).
  const CONTACT = [
    ['contact_name', 'Name oder Einrichtung', 'text', 'organization'],
    ['contact_street', 'Straße und Hausnummer', 'text', 'street-address'],
    ['contact_city', 'PLZ und Ort', 'text', 'off'],
    ['contact_phone', 'Telefon', 'tel', 'tel'],
    ['contact_email', 'E-Mail', 'email', 'email'],
    ['contact_website', 'Website', 'url', 'url'],
  ] as const;
  const contactLines = (x: Daten) => Object.values(x.kunde.contact ?? {}).filter(Boolean);
  // Beispielwerte für den Platzhalter (Laden.svelte): nur die Länge zählt, sie erscheinen nie als Text. Gewählt wie die
  // Werte einer frischen Einrichtung (nur Name als Absender, Bericht aus, Website nicht angebunden), damit die Zeilen
  // so umbrechen wie später im Inhalt.
  const BEISPIEL: Daten = {
    symbol_prefix: '',
    absender: 'Beispielpraxis',
    einwilligung_version: '2026-12',
    consent_text: 'Ich möchte den Newsletter von Beispielpraxis per E-Mail erhalten. Die Abmeldung ist jederzeit über den Link in jeder E-Mail möglich.',
    bestaetigungsmail: true,
    confirm_mail: null,
    texte: { ueberschrift: '', einleitung: '', knopf: '', thema: '' },
    versuche: 4,
    rueckmeldung_an: 0,
    kunde: { name: 'Beispielpraxis', anmeldeseite: 'https://newsletter.beispielpraxis.example.test/anmeldung', signup_page: true, akzentfarbe: '#0054a3', datenschutz_url: null, impressum_url: null, contact: {}, website: false },
    link_preview: { title: 'Beispielpraxis', default_title: 'Beispielpraxis', description: null, image: null, domain: 'newsletter.beispielpraxis.example.test' },
    link_address: { mode: 'system', host: null, url: '', system_url: '', system_host: '', earlier_hosts: [], website_url: null, website_key: false },
  };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);
  let f = $state<Record<keyof Eigene, string>>({
    akzentfarbe: '',
    ueberschrift: '',
    einleitung: '',
    knopf: '',
    thema: '',
    datenschutz_url: '',
    impressum_url: '',
    contact_name: '',
    contact_street: '',
    contact_city: '',
    contact_phone: '',
    contact_email: '',
    contact_website: '',
    logo_media_id: '',
    share_title: '',
    share_description: '',
    share_media_id: '',
    rueckmeldung_an: '',
    pruefadressen: '',
  });
  let mailAn = $state(true);
  let signupPage = $state(true);

  // The preview follows what is typed, before it is saved; without an own image the logo stands in.
  function typedPreview(x: Daten): LinkPreview {
    const own = x.logo_choices?.find((m) => String(m.id) === f.share_media_id);
    const logo = x.logo_choices?.find((m) => String(m.id) === f.logo_media_id);
    const picture = own ?? logo;
    return {
      ...x.link_preview,
      title: f.share_title.trim() || x.link_preview.default_title,
      description: f.share_description.trim() || null,
      image: picture ? { src: picture.src, large: !!own && own.width >= 600 } : null,
    };
  }

  // Das Auswahlfeld kennt nur #rrggbb; sonst zeigt es die geltende Farbe.
  const wahlfarbe = $derived(/^#[0-9a-f]{6}$/i.test(f.akzentfarbe) ? f.akzentfarbe : (d?.kunde.akzentfarbe ?? '#000000'));
  // Der Server nennt das Feld am Anfang der Meldung; so steht sie auch dort.
  /** Address of the confirmation mail's text, for people who may change it. */
  const mailLink = (x: Daten) => (x.confirm_mail && app.darf('newsletter.verwalten') ? href(`/reader-mails/${x.confirm_mail}`) : null);
  const feldfehler = (name: string) => (meldung?.art === 'fehler' && meldung.text.startsWith(name) ? meldung.text : null);
  const farbfehler = $derived(feldfehler('Akzentfarbe'));
  const datenschutzfehler = $derived(feldfehler('Datenschutz'));
  const impressumfehler = $derived(feldfehler('Impressum'));

  // keepForm: the address card below saved something of its own; what is typed above and not yet saved stays.
  async function laden(keepForm = false) {
    fehler = null;
    const r = await anfrage<Daten>('GET', 'settings');
    if (r.status !== 200) {
      fehler = r.fehler;
      return;
    }
    d = r.daten;
    if (keepForm) return;
    for (const k of Object.keys(f) as (keyof Eigene)[]) f[k] = String(r.daten.eigene?.[k] ?? '');
    mailAn = r.daten.bestaetigungsmail;
    signupPage = r.daten.kunde.signup_page;
  }
  onMount(() => void laden());

  // The two switches take effect only after saving; say so right below them and ask before leaving with a changed one.
  const switchesChanged = $derived(!!d && (signupPage !== d.kunde.signup_page || mailAn !== d.bestaetigungsmail));
  const leaveQuestion = () => !switchesChanged || confirm('Die Änderung an den Schaltern ist noch nicht gespeichert. Trotzdem verlassen?');
  onMount(() => {
    leave.ask = leaveQuestion;
  });
  onDestroy(() => {
    if (leave.ask === leaveQuestion) leave.ask = null;
  });

  async function senden(inhalt: Record<string, string | boolean>, ok: string) {
    laeuft = true;
    meldung = null;
    const r = await anfrage('POST', 'settings', inhalt);
    laeuft = false;
    if (r.status === 200) {
      meldung = { art: 'ok', text: ok };
      await Promise.all([laden(), sitzungLaden()]);
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  function speichern(e: SubmitEvent) {
    e.preventDefault();
    void senden({ ...f, bestaetigungsmail: mailAn, signup_page: signupPage }, 'Gespeichert.');
  }
</script>

{#snippet shared(p: LinkPreview)}
  <figure class="m-0 grid max-w-md gap-1" data-testid="link-preview">
    <figcaption class="text-sm text-muted-foreground">So etwa sieht ein geteilter Link aus:</figcaption>
    <div class="overflow-hidden rounded-xl border bg-muted {p.image && !p.image.large ? 'grid grid-cols-[5rem_1fr] items-center gap-3 p-3' : ''}">
      {#if p.image}
        <img class={p.image.large ? 'block aspect-[1.91/1] w-full bg-white object-cover' : 'block size-20 rounded-md bg-white object-contain p-1'} src={p.image.src} alt="Bild der Vorschau" />
      {/if}
      <div class="min-w-0 {p.image && !p.image.large ? '' : 'p-3'}">
        <p class="m-0 truncate text-xs text-muted-foreground">{p.domain}</p>
        <p class="m-0 line-clamp-2 font-semibold [overflow-wrap:anywhere]" data-testid="link-preview-title">{p.title}</p>
        {#if p.description}<p class="m-0 line-clamp-2 text-sm [overflow-wrap:anywhere]" data-testid="link-preview-description">{p.description}</p>{/if}
      </div>
    </div>
  </figure>
{/snippet}

{#snippet karten(d: Daten)}
    <!-- Beschriftung über dem Wert, Wert in einer Zeile (abgeschnitten, vollständig im Tooltip): Wie lang Name, Absender
         und Adresse sind, weiß der Platzhalter vorher nicht; so hängt die Höhe nicht davon ab. -->
    <section class="rounded-xl border p-5" aria-labelledby="absender">
      <h2 id="absender" class="text-base">Absender und Anmeldeseite</h2>
      <dl class="m-0 text-sm [&>dd]:m-0 [&>dd]:mb-3 [&>dd:last-child]:mb-0 [&>dd]:min-h-5">
        <dt class="text-muted-foreground">Newsletter</dt><dd class="truncate" title={d.kunde.name}><span class="laden-wert">{d.kunde.name}</span></dd>
        <dt class="text-muted-foreground">Absender</dt><dd class="truncate" title={d.absender}><span class="laden-wert">{oderStrich(d.absender)}</span></dd>
        <dt class="text-muted-foreground">Anmeldeseite</dt><dd class="truncate" title={d.kunde.signup_page ? d.kunde.anmeldeseite : undefined}>{#if d.kunde.signup_page}<a class="laden-wert" href={d.kunde.anmeldeseite} target="_blank" rel="noopener">{d.kunde.anmeldeseite}</a>{:else}<span class="laden-wert">ausgeschaltet</span>{/if}</dd>
        <dt class="text-muted-foreground">Akzentfarbe</dt>
        <dd class="flex items-center gap-2"><span class="inline-block size-4 rounded border" style:background-color={d.kunde.akzentfarbe} aria-hidden="true"></span><span>Farbcode <span class="laden-wert">{d.kunde.akzentfarbe}</span></span></dd>
        <dt class="text-muted-foreground">Einwilligungstext</dt><dd><span class="laden-wert block break-words" data-testid="consent-text">{d.consent_text}</span><span class="block text-xs text-muted-foreground">Steht neben dem Häkchen der Anmeldeseite. <span class="laden-wert">{fassung(d.einwilligung_version)}</span>. Der Satz ist Teil des Programms und lässt sich nicht ändern. Jede Anmeldung speichert den Stand, dem zugestimmt wurde.</span></dd>
      </dl>
    </section>
    <section class="rounded-xl border p-5" aria-labelledby="grenzen">
      <h2 id="grenzen" class="text-base">Versand</h2>
      <dl class="m-0 text-sm [&>dd]:m-0 [&>dd]:mb-3 [&>dd:last-child]:mb-0 [&>dd]:min-h-5">
        <dt class="text-muted-foreground">Zustellversuche je Mail</dt><dd><span class="laden-wert">{d.versuche}</span></dd>
        <dt class="text-muted-foreground">Bericht per E-Mail nach dem Versand</dt><dd><span class="laden-wert">{d.rueckmeldung_an === 0 ? 'aus' : `an ${d.rueckmeldung_an} ${d.rueckmeldung_an === 1 ? 'Adresse' : 'Adressen'}`}</span><span class="block text-xs text-muted-foreground">Die Berichte stehen immer auch hier unter „Versände“.</span></dd>
        <dt class="text-muted-foreground">Anbindung der Website</dt><dd><span class="laden-wert">{d.kunde.website ? 'eingerichtet' : 'nicht eingerichtet'}</span></dd>
      </dl>
    </section>

{/snippet}

<!-- Der Text hängt nicht von den geladenen Daten ab: Sonst würde er nach dem Laden länger und der Inhalt spränge nach unten. -->
<Kopf titel="Einstellungen" text="Anmeldeseite und Versand. Zugangsdaten erscheinen hier nie." />

<div class="mb-4">
  <Meldung art="info">
    Absender, Postfach und Versandgrenzen stehen je Mailserver{#if app.darf('mailserver.verwalten')}: <a href={href('/mail-servers')}>zu den Mailservern</a>{:else}{' '}unter „Mailserver“ (dafür braucht es das Recht, Mailserver einzurichten){/if}.
  </Meldung>
</div>

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !d}
  <Laden form="formular">
    <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">{@render karten(BEISPIEL)}</div>
  </Laden>
{:else}
  <div class="inhalt-ein grid grid-cols-1 gap-4 lg:grid-cols-2">
    {@render karten(d)}

    {#if !d.eigene}
      <section class="rounded-xl border p-5 lg:col-span-2" aria-labelledby="texte">
        <h2 id="texte" class="text-base">Texte der Anmeldeseite</h2>
        <dl class="m-0 grid gap-3 text-sm sm:grid-cols-[12rem_1fr]">
          <dt class="text-muted-foreground">Überschrift</dt><dd class="m-0">{oderStrich(d.texte.ueberschrift)}</dd>
          <dt class="text-muted-foreground">Einleitung</dt><dd class="m-0 line-clamp-4 break-words whitespace-pre-line" title={d.texte.einleitung}>{oderStrich(d.texte.einleitung)}</dd>
          <dt class="text-muted-foreground">Knopf</dt><dd class="m-0">{oderStrich(d.texte.knopf)}</dd>
          <dt class="text-muted-foreground">Thema</dt><dd class="m-0">{oderStrich(d.texte.thema)}</dd>
          <dt class="text-muted-foreground">Anmeldeseite</dt><dd class="m-0">{d.kunde.signup_page ? 'An: Unter der Adresse oben kann man sich anmelden.' : 'Aus: Die Adresse zeigt nur „Diese Seite gibt es nicht“.'}</dd>
          <dt class="text-muted-foreground">Bestätigungs-Mail</dt><dd class="m-0">{d.bestaetigungsmail ? 'An: Anmeldungen gelten erst nach dem Klick in der Mail.' : 'Aus: Anmeldungen gelten sofort, ohne Mail.'}{#if mailLink(d)} <a class="underline underline-offset-2" href={mailLink(d)}>Text der Mail ansehen</a>{/if}</dd>
          <dt class="text-muted-foreground">Datenschutzerklärung</dt><dd class="m-0 [overflow-wrap:anywhere]">{oderStrich(d.kunde.datenschutz_url ?? '')}</dd>
          <dt class="text-muted-foreground">Impressum</dt><dd class="m-0 [overflow-wrap:anywhere]">{oderStrich(d.kunde.impressum_url ?? '')}</dd>
          <dt class="text-muted-foreground">Vorschau beim Teilen</dt><dd class="m-0">{@render shared(d.link_preview)}</dd>
          <dt class="text-muted-foreground">Kontaktdaten</dt><dd class="m-0 [overflow-wrap:anywhere]">{#each contactLines(d) as line}<span class="block">{line}</span>{:else}{oderStrich('')}{/each}</dd>
        </dl>
      </section>
    {:else}
      <form class="grid gap-4 lg:col-span-2" onsubmit={speichern} novalidate>
        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="aendern">
          <div>
            <h2 id="aendern" class="text-base">Anmeldeseite ändern</h2>
            <p class="m-0 text-sm text-muted-foreground">Ein leeres Feld nimmt die Vorgabe.</p>
          </div>
          <MailSchalter
            id="signup-page"
            title="Anmeldeseite"
            bind:an={signupPage}
            wenn_an="Unter der Adresse oben kann man sich anmelden."
            wenn_aus="Die Adresse zeigt nur „Diese Seite gibt es nicht“. Anmelden kann man sich weiter über Ihre Formulare; Links zum Bestätigen und Abmelden in E-Mails funktionieren wie bisher. Prüfen Sie vorher, ob Ihre Website noch auf die Anmeldeseite verlinkt."
          />
          <MailSchalter
            id="bestaetigungsmail"
            bind:an={mailAn}
            wenn_an="Wer sich anmeldet, bekommt eine E-Mail und ist erst nach dem Klick darin angemeldet. Gilt für die Anmeldeseite und das Formular der Website."
            wenn_aus="Wer sich anmeldet, ist sofort angemeldet. Es geht keine Mail raus, auch keine Begrüßung. Zeitpunkt, IP-Adresse und Fassung der Einwilligung werden weiter gespeichert; dass die Adresse der Person gehört, ist aber nicht nachgewiesen. Wer sich früher abgemeldet hat, bekommt weiterhin die Bestätigungs-Mail."
          />
          {#if switchesChanged}
            <div id="switches-unsaved" class="flex flex-wrap items-center gap-3 rounded-lg border border-amber-500/60 bg-amber-500/10 p-3 text-sm" role="status">
              <span class="min-w-0 flex-1">Noch nicht gespeichert: Die Änderung gilt erst, wenn Sie sie übernehmen oder unten auf „Speichern“ drücken.</span>
              <Button type="submit" size="sm" disabled={laeuft}>Übernehmen</Button>
            </div>
          {/if}
          {#if mailLink(d)}<a class="-mt-2 self-start text-sm underline underline-offset-2" href={mailLink(d)}>Text der Bestätigungs-Mail bearbeiten</a>{/if}
          {#if !mailAn}
            <Meldung art="warnung">
              Ohne Bestätigungs-Mail braucht die Anmeldeseite eine bestandene Sicherheitsprüfung.
              Schalten Sie diese für jede verwendete Adresse unter
              <a class="underline underline-offset-2" href={href('/bot-protection')}>Schutz vor Bots</a> (Reiter „Formulare und Seiten“)
              ein. Bis dahin werden dort Anmeldungen abgewiesen.
            </Meldung>
          {/if}
          <Feld id="farbe" titel="Akzentfarbe" hinweis="Farbe der Knöpfe und Verweise. Im Farbfeld wählen oder als Code eintragen, z. B. #0054a3." fehler={farbfehler}>
            <div class="flex items-center gap-2">
              <input type="color" class="h-10 w-14 shrink-0 cursor-pointer rounded-md border bg-background p-1" aria-label="Farbe wählen" value={wahlfarbe} oninput={(e) => (f.akzentfarbe = e.currentTarget.value)} />
              <Input id="farbe" autocomplete="off" placeholder={d.kunde.akzentfarbe} bind:value={f.akzentfarbe} aria-invalid={farbfehler ? 'true' : undefined} />
            </div>
          </Feld>
          <Feld id="ueberschrift" titel="Überschrift">
            <Input id="ueberschrift" autocomplete="off" placeholder={d.texte.ueberschrift} bind:value={f.ueberschrift} />
          </Feld>
          <Feld id="einleitung" titel="Einleitung" hinweis="Bis 1.000 Zeichen. Zeilenumbrüche bleiben als Absätze erhalten.">
            <Textarea id="einleitung" rows={6} maxlength={1000} placeholder={d.texte.einleitung} bind:value={f.einleitung} />
          </Feld>
          <div class="grid gap-4 sm:grid-cols-2">
            <Feld id="knopf" titel="Knopf">
              <Input id="knopf" autocomplete="off" placeholder={d.texte.knopf} bind:value={f.knopf} />
            </Feld>
            <Feld id="thema" titel="Thema" hinweis={`Steht nicht auf der Anmeldeseite, sondern nach der Bestätigung (Seite und Willkommens-Mail): „… erhalten Sie unseren Newsletter mit ${f.thema.trim() || d.texte.thema || '…'}.“`}>
              <Input id="thema" autocomplete="off" placeholder={d.texte.thema} bind:value={f.thema} />
            </Feld>
          </div>
          <Feld id="datenschutz" titel="Link zur Datenschutzerklärung" hinweis="Link unten auf der Anmeldeseite und den Seiten zum Bestätigen und Abmelden, außerdem im Code der Formulare ohne eigene Adresse (nach einer Änderung neu einsetzen). Leer: kein Link." fehler={datenschutzfehler}>
            <Input id="datenschutz" type="url" autocomplete="off" placeholder="https://" bind:value={f.datenschutz_url} aria-invalid={datenschutzfehler ? 'true' : undefined} />
          </Feld>
          <Feld id="impressum" titel="Link zum Impressum" hinweis="Steht an derselben Stelle. Leer: kein Link." fehler={impressumfehler}>
            <Input id="impressum" type="url" autocomplete="off" placeholder="https://" bind:value={f.impressum_url} aria-invalid={impressumfehler ? 'true' : undefined} />
          </Feld>
        </section>

        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="logo">
          <div>
            <h2 id="logo" class="text-base">Logo</h2>
            <p class="m-0 text-sm text-muted-foreground">Steht oben in den E-Mails zum Anmelden und Abmelden und auf den Seiten dazu. Die Bilder kommen aus <a class="underline underline-offset-2" href={href('/media')}>Medien</a>.</p>
          </div>
          <Feld id="logo-image" titel="Bild" fehler={feldfehler('Logo')}>
            <select id="logo-image" class="h-10 w-full rounded-md border bg-background px-3 text-base" bind:value={f.logo_media_id}>
              <option value="">Ohne Logo</option>
              {#each d.logo_choices ?? [] as m (m.id)}<option value={String(m.id)}>{m.name}</option>{/each}
            </select>
          </Feld>
          {#each (d.logo_choices ?? []).filter((m) => String(m.id) === f.logo_media_id) as m (m.id)}
            <img class="max-h-24 max-w-full justify-self-start rounded border bg-white p-2" src={m.src} alt="Gewähltes Logo" />
          {/each}
        </section>

        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="share">
          <div>
            <h2 id="share" class="text-base">Vorschau beim Teilen von Links</h2>
            <p class="m-0 text-sm text-muted-foreground">Das zeigen Messenger und soziale Netze, wenn jemand die Anmeldeseite verschickt. Ohne eigene Angaben: Name und Logo des Newsletters. Seiten hinter persönlichen Links (Bestätigen, Abmelden) zeigen immer nur Name und Logo. Manche Dienste merken sich eine Vorschau einige Tage.</p>
          </div>
          <div class="grid items-start gap-4 lg:grid-cols-2">
            <div class="grid gap-4">
              <Feld id="share-title" titel="Titel" fehler={feldfehler('Titel der Link-Vorschau')}>
                <Input id="share-title" autocomplete="off" maxlength={100} placeholder={d.link_preview.default_title} bind:value={f.share_title} />
              </Feld>
              <Feld id="share-description" titel="Beschreibung" hinweis="Ein bis zwei Sätze, bis 200 Zeichen. Leer: keine Beschreibung." fehler={feldfehler('Beschreibung der Link-Vorschau')}>
                <Textarea id="share-description" rows={3} maxlength={200} bind:value={f.share_description} />
              </Feld>
              <Feld id="share-image" titel="Bild" hinweis="Am besten quer, 1200 × 630 Pixel. Die Bilder kommen aus „Medien“." fehler={feldfehler('Bild der Link-Vorschau')}>
                <select id="share-image" class="h-10 w-full rounded-md border bg-background px-3 text-base" bind:value={f.share_media_id}>
                  <option value="">Wie das Logo</option>
                  {#each d.logo_choices ?? [] as m (m.id)}<option value={String(m.id)}>{m.name}</option>{/each}
                </select>
              </Feld>
            </div>
            {@render shared(typedPreview(d))}
          </div>
        </section>

        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="contact">
          <div>
            <h2 id="contact" class="text-base">Kontaktdaten</h2>
            <p class="m-0 text-sm text-muted-foreground">Stehen unten in den E-Mails zum Anmelden und Abmelden und auf den Seiten dazu. Alles freiwillig: Ein leeres Feld erscheint nicht.</p>
          </div>
          <div class="grid gap-4 sm:grid-cols-2">
            {#each CONTACT as [key, title, type, complete]}
              {@const problem = feldfehler(title)}
              <Feld id={key} titel={title} fehler={problem}>
                <Input id={key} {type} autocomplete={complete} placeholder={type === 'url' ? 'https://' : ''} bind:value={f[key]} aria-invalid={problem ? 'true' : undefined} />
              </Feld>
            {/each}
          </div>
        </section>

        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="adressen">
          <h2 id="adressen" class="m-0 text-base">Adressen</h2>
          <Feld id="rueckmeldung" titel="Bericht nach dem Versand an" hinweis="Mehrere Adressen mit Komma trennen.">
            <Input id="rueckmeldung" autocomplete="off" bind:value={f.rueckmeldung_an} />
          </Feld>
          <Feld id="pruefadressen" titel="Test-Mails des Assistenten an" hinweis="Nur an diese Adressen darf der Assistent Test-Mails schicken.">
            <Input id="pruefadressen" autocomplete="off" bind:value={f.pruefadressen} />
          </Feld>
        </section>

        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="website">
          <div>
            <h2 id="website" class="text-base">Anmeldung über die eigene Website</h2>
            <p class="m-0 text-sm text-muted-foreground">Nur nötig, wenn die Website die PHP-Bibliothek benutzt. Den Schlüssel dafür gibt es als Datei: unten unter „Adresse in E-Mails“, Weg „Über Ihre Website (SDK)“, Knopf „Schlüsseldatei erzeugen“.</p>
          </div>
          <p class="m-0 text-sm">{d.kunde.website ? 'Ein Schlüssel ist eingerichtet.' : 'Noch kein Schlüssel eingerichtet.'}</p>
          {#if d.kunde.website}
            <div class="flex flex-wrap items-start gap-2">
              <Button type="button" variant="outline" size="sm" class="min-h-9" disabled={laeuft} onclick={() => senden({ website_schluessel: '' }, 'Die Anbindung der Website ist entfernt.')}>Anbindung entfernen</Button>
              {#if d.kunde.website}<Assign type="website_connection" what={`Website-Anbindung von „${d.kunde.name}“`} ariaLabel="Website-Anbindung einem anderen Newsletter zuweisen" ondone={() => laden(true)} />{/if}
            </div>
          {/if}
        </section>

        {#if meldung}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
        <div class="flex flex-wrap items-center gap-3"><Button type="submit" disabled={laeuft}>Speichern</Button><span class="text-sm text-muted-foreground">Speichert nur die Felder oberhalb (Anmeldeseite, Logo, Link-Vorschau, Kontaktdaten, Bericht- und Test-Adressen, Website-Anbindung). Das Symbol darunter wird sofort gespeichert, die Karte „Adresse in E-Mails“ hat einen eigenen Knopf.</span></div>
      </form>
    {/if}
    <SymbolCard value={String(d.eigene?.symbol_media_id ?? '')} choices={d.logo_choices ?? []} editable={!!d.eigene} prefix={d.symbol_prefix} saved={() => laden(true)} />
    <LinkAddressCard value={d.link_address} editable={!!d.eigene} saved={() => laden(true)} />
    {#if app.darf('superadmin')}
      <section class="grid content-start gap-3 rounded-xl border p-5 lg:col-span-2" aria-labelledby="zuweisen">
        <div>
          <h2 id="zuweisen" class="text-base">Anderem Newsletter zuweisen</h2>
          <p class="m-0 text-sm text-muted-foreground">Nur für die Verwaltung aller Newsletter. Sie sehen zuerst, was mitgeht.</p>
        </div>
        <div class="flex flex-wrap items-start gap-2">
          <Assign type="newsletter" label="Newsletter zuweisen" what={`Der Newsletter von „${d.kunde.name}“`} ondone={laden} />
          {#if d.link_address.mode === 'subdomain'}
            <Assign type="domain" label="Adresse in E-Mails zuweisen" what={`Die Adresse in E-Mails von „${d.kunde.name}“`} ondone={laden} />
          {/if}
        </div>
      </section>
    {/if}
  </div>
{/if}
