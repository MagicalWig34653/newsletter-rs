<script lang="ts">
  import { onMount } from 'svelte';
  import { PlugZap, Plus, Send, Server } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, href, zahl, zeit } from '../api.svelte';
  import BounceMailbox, { type Bounces } from '../BounceMailbox.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import MailServerCheck from '../MailServerCheck.svelte';
  import Meldung from '../Meldung.svelte';
  import StatusLabel from '../StatusLabel.svelte';

  /**
   * Mail servers belong to the whole installation (card 9BF35111) and are only the access (card CE415332): which
   * newsletter sends over which one follows from its sender (page „Absender“). Access data and managing the servers
   * are for the operator only.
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
    antwort_an: string;
    pro_minute: number;
    pro_stunde: number;
    pro_tag: number;
    /** The default of all newsletters. */
    standard: boolean;
    /** The chosen newsletter sends over this one. */
    used_here: boolean;
    in_benutzung: number;
    /** Operator only: the newsletters whose sender goes out over it. */
    assigned_to?: string[];
    /** The senders going out over it („Name <Adresse>“). */
    senders: string[];
    /** Operator only: where returned mail is collected from. */
    bounces?: Bounces | null;
  };

  type Formular = {
    bezeichnung: string;
    host: string;
    port: string;
    tls: string;
    benutzer: string;
    passwort: string;
    pro_minute: string;
    pro_stunde: string;
    pro_tag: string;
  };

  const VERSCHLUESSELUNG: Record<string, string> = {
    required: 'STARTTLS (üblich, Port 587)',
    wrapper: 'TLS von Anfang an (Port 465)',
    none: 'Keine (nur für Testserver)',
  };

  let liste = $state<Mailserver[] | null>(null);
  let operator = $state(false);
  let fehler = $state<string | null>(null);
  /** Feedback; with `bei` it stands at the card of that mail server, otherwise above the list. */
  let meldung = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string; bei?: number } | null>(null);
  let laeuft = $state(false);
  let testLaeuft = $state<number | null>(null);
  let checking = $state<Mailserver | null>(null);
  let collecting = $state<Mailserver | null>(null);

  let offen = $state(false);
  let bearbeitet = $state<Mailserver | null>(null);
  let f = $state<Formular>(leer());
  let formFehler = $state<string | null>(null);
  let loeschFrage = $state<Mailserver | null>(null);

  function leer(): Formular {
    return {
      bezeichnung: '', host: '', port: '587', tls: 'required', benutzer: '', passwort: '', pro_minute: '10',
      pro_stunde: '60', pro_tag: '500',
    };
  }

  async function laden() {
    fehler = null;
    const r = await anfrage<{ mailserver: Mailserver[]; operator: boolean }>('GET', 'mail-servers');
    if (r.status !== 200) {
      fehler = r.fehler;
      return;
    }
    operator = r.daten.operator;
    liste = r.daten.mailserver;
  }
  onMount(laden);

  function neu() {
    bearbeitet = null;
    f = leer();
    formFehler = null;
    offen = true;
  }

  function bearbeiten(m: Mailserver) {
    bearbeitet = m;
    f = {
      bezeichnung: m.bezeichnung, host: m.host ?? '', port: String(m.port ?? ''), tls: m.tls ?? 'required',
      benutzer: m.benutzer ?? '', passwort: '', pro_minute: String(m.pro_minute), pro_stunde: String(m.pro_stunde),
      pro_tag: String(m.pro_tag),
    };
    formFehler = null;
    offen = true;
  }

  const ganz = (t: string) => (/^\d+$/.test(t.trim()) ? Number(t.trim()) : -1);

  // The refusal is at the very bottom of the dialog, behind the fixed footer: bring it to the middle.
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
      // No success signal if something is still missing afterwards (password gone because the target changed).
      const jetzt = (liste ?? []).find((m) => m.id === (altId ?? neuId));
      meldung = jetzt?.passwort_fehlt
        ? { art: 'warnung', text: `„${name}“ ist gespeichert, aber das Passwort fehlt: Bitte über „Bearbeiten“ eintragen. Bis dahin gehen über diesen Mailserver keine Mails hinaus.` }
        : { art: 'ok', text: bearbeitet ? `„${name}“ ist gespeichert.${testSentTo ? ` Die Test-Mail mit den neuen Angaben ist an ${testSentTo} unterwegs.` : ''}` : `„${name}“ ist angelegt. Legen Sie unter „Absender“ an, wer darüber verschickt.` };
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

  /** Why a mail server cannot be deleted, or null. */
  function loeschSperre(m: Mailserver): string | null {
    if (m.senders.length) return `Absender versenden darüber: ${m.senders.join(', ')}. Wählen Sie dort unter „Absender“ zuerst einen anderen Mailserver.`;
    if (m.in_benutzung > 0) return `Er ist für ${m.in_benutzung === 1 ? 'einen Versand' : `${zahl(m.in_benutzung)} Versände`} eingeplant, der noch nicht fertig ist.`;
    return null;
  }

  /**
   * The stored password applies only to the target it was entered for (as in the program: server ignoring
   * case, port, user, and no encryption instead of an existing one). If one of these changes,
   * it is lost on saving and has to be entered again.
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

  /** Note below the password field; matches the state on the card (stored, missing, unreadable). */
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
  const inUse = $derived(!!bearbeitet && (!!bearbeitet.assigned_to?.length || bearbeitet.in_benutzung > 0));

  const grenze = (n: number) => (n > 0 ? zahl(n) : 'ohne Grenze');
</script>

<Kopf titel="Mailserver">
  {#snippet details()}Über welchen Postausgang Mails hinausgehen. Name, Adresse und DNS-Einträge stehen unter <a class="text-brand underline underline-offset-2" href={href('/senders')}>„Absender“</a>.{/snippet}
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
    <ul class="m-0 grid list-none gap-3 p-0 2xl:grid-cols-2">
      {#each liste as m (m.id)}
        {@const sperre = loeschSperre(m)}
        {@const testLabel = testLaeuft === m.id ? 'Wird geschickt …' : 'Test-Mail an mich'}
        <li class="list-row flex min-w-0 flex-col gap-3 rounded-xl border p-4">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <strong class="min-w-0 [overflow-wrap:anywhere]">{m.bezeichnung}</strong>
              {#if m.used_here && liste.length > 1}<span class="rounded-sm border px-2 text-xs font-medium text-muted-foreground">Versendet diesen Newsletter</span>{/if}
            </div>
            <div class="text-sm [overflow-wrap:anywhere] text-muted-foreground">{m.senders.length ? `Absender: ${m.senders.join(', ')}` : 'Noch kein Absender'}</div>
          </div>
          {#if m.passwort_fehlt}
            <Meldung art="fehler">Passwort fehlt – bitte über „Bearbeiten“ eintragen. Bis dahin gehen über diesen Mailserver keine Mails hinaus.</Meldung>
          {:else if m.passwort_problem}
            <Meldung art="fehler">{m.passwort_problem}</Meldung>
          {/if}
          <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
            {#if operator}
              <dt class="text-muted-foreground">Server</dt><dd class="m-0 min-w-0 break-words">{m.host}, Port {m.port}</dd>
              <dt class="text-muted-foreground">Verschlüsselung</dt><dd class="m-0">{VERSCHLUESSELUNG[m.tls ?? 'required']}</dd>
              <dt class="text-muted-foreground">Anmeldung</dt><dd class="m-0 min-w-0 break-words">{m.benutzer ? `${m.benutzer}, Passwort ${m.passwort_status}` : 'ohne Anmeldung'}</dd>
            {/if}
            <dt class="text-muted-foreground">Höchstens</dt><dd class="m-0">{grenze(m.pro_minute)} pro Minute, {grenze(m.pro_stunde)} pro Stunde, {grenze(m.pro_tag)} pro Tag</dd>
            {#if operator}
              <dt class="text-muted-foreground">Genutzt von</dt><dd class="m-0 min-w-0 break-words">{m.assigned_to?.length ? `Newsletter ${newsletterNames(m.assigned_to)}` : 'noch keinem Newsletter'}</dd>
              <dt class="text-muted-foreground">Rückläufer</dt>
              <dd class="m-0 min-w-0 break-words">
                {#if !m.bounces}<StatusLabel status="neutral" word="Werden nicht abgeholt" />
                {:else if m.bounces.error}<StatusLabel status="failed" word="Abholen gestört: {m.bounces.error}" />
                {:else}
                  <StatusLabel status={m.bounces.checked_at ? 'ok' : 'unchecked'} word="Aus {m.bounces.username}{m.bounces.checked_at ? `, zuletzt ${zeit(m.bounces.checked_at)}` : ', noch nicht abgeholt'}" />
                {/if}
                <button type="button" class="ml-1 cursor-pointer text-brand underline underline-offset-2" onclick={() => (collecting = m)} aria-label="Rückläufer abholen {m.bounces ? 'ändern' : 'einrichten'} ({m.bezeichnung})">{m.bounces ? 'Ändern' : 'Einrichten'}</button>
              </dd>
            {/if}
          </dl>
          <div class="mt-auto flex flex-wrap gap-2">
            <Button variant="outline" size="sm" onclick={() => (checking = m)} aria-label="Verbindung testen ({m.bezeichnung})">
              <PlugZap size={14} aria-hidden="true" />Verbindung testen
            </Button>
            <Button variant="outline" size="sm" disabled={testLaeuft !== null || !m.senders.length} onclick={() => testen(m)} aria-label="{testLabel} ({m.bezeichnung})" aria-describedby={m.senders.length ? undefined : `ohne-absender-${m.id}`}>
              <Send size={14} aria-hidden="true" />{testLabel}
            </Button>
            {#if operator}
              <Button variant="outline" size="sm" onclick={() => bearbeiten(m)} aria-label="{m.bezeichnung} bearbeiten">Bearbeiten</Button>
              {#if sperre}
                <Button variant="outline" size="sm" disabled aria-label="{m.bezeichnung} löschen" aria-describedby="loesch-grund-{m.id}">Löschen</Button>
              {:else}
                <Button variant="destructive" size="sm" onclick={() => (loeschFrage = m)} aria-label="{m.bezeichnung} löschen">Löschen</Button>
              {/if}
            {/if}
          </div>
          {#if !m.senders.length}<p id="ohne-absender-{m.id}" class="m-0 text-xs text-muted-foreground">Eine Test-Mail geht, sobald unter „Absender“ ein Absender diesen Mailserver nutzt. „Verbindung testen“ geht schon jetzt.</p>{/if}
          <!-- Result of the test mail right below the buttons (concept §7). -->
          {#if meldung && meldung.bei === m.id}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
          {#if sperre && operator}<p id="loesch-grund-{m.id}" class="m-0 text-xs text-muted-foreground">Löschen nicht möglich: {sperre}</p>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<MailServerCheck bind:server={checking} />

<BounceMailbox bind:server={collecting} saved={async (id, text) => { await laden(); meldung = { art: 'ok', bei: id, text }; }} />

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
      {#if inUse}
        <Meldung art="warnung">Dieser Mailserver ist in Benutzung. Ändern Sie Postausgang oder Passwort, geht beim Speichern zuerst eine Test-Mail mit den neuen Angaben an Sie. Nur wenn sie rausgeht, wird umgestellt. Ändern sich Server, Port, Verschlüsselung oder Benutzer, werden freigegebene Versände angehalten, bis sie jemand fortsetzt.</Meldung>
      {/if}
      {#if formFehler}<div use:zeigen><Meldung>{formFehler}</Meldung></div>{/if}
      <!-- Stays visible at the bottom while scrolling, so that „Speichern“ is reachable on small screens too. -->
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
