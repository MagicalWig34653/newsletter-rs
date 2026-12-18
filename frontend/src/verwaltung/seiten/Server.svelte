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

  type Daten = { assistent_http: boolean; interne_mailserver: boolean; assistent_adresse: string; foto_quellen: string; proxys: string; adresse: string };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let meldung = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let laeuft = $state(false);
  let assistent = $state(false);
  let internRelay = $state(false);
  let quellen = $state('');
  let proxys = $state('');

  const geaendert = $derived(!!d && (assistent !== d.assistent_http || internRelay !== d.interne_mailserver || quellen.trim() !== d.foto_quellen || proxys.trim() !== d.proxys));

  function uebernehmen(daten: Daten) {
    d = daten;
    assistent = daten.assistent_http;
    internRelay = daten.interne_mailserver;
    quellen = daten.foto_quellen;
    proxys = daten.proxys;
  }

  async function laden() {
    fehler = null;
    const r = await anfrage<Daten>('GET', 'installation');
    if (r.status === 200) uebernehmen(r.daten);
    else fehler = r.fehler;
  }
  onMount(laden);

  async function speichern(e: SubmitEvent) {
    e.preventDefault();
    if (!d) return;
    // Diese Schalter betreffen die Sicherheit der ganzen Installation: erst nach ausdrücklicher Bestätigung.
    const was = [
      assistent !== d.assistent_http ? `Assistenten-Zugang ${assistent ? 'einschalten' : 'ausschalten'}` : '',
      internRelay !== d.interne_mailserver ? `Mailserver im eigenen Netz ${internRelay ? 'erlauben' : 'wieder sperren'}` : '',
      quellen.trim() !== d.foto_quellen ? 'Foto-Quellen ändern' : '',
      proxys.trim() !== d.proxys ? 'Proxy-Adressen ändern' : '',
    ].filter(Boolean);
    if (!confirm(`Wirklich ${was.join(' und ')}? Die Änderung gilt für die ganze Installation, nach wenigen Sekunden überall.`)) return;
    laeuft = true;
    meldung = null;
    const r = await anfrage<Daten>('POST', 'installation', {
      assistent_http: assistent,
      interne_mailserver: internRelay,
      foto_quellen: quellen.trim(),
      proxys: proxys.trim(),
      bestaetigt: true,
    });
    laeuft = false;
    if (r.status === 200) {
      uebernehmen(r.daten);
      meldung = { art: 'ok', text: 'Gespeichert. Die Änderung gilt nach wenigen Sekunden, ein Neustart ist nicht nötig.' };
    } else meldung = { art: 'fehler', text: r.fehler ?? '' };
  }
</script>

<Kopf titel="Server" text="Einstellungen der ganzen Installation. Texte, Farben und Adressen eines Kunden stehen unter „Einstellungen“." />

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !d}
  <Laden form="formular" />
{:else}
  <form class="grid max-w-3xl gap-4" onsubmit={speichern} novalidate>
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
        <p class="m-0 text-sm text-muted-foreground">Normalerweise nimmt das Programm nur Mailserver mit öffentlicher Adresse an. So kann kein Benutzer das Programm dazu bringen, Dienste im Haus anzusprechen. Läuft Ihr Relay im eigenen Netz (z. B. ein Postfix im selben Docker-Netz), erlauben Sie das hier.</p>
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

    {#if meldung}<Meldung art={meldung.art}>{meldung.text}</Meldung>{/if}
    <div><Button type="submit" disabled={laeuft || !geaendert}>Speichern</Button></div>
  </form>
{/if}
