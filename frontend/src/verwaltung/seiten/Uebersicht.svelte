<script lang="ts">
  import { onMount } from 'svelte';
  import { anfrage, app, datum, href, prozent, zahl } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type Letzter = {
    id: number;
    betreff: string;
    zustand: string;
    freigegeben: string | null;
    gesendet: number;
    offen: number;
    fehlgeschlagen: number;
    zustellquote: number | null;
    abmeldequote: number | null;
  };
  type Daten = {
    angemeldet: number;
    unbestaetigt: number;
    abgemeldet: number;
    bereinigt: number;
    unzustellbar: number;
    letzter_versand: Letzter | null;
    heute_gesendet: number;
    warnungen: { art: string; text: string; versand?: number }[];
  };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);

  onMount(async () => {
    const r = await anfrage<Daten>('GET', 'uebersicht');
    if (r.status === 200) d = r.daten;
    else fehler = r.fehler;
  });

  const kachel = 'rounded-xl border bg-card p-4 sm:p-5';
</script>

<Kopf titel="Übersicht" text="Wie es um den Newsletter steht." />

{#if fehler}
  <Meldung>{fehler}</Meldung>
{:else if !d}
  <Laden />
{:else}
  {#if d.warnungen.length}
    <section class="mb-6 flex flex-col gap-2" aria-label="Warnungen">
      {#each d.warnungen as w (`${w.art}-${w.versand ?? ''}-${w.text}`)}
        <Meldung art="warnung">
          {w.text}
          {#if w.versand && app.darf('versand.lesen')}
            <a class="ml-1 font-medium underline underline-offset-4" href={href(`/campaigns/${w.versand}`)}>Zum Versand</a>
          {/if}
        </Meldung>
      {/each}
    </section>
  {/if}

  <h2 class="text-base font-semibold">Auf einen Blick</h2>
  <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
    <a class="{kachel} hover:bg-muted" href={href('/empfaenger?status=angemeldet')}>
      <div class="text-sm text-muted-foreground">Angemeldet</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight" data-testid="zahl-angemeldet">{zahl(d.angemeldet)}</div>
      <div class="mt-1 text-xs text-muted-foreground">bekommen den Newsletter</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/empfaenger?status=unbestaetigt')}>
      <div class="text-sm text-muted-foreground">Unbestätigt</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight">{zahl(d.unbestaetigt)}</div>
      <div class="mt-1 text-xs text-muted-foreground">warten auf die Bestätigung</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/empfaenger?status=abgemeldet')}>
      <div class="text-sm text-muted-foreground">Abgemeldet</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight">{zahl(d.abgemeldet)}</div>
      <div class="mt-1 text-xs text-muted-foreground">bekommen nichts mehr</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/empfaenger?status=unzustellbar')}>
      <div class="text-sm text-muted-foreground">Unzustellbar</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight">{zahl(d.unzustellbar)}</div>
      <div class="mt-1 text-xs text-muted-foreground">letzte Sendung gescheitert</div>
    </a>
  </div>

  <h2 class="mt-8 text-base font-semibold">Letzter Versand</h2>
  {#if d.letzter_versand}
    {@const l = d.letzter_versand}
    <div class="{kachel} grid gap-4 sm:grid-cols-[1fr_auto]">
      <div class="min-w-0">
        <div class="truncate text-lg font-medium">{l.betreff}</div>
        <div class="text-sm text-muted-foreground">Freigegeben am {datum(l.freigegeben)} · {l.zustand}</div>
        {#if app.darf('versand.lesen')}
          <a class="mt-2 inline-block text-sm font-medium text-brand underline-offset-4 hover:underline" href={href(`/campaigns/${l.id}`)}>Bericht ansehen</a>
        {/if}
      </div>
      <dl class="m-0 grid grid-cols-3 gap-4 text-center sm:min-w-80">
        <div><dt class="text-xs text-muted-foreground">Zugestellt</dt><dd class="m-0 text-xl font-semibold">{zahl(l.gesendet)}</dd></div>
        <div><dt class="text-xs text-muted-foreground">Zustellquote</dt><dd class="m-0 text-xl font-semibold">{prozent(l.zustellquote)}</dd></div>
        <div><dt class="text-xs text-muted-foreground">Abmeldequote</dt><dd class="m-0 text-xl font-semibold">{prozent(l.abmeldequote)}</dd></div>
      </dl>
    </div>
  {:else}
    <p class="text-sm text-muted-foreground">Noch kein Newsletter freigegeben.{#if app.darf('versand.lesen')} Geschrieben und freigegeben wird unter <a class="font-medium underline underline-offset-4" href={href('/drafts')}>Entwürfe</a>.{/if}</p>
  {/if}
  <p class="mt-4 text-xs text-muted-foreground">Heute versendet: {zahl(d.heute_gesendet)} Mails · Bereinigt: {zahl(d.bereinigt)}</p>
{/if}
