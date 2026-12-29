<script lang="ts">
  // Connection check of one mail server; nothing is sent. The DNS entries are on the page of each sender (card CE415332). The stepper follows the one in Timetrack: all steps
  // wait while the single request runs, then they appear one after the other with the measured times.
  import { LoaderCircle } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from './api.svelte';
  import Meldung from './Meldung.svelte';
  import StatusLabel from './StatusLabel.svelte';
  import { checkMarks } from './status-marks';

  type Status = keyof typeof checkMarks;
  type Step = { id: string; title: string; status: Status; duration_ms: number; details: string[]; problem: { message: string; advice: string } | null };
  type Report = { ok: boolean; duration_ms: number; steps: Step[] };

  let { server = $bindable(null) }: { server?: { id: number; bezeichnung: string } | null } = $props();

  const PENDING = ['Servername auflösen', 'Verbindung aufbauen', 'Verschlüsselung', 'Anmeldung', 'Absender prüfen'];
  const WORD: Record<Status, string> = { ok: 'in Ordnung', warning: 'bitte prüfen', failed: 'fehlgeschlagen', missing: 'fehlt', unknown: 'offen', skipped: 'übersprungen' };

  let report = $state<Report | null>(null);
  let running = $state(false);
  let error = $state('');
  let run = 0;

  async function check() {
    if (!server) return;
    const id = server.id;
    const mine = ++run;
    running = true;
    error = '';
    report = null;
    const r = await anfrage<Report>('POST', `mail-servers/${id}/check`);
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
    queueMicrotask(check);
  });

  const seconds = (ms: number) => (ms < 1000 ? `${ms} ms` : `${(ms / 1000).toLocaleString('de-DE', { maximumFractionDigits: 1 })} s`);
</script>

<Dialog.Root open={server !== null} onOpenChange={(o) => !o && (server = null)}>
  <Dialog.Content class="top-[5dvh] max-h-[90dvh] translate-y-0 overflow-y-auto sm:max-w-xl">
    <Dialog.Header>
      <Dialog.Title>Verbindung testen: „{server?.bezeichnung}“</Dialog.Title>
      <Dialog.Description>Es wird keine Nachricht gesendet.</Dialog.Description>
    </Dialog.Header>

    {#if error}<Meldung art="fehler">{error}</Meldung>{/if}

    {#if running || report}
      <ol class="m-0 flex list-none flex-col p-0" aria-live="polite" aria-busy={running} aria-label="Schritte der Verbindung" data-testid="check-steps">
        {#if running}
          {#each PENDING as title, i (title)}
            <li class="flex min-h-7 flex-wrap items-baseline gap-x-3 border-b py-2 last:border-b-0" data-status="pending">
              <p class="m-0 text-sm font-medium">{title}</p>
              {#if i === 0}
                <span class="inline-flex min-w-0 items-baseline gap-1.5 text-[13px] text-muted-foreground">
                  <LoaderCircle size={16} class="mt-[calc((1lh_-_16px)/2)] shrink-0 self-start animate-spin motion-reduce:animate-none" aria-hidden="true" />
                  <span class="min-w-0 wrap-anywhere">Wird geprüft …</span>
                </span>
              {:else}
                <StatusLabel status="waiting" word="wartet" class="text-[13px]" />
              {/if}
            </li>
          {/each}
        {:else if report}
          {#each report.steps as step, i (step.id)}
            <li class="appear min-h-7 border-b py-2 last:border-b-0" style="animation-delay: {i * 90}ms" data-testid="check-step-{step.id}" data-status={step.status}>
              <div class="min-w-0">
                <div class="flex flex-wrap items-baseline justify-between gap-x-3">
                  <div class="flex flex-wrap items-baseline gap-x-3">
                    <p class="m-0 text-sm font-medium">{step.title}</p>
                    <StatusLabel status={checkMarks[step.status]} word={WORD[step.status]} class="text-[13px]" />
                  </div>
                  {#if step.status !== 'skipped'}<span class="text-[13px] text-muted-foreground tabular-nums">{seconds(step.duration_ms)}</span>{/if}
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
    }
    to {
      opacity: 1;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .appear {
      animation: none;
    }
  }
</style>
