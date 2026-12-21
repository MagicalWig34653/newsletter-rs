<script lang="ts">
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, datum, href, prozent, zahl } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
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
    handed_over_rate: number | null;
    abmeldequote: number | null;
  };
  const setupTasks = {
    mail_server: { text: 'Richten Sie den Postausgang ein, damit der Newsletter Mails senden kann.', path: '/mailserver', label: 'Mailserver einrichten' },
    test_email: { text: 'Schicken Sie sich eine Test-Mail über den Standard-Mailserver und prüfen Sie Ihr Postfach.', path: '/mailserver', label: 'Mailserver für Test-Mail öffnen' },
    assistant_test_address: { text: 'Hinterlegen Sie, an wen der Assistent Test-Mails schicken darf.', path: '/einstellungen', label: 'Adresse für Test-Mails eintragen' },
    report_address: { text: 'Legen Sie fest, wer den Bericht nach dem Versand per E-Mail erhält.', path: '/einstellungen', label: 'Adresse für Versandberichte eintragen' },
    backup_passkey: { text: 'Legen Sie einen Passkey auf einem zweiten Gerät an, damit Sie sich auch bei einem Geräteverlust anmelden können.', path: '/konto', label: 'Zweiten Passkey hinzufügen' },
  };
  type SetupTask = keyof typeof setupTasks;
  type Daten = {
    angemeldet: number;
    unbestaetigt: number;
    abgemeldet: number;
    bereinigt: number;
    unzustellbar: number;
    letzter_versand: Letzter | null;
    hat_entwurf: boolean;
    heute_gesendet: number;
    warnungen: { art: string; text: string; versand?: number }[];
    setup_tasks?: SetupTask[];
  };
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<Daten>('GET', 'uebersicht');
    if (r.status === 200) d = r.daten;
    else fehler = r.fehler;
  }
  onMount(laden);

  const kachel = 'rounded-xl border bg-card p-4 sm:p-5';
  // Mit und ohne Versand gleich hoch (mindestens so hoch wie die gefüllte Karte, auch mit den breiteren Schriften der CI), damit die Zeile darunter nicht springt.
  const versandHoehe = 'min-h-[12.5rem] sm:min-h-[7.4rem]';
  // Beispielwerte für den Platzhalter (Laden.svelte): nur die Länge zählt, sie erscheinen nie als Text.
  const BEISPIEL: Daten = {
    angemeldet: 1234,
    unbestaetigt: 1234,
    abgemeldet: 1234,
    bereinigt: 1234,
    unzustellbar: 1234,
    letzter_versand: {
      id: 0,
      betreff: 'Newsletter der Beispielpraxis',
      zustand: 'fertig verschickt',
      freigegeben: '2026-12-14T10:00:00',
      gesendet: 1234,
      offen: 0,
      fehlgeschlagen: 0,
      handed_over_rate: 0.99,
      abmeldequote: 0.01,
    },
    hat_entwurf: false,
    heute_gesendet: 1234,
    warnungen: [],
    setup_tasks: [],
  };
</script>

<Kopf titel="Übersicht" text="Wie es um den Newsletter steht." />

{#snippet inhalt(d: Daten, mailServerMissing = false)}
  <!-- Noch gar keine Empfänger: die Nullen treten zurück, der nächste Schritt steht darunter. -->
  {@const zahlfarbe = d.angemeldet + d.unbestaetigt + d.abgemeldet + d.bereinigt === 0 ? 'text-muted-foreground' : ''}
  <h2 class="text-base font-semibold">Auf einen Blick</h2>
  <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
    <a class="{kachel} hover:bg-muted" href={href('/empfaenger?status=angemeldet')}>
      <div class="text-sm text-muted-foreground">Angemeldet</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight {zahlfarbe}" data-testid="zahl-angemeldet"><span class="laden-wert">{zahl(d.angemeldet)}</span></div>
      <div class="mt-1 text-sm text-muted-foreground sm:text-xs">{d.angemeldet === 1 ? 'bekommt' : 'bekommen'} den Newsletter</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/empfaenger?status=unbestaetigt')}>
      <div class="text-sm text-muted-foreground">Unbestätigt</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight {zahlfarbe}"><span class="laden-wert">{zahl(d.unbestaetigt)}</span></div>
      <div class="mt-1 text-sm text-muted-foreground sm:text-xs">{d.unbestaetigt === 1 ? 'wartet' : 'warten'} auf die Bestätigung</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/empfaenger?status=abgemeldet')}>
      <div class="text-sm text-muted-foreground">Abgemeldet</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight {zahlfarbe}"><span class="laden-wert">{zahl(d.abgemeldet)}</span></div>
      <div class="mt-1 text-sm text-muted-foreground sm:text-xs">{d.abgemeldet === 1 ? 'bekommt' : 'bekommen'} nichts mehr</div>
    </a>
    <a class="{kachel} hover:bg-muted" href={href('/empfaenger?status=unzustellbar')}>
      <div class="text-sm text-muted-foreground">Unzustellbar</div>
      <div class="mt-1 text-3xl font-semibold tracking-tight {zahlfarbe}"><span class="laden-wert">{zahl(d.unzustellbar)}</span></div>
      <div class="mt-1 text-sm text-muted-foreground sm:text-xs">letzte Sendung nicht angekommen</div>
    </a>
  </div>

  <h2 class="mt-8 text-base font-semibold lg:mt-4">Letzter Versand</h2>
  {#if d.letzter_versand}
    {@const l = d.letzter_versand}
    <div class="{kachel} {versandHoehe} grid gap-4 sm:grid-cols-[1fr_auto]">
      <div class="min-w-0">
        <div class="truncate text-lg font-medium"><span class="laden-wert">{l.betreff}</span></div>
        <div class="text-sm text-muted-foreground">Freigegeben am <span class="laden-wert">{datum(l.freigegeben)} · {l.zustand}</span></div>
        {#if app.darf('versand.lesen')}
          <a class="laden-wert mt-2 inline-block text-sm font-medium text-brand underline-offset-4 hover:underline" href={href(`/campaigns/${l.id}`)}>Bericht ansehen</a>
        {/if}
      </div>
      <dl class="m-0 grid grid-cols-3 gap-4 text-center sm:min-w-80">
        <div><dt class="text-xs text-muted-foreground">Übergeben</dt><dd class="m-0 text-xl font-semibold"><span class="laden-wert">{zahl(l.gesendet)}</span></dd></div>
        <div><dt class="text-xs text-muted-foreground">Übergabequote</dt><dd class="m-0 text-xl font-semibold"><span class="laden-wert">{prozent(l.handed_over_rate)}</span></dd></div>
        <div><dt class="text-xs text-muted-foreground">Abmeldequote</dt><dd class="m-0 text-xl font-semibold"><span class="laden-wert">{prozent(l.abmeldequote)}</span></dd></div>
      </dl>
    </div>
  {:else if !d.hat_entwurf}
    <div class="{kachel} {versandHoehe} flex flex-col items-start justify-center gap-3 sm:flex-row sm:items-center sm:justify-between">
      <div>
        <p class="m-0 font-medium">Noch kein Newsletter verschickt.</p>
        {#if !mailServerMissing}
          <p class="m-0 text-sm text-muted-foreground">Vor dem Versand kommt eine Test-Mail an Sie.</p>
        {/if}
      </div>
      {#if !mailServerMissing && app.darf('versand.bearbeiten')}
        <Button href={href('/drafts/neu')}>Ersten Entwurf schreiben</Button>
      {/if}
    </div>
  {:else}
    <div class="{kachel} {versandHoehe}"><p class="m-0 text-sm text-muted-foreground">Noch kein Newsletter freigegeben.{#if app.darf('versand.lesen')}{' '}Geschrieben und freigegeben wird unter <a class="font-medium underline underline-offset-4" href={href('/drafts')}>Entwürfe</a>.{/if}</p></div>
  {/if}
  <p class="mt-4 text-sm text-muted-foreground lg:mt-2 lg:mb-0">Heute versendet: <span class="laden-wert">{zahl(d.heute_gesendet)}</span> {d.heute_gesendet === 1 ? 'Mail' : 'Mails'} · <span class="whitespace-nowrap">Dauerhaft ausgeschlossen: <span class="laden-wert">{zahl(d.bereinigt)}</span></span></p>
{/snippet}

{#snippet setupChecklist(pendingTasks: SetupTask[], first: boolean)}
  <section class={first ? 'mb-8 lg:mb-4' : 'mt-6 lg:mt-4'} aria-labelledby="setup-heading">
    <h2 id="setup-heading" class="text-base font-semibold">Noch offen</h2>
    <ul class="m-0 list-none divide-y rounded-xl border bg-card px-4 sm:px-5">
      {#each pendingTasks as task (task)}
        {@const details = setupTasks[task]}
        <li class="py-3 text-sm lg:flex lg:items-center lg:justify-between lg:gap-4 lg:py-1.5">
          <p class="m-0 text-muted-foreground">{details.text}</p>
          {#if task === 'mail_server'}
            <Button class="mt-2 lg:mt-0 lg:shrink-0" href={href(details.path)}>{details.label}</Button>
          {:else}
            <a class="mt-1 inline-flex min-h-8 items-center font-medium lg:mt-0 lg:shrink-0 text-brand underline underline-offset-4" href={href(details.path)}>{details.label}</a>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/snippet}

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !d}
  <div class="page-scroll"><Laden form="kacheln">{@render inhalt(BEISPIEL)}</Laden></div>
{:else}
  {@const pendingTasks = d.setup_tasks?.filter((task) => Object.hasOwn(setupTasks, task)) ?? []}
  {@const needsMailServer = pendingTasks.includes('mail_server')}
  {@const mailServerMissing = needsMailServer || d.warnungen.some((warning) => warning.art === 'mailserver')}
  {@const warnings = d.warnungen.filter((warning) => warning.art !== 'mailserver' || !needsMailServer)}
  <div class="page-scroll inhalt-ein">
  {#if needsMailServer}{@render setupChecklist(pendingTasks, true)}{/if}
  {@render inhalt(d, mailServerMissing)}
  {#if !needsMailServer && pendingTasks.length}{@render setupChecklist(pendingTasks, false)}{/if}

  {#if warnings.length}
    <section class="mt-6 flex flex-col gap-2 lg:mt-4" aria-label="Warnungen">
      {#each warnings as w (`${w.art}-${w.versand ?? ''}-${w.text}`)}
        <Meldung art="warnung">
          {w.text}
          {#if w.art === 'absendername' && app.darf('mailserver.verwalten')}
            <a class="ml-1 font-medium underline underline-offset-4" href={href('/mailserver')}>Zu den Mailservern</a>
          {/if}
          {#if w.versand && app.darf('versand.lesen')}
            <a class="ml-1 font-medium underline underline-offset-4" href={href(`/campaigns/${w.versand}`)}>Zum Versand</a>
          {/if}
        </Meldung>
      {/each}
    </section>
  {/if}
  </div>
{/if}
