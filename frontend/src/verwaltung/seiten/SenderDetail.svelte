<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft, Check, CircleHelp, Copy, LoaderCircle, RefreshCw, TriangleAlert, X } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, href } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import SenderStatus from '../SenderStatus.svelte';
  import SignatureProbe from '../SignatureProbe.svelte';
  import type { DnsReport, RecordStatus, Sender } from '../senders';

  /** The DNS entries of one sender's domain to copy, each checked live (card CE415332). */
  let { id }: { id: string } = $props();

  let sender = $state<Sender | null>(null);
  let loadError = $state<string | null>(null);
  let report = $state<DnsReport | null>(null);
  let checking = $state(false);
  let checkError = $state('');
  let copied = $state('');

  const TONE: Record<RecordStatus, string> = {
    ok: 'border-ok/50 bg-ok/10 text-ok',
    warning: 'border-warn/50 bg-warn-soft text-warn',
    failed: 'border-destructive/50 bg-destructive/10 text-destructive',
    missing: 'border-destructive/50 bg-destructive/10 text-destructive',
    unknown: 'border-border bg-muted text-muted-foreground',
    skipped: 'border-border bg-muted text-muted-foreground',
  };
  const WORD: Record<RecordStatus, string> = { ok: 'in Ordnung', warning: 'bitte prüfen', failed: 'falsch', missing: 'fehlt', unknown: 'offen', skipped: 'nicht geprüft' };

  /** An entry the program says it can do without (not one that just was not checked). */
  const notNeeded = (r: { status: RecordStatus; optional: boolean }) => r.optional && r.status === 'skipped';

  async function load() {
    loadError = null;
    const r = await anfrage<Sender>('GET', `senders/${id}`);
    if (r.status !== 200) {
      loadError = r.fehler;
      return;
    }
    sender = r.daten;
    await check();
  }
  onMount(load);

  async function check() {
    checking = true;
    checkError = '';
    const r = await anfrage<DnsReport>('POST', `senders/${id}/check`);
    checking = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      report = r.daten;
      if (sender) sender.status = r.daten.status;
    } else checkError = r.fehler ?? 'Die Prüfung hat nicht geklappt.';
  }

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copied = text;
    } catch {
      copied = '';
    }
  }
</script>

{#snippet icon(status: RecordStatus)}
  <span class="flex size-7 shrink-0 items-center justify-center rounded-full border {TONE[status]}">
    {#if status === 'ok'}<Check size={16} aria-hidden="true" />
    {:else if status === 'warning'}<TriangleAlert size={15} aria-hidden="true" />
    {:else if status === 'unknown' || status === 'skipped'}<CircleHelp size={16} aria-hidden="true" />
    {:else}<X size={16} aria-hidden="true" />{/if}
  </span>
{/snippet}

{#snippet field(label: string, text: string, what: string)}
  <dt class="pt-1 text-muted-foreground">{label}</dt>
  <dd class="m-0 flex min-w-0 flex-col items-start gap-1 sm:flex-row sm:gap-2">
    <code class="max-w-full min-w-0 rounded bg-muted px-1.5 py-1 break-all sm:flex-1">{text}</code>
    <Button variant="outline" size="sm" class="h-7 shrink-0 px-2" onclick={() => copy(text)} aria-label="{label} kopieren ({what})">
      {#if copied === text}<Check size={14} aria-hidden="true" />Kopiert{:else}<Copy size={14} aria-hidden="true" />Kopieren{/if}
    </Button>
  </dd>
{/snippet}

<p class="m-0 mb-2 text-sm"><a href={href('/senders')} class="inline-flex items-center gap-1"><ArrowLeft size={14} aria-hidden="true" />Alle Absender</a></p>

{#if loadError}
  <Ladefehler text={loadError} erneut={load} />
{:else if !sender}
  <h1 class="mb-5">Absender</h1>
  <div class="page-scroll"><Laden form="lines" /></div>
{:else}
  <Kopf titel={sender.name} text="{sender.address} · über „{sender.mail_server.bezeichnung}“">
    {#snippet aktionen()}
      <Button variant="outline" disabled={checking} onclick={check}>
        {#if checking}<LoaderCircle size={16} class="animate-spin motion-reduce:animate-none" aria-hidden="true" />Prüfung läuft …{:else}<RefreshCw size={16} aria-hidden="true" />Erneut prüfen{/if}
      </Button>
    {/snippet}
  </Kopf>

  <div class="page-scroll grid content-start gap-4">
    <section class="grid gap-2 rounded-xl border bg-card p-4">
      <SenderStatus status={sender.status} domain={sender.domain} />
      <!-- How to enter the records only while something is still to do (acceptance f-ad93cfa7 N1). -->
      {#if sender.status.state !== 'ready'}
        <p class="m-0 text-sm text-muted-foreground" data-testid="dns-howto">
          Diese Einträge setzen Sie beim Anbieter der Domain {sender.domain} (dort, wo die Domain gebucht ist, meist unter „DNS“).
          Bis eine Änderung sichtbar ist, können einige Stunden vergehen. „Erneut prüfen“ fragt die Domain sofort ab.
        </p>
      {/if}
    </section>

    {#if checkError}<Meldung art="fehler">{checkError}</Meldung>{/if}

    {#if !report && checking}
      <Laden />
    {:else if report}
      <ul class="m-0 grid list-none gap-3 p-0" aria-busy={checking} aria-live="polite">
        {#each report.records as record (record.id)}
          <li class="flex gap-3 rounded-xl border p-4" data-testid="dns-record-{record.id}" data-status={record.status}>
            {@render icon(notNeeded(record) ? 'ok' : record.status)}
            <div class="min-w-0 flex-1">
              <p class="m-0 flex flex-wrap items-baseline gap-x-2 font-medium">
                {record.title}
                <span class="text-xs font-normal whitespace-nowrap text-muted-foreground">{notNeeded(record) ? 'nicht nötig' : WORD[record.status] + (record.optional ? ' · freiwillig' : '')}</span>
              </p>
              <p class="m-0 mt-0.5 text-sm break-words">{record.message}</p>
              {#if record.entry && !notNeeded(record)}
                <dl class="m-0 mt-3 grid grid-cols-[auto_minmax(0,1fr)] items-start gap-x-3 gap-y-2 text-[13px]">
                  <dt class="text-muted-foreground">Typ</dt><dd class="m-0 font-medium">{record.entry.type}</dd>
                  {@render field('Name', record.entry.name, record.id.toUpperCase())}
                  {#if record.entry.value}{@render field('Wert', record.entry.value, record.id.toUpperCase())}
                  {:else}<dt class="text-muted-foreground">Wert</dt><dd class="m-0">siehe Hinweis darunter</dd>{/if}
                </dl>
                {#if record.entry.hint}<p class="m-0 mt-2 text-xs text-muted-foreground">{record.entry.hint}</p>{/if}
              {/if}
              {#each record.found.filter((f) => f !== record.entry?.value) as found (found)}<p class="m-0 mt-2 text-xs break-all text-muted-foreground">Jetzt bei der Domain: <code>{found}</code></p>{/each}
            </div>
          </li>
        {/each}
      </ul>
    {/if}
    {#if sender.dkim_mode === 'own'}
      <SignatureProbe id={sender.id} />
    {:else}
      <aside class="rounded-xl border bg-card p-4" aria-labelledby="real-mail-heading">
        <h2 id="real-mail-heading" class="m-0 text-base font-semibold">An einer echten Mail prüfen</h2>
        <p class="mb-0 mt-2 text-sm text-muted-foreground">
          Ob Ihre Mails wirklich unterschrieben ankommen, sehen Sie nach einer Test-Mail: Wählen Sie in Ihrem Mailprogramm
          „Original anzeigen“ oder „Nachrichtenquelle“ und suchen Sie in den Kopfzeilen (den technischen Angaben) nach
          <code>spf=pass</code>, <code>dkim=pass</code> und <code>dmarc=pass</code>.
        </p>
      </aside>
    {/if}
  </div>
{/if}
