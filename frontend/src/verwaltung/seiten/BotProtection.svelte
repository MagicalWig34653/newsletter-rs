<script lang="ts">
  // Page "Schutz vor Bots" (cards 93BCF6BA, 91DB21BA): what protects each entry, what was turned away and why, the switches of the
  // signup pages and the website, sensitivity, address lists and status line of the built-in check.
  import { tick, untrack } from 'svelte';
  import { Switch } from 'bits-ui';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { adminRequest as request, hasPermission, href } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import Field from '../Feld.svelte';
  import Alert from '../Meldung.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import { statistics } from '../statistics.svelte';
  import RejectionBreakdown from '../RejectionBreakdown.svelte';
  import StatusLabel from '../StatusLabel.svelte';
  import type { StatusKind } from '../status-marks';

  type Protection = 'none' | 'torwache' | 'turnstile';
  type WayKey = 'system' | 'domain' | 'forms' | 'turnstile' | 'unprotected';
  type Day = { day: string; passed: number; rejected: number; top_reason: string | null };
  type Way = { way: WayKey; state: 'on' | 'off' | 'not_set_up' | 'unprotected'; passed: number; rejected: number; harder: number; reasons: { reason: string; count: number }[]; days: Day[] };
  type Level = { level: 'relaxed' | 'normal' | 'strict' | 'custom'; bits?: number; seconds?: number; raise_at?: number; slow_at?: number };
  type Gate = 'system' | 'domain' | 'forms';
  type Data = {
    enabled: boolean;
    system: boolean;
    domain: boolean;
    forms: boolean;
    form_hosts: string[];
    has_domain: boolean;
    sensitivity: Record<Gate, Level>;
    exempt_ips: string[];
    blocked_ips: string[];
    public_lists: string[];
    lists_loaded: string[];
    lists_failed: string[];
    debug_console: boolean;
    own_turnstile_key: boolean;
    status_line: StatusLine;
    ways: Way[];
    totals: { passed: number; rejected: number; foreign_website: number };
    protected: boolean;
    unprotected_forms: number;
  };
  type Line = 'default' | 'visible' | 'hidden';
  type StatusLine = {
    value: 'visible' | 'hidden';
    signup_page: { value: Line };
    forms: { id: number; name: string; value: Line }[];
  };
  type Form = { id: number; name: string; bot_protection: Protection; confirmation_mail: boolean; integration: 'domain' | 'php' };

  const TABS = [
    ['overview', 'Überblick'],
    ['forms', 'Formulare und Seiten'],
    ['sensitivity', 'Empfindlichkeit'],
    ['addresses', 'IP-Adressen'],
  ] as const;
  const ENTRIES: Record<WayKey, string> = {
    system: 'Anmeldeseite, Systemadresse',
    domain: 'Anmeldeseite, eigene Domain',
    forms: 'Website mit Torwache',
    turnstile: 'Website mit Cloudflare Turnstile',
    unprotected: 'Formulare ohne Schutz',
  };
  const STATE: Record<Way['state'], { status: StatusKind; word: string }> = {
    on: { status: 'ok', word: 'geschützt' },
    off: { status: 'failed', word: 'ohne Schutz' },
    not_set_up: { status: 'unchecked', word: 'noch nicht eingerichtet' },
    unprotected: { status: 'failed', word: 'ohne Schutz' },
  };
  // The form entries say whether any form uses them; "off" there does not mean that something is open.
  const wayStatus = (w: Way) => w.state === 'off' && (w.way === 'forms' || w.way === 'turnstile')
    ? { status: 'neutral', word: 'nicht genutzt' }
    : STATE[w.state];
  const REASONS: Record<string, string> = {
    blocked: 'Von einer gesperrten Adresse',
    bad_signature: 'Ohne gelöste Aufgabe abgeschickt',
    bad_solution: 'Aufgabe falsch gelöst',
    rate_limited: 'Zu viele Versuche von einer Adresse',
    too_early: 'Zu schnell abgeschickt',
    used: 'Aufgabe schon einmal benutzt',
    expired: 'Aufgabe abgelaufen',
    before_start: 'Aufgabe aus der Zeit vor dem Schutz',
    bad_origin: 'Von einer fremden Website',
    wrong_action: 'Aufgabe für einen anderen Zweck',
    bad_secret: 'Schlüssel passt nicht',
    unavailable: 'Prüfung war gestört',
    turnstile: 'Turnstile-Prüfung nicht bestanden',
  };
  const CHOICE: Record<Protection, string> = { none: 'Kein Bot-Schutz', torwache: 'Torwache', turnstile: 'Cloudflare Turnstile' };
  const LEVELS = [
    ['relaxed', 'Locker', 'Kurze Aufgabe, ab 80 Versuchen in 5 Minuten schwerer, ab 256 deutlich schwerer.'],
    ['normal', 'Normal (empfohlen)', 'Ab 40 Versuchen in 5 Minuten schwerer, ab 128 deutlich schwerer. Mindestens 1,5 Sekunden vor dem Absenden.'],
    ['strict', 'Streng', 'Längere Aufgabe, ab 15 Versuchen in 5 Minuten schwerer, ab 40 deutlich schwerer. Mindestens 3 Sekunden.'],
    ['custom', 'Eigene Werte', 'Sie legen die Zahlen selbst fest.'],
  ] as const;
  const GATES: [Gate, string][] = [
    ['system', 'Anmeldeseite, Systemadresse'],
    ['domain', 'Anmeldeseite, eigene Domain'],
    ['forms', 'Formulare auf Ihrer Website'],
  ];

  const PUBLIC_LISTS = [
    ['tor', 'Tor-Netzwerk', 'Anonyme Ausgänge.'],
    ['spamhaus_drop', 'Bekannte Spam-Netze', 'Gepflegt von der Organisation Spamhaus.'],
    ['datacenter', 'Rechenzentren', 'Kommt von einem Server statt von einem Anschluss.'],
  ] as const;
  // The input a refusal of the server belongs to.
  const INPUTS: Record<string, string> = { form_hosts: 'hosts', exempt_ips: 'exempt', blocked_ips: 'blocked' };
  const PARTS: Record<string, string> = { bits: 'bits', seconds: 'seconds', raise_at: 'raise', slow_at: 'slow' };

  let d = $state<Data | null>(null);
  let forms = $state<Form[] | null>(null);
  let failed = $state(false);
  let tab = $state<(typeof TABS)[number][0]>('overview');
  let filter = $state<'all' | WayKey>('all');
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let busy = $state(false);
  // The reason whose breakdown is open.
  let opened = $state<string | null>(null);
  // Edited values; taken from the server after loading and saving.
  let system = $state(false);
  let domain = $state(false);
  let website = $state<Protection>('none');
  let hosts = $state('');
  let levels = $state<Record<Gate, Level>>({ system: { level: 'normal' }, domain: { level: 'normal' }, forms: { level: 'normal' } });
  let exempt = $state('');
  let blocked = $state('');
  let lists = $state<string[]>([]);
  let problem = $state<{ input: string; text: string } | null>(null);
  let lineMessage = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let debugOn = $state(false);
  let debugMessage = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  const errorFor = (input: string) => (problem?.input === input ? problem.text : null);
  const editable = $derived(hasPermission('kunde.verwalten'));

  function take(data: Data) {
    d = data;
    system = data.enabled && data.system;
    domain = data.enabled && data.domain;
    website = data.enabled && data.forms ? 'torwache' : 'none';
    hosts = data.form_hosts.join('\n');
    levels = structuredClone(data.sensitivity);
    exempt = data.exempt_ips.join('\n');
    blocked = data.blocked_ips.join('\n');
    lists = [...data.public_lists];
    debugOn = data.debug_console;
  }

  async function load() {
    failed = false;
    const r = await request<Data>('GET', 'signup-protection');
    if (r.status !== 200) {
      failed = true;
      return;
    }
    if (hasPermission('kontakte.lesen')) {
      const list = await request<Form[]>('GET', 'ways');
      if (list.status === 200) forms = list.data;
    }
    take(r.data);
  }
  // The simple statistics come without the entries and their reasons: fetch again on switching.
  $effect(() => {
    statistics.view;
    untrack(() => void load());
  });

  function open(key: (typeof TABS)[number][0]) {
    tab = key;
    message = null;
    problem = null;
    lineMessage = null;
    debugMessage = null;
  }

  /** Arrow keys, Home and End move between the tabs, as screen readers expect. */
  function arrows(event: KeyboardEvent) {
    const at = TABS.findIndex(([key]) => key === tab);
    const to = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: TABS.length - 1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    open(TABS[(to + TABS.length) % TABS.length][0]);
    document.getElementById(`bot-tab-${tab}`)?.focus();
  }

  const lines = (text: string) => text.split(/[\s,]+/).filter((l) => l !== '');

  function custom(gate: Gate, value: string) {
    levels[gate] = value === 'custom' ? { level: 'custom', bits: 16, seconds: 1.5, raise_at: 40, slow_at: 128 } : { level: value as Level['level'] };
  }

  /** Saves one tab; the switches the tab does not show are sent as they are saved. */
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!d) return;
    busy = true;
    message = null;
    problem = null;
    const pages = tab === 'forms' ? { system, domain, forms: website === 'torwache' } : { system: d.enabled && d.system, domain: d.enabled && d.domain, forms: d.enabled && d.forms };
    const r = await request<Data>('POST', 'signup-protection', {
      ...pages,
      enabled: pages.system || pages.domain || pages.forms,
      form_hosts: tab === 'forms' ? lines(hosts) : d.form_hosts,
      ...(tab === 'sensitivity' ? { sensitivity: levels } : {}),
      ...(tab === 'addresses' ? { exempt_ips: lines(exempt), blocked_ips: lines(blocked), public_lists: lists } : {}),
    });
    busy = false;
    if (r.cancelled) return;
    if (r.status === 200) {
      take(r.data);
      message = { art: 'ok', text: 'Gespeichert. Gilt ab sofort für neue Besucher.' };
      return;
    }
    const text = r.error ?? 'Das hat nicht geklappt. Bitte versuchen Sie es noch einmal.';
    const field = (r.data as { field?: string } | undefined)?.field ?? '';
    const [, gate, part] = field.split('.').length === 3 ? field.split('.') : [];
    const input = gate ? `${gate}-${PARTS[part]}` : INPUTS[field];
    await tick();
    const element = input ? document.getElementById(input) : null;
    if (!element) {
      message = { art: 'fehler', text };
      return;
    }
    problem = { input, text };
    element.focus();
    element.scrollIntoView({ block: 'center' });
  }

  /** The status line is saved at once: every choice stands for itself. */
  async function saveLine(value: string, embed?: string) {
    lineMessage = null;
    const r = await request<{ status_line: StatusLine }>('POST', 'signup-protection/status-line', { value, ...(embed ? { embed } : {}) });
    if (r.cancelled) return;
    if (r.status === 200 && d) {
      d.status_line = r.data.status_line;
      lineMessage = { art: 'ok', text: 'Gespeichert. Gilt ab sofort für neue Besucher.' };
    } else lineMessage = { art: 'fehler', text: r.error ?? 'Das hat nicht geklappt. Bitte versuchen Sie es noch einmal.' };
  }

  /** The console output is saved at once, on top of the saved switches: unsaved choices of the tab stay as they are. */
  async function saveDebug(value: boolean) {
    if (!d) return;
    debugMessage = null;
    debugOn = value;
    const { enabled, system, domain, forms, form_hosts } = d;
    const r = await request<Data>('POST', 'signup-protection', { enabled, system, domain, forms, form_hosts, debug_console: value });
    if (r.cancelled) return;
    if (r.status === 200) {
      d.debug_console = r.data.debug_console;
      debugMessage = { art: 'ok', text: 'Gespeichert. Gilt für jede Seite, die ab jetzt geöffnet wird.' };
    } else {
      debugOn = !value;
      debugMessage = { art: 'fehler', text: r.error ?? 'Das hat nicht geklappt. Bitte versuchen Sie es noch einmal.' };
    }
  }

  /** Allows one more website from the breakdown, on top of the saved switches. */
  async function allowHost(hostname: string): Promise<string | null> {
    const failure = 'Das hat nicht geklappt. Bitte versuchen Sie es noch einmal.';
    if (!d) return failure;
    const { enabled, system, domain, forms, form_hosts } = d;
    const r = await request<Data>('POST', 'signup-protection', { enabled, system, domain, forms, form_hosts: [...form_hosts, hostname] });
    if (r.status !== 200) return r.error ?? failure;
    take(r.data);
    return null;
  }

  const shown = $derived.by(() => {
    const ways = d ? d.ways.filter((w) => filter === 'all' || w.way === filter) : [];
    const days = (ways[0]?.days ?? []).map((x, i) => {
      // The most common reason of the entry that turned away the most that day.
      const top = [...ways].sort((a, b) => b.days[i].rejected - a.days[i].rejected)[0].days[i].top_reason;
      return { day: x.day, passed: ways.reduce((s, w) => s + w.days[i].passed, 0), rejected: ways.reduce((s, w) => s + w.days[i].rejected, 0), top };
    });
    const reasons = new Map<string, number>();
    for (const w of ways) for (const r of w.reasons) reasons.set(r.reason, (reasons.get(r.reason) ?? 0) + r.count);
    return {
      passed: ways.reduce((s, w) => s + w.passed, 0),
      rejected: ways.reduce((s, w) => s + w.rejected, 0),
      days,
      reasons: [...reasons].sort((a, b) => b[1] - a[1]),
    };
  });
  const peak = $derived(Math.max(1, ...shown.days.map((x) => x.passed + x.rejected)));
  const count = (n: number) => n.toLocaleString('de-DE');
  const dayLabel = (iso: string) => new Date(`${iso}T12:00:00Z`).toLocaleDateString('de-DE', { day: 'numeric', month: 'numeric' });
  const selectClass = 'field-select h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30 disabled:cursor-not-allowed disabled:bg-input/50 disabled:opacity-50 dark:disabled:bg-input/80';
</script>

{#snippet toggle(id: string, title: string, hint: string, checked: boolean, disabled: boolean, stateText: string, change: (v: boolean) => void)}
  <div class="flex flex-col gap-1.5">
    <div class="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-1">
      <span id="{id}-title" class="text-sm font-medium">{title}</span>
      <span class="flex items-center gap-2">
        <Switch.Root {id} {checked} {disabled} onCheckedChange={change} aria-labelledby="{id}-title" aria-describedby="{id}-hint" class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-50 data-[state=checked]:bg-primary">
          <Switch.Thumb class="pointer-events-none block size-5 translate-x-1 rounded-full bg-background transition-transform data-[state=checked]:translate-x-6" />
        </Switch.Root>
        <span class="text-sm {stateText ? 'text-muted-foreground' : 'w-8'}" aria-hidden="true">{stateText || (checked ? 'An' : 'Aus')}</span>
      </span>
    </div>
    <p id="{id}-hint" class="m-0 text-xs break-words text-muted-foreground">{hint}</p>
  </div>
{/snippet}

{#snippet lineChoice(id: string, label: string, value: Line, embed: string)}
  <div class="flex flex-wrap items-center justify-between gap-2 py-3">
    <label class="min-w-0 text-sm font-medium" for={id}>{label}</label>
    <select {id} class="{selectClass} !w-auto max-w-full" {value} disabled={!editable} onchange={(e) => saveLine(e.currentTarget.value, embed)}>
      <option value="default">Wie beim Newsletter</option>
      <option value="visible">Sichtbar</option>
      <option value="hidden">Versteckt</option>
    </select>
  </div>
{/snippet}

{#snippet saveRow()}
  {#if message}<Alert art={message.art}>{message.text}</Alert>{/if}
  {#if editable}<div><Button type="submit" disabled={busy}>{busy ? 'Speichert …' : 'Speichern'}</Button></div>{/if}
{/snippet}

<!-- "Einfach": two sentences and, if signups got lost, what to do. The settings behind the tabs belong to "Ausführlich". -->
{#snippet simple()}
  <div class="grid max-w-2xl content-start gap-4" data-testid="simple-protection">
    {#if failed}
      <Ladefehler text="Die Zahlen konnten nicht geladen werden. Der Schutz arbeitet weiter." erneut={load} />
    {:else if !d?.totals}
      <div class="grid gap-4" aria-busy="true" aria-label="Wird geladen">
        <div class="h-32 animate-pulse rounded-xl bg-muted"></div>
      </div>
    {:else}
      {@const t = d.totals}
      <section class="grid gap-3 rounded-xl border p-5">
        <h2 class="m-0 text-sm font-semibold">Letzte 30 Tage</h2>
        {#if t.passed + t.rejected === 0}
          <p class="m-0 text-sm">Noch keine Anmeldeversuche. Sobald jemand ein Formular benutzt, stehen hier die Zahlen.</p>
          {#if hasPermission('newsletter.verwalten')}<div><Button href={href('/forms')}>Formulare ansehen</Button></div>{/if}
        {:else}
          <p class="m-0 text-lg">In den letzten 30 Tagen {t.passed === 1 ? 'wurde' : 'wurden'} <strong>{count(t.passed)}</strong> {t.passed === 1 ? 'Anmeldung' : 'Anmeldungen'} angenommen. <strong>{count(t.rejected)}</strong> {t.rejected === 1 ? 'Versuch' : 'Versuche'} hat der Schutz abgewiesen.</p>
        {/if}
        <p class="m-0 text-sm">
          Der Schutz ist {d.protected ? 'an' : 'aus'}.{d.protected && !t.foreign_website && !d.unprotected_forms && t.passed + t.rejected > 0 ? ' Sie müssen nichts tun.' : ''}
          {#if d.unprotected_forms}<strong class="text-destructive">Achtung: Mindestens ein Formular läuft ohne Schutz.</strong>{/if}
        </p>
      </section>
      {#if t.foreign_website}
        <section class="grid gap-3 rounded-xl border p-5" data-testid="please-check">
          <h2 class="m-0 text-sm font-semibold">Bitte prüfen</h2>
          <p class="m-0 text-sm">Von Websites, die Sie nicht erlaubt haben, {t.foreign_website === 1 ? 'kam' : 'kamen'} {count(t.foreign_website)} {t.foreign_website === 1 ? 'Anmeldeversuch. Er ist' : 'Anmeldeversuche. Sie sind'} <strong>nicht angekommen</strong>.</p>
          {#if statistics.mayDetail}
            <p class="m-0 text-sm">Gehört eine der Websites Ihnen?</p>
            <div><Button onclick={() => { statistics.set('detailed'); open('overview'); }}>Websites ansehen</Button></div>
          {:else}
            <p class="m-0 text-sm">Bitte geben Sie der Person Bescheid, die Ihre Formulare betreut.</p>
          {/if}
        </section>
      {/if}
    {/if}
  </div>
{/snippet}

<PageHeader title="Schutz vor Bots" description="Programme, die massenhaft Adressen eintragen, werden abgewiesen. Menschen merken davon kaum etwas." statistics />

{#if statistics.simple}
  {@render simple()}
{:else}
<div class="mb-5 flex flex-wrap gap-1 border-b" role="tablist" aria-label="Bereiche">
  {#each TABS as [key, label] (key)}
    <button type="button" role="tab" id="bot-tab-{key}" aria-controls="bot-panel" aria-selected={tab === key} tabindex={tab === key ? 0 : -1} class="min-h-11 shrink-0 cursor-pointer border-b-2 px-3 text-sm active:opacity-60 {tab === key ? 'border-primary font-medium' : 'border-transparent text-muted-foreground'}" onclick={() => open(key)} onkeydown={arrows}>{label}</button>
  {/each}
</div>

<div id="bot-panel" role="tabpanel" aria-labelledby="bot-tab-{tab}">

{#if failed}
  <Alert art="fehler">Die Seite lässt sich gerade nicht laden. <button type="button" class="-my-2 inline-block cursor-pointer py-2 underline underline-offset-4 active:opacity-60" onclick={load}>Erneut versuchen</button></Alert>
{:else if !d || !d.ways.length}
  <div class="grid gap-4 lg:grid-cols-3" aria-busy="true" aria-label="Wird geladen">
    <div class="h-80 animate-pulse rounded-xl bg-muted lg:col-span-2"></div>
    <div class="h-80 animate-pulse rounded-xl bg-muted"></div>
  </div>
{:else}
  {#if !editable && tab !== 'overview'}
    <p class="mt-0 mb-4 text-sm text-muted-foreground">Sie können alles ansehen. Ändern darf, wer die Einstellungen des Newsletters verwalten darf.</p>
  {/if}
  {#if tab === 'overview'}
    <div class="grid gap-5" data-testid="overview">
      <ul class="m-0 grid list-none gap-3 p-0 sm:grid-cols-2 {d.ways.length > 4 ? 'xl:grid-cols-5' : 'xl:grid-cols-4'}" aria-label="Eingänge, letzte 30 Tage">
        {#each d.ways as w (w.way)}
          <li class="grid content-start gap-2 rounded-xl border p-4" data-testid="protection-way-{w.way}">
            <span class="text-sm font-medium">{ENTRIES[w.way]}</span>
            <StatusLabel {...wayStatus(w)} class="min-h-5 justify-self-start text-[13px] font-medium" />
            <span class="text-sm"><strong class="text-lg">{count(w.passed)}</strong> angenommen · <strong class="text-lg">{count(w.rejected)}</strong> abgewiesen</span>
            {#if w.way === 'system' || w.way === 'domain' || w.way === 'forms'}<span class="text-sm text-muted-foreground">Schwerere Aufgabe: <strong class="text-foreground">{count(w.harder)}-mal</strong></span>{/if}
            {#if w.way === 'unprotected'}<button type="button" class="min-h-11 cursor-pointer justify-self-start text-sm underline underline-offset-4 active:opacity-60" onclick={() => open('forms')}>Formulare ansehen</button>{/if}
          </li>
        {/each}
      </ul>
      <p class="m-0 -mt-2 text-xs text-muted-foreground">Schwerer wird die Aufgabe bei vielen Versuchen von einer Adresse und bei Adressen aus den eingeschalteten öffentlichen Listen. Der Browser rechnet dann länger, abgewiesen wird deshalb niemand.</p>
      <div class="flex flex-wrap items-end justify-between gap-3">
        <h2 class="text-base">Letzte 30 Tage</h2>
        <label class="grid w-full gap-1 text-xs text-muted-foreground sm:w-72">Eingang
          <select class={selectClass} bind:value={filter}>
            <option value="all">Alle Eingänge zusammen</option>
            {#each d.ways as w (w.way)}<option value={w.way}>{ENTRIES[w.way]}</option>{/each}
          </select>
        </label>
      </div>
      {#if shown.passed + shown.rejected === 0}
        <div class="grid gap-3 rounded-xl border p-5">
          <p class="m-0 text-sm text-muted-foreground">Noch keine Zahlen. Gezählt wird, sobald sich jemand über ein Formular oder eine geschützte Anmeldeseite einträgt.</p>
          {#if editable}<div><Button variant="outline" onclick={() => open('forms')}>Schutz einrichten</Button></div>{/if}
        </div>
      {:else}
        <div class="grid gap-4 lg:grid-cols-3">
          <section class="grid min-w-0 grid-cols-1 content-start gap-3 rounded-xl border p-5 lg:col-span-2">
            <p class="m-0 flex flex-wrap items-baseline gap-x-6 gap-y-1">
              <span><strong class="text-2xl">{count(shown.passed)}</strong> <span class="swatch passed-bg" aria-hidden="true"></span> angenommen</span>
              <span><strong class="text-2xl">{count(shown.rejected)}</strong> <span class="swatch rejected-bg" aria-hidden="true"></span> abgewiesen</span>
            </p>
            <p class="m-0 text-xs text-muted-foreground">Höchster Tag: {count(peak)}</p>
            <svg viewBox="0 0 300 100" class="block h-40 w-full" preserveAspectRatio="none" role="img" aria-label="Verlauf der letzten 30 Tage, Zahlen in der Tabelle darunter">
              {#each shown.days as day, i (day.day)}
                {@const hp = (day.passed / peak) * 96}
                {@const hr = (day.rejected / peak) * 96}
                <rect x={i * 10 + 1.5} y={100 - hp} width="7" height={hp} rx="1.5" class="passed" />
                <rect x={i * 10 + 1.5} y={100 - hp - hr - 1} width="7" height={hr} rx="1.5" class="rejected" />
              {/each}
            </svg>
            <div class="flex justify-between text-xs text-muted-foreground" aria-hidden="true"><span>{dayLabel(shown.days[0].day)}</span><span>heute</span></div>
            <details class="text-xs">
              <summary class="cursor-pointer py-3 text-muted-foreground active:opacity-60">Zahlen je Tag</summary>
              <table class="mt-2 w-full text-left [&_td]:py-1 [&_td]:pr-2 [&_th]:pr-2 [&_td:last-child]:pr-0 [&_th:last-child]:pr-0">
                <thead><tr><th scope="col">Tag</th><th scope="col">angenommen</th><th scope="col">abgewiesen</th><th scope="col">häufigster Grund</th></tr></thead>
                <tbody>
                  {#each shown.days.filter((x) => x.passed + x.rejected > 0).reverse() as day (day.day)}
                    <tr class="border-t align-top"><td>{dayLabel(day.day)}</td><td>{count(day.passed)}</td><td>{count(day.rejected)}</td><td>{day.top ? (REASONS[day.top] ?? '–') : '–'}</td></tr>
                  {/each}
                </tbody>
              </table>
            </details>
          </section>
          <section class="grid content-start gap-3 rounded-xl border p-5" data-testid="reasons">
            <h3 class="m-0 text-sm font-semibold">Warum abgewiesen</h3>
            {#each shown.reasons as [key, n] (key)}
              <button type="button" class="-mx-2 grid min-h-11 cursor-pointer content-center gap-1 rounded-lg px-2 py-1 text-left hover:bg-muted/50 focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none active:opacity-60" aria-haspopup="dialog" onclick={() => (opened = key)}>
                <span class="flex justify-between gap-3 text-sm"><span>{REASONS[key] ?? 'Anderer Grund'}</span><span class="flex shrink-0 items-center gap-1"><strong>{count(n)}</strong><ChevronRight size={16} class="text-muted-foreground" aria-hidden="true" /></span></span>
                <span class="block h-1.5 rounded-full bg-muted" aria-hidden="true"><span class="rejected-bg block h-1.5 rounded-full" style="width: {(n / shown.reasons[0][1]) * 100}%"></span></span>
              </button>
            {:else}
              <p class="m-0 text-sm text-muted-foreground">Bisher wurde nichts abgewiesen.</p>
            {/each}
            <p class="m-0 text-xs text-muted-foreground">{shown.reasons.length > 0 ? 'Antippen zeigt, von welcher Website und bei welchem Formular. ' : ''}Gezählt werden nur Zahlen, keine Mail- oder IP-Adressen.</p>
          </section>
        </div>
      {/if}
    </div>
  {:else if tab === 'forms'}
    <form class="grid gap-5" onsubmit={save} novalidate data-testid="forms-and-pages">
      <div class="grid gap-5 lg:grid-cols-2">
        <section class="grid content-start gap-3 rounded-xl border p-5">
          <h2 class="text-base">Formulare auf Ihrer Website</h2>
          <p class="m-0 text-sm text-muted-foreground">Jedes Formular hat genau einen Schutz oder keinen.</p>
          <ul class="m-0 grid list-none divide-y p-0">
            {#each forms ?? [] as form (form.id)}
              <li class="flex flex-wrap items-center justify-between gap-2 py-3">
                <div class="min-w-0">
                  <div class="text-sm font-medium">{form.name}</div>
                  <div class="text-xs text-muted-foreground">{form.integration === 'php' ? 'PHP-Bibliothek' : 'HTML-Code'} · {form.confirmation_mail ? 'mit' : 'ohne'} Bestätigungs-Mail</div>
                </div>
                <div class="flex items-center gap-3">
                  <StatusLabel status={form.bot_protection === 'none' ? 'failed' : 'ok'} word={CHOICE[form.bot_protection]} class="text-[13px] font-medium" />
                  {#if hasPermission('newsletter.verwalten')}<a class="inline-flex min-h-11 items-center text-sm underline underline-offset-4 active:opacity-60" href={`${href('/forms')}?protection=${form.id}`} aria-label="Schutz von „{form.name}“ ändern">Ändern</a>{/if}
                </div>
              </li>
            {:else}
              <li class="py-3 text-sm text-muted-foreground">{forms ? 'Noch keine Formulare.' : 'Die Formulare sieht, wer die Kontakte lesen darf.'} <a class="underline underline-offset-4" href={href('/forms')}>Zu den Formularen</a></li>
            {/each}
            <li class="flex flex-wrap items-center justify-between gap-2 py-3">
              <div class="min-w-0">
                <div class="text-sm font-medium">PHP-Bibliothek ohne Formular</div>
                <div class="text-xs text-muted-foreground">Anmeldungen, die Ihre Website selbst schickt.</div>
              </div>
              <select class="{selectClass} !w-auto" aria-label="Schutz für die PHP-Bibliothek ohne Formular" bind:value={website} disabled={!editable}>
                <option value="none">{d.own_turnstile_key ? CHOICE.turnstile : CHOICE.none}</option>
                <option value="torwache">{CHOICE.torwache}</option>
              </select>
            </li>
          </ul>
          <Field id="hosts" label="Adressen Ihrer Website" hint="Eine Adresse je Zeile, zum Beispiel www.ihre-praxis.de. Nur von dort nimmt die Torwache Formulare an." error={errorFor('hosts')}>
            <Textarea id="hosts" rows={2} autocomplete="off" placeholder="www.ihre-praxis.de" bind:value={hosts} disabled={!editable} aria-invalid={errorFor('hosts') ? 'true' : undefined} aria-describedby={errorFor('hosts') ? 'hosts-hinweis hosts-fehler' : 'hosts-hinweis'} />
          </Field>
        </section>
        <section class="grid content-start gap-4 rounded-xl border p-5">
          <h2 class="text-base">Anmeldeseiten</h2>
          {@render toggle('system', 'Anmeldeseite unter der Systemadresse', `Die Anmeldeseite dieses Programms. Schutz durch die Torwache. ${location.origin}/subscribe`, system, !editable, '', (v) => (system = v))}
          {@render toggle('domain', 'Anmeldeseite unter Ihrer Domain', d.has_domain ? 'Dieselbe Seite unter Ihrer eigenen Adresse. Schutz durch die Torwache.' : 'Sie haben noch keine eigene Domain. Einrichten unter „Domains & Website“.', d.has_domain && domain, !editable || !d.has_domain, d.has_domain ? '' : 'Noch nicht eingerichtet', (v) => (domain = v))}
        </section>
      </div>
      {@render saveRow()}
    </form>
    <section class="mt-5 grid max-w-2xl content-start gap-3 rounded-xl border p-5" data-testid="status-line-settings">
      <h2 class="text-base">Meldung „Sicherheitsprüfung abgeschlossen.“</h2>
      <p class="m-0 text-sm text-muted-foreground">Versteckt ist die Vorgabe. Eine Wahl gilt sofort, ohne „Speichern“. Fehler der Prüfung sehen Besucher in jedem Fall.</p>
      <div class="grid divide-y">
        <div class="flex flex-wrap items-center justify-between gap-2 py-3">
          <label class="min-w-0 text-sm font-medium" for="line-newsletter">Statuszeile für den ganzen Newsletter</label>
          <select id="line-newsletter" class="{selectClass} !w-auto max-w-full" value={d.status_line.value} disabled={!editable} onchange={(e) => saveLine(e.currentTarget.value)}>
            <option value="visible">Sichtbar</option>
            <option value="hidden">Versteckt</option>
          </select>
        </div>
        {@render lineChoice('line-page', 'Statuszeile auf der Anmeldeseite', d.status_line.signup_page.value, 'signup_page')}
        {#each d.status_line.forms as form (form.id)}
          {@render lineChoice(`line-${form.id}`, `Statuszeile im Formular „${form.name}“`, form.value, String(form.id))}
        {/each}
      </div>
      {#if lineMessage}<Alert art={lineMessage.art}>{lineMessage.text}</Alert>{/if}
    </section>
    <section class="mt-5 grid max-w-2xl content-start gap-3 rounded-xl border p-5" data-testid="console-settings">
      <h2 class="text-base">Fehlersuche</h2>
      {@render toggle('debug-console', 'Schritte in der Browser-Konsole zeigen', 'Jeder Schritt der Torwache steht dann in der Konsole des Browsers, auf der Anmeldeseite und in Formularen auf Ihrer Website. Wer dort die Konsole öffnet, kann mitlesen; E-Mail-Adressen stehen nie darin. Gilt sofort, ohne „Speichern“. Danach wieder ausschalten.', debugOn, !editable, '', saveDebug)}
      {#if debugMessage}<Alert art={debugMessage.art}>{debugMessage.text}</Alert>{/if}
    </section>
  {:else if tab === 'sensitivity'}
    <form class="grid gap-4" onsubmit={save} novalidate data-testid="sensitivity">
      <p class="m-0 text-sm text-muted-foreground">Gilt für die Torwache. Die Grenzen von Cloudflare Turnstile stellen Sie bei Cloudflare ein.</p>
      <div class="grid gap-4 lg:grid-cols-3">
        {#each GATES as [key, label] (key)}
          <section class="grid content-start gap-3 rounded-xl border p-5">
            <h2 class="text-sm font-semibold">{label}</h2>
            <select class={selectClass} aria-label="Empfindlichkeit: {label}" value={levels[key].level} onchange={(e) => custom(key, e.currentTarget.value)} disabled={!editable}>
              {#each LEVELS as [value, name] (value)}<option {value}>{name}</option>{/each}
            </select>
            <p class="m-0 text-xs text-muted-foreground">{LEVELS.find((l) => l[0] === levels[key].level)?.[2]}</p>
            {#if levels[key].level === 'custom'}
              <Field id="{key}-bits" label="Rechenaufgabe" hint="Schwerer heißt: Der Browser rechnet länger." error={errorFor(`${key}-bits`)}>
                <select id="{key}-bits" class={selectClass} bind:value={levels[key].bits} disabled={!editable}>
                  {#each [[14, 'leicht'], [16, 'mittel'], [18, 'schwer']] as [bits, name] (bits)}<option value={bits}>{name}</option>{/each}
                </select>
              </Field>
              <Field id="{key}-seconds" label="Mindestzeit (Sekunden)" hint="Zwischen Öffnen und Absenden, 0,5 bis 5." error={errorFor(`${key}-seconds`)}><Input aria-invalid={errorFor(`${key}-seconds`) ? 'true' : undefined} aria-describedby={errorFor(`${key}-seconds`) ? `${key}-seconds-fehler` : undefined} id="{key}-seconds" type="number" min="0.5" max="5" step="0.5" class="h-10" bind:value={levels[key].seconds} disabled={!editable} /></Field>
              <Field id="{key}-raise" label="Schwerer ab (Versuche in 5 Minuten)" hint="Je IP-Adresse." error={errorFor(`${key}-raise`)}><Input aria-invalid={errorFor(`${key}-raise`) ? 'true' : undefined} aria-describedby={errorFor(`${key}-raise`) ? `${key}-raise-fehler` : undefined} id="{key}-raise" type="number" min="1" class="h-10" bind:value={levels[key].raise_at} disabled={!editable} /></Field>
              <Field id="{key}-slow" label="Deutlich schwerer ab (Versuche in 5 Minuten)" hint="Mindestens so groß wie „Schwerer ab“." error={errorFor(`${key}-slow`)}><Input aria-invalid={errorFor(`${key}-slow`) ? 'true' : undefined} aria-describedby={errorFor(`${key}-slow`) ? `${key}-slow-fehler` : undefined} id="{key}-slow" type="number" min="1" class="h-10" bind:value={levels[key].slow_at} disabled={!editable} /></Field>
            {/if}
          </section>
        {/each}
      </div>
      <p class="m-0 text-xs text-muted-foreground">Unabhängig davon verschickt ein Newsletter höchstens 200 Bestätigungs-Mails je Stunde, davon höchstens 30 auf Anfragen von derselben IP-Adresse.</p>
      {@render saveRow()}
    </form>
  {:else}
    <form class="grid gap-5" onsubmit={save} novalidate data-testid="addresses">
      <div class="grid gap-5 lg:grid-cols-2">
        <section class="grid content-start gap-4 rounded-xl border p-5">
          <h2 class="text-base">Eigene Listen</h2>
          <Field id="blocked" label="Gesperrte Adressen" hint="Von hier wird nichts angenommen. Eine Adresse oder ein Netz je Zeile, zum Beispiel 203.0.113.0/24." error={errorFor('blocked')}>
            <Textarea id="blocked" rows={4} autocomplete="off" bind:value={blocked} disabled={!editable} aria-invalid={errorFor('blocked') ? 'true' : undefined} aria-describedby={errorFor('blocked') ? 'blocked-hinweis blocked-fehler' : 'blocked-hinweis'} />
          </Field>
          <Field id="exempt" label="Ausnahmen" hint="Zum Beispiel der Anschluss Ihrer Praxis: Er wird nie gebremst. Die Aufgabe löst der Browser trotzdem." error={errorFor('exempt')}>
            <Textarea id="exempt" rows={4} autocomplete="off" bind:value={exempt} disabled={!editable} aria-invalid={errorFor('exempt') ? 'true' : undefined} aria-describedby={errorFor('exempt') ? 'exempt-hinweis exempt-fehler' : 'exempt-hinweis'} />
          </Field>
        </section>
        <section class="grid content-start gap-4 rounded-xl border p-5">
          <h2 class="text-base">Öffentliche Listen</h2>
          <p class="m-0 text-sm text-muted-foreground">Besucher aus diesen Netzen werden nicht abgewiesen, sie bekommen eine schwerere Aufgabe. Die Listen lädt das Programm täglich.</p>
          {#each PUBLIC_LISTS as [key, title, hint] (key)}
            {@render toggle(`list-${key}`, title, d.public_lists.includes(key) && !d.lists_loaded.includes(key) ? `${hint} ${d.lists_failed.includes(key) ? 'Die Liste ließ sich nicht laden und wirkt noch nicht. Das Programm versucht es stündlich erneut.' : 'Die Liste wird gerade geladen und wirkt danach.'}` : hint, lists.includes(key), !editable, '', (v) => (lists = v ? [...lists, key] : lists.filter((l) => l !== key)))}
          {/each}
        </section>
      </div>
      {@render saveRow()}
    </form>
  {/if}
{/if}
</div>
{/if}

{#if opened && d}
  <RejectionBreakdown reason={opened} title={REASONS[opened] ?? 'Anderer Grund'} total={shown.reasons.find((r) => r[0] === opened)?.[1] ?? 0} way={filter} today={d.ways[0].days.at(-1)?.day ?? ''} {editable} allow={allowHost} onclose={() => (opened = null)} />
{/if}

<style>
  :global(:root) {
    --series-passed: #257de0;
    --series-rejected: #d95d0f;
  }
  :global(.dark) {
    --series-passed: #338ced;
    --series-rejected: #e76624;
  }
  .passed {
    fill: var(--series-passed);
  }
  .rejected {
    fill: var(--series-rejected);
  }
  .swatch {
    display: inline-block;
    width: 0.75rem;
    height: 0.75rem;
    border-radius: 3px;
  }
  .passed-bg {
    background: var(--series-passed);
  }
  .rejected-bg {
    background: var(--series-rejected);
  }
</style>
