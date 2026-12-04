<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, datum } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Meldung from '../Meldung.svelte';

  const s = $derived(app.sitzung!);
  let gesendet = $state(false);
  let fehler = $state<string | null>(null);
  let laeuft = $state(false);

  async function linkAnfordern() {
    laeuft = true;
    const r = await anfrage('POST', 'passwort-vergessen', { email: s.benutzer.email });
    laeuft = false;
    if (r.status === 200) gesendet = true;
    else fehler = r.fehler;
  }

  const BESCHREIBUNG: Record<string, string> = {
    'kontakte.lesen': 'Empfänger und Übersicht ansehen',
    'kontakte.anlegen': 'Empfänger anlegen',
    'kontakte.aendern': 'Adresse eines Empfängers ändern',
    'kontakte.abmelden': 'Empfänger abmelden',
    'kontakte.export': 'Empfänger exportieren',
    'versand.lesen': 'Versände ansehen',
    'versand.bearbeiten': 'Entwürfe bearbeiten und testen',
    'versand.freigeben': 'Versand freigeben und anhalten',
    'import.ausfuehren': 'Mailchimp-Import',
    'benutzer.verwalten': 'Benutzer verwalten',
    'gruppen.verwalten': 'Gruppen und Rechte verwalten',
    'einstellungen.lesen': 'Einstellungen ansehen',
    'assistent.lesen': 'Assistent: lesen',
    'assistent.versenden': 'Assistent: Entwürfe und Versand',
  };
</script>

<Kopf titel="Konto" text="Ihr Zugang zur Newsletter-Verwaltung." />

<div class="grid gap-4 lg:grid-cols-2">
  <section class="rounded-xl border p-5" aria-labelledby="person">
    <h2 id="person" class="text-base">Person</h2>
    <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
      <dt class="text-muted-foreground">Name</dt><dd class="m-0">{s.benutzer.name}</dd>
      <dt class="text-muted-foreground">E-Mail</dt><dd class="m-0 break-all">{s.benutzer.email}</dd>
      <dt class="text-muted-foreground">Gruppen</dt><dd class="m-0">{s.benutzer.gruppen.join(', ') || 'keine'}</dd>
      <dt class="text-muted-foreground">Angelegt</dt><dd class="m-0">{datum(s.benutzer.angelegt)}</dd>
    </dl>
    <h3 class="mt-6 mb-2 text-sm">Passwort ändern</h3>
    {#if gesendet}
      <Meldung art="ok">Ein Link zum Festlegen eines neuen Passworts ist an {s.benutzer.email} unterwegs (60 Minuten gültig).</Meldung>
    {:else}
      <p class="text-sm text-muted-foreground">Sie bekommen einen Link per E-Mail. Nach dem Festlegen werden alle Sitzungen beendet.</p>
      {#if fehler}<div class="mb-3"><Meldung>{fehler}</Meldung></div>{/if}
      <Button variant="outline" disabled={laeuft} onclick={linkAnfordern}>Link per E-Mail anfordern</Button>
    {/if}
  </section>
  <section class="rounded-xl border p-5" aria-labelledby="rechte">
    <h2 id="rechte" class="text-base">Rechte</h2>
    {#if s.rechte.length === 0}
      <p class="text-sm text-muted-foreground">Keine. Eine Person mit Zugang zu „Personen & Rechte“ kann Ihnen eine Gruppe zuweisen.</p>
    {:else}
      <ul class="m-0 flex list-none flex-col gap-1 p-0 text-sm">
        {#each s.rechte as r (r)}<li>{BESCHREIBUNG[r] ?? r}</li>{/each}
      </ul>
    {/if}
  </section>
</div>
