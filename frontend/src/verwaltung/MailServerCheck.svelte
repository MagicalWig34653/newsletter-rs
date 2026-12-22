<script lang="ts">
  // Connection and DNS check of one mail server; nothing is sent. The stepper follows the one in Timetrack: all steps
  // wait while the single request runs, then they appear one after the other with the measured times.
  import { Check, CircleHelp, Copy, LoaderCircle, Minus, TriangleAlert, X } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';

  type Status = 'ok' | 'warning' | 'failed' | 'missing' | 'unknown' | 'skipped';
  type Step = { id: string; title: string; status: Status; duration_ms: number; details: string[]; problem: { message: string; advice: string } | null };
  type Entry = { type: string; name: string; value: string | null; hint: string | null };
  type DnsRecord = { id: string; title: string; status: Status; message: string; found: string[]; entry: Entry | null };
  type Report = { ok: boolean; duration_ms: number; steps: Step[]; dns: { domain: string; records: DnsRecord[] } };

  let { server = $bindable(null) }: { server?: { id: number; bezeichnung: string } | null } = $props();

  const PENDING = ['Servername auflösen', 'Verbindung aufbauen', 'Verschlüsselung', 'Anmeldung', 'Absender prüfen'];
  const TONE: Record<Status, string> = {
    ok: 'border-ok/50 bg-ok/10 text-ok',
    warning: 'border-warn/50 bg-warn-soft text-warn',
    failed: 'border-destructive/50 bg-destructive/10 text-destructive',
    missing: 'border-destructive/50 bg-destructive/10 text-destructive',
    unknown: 'border-border bg-muted text-muted-foreground',
    skipped: 'border-border bg-muted text-muted-foreground',
  };
  const WORD: Record<Status, string> = { ok: 'in Ordnung', warning: 'bitte prüfen', failed: 'fehlgeschlagen', missing: 'fehlt', unknown: 'offen', skipped: 'übersprungen' };
  // A missing record is entered, a wrong one changed; an undecided one may already be right.
  const ENTRY_HEADING: Partial<Record<Status, string>> = { warning: 'Bei der Domain ändern', failed: 'Bei der Domain ändern', unknown: 'Falls nötig, bei der Domain ergänzen' };

  let report = $state<Report | null>(null);
  let running = $state(false);
  let error = $state('');
  let selector = $state('');
  let copied = $state('');
  let run = 0;

  const storageKey = (id: number) => `dkim-selector:${id}`;

  async function check() {
    if (!server) return;
    const id = server.id;
    const mine = ++run;
    running = true;
    error = '';
    copied = '';
    report = null;
    localStorage.setItem(storageKey(id), selector.trim());
    const r = await anfrage<Report>('POST', `mail-servers/${id}/check`, { dkim_selector: selector });
    // Closed or started again in the meantime.
    if (mine !== run) return;
    running = false;
    if (r.status === 200) report = r.daten;
    else error = r.fehler ?? 'Die Prüfung hat nicht geklappt.';
  }

  $effect(() => {
    if (!server) {
      run++;
      return;
    }
    const id = server.id;
    queueMicrotask(() => {
      selector = localStorage.getItem(storageKey(id)) ?? '';
      check();
    });
  });

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = text;
    } catch {
      copied = '';
    }
  }

  const seconds = (ms: number) => (ms < 1000 ? `${ms} ms` : `${(ms / 1000).toLocaleString('de-DE', { maximumFractionDigits: 1 })} s`);
  const open = $derived(report?.dns.records.filter((r) => r.status !== 'ok').length ?? 0);
</script>

{#snippet icon(status: Status)}
  <span class="relative z-10 flex size-7 shrink-0 items-center justify-center rounded-full border {TONE[status]}">
    {#if status === 'ok'}<Check size={16} aria-hidden="true" />
    {:else if status === 'warning'}<TriangleAlert size={15} aria-hidden="true" />
    {:else if status === 'unknown'}<CircleHelp size={16} aria-hidden="true" />
    {:else if status === 'skipped'}<Minus size={16} aria-hidden="true" />
    {:else}<X size={16} aria-hidden="true" />{/if}
  </span>
{/snippet}

{#snippet value(label: string, text: string)}
  <dt class="text-muted-foreground">{label}</dt>
  <dd class="m-0 flex min-w-0 flex-col items-start gap-1 sm:flex-row sm:gap-2">
    <code class="max-w-full min-w-0 break-all sm:flex-1">{text}</code>
    <Button variant="outline" size="sm" class="h-7 shrink-0 px-2" onclick={() => copy(text)} aria-label="{label} kopieren: {text}">
      {#if copied === text}<Check size={14} aria-hidden="true" />Kopiert{:else}<Copy size={14} aria-hidden="true" />Kopieren{/if}
    </Button>
  </dd>
{/snippet}

<Dialog.Root open={server !== null} onOpenChange={(o) => !o && (server = null)}>
  <Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-xl">
    <Dialog.Header>
      <Dialog.Title>Verbindung testen: „{server?.bezeichnung}“</Dialog.Title>
      <Dialog.Description>Es wird keine Nachricht gesendet.</Dialog.Description>
    </Dialog.Header>

    {#if error}<Meldung art="fehler">{error}</Meldung>{/if}

    {#if running || report}
      <ol class="m-0 flex list-none flex-col p-0" aria-live="polite" aria-busy={running} aria-label="Schritte der Verbindung" data-testid="check-steps">
        {#if running}
          {#each PENDING as title, i (title)}
            <li class="relative flex gap-3 pb-4 last:pb-0" data-status="pending">
              <span class="flex size-7 shrink-0 items-center justify-center rounded-full border bg-muted text-muted-foreground">
                {#if i === 0}<LoaderCircle size={16} class="animate-spin motion-reduce:animate-none" aria-hidden="true" />
                {:else}<span class="size-1.5 rounded-full bg-muted-foreground/60" aria-hidden="true"></span>{/if}
              </span>
              <p class="m-0 pt-0.5 text-sm font-medium text-muted-foreground">{title}</p>
            </li>
          {/each}
        {:else if report}
          {#each report.steps as step, i (step.id)}
            <li class="appear relative flex gap-3 pb-4 last:pb-0" style="animation-delay: {i * 90}ms" data-testid="check-step-{step.id}" data-status={step.status}>
              {#if i < report.steps.length - 1}<span class="absolute top-7 bottom-0 left-3.5 w-px -translate-x-1/2 bg-border" aria-hidden="true"></span>{/if}
              {@render icon(step.status)}
              <div class="min-w-0 flex-1 pt-0.5">
                <div class="flex flex-wrap items-baseline justify-between gap-x-3">
                  <p class="m-0 text-sm font-medium {step.status === 'skipped' ? 'text-muted-foreground' : ''}">{step.title}<span class="sr-only">: {WORD[step.status]}</span></p>
                  {#if step.status !== 'skipped'}<span class="text-xs text-muted-foreground tabular-nums">{seconds(step.duration_ms)}</span>{/if}
                </div>
                {#each step.details as line (line)}<p class="m-0 mt-0.5 text-[13px] break-words text-muted-foreground">{line}</p>{/each}
                {#if step.problem}
                  <div class="mt-2 rounded-lg border border-destructive/40 bg-destructive/10 px-3 py-2.5 text-sm">
                    <p class="m-0 font-medium break-words text-destructive">{step.problem.message}</p>
                    <p class="m-0 mt-2 text-[13px] font-medium">Was kann ich tun?</p>
                    <p class="m-0 text-[13px]">{step.problem.advice}</p>
                  </div>
                {/if}
              </div>
            </li>
          {/each}
        {/if}
      </ol>
    {/if}

    {#if report}
      <div class="appear" style="animation-delay: {report.steps.length * 90}ms">
        <Meldung art={report.ok ? 'ok' : 'fehler'}>
          <strong>{report.ok ? 'Verbindung in Ordnung' : 'Verbindung fehlgeschlagen'}</strong> ({seconds(report.duration_ms)})
        </Meldung>
      </div>

      <section class="appear grid gap-3" style="animation-delay: {(report.steps.length + 1) * 90}ms" aria-labelledby="dns-heading">
        <div>
          <h3 id="dns-heading" class="m-0 text-base font-semibold break-words">DNS-Einträge von {report.dns.domain}</h3>
          <p class="m-0 mt-1 text-sm text-muted-foreground">
            {open === 0 ? 'Alle vier sind in Ordnung.' : 'Einträge ändern Sie beim Anbieter der Domain. Bis eine Änderung sichtbar ist, können einige Stunden vergehen.'}
          </p>
        </div>
        <ul class="m-0 grid list-none gap-3 p-0">
          {#each report.dns.records as record (record.id)}
            <li class="flex gap-3 rounded-lg border p-3" data-testid="check-record-{record.id}" data-status={record.status}>
              {@render icon(record.status)}
              <div class="min-w-0 flex-1">
                <p class="m-0 text-sm font-medium">{record.title}<span class="ml-2 text-xs font-normal whitespace-nowrap text-muted-foreground">{record.status === 'failed' ? 'falsch' : WORD[record.status]}</span></p>
                <p class="m-0 mt-0.5 text-[13px] break-words">{record.message}</p>
                {#each record.found as found (found)}<p class="m-0 mt-1 text-xs break-all text-muted-foreground">Vorhanden: <code>{found}</code></p>{/each}
                {#if record.entry}
                  <div class="mt-2 rounded-md bg-muted px-3 py-2 text-[13px]">
                    <p class="m-0 mb-1 font-medium">{ENTRY_HEADING[record.status] ?? 'Bei der Domain eintragen'}</p>
                    <dl class="m-0 grid grid-cols-[auto_minmax(0,1fr)] items-start gap-x-3 gap-y-1.5">
                      <dt class="text-muted-foreground">Typ</dt><dd class="m-0">{record.entry.type}</dd>
                      {@render value('Name', record.entry.name)}
                      {#if record.entry.value}{@render value('Wert', record.entry.value)}
                      {:else}<dt class="text-muted-foreground">Wert</dt><dd class="m-0">vom Anbieter, siehe unten</dd>{/if}
                    </dl>
                    {#if record.entry.hint}<p class="m-0 mt-1.5 text-xs text-muted-foreground">{record.entry.hint}</p>{/if}
                  </div>
                {/if}
                {#if record.id === 'dkim'}
                  <form class="mt-2 flex flex-wrap items-end gap-2" onsubmit={(e) => (e.preventDefault(), check())}>
                    <label class="grid min-w-40 flex-1 gap-1 text-xs text-muted-foreground">
                      DKIM-Selector laut Mail-Anbieter
                      <Input autocomplete="off" autocapitalize="off" spellcheck={false} bind:value={selector} />
                    </label>
                    <Button type="submit" variant="outline" size="sm">Mit Selector prüfen</Button>
                  </form>
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <Dialog.Footer>
      <Button variant="outline" onclick={() => (server = null)}>Schließen</Button>
      <Button disabled={running} onclick={check}>{running ? 'Prüfung läuft …' : 'Erneut prüfen'}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<style>
  .appear {
    animation: appear 260ms ease-out both;
  }
  @keyframes appear {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .appear {
      animation: none;
    }
  }
</style>
