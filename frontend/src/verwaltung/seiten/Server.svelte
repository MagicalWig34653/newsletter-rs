<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Claude = { key_set: boolean; model: string; models: string[]; daily_limit: number };
  type Daten = { assistent_http: boolean; interne_mailserver: boolean; assistent_adresse: string; foto_quellen: string; proxys: string; adresse: string; claude: Claude };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);
  let assistent = $state(false);
  let internRelay = $state(false);
  let quellen = $state('');
  let proxys = $state('');
  // Claude (KI-Hilfe im Mail-Editor): the key is only ever written here, never shown again.
  let claudeKey = $state('');
  let claudeModel = $state('');
  // A number input binds a number once typed in, so compare as text.
  let claudeLimit = $state<string | number>('');
  let askRemove = $state(false);
  const modelNames: Record<string, string> = {
    'claude-sonnet-5-5': 'Claude Sonnet 5.5 (schnell und günstig)',
    'claude-opus-5-5': 'Claude Opus 5.5 (gründlicher, teurer)',
  };

  const installChanged = $derived(!!d && (assistent !== d.assistent_http || internRelay !== d.interne_mailserver || quellen.trim() !== d.foto_quellen || proxys.trim() !== d.proxys));
  const claudeChanged = $derived(!!d && (claudeKey.trim() !== '' || claudeModel !== d.claude.model || String(claudeLimit).trim() !== String(d.claude.daily_limit)));
  const geaendert = $derived(installChanged || claudeChanged);

  function uebernehmen(daten: Daten) {
    d = daten;
    assistent = daten.assistent_http;
    internRelay = daten.interne_mailserver;
    quellen = daten.foto_quellen;
    proxys = daten.proxys;
    claudeKey = '';
    claudeModel = daten.claude.model;
    claudeLimit = String(daten.claude.daily_limit);
    askRemove = false;
  }

  async function laden() {
    fehler = null;
    const r = await anfrage<Daten>('GET', 'installation');
    if (r.status === 200) uebernehmen(r.daten);
    else fehler = r.fehler;
  }
  onMount(laden);

  async function removeKey() {
    laeuft = true;
    meldung = null;
    const r = await anfrage<Daten>('POST', 'installation', { claude_key_remove: true });
    laeuft = false;
    if (r.status === 200) {
      uebernehmen(r.daten);
      meldung = { art: 'ok', text: 'Der Schlüssel ist entfernt. Die KI-Hilfe ist im Mail-Editor gesperrt, bis ein neuer eingetragen ist.' };
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    if (!d) return;
    laeuft = true;
    meldung = null;
    // Only what changed goes along, so a Claude change does not touch the rest (and its log entry).
    const body: Record<string, unknown> = {};
    if (installChanged) Object.assign(body, { assistent_http: assistent, interne_mailserver: internRelay, foto_quellen: quellen.trim(), proxys: proxys.trim() });
    if (claudeKey.trim() !== '') body.claude_key = claudeKey.trim();
    if (claudeModel !== d.claude.model) body.claude_model = claudeModel;
    if (String(claudeLimit).trim() !== String(d.claude.daily_limit)) body.claude_daily_limit = Number(String(claudeLimit).trim());
    const r = await anfrage<Daten>('POST', 'installation', body);
    laeuft = false;
    if (r.status === 200) {
      uebernehmen(r.daten);
      meldung = { art: 'ok', text: 'Gespeichert. Die Änderung gilt nach wenigen Sekunden, ein Neustart ist nicht nötig.' };
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }
</script>

<Kopf titel="Server" text="Einstellungen der ganzen Installation. Texte, Farben und Adressen eines Newsletters stehen unter „Einstellungen“." />

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !d}
  <Laden form="formular" />
{:else}
  <form class="grid max-w-3xl items-start gap-4 lg:max-w-none lg:grid-cols-2" onsubmit={speichern} novalidate>
    <section class="grid gap-3 rounded-xl border p-5" aria-labelledby="assistent-titel">
      <div>
        <h2 id="assistent-titel" class="text-base">Zugang für den Assistenten</h2>
        <p class="m-0 text-sm text-muted-foreground">Mit dem Zugang kann ein KI-Assistent (z. B. im Chat) Newsletter vorbereiten, testen und nach Freigabe verschicken. Die Anmeldung dort läuft verschlüsselt mit Benutzerkonto und Passkey.</p>
      </div>
      <label class="flex items-start gap-3 text-sm">
        <input type="checkbox" class="mt-0.5 size-4 shrink-0" bind:checked={assistent} />
        <span><strong>Öffentlichen Zugang einschalten</strong><span class="block break-all text-muted-foreground">Adresse für den Assistenten: {d.assistent_adresse}</span></span>
      </label>
    </section>

    <section class="grid gap-3 rounded-xl border p-5" aria-labelledby="relay-titel">
      <div>
        <h2 id="relay-titel" class="text-base">Mailserver im eigenen Netz</h2>
        <p class="m-0 text-sm text-muted-foreground">Normalerweise nimmt das Programm nur Mailserver mit öffentlicher Adresse an. So kann niemand das Programm dazu bringen, Dienste im Haus anzusprechen. Läuft Ihr Relay im eigenen Netz (z. B. ein Postfix im selben Docker-Netz), erlauben Sie das hier.</p>
      </div>
      <label class="flex items-start gap-3 text-sm">
        <input type="checkbox" class="mt-0.5 size-4 shrink-0" bind:checked={internRelay} />
        <span><strong>Mailserver mit privater Adresse erlauben</strong><span class="block text-muted-foreground">Gilt für alle Mailserver dieser Installation, auch für schon gespeicherte. Ist es aus, gehen Mails über einen solchen Mailserver nicht hinaus.</span></span>
      </label>
    </section>

    <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="quellen-titel">
      <h2 id="quellen-titel" class="m-0 text-base">Fotos aus dem Chat</h2>
      <Feld id="foto-quellen" titel="Erlaubte Quellen" hinweis="Adressen wie https://chat.example.org, mehrere mit Komma trennen. Nur von dort lädt das Programm Fotos. Leer: Fotos aus dem Chat sind aus.">
        <Input id="foto-quellen" autocomplete="off" bind:value={quellen} />
      </Feld>
    </section>

    <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="proxy-titel">
      <h2 id="proxy-titel" class="m-0 text-base">Weitergeleitete Besucher-Adressen</h2>
      <Feld id="proxys" titel="Zusätzliche Proxys" hinweis="Verbindungen aus privaten Netzen (Docker, Firmennetz) gelten ohnehin als eigener Proxy. Nur eintragen, wenn der Proxy eine öffentliche Adresse hat, z. B. 203.0.113.7 oder 203.0.113.0/24.">
        <Input id="proxys" autocomplete="off" bind:value={proxys} />
      </Feld>
    </section>

    <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="claude-titel" data-testid="claude-settings">
      <div>
        <h2 id="claude-titel" class="text-base">KI-Hilfe im Mail-Editor (Claude)</h2>
        <p class="m-0 text-sm text-muted-foreground">Mit einem Schlüssel von Claude können alle, die Entwürfe bearbeiten dürfen, sich im Mail-Editor Texte vorschlagen lassen. Vorschläge ändern nichts von selbst. An Claude geht nur der Inhalt der Mail, nie eine Empfängeradresse.</p>
      </div>
      <p class="m-0 text-sm" data-testid="claude-state"><strong>{d.claude.key_set ? 'Schlüssel gespeichert' : 'Noch kein Schlüssel eingetragen'}</strong>{d.claude.key_set ? '. Er wird verschlüsselt abgelegt und nie wieder angezeigt.' : '. Solange er fehlt, ist die KI-Hilfe im Mail-Editor gesperrt.'}</p>
      <Feld id="claude-key" titel={d.claude.key_set ? 'Neuer Schlüssel (ersetzt den gespeicherten)' : 'Schlüssel von Claude'} hinweis="Aus der Claude-Konsole kopieren (Bereich „API keys“). Er wird nur hier eingegeben und nirgends angezeigt.">
        <Input id="claude-key" type="password" autocomplete="off" spellcheck={false} bind:value={claudeKey} />
      </Feld>
      <Feld id="claude-model" titel="Modell" hinweis="Sonnet ist schneller und günstiger, Opus arbeitet gründlicher.">
        <select id="claude-model" class="feld-auswahl h-10 w-full rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={claudeModel}>
          {#each d.claude.models as m (m)}<option value={m}>{modelNames[m] ?? m}</option>{/each}
        </select>
      </Feld>
      <Feld id="claude-limit" titel="Vorschläge pro Person und Tag" hinweis="Begrenzt die Kosten. Wer das Limit erreicht hat, kann am nächsten Tag wieder fragen.">
        <Input id="claude-limit" type="number" inputmode="numeric" min="1" max="1000" bind:value={claudeLimit} />
      </Feld>
      {#if d.claude.key_set}
        {#if askRemove}
          <div class="flex flex-wrap items-center gap-2 rounded-md bg-muted p-2 text-sm">
            <span>Schlüssel wirklich entfernen? Die KI-Hilfe ist dann für alle gesperrt.</span>
            <Button type="button" size="sm" variant="destructive" disabled={laeuft} onclick={removeKey}>Ja, entfernen</Button>
            <Button type="button" size="sm" variant="outline" onclick={() => (askRemove = false)}>Abbrechen</Button>
          </div>
        {:else}
          <div><Button type="button" size="sm" variant="outline" onclick={() => (askRemove = true)}>Schlüssel entfernen …</Button></div>
        {/if}
      {/if}
    </section>

    {#if meldung}<div class="lg:col-span-2"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}
    <div class="lg:col-span-2"><Button type="submit" disabled={laeuft || !geaendert}>Speichern</Button></div>
  </form>
{/if}
