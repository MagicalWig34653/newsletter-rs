<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft, ArrowRight, LoaderCircle, RefreshCw } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, href } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import SenderStatus from '../SenderStatus.svelte';
  import SignatureProbe from '../SignatureProbe.svelte';
  import type { DnsReport, Sender } from '../senders';

  /** One sender: whether the DNS entries of its domain are in place. The entries are on the domain's card. */
  let { id }: { id: string } = $props();

  let sender = $state<Sender | null>(null);
  let loadError = $state<string | null>(null);
  let report = $state<DnsReport | null>(null);
  let checking = $state(false);
  let checkError = $state('');

  /** Entries that are there but wrong; only the live check tells them from missing ones. */
  const wrong = $derived(report?.records.filter((r) => r.status === 'failed').map((r) => r.id.toUpperCase()) ?? []);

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
</script>

<p class="m-0 mb-2 text-sm"><a href={href('/senders')} class="inline-flex items-center gap-1"><ArrowLeft size={14} aria-hidden="true" />Alle Absender</a></p>

{#if loadError}
  <h1 class="mb-6">Absender</h1>
  <Ladefehler text={loadError} erneut={load} />
{:else if !sender}
  <Laden />
{:else}
  <Kopf titel={sender.name} text="{sender.address} · über „{sender.mail_server.bezeichnung}“">
    {#snippet aktionen()}
      <Button variant="outline" class="min-w-36" disabled={checking} onclick={check}>
        {#if checking}<LoaderCircle size={16} class="animate-spin motion-reduce:animate-none" aria-hidden="true" />Prüfung läuft …{:else}<RefreshCw size={16} aria-hidden="true" />Erneut prüfen{/if}
      </Button>
    {/snippet}
  </Kopf>

  <div class="page-scroll grid content-start gap-4">
    <section class="grid gap-2 rounded-xl border bg-card p-4">
      <h2 class="m-0 text-base font-semibold">DNS-Prüfung</h2>
      <SenderStatus status={sender.status} domain={sender.domain} {wrong} />
      <!-- The entries themselves are on the domain's card only; that page needs its own right. -->
      {#if app.darf('mailserver.verwalten')}
        <p class="m-0 text-sm">
          <a class="inline-flex min-h-6 items-center gap-1 text-brand underline underline-offset-2 max-lg:min-h-11" href={href(`/domains-and-website?domain=${encodeURIComponent(sender.domain)}`)}>
            DNS-Einträge unter „Domains &amp; Website“<ArrowRight size={14} aria-hidden="true" />
          </a>
        </p>
      {/if}
    </section>

    {#if checkError}<Meldung art="fehler">{checkError}</Meldung>{/if}

    {#if report || checkError}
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
    {/if}
  </div>
{/if}
