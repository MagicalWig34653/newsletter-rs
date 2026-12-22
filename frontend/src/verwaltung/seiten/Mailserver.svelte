<script lang="ts">
  import { onMount } from 'svelte';
  import { PlugZap, Plus, Send, Server } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, zahl } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import MailServerCheck from '../MailServerCheck.svelte';
  import Meldung from '../Meldung.svelte';

  /**
   * Mail servers belong to the whole installation (card 9BF35111): one is the default of all newsletters, another
   * one can be assigned to a newsletter. Access data and managing the servers are for the operator only.
   */
  type Mailserver = {
    id: number;
    bezeichnung: string;
    host?: string;
    port?: number;
    tls?: 'required' | 'wrapper' | 'none';
    benutzer?: string;
    passwort_gespeichert?: boolean;
    passwort_fehlt?: boolean;
    passwort_problem?: string | null;
    passwort_status?: 'gespeichert' | 'fehlt' | 'nicht lesbar' | '';
    absender_name: string;
    absender_hinweis?: string | null;
    absender_adresse: string;
    antwort_an: string;
    pro_minute: number;
    pro_stunde: number;
    pro_tag: number;
    /** The default of all newsletters. */
    standard: boolean;
    /** The chosen newsletter sends over this one. */
    used_here: boolean;
    in_benutzung: number;
    /** Operator only: the newsletters it is assigned to. */
    assigned_to?: string[];
  };

  type Formular = {
    bezeichnung: string;
    absender_name: string;
    absender_adresse: string;
    antwort_an: string;
    host: string;
    port: string;
    tls: string;
    benutzer: string;
    passwort: string;
    pro_minute: string;
    pro_stunde: string;
    pro_tag: string;
    standard: boolean;
  };

  const VERSCHLUESSELUNG: Record<string, string> = {
    required: 'STARTTLS (üblich, Port 587)',
    wrapper: 'TLS von Anfang an (Port 465)',
    none: 'Keine (nur für Testserver)',
  };

  let liste = $state<Mailserver[] | null>(null);
  let operator = $state(false);
  /** The server assigned to the chosen newsletter; `null` = it follows the default. */
  let assignment = $state<number | null>(null);
  let fehler = $state<string | null>(null);
  /** Rückmeldung; mit `bei` steht sie an der Karte dieses Mailservers, sonst über der Liste. */
  let meldung = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string; bei?: number } | null>(null);
  let laeuft = $state(false);
  let testLaeuft = $state<number | null>(null);
  let checking = $state<Mailserver | null>(null);

  let offen = $state(false);
  let bearbeitet = $state<Mailserver | null>(null);
  let f = $state<Formular>(leer());
  let formFehler = $state<string | null>(null);
  let loeschFrage = $state<Mailserver | null>(null);

  function leer(): Formular {
    return {
      bezeichnung: '', absender_name: '', absender_adresse: '', antwort_an: '', host: '', port: '587',
      tls: 'required', benutzer: '', passwort: '', pro_minute: '10', pro_stunde: '60', pro_tag: '500', standard: false,
    };
  }

  const standardServer = $derived((liste ?? []).find((m) => m.standard) ?? null);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ mailserver: Mailserver[]; assignment: number | null; operator: boolean }>('GET', 'mail-servers');
    if (r.status !== 200) {
      fehler = r.fehler;
      return;
    }
    operator = r.daten.operator;
    assignment = r.daten.assignment;
    liste = r.daten.mailserver;
  }
  onMount(laden);

  function neu() {
    bearbeitet = null;
    f = leer();
    f.standard = !(liste ?? []).length;
    formFehler = null;
    offen = true;
  }

  function bearbeiten(m: Mailserver) {
    bearbeitet = m;
    f = {
      bezeichnung: m.bezeichnung, absender_name: m.absender_name, absender_adresse: m.absender_adresse,
      antwort_an: m.antwort_an, host: m.host ?? '', port: String(m.port ?? ''), tls: m.tls ?? 'required',
      benutzer: m.benutzer ?? '', passwort: '', pro_minute: String(m.pro_minute), pro_stunde: String(m.pro_stunde),
      pro_tag: String(m.pro_tag), standard: m.standard,
    };
    formFehler = null;
    offen = true;
  }

  const ganz = (t: string) => (/^\d+$/.test(t.trim()) ? Number(t.trim()) : -1);

  // Die Ablehnung steht ganz unten im Dialog, hinter dem festen Fußbereich: in die Mitte holen.
  function zeigen(el: HTMLElement) {
    el.scrollIntoView({ block: 'center' });
  }

  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    formFehler = null;
    const daten = {
      ...f,
      port: ganz(f.port),
      pro_minute: ganz(f.pro_minute),
      pro_stunde: ganz(f.pro_stunde),
      pro_tag: ganz(f.pro_tag),
      passwort: f.passwort === '' ? null : f.passwort,
      // Only a new server becomes the default here; an existing one via „Zum Standard machen“.
      standard: !bearbeitet && f.standard,
    };
    if ([daten.port, daten.pro_minute, daten.pro_stunde, daten.pro_tag].some((n) => n < 0)) {
      laeuft = false;
      formFehler = 'Port und Grenzen bitte als ganze Zahl eingeben.';
      return;
    }
    if (bearbeitet?.passwort_status === 'nicht lesbar' && f.benutzer.trim() && f.passwort === '') {
      laeuft = false;
      formFehler = 'Das gespeicherte Passwort lässt sich nicht lesen. Bitte geben Sie es neu ein.';
      return;
    }
    if (passwortNeuNoetig) {
      laeuft = false;
      formFehler = 'Sie haben das Ziel geändert (Server, Port, Benutzer oder Verschlüsselung). Bitte geben Sie das Passwort neu ein; das bisherige gilt nur für das alte Ziel.';
      document.getElementById('ms-passwort')?.focus();
      return;
    }
    const r = bearbeitet
      ? await anfrage('POST', `mail-servers/${bearbeitet.id}`, daten)
      : await anfrage('POST', 'mail-servers', daten);
    laeuft = false;
    if (r.status === 200) {
      offen = false;
      const name = f.bezeichnung.trim();
      const neuId = bearbeitet ? bearbeitet.id : (r.daten as { id?: number } | null)?.id;
      const altId = bearbeitet?.id;
      const testSentTo = (r.daten as { test_sent_to?: string | null } | null)?.test_sent_to;
      await laden();
      // Kein Erfolgssignal, wenn danach doch etwas fehlt (Passwort weg, weil das Ziel gewechselt hat).
      const jetzt = (liste ?? []).find((m) => m.id === (altId ?? neuId));
      meldung = jetzt?.passwort_fehlt
        ? { art: 'warnung', text: `„${name}“ ist gespeichert, aber das Passwort fehlt: Bitte über „Bearbeiten“ eintragen. Bis dahin gehen über diesen Mailserver keine Mails hinaus.` }
        : { art: 'ok', text: bearbeitet ? `„${name}“ ist gespeichert.${testSentTo ? ` Die Test-Mail mit den neuen Angaben ist an ${testSentTo} unterwegs.` : ''}` : `„${name}“ ist angelegt. Schicken Sie am besten gleich eine Test-Mail.` };
    } else formFehler = r.fehler;
  }

  async function testen(m: Mailserver) {
    testLaeuft = m.id;
    meldung = null;
    const r = await anfrage<{ an?: string; doppelt?: boolean }>('POST', `mail-servers/${m.id}/test`);
    testLaeuft = null;
    if (r.abgebrochen) return;
    meldung =
      r.status === 200
        ? { art: 'ok', bei: m.id, text: r.daten.doppelt ? `Die Test-Mail über „${m.bezeichnung}“ ist schon unterwegs. Schauen Sie in Ihr Postfach.` : `Die Test-Mail über „${m.bezeichnung}“ ist an ${r.daten.an} unterwegs. Schauen Sie in Ihr Postfach.` }
        : { art: 'fehler', bei: m.id, text: `Test-Mail über „${m.bezeichnung}“ hat nicht geklappt: ${r.fehler}` };
  }

  async function zumStandard(m: Mailserver) {
    laeuft = true;
    meldung = null;
    const r = await anfrage('POST', `mail-servers/${m.id}/default`);
    // Erst die Liste neu laden, dann melden: so passen Meldung, Kennzeichen und Löschsperre zusammen.
    await laden();
    laeuft = false;
    meldung =
      r.status === 200
        ? { art: 'ok', bei: m.id, text: `„${m.bezeichnung}“ ist jetzt der Standard. Alle Newsletter ohne eigene Zuweisung versenden darüber.` }
        : { art: 'fehler', bei: m.id, text: r.fehler ?? '' };
  }

  /** Which server the chosen newsletter sends over; the default is stored as „no assignment“. */
  async function assign(e: Event) {
    const chosen = (e.currentTarget as HTMLSelectElement).value;
    const id = chosen === 'standard' ? null : Number(chosen);
    laeuft = true;
    meldung = null;
    const r = await anfrage('POST', 'mail-servers/assignment', { mailserver: id });
    await laden();
    laeuft = false;
    if (r.abgebrochen) return;
    const name = (liste ?? []).find((m) => m.used_here)?.bezeichnung ?? '';
    meldung =
      r.status === 200
        ? { art: 'ok', text: `Dieser Newsletter versendet jetzt über „${name}“. Offene Entwürfe gehen ebenfalls darüber und brauchen vor der Freigabe eine neue Test-Mail.` }
        : { art: 'fehler', text: r.fehler ?? '' };
  }

  async function loeschen(m: Mailserver) {
    laeuft = true;
    const r = await anfrage('POST', `mail-servers/${m.id}/delete`);
    laeuft = false;
    loeschFrage = null;
    // List first, then the message: the message never stands next to the server it reports as deleted.
    await laden();
    meldung = r.status === 200 ? { art: 'ok', text: `„${m.bezeichnung}“ ist gelöscht.` } : { art: 'fehler', text: r.fehler ?? '' };
  }

  const newsletterNames = (names: string[]) => names.map((n) => `„${n}“`).join(', ');

  /** Warum ein Mailserver nicht gelöscht werden kann, oder null. */
  function loeschSperre(m: Mailserver): string | null {
    if (m.standard) return 'Er ist der Standard. Machen Sie zuerst über „Zum Standard machen“ einen anderen zum Standard.';
    if (m.assigned_to?.length) return `Er ist zugewiesen: ${newsletterNames(m.assigned_to)}. Weisen Sie dort zuerst einen anderen zu.`;
    if (m.in_benutzung > 0) return `Er ist für ${m.in_benutzung === 1 ? 'einen Versand' : `${zahl(m.in_benutzung)} Versände`} eingeplant, der noch nicht fertig ist.`;
    return null;
  }

  /**
   * Das gespeicherte Passwort gilt nur für das Ziel, für das es eingegeben wurde (wie im Programm: Server ohne
   * Groß-/Kleinschreibung, Port, Benutzer, und keine Verschlüsselung statt einer vorhandenen). Ändert sich eines
   * davon, geht es beim Speichern verloren und muss neu eingegeben werden.
   */
  const zielGeaendert = $derived(
    !!bearbeitet &&
      bearbeitet.passwort_status === 'gespeichert' &&
      f.benutzer.trim() !== '' &&
      (f.host.trim().toLowerCase() !== (bearbeitet.host ?? '').toLowerCase() ||
        ganz(f.port) !== bearbeitet.port ||
        f.benutzer.trim() !== bearbeitet.benutzer ||
        (bearbeitet.tls !== 'none' && f.tls === 'none')),
  );
  const passwortNeuNoetig = $derived(zielGeaendert && f.passwort === '');

  /** Hinweis unter dem Passwortfeld; passt zum Stand an der Karte (gespeichert, fehlt, nicht lesbar). */
  const passwortHinweis = $derived(
    zielGeaendert
      ? 'Sie haben Server, Port, Benutzer oder Verschlüsselung geändert. Das gespeicherte Passwort gilt nur für das bisherige Ziel; bitte geben Sie es neu ein.'
      : bearbeitet?.passwort_status === 'gespeichert'
      ? 'Ist gespeichert und wird nie angezeigt. Leer lassen, um es zu behalten.'
      : bearbeitet?.passwort_status === 'nicht lesbar'
        ? 'Das gespeicherte Passwort lässt sich nicht lesen. Bitte geben Sie es neu ein.'
        : bearbeitet?.passwort_status === 'fehlt'
          ? 'Es fehlt noch. Es wird verschlüsselt gespeichert und nie wieder angezeigt.'
          : 'Wird verschlüsselt gespeichert und nie wieder angezeigt.',
  );

  /** A server in use: a change goes live only after a test mail with the new data. */
  const inUse = $derived(!!bearbeitet && (bearbeitet.standard || !!bearbeitet.assigned_to?.length || bearbeitet.in_benutzung > 0));

  const grenze = (n: number) => (n > 0 ? zahl(n) : 'ohne Grenze');
</script>

<Kopf titel="Mailserver" text="Über welches Postfach Newsletter, Bestätigungs-Mails und Willkommens-Mails hinausgehen, und mit welchem Absender.">
  {#snippet aktionen()}
    {#if operator && liste && liste.length}<Button onclick={neu}><Plus size={16} aria-hidden="true" />Mailserver anlegen</Button>{/if}
  {/snippet}
</Kopf>

{#if meldung && meldung.bei === undefined}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if !liste}
    <Laden />
  {:else if liste.length === 0}
    <section class="grid justify-items-center gap-3 rounded-xl border border-dashed p-8 text-center">
      <Server size={32} class="text-muted-foreground" aria-hidden="true" />
      <h2 class="m-0 text-base">Noch kein Mailserver eingerichtet</h2>
      <p class="m-0 max-w-md text-sm text-muted-foreground">Solange hier keiner steht, gehen keine Mails hinaus: keine Newsletter und keine Bestätigungs-Mails für neue Anmeldungen. Die Angaben stehen beim Mail-Anbieter, meist unter „SMTP“ oder „Postausgang“.</p>
      {#if operator}
        <Button onclick={neu}><Plus size={16} aria-hidden="true" />Ersten Mailserver anlegen</Button>
      {:else}
        <p class="m-0 max-w-md text-sm text-muted-foreground">Einen Mailserver legt an, wer alle Newsletter verwaltet.</p>
      {/if}
    </section>
  {:else}
    {#if liste.length > 1}
      <section class="mb-3 grid gap-2 rounded-xl border bg-card p-4">
        <label for="assignment" class="text-sm font-semibold">Dieser Newsletter versendet über</label>
        <select id="assignment" class="h-9 max-w-md rounded-md border bg-background px-3 text-sm" value={assignment === null ? 'standard' : String(assignment)} disabled={laeuft} onchange={assign} aria-describedby="assignment-hint">
          <option value="standard">Standard{standardServer ? ` („${standardServer.bezeichnung}“)` : ''}</option>
          {#each liste.filter((m) => !m.standard) as m (m.id)}<option value={String(m.id)}>{m.bezeichnung}</option>{/each}
        </select>
        <p id="assignment-hint" class="m-0 text-xs text-muted-foreground">Newsletter, Bestätigungs-Mails und Willkommens-Mails dieses Newsletters gehen darüber hinaus. Wechselt der Standard, folgt ein Newsletter mit „Standard“ automatisch.</p>
      </section>
    {/if}
    <ul class="m-0 grid list-none gap-3 p-0 2xl:grid-cols-2">
      {#each liste as m (m.id)}
        {@const sperre = loeschSperre(m)}
        {@const testLabel = testLaeuft === m.id ? 'Wird geschickt …' : 'Test-Mail an mich'}
        <li class="list-row flex min-w-0 flex-col gap-3 rounded-xl border p-4">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <strong class="truncate">{m.bezeichnung}</strong>
              {#if m.standard}<span class="rounded-full bg-brand-soft px-2 text-xs font-medium text-brand">Standard</span>{/if}
              {#if m.used_here && liste.length > 1}<span class="rounded-full border px-2 text-xs font-medium text-muted-foreground">Versendet diesen Newsletter</span>{/if}
            </div>
            <div class="truncate text-sm text-muted-foreground">{m.absender_name} &lt;{m.absender_adresse}&gt;</div>
          </div>
          {#if m.absender_hinweis}<Meldung art="warnung">{m.absender_hinweis}</Meldung>{/if}
          {#if m.passwort_fehlt}
            <Meldung art="warnung">Passwort fehlt – bitte über „Bearbeiten“ eintragen. Bis dahin gehen über diesen Mailserver keine Mails hinaus.</Meldung>
          {:else if m.passwort_problem}
            <Meldung art="warnung">{m.passwort_problem}</Meldung>
          {/if}
          <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
            {#if operator}
              <dt class="text-muted-foreground">Server</dt><dd class="m-0 min-w-0 break-words">{m.host}, Port {m.port}</dd>
              <dt class="text-muted-foreground">Verschlüsselung</dt><dd class="m-0">{VERSCHLUESSELUNG[m.tls ?? 'required']}</dd>
              <dt class="text-muted-foreground">Anmeldung</dt><dd class="m-0 min-w-0 break-words">{m.benutzer ? `${m.benutzer}, Passwort ${m.passwort_status}` : 'ohne Anmeldung'}</dd>
            {/if}
            {#if m.antwort_an}<dt class="text-muted-foreground">Antworten an</dt><dd class="m-0 min-w-0 break-words">{m.antwort_an}</dd>{/if}
            <dt class="text-muted-foreground">Höchstens</dt><dd class="m-0">{grenze(m.pro_minute)} pro Minute, {grenze(m.pro_stunde)} pro Stunde, {grenze(m.pro_tag)} pro Tag</dd>
            {#if operator}
              <dt class="text-muted-foreground">Versendet</dt><dd class="m-0 min-w-0 break-words">{m.standard ? 'alle Newsletter ohne eigene Zuweisung' : m.assigned_to?.length ? newsletterNames(m.assigned_to) : 'noch keinen Newsletter'}</dd>
            {/if}
          </dl>
          <div class="mt-auto flex flex-wrap gap-2">
            <Button variant="outline" size="sm" onclick={() => (checking = m)} aria-label="Verbindung testen ({m.bezeichnung})">
              <PlugZap size={14} aria-hidden="true" />Verbindung testen
            </Button>
            <Button variant="outline" size="sm" disabled={testLaeuft !== null} onclick={() => testen(m)} aria-label="{testLabel} ({m.bezeichnung})">
              <Send size={14} aria-hidden="true" />{testLabel}
            </Button>
            {#if operator}
              <Button variant="outline" size="sm" onclick={() => bearbeiten(m)} aria-label="{m.bezeichnung} bearbeiten">Bearbeiten</Button>
              {#if !m.standard}
                <Button variant="outline" size="sm" disabled={laeuft} onclick={() => zumStandard(m)} aria-label="{m.bezeichnung} zum Standard machen">Zum Standard machen</Button>
              {/if}
              {#if sperre}
                <Button variant="outline" size="sm" disabled aria-label="{m.bezeichnung} löschen" aria-describedby="loesch-grund-{m.id}">Löschen</Button>
              {:else}
                <Button variant="destructive" size="sm" onclick={() => (loeschFrage = m)} aria-label="{m.bezeichnung} löschen">Löschen</Button>
              {/if}
            {/if}
          </div>
          <!-- Ergebnis von Test-Mail und Standard-Wechsel direkt unter den Knöpfen (Konzept §7). -->
          {#if meldung && meldung.bei === m.id}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
          {#if sperre && operator}<p id="loesch-grund-{m.id}" class="m-0 text-xs text-muted-foreground">Löschen nicht möglich: {sperre}</p>{/if}
        </li>
      {/each}
    </ul>
    <aside class="mt-3 rounded-xl border bg-card p-4 sm:p-5" aria-labelledby="sender-domain-heading">
      <h2 id="sender-domain-heading" class="m-0 text-base font-semibold">Absender-Domain vorbereiten</h2>
      <p class="mb-0 mt-2 text-sm text-muted-foreground">
        Ob SPF, DKIM, DMARC und MX bei Ihrer Absender-Domain (dem Teil der Adresse nach dem @) eingetragen sind und was fehlt,
        zeigt „Verbindung testen“ beim Mailserver.
      </p>
      <p class="mb-0 mt-3 text-sm text-muted-foreground">
        Ob Ihre Mails wirklich unterschrieben ankommen, sehen Sie nach einer Test-Mail: Wählen Sie in Ihrem Mailprogramm
        „Original anzeigen“ oder „Nachrichtenquelle“ und suchen Sie in den Kopfzeilen (den technischen Angaben) nach
        <code>spf=pass</code>, <code>dkim=pass</code> und <code>dmarc=pass</code>.
      </p>
    </aside>
  {/if}
</div>

<MailServerCheck bind:server={checking} />

<Dialog.Root bind:open={offen}>
  <Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-lg">
    <form class="grid gap-4" onsubmit={speichern} novalidate>
      <Dialog.Header>
        <Dialog.Title>{bearbeitet ? `„${bearbeitet.bezeichnung}“ bearbeiten` : 'Mailserver anlegen'}</Dialog.Title>
        <Dialog.Description>Die Angaben stehen beim Mail-Anbieter, meist unter „SMTP“ oder „Postausgang“.</Dialog.Description>
      </Dialog.Header>
      {#if bearbeitet}<p class="m-0 text-sm"><ObjectHistory type="mailserver" id={bearbeitet.id} back="/mail-servers" backLabel="zu den Mailservern" /></p>{/if}
      <Feld id="ms-bezeichnung" titel="Bezeichnung" hinweis="Sehen alle, die einen Newsletter verwalten, z. B. „Versand-Postfach“.">
        <Input id="ms-bezeichnung" autocomplete="off" bind:value={f.bezeichnung} aria-describedby="ms-bezeichnung-hinweis" />
      </Feld>
      <fieldset class="m-0 grid gap-4 border-0 p-0">
        <legend class="mb-1 text-sm font-semibold">Absender</legend>
        <Feld id="ms-absender-name" titel="Name" hinweis="So erscheint der Absender im Postfach der Empfänger. Nur der Name, z. B. „Praxis Muster“.">
          <Input id="ms-absender-name" autocomplete="off" bind:value={f.absender_name} aria-describedby="ms-absender-name-hinweis" />
        </Feld>
        <Feld id="ms-absender-adresse" titel="E-Mail-Adresse">
          <Input id="ms-absender-adresse" type="email" autocomplete="off" bind:value={f.absender_adresse} />
        </Feld>
        <Feld id="ms-antwort" titel="Antworten gehen an (freiwillig)" hinweis="Leer lassen, wenn Antworten an die Absenderadresse gehen sollen.">
          <Input id="ms-antwort" type="email" autocomplete="off" bind:value={f.antwort_an} aria-describedby="ms-antwort-hinweis" />
        </Feld>
      </fieldset>
      <fieldset class="m-0 grid gap-4 border-0 p-0">
        <legend class="mb-1 text-sm font-semibold">Postausgang</legend>
        <div class="grid gap-4 sm:grid-cols-[1fr_7rem]">
          <Feld id="ms-host" titel="Server-Adresse">
            <Input id="ms-host" autocomplete="off" placeholder="smtp.beispiel.test" bind:value={f.host} />
          </Feld>
          <Feld id="ms-port" titel="Port">
            <Input id="ms-port" inputmode="numeric" autocomplete="off" bind:value={f.port} />
          </Feld>
        </div>
        <Feld id="ms-tls" titel="Verschlüsselung">
          <select id="ms-tls" class="h-9 rounded-md border bg-background px-3 text-sm" bind:value={f.tls}>
            {#each Object.entries(VERSCHLUESSELUNG) as [wert, text] (wert)}<option value={wert}>{text}</option>{/each}
          </select>
        </Feld>
        <Feld id="ms-benutzer" titel="Benutzername" hinweis="Meist die E-Mail-Adresse des Postfachs.">
          <Input id="ms-benutzer" autocomplete="off" bind:value={f.benutzer} aria-describedby="ms-benutzer-hinweis" />
        </Feld>
        <Feld id="ms-passwort" titel="Passwort" hinweis={passwortHinweis}>
          <Input id="ms-passwort" type="password" autocomplete="new-password" placeholder={bearbeitet?.passwort_status === 'gespeichert' && !zielGeaendert ? '••••••••  gespeichert' : ''} bind:value={f.passwort} aria-describedby="ms-passwort-hinweis" aria-invalid={passwortNeuNoetig && formFehler ? 'true' : undefined} />
        </Feld>
      </fieldset>
      <fieldset class="m-0 grid gap-2 border-0 p-0">
        <legend class="mb-1 text-sm font-semibold">Höchstens so viele Mails</legend>
        <p class="m-0 text-xs text-muted-foreground">Damit der Mail-Anbieter die Mails nicht abweist. 0 heißt ohne Grenze.</p>
        <div class="grid grid-cols-3 gap-3">
          <Feld id="ms-minute" titel="pro Minute"><Input id="ms-minute" inputmode="numeric" bind:value={f.pro_minute} /></Feld>
          <Feld id="ms-stunde" titel="pro Stunde"><Input id="ms-stunde" inputmode="numeric" bind:value={f.pro_stunde} /></Feld>
          <Feld id="ms-tag" titel="pro Tag"><Input id="ms-tag" inputmode="numeric" bind:value={f.pro_tag} /></Feld>
        </div>
      </fieldset>
      {#if bearbeitet?.standard}
        <p class="m-0 text-sm text-muted-foreground">Dies ist der Standard. Um das zu ändern, machen Sie in der Liste einen anderen Mailserver über „Zum Standard machen“ zum Standard.</p>
      {:else if !bearbeitet}
        <label class="flex items-center gap-2.5 text-sm">
          <input type="checkbox" class="size-4 accent-[var(--color-brand)]" bind:checked={f.standard} disabled={!(liste ?? []).length} />
          Standard: alle Newsletter ohne eigene Zuweisung versenden hierüber
        </label>
      {/if}
      {#if inUse}
        <Meldung art="warnung">Dieser Mailserver ist in Benutzung. Ändern Sie Postausgang, Passwort oder Absender, geht beim Speichern zuerst eine Test-Mail mit den neuen Angaben an Sie. Nur wenn sie rausgeht, wird umgestellt. Ändern sich Server, Port, Verschlüsselung oder Benutzer, werden freigegebene Versände angehalten, bis sie jemand fortsetzt.</Meldung>
      {/if}
      {#if formFehler}<div use:zeigen><Meldung>{formFehler}</Meldung></div>{/if}
      <!-- Bleibt beim Scrollen unten sichtbar, damit „Speichern“ auch auf kleinen Bildschirmen erreichbar ist. -->
      <Dialog.Footer class="sticky -bottom-4 bg-popover shadow-[0_-8px_12px_-8px_rgb(0_0_0/0.15)]">
        <Button type="button" variant="outline" onclick={() => (offen = false)}>Abbrechen</Button>
        <Button type="submit" disabled={laeuft}>{bearbeitet ? 'Speichern' : 'Anlegen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={loeschFrage !== null} onOpenChange={(o) => { if (!o) loeschFrage = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>„{loeschFrage?.bezeichnung}“ löschen?</Dialog.Title>
      <Dialog.Description>Die Angaben und das gespeicherte Passwort werden entfernt. Fertige Newsletter behalten ihren Bericht.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (loeschFrage = null)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={() => loeschFrage && loeschen(loeschFrage)}>Löschen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
