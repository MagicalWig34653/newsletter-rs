<script lang="ts">
  import { onMount } from 'svelte';
  import { KeyRound, RectangleEllipsis } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, angemeldet, app, geheZu, href, type Sitzung } from './api.svelte';
  import AuthRahmen from './AuthRahmen.svelte';
  import Codefeld from './Codefeld.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import Laden from './Laden.svelte';
  import Meldung from './Meldung.svelte';
  import NeuesPasswort from './NeuesPasswort.svelte';
  import { geraetename, passkeyErzeugen, passkeyFehler, passkeysMoeglich } from './passkey';

  const token = new URLSearchParams(app.suche).get('token') ?? '';
  let zustand = $state<'pruefen' | 'gueltig' | 'ungueltig' | 'ausfall' | 'fertig'>('pruefen');
  let grund = $state('');
  let person = $state({ name: '', email: '', eingerichtet: false, passkeys: true, absender: '', noch_minuten: 0, zweistufig: false, passwort_erlaubt: false, hat_passwort: false, replaces_access: false });
  // Passwort oder Passkey: Die Person wählt; ohne Passwort-Erlaubnis bleibt nur der Passkey.
  let wahl = $state<'passwort' | 'passkey' | null>(null);
  let fertigMit = $state<'passwort' | 'passkey'>('passkey');
  let passwort = $state('');
  let code = $state('');
  let fehler = $state<string | null>(null);
  let codeFehler = $state<string | null>(null);
  let laeuft = $state(false);
  const moeglich = passkeysMoeglich();

  const restzeit = $derived.by(() => {
    const m = person.noch_minuten;
    if (m > 120) return `${Math.floor(m / 60)} Stunden`;
    return m === 1 ? '1 Minute' : `${m} Minuten`;
  });

  async function pruefen() {
    zustand = 'pruefen';
    document.title = 'Anmeldung einrichten · Newsletter-Verwaltung';
    if (!token) {
      zustand = 'ungueltig';
      grund = 'Der Link ist unvollständig. Bitte den Link aus der E-Mail vollständig öffnen.';
      return;
    }
    const r = await anfrage<typeof person>('GET', `einrichten?token=${encodeURIComponent(token)}`);
    if (r.status === 200) {
      person = r.daten;
      if (!person.passwort_erlaubt) wahl = 'passkey';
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

  async function fertig(sitzung: Sitzung, mit: 'passwort' | 'passkey') {
    await angemeldet(sitzung);
    fertigMit = mit;
    zustand = 'fertig';
  }

  /** Fehler zur zweiten Stufe (falscher Code, Sperre) gehören ans Codefeld. */
  function melden(r: { status: number; daten: unknown; fehler?: string | null }) {
    const amCode = person.zweistufig && (r.status === 429 || (r.daten as { feld?: string }).feld === 'code');
    if (amCode) codeFehler = r.fehler ?? null;
    else fehler = r.fehler ?? null;
  }

  async function passwortSpeichern(e: SubmitEvent) {
    e.preventDefault();
    if (laeuft) return;
    laeuft = true;
    fehler = codeFehler = null;
    const r = await anfrage<Sitzung>('POST', 'einrichten/passwort', { token, passwort, code });
    if (r.status === 200) await fertig(r.daten, 'passwort');
    else melden(r);
    laeuft = false;
  }

  async function einrichten() {
    if (laeuft) return;
    laeuft = true;
    fehler = codeFehler = null;
    try {
      const o = await anfrage<Record<string, unknown>>('POST', 'einrichten/optionen', { token });
      if (o.status !== 200) {
        fehler = o.fehler;
        return;
      }
      let antwort: Record<string, unknown>;
      try {
        antwort = await passkeyErzeugen(o.daten);
      } catch (err) {
        fehler = passkeyFehler(err);
        return;
      }
      const r = await anfrage<Sitzung>('POST', 'einrichten', { token, name: geraetename(), credential: antwort, code });
      if (r.status === 200) await fertig(r.daten, 'passkey');
      else melden(r);
    } finally {
      laeuft = false;
    }
  }
</script>

{#snippet codefeld()}
  {#if person.zweistufig}
    <Codefeld id="einrichten-code" titel="Code aus der App" bind:wert={code} fehler={codeFehler} wiederherstellung hinweis="Ihre zweite Stufe bleibt eingeschaltet. Ein Link per E-Mail ersetzt sie nicht." />
  {/if}
{/snippet}

<AuthRahmen>
  {#if zustand === 'pruefen'}
    <Laden form="formular" karten={0} text="Link wird geprüft …" />
  {:else if zustand === 'ausfall'}
    <h1>Link noch nicht geprüft</h1>
    <div class="meldung"><Ladefehler text={grund} erneut={pruefen} /></div>
  {:else if zustand === 'ungueltig'}
    <h1>Link nicht gültig</h1>
    <div class="meldung"><Meldung>{grund}</Meldung></div>
    <p class="einleitung">Einen neuen Link bekommen Sie auf der Anmeldeseite unter „Passwort vergessen? Link per E-Mail anfordern“ oder von der Person, die Sie eingeladen hat.</p>
    <Button class="knopf" variant="outline" href={href('/')}>Zur Anmeldung</Button>
  {:else if zustand === 'fertig'}
    <h1>{fertigMit === 'passwort' ? 'Passwort gespeichert' : 'Passkey eingerichtet'}</h1>
    <div class="meldung">
      <Meldung art="ok">
        {fertigMit === 'passwort'
          ? 'Sie sind angemeldet. Künftig melden Sie sich mit E-Mail-Adresse und diesem Passwort an. Auf einem neuen Gerät kommt zusätzlich ein Code per E-Mail.'
          : 'Sie sind angemeldet. Künftig melden Sie sich mit diesem Passkey an. Weitere Geräte fügen Sie unter „Mein Konto“ hinzu.'}
      </Meldung>
    </div>
    <Button class="knopf knopf-marke" onclick={() => geheZu('/', true)}>Weiter zur Verwaltung</Button>
  {:else}
    <span class="symbol" aria-hidden="true">
      {#if wahl === 'passwort'}<RectangleEllipsis size={22} />{:else}<KeyRound size={22} />{/if}
    </span>
    <h1 class="break-words">Willkommen, {person.name}.</h1>
    <p class="einleitung">
      {#if person.replaces_access}
        Ihr Zugang wird zurückgesetzt. Sobald Sie hier etwas Neues einrichten, gelten das bisherige Passwort und die bisherigen Passkeys nicht mehr. Offene Anmeldungen werden beendet.
      {:else if person.eingerichtet}
        Legen Sie fest, wie Sie sich wieder anmelden. Offene Anmeldungen werden beendet{person.hat_passwort ? ', gemerkte Geräte vergessen' : ''}.
      {:else}
        Sie wurden zur Newsletter-Verwaltung von {person.absender} eingeladen. {!person.passwort_erlaubt ? 'Richten Sie jetzt Ihren Passkey ein, dann melden Sie sich künftig ohne Passwort an.' : wahl === null ? 'Wie möchten Sie sich künftig anmelden?' : ''}
      {/if}
    </p>
    <dl class="m-0 mb-5 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 rounded-lg border px-4 py-3 text-sm">
      <dt class="text-muted-foreground">Name</dt><dd class="m-0 break-words">{person.name}</dd>
      <dt class="text-muted-foreground">Adresse</dt><dd class="m-0 wrap-anywhere">{person.email}</dd>
    </dl>
    {#if fehler && wahl !== 'passwort'}<div class="meldung"><Meldung>{fehler}</Meldung></div>{/if}
    {#if wahl === null}
      <div class="flex flex-col gap-2.5">
        <button type="button" class="wahl" onclick={() => { wahl = 'passwort'; fehler = null; }}>
          <RectangleEllipsis size={20} aria-hidden="true" />
          <span><strong>Passwort</strong>Ein Kennwort, das Sie sich merken oder im Browser speichern. Auf einem neuen Gerät kommt zusätzlich ein Code per E-Mail.</span>
        </button>
        <button type="button" class="wahl" disabled={!moeglich || !person.passkeys} onclick={() => { wahl = 'passkey'; fehler = null; }}>
          <KeyRound size={20} aria-hidden="true" />
          <span><strong>Passkey</strong>Ihr Gerät meldet Sie an, mit Fingerabdruck, Gesicht oder PIN. Sie müssen sich nichts merken.</span>
        </button>
      </div>
      <p class="hinweis !mt-4">Der Link gilt noch {restzeit}.</p>
    {:else if wahl === 'passwort'}
      <form class="flex flex-col gap-3" onsubmit={passwortSpeichern} novalidate>
        <input type="email" name="email" autocomplete="username" value={person.email} readonly hidden />
        <NeuesPasswort bind:wert={passwort} bind:fehler />
        {@render codefeld()}
        <Button type="submit" class="knopf knopf-marke" disabled={laeuft}>{laeuft ? 'Wird gespeichert …' : 'Passwort speichern'}</Button>
      </form>
      <p class="hinweis">Der Link gilt noch {restzeit}.</p>
    {:else}
      {#if !person.passkeys}
        <div class="meldung"><Meldung>Die Anmeldung mit Passkey ist auf diesem Server noch nicht eingerichtet. Bitte die Verwaltung des Servers fragen.</Meldung></div>
      {:else if !moeglich}
        <div class="meldung"><Meldung>Dieser Browser kann keine Passkeys. Bitte einen aktuellen Browser verwenden.</Meldung></div>
      {/if}
      <div class="flex flex-col gap-3">
        {@render codefeld()}
        <Button class="knopf knopf-marke" disabled={laeuft || !moeglich || !person.passkeys} onclick={einrichten}>
          <KeyRound size={17} aria-hidden="true" />
          {laeuft ? 'Warte auf den Passkey …' : 'Passkey einrichten'}
        </Button>
      </div>
      {#if person.hat_passwort && !person.replaces_access}<p class="hinweis">Ihr Passwort bleibt gültig. Ändern oder entfernen können Sie es unter „Mein Konto“.</p>{/if}
      <p class="hinweis">Ihr Gerät fragt nach Fingerabdruck, Gesicht oder PIN. Der Link gilt noch {restzeit}.</p>
    {/if}
    {#if wahl !== null && person.passwort_erlaubt}
      <p class="hinweis">
        <button type="button" class="cursor-pointer py-1 underline underline-offset-4 hover:text-foreground" onclick={() => { wahl = null; fehler = null; }}>Zurück zur Auswahl</button>
      </p>
    {/if}
  {/if}
</AuthRahmen>

<style>
  .wahl {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 15px 16px;
    text-align: left;
    font-size: 13px;
    line-height: 1.6;
    color: var(--muted-foreground);
    border: 1px solid var(--border);
    border-radius: 9px;
    cursor: pointer;
  }
  .wahl:hover:not(:disabled) {
    border-color: var(--akzent, #0054a3);
    background: var(--muted);
  }
  .wahl:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .wahl :global(svg) {
    flex: none;
    margin-top: 3px;
    color: var(--foreground);
  }
  .wahl strong {
    display: block;
    font-size: 15px;
    color: var(--foreground);
  }
</style>
