<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, fassung, href, oderStrich, sitzungLaden } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Assign from '../Assign.svelte';
  import LinkAddressCard, { type LinkAddress } from '../LinkAddressCard.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import MailSchalter from '../MailSchalter.svelte';
  import Meldung from '../Meldung.svelte';
  import NewsletterNames from '../NewsletterNames.svelte';

  type Eigene = Record<
    'akzentfarbe' | 'ueberschrift' | 'einleitung' | 'knopf' | 'thema' | 'datenschutz_url' | 'impressum_url' | 'rueckmeldung_an' | 'pruefadressen',
    string | null
  >;
  type Daten = {
    absender: string;
    einwilligung_version: string;
    bestaetigungsmail: boolean;
    texte: { ueberschrift: string; einleitung: string; knopf: string; thema: string };
    versuche: number;
    rueckmeldung_an: number;
    kunde: {
      name: string;
      anmeldeseite: string;
      akzentfarbe: string;
      datenschutz_url: string | null;
      impressum_url: string | null;
      website: boolean;
      turnstile: boolean;
      turnstile_site_key: string | null;
    };
    link_address: LinkAddress;
    /** Those this person may rename. */
    newsletters: { id: number; name: string }[];
    /** Nur mit dem Recht, sie zu ändern. */
    eigene?: Eigene;
  };
  // Beispielwerte für den Platzhalter (Laden.svelte): nur die Länge zählt, sie erscheinen nie als Text. Gewählt wie die
  // Werte einer frischen Einrichtung (nur Name als Absender, Bericht aus, Website nicht angebunden), damit die Zeilen
  // so umbrechen wie später im Inhalt.
  const BEISPIEL: Daten = {
    absender: 'Beispielpraxis',
    einwilligung_version: '2026-12',
    bestaetigungsmail: true,
    texte: { ueberschrift: '', einleitung: '', knopf: '', thema: '' },
    versuche: 4,
    rueckmeldung_an: 0,
    kunde: { name: 'Beispielpraxis', anmeldeseite: 'https://newsletter.beispielpraxis.example.test/anmeldung', akzentfarbe: '#0054a3', datenschutz_url: null, impressum_url: null, website: false, turnstile: false, turnstile_site_key: null },
    link_address: { mode: 'system', host: null, url: '', system_url: '', system_host: '', earlier_hosts: [], website_url: null, website_key: false },
    newsletters: [],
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
    rueckmeldung_an: '',
    pruefadressen: '',
  });
  let mailAn = $state(true);
  let turnstile = $state('');
  let siteKey = $state('');
  // The bot check needs both halves; without them the sign-up page refuses entries while the mail is off.
  const botCheckReady = $derived(!!siteKey.trim() && (!!turnstile.trim() || !!d?.kunde.turnstile));

  // Das Auswahlfeld kennt nur #rrggbb; sonst zeigt es die geltende Farbe.
  const wahlfarbe = $derived(/^#[0-9a-f]{6}$/i.test(f.akzentfarbe) ? f.akzentfarbe : (d?.kunde.akzentfarbe ?? '#000000'));
  // Der Server nennt das Feld am Anfang der Meldung; so steht sie auch dort.
  const feldfehler = (name: string) => (meldung?.art === 'fehler' && meldung.text.startsWith(name) ? meldung.text : null);
  const farbfehler = $derived(feldfehler('Akzentfarbe'));
  const datenschutzfehler = $derived(feldfehler('Datenschutz'));
  const impressumfehler = $derived(feldfehler('Impressum'));

  // keepForm: the address card below saved something of its own; what is typed above and not yet saved stays.
  async function laden(keepForm = false) {
    fehler = null;
    const r = await anfrage<Daten>('GET', 'einstellungen');
    if (r.status !== 200) {
      fehler = r.fehler;
      return;
    }
    d = r.daten;
    if (keepForm) return;
    for (const k of Object.keys(f) as (keyof Eigene)[]) f[k] = r.daten.eigene?.[k] ?? '';
    turnstile = '';
    siteKey = r.daten.kunde.turnstile_site_key ?? '';
    mailAn = r.daten.bestaetigungsmail;
  }
  onMount(() => void laden());

  async function senden(inhalt: Record<string, string | boolean>, ok: string) {
    laeuft = true;
    meldung = null;
    const r = await anfrage('POST', 'einstellungen', inhalt);
    laeuft = false;
    if (r.status === 200) {
      meldung = { art: 'ok', text: ok };
      await Promise.all([laden(), sitzungLaden()]);
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  function speichern(e: SubmitEvent) {
    e.preventDefault();
    // Das Geheimnis nur mitschicken, wenn neu eingegeben: leer heißt hier „bleibt“.
    const geheim: Record<string, string> = {};
    if (turnstile.trim()) geheim.turnstile_secret = turnstile.trim();
    void senden({ ...f, ...geheim, turnstile_site_key: siteKey.trim(), bestaetigungsmail: mailAn }, 'Gespeichert.');
  }
</script>

{#snippet karten(d: Daten)}
    <!-- Beschriftung über dem Wert, Wert in einer Zeile (abgeschnitten, vollständig im Tooltip): Wie lang Name, Absender
         und Adresse sind, weiß der Platzhalter vorher nicht; so hängt die Höhe nicht davon ab. -->
    <section class="rounded-xl border p-5" aria-labelledby="absender">
      <h2 id="absender" class="text-base">Absender und Anmeldeseite</h2>
      <dl class="m-0 text-sm [&>dd]:m-0 [&>dd]:mb-3 [&>dd:last-child]:mb-0 [&>dd]:min-h-5">
        <dt class="text-muted-foreground">Kunde</dt><dd class="truncate" title={d.kunde.name}><span class="laden-wert">{d.kunde.name}</span></dd>
        <dt class="text-muted-foreground">Absender (Standard-Mailserver)</dt><dd class="truncate" title={d.absender}><span class="laden-wert">{oderStrich(d.absender)}</span></dd>
        <dt class="text-muted-foreground">Anmeldeseite</dt><dd class="truncate" title={d.kunde.anmeldeseite}><a class="laden-wert" href={d.kunde.anmeldeseite} target="_blank" rel="noopener">{d.kunde.anmeldeseite}</a></dd>
        <dt class="text-muted-foreground">Akzentfarbe</dt>
        <dd class="flex items-center gap-2"><span class="inline-block size-4 rounded border" style:background-color={d.kunde.akzentfarbe} aria-hidden="true"></span><span>Farbcode <span class="laden-wert">{d.kunde.akzentfarbe}</span></span></dd>
        <dt class="text-muted-foreground">Einwilligungstext</dt><dd><span class="laden-wert">{fassung(d.einwilligung_version)}</span><span class="block text-xs text-muted-foreground">Der Text ist Teil des Programms; ändert er sich in einer neuen Fassung, zählt der Stand mit hoch. Jede Anmeldung speichert den Stand, dem zugestimmt wurde.</span></dd>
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
    Absender, Postfach und Versandgrenzen stehen je Mailserver{#if app.darf('mailserver.verwalten')}: <a href={href('/mailserver')}>zu den Mailservern</a>{:else}{' '}unter „Mailserver“ (dafür braucht es das Recht, Mailserver einzurichten){/if}.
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

    {#if d.newsletters.length > 0}
      <NewsletterNames newsletters={d.newsletters} saved={() => laden(true)} />
    {/if}

    {#if !d.eigene}
      <section class="rounded-xl border p-5 lg:col-span-2" aria-labelledby="texte">
        <h2 id="texte" class="text-base">Texte der Anmeldeseite</h2>
        <dl class="m-0 grid gap-3 text-sm sm:grid-cols-[12rem_1fr]">
          <dt class="text-muted-foreground">Überschrift</dt><dd class="m-0">{oderStrich(d.texte.ueberschrift)}</dd>
          <dt class="text-muted-foreground">Einleitung</dt><dd class="m-0 whitespace-pre-wrap">{oderStrich(d.texte.einleitung)}</dd>
          <dt class="text-muted-foreground">Knopf</dt><dd class="m-0">{oderStrich(d.texte.knopf)}</dd>
          <dt class="text-muted-foreground">Thema</dt><dd class="m-0">{oderStrich(d.texte.thema)}</dd>
          <dt class="text-muted-foreground">Bestätigungs-Mail</dt><dd class="m-0">{d.bestaetigungsmail ? 'An: Anmeldungen gelten erst nach dem Klick in der Mail.' : 'Aus: Anmeldungen gelten sofort, ohne Mail.'}</dd>
          <dt class="text-muted-foreground">Datenschutzerklärung</dt><dd class="m-0 [overflow-wrap:anywhere]">{oderStrich(d.kunde.datenschutz_url ?? '')}</dd>
          <dt class="text-muted-foreground">Impressum</dt><dd class="m-0 [overflow-wrap:anywhere]">{oderStrich(d.kunde.impressum_url ?? '')}</dd>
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
            id="bestaetigungsmail"
            bind:an={mailAn}
            wenn_an="Wer sich anmeldet, bekommt eine E-Mail und ist erst nach dem Klick darin angemeldet. Gilt für die Anmeldeseite und das Formular der Website."
            wenn_aus="Wer sich anmeldet, ist sofort angemeldet. Es geht keine Mail raus, auch keine Begrüßung. Zeitpunkt, IP-Adresse und Fassung der Einwilligung werden weiter gespeichert; dass die Adresse der Person gehört, ist aber nicht nachgewiesen. Wer sich früher abgemeldet hat, bekommt weiterhin die Bestätigungs-Mail."
          />
          {#if !mailAn}
            <Meldung art="warnung">
              Ohne Bestätigungs-Mail kann jeder fremde Adressen eintragen. Deshalb braucht die Anmeldeseite dann die Sicherheitsprüfung von Cloudflare Turnstile.
              {#if !botCheckReady}<strong>Sie ist noch nicht eingerichtet: Die Anmeldeseite nimmt so keine Anmeldungen an.</strong> Tragen Sie weiter unten bei „Sicherheitsprüfung“ beide Schlüssel ein.{/if}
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
          <Feld id="einleitung" titel="Einleitung">
            <Textarea id="einleitung" rows={3} placeholder={d.texte.einleitung} bind:value={f.einleitung} />
          </Feld>
          <div class="grid gap-4 sm:grid-cols-2">
            <Feld id="knopf" titel="Knopf">
              <Input id="knopf" autocomplete="off" placeholder={d.texte.knopf} bind:value={f.knopf} />
            </Feld>
            <Feld id="thema" titel="Thema" hinweis={`Steht nicht auf der Anmeldeseite, sondern nach der Bestätigung (Seite und Willkommens-Mail): „… erhalten Sie unseren Newsletter mit ${f.thema.trim() || d.texte.thema || '…'}.“`}>
              <Input id="thema" autocomplete="off" placeholder={d.texte.thema} bind:value={f.thema} />
            </Feld>
          </div>
          <Feld id="datenschutz" titel="Link zur Datenschutzerklärung" hinweis="Link unten auf der Anmeldeseite und den Seiten zum Bestätigen und Abmelden. Leer: kein Link." fehler={datenschutzfehler}>
            <Input id="datenschutz" type="url" autocomplete="off" placeholder="https://" bind:value={f.datenschutz_url} aria-invalid={datenschutzfehler ? 'true' : undefined} />
          </Feld>
          <Feld id="impressum" titel="Link zum Impressum" hinweis="Steht an derselben Stelle. Leer: kein Link." fehler={impressumfehler}>
            <Input id="impressum" type="url" autocomplete="off" placeholder="https://" bind:value={f.impressum_url} aria-invalid={impressumfehler ? 'true' : undefined} />
          </Feld>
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
            <h2 id="website" class="text-base">Website und Sicherheitsprüfung</h2>
            <p class="m-0 text-sm text-muted-foreground">Den Schlüssel für die PHP-Bibliothek braucht nur eine Website, die sie benutzt. Die Sicherheitsprüfung (Cloudflare Turnstile) gilt auch für die Anmeldeseite, wenn die Bestätigungs-Mail aus ist. Den Schlüssel dafür gibt es als Datei: unten unter „Adresse in E-Mails“, Weg „Über Ihre Website (SDK)“, Knopf „Schlüsseldatei erzeugen“.</p>
          </div>
          <p class="m-0 text-sm">{d.kunde.website ? 'Ein Schlüssel ist eingerichtet.' : 'Noch kein Schlüssel eingerichtet.'}</p>
          <Feld id="turnstile" titel="Turnstile-Geheimnis" hinweis="Der geheime Schlüssel aus Cloudflare Turnstile. Wird verschlüsselt gespeichert und nie wieder angezeigt.">
            <Input id="turnstile" type="password" autocomplete="new-password" placeholder={d.kunde.turnstile ? 'hinterlegt – leer = unverändert' : ''} bind:value={turnstile} />
          </Feld>
          <Feld id="turnstile-site-key" titel="Turnstile-Websiteschlüssel" hinweis="Der öffentliche Schlüssel aus Cloudflare Turnstile. Gebraucht für die Anmeldeseite ohne Bestätigungs-Mail.">
            <Input id="turnstile-site-key" autocomplete="off" maxlength={100} bind:value={siteKey} />
          </Feld>
          {#if d.kunde.website || d.kunde.turnstile}
            <div class="flex flex-wrap items-start gap-2">
              <Button type="button" variant="outline" size="sm" class="min-h-9" disabled={laeuft} onclick={() => senden({ website_schluessel: '', turnstile_secret: '' }, 'Die Anbindung der Website ist entfernt.')}>Anbindung entfernen</Button>
              {#if d.kunde.website}<Assign type="website_connection" what={`Website-Anbindung von „${d.kunde.name}“`} ariaLabel="Website-Anbindung einem anderen Kunden zuweisen" ondone={() => laden(true)} />{/if}
            </div>
          {/if}
        </section>

        {#if meldung}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
        <div class="flex flex-wrap items-center gap-3"><Button type="submit" disabled={laeuft}>Speichern</Button><span class="text-sm text-muted-foreground">Speichert nur die Felder oberhalb (Anmeldeseite, Bericht- und Test-Adressen, Website-Anbindung). Die Karte „Adresse in E-Mails“ darunter hat einen eigenen Knopf.</span></div>
      </form>
    {/if}
    <LinkAddressCard value={d.link_address} editable={!!d.eigene} saved={() => laden(true)} />
    {#if app.darf('superadmin')}
      <section class="grid content-start gap-3 rounded-xl border p-5 lg:col-span-2" aria-labelledby="zuweisen">
        <div>
          <h2 id="zuweisen" class="text-base">Anderem Kunden zuweisen</h2>
          <p class="m-0 text-sm text-muted-foreground">Nur für die Verwaltung aller Kunden. Sie sehen zuerst, was mitgeht.</p>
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
