<script lang="ts">
  import { onMount } from 'svelte';
  import { PlugZap, Plus, Send, Server } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, zahl } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import Assign from '../Assign.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import MailServerCheck from '../MailServerCheck.svelte';
  import Meldung from '../Meldung.svelte';

  type Mailserver = {
    id: number;
    bezeichnung: string;
    host: string;
    port: number;
    tls: 'required' | 'wrapper' | 'none';
    benutzer: string;
    passwort_gespeichert: boolean;
    passwort_fehlt: boolean;
    passwort_problem: string | null;
    passwort_status: 'gespeichert' | 'fehlt' | 'nicht lesbar' | '';
    absender_name: string;
    absender_hinweis: string | null;
    absender_adresse: string;
    antwort_an: string;
    pro_minute: number;
    pro_stunde: number;
    pro_tag: number;
    standard: boolean;
    in_benutzung: number;
    global: boolean;
    /** Shared servers as the operator gets them. */
    all_customers?: boolean;
    customers?: Release[];
    /** Whether the chosen customer can use it (a shared server may not be released to them). */
    usable?: boolean;
  };

  type Release = {
    customer_id: number;
    name: string;
    released: boolean;
    sender_name: string;
    sender_address: string;
    reply_to: string;
    is_default: boolean;
    open_campaigns: number;
  };

  type ReleaseForm = { customer_id: number; name: string; released: boolean; ownSender: boolean; sender_name: string; sender_address: string; reply_to: string };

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
    global: boolean;
    all_customers: boolean;
    customers: ReleaseForm[];
  };

  const VERSCHLUESSELUNG: Record<string, string> = {
    required: 'STARTTLS (üblich, Port 587)',
    wrapper: 'TLS von Anfang an (Port 465)',
    none: 'Keine (nur für Testserver)',
  };

  let liste = $state<Mailserver[] | null>(null);
  /** Operator only: the customers that can be released. `null` for everyone else. */
  let customers = $state<{ id: number; name: string }[] | null>(null);
  const operator = $derived(customers !== null);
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
      global: false, all_customers: false, customers: releaseForm([]),
    };
  }

  function releaseForm(releases: Release[]): ReleaseForm[] {
    return (customers ?? []).map((c) => {
      const r = releases.find((x) => x.customer_id === c.id);
      return {
        customer_id: c.id, name: c.name, released: r?.released ?? false,
        ownSender: !!(r && (r.sender_name || r.sender_address || r.reply_to)),
        sender_name: r?.sender_name ?? '', sender_address: r?.sender_address ?? '', reply_to: r?.reply_to ?? '',
      };
    });
  }

  // „Newsletter“ in front: a newsletter may be called „Standard“, like the default server.
  const names = (releases: Release[], keep: (r: Release) => boolean) => releases.filter(keep).map((r) => `Newsletter „${r.name}“`).join(', ');

  async function laden() {
    fehler = null;
    const r = await anfrage<{ mailserver: Mailserver[]; global_servers?: Mailserver[]; customers?: { id: number; name: string }[] }>('GET', 'mailserver');
    if (r.status !== 200) {
      fehler = r.fehler;
      return;
    }
    customers = r.daten.customers ?? null;
    const visible = r.daten.mailserver.map((m) => ({ ...m, usable: true }));
    const shared = r.daten.global_servers;
    // The operator sees every shared server with its settings, whether or not the chosen customer may use it.
    liste = shared
      ? [
          ...visible.filter((m) => !m.global),
          ...shared.map((g) => {
            const own = visible.find((m) => m.id === g.id);
            return { ...g, standard: own?.standard ?? false, usable: !!own };
          }),
        ].sort((a, b) => Number(b.standard) - Number(a.standard))
      : visible;
  }
  onMount(laden);

  function neu() {
    bearbeitet = null;
    f = leer();
    f.standard = !(liste ?? []).some((m) => m.usable);
    formFehler = null;
    offen = true;
  }

  function bearbeiten(m: Mailserver) {
    bearbeitet = m;
    f = {
      bezeichnung: m.bezeichnung, absender_name: m.absender_name, absender_adresse: m.absender_adresse,
      antwort_an: m.antwort_an, host: m.host, port: String(m.port), tls: m.tls, benutzer: m.benutzer, passwort: '',
      pro_minute: String(m.pro_minute), pro_stunde: String(m.pro_stunde), pro_tag: String(m.pro_tag), standard: m.standard,
      global: m.global, all_customers: m.all_customers ?? false, customers: releaseForm(m.customers ?? []),
    };
    formFehler = null;
    offen = true;
  }

  /** An existing own server keeps serving its customer: preselect that release. */
  function releaseOwner() {
    if (!bearbeitet || !f.global) return;
    const owner = f.customers.find((c) => c.customer_id === app.sitzung?.mandant.id);
    if (owner) owner.released = true;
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
      standard: !f.global && f.standard,
      all_customers: f.global ? f.all_customers : undefined,
      customers: f.global
        ? f.customers.map((c) => ({
            customer_id: c.customer_id, released: c.released,
            sender_name: c.ownSender ? c.sender_name : '', sender_address: c.ownSender ? c.sender_address : '', reply_to: c.ownSender ? c.reply_to : '',
          }))
        : undefined,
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
      ? await anfrage('POST', `mailserver/${bearbeitet.id}`, daten)
      : await anfrage('POST', 'mailserver', daten);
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
    const r = await anfrage<{ an?: string; doppelt?: boolean }>('POST', `mailserver/${m.id}/test`);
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
    const r = await anfrage('POST', `mailserver/${m.id}/standard`);
    // Erst die Liste neu laden, dann melden: so passen Meldung, Kennzeichen und Löschsperre zusammen.
    await laden();
    laeuft = false;
    meldung =
      r.status === 200
        ? { art: 'ok', bei: m.id, text: `„${m.bezeichnung}“ ist jetzt der Standard. Neue Newsletter und alle Bestätigungs-Mails gehen darüber.` }
        : { art: 'fehler', bei: m.id, text: r.fehler ?? '' };
  }

  async function loeschen(m: Mailserver) {
    laeuft = true;
    const r = await anfrage('POST', `mailserver/${m.id}/loeschen`);
    laeuft = false;
    loeschFrage = null;
    meldung = r.status === 200 ? { art: 'ok', text: `„${m.bezeichnung}“ ist gelöscht.` } : { art: 'fehler', text: r.fehler ?? '' };
    await laden();
  }

  /** Warum ein Mailserver nicht gelöscht werden kann, oder null. */
  function loeschSperre(m: Mailserver): string | null {
    if (m.global) {
      const used = names(m.customers ?? [], (r) => r.is_default || r.open_campaigns > 0);
      return used ? `Er ist noch in Benutzung bei: ${used}.` : null;
    }
    if ((liste ?? []).length <= 1) return 'Es ist der einzige Mailserver; ohne ihn gehen keine Mails hinaus.';
    if (m.standard) return 'Er ist der Standard. Machen Sie zuerst über „Zum Standard machen“ einen anderen zum Standard.';
    if (m.in_benutzung > 0) return `Er ist für ${m.in_benutzung === 1 ? 'einen Newsletter' : `${zahl(m.in_benutzung)} Newsletter`} eingeplant, der noch nicht fertig ist.`;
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
      (f.host.trim().toLowerCase() !== bearbeitet.host.toLowerCase() ||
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

  const usedBy = $derived(names(bearbeitet?.customers ?? [], (r) => r.is_default || r.open_campaigns > 0));

  const grenze = (n: number) => (n > 0 ? zahl(n) : 'ohne Grenze');

  function releasedFor(m: Mailserver): string {
    if (m.all_customers) return 'alle Newsletter';
    return names(m.customers ?? [], (r) => r.released) || 'noch niemanden';
  }
</script>

<Kopf titel="Mailserver" text="Über welches Postfach Newsletter, Bestätigungs-Mails und Willkommens-Mails hinausgehen, und mit welchem Absender.">
  {#snippet aktionen()}
    {#if liste && liste.length}<Button onclick={neu}><Plus size={16} aria-hidden="true" />Mailserver anlegen</Button>{/if}
  {/snippet}
</Kopf>

{#if meldung && meldung.bei === undefined}<div class="mb-4"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}
{#if liste && liste.length && !liste.some((m) => m.usable)}
  <div class="mb-4"><Meldung art="warnung">Für den gerade gewählten Newsletter gehen keine Mails hinaus: Kein Mailserver ist für ihn freigegeben. Bitte bei einem Mailserver „Bearbeiten“ wählen und den Newsletter freigeben, oder einen eigenen anlegen.</Meldung></div>
{:else if liste && liste.length && !liste.some((m) => m.standard)}
  <div class="mb-4"><Meldung art="warnung">Noch kein Standard gewählt. Bitte bei einem Mailserver „Zum Standard machen“ wählen; bis dahin gehen keine Bestätigungs-Mails hinaus.</Meldung></div>
{/if}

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
      <Button onclick={neu}><Plus size={16} aria-hidden="true" />Ersten Mailserver anlegen</Button>
    </section>
  {:else}
    <ul class="m-0 grid list-none gap-3 p-0 2xl:grid-cols-2">
      {#each liste as m (m.id)}
        {@const sperre = loeschSperre(m)}
        {@const testLabel = testLaeuft === m.id ? 'Wird geschickt …' : 'Test-Mail an mich'}
        <li class="flex min-w-0 flex-col gap-3 rounded-xl border p-4">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <strong class="truncate">{m.bezeichnung}</strong>
              {#if m.standard}<span class="rounded-full bg-brand-soft px-2 text-xs font-medium text-brand">Standard</span>{/if}
              {#if m.global}<span class="rounded-full border px-2 text-xs font-medium text-muted-foreground">{operator ? 'Für mehrere Newsletter' : 'Vom Betreiber bereitgestellt'}</span>{/if}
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
            {#if !m.global || operator}
              <dt class="text-muted-foreground">Server</dt><dd class="m-0 min-w-0 break-words">{m.host}, Port {m.port}</dd>
              <dt class="text-muted-foreground">Verschlüsselung</dt><dd class="m-0">{VERSCHLUESSELUNG[m.tls]}</dd>
              <dt class="text-muted-foreground">Anmeldung</dt><dd class="m-0 min-w-0 break-words">{m.benutzer ? `${m.benutzer}, Passwort ${m.passwort_status}` : 'ohne Anmeldung'}</dd>
            {/if}
            {#if m.antwort_an}<dt class="text-muted-foreground">Antworten an</dt><dd class="m-0 min-w-0 break-words">{m.antwort_an}</dd>{/if}
            <dt class="text-muted-foreground">Höchstens</dt><dd class="m-0">{grenze(m.pro_minute)} pro Minute, {grenze(m.pro_stunde)} pro Stunde, {grenze(m.pro_tag)} pro Tag{m.global ? ', für alle Newsletter zusammen' : ''}</dd>
            {#if m.global && operator}
              <dt class="text-muted-foreground">Freigegeben für</dt><dd class="m-0 min-w-0 break-words">{releasedFor(m)}</dd>
              <dt class="text-muted-foreground">Standard bei</dt><dd class="m-0 min-w-0 break-words">{names(m.customers ?? [], (r) => r.is_default) || 'niemandem'}</dd>
            {/if}
          </dl>
          {#if m.global && operator && !m.usable}<p class="m-0 text-xs text-muted-foreground">Für den gerade gewählten Newsletter nicht freigegeben. Freigeben geht über „Bearbeiten“.</p>{/if}
          <div class="mt-auto flex flex-wrap gap-2">
            {#if m.usable || (m.global && operator)}
              <Button variant="outline" size="sm" onclick={() => (checking = m)} aria-label="Verbindung testen ({m.bezeichnung})">
                <PlugZap size={14} aria-hidden="true" />Verbindung testen
              </Button>
            {/if}
            <Button variant="outline" size="sm" disabled={testLaeuft !== null} onclick={() => testen(m)} aria-label="{testLabel} ({m.bezeichnung})">
              <Send size={14} aria-hidden="true" />{testLabel}
            </Button>
            {#if !m.global || operator}
              <Button variant="outline" size="sm" onclick={() => bearbeiten(m)} aria-label="{m.bezeichnung} bearbeiten">Bearbeiten</Button>
            {/if}
            {#if !m.standard && m.usable}
              <Button variant="outline" size="sm" disabled={laeuft} onclick={() => zumStandard(m)} aria-label="{m.bezeichnung} zum Standard machen">Zum Standard machen</Button>
            {/if}
            {#if m.global && !operator}
              <!-- Only the operator changes, deletes or assigns a shared server. -->
            {:else if sperre}
              <Button variant="outline" size="sm" disabled aria-label="{m.bezeichnung} löschen" aria-describedby="loesch-grund-{m.id}">Löschen</Button>
            {:else}
              <Button variant="destructive" size="sm" onclick={() => (loeschFrage = m)} aria-label="{m.bezeichnung} löschen">Löschen</Button>
            {/if}
            {#if !m.global}
              <Assign type="mail_server" ids={[m.id]} what={`Mailserver „${m.bezeichnung}“`} ariaLabel="{m.bezeichnung} einem anderen Newsletter zuweisen" ondone={laden} />
            {/if}
          </div>
          <!-- Ergebnis von Test-Mail und Standard-Wechsel direkt unter den Knöpfen (Konzept §7). -->
          {#if meldung && meldung.bei === m.id}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
          {#if sperre && (!m.global || operator)}<p id="loesch-grund-{m.id}" class="m-0 text-xs text-muted-foreground">Löschen nicht möglich: {sperre}</p>{/if}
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
      {#if bearbeitet}<p class="m-0 text-sm"><ObjectHistory type="mailserver" id={bearbeitet.id} back="/mailserver" backLabel="zu den Mailservern" /></p>{/if}
      {#if operator && !bearbeitet?.global}
        <!-- The hint stays outside the label: otherwise its words (e.g. "Passwort") become part of the box's name. -->
        <div class="text-sm">
          <label class="flex items-start gap-2.5">
            <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" bind:checked={f.global} onchange={releaseOwner} aria-describedby="ms-global-hint" />
            <span>Für mehrere Newsletter</span>
          </label>
          <p id="ms-global-hint" class="m-0 pl-[26px] text-xs text-muted-foreground">{bearbeitet ? 'Aus diesem Mailserver wird ein gemeinsamer. Zugangsdaten und Passwort bleiben, der bisherige Newsletter nutzt ihn weiter. Zurückstellen lässt sich das nicht.' : 'Sie richten ihn einmal ein und geben ihn frei. Die Newsletter sehen Absender und Grenzen, aber keine Zugangsdaten.'}</p>
        </div>
      {/if}
      <Feld id="ms-bezeichnung" titel="Bezeichnung" hinweis={f.global ? 'Sehen auch die Newsletter, z. B. „Versand-Postfach“.' : 'Nur für Sie, z. B. „Praxis-Postfach“.'}>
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
      {#if f.global}
        <fieldset class="m-0 grid min-w-0 gap-3 border-0 p-0">
          <legend class="mb-1 text-sm font-semibold">Freigabe für Newsletter</legend>
          <p class="m-0 text-xs text-muted-foreground">Freigegebene Newsletter können ihn als Standard wählen. Ein eigener Absender muss beim Mail-Anbieter bestätigt sein.</p>
          <label class="flex items-center gap-2.5 text-sm">
            <input type="checkbox" class="size-4 accent-[var(--color-brand)]" bind:checked={f.all_customers} />
            Alle Newsletter, auch später angelegte
          </label>
          {#each f.customers as c (c.customer_id)}
            <div class="grid gap-2 rounded-lg border p-3" role="group" aria-label="Newsletter {c.name}">
              <label class="flex min-w-0 items-center gap-2.5 text-sm font-medium">
                <input type="checkbox" class="size-4 shrink-0 accent-[var(--color-brand)]" checked={f.all_customers || c.released} disabled={f.all_customers} onchange={(e) => (c.released = e.currentTarget.checked)} />
                <span class="min-w-0 break-words">Newsletter „{c.name}“</span>
              </label>
              {#if f.all_customers || c.released}
                <label class="flex items-center gap-2.5 pl-6.5 text-sm text-muted-foreground">
                  <input type="checkbox" class="size-4 shrink-0 accent-[var(--color-brand)]" bind:checked={c.ownSender} />
                  Eigener Absender
                </label>
                {#if c.ownSender}
                  <div class="grid gap-3 pl-6.5">
                    <Feld id="release-name-{c.customer_id}" titel="Name"><Input id="release-name-{c.customer_id}" autocomplete="off" bind:value={c.sender_name} /></Feld>
                    <Feld id="release-address-{c.customer_id}" titel="E-Mail-Adresse"><Input id="release-address-{c.customer_id}" type="email" autocomplete="off" bind:value={c.sender_address} /></Feld>
                    <Feld id="release-reply-{c.customer_id}" titel="Antworten gehen an (freiwillig)"><Input id="release-reply-{c.customer_id}" type="email" autocomplete="off" bind:value={c.reply_to} /></Feld>
                  </div>
                {/if}
              {/if}
            </div>
          {/each}
        </fieldset>
      {:else}
      {#if bearbeitet?.standard}
        <p class="m-0 text-sm text-muted-foreground">Dies ist der Standard. Um das zu ändern, machen Sie in der Liste einen anderen Mailserver über „Zum Standard machen“ zum Standard.</p>
      {:else}
        <label class="flex items-center gap-2.5 text-sm">
          <input type="checkbox" class="size-4 accent-[var(--color-brand)]" bind:checked={f.standard} disabled={!bearbeitet && !(liste ?? []).some((m) => m.usable)} />
          Standard: neue Newsletter und alle Bestätigungs-Mails gehen hierüber
        </label>
      {/if}
      {/if}
      {#if bearbeitet?.global && usedBy}
        <Meldung art="warnung">In Benutzung bei: {usedBy}. Ändern Sie Postausgang, Passwort oder Absender, geht beim Speichern zuerst eine Test-Mail mit den neuen Angaben an Sie. Nur wenn sie rausgeht, wird umgestellt. Ändern sich Server, Port, Verschlüsselung oder Benutzer, werden freigegebene Versände angehalten, bis der Newsletter sie fortsetzt.</Meldung>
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
