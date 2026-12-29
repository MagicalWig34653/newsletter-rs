<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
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
  // Claude (KI-Hilfe im Mail-Editor), set in its own dialog so the page stays one screen: the key is only ever written
  // here, never shown again.
  let claudeOpen = $state(false);
  let claudeError = $state<string | null>(null);
  let claudeKey = $state('');
  let claudeModel = $state('');
  // A number input binds a number once typed in, so compare as text.
  let claudeLimit = $state<string | number>('');
  let askRemove = $state(false);
  const shortModel: Record<string, string> = { 'claude-sonnet-5-6': 'Sonnet 5.6', 'claude-opus-5-6': 'Opus 5.6', 'claude-haiku-5-5': 'Haiku 5.5' };
  const modelNames: Record<string, string> = {
    'claude-sonnet-5-6': 'Claude Sonnet 5.6 (Standard)',
    'claude-opus-5-6': 'Claude Opus 5.6 (gründlicher, teurer)',
    'claude-haiku-5-5': 'Claude Haiku 5.5 (am günstigsten)',
  };

  const installChanged = $derived(!!d && (assistent !== d.assistent_http || internRelay !== d.interne_mailserver || quellen.trim() !== d.foto_quellen || proxys.trim() !== d.proxys));
  const claudeChanged = $derived(!!d && (claudeKey.trim() !== '' || claudeModel !== d.claude.model || String(claudeLimit).trim() !== String(d.claude.daily_limit)));

  function uebernehmen(daten: Daten) {
    d = daten;
    assistent = daten.assistent_http;
    internRelay = daten.interne_mailserver;
    quellen = daten.foto_quellen;
    proxys = daten.proxys;
    resetClaude(daten);
  }

  function resetClaude(daten: Daten) {
    claudeKey = '';
    claudeModel = daten.claude.model;
    claudeLimit = String(daten.claude.daily_limit);
    askRemove = false;
    claudeError = null;
  }

  function openClaude() {
    if (d) resetClaude(d);
    claudeOpen = true;
  }

  async function laden() {
    fehler = null;
    const r = await anfrage<Daten>('GET', 'installation');
    if (r.status === 200) uebernehmen(r.daten);
    else fehler = r.fehler;
  }
  onMount(laden);

  // Saves only the Claude settings; the rest of the page keeps what is typed there.
  async function saveClaude(body: Record<string, unknown>, done: string) {
    if (!d) return;
    laeuft = true;
    claudeError = null;
    const r = await anfrage<Daten>('POST', 'installation', body);
    laeuft = false;
    if (r.status === 200) {
      d = { ...d, claude: r.daten.claude };
      resetClaude(d);
      claudeOpen = false;
      meldung = { art: 'ok', text: done };
    } else claudeError = r.fehler ?? '';
  }

  function submitClaude(e: SubmitEvent) {
    e.preventDefault();
    if (!d) return;
    const body: Record<string, unknown> = {};
    if (claudeKey.trim() !== '') body.claude_key = claudeKey.trim();
    if (claudeModel !== d.claude.model) body.claude_model = claudeModel;
    if (String(claudeLimit).trim() !== String(d.claude.daily_limit)) body.claude_daily_limit = Number(String(claudeLimit).trim());
    void saveClaude(body, 'Gespeichert. Die KI-Hilfe nutzt die neuen Angaben ab sofort.');
  }

  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    if (!d) return;
    laeuft = true;
    meldung = null;
    const r = await anfrage<Daten>('POST', 'installation', {
      assistent_http: assistent,
      interne_mailserver: internRelay,
      foto_quellen: quellen.trim(),
      proxys: proxys.trim(),
    });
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
    <!-- Two columns: chat and AI on the left, the network on the right; „Speichern“ under the shorter right one, so the
         page stays one screen (the AI help has its own dialog). -->
    <div class="grid content-start gap-4">
      <section class="grid gap-3 rounded-xl border p-5" aria-labelledby="assistent-titel">
        <div>
          <h2 id="assistent-titel" class="text-base">Zugang für den Assistenten</h2>
          <p class="m-0 text-sm text-muted-foreground">Mit dem Zugang kann ein KI-Assistent (z. B. im Chat) Newsletter vorbereiten, testen und nach Freigabe verschicken. Die Anmeldung dort läuft verschlüsselt mit Benutzerkonto und Passkey.</p>
        </div>
        <label class="flex items-start gap-3 text-sm">
          <input type="checkbox" class="mt-0.5 size-4 shrink-0" bind:checked={assistent} />
          <span><strong>Öffentlichen Zugang einschalten</strong><span class="block text-muted-foreground">Adresse für den Assistenten:</span><span class="block [overflow-wrap:anywhere] text-muted-foreground">{d.assistent_adresse}</span></span>
        </label>
      </section>

      <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="quellen-titel">
        <h2 id="quellen-titel" class="m-0 text-base">Fotos aus dem Chat</h2>
        <Feld id="foto-quellen" titel="Erlaubte Quellen" hinweis="Adressen wie https://chat.example.org, mehrere mit Komma trennen. Nur von dort lädt das Programm Fotos. Leer: Fotos aus dem Chat sind aus.">
          <Input id="foto-quellen" autocomplete="off" bind:value={quellen} />
        </Feld>
      </section>

      <section class="grid gap-2 rounded-xl border p-5" aria-labelledby="claude-titel" data-testid="claude-settings">
        <div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-2">
          <h2 id="claude-titel" class="m-0 text-base">KI-Hilfe im Mail-Editor (Claude)</h2>
          <Button type="button" size="sm" variant="outline" onclick={openClaude}>{d.claude.key_set ? 'Ändern …' : 'Einrichten …'}</Button>
        </div>
        <p class="m-0 text-sm text-muted-foreground" data-testid="claude-state"><strong class="text-foreground">{d.claude.key_set ? 'Schlüssel gespeichert' : 'Noch kein Schlüssel'}</strong>{d.claude.key_set ? ` · ${shortModel[d.claude.model] ?? d.claude.model} · ${d.claude.daily_limit} Vorschläge pro Person am Tag` : ' · KI-Hilfe gesperrt'}</p>
      </section>
    </div>
    <div class="grid content-start gap-4">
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

      <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="proxy-titel">
        <h2 id="proxy-titel" class="m-0 text-base">Weitergeleitete Besucher-Adressen</h2>
        <Feld id="proxys" titel="Zusätzliche Proxys" hinweis="Verbindungen aus privaten Netzen (Docker, Firmennetz) gelten ohnehin als eigener Proxy. Nur eintragen, wenn der Proxy eine öffentliche Adresse hat, z. B. 203.0.113.7 oder 203.0.113.0/24.">
          <Input id="proxys" autocomplete="off" bind:value={proxys} />
        </Feld>
      </section>
      <div><Button type="submit" disabled={laeuft || !installChanged}>Speichern</Button></div>
    </div>

    {#if meldung}<div class="lg:col-span-2"><Meldung art={meldung.art}>{meldung.text}</Meldung></div>{/if}
  </form>
{/if}

{#if d}
  <Dialog.Root bind:open={claudeOpen}>
    <Dialog.Content class="sm:max-w-lg" data-testid="claude-dialog">
      <Dialog.Header>
        <Dialog.Title>KI-Hilfe im Mail-Editor (Claude)</Dialog.Title>
        <Dialog.Description>Mit einem Schlüssel von Claude können alle, die Entwürfe bearbeiten dürfen, sich im Mail-Editor Texte vorschlagen lassen. Vorschläge ändern nichts von selbst. An Claude geht nur der Inhalt der Mail, nie eine Empfängeradresse.</Dialog.Description>
      </Dialog.Header>
      <form class="grid gap-4" onsubmit={submitClaude} novalidate>
        <Feld id="claude-key" titel={d.claude.key_set ? 'Neuer Schlüssel (ersetzt den gespeicherten)' : 'Schlüssel von Claude'} hinweis="Aus der Claude-Konsole kopieren (Bereich „API keys“). Er wird verschlüsselt abgelegt und nirgends wieder angezeigt.">
          <Input id="claude-key" type="password" autocomplete="off" spellcheck={false} bind:value={claudeKey} />
        </Feld>
        <Feld id="claude-model" titel="Modell" hinweis="Sonnet passt für die meisten Mails, Opus arbeitet gründlicher, Haiku reicht für kurze Texte.">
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
              <Button type="button" size="sm" variant="destructive" disabled={laeuft} onclick={() => saveClaude({ claude_key_remove: true }, 'Der Schlüssel ist entfernt. Die KI-Hilfe ist im Mail-Editor gesperrt, bis ein neuer eingetragen ist.')}>Ja, entfernen</Button>
              <Button type="button" size="sm" variant="outline" onclick={() => (askRemove = false)}>Abbrechen</Button>
            </div>
          {:else}
            <div><Button type="button" size="sm" variant="outline" onclick={() => (askRemove = true)}>Schlüssel entfernen …</Button></div>
          {/if}
        {/if}
        {#if claudeError}<Meldung art="fehler">{claudeError}</Meldung>{/if}
        <Dialog.Footer>
          <Button type="button" variant="outline" onclick={() => (claudeOpen = false)}>Abbrechen</Button>
          <Button type="submit" disabled={laeuft || !claudeChanged}>Speichern</Button>
        </Dialog.Footer>
      </form>
    </Dialog.Content>
  </Dialog.Root>
{/if}
