<script lang="ts">
  // Card "Schutz vor automatischen Anmeldungen" (card C613767C): switch per way in and the numbers of the last 30 days.
  import { onMount } from 'svelte';
  import { Switch } from 'bits-ui';
  import { Button } from '$lib/components/ui/button';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, href } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';

  type WayKey = 'system' | 'domain' | 'forms';
  type Day = { day: string; passed: number; rejected: number };
  type WayState = { way: WayKey; state: 'on' | 'off' | 'not_set_up'; passed: number; rejected: number; days: Day[] };
  type Data = {
    enabled: boolean;
    system: boolean;
    domain: boolean;
    forms: boolean;
    form_hosts: string[];
    has_domain: boolean;
    ways: WayState[];
  };

  let { systemUrl }: { systemUrl: string } = $props();

  const LABELS: Record<WayKey, { title: string; hint: string }> = {
    system: { title: 'Anmeldeseite unter der Systemadresse', hint: 'Die Anmeldeseite dieses Programms, zum Beispiel aus Links in Ihren Mails.' },
    domain: { title: 'Anmeldeseite unter Ihrer Domain', hint: 'Dieselbe Seite unter Ihrer eigenen Adresse.' },
    forms: { title: 'Formulare auf Ihrer Website', hint: 'Die Formulare, deren Code Sie unter „Formulare“ kopieren, und Anmeldungen, die Ihre Website mit der PHP-Bibliothek weiterreicht.' },
  };
  const STATE: Record<WayState['state'], string> = { on: 'geschützt', off: 'aus', not_set_up: 'noch nicht eingerichtet' };

  let d = $state<Data | null>(null);
  let error = $state<string | null>(null);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  let running = $state(false);
  let enabled = $state(false);
  let ways = $state<Record<WayKey, boolean>>({ system: true, domain: true, forms: true });
  let hosts = $state('');
  const editable = $derived(app.darf('kunde.verwalten'));

  async function load() {
    error = null;
    const r = await anfrage<Data>('GET', 'signup-protection');
    if (r.status !== 200) {
      error = r.fehler ?? 'Der Anmeldeschutz lässt sich gerade nicht lesen.';
      return;
    }
    take(r.daten);
  }

  function take(data: Data) {
    d = data;
    enabled = data.enabled;
    ways = { system: data.system, domain: data.domain, forms: data.forms };
    hosts = data.form_hosts.join('\n');
  }
  onMount(() => void load());

  async function save(e: SubmitEvent) {
    e.preventDefault();
    running = true;
    message = null;
    const r = await anfrage<Data>('POST', 'signup-protection', {
      enabled,
      ...ways,
      form_hosts: hosts.split(/[\s,]+/).filter((h) => h !== ''),
    });
    running = false;
    if (r.status === 200) {
      take(r.daten);
      message = { art: 'ok', text: enabled ? 'Gespeichert. Der Schutz gilt ab sofort für neue Besucher.' : 'Gespeichert. Der Schutz ist aus.' };
    } else message = { art: 'fehler', text: r.fehler ?? 'Das hat nicht geklappt. Bitte versuchen Sie es noch einmal.' };
  }

  const total = (w: WayState) => w.passed + w.rejected;
  const peak = (w: WayState) => Math.max(1, ...w.days.map((x) => x.passed + x.rejected));
  const dayLabel = (iso: string) => new Date(`${iso}T12:00:00Z`).toLocaleDateString('de-DE', { day: 'numeric', month: 'numeric' });
  const count = (n: number) => n.toLocaleString('de-DE');
</script>

{#snippet toggle(id: string, title: string, hint: string, checked: boolean, change: (v: boolean) => void, disabled = false, stateText = '')}
  <div class="flex flex-col gap-1.5">
    <div class="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-1">
      <span id="{id}-title" class="text-sm font-medium">{title}</span>
      <span class="flex items-center gap-2">
        <Switch.Root
          {id}
          {checked}
          {disabled}
          onCheckedChange={change}
          aria-labelledby="{id}-title"
          aria-describedby="{id}-hint"
          class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-50 data-[state=checked]:bg-primary"
        >
          <Switch.Thumb class="pointer-events-none block size-5 translate-x-1 rounded-full bg-background transition-transform data-[state=checked]:translate-x-6" />
        </Switch.Root>
        <span class="text-sm {stateText ? 'text-muted-foreground' : 'w-8'}" aria-hidden="true">{stateText || (checked ? 'An' : 'Aus')}</span>
      </span>
    </div>
    <p id="{id}-hint" class="m-0 text-xs text-muted-foreground">{hint}</p>
  </div>
{/snippet}

{#snippet chart(w: WayState)}
  {@const max = peak(w)}
  <!-- 30 days, one stacked bar each: accepted (blue) at the bottom, rejected (orange) on top. -->
  <svg viewBox="0 0 300 64" class="block h-16 w-full" role="img" aria-label="Verlauf der letzten 30 Tage, Zahlen in der Tabelle darunter" preserveAspectRatio="none">
    <line x1="0" y1="63.5" x2="300" y2="63.5" class="axis" />
    {#each w.days as day, i (day.day)}
      {@const hp = (day.passed / max) * 60}
      {@const hr = (day.rejected / max) * 60}
      <g>
        <title>{dayLabel(day.day)}: {count(day.passed)} angenommen, {count(day.rejected)} abgewiesen</title>
        <rect x={i * 10} y="0" width="10" height="64" fill="transparent" />
        {#if day.passed > 0}<rect x={i * 10 + 1.5} y={63 - hp} width="7" height={hp} rx="1.5" class="passed" />{/if}
        {#if day.rejected > 0}<rect x={i * 10 + 1.5} y={63 - hp - hr - (day.passed > 0 ? 1 : 0)} width="7" height={hr} rx="1.5" class="rejected" />{/if}
      </g>
    {/each}
  </svg>
  <div class="mt-1 flex justify-between text-xs text-muted-foreground" aria-hidden="true">
    <span>{dayLabel(w.days[0].day)}</span><span>heute</span>
  </div>
{/snippet}

<section class="grid content-start gap-4 rounded-xl border p-5 lg:col-span-2" aria-labelledby="schutz" data-testid="signup-protection">
  <div>
    <h2 id="schutz" class="text-base">Schutz vor automatischen Anmeldungen</h2>
    <p class="m-0 text-sm text-muted-foreground">
      Vor dem Absenden löst der Browser eine kurze Rechenaufgabe. Menschen merken davon kaum etwas, es gibt kein Bilderrätsel. Programme, die massenhaft
      Adressen eintragen, werden so abgewiesen.
    </p>
  </div>

  {#if error}
    <Meldung art="fehler">{error} <button type="button" class="underline" onclick={load}>Erneut versuchen</button></Meldung>
  {:else if !d}
    <div class="grid gap-3" aria-busy="true" aria-label="Wird geladen">
      <div class="h-11 animate-pulse rounded-md bg-muted"></div>
      <div class="h-24 animate-pulse rounded-md bg-muted"></div>
    </div>
  {:else}
    {#if editable}
      <form class="grid gap-4" onsubmit={save} novalidate>
        {@render toggle('schutz-an', 'Schutz einschalten', enabled ? 'Neue Anmeldungen werden auf den unten eingeschalteten Wegen geprüft.' : 'Aus: Anmeldungen werden nicht geprüft und nicht gezählt.', enabled, (v) => (enabled = v))}
        {#if enabled}
          <fieldset class="grid gap-3 rounded-lg border p-4">
            <legend class="px-1 text-sm font-medium">Wo prüfen?</legend>
            {@render toggle('schutz-system', LABELS.system.title, `${LABELS.system.hint} ${systemUrl}`, ways.system, (v) => (ways.system = v))}
            {@render toggle(
              'schutz-domain',
              LABELS.domain.title,
              d.has_domain ? LABELS.domain.hint : 'Sie haben noch keine eigene Domain. Einrichten unter „Adresse in E-Mails“ weiter oben; dann gilt der Schutz dort auch.',
              // Without an own domain there is nothing to protect: the switch says so instead of "An".
              d.has_domain && ways.domain,
              (v) => (ways.domain = v),
              !d.has_domain,
              d.has_domain ? '' : 'Noch nicht eingerichtet',
            )}
            {@render toggle('schutz-forms', LABELS.forms.title, LABELS.forms.hint, ways.forms, (v) => (ways.forms = v))}
            {#if ways.forms}
              <Feld id="schutz-hosts" titel="Adressen Ihrer Website" hinweis="Eine Adresse je Zeile, zum Beispiel www.ihre-praxis.de. Nur von dort nimmt der Schutz Formulare an. Nach dem Speichern den Code der Formulare neu kopieren und auf der Website ersetzen.">
                <Textarea id="schutz-hosts" rows={2} autocomplete="off" placeholder="www.ihre-praxis.de" bind:value={hosts} aria-describedby="schutz-hosts-hinweis" />
              </Feld>
              <p class="m-0 text-xs text-muted-foreground"><a class="underline underline-offset-4 hover:text-foreground" href={href('/formulare')}>Zu den Formularen</a></p>
            {/if}
          </fieldset>
        {/if}
        {#if message}<Meldung art={message.art}>{message.text}</Meldung>{/if}
        <div><Button type="submit" disabled={running}>{running ? 'Speichert …' : 'Schutz speichern'}</Button></div>
      </form>
    {:else}
      <p class="m-0 text-sm">{d.enabled ? 'Der Schutz ist eingeschaltet.' : 'Der Schutz ist aus.'} Ändern darf, wer die Einstellungen des Newsletters verwalten darf.</p>
    {/if}

    <div class="grid gap-3">
      <h3 class="m-0 text-sm font-semibold">Anmeldungen der letzten 30 Tage</h3>
      {#if !d.enabled && d.ways.every((w) => total(w) === 0)}
        <p class="m-0 text-sm text-muted-foreground">Noch keine Zahlen: Gezählt wird, sobald der Schutz eingeschaltet ist.</p>
      {:else}
        <p class="m-0 flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
          <span class="flex items-center gap-1.5"><span class="swatch passed-bg" aria-hidden="true"></span>angenommen</span>
          <span class="flex items-center gap-1.5"><span class="swatch rejected-bg" aria-hidden="true"></span>abgewiesen</span>
        </p>
        <ul class="m-0 grid list-none gap-4 p-0 md:grid-cols-3">
          {#each d.ways as w (w.way)}
            <li class="grid content-start gap-2 rounded-lg border p-4" data-testid="protection-way-{w.way}">
              <div class="grid">
                <span class="text-sm font-medium">{LABELS[w.way].title}</span>
                <span class="text-xs text-muted-foreground">{STATE[w.state]}</span>
              </div>
              <p class="m-0 text-sm">
                <strong class="text-base">{count(w.passed)}</strong> angenommen ·
                <strong class="text-base">{count(w.rejected)}</strong> abgewiesen
              </p>
              {#if total(w) > 0}
                {@render chart(w)}
                <details class="text-xs">
                  <summary class="cursor-pointer text-muted-foreground">Zahlen je Tag</summary>
                  <table class="mt-2 w-full text-left">
                    <thead><tr><th scope="col">Tag</th><th scope="col">angenommen</th><th scope="col">abgewiesen</th></tr></thead>
                    <tbody>
                      {#each w.days.filter((x) => x.passed + x.rejected > 0) as day (day.day)}
                        <tr><td>{dayLabel(day.day)}</td><td>{count(day.passed)}</td><td>{count(day.rejected)}</td></tr>
                      {/each}
                    </tbody>
                  </table>
                </details>
              {:else}
                <p class="m-0 text-xs text-muted-foreground">{w.state === 'on' ? 'Noch keine Anmeldung über diesen Weg.' : 'Keine Anmeldungen gezählt.'}</p>
              {/if}
            </li>
          {/each}
        </ul>
        <p class="m-0 text-xs text-muted-foreground">
          Abgewiesen heißt: ohne gelöste Aufgabe, mit einer schon benutzten oder abgelaufenen. Auf einem Weg, der aus ist, gilt jede Anmeldung als angenommen.
        </p>
      {/if}
    </div>
  {/if}
</section>

<style>
  section {
    --series-passed: #257de0;
    --series-rejected: #f47230;
    --chart-axis: #c2c2c2;
  }
  :global(.dark) section {
    --series-passed: #338ced;
    --series-rejected: #e76624;
    --chart-axis: #474747;
  }
  .passed {
    fill: var(--series-passed);
  }
  .rejected {
    fill: var(--series-rejected);
  }
  .axis {
    stroke: var(--chart-axis);
    stroke-width: 1;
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
