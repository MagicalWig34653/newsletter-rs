<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, fassung, href, oderStrich, sitzungLaden } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Eigene = Record<'akzentfarbe' | 'ueberschrift' | 'einleitung' | 'knopf' | 'thema' | 'einwilligung_version' | 'versuche' | 'rueckmeldung_an' | 'pruefadressen', string | null>;
  type Daten = {
    absender: string;
    einwilligung_version: string;
    texte: { ueberschrift: string; einleitung: string; knopf: string; thema: string };
    versuche: number;
    rueckmeldung_an: number;
    assistent: boolean;
    assistent_moeglich: boolean;
    assistent_adresse: string;
    /** Nur für Superadmins: gilt für alle Kunden. */
    server: { takt_sekunden: number } | null;
    kunde: { name: string; anmeldeseite: string; akzentfarbe: string; website: boolean; turnstile: boolean };
    /** Nur mit dem Recht, sie zu ändern. */
    eigene?: Eigene & { foto_quellen?: string | null };
  };
  const LEER: Record<keyof Eigene, string> = { akzentfarbe: '', ueberschrift: '', einleitung: '', knopf: '', thema: '', einwilligung_version: '', versuche: '', rueckmeldung_an: '', pruefadressen: '' };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);
  let f = $state({ ...LEER });
  let assistent = $state(false);
  let fotoQuellen = $state('');
  let takt = $state('');
  let websiteSchluessel = $state('');
  let turnstile = $state('');

  // Das Auswahlfeld kennt nur #rrggbb; sonst zeigt es die geltende Farbe.
  const wahlfarbe = $derived(/^#[0-9a-f]{6}$/i.test(f.akzentfarbe) ? f.akzentfarbe : (d?.kunde.akzentfarbe ?? '#000000'));
  const feldfehler = (anfang: string) => (meldung?.art === 'fehler' && meldung.text.startsWith(anfang) ? meldung.text : null);
  const farbfehler = $derived(feldfehler('Akzentfarbe'));
  const versuchefehler = $derived(feldfehler('Zustellversuche'));
  const taktfehler = $derived(feldfehler('Versandtakt'));
  const fotofehler = $derived(feldfehler('Foto-Quellen'));
  const angebunden = $derived(!!d && d.kunde.website && d.kunde.turnstile);

  async function laden() {
    const r = await anfrage<Daten>('GET', 'einstellungen');
    if (r.status !== 200) {
      fehler = r.fehler;
      return;
    }
    d = r.daten;
    for (const k of Object.keys(LEER) as (keyof Eigene)[]) f[k] = r.daten.eigene?.[k] ?? '';
    assistent = r.daten.assistent;
    fotoQuellen = r.daten.eigene?.foto_quellen ?? '';
    takt = r.daten.server ? String(r.daten.server.takt_sekunden) : '';
    websiteSchluessel = '';
    turnstile = '';
  }
  onMount(laden);

  async function senden(inhalt: Record<string, string>, ok: string) {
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
    const inhalt: Record<string, string> = { ...f, assistent: assistent ? 'an' : 'aus' };
    // Geheimnisse nur mitschicken, wenn neu eingegeben: leer heißt hier „bleibt“.
    if (websiteSchluessel.trim()) inhalt.website_schluessel = websiteSchluessel.trim();
    if (turnstile.trim()) inhalt.turnstile_secret = turnstile.trim();
    // Server-Angaben nur von Superadmins.
    if (d?.server) {
      inhalt.foto_quellen = fotoQuellen;
      if (takt !== String(d.server.takt_sekunden)) inhalt.takt_sekunden = takt;
    }
    void senden(inhalt, 'Gespeichert.');
  }
</script>

<Kopf titel="Einstellungen" text={d ? `Anmeldeseite, Versand und Assistent von ${d.kunde.name}. Zugangsdaten erscheinen hier nie.` : 'Anmeldeseite, Versand und Assistent.'} />

<div class="mb-4">
  <Meldung art="info">
    Absender, Postfach und Versandgrenzen (Mails je Minute, Stunde, Tag) stehen je Mailserver{#if app.darf('mailserver.verwalten')}: <a href={href('/mailserver')}>zu den Mailservern</a>{:else}{' '}unter „Mailserver“ (dafür braucht es das Recht, Mailserver einzurichten){/if}.
  </Meldung>
</div>

{#if fehler}
  <Meldung>{fehler}</Meldung>
  <Button variant="outline" class="mt-3" onclick={() => { fehler = null; void laden(); }}>Neu laden</Button>
{:else if !d}
  <Laden />
{:else}
  <div class="grid gap-4">
    <section class="rounded-xl border p-5" aria-labelledby="absender">
      <h2 id="absender" class="text-base">{d.eigene ? 'Absender und Link' : 'Absender und Anmeldeseite'}</h2>
      <dl class="m-0 grid gap-x-4 text-sm sm:grid-cols-[16rem_1fr] sm:gap-y-2 max-sm:[&>dd]:mb-2">
        <dt class="text-muted-foreground">Absender (Standard-Mailserver)</dt><dd class="m-0">{oderStrich(d.absender)}</dd>
        <dt class="text-muted-foreground">Anmeldeseite</dt><dd class="m-0 break-all"><a href={d.kunde.anmeldeseite} target="_blank" rel="noopener">{d.kunde.anmeldeseite}</a></dd>
        {#if !d.eigene}
          <dt class="text-muted-foreground">Akzentfarbe</dt>
          <dd class="m-0 flex items-center gap-2"><span class="inline-block size-4 rounded border" style:background-color={d.kunde.akzentfarbe} aria-hidden="true"></span><span>Farbcode {d.kunde.akzentfarbe}</span></dd>
          <dt class="text-muted-foreground">Überschrift</dt><dd class="m-0">{oderStrich(d.texte.ueberschrift)}</dd>
          <dt class="text-muted-foreground">Einleitung</dt><dd class="m-0 whitespace-pre-wrap">{oderStrich(d.texte.einleitung)}</dd>
          <dt class="text-muted-foreground">Knopf</dt><dd class="m-0">{oderStrich(d.texte.knopf)}</dd>
          <dt class="text-muted-foreground">Thema</dt><dd class="m-0">{oderStrich(d.texte.thema)}</dd>
          <dt class="text-muted-foreground">Einwilligungstext</dt><dd class="m-0">{fassung(d.einwilligung_version)}</dd>
          <dt class="text-muted-foreground">Zustellversuche je Mail</dt><dd class="m-0">{d.versuche}</dd>
          <dt class="text-muted-foreground">Bericht nach dem Versand</dt><dd class="m-0">{d.rueckmeldung_an === 0 ? 'aus (Berichte stehen unter „Versände“)' : `an ${d.rueckmeldung_an} ${d.rueckmeldung_an === 1 ? 'Adresse' : 'Adressen'}`}</dd>
          <dt class="text-muted-foreground">Assistent</dt><dd class="m-0">{d.assistent ? 'an' : 'aus'}</dd>
          <dt class="text-muted-foreground">Anbindung der Website</dt><dd class="m-0">{angebunden ? 'eingerichtet' : 'nicht eingerichtet'}</dd>
        {/if}
      </dl>
    </section>

    {#if d.eigene}
      <form class="grid gap-4" onsubmit={speichern} novalidate>
        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="aendern">
          <div>
            <h2 id="aendern" class="text-base">Anmeldeseite</h2>
            <p class="m-0 text-sm text-muted-foreground">Ein leeres Feld nimmt die Vorgabe (grau im Feld).</p>
          </div>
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
          <Feld id="einwilligung" titel="Stand des Einwilligungstextes" hinweis="Wird bei jeder Anmeldung als Nachweis gespeichert. Nur ändern, wenn sich der Text der Einwilligung ändert.">
            <Input id="einwilligung" class="sm:max-w-xs" autocomplete="off" placeholder={d.einwilligung_version} bind:value={f.einwilligung_version} />
          </Feld>
        </section>

        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="versand">
          <h2 id="versand" class="m-0 text-base">Versand</h2>
          <Feld id="rueckmeldung" titel="Bericht nach dem Versand an" hinweis="Mehrere Adressen mit Komma trennen. Leer: kein Bericht per E-Mail.">
            <Input id="rueckmeldung" autocomplete="off" bind:value={f.rueckmeldung_an} />
          </Feld>
          <div class="grid gap-4 sm:grid-cols-2">
            <Feld id="versuche" titel="Zustellversuche je Mail" hinweis="So oft wird es versucht, wenn der Mailserver gerade nicht kann (1 bis 20)." fehler={versuchefehler}>
              <Input id="versuche" inputmode="numeric" autocomplete="off" placeholder="4" bind:value={f.versuche} aria-invalid={versuchefehler ? 'true' : undefined} />
            </Feld>
            {#if d.server}
              <Feld id="takt" titel="Versandtakt in Sekunden" hinweis="So oft schaut der Versand nach neuen Mails. Gilt für alle Kunden; nur Superadmins sehen das." fehler={taktfehler}>
                <Input id="takt" inputmode="decimal" autocomplete="off" placeholder="5" bind:value={takt} aria-invalid={taktfehler ? 'true' : undefined} />
              </Feld>
            {/if}
          </div>
        </section>

        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="assistent">
          <div>
            <h2 id="assistent" class="text-base">Assistent</h2>
            <p class="m-0 text-sm text-muted-foreground">Ein KI-Assistent bereitet Newsletter vor und verschickt sie erst mit dem Code aus der Test-Mail.</p>
          </div>
          {#if d.assistent_moeglich}
            <label class="flex items-start gap-3 text-sm">
              <input type="checkbox" class="mt-0.5 size-4" bind:checked={assistent} />
              <span>Assistent einschalten für {d.kunde.name}<span class="block break-all text-muted-foreground">Adresse zum Eintragen im Assistenten:<span class="block break-all">{d.assistent_adresse}</span></span></span>
            </label>
          {:else}
            <Meldung art="info">Der Assistent braucht eine öffentliche Adresse mit https. Die wird bei der Einrichtung auf dem Server festgelegt.</Meldung>
          {/if}
          <Feld id="pruefadressen" titel="Test-Mails des Assistenten an" hinweis="Nur an diese Adressen darf der Assistent Test-Mails schicken. Mehrere mit Komma trennen.">
            <Input id="pruefadressen" autocomplete="off" bind:value={f.pruefadressen} />
          </Feld>
          {#if d.server}
            <Feld id="foto-quellen" titel="Foto-Quellen" hinweis="Von diesen Adressen darf der Assistent Fotos aus dem Chat laden, z. B. https://files.example.test. Leer: aus. Nur Superadmins sehen das." fehler={fotofehler}>
              <Input id="foto-quellen" autocomplete="off" bind:value={fotoQuellen} aria-invalid={fotofehler ? 'true' : undefined} />
            </Feld>
          {/if}
        </section>

        <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="website">
          <div>
            <h2 id="website" class="text-base">Anmeldung über die eigene Website</h2>
            <p class="m-0 text-sm text-muted-foreground">Nur nötig, wenn die Website die PHP-Bibliothek benutzt. Beide Werte werden verschlüsselt gespeichert und nie wieder angezeigt. Stand: {angebunden ? 'eingerichtet' : 'nicht eingerichtet'}.</p>
          </div>
          <Feld id="website-schluessel" titel="Website-Schlüssel" hinweis="Mindestens 32 Zeichen, derselbe Wert wie auf dem Server der Website.">
            <Input id="website-schluessel" type="password" autocomplete="new-password" placeholder={d.kunde.website ? 'hinterlegt – leer = unverändert' : ''} bind:value={websiteSchluessel} />
          </Feld>
          <Feld id="turnstile" titel="Turnstile-Geheimnis" hinweis="Geheimer Schlüssel des Turnstile-Widgets im Formular der Website.">
            <Input id="turnstile" type="password" autocomplete="new-password" placeholder={d.kunde.turnstile ? 'hinterlegt – leer = unverändert' : ''} bind:value={turnstile} />
          </Feld>
          {#if d.kunde.website}
            <div>
              <Button type="button" variant="outline" size="sm" disabled={laeuft} onclick={() => senden({ website_schluessel: '', turnstile_secret: '' }, 'Die Anbindung der Website ist entfernt.')}>Anbindung entfernen</Button>
            </div>
          {/if}
        </section>

        {#if meldung}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
        <div><Button type="submit" disabled={laeuft}>Speichern</Button></div>
      </form>
    {/if}
  </div>
{/if}
