<script lang="ts">
  import { onMount } from 'svelte';
  import { anfrage, app, fassung, href, oderStrich } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Daten = {
    absender: string;
    oeffentliche_adresse: string;
    akzentfarbe: string;
    einwilligung_version: string;
    texte: { ueberschrift: string; einleitung: string; knopf: string; thema: string };
    versuche: number;
    rueckmeldung_an: number;
  };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);

  onMount(async () => {
    const r = await anfrage<Daten>('GET', 'einstellungen');
    if (r.status === 200) d = r.daten;
    else fehler = r.fehler;
  });
</script>

<Kopf titel="Einstellungen" text="Nur zum Ansehen. Geändert wird in der Konfiguration des Servers; Zugangsdaten erscheinen hier nie." />

<div class="mb-4">
  <Meldung art="info">
    Absender, Postfach und Versandgrenzen stehen jetzt je Mailserver{#if app.darf('mailserver.verwalten')}: <a href={href('/mailserver')}>zu den Mailservern</a>{:else} unter „Mailserver“ (dafür braucht es das Recht, Mailserver einzurichten){/if}.
  </Meldung>
</div>

{#if fehler}
  <Meldung>{fehler}</Meldung>
{:else if !d}
  <Laden />
{:else}
  <div class="grid gap-4 lg:grid-cols-2">
    <section class="rounded-xl border p-5" aria-labelledby="absender">
      <h2 id="absender" class="text-base">Absender und Darstellung</h2>
      <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        <dt class="text-muted-foreground">Absender (Standard-Mailserver)</dt><dd class="m-0">{oderStrich(d.absender)}</dd>
        <dt class="text-muted-foreground">Öffentliche Adresse</dt><dd class="m-0 break-all">{d.oeffentliche_adresse}</dd>
        <dt class="text-muted-foreground">Akzentfarbe</dt>
        <dd class="m-0 flex items-center gap-2"><span class="inline-block size-4 rounded border bg-brand" aria-hidden="true"></span><span>Farbcode {d.akzentfarbe}</span></dd>
        <dt class="text-muted-foreground">Einwilligungstext</dt><dd class="m-0">{fassung(d.einwilligung_version)}<span class="block text-xs text-muted-foreground">Wird bei jeder Anmeldung als Nachweis gespeichert.</span></dd>
      </dl>
    </section>
    <section class="rounded-xl border p-5" aria-labelledby="grenzen">
      <h2 id="grenzen" class="text-base">Versand</h2>
      <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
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
