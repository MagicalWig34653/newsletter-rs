<script lang="ts">
  // Deletion periods: says how many addresses are affected before anything is switched on.
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, datum, germanMoment, zahl } from '../api.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import StatusLabel from '../StatusLabel.svelte';

  type Due = { unconfirmed: number; unsubscribed: number };
  type Overview = {
    periods: { years: number; from: string; set_at: string; set_by: string | null } | null;
    years: number;
    due: Due;
    suggested_years: number;
    max_years: number;
    unconfirmed_days: number;
  };
  const EXAMPLE: Overview = { periods: null, years: 3, due: { unconfirmed: 10, unsubscribed: 10 }, suggested_years: 3, max_years: 10, unconfirmed_days: 30 };

  let d = $state<Overview | null>(null);
  let failure = $state<string | null>(null);
  let years = $state(3);
  let counting = $state(false);
  let running = $state(false);
  let asking = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);

  const on = $derived(d?.periods ?? null);
  const total = $derived(d ? d.due.unconfirmed + d.due.unsubscribed : 0);
  const addresses = (n: number) => (n === 1 ? '1 Adresse' : `${zahl(n)} Adressen`);
  const changed = $derived(!!on && on.years !== years);
  const question = $derived.by(() => {
    if (!d) return '';
    const who = total === 0 ? 'Heute ist keine Adresse betroffen.' : `Heute betroffen: ${addresses(total)} (${zahl(d.due.unconfirmed)} nie bestätigt, ${zahl(d.due.unsubscribed)} abgemeldet).`;
    return `${who} Gelöscht wird frühestens in 24 Stunden, danach jeden Tag von selbst. Gelöschte Adressen lassen sich nicht zurückholen. Bis dahin können Sie es hier wieder ausschalten.`;
  });

  function take(v: Overview) {
    d = v;
    years = v.years;
  }

  async function load() {
    failure = null;
    const r = await anfrage<Overview>('GET', 'deletion-periods');
    if (r.status !== 200) failure = r.fehler;
    else take(r.daten);
  }
  onMount(load);

  let latest = 0;
  async function count() {
    const mine = ++latest;
    message = null;
    counting = true;
    const r = await anfrage<Overview>('GET', `deletion-periods?years=${years}`);
    if (mine !== latest) return;
    counting = false;
    // Without the new number nothing can be agreed to: back to the period the page knows it for.
    if (r.status === 200) d = r.daten;
    else {
      if (d) years = d.years;
      message = { art: 'fehler', text: r.fehler ?? '' };
    }
  }

  async function save(value: number | null, done: string) {
    running = true;
    message = null;
    const r = await anfrage<Overview & { due?: Due }>('POST', 'deletion-periods', { years: value, seen: value === null ? null : total });
    running = false;
    if (r.status === 200) {
      take(r.daten);
      message = { art: 'ok', text: done };
      return;
    }
    if (r.status === 409 && r.daten.due && d) d = { ...d, due: r.daten.due };
    message = { art: 'fehler', text: r.fehler ?? '' };
  }
</script>

{#snippet content(v: Overview)}
  <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="deletion">
    <div>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 id="deletion" class="m-0 text-base">Adressen nach einer Frist löschen</h2>
        <span class="text-sm font-medium" data-testid="deletion-state"><span class="laden-wert"><StatusLabel status={v.periods ? 'ok' : 'neutral'} word={v.periods ? 'Eingeschaltet' : 'Ausgeschaltet'} /></span></span>
      </div>
      <p class="m-0 mt-1 text-sm text-muted-foreground">Die Adressen verschwinden ganz, mit Verlauf, Tags und Einwilligungsnachweis. In Berichten bleiben nur Zahlen.</p>
      {#if v.periods}
        <p class="m-0 mt-1 text-sm text-muted-foreground">Zuletzt geändert am {datum(v.periods.set_at)}{v.periods.set_by ? ` von ${v.periods.set_by}` : ''}.{#if new Date(`${v.periods.from}Z`) > new Date()}{' '}Die ersten Adressen gehen frühestens {germanMoment(v.periods.from)}.{/if}</p>
      {/if}
    </div>

    <Feld id="deletion-years" label="Abgemeldete löschen" hint={`Gerechnet wird ab dem Ende des Jahres der Abmeldung. Wer sich dieses Jahr abmeldet, wird Anfang ${new Date().getFullYear() + years + 1} gelöscht.${years === v.suggested_years ? ' 3 Jahre sind unser Vorschlag.' : ''}`}>
      <select id="deletion-years" class="feld-auswahl h-11 w-full max-w-64 rounded-lg border border-input bg-transparent px-3 text-sm sm:h-10 dark:bg-input/30" bind:value={years} onchange={count} disabled={running} aria-describedby="deletion-years-hinweis">
        {#each { length: v.max_years } as _, i (i)}<option value={i + 1}>{i === 0 ? 'nach 1 Jahr' : `nach ${i + 1} Jahren`}</option>{/each}
      </select>
    </Feld>
    <div class="grid gap-1 text-sm">
      <span class="font-medium">Nie Bestätigte löschen</span>
      <span>spätestens {v.unconfirmed_days} Tage nach Ablauf des Links in der Bestätigungs-Mail</span>
      <span class="text-xs text-muted-foreground">Diese Frist ist fest. Die Bestätigungs-Mail nennt sie, solange das Löschen eingeschaltet ist.</span>
    </div>

    <dl class="m-0 grid grid-cols-2 gap-3 rounded-lg bg-muted p-4 text-sm [&_dd]:m-0" data-testid="deletion-due" aria-busy={counting}>
      <div class="col-span-2 font-medium">Heute {v.periods && !changed ? 'fällig' : 'betroffen'}</div>
      <div><dt class="text-muted-foreground">Nie bestätigt</dt><dd class="text-xl font-semibold tabular-nums"><span class="laden-wert">{zahl(v.due.unconfirmed)}</span></dd></div>
      <div><dt class="text-muted-foreground">Abgemeldet</dt><dd class="text-xl font-semibold tabular-nums"><span class="laden-wert">{counting ? '…' : zahl(v.due.unsubscribed)}</span></dd></div>
    </dl>

    {#if message}<Meldung art={message.art}>{message.text}</Meldung>{/if}
    <div class="flex flex-wrap gap-2">
      {#if !v.periods || changed}
        <Button type="button" disabled={running || counting} onclick={() => (asking = true)}>{v.periods ? 'Frist ändern' : 'Einschalten'}</Button>
      {/if}
      {#if v.periods}
        <Button type="button" variant="outline" disabled={running} onclick={() => void save(null, 'Ausgeschaltet. Es wird nichts mehr von selbst gelöscht.')}>Ausschalten</Button>
      {/if}
    </div>
  </section>
{/snippet}

{#if failure}
  <Ladefehler text={failure} erneut={load} />
{:else if !d}
  <Laden form="formular">{@render content(EXAMPLE)}</Laden>
{:else}
  <div class="inhalt-ein">{@render content(d)}</div>
{/if}

<ConfirmDialog
  bind:open={asking}
  title={on ? 'Löschfrist ändern?' : 'Automatisches Löschen einschalten?'}
  text={question}
  highlight={total ? addresses(total) : ''}
  action={on ? 'Frist ändern' : 'Einschalten'}
  onconfirm={() => void save(years, 'Gespeichert. Gelöscht wird frühestens in 24 Stunden.')}
/>
