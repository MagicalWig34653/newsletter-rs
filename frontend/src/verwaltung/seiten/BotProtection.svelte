<script lang="ts">
  // Page "Schutz vor Bots" (card 93BCF6BA): what protects each entry, what was turned away and why, the switches of the
  // signup pages and the website, sensitivity and exceptions of the built-in check.
  import { onMount } from 'svelte';
  import { Switch } from 'bits-ui';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { adminRequest as request, hasPermission, href } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import Field from '../Feld.svelte';
  import Alert from '../Meldung.svelte';

  type Protection = 'none' | 'torwache' | 'turnstile';
  type WayKey = 'system' | 'domain' | 'forms' | 'turnstile' | 'unprotected';
  type Day = { day: string; passed: number; rejected: number; top_reason: string | null };
  type Way = { way: WayKey; state: 'on' | 'off' | 'not_set_up' | 'unprotected'; passed: number; rejected: number; reasons: { reason: string; count: number }[]; days: Day[] };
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
    ways: Way[];
  };
  type Form = { id: number; name: string; bot_protection: Protection; confirmation_mail: boolean; integration: 'domain' | 'php' };

  const TABS = [
    ['overview', 'Überblick'],
    ['forms', 'Formulare und Seiten'],
    ['sensitivity', 'Empfindlichkeit'],
    ['exceptions', 'Ausnahmen'],
  ] as const;
  const ENTRIES: Record<WayKey, string> = {
    system: 'Anmeldeseite, Systemadresse',
    domain: 'Anmeldeseite, eigene Domain',
    forms: 'Website mit Torwache',
    turnstile: 'Website mit Cloudflare Turnstile',
    unprotected: 'Formulare ohne Schutz',
  };
  const STATE: Record<Way['state'], string> = { on: 'geschützt', off: 'aus', not_set_up: 'noch nicht eingerichtet', unprotected: 'nichts geprüft' };
  const REASONS: Record<string, string> = {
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

  let d = $state<Data | null>(null);
  let forms = $state<Form[] | null>(null);
  let failed = $state(false);
  let tab = $state<(typeof TABS)[number][0]>('overview');
  let filter = $state<'all' | WayKey>('all');
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let busy = $state(false);
  // Edited values; taken from the server after loading and saving.
  let system = $state(false);
  let domain = $state(false);
  let website = $state<Protection>('none');
  let hosts = $state('');
  let levels = $state<Record<Gate, Level>>({ system: { level: 'normal' }, domain: { level: 'normal' }, forms: { level: 'normal' } });
  let exempt = $state('');
  const editable = $derived(hasPermission('kunde.verwalten'));

  function take(data: Data) {
    d = data;
    system = data.enabled && data.system;
    domain = data.enabled && data.domain;
    website = data.enabled && data.forms ? 'torwache' : 'none';
    hosts = data.form_hosts.join('\n');
    levels = structuredClone(data.sensitivity);
    exempt = data.exempt_ips.join('\n');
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
  onMount(() => void load());

  function open(key: (typeof TABS)[number][0]) {
    tab = key;
    message = null;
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
    const pages = tab === 'forms' ? { system, domain, forms: website === 'torwache' } : { system: d.enabled && d.system, domain: d.enabled && d.domain, forms: d.enabled && d.forms };
    const r = await request<Data>('POST', 'signup-protection', {
      ...pages,
      enabled: pages.system || pages.domain || pages.forms,
      form_hosts: tab === 'forms' ? lines(hosts) : d.form_hosts,
      ...(tab === 'sensitivity' ? { sensitivity: levels } : {}),
      ...(tab === 'exceptions' ? { exempt_ips: lines(exempt) } : {}),
    });
    busy = false;
    if (r.cancelled) return;
    if (r.status === 200) {
      take(r.data);
      message = { art: 'ok', text: 'Gespeichert. Gilt ab sofort für neue Besucher.' };
    } else message = { art: 'fehler', text: r.error ?? 'Das hat nicht geklappt. Bitte versuchen Sie es noch einmal.' };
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
  const selectClass = 'field-select h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30';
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

{#snippet saveRow()}
  {#if message}<Alert art={message.art}>{message.text}</Alert>{/if}
  {#if editable}<div><Button type="submit" disabled={busy}>{busy ? 'Speichert …' : 'Speichern'}</Button></div>{/if}
{/snippet}

<PageHeader title="Schutz vor Bots" description="Programme, die massenhaft Adressen eintragen, werden abgewiesen. Menschen merken davon kaum etwas." />

<div class="mb-5 flex flex-wrap gap-1 border-b" role="tablist" aria-label="Bereiche">
  {#each TABS as [key, label] (key)}
    <button type="button" role="tab" id="bot-tab-{key}" aria-controls="bot-panel" aria-selected={tab === key} tabindex={tab === key ? 0 : -1} class="min-h-11 shrink-0 cursor-pointer border-b-2 px-3 text-sm {tab === key ? 'border-primary font-medium' : 'border-transparent text-muted-foreground'}" onclick={() => open(key)} onkeydown={arrows}>{label}</button>
  {/each}
</div>

<div id="bot-panel" role="tabpanel" aria-labelledby="bot-tab-{tab}">

{#if failed}
  <Alert art="fehler">Die Seite lässt sich gerade nicht laden. <button type="button" class="underline" onclick={load}>Erneut versuchen</button></Alert>
{:else if !d}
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
            <span class="justify-self-start rounded-full border px-2.5 py-0.5 text-xs {w.state === 'on' ? 'font-medium' : 'text-muted-foreground'}">{STATE[w.state]}</span>
            <span class="text-sm"><strong class="text-lg">{count(w.passed)}</strong> angenommen · <strong class="text-lg">{count(w.rejected)}</strong> abgewiesen</span>
            {#if w.way === 'unprotected'}<button type="button" class="min-h-11 cursor-pointer justify-self-start text-sm underline underline-offset-4" onclick={() => open('forms')}>Formulare ansehen</button>{/if}
          </li>
        {/each}
      </ul>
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
          <section class="grid min-w-0 content-start gap-3 rounded-xl border p-5 lg:col-span-2">
            <p class="m-0 flex flex-wrap items-baseline gap-x-6 gap-y-1">
              <span><strong class="text-2xl">{count(shown.passed)}</strong> <span class="swatch passed-bg" aria-hidden="true"></span> angenommen</span>
              <span><strong class="text-2xl">{count(shown.rejected)}</strong> <span class="swatch rejected-bg" aria-hidden="true"></span> abgewiesen</span>
            </p>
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
              <summary class="cursor-pointer text-muted-foreground">Zahlen je Tag</summary>
              <table class="mt-2 w-full text-left [&_td]:py-1 [&_td]:pr-3 [&_th]:pr-3">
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
              <div class="grid gap-1">
                <div class="flex justify-between gap-3 text-sm"><span>{REASONS[key] ?? 'Anderer Grund'}</span><strong>{count(n)}</strong></div>
                <div class="h-1.5 rounded-full bg-muted" aria-hidden="true"><div class="rejected-bg h-1.5 rounded-full" style="width: {(n / shown.reasons[0][1]) * 100}%"></div></div>
              </div>
            {:else}
              <p class="m-0 text-sm text-muted-foreground">Bisher wurde nichts abgewiesen.</p>
            {/each}
            <p class="m-0 text-xs text-muted-foreground">Gezählt werden nur Zahlen, keine Mail- oder IP-Adressen.</p>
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
                  <span class="rounded-full border px-2.5 py-0.5 text-xs {form.bot_protection === 'none' ? 'text-muted-foreground' : 'font-medium'}">{CHOICE[form.bot_protection]}</span>
                  {#if hasPermission('newsletter.verwalten')}<a class="inline-flex min-h-11 items-center text-sm underline underline-offset-4" href={`${href('/forms')}?protection=${form.id}`} aria-label="Schutz von „{form.name}“ ändern">Ändern</a>{/if}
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
                <option value="none">{CHOICE.none}</option>
                <option value="torwache">{CHOICE.torwache}</option>
              </select>
            </li>
          </ul>
          <Field id="hosts" label="Adressen Ihrer Website" hint="Eine Adresse je Zeile, zum Beispiel www.ihre-praxis.de. Nur von dort nimmt die Torwache Formulare an.">
            <Textarea id="hosts" rows={2} autocomplete="off" placeholder="www.ihre-praxis.de" bind:value={hosts} disabled={!editable} aria-describedby="hosts-hinweis" />
          </Field>
        </section>
        <section class="grid content-start gap-4 rounded-xl border p-5">
          <h2 class="text-base">Anmeldeseiten</h2>
          {@render toggle('system', 'Anmeldeseite unter der Systemadresse', 'Die Anmeldeseite dieses Programms. Schutz durch die Torwache.', system, !editable, '', (v) => (system = v))}
          {@render toggle('domain', 'Anmeldeseite unter Ihrer Domain', d.has_domain ? 'Dieselbe Seite unter Ihrer eigenen Adresse. Schutz durch die Torwache.' : 'Sie haben noch keine eigene Domain. Einrichten unter Einstellungen, „Adresse in E-Mails“.', d.has_domain && domain, !editable || !d.has_domain, d.has_domain ? '' : 'Noch nicht eingerichtet', (v) => (domain = v))}
        </section>
      </div>
      {@render saveRow()}
    </form>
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
              <Field id="{key}-bits" label="Rechenaufgabe" hint="Schwerer heißt: Der Browser rechnet länger.">
                <select id="{key}-bits" class={selectClass} bind:value={levels[key].bits} disabled={!editable}>
                  {#each [[14, 'leicht'], [16, 'mittel'], [18, 'schwer']] as [bits, name] (bits)}<option value={bits}>{name}</option>{/each}
                </select>
              </Field>
              <Field id="{key}-seconds" label="Mindestzeit (Sekunden)" hint="Zwischen Öffnen und Absenden, 0,5 bis 5."><Input id="{key}-seconds" type="number" min="0.5" max="5" step="0.5" class="h-10" bind:value={levels[key].seconds} disabled={!editable} /></Field>
              <Field id="{key}-raise" label="Schwerer ab (Versuche in 5 Minuten)" hint="Je IP-Adresse."><Input id="{key}-raise" type="number" min="1" class="h-10" bind:value={levels[key].raise_at} disabled={!editable} /></Field>
              <Field id="{key}-slow" label="Deutlich schwerer ab (Versuche in 5 Minuten)" hint="Mindestens so groß wie „Schwerer ab“."><Input id="{key}-slow" type="number" min="1" class="h-10" bind:value={levels[key].slow_at} disabled={!editable} /></Field>
            {/if}
          </section>
        {/each}
      </div>
      {@render saveRow()}
    </form>
  {:else}
    <form class="grid max-w-2xl gap-4" onsubmit={save} novalidate data-testid="exceptions">
      <section class="grid content-start gap-3 rounded-xl border p-5">
        <h2 class="text-base">Ausnahmen</h2>
        <Field id="exempt" label="Adressen ohne Bremse" hint="Zum Beispiel der Anschluss Ihrer Praxis: Er wird nie gebremst. Die Aufgabe löst der Browser trotzdem. Eine IP-Adresse oder ein Netz je Zeile, zum Beispiel 198.51.100.0/24.">
          <Textarea id="exempt" rows={4} autocomplete="off" bind:value={exempt} disabled={!editable} aria-describedby="exempt-hinweis" />
        </Field>
      </section>
      {@render saveRow()}
    </form>
  {/if}
{/if}
</div>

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
