<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage, app, fassung, oderStrich, zahl } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Daten = {
    absender: string;
    oeffentliche_adresse: string;
    akzentfarbe: string;
    einwilligung_version: string;
    texte: { ueberschrift: string; einleitung: string; knopf: string; thema: string };
    grenzen: { pro_minute: number; pro_stunde: number; pro_tag: number };
    versuche: number;
    rueckmeldung_an: number;
  };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);

  let name = $state('');
  let nameFehler = $state<string | null>(null);
  let gespeichert = $state(false);
  let laeuft = $state(false);
  const darfAendern = $derived(app.darf('einstellungen.aendern'));

  onMount(async () => {
    const r = await anfrage<Daten>('GET', 'einstellungen');
    if (r.status === 200) {
      d = r.daten;
      name = r.daten.absender;
    } else fehler = r.fehler;
  });

  async function absenderSpeichern(e: SubmitEvent) {
    e.preventDefault();
    laeuft = true;
    nameFehler = null;
    gespeichert = false;
    const r = await anfrage<{ absender: string }>('POST', 'einstellungen/absender', { name });
    laeuft = false;
    if (r.status === 200 && d) {
      d.absender = r.daten.absender;
      name = r.daten.absender;
      if (app.sitzung) app.sitzung.absender = r.daten.absender;
      gespeichert = true;
    } else nameFehler = r.fehler;
  }

  const grenze = (n: number) => (n > 0 ? zahl(n) : 'ohne Grenze');
</script>

<Kopf titel="Einstellungen" text="Den Absendernamen ändern Sie hier. Alles Übrige steht in der Konfiguration des Servers; Zugangsdaten erscheinen hier nie." />

{#if fehler}
  <Meldung>{fehler}</Meldung>
{:else if !d}
  <Laden />
{:else}
  <div class="grid gap-4 lg:grid-cols-2">
    <section class="rounded-xl border p-5" aria-labelledby="absender">
      <h2 id="absender" class="text-base">Absender und Darstellung</h2>
      {#if darfAendern}
        <form class="mb-4 grid gap-3" onsubmit={absenderSpeichern} novalidate>
          <Feld id="absender-name" titel="Absendername" hinweis="So erscheint der Name im Postfach der Empfänger, vor der Absenderadresse. Gilt sofort für alle weiteren Mails." fehler={nameFehler}>
            <Input id="absender-name" autocomplete="off" maxlength={80} bind:value={name} oninput={() => (gespeichert = false)} />
          </Feld>
          <div class="flex items-center gap-3">
            <Button type="submit" disabled={laeuft || !name.trim() || name.trim() === d.absender}>Speichern</Button>
            {#if gespeichert}<span class="text-sm text-muted-foreground" role="status">Gespeichert.</span>{/if}
          </div>
        </form>
      {/if}
      <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        {#if !darfAendern}<dt class="text-muted-foreground">Absender</dt><dd class="m-0">{oderStrich(d.absender)}</dd>{/if}
        <dt class="text-muted-foreground">Öffentliche Adresse</dt><dd class="m-0 break-all">{d.oeffentliche_adresse}</dd>
        <dt class="text-muted-foreground">Akzentfarbe</dt>
        <dd class="m-0 flex items-center gap-2"><span class="inline-block size-4 rounded border bg-brand" aria-hidden="true"></span><span>Farbcode {d.akzentfarbe}</span></dd>
        <dt class="text-muted-foreground">Einwilligungstext</dt><dd class="m-0">{fassung(d.einwilligung_version)}<span class="block text-xs text-muted-foreground">Wird bei jeder Anmeldung als Nachweis gespeichert.</span></dd>
      </dl>
    </section>
    <section class="rounded-xl border p-5" aria-labelledby="grenzen">
      <h2 id="grenzen" class="text-base">Versand</h2>
      <p class="mt-0 text-sm text-muted-foreground">Höchstens so viele Mails gehen hinaus, damit der Mail-Anbieter sie nicht abweist.</p>
      <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        <dt class="text-muted-foreground">Pro Minute</dt><dd class="m-0">{grenze(d.grenzen.pro_minute)}</dd>
        <dt class="text-muted-foreground">Pro Stunde</dt><dd class="m-0">{grenze(d.grenzen.pro_stunde)}</dd>
        <dt class="text-muted-foreground">Pro Tag</dt><dd class="m-0">{grenze(d.grenzen.pro_tag)}</dd>
        <dt class="text-muted-foreground">Zustellversuche je Mail</dt><dd class="m-0">{d.versuche}</dd>
        <dt class="text-muted-foreground">Bericht per E-Mail nach dem Versand</dt><dd class="m-0">{d.rueckmeldung_an === 0 ? 'aus (Berichte stehen hier unter „Versände“)' : `an ${d.rueckmeldung_an} ${d.rueckmeldung_an === 1 ? 'Adresse' : 'Adressen'}`}</dd>
      </dl>
    </section>
    <section class="rounded-xl border p-5 lg:col-span-2" aria-labelledby="texte">
      <h2 id="texte" class="text-base">Texte der Anmeldeseite</h2>
      <dl class="m-0 grid gap-3 text-sm sm:grid-cols-[12rem_1fr]">
        <dt class="text-muted-foreground">Überschrift</dt><dd class="m-0">{oderStrich(d.texte.ueberschrift)}</dd>
        <dt class="text-muted-foreground">Einleitung</dt><dd class="m-0 whitespace-pre-wrap">{oderStrich(d.texte.einleitung)}</dd>
        <dt class="text-muted-foreground">Knopf</dt><dd class="m-0">{oderStrich(d.texte.knopf)}</dd>
        <dt class="text-muted-foreground">Thema</dt><dd class="m-0">{oderStrich(d.texte.thema)}</dd>
      </dl>
    </section>
  </div>
{/if}
